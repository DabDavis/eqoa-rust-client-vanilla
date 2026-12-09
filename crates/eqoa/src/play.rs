//! Playing on a server: the game session (crate `net`) pumped every frame
//! beside the walker, the player's state sent on channel 0x40 every
//! `gEntityUpdateRate` (100 ms; the library sends nothing when it has not
//! changed), and the entities on channels 0x00-0x17 drawn where
//! `VIClient::Extrapolate` puts them, each as its CSprite.
//!
//! Not yet: the creatures' own walk physics between updates
//! (`VICreatureEntity::Walk`/`ExtrapolateMove`/`ExtrapolateGround`), their
//! animation from it, items, armour and names.

#[path = "npcw.rs"]
mod npcw;
#[path = "bankplay.rs"]
mod bankplay;
#[path = "mail.rs"]
mod mail;
#[path = "support.rs"]
mod support;
#[path = "fishplay.rs"]
mod fishplay;
#[path = "adminplay.rs"]
mod adminplay;
#[path = "liveplay.rs"]
mod liveplay;
#[path = "duelplay.rs"]
mod duelplay;
#[path = "recordplay.rs"]
mod recordplay;
#[path = "bestiaryplay.rs"]
mod bestiaryplay;
#[path = "raidplay.rs"]
mod raidplay;
#[path = "mapsuggest.rs"]
mod mapsuggest;
#[path = "groupmark.rs"]
mod groupmark;
#[path = "linkplay.rs"]
mod linkplay;
#[path = "buffplay.rs"]
mod buffplay;
#[path = "statplay.rs"]
mod statplay;
#[path = "mercplay.rs"]
mod mercplay;
#[path = "dyeplay.rs"]
mod dyeplay;
#[path = "autoplay.rs"]
mod autoplay;
#[path = "spellgems.rs"]
mod spellgems;
#[path = "macroplay.rs"]
mod macroplay;
#[path = "acctplay.rs"]
mod acctplay;
pub use mercplay::{ENTRY as MERC_ENTRY, MSG_DISMISS_MERC};

use crate::walker::{Placing, Spawn, Walker};
use esf::Library;
use net::entity::{Entities, MAX_SLOTS, RETAIL_SLOTS};
use net::session::{Event, Player, Session};
use render::ui::{Anchor, Vertical};
use render::{GpuModel, Renderer, wgpu};
use vi::character::{AnimCache, load_csprite};
use vi::csprite::{CSprite, Rand};
use vi::fpu::{Ee, F};
use vi::geom::Matrix44;
use vi::hsprite::AnimScene;
use vi::vect::Vect3;
use vi::camera::WalkCamera;
use vi::walk::{WalkControl, WalkPhysics};

/// `gEntityUpdateRate`.
pub const UPDATE_RATE: u32 = 100;

/// One drawn entity: its model as a CSprite, animated on its own clock.
struct Puppet {
    /// The entity it was made for: another one in its slot is made anew
    /// (`redo`).
    id: u32,
    model: u32,
    look: Option<vi::cust::Look>,
    sprite: Option<CSprite<Ee>>,
    anims: AnimScene<Ee>,
    rand: Rand,
    gpu: GpuModel,
    /// First Person Body (`fp_body_geometry`): whether it was asked
    /// for when the body was built (another ask rebuilds it, `apply_view`),
    /// and, where the body could be so, its face's place in the bind pose.
    fp_body_requested: bool,
    fp_body: Option<[f32; 3]>,
    /// Items and the helm, each on its node (`Attach`).
    attached: Vec<(i32, GpuModel)>,
    /// The items in hand as they were attached (`held_items`).
    held: Held,
    /// The two hands' projectiles as they were attached
    /// (`spells::hand_projectiles`).
    projectile: [Option<u32>; 2],
    /// The name plate's anchor this frame: 0.6 above the name node (3).
    name_at: Option<[f32; 3]>,
    /// Slot 4's place this frame (`CalcSlotWorldTransform(4)`), which a
    /// damage number floats from.
    slot4_at: Option<[f32; 3]>,
    /// The actor's transform and the centre transform it was drawn with
    /// this frame (what an effect's node transform is under).
    actor_m: Matrix44<Ee>,
    centre: Matrix44<Ee>,
    /// The three hands' weapon ends and the weapon trail.
    weapons: Weapons,
    trail: crate::trails::State,
    /// `m_p2A8`: not yet seen a frame (a corpse seen first lies at once).
    first: bool,
    /// Rastered this frame: within its off distance (`VIScene::RasterActor`),
    /// invisible or not, which is when its own emitters run.
    shown: bool,
    /// The art it was built in (`esf::Library::view_for` its model): a model
    /// the 2002 disc has is built whole as that disc has it, F9 rebuilds it.
    era: esf::Era,
    /// The textures it was built with (`texpack::generation`): a texture
    /// pack turned on or off rebuilds it.
    textures: u64,
    /// The graphics device it was built on (`gpulost::device`).
    device: u64,
    /// The cape the server says it wears (`cape`) and its model, fitted to
    /// its skeleton and drawn on its palette; none where no art or body
    /// fits. None while it wears none: nothing more is drawn.
    cape: Option<(net::cape::Cape, Option<GpuModel>)>,
    /// The String of Lights along its cape (`toys::cape_lights`: the cape's
    /// aura of kind lights), laid on the cape as fitted; none without.
    lights: Option<crate::toys::Lights>,
    /// A server's race's look its body took (`raceopts`: a player's, by its
    /// name): another, or one gone, rebuilds it.
    race_look: Option<std::rc::Rc<net::raceopts::Look>>,
    /// The tint the server names for its body (`npctint`: an NPC's, by its
    /// name): another, or one gone, rebuilds it.
    tint: Option<crate::npctint::Tint>,
    /// The dyes the server says its body wears (`petdye`: a pet's, by its id
    /// and body): others, or none, rebuild it.
    petdye: Option<crate::petdye::PetDye>,
    /// The colour its own emitters are drawn in (`petdye::particle_tint`): a
    /// dyed pet's whose body is drawn by its particles alone
    /// (`petdye::particles_only`, petition 3837), none for every other.
    pet_particles: Option<[u8; 3]>,
    /// Its auras' particles (`aura::Worn`): a body whose tint asks for them
    /// (`aura::npc_particles`) and each worn piece's whose aura does
    /// (`aura::pieces`, `aura::helm_aura`), none for every other. Its shells
    /// (`aura::npc_shell`, the pieces') are on its `gpu` and its helm's.
    aura: Vec<crate::aura::Worn>,
    /// The worn pieces' auras it was made with (the channel's): others made
    /// it anew.
    pieces: [net::entity::PieceAura; net::entity::AURAS],
    /// A Wisp's wisp, its own sprite (`wisp::Rig`): the spells' actions on
    /// it play there, and its model (the last of `attached`, `attach`'s
    /// `wisp_of`) is drawn posed by it.
    wisp_rig: Option<Box<crate::wisp::Rig>>,
    /// A Wisp's (`wisp::is`): it casts no shadow, neither its blob shadow
    /// (`shadow_casters`) nor any of its models into the shadow maps
    /// (`set_casts`).
    wisp: bool,
    /// A pet in a zone's prop (`petart`): its moving parts, the wheels and
    /// the arm, its model made skinned by them; none for every other.
    prop: Option<crate::petart::Rig>,
    /// Dressed as a player's character (`dressed_as_player`: a player's, or a
    /// server's mercenary's): a merc told after it was made is made anew.
    player: bool,
    /// Feet on Slopes' fit of its legs to the ground (`feet`).
    plant: crate::feet::Plant,
}

impl Puppet {
    /// Every model of it casts into Sun Shadows' and Light Shadows' maps
    /// (`render::GpuModel::casts`) but a Wisp's (`wisp`): its body (the armour
    /// alone), what it holds, its helm, the wisp and its cape. Set as each is
    /// made: the puppet, its items attached again, its cape put on.
    fn set_casts(&mut self) {
        let casts = !self.wisp;
        self.gpu.casts = casts;
        for (_, a) in &mut self.attached {
            a.casts = casts;
        }
        if let Some((_, Some(c))) = &mut self.cape {
            c.casts = casts;
        }
    }
}

/// An entity's actor in the walker's collision world (`VIEntity::m_actor`):
/// whose it is, the actor, and the model (in its art) its sprite was made
/// from.
#[derive(Clone, Copy, Debug, PartialEq)]
struct EntityActor {
    id: u32,
    actor: usize,
    model: u32,
    era: esf::Era,
}

/// What an entity's actor is to be this frame (`place_actor`).
struct ActorAt {
    id: u32,
    model: u32,
    era: esf::Era,
    at: Vect3<Ee>,
    hpr: Vect3<Ee>,
    scale: F<Ee>,
    dead: bool,
}

/// `VICSprite::NameColors`.
const NAME_COLORS: [[f32; 4]; 3] = [[212.0 / 255.0, 192.0 / 255.0, 111.0 / 255.0, 1.0], [100.0 / 255.0, 175.0 / 255.0, 220.0 / 255.0, 1.0], [90.0 / 255.0, 1.0, 80.0 / 255.0, 1.0]];

/// A mercenary's name (a GM's petition 1488, 2026-11-11: "Change
/// mercenary name colors to match that of pets, with a slight reddish tint"):
/// `NAME_COLORS[1]`, the pet's (100, 175, 220), with red brought up and the
/// rest down a little. A server tells which creatures are mercs
/// (`net::session::Mercs`); on any other, and for a PS2, a merc's name is the
/// pet's.
const MERC_COLOR: [f32; 4] = [155.0 / 255.0, 165.0 / 255.0, 210.0 / 255.0, 1.0];

/// A name plate to draw: where, in what colour, what, a line under it (a
/// merc's "<Hirer's Mercenary>": `mercplay`), and a quest mark over it (the
/// server's, `net::headmarks`: `TAKE` "!", `STEP` "?").
pub struct Plate {
    pub at: [f32; 3],
    pub color: [f32; 4],
    pub name: String,
    pub tag: Option<String>,
    pub mark: Option<u8>,
    /// Debuff Icons (petition 2997): the player's harmful effects on the
    /// creature the server sent, each its icon and ms left (`NO_END` for no
    /// end), drawn small under the plate (`debuff_quads`); none for most.
    pub debuffs: Vec<(u32, u32)>,
}

/// A quest mark's colour (a GM's petition 1813: "yellow ! and ?").
const MARK_COLOR: [f32; 4] = [1.0, 0.86, 0.1, 1.0];

/// A quest mark's size against its name's at `MARK_NEAR` from the camera.
const MARK_SIZE: f32 = 1.75;

/// Where a quest mark is drawn at `MARK_SIZE`: nearer it is larger, farther
/// smaller, within `MARK_SCALE`.
const MARK_NEAR: f32 = 10.0;
const MARK_SCALE: (f32, f32) = (0.7, 1.4);

/// A quest mark's size at clip depth `w` (the distance from the camera).
fn mark_size(w: f32) -> f32 {
    MARK_SIZE * (MARK_NEAR / w.max(1e-3)).clamp(MARK_SCALE.0, MARK_SCALE.1)
}

/// Out of the world, nothing the server turned off stays off
/// (`settings::qol`): the pregame's Extended, and the next server until it
/// says, have every addition.
impl Drop for Play {
    fn drop(&mut self) {
        crate::settings::qol::set_off(0);
    }
}

pub struct FrameTimings {
    pub packets: f64,
    pub creatures: f64,
}

pub struct Play {
    pub session: Session,
    pub player: Player,
    /// The MemoryDump's whole content (inventory, abilities, ...).
    pub dump: Box<net::dump::MemoryDump>,
    pub entities: Entities,
    /// The entity slots and view distance last told the server
    /// (`agree_entity_view`).
    view_sent: Option<(usize, u16)>,
    /// `m_p07570`: when the last 0x40 went, on the game's clock
    /// (`Session::timer`); -1 none yet (`Connect`'s).
    last_send: i64,
    /// The last 0x40 sent stood on a floor, out of any liquid, since the
    /// server last moved the player (the client's own: a jump begins only
    /// after one, `controls::Client::stood_sent`).
    stood_sent: bool,
    /// Where the walk last put the player, as the last 0x40 said (a bug
    /// report's note: `bug_note`).
    last_pos: [f32; 3],
    /// `m_p07578`: the 0x40's interval in the game's clock's ticks (983.04
    /// a second): 100 (101.7 ms), or what 0x07B2 sets. The PS2 keeps it for
    /// the program's run; here a login starts at 100 again (no server we
    /// know sends 0x07B2: none in the reference server's captures, none in
    /// go-eqoa-server).
    send_interval: u32,
    puppets: Vec<Option<Puppet>>,
    /// The sounds the client asked for this frame (`PlaySound`, `PlayCue`).
    pub cues: Vec<crate::sound::Cue>,
    /// `m_abilities`, by id (the map's key, `m_p00`), and the list's token
    /// (`m_p2BB60`) that 0x0032 echoes.
    pub abilities: std::collections::BTreeMap<i64, net::dump::Ability>,
    ability_token: u32,
    /// S2's record of the pad, which 0x0032 carries on a server whose patch
    /// has it (`s2::Presses`: the reference server's live S2)
    presses: crate::s2::Presses,
    /// The HUD's quick menus.
    pub hud_menus: crate::hudmenu::HudMenus,
    pc_gems: spellgems::SpellGems,
    /// The quick bars' auto slots and auto targeting (`autocast`, `autoplay`).
    pub autocast: crate::autocast::AutoCast,
    /// Quick-chat lines on the bars' slots, and one held for a slot
    /// (`macrogems`, `macroplay`).
    pub macro_gems: crate::macrogems::MacroGems,
    item_quickbar: crate::itemquickbar::ItemQuickbar,
    /// A 0x0033 for a slot past the game's ten (the Extended page's Ability
    /// Bars) waiting for its 0x00B4: (display index, slot, the session's
    /// clock when it was sent, in ms). A server that keeps only the game's slots
    /// (the reference server, measured 2026-10-23: slots 10 and 13 dropped, slot 3
    /// answered) never answers it, and the player is told (`slot_unanswered`).
    slot_asked: Option<(i64, i64, i64)>,
    /// The live client's weapon sets, kept by a server that sends them
    /// (0x0021; `gear`): with them the HUD and the item menu are SOE's final
    /// layout.
    pub gear: crate::gear::Gear,
    /// What the server's messages asked of the atmosphere this frame, in
    /// their order (`Atmos`), for `weather::Weather::take`.
    pub weather: Vec<Atmos>,
    /// A server's regional weather (0x7E94, `weather_zones`; board entry
    /// #1550): its zones on `regional_clock`'s ms, and `/weatherpreview`'s
    pub regional: crate::weather_zones::Zones,
    pub cinder_pool: Option<crate::cinderpool::Pool>,
    regional_clock: web_time::Instant,
    /// the last retail weather byte the server sent (a preview's end puts
    /// it back)
    retail_weather: u8,
    /// the storms' fog this frame (near, far), which the name plates fade
    /// across (`labels`); set by the frame's caller (`viewer`)
    pub weather_fog: Option<(f32, f32, f32)>,
    /// Each creature's `m_walk`, made with it (`CreateEntity`: `Init` at the
    /// origin), keyed by the entity's id.
    walks: Vec<Option<(u32, WalkControl<Ee>)>>,
    /// Each player in the air on a server with jumps (`jump::aloft`), by slot:
    /// its speed up (+) or down, its update's and then carried under the walk's
    /// gravity between updates (`jump::extrapolate_move`).
    aloft_vy: Vec<Option<F<Ee>>>,
    /// Each player's jump as drawn, by slot (`jump::Air`): its fall in by the
    /// top of its arc, its landing played once it comes down.
    airs: Vec<crate::jump::Air>,
    /// Each slot's creature carried by a flying vehicle (`carried_by`): the
    /// sleigh's team, Santa at the reins, its riders. Carried along their
    /// velocity like the vehicle, never stood on a floor.
    carried: Vec<bool>,
    /// Each carried slot's last updates (`CarrySample`), drawn `CARRY_DELAY`
    /// behind the newest along a curve through them (`carry_at`).
    carry_buf: Vec<std::collections::VecDeque<CarrySample>>,
    /// Each entity's actor in the walker's collision world (`m_actor`), by
    /// slot (`place_actors`), and the player's own (`place_self_actor`): what
    /// a walk stops at. The scene they are in (`World::serial`), and the
    /// ignore list changed since the last frame (`Msg1003Done`).
    actors: Vec<Option<EntityActor>>,
    self_actor: Option<EntityActor>,
    actors_in: u64,
    refresh_collision: bool,
    /// Each slot's actor made to pass through as a pet's (Pets Pass Through,
    /// ticket 1977), as last set (`place_actors`).
    actor_passes: Vec<bool>,
    /// Same Shortcuts on Every Character (ticket 1987): the world entry's
    /// quick-chat menus in, and the account's given to them since
    /// (`sync_shortcuts`).
    shortcuts: (bool, bool),
    /// The player's model as the server last named it on its channel.
    pub self_model: Option<u32>,
    /// The player dressed as its own channel says (look, items, helm),
    /// placed with the walker's pose.
    self_puppet: Option<Puppet>,
    /// `UpdateGame`'s `SetActorVisibility` for the player's own actor, false
    /// in first person (`self_visibility`).
    self_shown: bool,
    /// `m_p00088`: the follow camera is inside the player's head.
    pub cam_inside: bool,
    /// A world change's camera for the walker built again in the new world
    /// (`world_entered`): the style, and for a warp the preset it had (the
    /// game's one walk camera keeps its mode, pitch and distance through
    /// `Respawn`; `Msg000D` sets the saved style again).
    cam_carry: Option<(i32, Option<crate::camstyle::Preset>)>,
    /// The chat log, newest last (`VIWndGame::AddText`'s lines).
    pub chat: std::collections::VecDeque<(String, [f32; 4])>,
    /// A line being typed, when chat is open.
    pub typing: Option<String>,
    /// `m_target`: the selected entity's id, or u32::MAX.
    pub target: u32,
    /// `m_autoAttack`: held while the attack button is (the 0x40 carries it).
    pub auto_attack: bool,
    /// `m_p071E8`: when the next 0x000F may go out, and the next swing;
    /// after a swap it follows the server's rounds (`attackclock`).
    attack: crate::attackclock::AttackClock,
    /// `m_p071F0`: when the last swing landed in reach.
    pub swung: u32,
    /// `m_p00074`: autorun (`ToggleP74`: L3, or X on the PS2's keyboard).
    pub autorun: bool,
    /// `m_p00078`: following (`ToggleFollow`), the group member `m_p0007C`.
    following: bool,
    follow_id: u32,
    /// `m_p2BB40` .. `m_p2BB48`: the player's own cast (`CastingCombat`),
    /// on `m_p07568`, VITimer's ticks (`Session::timer`), to which the
    /// console adds the cast's time as it comes; the walk walks through it
    /// (`cast_window`, `casting`).
    cast_window: (i64, i64),
    /// `m_p06DC8`: 0x00FC's byte, the player held in place.
    rooted: bool,
    /// The server's ride (`ride`): the vehicle whose deck the walker is kept
    /// on, no fall and no walk of its own, until it says off.
    ride: Option<crate::ride::Ride>,
    /// `m_p06DC0` and `m_p06DC4`: movement and the camera allowed
    /// (`ApplyRaceCamera` takes both away while the start menu frames the
    /// character, `ApplyDefaultCamera` gives them back; the manual camera's
    /// `UpdateMode` 38 too, `Refresh` gives them back).
    locks: (bool, bool),
    /// `VIWndGame`'s `m_p03C` and `m_p040`: L1 or R1 pressed in play, and
    /// when (the session's clock); still held 300 ms on with nothing else
    /// up, the manual camera begins (`manual_frame`).
    aim_hold: bool,
    aim_at: u32,
    /// The manual camera begun and not ended by `ResetView` (the client's:
    /// `manual_frame` ends what a window's `SetMode` left behind).
    manual_on: bool,
    /// `DrawReticle`'s static `s_reticleAlpha`: 1 as the target changes,
    /// then 0.05 less a frame of the game's, down to 0.5.
    reticle_alpha: F<Ee>,
    /// `m_p50318`: the pad's mode last frame (1 a DualShock read).
    pad_mode: i32,
    /// `CycleTarget`'s static `lastGroup`.
    last_group: bool,
    /// `gKeyboardAttached`, as the host can know it: the last key came from a
    /// keyboard, not a pad or the touch screen. With the options' Soft
    /// Keyboard on (`compact`) it gives the edit boxes their compact face.
    pub keyboard: bool,
    /// The last input was a finger on the touch screen (`point`): the
    /// Stacked Spell Bars give way to the carousel, whose taps a finger plays
    /// with. A key or a pad's button since clears it (petition 2448).
    pub touched: bool,
    /// The pad's motors as `Rumble` asked (motor, level, ms), for the
    /// viewer's pad to take.
    pub rumbles: Vec<(u8, u8, i32)>,
    /// The stat channel (0x42).
    pub stats: net::dump::Stats,
    /// The active effects (state channel 0x43), `VIWndInfluence`'s icons.
    pub effects: net::dump::Effects,
    /// The floating damage numbers (`m_p4FD28`).
    damage: crate::damage::Damage,
    /// The selection rings round the target (`TrackTarget`).
    rings: crate::rings::Rings,
    /// The player's actor position and its slot 4 this frame, while it is
    /// drawn.
    self_at: Option<([f32; 3], Option<[f32; 3]>)>,
    /// The game's words (WORDS.TXT), for the lines the client writes itself.
    pub words: Option<vi::strtab::StringTable>,
    /// TEXTURES.TXT, the HUD's texture names, until SUPPORT's atlas comes
    /// (`take_modules`).
    pub ui_textures: Option<vi::strtab::StringTable>,
    /// What the HUD is built from once the viewer has a device
    /// (`attach_ui`): SUPPORT's atlas and TEXTURES.TXT.
    ui_data: Option<(Vec<vi::ui::UiTexEntry>, vi::strtab::StringTable)>,
    /// The HUD's surfaces and fonts, uploaded while the atlas is awaited.
    ui_assets: Option<crate::ui::UiAssets>,
    /// The art the HUD's layer was made in, and the textures
    /// (`texpack::generation`) it was made with (`attach_ui`).
    ui_art: Option<(esf::Era, u64)>,
    /// CLIENT's and SUPPORT's images taken up (`take_modules`).
    modules_taken: [bool; 2],
    /// The HUD, once the viewer has a device (`attach_ui`): `VIUI`, the
    /// layer's assets, `VIWndGame`.
    pub hud: Option<(crate::ui::Vui, crate::ui::UiAssets, crate::hud::Hud)>,
    /// `m_targetInfoValid` / `m_targetDisposition`, from 0x0010.
    pub target_info: Option<u8>,
    /// 0x0010's title and guild (`m_p4FCA8`, `m_p4FC28`).
    target_title: String,
    target_guild: String,
    /// `m_p678`: the target's info window wanted (Q held on a player).
    pub info_up: bool,
    /// A server's own (go-eqoa-server's `world.mob_info`, `net::session::OP_MOB_INFO`):
    /// the last monster it said has nothing to say, by the id this client knows
    /// it by, its level and name, for the info window as a pet's; `talk_held`,
    /// a talk (0x0004) pressed and not yet let go, which keeps the window up
    /// while held; and `mob_shown_at`, when the answer came (the session's
    /// clock), the window up for [`MOB_INFO_MS`] from then however short the
    /// press was.
    /// (layout 2, entry 680: the lines under its level, the player's own
    /// merc's `/merc` commands)
    mob_info: Option<(u32, u8, String, Vec<String>)>,
    talk_held: bool,
    mob_shown_at: Option<u32>,
    /// `m_petId` and `m_petName` (filled from the entity once it is seen).
    pet_id: u32,
    pet_name: String,
    info_window: vi::ui::Window,
    /// Chat lines waiting for the chat box, with when they came, their item
    /// links (`itemlink`), their speaker, and whether the line is for the box
    /// the player is looking at rather than its kind's tab (`add_chat_here`).
    chat_pending: Vec<(String, [f32; 4], u32, Vec<net::itemlink::ChatLink>, Option<(u16, u16)>, bool)>,
    /// Item links (`itemlink`): the windows open; the chat line kept with its
    /// links (cancelled with a link in it: until it is sent or emptied); the
    /// events read this frame counted, and the links of the line the next one
    /// carries (`Event::ChatLinks`, by the event it came as); Shift held (a
    /// click on an item links it).
    pub links: crate::itemlink::Links,
    /// A creature's details and loot chart (`mobwnd`, Heirloom petition 3163):
    /// the window open, on a server that offered them.
    pub mobwnd: crate::mobwnd::MobWnd,
    /// The buff window (`buffwnd`, petition 1761): its light, its d-pad, where
    /// it drew.
    pub buffs: crate::buffwnd::BuffWnd,
    link_draft: Option<(Vec<u16>, Vec<crate::editbox::TextLink>)>,
    event_no: u64,
    next_links: Option<(u64, Vec<net::itemlink::ChatLink>)>,
    pub shift: bool,
    /// The chat box (`VIWndChat`), with the HUD.
    wnd_chat: Option<crate::chat::WndChat>,
    /// When the HUD was last drawn (its frame time).
    hud_last: i64,
    /// `m_p382E4`: the chat channel plain text goes to (0 say, 2 group,
    /// 3 shout, 4 guild).
    pub channel: u8,
    /// `m_p4F0B8`: who last sent a tell.
    pub reply_name: String,
    /// `VIWndGame::m_mode`: 0 playing, 2 the edit box, 7 a dialog's
    /// answers, 9 a dialog showing, 13 the start menu, 14 a message box,
    /// 12 the trainer, 22 the quest journal, 40 Class Mastery, 41 factions, 35 the who list.
    pub mode: i32,
    /// `m_dialogs`: dialogs waiting while another mode is up (at most 11).
    dialogs: std::collections::VecDeque<Vec<u16>>,
    /// `VIWndPrivChat`: the dialog box.
    priv_chat: crate::dialog::PrivChat,
    /// `VIWndResponse`: a dialog's answers.
    response: crate::dialog::Response,
    /// `m_dialog` / `m_p2EBFC`: an option box waiting while another mode is up.
    pending_box: Option<crate::dialog::DialogBox>,
    /// A move into another world, for the viewer to load: the world file,
    /// and where and how the walk begins there.
    world_change: Option<(String, Spawn)>,
    /// 0x00B2's tokens not answered yet, oldest first: the move's `Respawn`
    /// is not done (another world or the zones round the arrival still to
    /// come), and no 0x40 goes out meanwhile (`arrived`).
    arrival: Vec<u32>,
    /// The group and the invitations.
    pub group: crate::group::Group,
    /// The DPS meter's fights (`dpsmeter`), from a server that keeps one.
    pub meter: crate::dpsmeter::Meter,
    /// A server's mercenaries' entry in the start menu (`mercplay`).
    merc: mercplay::MercPlay,
    /// the dyers' colour picker and its preview (`dyeplay`)
    dyepick: dyeplay::DyePlay,
    /// The Stat Window as last drawn (`statwnd`, `statplay`), for a pointer.
    stat_panel: Option<crate::statwnd::Panel>,
    /// The focus target (`focus`, Heirloom petition 3038): none until Set Focus.
    focus: Option<crate::focus::Focus>,
    /// Freecam as play last saw it (`freecam`): a change, by the key,
    /// `/freecam` or of itself, is said in the chat (`freecam_said`).
    freecam_seen: bool,
    /// The key that leaves Freecam, as it came on: its notice's.
    freecam_key: Option<String>,
    /// Mouseover Casting (petition 2960): where the mouse is over the window
    /// (none off it) and the last frame's view and window size, so a cast
    /// can name the friend under it (`mouseover_target`).
    pub pointer: Option<(f64, f64)>,
    pub pointer_view: Option<(glam::Mat4, (u32, u32))>,
    /// Coach Talk on Arrival (Heirloom petition 3091): a coach's ride under
    /// way, until when the coachman where it sets down is looked for and
    /// talked to, and the coachman who sent it (`coach_talk_frame`).
    coach_talk: Option<(i64, u32)>,
    /// The player's own name node this frame, where Own Name Plate is drawn
    /// (petition 3081): none without a body.
    self_name_at: Option<[f32; 3]>,
    /// First Person Body's eye this frame (`fp_body_eye`): the player's
    /// body drawn in first person and the eye at its face; none otherwise.
    fp_body_eye: Option<glam::Vec3>,
    /// Whether that body fitted the eye when it was last said in the log
    /// (`self_visibility`); none outside first person or without one.
    fp_body_said: Option<bool>,
    /// `VIWndMBox` (mode 14).
    mbox: crate::dialog::MBox,
    /// The player's death camera (`m_pC1B0`) and the screen's fade; the
    /// actors whose spells a death ends, for the next spell frame.
    death: Option<crate::death::DeathCam>,
    fade: crate::death::Fade,
    dead_casters: Vec<i32>,
    /// When the death camera last stepped, and the eye it left, which the
    /// frames between the game's keep (`DeathCamera` swings by a step a
    /// frame of the game's).
    death_ms: i64,
    death_eye: Option<(Vect3<Ee>, Vect3<Ee>)>,
    /// The camera: the race cameras (CLIENT's, when its image was read), the
    /// preset the start menu's framing put aside (`m_camPreset`) and the
    /// style's (`m_camSaved`), whether the world was entered (`m_p2BD50`),
    /// and whether a preset was saved, and what the start menu has asked of
    /// it since, in the order asked (`OpenStartMenu`'s ApplyRaceCamera: true;
    /// `CloseStartMenu`'s ApplyDefaultCamera: false), done with the next
    /// frame (`start_menu_camera`), or at once by a message that moves the
    /// camera after it (`set_mode_0`).
    pub race_cams: Option<[Vec<crate::camstyle::RaceCamera>; 2]>,
    /// The personal light (`SetPersonalLight(actor, 20, (1, 0.69, 0.36))`).
    pub light: vi::tod::PersonalLight<vi::fpu::Ee>,
    cam_preset: crate::camstyle::Preset,
    cam_saved: crate::camstyle::Preset,
    cam_entered: bool,
    race_framed: bool,
    race_frame_due: Vec<bool>,
    /// The weapon trails (`VITrailFx`'s pool) and this frame's strips.
    trails: vi::trail::Trails<Ee>,
    pub trail_strips: Vec<render::billboard::Strips>,
    /// The start menu (mode 13), when CLIENT's image gave its menus.
    pub start: Option<crate::startmenu::StartData>,
    /// `m_p2EC28`: Quit answered yes; the viewer leaves.
    pub quit: bool,
    /// Entered from the game's own boot (`pregame`): a logout or a lost
    /// connection goes back to it in the window (the server list, or the
    /// disconnect's notice), not to a page's login card.
    pub booted: bool,
    /// `m_p4F0E8`: the server ended the connection, with CLIENT's reason
    /// (`net::session::disconnect_word`); the viewer leaves, and a page
    /// shows the reason on its login screen.
    pub disconnected: Option<i32>,
    /// The player's Hardcore character fell (go-eqoa-server's 0x7EB2,
    /// `net::hardcore`): its words drawn over the death's black until the server
    /// ends the connection (0x0777, `msg_0777`).
    hc_fall: Option<net::hardcore::FallNotice>,
    /// Start-menu work waiting for the HUD's raster (the font): an open
    /// (with its reset) and keys (code, down).
    start_open: Option<bool>,
    /// `VIWndSpellBook` (mode 5): the book, whether it waits to be opened
    /// (with the HUD's raster), and its keys.
    pub book: crate::spellbook::SpellBook,
    book_open: bool,
    book_keys: Vec<(i32, bool)>,
    start_keys: Vec<(i32, bool)>,
    /// The start menu's item menu (`VIWndItemMenu`).
    items: crate::itemmenu::ItemMenu,
    /// `m_p13B90`: a destroy (0x003C) is waiting for the server's answer.
    waiting: bool,
    /// An emote's action for the player's own walker.
    emote: Option<i32>,
    /// The who list (mode 35): its data, its window, keys waiting for the
    /// raster, and a tell's addressee while the edit box is up for it.
    who: crate::wholist::Who,
    who_wnd: crate::wholist::WhoList,
    who_open: bool,
    /// the who window shows a server's player search (`playersearch`), when
    /// the patch's own window cannot be read
    search_mode: bool,
    /// a server's player search in the patch's own window (`searchwnd`),
    /// over play
    search: crate::searchwnd::Search,
    who_keys: Vec<(i32, bool)>,
    /// Tradeskills (`VIClientPart3834C`) and their windows: the recipe book
    /// (mode 6) and the experiment (mode 37); the keys and what the part said
    /// for the windows, handled with the next HUD frame.
    craft: crate::craft::Craft,
    recipe_wnd: crate::craftwnd::RecipeWnd,
    exp_wnd: crate::craftwnd::ExperimentWnd,
    craft_keys: Vec<(i32, bool)>,
    craft_outs: Vec<crate::craft::CraftOut>,
    /// The quests (`m_questTitle`) and the journal (mode 22).
    quests: crate::questlog::Quests,
    quest_log: crate::questlog::QuestLog,
    quest_open: bool,
    /// the journal was opened from the quest tracker (`Pick::Quests`): closed,
    /// it goes back to the world, not to the start menu
    quest_from_hud: bool,
    quest_keys: Vec<(i32, bool)>,
    /// The quest guide (`questguide`, the Quest Helper's): the client's own
    /// quest marks and tracker where the server sends none; whether this
    /// server offered its own in the session (then the guide stays off for
    /// good); when the guide may begin, on the session's clock
    /// (`GUIDE_WAIT_MS` into the world, so a server's offer comes first); and
    /// whether a scripted run turned it on whatever the server offers
    /// (`EQOA_QUEST_GUIDE`).
    guide: crate::questguide::Guide,
    server_quests: bool,
    guide_from: Option<u32>,
    guide_forced: bool,
    /// The stat trainer (mode 12): opened, 0x001D's refresh, keys.
    trainer: crate::trainer::Trainer,
    trainer_open: bool,
    trainer_refresh: bool,
    trainer_keys: Vec<(i32, bool)>,
    /// Class Mastery (`VIClientPart4EC58`) and its window (mode 40): opened,
    /// 0x1402s and keys, handled with the raster.
    cm: crate::classmastery::Part,
    cm_wnd: crate::classmastery::ClassMastery,
    /// when the mastery window's wait began (`classmastery::expire_wait`)
    cm_wait_since: Option<i64>,
    cm_open: bool,
    cm_msgs: Vec<Vec<u8>>,
    cm_keys: Vec<(i32, bool)>,
    /// The faction standings (`VIClientPart4F078`) and their window
    /// (mode 41).
    factions: crate::faction::Factions,
    faction_wnd: crate::faction::FactionWnd,
    faction_open: bool,
    faction_keys: Vec<(i32, bool)>,
    /// The faction followed on the HUD (`factiontrack`, petition 3216), kept
    /// by name a character, and its standing last heard (the server's
    /// tracker, or the window's page).
    faction_follow: crate::factiontrack::Followed,
    faction_heard: Option<crate::factiontrack::Heard>,
    who_tell: Option<String>,
    /// `VIGameOptions` and the Options window (mode 34); what it asked of
    /// the sound device, done in the next frame; a camera style to apply
    /// (`ApplyOptions`); the faction and loot filters as last sent
    /// (`m_p502D4`, `m_p502D8`), none since the world entry.
    pub options: crate::options::GameOptions,
    options_wnd: crate::options::WndOptions,
    sound_ops: Vec<crate::options::OptionsUp>,
    apply_camera: bool,
    filters_sent: Option<(bool, bool)>,
    /// Settings Transfer's requests under way (`acctplay`)
    acct: crate::acctsettings::Link,
    /// Ignore Shouts told the server this login (`tell_shouts`), and a shout
    /// it sent dropped since (said once in the log).
    shouts_told: bool,
    shouts_dropped: bool,
    /// Chat lines `chat_line` dropped because this connection has no self id
    /// (CLIENT's `m_selfId == -1`: no world entry on it, or the server opened a
    /// new game connection after one, `ResetWorld`), and how many times that
    /// happened in the world: said in the log and in a bug report's note,
    /// since the game drops such a line without a word (petition 1355, "i cant
    /// chat in /say").
    chat_unsent: u32,
    reopened: u32,
    /// The buddy list (VIClient's map, `VIWndBuddy`: mode 18, a request
    /// mode 17) and the ignore list (`VIClientPart38300`,
    /// `VIWndIgnoreList`: mode 26); a panel to open with the next HUD
    /// frame, and keys for whichever is up.
    buddies: crate::social::Buddies,
    buddy_wnd: crate::social::BuddyList,
    ignore: crate::social::Ignore,
    ignore_wnd: crate::social::IgnoreList,
    panel_open: bool,
    pc_windows: crate::pcwindows::Windows,
    panel_keys: Vec<(i32, bool)>,
    /// the Options window to open on its Controls page (F1 from play)
    controls_open: bool,
    /// The guild (`m_guild`), its commands and invitation (`m_p2EF24`), and
    /// `VIWndGuild` (modes 20, the invitation, and 21, the roster) with the
    /// mode it is to open in.
    pub guild: crate::guild::Guild,
    guild_cmds: crate::guild::Cmds,
    guild_wnd: crate::guild::WndGuild,
    guild_open: Option<i32>,
    guild_keys: Vec<(i32, bool)>,
    /// `VIWndEdit` (mode 2), and keys for it waiting for the raster.
    edit: crate::editbox::EditBox,
    edit_keys: Vec<(i32, bool)>,
    /// `EQOA_EDIT_TEXT`'s progress.
    pub edit_typed: usize,
    /// The spell effects (`VIScene::m_spellEffects`), loaded with the first
    /// frame; the casts heard this frame; each slot's entity as the effects
    /// last saw it; the player's own clock for its actions.
    pub spells: Option<crate::spells::Spells>,
    /// The projectiles in flight as drawn (`draw_projectiles`): per DictID
    /// its model and a GPU model for each one flying at once, kept for the
    /// next.
    projectiles: std::collections::BTreeMap<u32, (Option<esf::Model>, Vec<GpuModel>)>,
    casts: Vec<crate::spells::Cast>,
    /// The pets in a zone's prop (`petart`: a player's catapult): their rams
    /// and shots, and each prop's drawn bounds.
    petart: crate::petart::State,
    pet_tops: crate::petart::Tops,
    spell_ids: Vec<Option<u32>>,
    spell_rand: Rand,
    /// The corpse, merchant and trade windows (modes 1, 10, 15, 16).
    npcw: npcw::NpcWindows,
    /// `VIBankControl` and the bank window (`bankplay`)
    bank: bankplay::BankPlay,
    /// the gram client and the mail and tell windows (`mail.rs`)
    mail: mail::MailWindows,
    /// the blacksmith and the customer-service windows (`support`)
    support: support::SupportWindows,
    /// fishing: `VIClientPart3FC10` and its window, mode 36 (`fishplay`)
    fish: fishplay::Fishing,
    /// duels: the live client's duel part and `VIWndDuel`, modes 43 and 44
    /// (`duelplay`)
    duel: duelplay::Duel,
    /// the combat record and its window (`recordplay`)
    record: recordplay::CombatRecord,
    /// the bestiary and its window (`bestiaryplay`)
    bestiary: bestiaryplay::Bestiary,
    /// a raid's state and its loot rolls' pop-up (`raidplay`)
    raid: raidplay::RaidPlay,
    /// the GM's channel, its TEST menu and windows (`adminplay`)
    admin: adminplay::Admin,
    /// the live client's group search, mode 42 (`liveplay`)
    live: liveplay::LivePlay,
    /// The button glyphs the last HUD frame drew, where (`pointer`).
    glyphs: crate::pointer::Glyphs,
    /// The scroll bars the last frame's windows drew, and the knob of one the
    /// pointer holds (`scrollbar`).
    bars: Vec<vi::ui::VBar>,
    bar_follow: Option<crate::scrollbar::Follow>,
    /// The wheel's lines not yet turned into a window's up or down.
    wheel: f32,
    /// A pointer's keys for the window up, and the one held (`press`).
    key_queue: std::collections::VecDeque<i32>,
    held: Option<i32>,
    /// The quick-chat menus L2 opens (`VIWndMenu4`, mode 30) and the dump's
    /// sets they show.
    quick: crate::quickchat::QuickChat,
    /// A mouse press on a quick-chat choice: its direction's key, held until
    /// the button is let go (`point_press`).
    quick_held: Option<i32>,
    /// `m_alarm`: the play-time alarm.
    alarm: crate::alarm::Alarm,
    /// `EQOA_QUICK_TEXT`'s progress: the piece, the character.
    quick_typed: (usize, usize),
    /// The map (M; the client's own, `map.rs`; Extended's Map).
    pub map: crate::map::Map,
    /// The loading screen (`VIClient::LoadingProgress`, `loading.rs`): up
    /// from a move or world entry until the zones round the arrival are in.
    loading: crate::loading::Screen,
    /// `m_speed`: the run speed the server gives (the dump's, 0x00F8's and
    /// Class Mastery's), which `UpdateGame` hands the walk every frame
    /// (`control_client`).
    speed: f32,
    /// The walk's walk speed as `SetSpeed` leaves it: 3, or 0 with a run
    /// speed of 0 (InitParms' 3 until then).
    walk_speed: f32,
    /// Frames drawn, for the far characters' turns at a pose
    /// (`far_pose_every`), and how many were far the last frame.
    drawn: u32,
    far_last: u32,
}

/// Past the game's own distance (drawn only for NPC/PC Distance) a
/// character is posed every frame while no more than this many are there;
/// with more, each takes its turn (its slot's) one frame drawn in as many as
/// keeps the poses to about this many a frame, and its place every frame:
/// there it is a few pixels tall, and with two hundred in view their poses,
/// on the EE's floats, were most of a frame (measured: 16 of 25 ms). Posed
/// one frame in four however few they were, a character walking there
/// stepped at a quarter of the frame rate (F3 20261024-065253: Desert
/// Madmen, a human's LOD body, at 110 in the dawn fog).
const FAR_POSE_BUDGET: u32 = 50;

/// How long into the world the quest guide waits for a server's own quest
/// marks and tracker before making its own (`Play::guide_on`): go-eqoa-server
/// offers them at once, with the world entry's first replies.
const GUIDE_WAIT_MS: u32 = 3000;

/// How long a monster's name and level stay in the target's info window from
/// the server's answer to a press of □ or Q (`Play::mob_info_shown`): a tap is
/// let go before the answer comes, and a GM's petition 1459 asks for
/// a press; held longer, the window stays while held.
pub const MOB_INFO_MS: u32 = 3000;

/// The colour a 0x00DB's number is drawn in, from what follows its body
/// (`rest`): a server's patch's three bytes when it colours them (`patch`:
/// the reference server's S2, `s2::Rules::damage_rgb`, read as ever, and nothing else
/// then), else its tag's row's (`numcolor::rgb`, with the rows `choices`) when
/// the server offered tags (`tags`); none, the game's own colour.
fn number_rgb(patch: bool, rest: &[u8], tags: bool, choices: &[crate::numcolor::Choice; crate::numcolor::ROWS]) -> Option<[u8; 3]> {
    if patch {
        return (rest.len() >= 3).then(|| [rest[0], rest[1], rest[2]]);
    }
    crate::numcolor::rgb(net::session::number_tag(rest, tags), choices)
}

/// A friendly NPC's role as the minimap's tooltip says it under its name:
/// "Spell Merchant (Wizard)" with the class the server named, else the role.
fn mini_role_line(r: crate::minimapcolor::Role, spell_class: Option<u8>) -> String {
    match (r, spell_class.and_then(crate::minimapcolor::class_name)) {
        (crate::minimapcolor::Role::Spells, Some(class)) => format!("{} ({class})", r.label()),
        _ => r.label().to_string(),
    }
}

/// A coachman's name, as go-eqoa-server's `IsCoachman` reads it.
fn is_coachman(name: &str) -> bool {
    name.starts_with("Coachman ") || name.starts_with("Coachwoman ")
}

/// How long after a coach's ride Coach Talk on Arrival looks for the coachman
/// (the world's load and his entity's coming into view), and how near the
/// player he stands (a coach sets its rider down 5 in front of him).
const COACH_TALK_MS: i64 = 20_000;
const COACH_TALK_REACH: f32 = 12.0;

/// The coachman nearest `at` within `COACH_TALK_REACH` (x, z and y), alive,
/// not `from` (the one the ride left).
fn coachman_near(entities: &Entities, at: [f32; 3], from: u32) -> Option<u32> {
    entities
        .slots
        .iter()
        .flatten()
        .filter(|e| e.id != from && e.p18 & 2 == 0 && e.creature.as_ref().is_some_and(|c| is_coachman(&c.name)))
        .map(|e| (e.id, (0..3).map(|i| (e.pos[i] - at[i]).powi(2)).sum::<f32>().sqrt()))
        .filter(|(_, d)| *d <= COACH_TALK_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// The quest marks for the map and the minimap: the guide's while it is on
/// (`guide_on`), else the server's while it offers them, none of either with
/// Quest Markers off; `None` (no Quests button) with neither, or with the
/// Quest Helper off. Of the fields, not of `Play`, so the map borrows beside
/// it.
fn quest_marks_of<'a>(session: &'a Session, guide: &'a crate::questguide::Guide, guide_on: bool) -> Option<&'a [net::session::QuestMark]> {
    if !crate::settings::quest_helper() {
        return None;
    }
    let on = crate::settings::quest_markers();
    if guide_on {
        Some(if on { &guide.estimate.marks[..] } else { &[] })
    } else {
        session.quest_marks_offer.then_some(if on { &session.quest_marks[..] } else { &[] })
    }
}

/// How many frames drawn a far character waits between poses with `far` of
/// them in view: every frame up to `FAR_POSE_BUDGET`, then about that many
/// poses a frame.
/// Movement and the camera as `VIWndGame::UpdateMode` leaves them in
/// `mode` (`m_p06DC0`, `m_p06DC4`): it holds both first (`SetP06DC0(0, 0)`)
/// and lets them go only in play (0), the edit box (2), a tell (28) and a
/// reply (29), and the chat box's history (33: R2's `SetP06DC0(1, 1)` after
/// it); fishing (36) lets the camera go (`SetP06DC0(0, 1)`). The quick chat
/// (30) and the start menu (13) are opened from play without an
/// `UpdateMode`, so they keep play's (the start menu's framing holds both
/// itself: `ApplyRaceCamera`). Every other window (an NPC's words, a dialog,
/// a prompt, the corpse, a merchant, the bank, the trainer, what the start
/// menu opens, the manual camera) holds the player and the camera where they
/// are until it closes (F3 20261025-045748).
pub fn mode_locks(mode: i32) -> (bool, bool) {
    match mode {
        0 | 2 | 28 | 29 | 33 | 30 | 13 => (true, true),
        36 => (false, true),
        _ => (false, false),
    }
}

/// `CastingCombat`'s cast window (`m_p2BB40`, `m_p2BB48`, longs, 0 at the
/// world's entry and at a death): a cast of the player's own of `time` ms
/// at `now` begins it, its end this cast's or a later one still running,
/// compared as the console compares longs. It was ported as wrapping u32
/// differences, which agree with that only within 2^31 of each other: from
/// 2026-10-28 00:54 UTC, the session's clock past 2^31 (`net::session::
/// clock_base`), the first cast measured its end against the window's 0 the
/// wrong way and kept 0, and the window never closed: walking only, no run,
/// until the next login (a player's report, the same morning).
fn cast_window(old: (i64, i64), now: i64, time: i32) -> (i64, i64) {
    let mut end = i64::from(time) + now;
    if end < old.1 {
        end = old.1;
    }
    (now, end)
}

/// Whether `now` is in the cast window: `UpdateGame`'s `!(now < m_p2BB40) &&
/// now < m_p2BB48`, through which the walk walks.
fn casting(w: (i64, i64), now: i64) -> bool {
    !(now < w.0) && now < w.1
}

/// The personal light `light` stepped at `now` and `hour` (`rain`,
/// `outdoors`, overcast: the weather's, `vi::tod::PersonalLight::step`), as
/// Personal Light (`ClientOptions::personal_light`) lets it be lit: stepped
/// either way, so its radius ramps on as the game's and it comes back as it
/// would be, but none while `on` is false. The view's `point` is the one
/// place every lighting takes it from (the PS2's uniform, Dynamic Lighting's
/// list and Light Shadows, Traced Light's: `render::lit::listed`), and it is
/// only the player's own: no other player's character has one.
type Fe = vi::fpu::F<vi::fpu::Ee>;
fn personal_point(light: &mut vi::tod::PersonalLight<vi::fpu::Ee>, now: i64, hour: f32, (rain, outdoors, o): (Fe, Fe, Fe), on: bool) -> Option<(glam::Vec3, f32, glam::Vec3)> {
    let (at, r, c) = light.step(now, vi::fpu::F::new(hour), rain, outdoors, o)?;
    on.then(|| (glam::Vec3::new(at.x.0, at.y.0, at.z.0), r.0, glam::Vec3::new(c[0].0, c[1].0, c[2].0)))
}

#[cfg(test)]
mod personal_light_tests {
    use super::personal_point;
    use render::lit::{Lights, PERSONAL_KEY, PointLight, listed};
    use vi::fpu::F;

    /// Personal Light: at night the light ramps to its full 20 and is the
    /// first of the frame's list (`render::lit::listed`, which the PS2's
    /// uniform, Dynamic Lighting and Traced Light all take), a fire beside
    /// it; Off, none: the list holds the fire alone, and the light is still
    /// stepped, so On again it is back at once, as it would be. By day it
    /// goes either way (the control).
    #[test]
    fn personal_light_off_leaves_it_out_of_the_frames_lights() {
        let fire = PointLight { at: glam::Vec3::new(10.0, 0.0, 0.0), range: 26.0, color: glam::Vec3::new(1.0, 0.5, 0.2), fixed: true, ..Default::default() };
        let others = Lights::new(&[fire]);
        let dry = (F::ZERO, F::ONE, F::ZERO);
        let mut light = vi::tod::PersonalLight::default();
        light.at = vi::vect::Vect3::new(F::new(1.0), F::new(3.0), F::new(2.0));
        assert!(personal_point(&mut light, 0, 22.0, dry, true).is_none(), "radius 0 at the start");
        let on = personal_point(&mut light, 10_000, 22.0, dry, true).expect("on: the light by night");
        assert_eq!((on.0, on.1), (glam::Vec3::new(1.0, 3.0, 2.0), 20.0), "3 over the player, its full 20");
        let l = listed(Some(on), &others);
        assert_eq!((l.len(), l.as_slice()[0].key, l.as_slice()[1]), (2, PERSONAL_KEY, fire), "on: the personal light first, the fire kept");
        let off = personal_point(&mut light, 20_000, 22.0, dry, false);
        assert!(off.is_none(), "off: no light");
        assert_eq!(listed(off, &others).as_slice(), &[fire], "off: the fire alone");
        assert_eq!(light.radius, F::new(20.0), "still stepped while off");
        assert_eq!(personal_point(&mut light, 20_033, 22.0, dry, true).map(|p| p.1), Some(20.0), "on again: back at once, at full");
        // the control: by day it shrinks away, on or off
        let mut day = light;
        assert!(personal_point(&mut day, 40_000, 12.0, dry, true).is_none(), "day: none, on");
        assert!(personal_point(&mut light, 40_000, 12.0, dry, false).is_none(), "day: none, off");
    }
}

fn far_pose_every(far: u32) -> u32 {
    far.div_ceil(FAR_POSE_BUDGET).max(1)
}

/// `gWorldInfo`'s paths on the Frontiers disc, by world index (CLIENT's
/// table names six; a server's S2 can add more, which are not read here).
/// What a message asks of the atmosphere, in the order the messages came: a
/// weather byte (0x00C5 faded, 0x00C7 at once), or the sky set at once for
/// where the player now stands, as `Respawn` (0x00B2) and `Msg000D` end with
/// `SetSky(m_camera, 1)`. A sky that only fades in after a port held every
/// weather change behind its 30 s (`VIAtmosphere::SetWeather` waits on a
/// change under way), and the reference server sends the weather just before each port.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Atmos {
    Weather(u8, bool),
    SkyNow,
}

pub const WORLD_FILES: [&str; 6] = ["TUNARIA.ESF", "RATHE.ESF", "ODUS.ESF", "LAVASTM.ESF", "PLANESKY.ESF", "SECRETS.ESF"];

/// The world file a login loads, as `Msg000D`'s `LoadWorld(m_player.m_world)`
/// picks it: the world table's file for the dump's world id (the server's
/// patch's table, else CLIENT's six: `s2::Rules::world_file`), unless the
/// dump says the world is not on the disc (`m_p0662C`), when its path is
/// loaded; the path too for an id past the table. A file name in capitals.
/// The login took the path alone, so a vampire standing in the reference server's
/// Sanctuary (world 7, SECRETS.ESF) logged in to Tunaria's hills (F3
/// 20261025-055704); a teleport there already went by the id.
pub fn login_world_file(player: &net::session::Player) -> String {
    let path = || player.world_path.rsplit(['\\', '/']).next().unwrap_or("tunaria.esf").to_uppercase();
    if player.world_not_on_disc {
        return path();
    }
    crate::s2::get().world_file(player.world).unwrap_or_else(path)
}

/// The size a pet in a zone's prop is drawn at (`petart`): its row's scale
/// times the pet's size.
fn pet_scale(art: &net::decor::PetArt, e: &net::entity::Entity) -> f32 {
    let base = if e.scale > 0.0 { e.scale } else { 1.0 };
    base * if art.scale > 0.0 { art.scale } else { 1.0 }
}

/// The vehicles flying now: each decoration's art moving (`decorlights::is_art`,
/// a speed over half a unit a second), its place and its velocity.
fn flying_vehicles(slots: &[Option<net::entity::Entity>]) -> Vec<([f32; 3], [f32; 3])> {
    slots
        .iter()
        .flatten()
        .filter(|e| crate::decorlights::is_art(e.model))
        .filter_map(|e| {
            let v = e.creature.as_ref()?.velocity;
            (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] > 0.25).then_some((e.pos, v))
        })
        .collect()
}

/// A creature at `pos` moving at `vel` flies with one of `movers`: within
/// [`CARRY_REACH`] of it and at its velocity, give or take a third (the team
/// turning with the sleigh ahead of it), as the server flies a tour's team,
/// host and riders as one body.
fn carried_by(movers: &[([f32; 3], [f32; 3])], pos: [f32; 3], vel: [f32; 3]) -> bool {
    movers.iter().any(|&(at, v)| {
        let d2: f32 = (0..3).map(|i| (pos[i] - at[i]).powi(2)).sum();
        let speed = (0..3).map(|i| v[i] * v[i]).sum::<f32>().sqrt();
        let off = (0..3).map(|i| (vel[i] - v[i]).powi(2)).sum::<f32>().sqrt();
        d2 < CARRY_REACH * CARRY_REACH && off <= 0.35 * speed + 0.5
    })
}

/// How far behind its newest update a carried creature is drawn (ms): a
/// little over the server's 100 ms between updates, so there is nearly always
/// an update on each side of the moment drawn.
const CARRY_DELAY: i64 = 150;

/// An update past this is a move, taken at once.
const CARRY_SNAP: f32 = 25.0;

/// One update of a carried creature: when it came (the game's ms), where,
/// its velocity and its heading.
#[derive(Clone, Copy, Debug, PartialEq)]
struct CarrySample {
    ms: i64,
    pos: [f32; 3],
    vel: [f32; 3],
    heading: f32,
}

/// Where `buf`'s creature is at `t`: between two updates on the cubic through
/// both with their velocities (Hermite: no corner at an update), the heading
/// turned the short way between theirs; past the newest, carried on along its
/// velocity; before the oldest, at the oldest. None with no update.
fn carry_at(buf: &std::collections::VecDeque<CarrySample>, t: i64) -> Option<([f32; 3], f32)> {
    let last = buf.back()?;
    if t >= last.ms {
        let dt = ((t - last.ms) as f32 * 0.001).min(1.0);
        return Some(([last.pos[0] + last.vel[0] * dt, last.pos[1] + last.vel[1] * dt, last.pos[2] + last.vel[2] * dt], last.heading));
    }
    let first = buf.front()?;
    if t <= first.ms {
        return Some((first.pos, first.heading));
    }
    let k = buf.iter().position(|b| b.ms > t)?;
    let (a, b) = (buf[k - 1], buf[k]);
    let span = (b.ms - a.ms) as f32 * 0.001;
    let u = (t - a.ms) as f32 * 0.001 / span;
    let (u2, u3) = (u * u, u * u * u);
    let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, -2.0 * u3 + 3.0 * u2, u3 - u2);
    let mut pos = [0.0; 3];
    for i in 0..3 {
        pos[i] = h00 * a.pos[i] + h10 * span * a.vel[i] + h01 * b.pos[i] + h11 * span * b.vel[i];
    }
    let mut turn = (b.heading - a.heading) % std::f32::consts::TAU;
    if turn > std::f32::consts::PI {
        turn -= std::f32::consts::TAU;
    } else if turn < -std::f32::consts::PI {
        turn += std::f32::consts::TAU;
    }
    Some((pos, a.heading + turn * u))
}

/// How far from a flying vehicle a creature at its speed is carried with it:
/// the sleigh's team runs out ahead.
const CARRY_REACH: f32 = 40.0;

#[cfg(test)]
mod carried {
    use super::*;

    /// The sleigh's team and riders fly with it; a creature standing by, or
    /// one at another speed, or far off, is not carried.
    #[test]
    fn what_flies_with_the_sleigh() {
        let movers = vec![([100.0, 80.0, 100.0], [12.0, 0.5, 0.0])];
        assert!(carried_by(&movers, [101.0, 81.5, 100.5], [12.0, 0.5, 0.0]), "Santa at the reins");
        assert!(carried_by(&movers, [125.0, 82.0, 103.0], [11.0, 1.2, 2.5]), "the team ahead, turning");
        assert!(!carried_by(&movers, [101.0, 80.0, 100.0], [0.0, 0.0, 0.0]), "one standing by");
        assert!(!carried_by(&movers, [101.0, 80.0, 100.0], [-12.0, 0.0, 0.0]), "another way");
        assert!(!carried_by(&movers, [200.0, 80.0, 100.0], [12.0, 0.5, 0.0]), "far off");
        assert!(!carried_by(&[], [101.0, 80.0, 100.0], [12.0, 0.5, 0.0]), "no vehicle flying");
    }

    /// The curve through the updates passes through each, carries on along
    /// the newest's velocity past it, and keeps a steady speed between two
    /// updates on a straight line; the heading turns the short way.
    #[test]
    fn carried_along_the_updates() {
        let mut buf = std::collections::VecDeque::new();
        assert_eq!(carry_at(&buf, 0), None);
        for k in 0..3 {
            buf.push_back(CarrySample { ms: 1000 + 100 * k, pos: [2.0 * k as f32, 50.0, 0.0], vel: [20.0, 0.0, 0.0], heading: 6.2 + 0.1 * k as f32 });
        }
        let at = |t| carry_at(&buf, t).unwrap();
        assert_eq!(at(1100).0, [2.0, 50.0, 0.0], "through each update");
        assert!((at(1150).0[0] - 3.0).abs() < 1e-4, "steady between: {:?}", at(1150));
        assert!((at(1250).0[0] - 5.0).abs() < 1e-4, "on past the newest");
        assert_eq!(at(500).0, [0.0, 50.0, 0.0], "before the oldest: there");
        // 6.4 (past 2 pi) to 0.1: a turn of -0.017 across the wrap, not -6.3 the long way round
        buf.push_back(CarrySample { ms: 1300, pos: [6.0, 50.0, 0.0], vel: [20.0, 0.0, 0.0], heading: 0.1 });
        let h = carry_at(&buf, 1250).unwrap().1;
        let want = 6.4 + (0.1 - 6.4 + std::f32::consts::TAU) / 2.0;
        assert!((h - want).abs() < 1e-4, "the short way: {h} against {want}");
    }
}

#[cfg(test)]
mod login_world {
    use super::*;

    fn player(world: i64, path: &str, not_on_disc: bool) -> net::session::Player {
        net::session::Player { world, world_path: path.into(), world_not_on_disc: not_on_disc, ..Default::default() }
    }

    /// A login goes to the world the dump's id names in the world table,
    /// whatever its path says: the reference server's patch's seventh is Secrets
    /// again. The dump's flag, or an id past the table, loads the path. The
    /// control: the path alone, as the login had it, goes to Tunaria.
    #[test]
    fn a_login_loads_its_world_by_the_id() {
        let world = |esf: &str| crate::s2::World { name: String::new(), esf: esf.into(), name_id: 0, bounds: [0; 4] };
        let mut eight: Vec<_> = WORLD_FILES.iter().map(|f| world(&format!("data\\{f}"))).collect();
        eight.push(world("data3\\Underfoot.esf"));
        eight.push(world("data3\\Secrets.esf"));
        let s2 = crate::s2::Rules { worlds: Some(eight), ..crate::s2::Rules::retail() };
        let cases = [
            (crate::s2::Rules::retail(), player(2, "data\\tunaria.esf", false), "ODUS.ESF"),
            (crate::s2::Rules::retail(), player(9, "data3\\Underfoot.esf", false), "UNDERFOOT.ESF"),
            (crate::s2::Rules::retail(), player(0, "data2\\odus.esf", true), "ODUS.ESF"),
            (s2.clone(), player(7, "data\\tunaria.esf", false), "SECRETS.ESF"),
            (s2.clone(), player(6, "data\\tunaria.esf", false), "UNDERFOOT.ESF"),
            (s2, player(0, "data\\tunaria.esf", false), "TUNARIA.ESF"),
        ];
        let by_path = |p: &net::session::Player| p.world_path.rsplit(['\\', '/']).next().unwrap_or("tunaria.esf").to_uppercase();
        let mut control_fails = false;
        for (rules, p, want) in cases {
            assert_eq!(crate::s2::with_rules(rules, || login_world_file(&p)), want, "world {} by {:?}", p.world, p.world_path);
            control_fails |= by_path(&p) != want;
        }
        assert!(control_fails, "the path alone must miss one");
    }
}

/// How long after an attack ability is sent its lockout may come and start
/// the auto-attack (Attack With Abilities, petition 3015).
const ABILITY_ATTACK_WAIT_MS: u32 = 3000;

/// 0x0032's byte after the target with Auto Weapon Swap on (`send_0032`), bit
/// 0: go-eqoa-server's `useSkillAutoSwap`.
const AUTO_WEAPON_SWAP: u8 = 1;

/// Whether ability `a` starts the auto-attack with Attack With Abilities on
/// (petition 3015): one cast at a target that harms it (`autocast::guess`'s
/// Attack: a nuke, a strike, a taunt), or a melee art named so (a kick, a
/// bash, a taunt; a strike the guess could not place), never one it took
/// for a heal or a pet. Never a
/// heal, a buff, the pet's, the group's or the player's own.
pub fn starts_attack(a: &net::dump::Ability) -> bool {
    if a.scope != 1 {
        return false;
    }
    // a melee art's name ("Shield Bash" reads as a buff by its words)
    let n = a.name.to_lowercase();
    let art = ["kick", "bash", "taunt", "slam", "backstab", "punch"].iter().any(|w| n.contains(w));
    match crate::autocast::guess(a) {
        Some(crate::autocast::Kind::Attack) => true,
        Some(crate::autocast::Kind::Heal | crate::autocast::Kind::Pet) => false,
        _ => art || (n.contains("strike") && crate::autocast::guess(a).is_none()),
    }
}

impl Play {
    /// `ShowDialog` as 0x0046 calls it (`b` 1): expanded (`%p` and the icon
    /// codes), shown now when nothing else is up, else queued.
    fn show_dialog(&mut self, text: &[u16]) {
        self.show_dialog_b(text, true);
    }

    /// `ShowDialog(id, text, a, b)`: `b` is `OpenDialog`'s sound 15 when the
    /// dialog opens at once; a queued one opens with it whatever `b` was.
    fn show_dialog_b(&mut self, text: &[u16], b: bool) {
        let ctx = vi::ui::ExpandContext { player_name: self.dump.player.name.clone(), ..Default::default() };
        let buf = vi::ui::expand(text, 218, true, &ctx);
        if self.mode == 0 {
            self.open_dialog(&buf, b);
        } else if self.dialogs.len() < 11 {
            self.dialogs.push_back(buf);
        }
    }

    /// Case 0x0036: a byte, then the player's training points
    /// (`m_player.m_p40`, `ReadSigned` into an int); when they change,
    /// `QuestStage(byte, change)`: sound 7 with the byte, word 625 ("You
    /// have received more training points!") in a dialog (`b` 0), and the
    /// trainer refreshed (`VIWndGame::Msg001D`); before the dialog, the
    /// manual camera (mode 38) ended (`ResetView`).
    fn msg_0036<S: vi::scene::Scene<Ee>>(&mut self, data: &[u8], cam: &mut WalkCamera<Ee>, scene: &mut S) {
        let mut r = net::stream::Reader::new(data);
        let flag = r.u8();
        let points = r.signed() as i32 as i64;
        if r.error {
            return;
        }
        let old = self.dump.player.p40;
        self.dump.player.p40 = points;
        if points != old {
            eprintln!("play: training points {old} -> {points} (0x0036)");
            if flag != 0 {
                self.cues.push(crate::sound::Cue::Ui(7));
            }
            if self.mode == 38 {
                self.reset_view_on(cam, scene);
            }
            let text = self.words.as_ref().map_or_else(|| "(word 625)".to_string(), |w| w.get(625, 0).to_string());
            self.show_dialog_b(&vi::ui::wide(&text), false);
            self.trainer_refresh = true;
        }
    }

    /// Case 0x001C: the stat cap the trainer holds a stat under
    /// (`m_player.m_p44`, `GetP44Total`), four raw bytes.
    fn msg_001c(&mut self, data: &[u8]) {
        let mut r = net::stream::Reader::new(data);
        let cap = r.u32() as i32;
        if !r.error {
            self.dump.player.p44 = cap as i64;
        }
    }

    /// Case 0x077A (no payload): the server refusing a fight it judges the
    /// player outmatched in. `AddWord(1196)` in red ("You are outmatched.
    /// Attacking again is not advised."), `StopAutoAttack`, and
    /// `SendOpcode(1915)`: the 0x077B the server waits for.
    fn msg_077a(&mut self) {
        let text = self.words.as_ref().map_or_else(|| "(word 1196)".to_string(), |w| w.get(1196, 0).to_string());
        self.add_chat(text, [1.0, 0.25, 0.25, 1.0]);
        self.auto_attack = false;
        self.session.send_opcode(0x077B);
    }

    /// `Msg0034`: the text (128) and each option (64) expanded; shown at
    /// once in play, else kept in the one waiting slot (and refused, 0x0035
    /// 255, when that is taken).
    fn dialog_box(&mut self, id: u32, text: &[u16], options: &[Vec<u16>]) {
        let ctx = vi::ui::ExpandContext { player_name: self.dump.player.name.clone(), ..Default::default() };
        let d = crate::dialog::DialogBox {
            id,
            text: vi::ui::expand(text, 128, true, &ctx),
            // CLIENT keeps six (m_options[6]); a server told this client's
            // room (`net::session::OP_DIALOG_ROOM`) sends up to `dialog::PAGE`
            options: options.iter().take(crate::dialog::PAGE as usize).map(|o| vi::ui::expand(o, 64, true, &ctx)).collect(),
        };
        if self.mode == 0 {
            self.show_dialog_box(d);
        } else if self.pending_box.is_none() {
            self.pending_box = Some(d);
        } else {
            self.session.send_msg(0x0035, id, 255);
        }
    }

    /// A 0x0034 dialog as if the server had sent it (`EQOA_BOX` in a
    /// playshot: the text, then the options, `|`-separated).
    pub fn fake_dialog_box(&mut self, spec: &str) {
        let mut parts = spec.split('|').map(|p| p.encode_utf16().collect::<Vec<u16>>());
        let text = parts.next().unwrap_or_default();
        let options: Vec<Vec<u16>> = parts.collect();
        self.dialog_box(0, &text, &options);
    }

    /// `VIWndGame::ShowDialogBox`.
    fn show_dialog_box(&mut self, d: crate::dialog::DialogBox) {
        self.cues.push(crate::sound::Cue::Ui(15));
        let Some((vui, _, _)) = &self.hud else { return };
        self.response.set_dialog(vui, d);
        self.mode = 7;
    }

    /// A key for the dialog windows: true when one took it.
    pub fn dialog_key(&mut self, key: crate::dialog::Key) -> bool {
        match self.mode {
            // VIWndPrivChat::OnKeyDown: Enter and ✕ (13, 134) send 279, Escape
            // and △ (27, 132) send 260; VIWndGame::OnMessage hides the box on
            // either (F3 20261021-024123: △ did not close it)
            9 => {
                if matches!(key, crate::dialog::Key::Enter | crate::dialog::Key::Escape) {
                    self.close_dialog();
                }
                true
            }
            14 => {
                let mut cues = Vec::new();
                let answer = self.mbox.key(key, &mut cues);
                self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
                // VIWndGame::OnMessage 268 / 260: the invitation's answer
                match answer {
                    Some(crate::dialog::BoxAnswer::Yes(0, 0x7020000)) => self.accept_invite(),
                    Some(crate::dialog::BoxAnswer::No(0, 0x7020000)) => self.decline_invite(),
                    Some(crate::dialog::BoxAnswer::Yes(0, 0x50E0000)) => self.session.send_op_byte(0x0041, 5),
                    // SendD4On / SendD4Off: the summons or resurrection taken or refused
                    Some(crate::dialog::BoxAnswer::Yes(2, _)) => self.session.send_op_byte(0x00D4, 1),
                    Some(crate::dialog::BoxAnswer::No(2, _)) => self.session.send_op_byte(0x00D4, 0),
                    // PromptWithName's: Send0701a / Send0701b (`adminplay`)
                    Some(crate::dialog::BoxAnswer::Yes(3, _)) => self.admin_answer(true),
                    Some(crate::dialog::BoxAnswer::No(3, _)) => self.admin_answer(false),
                    Some(crate::dialog::BoxAnswer::Yes(0, 0xA010000)) => self.do_action(0xA010000, 0),
                    Some(crate::dialog::BoxAnswer::Yes(0, 0xB051007)) => self.session.send(&crate::guild::Cmds::bare(2)),
                    Some(crate::dialog::BoxAnswer::Yes(0, 0xB051008)) => self.session.send(&crate::guild::Cmds::bare(3)),
                    Some(crate::dialog::BoxAnswer::Yes(0, 0xB0B1002)) => {
                        let to = String::from_utf16_lossy(&self.edit.text);
                        self.edit.title.clear();
                        self.send_report(&to);
                    }
                    _ => {}
                }
                if answer.is_some() {
                    self.mode = 0;
                }
                true
            }
            7 => {
                let Some((vui, _, _)) = &self.hud else { return true };
                let time = vui.time;
                let answer = self.response.key(vui, key, time);
                if let Some(c) = self.response.cue.take() {
                    self.cues.push(crate::sound::Cue::Ui(c));
                }
                if let crate::dialog::Answer::Send(id, choice) = answer {
                    self.session.send_msg(0x0035, id, choice);
                    self.mode = 0;
                }
                true
            }
            _ => false,
        }
    }

    /// `VIWndGame::OpenDialog(text, b)`: sound 15 with `b` (0x0046's and
    /// the queue's; 0x0036's word 625 opens without).
    fn open_dialog(&mut self, text: &[u16], b: bool) {
        if b {
            self.cues.push(crate::sound::Cue::Ui(15));
        }
        self.priv_chat.set_text(text);
        self.mode = 9;
    }

    /// The dialog box answered (279): back to play.
    pub fn close_dialog(&mut self) {
        if self.mode == 9 {
            self.mode = 0;
        }
    }

    /// `InteractWithTarget`: by the target's npc flags, 0x004C (1), 0x124D
    /// (2) or 0x0061 (8); a player or a corpse opens the details box (not
    /// ported); anyone else is talked to (0x0004).
    pub fn interact_with_target(&mut self) {
        // another press of □/Q ends a monster's name and level shown after a
        // tap (`mob_shown_at`); this press's own answer may show them again
        self.mob_shown_at = None;
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == self.target) else { return };
        let Some(c) = &e.creature else { return };
        let f = c.npc_flags;
        let op = if f & 1 != 0 {
            0x004C
        } else if f & 2 != 0 {
            0x124D
        } else if f & 8 != 0 {
            0x0061
        } else if c.p256 == 3 && self.own_merc(&c.name) {
            // one's own merc: the talk that opens its menu on a server that
            // keeps one (go-eqoa-server's mercmenu.go: the owner's of
            // 2026-11-12, "let players press Square to open a dialog with
            // their mercs"; CLIENT talks to no pet), and no details box: the
            // menu's question box takes the press, so its release never
            // reached `info_let_go` and the box stayed up beside the menu and
            // after it (the owner, 2026-11-12: "the square menu is keeping the
            // popup on screen")
            self.info_up = false;
            0x0004
        } else if c.p256 == 2 || c.p256 == 3 {
            self.info_up = true;
            return;
        } else {
            // a server with `world.mob_info` answers a monster with nothing to
            // say with its name and level, for the info window while this
            // press is held (`mob_info_shown`)
            self.talk_held = true;
            0x0004
        };
        let mut w = net::stream::Writer::op(op);
        w.u32(self.target);
        self.session.send(&w.data);
    }
}


/// What a creature holds as the game dresses it: `ApplyItems` hands each
/// item slot its item (the override if any) and `Apply` attaches it
/// (`AttachItem`) on the node the sprite names for that slot, if the sprite
/// holds items at all (`CSprite::item_node`: a player turned into a creature
/// keeps its weapons on its channel, and the creature shows none). Per slot,
/// the item's DictID and its node.
fn held_items(cs: &CSprite<Ee>, c: &net::entity::Creature) -> Held {
    std::array::from_fn(|i| {
        let id = if c.items_over[i] != 0 { c.items_over[i] } else { c.items[i] };
        cs.item_node(i).filter(|_| id != 0).map(|node| (id, node))
    })
}

/// A player's character: its name colour, the server's 2 (an NPC's 0, a
/// pet's 3).
fn a_player(e: &net::entity::Entity) -> bool {
    e.creature.as_ref().is_some_and(|c| c.p256 == 2)
}

/// The least height a creature's upright is picked by the mouse
/// (`Play::creature_at_for`): a human's is about two, a small goblin's
/// name plate sat too low to be clicked (Heirloom 2897).
const MIN_PICK_HEIGHT: f32 = 1.6;

/// The top of a creature's upright as the mouse picks it
/// (`Play::creature_at_for`): its name plate's anchor (two up with none),
/// `MIN_PICK_HEIGHT` above the feet at least, so a small body (a 0.9 goblin)
/// or one lying dead is clicked as easily as a short man.
fn pick_head(foot: glam::Vec3, name_at: Option<[f32; 3]>) -> glam::Vec3 {
    let mut head = name_at.map_or(foot + glam::Vec3::Y * 2.0, glam::Vec3::from);
    if head.y - foot.y < MIN_PICK_HEIGHT {
        head.y = foot.y + MIN_PICK_HEIGHT;
    }
    head
}

/// A server's mercenary: a creature of a pet's name colour (3, which
/// go-eqoa-server gives every NPC with an owner) whose name the server lists
/// among its mercs (`net::session::Mercs`, 0x7E5B).
fn a_merc(e: &net::entity::Entity, mercs: Option<&net::session::Mercs>) -> bool {
    e.creature.as_ref().is_some_and(|c| c.p256 == 3 && mercs.is_some_and(|m| m.is(&c.name)))
}

/// Whether a creature is dressed as a player's character: a player's, or a
/// server's mercenary (`a_merc`), which the server dresses as a player of its
/// race (its body, its armour, its hands' items: go-eqoa-server's
/// `dressMercLocked`). In a body one of the server's races wears, it holds its
/// items (`racebody`), takes the race's moves (`raceemote`), and wears its
/// armour laid on a body with no text slots and its helm on a head with no
/// helm node (`slotless`), as a player in that body does (Heirloom petition
/// 2772: "gear doesnt show on merc Jal'raeth", a merc in the Jal'Raeth's body,
/// which names no text slot, drawn bare). Any other NPC keeps the look the
/// PS2 gives it.
fn dressed_as_player(e: &net::entity::Entity, mercs: Option<&net::session::Mercs>) -> bool {
    a_player(e) || a_merc(e, mercs)
}

/// The look a server's race's player chose for its parts (`raceopts`), by the
/// name its channel carries; none for an NPC or any other player. `dressed`:
/// the creature is dressed as a player's character (`dressed_as_player`: a
/// player's, or a server's merc, whose look the server sends by its name too:
/// a Wisp merc's wisp, Heirloom petition 3567).
fn race_look_of(e: &net::entity::Entity, dressed: bool) -> Option<std::rc::Rc<net::raceopts::Look>> {
    e.creature.as_ref().filter(|_| dressed).and_then(|c| crate::raceopts::look_of(&c.name))
}

/// The tint the server names for an NPC's body (`npctint`), by the name its
/// channel carries; none for a player's character.
/// The auras on its worn pieces the channel carries (`aura::pieces`): none
/// from a server that sends none.
fn pieces_of(e: &net::entity::Entity) -> [net::entity::PieceAura; net::entity::AURAS] {
    e.creature.as_ref().and_then(|c| c.colors).map(|l| l.auras).unwrap_or_default()
}

fn tint_of(e: &net::entity::Entity) -> Option<crate::npctint::Tint> {
    e.creature.as_ref().filter(|_| !a_player(e)).and_then(|c| crate::npctint::of(&c.name))
}

/// The dyes the server says a pet's body wears (`petdye`), by its id and the
/// body it is drawn in; none for a player's character.
fn petdye_of(e: &net::entity::Entity) -> Option<crate::petdye::PetDye> {
    e.creature.as_ref().filter(|_| !a_player(e)).and_then(|_| crate::petdye::of(e.id, e.drawn_model))
}

/// A creature's model as `Apply` dresses it: the look on its text slots, the
/// items and helm on their nodes (a player's in a body one of the server's
/// `races` wears holding items as a race's body does: `racebody`).
/// Built in the art its model is drawn in (`esf::Library::view_for`): the
/// 2002 disc's, whole, for a model that disc has while its art is drawn. On a
/// server with `jumps`, a player's in a body with no fall or landing of its
/// own falls and lands as the table has it (`raceemote::grant_air`); on one
/// with races of its own, one in a body with no swim swims as it has it
/// (`raceemote::grant_swim`), and one in a body with no monk's moves of its
/// own kicks and strikes as the human (`raceemote::grant_moves`).
#[allow(clippy::too_many_arguments)]
fn build_puppet(lib: &Library, g: &mut Gpu, e: &net::entity::Entity, look: Option<vi::cust::Look>, slot: usize, game_ms: i64, races: Option<&net::creation::Creation>, player: bool, jumps: bool, body_wanted: bool) -> Option<Puppet> {
    let era = lib.view_for(e.drawn_model as i32);
    lib.with_view(era, || build_puppet_in(lib, g, e, look, slot, game_ms, era, races, player, jumps, body_wanted))
}

/// First Person Body (Extended > Gameplay > Camera, Heirloom ticket
/// 4021): the player's own body made fit to draw round the first person
/// camera, its head left out. Every triangle with a corner on the head
/// (`node_ids[7]`) or a node under it goes, and one on the neck above the
/// head's joint (a face some bodies weight to the neck); the shoulders, arms,
/// chest and legs stay. Batches keep their places (emptied, not removed:
/// the shells and trims name them by index). What it gives is where the face
/// was, in the body's bind pose: over the head's joint, as far ahead (+z) as
/// the head went, the eye's place (`fp_body_eye`). None, and nothing taken
/// out, for a body that is not skinned or names no head under a neck, or
/// where nothing or everything would go: first person as the game has it.
fn fp_body_geometry(model: &mut esf::Model, sprite: &CSprite<Ee>) -> Option<[f32; 3]> {
    let head = usize::try_from(sprite.node_ids[7]).ok()?;
    let head_node = sprite.h.nodes.get(head)?;
    let neck = usize::try_from(head_node.parent).ok()?;
    if head == neck || neck >= sprite.h.nodes.len() || !model.skinned {
        return None;
    }
    let head_joint = glam::Mat4::from_cols_array_2d(&head_node.inv_bind_world.to_cols()).inverse().transform_point3(glam::Vec3::ZERO);
    if !head_joint.is_finite() {
        return None;
    }

    let in_head = |mut bone: usize| {
        for _ in 0..sprite.h.nodes.len() {
            if bone == head {
                return true;
            }
            let Some(parent) = sprite.h.nodes.get(bone).and_then(|node| usize::try_from(node.parent).ok()) else { break };
            if bone == parent {
                break;
            }
            bone = parent;
        }
        false
    };
    let hidden_bones: Vec<_> = (0..sprite.h.nodes.len()).map(in_head).collect();
    // In some bodies the face is weighted to the neck. Cut its triangles
    // above the head joint too, while leaving shoulders and chest intact.
    let hidden: Vec<_> = model.bones.iter().zip(&model.weights).zip(&model.pos).map(|((bones, weights), position)| {
        let bone = bones[(0..4).max_by_key(|&i| weights[i]).unwrap()] as usize;
        hidden_bones.get(bone).copied().unwrap_or(false) || bone == neck && position[1] > head_joint.y
    }).collect();
    let cut = |batches: &[esf::Batch]| -> Vec<Vec<u32>> {
        batches.iter().map(|batch| batch.indices.chunks_exact(3).filter(|tri| !tri.iter().any(|&v| hidden.get(v as usize).copied().unwrap_or(false))).flatten().copied().collect()).collect()
    };
    let kept = cut(&model.batches);
    let (before, after): (usize, usize) = (model.batches.iter().map(|b| b.indices.len()).sum(), kept.iter().map(Vec::len).sum());
    if after == before || after == 0 {
        return None;
    }
    // the face's front: the head's vertices' farthest ahead
    let ahead = model.pos.iter().zip(&hidden).filter(|(_, h)| **h).map(|(p, _)| p[2]).fold(head_joint.z, f32::max);
    for (batch, indices) in model.batches.iter_mut().zip(kept) {
        batch.indices = indices;
    }
    model.triangles = model.triangles.saturating_sub(((before - after) / 3) as u32);
    Some([head_joint.x, head_joint.y, ahead])
}

/// First Person Body's eye (`fp_body_geometry`): the game's first
/// person eye (`eye`) moved to the body's face (`face`, the bind pose's point
/// under the body's place, `body`: its walk and scale, not its animation, so
/// the view does not bob): straight ahead along its heading (`fwd`, level)
/// to the face's plane, and up or down to its height (the game's eye sits
/// over a gnome's or a dwarf's face, and under a troll's), so what is left of the body is
/// behind and below it, as a head's eyes would have it; and, looking down
/// (`look`, the eye's direction), further on, up to a tenth of that height
/// over the feet straight down, as a head bows over the chest: the chest and
/// the legs seen from in front of them, not edge on. None where that face is
/// far from the game's eye (`rise` its height over the feet): more than a
/// third of it ahead, behind or aside, more than half of it lower, or more
/// than two fifths higher (an illusion's body of another size), which keeps
/// the game's first person.
fn fp_body_eye(body: &Matrix44<Ee>, face: [f32; 3], eye: glam::Vec3, fwd: glam::Vec3, look: glam::Vec3, rise: f32) -> Option<glam::Vec3> {
    let at = body.mul_point(&Vect3::of(face[0], face[1], face[2]));
    let at = glam::Vec3::new(at.x.0, at.y.0, at.z.0);
    let fwd = glam::Vec3::new(fwd.x, 0.0, fwd.z).try_normalize()?;
    let d = at - eye;
    let ahead = d.dot(fwd);
    let aside = (d - fwd * ahead).with_y(0.0).length();
    let rise = rise.abs();
    let fits = aside <= rise / 3.0 && ahead.abs() <= rise / 3.0 && d.y >= -rise * 0.5 && d.y <= rise * 0.4;
    let bow = (rise + d.y) * 0.1 * (-look.normalize_or_zero().y).max(0.0);
    fits.then(|| eye + fwd * (ahead.max(0.0) + bow) + glam::Vec3::Y * d.y)
}

#[cfg(test)]
#[test]
fn fp_body_eye_goes_to_the_face_where_it_fits() {
    let eye = glam::Vec3::new(10.0, 1.7, 5.0);
    let fwd = glam::Vec3::new(0.0, 0.0, 2.0);
    let level = glam::Vec3::new(0.0, 0.0, 1.0);
    let at = |x: f32, y: f32, z: f32| Matrix44::<Ee>::transform(&Vect3::of(0.0, 0.0, 0.0), F::ONE, &Vect3::of(x, y, z));
    // a face 0.2 ahead of the axis and 0.1 under the eye: the eye at it
    let moved = fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 1.6, 0.2], eye, fwd, level, 1.7).unwrap();
    assert!((moved - glam::Vec3::new(10.0, 1.6, 5.2)).length() < 1e-4, "{moved}");
    // looking straight down: a tenth of the face's height further, half way down half that
    let down = fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 1.6, 0.2], eye, fwd, glam::Vec3::new(0.0, -3.0, 0.0), 1.7).unwrap();
    assert!((down - glam::Vec3::new(10.0, 1.6, 5.36)).length() < 1e-4, "{down}");
    let half = fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 1.6, 0.2], eye, fwd, glam::Vec3::new(0.0, -1.0, 3f32.sqrt()), 1.7).unwrap();
    assert!((half - glam::Vec3::new(10.0, 1.6, 5.28)).length() < 1e-4, "{half}");
    // a face behind the eye: only its height taken
    assert_eq!(fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 1.7, -0.1], eye, fwd, level, 1.7), Some(eye));
    // a gnome's face well under the game's eye: the eye down to it
    let low = fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 1.2, 0.2], eye, fwd, level, 1.7).unwrap();
    assert!((low - glam::Vec3::new(10.0, 1.2, 5.2)).length() < 1e-4, "{low}");
    // a body far shorter or taller (an illusion): first person as the game's
    assert_eq!(fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 0.8, 0.2], eye, fwd, level, 1.7), None);
    assert_eq!(fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 2.5, 0.2], eye, fwd, level, 1.7), None);
    // a troll's face over the game's eye: the eye up to it
    let high = fp_body_eye(&at(10.0, 0.0, 5.0), [0.0, 2.3, 0.3], eye, fwd, level, 1.7).unwrap();
    assert!((high - glam::Vec3::new(10.0, 2.3, 5.3)).length() < 1e-4, "{high}");
    // or a face off to the side
    assert_eq!(fp_body_eye(&at(11.0, 0.0, 5.0), [0.0, 1.6, 0.2], eye, fwd, level, 1.7), None);
}

#[cfg(test)]
#[test]
fn fp_body_geometry_removes_head_and_keeps_body_triangles() {
    use vi::hsprite::{HSprite, Node};

    let mut h = HSprite::new(0);
    h.nodes.push(Node::default());
    h.nodes.push(Node { parent: 0, ..Default::default() });
    h.nodes.push(Node { parent: 1, inv_bind_world: Matrix44::identity(), ..Default::default() });
    let mut sprite = CSprite::<Ee>::new(h, 1, 0, 0, F::ONE, true);
    sprite.node_ids[7] = 2;
    let mut model = esf::Model {
        skinned: true,
        pos: vec![[0.0, -1.0, 0.0]; 6],
        bones: vec![[0, 0, 0, 0], [0, 0, 0, 0], [1, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 0], [2, 0, 0, 0]],
        weights: vec![[255, 0, 0, 0]; 6],
        batches: vec![esf::Batch { material: 0, layers: Vec::new(), indices: vec![0, 1, 2, 3, 4, 5], lod: None }],
        ..Default::default()
    };
    // the head's vertex 5 the face's front, 0.3 ahead of its joint
    model.pos[5] = [0.0, 0.1, 0.3];
    let mut whole = model.clone();
    assert_eq!(fp_body_geometry(&mut model, &sprite), Some([0.0, 0.0, 0.3]), "the face's front over the head's joint");
    assert_eq!(model.batches[0].indices, [0, 1, 2], "the root's and the neck's below the head kept");
    // a batch all head: emptied in its place, not taken out
    whole.batches.push(esf::Batch { material: 1, layers: Vec::new(), indices: vec![3, 4, 5], lod: None });
    assert!(fp_body_geometry(&mut whole, &sprite).is_some());
    assert_eq!(whole.batches.iter().map(|b| b.indices.len()).collect::<Vec<_>>(), [3, 0], "batch 1 kept, empty");
    // a body all head: nothing to draw, so first person as the game's
    let mut head = whole.clone();
    head.batches = vec![esf::Batch { material: 0, layers: Vec::new(), indices: vec![3, 4, 5], lod: None }];
    assert_eq!(fp_body_geometry(&mut head, &sprite), None);
    sprite.node_ids[7] = -1;
    assert_eq!(fp_body_geometry(&mut model, &sprite), None, "no head node");
}

fn keep_fp_body_attachments(attached: &mut Vec<(i32, GpuModel)>, held: Held) {
    attached.retain(|(node, _)| held.iter().flatten().any(|(_, held_node)| held_node == node));
}

#[allow(clippy::too_many_arguments)]
fn build_puppet_in(lib: &Library, g: &mut Gpu, e: &net::entity::Entity, look: Option<vi::cust::Look>, slot: usize, game_ms: i64, era: esf::Era, races: Option<&net::creation::Creation>, player: bool, jumps: bool, body_wanted: bool) -> Option<Puppet> {
    let textures = render::library_textures(lib);
    // a pet's look no zone of this world holds: off the decorations' assets
    // (`decorlights::pet_asset_model`: the catapult in Odus)
    let found = lib.lookup(e.drawn_model as i32);
    let kept = if found.is_none() { crate::decorlights::pet_asset_model(e.drawn_model) } else { None };
    if found.is_none() && kept.is_none() {
        return None;
    }
    Some(()).and_then(|()| {
                    let mut model = match found {
                        Some(r) => lib.build_model(r)?,
                        None => kept?,
                    };
                    // a server's decoration's art drawn lower than its NPC stands
                    // (`decorlights::sink`: a fir's bare stem in the ground)
                    crate::decorlights::lower(e.drawn_model, &mut model);
                    let mut anims = AnimScene { time: game_ms, ..Default::default() };
                    let mut rand = Rand(slot as u64 + 1);
                    let mut sprite = found.and_then(|r| load_csprite(lib, r, &mut anims, &mut AnimCache::new(), &mut rand));
                    // a pet in a zone's prop: its wheels and arm parts of a
                    // skinned model of their own (`petart::rig`)
                    let prop = if sprite.is_none() && crate::decorlights::pet_art(e.drawn_model).is_some() { crate::petart::rig(&mut model) } else { None };
                    if let Some(cs) = sprite.as_mut() {
                        crate::racebody::grant(cs, e.drawn_model, player, races);
                        crate::raceemote::grant(lib, cs, &mut anims, e.drawn_model, player, races);
                        crate::raceemote::grant_moves(lib, cs, &mut anims, e.drawn_model, player, races);
                        crate::raceemote::grant_air(lib, cs, &mut anims, e.drawn_model, player, jumps);
                        crate::raceemote::grant_swim(lib, cs, &mut anims, e.drawn_model, player, races);
                    }
                    let held = held_by(sprite.as_ref(), e.creature.as_ref());
                    let (mut attached, weapons, helm_worn, helm_aura) = match (&sprite, &e.creature) {
                        (Some(cs), Some(c)) => attach(lib, g, cs, c, held, e.drawn_model, player),
                        _ => (Vec::new(), [None; 3], false, None),
                    };
                    let projectile = projectiles_of(sprite.as_ref(), e.creature.as_ref());
                    // ApplyLook: the look's textures and tints on the layers the
                    // sprite's text slots name.
                    let cust = crate::s2::get().cust();
                    if let (Some(cs), Some(look)) = (&sprite, &look) {
                        dress_look(lib, e.drawn_model as i32, &mut model, cs, look, helm_worn, &cust, player);
                    }
                    // a server's race's player: its parts in the look it chose, on
                    // the body it chose it on (`raceopts`)
                    let race_look = race_look_of(e, player);
                    if let Some(l) = &race_look {
                        crate::raceopts::dress(lib, e.drawn_model, &mut model, l);
                    }
                    // a Wisp: its armour alone (`wisp`; its wisp in the helm `attach` hung)
                    if let (Some(cs), Some(lk)) = (&sprite, &look) {
                        crate::wisp::dress(lib, e.drawn_model, &mut model, cs, lk, race_look.as_deref(), &cust);
                    }
                    // the server's tint on an NPC's body, over all of it (`npctint`)
                    let tint = tint_of(e);
                    if let Some(t) = tint {
                        crate::npctint::apply(&mut model, t);
                    }
                    // and a pet's dyes, each on its area (`petdye`)
                    let petdye = petdye_of(e);
                    // a dyed body drawn by its particles alone (the Red Swarming
                    // Death, petition 3837): its glow (the swarm's face and
                    // hands) in its area's dye as its particles are, and its
                    // own emitters in the dye's colour too (`in_hand`)
                    let particle_body = petdye.is_some() && crate::petdye::particles_only(&model, crate::particles::part_emitters(lib, e.drawn_model).len());
                    if let Some(d) = petdye {
                        if particle_body {
                            crate::petdye::apply_particle_body(&mut model, d, &|id| lib.lookup(id).is_some());
                        } else if d.rule {
                            // the rule's areas: its clothing and the rest
                            crate::petdye::apply_rule(&mut model, d, &|id| lib.lookup(id).is_some());
                        } else {
                            crate::petdye::apply(&mut model, d);
                        }
                    }
                    let pet_particles = petdye.filter(|_| particle_body).and_then(crate::petdye::particle_tint);
                    // a gingerbread man's icing (`toys::ice`: the body's aura, while the
                    // Gingerbread Man's illusion is shown)
                    if let Some(cs) = &sprite
                        && crate::toys::iced(&pieces_of(e))
                    {
                        crate::toys::ice(&mut model, cs);
                    }
                    let wisp = crate::wisp::is(lib, e.drawn_model, race_look.as_deref());
                    let wisp_rig = sprite.as_ref().filter(|_| wisp).and_then(|cs| crate::wisp::rig(lib, e.drawn_model, cs, race_look.as_deref(), game_ms)).map(Box::new);
                    // its auras (`aura`): an NPC's whole body's (its tint's) and
                    // each worn piece's, their particles' nodes and their shells
                    let pieces = pieces_of(e);
                    let mut aura = Vec::new();
                    let mut shells: Vec<render::shell::PartOf> = crate::aura::npc_shell_part(tint).into_iter().collect();
                    // and the trims' (`aura::npc_trim`, `aura::piece_trims`)
                    let taken = |id: i32| lib.lookup(id).is_some();
                    let mut trims: Vec<render::trimglow::TrimOf> = crate::aura::npc_trim(&model, tint, &taken).into_iter().collect();
                    if let Some(cs) = &sprite {
                        if let Some(pt) = crate::aura::npc_particles(tint) {
                            aura.push(crate::aura::Worn { nodes: crate::aura::body_nodes(cs, pt.nodes), particles: pt, first: 0 });
                        }
                        if pieces != [net::entity::PieceAura::default(); net::entity::AURAS] {
                            let robed = look.as_ref().is_some_and(|l| l.robe >= 0);
                            let (s, w) = crate::aura::pieces(&model, cs, &pieces, robed);
                            shells.extend(s);
                            aura.extend(w);
                            trims.extend(crate::aura::piece_trims(&model, cs, &pieces, robed, &taken));
                            // the body's own, under the armour it wears
                            if let Some(lk) = &look {
                                let (s, w) = crate::aura::body_aura(&model, cs, &pieces, crate::aura::covered(lk));
                                shells.extend(s);
                                aura.extend(w);
                            }
                        }
                    }
                    // First Person Body (`fp_body_geometry`): a body that
                    // holds items, not a form's (a wolf, a mouse: `racebody`)
                    let fp_body = if body_wanted && !wisp { sprite.as_ref().filter(|cs| cs.holds_items).and_then(|cs| fp_body_geometry(&mut model, cs)) } else { None };
                    if body_wanted {
                        crate::say(&match fp_body {
                            Some(f) => format!("first person body: body {:08X} built without its head, its face at {:.2} {:.2} {:.2}", e.drawn_model, f[0], f[1], f[2]),
                            None => format!("first person body: body {:08X} is drawn as the game's first person (a form, or no head to leave out)", e.drawn_model),
                        });
                    }
                    if fp_body.is_some() {
                        keep_fp_body_attachments(&mut attached, held);
                    } else {
                        aura.extend(helm_aura);
                    }
                    let mut gpu = g.renderer.upload(g.device, g.queue, &model, &[render::IDENTITY], &textures);
                    if !shells.is_empty() {
                        g.renderer.set_shells(g.device, &mut gpu, &model, &shells);
                    }
                    if !trims.is_empty() {
                        g.renderer.set_trims(g.device, g.queue, &mut gpu, &model, &trims, &textures);
                    }
                    let mut p = Puppet { id: e.id, model: e.drawn_model, look, sprite, anims, rand, gpu, fp_body_requested: body_wanted, fp_body, attached, held, projectile, name_at: None, slot4_at: None, actor_m: Matrix44::identity(), centre: Matrix44::identity(), weapons, trail: Default::default(), first: true, shown: false, era, textures: crate::texpack::generation(), device: crate::gpulost::device(), cape: None, lights: None, race_look, tint, petdye, pet_particles, aura, pieces, wisp, wisp_rig, prop, player, plant: Default::default() };
                    p.set_casts();
                    Some(p)
                })
}

/// Whether a character's cape is drawn: with its body (`body`: shown, and its
/// skins not hidden by invisibility, `skins_shown`), but a Wisp's whenever it
/// is shown at all (`shown`). A Wisp is drawn as what hangs on an invisible
/// body (`wisp`), so invisibility leaves it as it was, the wisp in its helm and
/// its cape (the owner, 2026-11-11: "let the capes be visible on wisp players";
/// an invisible Wisp had shown its wisp alone, and go-eqoa-server sends an
/// invisible Wisp's cape since: its `entity/capes.go`).
fn cape_shown(wisp: bool, shown: bool, body: bool) -> bool {
    if wisp { shown } else { body }
}

/// A player's character puts on the cape the server says it wears (`cape`:
/// `want`, the session's `capes_in_view` by its id), or takes it off, when it
/// changes: fitted to the puppet's own skeleton (in Frontiers' art: capes are
/// the server's), drawn on its palette. A cape no art or body fits is kept as
/// asked for, with no model, so it is not tried again each frame.
fn wear_cape(lib: &Library, g: &mut Gpu, p: &mut Puppet, want: Option<net::cape::Cape>) {
    if p.cape.as_ref().map(|(c, _)| *c) == want {
        return;
    }
    // the cape's aura's particles go with the cape they were on
    p.aura.retain(|w| w.first != 64 * (crate::aura::CAPE + 1));
    let pieces = p.pieces;
    let mut worn = None;
    let mut lights = None;
    p.cape = want.map(|c| {
        let cs = p.sprite.as_ref();
        let m = cs.and_then(|cs| crate::cape::model(lib, c, p.model, cs));
        // the String of Lights along it (`toys::cape_lights`)
        if crate::toys::lights_worn(&pieces) {
            lights = m.as_ref().and_then(crate::toys::cape_lights);
        }
        let gpu = m.map(|m| {
            lib.with_view(esf::Era::Frontiers, || {
                let textures = render::library_textures(lib);
                let mut gpu = g.renderer.upload(g.device, g.queue, &m, &[render::IDENTITY], &textures);
                // its aura (`aura::cape_aura`): the shell over it, the trim's
                // glow, the particles on the wearer's nodes under it
                if let Some(cs) = cs.filter(|_| pieces[crate::aura::CAPE] != Default::default()) {
                    let taken = |id: i32| lib.lookup(id).is_some();
                    let (shell, w, trim) = crate::aura::cape_aura(&m, cs, &pieces, &taken);
                    if let Some(s) = &shell {
                        g.renderer.set_shells(g.device, &mut gpu, &m, std::slice::from_ref(s));
                    }
                    if let Some(t) = &trim {
                        g.renderer.set_trims(g.device, g.queue, &mut gpu, &m, std::slice::from_ref(t), &textures);
                    }
                    worn = w;
                }
                gpu
            })
        });
        (c, gpu)
    });
    p.aura.extend(worn);
    p.lights = lights;
    p.set_casts();
}

/// The cape `e` wears by what the server sent (`capes_in_view`): only a
/// player's character, only while the session took capes.
fn cape_of(session: &net::session::Session, e: &net::entity::Entity) -> Option<net::cape::Cape> {
    if !session.capes || !a_player(e) {
        return None;
    }
    session.capes_in_view.get(&e.id).copied()
}

/// Per item slot, the item's DictID and its node (`held_items`).
type Held = [Option<(u32, i32)>; 3];

/// The HUD's 2D layer and what it holds (`Play::attach_ui`): UI.CSF's and
/// ITEMICON.ESF's surfaces, ADDART.CSF's, FX.CSF's damage font and "ArialUI",
/// out of the files in the order the library's view registers them, so a
/// 2002 file's surface goes up ahead of its Frontiers namesake's (`era`).
fn ui_layer(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, lib: &Library) -> (render::ui::Ui, crate::ui::UiAssets) {
    let mut ui = render::ui::Ui::new(device, format, render::DEPTH_FORMAT);
    let mut assets = crate::ui::UiAssets::default();
    assets.add_white(&mut ui, device, queue);
    let files = lib.in_view();
    for &f in &files {
        let (name, c) = &lib.files[f];
        if name.eq_ignore_ascii_case("UI.CSF") || name.eq_ignore_ascii_case("ITEMICON.ESF") || name.eq_ignore_ascii_case("ADDART.CSF") {
            assets.add_surfaces_of(&mut ui, device, queue, lib, f);
        }
        if name.eq_ignore_ascii_case("FX.CSF") {
            assets.add_surface(&mut ui, device, queue, c, vi::hash::hash_resource_id("damage_font.tga"), lib.era_of(f));
        }
    }
    let id = vi::ui::font_id() as i32;
    let font = files.iter().map(|&f| lib.file(f)).find_map(|c| (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(c, i).filter(|f| f.id == id)));
    if let Some(f) = font {
        assets.font = Some(ui.add_font(device, queue, &f));
    }
    (ui, assets)
}

/// The three hands' weapon ends: the item's node and its two point sprites.
type Weapons = [Option<(i32, crate::trails::Points)>; 3];

/// `held_items` of a puppet's sprite: none without a sprite or a creature.
fn held_by(sprite: Option<&CSprite<Ee>>, c: Option<&net::entity::Creature>) -> Held {
    sprite.zip(c).map_or([None; 3], |(cs, c)| held_items(cs, c))
}

/// The hands' projectiles `Apply` leaves a puppet's sprite
/// (`spells::hand_projectiles`): none without a sprite or a creature (no
/// `AttachItem` then).
fn projectiles_of(sprite: Option<&CSprite<Ee>>, c: Option<&net::entity::Creature>) -> [Option<u32>; 2] {
    sprite.zip(c).map_or([None; 2], |(cs, c)| crate::spells::hand_projectiles(c, cs.holds_items))
}

/// What `Apply` attaches to a creature's sprite: the items in hand (`held`,
/// as `held_items` gives them) and the helm (SetHelm, at node 8, in the
/// tint; a player's in a body dressed as a human on the human's node when
/// its own names none, `slotless::helm_node`), each on its node, and a
/// Wisp's wisp in its helm (`wisp`, a server's race). With them,
/// the hands' weapon ends and whether a helm is worn. `model`: the body's
/// DictID; `player`: a player's character.
#[allow(clippy::too_many_arguments)]
fn attach(lib: &Library, g: &mut Gpu, cs: &CSprite<Ee>, c: &net::entity::Creature, held: Held, model: u32, player: bool) -> (Vec<(i32, GpuModel)>, Weapons, bool, Option<crate::aura::Worn>) {
    let textures = render::library_textures(lib);
    let mut attached = Vec::new();
    let mut weapons = [None; 3];
    // each hand's item's own colour on its glow (`aura`), none plain
    let colors = crate::aura::hands(Some(&look_of(c)));
    // and each hand's aura (`aura::hand_aura`): an epic's look lent it
    let auras = c.colors.map(|l| l.auras).unwrap_or_default();
    for (i, held) in held.into_iter().enumerate() {
        let Some((id, node)) = held else { continue };
        weapons[i] = crate::trails::weapon_points(lib, id).map(|w| (node, w));
        if let Some(mut m) = lib.lookup(id as i32).and_then(|r| lib.build_model(r)) {
            if let Some(color) = colors[i] {
                crate::aura::recolor_hand(&mut m, color, i);
            }
            // its hand's aura's look lent it: an epic's, or an energy skin (`aura::lend_hand`)
            // (and its second's: `aura::hand_auras`)
            for (a, _) in crate::aura::hand_auras(&auras, i) {
                crate::aura::lend_hand(lib, &mut m, &a, id);
            }
            attached.push((node, g.renderer.upload(g.device, g.queue, &m, &[render::IDENTITY], &textures)));
        }
    }
    let mut helm_worn = false;
    // the server's patch's tables (`s2`), retail's without one
    let t = crate::s2::get().cust();
    let mut helm_aura = None;
    // a hat another body has built in (the helm's hat, `hat`): in place of the
    // helm, and the hair dressed as under one; the helm's other aura (a GM's
    // shell or particles round the hat, a server that sends the hat apart:
    // `net::entity::HELM_HAT_AURA`) drawn on it as on a helm
    // (an NPC's by its name's tint: Santa Claus's Santa Hat, `hat::npc_hat`)
    let hat = c.colors.and_then(|l| crate::hat::hat_of(&l.auras)).or_else(|| {
        (!player).then(|| crate::npctint::of(&c.name)).flatten().and_then(|t| crate::hat::npc_hat(&t)).map(|(src, style)| (src, None, style))
    });
    if let Some(((node, mut m), style)) = hat.and_then(|(src, hue, style)| crate::hat::hat_on_styled(lib, model, cs, player, src, hue, style).map(|h| (h, style))) {
        // in the helm's dye (the Equipment Dyer's, a GM's #dye): white, its own
        // colours (Santa's: red, its band and ball white)
        crate::hat::dress(&mut m, style, look_of(c).helm_color(&t), look_of(c).trim_color.map(|c| c[5]), lib);
        // its inside too, in shade (from below it was not there)
        crate::hat::two_sided(&mut m);
        let mut gpu = g.renderer.upload(g.device, g.queue, &m, &[render::IDENTITY], &textures);
        if let Some(a) = c.colors.map(|l| l.auras).filter(|a| a[crate::aura::HELM] != Default::default()) {
            let (shell, worn) = crate::aura::helm_aura(&a, node);
            if let Some(s) = &shell {
                g.renderer.set_shells(g.device, &mut gpu, &m, std::slice::from_ref(s));
            }
            let taken = |id: i32| lib.lookup(id).is_some();
            if let Some(t) = crate::aura::helm_trim(&m, &a, &taken) {
                g.renderer.set_trims(g.device, g.queue, &mut gpu, &m, std::slice::from_ref(&t), &textures);
            }
            helm_aura = worn;
        }
        attached.push((node, gpu));
        helm_worn = true;
    } else if let Some((node, mut m)) = crate::slotless::helm_on(lib, model, cs, player, c.armor[5], look_of(c).helm_color(&t), &t, true) {
        helm_worn = true;
        let look = look_of(c);
        crate::slotless::helm_trim(lib, &mut m, look.helm_color(&t), look.trim_color.map(|c| c[5]), &t);
        let mut gpu = g.renderer.upload(g.device, g.queue, &m, &[render::IDENTITY], &textures);
        // the helm's own aura (`aura::helm_aura`): its shell over it, its
        // particles on its node
        if let Some(a) = c.colors.map(|l| l.auras).filter(|a| a[crate::aura::HELM] != Default::default()) {
            let (shell, worn) = crate::aura::helm_aura(&a, node);
            if let Some(s) = &shell {
                g.renderer.set_shells(g.device, &mut gpu, &m, std::slice::from_ref(s));
            }
            // and its trim's glow (kind trim or trimshell: `aura::helm_trim`),
            // which the body's `piece_trims` never reaches
            let taken = |id: i32| lib.lookup(id).is_some();
            if let Some(t) = crate::aura::helm_trim(&m, &a, &taken) {
                g.renderer.set_trims(g.device, g.queue, &mut gpu, &m, std::slice::from_ref(&t), &textures);
            }
            helm_aura = worn;
        }
        attached.push((node, gpu));
    }
    // a circlet round the head (the helm's aura of kind circlet), while no helm is drawn
    if !helm_worn
        && let Some((node, m)) = circlet_on(lib, model, cs, player, c)
    {
        attached.push((node, g.renderer.upload(g.device, g.queue, &m, &[render::IDENTITY], &textures)));
    }
    if let Some((node, m)) = wisp_of(lib, cs, c, model, player) {
        attached.push((node, g.renderer.upload(g.device, g.queue, &m, &[render::IDENTITY], &textures)));
    }
    (attached, weapons, helm_worn, helm_aura)
}

/// A circlet on a creature's head (`aura::circlet`): when its helm's aura is
/// one, the source's glowing part laid round the head on the helm's node,
/// measured by set 4's helm as the body would wear it. None without one, for
/// a body that wears no helm, or a source not loaded.
pub fn circlet_on(lib: &Library, model: u32, cs: &CSprite<Ee>, player: bool, c: &net::entity::Creature) -> Option<(i32, esf::Model)> {
    let (src, hue, height) = crate::aura::circlet_of(&c.colors?.auras)?;
    let t = crate::s2::get().cust();
    let (node, measure) = crate::slotless::helm_on(lib, model, cs, player, crate::aura::CIRCLET_MEASURE_SET, [255; 4], &t, true)?;
    let source = lib.lookup(src as i32).and_then(|r| lib.build_model(r))?;
    Some((node, crate::aura::circlet(&source, &measure, hue, height)?))
}

/// A Wisp's wisp among a body's attachments (`attach` hangs it last, `wisp_of`):
/// the skinned one on the wisp's node; none where it was not hung or was
/// taken off (First Person Body keeps only what the hands hold).
fn wisp_model<'a>(attached: &'a [(i32, GpuModel)], cs: &CSprite<Ee>) -> Option<&'a GpuModel> {
    attached.last().filter(|(n, g)| g.skinned && *n == crate::wisp::node(cs)).map(|(_, g)| g)
}

/// A Wisp's wisp (`wisp`), for a player's character whose race look (by its
/// name, `raceopts`) is on `model` and has one: its node and mesh.
fn wisp_of(lib: &Library, cs: &CSprite<Ee>, c: &net::entity::Creature, model: u32, player: bool) -> Option<(i32, esf::Model)> {
    let rl = crate::raceopts::look_of(&c.name).filter(|_| player)?;
    crate::wisp::rigged_attachment(lib, model, cs, Some(&rl))
}

/// What `Apply` does to a creature's sprite when its entity is applied again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Redo {
    Keep,
    /// Another entity, or a new model or look: the creature made anew
    /// (`SetActorSprite`, then every item and the whole look).
    Build,
    /// The same sprite, a hand's item changed: the items attached again
    /// (`DetachItem`, `AttachItem`), the sprite kept mid-animation.
    Items,
}

/// `Apply`'s tests, from what a puppet was made for (its entity's id) and
/// with (its model and look) and holds (`held_items`), and what its slot's
/// entity is now. Another entity in the slot is made anew whatever it looks
/// like: for a new id `ChannelEntity` deletes the old `VIEntity`, its actor
/// and sprite with it, and creates the new one, whose sprite is new, alive
/// and not yet seen (`m_p2A8`). An item is attached again when its model
/// changes (`SetItem` and `Apply` test the item's DictID), not when only its
/// type does.
fn redo(was: (u32, u32, Option<vi::cust::Look>, Held), now: (u32, u32, Option<vi::cust::Look>, Held)) -> Redo {
    if (was.0, was.1, was.2) != (now.0, now.1, now.2) {
        Redo::Build
    } else if was.3 != now.3 {
        Redo::Items
    } else {
        Redo::Keep
    }
}

/// `Apply` on a creature's puppet as `redo` decides it, from the entity as
/// it is now, dressed in `look`, a player's in a body one of the server's
/// `races` wears holding items (`racebody`: on the puppet's own sprite too,
/// for a list that came after it was made). The puppet it replaced, when it
/// was made anew.
#[allow(clippy::too_many_arguments)]
fn apply(lib: &Library, g: &mut Gpu, p: &mut Option<Puppet>, e: &net::entity::Entity, look: Option<vi::cust::Look>, slot: usize, game_ms: i64, races: Option<&net::creation::Creation>, mercs: Option<&net::session::Mercs>, jumps: bool) -> Option<Option<Puppet>> {
    apply_view(lib, g, p, e, look, slot, game_ms, races, mercs, jumps, false)
}

#[allow(clippy::too_many_arguments)]
fn apply_view(lib: &Library, g: &mut Gpu, p: &mut Option<Puppet>, e: &net::entity::Entity, look: Option<vi::cust::Look>, slot: usize, game_ms: i64, races: Option<&net::creation::Creation>, mercs: Option<&net::session::Mercs>, jumps: bool, body_wanted: bool) -> Option<Option<Puppet>> {
    let player = dressed_as_player(e, mercs);
    if let Some(p) = p.as_mut().filter(|p| (p.id, p.model, p.player) == (e.id, e.drawn_model, player))
        && let Some(cs) = p.sprite.as_mut()
    {
        crate::racebody::grant(cs, p.model, player, races);
        let anims = &mut p.anims;
        lib.with_view(p.era, || {
            crate::raceemote::grant(lib, cs, anims, p.model, player, races);
            crate::raceemote::grant_moves(lib, cs, anims, p.model, player, races);
            crate::raceemote::grant_swim(lib, cs, anims, p.model, player, races);
            crate::raceemote::grant_air(lib, cs, anims, p.model, player, jumps)
        });
    }
    let r = p.as_ref().map_or(Redo::Build, |p| redo((p.id, p.model, p.look, p.held), (e.id, e.drawn_model, look, held_by(p.sprite.as_ref(), e.creature.as_ref()))));
    // a server's race's look come, changed or gone (`raceopts`): made anew
    let r = match p.as_ref() {
        Some(p) if r != Redo::Build && p.race_look != race_look_of(e, player) => Redo::Build,
        _ => r,
    };
    // a tint on its body come, changed or gone (`npctint`), or a worn
    // piece's aura (`aura::pieces`), or a merc told or no longer
    // (`dressed_as_player`): made anew
    let r = match p.as_ref() {
        Some(p) if r != Redo::Build && (p.tint != tint_of(e) || p.petdye != petdye_of(e) || p.pieces != pieces_of(e) || p.player != player) => Redo::Build,
        _ => r,
    };
    // Spread rebuilds that only change the texture pack across frames.
    let r = match p.as_ref() {
        Some(p) if p.fp_body_requested != body_wanted => Redo::Build,
        Some(p) if p.era != lib.view_for(e.drawn_model as i32) => Redo::Build,
        // built on a device since lost: at once, never one a frame (Live crash report 5821)
        Some(p) if p.device != crate::gpulost::device() => Redo::Build,
        Some(p) if r != Redo::Build && p.textures != crate::texpack::generation() && g.renderer.take_model_pack_refresh() => Redo::Build,
        _ => r,
    };
    match r {
        Redo::Keep => None,
        Redo::Build => Some(std::mem::replace(p, build_puppet(lib, g, e, look, slot, game_ms, races, player, jumps, body_wanted))),
        Redo::Items => {
            if let Some(p) = p.as_mut()
                && let (Some(cs), Some(c)) = (&p.sprite, &e.creature)
            {
                p.held = held_items(cs, c);
                p.projectile = crate::spells::hand_projectiles(c, cs.holds_items);
                let helm_aura;
                (p.attached, p.weapons, _, helm_aura) = lib.with_view(p.era, || attach(lib, g, cs, c, p.held, p.model, player));
                // the helm's aura's particles made again with it
                p.aura.retain(|w| w.first != 64 * (crate::aura::HELM + 1));
                if p.fp_body.is_some() {
                    keep_fp_body_attachments(&mut p.attached, p.held);
                } else {
                    p.aura.extend(helm_aura);
                }
                p.set_casts();
            }
            None
        }
    }
}

/// A creature's puppet goes or is made anew: what it has playing stopped
/// (its continuous sound and its trigger sounds, a wing beat's loop among
/// them) and its sounds let go, as `VICSprite::Release` does
/// (`Sound::let_go`).
fn let_go(s: &mut crate::sound::Sound, p: &mut Option<Puppet>) {
    let Some(cs) = p.as_mut().and_then(|p| p.sprite.as_mut()) else { return };
    s.let_go(cs);
}

/// The creatures whose sounds are made this frame (`VICSprite::Process`'s
/// half): the `RETAIL_SLOTS` nearest the listener (`walker.eye.position`,
/// where `CalcVolumeAndPan` measures from), where they are drawn
/// (`actor_pos`), nearer first, the player's own not among them (its sprite
/// sounds through the walker). The PS2 has 24 entity slots, the server's 24
/// nearest, and runs every one's sounds every frame (`UpdateCreatures`);
/// with more shown (NPC/PC Display, a server's 0x7E00) the device was asked
/// for every one's within earshot, more than its packet and its 46 voices
/// were made for, and a crowd's swings, hits and steps went unheard (F3
/// pass 25: "sound cutting out when many mobs on screen"). At 24 or fewer,
/// every one, as before.
fn heard_slots(slots: &[Option<net::entity::Entity>], me: Option<u32>, listener: &Vect3<Ee>) -> Vec<bool> {
    let mut heard = vec![false; slots.len()];
    let mut by: Vec<(f32, usize)> = slots
        .iter()
        .enumerate()
        .filter_map(|(k, e)| e.as_ref().filter(|e| Some(e.id) != me).map(|e| (k, e)))
        .map(|(k, e)| {
            let d = [e.actor_pos[0] - listener.x.0, e.actor_pos[1] - listener.y.0, e.actor_pos[2] - listener.z.0];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2], k)
        })
        .collect();
    if by.len() > RETAIL_SLOTS {
        by.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        by.truncate(RETAIL_SLOTS);
    }
    for (_, k) in by {
        heard[k] = true;
    }
    heard
}

/// Of `drawn` ((slot, its actor, its off distance)), the slots whose actor
/// `VIScene::RasterActor` does not raster under the view `view_proj` from
/// `at` (`World::raster_actors`, its distances from `eye`, as the shadows'
/// queue goes by), one with no actor among them.
fn unrastered(world: &mut vi::world::World<Ee>, drawn: &[(usize, Option<usize>, F<Ee>)], view_proj: glam::Mat4, at: glam::Vec3, eye: &Vect3<Ee>) -> Vec<usize> {
    let offs: std::collections::HashMap<usize, F<Ee>> = drawn.iter().filter_map(|&(_, a, off)| a.filter(|&a| a < world.actors.len()).map(|a| (a, off))).collect();
    let cam = crate::shadows::game_camera(view_proj, at);
    let rastered: std::collections::HashSet<usize> = world.raster_actors(&cam, eye, &|a| offs.get(&a).copied()).into_iter().collect();
    drawn.iter().filter(|(_, a, _)| !a.is_some_and(|a| rastered.contains(&a))).map(|&(slot, _, _)| slot).collect()
}

/// A creature not heard this frame (`heard_slots`), or out of earshot (50
/// units, where `CalcVolumeAndPan` gives it no volume): its loops stopped,
/// as one out of earshot has its continuous sound stopped
/// (`VICSprite::Process` with a volume of 0), its trigger sounds with it
/// (`CSprite::stop_sounds`: a wing beat is a loop, which the console left
/// playing at its last volume as its creature flew off, Heirloom petition
/// 3108), and its tripped sound triggers let go unplayed, as a creature in
/// no slot trips none.
fn hush(cs: &mut CSprite<Ee>, s: &mut crate::sound::Sound) {
    cs.stop_sounds(&mut s.sink());
    for i in 0..cs.h.triggers.len() {
        cs.h.reset_trigger(i);
    }
}

/// `ApplyLook`'s `SetVisible`: a creature whose `Flag1` is up (state byte
/// 154's bit 1, an invisible one: the reference server sets it on the caster's own
/// channel) has its skins hidden (`VIClientPart06D00::Apply`'s
/// `SetSkinsVisible`), the body and all it wears; what it holds, its helm and
/// its name stay. No creature (none sent yet) is shown.
fn skins_shown(c: Option<&net::entity::Creature>) -> bool {
    c.is_none_or(|c| c.flags262 & 1 == 0)
}

/// Whether the walker's plain body (the human the walk is built on) is drawn:
/// only with no server (a walk of the world alone). In play the player is
/// the server's entity for it, dressed (`Play::place_self`), as CLIENT's
/// player is its `VIEntity`'s sprite, which there is none of before the
/// entity's first update: the plain human had shown in its place between
/// the world entry and that update, or a world change and the next (F3
/// 20261028-231959, a gnome drawn a human first).
pub fn plain_body_shown(play: Option<&Play>) -> bool {
    play.is_none()
}

/// The walker's body as the game rasters the player's actor: hidden past its
/// off distance from the camera (`VIScene::RasterActor`), and of an LOD body
/// the level its centre's distance picks (`VILODSprite::Raster`), both from
/// no farther than the game's camera could be (`lod::eye`). `matrix` is the
/// centre transform `Walker::pose` returns. Whether it is shown.
pub fn place_body(body: &mut GpuModel, walker: &Walker, matrix: [[f32; 4]; 4]) -> bool {
    let at = walker.cam.walk.phys.smooth_location();
    let eye = crate::lod::eye(&walker.cam, &walker.eye.position);
    let shown = crate::lod::within(&at, &eye, crate::lod::off_dist(&body.lod_dists));
    crate::lod::place(body, &glam_to_matrix(matrix), &eye);
    body.visible = shown;
    shown
}

/// `ApplyLook` on body `id`'s model (built from it in the library's view
/// now, `cs` its sprite): the look's textures and tints on the layers the
/// sprite's text slots name, by the tables `t`; and, for a player's character
/// (`player`: the pregame's figures, and a creature whose name colour is a
/// player's, 2), on a body with no text slot at all, the armour laid on as a
/// human wears it (`slotless`). An NPC keeps the look the PS2 gave it (the
/// user, 2026-11-08: "Players only").
pub(crate) fn dress_look(lib: &Library, id: i32, model: &mut esf::Model, cs: &CSprite<Ee>, look: &vi::cust::Look, helm_worn: bool, t: &vi::cust::Tables, player: bool) {
    let has = |id: u32| lib.surface(id as i32).is_some();
    dress(model, &vi::cust::apply_look_with(cs, look, helm_worn, has, t));
    if player {
        crate::slotless::dress(lib, id, model, cs, look, helm_worn, has, t);
        crate::racebody::drop_own_weapons(model, id as u32);
        if helm_worn {
            crate::racebody::hide_hair(model, id as u32);
        }
    }
}

/// Puts layer changes onto the batches of the palette entries they name.
pub(crate) fn dress(model: &mut esf::Model, changes: &[vi::cust::LayerChange]) {
    for ch in changes {
        for b in model.batches.iter_mut().filter(|b| b.material == ch.entry) {
            if let Some(l) = b.layers.get_mut(ch.layer as usize) {
                if let Some(t) = ch.texture {
                    l.texture = t as i32;
                }
                if let Some(c) = ch.color {
                    l.color = c;
                }
            }
        }
    }
}

/// A column-major matrix back into the row-vector `Matrix44`.
fn glam_to_matrix(m: [[f32; 4]; 4]) -> Matrix44<Ee> {
    let mut out = Matrix44::<Ee>::identity();
    for (r, row) in out.m.iter_mut().enumerate() {
        row.x = F::new(m[r][0]);
        row.y = F::new(m[r][1]);
        row.z = F::new(m[r][2]);
        row.w = F::new(m[r][3]);
    }
    out
}

/// The chat log as labels, bottom left, newest lowest, and the line being
/// typed below it. A stand-in for `VIWndGame`'s chat window, which is not
/// ported: the lines, their colours and the font are the game's.
pub fn chat_labels(play: &Play, text: &render::text::Text, size: (u32, u32)) -> Vec<render::text::Label> {
    let k = size.1 as f32 / render::text::SCREEN_H;
    let line = (text.height() as f32 + 2.0) * k;
    let mut out = Vec::new();
    // With the HUD the chat box shows the lines; only the line being typed
    // is drawn here.
    let mut rows: Vec<(String, [f32; 4])> = if play.hud.is_some() { Vec::new() } else { play.chat.iter().cloned().collect() };
    if let Some(t) = &play.typing {
        rows.push((format!("> {t}_"), [1.0, 1.0, 0.6, 1.0]));
    }
    if play.hud.is_none()
        && let Some(name) = play.target_name()
    {
        out.push(render::text::Label { at: [0.0, 1.0 - (24.0 * k) / size.1 as f32 * 2.0, 0.0], color: [1.0, 1.0, 1.0, 1.0], text: name, size: 1.0 });
    }
    let n = rows.len();
    for (i, (s, c)) in rows.into_iter().enumerate() {
        let w = text.width(&s) as f32 * k;
        let x = 12.0 * k + w / 2.0;
        let y = size.1 as f32 - 12.0 * k - line * (n - i) as f32 + line / 2.0;
        let ndc = [x / size.0 as f32 * 2.0 - 1.0, 1.0 - y / size.1 as f32 * 2.0, 0.0];
        out.push(render::text::Label { at: ndc, color: c, text: s, size: 1.0 });
    }
    out
}

/// `VINameSprite::Raster`'s plates kept, at most this many: its 24, one for
/// each of the game's entity slots.
pub const NAME_PLATES_GAME: usize = 24;

/// How this frame's name plates are kept and sized (`labels`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateView {
    /// where a plate's distance is measured from: no farther than the
    /// game's camera could be (`lod::eye`), so zooming out keeps the names
    /// the console showed round the player
    pub eye: glam::Vec3,
    /// how far from it a plate is kept: `VINameSprite::Raster`'s 22, or the
    /// options' Name Distance
    pub distance: f32,
    /// every plate's size against the game's (`lod::plate_scale`)
    pub scale: f32,
    /// at most this many: the game's 24, or as many as NPC/PC Display keeps
    /// in view
    pub most: usize,
    /// Overlapping Names Show: every plate kept, a plate that meets a
    /// nearer one's included (the game's `RasterDeferred` drops it: Hide)
    pub overlap: bool,
    /// The storms' fog (near, far and its look; `weather_zones::fog`): a
    /// plate fades out across it and is gone past it, as much as its look
    pub fog: Option<(f32, f32, f32)>,
}

impl PlateView {
    /// The game's, from `eye`: within 22, at its size, at most 24, a plate
    /// that meets a nearer one's dropped.
    #[cfg(test)]
    pub fn game(eye: glam::Vec3) -> PlateView {
        PlateView { eye, distance: crate::settings::NAME_DISTANCE_GAME as f32, scale: 1.0, most: NAME_PLATES_GAME, overlap: false, fog: None }
    }

    /// This frame's for the walker's camera `cam` at `eye` in a window
    /// `size`: from `lod::eye`, to Name Distance, at the zoom's size
    /// (`lod::plate_scale`), at most the entity slots NPC/PC Display keeps,
    /// overlapping or not as Overlapping Names says.
    pub fn of(cam: &vi::camera::WalkCamera<Ee>, eye: &Vect3<Ee>, size: (u32, u32)) -> PlateView {
        let k = size.1 as f32 / render::text::SCREEN_H;
        PlateView {
            eye: glam::Vec3::from(crate::lod::eye(cam, eye).to_array()),
            distance: crate::settings::name_distance(),
            scale: crate::lod::plate_scale(cam, eye, k) * (crate::settings::client().display_ui().nameplate_scale as f32 / 100.0),
            most: crate::settings::entity_slots().max(NAME_PLATES_GAME),
            overlap: crate::settings::overlapping_names(),
            fog: None,
        }
    }
}

/// `VINameSprite::Raster` and `RasterDeferred` for a frame seen through
/// `view_proj`, kept as `view` says: plates within its distance of its eye
/// (the squared view-space length plus w² under the distance squared: the
/// game's 22, from the game's camera), at most its `most`, nearest first,
/// each dropped if its rect on the PS2's 640x448 screen (at the view's
/// scale) meets one already kept (`VIRect::Intersects`, inclusive); with
/// Overlapping Names Show (`overlap`) none is dropped, and they come
/// farthest first, so the nearest is drawn over the rest (a plate tests the
/// scene's depth but writes none: the order decides between plates).
pub fn labels(plates: &[Plate], view: &PlateView, view_proj: glam::Mat4, text: &render::text::Text) -> Vec<render::text::Label> {
    labels_by(plates, view, view_proj, |s| text.width(s), text.height())
}

/// `labels` with the font's measures: a string's `width` and the `height`,
/// in the PS2's pixels.
fn labels_by(plates: &[Plate], view: &PlateView, view_proj: glam::Mat4, width: impl Fn(&str) -> u32, height: u32) -> Vec<render::text::Label> {
    // a tag where the name would be and its name a line above it, the line
    // the font's height at the plates' size (`Text::vertices`: a pixel of the
    // PS2's 448 lines is 2 / 448 high)
    let line = 2.0 * height as f32 * view.scale / render::text::SCREEN_H;
    let mut out = Vec::new();
    for (w, ndc, p, fade) in kept_plates(plates, view, view_proj, width, height) {
        let up = if p.tag.is_some() { line } else { 0.0 };
        let color = [p.color[0], p.color[1], p.color[2], p.color[3] * fade];
        out.push(render::text::Label { at: [ndc.x, ndc.y + up, ndc.z], color, text: p.name.clone(), size: 1.0 });
        if let Some(t) = &p.tag {
            out.push(render::text::Label { at: ndc.to_array(), color, text: t.clone(), size: tag_size(height) });
        }
        // the quest mark over the name: its centre half the name's line and
        // half its own above the name's, and a little more
        if let Some(sign) = p.mark.and_then(net::headmarks::sign) {
            let size = mark_size(w);
            let at = ndc.y + up + line * (0.5 + 0.5 * size + 0.15);
            let mut color = MARK_COLOR;
            color[3] *= fade;
            out.push(render::text::Label { at: [ndc.x, at, ndc.z], color, text: sign.into(), size });
        }
    }
    out
}

/// One plate's Debuff Icons (petition 2997) where `debuff_marks` placed them:
/// the point under the plate their row hangs from, centred, in normalised
/// device coordinates (y up), the plates' size (`PlateView::scale`), the
/// plate's fade in a storm's fog, and the icons with their ms left.
#[derive(Clone, Debug, PartialEq)]
pub struct DebuffMark {
    pub at: [f32; 2],
    pub scale: f32,
    pub fade: f32,
    pub icons: Vec<(u32, u32)>,
}

/// The plates `labels` keeps that carry Debuff Icons, each its row's place
/// under its lowest line (the name, or a merc's tag under it): the same plates
/// as the names drawn, so a creature whose name is dropped (past Name Distance,
/// behind a nearer plate) has no icons either.
pub fn debuff_marks(plates: &[Plate], view: &PlateView, view_proj: glam::Mat4, text: &render::text::Text) -> Vec<DebuffMark> {
    debuff_marks_by(plates, view, view_proj, |s| text.width(s), text.height())
}

fn debuff_marks_by(plates: &[Plate], view: &PlateView, view_proj: glam::Mat4, width: impl Fn(&str) -> u32, height: u32) -> Vec<DebuffMark> {
    if plates.iter().all(|p| p.debuffs.is_empty()) {
        return Vec::new();
    }
    let line = 2.0 * height as f32 * view.scale / render::text::SCREEN_H;
    kept_plates(plates, view, view_proj, width, height)
        .into_iter()
        .filter(|(_, _, p, _)| !p.debuffs.is_empty())
        .map(|(_, ndc, p, fade)| {
            // the lowest line's foot: the name's, or the tag's (a smaller line at the name's place)
            let half = if p.tag.is_some() { 0.5 * line * tag_size(height) } else { 0.5 * line };
            DebuffMark { at: [ndc.x, ndc.y - half], scale: view.scale, fade, icons: p.debuffs.clone() }
        })
        .collect()
}

/// A Debuff Icon's side, the gap under the plate and between icons, and how
/// many go in a row, at the plates' size 1 (the HUD's frame's pixels: the
/// buff window's icons are 32, the group bars' tiny ones 10).
const DEBUFF_ICON: f32 = 14.0;
const DEBUFF_GAP: f32 = 1.0;
const DEBUFF_PER_ROW: usize = 6;

/// The rectangles (x, y, width, height, in the HUD's frame) of a mark's icons:
/// `DEBUFF_PER_ROW` to a row, each row centred under the plate, the first
/// `DEBUFF_GAP` under it; the scale the plates' (no smaller than half).
pub fn debuff_rects(m: &DebuffMark, size: (u32, u32)) -> Vec<[f32; 4]> {
    let top = render::ui::frame_from_ndc(size, m.at);
    let k = m.scale.max(0.5);
    let (side, gap) = (DEBUFF_ICON * k, DEBUFF_GAP * k);
    let mut out = Vec::with_capacity(m.icons.len());
    for (row, chunk) in m.icons.chunks(DEBUFF_PER_ROW).enumerate() {
        let w = chunk.len() as f32 * side + (chunk.len() - 1) as f32 * gap;
        let y = top[1] + gap + row as f32 * (side + gap);
        for i in 0..chunk.len() {
            out.push([top[0] - w / 2.0 + i as f32 * (side + gap), y, side, side]);
        }
    }
    out
}

/// A mark's quads (`debuff_rects`), cut only to the target (`push_whole`'s
/// kind, as they float over the world): each icon on a translucent dark tile
/// (`white` tinted, as the group bars' tiny icons sit on theirs) and whole, and
/// with `timers` (Buff Timers) its time left at its foot as the buff window's
/// icons carry it (`buffwnd::short_time`; outlined in black, white, yellow in
/// its last minute; none for no end), each at the plate's fade. An icon the
/// layer lacks is left out.
pub fn debuff_quads(ui: &render::ui::Ui, assets: &crate::ui::UiAssets, marks: &[DebuffMark], size: (u32, u32), timers: bool) -> Vec<render::ui::Quad> {
    let whole = |tex: usize, r: [f32; 4], color: [f32; 4]| render::ui::Quad {
        tex,
        blend: 0,
        pos: [[r[0], r[1]], [r[0] + r[2], r[1]], [r[0] + r[2], r[1] + r[3]], [r[0], r[1] + r[3]]],
        uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        color,
        clip: Some(render::ui::WHOLE),
    };
    let mut out = Vec::new();
    for m in marks {
        for (r, &(icon, left)) in debuff_rects(m, size).into_iter().zip(&m.icons) {
            let Some(tex) = assets.surface(icon) else { continue };
            if let Some(white) = assets.white {
                out.push(whole(white, [r[0] - 1.0, r[1] - 1.0, r[2] + 2.0, r[3] + 2.0], [0.0, 0.0, 0.0, 0.5 * m.fade]));
            }
            out.push(whole(tex, r, [1.0, 1.0, 1.0, m.fade]));
            let t = crate::buffwnd::short_time(left);
            let Some(font) = assets.font.filter(|_| timers && !t.is_empty()) else { continue };
            let fh = ui.fonts[font].height.max(1) as f32;
            let h = (r[3] * 0.6).max(8.0);
            let scale = h / fh;
            let w = crate::ui::wide(&t);
            let tw = ui.fonts[font].string_width(&w) as f32 * scale;
            let (x, y) = (r[0] + r[2] - tw, r[1] + r[3] - h + 1.0);
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                out.extend(ui.text_quads(font, x + dx, y + dy, scale, [0.0, 0.0, 0.0, 0.9 * m.fade], &w));
            }
            let color = if t.ends_with('s') { [1.0, 0.9, 0.3, m.fade] } else { [1.0, 1.0, 1.0, m.fade] };
            out.extend(ui.text_quads(font, x, y, scale, color, &w));
        }
    }
    for q in &mut out {
        q.clip = Some(render::ui::WHOLE);
    }
    out
}

/// The plates `labels` keeps, in the order they are drawn: each one's clip
/// depth, its point in normalised device coordinates, the plate and its fade.
fn kept_plates<'a>(plates: &'a [Plate], view: &PlateView, view_proj: glam::Mat4, width: impl Fn(&str) -> u32, height: u32) -> Vec<(f32, glam::Vec3, &'a Plate, f32)> {
    let mut queued = Vec::new();
    let reach = view.distance * view.distance;
    for p in plates {
        let at = glam::Vec3::from(p.at);
        if reach <= (at - view.eye).length_squared() + 1.0 || queued.len() >= view.most {
            continue;
        }
        // faded in a storm's fog, gone past it (`weather_zones::plate_alpha`)
        let fade = crate::weather_zones::plate_alpha(view.fog, (at - view.eye).length());
        if fade < 0.01 {
            continue;
        }
        // in doubles, as the models' view-projection is made eye-relative
        // (`Renderer::draw_in`): at Freeport's x 25,300 a float steps 2 mm,
        // and a plate's depth projected in floats came out up to that far
        // from the models' it is tested against, by a different amount each
        // frame, so where a head reached a name's depth its edge flickered
        // (F3 20261025-025540)
        let clip = (view_proj.as_dmat4() * at.as_dvec3().extend(1.0)).as_vec4();
        if clip.w <= 0.0 {
            continue;
        }
        let ndc = clip.truncate() / clip.w;
        let (qx, qy) = ((ndc.x * 320.0 + 320.0) as i32, (-ndc.y * 224.0 + 224.0) as i32);
        let w = (width(&p.name) as f32 * view.scale).round() as i32;
        let h = (height as f32 * view.scale).round() as i32;
        let mut min = (qx - (w >> 1), qy - (h >> 1));
        let mut max = (min.0 + w, min.1 + h);
        // a quest mark over the name (and its tag): the rect takes it in
        if p.mark.is_some() {
            min.1 -= (height as f32 * mark_size(clip.w) * view.scale).round() as i32;
        }
        // a tag (`mercplay`): it sits where the name would, the name a line
        // above it, both clear of the head (the owner, 2026-11-11: under the
        // name it covered the merc's head); the plate's rect takes both in
        if let Some(t) = &p.tag {
            let tw = (width(t) as f32 * tag_size(height) * view.scale).round() as i32;
            min.1 -= h;
            if tw > w {
                (min.0, max.0) = (qx - (tw >> 1), qx - (tw >> 1) + tw);
            }
        }
        queued.push((clip.w, min, max, ndc, p, fade));
    }
    // nearest first, but a plate with a quest mark ahead of every plate
    // without one: a quest giver behind a nearer creature whose plate meets
    // his (a servant at his side) kept his plate and its mark, the nearer
    // name dropped instead (Live petition 5758: the "!" over a giver with
    // his servant in front of him was never drawn); among marked plates, and
    // among unmarked ones, the game's order
    queued.sort_by(|a, b| b.4.mark.is_some().cmp(&a.4.mark.is_some()).then(a.0.total_cmp(&b.0)));
    /// A kept plate: its depth, its rect's corners, where it is drawn, what.
    type Kept<'a> = (f32, (i32, i32), (i32, i32), glam::Vec3, &'a Plate, f32);
    let mut kept: Vec<Kept> = Vec::new();
    for (w, min, max, ndc, p, fade) in queued {
        let meets = !view.overlap && kept.iter().any(|k| !(min.0 > k.2.0 || max.0 < k.1.0 || min.1 > k.2.1 || max.1 < k.1.1));
        if !meets {
            kept.push((w, min, max, ndc, p, fade));
        }
    }
    // drawn nearest first again, whatever went first above
    kept.sort_by(|a, b| a.0.total_cmp(&b.0));
    if view.overlap {
        kept.reverse();
    }
    kept.into_iter().map(|(w, _, _, ndc, p, fade)| (w, ndc, p, fade)).collect()
}

/// How much smaller a merc's tag is drawn than its name: two of the font's
/// pixels off its `height` (a GM's petition 1587, 2026-11-11:
/// "Lower the font size of mercenary display tags by 2"), the name the
/// font's own size.
fn tag_size(height: u32) -> f32 {
    height.saturating_sub(TAG_SMALLER).max(1) as f32 / height.max(1) as f32
}

/// The font pixels a merc's tag is smaller than its name (petition 1587).
const TAG_SMALLER: u32 = 2;

/// `CalcSlotWorldTransform(slot)`'s translation: the slot's node under the
/// centre transform `m`; None when the sprite lacks the slot (the game then
/// takes the actor's own transform, no offset).
fn slot_point(cs: &CSprite<Ee>, slot: usize, m: &Matrix44<Ee>) -> Option<[f32; 3]> {
    let node = *cs.node_ids.get(slot)?;
    let n = cs.h.nodes.get(usize::try_from(node).ok()?)?;
    Some(Matrix44::mul(&n.world, m).mul_point(&Vect3::of(0.0, 0.0, 0.0)).to_array())
}

fn look_of(c: &net::entity::Creature) -> vi::cust::Look {
    vi::cust::Look {
        armor: c.armor,
        armor_tint: c.armor_tint,
        hair: c.hair,
        face: c.face,
        robe: c.robe as i8,
        robe_tint: c.robe_tint,
        // the live game's channel's colours, when the server sends its look
        armor_color: c.colors.map(|l| l.armor),
        robe_color: c.colors.map(|l| l.robe),
        // the held items' (`aura`)
        item_color: c.colors.map(|l| l.items),
        // go-eqoa-server's trims
        trim_color: c.colors.map(|l| l.trim),
    }
}

fn v3(a: [f32; 3]) -> Vect3<Ee> {
    Vect3::of(a[0], a[1], a[2])
}

/// The camera's heading (the eye's direction's, `GetHPR`): what the HUD's
/// compass turns by, and the map's dart with Map Pointer on Camera.
fn camera_heading(walker: &Walker) -> f32 {
    walker.eye.direction.get_hpr().0.0
}

/// Where the walk stands now (`self.player.pos` changes only on a move).
fn walker_at(walker: &Walker) -> [f32; 3] {
    let p = walker.cam.walk.phys.position;
    [p.x.0, p.y.0, p.z.0]
}

/// The scale an entity's actor has: the channel's, as it is drawn (1 for
/// none).
fn actor_scale(s: f32) -> F<Ee> {
    F::new(if s > 0.0 { s } else { 1.0 })
}

/// One entity's actor kept as `want` says: let go when its entity went or
/// another took the slot (`ReleaseActor`), made with its model's sprite
/// (`CreateActor`), its sprite made again when the model or its art changed
/// (`SetActorSprite`), placed (`SetActorTransform`, when it moved: the rooms
/// it is in are those it was in), its copy dead or alive as its sprite. The
/// actor kept, and whether it was made now.
fn place_actor(w: &mut vi::world::World<Ee>, lib: &Library, had: Option<EntityActor>, want: Option<ActorAt>) -> (Option<EntityActor>, bool) {
    let had = match (had, &want) {
        (Some(a), Some(n)) if a.id == n.id => Some(a),
        (Some(a), _) => {
            w.release_actor(a.actor);
            None
        }
        (None, _) => None,
    };
    let Some(n) = want else { return (None, false) };
    let sprite = |w: &mut vi::world::World<Ee>| lib.with_view(n.era, || lib.lookup(n.model as i32)).and_then(|r| w.find_sprite(lib, r));
    let (a, made) = match had {
        None => {
            let Some(s) = sprite(w) else { return (None, false) };
            (EntityActor { id: n.id, actor: w.create_actor(n.at, n.hpr, n.scale, s), model: n.model, era: n.era }, true)
        }
        Some(mut a) => {
            if a.model != n.model || a.era != n.era {
                let Some(s) = sprite(w) else {
                    w.release_actor(a.actor);
                    return (None, false);
                };
                w.set_actor_sprite(a.actor, s);
                (a.model, a.era) = (n.model, n.era);
            }
            let now = &w.actors[a.actor];
            if now.location.to_array() != n.at.to_array() || now.hpr.to_array() != n.hpr.to_array() || now.scale.bits() != n.scale.bits() {
                w.set_actor_transform(a.actor, n.hpr, n.scale, n.at);
            }
            (a, false)
        }
    };
    w.set_actor_dead(a.actor, n.dead);
    (Some(a), made)
}

#[cfg(test)]
mod entity_actors {
    use super::*;
    use vi::coll::CollSphere;
    use vi::scene::{Filter, FilterKind};
    use vi::world::World;

    const SIGNPOST: u32 = 0x6A82352C;
    const HUMAN: u32 = 0x70D898C6;
    /// the reference server's blocker: a box of collision, nothing to draw.
    const BLOCKER: u32 = 0x6F412342;

    /// TUNARIA's zones round Freeport's open ground and CHAR.ESF, and the
    /// world's file; None without the disc.
    fn freeport_lib(x: f32, z: f32) -> Option<(Library, usize)> {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return None;
        }
        let mut lib = Library::new();
        let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
        lib.add("CHAR.ESF", crate::stream::open_file(&iso, "CHAR.ESF").unwrap());
        let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
        crate::stream::fill(&mut lib, w, x, z, &mut src);
        Some((lib, w))
    }

    /// `freeport_lib`, and the collision world made of it.
    fn freeport(x: f32, z: f32) -> Option<(Library, World<Ee>)> {
        let (lib, w) = freeport_lib(x, z)?;
        let world = World::load(&lib, w)?;
        Some((lib, world))
    }

    /// What a walk's sweep across (x, z) at body height meets: the actor, or
    /// -2 for nothing.
    fn meets(w: &mut World<Ee>, x: f32, z: f32) -> i32 {
        let y = crate::walker::ground(w, x, z).unwrap();
        let mut s = CollSphere::<Ee>::default();
        s.init(Vect3::of(x - 4.0, y + 1.2, z), Vect3::of(x + 4.0, y + 1.2, z), F::new(0.6));
        let mut f = Filter::new(FilterKind::Scene, -1);
        if w.collide_sphere(&mut s, &mut f) { f.hit_actor } else { -2 }
    }

    /// A creature's sound triggers are kept only where the console trips them
    /// (F3 pass 25, sound cutting out in a crowd): `VIHSprite::Process` runs
    /// for the actors `VIScene::RasterActor` rasters, so a creature 10 behind
    /// the camera on Freeport's open ground is among the unrastered and one
    /// 10 ahead is not; turned round, the other way about. The controls: a
    /// slot with no actor counts as unrastered, and one past its off distance
    /// (8 here) too, ahead or not.
    #[test]
    fn a_creature_behind_the_camera_trips_no_sound() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, file)) = freeport_lib(x, z) else { return };
        let mut w = Walker::arrive(World::load(&lib, file).unwrap(), crate::walker::Spawn::ground(x, z, 0.0));
        let eye = w.eye.position;
        let dir = w.eye.direction;
        let (ex, ez) = (eye.x.0, eye.z.0);
        let (dx, dz) = {
            let n = (dir.x.0 * dir.x.0 + dir.z.0 * dir.z.0).sqrt();
            (dir.x.0 / n, dir.z.0 / n)
        };
        let ground = |w: &mut Walker, x: f32, z: f32| [x, crate::walker::ground(&mut w.scene, x, z).unwrap(), z];
        let ahead = ground(&mut w, ex + dx * 10.0, ez + dz * 10.0);
        let behind = ground(&mut w, ex - dx * 10.0, ez - dz * 10.0);
        let mut p = super::commands::play();
        for (slot, id, at) in [(3usize, 0x30u32, ahead), (4, 0x40, behind)] {
            p.entities.slots[slot] = Some(net::entity::Entity { id, kind: net::entity::TYPE_CREATURE, model: HUMAN, drawn_model: HUMAN, scale: 1.0, pos: at, actor_pos: at, creature: Some(net::entity::Creature::default()), ..Default::default() });
        }
        p.place_actors(&mut w, &lib);
        let (a3, a4) = (p.actors[3].map(|a| a.actor), p.actors[4].map(|a| a.actor));
        assert!(a3.is_some() && a4.is_some(), "both have their actors");
        let eye_g = glam::Vec3::new(eye.x.0, eye.y.0, eye.z.0);
        let view = |d: glam::Vec3| crate::walker::projection_to(4.0 / 3.0, 300.0) * glam::camera::rh::view::look_to_mat4(eye_g, d, glam::Vec3::Y);
        let forward = glam::Vec3::new(dir.x.0, dir.y.0, dir.z.0);
        // the same look down, turned round
        let back = glam::Vec3::new(-dir.x.0, dir.y.0, -dir.z.0);
        let lod_eye = crate::lod::eye(&w.cam, &w.eye.position);
        let off = F::<Ee>::new(100.0);
        let drawn = [(3usize, a3, off), (4, a4, off)];
        assert_eq!(unrastered(&mut w.scene, &drawn, view(forward), eye_g, &lod_eye), vec![4], "the one behind trips nothing");
        assert_eq!(unrastered(&mut w.scene, &drawn, view(back), eye_g, &lod_eye), vec![3], "turned round, the other");
        assert_eq!(unrastered(&mut w.scene, &[(3, None, off)], view(forward), eye_g, &lod_eye), vec![3], "the control: no actor");
        assert_eq!(unrastered(&mut w.scene, &[(3, a3, F::new(8.0))], view(forward), eye_g, &lod_eye), vec![3], "the control: past its off distance");
    }

    /// The creatures heard (`heard_slots`): the 24 nearest the listener where
    /// they are drawn, the player's own never among them. The controls: 24
    /// and fewer are every one, and a tie keeps the lower slot.
    #[test]
    fn the_24_nearest_creatures_are_heard() {
        let at = |d: f32| net::entity::Entity { id: 1000 + d as u32, kind: net::entity::TYPE_CREATURE, actor_pos: [d, 0.0, 0.0], ..Default::default() };
        let listener = Vect3::of(0.0, 0.0, 0.0);
        // 30 creatures 1..30 away in slots 30 down to 1, the player in slot 0
        let mut slots: Vec<Option<net::entity::Entity>> = vec![None; MAX_SLOTS];
        slots[0] = Some(net::entity::Entity { id: 0x100, ..at(0.0) });
        for k in 1..=30 {
            slots[31 - k] = Some(at(k as f32));
        }
        let heard = heard_slots(&slots, Some(0x100), &listener);
        let who: Vec<usize> = (0..MAX_SLOTS).filter(|&k| heard[k]).collect();
        assert_eq!(who, (7..=30).collect::<Vec<usize>>(), "the 24 nearest (1 to 24 away: slots 30 down to 7)");
        assert!(!heard[0], "never the player's own");
        // 24, then 20: every one
        for n in [24usize, 20] {
            let mut few: Vec<Option<net::entity::Entity>> = vec![None; MAX_SLOTS];
            for k in 0..n {
                few[k * 3] = Some(at(100.0 + k as f32));
            }
            assert_eq!(heard_slots(&few, None, &listener).iter().filter(|&&h| h).count(), n, "{n}: every one");
        }
        // a tie at the 24th: the lower slot
        let mut tie: Vec<Option<net::entity::Entity>> = vec![None; MAX_SLOTS];
        for k in 0..25 {
            tie[k] = Some(at(if k < 23 { k as f32 } else { 50.0 }));
        }
        let h = heard_slots(&tie, None, &listener);
        assert!(h[23] && !h[24], "the tie's lower slot");
    }

    /// A creature past the 24 or out of earshot (`hush`): its loops stopped
    /// (its continuous sound's and its trigger sound's) and its tripped
    /// triggers let go, unplayed. The control: before it, the loop plays and
    /// the trigger is tripped.
    #[test]
    fn a_creature_not_heard_is_hushed() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Some(mut s) = crate::sound::Sound::offline(&path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let Some((lib, _)) = freeport_lib(25275.0, 15766.0) else { return };
        let r = lib.lookup(HUMAN as i32).expect("CHAR.ESF has it");
        let mut cs = vi::character::load_csprite(&lib, r, &mut AnimScene::default(), &mut AnimCache::new(), &mut Rand(1)).expect("a CSprite");
        assert!(!cs.h.triggers.is_empty(), "the human has sound triggers");
        // a looped wave played as its loop
        let mut lp = vec![0x35u8; 64 * 16];
        for b in 0..64 {
            lp[b * 16] = 0x24;
            lp[b * 16 + 1] = 0;
        }
        lp[1] = 4;
        lp[63 * 16 + 1] = 3;
        let w = s.dev.create_wave(1, 64, 22050, 1.0, 0.0, 1, &lp);
        let mut link = s.audio().link();
        s.dev.flush(&mut link);
        let h = s.dev.play(w, 0, 0);
        // and as a layer's trigger sound (a wing beat: petition 3108)
        let t = s.dev.play(w, 0, 0);
        assert!(h >= 0 && s.dev.is_playing(h) && t >= 0 && s.dev.is_playing(t), "the control: the loops play");
        cs.snd.channel = h;
        cs.cur[0].flags = t;
        cs.h.triggers[0].tripped = 1;
        hush(&mut cs, &mut s);
        assert!(!s.dev.is_playing(h) && cs.snd.channel == -1, "the loop stopped");
        assert!(!s.dev.is_playing(t) && cs.cur[0].flags == -1, "the trigger's loop stopped");
        assert!(cs.h.triggers.iter().all(|t| t.tripped == 0), "the trips let go");
    }

    /// Pets Pass Through (ticket 1977): a pet's capsule (plate colour 3) is met
    /// by no walk while the row is on, as by default; turned off, it is solid
    /// again from the next frame, and on, not. The control: a creature of the
    /// world beside it (colour 0) is solid throughout.
    #[test]
    fn pets_pass_through_while_the_row_is_on() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, file)) = freeport_lib(x, z) else { return };
        let mut w = Walker::arrive(World::load(&lib, file).unwrap(), crate::walker::Spawn::ground(x + 40.0, z, 0.0));
        let (x2, z2) = (x - 12.0, z);
        let mut p = super::commands::play();
        let ground = |w: &mut Walker, x: f32, z: f32| [x, crate::walker::ground(&mut w.scene, x, z).unwrap(), z];
        let pet = |id: u32, at: [f32; 3], p256: u8| net::entity::Entity { id, kind: net::entity::TYPE_CREATURE, model: HUMAN, drawn_model: HUMAN, scale: 1.0, pos: at, actor_pos: at, creature: Some(net::entity::Creature { p256, ..Default::default() }), ..Default::default() };
        let (a, b) = (ground(&mut w, x, z), ground(&mut w, x2, z2));
        p.entities.slots[3] = Some(pet(0x30, a, 3));
        p.entities.slots[4] = Some(pet(0x40, b, 0));
        let mut c = crate::settings::client();
        assert!(c.pets_pass, "on by default");
        p.place_actors(&mut w, &lib);
        let (a3, a4) = (p.actors[3].unwrap().actor as i32, p.actors[4].unwrap().actor as i32);
        assert_eq!(meets(&mut w.scene, x, z), -2, "the pet passes");
        assert_eq!(meets(&mut w.scene, x2, z2), a4, "the control: a creature of the world is solid");
        c.pets_pass = false;
        crate::settings::set_client(c);
        p.place_actors(&mut w, &lib);
        assert_eq!(meets(&mut w.scene, x, z), a3, "off: the pet is solid");
        c.pets_pass = true;
        crate::settings::set_client(c);
        p.place_actors(&mut w, &lib);
        assert_eq!((meets(&mut w.scene, x, z), meets(&mut w.scene, x2, z2)), (-2, a4), "on again");
    }

    /// `place_actor` over an entity's time in a slot: made with its first
    /// frame, kept (the same actor) as it moves, its sprite made again when
    /// its model changes, nothing while its sprite is dead, let go for another
    /// entity in the slot (made in its place) and when the slot empties; a
    /// model not on the disc makes none. Each step is read back off the
    /// collision world: what a walk's sweep where the entity stands meets.
    /// The control: open ground, before and after.
    #[test]
    fn an_entity_has_an_actor_while_it_is_drawn() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, mut w)) = freeport(x, z) else { return };
        let (x2, z2) = (x - 8.0, z);
        assert_eq!((meets(&mut w, x, z), meets(&mut w, x2, z2)), (-2, -2), "the control: open ground");
        let at = |w: &mut World<Ee>, x: f32, z: f32| Vect3::of(x, crate::walker::ground(w, x, z).unwrap(), z);
        let want = |w: &mut World<Ee>, id: u32, model: u32, (x, z): (f32, f32), dead: bool| {
            let p = at(w, x, z);
            Some(ActorAt { id, model, era: lib.view(), at: p, hpr: Vect3::default(), scale: F::ONE, dead })
        };

        let n = want(&mut w, 7, SIGNPOST, (x, z), false);
        let (a, made) = place_actor(&mut w, &lib, None, n);
        let a = a.expect("made");
        assert!(made && a.id == 7 && a.model == SIGNPOST);
        assert_eq!(meets(&mut w, x, z), a.actor as i32);
        let n = want(&mut w, 7, SIGNPOST, (x, z), false);
        let (b, made) = place_actor(&mut w, &lib, Some(a), n);
        assert_eq!((b.map(|b| b.actor), made), (Some(a.actor), false), "kept");

        // moved: the same actor where it is now
        let n = want(&mut w, 7, SIGNPOST, (x2, z2), false);
        let (b, _) = place_actor(&mut w, &lib, b, n);
        assert_eq!(b.map(|b| b.actor), Some(a.actor));
        assert_eq!((meets(&mut w, x, z), meets(&mut w, x2, z2)), (-2, a.actor as i32), "moved");

        // another model: its sprite made again
        let human = w.find_sprite(&lib, lib.lookup(HUMAN as i32).unwrap()).unwrap();
        let n = want(&mut w, 7, HUMAN, (x2, z2), false);
        let (b, _) = place_actor(&mut w, &lib, b, n);
        assert_eq!(b.map(|b| b.model), Some(HUMAN));
        assert_eq!(w.actors[a.actor].sprite, Some(human));
        assert_eq!(meets(&mut w, x2, z2), a.actor as i32);

        // dead, then alive (a dump)
        let n = want(&mut w, 7, HUMAN, (x2, z2), true);
        let (b, _) = place_actor(&mut w, &lib, b, n);
        assert_eq!(meets(&mut w, x2, z2), -2, "a corpse");
        let n = want(&mut w, 7, HUMAN, (x2, z2), false);
        let (b, _) = place_actor(&mut w, &lib, b, n);
        assert_eq!(meets(&mut w, x2, z2), a.actor as i32);

        // another entity in the slot: the first let go, the second made
        let n = want(&mut w, 8, SIGNPOST, (x, z), false);
        let (c, made) = place_actor(&mut w, &lib, b, n);
        let c = c.unwrap();
        assert!(made && c.id == 8);
        assert_eq!((meets(&mut w, x, z), meets(&mut w, x2, z2)), (c.actor as i32, -2), "the first gone");

        // the slot empty: let go
        assert_eq!(place_actor(&mut w, &lib, Some(c), None).0.map(|c| c.id), None);
        assert_eq!((meets(&mut w, x, z), meets(&mut w, x2, z2)), (-2, -2), "the control: open ground again");

        // a model the disc does not have: no actor
        let count = w.actors.len();
        let n = want(&mut w, 9, 0x1234_5678, (x, z), false);
        assert_eq!(place_actor(&mut w, &lib, None, n), (None, false));
        assert_eq!(w.actors.len(), count);
    }

    /// An entity's actor is of the body the game draws (`GetModel()` as
    /// `Changed` keeps it), off the channel's own bytes: a signpost sent with
    /// a blocker's model in `model2` is the blocker; `model2` cleared, still
    /// the blocker (the old `m_model` equals the new `GetModel()`); the
    /// model changed, a human. The control: the model's own sprite, which the
    /// actor had before `model2` was read.
    #[test]
    fn an_actor_is_of_the_body_drawn() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, world)) = freeport(x, z) else { return };
        let mut w = Walker::arrive(world, crate::walker::Spawn::ground(x, z, 0.0));
        let mut p = super::commands::play();
        let sprite_of = |w: &mut Walker, id: u32| w.scene.find_sprite(&lib, lib.lookup(id as i32).unwrap());
        let (post, blocker, human) = (sprite_of(&mut w, SIGNPOST), sprite_of(&mut w, BLOCKER), sprite_of(&mut w, HUMAN));
        assert!(post.is_some() && blocker.is_some() && human.is_some() && post != blocker, "the control: three sprites");
        let mut send = |p: &mut Play, w: &mut Walker, model: u32, model2: u32| {
            let mut v = vec![0u8; 162];
            v[0] = 1;
            v[1..5].copy_from_slice(&0x0135_5d7eu32.to_le_bytes());
            v[5] = net::entity::TYPE_CREATURE;
            v[28..32].copy_from_slice(&model.to_le_bytes());
            v[32..36].copy_from_slice(&model2.to_le_bytes());
            let id = p.session.self_id;
            p.entities.channel(3, &v, id, 0, UPDATE_RATE, |_| {});
            p.place_actors(w, &lib);
            p.actors[3].map(|a| w.scene.actors[a.actor].sprite).flatten()
        };
        assert_eq!(send(&mut p, &mut w, SIGNPOST, 0), post, "the control: the model's own");
        assert_eq!(send(&mut p, &mut w, SIGNPOST, BLOCKER), blocker, "model2: drawn in its place");
        assert_eq!(send(&mut p, &mut w, SIGNPOST, 0), blocker, "model2 cleared: still drawn");
        assert_eq!(send(&mut p, &mut w, HUMAN, 0), human, "the model changed");
    }

    /// Heirloom petition 3470: the rings round a blocker standing in for a sign
    /// (Graumord's, scale 0.6) go at the top of its box, 1.5 over its origin on
    /// the ground, not in the dirt; at scale 1 2.5 over. The control: an entity
    /// of model 0 (no actor) gets no lift, the game's position kept.
    #[test]
    fn a_blockers_rings_sit_on_top_of_its_box() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, file)) = freeport_lib(x, z) else { return };
        let mut w = Walker::arrive(World::load(&lib, file).unwrap(), crate::walker::Spawn::ground(x, z, 0.0));
        let mut p = super::commands::play();
        let at = [x, 54.1, z];
        for (model, scale, want) in [(BLOCKER, 0.6f32, Some(1.5f32)), (BLOCKER, 1.0, Some(2.5)), (0, 1.0, None)] {
            let creature = Some(net::entity::Creature::default());
            p.entities.slots[3] = Some(net::entity::Entity { id: 0x0135_5d7e, kind: net::entity::TYPE_CREATURE, model, drawn_model: model, scale, pos: at, actor_pos: at, creature, ..Default::default() });
            p.place_actors(&mut w, &lib);
            let got = p.blocker_ring_at(&w, 3, at).map(|r| r[1] - at[1]);
            match (got, want) {
                (Some(g), Some(t)) => assert!((g - t).abs() < 0.01, "model {model:#x} at {scale}: lifted {g}, want {t}"),
                (None, None) => {}
                _ => panic!("model {model:#x} at {scale}: lifted {got:?}, want {want:?}"),
            }
        }
    }

    /// the reference server's blockers (F3 20261028-233048, an unnamed creature where
    /// the player stood; a quest's gate the players ran past): CHAR.ESF's
    /// 0x6F412342 is a SimpleSprite with an empty prim buffer and a
    /// collision buffer, a closed box 5 a side about its origin. With nothing
    /// to draw no puppet is built for it, and still its entity has its actor
    /// (`LoadRes` puts any sprite on it), so the player's run at one 6 ahead
    /// stops at its face (2.5 from its middle) less the walk's sphere (0.6),
    /// and at one of scale 2 (its face 5 from it) as much sooner. The
    /// controls: the run with the slot empty goes on past where it stood,
    /// and so it does past an entity of model 0 (the null sprite, no actor).
    #[test]
    fn the_player_stops_at_a_blocker_that_draws_nothing() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, file)) = freeport_lib(x, z) else { return };
        let r = lib.lookup(BLOCKER as i32).expect("CHAR.ESF has it");
        assert!(lib.build_model(r).is_none(), "nothing to draw");
        // 1.5 s forward, (model, place, scale) in slot 3 as `place_actors`
        // makes its actor: the place each frame, the place it began, whether
        // the entity had an actor
        let run = |entity: Option<(u32, [f32; 3], f32)>| {
            let mut w = Walker::arrive(World::load(&lib, file).unwrap(), crate::walker::Spawn::ground(x, z, 0.0));
            let p0 = w.cam.walk.phys.position.to_array();
            let mut p = super::commands::play();
            if let Some((model, at, scale)) = entity {
                let creature = Some(net::entity::Creature::default());
                p.entities.slots[3] = Some(net::entity::Entity { id: 0x0135_5d7e, kind: net::entity::TYPE_CREATURE, model, drawn_model: model, scale, pos: at, actor_pos: at, creature, ..Default::default() });
            }
            p.place_actors(&mut w, &lib);
            let made = p.actors[3].is_some();
            assert!(p.puppets[3].is_none(), "no puppet: nothing was drawn for it");
            let t0 = w.scene.time;
            let mut at = Vec::new();
            for i in 1..=45 {
                w.frame(crate::walker::Controls { fwd: 1.0, ..Default::default() }, t0 + i * 33);
                at.push(w.cam.walk.phys.position.to_array());
            }
            (at, p0, made)
        };
        let (free, p0, _) = run(None);
        let end = free[free.len() - 1];
        let (dx, dz) = (end[0] - p0[0], end[2] - p0[2]);
        let len = (dx * dx + dz * dz).sqrt();
        let (ux, uz) = (dx / len, dz / len);
        assert!(len > 8.0, "the control runs on: {len}");
        let ahead = |p: [f32; 3]| (p[0] - p0[0]) * ux + (p[2] - p0[2]) * uz;
        // on the ground the run crosses there (the topmost floor at that spot
        // is a roof over it)
        let ground = free.iter().min_by(|a, b| (ahead(**a) - 6.0).abs().total_cmp(&(ahead(**b) - 6.0).abs())).unwrap()[1];
        let spot = [p0[0] + ux * 6.0, ground, p0[2] + uz * 6.0];
        let (null, _, made) = run(Some((0, spot, 1.0)));
        assert!(!made, "model 0: no actor");
        assert_eq!(null, free, "model 0 is nothing to the run");
        for (scale, face) in [(1.0f32, 2.5f32), (2.0, 5.0)] {
            let (blocked, _, made) = run(Some((BLOCKER, spot, scale)));
            let got = ahead(blocked[blocked.len() - 1]);
            eprintln!("a blocker of scale {scale} 6 ahead: stopped {got:.3} ahead, its face at {:.1} (free: {:.2})", 6.0 - face, ahead(end));
            assert!(made, "scale {scale}: its actor");
            assert!(got < 6.0 - face - 0.5 && got > 6.0 - face - 0.8, "scale {scale}: stopped at its face less the walk's sphere, at {got}");
        }
    }

    /// The player's own body is drawn at its entity's scale, as
    /// `VIEntity::Changed`'s `SetActorScale` scales the player's actor as any
    /// other's: go-eqoa-server's 0.9 for a gnome makes the walker's actor (the
    /// body's model matrix, and with it its shadow, its spells' places, its
    /// trail) 0.9 of a human's 1.0, its scene actor too (`place_self_actor`).
    /// The walk is the walk control's own (`InitParms`' constants, which
    /// nothing in CLIENT scales): the same steps over the same ground end bit
    /// for bit where the 1.0 walk ends. The controls: the body at 1.0 (and
    /// an entity with no scale, 0, taken as 1 as for any entity).
    #[test]
    fn the_players_body_is_drawn_at_its_entitys_scale() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some((lib, file)) = freeport_lib(x, z) else { return };
        let human = lib.lookup(HUMAN as i32).expect("CHAR.ESF has it");
        let walker = || {
            let mut w = Walker::arrive(World::load(&lib, file).unwrap(), crate::walker::Spawn::ground(x, z, 0.0));
            w.set_character(&lib, human);
            w
        };
        let (mut small, mut plain) = (walker(), walker());
        let mut p = super::commands::play();
        let me = |scale: f32| net::entity::Entity { id: 0x100, kind: net::entity::TYPE_CREATURE, model: HUMAN, drawn_model: HUMAN, scale, creature: Some(net::entity::Creature::default()), ..Default::default() };
        p.entities.slots[0] = Some(me(0.9));
        p.place_self_actor(&mut small, &lib);
        assert_eq!(small.scale.0, 0.9, "the entity's scale");
        let a = p.self_actor.expect("its scene actor").actor;
        assert_eq!(small.scene.actors[a].scale.0, 0.9, "its scene actor's");
        let mut q = super::commands::play();
        q.entities.slots[0] = Some(me(0.0));
        q.place_self_actor(&mut plain, &lib);
        assert_eq!(plain.scale.0, 1.0, "the control: no scale is 1");
        // the body's model matrix: its axes 0.9 of the plain body's
        let axis = |m: [[f32; 4]; 4], k: usize| (m[k][0] * m[k][0] + m[k][1] * m[k][1] + m[k][2] * m[k][2]).sqrt();
        let ((ms, _), (mp, _)) = (small.pose(), plain.pose());
        for k in 0..3 {
            let ratio = axis(ms, k) / axis(mp, k);
            assert!((ratio - 0.9).abs() < 1e-5, "axis {k}: {ratio}");
        }
        assert!((axis(walker().actor().to_cols(), 0) - 1.0).abs() < 1e-6, "the control: a walker's own scale is 1");
        // the walk: the same steps, the same places
        let t0 = small.scene.time;
        for i in 1..=45 {
            let c = crate::walker::Controls { fwd: 1.0, strafe: if i > 20 { 0.5 } else { 0.0 }, ..Default::default() };
            small.frame(c, t0 + i * 33);
            plain.frame(c, t0 + i * 33);
            assert_eq!(small.cam.walk.committed.position.to_array().map(f32::to_bits), plain.cam.walk.committed.position.to_array().map(f32::to_bits), "frame {i}");
        }
        let (a0, a1) = (plain.cam.walk.committed.position.to_array(), [x, 0.0, z]);
        assert!(((a0[0] - a1[0]).powi(2) + (a0[2] - a1[2]).powi(2)).sqrt() > 5.0, "the walk went somewhere");
    }
}

/// `CycleTarget`'s reach: a creature this far (200), squared, or farther
/// is never targeted; from the camera on the PS2, from the character in the
/// PC interface (`cycle_target_from_character`).
const CYCLE_REACH2: f32 = 40000.0;

/// Where Tab and R1 measure from: the camera (`CycleTarget`, the PS2's) or
/// the drawn character (the PC interface's).
#[derive(Clone, Copy)]
enum CycleFrom<'a> {
    Camera { eye: glam::Vec3, dir: glam::Vec3 },
    Character(&'a WalkPhysics<Ee>),
}

/// Whether `c` is a familiar, which no target cycle takes (a GM's
/// petitions 1881 and 1903, another's 1902, 2026-11-13: "Only direct mouse
/// targeting, or pressing and holding the target button to go into first
/// person with a cross hair ... should target heal bot. The cycle targeting
/// should not"); a click, the crosshair, a name and the 6 key still do. A
/// familiar is a follower that does not fight, as go-eqoa-server makes them
/// (no marker of its own on the wire):
///   - Healbot and any familiar an item calls (its `entity/familiar.go`): an
///     NPC with the NPC bit (`npc_flags` 0x80) and no owner, as a merchant,
///     known by its name (table familiars: Healbot alone);
///   - a pet (`m_p256` 3, a player's or the player's own) of a summoning
///     whose pet takes no fight: the wizard's familiars (Minor Familiar to
///     Arch Familiar, Gargoyle Familiar: passive alone) and the workbook's
///     non-combat pets (Crazy Contraption, Invention, Swamp Friend).
///
/// A combat pet stays the cycle's (the wizard's Guardians, a magician's,
/// necromancer's or enchanter's pet, a charmed creature), and so does a
/// creature of the world named so (a caster's own "Familiar", which fights).
/// Whether entity `e` is a pet as Pets Pass Through takes one (ticket 1977):
/// the player's own pet (`pet_id`), or any creature of a player's side whose
/// plate is a pet's (colour 3: pets, mercs, familiars).
fn passes_as_pet(e: &net::entity::Entity, pet_id: u32) -> bool {
    e.id == pet_id || e.creature.as_ref().is_some_and(|c| c.p256 == 3)
}

fn is_familiar(c: &net::entity::Creature) -> bool {
    let name = c.name.trim();
    let is = |w: &str| name.eq_ignore_ascii_case(w);
    if c.npc_flags & 0x80 != 0 && c.p256 != 3 {
        return is("Healbot");
    }
    c.p256 == 3
        && (name.rsplit(' ').next().is_some_and(|w| w.eq_ignore_ascii_case("Familiar"))
            || is("Crazy Contraption")
            || is("Invention")
            || is("Swamp Friend"))
}

/// What `TargetCentre` reads of a creature with an actor: its id, where it is
/// measured (a character's slot 4, else its place), its +0x18 bit 0 (the
/// selectable flag), whether it is of a player's side (`m_p256` 3) and how
/// far its place is from the camera, squared.
#[derive(Clone, Copy, Debug)]
struct Seen {
    id: u32,
    at: [f32; 3],
    selectable: bool,
    side: bool,
    d2: f32,
}

/// `TargetCentre`'s choice: of the creatures `seen`, not the player `me`,
/// not the pet, none of a player's side, the selectable ones in view
/// (`view_proj`'s frustum: `m_frustum.Cull(pos, 0)`) within `CycleTarget`'s
/// reach the one whose place lies nearest the middle of the picture through
/// `game` (x and y after the divide), the first of equals; none when there is
/// none. The reach is not the console's: its `TargetCentre` takes any
/// distance, the 24 creatures a PS2 keeps reaching 300 (and vanilla's NPC/PC
/// View Distance 1,000), so the crosshair took what Tab could not, out of
/// sight too (the user, 2026-10-29: "holding r1 with the crosshair sight lets
/// players target normally untargetable npcs", then Tab's reach).
fn centre_choice(seen: &[Seen], me: Option<u32>, pet: u32, game: glam::Mat4, view_proj: glam::Mat4) -> Option<u32> {
    let (mut best, mut best_d) = (None, 999999.0f32);
    for s in seen {
        if Some(s.id) == me || s.id == pet || s.side || !s.selectable || s.d2 >= CYCLE_REACH2 {
            continue;
        }
        let pos = glam::Vec3::from(s.at).extend(1.0);
        let h = view_proj * pos;
        if !(h.w > 0.0 && (h.x / h.w).abs() <= 1.0 && (h.y / h.w).abs() <= 1.0 && h.z / h.w >= 0.0 && h.z / h.w <= 1.0) {
            continue;
        }
        let g = game * pos;
        let inv = 1.0 / g.w;
        let (x, y) = (g.x * inv, g.y * inv);
        let d = (x * x + y * y).sqrt();
        if d < best_d {
            best_d = d;
            best = Some(s.id);
        }
    }
    best
}

/// `DrawReticle`'s alpha: on a new target (`flash`) full, else what it was;
/// the next frame's 0.05 less, down to 0.5. (drawn, next)
fn reticle_step(alpha: F<Ee>, flash: bool) -> (F<Ee>, F<Ee>) {
    let a = if flash { F::ONE } else { alpha };
    let next = a - F::new(0.05);
    (a, if next < F::new(0.5) { F::new(0.5) } else { next })
}

/// `DrawFade`: black over the whole screen at the fade's alpha `a` (the
/// game's spans the wide edges; here past the 4:3 frame's sides), nothing
/// at 0.
fn draw_fade(ui: &mut render::ui::Ui, tex: usize, a: f32) {
    if a <= 0.0 {
        return;
    }
    let (x0, y0, x1, y1) = (-2000.0, -1.0, 2640.0, 449.0);
    ui.push_whole(render::ui::Quad { tex, blend: 3, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv: [[0.5, 0.5]; 4], color: [0.0, 0.0, 0.0, a], clip: None });
}

/// Freecam's lines in the chat (`freecam`): its notice's title colour.
const FREECAM_WORDS: [f32; 4] = [1.0, 0.86, 0.35, 1.0];

/// The key that turns Freecam, as the player has it on the Controls
/// page (`binds`, F2 by default), in the words the page shows it in; none
/// with no key on the row.
fn freecam_key() -> Option<String> {
    let row = crate::binds::row_named("freecam")?;
    crate::settings::binds().profile_key(row, crate::binds::pc_shortcuts()).map(crate::binds::display)
}

/// `UpdateGame`'s `SetActorVisibility` for the player's own actor, from
/// whether it was shown, the camera mode, whether the player is dead, the
/// distance from the camera to the head and the creature's npc flags:
/// whether it is shown now, and `m_p00088` (the follow camera is inside the
/// head).
fn own_actor_shown(was: bool, mode: i32, dead: bool, head_to_camera: F<Ee>, npc_flags: u16, manual_in: bool) -> (bool, bool) {
    let (shown, inside) = match mode {
        // first person, or the manual camera all the way in
        _ if manual_in => (was && dead, false),
        0 => (was && dead, false),
        2 if head_to_camera < F::new(0.8) => (false, true),
        _ => (true, false),
    };
    (shown && npc_flags & 0x200 == 0, inside)
}

#[cfg(test)]
mod name_plates {
    use super::*;
    use glam::{Mat4, Vec3};

    /// One-glyph-wide names, the font's 7 pixels a character, 12 tall.
    fn width(s: &str) -> u32 {
        s.chars().count() as u32 * 7
    }

    /// A plate at `at` (the view is the identity, so its x and y are where
    /// it is on the screen, -1 to 1).
    fn plate(at: [f32; 3], name: &str) -> Plate {
        Plate { at, color: [1.0; 4], name: name.into(), tag: None, mark: None, debuffs: Vec::new() }
    }

    fn names(view: &PlateView, plates: &[Plate]) -> Vec<String> {
        labels_by(plates, view, Mat4::IDENTITY, width, 12).into_iter().map(|l| l.text).collect()
    }

    /// Debuff Icons (petition 2997): only a kept plate that carries some has a
    /// mark, hung from its name's foot (half the font's line under its point;
    /// a merc's from its smaller tag's), at the plates' size and fade; a plate
    /// past Name Distance has its name dropped and no icons either. Its icons go
    /// six to a row, each row centred under the plate, the first a gap under
    /// it. The control: the same plates with no debuffs have no marks.
    #[test]
    fn debuff_icons_hang_under_the_kept_plates_that_carry_them() {
        let eye = Vec3::new(0.0, 0.0, -1.0);
        let view = PlateView::game(eye);
        let mut gnoll = plate([0.0, 0.0, 0.5], "a gnoll");
        gnoll.debuffs = (0..8).map(|i| (0xBB00_0000 + i, 30_000)).collect();
        let bare = plate([0.5, 0.0, 0.5], "a bat");
        let mut far = plate([-0.5, 0.0, 40.0], "a far orc");
        far.debuffs = vec![(1, 1000)];
        let mut merc = plate([0.0, -0.5, 0.5], "Ralthas");
        merc.tag = Some("<Lonewulf's Mercenary>".into());
        merc.debuffs = vec![(2, net::buffs::NO_END)];
        let plates = [gnoll, bare, far, merc];
        let marks = debuff_marks_by(&plates, &view, Mat4::IDENTITY, width, 12);
        assert_eq!(marks.len(), 2, "the gnoll and the merc, not the bat (none) nor the far orc (no name): {marks:?}");
        let line = 2.0 * 12.0 / 448.0;
        let g = marks.iter().find(|m| m.icons.len() == 8).unwrap();
        assert!((g.at[1] + 0.5 * line).abs() < 1e-6 && g.at[0] == 0.0, "under the name's foot: {:?}", g.at);
        assert_eq!((g.scale, g.fade), (1.0, 1.0));
        let m = marks.iter().find(|m| m.icons.len() == 1).unwrap();
        assert!((m.at[1] - (-0.5 - 0.5 * line * 10.0 / 12.0)).abs() < 1e-6, "under the merc's tag: {:?}", m.at);
        // 640x448: the frame is the target, so frame pixels are the target's
        let rects = debuff_rects(g, (640, 448));
        let foot = render::ui::frame_from_ndc((640, 448), g.at);
        assert_eq!(rects.len(), 8);
        let (side, gap) = (DEBUFF_ICON, DEBUFF_GAP);
        assert!((rects[0][1] - (foot[1] + gap)).abs() < 1e-3, "a gap under the plate: {:?} {foot:?}", rects[0]);
        let row = 6.0 * side + 5.0 * gap;
        assert!((rects[0][0] - (320.0 - row / 2.0)).abs() < 1e-3 && (rects[5][0] + side - (320.0 + row / 2.0)).abs() < 1e-3, "six centred: {rects:?}");
        assert!((rects[6][1] - (rects[0][1] + side + gap)).abs() < 1e-3, "then a second row");
        assert!((rects[6][0] - (320.0 - (2.0 * side + gap) / 2.0)).abs() < 1e-3, "itself centred: {:?}", rects[6]);
        let [mut gnoll, bare, _, _] = plates;
        gnoll.debuffs.clear();
        assert_eq!(debuff_marks_by(&[gnoll, bare], &view, Mat4::IDENTITY, width, 12), [], "the control: no debuffs, no marks");
    }

    /// A merc's tag (`mercplay`) sits where its name would, the name a line
    /// above it, in its colour, nothing drawn below the name's own place (the
    /// owner, 2026-11-11: under the name the tag covered the merc's head); the
    /// plate's rect takes both in: a plate just above, where the name now is,
    /// is dropped as one meeting it, one just below is kept. The control: the
    /// same plates untagged, both are kept.
    #[test]
    fn a_tag_sits_at_the_names_place_and_the_name_above_it() {
        let eye = Vec3::new(0.0, 0.0, -1.0);
        let step = 14.0 / 224.0;
        let mut merc = plate([0.0, 0.0, 0.5], "Ralthas");
        merc.tag = Some("<Lonewulf's Mercenary>".into());
        let above = plate([0.0, step, 0.5], "Kel");
        let ls = labels_by(&[merc, above], &PlateView::game(eye), Mat4::IDENTITY, width, 12);
        let texts: Vec<_> = ls.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["Ralthas", "<Lonewulf's Mercenary>"], "the plate where the name now is is dropped");
        assert!(ls[1].at[1].abs() < 1e-6 && ls[1].at[0] == ls[0].at[0], "the tag at the name's own place: {:?}", ls[1].at);
        assert!((ls[0].at[1] - 2.0 * 12.0 / 448.0).abs() < 1e-6, "the name a line above it: {:?}", ls[0].at);
        assert!(ls.iter().all(|l| l.at[1] >= -1e-6), "nothing below the name's own place");
        assert_eq!(ls[1].color, ls[0].color);
        // the tag two of the font's pixels smaller, the name its own size
        // (petition 1587)
        assert_eq!(ls[0].size, 1.0, "the name unchanged");
        assert!((ls[1].size - 10.0 / 12.0).abs() < 1e-6, "the tag 2 pixels smaller: {}", ls[1].size);
        let mut merc = plate([0.0, 0.0, 0.5], "Ralthas");
        merc.tag = Some("<Lonewulf's Mercenary>".into());
        let below = plate([0.0, -step, 0.5], "Kel");
        assert_eq!(names(&PlateView::game(eye), &[merc, below]), ["Ralthas", "<Lonewulf's Mercenary>", "Kel"], "a plate just below is kept");
        let untagged = [plate([0.0, 0.0, 0.5], "Ralthas"), plate([0.0, step, 0.5], "Kel")];
        assert_eq!(names(&PlateView::game(eye), &untagged), ["Ralthas", "Kel"], "the control must fail");
    }

    /// A quest mark (petition 1813) is drawn over its name in yellow, "!" for
    /// a quest to take and "?" for a step, larger than the name, and larger
    /// near than far; over a merc's tag's name too. The control: an unmarked
    /// plate draws its name alone.
    #[test]
    fn a_quest_mark_sits_over_the_name() {
        let eye = Vec3::new(0.0, 0.0, -1.0);
        let mut nothard = plate([0.0, 0.0, 0.5], "Commander Nothard");
        nothard.mark = Some(net::headmarks::TAKE);
        let ls = labels_by(&[nothard], &PlateView::game(eye), Mat4::IDENTITY, width, 12);
        let texts: Vec<_> = ls.iter().map(|l| l.text.as_str()).collect();
        assert_eq!(texts, ["Commander Nothard", "!"]);
        assert_eq!(ls[1].color, MARK_COLOR);
        assert!(ls[1].size > 1.0, "larger than the name: {}", ls[1].size);
        assert!(ls[1].at[1] > ls[0].at[1] + 12.0 / 448.0 && ls[1].at[0] == ls[0].at[0], "over the name: {:?} {:?}", ls[1].at, ls[0].at);
        let mut galosh = plate([0.0, 0.0, 0.5], "Merchant Galosh");
        galosh.mark = Some(net::headmarks::STEP);
        galosh.tag = Some("<a tag>".into());
        let ls = labels_by(&[galosh], &PlateView::game(eye), Mat4::IDENTITY, width, 12);
        assert_eq!(ls.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Merchant Galosh", "<a tag>", "?"]);
        assert!(ls[2].at[1] > ls[0].at[1], "over the name a line up: {:?}", ls[2].at);
        // a plate just above a marked one, where the mark is, is dropped
        let mut marked = plate([0.0, 0.0, 0.5], "Ab");
        marked.mark = Some(net::headmarks::TAKE);
        let step = 20.0 / 224.0;
        assert_eq!(names(&PlateView::game(eye), &[marked, plate([0.0, step, 0.5], "Cd")]), ["Ab", "!"]);
        assert_eq!(names(&PlateView::game(eye), &[plate([0.0, 0.0, 0.5], "Ab"), plate([0.0, step, 0.5], "Cd")]), ["Ab", "Cd"], "the control: unmarked");
        // near larger than far, in a perspective view
        let proj = Mat4::from_cols(glam::Vec4::X, glam::Vec4::Y, glam::Vec4::new(0.0, 0.0, 1.0, 1.0), glam::Vec4::ZERO);
        let size_at = |z: f32| {
            let mut p = plate([0.0, 0.0, z], "Ab");
            p.mark = Some(net::headmarks::TAKE);
            labels_by(&[p], &PlateView::game(Vec3::ZERO), proj, width, 12).into_iter().find(|l| l.text == "!").unwrap().size
        };
        assert!(size_at(4.0) > size_at(18.0), "near {} far {}", size_at(4.0), size_at(18.0));
        assert_eq!(mark_size(1.0), MARK_SIZE * MARK_SCALE.1);
        assert_eq!(mark_size(1000.0), MARK_SIZE * MARK_SCALE.0);
    }

    /// A quest giver behind a nearer creature whose plate meets his (Live
    /// petition 5758: a servant a step in front of his master, the names a
    /// few pixels apart) keeps his plate and its "!", the nearer name dropped
    /// with Overlapping Names at Hide; both drawn at Show, nearest over the
    /// rest as before; a plate that meets neither is kept. The control: the
    /// same plates unmarked, the farther one is dropped, as the game drops it.
    #[test]
    fn a_marked_plate_behind_a_nearer_one_keeps_its_mark() {
        let proj = Mat4::from_cols(glam::Vec4::X, glam::Vec4::Y, glam::Vec4::new(0.0, 0.0, 1.0, 1.0), glam::Vec4::ZERO);
        let view = PlateView::game(Vec3::ZERO);
        let scene = |marked: bool| {
            let servant = plate([0.1, 0.0, 6.75], "Spectral Servant");
            let mut giver = plate([0.0, 0.0, 7.62], "Grand Defiler J`Narus");
            giver.mark = marked.then_some(net::headmarks::TAKE);
            let aside = plate([6.0, 0.0, 10.0], "Keeper Saxos");
            [servant, giver, aside]
        };
        let shown = |view: &PlateView, plates: &[Plate]| labels_by(plates, view, proj, width, 12).into_iter().map(|l| l.text).collect::<Vec<_>>();
        assert_eq!(shown(&view, &scene(true)), ["Grand Defiler J`Narus", "!", "Keeper Saxos"], "the giver and his mark kept");
        let show = PlateView { overlap: true, ..view };
        assert_eq!(shown(&show, &scene(true)), ["Keeper Saxos", "Grand Defiler J`Narus", "!", "Spectral Servant"], "Show: all, farthest first");
        assert_eq!(shown(&view, &scene(false)), ["Spectral Servant", "Keeper Saxos"], "the control: unmarked, the farther dropped");
    }

    /// Zoomed out to 50 the plates round the player stay, measured from the
    /// eye drawn in to the game's 8 (`PlateView::of` takes `lod::eye`'s):
    /// one 18 past it is kept. The control: from the camera itself, 60 off,
    /// none is.
    #[test]
    fn zoomed_out_the_names_round_the_player_stay() {
        let near = Vec3::new(0.0, 0.0, -8.0);
        let camera = Vec3::new(0.0, 0.0, -50.0);
        let p = [plate([0.0, 0.0, 10.0], "Ab")];
        assert_eq!(names(&PlateView::game(near), &p), ["Ab"]);
        assert!(names(&PlateView::game(camera), &p).is_empty(), "the control must fail");
    }

    /// The walker's view of them (`PlateView::of`): in the follow orbit 50
    /// back, from the eye drawn in to 8, to Name Distance, at the floor's
    /// size in a 1080-line window, as many as NPC/PC Display keeps (the
    /// game's 24 at least); at the game's camera, the game's. The control:
    /// the camera itself is 50 off.
    #[test]
    fn the_walkers_view_of_the_plates() {
        crate::settings::testing::reset(false);
        // the game's 24 slots (the default is 48 since 2026-11-16)
        crate::settings::set_client(crate::settings::ClientOptions { entity_slots: NAME_PLATES_GAME as u8, ..crate::settings::client() });
        let mut cam = vi::camera::WalkCamera::<Ee> { camera_mode: 3, target_height: F::new(1.68), ..Default::default() };
        cam.walk.phys.position = Vect3::of(1000.0, 50.0, 2000.0);
        let back = |d: f32| Vect3::of(1000.0, 51.68, 2000.0 - d);
        let v = PlateView::of(&cam, &back(50.0), (1920, 1080));
        assert!((v.eye - Vec3::new(1000.0, 51.68, 1992.0)).length() < 1e-3, "{:?}", v.eye);
        assert_eq!((v.distance, v.most), (22.0, NAME_PLATES_GAME));
        assert!((v.scale - crate::lod::PLATE_FLOOR).abs() < 1e-3);
        assert_eq!(PlateView::of(&cam, &back(8.0), (1920, 1080)), PlateView::game(Vec3::new(1000.0, 51.68, 1992.0)), "the game's camera: the game's");
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, hud_scale: 50, nameplate_scale: 150, ..crate::settings::client() });
        let scaled = PlateView::of(&cam, &back(50.0), (1920, 1080));
        assert_eq!(scaled, PlateView { scale: v.scale * 1.5, ..v }, "name size composes with zoom independently of HUD size");
        // the Controller interface's own Nameplate Size (petition 2908), the
        // PC's 150 not reaching it
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: false, controller_nameplate_scale: 30, ..crate::settings::client() });
        assert_eq!(PlateView::of(&cam, &back(50.0), (1920, 1080)), PlateView { scale: v.scale * 0.3, ..v }, "Controller: 30%");
        crate::settings::set_client(crate::settings::ClientOptions { controller_nameplate_scale: 100, ..crate::settings::client() });
        assert_eq!(PlateView::of(&cam, &back(50.0), (1920, 1080)), v, "Controller at its default: the game's, the PC's 150 aside");
        crate::settings::set_client(crate::settings::ClientOptions { name_distance: 90, entity_slots: 64, ..Default::default() });
        let v = PlateView::of(&cam, &back(50.0), (1920, 1080));
        assert_eq!((v.distance, v.most, v.overlap), (90.0, 64, false));
        crate::settings::set_client(crate::settings::ClientOptions { overlapping_names: true, ..Default::default() });
        assert!(PlateView::of(&cam, &back(50.0), (1920, 1080)).overlap, "Overlapping Names Show");
        assert!((v.eye - Vec3::new(1000.0, 51.68, 1950.0)).length() > 40.0, "the control: the camera itself");
        crate::settings::testing::reset(false);
    }

    /// Name Distance keeps plates the game's 22 does not: one 30 off at 40,
    /// none at the game's (the control), and one past the distance at
    /// neither.
    #[test]
    fn name_distance_keeps_farther_plates() {
        let eye = Vec3::ZERO;
        let p = [plate([0.0, 0.0, 30.0], "Ab"), plate([0.5, 0.5, 45.0], "Cd")];
        assert_eq!(names(&PlateView { distance: 40.0, ..PlateView::game(eye) }, &p), ["Ab"]);
        assert!(names(&PlateView::game(eye), &p).is_empty(), "the control: the game's 22");
    }

    /// The zoom's size sizes the rects that may not meet: two names 9.6
    /// pixels apart, 14 wide, meet at the game's size (the farther dropped)
    /// and not at half of it, where both are kept. The control is the game's
    /// size.
    #[test]
    fn smaller_names_crowd_less() {
        let eye = Vec3::ZERO;
        let p = [plate([0.0, 0.0, 10.0], "Ab"), plate([0.03, 0.0, 12.0], "Cd")];
        assert_eq!(names(&PlateView { scale: 0.5, ..PlateView::game(eye) }, &p), ["Ab", "Cd"]);
        assert_eq!(names(&PlateView::game(eye), &p), ["Ab"], "the control: the game's size");
    }

    /// At most the view's `most`: thirty names apart on the screen, all kept
    /// when NPC/PC Display keeps 64 in view, the first 24 at the game's.
    #[test]
    fn as_many_names_as_entities_in_view() {
        let eye = Vec3::ZERO;
        let p: Vec<Plate> = (0..30).map(|i| plate([-0.9 + (i % 6) as f32 * 0.35, -0.8 + (i / 6) as f32 * 0.4, 10.0], "A")).collect();
        assert_eq!(names(&PlateView { most: 64, ..PlateView::game(eye) }, &p).len(), 30);
        assert_eq!(names(&PlateView::game(eye), &p).len(), NAME_PLATES_GAME, "the control: the game's 24");
    }

    /// A plate's depth at Freeport's coordinates (x 25,300, where a float
    /// steps 2 mm) is the depth the models are drawn at there: their
    /// view-projection is made relative to the eye in doubles
    /// (`Renderer::draw_in`) and their places taken from the eye, so the
    /// reference is that, in doubles. Forty names 8 to 30 away in front of a
    /// camera in the square, through the game's projection (near 0.3), each
    /// projected alone: within a float step or two of a depth near 1. The
    /// control, the projection in floats (as before), is off by thousands of
    /// times that, up to 0.28 of depth along the view, a different amount as
    /// the camera moves: the flicker where a head reached a name's depth (F3
    /// 20261025-025540).
    #[test]
    fn a_plates_depth_is_the_models_far_from_the_origin() {
        let eye = Vec3::new(25272.58, 56.2, 15727.70);
        // the walker's (`Walker::view`): the game's projection to a fog's far
        // plane, looking along the camera's direction
        let proj = crate::walker::projection_to(16.0 / 9.0, 300.0);
        let view_proj = proj * glam::camera::rh::view::look_to_mat4(eye, Vec3::new(20.0, -1.5, 3.0).normalize(), Vec3::Y);
        let rel = view_proj.as_dmat4() * glam::DMat4::from_translation(eye.as_dvec3());
        let view = PlateView { distance: 200.0, most: 64, overlap: true, ..PlateView::game(eye) };
        let (mut ours, mut floats, mut world) = (0f64, 0f64, 0f64);
        for k in 0..40 {
            let (d, a) = (8.0 + (k % 8) as f32 * 3.1, -0.5 + (k / 8) as f32 * 0.25);
            let at = eye + Vec3::new(d * a.cos(), -1.0 + (k % 3) as f32 * 0.7, d * a.sin());
            let c = rel * (at.as_dvec3() - eye.as_dvec3()).extend(1.0);
            let want = c.z / c.w;
            let got = labels_by(&[plate(at.to_array(), "Ab")], &view, view_proj, width, 12);
            assert_eq!(got.len(), 1, "{at:?} in view");
            let f = view_proj * at.extend(1.0);
            ours = ours.max((got[0].at[2] as f64 - want).abs());
            let off = ((f.z / f.w) as f64 - want).abs();
            floats = floats.max(off);
            // the depth that is, along the view: d(ndc)/dz = near·far/((far-near)·z²)
            let z = c.w;
            world = world.max(off * z * z * (300.0 - 0.3) / (0.3 * 300.0));
        }
        eprintln!("the plates' depth off the models' by at most {ours:e} (projected in floats: {floats:e}, as much as {world:.3} of depth)");
        assert!(ours < 2.5e-7, "a float step or two: {ours:e}");
        assert!(floats > 1e-5, "the control: in floats {floats:e}");
    }

    /// Overlapping Names (F3 20261025-025611: five names of a crowd of
    /// twenty-four): three names on one spot of the screen, 10, 12 and 14
    /// away, through a perspective (the plates' depths differ). Show keeps
    /// all three, the farthest first, so the nearest is drawn last, over
    /// them; Hide, the game's `RasterDeferred`, keeps the nearest alone (the
    /// control: the game's rule fails Show's).
    #[test]
    fn overlapping_names_show_keeps_every_plate_the_nearest_on_top() {
        let eye = Vec3::ZERO;
        // w = z: a perspective's depth, x and y over it
        let proj = Mat4::from_cols(glam::Vec4::X, glam::Vec4::Y, glam::Vec4::new(0.0, 0.0, 1.0, 1.0), glam::Vec4::ZERO);
        let p = [plate([0.0, 0.0, 12.0], "Cd"), plate([0.0, 0.0, 10.0], "Ab"), plate([0.0, 0.0, 14.0], "Ef")];
        let shown = |view: &PlateView| -> Vec<String> { labels_by(&p, view, proj, width, 12).into_iter().map(|l| l.text).collect() };
        assert_eq!(shown(&PlateView { overlap: true, ..PlateView::game(eye) }), ["Ef", "Cd", "Ab"]);
        assert_eq!(shown(&PlateView::game(eye)), ["Ab"], "the control: the game's keeps the nearest alone");
    }
}

#[cfg(test)]
mod freecam {
    use super::*;

    /// The key and `/freecam` turn Freecam over (`freecam`), each
    /// change said in the chat once, the way out with it; on, autorun and
    /// the follow are ended and do not begin again; dead, it does not come
    /// on. The control: off, autorun begins.
    #[test]
    fn the_key_and_the_command() {
        crate::settings::testing::reset(false);
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = net::session::Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        let mut p = Play::new(s, net::session::Player::default(), Box::default());
        let said = |p: &Play| p.chat.back().map(|(t, _)| t.clone()).unwrap_or_default();
        let lines = |p: &Play| p.chat.len();
        assert!(!crate::freecam::on(), "off at a world entry");
        p.autorun = true;
        p.toggle_freecam();
        assert!(crate::freecam::on());
        assert!(!p.autorun, "the body stands");
        assert!(said(&p).starts_with("Freecam: on.") && said(&p).ends_with("Press F2 or type /freecam to bring the camera back."), "{}", said(&p));
        let n = lines(&p);
        p.chat_line("/freecam on");
        assert_eq!(lines(&p), n, "already on: nothing said again");
        p.toggle_autorun();
        assert!(!p.autorun, "no autorun begun");
        p.toggle_follow();
        assert!(!p.following, "no follow begun");
        p.chat_line("/freecam");
        assert!(!crate::freecam::on());
        assert_eq!(said(&p), crate::freecam::OFF_LINE);
        p.toggle_autorun();
        assert!(p.autorun, "the control: off, autorun begins");
        p.chat_line("/freecam on");
        assert!(crate::freecam::on() && !p.autorun, "on, autorun ends");
        p.chat_line("/freecam off");
        assert!(!crate::freecam::on());
        p.chat_line("/freecam what");
        assert_eq!(said(&p), crate::freecam::HELP);
        p.death = Some(crate::death::DeathCam::new([0.0, 2.0, -5.0], [0.0, 0.0, 1.0], [0.0; 3]));
        p.toggle_freecam();
        assert!(!crate::freecam::on(), "not while dead");
        assert_eq!(said(&p), crate::freecam::DEAD_LINE);
        crate::settings::testing::reset(false);
    }
}

#[cfg(test)]
mod own_actor {
    use super::*;

    /// Each of `UpdateGame`'s arms: first person hides it (a dead player's
    /// keeps what it had), the follow camera hides it inside the head only,
    /// the others show it, and npc flag 0x200 hides it whatever the camera.
    /// The control: a rule that always shows it (as before) fails.
    #[test]
    fn first_person_and_a_camera_in_the_head_hide_the_player() {
        let near = F::new(0.5);
        let far = F::new(3.0);
        let cases = [
            ((true, 0, false, far, 0), (false, false)),
            ((true, 0, true, far, 0), (true, false)),
            ((false, 0, true, far, 0), (false, false)),
            ((true, 2, false, near, 0), (false, true)),
            ((false, 2, false, far, 0), (true, false)),
            ((true, 2, false, F::new(0.8), 0), (true, false)),
            ((false, 1, false, near, 0), (true, false)),
            ((false, 3, false, near, 0), (true, false)),
            ((true, 3, false, far, 0x200), (false, false)),
            ((true, 3, false, far, 0x1FF), (true, false)),
        ];
        for ((was, mode, dead, d, flags), want) in cases {
            assert_eq!(own_actor_shown(was, mode, dead, d, flags, false), want, "{:?}", (was, mode, dead, d, flags));
        }
        let always = |_: bool, _: i32, _: bool, _: F<Ee>, _: u16| (true, false);
        assert!(cases.iter().any(|&((w, m, de, d, f), want)| always(w, m, de, d, f) != want), "the control must fail");
        // the manual camera all the way in hides it as first person does,
        // whatever the camera (a dead player's keeps what it had); the
        // control: the same cases without it show it
        for mode in [1, 2, 3] {
            assert_eq!(own_actor_shown(true, mode, false, far, 0, true), (false, false), "mode {mode}");
            assert_eq!(own_actor_shown(true, mode, true, far, 0, true), (true, false), "mode {mode}, dead");
            assert_eq!(own_actor_shown(true, mode, false, far, 0, false), (true, false), "mode {mode}: the control");
        }
    }
}

/// What `UpdateCreatures` does with a creature's sprite each frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CreatureLoco {
    /// `SetDeath` (once)
    Death,
    /// its walk control's `UpdateSprite`
    Walk,
    /// `SetLocomotion(state)`
    State,
}

/// `EQOA_WATCH=<name>`: a line a frame on the creature of that name (where
/// it is, where it is drawn, its state, its walk's, its animation), and,
/// when it is the player's own, one for each 0x40 sent (where, how fast,
/// its locomotion): how another player looks on the move, from both ends.
fn watching(name: &str) -> bool {
    static WATCH: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    WATCH.get_or_init(|| std::env::var("EQOA_WATCH").ok()).as_deref().is_some_and(|w| w.eq_ignore_ascii_case(name))
}

/// `UpdateCreatures`' order: state 14 is death first, walking (`m_p255`)
/// or not; then a walking creature follows its walk control, and any other
/// takes its state as its locomotion.
fn creature_loco(state: u8, walks: bool) -> CreatureLoco {
    if state == 14 {
        CreatureLoco::Death
    } else if walks {
        CreatureLoco::Walk
    } else {
        CreatureLoco::State
    }
}

#[cfg(test)]
mod creature_sprite {
    use super::*;

    /// A creature that dies on the move dies: the death comes before the
    /// walk. The control: the walk first, as the client had it, leaves it
    /// walking.
    #[test]
    fn a_walking_creature_that_dies_dies() {
        let cases = [((14, true), CreatureLoco::Death), ((14, false), CreatureLoco::Death), ((1, true), CreatureLoco::Walk), ((3, false), CreatureLoco::State), ((0, false), CreatureLoco::State)];
        for ((state, walks), want) in cases {
            assert_eq!(creature_loco(state, walks), want, "state {state}, walks {walks}");
        }
        let walk_first = |state: u8, walks: bool| if walks { CreatureLoco::Walk } else { creature_loco(state, false) };
        assert!(cases.iter().any(|&((s, w), want)| walk_first(s, w) != want), "the control must fail");
    }
}

#[cfg(test)]
mod far_poses {
    use super::*;

    /// How many far characters `frame` poses on each of `frames` frames
    /// drawn with `far` of them in view, each in its slot's turn, through
    /// the turns `every` gives.
    fn posed(far: u32, frames: u32, every: impl Fn(u32) -> u32) -> Vec<u32> {
        (0..frames).map(|d| (0..far).filter(|&slot| d.wrapping_add(slot).is_multiple_of(every(far))).count() as u32).collect()
    }

    /// A few far characters are posed every frame, as near ones are; a
    /// crowd takes turns, about `FAR_POSE_BUDGET` a frame. The control: one
    /// frame in four however few (the client's before) poses a quarter of
    /// the reference server's 24.
    #[test]
    fn far_characters_are_posed_every_frame_unless_a_crowd() {
        for few in [1, 3, 24, FAR_POSE_BUDGET] {
            assert!(posed(few, 8, far_pose_every).iter().all(|&n| n == few), "{few} far: every one, every frame");
        }
        assert!(posed(200, 8, far_pose_every).iter().all(|&n| n == 50), "200 far: fifty a frame");
        assert!(posed(204, 10, far_pose_every).iter().all(|&n| (40..=41).contains(&n)), "204 far: about forty a frame");
        assert_eq!(far_pose_every(0), 1);
        assert!(posed(24, 8, |_| 4).iter().all(|&n| n == 6), "the control: a quarter of 24");
    }
}

#[cfg(test)]
mod held {
    use super::*;

    /// Heirloom petition 3567 ("Merc is a wisp but not in wisp form"): the
    /// server sends a Wisp merc's look by its name as a player's, and a merc
    /// (dressed as a player) takes it, its wisp with it. The controls: an NPC
    /// of the same name (no merc's) takes none, and a player's is as before.
    #[test]
    fn a_wisp_merc_takes_its_race_look() {
        let look = net::raceopts::Look { body: 0x70D8_98C6, parts: vec![(net::raceopts::Kind::Texture, 0x8143_DC70, net::raceopts::Part { entries: vec![2], rects: vec![] })] };
        crate::raceopts::set_look_of("Carian", Some(look.clone()));
        let mercs = net::session::Mercs { own: false, names: vec!["Carian".into()], owners: vec!["Owner".into()], classes: vec![(0, 0)] };
        let of = |p256: u8| net::entity::Entity { creature: Some(net::entity::Creature { p256, name: "Carian".into(), ..Default::default() }), ..Default::default() };
        let merc = of(3);
        assert!(a_merc(&merc, Some(&mercs)));
        assert_eq!(race_look_of(&merc, dressed_as_player(&merc, Some(&mercs))).as_deref(), Some(&look), "the merc: its look");
        assert_eq!(race_look_of(&merc, dressed_as_player(&merc, None)), None, "the control: no merc list, an NPC");
        let player = of(2);
        assert_eq!(race_look_of(&player, dressed_as_player(&player, None)).as_deref(), Some(&look), "the control: a player's");
        crate::raceopts::set_look_of("Carian", None);
    }

    /// A player turned into a creature keeps its weapons on its channel
    /// (the reference server's bard in Mouse Form, `pcaps/ps2_main_capture.pcap`: both
    /// hands 0xF4DD991A, type 5): the creature's sprite holds no items, so
    /// none is attached and both hands swing hand to hand. The same items on
    /// a sprite that holds them hang on its nodes, the override first. The
    /// control: the nodes alone, as the client went by before, attach both
    /// weapons to the creature.
    #[test]
    fn a_form_shows_no_weapons() {
        let mut c = net::entity::Creature { item_types: [5, 5], ..Default::default() };
        c.items = [0xF4DD991A, 0xF4DD991A, 0];
        let mut form = CSprite::<Ee>::new(vi::hsprite::HSprite::new(0), 2, 9, 0, F::ONE, false);
        form.item_nodes[..2].copy_from_slice(&[6, 10]);
        assert_eq!(held_items(&form, &c), [None; 3]);
        assert_eq!(crate::spells::hand_attack_types(&c, form.holds_items), [11, 11]);
        let by_node: Vec<usize> = (0..3).filter(|&i| c.items[i] != 0 && form.item_nodes[i] >= 0).collect();
        assert_eq!(by_node, [0, 1], "the control: by the nodes alone both weapons hang on the creature");

        let mut human = CSprite::<Ee>::new(vi::hsprite::HSprite::new(0), 1, 0, 0, F::ONE, true);
        human.item_nodes[..3].copy_from_slice(&[18, 27, 28]);
        c.items_over[1] = 0x1234;
        assert_eq!(held_items(&human, &c), [Some((0xF4DD991A, 18)), Some((0x1234, 27)), None]);
        assert_eq!(crate::spells::hand_attack_types(&c, human.holds_items), [5, 5]);
    }

    /// A weapon swapped with nothing else changed is attached again
    /// (`Apply` tests each hand's item), on the sprite as it is; so is an
    /// override taking a hand. A new model or look makes the creature anew,
    /// and an item's type alone changes nothing, as `Apply` tests only the
    /// item's model. A creature that holds no items has nothing to attach.
    /// The control: going by the model and look alone, as the client did
    /// before, keeps the old weapon in the hand.
    #[test]
    fn a_swapped_weapon_is_attached_again() {
        let mut human = CSprite::<Ee>::new(vi::hsprite::HSprite::new(0), 1, 0, 0, F::ONE, true);
        human.item_nodes[..3].copy_from_slice(&[18, 27, 28]);
        let mut c = net::entity::Creature { item_types: [1, 11], ..Default::default() };
        c.items = [0xF4DD991A, 0, 0];
        let state = |cs: &CSprite<Ee>, c: &net::entity::Creature, model: u32| (100001, model, Some(look_of(c)), held_items(cs, c));
        let was = state(&human, &c, 0xC698D870);
        assert_eq!(redo(was, was), Redo::Keep);

        let mut swapped = c.clone();
        swapped.items[0] = 0x845FECDD;
        assert_eq!(redo(was, state(&human, &swapped, 0xC698D870)), Redo::Items);
        let mut over = c.clone();
        over.items_over[1] = 0x1234;
        assert_eq!(redo(was, state(&human, &over, 0xC698D870)), Redo::Items);
        let mut retyped = c.clone();
        retyped.item_types[0] = 5;
        assert_eq!(redo(was, state(&human, &retyped, 0xC698D870)), Redo::Keep);
        let mut dyed = swapped.clone();
        dyed.armor_tint[0] = 3;
        assert_eq!(redo(was, state(&human, &dyed, 0xC698D870)), Redo::Build);
        assert_eq!(redo(was, state(&human, &swapped, 0x9BBCEEB9)), Redo::Build);
        // a hand's own colour (the live look's, `aura`) come or changed: made
        // anew, the item drawn in it
        let colors = |items: [[u8; 4]; 3]| net::entity::LiveColors { items, ..Default::default() };
        let mut plain = c.clone();
        plain.colors = Some(colors([[255; 4]; 3]));
        let mut twisted = plain.clone();
        twisted.colors = Some(colors([[0xB0, 0x10, 0x2A, 0xFF], [255; 4], [255; 4]]));
        let plain_state = state(&human, &plain, 0xC698D870);
        assert_eq!(redo(plain_state, plain_state), Redo::Keep);
        assert_eq!(redo(plain_state, state(&human, &twisted, 0xC698D870)), Redo::Build);
        assert_eq!(crate::aura::hands(plain_state.2.as_ref()), [None; 3], "white is plain");
        assert_eq!(crate::aura::hands(state(&human, &twisted, 0xC698D870).2.as_ref())[0], Some([0xB0, 0x10, 0x2A]));

        let mut form = CSprite::<Ee>::new(vi::hsprite::HSprite::new(0), 2, 9, 0, F::ONE, false);
        form.item_nodes[..2].copy_from_slice(&[6, 10]);
        assert_eq!(redo(state(&form, &c, 0x8150E6AF), state(&form, &swapped, 0x8150E6AF)), Redo::Keep);

        let by_model_and_look = |a: (u32, Option<vi::cust::Look>), b: (u32, Option<vi::cust::Look>)| if a != b { Redo::Build } else { Redo::Keep };
        let now = state(&human, &swapped, 0xC698D870);
        assert_eq!(by_model_and_look((was.1, was.2), (now.1, now.2)), Redo::Keep, "the control: by the model and look alone the old weapon stays");
    }

    /// A Wisp's wisp is one of the attachments `attach` hangs (`wisp_of`), so a
    /// weapon swapped, which attaches the items again (`Redo::Items`), keeps it
    /// (it was hung only as the puppet was made, and a swap took it away): for
    /// a player whose race look (by name) has one, on the body it was chosen
    /// on; none for an NPC of the name, on another body, or for a name with no
    /// look. Needs `run/eqoa.iso`.
    #[test]
    fn a_wisps_wisp_is_attached_with_its_items() {
        const HUMAN: u32 = 0x70D8_98C6;
        const WISP: u32 = 0x8143_DC70;
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Ok(mut iso) = iso::Iso::open(&path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let mut lib = Library::new();
        lib.add("CHAR.ESF", esf::Container::open(iso.read("CHAR.ESF").unwrap()).unwrap());
        let r = lib.lookup(HUMAN as i32).unwrap();
        let cs = load_csprite(&lib, r, &mut AnimScene::default(), &mut AnimCache::new(), &mut Rand(1)).unwrap();
        let look = net::raceopts::Look { body: HUMAN, parts: vec![(net::raceopts::Kind::Texture, WISP, net::raceopts::Part { entries: vec![2], rects: vec![] })] };
        crate::raceopts::set_looks(std::collections::HashMap::from([("Glim".to_string(), std::rc::Rc::new(look))]));
        let named = |name: &str| net::entity::Creature { name: name.into(), ..Default::default() };
        let (node, m) = wisp_of(&lib, &cs, &named("Glim"), HUMAN, true).expect("a Wisp's wisp");
        assert_eq!(node, crate::wisp::node(&cs));
        assert!(!m.pos.is_empty());
        assert!(wisp_of(&lib, &cs, &named("Glim"), HUMAN, false).is_none(), "an NPC of the name");
        assert!(wisp_of(&lib, &cs, &named("Glim"), 0x0D53_7335, true).is_none(), "on another body");
        assert!(wisp_of(&lib, &cs, &named("Glimmer"), HUMAN, true).is_none(), "a name with no look");
        crate::raceopts::set_looks(Default::default());
    }

    /// A Wisp casts no shadow (petition 1449, a GM: "people can tell
    /// its just an invisible human"): every model of its puppet (its armour,
    /// the wisp in its helm, the sword in its hand, its helm, its cape) is
    /// cleared of casting into Sun Shadows' and Light Shadows' maps as the
    /// puppet is made, as it puts a cape on and as its items are attached
    /// again, and its blob shadow's caster casts none: another player's, and
    /// the player's own (by its entity, before its puppet is made too). The
    /// control: a human player in the same armour, sword and cape, whose name
    /// has no race look, casts with every model and its caster. Needs
    /// `run/eqoa.iso` and a graphics adapter.
    #[test]
    fn a_wisp_casts_no_shadow() {
        const HUMAN: u32 = 0x70D8_98C6;
        const WISP: u32 = 0x8143_DC70;
        // Steelwind, the Akessan Longbow
        let (sword, bow) = (0x17F9_870Bu32, 0xEF8C_8A36u32);
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some(world) = crate::walker::tests::tunaria_round(x, z) else { return };
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let mut iso = iso::Iso::open(&path).unwrap();
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&render::wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut renderer = render::Renderer::new(&device, &queue, render::TARGET_FORMAT);
        let mut g = Gpu { renderer: &mut renderer, device: &device, queue: &queue };
        let mut lib = Library::new();
        for f in crate::dressview::FILES {
            lib.add(*f, esf::Container::open(iso.read(f).unwrap()).unwrap());
        }
        let wisp_look = || std::rc::Rc::new(net::raceopts::Look { body: HUMAN, parts: vec![(net::raceopts::Kind::Texture, WISP, net::raceopts::Part { entries: vec![2], rects: vec![] })] });
        crate::raceopts::set_looks(std::collections::HashMap::from([("Glim".to_string(), wisp_look()), ("Wil".to_string(), wisp_look())]));
        let entity = |id: u32, name: &str, hand: u32| net::entity::Entity {
            id,
            model: HUMAN,
            drawn_model: HUMAN,
            creature: Some(net::entity::Creature { name: name.into(), p256: 2, items: [hand, 0, 0], item_types: [1, 11], armor: [4; 6], ..Default::default() }),
            ..Default::default()
        };
        let look = |e: &net::entity::Entity| e.creature.as_ref().map(look_of);
        let mut p = super::commands::play();
        p.session.self_id = Some(100_001);
        p.self_model = Some(HUMAN);
        let (me, wil, dab) = (entity(100_001, "Glim", sword), entity(100_002, "Wil", sword), entity(100_003, "Dab", sword));
        apply(&lib, &mut g, &mut p.self_puppet, &me, look(&me), 0, 0, None, None, false);
        for (slot, e) in [(1, &wil), (2, &dab)] {
            apply(&lib, &mut g, &mut p.puppets[slot], e, look(e), slot, 0, None, None, false);
        }
        p.entities.slots[..3].clone_from_slice(&[Some(me.clone()), Some(wil.clone()), Some(dab.clone())]);
        for pp in p.puppets.iter_mut().flatten().chain(p.self_puppet.as_mut()) {
            wear_cape(&lib, &mut g, pp, Some(net::cape::Cape { style: 1, color: 0 }));
            pp.shown = true;
        }
        // each puppet's models: its body, what it holds and wears, its cape
        let casts = |pp: &Puppet| -> Vec<bool> { std::iter::once(&pp.gpu).chain(pp.attached.iter().map(|a| &a.1)).chain(pp.cape.iter().filter_map(|(_, c)| c.as_ref())).map(|m| m.casts).collect() };
        fn puppet(p: &Play, slot: usize) -> &Puppet {
            (if slot == 0 { p.self_puppet.as_ref() } else { p.puppets[slot].as_ref() }).expect("a puppet")
        }
        let wisp_models = |p: &Play, slot: usize| {
            let pp = puppet(p, slot);
            // the body, the sword, the helm, the wisp and the cape
            assert!(pp.wisp && pp.attached.len() == 3 && pp.cape.as_ref().is_some_and(|c| c.1.is_some()), "slot {slot}: a Wisp in its sword, helm and cape");
            casts(pp)
        };
        for slot in [0, 1] {
            assert_eq!(wisp_models(&p, slot), [false; 5], "slot {slot}: a Wisp's models cast nothing");
        }
        let human = puppet(&p, 2);
        assert!(!human.wisp && human.attached.len() == 2 && human.cape.as_ref().is_some_and(|c| c.1.is_some()), "the control: a human in its sword, helm and cape");
        assert_eq!(casts(human), [true; 4], "the control: a human's models cast");
        // the blob shadow: the slots' casters, in their order
        let mut walker = Walker::new(world, x, z, 0.0);
        walker.set_character(&lib, lib.lookup(HUMAN as i32).unwrap());
        let casters = |p: &Play, w: &mut Walker| p.shadow_casters(w, &lib).iter().map(|c| c.casts).collect::<Vec<bool>>();
        assert_eq!(casters(&p, &mut walker), [false, false, true], "the player's Wisp, Wil's, and the control Dab's");
        // the items attached again (a sword swapped for a bow: `Redo::Items`)
        for (slot, e) in [(1, entity(100_002, "Wil", bow)), (2, entity(100_003, "Dab", bow))] {
            assert!(apply(&lib, &mut g, &mut p.puppets[slot], &e, look(&e), slot, 33, None, None, false).is_none(), "slot {slot}: the puppet kept");
            assert!(puppet(&p, slot).held[0].is_some_and(|h| h.0 == bow), "slot {slot}: the bow in hand");
        }
        assert_eq!(wisp_models(&p, 1), [false; 5], "a Wisp's bow casts nothing either");
        assert_eq!(casts(puppet(&p, 2)), [true; 4], "the control: a human's bow casts");
        // the player's own Wisp before its puppet is made: by its entity
        p.self_puppet = None;
        assert_eq!(casters(&p, &mut walker), [false, false, true], "the player's own Wisp by its entity");
        crate::raceopts::set_looks(Default::default());
    }

    /// Another entity in a slot is made anew though it looks just like the
    /// one before it, as `ChannelEntity` makes a new `VIEntity` for a new id:
    /// a corpse's slot taken by a creature of its body (a camp's next spawn,
    /// a caster's new pet) left it the corpse's dead sprite, and it ran and
    /// fought lying on the ground. The same entity again is kept. The
    /// control: going by the model, look and items alone, as the client did
    /// before, keeps the corpse's sprite.
    #[test]
    fn another_entity_in_the_slot_is_made_anew() {
        let c = net::entity::Creature::default();
        let body = |id: u32| (id, 0xC698D870, Some(look_of(&c)), [None; 3]);
        assert_eq!(redo(body(100412), body(100412)), Redo::Keep);
        assert_eq!(redo(body(100412), body(100437)), Redo::Build);
        let mut armed = body(100437);
        armed.3[0] = Some((0xF4DD991A, 18));
        assert_eq!(redo(body(100412), armed), Redo::Build, "a new entity holding something is made anew, not only its items attached");

        let by_looks = |a: (u32, u32, Option<vi::cust::Look>, Held), b: (u32, u32, Option<vi::cust::Look>, Held)| redo((0, a.1, a.2, a.3), (0, b.1, b.2, b.3));
        assert_eq!(by_looks(body(100412), body(100437)), Redo::Keep, "the control: by its looks alone the corpse's sprite stays");
    }

    /// The server's body tint (`npctint`, go-eqoa-server's 0x7E40) is on the
    /// NPC of its name alone: Yhafiran's puppet, his name in any case on his
    /// channel, is made in his tint, and Uzrathixius beside him in the same
    /// green dragon is not (the control), nor is a player's character of
    /// Yhafiran's name; a new tint makes his puppet anew in it, the same set
    /// again keeps it, and the set gone makes it anew in the art's own colours.
    /// Needs `run/eqoa.iso` and a graphics adapter.
    #[test]
    fn a_body_tint_is_on_the_npc_of_its_name_alone() {
        const DRAGON: u32 = 0xB5C8_A651;
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Ok(mut iso) = iso::Iso::open(&path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&render::wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut renderer = render::Renderer::new(&device, &queue, render::TARGET_FORMAT);
        let mut g = Gpu { renderer: &mut renderer, device: &device, queue: &queue };
        let mut lib = Library::new();
        lib.add("CHAR.ESF", esf::Container::open(iso.read("CHAR.ESF").unwrap()).unwrap());
        let entity = |id: u32, name: &str, p256: u8| net::entity::Entity {
            id,
            model: DRAGON,
            drawn_model: DRAGON,
            creature: Some(net::entity::Creature { name: name.into(), p256, ..Default::default() }),
            ..Default::default()
        };
        let (yhafiran, twin, player) = (entity(7001, "YHAFIRAN", 0), entity(7002, "Uzrathixius", 0), entity(7003, "Yhafiran", 2));
        use crate::npctint::Tint;
        crate::npctint::set(vec![("yhafiran".into(), Tint::color(0x2A73_33FF))]);
        let tint = |p: &Option<Puppet>| p.as_ref().expect("a puppet").tint;
        let (mut him, mut beside, mut them) = (None, None, None);
        for (p, e) in [(&mut him, &yhafiran), (&mut beside, &twin), (&mut them, &player)] {
            apply(&lib, &mut g, p, e, None, 0, 0, None, None, false);
        }
        assert_eq!((tint(&him), tint(&beside), tint(&them)), (Some(Tint::color(0x2A73_33FF)), None, None));
        let aura = |p: &Option<Puppet>| p.as_ref().expect("a puppet").aura.iter().map(|w| w.nodes.len()).sum::<usize>();
        let shell = |p: &Option<Puppet>| p.as_ref().expect("a puppet").gpu.shell.as_ref().map(|s| s.colors()[0]);
        assert_eq!((aura(&him), aura(&beside), aura(&them)), (0, 0, 0), "a colour alone: no aura");
        assert_eq!((shell(&him), shell(&beside), shell(&them)), (None, None, None), "a colour alone: no shell");
        assert!(apply(&lib, &mut g, &mut him, &yhafiran, None, 0, 33, None, None, false).is_none(), "the same tint: kept");
        crate::npctint::set(vec![("yhafiran".into(), Tint::color(0x4D80_4DFF))]);
        assert!(apply(&lib, &mut g, &mut him, &yhafiran, None, 0, 66, None, None, false).is_some(), "a new tint: made anew");
        assert!(apply(&lib, &mut g, &mut beside, &twin, None, 0, 66, None, None, false).is_none(), "the twin kept");
        assert_eq!(tint(&him), Some(Tint::color(0x4D80_4DFF)));
        // a glow come on the same colour (petition 1893): made anew in it
        crate::npctint::set(vec![("yhafiran".into(), Tint { color: 0x4D80_4DFF, glow: 0xFF40_4080, ..Default::default() })]);
        assert!(apply(&lib, &mut g, &mut him, &yhafiran, None, 0, 77, None, None, false).is_some(), "a glow come: made anew");
        assert_eq!(tint(&him), Some(Tint { color: 0x4D80_4DFF, glow: 0xFF40_4080, ..Default::default() }));
        assert_eq!((aura(&him), aura(&beside)), (0, 0), "a glow (the default aura): no particles");
        assert_eq!((shell(&him), shell(&beside)), (Some([128, 32, 32]), None), "a glow: its shell in the glow; the twin none");
        // the particles template named (layout 3): both, the sword's on 5 nodes
        use net::npctint::Aura;
        let both = Tint { color: 0x4D80_4DFF, glow: 0xFF40_4080, aura: Aura { kind: Aura::BOTH, source: 0, nodes: 5 } };
        crate::npctint::set(vec![("yhafiran".into(), both)]);
        assert!(apply(&lib, &mut g, &mut him, &yhafiran, None, 0, 88, None, None, false).is_some(), "an aura named: made anew");
        assert_eq!((aura(&him), shell(&him)), (5, Some([128, 32, 32])));
        crate::npctint::set(vec![("yhafiran".into(), Tint { aura: Aura { kind: Aura::PARTICLES, source: 0, nodes: 0 }, ..both })]);
        assert!(apply(&lib, &mut g, &mut him, &yhafiran, None, 0, 89, None, None, false).is_some());
        assert_eq!((aura(&him), shell(&him)), (crate::aura::AURA_NODES, None), "particles alone");
        crate::npctint::set(Vec::new());
        assert!(apply(&lib, &mut g, &mut him, &yhafiran, None, 0, 99, None, None, false).is_some(), "the tint gone: made anew");
        assert_eq!((tint(&him), aura(&him), shell(&him)), (None, 0, None));
    }

    /// A player of a server's race in the gargoyles' body (go-eqoa-server's
    /// Gargoyle, petition 1278: "gargoyles dont show equiped weapons") holds
    /// what its channel names as `apply` makes its puppet (`racebody`): the
    /// weapons on the hands the body names, the shield on its left hand, the
    /// hands' types and projectiles as a race's body's. The same body as an
    /// NPC holds nothing, as a PS2 draws every gargoyle; so does a player's on
    /// a server that lists no races of its own (the control: the build before
    /// this attached nothing at all). A list that comes after the puppet was
    /// made hangs the items at its next `apply`, the puppet kept. Needs
    /// `run/eqoa.iso` and a graphics adapter.
    #[test]
    fn a_gargoyle_player_holds_its_weapons() {
        const GARGOYLE: u32 = 0xB4D2_D132;
        // Steelwind, the Akessan Longbow, the tower shield of the sands
        let (sword, bow, shield) = (0x17F9_870Bu32, 0xEF8C_8A36u32, 0x2486_A8D7u32);
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Ok(mut iso) = iso::Iso::open(&path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&render::wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut renderer = render::Renderer::new(&device, &queue, render::TARGET_FORMAT);
        let mut g = Gpu { renderer: &mut renderer, device: &device, queue: &queue };
        let mut lib = Library::new();
        for f in ["CHAR.ESF", "ITEM.ESF"] {
            lib.add(f, esf::Container::open(iso.read(f).unwrap()).unwrap());
        }
        let races = net::creation::Creation { classes: vec![],
            all_classes: true,
            races: vec![net::creation::Race { id: 29, like: 9, city: 0, bonus: [0; 7], class_mask: 0x7FFF, body: [GARGOYLE, GARGOYLE], name: "Gargoyle".into(), short: "GAR".into(), desc: String::new() }],
        };
        let entity = |p256: u8| net::entity::Entity {
            id: 100_501,
            model: GARGOYLE,
            drawn_model: GARGOYLE,
            creature: Some(net::entity::Creature { items: [sword, bow, shield], item_types: [1, 7], p256, ..Default::default() }),
            ..Default::default()
        };
        let nodes = |p: &Option<Puppet>| {
            let mut v: Vec<i32> = p.as_ref().expect("a puppet").attached.iter().map(|a| a.0).collect();
            v.sort_unstable();
            v
        };
        let holds = |p: &Option<Puppet>| p.as_ref().and_then(|p| p.sprite.as_ref()).expect("a sprite").holds_items;

        let mut player = None;
        apply(&lib, &mut g, &mut player, &entity(2), None, 0, 0, Some(&races), None, false);
        let p = player.as_ref().unwrap();
        assert_eq!(p.held, [Some((sword, 49)), Some((bow, 50)), Some((shield, 51))], "the hands' seats (racebody: petition 2493)");
        assert_eq!(nodes(&player), [49, 50, 51], "each item's model on its seat");
        assert_eq!(p.projectile, [Some(0), Some(0x845F_ECDD)], "the second hand's bow shoots its arrow");
        assert_eq!(crate::spells::hand_attack_types(entity(2).creature.as_ref().unwrap(), holds(&player)), [1, 7]);

        for (who, list) in [("an NPC", Some(&races)), ("a server with no races of its own", None)] {
            let mut bare = None;
            apply(&lib, &mut g, &mut bare, &entity(if who == "an NPC" { 0 } else { 2 }), None, 0, 0, list, None, false);
            assert!(nodes(&bare).is_empty(), "{who}: nothing hung");
            assert_eq!((bare.as_ref().unwrap().held, bare.as_ref().unwrap().projectile), ([None; 3], [None; 2]), "{who}");
            assert!(!holds(&bare), "{who}");
        }

        // the list after the puppet: its items at the next apply, not made anew
        let mut late = None;
        apply(&lib, &mut g, &mut late, &entity(2), None, 0, 0, None, None, false);
        assert!(nodes(&late).is_empty());
        let made_anew = apply(&lib, &mut g, &mut late, &entity(2), None, 0, 33, Some(&races), None, false);
        assert!(made_anew.is_none(), "the puppet kept");
        assert_eq!(nodes(&late), [49, 50, 51]);
    }

    /// A server's merc in a body one of its races wears is dressed as a
    /// player in it is (Heirloom petition 2772: "gear doesnt show on merc
    /// Jal'raeth"): the Jal'Raeth's robed body, which names no text slot, in
    /// plate and a helm, a sword in hand, as a merc (name colour 3, its name
    /// in the server's 0x7E5B) has the player's armour laid on (the same
    /// batches), its sword on the player's hand seat and its helm on its
    /// head, as the player's character of the same channel has. The controls:
    /// the same creature with no mercs told, and a pet the list does not name,
    /// are drawn as the PS2 draws an NPC, bare and without the helm. A merc
    /// told after its puppet was made is made anew, dressed. Needs
    /// `run/eqoa.iso` and a graphics adapter.
    #[test]
    fn a_merc_in_a_races_body_is_dressed_as_a_player() {
        const JALRAETH: u32 = 0xF51B_AB09;
        let sword = 0x17F9_870Bu32;
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Ok(mut iso) = iso::Iso::open(&path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&render::wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut renderer = render::Renderer::new(&device, &queue, render::TARGET_FORMAT);
        let mut g = Gpu { renderer: &mut renderer, device: &device, queue: &queue };
        let mut lib = Library::new();
        for f in ["CHAR.ESF", "CHARCUST.CSF", "ITEM.ESF"] {
            lib.add(f, esf::Container::open(iso.read(f).unwrap()).unwrap());
        }
        let races = net::creation::Creation { classes: vec![],
            all_classes: true,
            races: vec![net::creation::Race { id: 30, like: 0, city: 0, bonus: [0; 7], class_mask: 0x7FFF, body: [JALRAETH, JALRAETH], name: "Jal'Raeth".into(), short: "JAL".into(), desc: String::new() }],
        };
        let mercs = net::session::Mercs { own: true, names: vec!["Ralthas".into()], ..Default::default() };
        let entity = |name: &str, p256: u8| net::entity::Entity {
            id: 100_601,
            model: JALRAETH,
            drawn_model: JALRAETH,
            creature: Some(net::entity::Creature { name: name.into(), p256, items: [sword, 0, 0], item_types: [1, 11], armor: [4; 6], ..Default::default() }),
            ..Default::default()
        };
        let look = |e: &net::entity::Entity| e.creature.as_ref().map(look_of);
        let made = |e: &net::entity::Entity, list: Option<&net::session::Mercs>, g: &mut Gpu| {
            let mut p = None;
            apply(&lib, g, &mut p, e, look(e), 0, 0, Some(&races), list, false);
            p.expect("a puppet")
        };
        let drawn = |p: &Puppet| {
            let mut nodes: Vec<i32> = p.attached.iter().map(|a| a.0).collect();
            nodes.sort_unstable();
            (p.gpu.batch_count(), nodes, p.held)
        };
        let player = drawn(&made(&entity("Ralthas", 2), Some(&mercs), &mut g));
        let merc = drawn(&made(&entity("Ralthas", 3), Some(&mercs), &mut g));
        assert_eq!(merc, player, "the merc dressed as the player");
        let npc = drawn(&made(&entity("Ralthas", 3), None, &mut g));
        let pet = drawn(&made(&entity("Fido", 3), Some(&mercs), &mut g));
        assert_eq!(npc, pet, "the controls alike");
        assert!(player.0 > npc.0, "the player's armour laid on ({} batches), not the NPC's ({})", player.0, npc.0);
        assert!(player.1.len() > npc.1.len(), "the player's helm hung ({:?}), not the NPC's ({:?})", player.1, npc.1);
        assert_ne!(player.2[0], npc.2[0], "the sword on the player's hand seat, the NPC's on the body's own node");

        // the mercs told after the puppet: made anew, dressed
        let late = entity("Ralthas", 3);
        let mut p = None;
        apply(&lib, &mut g, &mut p, &late, look(&late), 0, 0, Some(&races), None, false);
        assert_eq!(drawn(p.as_ref().unwrap()), npc);
        assert!(apply(&lib, &mut g, &mut p, &late, look(&late), 0, 33, Some(&races), Some(&mercs), false).is_some(), "made anew");
        assert_eq!(drawn(p.as_ref().unwrap()), player);
        assert!(apply(&lib, &mut g, &mut p, &late, look(&late), 0, 66, Some(&races), Some(&mercs), false).is_none(), "then kept");
    }

    /// The player's own sprite, the walker's, holds items as its puppet's
    /// does (`grant_walker`), which is what `spells_frame` reads for its own
    /// hands' attack types: the gargoyles' body, the player told it wears it,
    /// holds nothing while the server lists no races of its own (the control:
    /// as a PS2, and as the build before this whatever the list) and its
    /// items, the shield on its left hand, once the server's races list it.
    /// Needs `run/eqoa.iso`.
    #[test]
    fn the_players_own_gargoyle_holds_items() {
        const GARGOYLE: u32 = 0xB4D2_D132;
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some(world) = crate::walker::tests::tunaria_round(x, z) else { return };
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let mut iso = iso::Iso::open(&path).unwrap();
        let mut lib = Library::new();
        lib.add("CHAR.ESF", esf::Container::open(iso.read("CHAR.ESF").unwrap()).unwrap());
        let mut walker = Walker::new(world, x, z, 0.0);
        walker.set_character(&lib, lib.lookup(GARGOYLE as i32).unwrap());
        let mut p = super::commands::play();
        p.self_model = Some(GARGOYLE);
        let holds = |w: &Walker| w.sprite.as_ref().map(|cs| (cs.holds_items, cs.item_node(0), cs.item_node(2)));
        p.grant_walker(&mut walker, &lib);
        assert_eq!(holds(&walker), Some((false, None, None)), "the control: no races listed");
        p.session.creation = Some(net::creation::Creation { classes: vec![],
            all_classes: true,
            races: vec![net::creation::Race { id: 29, like: 9, city: 0, bonus: [0; 7], class_mask: 0x7FFF, body: [GARGOYLE, GARGOYLE], name: "Gargoyle".into(), short: "GAR".into(), desc: String::new() }],
        });
        p.grant_walker(&mut walker, &lib);
        assert_eq!(holds(&walker), Some((true, Some(49), Some(51))));
    }

    /// The player's own emotes, the walker's (`PlayEmote`'s `SetAction`), are
    /// the table's once the server has races of its own (`raceemote`): the
    /// hill giant's wave is the human's carried onto it, not its idle, and
    /// set again (every frame) nothing more changes. The control: with no
    /// races listed the wave is the idle `SetDefaultEntries` gave it, as on a
    /// PS2. Needs `run/eqoa.iso`.
    #[test]
    fn the_players_own_emotes() {
        const HILL_GIANT: u32 = 0xFFB1_EA2C;
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some(world) = crate::walker::tests::tunaria_round(x, z) else { return };
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let mut iso = iso::Iso::open(&path).unwrap();
        let mut lib = Library::new();
        lib.add("CHAR.ESF", esf::Container::open(iso.read("CHAR.ESF").unwrap()).unwrap());
        let mut walker = Walker::new(world, x, z, 0.0);
        walker.set_character(&lib, lib.lookup(HILL_GIANT as i32).unwrap());
        let mut p = super::commands::play();
        p.self_model = Some(HILL_GIANT);
        crate::racelabel::clear();
        let wave = |w: &Walker| w.sprite.as_ref().map(|cs| (cs.entries[56].animation, cs.entries[0].animation));
        p.grant_walker(&mut walker, &lib);
        let (w, idle) = wave(&walker).unwrap();
        assert_eq!(w, idle, "the control: no races listed, the idle");
        p.session.creation = Some(net::creation::Creation { classes: vec![],
            all_classes: true,
            races: vec![net::creation::Race { id: 11, like: 9, city: 0, bonus: [0; 7], class_mask: 0x7FFF, body: [HILL_GIANT, HILL_GIANT], name: "Hill Giant".into(), short: "HGT".into(), desc: String::new() }],
        });
        p.grant_walker(&mut walker, &lib);
        let (w, idle) = wave(&walker).unwrap();
        assert_ne!(w, idle, "the human's wave");
        let clips = walker.anims.anims.len();
        p.grant_walker(&mut walker, &lib);
        assert_eq!((wave(&walker).unwrap().0, walker.anims.anims.len()), (w, clips), "again: as it was");
        assert!(walker.set_action(56).is_some());
        assert_eq!(walker.sprite.as_ref().unwrap().cur[0].anim, 56, "the wave plays");
    }
}

pub struct Gpu<'a> {
    pub renderer: &'a mut Renderer,
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
}

impl Play {
    pub fn new(session: Session, player: Player, dump: Box<net::dump::MemoryDump>) -> Self {
        // the server's patch (`s2`): as the patcher left its folder, or
        // `EQOA_S2_DIR`'s
        crate::s2::begin_session();
        // a world entry shows what Hide UI hid (`hideui`), and brings
        // Freecam's camera back (`freecam`)
        crate::hideui::show();
        crate::freecam::set(false);
        // no server's feature word yet (`live`): the disc's until a 0x07F5
        crate::live::set_features(Default::default());
        // no race words from this server yet (`racelabel`): the game's
        crate::racelabel::clear();
        // Msg000D reads `m_speed` out of the dump
        let speed = dump.speed;
        let item_quickbar = crate::itemquickbar::ItemQuickbar::load(player.server_id, &dump.player.name);
        let mut p = Play { session, player, dump, entities: Entities::default(), view_sent: None, last_send: -1, stood_sent: false, last_pos: [0.0; 3], send_interval: 100, puppets: (0..MAX_SLOTS).map(|_| None).collect(), cues: vec![crate::sound::Cue::Named("respawn", 0.4)], weather: Vec::new(), regional: Default::default(), cinder_pool: None, regional_clock: web_time::Instant::now(), retail_weather: 0, weather_fog: None, abilities: Default::default(), ability_token: 0, presses: Default::default(), hud_menus: Default::default(), pc_gems: Default::default(), autocast: Default::default(), macro_gems: Default::default(), item_quickbar, slot_asked: None, gear: Default::default(), walks: (0..MAX_SLOTS).map(|_| None).collect(), aloft_vy: vec![None; MAX_SLOTS], airs: vec![Default::default(); MAX_SLOTS], carried: vec![false; MAX_SLOTS], carry_buf: vec![Default::default(); MAX_SLOTS], actors: vec![None; MAX_SLOTS], actor_passes: vec![false; MAX_SLOTS], shortcuts: (false, false), self_actor: None, actors_in: 0, refresh_collision: false, self_model: None, self_puppet: None, self_shown: true, cam_inside: false, cam_carry: None, chat: Default::default(), typing: None, target: u32::MAX, auto_attack: false, attack: Default::default(), swung: 0, stats: Default::default(), effects: Default::default(), damage: Default::default(), rings: Default::default(), self_at: None, words: None, ui_textures: None, ui_data: None, ui_assets: None, ui_art: None, modules_taken: [false; 2], hud: None, target_info: None, target_title: String::new(), target_guild: String::new(), info_up: false, mob_info: None, talk_held: false, mob_shown_at: None, pet_id: u32::MAX, pet_name: String::new(), info_window: Default::default(), chat_pending: Vec::new(), links: Default::default(), mobwnd: Default::default(), buffs: Default::default(), link_draft: None, event_no: 0, next_links: None, shift: false, wnd_chat: None, hud_last: 0, channel: 0, reply_name: String::new(), mode: 0, dialogs: Default::default(), priv_chat: Default::default(), response: Default::default(), pending_box: None, world_change: None, arrival: Vec::new(), group: Default::default(), mbox: Default::default(), trails: Default::default(), trail_strips: Vec::new(), race_cams: None, light: Default::default(), cam_preset: Default::default(), cam_saved: Default::default(), cam_entered: false, race_framed: false, race_frame_due: Vec::new(), death: None, fade: Default::default(), dead_casters: Vec::new(), death_ms: 0, death_eye: None, start: None, quit: false, booted: false, disconnected: None, hc_fall: None, start_open: None, start_keys: Vec::new(), emote: None, edit: Default::default(), edit_keys: Vec::new(), who: Default::default(), who_wnd: Default::default(), who_open: false, search_mode: false, search: Default::default(), who_keys: Vec::new(), who_tell: None, edit_typed: 0, spells: None, projectiles: Default::default(), casts: Vec::new(), petart: Default::default(), pet_tops: Default::default(), spell_ids: vec![None; MAX_SLOTS], spell_rand: Rand(1), book: Default::default(), book_open: false, book_keys: Vec::new(), items: Default::default(), waiting: false, quests: Default::default(), quest_log: Default::default(), quest_open: false, quest_from_hud: false, quest_keys: Vec::new(), guide: Default::default(), server_quests: false, guide_from: None, guide_forced: std::env::var_os("EQOA_QUEST_GUIDE").is_some(), trainer: Default::default(), trainer_open: false, trainer_refresh: false, trainer_keys: Vec::new(), cm: Default::default(), cm_wnd: Default::default(), cm_wait_since: None, cm_open: false, cm_msgs: Vec::new(), cm_keys: Vec::new(), factions: Default::default(), faction_wnd: Default::default(), faction_open: false, faction_keys: Vec::new(), faction_follow: Default::default(), faction_heard: None, npcw: Default::default(), options: crate::options::GameOptions { compact: std::env::var_os("EQOA_SOFT_KEYBOARD").is_none() as u8, ..Default::default() }, options_wnd: Default::default(), sound_ops: Vec::new(), apply_camera: false, filters_sent: None, shouts_told: false, shouts_dropped: false, chat_unsent: 0, reopened: 0, buddies: Default::default(), buddy_wnd: crate::social::BuddyList::new(0), ignore: Default::default(), ignore_wnd: crate::social::IgnoreList::new(0), panel_open: false, pc_windows: Default::default(), panel_keys: Vec::new(), controls_open: false, guild: Default::default(), guild_cmds: Default::default(), guild_wnd: Default::default(), guild_open: None, guild_keys: Vec::new(), craft: Default::default(), recipe_wnd: Default::default(), exp_wnd: Default::default(), craft_keys: Vec::new(), craft_outs: Vec::new(), mail: Default::default(), support: Default::default(), bank: Default::default(), autorun: false, following: false, follow_id: u32::MAX, cast_window: (0, 0), rooted: false, ride: None, locks: (true, true), aim_hold: false, aim_at: 0, manual_on: false, reticle_alpha: F::new(0.5), pad_mode: 0, last_group: false, keyboard: true, touched: false, rumbles: Vec::new(), glyphs: Default::default(), bars: Vec::new(), bar_follow: None, wheel: 0.0, key_queue: Default::default(), held: None, quick: Default::default(), quick_held: None, alarm: Default::default(), quick_typed: (0, 0), map: Default::default(), loading: Default::default(), speed, walk_speed: 3.0, drawn: 0, far_last: 0, fish: Default::default(), admin: Default::default(), live: Default::default(), duel: Default::default(), record: Default::default(), bestiary: Default::default(), raid: Default::default(), meter: Default::default(), merc: Default::default(), dyepick: Default::default(), stat_panel: None, focus: None, freecam_seen: false, freecam_key: None, pointer: None, pointer_view: None, coach_talk: None, self_name_at: None, fp_body_eye: None, fp_body_said: None, acct: Default::default() };
        p.take_abilities();
        p.npcw_world_entry();
        // world entry: LoadModels and StreamFillCache under the loading screen
        let now = p.session.now() as i64;
        p.loading.begin(p.player.pos, p.player.hpr[0], false, false, now);
        // the options kept (`settings`; `VIWndInitFromMC`'s Load), and the
        // two sound classes' volumes set from them as it sets them
        p.options = crate::settings::game_options();
        p.sound_ops.push(crate::options::OptionsUp::Volume(0, p.options.fx_volume));
        p.sound_ops.push(crate::options::OptionsUp::Volume(1, p.options.music_volume));
        p
    }

    fn self_id32(&self) -> Option<u32> {
        self.session.self_id.map(|s| s as u32)
    }

    /// What play reads out of CLIENT's image: the start menu (its menus and
    /// `gWorldInfo`'s bounds) and the race cameras.
    pub fn client_data(&mut self, img: &crate::client_image::ClientImage) {
        self.start = Some(crate::startmenu::StartData::from_image(img));
        self.race_cams = Some(crate::camstyle::race_cameras(img));
        self.map.client_data(img);
        // the server's trigger names, if they came before the menus
        self.trigger_labels();
        // and the duel's entry, if the server's feature word came before them
        self.duel_menu_again();
        // and the combat record's, if its offer did
        self.record_menu_again();
        self.bestiary_menu_again(); // and the bestiary's
        self.raid_menu_again();
        self.merc_menu_again();
    }

    /// CLIENT's and SUPPORT's data, taken up as each image comes
    /// (`modules`): the start menu and the race cameras; the HUD's atlas
    /// (the viewer builds the HUD once it is here, `attach_ui`) and the UI
    /// sounds' volumes.
    fn take_modules(&mut self, sound: Option<&mut crate::sound::Sound>) {
        use crate::modules::{Module, get};
        if !self.modules_taken[0]
            && let Some(img) = get(Module::Client)
        {
            self.modules_taken[0] = true;
            // CLIENT's data as the server's patch leaves it (`s2`)
            if let Some(c) = crate::client_image::ClientImage::from_bytes(img.to_vec()) {
                self.client_data(&c.patched(crate::s2::get().image.clone()));
            }
        }
        if !self.modules_taken[1]
            && let Some(img) = get(Module::Support)
        {
            self.modules_taken[1] = true;
            if let (Some(atlas), Some(textures)) = (vi::ui::read_atlas(&img), self.ui_textures.take()) {
                self.ui_data = Some((atlas, textures));
            }
        }
        if let Some(s) = sound {
            s.take_support();
        }
    }

    /// The HUD's UI once it is built (its fonts and atlas, the layer's
    /// textures): what the update's question draws with.
    pub fn ui_parts(&self) -> Option<(&vi::ui::Vui, &crate::ui::UiAssets)> {
        self.hud.as_ref().map(|h| (&h.0, &h.1))
    }

    /// What the game server's datagrams have come to so far, for a stall's
    /// line (`stall`).
    pub fn heard(&self) -> crate::stall::Heard {
        crate::stall::Heard { count: self.session.datagrams_in, last: self.session.last_datagram }
    }

    /// One frame. Returns the player's model when the server has just named
    /// a different one (the caller re-dresses the walker). `game_frame`: one
    /// of the game's frames (`frames.rs`), which what it counts in frames
    /// steps on.
    /// The player's own sprite holds items as its puppet's does
    /// (`racebody`), so its hands swing and shoot by their weapons: the walker
    /// wears the model the player was last told of (`self_model`, which the
    /// viewer puts on it after the frame that names it).
    fn grant_walker(&self, walker: &mut Walker, lib: &Library) {
        if let (Some(cs), Some(model)) = (walker.sprite.as_mut(), self.self_model) {
            crate::racebody::grant(cs, model, true, self.session.creation.as_ref());
            let anims = &mut walker.anims;
            lib.with_view(lib.view_for(model as i32), || {
                crate::raceemote::grant(lib, cs, anims, model, true, self.session.creation.as_ref());
                // a body with no monk's moves of its own kicks as the human
                crate::raceemote::grant_moves(lib, cs, anims, model, true, self.session.creation.as_ref());
                // a body with no swim of its own swims as the table has it
                crate::raceemote::grant_swim(lib, cs, anims, model, true, self.session.creation.as_ref());
                // on a server with jumps, its fall and landing the table's
                crate::raceemote::grant_air(lib, cs, anims, model, true, self.session.jumps)
            });
        }
    }

    /// The client's own additions the server turns off for the session
    /// (`settings::qol`, go-eqoa-server's `world.vanilla_ui`), each frame:
    /// none until it says, and none from a server that never does.
    fn server_ui(&self) {
        crate::settings::qol::set_off(self.session.qol_off);
    }

    pub fn frame(&mut self, walker: &mut Walker, lib: &Library, mut g: Gpu, game_ms: i64, game_frame: bool, mut sound: Option<&mut crate::sound::Sound>) -> (Option<u32>, FrameTimings) {
        self.take_modules(sound.as_deref_mut());
        self.drawn = self.drawn.wrapping_add(1);
        let now = self.session.now();
        // the loading screen's gears, turning by the clock (`SetTime(now)`)
        self.loading.frame(lib, g.renderer, g.device, g.queue, now as i64);
        self.grant_walker(walker, lib);
        // Freecam (`freecam`): none while dead; a change said
        if crate::freecam::on() && self.is_dead() {
            walker.end_freecam();
        }
        self.freecam_said();
        let mut new_model = None;
        self.actors_scene(walker);
        let packets_at = web_time::Instant::now();
        let events = self.session.pump();
        let packets = packets_at.elapsed().as_secs_f64();
        // the player's Hardcore character fell (`net::hardcore`): its words in
        // the chat and over the death's screen
        if let Some(f) = self.session.hardcore_fall.take() {
            for l in hardcore_fall_lines(&f) {
                self.add_chat(l, [1.0, 0.35, 0.35, 1.0]);
            }
            eprintln!("play: Hardcore: fell to {:?} in {:?} at {}; the server ends the connection in {} s", f.killer, f.place, f.at, f.secs);
            self.hc_fall = Some(f);
        }
        // capes in their slot while the server's offer is taken (`cape`)
        crate::cape::set_offered(self.session.capes);
        // the pack's and the bank's records, as the server last said before a
        // dump (`inventory::pack_cap`; CLIENT's 40 where none says)
        crate::inventory::set_caps(self.session.item_lists);
        self.server_ui();
        self.coach_talk_frame(walker.cam.walk.phys.smooth_location().to_array(), now as i64);
        // a server's races' own options and the looks chosen (`raceopts`): the
        // creatures in a look made again in it (`apply`)
        crate::raceopts::set_options(self.session.race_options.as_ref());
        // a class the game does not have, by its own words (`classlabel`)
        crate::classlabel::take_from(&mut self.session);
        if let Some(b) = self.session.race_looks.take() {
            crate::raceopts::take_looks(&b);
        }
        // the NPCs' body tints the server names (`npctint`): the creatures
        // whose tint changed made again in it (`apply`)
        if let Some(t) = self.session.npc_tints.take() {
            crate::npctint::set(t);
        }
        // the server's decorations (`decorlights`): their lights drawn from
        // the next frame, their art's zones read by the walk's streamer
        if let Some(d) = self.session.decor.take() {
            crate::decorlights::set(d);
        }
        // the pets' dyes (`petdye`): the pets whose dyes changed made again in
        // them (`apply`)
        if let Some(d) = self.session.pet_dyes.take() {
            crate::petdye::set(d);
        }
        // the server takes crash reports: this client's kept ones go, each let
        // go at its answer (`crashfile`)
        if let Some(most) = self.session.crash_offer.take() {
            crate::crashfile::send_pending(&mut self.session, most);
        }
        if !self.session.crash_filed.is_empty() {
            crate::crashfile::take_answers(&mut self.session);
        }
        // the account's settings kept on the server: the offer, the list asked
        // for once after it, the sets and the results (`acctplay`)
        self.account_settings_frame();
        // a debug build's `EQOA_CRASH_TEST=<ms>`: a panic then, for a test of
        // the reports (never in a release build)
        if crate::crashfile::test_panic_due(game_ms) {
            panic!("EQOA_CRASH_TEST: a crash on purpose, {game_ms} ms into play");
        }
        // an ability's lockout a second past its own time with no end heard
        // (its end kept out as the last one's, 3012, was its own): its lock
        // badge let go (petition 3821, `Cooldowns::overdue`)
        for id in self.hud_menus.cooldowns.overdue(now as i64) {
            if let Some(a) = self.abilities.get_mut(&id)
                && a.lockout > 0
            {
                eprintln!("play: ability {id}'s lockout ran out with no 0x00CD end heard: let go");
                a.lockout = 0;
            }
        }
        for e in events {
            self.event_no += 1;
            match e {
                // a chat line's links, for the line the next event carries
                // (`add_chat`; `itemlink`)
                Event::ChatLinks(links) => self.next_links = Some((self.event_no, links)),
                Event::ItemLinkRecord { id, item } => self.links.record(id, item.map(|b| *b)),
                // a creature's details asked for by a right click (`mobwnd`)
                Event::MobDetails(a) => {
                    self.mobwnd.record(*a);
                }
                Event::TargetInfo { disposition, b, title, guild, .. } => {
                    self.target_info = Some(disposition);
                    self.rings.con = Some(b);
                    // the focus's con, while it is the target (`focus`)
                    if let Some(f) = self.focus.as_mut().filter(|f| f.id == self.target) {
                        f.con = Some(b);
                    }
                    self.target_title = title;
                    self.target_guild = guild;
                }
                Event::ReplyName(n) => self.reply_name = n,
                // Msg0045: "Profanity Filter: On" or "Off" (550, 551, 552)
                Event::ProfanityFilter(on) => {
                    let w = |n: i32| self.words.as_ref().map_or_else(|| format!("(word {n})"), |w| w.get(n, 0).to_string());
                    let line = format!("{}: {}", w(550), w(if on { 551 } else { 552 }));
                    self.add_chat(line, [1.0; 4]);
                }
                Event::Dialog { text, .. } => {
                    if crate::questguide::is_finished(&text) {
                        self.guide_finished(now);
                    }
                    self.show_dialog(&text);
                }
                Event::DialogBox { id, text, options } => self.dialog_box(id, &text, &options),
                Event::Opcode { op: 0x005E, .. } => self.msg_005e(walker),
                // Msg0777 in the world: the server ended the connection quietly
                // (a Hardcore character's fall, `net::hardcore`)
                Event::Opcode { op: 0x0777, .. } => self.msg_0777(),
                // the live game's duel (`duelplay`): 0x1502 (the feature word
                // with `liveplay`'s, below)
                Event::Opcode { op: op @ crate::duel::OP_IN, data } => {
                    self.duel_opcode(op, &data, Some(walker));
                }
                // PumpMessages' connect: the duel part reset (the live
                // client's)
                Event::Promoted => {
                    // the server opened a new game connection under a session in
                    // the world: CLIENT's `ResetWorld` (no self id until a
                    // MemoryDump), which leaves chat unsent; said, as the game
                    // says nothing
                    self.reopened += 1;
                    crate::say("net: the server opened a new game connection in the world: no chat is sent until it sends the world again (a MemoryDump)");
                    self.duel_reset();
                }
                Event::Teleport { world, pos, hpr, token } => self.msg_00b2(walker, world, pos, hpr, token, now as i64),
                // the server's ride on a vehicle (`ride`)
                Event::Opcode { op: crate::ride::OP_RIDE, data } => self.ride_said(walker, &data),
                // 0x00F8: `m_speed`, then SetSpeed (a speed buff, a snare)
                Event::Speed(v) => self.set_speed(v),
                Event::LevelExp { level, exp } => self.level_exp(level, exp),
                Event::GroupRoster { ids, names } => {
                    let me = self.self_id32();
                    self.group.roster(&ids, &names, me);
                }
                Event::RaidRoster { total, first, rows } => self.group.raid_page(total, first, rows),
                // the DPS meter's fight as it stands (`dpsmeter`);
                // `EQOA_DPS_TRACE`: each as read, on stderr
                Event::DpsMeter(m) => {
                    if std::env::var_os("EQOA_DPS_TRACE").is_some() {
                        let lines: Vec<String> = m.lines.iter().map(|l| format!("{}{} {} (pet {}) heal {} (pet {}) power {}{}", l.name, if l.own { "*" } else { "" }, l.damage, l.pet, l.heal, l.heal_pet, l.power, if l.left { " left" } else { "" })).collect();
                        eprintln!("dps: layout {} fight {} {} {} ms, {} of {} lines (own place {}), whole {} heal {} power {}: {}", m.layout, m.fight, if m.over { "over" } else { "on" }, m.length_ms, m.lines.len(), m.count, m.place, m.total, m.heal_total, m.power_total, lines.join(", "));
                    }
                    self.meter.take(m);
                }
                // the followed faction's standing (`factiontrack`)
                Event::FactionTrack { known, name, standing } => self.faction_track_heard(known, name, standing),
                Event::RaidState(st) => self.raid_state(st),
                // a server's word on a monster with nothing to say
                // (`world.mob_info`): its name and level, for the info window
                Event::MobInfo { id, level, name, extra } => self.mob_info_shown(id, level, name, extra, now),
                Event::RaidRoll(r) => self.raid_roll(r),
                Event::ReadyCheck(c) => self.ready_check(c),
                Event::MasterLoot(m) => self.master_loot(m),
                Event::GroupInvite { id, name, .. } => {
                    // Msg0773: refused at once while in a group
                    if self.group.in_group {
                        self.session.send_msg(0x0624, id, 2);
                    } else {
                        self.group.invites.push(crate::group::Invite { id, name: name.clone() });
                        if self.mode == 0 {
                            self.show_invite(&name);
                        }
                    }
                }
                Event::SummonPrompt { name, kind } => self.summon_prompt(&name, kind),
                Event::GroupInviteGone(id) => {
                    // Msg0774
                    if let Some(k) = self.group.invites.iter().position(|i| i.id == id) {
                        self.group.invites.remove(k);
                        self.show_word(635);
                    }
                }
                Event::GroupRemoved(sub) => {
                    // 0x069A (5 builds a line and shows nothing, as shipped)
                    if self.group.in_group {
                        match sub {
                            1..=4 => self.show_word(629 + sub as i32),
                            7 => self.show_word(631),
                            _ => {}
                        }
                        self.left_group();
                    }
                }
                Event::GroupDisbanded => {
                    if self.group.in_group {
                        self.show_word(634);
                        self.left_group();
                    }
                }
                Event::GroupNotice { sub, name } => {
                    // 0x069C
                    match sub {
                        3 => self.show_word(627),
                        1 => self.show_word_name(558, &name),
                        2 => self.show_word_name(628, &name),
                        4 => self.show_word_name(642, &name),
                        5 => self.show_word_name(1022, &name),
                        _ => {}
                    }
                }
                Event::State { channel: 0x40, data } => self.group.channel40(&data),
                Event::InvAdd(item) => {
                    // AddInvItem
                    let limit = item.item.max_stack;
                    crate::inventory::add_item(&mut self.dump.inventory, &item, limit, crate::inventory::pack_cap());
                    self.npcw_item_added();
                }
                Event::InvTook { slot, sound, n } => {
                    // Msg003C
                    crate::inventory::took(&mut self.dump.inventory, slot as usize, n as i64);
                    self.npcw_item_took(sound);
                }
                Event::InvMove { from, to } => crate::inventory::op003d(&mut self.dump.inventory, from as usize, to as usize),
                Event::InvUse { slot, charge } => {
                    if let Some(c) = crate::inventory::use_charge(&mut self.dump.inventory, slot as usize, charge != 0) {
                        self.cues.push(crate::sound::Cue::Ui(c));
                    }
                }
                Event::InvEquip { i, slot } => {
                    if let Some(c) = crate::inventory::equip(&mut self.dump.inventory, i as usize, slot as i64) {
                        self.cues.push(crate::sound::Cue::Ui(c));
                    }
                }
                Event::InvUnequip(slot) => {
                    if let Some(c) = crate::inventory::take_off(&mut self.dump.inventory, slot as i64) {
                        self.cues.push(crate::sound::Cue::Ui(c));
                    }
                }
                Event::QuickSlot { slot, pos } => crate::inventory::quick_slot(&mut self.dump.inventory, slot as usize, pos, self.gear.on),
                Event::GearSet { slot, name, main, off } => {
                    eprintln!("play: weapon set {slot} {name:?}: items {} and {} (0x0021)", main as i32, off as i32);
                    self.gear.set(slot, name, main, off);
                }
                Event::ItemHp { id, hp } => {
                    // Msg0060: the hit points and sound 1
                    if let Some(k) = crate::inventory::find(&self.dump.inventory, id) {
                        crate::inventory::set_hp(&mut self.dump.inventory, k, hp as i64);
                    }
                    self.cues.push(crate::sound::Cue::Ui(1));
                }
                Event::Opcode { op: crate::cinderpool::OPCODE, data } => {
                    crate::cinderpool::Pool::receive(&mut self.cinder_pool, &data, web_time::Instant::now());
                }
                Event::Opcode { op: 0x0E02, data } => self.who.recv(&data),
                // a race the game does not have, by its own words (`racelabel`)
                Event::Opcode { op: net::session::OP_RACE_LABELS_DATA, data } => crate::racelabel::take(&data),
                // the combat record (`recordplay`)
                Event::Opcode { op: net::session::OP_COMBAT_RECORD_DATA, data } => self.record_data(&data),
                // the bestiary's pages (`bestiaryplay`)
                Event::Opcode { op: net::session::OP_BESTIARY_DATA, data } => self.bestiary_data(&data),
                // the merc's windows (`mercplay`, `mercwnd`)
                Event::Opcode { op: op @ (net::mercmenu::STATE | net::mercwin::OP_MERC_WINDOW_STATE | net::mercwin::OP_MERC_WINDOW_RESULT | net::mercwin::OP_MERC_SPELLS_STATE), data } => {
                    self.merc_win_opcode(op, &data);
                }
                // the dyers' colour picker (`dyeplay`)
                Event::Opcode { op: net::dyepick::OP_DYE_PICKER, data } => self.dyepick_opcode(&data),
                // the live client's feature word and group search, and the
                // server's offer of the live auction form (`liveplay`); the
                // word goes to the duel part's copy too (`duelplay`)
                Event::Opcode { op: op @ (0x07F5 | 0x0840 | 0x7E0B), data } => {
                    if op == crate::duel::OP_FEATURES {
                        self.duel_opcode(op, &data, Some(walker));
                    }
                    self.live_opcode(op, &data);
                }
                // a server's player search (`playersearch`, `s2`): 0x1501
                // empties the list, a 0x1500 is a player found. The patch's
                // window keeps them whether it is up or not, as its handler
                // does; the who window too while it shows the search
                Event::Opcode { op: 0x1501, .. } if crate::s2::get().player_search => {
                    self.search.clear();
                    if self.search_mode {
                        self.who.list.clear();
                        self.who.pending = false;
                    }
                }
                Event::Opcode { op: 0x1500, data } if crate::s2::get().player_search => {
                    self.search.found(&data);
                    if self.search_mode
                        && let Some(f) = crate::playersearch::Found::parse(&data)
                    {
                        self.who.list.push(f.row());
                        self.who.pending = false;
                    }
                }
                Event::Opcode { op: 0x007C, data } => self.quests.recv_add(&data),
                // VIClientPart3834C::Recv1102
                Event::Opcode { op: 0x1102, data } => {
                    let modes = crate::craft::Modes { recipe: self.mode == 6, experiment: self.mode == 37 };
                    let words = self.words.clone().unwrap_or_default();
                    let out = self.craft.recv(&data, modes, &words, self.session.expansion & net::session::EXPANSION_FLAGS);
                    self.craft_outs.extend(out);
                }
                Event::Opcode { op: 0x0D41, data } => self.mail_recv(&data),
                Event::Opcode { op: crate::gram::OP_LIVE_MAIL, data } => self.mail_offer(&data),
                // the Board of Memories' list (`memoryboard`)
                Event::Opcode { op: net::session::OP_MEMORY_BOARD_DATA, data } => self.memory_data(&data),
                Event::Opcode { op: crate::mailattach::OP_MAIL_ATTACH, data } => self.mail_attach(&data),
                Event::Opcode { op: 0x1402, data } => self.cm_msgs.push(data),
                Event::Opcode { op: 0x0468, data } => {
                    if let Some(o) = self.guild.recv_0468(&data) {
                        self.guild_out(o);
                    }
                }
                Event::Opcode { op: 0x0579, data } => {
                    for o in crate::guild::Cmds::recv_0579(&data) {
                        self.guild_out(o);
                    }
                }
                Event::Opcode { op: 0x057A, data } => {
                    let idle = self.mode == 0;
                    let (inv, o) = self.guild_cmds.recv_057a(&data, &self.guild, idle);
                    match inv {
                        Some(crate::guild::Invited::Busy(m)) => {
                            let name = self.guild_cmds.name.clone();
                            self.show_word_name(650, &name);
                            self.session.send(&m);
                        }
                        Some(crate::guild::Invited::InGuild(m)) => self.session.send(&m),
                        // OpenGuild: mode 20, the box
                        Some(crate::guild::Invited::Show) => self.open_guild(20),
                        None => {}
                    }
                    if let Some(o) = o {
                        self.guild_out(o);
                    }
                }
                Event::Opcode { op: 0x07E2, data } => {
                    self.factions.recv(&data);
                    self.faction_page_heard();
                }
                // the training points as they now are (a level's, a refund's)
                Event::Opcode { op: 0x0036, data } => self.msg_0036(&data, &mut walker.cam, &mut walker.scene),
                Event::Opcode { op: 0x001C, data } => self.msg_001c(&data),
                // OutMatched: the fight refused, said in red, auto-attack off
                Event::Opcode { op: 0x077A, .. } => self.msg_077a(),
                // Msg001D: the points spent come off, and the trainer refreshes
                Event::Opcode { op: 0x001D, data } => {
                    let mut r = net::stream::Reader::new(&data);
                    let z = r.signed();
                    if !r.error {
                        self.dump.player.p40 -= z;
                        self.trainer_refresh = true;
                    }
                }
                Event::Opcode { op: 0x007D, data } => {
                    // the quest gone off the tracked set too (petition 3013):
                    // the tracker's quest at its index, as it was
                    let name = net::stream::Reader::new(&data[4.min(data.len())..]).signed();
                    let name = usize::try_from(name).ok().and_then(|i| self.session.quest_progress.get(i)).map(|q| q.name.clone());
                    if self.quests.recv_remove(&data).is_some()
                        && let Some(n) = name
                    {
                        self.quests.untracked.gone(&n);
                    }
                }
                Event::Opcode { op: op @ 0x1003..=0x1006, data } => {
                    self.ignore.recv(op, &data);
                    // Msg1003Done (not for a rename): every creature's
                    // collision refreshed against the list
                    if op != 0x1006 {
                        self.refresh_collision = true;
                    }
                }
                Event::Opcode { op: op @ (0x03D5 | 0x03D6), data } => {
                    self.buddies.recv(op, &data);
                }
                // ShowMsg(590): the other's buddy list is full
                Event::Opcode { op: 0x03D7, .. } => self.show_word(590),
                // ShowMsg(591): "Add buddy failed: Your buddy's buddy list
                // is full."
                Event::Opcode { op: 0x03D8, .. } => self.show_word(591),
                Event::Opcode { op: 0x07B2, data } => self.msg_07b2(&data),
                Event::Opcode { op: 0x076F, data } => self.buddy_request(&data),
                Event::Opcode { op: 0x0770, data } => {
                    // Msg0770: word 557 with the name
                    let name = String::from_utf8_lossy(&net::stream::Reader::new(&data).string(24)).trim_end_matches('\0').to_string();
                    self.show_word_name(557, &name);
                }
                Event::Opcode { op: 0x0771, data } => {
                    // Msg0771: why an invitation went nowhere, by type
                    let mut r = net::stream::Reader::new(&data);
                    let kind = r.u8();
                    let name = String::from_utf8_lossy(&r.string(24)).trim_end_matches('\0').to_string();
                    let word = match kind {
                        2 => Some(558),
                        1 => Some(559),
                        5 => Some(560),
                        6 => Some(587),
                        7 => Some(589),
                        8 => Some(586),
                        9 => Some(592),
                        10 => Some(642),
                        // the switch leaves the word unset: stack garbage
                        _ => None,
                    };
                    if let Some(w) = word {
                        self.show_word_name(w, &name);
                    }
                }
                Event::Assist(id) => self.msg_007b(id),
                Event::Pet(id) => {
                    self.pet_id = id.unwrap_or(u32::MAX);
                    if id.is_none() {
                        self.pet_name.clear();
                    }
                }
                Event::AbilityAdd { token, flag, ability } => {
                    // Msg00B3
                    self.ability_token = token;
                    self.abilities.insert(ability.id, *ability);
                    if flag != 0 {
                        self.show_word(721);
                    }
                }
                Event::AbilitySlot { token, index, slot } => {
                    self.ability_token = token;
                    if self.slot_asked.is_some_and(|(i, s, _)| i == index as i64 && s == slot as i64) {
                        self.slot_asked = None;
                    }
                    self.ability_slot(index as i64, slot as i64);
                }
                Event::AbilityMoveSlot { token, from, to } => {
                    // Msg00B5
                    self.ability_token = token;
                    let (from, mut to) = (from as i64, to as i64);
                    let mut found = None;
                    for (k, a) in self.abilities.iter_mut() {
                        if a.valid != 0 {
                            if a.slot == from {
                                found = Some(*k);
                            }
                            if from < a.slot {
                                a.slot -= 1;
                            }
                        }
                    }
                    if from < to {
                        to -= 1;
                    }
                    for a in self.abilities.values_mut() {
                        if a.valid != 0 && a.slot >= to {
                            a.slot += 1;
                        }
                    }
                    if let Some(a) = found.and_then(|k| self.abilities.get_mut(&k)) {
                        a.slot = to;
                    }
                }
                Event::AbilityMoveIndex { token, from, to } => {
                    // Msg00B6
                    self.ability_token = token;
                    let (from, to) = (from as i64, to as i64);
                    let mut found = None;
                    for (k, a) in self.abilities.iter_mut() {
                        if a.display_index == from {
                            found = Some(*k);
                        }
                        if from < a.display_index && a.display_index < 252 {
                            a.display_index -= 1;
                        }
                    }
                    for a in self.abilities.values_mut() {
                        if a.display_index >= to && a.display_index < 252 {
                            a.display_index += 1;
                        }
                    }
                    if let Some(a) = found.and_then(|k| self.abilities.get_mut(&k)) {
                        a.display_index = to;
                    }
                }
                Event::AbilityRemove { token, index } => {
                    // Msg00B8
                    self.ability_token = token;
                    if let Some(k) = self.abilities.iter().find(|(_, a)| a.display_index == index as i64).map(|(k, _)| *k) {
                        self.abilities.remove(&k);
                    }
                }
                Event::AbilityClearBar { token } => {
                    // Msg00FF
                    self.ability_token = token;
                    for a in self.abilities.values_mut().filter(|a| a.display_index < 252) {
                        a.valid = 0;
                        a.slot = -1;
                    }
                }
                Event::AbilityUsable { token, id, p14 } => {
                    // Msg00FD
                    self.ability_token = token;
                    if let Some(a) = self.abilities.get_mut(&(id as i64)) {
                        a.p14 = p14 as i64;
                        if p14 == 0 {
                            a.valid = 0;
                            a.slot = -1;
                        }
                    }
                }
                Event::AbilityLockout { index, token, lockout } => {
                    // Msg00CD
                    self.ability_token = token;
                    if let Some(a) = self.abilities.values_mut().find(|a| a.display_index == index as i64) {
                        // its lockout (the game's lock badge) and its recast
                        // timer from now (Spell Cooldowns, petition 2946); an
                        // end that is the last lockout's kept out (3012)
                        if !self.hud_menus.cooldowns.came(a.id, &mut a.lockout, lockout as i64, self.session.now() as i64) {
                            eprintln!("play: 0x00CD end of ability {} with its lockout still running: the last one's, kept", a.id);
                        }
                        if lockout > 0 {
                            let id = a.id;
                            self.attack_with_ability(id);
                        }
                    }
                }
                Event::Action { id, action } => {
                    // Msg 0x0775: the player's own only for action 34.
                    // A Wisp's action but a swing is its wisp's (`wisp::owns`).
                    if Some(id) == self.self_id32() {
                        if action == 34 {
                            match self.self_puppet.as_mut().and_then(|p| p.wisp_rig.as_mut()) {
                                Some(w) => _ = w.cs.set_action(34, &w.anims, &mut w.rand),
                                None => _ = walker.set_action(34),
                            }
                        }
                    } else if let Some(slot) = self.entities.slots.iter().position(|e| e.as_ref().is_some_and(|e| e.id == id))
                        && let Some(p) = self.puppets[slot].as_mut()
                        && let Some(cs) = p.sprite.as_mut()
                    {
                        match p.wisp_rig.as_mut().filter(|_| crate::wisp::owns(action as i32)) {
                            Some(w) => _ = w.cs.set_action(action as i32, &w.anims, &mut w.rand),
                            None => _ = cs.set_action(action as i32, &p.anims, &mut p.rand),
                        }
                    }
                }
                Event::PlayerP2C(v) => self.dump.player.p2c = v as i64,
                Event::State { channel: 0x42, data } => {
                    self.stats = net::dump::read_stats(&mut net::stream::Reader::new(&data));
                    // the same m_player.m_p30 the dump set (the breath gauge's)
                    self.dump.player.p30 = self.stats.p30;
                }
                Event::State { channel: 0x43, data } => net::dump::read_effects(&mut self.effects, &data),
                // Channel44: the server-load channels (`adminplay`)
                Event::State { channel: channel @ 0x44..=0x6B, data } => self.admin_channel44(channel, &data),
                Event::State { channel, data } if let Some(slot) = net::entity::slot_of_channel(channel) => {
                    let self_id = self.session.self_id;
                    let skel = self.puppets[slot].as_ref().and_then(|p| p.sprite.as_ref()).map_or(0, |s| s.skel_type);
                    let scene = &mut walker.scene;
                    let walk = &mut self.walks[slot];
                    let had = self.actors[slot];
                    let jumps = self.session.jumps;
                    let vy = &mut self.aloft_vy[slot];
                    let air = &mut self.airs[slot];
                    // the live game's look, when the server said it is in force
                    self.entities.live_look = self.session.live_look;
                    crate::s2::set_server_armor(self.session.armor_look);
                    // where it was drawn and its speed, before this update
                    let was = self.entities.slots[slot].as_ref().and_then(|e| Some((e.id, e.actor_pos, e.creature.as_ref()?.velocity)));
                    // the vehicles flying now (a decoration's art on the move:
                    // the sleigh on its tour), for `carried_by`
                    let movers = flying_vehicles(&self.entities.slots);
                    let mut carry = false;
                    self.entities.channel(slot, &data, self_id, now, UPDATE_RATE, |e| {
                        // the vehicle itself, or one flying with it: where the
                        // server puts it, never dropped onto a floor (the
                        // owner, 2026-11-17: "santa is clipping through the
                        // sleigh like he is standing on the ground and
                        // sometimes players are"): the floor under the reins
                        // was the sleigh's own top, or a roof flown over
                        carry = crate::decorlights::is_art(e.model) || e.creature.as_ref().is_some_and(|c| carried_by(&movers, e.pos, c.velocity));
                        if carry {
                            e.extrapolated = game_ms;
                            return;
                        }
                        if walk.as_ref().map(|w| w.0) != Some(e.id) {
                            let mut w = WalkControl::<Ee>::default();
                            w.init(Vect3::default(), Vect3::default(), scene);
                            *walk = Some((e.id, w));
                            *air = Default::default();
                        }
                        // VICreatureEntity::Sync: the update becomes the walk
                        // control's physics; a creature that does not walk is
                        // put on the ground at once.
                        if let (Some(c), Some((_, w))) = (&e.creature, walk.as_mut()) {
                            let p = WalkPhysics::<Ee> {
                                position: v3(e.pos),
                                angles: v3(e.hpr),
                                velocity: v3(c.velocity),
                                angular_vel: v3(c.angular_vel),
                                force: v3(c.accel),
                                torque: v3(c.angular_accel),
                                floor: F::new(c.floor),
                                loco_state: c.state as i32,
                                target_heading: F::new(c.target_heading),
                                flags: c.walk_flags,
                                ..Default::default()
                            };
                            w.parm64 = had.filter(|a| a.id == e.id).map_or(-1, |a| a.actor as i32);
                            w.set_update_physics(&p, scene);
                        }
                        if e.creature.as_ref().is_some_and(|c| c.p255 == 0) {
                            let (mut pos, mut hpr) = (v3(e.pos), v3(e.hpr));
                            // a player in the air on a server with jumps at its
                            // height (`jump`), the rest on the ground
                            let aloft = e.creature.as_ref().is_some_and(|c| crate::jump::aloft(jumps, c));
                            *vy = e.creature.as_ref().filter(|_| aloft).map(|c| F::new(c.velocity[1]));
                            let stood = crate::jump::ground(scene, skel, aloft, &mut pos, &mut hpr);
                            // its jump as drawn: up from the update in the air,
                            // down at one on a floor's gait or stood on one
                            if let Some(c) = e.creature.as_ref() {
                                *air = air.update(aloft, c.state, c.velocity[1]);
                                if aloft {
                                    *air = air.drawn(stood, F::new(c.velocity[1]));
                                }
                            }
                            e.pos = pos.to_array();
                            e.hpr = hpr.to_array();
                        }
                        e.extrapolated = game_ms;
                    });
                    self.carried[slot] = carry;
                    // a flying vehicle and what it carries: each update kept,
                    // and drawn `CARRY_DELAY` behind along a curve through
                    // them (the owner, 2026-11-17: "the sleigh ride is still
                    // not smooth enough"): no correction ever shows, where
                    // easing each one in still nudged a rider's whole view
                    let buf = &mut self.carry_buf[slot];
                    match self.entities.slots[slot].as_mut().filter(|e| carry && was.is_none_or(|w| w.0 == e.id)) {
                        Some(e) => {
                            let v = e.creature.as_ref().map_or([0.0; 3], |c| c.velocity);
                            let sample = CarrySample { ms: game_ms, pos: e.pos, vel: v, heading: e.hpr[0] };
                            // a jump the size of a teleport, or a long silence: anew
                            if buf.back().is_some_and(|b| game_ms - b.ms > 2000 || game_ms < b.ms || (0..3).map(|i| (b.pos[i] - e.pos[i]).powi(2)).sum::<f32>() > CARRY_SNAP * CARRY_SNAP) {
                                buf.clear();
                            }
                            // two in one frame: the newer stands for both
                            if buf.back().is_some_and(|b| b.ms == game_ms) {
                                buf.pop_back();
                            }
                            buf.push_back(sample);
                            while buf.len() > 8 {
                                buf.pop_front();
                            }
                            e.vel = [0.0; 3];
                            e.rot = [0.0; 3];
                        }
                        None => buf.clear(),
                    }
                    // a player aloft goes on from where it was drawn though its
                    // speed came unchanged (`jump::keeps_its_blend`)
                    if let Some(e) = self.entities.slots[slot].as_mut()
                        && let Some((id, drawn, v)) = was
                        && e.id == id
                        && e.creature.as_ref().is_some_and(|c| crate::jump::keeps_its_blend(self.session.jumps, c, v))
                    {
                        for i in 0..3 {
                            e.vel[i] = drawn[i] - e.pos[i];
                        }
                    }
                }
                Event::Disconnected(r) => {
                    self.cinder_pool = None;
                    let text = net::session::disconnect_word(r)
                        .and_then(|w| self.words.as_ref().map(|t| t.get(w, 0).to_string()))
                        .filter(|t| !t.is_empty())
                        .unwrap_or_else(|| format!("Disconnected (reason {r})."));
                    eprintln!("play: disconnected (reason {r}): {text}");
                    #[cfg(target_arch = "wasm32")]
                    if !self.booted {
                        crate::web::disconnected(&text);
                    }
                    self.disconnected = Some(r);
                }
                Event::Chat(text, color) => self.server_line(text, color),
                // the group's chat: the group's waypoint read too, with the
                // Map on (`groupmark`)
                Event::GroupChat { text, .. } => self.group_line(text),
                // CastingCombat (0x00B1) and Msg0776: an effect to play; one
                // the player cast itself (0x0776) it has already played.
                Event::Opcode { op, data } => {
                    if self.bank_opcode(op, &data) || self.npcw_opcode(op, &data) || self.support_opcode(op, &data) || self.fishing_opcode(op, &data) || self.admin_opcode(op, &data) {
                    } else if op == 0x00DB {
                        self.damage_indication(&data, walker.cam.camera_mode);
                    } else if op == 0x00FC {
                        // m_p06DC8: held in place
                        self.rooted = data.first().is_some_and(|&b| b != 0);
                    } else if let Some(c) = crate::spells::cast_of(op, &data) {
                        // CastingCombat: a cast of the player's own stamps the
                        // cast window, through which the walk walks
                        if op == 0x00B1 && Some(c.caster) == self.self_id32() {
                            let now = self.session.timer();
                            self.cast_window = cast_window(self.cast_window, now, c.time);
                            eprintln!("play: own cast (0x00B1): time {}, effect {:#010x}; walking {:.2} s", c.time, c.effect, (self.cast_window.1 - now) as f64 / 983.04);
                        }
                        if !(op == 0x0776 && Some(c.caster) == self.self_id32()) {
                            self.casts.push(c);
                        }
                    }
                    }
                Event::Weather { weather, instant } => {
                    // stamped with the server's hour, which every window shares
                    let hour = self.session.time_of_day().map_or(String::new(), |h| format!(" at hour {:.4}", h.0));
                    eprintln!("play: weather {weather}{}{hour}", if instant { " (instant)" } else { "" });
                    self.retail_weather = weather;
                    // a rain or snow preview holds the atmosphere until it ends
                    if self.regional.preview.and_then(|p| p.retail_byte()).is_none() {
                        self.weather.push(Atmos::Weather(weather, instant));
                    }
                }
                Event::WeatherZones(zones) => {
                    self.weather_world();
                    let now = self.regional_ms();
                    eprintln!("play: regional weather for {} zones", zones.len());
                    self.regional.take(zones, now);
                }
                Event::WorldEntry { self_id, player, dump } => {
                    eprintln!("play: world entry again as {self_id:#x} at {:?}", player.pos);
                    // a dump puts the player where it says: off any ride
                    self.ride = None;
                    // Msg000D in play: EnterWorld, then SetLocation and
                    // SetOrbitAngleBehind at the dump's place (a respawn is
                    // a dump at the bind point), another world's file read
                    // first, black until it is in (`world_entered`)
                    let mut elsewhere = false;
                    // no jump before a report from the dump's place stands
                    self.stood_sent = false;
                    let (arrival, heading, here) = (player.pos, player.hpr[0], player.world == self.player.world);
                    let far = !here || crate::loading::far(walker_at(walker), arrival);
                    // a world still being entered: a dump into it is a move
                    // into it, never a place in the old world's walk
                    if player.world != self.player.world || self.world_pending() {
                        match crate::s2::get().world_file(player.world) {
                            Some(f) => {
                                eprintln!("play: the dump's world {} ({f}) at {:?}", player.world, player.pos);
                                // SetLocation at the dump's place, as it is
                                self.world_change = Some((f.to_string(), Spawn { pos: player.pos, heading: player.hpr[0], placing: Placing::AsGiven }));
                                elsewhere = true;
                            }
                            None => eprintln!("play: the dump's world {}, which the disc's world table does not have", player.world),
                        }
                    } else {
                        walker.place(player.pos, player.hpr[0]);
                    }
                    self.filters_sent = None;
                    // Msg000D's `m_wndGame->SetMode(1)`: every window closed,
                    // the quick-chat menus too (`windows_closed_by_dump`)
                    self.set_mode_0(walker);
                    self.windows_closed_by_dump();
                    self.player = player;
                    // Msg000D reads `m_speed` out of the dump (no SetSpeed)
                    self.speed = dump.speed;
                    self.dump = dump;
                    self.take_abilities();
                    self.respawned(walker);
                    if elsewhere {
                        self.fade.set(1.0, 0.0);
                        // the walker is built again there (`world_entered`)
                        self.cam_carry = self.cam_entered.then_some((self.cam_saved.mode, None));
                    }
                    if here || elsewhere {
                        self.loading.begin(arrival, heading, elsewhere, false, now as i64);
                        if far {
                            self.loading.hold_far();
                        }
                    }
                    if self.cam_entered {
                        let rc = self.race_camera();
                        crate::camstyle::set_style(&mut walker.cam, self.cam_saved.mode, rc, &mut walker.scene);
                    }
                    self.npcw_world_entry();
                    self.bank_reset();
                    self.mail_connect();
                    self.support_connect();
                    self.pet_id = u32::MAX;
                    self.pet_name.clear();
                    // Msg000D's PlayCue
                    self.cues.push(crate::sound::Cue::Named("respawn", 0.4));
                    // and its SetSky(m_camera, 1): the sky where it stands, at once
                    self.weather.push(Atmos::SkyNow);
                }
                _ => {}
            }
        }
        self.agree_entity_view();
        self.agree_raid_roster();
        // Pet Effects: the server told what the Extended row says (off, what it
        // sent forgotten)
        self.session.agree_pet_effects(crate::settings::pet_effects());
        // Group Effects: the same for the members' tiny icons (off, none drawn)
        self.session.agree_group_effects(crate::settings::group_effects());
        // Debuff Icons: the same for the player's effects on creatures (off,
        // none drawn under their plates)
        self.session.agree_npc_debuffs(crate::settings::npc_debuffs());
        // Power Bars: the server told what its row says (off, what it sent
        // forgotten and the raid list's power not drawn)
        self.session.agree_power_bars(crate::settings::power_bars());
        // the regional weather: asked for while Options' Weather is above 0;
        // another world forgets it and ends a preview
        self.session.agree_weather(crate::settings::client().weather > 0);
        self.weather_world();
        // Buff Window: the server told what its row says (off, the game's strip)
        self.session.agree_buffs(crate::settings::buff_window());
        // Stat Window: a server that sends its offence and defence figures
        // told whether the window is open (closed, or the stat caps the
        // game's, they are forgotten: `statwnd`)
        self.session.agree_stat_figures(crate::settings::stat_window());
        // Quest Markers: the server told what its row says (off, none drawn)
        self.session.agree_head_marks(crate::settings::head_marks());
        self.agree_number_tags();
        // Spell Effects: the server told the number (it may send more past 24)
        self.agree_spell_effects();
        self.agree_dps_meter();
        self.agree_faction_track();
        self.agree_quests();
        self.guide_wait(now);
        self.record_menu(); // Character > Combat Record once the server offers it
        self.bestiary_menu(); // Character > Bestiary once the server offers it
        self.agree_raid();
        self.raid_menu(); // Community > Group > Raid once the server offers it
        self.merc_menu(); // Community > Group > Dismiss Mercenary while one's merc is out
        self.agree_item_links();
        // Options > Interface's Profanity Filter, to a server that asks (0x7E60)
        self.session.agree_profanity_filter(crate::settings::profanity_filter().wire());
        self.refresh_target_state();
        self.drop_lost_focus();
        self.drop_stale_mob_info(now);
        if self.has_self() {
            self.auto_attack_tick(walker, now);
            self.self_visibility(walker);
            // First Person Body's eye, at the face (`fp_body_eye`):
            // after the walker's frame put the game's, before it is drawn
            if let Some(at) = self.fp_body_eye {
                walker.eye.position = Vect3::of(at.x, at.y, at.z);
            }
            self.options_tick();
            self.tell_shouts();
        }
        self.end_options_preview();
        // what the Options window asked of the sound device and the camera
        // (kept until there is a device: the volumes loaded with the options)
        for op in if sound.is_some() { std::mem::take(&mut self.sound_ops) } else { Vec::new() } {
            let Some(s) = sound.as_deref_mut() else { continue };
            match op {
                crate::options::OptionsUp::Volume(cls, v) => s.dev.set_sound_class_volume(cls, v.0),
                crate::options::OptionsUp::Output(stereo) => s.dev.set_output_mode(stereo as i32),
                crate::options::OptionsUp::Preview(t) => s.preview = Some(t),
                crate::options::OptionsUp::PreviewEnd => s.end_preview(),
                crate::options::OptionsUp::Apply | crate::options::OptionsUp::Transfer(_) => {}
            }
        }
        if let Some(s) = sound.as_deref_mut() {
            s.battle_option = self.options.battle as i32;
        }
        // the options saved: ToggleCameraStyle when the follow option and the
        // style disagree
        if std::mem::take(&mut self.apply_camera) {
            let follow = self.options.follow != 0;
            let mode = walker.cam.camera_mode;
            if (mode == 2 && !follow) || (mode == 3 && follow) {
                let rc = self.race_camera();
                self.cam_saved = crate::camstyle::toggle(&mut walker.cam, follow, rc, &mut walker.scene);
            }
        }
        // PlayEmote's action on the player's own sprite
        if let Some(a) = self.emote.take() {
            walker.set_action(a);
        }
        // UpdateGame: back in play, the next waiting dialog (OpenDialog's
        // b 1).
        if self.mode == 0
            && let Some(d) = self.dialogs.pop_front()
        {
            self.open_dialog(&d, true);
        } else if self.mode == 0
            && let Some(d) = self.pending_box.take()
        {
            self.show_dialog_box(d);
        } else if self.mode == 0
            && let Some(i) = self.group.invites.first()
        {
            let name = i.name.clone();
            self.show_invite(&name);
        } else if self.mode == 0 && self.alarm.on {
            let words = self.words.clone();
            let w = move |n: i32| words.as_ref().map_or_else(|| format!("(word {n})"), |t| t.get(n, 0).to_string());
            let now = self.session.now() as i64;
            if let Some(o) = self.alarm.tick(now, &w) {
                self.alarm_outs(vec![o]);
            }
        }
        // the duel part's Process: its waiting invitations (`duelplay`)
        self.duel_tick();
        let self_id = self.session.self_id;
        // UpdateGame: the player's own actor where its walk has taken it,
        // before the other creatures walk
        self.place_self_actor(walker, lib);
        // UpdateCreatures / VICreatureEntity::Walk: a creature with its own
        // walk physics (a player, +0x255) is stepped by it (it stops at the
        // other actors, its own passed over); any other is carried along its
        // velocity since it was last moved (ExtrapolateMove).
        let me = self.self_id32();
        let walks = self.admin.walks();
        for (slot, e) in self.entities.slots.iter_mut().enumerate() {
            let Some(e) = e else { continue };
            let Some(c) = &e.creature else { continue };
            if Some(e.id) == me {
                continue;
            }
            // `if (m_p2BD48) c->Walk()`: TEST's Extrapolate (`adminplay`)
            if !walks {
                continue;
            }
            // a decoration's art (a sleigh, a tree: `decorlights`) stands where
            // the server puts it: never stood on a floor of the scene, which
            // a zone's sprite (the sled) climbed, step by step, onto its own
            // top, 600 up in the air; and whatever flies with it (`carried`)
            if crate::decorlights::is_art(e.model) || self.carried[slot] {
                // carried on along its velocity (the server flying it: Santa's
                // sleigh on its tour), never set on a floor
                let dt = (game_ms - e.extrapolated) as i32 as f32 * 0.001;
                for i in 0..3 {
                    e.pos[i] += c.velocity[i] * dt;
                }
                e.extrapolated = game_ms;
                continue;
            }
            if c.p255 != 0
                && let Some((_, w)) = self.walks[slot].as_mut()
            {
                w.parm64 = self.actors[slot].filter(|a| a.id == e.id).map_or(-1, |a| a.actor as i32);
                w.process(1, &mut walker.scene);
                e.pos = w.committed.position.to_array();
                e.hpr = [w.committed.angles.x.0, 0.0, 0.0];
                continue;
            }
            let skel = self.puppets[slot].as_ref().and_then(|p| p.sprite.as_ref()).map_or(0, |s| s.skel_type);
            let dt = F::<Ee>::new((game_ms - e.extrapolated) as i32 as f32) * F::new(0.001);
            let (mut pos, mut hpr) = (v3(e.pos), v3(e.hpr));
            let vy = self.aloft_vy[slot].as_mut().filter(|_| crate::jump::aloft(self.session.jumps, c));
            let stood = crate::jump::extrapolate_move(&mut walker.scene, skel, vy, &v3(c.velocity), dt, &mut pos, &mut hpr);
            // a jumper drawn down to a floor (`jump::Air`)
            if let Some(vy) = self.aloft_vy[slot].filter(|_| crate::jump::aloft(self.session.jumps, c)) {
                self.airs[slot] = self.airs[slot].drawn(stood, vy);
            }
            e.pos = pos.to_array();
            e.hpr = hpr.to_array();
            e.extrapolated = game_ms;
        }
        self.entities.extrapolate(self_id, now, UPDATE_RATE);
        self.draw_carried(game_ms);
        // a rider on its vehicle's deck as the vehicle is drawn (`ride`)
        self.ride_frame(walker);
        self.admin_hold_glide();
        let clock = self.session.timer();
        self.position_due(&walker.cam.walk.committed, clock);
        let me = self.self_id32();
        // the creatures that make their sounds: the PS2's 24 (`heard`)
        let heard = heard_slots(&self.entities.slots, me, &walker.eye.position);
        // the far characters' turns, by how many were far the last frame
        let every = far_pose_every(self.far_last);
        let mut far = 0;
        let creatures_at = web_time::Instant::now();
        for (slot, entity) in self.entities.slots.iter().enumerate() {
            // each one as the game draws it: its `GetModel()` as `Changed`
            // last set it (`drawn_model`)
            let want = entity.as_ref().filter(|e| Some(e.id) != me && e.drawn_model != 0);
            if let Some(e) = entity
                && Some(e.id) == me
                && e.drawn_model != 0
                && self.self_model != Some(e.drawn_model)
            {
                self.self_model = Some(e.drawn_model);
                new_model = Some(e.drawn_model);
            }
            if let Some(e) = entity
                && Some(e.id) == me
                && e.drawn_model != 0
            {
                // a dye picked at a dyer, previewed (`dyeplay`)
                let previewed = dyeplay::preview(&self.dyepick, e);
                let e = previewed.as_ref().unwrap_or(e);
                let look = e.creature.as_ref().map(look_of);
                let body_wanted = self.first_person_body(walker);
                apply_view(lib, &mut g, &mut self.self_puppet, e, look, slot, game_ms, self.session.creation.as_ref(), self.session.mercs.as_ref(), self.session.jumps, body_wanted);
                let want = if body_wanted { None } else { cape_of(&self.session, e) };
                if let Some(p) = self.self_puppet.as_mut() {
                    wear_cape(lib, &mut g, p, want);
                }
            }
            // a creature's sounds are shared while it is loaded
            let sounds_of = |p: &Option<Puppet>| p.as_ref().and_then(|p| p.sprite.as_ref()).map(|cs| cs.sounds()).unwrap_or_default();
            let Some(e) = want else {
                if let Some(s) = sound.as_deref_mut() {
                    let_go(s, &mut self.puppets[slot]);
                }
                self.puppets[slot] = None;
                continue;
            };
            let look = e.creature.as_ref().map(look_of);
            if let Some(mut old) = apply(lib, &mut g, &mut self.puppets[slot], e, look, slot, game_ms, self.session.creation.as_ref(), self.session.mercs.as_ref(), self.session.jumps)
                && let Some(s) = sound.as_deref_mut()
            {
                s.share_sounds(lib, &sounds_of(&self.puppets[slot]));
                let_go(s, &mut old);
            }
            let Some(p) = self.puppets[slot].as_mut() else { continue };
            wear_cape(lib, &mut g, p, cape_of(&self.session, e));
            let f = F::<Ee>::new;
            // a pet in a zone's prop (`petart`): at its row's scale, moved by
            // its rams and a shot's recoil
            let prop = crate::decorlights::pet_art(e.drawn_model).filter(|_| p.sprite.is_none());
            let (scale, off) = match &prop {
                Some(art) => {
                    let slots = &self.entities.slots;
                    let me_at = self.self_at.map(|(p, _)| p);
                    let place = |id: u32| if Some(id) == me { me_at } else { slots.iter().flatten().find(|t| t.id == id).map(|t| t.actor_pos) };
                    (pet_scale(art, e), self.petart.offset(slot, e.actor_pos, game_ms, place))
                }
                None => (if e.scale > 0.0 { e.scale } else { 1.0 }, [0.0; 3]),
            };
            let actor = Matrix44::transform(
                &Vect3::new(f(e.actor_hpr[0]), f(e.actor_hpr[1]), F::ZERO),
                f(scale),
                &Vect3::new(f(e.actor_pos[0] + off[0]), f(e.actor_pos[1] + off[1]), f(e.actor_pos[2] + off[2])),
            );
            // As the game rasters it: past its off distance not at all
            // (`VIScene::RasterActor`, at the actor's place), and of an LOD
            // body the one level its distance picks (`VILODSprite::Raster`),
            // from no farther than the game's camera could be (`lod::eye`);
            // out to NPC/PC Distance where that is farther (`lod`), and
            // there posed in its turn (`far_pose_every`), past it not at all.
            let at = Vect3::new(f(e.actor_pos[0]), f(e.actor_pos[1]), f(e.actor_pos[2]));
            let eye = crate::lod::eye(&walker.cam, &walker.eye.position);
            let lod_on = crate::settings::client().lod;
            let shown = crate::lod::within(&at, &eye, crate::lod::view_dist(&p.gpu.lod_dists));
            let near = crate::lod::within(&at, &eye, crate::lod::off_dist(&p.gpu.lod_dists));
            far += (shown && !near) as u32;
            let pose = p.first || near || (shown && self.drawn.wrapping_add(slot as u32).is_multiple_of(every));
            let (matrix, palette) = match p.sprite.as_mut() {
                Some(cs) => {
                    p.anims.time = game_ms;
                    // UpdateCreatures: a dead creature's sprite dies, a walking
                    // one's follows its walk control, any other takes
                    // SetLocomotion(state) (`creature_loco`).
                    if let Some(c) = &e.creature {
                        let walk = self.walks[slot].as_ref().map(|(_, w)| w).filter(|_| c.p255 != 0);
                        match (creature_loco(c.state, walk.is_some()), walk) {
                            // laid down at once for a corpse seen first, its
                            // spells ended
                            (CreatureLoco::Death, _) => {
                                if !cs.dead {
                                    cs.set_death(true, p.first, &p.anims, &mut p.rand, None);
                                    self.dead_casters.push(slot as i32);
                                }
                            }
                            (CreatureLoco::Walk, Some(w)) => {
                                w.update_sprite(cs, &p.anims, &mut p.rand);
                            }
                            _ => {
                                cs.set_locomotion(c.state as i32, &p.anims, &mut p.rand);
                                // a player's jump: the fall in by its top, the
                                // landing once down (`jump::draw_air`)
                                crate::jump::draw_air(&mut self.airs[slot], self.aloft_vy[slot], cs, &p.anims, &mut p.rand);
                            }
                        }
                        if watching(&c.name) {
                            let w = self.walks[slot].as_ref().map(|(_, w)| w);
                            eprintln!(
                                "[watch] {game_ms} {} pos {:.2?} drawn {:.2?} state {} p255 {} walk {:?} vel {:.2?} anim {:?} stamp {} pose {} frame {} blend {:.2} air {:?} tint {}",
                                c.name,
                                e.pos,
                                e.actor_pos,
                                c.state,
                                c.p255,
                                w.map(|w| (w.committed.loco_state, w.phys.flags)),
                                c.velocity,
                                [cs.cur[0].anim, cs.cur[1].anim],
                                e.stamp,
                                pose,
                                if cs.cur[0].play >= 0 { cs.h.plays.get(cs.cur[0].play).frame_a } else { -1 },
                                crate::jump::blended(cs, &p.anims),
                                self.airs[slot],
                                p.tint.map_or_else(|| "none".to_string(), |t| if t.glow != 0 { format!("{:08X} glow {:08X}", t.color, t.glow) } else { format!("{:08X}", t.color) })
                            );
                        }
                    }
                    // VICSprite::Process: the sounds its triggers fired, for the
                    // 24 heard (`heard_slots`) within earshot; past them it is
                    // quiet, its loops stopped (`hush`)
                    if let Some(s) = sound.as_deref_mut() {
                        let heard = heard[slot] && CSprite::calc_volume_and_pan(&walker.eye.position, &walker.eye.direction, &at).0 > F::ZERO;
                        if heard && p.wisp {
                            // a Wisp's moving makes no sound (`wisp::Hushed`)
                            let quiet = crate::wisp::step_sounds(cs);
                            let mut sink = s.sink();
                            cs.process_sounds(&walker.eye.position, &walker.eye.direction, &at, Some(&mut crate::wisp::Hushed { inner: &mut sink, quiet }));
                        } else if heard {
                            cs.process_sounds(&walker.eye.position, &walker.eye.direction, &at, Some(&mut s.sink()));
                        } else {
                            hush(cs, s);
                        }
                    }
                    // VIHSprite::Raster's Process at the skeleton's level for
                    // its distance, from the eye the levels go by
                    // (`lod::anim_level`; every node with Level of Detail off)
                    if pose {
                        cs.h.process(crate::lod::anim_level(&cs.h, &actor, &eye, lod_on), &p.anims);
                    }
                    p.first = false;
                    let m = cs.h.calc_trans_about_center(&actor, &p.anims);
                    // Feet on Slopes (`feet`): the legs fitted to the ground
                    // under each foot, for a body standing near the eye; drawing
                    // only, after the pose and before what reads its nodes
                    if pose {
                        let standing = e.creature.as_ref().is_some_and(|c| {
                            let walk = self.walks[slot].as_ref().map(|(_, w)| w).filter(|_| c.p255 != 0);
                            walk.is_none_or(|w| w.phys.flags & vi::walk::flags::ON_FLOOR != 0 && w.phys.flags & vi::walk::flags::LIQUID == 0)
                        });
                        let can = standing
                            && !cs.dead
                            && prop.is_none()
                            && !self.carried[slot]
                            && matches!(self.airs[slot], crate::jump::Air::Ground)
                            && !crate::seabody::swims(cs)
                            && crate::lod::within(&at, &eye, crate::feet::NEAR);
                        p.plant.plant(cs, &m, can, game_ms, &mut crate::feet::world_ground(&mut walker.scene));
                    }
                    crate::trails::process(&mut self.trails, &mut p.trail, cs, &p.weapons, &m, game_ms);
                    if pose {
                        cs.h.set_blend_matrices();
                    }
                    for (node, gpu) in &p.attached {
                        if let Some(n) = cs.h.nodes.get(*node as usize) {
                            g.renderer.set_instances(g.queue, gpu, &[Matrix44::mul(&n.world, &m).to_cols()]);
                        }
                    }
                    // a Wisp's wisp, posed by its own sprite (`wisp::Rig`) every
                    // frame, as its attachments are placed (its 10 nodes; it
                    // follows the body's helm, posed or not this frame)
                    if let Some(rig) = p.wisp_rig.as_mut()
                        && let Some((at, palette)) = rig.pose(cs, &m, game_ms)
                        && let Some(gpu) = wisp_model(&p.attached, cs)
                    {
                        g.renderer.set_instances(g.queue, gpu, &[at]);
                        g.renderer.set_palette(g.queue, gpu, &palette);
                    }
                    p.name_at = cs.h.nodes.get(cs.node_ids[3].max(0) as usize).filter(|_| cs.node_ids[3] >= 0).map(|n| {
                        let w = Matrix44::mul(&n.world, &m);
                        let a = w.mul_point(&Vect3::of(0.0, 0.6, 0.0));
                        a.to_array()
                    });
                    p.slot4_at = slot_point(cs, 4, &m);
                    (m.to_cols(), if pose { cs.h.blend.iter().map(|m| m.to_cols()).collect::<Vec<_>>() } else { Vec::new() })
                }
                None => {
                    // a prop's plate over its top (`petart`)
                    if prop.is_some() {
                        p.name_at = self.pet_tops.of(lib, e.drawn_model).map(|(_, top)| [e.actor_pos[0] + off[0], e.actor_pos[1] + top * scale + 0.6, e.actor_pos[2] + off[2]]);
                    }
                    // its wheels turned by how far it has rolled, its arm by
                    // its throw (`petart`)
                    let palette = match &p.prop {
                        Some(rig) => {
                            let fwd = actor.to_cols()[2];
                            let rolled = self.petart.roll(slot, e.actor_pos, [fwd[0], fwd[1], fwd[2]]) / scale.max(1e-3);
                            let arm = rig.arm.map_or(0.0, |a| self.petart.arm(slot, game_ms, a.release));
                            // where a throw would let its boulder go, in the world
                            let tip = rig.release_tip().map(|t| actor.mul_point(&Vect3::of(t[0], t[1], t[2])).to_array());
                            self.petart.set_tip(slot, tip);
                            rig.palette(rolled, arm)
                        }
                        None => Vec::new(),
                    };
                    (actor.to_cols(), palette)
                }
            };
            p.actor_m = actor;
            p.centre = glam_to_matrix(matrix);
            g.renderer.set_instances(g.queue, &p.gpu, &[matrix]);
            if !palette.is_empty() {
                g.renderer.set_palette(g.queue, &p.gpu, &palette);
            }
            crate::lod::place(&mut p.gpu, &p.centre, &eye);
            p.gpu.visible = shown && skins_shown(e.creature.as_ref());
            p.shown = shown;
            for (_, a) in &mut p.attached {
                a.visible = shown;
            }
            // the cape (`cape`): on the body's place and palette, drawn with it
            if let Some((_, Some(cg))) = p.cape.as_mut() {
                g.renderer.set_instances(g.queue, cg, &[matrix]);
                if !palette.is_empty() {
                    g.renderer.set_palette(g.queue, cg, &palette);
                }
                crate::lod::place(cg, &p.centre, &eye);
                cg.visible = cape_shown(p.wisp, shown, p.gpu.visible);
            }
        }
        let creatures = creatures_at.elapsed().as_secs_f64();
        self.far_last = far;
        // Extrapolate: each actor where the entity is drawn
        self.place_actors(walker, lib);
        self.spells_frame(walker, lib, game_ms, sound);
        self.fishing_frame(walker, lib, game_ms);
        self.draw_projectiles(walker, lib, &mut g);
        // the player's own swing, on its walker's pose
        let actor = walker.actor();
        if let (Some(p), Some(cs)) = (self.self_puppet.as_mut(), walker.sprite.as_mut()) {
            let centre = cs.h.calc_trans_about_center(&actor, &walker.anims);
            // its wisp, posed by its own sprite (`wisp::Rig`); drawn by `place_self`
            if let Some(rig) = p.wisp_rig.as_mut() {
                rig.pose(cs, &centre, game_ms);
            }
            crate::trails::process(&mut self.trails, &mut p.trail, cs, &p.weapons, &centre, game_ms);
            self.self_at = Some((walker.cam.walk.phys.smooth_location().to_array(), slot_point(cs, 4, &centre)));
            // its name node, as another's (Own Name Plate, `plates`)
            self.self_name_at = cs.h.nodes.get(cs.node_ids[3].max(0) as usize).filter(|_| cs.node_ids[3] >= 0).map(|n| Matrix44::mul(&n.world, &centre).mul_point(&Vect3::of(0.0, 0.6, 0.0)).to_array());
        } else {
            self.self_at = None;
            self.self_name_at = None;
        }
        self.trail_strips = crate::trails::render(&mut self.trails, game_ms);
        // The camera style: the first entry's ToggleCameraStyle; the start
        // menu's ApplyRaceCamera while it is up, ApplyDefaultCamera after
        let rc = self.race_camera();
        if !self.cam_entered && self.has_self() {
            self.cam_entered = true;
            self.cam_saved = crate::camstyle::toggle(&mut walker.cam, self.options.follow != 0, rc, &mut walker.scene);
        }
        // the options' Camera Distance as it moves: the follow orbit's ceiling
        if walker.cam.camera_mode == 3 {
            walker.cam.max_orbit_distance = F::new(crate::settings::camera_distance());
        }
        // and the Follow camera's (petition 2909: "allow camera distance to
        // work"), which the wheel zooms within (`mouse::zoom`): its game
        // distance (3.38) is within every ceiling, so unzoomed it is the
        // game's; a ceiling lowered under the distance brings it in
        if walker.cam.camera_mode == 2 {
            let ceiling = F::new(crate::settings::camera_distance());
            walker.cam.max_orbit_distance = ceiling;
            if ceiling < walker.cam.cur.dist {
                walker.cam.set_orbit_distance(ceiling);
            }
        }
        // and its Camera Turn Speed: the view's turn by the stick and the keys
        crate::camstyle::turn_speed(&mut walker.cam, crate::settings::camera_turn());
        // and its Screen Shake: off, the spell effects' shake ended before
        // the camera applies it
        crate::camstyle::screen_shake(&mut walker.cam, crate::settings::screen_shake());
        // what the start menu asked of the camera since the last frame
        self.start_menu_camera(&mut walker.cam, &mut walker.scene);
        // DeathCamera: the eye swung round the body, the fade at 4 s; a step
        // a frame of the game's (it rises and turns by a constant a frame),
        // the eye it left kept between them
        match self.death.as_mut() {
            Some(d) => {
                if game_frame {
                    let dt = ((game_ms - self.death_ms).clamp(0, 1000)) as f32 * 0.001;
                    let body = walker.cam.walk.phys.smooth_location().to_array();
                    let (eye, dir, fade) = d.step(body, dt);
                    self.death_eye = Some((eye, dir));
                    if fade {
                        self.fade.set(1.0, 4.0);
                    }
                    self.death_ms = game_ms;
                }
                if let Some((eye, dir)) = self.death_eye {
                    walker.eye.position = eye;
                    walker.eye.direction = dir;
                }
            }
            None => {
                self.death_ms = game_ms;
                self.death_eye = None;
            }
        }
        self.spell_gem_frame(self.session.now());
        self.manual_frame(walker, game_frame);
        // S2's pad read at the end of `VIClient::Process`: a frame counted
        if game_frame {
            self.presses.frame_end();
            // the auto slots and auto targeting (`autoplay`)
            self.auto_frame(walker);
        }
        // the GM's move (MoveToGrid) and DrawPosition's lines (`adminplay`)
        self.admin_frame(walker);
        self.frame_mercenary_portrait(lib, &mut g, game_ms, game_frame);
        (new_model, FrameTimings { packets, creatures })
    }

    /// The actors made in an earlier scene are nothing in this one (a world
    /// change, or F9's art, made the walker's world again): forgotten, to be
    /// made again in it.
    fn actors_scene(&mut self, walker: &Walker) {
        if walker.scene.serial != self.actors_in {
            self.actors_in = walker.scene.serial;
            self.actors.fill(None);
            self.self_actor = None;
        }
    }

    /// `UpdateGame`'s `self->SetPos`/`SetHpr`: the player's own actor (its
    /// model's sprite) at the walk's committed smooth location and heading,
    /// its copy dead with the player's sprite. Its walk and camera pass over
    /// it (`UpdateControls`: `m_walkCam.m_parm64`), as every other walk does
    /// over its own; the other players' walks stop at it.
    fn place_self_actor(&mut self, walker: &mut Walker, lib: &Library) {
        self.actors_scene(walker);
        let me = self.self_id32();
        // the body drawn at its entity's scale (`Changed`'s `SetActorScale`):
        // a gnome's 0.9 where the server sends it
        if let Some(e) = self.entities.slots.iter().flatten().find(|e| Some(e.id) == me) {
            walker.scale = actor_scale(e.scale);
        }
        let c = &walker.cam.walk.committed;
        let (at, hpr) = (c.smooth_location(), Vect3::new(c.angles.x, F::ZERO, F::ZERO));
        let dead = walker.sprite.as_ref().is_some_and(|cs| cs.dead);
        let want = self.entities.slots.iter().flatten().find(|e| Some(e.id) == me && e.drawn_model != 0).map(|e| ActorAt {
            id: e.id,
            model: e.drawn_model,
            era: lib.view_for(e.drawn_model as i32),
            at,
            hpr,
            scale: actor_scale(e.scale),
            dead,
        });
        self.self_actor = place_actor(&mut walker.scene, lib, self.self_actor, want).0;
        walker.cam.walk.parm64 = self.self_actor.map_or(-1, |a| a.actor as i32);
    }

    /// `VIClient::Extrapolate`'s `SetActorPos`/`SetActorHpr` (with
    /// `VIEntity::CreateActor`/`ReleaseActor`) for every entity but the
    /// player: each one has an actor of its model's sprite at its actor's
    /// place, turn (a creature with its own walk kept level) and scale, its
    /// copy dead with its sprite; a creature's is a capsule the player's walk
    /// stops at. `RefreshCollision`: a creature new, or every one after the
    /// ignore list changed, collideable unless the list names it. Pets Pass
    /// Through (ticket 1977, on by default): a pet's or a merc's capsule (a
    /// player's side's, the plate colour 3, or the player's own pet) as an
    /// ignored player's, solid to no one; set again whenever that changes.
    ///
    /// The sprite is the model's whether or not it draws anything:
    /// `VIClientPart06D00::LoadRes` puts on the actor whatever sprite the
    /// dictionary has (model 0 is the null sprite, which meets nothing). So
    /// an entity with no puppet, its model holding nothing to draw, still
    /// has its actor: the reference server's blockers are CHAR.ESF's 0x6F412342, a
    /// SimpleSprite with an empty prim buffer and a collision buffer, an
    /// invisible wall (F3 20261028-233048).
    fn place_actors(&mut self, walker: &mut Walker, lib: &Library) {
        self.actors_scene(walker);
        let me = self.self_id32();
        let refresh = std::mem::take(&mut self.refresh_collision);
        let pets_pass = crate::settings::client().pets_pass;
        for slot in 0..MAX_SLOTS {
            let e = self.entities.slots[slot].as_ref().filter(|e| Some(e.id) != me);
            let want = e.filter(|e| e.drawn_model != 0).map(|e| {
                let level = e.creature.as_ref().is_some_and(|c| c.p255 != 0);
                let hpr = if level { [e.actor_hpr[0], 0.0, 0.0] } else { e.actor_hpr };
                let (model, era, dead) = match self.puppets[slot].as_ref() {
                    Some(p) => (p.model, p.era, p.sprite.as_ref().is_some_and(|cs| cs.dead)),
                    None => (e.drawn_model, lib.view_for(e.drawn_model as i32), false),
                };
                // a pet in a zone's prop at the size it is drawn (`petart`)
                let scale = crate::decorlights::pet_art(model).map_or(e.scale, |art| pet_scale(&art, e));
                ActorAt { id: e.id, model, era, at: v3(e.actor_pos), hpr: v3(hpr), scale: actor_scale(scale), dead }
            });
            let (a, made) = place_actor(&mut walker.scene, lib, self.actors[slot], want);
            self.actors[slot] = a;
            let passes = pets_pass && e.is_some_and(|e| passes_as_pet(e, self.pet_id));
            // the server's walk-ons (`decorlights::walk_on`): a deck walked onto
            // (its sides passed, its top a floor), a team walked through
            let walk_on = e.and_then(|e| e.creature.as_ref()).and_then(|c| crate::decorlights::walk_on(&c.name));
            // and a pet in a zone's prop (`petart`): its mesh, not a capsule,
            // walked through always (it would hem its owner in)
            let passes = passes || walk_on == Some(net::decor::WALK_PASS) || e.is_some_and(|e| crate::decorlights::pet_art(e.drawn_model).is_some());
            if let Some(a) = a {
                let deck = walk_on == Some(net::decor::WALK_DECK);
                if (walker.scene.actors[a.actor].flags & vi::world::FLOOR_ONLY != 0) != deck {
                    walker.scene.set_actor_floor_only(a.actor, deck);
                }
            }
            if let (Some(a), Some(c)) = (a, e.and_then(|e| e.creature.as_ref()))
                && (made || refresh || self.actor_passes[slot] != passes)
            {
                let ignored = self.ignore.list.iter().any(|r| r.name == c.name);
                walker.scene.set_actor_collideable(a.actor, !ignored && !passes);
            }
            self.actor_passes[slot] = passes;
        }
    }

    /// `VIScene`'s spell effects, a frame: the creatures as their actors (the
    /// player as `SELF`), an entity gone told to them, this frame's casts
    /// played with their entities named as `CastingCombat` names them, then
    /// every playback run (`VISpellEffectSystem::Process`).
    fn spells_frame(&mut self, walker: &mut Walker, lib: &Library, game_ms: i64, sound: Option<&mut crate::sound::Sound>) {
        use crate::spells::{Body, SELF, Spells};
        let spells = self.spells.get_or_insert_with(|| Spells::load(lib, game_ms));
        // Spell Effects: the playbacks and particles at once, as the row says now
        spells.set_limit(crate::settings::spell_effects());
        let me = self.session.self_id.map(|s| s as u32);
        let mut bodies: Vec<Body> = Vec::new();
        // each creature's hands as its sprite holds them (`SetAttackAction`'s
        // types: an empty hand is 11, hand to hand, and so is every hand of a
        // sprite that holds no items)
        let hands = |e: &net::entity::Entity, p: &Option<Puppet>| {
            let holds = p.as_ref().and_then(|p| p.sprite.as_ref()).is_none_or(|cs| cs.holds_items);
            e.creature.as_ref().map_or([11, 11], |c| crate::spells::hand_attack_types(c, holds))
        };
        for (slot, (e, p)) in self.entities.slots.iter().zip(self.puppets.iter_mut()).enumerate() {
            let Some(e) = e.as_ref().filter(|e| Some(e.id) != me) else { continue };
            let attack = hands(e, p);
            match p {
                Some(p) => bodies.push(Body { actor: slot as i32, sprite: p.sprite.as_mut().map(|cs| (cs, &p.anims, &mut p.rand)), transform: p.actor_m, centre: p.centre, attack, projectile: p.projectile, wisp: p.wisp_rig.as_deref_mut() }),
                None => {
                    let m = Matrix44::transform(&v3(e.hpr), F::ONE, &v3(e.pos));
                    bodies.push(Body { actor: slot as i32, sprite: None, transform: m, centre: m, attack, projectile: [None; 2], wisp: None });
                }
            }
        }
        // the player: its walker's body, and the attack types of what its
        // hands hold. The game dresses its own sprite off its channel as any
        // creature's (`hands`); go-eqoa-server leaves the channel's types 0,
        // so they come from what the dump says is worn, put in the hands as
        // `ApplyItems` puts them (the first: the primary or two-handed
        // weapon; the second: the secondary or the ranged one), an empty
        // hand 11, and both 11 while its sprite holds no items (a form)
        let mut attack = [11, 11];
        for it in &self.dump.inventory.items {
            match it.equip_slot {
                14 | 16 => attack[0] = it.item.attack_type as i32,
                15 | 18 => attack[1] = it.item.attack_type as i32,
                _ => {}
            }
        }
        if walker.sprite.as_ref().is_some_and(|cs| !cs.holds_items) {
            attack = [11, 11];
        }
        let actor = walker.actor();
        let has_self = me.is_some_and(|me| self.entities.slots.iter().flatten().any(|e| e.id == me));
        if has_self {
            let anims = &walker.anims;
            let (sprite, centre) = match walker.sprite.as_mut() {
                Some(cs) => {
                    let c = cs.h.calc_trans_about_center(&actor, anims);
                    (Some((cs, anims, &mut self.spell_rand)), c)
                }
                None => (None, actor),
            };
            // its projectiles as its own channel's items were attached (the
            // projectile is the item's model or a fixed one, which the dump
            // does not carry)
            let projectile = self.self_puppet.as_ref().map_or([None; 2], |p| p.projectile);
            let wisp = self.self_puppet.as_mut().and_then(|p| p.wisp_rig.as_deref_mut());
            bodies.push(Body { actor: SELF, sprite, transform: actor, centre, attack, projectile, wisp });
        }
        // a death ends the spells its actor was casting
        for a in std::mem::take(&mut self.dead_casters) {
            spells.stop_caster(a, &mut bodies, game_ms);
        }
        // NotifyActorWasDestroyed: a slot's entity gone or replaced
        for slot in 0..MAX_SLOTS {
            let now = self.entities.slots[slot].as_ref().map(|e| e.id).filter(|&id| Some(id) != me);
            if self.spell_ids[slot].is_some() && self.spell_ids[slot] != now {
                spells.actor_gone(slot as i32, &mut bodies, game_ms);
                self.petart.forget(slot);
            }
            self.spell_ids[slot] = now;
        }
        let actor_of = |id: u32| -> i32 {
            if id == u32::MAX {
                -1
            } else if Some(id) == me {
                if has_self { SELF } else { -1 }
            } else {
                self.entities.slots.iter().position(|e| e.as_ref().is_some_and(|e| e.id == id)).map_or(-1, |s| s as i32)
            }
        };
        // `EQOA_RUMBLE_TEST`: a cast of the player's own, to test the motors
        if has_self && let Some(c) = me.and_then(crate::input::rumble_test) {
            self.casts.push(c);
        }
        let casts: Vec<_> = std::mem::take(&mut self.casts)
            .into_iter()
            .map(|c| {
                let (a, t) = (actor_of(c.caster), actor_of(c.target));
                let ts: Vec<i32> = c.targets.iter().map(|&id| actor_of(id)).filter(|&a| a != -1).take(8).collect();
                (c, a, t, ts)
            })
            .collect();
        // a pet in a zone's prop (`petart`): its swing a ram, its other casts
        // at another a shot from its arm
        let chest = |slots: &[Option<net::entity::Entity>], id: u32| {
            slots.iter().flatten().find(|e| e.id == id).map(|e| [e.actor_pos[0], e.actor_pos[1] + 1.2, e.actor_pos[2]])
        };
        for (c, a, _, _) in &casts {
            let Some(e) = usize::try_from(*a).ok().and_then(|a| self.entities.slots.get(a)).and_then(|e| e.as_ref()) else { continue };
            let Some(art) = crate::decorlights::pet_art(e.drawn_model) else { continue };
            if c.target == c.caster {
                continue;
            }
            let k = pet_scale(&art, e);
            let (length, top) = self.pet_tops.of(lib, e.drawn_model).unwrap_or((4.0, 2.0));
            let to = if Some(c.target) == me { self.self_at.map(|(p, _)| [p[0], p[1] + 1.2, p[2]]) } else { chest(&self.entities.slots, c.target) };
            // the boulder leaves the arm's tip at its release (`petart::rig`)
            let release = self.petart.tip(*a as usize).map(|t| (crate::petart::ARM_UP, t));
            self.petart.cast(*a as usize, &art, e.actor_pos, length * k, top * k, c.target, to, c.time, game_ms, release);
        }
        {
            let slots = &self.entities.slots;
            let me_at = self.self_at.map(|(p, _)| [p[0], p[1] + 1.2, p[2]]);
            self.petart.drawn = self.petart.flying(game_ms, |id| if Some(id) == me { me_at } else { chest(slots, id) });
        }
        spells.frame(&mut bodies, &casts, if has_self { SELF } else { -1 }, Some(&mut walker.cam.effect), game_ms, &walker.eye, lib, sound);
        self.rumbles.append(&mut spells.rumbles);
    }

    /// The projectiles in flight (`Spells::flying`), each drawn as
    /// `VIScene::RasterActor` draws an actor: within its sprite's off distance
    /// (a GroupSprite reads none: `VISprite`'s 500), at the actor's transform.
    /// One GPU model for each flying at once, kept for the next (as the
    /// boids', `fx.rs`); those not flying are not drawn.
    fn draw_projectiles(&mut self, walker: &Walker, lib: &Library, g: &mut Gpu) {
        let none: [(u32, Matrix44<Ee>, Vec<[[f32; 4]; 4]>); 0] = [];
        let flying = self.spells.as_ref().map_or(&[][..], |s| &s.flying[..]);
        // and the meshes the effects' animated sprites carry (`Spells::meshes`)
        let meshes = self.spells.as_ref().map_or(&none[..], |s| &s.meshes[..]);
        let eye = crate::lod::eye(&walker.cam, &walker.eye.position);
        let textures = render::library_textures(lib);
        let mut used: std::collections::BTreeMap<u32, usize> = Default::default();
        let pets = &self.petart.drawn;
        let all = flying.iter().map(|(id, m)| (id, m, &[][..])).chain(meshes.iter().map(|(id, m, p)| (id, m, &p[..]))).chain(pets.iter().map(|(id, m)| (id, m, &[][..])));
        for (id, m, palette) in all {
            if !crate::lod::within(&m.m[3].xyz(), &eye, crate::lod::OFF_DIST) {
                continue;
            }
            // (a pet's shot no zone of this world holds: off the assets, tried
            // again until they are read)
            if self.projectiles.get(id).is_some_and(|(m, _)| m.is_none()) && crate::decorlights::pet_art_shot(*id) {
                self.projectiles.remove(id);
            }
            let (model, pool) = self.projectiles.entry(*id).or_insert_with(|| (lib.lookup(*id as i32).and_then(|r| lib.build_model(r)).or_else(|| crate::decorlights::asset_built(*id)), Vec::new()));
            let Some(model) = model.as_ref() else { continue };
            let n = used.entry(*id).or_default();
            if *n == pool.len() {
                pool.push(g.renderer.upload(g.device, g.queue, model, &[m.to_cols()], &textures));
            }
            let gpu = &mut pool[*n];
            g.renderer.set_instances(g.queue, gpu, &[m.to_cols()]);
            if !palette.is_empty() {
                g.renderer.set_palette(g.queue, gpu, palette);
            }
            gpu.visible = true;
            *n += 1;
        }
        for (id, (_, pool)) in &mut self.projectiles {
            for gpu in pool.iter_mut().skip(used.get(id).copied().unwrap_or(0)) {
                gpu.visible = false;
            }
        }
    }

    /// `UpdateGame`'s `TrackTarget`: the selection rings round the target
    /// (`rings.rs`), drawn over the scene (`Renderer::set_overlay`). The
    /// target's actor is the player's own (its walker's position and slot 4)
    /// or the creature's in its slot, at slot 4 when its sprite is a
    /// character's; none (no target, or one with no actor) resets them, as
    /// the HUD turned off would (here it is always up). `step`: one of the
    /// game's frames, which the rings' clock and colour step on; between
    /// them the rings are placed again for the view as they are.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_rings(&mut self, r: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, walker: &Walker, view_proj: glam::Mat4, lib: &Library, step: bool) {
        // no scene under the loading screen
        if self.loading.up() {
            r.set_overlay(device, queue, view_proj, &[], &render::library_textures(lib));
            return;
        }
        let me = self.self_id32();
        let target = (self.target != u32::MAX).then_some(self.target);
        let aim = target.and_then(|id| {
            if Some(id) == me {
                return self.self_at.map(|(pos, slot4)| crate::rings::Aim { id, pos, slot4 });
            }
            let k = self.entities.slots.iter().position(|e| e.as_ref().is_some_and(|e| e.id == id))?;
            let e = self.entities.slots[k].as_ref().filter(|e| self.in_scene(e))?;
            let slot4 = self.slot4_of(k).or_else(|| self.blocker_ring_at(walker, k, e.actor_pos));
            Some(crate::rings::Aim { id, pos: e.actor_pos, slot4 })
        });
        // UpdateGame: the target info stops counting while the target's
        // +0x19 is 0
        let valid = self.target_info.is_some() && !self.entities.slots.iter().flatten().any(|e| Some(e.id) == target && e.p19 == 0);
        let tris = self.rings.frame(lib, walker, aim, me, valid, self.cam_inside, self.mode == 38, view_proj, step);
        // Hide UI (`hideui`): the rings go on easing, none drawn
        let tris = if crate::hideui::hidden() { Vec::new() } else { tris };
        r.set_overlay(device, queue, view_proj, &tris, &render::library_textures(lib));
    }

    /// A creature's name's colour: `NameColors[ApplyLook's pick]` (an NPC's
    /// 0, a player's or a pet's 1, one flagged for PvP 2), a merc's
    /// (`MERC_COLOR`) in 1's place where the server named it one.
    fn name_color(&self, c: &net::entity::Creature) -> [f32; 4] {
        let k = if c.p256 < 2 { 0 } else if c.p299 & 1 != 0 { 2 } else { 1 };
        if k == 1 && self.session.mercs.as_ref().is_some_and(|m| m.is(&c.name)) {
            return MERC_COLOR;
        }
        NAME_COLORS[k]
    }

    /// `SetName`'s plates for every creature drawn: its name, in
    /// `NameColors[ApplyLook's pick]`, at its name node.
    pub fn plates(&self) -> Vec<Plate> {
        let mut out = Vec::new();
        if self.loading.up() {
            return out;
        }
        for (slot, e) in self.entities.slots.iter().enumerate() {
            let (Some(e), Some(Some(p))) = (e, self.puppets.get(slot)) else { continue };
            let (Some(c), Some(at)) = (&e.creature, p.name_at) else { continue };
            // a character not drawn (past its distance, `VIScene::
            // RasterActor`) rasters no name either
            if c.name.is_empty() || !p.shown {
                continue;
            }
            // Mercenary Names (Name Plates): a merc's, hidden on Hide All, or
            // on Hide Others when not the player's own (`merc_name_hidden`)
            if self.merc_name_hidden(c) {
                continue;
            }
            // a quest mark over it from a server that sends them, while
            // Extended's Quest Markers is on (`net::headmarks`)
            let mark = crate::settings::head_marks().then(|| self.session.head_mark(e.id)).flatten();
            // the player's effects on it, from a server that sends them,
            // while Extended's Debuff Icons says Name Plate (petitions 2997,
            // 3020; Target Window's go in the target box, `target_effects`)
            let debuffs = if crate::settings::debuff_icons() == crate::settings::DebuffIcons::Plate { self.session.npc_debuffs_left(e.id, self.session.now()) } else { Vec::new() };
            out.push(Plate { at, color: self.name_color(c), name: self.plate_name(c), tag: self.merc_tag(c), mark, debuffs });
        }
        // Own Name Plate (Heirloom petition 3081): the player's own, drawn as
        // the others' are, while its body is drawn (not from inside it, a
        // first person camera's); the game draws none
        if let Some(p) = self.own_plate() {
            out.push(p);
        }
        out
    }

    /// The player's own plate while Own Name Plate is on and its body drawn
    /// (`self_shown`): its name in its name's colour at its name node.
    fn own_plate(&self) -> Option<Plate> {
        if !crate::settings::own_plate() || !self.self_shown || self.fp_body_eye.is_some() {
            return None;
        }
        let at = self.self_name_at?;
        let me = self.self_id32()?;
        let c = self.entities.slots.iter().flatten().find(|e| e.id == me)?.creature.as_ref()?;
        (!c.name.is_empty()).then(|| Plate { at, color: self.name_color(c), name: self.plate_name(c), tag: None, mark: None, debuffs: Vec::new() })
    }

    /// A creature's name as its plate and its details box show it: a
    /// player's with its surname after it (go-eqoa-server's `/surname`, Live
    /// petition 5648: `OP_SURNAMES`, by its name without the tags before it),
    /// and a merc's with its own (`/merc surname`, Heirloom petition 3430: a
    /// merc's name is the world's, so the same list names it); anyone else's
    /// as it is.
    fn plate_name(&self, c: &net::entity::Creature) -> String {
        let merc = c.p256 == 3 && self.session.mercs.as_ref().is_some_and(|m| m.is(&c.name));
        if (c.p256 == 2 || merc)
            && let Some(s) = self.session.surname(crate::chat::plain_name(&c.name))
        {
            return format!("{} {s}", c.name);
        }
        c.name.clone()
    }

    /// Debuff Icons (petition 2997) for this frame's kept plates (`debuff_marks`),
    /// under the HUD (as the damage numbers: after `hud` made or kept its
    /// quads). Nothing before the HUD's layer is here.
    pub fn draw_debuffs(&self, ui: &mut render::ui::Ui, marks: &[DebuffMark], size: (u32, u32)) {
        if marks.is_empty() {
            return;
        }
        let Some((_, assets, _)) = self.hud.as_ref() else { return };
        let quads = debuff_quads(ui, assets, marks, size, crate::settings::buff_timers());
        ui.quads.splice(0..0, quads);
    }

    /// Mode 33 (R2 held): the chat box has the keys (`VIWndChat::OnKeyDown`
    /// and `OnKeyUp`), and what it passes up goes to `VIWndGame`: R2 let go
    /// ends the scroll, L3 toggles autorun (33 is a chat mode), and the
    /// attack and the target's details are let go as in play.
    fn chat_scroll_key(&mut self, key: i32, down: bool) {
        // L2 with R2 held (the keyboard's Z with C): the buff window takes the
        // d-pad, or lets it go (`buffwnd`); while it has it, the d-pad is its
        if down && key == 141 && self.toggle_buff_focus() {
            return;
        }
        if self.buff_key(key, down) {
            return;
        }
        // R2 Channel Switch (Extended > UI > Chat, off by default; the server
        // owner, 2026-11-18): left and right step the chat channel, and do
        // nothing else, unless a loot roll's or a ready check's strip is up
        // (right still gives it the d-pad)
        if crate::settings::r2_channels() && matches!(key, 136 | 137 | 17 | 18) && !self.rolls_focused() && !self.rolls_up() {
            if down {
                self.chat_channel_step(if matches!(key, 136 | 17) { -1 } else { 1 });
            }
            return;
        }
        // the walk through the item links (`itemlink`), unless a loot roll's
        // strips have the d-pad
        if down && !self.rolls_focused() && self.link_key(key) {
            return;
        }
        // a loot roll's strips up: right gives them the d-pad (`raidplay`)
        if self.roll_key(key, down) {
            return;
        }
        let took = self.wnd_chat.as_mut().is_some_and(|c| {
            let pane = c.history_mut();
            if down { pane.key_down(key) } else { pane.key_up(key) }
        });
        if took {
            return;
        }
        if down {
            if key == 146 {
                self.toggle_autorun();
            }
            return;
        }
        match key {
            // R2, or the keyboard's C (`OnKeyUp` 67, 99, 143)
            143 | 67 | 99 => {
                if let Some(c) = self.wnd_chat.as_mut() {
                    c.end_history();
                }
                self.roll_let_go();
                self.mode = 0;
            }
            134 => self.attack_release(),
            133 => self.info_let_go(),
            _ => {}
        }
    }

    /// `CycleTarget(group)`, the PS2's (the Controller interface's). Not
    /// `group` (R1, Tab): the next creature in view, by `CompareY` over the
    /// game's score (mostly how far off the screen's centre line, plus
    /// distance; a corpse 2 further), from the camera at `eye` looking along
    /// `dir`, the group, the pet, the player and a familiar (`is_familiar`:
    /// Healbot) left out. `group` (L1): the player, the group's other
    /// members, the pet (but a familiar), in turn. Changing between the two
    /// starts each from its first; then 0x0010 with the token and the choice.
    ///
    /// How far off the centre line a creature is (its x after the divide)
    /// is measured through `game`, the game's own camera (`m_viewProj`: 55
    /// degrees and 10/7 across a 4:3 picture, `walker.game_view(4/3)`), as
    /// `TargetCentre` measures; what is in view (`m_frustum.Cull`) is the
    /// view as drawn, `view_proj` (a wider window's sides, a narrower one's
    /// top and bottom: a creature the player sees can be cycled to). A wider
    /// window draws a creature's x at 4/3 over its aspect of the game's
    /// (Hor+, `walker::projection_to`), so measured as drawn the side's
    /// penalty, x squared, was 0.53 of the console's at 1707x932 and a
    /// creature off to the side came before one ahead (F3 20261026-154639);
    /// a narrower one draws it at the game's (Vert+).
    pub fn cycle_target(&mut self, group: bool, eye: glam::Vec3, dir: glam::Vec3, game: glam::Mat4, view_proj: glam::Mat4) {
        self.cycle_target_with(group, CycleFrom::Camera { eye, dir }, game, view_proj);
    }

    /// The PC interface's Tab and R1 (PR #23): ahead of the character along
    /// the camera's centre ray, so the camera's zoom does not change the
    /// pick. Measured from the drawn character, not the camera: a creature
    /// between the camera and the character, or behind the character, is
    /// passed over; off the centre line counts its height too (x and y
    /// squared). L1 is `cycle_target`'s.
    pub fn cycle_target_from_character(&mut self, group: bool, body: &WalkPhysics<Ee>, game: glam::Mat4, view_proj: glam::Mat4) {
        self.cycle_target_with(group, CycleFrom::Character(body), game, view_proj);
    }

    fn cycle_target_with(&mut self, group: bool, from: CycleFrom, game: glam::Mat4, view_proj: glam::Mat4) {
        let me = self.self_id32();
        let mut members: Vec<u32> = self.group.members[..self.group.count()].iter().map(|m| m.id).collect();
        // a raid group's others the client can see (the Raid List). With
        // Mercs in Raid List Off (the default) the other groups' mercs are
        // left out of L1's cycle, as they are out of the list (a raid
        // player's ticket, 2026-12-08: "after everyone I have to cycle
        // through all the mercs too"). A merc of the player's own group (its
        // roster's, or the raid's under the player's group number) stays,
        // and Tab still passes every raid member by, mercs too.
        let show_mercs = crate::settings::raid_mercs();
        let my_group = self.group.raid.iter().find(|m| Some(m.id) == me).map(|m| m.group).filter(|&g| g != 0);
        let mut hidden_mercs: Vec<u32> = Vec::new();
        for m in &self.group.raid {
            if !members.contains(&m.id) && self.entities.slots.iter().flatten().any(|e| e.id == m.id) {
                members.push(m.id);
                if m.merc && !show_mercs && Some(m.group) != my_group {
                    hidden_mercs.push(m.id);
                }
            }
        }
        let mut cand: Vec<(f32, u32)> = Vec::new();
        if group {
            cand.extend(me.map(|id| (0.0, id)));
            cand.extend(members.iter().filter(|&&id| Some(id) != me && !hidden_mercs.contains(&id)).map(|&id| (0.0, id)));
            // the pet, but a familiar (`is_familiar`: a wizard's Familiar)
            let familiar = self.entities.slots.iter().flatten().find(|e| e.id == self.pet_id).and_then(|e| e.creature.as_ref()).is_some_and(is_familiar);
            if self.pet_id != u32::MAX && !familiar {
                cand.push((0.0, self.pet_id));
            }
        }
        for e in &self.entities.slots {
            let Some(e) = e else { continue };
            if group || !self.in_scene(e) || Some(e.id) == me || members.contains(&e.id) || e.id == self.pet_id {
                continue;
            }
            let mut dead = false;
            if let Some(c) = &e.creature {
                // a pet (of a player's side) is passed over, but the duel's
                // (the live client's `IsDueling`)
                if c.p256 == 3 && !self.is_dueling(e.id) {
                    continue;
                }
                // a familiar (Healbot) is never cycled to (`is_familiar`)
                if is_familiar(c) {
                    continue;
                }
                dead = c.state == 14;
            }
            let pos = glam::Vec3::from(e.actor_pos);
            let body = match from {
                CycleFrom::Character(body) => body,
                CycleFrom::Camera { eye, dir } => {
                    // the PS2's `CycleTarget` (viclient.cpp), from the camera
                    let d2 = (pos - eye).length_squared();
                    let mut near = false;
                    if d2 < 15.0 {
                        let a = glam::Vec3::new(pos.x - eye.x, 0.0, pos.z - eye.z).normalize_or_zero();
                        let b = glam::Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero();
                        near = a.dot(b) > 0.65;
                    }
                    let h = view_proj * pos.extend(1.0);
                    let inside = h.w > 0.0 && (h.x / h.w).abs() <= 1.0 && (h.y / h.w).abs() <= 1.0 && h.z / h.w >= 0.0 && h.z / h.w <= 1.0;
                    if !near && !inside {
                        continue;
                    }
                    if e.p18 & 1 == 0 || d2 >= CYCLE_REACH2 {
                        continue;
                    }
                    // the game's camera's x; read only past 5 away and not near,
                    // which is in view, in front of both (their w is the depth)
                    let g = game * pos.extend(1.0);
                    let x = g.x / g.w;
                    let score = if near {
                        0.0
                    } else if d2 < 25.0 {
                        d2.sqrt() / 50.0 * 0.35
                    } else {
                        d2.sqrt() / 50.0 * 0.35 + x * x
                    };
                    cand.push((score + if dead { 2.0 } else { 0.0 }, e.id));
                    continue;
                }
            };
            let origin = glam::Vec3::from(body.smooth_location().to_array());
            let offset = pos - origin;
            let d2 = offset.length_squared();
            // w = 0 removes the camera translation. After projection, aim.w
            // is signed depth along the camera's forward axis from the player.
            let aim = game * offset.extend(0.0);
            // A height difference on a slope can put a creature in front of
            // the pitched view plane even when it is behind the model.
            let ground_depth = game.x_axis.w * offset.x + game.z_axis.w * offset.z;
            if e.p18 & 1 == 0 || !(ground_depth >= 0.0 && aim.w > 0.0 && d2 < CYCLE_REACH2) {
                continue;
            }
            let distance = d2.sqrt();
            let near = d2 < 15.0 && aim.w > 0.65 * distance;
            let h = view_proj * pos.extend(1.0);
            let inside = h.w > 0.0 && (h.x / h.w).abs() <= 1.0 && (h.y / h.w).abs() <= 1.0 && h.z / h.w >= 0.0 && h.z / h.w <= 1.0;
            if !near && !inside {
                continue;
            }
            let score = if near {
                0.0
            } else if d2 < 25.0 {
                distance / 50.0 * 0.35
            } else {
                let x = aim.x / aim.w;
                let y = aim.y / aim.w;
                distance / 50.0 * 0.35 + x * x + y * y
            };
            cand.push((score + if dead { 2.0 } else { 0.0 }, e.id));
        }
        if !group {
            cand.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        }
        let n = cand.len();
        // the one after k; k None is "not found": the first. Into the group's
        // cycle from the other, the one after the last (the player); out of
        // it, the first.
        let k = if self.last_group != group {
            if group { n.checked_sub(1) } else { None }
        } else {
            cand.iter().position(|c| c.1 == self.target)
        };
        self.auto_attack = false;
        self.target = match (n, k) {
            (0, _) => u32::MAX,
            (_, None) => cand[0].1,
            (_, Some(k)) => cand[(k + 1) % n].1,
        };
        self.target_info = None;
        let mut w = net::stream::Writer::op(0x0010);
        w.u32(0).u32(self.target);
        self.session.send(&w.data);
        self.last_group = group;
    }

    /// `cycle_target` from `walker`'s camera in a window `aspect` wide:
    /// measured through the game's camera (`walker.game_view(4/3)`), in view as
    /// drawn (`walker.view(aspect)`). The PC interface measures from the
    /// character instead (`cycle_target_from_character`); the Controller
    /// interface keeps the PS2's camera.
    pub fn cycle_target_from(&mut self, group: bool, walker: &Walker, aspect: f32) {
        let (drawn, view) = walker.view(aspect);
        let (game, _) = walker.game_view(4.0 / 3.0);
        if crate::settings::pc_mode() {
            self.cycle_target_from_character(group, &walker.cam.walk.phys, game * view, drawn * view);
        } else {
            let dir = glam::Vec3::from(walker.eye.direction.to_array());
            self.cycle_target(group, walker.eye_position(), dir, game * view, drawn * view);
        }
    }

    /// `VIWndGame::OnKeyDown`'s L1 and R1 in play (` and Tab on the
    /// keyboard): the cycle and the hold begun (`m_p03C`, `m_p040`): still
    /// held 300 ms on, the manual camera (`manual_frame`).
    pub fn target_key(&mut self, group: bool, walker: &Walker, aspect: f32) {
        self.cycle_target_from(group, walker, aspect);
        self.aim_hold = true;
        self.aim_at = self.session.now();
    }

    /// `VIWndGame::OnKeyUp`'s L1 and R1: the manual camera ended
    /// (`ResetView`), or in play the hold given up.
    pub fn target_key_up(&mut self, walker: &mut Walker) {
        self.target_key_up_on(&mut walker.cam, &mut walker.scene);
    }

    fn target_key_up_on<S: vi::scene::Scene<Ee>>(&mut self, cam: &mut WalkCamera<Ee>, scene: &mut S) {
        if self.mode == 38 {
            self.reset_view_on(cam, scene);
        } else if self.mode == 0 {
            self.aim_hold = false;
        }
    }

    /// The manual camera is up (mode 38, `IsModal`).
    pub fn aiming(&self) -> bool {
        self.mode == 38
    }

    /// A window is up: neither play nor the manual camera, which keeps play's
    /// HUD (and the touch screen's pad as play has it: drawn at its
    /// brightest, a stick taking a finger anywhere in its zone).
    pub fn window_up(&self) -> bool {
        self.mode != 0 && self.mode != 38
    }

    /// What brings back what Hide UI hid (`hideui::frame`): a window up, the
    /// map, a server's player search, the target's details (Q held), a line
    /// being typed, or the player dead.
    pub fn wants_ui(&mut self) -> bool {
        self.window_up() || self.map.open || self.search.open || self.info_wanted() || self.info_window.open > 0.0 || self.keyboard_typing() || self.is_dead()
    }

    /// The loading screen is up (drawn on the 2D layer, never hidden).
    pub fn loading_up(&self) -> bool {
        self.loading.up()
    }

    /// The Controls page's Assist Target (F, the client's own key): the
    /// game's Assist Target (`DoAction(0x0B0E0006)`, 0x00CB), the server
    /// answering whom to target (`Msg007B`). The server's answer, not the
    /// target's channel: an object id there is the target's own session's on
    /// a server that counts them per session (go-eqoa-server), and the server
    /// knows a creature's enemy, which the channel does not carry.
    pub fn assist_target(&mut self) {
        self.do_action(0x0B0E_0006, 0);
    }

    /// `FindEntity(m_selfId)`: the player's own entity is in.
    fn self_entity(&self) -> bool {
        let me = self.self_id32();
        me.is_some() && self.entities.slots.iter().flatten().any(|e| Some(e.id) == me)
    }

    /// The player's eye as the manual camera holds it: the actor's place
    /// (`GetActorPos`: where the walker drew it), the race camera's `m_p34`
    /// above it.
    fn manual_eye(&self) -> Option<Vect3<Ee>> {
        let (at, _) = self.self_at.filter(|_| self.self_entity())?;
        let mut pos = v3(at);
        pos.y += F::new(self.race_camera().map_or(1.68, |r| r.p34));
        Some(pos)
    }

    /// `VIClient::BeginManualCamera` (L1 or R1 held): the eye held at the
    /// player's own (`manual_eye`), looking the walk's way in first person
    /// and the fixed follow, the view's (`dir`, the camera's) in the orbit
    /// camera, read back as euler angles off its basis under world up; the
    /// pitch short of straight up or down; blended in over 0.2 s, at once
    /// from first person; nothing in the free orbit (mode 1). Then
    /// `ManualCameraBegun`: mode 38, and `UpdateMode` (the attack as the Auto
    /// Attack option keeps it, movement and the camera locked).
    fn begin_manual_camera(&mut self, cam: &mut WalkCamera<Ee>, dir: Vect3<Ee>) {
        let Some(pos) = self.manual_eye() else { return };
        let mut hpr = match cam.camera_mode {
            0 | 2 => cam.walk.committed.angles,
            3 => {
                // `m_camera.m_dir`: unit, as VICamera::CalcAxes keeps it
                let mut dir = dir;
                dir.normalize();
                let mut up = Vect3::of(0.0, 1.0, 0.0);
                let mut right = Vect3::cross(&up, &dir);
                up = Vect3::cross(&dir, &right);
                right.normalize();
                up.normalize();
                let mut m = Matrix44::<Ee>::identity();
                (m.m[0].x, m.m[0].y, m.m[0].z) = (right.x, right.y, right.z);
                (m.m[1].x, m.m[1].y, m.m[1].z) = (up.x, up.y, up.z);
                (m.m[2].x, m.m[2].y, m.m[2].z) = (dir.x, dir.y, dir.z);
                m.euler_zxy()
            }
            _ => return,
        };
        hpr.y = vi::fpu::clamp(hpr.y, F::new(-1.5607964), F::new(1.5607964));
        let time = if cam.camera_mode != 0 { F::new(0.2) } else { F::ZERO };
        cam.effect.begin_manual(pos, hpr, time);
        eprintln!("play: the manual camera (L1 or R1 held)");
        self.manual_on = true;
        self.mode = 38;
        self.attack_release();
        self.locks = (false, false);
    }

    /// `VIClient::ResetView` (L1 or R1 let go; the chat line opened over the
    /// manual camera; a quest stage's dialog): out of the manual camera. Out
    /// of the orbit camera the walk is set where it stands facing the look's
    /// heading (the player turned to where it looked), and the follow
    /// camera put behind it; the orbit camera is put behind the look. Blended
    /// back out over 0.2 s, at once in first person; then `VIWndGame::Refresh`:
    /// play again (`UpdateMode` 0: movement and the camera free).
    pub fn reset_view(&mut self, walker: &mut Walker) {
        self.reset_view_on(&mut walker.cam, &mut walker.scene);
    }

    fn reset_view_on<S: vi::scene::Scene<Ee>>(&mut self, cam: &mut WalkCamera<Ee>, scene: &mut S) {
        if !self.self_entity() {
            return;
        }
        eprintln!("play: the manual camera ended");
        self.manual_on = false;
        let pi = F::<Ee>::new(std::f32::consts::PI);
        if cam.camera_mode != 3 {
            let mut p = cam.walk.committed;
            p.angles.x = cam.effect.manual_hpr.x;
            // (and the entity's SetHpr: the walker is the player's entity)
            cam.walk.set_location(p.position, p.angles, scene);
            if cam.camera_mode != 0 {
                let a = cam.walk.committed.angles.x + pi;
                cam.choose_orbit_angle(a, scene);
                cam.effect.end_manual(F::new(0.2));
            } else {
                cam.effect.end_manual(F::ZERO);
            }
        } else {
            let a = cam.effect.manual_hpr.x + pi;
            cam.choose_orbit_angle(a, scene);
            cam.effect.end_manual(F::new(0.2));
        }
        self.mode = 0;
        self.attack_release();
        self.locks = (true, true);
    }

    /// `UpdateGame`'s manual camera, a frame drawn: the eye kept at the
    /// player's own as the body moves (`SetManualXyz`); and a frame of the
    /// game's, `VIWndGame::OnDrawSelf`'s hold: L1 or R1 held 300 ms on in play
    /// begins it, and any window up (the search too) gives the hold up. The
    /// client's own: a manual camera that a window's `SetMode` took mode 38
    /// from (a teleport, a respawn) ends at once, where the PS2 holds the eye
    /// where it was until the next look; and one whose walker was built again
    /// under it (a world change) leaves mode 38.
    fn manual_frame(&mut self, walker: &mut Walker, game_frame: bool) {
        let dir = walker.eye.direction;
        self.manual_frame_on(&mut walker.cam, dir, game_frame);
    }

    fn manual_frame_on(&mut self, cam: &mut WalkCamera<Ee>, dir: Vect3<Ee>, game_frame: bool) {
        if self.mode == 38 {
            if let Some(pos) = self.manual_eye() {
                cam.effect.manual_xyz = pos;
            }
            if cam.effect.manual_terp == F::ZERO && cam.effect.manual_terp_rate == F::ZERO {
                self.manual_on = false;
                self.mode = 0;
                self.locks = (true, true);
            }
        } else if self.manual_on {
            cam.effect.end_manual(F::ZERO);
            self.manual_on = false;
        }
        if game_frame {
            let now = self.session.now();
            let busy = self.mode != 0 || self.map.open || self.search.open || self.typing.is_some();
            if self.aim_hold && now.wrapping_sub(self.aim_at) as i32 > 300 && !busy {
                self.begin_manual_camera(cam, dir);
                self.aim_hold = false;
            }
            if self.mode != 0 || busy {
                self.aim_at = now;
                self.aim_hold = false;
            }
        }
    }

    /// `VIClient::TargetCentre` (the manual camera all the way in, a frame of
    /// the game's), measured through the game's camera (`walker.game_view(4/3)`:
    /// the frame's 10/7 across a 4:3 picture, as the console measures) and in
    /// view as drawn (`view_proj`: a wider window's sides count). True when
    /// the target changed (`DrawReticle(1)`).
    fn target_centre(&mut self, walker: &Walker, view_proj: glam::Mat4) -> bool {
        let (proj, view) = walker.game_view(4.0 / 3.0);
        let eye = walker.eye_position();
        let seen: Vec<Seen> = self
            .entities
            .slots
            .iter()
            .enumerate()
            .filter_map(|(k, e)| {
                let e = e.as_ref().filter(|e| self.in_scene(e))?;
                let at = self.slot4_of(k).unwrap_or(e.actor_pos);
                let d2 = (glam::Vec3::from(e.actor_pos) - eye).length_squared();
                let side = e.creature.as_ref().is_some_and(|c| self.centre_skips_side(c)) && !self.is_dueling(e.id);
                Some(Seen { id: e.id, at, selectable: e.p18 & 1 != 0, side, d2 })
            })
            .collect();
        let choice = centre_choice(&seen, self.self_id32(), self.pet_id, proj * view, view_proj);
        self.centre_target(choice)
    }

    /// `TargetCentre`'s choice made the target: a change stops the attack,
    /// drops the target's info and asks the server (0x0010, the token 0),
    /// even for none. True when it changed.
    fn centre_target(&mut self, choice: Option<u32>) -> bool {
        let old = self.target;
        self.target = choice.unwrap_or(u32::MAX);
        if old == self.target {
            return false;
        }
        self.auto_attack = false;
        self.target_info = None;
        let mut w = net::stream::Writer::op(0x0010);
        w.u32(0).u32(self.target);
        self.session.send(&w.data);
        true
    }

    /// A world change for the viewer to carry out (`EnterWorld` -> `LoadWorld`).
    pub fn take_world_change(&mut self) -> Option<(String, Spawn)> {
        self.world_change.take()
    }

    /// The viewer has carried the world change out (or given it up): the
    /// screen black since the teleport shows again.
    /// The new world is in, its walker built again: the screen back, the
    /// walker dressed again on the next frame (the server's model on a new
    /// walker) and its camera as the change left it (`cam_carry`), behind
    /// the player.
    pub fn world_entered(&mut self, walker: &mut Walker) {
        // a new world ends Freecam (`freecam`), the camera back on
        // the body; said at the next frame (`freecam_said`)
        walker.end_freecam();
        self.fade.set(0.0, 0.0);
        self.loading.entered();
        self.self_model = None;
        if let Some((mode, preset)) = self.cam_carry.take() {
            let rc = self.race_camera();
            crate::camstyle::set_style(&mut walker.cam, mode, rc, &mut walker.scene);
            if let Some(p) = preset {
                crate::camstyle::apply(&mut walker.cam, &p);
            }
            walker.cam.set_orbit_angle_behind();
            walker.eye = walker.cam.process(&mut walker.scene);
        }
    }

    /// `Msg00B2`: a move of the server's (a port, a coach, Return Home):
    /// `Respawn` there, then `SendOpSigned(73, token)`. The PS2 does both in
    /// one go, its frame stopped in `Respawn`'s `EnterWorld` until the world
    /// and the zones round the arrival are in, so the answer and its first
    /// 0x40 from the arrival leave together (the reference server's captures,
    /// the maintainer's notes); here the move is done
    /// when the loading screen comes down (`loading_step`), and the token
    /// waits for it (`arrival`). With no self (`m_selfId` -1) nothing
    /// moves, and a move into a world the table lacks cannot be made: both
    /// are answered at once, as the PS2 answers whatever happens. First, as
    /// `Msg00B2` begins, the camera's shake and its manual camera end at
    /// once; then, before `Respawn`, `SetMode(0)` over whatever window is up
    /// (`set_mode_0`): the start menu closed and the play camera put back,
    /// so that `Respawn` sets the follow orbit down behind the player at the
    /// arrival, not the start menu's framing of the character.
    fn msg_00b2(&mut self, walker: &mut Walker, world: u8, pos: [f32; 3], hpr: [f32; 3], token: u32, now: i64) {
        // a move of the server's puts the player where it says: off any ride
        self.ride = None;
        self.arm_coach_talk(now);
        walker.cam.effect.reset();
        walker.cam.effect.end_manual(F::ZERO);
        if self.session.self_id.is_some() {
            self.set_mode_0(walker);
            if self.teleport(walker, world, pos, hpr, now) {
                self.arrival.push(token);
                return;
            }
        }
        self.session.answer_teleport(token);
    }

    /// [`crate::ride::OP_RIDE`]: on, the walker kept on the vehicle's deck from
    /// the next frame (`ride_frame`), the camera's manual look ended; off, the
    /// walker set down where the server put the player.
    fn ride_said(&mut self, walker: &mut Walker, data: &[u8]) {
        match crate::ride::read(data) {
            Some(crate::ride::Said::On(r)) => {
                eprintln!("play: riding {} at {:?}", r.vehicle, r.at);
                self.autorun = false;
                self.following = false;
                self.ride = Some(r);
            }
            Some(crate::ride::Said::Off([x, y, z, h])) => {
                eprintln!("play: off the ride at ({x:.1}, {y:.1}, {z:.1})");
                self.ride = None;
                walker.place([x, y, z], h);
            }
            None => eprintln!("play: a ride message of {} bytes not read", data.len()),
        }
    }

    /// A rider kept on its vehicle's deck: the vehicle as it is drawn this
    /// frame (its actor's place and heading), the rider's place on it, the
    /// walker set there with nothing of its own (no velocity, no fall); its
    /// heading its own. A vehicle out of view leaves it where it is.
    fn ride_frame(&mut self, walker: &mut Walker) {
        let Some(r) = &self.ride else { return };
        let me = self.self_id32();
        let Some(v) = self.entities.slots.iter().flatten().find(|e| Some(e.id) != me && e.creature.as_ref().is_some_and(|c| net::npctint::key(&c.name) == r.vehicle)) else { return };
        let at = crate::ride::place(v.actor_pos, v.actor_hpr[0], r.at);
        walker.ride_at(at);
    }

    /// The carried creatures drawn `CARRY_DELAY` behind their newest update,
    /// on the curve through their updates (`carry_at`).
    fn draw_carried(&mut self, game_ms: i64) {
        for (slot, e) in self.entities.slots.iter_mut().enumerate() {
            let Some(e) = e else { continue };
            if !self.carried[slot] {
                continue;
            }
            if let Some((pos, heading)) = carry_at(&self.carry_buf[slot], game_ms - CARRY_DELAY) {
                e.actor_pos = pos;
                e.actor_hpr[0] = heading;
            }
        }
    }

    /// `Respawn` done (the loading screen down): each move's token answered,
    /// oldest first, then the 0x40 from where the player now stands, in the
    /// same packet as on a PS2.
    fn arrived(&mut self, walker: &Walker) {
        if self.arrival.is_empty() {
            return;
        }
        for token in std::mem::take(&mut self.arrival) {
            self.session.answer_teleport(token);
        }
        let clock = self.session.timer();
        self.send_position(&walker.cam.walk.committed, clock);
    }

    /// `SendPosition`, every `m_p07578` ticks of the game's clock (100, or
    /// 0x07B2's: `send_interval`), the first at once, and none
    /// while a move of the server's is not done (`arrival`): the PS2's
    /// frame stops in `Respawn` until it stands at the arrival, where this
    /// client went on walking the world it was leaving, and sent the new
    /// world's number with the old world's place (the reference server answered that
    /// with 0x07D2, "This character has been modified by a customer service
    /// representative").
    ///
    /// None either while another world is still to be entered
    /// (`world_pending`), whatever moved the player there: a respawn's dump
    /// into another world has no token to wait on, and its 0x40s went out
    /// with the new world's number at the old world's place for as long as a
    /// page read the world (petition 5512: the server took the place, moved
    /// the player back to it with an 0x00B2 once the world was in, and that
    /// place, off the new world's ground, fell for five minutes). The PS2's
    /// frame stops in `EnterWorld`, which sends nothing.
    fn position_due(&mut self, walk: &vi::walk::WalkPhysics<Ee>, clock: i64) {
        if self.session.self_id.is_some() && self.arrival.is_empty() && !self.world_pending() && (self.last_send == -1 || clock - self.last_send >= i64::from(self.send_interval)) {
            self.send_position(walk, clock);
        }
    }

    /// The frame's end: what it sent leaves now, as `VIClient::Process` ends
    /// its frame with `drdp_flush` after `SendPosition` and the windows.
    /// The session's own flush comes after what has arrived (`pump`), so a
    /// 0x40 queued after it waited for the next frame's arrivals and left
    /// with them: one made before a port rode in the datagram that
    /// acknowledged the port, the old place given as the move's answer.
    pub fn flush(&mut self) {
        self.session.flush();
    }

    /// 0x07B2: the 0x40's interval (`m_p07578`), a raw u32.
    fn msg_07b2(&mut self, data: &[u8]) {
        if let Some(b) = data.get(..4) {
            self.send_interval = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        }
    }

    /// `SendPosition`'s 0x40: the committed walk state, the attack held and
    /// the target.
    fn send_position(&mut self, walk: &vi::walk::WalkPhysics<Ee>, now: i64) {
        self.last_send = now;
        self.last_pos = walk.position.to_array();
        self.stood_sent = walk.flags & vi::walk::flags::ON_FLOOR != 0 && walk.flags & vi::walk::flags::LIQUID == 0;
        if watching(&self.player.name) {
            eprintln!("[sent] {now} pos {:.2?} vel {:.2?} heading {:.3} loco {} flags {:#x} mode {}", walk.position.to_array(), walk.velocity.to_array(), walk.angles.x.0, walk.loco_state, walk.flags, self.mode);
        }
        let msg = vi::selfstate::encode(self.player.world as u8, walk, self.auto_attack as u8, self.target);
        self.session.send_state(0x40, &msg);
        self.admin_apply_simulation();
    }

    /// Msg00B2's `Respawn`: back to play, then Respawn at `pos` in `world`. A
    /// dead player stays dead (EnterWorld leaves m_pC1B0): only the dump
    /// (Msg000D) ends a death. Respawn ends autorun and the follow. Its floor
    /// is cast where the server put it (`Walker::relocate`, a new world's
    /// walk's `Placing::Respawn`), and again once the zones there are in
    /// (`loading_step`), as `EnterWorld` streams them before the cast.
    /// Whether the move is under way (the loading screen up until it is
    /// done): not into a world the table lacks.
    pub fn teleport(&mut self, walker: &mut Walker, world: u8, pos: [f32; 3], hpr: [f32; 3], now: i64) -> bool {
        self.teleport_as(walker, world, pos, hpr, now, Placing::Respawn)
    }

    /// `teleport`, the floor found as `placing` says: `Respawn`'s casts (the
    /// server's moves) or `MoveTo`'s (the GM's Goto: from 300 above to 300
    /// below), at the arrival and again once the zones there are in.
    pub fn teleport_as(&mut self, walker: &mut Walker, world: u8, pos: [f32; 3], hpr: [f32; 3], now: i64, placing: Placing) -> bool {
        self.mode = 0;
        self.autorun = false;
        self.following = false;
        // no jump before a report from the arrival stands (`stood_sent`)
        self.stood_sent = false;
        // A world still being entered (its file read, or the world change
        // not taken yet) is entered at this place instead: a move into it
        // while it loads is never a place in the old world's walk (petition
        // 5512: the server's move back to where the old world's walk had
        // been reported put the new world's walk there, off its ground).
        let moving = if world as i64 != self.player.world || self.world_pending() {
            // the world table: the disc's six, or the server's patch's
            // (`s2`: the reference server's eight)
            match crate::s2::get().world_file(world as i64) {
                Some(f) => {
                    eprintln!("play: teleport to world {world} ({f}) at {pos:?}");
                    // Respawn's (or MoveTo's) casts at the arrival
                    self.world_change = Some((f.to_string(), Spawn { pos, heading: hpr[0], placing }));
                    self.loading.begin(pos, hpr[0], true, placing == Placing::Respawn, now);
                    if placing == Placing::MoveTo {
                        self.loading.move_to();
                    }
                    self.loading.hold_far();
                    // black until the new world is entered (`world_entered`),
                    // the old one not shown while it loads
                    self.fade.set(1.0, 0.0);
                    self.player.world = world as i64;
                    self.player.pos = pos;
                    // the walker is built again there (`world_entered`); a
                    // move while one is under way keeps the camera it carries
                    if self.cam_carry.is_none() {
                        self.cam_carry = Some((walker.cam.camera_mode, Some(crate::camstyle::save(&walker.cam))));
                    }
                    true
                }
                None => {
                    eprintln!("play: teleport to world {world}, which the disc's world table does not have");
                    false
                }
            }
        } else {
            eprintln!("play: teleport to {pos:?}");
            // held only where a PS2 would read zones for it (`needs_read`)
            let from = walker_at(walker);
            let far = crate::loading::far(from, pos) && crate::loading::needs_read(&walker.scene.zone_bounds, from, pos);
            if placing == Placing::MoveTo {
                walker.move_to(pos, hpr[0]);
            } else {
                walker.relocate(pos, hpr[0]);
            }
            self.player.pos = pos;
            // EnterWorld: StreamFillCache there under the loading screen
            self.loading.begin(pos, hpr[0], false, placing == Placing::Respawn, now);
            if placing == Placing::MoveTo {
                self.loading.move_to();
            }
            if far {
                self.loading.hold_far();
            }
            true
        };
        // Respawn ends with SetSky(m_camera, 1): the sky where it stands, at
        // once (another world's once it is entered: `world_pending`)
        self.weather.push(Atmos::SkyNow);
        self.npcw_respawn();
        self.bank_reset();
        self.fishing_respawn();
        moving
    }

    /// Whether another world is still to be entered (its file read): the
    /// atmosphere's orders from its move on wait for it (`Weather::take`).
    pub fn world_pending(&self) -> bool {
        self.world_change.is_some() || self.loading.wait.is_some_and(|w| w.entering)
    }

    /// The loading screen while it is up: its view and the gears, which the
    /// frame draws in place of the scene (`loading.rs`).
    pub fn loading_scene(&self, size: (u32, u32)) -> Option<(render::View, Vec<&GpuModel>)> {
        self.loading.up().then(|| (crate::loading::view(size), self.loading.models().collect()))
    }

    pub fn loading(&self) -> bool {
        self.loading.up()
    }

    /// Where the loading screen waits for the zones: none while it is down
    /// or another world's file is still being read.
    pub fn loading_at(&self) -> Option<glam::Vec3> {
        self.loading.waits_at().map(glam::Vec3::from)
    }

    /// A frame under the loading screen: once the zones round the arrival
    /// are in and drawn (`settled`), or at the cap, the screen down; until
    /// then the walk held where the move put it (the game's frame stops in
    /// `StreamFillCache`), to go on from there on the ground that came. A
    /// 0x00B2 move's floor is cast again as it comes down (`Respawn` casts
    /// once `EnterWorld` has the zones in; a far move's first cast here met
    /// nothing and kept the server's height, which a little under a floor fell
    /// through it).
    pub fn loading_step(&mut self, walker: &mut Walker, settled: bool) {
        let now = self.session.now() as i64;
        if let Some(w) = self.loading.end(settled, now) {
            crate::say(&format!("loading screen down: the zones round {:?} in after {} ms{}", w.at.map(|v| v.round()), now - w.since, if settled { "" } else { " (the cap)" }));
            if w.move_to {
                walker.move_to(w.at, w.heading);
            } else if w.respawn {
                walker.relocate(w.at, w.heading);
            }
            // a move of the server's done: its answer, and the 0x40 from here
            self.arrived(walker);
            return;
        }
        let p = walker.cam.walk.phys.position;
        if let Some((at, heading)) = self.loading.hold_at([p.x.0, p.y.0, p.z.0], walker.cam.walk.phys.angles.x.0) {
            walker.hold(at, heading);
        }
    }

    /// The creatures' names, slot order.
    pub fn entity_names(&self) -> Vec<String> {
        self.entities.slots.iter().flatten().filter_map(|e| e.creature.as_ref().map(|c| c.name.trim().to_string())).collect()
    }

    /// Targets the creature called `name` (as a click on it would), 0x0010.
    /// As 0x007E would: the creature named `name` becomes the player's pet
    /// (a test hook; no server here sends 0x007E).
    pub fn pet_by_name(&mut self, name: &str) -> bool {
        let Some(id) = self.entities.slots.iter().flatten().find(|e| e.creature.as_ref().is_some_and(|c| c.name.trim() == name.trim())).map(|e| e.id) else {
            return false;
        };
        self.pet_id = id;
        self.pet_name.clear();
        true
    }

    pub fn target_by_name(&mut self, name: &str) -> bool {
        let Some(id) = self.entities.slots.iter().flatten().find(|e| e.creature.as_ref().is_some_and(|c| c.name.trim() == name.trim())).map(|e| e.id) else {
            return false;
        };
        self.target_id(id);
        true
    }

    /// `Msg007B`, an assist's answer: -1 is word 838 ("There is no target
    /// for assisting."), else `id` targeted and asked about (0x0010 with the
    /// token), the attack and the target's details left as they are.
    fn msg_007b(&mut self, id: u32) {
        if id == u32::MAX {
            self.show_word(838);
            return;
        }
        self.target = id;
        let mut w = net::stream::Writer::op(0x0010);
        w.u32(0).u32(id);
        self.session.send(&w.data);
    }

    /// Coach Talk on Arrival (Heirloom petition 3091): once a coach's ride has
    /// set the player down (the move answered, the world in, no loading
    /// screen), the coachman within `COACH_TALK_REACH` of `at` (not the one who
    /// sent it) targeted and talked to (0x0004, as `InteractWithTarget` talks):
    /// the server opens his menu. Given up `COACH_TALK_MS` after the ride, or
    /// when the option is turned off.
    fn coach_talk_frame(&mut self, at: [f32; 3], now: i64) {
        let Some((until, from)) = self.coach_talk else { return };
        if now > until || !crate::settings::coach_talk() {
            self.coach_talk = None;
            return;
        }
        if self.loading.up() || self.world_change.is_some() || !self.arrival.is_empty() {
            return;
        }
        let Some(id) = coachman_near(&self.entities, at, from) else { return };
        self.coach_talk = None;
        eprintln!("play: Coach Talk on Arrival: talking to {id:08x}");
        self.target_id(id);
        let mut w = net::stream::Writer::op(0x0004);
        w.u32(id);
        self.session.send(&w.data);
    }

    /// A server's move (0x00B2) while the coachman talked to is the target: a
    /// coach's ride, so Coach Talk on Arrival looks for the coachman where it
    /// sets down (`coach_talk_frame`); any other move ends a look under way.
    fn arm_coach_talk(&mut self, now: i64) {
        self.coach_talk = (crate::settings::coach_talk() && self.creature_name(self.target).is_some_and(is_coachman)).then_some((now + COACH_TALK_MS, self.target));
    }

    /// An entity's creature's name, none for an entity not in view.
    fn creature_name(&self, id: u32) -> Option<&str> {
        self.entities.slots.iter().flatten().find(|e| e.id == id)?.creature.as_ref().map(|c| c.name.as_str())
    }

    /// `id` targeted, as `CycleTarget` leaves a choice: the attack off, the
    /// target's details asked again, 0x0010 with the token.
    pub fn target_id(&mut self, id: u32) {
        self.target = id;
        self.auto_attack = false;
        self.target_info = None;
        let mut w = net::stream::Writer::op(0x0010);
        w.u32(0).u32(id);
        self.session.send(&w.data);
    }

    /// The creature drawn under window point `at` of a `size` window seen
    /// through `view_proj` (the player left out): of those whose upright,
    /// from the feet to the name plate's anchor (`MIN_PICK_HEIGHT` at
    /// least), passes within a quarter of its height on screen (12 pixels at
    /// least), the nearest the camera. A click's (`creature_at_for`, not
    /// interacting).
    pub fn creature_at(&self, at: (f64, f64), size: (u32, u32), view_proj: glam::Mat4) -> Option<u32> {
        self.creature_at_for(at, size, view_proj, false)
    }

    /// `creature_at` for a click that targets (`interact` false: the
    /// nearest the camera, as before) or one that uses what it is on (a
    /// right or double click: talk or loot, `interact`), which passes the
    /// player's own side over (`own_side`: its pet, its group's mercs, its
    /// group's members) for anything else under the cursor, a corpse, an NPC,
    /// a merchant, an enemy or another player, those the nearest the camera
    /// as before (Heirloom 2897: a dead pickclaw shaman under the player's
    /// merc could not be looted). The controller's targeting (R1, ✕) is not this: vanilla's
    /// mouse alone.
    pub fn creature_at_for(&self, at: (f64, f64), size: (u32, u32), view_proj: glam::Mat4, interact: bool) -> Option<u32> {
        let (w, h) = (size.0 as f32, size.1 as f32);
        let px = |p: glam::Vec3| {
            let c = view_proj * p.extend(1.0);
            (c.w > 0.0).then(|| (glam::Vec2::new((c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h), c.w))
        };
        let cursor = glam::Vec2::new(at.0 as f32, at.1 as f32);
        let me = self.self_id32();
        let mut best: Option<(u32, u8, f32)> = None;
        for (slot, e) in self.entities.slots.iter().enumerate() {
            // any with an actor, a body or none (its upright two high)
            let Some(e) = e.as_ref().filter(|e| self.in_scene(e)) else { continue };
            if Some(e.id) == me {
                continue;
            }
            let foot = glam::Vec3::from(e.actor_pos);
            let name_at = self.puppets.get(slot).and_then(|p| p.as_ref()).and_then(|p| p.name_at);
            let head = pick_head(foot, name_at);
            let (Some((a, depth)), Some((b, _))) = (px(foot), px(head)) else { continue };
            let reach = ((b - a).length() * 0.25).max(12.0);
            if crate::mouse::to_segment(cursor, a, b) > reach {
                continue;
            }
            let rank = (interact && self.own_side(e)) as u8;
            if best.is_none_or(|(_, r, d)| rank < r || (rank == r && depth < d)) {
                best = Some((e.id, rank, depth));
            }
        }
        best.map(|b| b.0)
    }

    /// Mouseover Casting (Heirloom petition 2960: "if opted, healers mouseover
    /// the player/pet without selecting it and then use a hotkey to cast a
    /// heal spell ... a hierarchy the player chooses (mouseover before target
    /// if friendly or target if friendly before mouseover)"): for ability `a`,
    /// a heal or buff cast at a target (scope 1, `autocast::guess`) or a
    /// friend's utility spell (invisibility, an illusion, a cure...: petition
    /// 3350, `autocast::friend_utility`), in the PC interface with the mouse in the window, the friend to cast it at in
    /// place of the target, which stays as it is: the player's side under the
    /// mouse (`own_side`: its pet, its group, their mercs) by Mouseover First,
    /// or by Target First only when the target is not one of them (nor the
    /// player). None: the target as ever.
    pub fn mouseover_target(&self, a: &net::dump::Ability) -> Option<u32> {
        use crate::settings::MouseoverCast;
        let order = crate::settings::mouseover_cast();
        if order == MouseoverCast::Off || !crate::settings::pc_mode() || !crate::autocast::mouseover(a) {
            return None;
        }
        let (at, (vp, size)) = (self.pointer?, self.pointer_view?);
        let under = self.creature_at(at, size, vp).filter(|&id| self.entities.slots.iter().flatten().any(|e| e.id == id && self.own_side(e)))?;
        let friendly = |id: u32| Some(id) == self.self_id32() || self.entities.slots.iter().flatten().any(|e| e.id == id && self.own_side(e));
        match order {
            MouseoverCast::TargetFirst if self.target != u32::MAX && friendly(self.target) => None,
            _ => Some(under),
        }
    }

    /// Whether a right click passes `e` over for anything else under the
    /// cursor (`creature_at_for`): the player's pet, a merc hired by the
    /// player or a group member (`net::session::Mercs::owner`, where the
    /// server names hirers), or a group member. A group member's own pet
    /// cannot be told from anyone's here (no owner is sent for a pet), so it
    /// competes as anyone does.
    fn own_side(&self, e: &net::entity::Entity) -> bool {
        if e.id == self.pet_id || self.group_member(e.id) {
            return true;
        }
        let Some(c) = e.creature.as_ref().filter(|c| c.p256 == 3) else { return false };
        let Some(owner) = self.session.mercs.as_ref().and_then(|m| m.owner(&c.name)) else { return false };
        owner == self.player.name || self.group.members[..self.group.count()].iter().any(|m| m.name == owner)
    }

    /// A click or a tap `c` on a `size` window, on the game's windows
    /// (`pointer`; `finger` for a touch screen's, which may miss a
    /// little): in play the HUD's quick menus take it (a row used,
    /// the title bar the next menu); with a window up a right click is △, a
    /// button glyph drawn there that button, else what the window has there
    /// (its rows, tabs and fields) as the keys it takes. True when a window
    /// took it (one up takes every one), so it targets nothing.
    /// A finger held still at window pixels `at` on a `size` window (the
    /// touch pad's long press, `touch::take_holds`) in play: on a bar's
    /// ability its auto turned (`autocast`), as a right click turns it. True
    /// when it was one; else the tap it would have been is the caller's.
    pub fn hud_hold(&mut self, at: [f32; 2], size: (u32, u32)) -> bool {
        if self.mode != 0 || self.search.open || crate::hideui::hidden() {
            return false;
        }
        let f = render::ui::frame_from_window(size, at);
        use crate::hudlayout::{Beyond, Piece, local_point};
        let b = Beyond::of(size);
        // on a buff (`buffwnd`, petition 1809): taken off, as a right click
        if self.buff_hold(local_point(Piece::Effects, f, b)) {
            return true;
        }
        let piece = if self.hud_menus.stacked { Piece::SpellBars } else { Piece::QuickMenus };
        self.auto_point(local_point(piece, f, b))
    }

    /// Long presses are wanted in play (`hud_hold`): auto-cast on, or the
    /// buff window up.
    pub fn wants_holds(&self) -> bool {
        self.mode == 0 && (crate::settings::auto_cast() || self.buff_window_on()) && !self.map.open
    }

    pub fn point(&mut self, c: crate::mouse::Click, size: (u32, u32), finger: bool) -> bool {
        use crate::hudlayout::{Beyond, Piece, local_point};
        use crate::mouse::Click;
        // a mouse means a keyboard beside it (the edit boxes' compact face,
        // with the options' Soft Keyboard on); a finger, none
        self.keyboard = !finger;
        self.touched = finger;
        let (Click::Target(x, y) | Click::Interact(x, y) | Click::Right(x, y)) = c;
        let f = render::ui::frame_from_window(size, [x as f32, y as f32]);
        let local = |piece| local_point(piece, f, Beyond::of(size));
        // the map, while it is up: its buttons and glyphs; a right click is △;
        // a click on the map itself puts the waypoint there or takes it away
        if self.map.open {
            let keys = if matches!(c, Click::Right(..)) { vec![crate::pointer::key::TRIANGLE] } else { self.map.point(f, finger) };
            if keys.is_empty() && matches!(c, Click::Target(..)) {
                self.map.click([x as f32, y as f32], finger);
            }
            self.press(&keys);
            return true;
        }
        // a loot roll's strips (`raidplay`): in play and while R2 holds the
        // chat box's history, a click on one is theirs
        if matches!(c, Click::Target(..) | Click::Interact(..)) && matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.roll_point(local(Piece::RaidPrompts)) {
            return true;
        }
        // the buff window (`buffwnd`, petition 1809): a left click on a buff
        // selects it or lets it go, a right click takes it off (a left click
        // off it lets go and is still the world's)
        if matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.buff_point(local(Piece::Effects), matches!(c, Click::Right(..)), finger) {
            return true;
        }
        // the Stat Window (`statwnd`): a click on its X closes it, anywhere
        // on it is its own
        if matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.stat_point(local(Piece::Stats)) {
            return true;
        }
        // a creature's details window (`mobwnd`): a click on it is its, on its
        // X it closes
        if matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.mobwnd.covers(f) {
            // its "Page 1/2" foot's arrows turn its pages (`pages`)
            if self.mobwnd.page_click(f) {
                self.cues.push(crate::sound::Cue::Ui(11));
            } else if self.mobwnd.point(f) {
                self.cues.push(crate::sound::Cue::Ui(8));
            }
            return true;
        }
        // the focus target's window (`focus`, petition 3228): a left click or
        // tap on it targets the focus, as Target Focus does
        if matches!(c, Click::Target(..)) && matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.focus_point(local(Piece::Focus)) {
            return true;
        }
        // the Target of Target bar (`hud::draw_target_of_target`): a left click
        // or tap on it targets the creature it shows
        if matches!(c, Click::Target(..)) && matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.target_of_target_point(f) {
            return true;
        }
        // the item links' windows (`itemlink`): a click on one is theirs, on
        // its X it closes
        if matches!(c, Click::Target(..) | Click::Interact(..)) && matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.links.covers(f) {
            // a long description's "Page 1/2" foot turns its pages
            if self.links.page_click(f) {
                self.cues.push(crate::sound::Cue::Ui(11));
            } else if self.links.point(f) {
                self.cues.push(crate::sound::Cue::Ui(8));
            }
            return true;
        }
        // in play; a server's player search over it is a window
        if self.mode == 0 && !self.search.open {
            // Hide UI (`hideui`): none of the HUD's buttons is there to press
            if crate::hideui::hidden() {
                return false;
            }
            // the quick menus and the chat box are drawn out at a wide
            // window's right, the compass at its left; in a tall window the
            // compass and the quick menus up at its top, the chat box down at
            // its bottom (each answers in its own place)
            let bars_at = local(if self.hud_menus.stacked { Piece::SpellBars } else { Piece::QuickMenus });
            if crate::binds::pc_shortcuts() && let Some((menu, n)) = self.hud_menus.stacked_at(bars_at) {
                let native = crate::hudmenu::BAR_MENUS.iter().position(|&m| m == menu);
                let bar = if menu >= crate::hudmenu::MENUS { Some(crate::hudmenu::PC_ACTION_BAR + menu - crate::hudmenu::MENUS) }
                    else { native.filter(|_| n < 5) };
                if let Some(bar) = bar {
                    if matches!(c, Click::Right(..)) { self.auto_point(bars_at); }
                    else { self.bar_slot_key(bar, n as usize); }
                    return true;
                }
            }
            // a right click on a bar's ability: its auto turned (`autocast`);
            // anywhere else, the world's as ever
            if matches!(c, Click::Right(..)) {
                return self.auto_point(bars_at);
            }
            // the compass opens the map, with the Map on (the touch screen's
            // way to it)
            if crate::settings::map() && crate::map::on_compass(local(Piece::Player)) && self.hud.is_some() {
                self.map.show();
                return true;
            }
            // the stacked bars (ticket 1913) where they were put, a piece of
            // their own (petition 5229)
            if let Some(k) = self.hud_menus.point(bars_at) {
                // the pad key it stands for in S2's record, let go at once
                self.note_hud_key(k, true);
                self.hud_key(k);
                self.note_hud_key(k, false);
                return true;
            }
            // the Utility Bars (2026-11-18) where they were put, a piece of
            // their own, at the side Utility Bar Layout draws them at
            if crate::binds::pc_shortcuts() && let Some(k) = self.hud_menus.point_equipment(local(Piece::EquipmentBar)) {
                self.note_hud_key(k, true);
                self.hud_key(k);
                self.note_hud_key(k, false);
                return true;
            }
            if let Some(k) = self.hud_menus.point_utility(local(Piece::UtilityBars)) {
                self.note_hud_key(k, true);
                self.hud_key(k);
                self.note_hud_key(k, false);
                return true;
            }
            // the chat box: the chat line, as R3 opens it
            if self.wnd_chat.as_ref().is_some_and(|w| w.contains(local(Piece::Chat))
                || (crate::settings::pc_mode() && (1..=crate::chat::TABS).any(|t| w.pane(t).is_some_and(|p| p.contains(local(Self::chat_piece(t))))))) {
                self.open_chat_line();
                return true;
            }
            // the player's frame, a member's bar, the pet's: targeted, as
            // L1's cycle targets each (noted where they were placed)
            let pick = self.hud.as_ref().and_then(|h| h.2.pick(f));
            let id = match pick {
                Some(crate::hud::Pick::Me) => self.self_id32(),
                Some(crate::hud::Pick::Member(id)) => Some(id),
                // the raid list's: only one the client can see (out of sight its
                // id is a stand-in, nothing to target)
                Some(crate::hud::Pick::Raid(id)) => Some(id).filter(|&id| self.sees_entity(id)),
                // a raid list's group line: nothing to target
                Some(crate::hud::Pick::RaidGroup(_)) => return true,
                Some(crate::hud::Pick::Pet) => (self.pet_id != u32::MAX).then_some(self.pet_id),
                Some(crate::hud::Pick::Settings) => {
                    self.open_options();
                    return true;
                }
                // the minimap: the map opened, as the compass opens it
                Some(crate::hud::Pick::Minimap) => {
                    self.map.show();
                    return true;
                }
                // the quest tracker: the quest journal (OpenQuestLog's mode
                // 22), closed back to the world
                Some(crate::hud::Pick::Quests) => {
                    self.quest_open = true;
                    self.quest_from_hud = true;
                    self.mode = 22;
                    return true;
                }
                // the DPS meter: its other view, Reset, a page on (`dpsmeter`)
                Some(crate::hud::Pick::Meter(hit)) => {
                    self.meter_point(hit);
                    return true;
                }
                None => return false,
            };
            if let Some(id) = id.filter(|&id| id != self.target) {
                self.target_id(id);
            }
            return true;
        }
        let window_at = self.pc_windows.input(self.pc_window().map(|(id, _)| id), f);
        let keys = if matches!(c, Click::Right(..)) {
            vec![crate::pointer::key::TRIANGLE]
        } else {
            match window_at.and_then(|at| self.glyphs.at(at, if finger { crate::pointer::FINGER } else { 0.0 })) {
                Some(k) => vec![k],
                None => {
                    let keys = window_at.map_or_else(Vec::new, |at| self.window_point(at));
                    // the chat box, under a trade's (or a wager's) window and
                    // not on it: its chat line, as the chat box opens the chat
                    // line in play
                    if keys.is_empty()
                        && !crate::hideui::hidden()
                        && self.window_chat_ready()
                        && self.wnd_chat.as_ref().is_some_and(|w| w.contains(Self::chat_point((x, y), size)))
                    {
                        self.window_chat("");
                        return true;
                    }
                    keys
                }
            }
        };
        self.press(&keys);
        true
    }

    /// The chat box's point for a pointer at window pixels `at` (as `point`
    /// takes it, before a wide window's move and a tall one's).
    fn chat_point(at: (f64, f64), size: (u32, u32)) -> [f32; 2] {
        Self::chat_pane_point(at, size, 0)
    }

    fn chat_piece(t: usize) -> crate::hudlayout::Piece {
        use crate::hudlayout::Piece;
        match t { 1 => Piece::Chat1, 2 => Piece::Chat2, 3 => Piece::Chat3, _ => Piece::Chat }
    }

    fn chat_pane_point(at: (f64, f64), size: (u32, u32), t: usize) -> [f32; 2] {
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        // where the player put the box (`hudlayout`)
        crate::hudlayout::local_point(Self::chat_piece(t), f, crate::hudlayout::Beyond::of(size))
    }

    /// A mouse button down in the world at window pixels `at` (`left`: the left
    /// one, with no other held). True when it is the chat box's (`chat`), on one of
    /// its lines in play or in its history, and so none of the mouse's gesture;
    /// anywhere else any selection clears, and the press goes on as ever.
    pub fn chat_press(&mut self, at: (f64, f64), size: (u32, u32), left: bool) -> bool {
        let lines = ((self.mode == 0 && !self.search.open) || self.mode == 33) && !crate::hideui::hidden();
        let scrolling = self.mode == 33;
        let frame = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        if self.links.covers(frame) { return false; }
        let now = self.session.now();
        let Some(c) = self.wnd_chat.as_mut() else { return false };
        if c.dragging() || (1..=crate::chat::TABS).any(|t| c.pane(t).is_some_and(|p| p.dragging())) {
            return true;
        }
        if left && lines && crate::settings::pc_mode() {
            for t in (1..=crate::chat::TABS).rev() {
                let p = Self::chat_pane_point(at, size, t);
                let Some(pane) = c.pane_mut(t) else { continue };
                if pane.control_at(p) {
                    c.set_detached(t, false);
                    c.activity(now);
                    if let Err(e) = crate::settings::set_chat_detached(t, false) { crate::say(&format!("chat: could not save pane: {e}")); }
                    return true;
                }
                if pane.press(p, at) {
                    pane.activity(now);
                    return true;
                }
                if pane.contains(p) {
                    pane.activity(now);
                    self.open_chat_line();
                    return true;
                }
            }
            if c.control_at(Self::chat_point(at, size)) {
                c.activity(now);
                let t = c.tab();
                if c.set_detached(t, true) {
                    if let Err(e) = crate::settings::set_chat_detached(t, true) { crate::say(&format!("chat: could not save pane: {e}")); }
                }
                return true;
            }
        }
        // a tab's name over the box (ticket 1951): that tab shown
        if left && lines && c.click_tab(Self::chat_point(at, size)) {
            c.activity(now);
            return true;
        }
        if left && lines && c.press(Self::chat_point(at, size), at) {
            c.activity(now);
            return true;
        }
        c.clear_selection(scrolling);
        false
    }

    /// The pointer moved in the world: a drag of the chat box's goes with it.
    pub fn chat_moved(&mut self, at: (f64, f64), size: (u32, u32)) {
        let now = self.session.now();
        if let Some(c) = self.wnd_chat.as_mut() {
            let mut covered = false;
            for t in (1..=crate::chat::TABS).rev() {
                if let Some(p) = c.pane_mut(t) {
                    let point = Self::chat_pane_point(at, size, t);
                    p.moved(point, at);
                    covered |= p.hover((!covered).then_some(point), now);
                }
            }
            let point = Self::chat_point(at, size);
            c.moved(point, at);
            c.hover((!covered).then_some(point), now);
        }
    }

    pub fn spell_hover(&mut self, at: Option<[f32; 2]>, size: (u32, u32)) {
        self.gem_pointer(at, size);
        // the item menu's item under the mouse described and compared
        // (`itemmenu::hover`, petition 3118)
        let items_at = at.filter(|_| self.mode == 13 && self.items.visible && !self.map.open)
            .and_then(|at| self.pc_windows.input(self.pc_window().map(|(id, _)| id), render::ui::frame_from_window(size, at)));
        self.items.hover(items_at);
        // the bank's item under the mouse described and compared (petition 3903)
        let bank_at = at.filter(|_| self.mode == 11 && !self.map.open)
            .and_then(|at| self.pc_windows.input(self.pc_window().map(|(id, _)| id), render::ui::frame_from_window(size, at)));
        self.bank_hover(bank_at);
        // the buff window's names under the mouse (`buffwnd`, petition 2924)
        self.buff_hover(at.map(|at| crate::hudlayout::local_point(crate::hudlayout::Piece::Effects, render::ui::frame_from_window(size, at), crate::hudlayout::Beyond::of(size))));
        // a group member's tiny icon under the mouse named (petition 2962),
        // where the HUD is up in play
        let up = matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden();
        if let Some(h) = self.hud.as_mut() {
            h.2.member_fx_hover(at.filter(|_| up).map(|at| render::ui::frame_from_window(size, at)));
        }
        let p = at.filter(|_| crate::binds::pc_shortcuts() && self.mode == 0 && !self.map.open && !self.search.open && !crate::hideui::hidden())
            .map(|at| crate::hudlayout::local_point(crate::hudlayout::Piece::SpellBars, render::ui::frame_from_window(size, at), crate::hudlayout::Beyond::of(size)));
        self.hud_menus.hover_stacked(p);
        let p = at.filter(|_| crate::binds::pc_shortcuts() && self.mode == 0 && !self.map.open && !self.search.open && !crate::hideui::hidden())
            .map(|at| crate::hudlayout::local_point(crate::hudlayout::Piece::EquipmentBar, render::ui::frame_from_window(size, at), crate::hudlayout::Beyond::of(size)));
        self.hud_menus.hover_equipment(p);
        // the Utility Bars' cell under the mouse (petitions 2926, 2928: "it
        // doesnt tell you which one it is when you mouse over them")
        let p = at.filter(|_| self.hud_menus.stacked && self.mode == 0 && !self.map.open && !self.search.open && !crate::hideui::hidden())
            .map(|at| crate::hudlayout::local_point(crate::hudlayout::Piece::UtilityBars, render::ui::frame_from_window(size, at), crate::hudlayout::Beyond::of(size)));
        self.hud_menus.hover_utility(p);
    }

    /// The left button let go (`chat::Let`).
    pub fn chat_release(&mut self) -> crate::chat::Let {
        let scrolling = self.mode == 33;
        let got = self.wnd_chat.as_mut().map_or(crate::chat::Let::NotHeld, |c| {
            for t in 1..=crate::chat::TABS {
                if let Some(p) = c.pane_mut(t).filter(|p| p.dragging()) { return p.release(false); }
            }
            c.release(scrolling)
        });
        // a click on an item link opens it (`itemlink`)
        if let crate::chat::Let::Link(id, name) = &got {
            self.open_link(*id, name);
            return crate::chat::Let::Done;
        }
        // a click on a speaker's name opens the line to a tell to them, as
        // the Reply key does (Heirloom 3140)
        if let crate::chat::Let::Name(name) = &got {
            self.tell_to(name);
            return crate::chat::Let::Done;
        }
        got
    }

    /// The chat line opened with "/tell <name> " in it (a speaker's name
    /// clicked, `chat::Let::Name`), in the world with the HUD up.
    pub fn tell_to(&mut self, name: &str) {
        let name = crate::chat::plain_name(name);
        if self.mode != 0 || !self.hud_ready() || name.is_empty() {
            return;
        }
        self.keyboard_chat_key(&format!("/tell {name} "));
    }

    /// A press of the chat box's that is down (the other button's are nothing
    /// while it is).
    pub fn chat_dragging(&self) -> bool {
        self.wnd_chat.as_ref().is_some_and(|c| c.dragging() || (1..=crate::chat::TABS).any(|t| c.pane(t).is_some_and(|p| p.dragging())))
    }

    /// The pointer gone from the window or the keys to another: a drag's release
    /// may never come, so it ends here, what it selected kept.
    pub fn chat_let_go(&mut self) {
        let now = self.session.now();
        if let Some(c) = self.wnd_chat.as_mut() {
            for t in 1..=crate::chat::TABS { if let Some(p) = c.pane_mut(t) { p.let_go(); p.hover(None, now); } }
            c.let_go();
            c.hover(None, now);
        }
    }

    /// Esc: a selection cleared takes it, and it is nothing more.
    pub fn chat_escape(&mut self) -> bool {
        let scrolling = self.mode == 33;
        let Some(c) = self.wnd_chat.as_mut() else { return false };
        for t in 1..=crate::chat::TABS {
            if let Some(p) = c.pane_mut(t).filter(|p| p.selecting()) { p.clear_selection(false); return true; }
        }
        if !c.selecting() { return false; }
        c.clear_selection(scrolling);
        true
    }

    /// The wheel's `lines` over the chat box's history (`WndChat::wheel`).
    pub fn chat_wheel(&mut self, at: (f64, f64), size: (u32, u32), lines: f32) -> bool {
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        // over an item link's window, its description (petition 2961)
        if matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.links.covers(f) {
            self.links.wheel(f, lines);
            return true;
        }
        // over a creature's details, its text (`mobwnd`)
        if matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.mobwnd.wheel(f, lines) {
            return true;
        }
        let held = self.mode == 33;
        let now = self.session.now();
        self.wnd_chat.as_mut().is_some_and(|c| {
            if crate::settings::pc_mode() {
                for t in (1..=crate::chat::TABS).rev() {
                    let point = Self::chat_pane_point(at, size, t);
                    if let Some(p) = c.pane_mut(t).filter(|p| p.contains(point)) {
                        let took = p.pc_wheel(point, lines);
                        if took { p.activity(now); }
                        return took;
                    }
                }
                let point = Self::chat_point(at, size);
                if c.contains(point) {
                    let took = c.pc_wheel(point, lines);
                    if took { c.activity(now); }
                    return took;
                }
            }
            c.history_mut().wheel(Self::chat_point(at, size), lines, held)
        })
    }

    /// Whether the mouse's bindable inputs (`binds::mouse_name`, the wheel's
    /// ways: petition 3359) may act as their rows' keys with the pointer at
    /// window pixels `at` on a `size` window: in play or the manual camera
    /// (no window up: a window's list takes the wheel, `window_wheel`), the
    /// map and the player search closed, no line being typed, and the
    /// pointer on none of what takes the wheel or a click over the world:
    /// the chat box and its panes, an item link's window, a creature's
    /// details, the rolls' strips, the minimap.
    pub fn mouse_binds_at(&mut self, at: (f64, f64), size: (u32, u32)) -> bool {
        if !matches!(self.mode, 0 | 38) || self.map.open || self.search.open || self.keyboard_typing() {
            return false;
        }
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        let shown = !crate::hideui::hidden();
        if shown && (self.links.covers(f) || self.mobwnd.covers(f) || self.rolls_cover([at.0 as f32, at.1 as f32], size)) {
            return false;
        }
        if self.map.mini_contains([at.0 as f32, at.1 as f32]) {
            return false;
        }
        let Some(c) = self.wnd_chat.as_ref() else { return true };
        if c.contains(Self::chat_point(at, size)) {
            return false;
        }
        !(1..=crate::chat::TABS).any(|t| c.pane(t).is_some_and(|p| p.contains(Self::chat_pane_point(at, size, t))))
    }

    /// The wheel's `lines` (up positive; a finger's drag down) on the window
    /// up: the d-pad's up or down for each whole line (a few at most
    /// waiting). False in play.
    pub fn window_wheel(&mut self, lines: f32) -> bool {
        use crate::pointer::key;
        if ((self.mode == 0 || self.mode == 38) && !self.search.open) || self.quick_dpad() {
            self.wheel = 0.0;
            return self.mode != 0 && self.mode != 38;
        }
        self.wheel += lines;
        while self.wheel.abs() >= 1.0 {
            let k = if self.wheel > 0.0 { key::UP } else { key::DOWN };
            self.wheel -= self.wheel.signum();
            if self.key_queue.len() < 3 {
                self.press(&[k]);
            }
        }
        true
    }

    /// What the window up has at frame point `f`, found as `window_key`
    /// finds the window: the window's selection moved there, and the keys
    /// to press (`pointer`).
    fn window_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        use crate::pointer::key;
        let one = |k: Option<i32>| k.into_iter().collect::<Vec<i32>>();
        if self.search.open {
            return self.search.point(f);
        }
        if self.mode == 30 {
            return self.quick.point(f);
        }
        if self.mode == 2 {
            return if self.edit.inline_chat { Vec::new() } else { one(self.edit.point(f).flatten()) };
        }
        if self.bank_owns() {
            // Shift+click on an item of either list: linked in the chat line
            // (`itemlink`)
            if self.mode == 11
                && self.shift
                && self.links_made()
                && let Some((list, i)) = self.bank_item_at(f)
            {
                self.link_item(list, i);
                return Vec::new();
            }
            return self.bank_point(f);
        }
        if self.npcw_owns() {
            return self.npcw_point(f);
        }
        if self.duel_owns() {
            return self.duel_point(f);
        }
        if self.support_owns() {
            return self.support_point(f);
        }
        if self.fishing_owns() {
            return self.fishing_point(f);
        }
        if self.admin_owns() {
            return self.admin_point(f);
        }
        if self.mail_owns() {
            return self.mail_point(f);
        }
        if self.lfg_owns() {
            return self.lfg_point(f);
        }
        if self.record_owns() {
            return self.record_point(f);
        }
        if self.bestiary_owns() {
            return self.bestiary_point(f);
        }
        if self.merc_win_owns() {
            return self.merc_win_point(f);
        }
        if self.dyepick_owns() {
            return self.dyepick_point(f);
        }
        // Shift+click on an item in the inventory: linked in the chat line
        // (`itemlink`)
        if self.mode == 13
            && self.items.visible
            && self.shift
            && self.links_made()
            && let Some(i) = self.items.item_at(f)
        {
            self.link_item(0, i);
            return Vec::new();
        }
        if let Some(s) = self.start.as_mut() {
            match self.mode {
                13 if self.items.visible => return self.items.point(f),
                13 => return one(s.menu.point(f, &s.menus).then_some(key::CROSS)),
                5 => return self.book.point(f),
                35 => return self.who_wnd.point(f),
                _ if self.char_window() => return self.char_point(f),
                _ if self.panel_up() => return self.panel_point(f),
                _ => {}
            }
        }
        one(match self.mode {
            7 => self.response.point(f).then_some(key::CROSS),
            // the NPC's words: a click goes on, as Enter does
            9 => Some(key::CROSS),
            14 => self.mbox.point(f).then_some(key::CROSS),
            _ => None,
        })
    }

    /// `window_point` for the character windows.
    fn char_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        match self.mode {
            12 => self.trainer.point(f),
            40 => self.cm_wnd.point(f),
            41 => self.faction_wnd.point(f),
            22 => self.quest_log.point(f),
            6 => self.recipe_wnd.point(f),
            37 => self.exp_wnd.point(f),
            _ => Vec::new(),
        }
    }

    /// `window_point` for the panels.
    fn panel_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        match self.mode {
            17 | 18 => self.buddy_wnd.point(f),
            26 => self.ignore_wnd.point(f),
            34 => self.options_wnd.point(f),
            20 | 21 => self.guild_wnd.point(f),
            _ => Vec::new(),
        }
    }

    /// Where creature `name` is drawn in a `size` window seen through
    /// `view_proj`, the middle of its upright, when it is on screen (for
    /// scripted clicks); `*` is the first creature that is (not the player).
    pub fn screen_of(&self, name: &str, size: (u32, u32), view_proj: glam::Mat4) -> Option<(f64, f64)> {
        let me = self.self_id32();
        let (w, h) = (size.0 as f32, size.1 as f32);
        self.entities.slots.iter().enumerate().find_map(|(slot, e)| {
            let e = e.as_ref()?;
            let c = e.creature.as_ref()?;
            if (name.trim() != "*" && c.name.trim() != name.trim()) || Some(e.id) == me {
                return None;
            }
            if !self.in_scene(e) {
                return None;
            }
            let name_at = self.puppets.get(slot).and_then(|p| p.as_ref()).and_then(|p| p.name_at);
            let foot = glam::Vec3::from(e.actor_pos);
            let head = name_at.map_or(foot + glam::Vec3::Y * 2.0, glam::Vec3::from);
            let c = view_proj * ((foot + head) * 0.5).extend(1.0);
            let (x, y) = ((c.x / c.w + 1.0) * 0.5 * w, (1.0 - c.y / c.w) * 0.5 * h);
            (c.w > 0.0 && (0.0..w).contains(&x) && (0.0..h).contains(&y)).then_some((x as f64, y as f64))
        })
    }

    /// A click on a creature (or on nothing, which keeps the target): it is
    /// targeted, and with `interact` talked to, or its corpse opened (the
    /// attack button's loot request on a corpse).
    /// A right click on creature `id` (`mobwnd`, Heirloom petition 3163): on a
    /// server that offered a creature's details, a monster (no player, pet,
    /// townsperson or corpse) is targeted, asked about and its window opened,
    /// and the click is that (true); anything else, or no offer, false: the
    /// click is what it was.
    pub fn mob_details_click(&mut self, id: Option<u32>) -> bool {
        let Some(id) = id else { return false };
        if self.mode != 0 || !self.session.mob_details_offer {
            return false;
        }
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == id) else { return false };
        let Some(c) = &e.creature else { return false };
        if e.p18 & 2 != 0 || c.npc_flags & 0x80 != 0 || c.p256 == 2 || c.p256 == 3 || id == self.pet_id {
            return false;
        }
        let name = c.name.clone();
        if id != self.target {
            self.target_id(id);
        }
        if self.session.ask_mob_details(id) {
            self.mobwnd.open(id, &name);
            self.cues.push(crate::sound::Cue::Ui(13));
        }
        true
    }

    pub fn click(&mut self, id: Option<u32>, interact: bool) {
        let Some(id) = id else { return };
        if self.mode != 0 {
            return;
        }
        if id != self.target {
            self.target_id(id);
        }
        if interact {
            let corpse = self.entities.slots.iter().flatten().find(|e| e.id == id).is_some_and(|e| e.p18 & 2 != 0);
            if corpse {
                self.attack_press();
                self.attack_release();
            } else {
                self.interact_with_target();
                // a click holds nothing, as a tapped key does not: a
                // monster's name and level show for `MOB_INFO_MS`, then go
                self.talk_held = false;
            }
        }
    }

    /// `ToggleAutoAttack`, the button pressed (the game option that makes it
    /// a toggle is off, as by default): a corpse is asked for its loot
    /// (0x0015); a creature not flagged 0x80 is attacked: 0x000F with the
    /// target when the swing timer allows, and auto-attack on while held.
    pub fn attack_press(&mut self) {
        let now = self.session.now();
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == self.target) else { return };
        if e.p18 & 2 != 0 {
            let mut w = net::stream::Writer::op(0x0015);
            w.u32(self.target);
            self.session.send(&w.data);
            return;
        }
        let Some(c) = &e.creature else { return };
        if c.npc_flags & 0x80 != 0 {
            return;
        }
        let toggle = self.options.auto_attack != 0;
        if (!toggle || !self.auto_attack) && self.attack.may_press(now) {
            self.attack.press(now);
            let mut w = net::stream::Writer::op(0x000F);
            w.u32(self.target);
            self.session.send(&w.data);
        }
        // the Auto Attack option makes the button a toggle
        self.auto_attack = !toggle || !self.auto_attack;
    }

    /// `ChatLine`: a typed line. A slash command picks its channel for the
    /// one line (`/say`, `/g`, `/gu`, `/s`; 0x000E sets it and puts the
    /// current one back), `/t` goes as typed, `/r` to whoever last sent a
    /// tell. A command it does not know goes to the server as typed, where
    /// the game answers it with word 826 itself: the client's own, as
    /// the reference server's S2 forwards them, so the server's commands (a GM's
    /// `/goto`, go-eqoa-server's dev console) can be typed with a slash.
    /// Plain text goes to the current channel. Not here: the crafting
    /// commands.
    pub fn chat_line(&mut self, text: &str) {
        self.chat_line_linked(text, &[]);
    }

    fn send_channel_line(&mut self, channel: u8, text: &str, links: &[net::itemlink::Linked]) {
        use net::itemlink::Route;
        let route = match channel { 3 => Route::Shout, 4 => Route::Guild, _ => Route::Say };
        if !self.session.say_linked(route, text, self.target, links) {
            match channel {
                3 => self.session.send_op_sub_wide(0x0C01, 2, text),
                4 => self.session.send_op_sub_wide(0x0578, 12, text),
                _ => self.session.say(text, self.target),
            }
        }
    }

    /// `chat_line` for a typed line with item links (`itemlink`, the chat
    /// line's `editbox::TextLink`s): where the server offered links and the
    /// Extended row is on, a line that goes with any of them goes as
    /// `net::itemlink::say` in place of its retail message (0x000B, 0x0C01 2,
    /// 0x0578 12), each link's place counted in the text that goes (a slash
    /// command's own word off; `/r`'s tell put before it); everywhere else, and
    /// for a command, the plain line, the items' names in it.
    pub fn chat_line_linked(&mut self, text: &str, links: &[crate::editbox::TextLink]) {
        use crate::chat::Channel;
        let wide: Vec<u16> = text.encode_utf16().collect();
        if self.session.self_id.is_none() {
            self.chat_unsent += 1;
            if self.chat_unsent == 1 || self.chat_unsent.is_multiple_of(10) {
                crate::say(&format!("chat: a line not sent ({} so far): this connection has had no world entry since the server opened it, so the game sends no chat (CLIENT's ChatLine)", self.chat_unsent));
            }
            return;
        }
        if wide.len() >= 128 {
            return;
        }
        let target = self.target;
        if wide.first() != Some(&(b'/' as u16)) {
            // a PS2's spelling of /bug: the note goes first (`send_bug_note`)
            if text.split(' ').next().is_some_and(|w| w.eq_ignore_ascii_case("#bug") || w.eq_ignore_ascii_case("#feature")) {
                self.send_bug_note();
            }
            let l = Self::wire_links(&wide, links, 0, 0);
            self.send_channel_line(self.channel, text, &l);
            return;
        }
        // `/autotarget` (`autocast`), the client's own: longer than the
        // game's ten characters of a command's word
        if let Some((word, rest)) = text.split_once(' ').or(Some((text, "")))
            && word.eq_ignore_ascii_case("/autotarget")
        {
            self.autotarget_command(rest);
            return;
        }
        // The command: up to ten characters, to a space, A-Z lowered.
        let mut n = 0;
        let mut cmd = String::new();
        loop {
            let c = wide[n] as u8;
            cmd.push(if c.is_ascii_uppercase() { c + 32 } else { c } as char);
            n += 1;
            if n >= wide.len() || wide[n] == b' ' as u16 || n >= 10 {
                break;
            }
        }
        let rest_at = if wide.get(n) == Some(&(b' ' as u16)) { n + 1 } else { n };
        let rest = String::from_utf16_lossy(&wide[rest_at.min(wide.len())..]);
        // the live client's `/lfg` on a server that sends its feature word (`liveplay`)
        if cmd == "/lfg" && crate::live::features().live() && self.lfg_command(&wide[n..]) {
            return;
        }
        if let Some(channel) = Channel::command(&cmd) {
            if let Some(mode) = channel.mode() {
                self.session.send_op_byte(0x000E, mode);
                self.send_channel_line(mode, &rest, &Self::wire_links(&wide, links, rest_at, 0));
                self.session.send_op_byte(0x000E, self.channel);
            } else if channel == Channel::Tell {
                self.send_channel_line(0, text, &Self::wire_links(&wide, links, 0, 0));
            } else if !self.reply_name.is_empty() {
                let prefix = format!("/t {} ", self.reply_name);
                let l = Self::wire_links(&wide, links, rest_at, prefix.encode_utf16().count());
                self.send_channel_line(0, &(prefix + &rest), &l);
            }
            return;
        }
        match cmd.as_str() {
            "/alarm" => self.alarm_command(&rest),
            // the DPS meter's (`dpsmeter`), the client's own
            "/dps" => self.dps_command(&rest),
            // the faction tracker's (`factiontrack`, petition 3216), the client's own
            "/track" => self.track_command(&rest),
            // the Stat Window's (`statwnd`, petition 2925), the client's own
            "/stats" => self.stats_command(&rest),
            // the focus target's (`focus`, Heirloom petition 3038), the client's own
            "/focus" => self.focus_command(&rest),
            // Freecam's (`freecam`), the client's own
            "/freecam" => self.freecam_command(&rest),
            // a local look at the regional weather (`weather_zones`), never sent
            "/weatherpreview" => self.weather_preview_command(&rest),
            // the chat tabs' (`chat`, ticket 1951), the client's own
            "/tab" => self.tab_command(&rest),
            "/tabname" => self.tabname_command(&rest),
            // auto-cast and auto targeting (`autocast`), the client's own
            "/autocast" | "/ac" => self.autocast_command(&rest),
            "/at" => self.autotarget_command(&rest),
            // the map's camp level filter (petition 3889), the client's own
            "/camplevel" => self.camp_level_command(&rest),
            // macro gems (`macrogems`), the client's own
            "/macrogem" | "/mg" => self.macrogem_command(&rest),
            // the HUD's layout (`hudlayout`), the client's own
            "/hud" => {
                let line = crate::hudlayout::command(&rest);
                self.add_chat(line, [1.0; 4]);
            }
            "/time" => self.do_action(0x0B0E_0008, 0),
            "/follow" => self.do_action(0x0B0E_0007, 0),
            // DoText while the GM's channel is on, else nothing (`adminplay`)
            "/create" => self.admin_slash(0xA111_1000, &rest),
            "/mastery" => self.admin_slash(0xA136_0000, &rest),
            "/tradelvl" => self.admin_slash(0xA137_0000, &rest),
            // SOE's final live client's GM commands (its ChatLine, 0x012C88D0)
            "/servdown" => self.admin_slash(0xA138_0000, &rest),
            "/banktunar" => self.admin_slash(0xA139_0000, &rest),
            "/rst_mastr" => self.admin_slash(0xA13A_0000, &rest),
            "/rst_both" => self.admin_slash(0xA13B_0000, &rest),
            "/rem_abil" => self.admin_slash(0xA13C_0000, &rest),
            // go-eqoa-server's bug report: F3's form with the words typed after
            // it (`open_bug_report_typed`), where the server offered bug
            // reports; elsewhere the line as typed, its note first
            "/bug" => {
                if !self.open_bug_report_typed(&rest) {
                    self.send_bug_note();
                    self.session.say(text, target);
                }
            }
            // go-eqoa-server's feature request (petition 1841): the form on
            // Bug Report / Feature Request, the words in it; elsewhere the
            // line as typed (a server's own /feature), its note first
            "/feature" => {
                if !self.open_feature_request_typed(&rest) {
                    self.send_bug_note();
                    self.session.say(text, target);
                }
            }
            _ => self.session.say(text, target),
        }
    }

    /// The note for a bug report (`bugnote`), to a server that offered them
    /// (`Session::bug_reports`), else nothing: sent just before the petition.
    pub(crate) fn send_bug_note(&mut self) {
        if self.session.bug_reports {
            let note = self.bug_note();
            self.session.send_bug_note(&note);
            // a page's last crash went with it: said once (`bugnote::last_crash`)
            crate::bugnote::crash_sent();
        }
    }

    /// What this client shows of the player and its target, after
    /// `bugnote`'s own facts: where the walk last put the player, the target
    /// (its name and place as shown, how far), how many entities are shown,
    /// the window up.
    pub(crate) fn bug_note(&self) -> String {
        let p = self.last_pos;
        let mut lines = vec![("place", format!("world {} ({:.1}, {:.1}, {:.1})", self.player.world, p[0], p[1], p[2]))];
        if self.target != u32::MAX && self.target != 0 {
            let t = match self.entities.slots.iter().flatten().find(|e| e.id == self.target) {
                Some(e) => {
                    let name = e.creature.as_ref().map(|c| c.name.trim().to_string()).unwrap_or_default();
                    let d = ((e.pos[0] - p[0]).powi(2) + (e.pos[1] - p[1]).powi(2) + (e.pos[2] - p[2]).powi(2)).sqrt();
                    format!("{name} (id {}) at ({:.1}, {:.1}, {:.1}), {d:.1} away", e.id, e.pos[0], e.pos[1], e.pos[2])
                }
                None => format!("id {}, not shown", self.target),
            };
            lines.push(("target", t));
        }
        lines.push(("entities shown", self.entities.slots.iter().flatten().count().to_string()));
        lines.push(("window", self.mode.to_string()));
        if self.chat_unsent > 0 || self.reopened > 0 {
            lines.push(("chat", format!("{} lines not sent (no self id), the game connection reopened {} times in the world", self.chat_unsent, self.reopened)));
        }
        crate::bugnote::compose(&lines)
    }

    /// The art swapped (F9, `era`): each creature is made anew in it as it is
    /// next applied (`Puppet::era`), the player's own body with them (its
    /// model told the window again), the hands' projectiles, the spell
    /// effects, the rings, the gears and the HUD's art are made again, and
    /// the chat says which art is drawn.
    pub fn art_changed(&mut self, era: esf::Era) {
        self.self_model = None;
        self.projectiles.clear();
        // the spell effects, the target's rings, the loading screen's gears
        // and the HUD's art (`attach_ui`) made again in the art now
        self.spells = None;
        self.rings.art_changed();
        self.loading.art_changed();
        self.add_chat(crate::era::line(era).to_string(), [1.0; 4]);
    }

    /// The textures changed (a texture pack turned on or off, `texpack`):
    /// what `art_changed` makes again, made again with them (the creatures
    /// as they are next applied, `Puppet::textures`; the HUD's layer at the
    /// next `attach_ui`), and nothing said.
    pub fn retexture(&mut self) {
        self.self_model = None;
        self.projectiles.clear();
        self.spells = None;
        self.rings.art_changed();
        self.loading.art_changed();
    }

    /// F9 or the Extended page's Art with no 2002 disc image at hand, in the
    /// world: where to choose it (natively a file dialog is not opened in the
    /// world, `viewer`'s `ask_disc`).
    pub fn no_2002_disc(&mut self) {
        self.add_chat("The 2002 art needs your EverQuest Online Adventures (USA) disc image: choose it with F9 at the title or at character select.".to_string(), [1.0; 4]);
    }

    /// A line the server sent (0x0A7A, 0x0A7B, 0x069E, 0x0758, 0x00CE) for
    /// the chat box, logged; but someone else's shout while Ignore Shouts is
    /// kept is dropped (a server that does not listen to 0x0C01's flag still
    /// sends them), the first said in the log.
    fn server_line(&mut self, text: String, color: [f32; 4]) {
        if !crate::settings::shouts() && crate::chat::is_shout(&text, color, &self.player.name) {
            if !self.shouts_dropped {
                eprintln!("chat: shouts ignored (Ignore Shouts, kept): the server's shouts are not shown");
                self.shouts_dropped = true;
            }
            return;
        }
        eprintln!("chat: {text}");
        self.add_chat(text, color);
    }

    /// A line's speaker, a player's name a click opens a tell to
    /// (`chat::speaker`, Heirloom 3140): not the player's own, nor a creature in
    /// view not a player's of that name (an NPC's say reads as a player's).
    fn speaker_of(&self, text: &str, color: [f32; 4]) -> Option<(u16, u16)> {
        let (a, n) = crate::chat::speaker(text, color)?;
        let wide: Vec<u16> = text.encode_utf16().collect();
        let name = String::from_utf16_lossy(wide.get(a as usize..a as usize + n as usize)?);
        let same = |other: &str| crate::chat::plain_name(other).eq_ignore_ascii_case(&name);
        if same(&self.player.name) || (!self.pet_name.is_empty() && same(&self.pet_name)) {
            return None;
        }
        let creatures = || self.entities.slots.iter().flatten().filter(|e| e.creature.as_ref().is_some_and(|c| same(&c.name)));
        if creatures().any(|e| !a_player(e)) && !creatures().any(a_player) {
            return None;
        }
        Some((a, n))
    }

    /// `VIWndGame::AddText`: a line for the chat box (queued with its time
    /// until the box, which measures with the font, takes it), and for the
    /// plain log shown when there is no HUD.
    fn add_chat(&mut self, text: String, color: [f32; 4]) {
        self.add_chat_to(text, color, false);
    }

    /// `add_chat` for the box the player is looking at, whatever tab its kind
    /// goes to (`WndChat::add_line_here`): the chat mode's word, which answers
    /// a key the player pressed there (Heirloom petition 4282).
    fn add_chat_here(&mut self, text: String, color: [f32; 4]) {
        self.add_chat_to(text, color, true);
    }

    fn add_chat_to(&mut self, text: String, color: [f32; 4], here: bool) {
        if std::env::var_os("EQOA_CHAT_LOG").is_some() {
            eprintln!("chat: {text}");
        }
        // the links of a line the server sent with them: the event before this
        // line's (`Event::ChatLinks`), else none
        let links = match self.next_links.take() {
            Some((n, l)) if n + 1 == self.event_no => l,
            _ => Vec::new(),
        };
        if !links.is_empty() && std::env::var_os("EQOA_CHAT_LOG").is_some() {
            let w: Vec<u16> = text.encode_utf16().collect();
            for l in &links {
                let a = (l.start as usize).min(w.len());
                let b = (a + l.len as usize).min(w.len());
                eprintln!("chat: link {} {:?}", l.id, String::from_utf16_lossy(&w[a..b]));
            }
        }
        let name = self.speaker_of(&text, color);
        self.chat_pending.push((text.clone(), color, self.session.now(), links, name, here));
        self.chat.push_back((text, color));
        while self.chat.len() > 8 {
            self.chat.pop_front();
        }
    }

    /// `Msg005E`: the player died. The death pose, its spells ended, the
    /// cue, back to play (`SetMode(0)`: out of the start menu with the play
    /// camera put back, `set_mode_0`) with autorun, the follow and
    /// auto-attack off, every invitation refused (3), and `ResetCamera`: the
    /// death camera from where the camera is.
    fn msg_005e(&mut self, walker: &mut Walker) {
        if let Some(cs) = walker.sprite.as_mut() {
            cs.set_death(true, false, &walker.anims, &mut self.spell_rand, None);
            self.dead_casters.push(crate::spells::SELF);
        }
        self.set_mode_0(walker);
        self.cues.push(crate::sound::Cue::Named("death", 0.4));
        // m_p2BB40, m_p2BB48: no cast walks the body
        self.cast_window = (0, 0);
        self.autorun = false;
        self.following = false;
        self.auto_attack = false;
        for i in std::mem::take(&mut self.group.invites) {
            self.session.send_msg(0x0624, i.id, 3);
        }
        // Freecam ends (`freecam`): the death camera starts from the
        // game's own view, the camera back on the body
        if crate::freecam::on() || walker.freecam.is_some() {
            walker.end_freecam();
            self.freecam_said();
        }
        // ResetCamera: first person becomes the follow camera (style 2),
        // processed once, so the death camera starts behind the body
        if walker.cam.camera_mode == 0 {
            let rc = self.race_camera();
            crate::camstyle::set_style(&mut walker.cam, 2, rc, &mut walker.scene);
            walker.eye = walker.cam.process(&mut walker.scene);
        }
        // `m_camDir = m_camera.m_dir`: unit, as VICamera::CalcAxes keeps
        // it. The eye's direction is what the camera is handed (`set_camera`:
        // in the orbits the body less the eye, as long as the camera is far),
        // and the death camera's ease reads its y as the pitch's sine: from
        // a follow orbit's eye `1 - y * y` was below 0 and the look NaN until
        // the ease brought y under 1 (the screen garbage, longer the farther
        // the camera), then all but straight down, where the look had been.
        let mut dir = walker.eye.direction;
        dir.normalize();
        let body = walker.cam.walk.phys.smooth_location().to_array();
        self.death = Some(crate::death::DeathCam::new(walker.eye.position.to_array(), dir.to_array(), body));
        self.death_eye = None;
    }

    /// The dump again, Msg000D's end: `ClearPC1B0` (the death camera off,
    /// the body up), then `SetFade(1, 0)` and `SetFade(0, 1)`, the screen
    /// black and back over a second. A warp (0x00B2) does not end a death.
    /// `VIClient::SetSpeed` (0x00F8, Class Mastery's 5 and 6): `m_speed`,
    /// the walk's run speed, and its walk speed 3, or 0 when the run speed
    /// is 0. The walk takes them on its next frame (`control_client`).
    fn set_speed(&mut self, v: f32) {
        self.speed = v;
        self.walk_speed = if F::<Ee>::new(v) == F::ZERO { 0.0 } else { 3.0 };
    }

    fn respawned(&mut self, walker: &mut Walker) {
        if self.death.take().is_some()
            && let Some(cs) = walker.sprite.as_mut()
        {
            cs.dead = false;
            cs.set_locomotion(0, &walker.anims, &mut self.spell_rand);
        }
        self.fade.set(1.0, 0.0);
        self.fade.set(0.0, 1.0);
    }

    /// `GetRaceCamera(GetRace(), ExpansionFlags())`.
    fn race_camera(&self) -> Option<crate::camstyle::RaceCamera> {
        let t = self.race_cams.as_ref()?;
        crate::camstyle::race_camera(t, self.dump.player.race as i32, self.session.expansion & net::session::EXPANSION_FLAGS)
    }

    /// The frame's point light: the personal light 3 above the player
    /// (`SetPersonalLight(int actor, ...)`: the actor's up axis × 3), its
    /// radius stepped (`SetupTimeOfDayLights`) at `hour` under the weather;
    /// none while Personal Light is off (`personal_point`).
    pub fn point_light(&mut self, walker: &Walker, now: i64, hour: f32, weather: Option<&crate::weather::Weather>) -> Option<(glam::Vec3, f32, glam::Vec3)> {
        use vi::fpu::F;
        let p = walker.cam.walk.phys.position;
        self.light.at = vi::vect::Vect3::new(p.x, p.y + F::new(3.0), p.z);
        let (rain, o, out) = weather.map_or((F::ZERO, F::ZERO, F::ONE), |w| (w.atm.intensity, w.atm.overcast_interp(), w.outdoors.intensity));
        personal_point(&mut self.light, now, hour, (rain, out, o), crate::settings::client().personal_light)
    }

    /// The P key in play (`InitCameraStyle`): first person and back.
    pub fn camera_style_key(&mut self, walker: &mut Walker) {
        if self.mode == 0 {
            let rc = self.race_camera();
            self.cam_saved = crate::camstyle::cycle(&mut walker.cam, self.options.follow != 0, rc, &mut walker.scene);
        }
    }

    /// The mouse wheel past the closest zoom, or out of first person (the
    /// client's own: `mouse::Zoom`), in play: into first person as P's
    /// `InitCameraStyle` goes there, saved as it saves, the camera it left
    /// kept in `back`; out to that camera's style, distance and tilt (or,
    /// first person having come by P, P's way out).
    pub fn wheel_style(&mut self, walker: &mut Walker, zoom: crate::mouse::Zoom, back: &mut Option<crate::camstyle::ZoomBack>) {
        use crate::mouse::Zoom;
        if self.mode != 0 || zoom == Zoom::None {
            return;
        }
        let rc = self.race_camera();
        match (zoom, back.take()) {
            (Zoom::In, _) => *back = Some(crate::camstyle::zoom_in(&mut walker.cam, rc, &mut walker.scene)),
            (_, Some(b)) => crate::camstyle::zoom_out(&mut walker.cam, &b, rc, &mut walker.scene),
            (_, None) => {
                self.camera_style_key(walker);
                return;
            }
        }
        self.cam_saved = crate::camstyle::save(&walker.cam);
    }

    /// `Msg0777` in the world: a quiet disconnect (no notice), back to the server
    /// list (`Msg0777Done(2)`, as a logout goes) with the login kept; what the
    /// server sends a Hardcore character's client once it has fallen
    /// (`net::hardcore`). Nothing is sent: the server has let the connection go.
    fn msg_0777(&mut self) {
        let text = match self.hc_fall.as_ref() {
            Some(_) => "Your Hardcore character has fallen. Its journey is over.".to_string(),
            None => "Disconnected.".to_string(),
        };
        eprintln!("play: 0x0777 (Msg0777): {text}");
        #[cfg(target_arch = "wasm32")]
        if !self.booted {
            crate::web::disconnected(&text);
        }
        self.quit = true;
    }

    /// A move into another world that could not be opened (its file
    /// unreadable: entry 1323's WORLD14.ESF in a page): never left on the
    /// loading screen. The server is told the player logs out (0x09B0, so it
    /// ends the session cleanly, the character where the server has it), and
    /// the client goes back to the game's screens saying why: in a page its
    /// login screen again, which builds the world anew.
    pub fn world_change_failed(&mut self, file: &str, why: &str) {
        self.session.send(&net::stream::Writer::op(0x09B0).data);
        self.session.flush();
        let text = format!("The move into {file} failed ({why}). You were logged out where the server has you: log in again.");
        eprintln!("play: {text}");
        #[cfg(target_arch = "wasm32")]
        if !self.booted {
            crate::web::disconnected(&text);
        }
        self.quit = true;
    }

    /// Quit answered yes (`m_p2EC28`, `Process`'s LOGOUT): 0x09B0 to the
    /// server, sent now, then `Disconnect(9, 1)`: in a page its login screen
    /// again, saying word 820 ("Logged out."), as the console goes back to
    /// the server selection word 722 promised; natively the client leaves.
    fn logout(&mut self) {
        self.session.send(&net::stream::Writer::op(0x09B0).data);
        self.session.flush();
        let text = net::session::disconnect_word(9)
            .and_then(|w| self.words.as_ref().map(|t| t.get(w, 0).to_string()))
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "Logged out.".to_string());
        eprintln!("play: logged out: {text}");
        #[cfg(target_arch = "wasm32")]
        if !self.booted {
            crate::web::disconnected(&text);
        }
        self.quit = true;
    }

    /// The jump key (the client's own: the game has no jump; `walker`): on a
    /// server that offered it (go-eqoa-server's `world.jump`, 0x7E28), a jump
    /// asked of the walk, which takes off at its next frame if the client and
    /// the walk allow (`controls::Client::may_jump`, `Walker::ask_jump`). On a
    /// server that never offered it (the reference server's, eqoa.live's) nothing at all.
    /// A froglok (its race in the MemoryDump, 10) jumps twice as high
    /// (`walker::JumpArc::of`).
    pub fn jump_key(&mut self, walker: &mut Walker) {
        // in Freecam the body stands (`freecam`)
        if self.session.jumps && !crate::freecam::on() {
            walker.ask_jump_as(crate::walker::JumpArc::of(self.dump.player.race));
        }
    }

    /// Dead: the walk takes no controls (`UpdateControls` is not run).
    pub fn is_dead(&self) -> bool {
        self.death.is_some()
    }

    /// Play alone on the screen (no window, box or map up, nothing typed
    /// into, no world change under way) and the player alive: where a box of
    /// the client's own may stay (`update`'s question).
    pub fn plain(&mut self) -> bool {
        self.mode == 0 && !self.map.open && !self.keyboard_typing() && !self.is_dead() && self.world_change.is_none()
    }

    /// `plain`, and no fight on: where such a box may come up.
    pub fn quiet(&mut self) -> bool {
        self.plain() && !self.auto_attack && self.self_fighting() != Some(true)
    }

    /// Out of the world as the start menu's Quit leaves it (`logout`): for
    /// the update's restart.
    pub fn log_out(&mut self) {
        if !self.quit {
            self.logout();
        }
    }

    /// `UpdateGame`'s own actor, after `AutoAttackTick`: hidden in first
    /// person (`m_cameraMode` 0) while alive (a death leaves it as it was,
    /// `ResetCamera` having left first person); in the follow camera (2)
    /// hidden while the camera is within 0.8 of the head, `m_targetHeight`
    /// above where the actor last stood (`m_p00088`); shown otherwise; and
    /// hidden whatever the camera while its creature carries npc flag 0x200;
    /// and hidden, as first person hides it, while the manual camera (mode
    /// 38) is all the way in (`ManualTerp` 1).
    fn self_visibility(&mut self, walker: &Walker) {
        let mut d = self.self_at.map_or_else(|| walker.cam.walk.phys.smooth_location(), |(at, _)| v3(at));
        d.y += walker.cam.target_height;
        d -= walker.eye.position;
        let me = self.self_id32();
        let flags = self.entities.slots.iter().flatten().find(|e| Some(e.id) == me).and_then(|e| e.creature.as_ref()).map_or(0, |c| c.npc_flags);
        // Freecam's view (`freecam`, but under the start menu's
        // framing): the body seen from it, whatever the game's camera is
        let freecam = walker.freecam_drawn();
        let manual_in = !freecam && self.mode == 38 && walker.cam.effect.manual_terp == F::ONE;
        let mode = if freecam { 3 } else { walker.cam.camera_mode };
        (self.self_shown, self.cam_inside) = own_actor_shown(self.self_shown, mode, self.death.is_some(), d.magnitude(), flags, manual_in);
        // First Person Body: the body drawn where it fits the eye
        // (`fp_body_eye`), the eye moved to its face (`frame`)
        self.fp_body_eye = None;
        let mut fits = None;
        if self.first_person_body(walker)
            && flags & 0x200 == 0
            && let (Some(face), Some(cs)) = (self.self_puppet.as_ref().and_then(|p| p.fp_body), walker.sprite.as_ref())
        {
            // the body's place, its walk and scale: not its animation's root, so no bob
            let centre = Matrix44::mul(&Matrix44::scale(cs.h.default_scale), &walker.actor());
            let eye = glam::Vec3::from(walker.eye.position.to_array());
            let fwd = walker.actor().to_cols()[2];
            let rise = eye.y - walker.cam.walk.phys.smooth_location().y.0;
            let look = glam::Vec3::from(walker.eye.direction.to_array());
            self.fp_body_eye = fp_body_eye(&centre, face, eye, glam::Vec3::new(fwd[0], fwd[1], fwd[2]), look, rise);
            if self.fp_body_eye.is_some() {
                self.self_shown = true;
            }
            fits = Some(self.fp_body_eye.is_some());
            if fits != self.fp_body_said {
                let at = centre.mul_point(&Vect3::of(face[0], face[1], face[2]));
                let d = glam::Vec3::new(at.x.0, at.y.0, at.z.0) - eye;
                let how = if self.fp_body_eye.is_some() { "the body drawn, the eye at its face" } else { "the game's first person (the body does not fit the eye)" };
                crate::say(&format!("first person body: {how}: the face {:.2} up, {:.2} level from the eye, its height {rise:.2}", d.y, d.with_y(0.0).length()));
            }
        }
        self.fp_body_said = fits;
    }

    /// First Person Body (Extended > Gameplay > Camera, Heirloom ticket
    /// 4021) wanted now: on, in first person (camera mode 0), alive, not
    /// under the manual camera (mode 38) nor Freecam's view (which sees the
    /// body whole from outside). The body is drawn so (`fp_body_geometry`)
    /// where it can be; elsewhere first person is the game's.
    fn first_person_body(&self, walker: &Walker) -> bool {
        crate::settings::client().first_person_body && walker.cam.camera_mode == 0 && self.death.is_none() && self.mode != 38 && !walker.freecam_drawn()
    }

    /// `ToggleP74`: autorun on or off, and the line saying so ("%S: %S",
    /// words 720 and 551 or 552).
    pub fn toggle_autorun(&mut self) {
        // in Freecam the body stands (`freecam`): no autorun begun
        if !self.autorun && crate::freecam::on() {
            return;
        }
        self.autorun = !self.autorun;
        let w = |id: i32| self.words.as_ref().map_or_else(|| format!("(word {id})"), |w| w.get(id, 0).to_string());
        let text = format!("{}: {}", w(720), w(if self.autorun { 551 } else { 552 }));
        self.add_chat(text, [1.0; 4]);
    }

    /// The Freecam key (F2, `binds`) and `/freecam` alone: turned over
    /// (`freecam`).
    pub fn toggle_freecam(&mut self) {
        self.set_freecam(!crate::freecam::on());
    }

    /// Freecam on or off (`freecam`): never on while dead; on, the
    /// walk left standing (autorun and the follow ended) and the key that
    /// leaves it kept for its notice. Said in the chat (`freecam_said`).
    fn set_freecam(&mut self, on: bool) {
        if on && self.is_dead() {
            self.add_chat(crate::freecam::DEAD_LINE.to_string(), FREECAM_WORDS);
            return;
        }
        if on {
            self.autorun = false;
            self.following = false;
            self.freecam_key = freecam_key();
        }
        crate::freecam::set(on);
        self.freecam_said();
    }

    /// `/freecam`'s words (`freecam::command`).
    fn freecam_command(&mut self, rest: &str) {
        use crate::freecam::Command;
        match crate::freecam::command(rest) {
            Command::Toggle => self.toggle_freecam(),
            Command::On => self.set_freecam(true),
            Command::Off => self.set_freecam(false),
            Command::Help => self.add_chat(crate::freecam::HELP.to_string(), FREECAM_WORDS),
        }
    }

    /// A change of Freecam said in the chat, whatever made it (the key,
    /// `/freecam`, a death, a world change, the body moved out of the
    /// camera's reach): as it comes on, how to leave it; as it goes, the
    /// camera back.
    fn freecam_said(&mut self) {
        let on = crate::freecam::on();
        if on == std::mem::replace(&mut self.freecam_seen, on) {
            return;
        }
        let line = if on { crate::freecam::on_line(self.freecam_key.as_deref()) } else { crate::freecam::OFF_LINE.to_string() };
        self.add_chat(line, FREECAM_WORDS);
    }

    /// `ToggleFollow` (`/follow`, the quick command): on, the target when it
    /// is another of the group's members (or another player in the scene,
    /// where the server allows it: `player_in_scene`), else word 1195 ("You
    /// must target a group member to follow.") and off; on, off.
    /// `UpdateControls` steers it.
    fn toggle_follow(&mut self) {
        // in Freecam the body stands (`freecam`): no follow begun
        if !self.following && crate::freecam::on() {
            return;
        }
        self.following = !self.following;
        if self.following {
            let target = self.target;
            if Some(target) != self.self_id32() && (self.group_member(target) || self.player_in_scene(target)) {
                self.follow_id = target;
            } else {
                self.show_word(1195);
                self.following = false;
            }
        }
    }

    /// Whether `id` is one of the player's group (`ToggleFollow`'s test).
    fn group_member(&self, id: u32) -> bool {
        self.group.members[..self.group.count()].iter().any(|m| m.id == id)
    }

    /// Whether `id` is another player's character in the scene: a creature
    /// whose plate says player (`p256` 2, as `InviteEntity` asks), not an
    /// NPC, a pet or a merc. Any such may be followed, in a group or not (the
    /// owner, 2026-11-11: "any player can follow any player"; CLIENT's
    /// `ToggleFollow` takes group members only, word 1195 else), except on a
    /// server that says group members only (`qol::FOLLOW_GROUP_ONLY`, the Live
    /// shard's; Live petition 5400, Innoruuk: "Auto follow currently allowing
    /// to auto follow people not in group"; the owner 2026-11-21: group only on
    /// Live), where this is never true.
    fn player_in_scene(&self, id: u32) -> bool {
        !crate::settings::qol::off(crate::settings::qol::FOLLOW_GROUP_ONLY)
            && self.entities.slots.iter().flatten().any(|e| e.id == id && e.creature.as_ref().is_some_and(|c| c.p256 == 2))
    }

    /// What `UpdateControls` changed (`Walker::frame_with`): autorun off
    /// (`ToggleP74`, its line), the follow ended.
    pub fn controls_changed(&mut self, c: crate::controls::Changed) {
        if c.autorun {
            self.toggle_autorun();
        }
        if c.follow {
            self.following = false;
        }
    }

    /// `ClearTarget` (triangle in play): the target let go; nothing is sent.
    pub fn clear_target(&mut self) {
        self.target_info = None;
        self.target = u32::MAX;
    }

    /// `UpdateControls`' opening: the pad lost (its mode from 1 to 0) says
    /// so in red (word 1805) and stops the auto-attack and the autorun.
    pub fn pad_mode(&mut self, mode: i32) {
        if mode == 0 && self.pad_mode == 1 {
            self.warn(1805);
            self.auto_attack = false;
            if self.autorun {
                self.toggle_autorun();
            }
        }
        self.pad_mode = mode;
    }

    /// Whether a pointer may look round: in play (no window up) and with the
    /// camera free (the start menu's framing takes it, `m_p06DC4`).
    pub fn look_free(&self) -> bool {
        self.mode == 0 && self.locks.1 && !self.map.open
    }

    /// The one followed as `UpdateControls` finds it (`control_client`):
    /// still in the group, or a player, and in the scene (`FindEntity`), with
    /// an actor (`member_at`), as the player is (`self_at`); one gone from
    /// view or the zone is lost.
    fn follow_found(&self, member_at: Option<[f32; 3]>, self_at: Option<[f32; 3]>) -> crate::controls::Follow {
        if !self.following {
            return crate::controls::Follow::Off;
        }
        let (id, me) = (self.follow_id, self.self_id32());
        let member = (self.group_member(id) && self.entities.slots.iter().flatten().any(|e| e.id == id)) || self.player_in_scene(id);
        match (member && id != u32::MAX && Some(id) != me).then(|| member_at.zip(self_at)).flatten() {
            Some((member_at, self_at)) => crate::controls::Follow::At(member_at, self_at),
            None => crate::controls::Follow::Lost,
        }
    }

    /// The follow (`follow_found`) at a console frame `back_ms` before this
    /// frame's (`Walker::frames_behind`: a frame that came late, a hidden
    /// page's or a busy machine's), the player where the walk now stands
    /// (`self_at`): the one followed where its actor was then, extrapolated
    /// to that time as each frame extrapolates it (`VIClient::Extrapolate`)
    /// from what the last frame had heard, so each console frame's steering
    /// sees the member move on as it went.
    pub fn follow_back(&self, back_ms: i64, self_at: [f32; 3]) -> crate::controls::Follow {
        let at = self.session.now().wrapping_sub(back_ms.clamp(0, u32::MAX as i64) as u32);
        let member_at = self.entities.slots.iter().flatten().find(|e| e.id == self.follow_id).filter(|e| self.in_scene(e)).map(|e| {
            let mut e = e.clone();
            e.extrapolate(at, UPDATE_RATE);
            e.actor_pos
        });
        self.follow_found(member_at, Some(self_at))
    }

    /// What `UpdateControls` reads of the client this frame.
    pub fn control_client(&self) -> crate::controls::Client {
        let now = self.session.now();
        let me = self.self_id32();
        let target = if self.target != u32::MAX && Some(self.target) != me {
            self.actor_pos(self.target).zip(self.self_at.map(|s| s.0))
        } else {
            None
        };
        let (a, b) = self.cast_window;
        // the one followed, as UpdateControls finds it: still in the group,
        // or a player, and in the scene (`FindEntity`), with an actor, as the
        // player is; one gone from view or the zone is lost
        let follow = self.follow_found(self.actor_pos(self.follow_id), self.self_at.map(|s| s.0));
        crate::controls::Client {
            follow,
            // UpdateGame: `m_speed`, 1.05 times it while following
            run_speed: if self.following { (F::<Ee>::new(self.speed) * F::new(1.05)).0 } else { self.speed },
            walk_speed: self.walk_speed,
            has_chat: matches!(self.mode, 2 | 28 | 29 | 30 | 33),
            inverted: self.options.inverted != 0,
            auto_attack: self.auto_attack,
            swung: now.wrapping_sub(self.swung) < 1000,
            target,
            autorun: self.autorun,
            casting: casting((a, b), self.session.timer()),
            // the window's (`mode_locks`) and the client's other holds (the
            // start menu's framing, the manual camera, a server's search)
            move_ok: self.locks.0 && mode_locks(self.mode).0 && self.ride.is_none(),
            look_ok: self.locks.1 && mode_locks(self.mode).1,
            rooted: self.rooted,
            // IsTimedOut (8 s with nothing arriving) is not applied:
            // go-eqoa-server sends nothing while nothing changes, so it would
            // stop a player standing still (the reference server capture's longest
            // silence is 2.6 s)
            timed_out: false,
            // the keyboard's held axes: the viewer's (`game_keys`)
            keys: [0.0; 8],
            // the mouse steering the body: the viewer's (`Mouse::steer`)
            steer: false,
            // the view the walk keeps: the viewer's (`Mouse::walk_view`)
            walk_view: None,
            // the two buttons' run turned off the view: the viewer's
            // (`Mouse::lean`)
            lean: 0.0,
            // `IsModal`: the manual camera
            modal: self.mode == 38,
            // the server's word (`Session::flying`, `walker`)
            // and a ride's (`ride`): held on the deck, no fall between frames
            flying: self.session.flying || self.ride.is_some(),
            noclip: self.session.noclip,
            // the server's offer (`Session::jumps`), and a report standing sent
            // since its last move (none while one is not done)
            jumps: self.session.jumps,
            stood_sent: self.stood_sent && self.arrival.is_empty(),
            // a frame of the game's: the walker's (`frame_with`)
            step: true,
        }
    }

    /// `SetKey`'s part for a window that has the keys: the editor, the NPC,
    /// bank, support and mail windows, the start menu and what it opened,
    /// the chat box's history, a dialog. False in play (mode 0), where
    /// `VIWndGame` takes them.
    fn window_key(&mut self, key: i32, down: bool) -> bool {
        // the buff window while it has the d-pad (`buffwnd`)
        if self.buff_key(key, down) {
            return true;
        }
        // the map, while it is up, over everything (`map.rs`)
        if self.map.key(key, down) {
            return true;
        }
        // a server's player search, while it is up: every key (S2 puts its
        // handler in `VIWndGame`'s and the HUD's menus' `OnKeyDown`)
        if self.search.open {
            self.search_key(key, down);
            return true;
        }
        if self.mode == 30 {
            self.quick.key(key, down);
            return true;
        }
        if self.mode == 2 {
            self.edit_key(key, down);
            return true;
        }
        if self.bank_owns() {
            self.bank_key(key, down);
            return true;
        }
        if self.npcw_owns() {
            self.npcw_key(key, down);
            return true;
        }
        if self.duel_owns() {
            self.duel_key(key, down);
            return true;
        }
        if self.support_owns() {
            self.support_key(key, down);
            return true;
        }
        if self.fishing_owns() {
            self.fishing_key(key, down);
            return true;
        }
        if self.admin_owns() {
            self.admin_key(key, down);
            return true;
        }
        if self.mail_owns() {
            self.mail_key(key, down);
            return true;
        }
        if self.lfg_owns() {
            self.lfg_key(key, down);
            return true;
        }
        if self.record_owns() {
            self.record_key(key, down);
            return true;
        }
        if self.bestiary_owns() {
            self.bestiary_key(key, down);
            return true;
        }
        if self.merc_win_owns() {
            self.merc_win_key(key, down);
            return true;
        }
        if self.dyepick_owns() {
            self.dyepick_key(key, down);
            return true;
        }
        if self.start.is_some() {
            match self.mode {
                13 => self.start_key(key, down),
                5 => self.book_key(key, down),
                35 => self.who_key(key, down),
                _ if self.char_window() => self.char_key(key, down),
                _ if self.panel_up() => self.panel_key(key, down),
                _ => return self.other_window_key(key, down),
            }
            return true;
        }
        self.other_window_key(key, down)
    }

    /// The chat box's history (mode 33) and the dialogs: any mode but play.
    fn other_window_key(&mut self, key: i32, down: bool) -> bool {
        use crate::dialog::Key as D;
        if self.mode == 33 {
            self.chat_scroll_key(key, down);
            return true;
        }
        // play, and the manual camera (the game window's own keys)
        if self.mode == 0 || self.mode == 38 {
            return false;
        }
        let k = match key {
            138 => Some(D::Up),
            139 => Some(D::Down),
            136 => Some(D::Left),
            137 => Some(D::Right),
            134 => Some(D::Enter),
            132 => Some(D::Escape),
            _ => None,
        };
        if down && let Some(k) = k {
            self.dialog_key(k);
        }
        // a key's release still stops the attack (`OnKeyUp` 134)
        if !down && key == 134 {
            self.attack_release();
        }
        true
    }

    /// Keys for the window up from a pointer (`point`, `window_wheel`), one
    /// a frame: each held until the HUD's next frame has taken it, as a
    /// pad's press is (the windows' `KeyFlash` acts on a key still down
    /// when it draws), then let go (`pump_keys`). `pointer::MOVED` is the
    /// move's sound, at once.
    fn press(&mut self, keys: &[i32]) {
        for &k in keys {
            if k == crate::pointer::MOVED {
                self.cues.push(crate::sound::Cue::Ui(11));
            } else {
                self.key_queue.push_back(k);
            }
        }
        if self.held.is_none() {
            self.pump_keys();
        }
    }

    /// After a HUD frame: the pointer's key held through it let go, and the
    /// next one pressed.
    fn pump_keys(&mut self) {
        if let Some(k) = self.held.take() {
            self.window_key(k, false);
        }
        if let Some(k) = self.key_queue.pop_front() {
            self.window_key(k, true);
            self.held = Some(k);
        }
    }

    /// `VIClient::SetKey` for the pad's keys (128 + a `VIConsolePad` field,
    /// `PadKeys`'): to the window that has the keys (the editor, the NPC,
    /// bank, support and mail windows, the start menu and what it opened,
    /// a dialog), else, in play, `VIWndGame::OnKeyDown`/`OnKeyUp` and the
    /// HUD's quick menus. The camera's style and the target's cycle need the
    /// walker and the window's shape.
    pub fn set_key(&mut self, key: i32, down: bool, walker: &mut Walker, aspect: f32) {
        use crate::hudmenu::Key as H;
        // S2's record of a pad key (its hook in SetKey, past the dead test)
        if !self.is_dead() {
            self.presses.key(key, down, self.session.timer() as u32, crate::input::from_device());
        }
        self.keyboard = false;
        self.touched = false;
        if self.typing.is_some() || self.window_key(key, down) {
            return;
        }
        // dead with a loot roll's or the ready check's strip up: their keys
        // alone (`raidplay::dead_key`)
        if self.dead_key(key, down) {
            return;
        }
        // a macro gem held (`macrogems`): △ or Escape (START's) lets it go,
        // one picked up back to its slot
        if down && matches!(key, 132 | 144) && matches!(self.mode, 0 | 38) && self.macro_let_go(true) {
            return;
        }
        // ○ held a second on a bar's ability turns its auto (`autoplay`)
        if key == 135 {
            self.auto_use_held(down);
        }
        if !down {
            match key {
                134 => self.attack_release(),
                133 => self.info_let_go(),
                // L1, R1: the manual camera ended, or the hold given up
                140 | 142 => self.target_key_up(walker),
                _ => {}
            }
            return;
        }
        // The manual camera (mode 38): the HUD's quick menu has the keys, as
        // in play (`UpdateMode`), its up, down and use; left and right light
        // it and switch nothing (`Interact` and `Attack` are play's alone);
        // R3 ends it and opens the chat line. Every other key of the game
        // window's is play's (mode 0) and does nothing here.
        if self.mode == 38 {
            match key {
                136 => self.hud_key(H::Left),
                137 => self.hud_key(H::Right),
                138 => self.hud_key(H::Up),
                139 => self.hud_key(H::Down),
                135 => self.hud_key(H::Use),
                147 => {
                    self.reset_view(walker);
                    self.open_chat_line();
                }
                _ => {}
            }
            return;
        }
        match key {
            144 if crate::settings::pc_mode() => self.open_options(),
            144 => self.open_start_menu(true),
            145 => self.camera_style_key(walker),
            134 => self.attack_press(),
            133 => self.interact_with_target(),
            // △: the newest item link's window closed first (`itemlink`)
            132 => {
                if !self.close_link_window() {
                    self.clear_target();
                }
            }
            140 | 142 => self.target_key(key == 140, walker, aspect),
            136 => self.hud_key(H::Left),
            137 => self.hud_key(H::Right),
            138 => self.hud_key(H::Up),
            139 => self.hud_key(H::Down),
            135 => self.hud_key(H::Use),
            // R3: the chat line, the edit box with the channel's title
            147 => self.open_chat_line(),
            146 => self.toggle_autorun(),
            // R2 held: the chat box's history (mode 33), movement and the
            // camera allowed (`SetP06DC0(1, 1)`)
            143 => self.chat_history_key(key, down),
            // L2: the quick-chat menus (mode 30, `VIWndMenu4`)
            141 => self.open_quick_chat(),
            _ => {}
        }
    }

    /// The dump's abilities, by id, and its token; its quests; its quick-chat
    /// sets (`LoadTextSets`).
    fn take_abilities(&mut self) {
        self.quick.load(&self.dump.text_sets);
        // the account's menus given at the next frame (Same Shortcuts, ticket 1987)
        self.shortcuts = (true, false);
        self.abilities = self.dump.abilities.iter().map(|a| (a.id, a.clone())).collect();
        self.ability_token = self.dump.p2bb60;
        // the dump's crafting token and slots (SetP78C0, ReadSlots)
        self.craft.token = self.dump.craft_p78c0;
        self.craft.slots = self.dump.craft_slots;
        // the dump's quests (m_questCount, m_questTitle) and their stamp
        // ReadState: the MemoryDump's Class Mastery
        self.cm.m = self.dump.mastery.clone();
        let untracked = std::mem::take(&mut self.quests.untracked);
        self.quests = crate::questlog::Quests { titles: self.dump.quests.iter().map(|q| crate::ui::wide(q)).collect(), untracked, stamp: self.dump.p2bb0c };
    }

    /// A word with a name in its `%s` to the chat log.
    fn show_word_name(&mut self, id: i32, name: &str) {
        let fmt = self.words.as_ref().map_or_else(|| format!("(word {id}) %s"), |w| w.get(id, 0).to_string());
        self.add_chat(fmt.replacen("%s", name, 1).replacen("%S", name, 1), [1.0; 4]);
    }

    /// `VIWndGame::ShowInvite`: word 636 with the name, as a Yes/No prompt
    /// whose answer is 0x7020000.
    fn show_invite(&mut self, name: &str) {
        let fmt = self.words.as_ref().map_or_else(|| "%s".to_string(), |w| w.get(636, 0).to_string());
        let text = crate::ui::wide(&fmt.replacen("%s", name, 1).replacen("%S", name, 1));
        let now = self.session.now() as i64;
        self.mbox.prompt(&text, 1, 0, 0x7020000, now);
        self.mode = 14;
    }

    /// `Msg00D3`: a summons (word 610) or a resurrection (611) offered by
    /// `name`, put up as `VIWndGame::Prompt(text, 1, 2, 0)` puts it, over
    /// whatever was open (`SetMode(0)`); the answer is 0x00D4
    /// (`dialog_key`). The space's buffer holds only its terminator, so the
    /// name runs into the word, as on the console.
    fn summon_prompt(&mut self, name: &str, kind: u8) {
        if self.mode == 13 {
            self.close_start_menu(0);
        }
        let word = if kind == 0 { 610 } else { 611 };
        let mut text = crate::ui::wide(name);
        text.extend(self.words.as_ref().map_or_else(Vec::new, |w| crate::ui::wide(w.get(word, 0))));
        // text[128]
        text.truncate(127);
        let now = self.session.now() as i64;
        self.mbox.prompt(&text, 1, 2, 0, now);
        self.mode = 14;
    }

    /// `LeaveGroup`/`DisbandGroup`'s and 0x069A's common tail: out of the
    /// group, and plain text back to say if it went to the group
    /// (`GroupChanged(0)`).
    fn left_group(&mut self) {
        self.group.clear();
        if self.channel == 2 {
            self.group_changed(0);
        }
    }

    /// `GroupChanged`: the channel plain text goes to (0x000E), and its word
    /// ("Chat Mode: Shout.") in the box the player is looking at
    /// (`add_chat_here`): R2 Channel Switch steps it with R2 held, whose view
    /// kept a routed line out of sight until R2 was let go, and the word, a
    /// "Name: words" line to `chat::kind_of`, went to Say's tab with tabs on
    /// (Heirloom petition 4282).
    fn group_changed(&mut self, state: u8) {
        self.channel = state;
        self.session.send_op_byte(0x000E, state);
        if state <= 4 {
            let text = self.word_text(595 + state as i32);
            self.add_chat_here(text, [1.0; 4]);
        }
    }

    /// R2 Channel Switch's step (`dir` -1 back, 1 on): the next channel plain
    /// text may go to, in the quick chat's order, Say, Group (in a group of
    /// two or more), Shout, Guild (in a guild), round; set as the quick
    /// chat's entries set it (0x000E, its "Chat Mode" word in the box).
    fn chat_channel_step(&mut self, dir: i32) {
        let mut ways = vec![0u8];
        if self.group.in_group && self.group.count() >= 2 {
            ways.push(2);
        }
        ways.push(3);
        if crate::guild::Cmds::can_member(&self.guild) == 0 {
            ways.push(4);
        }
        let n = ways.len() as i32;
        let i = match ways.iter().position(|&c| c == self.channel) {
            Some(i) => (i as i32 + dir).rem_euclid(n),
            None if dir > 0 => 0,
            None => n - 1,
        };
        self.cues.push(crate::sound::Cue::Ui(11));
        self.group_changed(ways[i as usize]);
    }

    /// `Reset`: every other invitation refused (0x0624, 2).
    fn refuse_invites(&mut self) {
        for i in std::mem::take(&mut self.group.invites) {
            self.session.send_msg(0x0624, i.id, 2);
        }
    }

    /// `AcceptInvite`: the first invitation, word 622, 0x0622; in the group,
    /// not leading it, the others refused.
    fn accept_invite(&mut self) {
        let Some(i) = self.group.invites.first().cloned() else {
            self.show_word(624);
            return;
        };
        self.show_word_name(622, &i.name);
        self.group.drop_invites(i.id);
        self.session.send_op_int(0x0622, i.id);
        self.group.in_group = true;
        self.group.leader = false;
        self.refuse_invites();
    }

    /// `DeclineInvite`: the first invitation, word 623, 0x0624 with 1.
    fn decline_invite(&mut self) {
        let Some(i) = self.group.invites.first().cloned() else {
            self.show_word(624);
            return;
        };
        self.show_word_name(623, &i.name);
        self.group.drop_invites(i.id);
        self.session.send_msg(0x0624, i.id, 1);
    }

    /// `VIClient::m_worldId`: the world the client is in now, which
    /// `UpdateLocation`'s `ZoneName` and the compass's group patches read. A
    /// teleport into another world (`Msg00B2`) sets it and the next dump
    /// does; the dump kept from the login does not (F3 20261023-053742: in
    /// Rathe the start menu named Tunaria's Anu Village).
    pub(crate) fn world_id(&self) -> i32 {
        self.player.world as i32
    }

    /// What the start menu's stats column and `UpdateLocation` read.
    fn start_view(&self, walker: &Walker) -> (crate::startmenu::Stats, crate::startmenu::Location) {
        let st = crate::startmenu::Stats {
            name: self.dump.player.name.clone(),
            class: self.dump.player.class as i32,
            level: self.dump.player.level as i32,
            hp: self.stats.stat[7],
            max_hp: self.stats.stat[8],
            power: self.stats.stat[9],
            max_power: self.stats.stat[10],
            ac: self.stats.stat[14],
            tunar: self.dump.player.p34 as i32,
            effects: (0..self.effects.count.max(0) as usize).map(|i| self.effects.name[i].clone()).collect(),
            expansion: net::session::EXPANSION_FLAGS,
        };
        let g = walker.scene.grid.as_ref();
        let p = walker.cam.walk.committed.position;
        let world = self.world_id();
        let loc = crate::startmenu::Location {
            world,
            pos: [p.x.0, p.y.0, p.z.0],
            cols: g.map_or(1, |g| g.cols),
            rows: g.map_or(1, |g| g.rows),
            cell: g.map_or(1.0, |g| g.cell_size.0),
            origin: g.map_or([0.0; 3], |g| [g.origin.x.0, g.origin.y.0, g.origin.z.0]),
            bounds: self.start.as_ref().and_then(|s| s.bounds.get(world as usize).copied().flatten()),
        };
        (st, loc)
    }

    /// `OpenStartMenu(a)` (done with the next HUD frame): `SetMode(0)` first
    /// (out of a start menu already up by `CloseStartMenu(0)`, its play camera
    /// put back before the character is framed again, so a framing is never
    /// what is saved to put back), the table for the bank and expansion, mode
    /// 13, auto-attack off, the main menu shown and the item menu down
    /// (`ShowMain`; `a` resets it), and the character framed
    /// (`ApplyRaceCamera`, `start_menu_camera`).
    pub fn open_start_menu(&mut self, reset: bool) {
        // The arena can finish building after the server's duel feature word.
        self.duel_menu();
        if self.start.is_some() {
            if self.mode == 13 {
                self.close_start_menu(0);
            }
            self.start_open = Some(reset);
            self.mode = 13;
            self.auto_attack = false;
            self.items.visible = false;
            self.race_frame_due.push(true);
        }
    }

    /// A key for the start menu (the game's codes, `startmenu::keys`), down
    /// or up, handled with the next HUD frame.
    pub fn start_key(&mut self, key: i32, down: bool) {
        self.start_keys.push((key, down));
    }

    /// `UseItem(i, b)`: 0x003E (62) with the item's inventory id, the target
    /// and `b`.
    fn use_item(&mut self, i: i32, b: u8) {
        let Some(it) = self.dump.inventory.items.get(i.max(0) as usize).filter(|_| i >= 0) else { return };
        let mut w = net::stream::Writer::op(62);
        w.u32(it.inv_index).u32(self.target).u8(b);
        self.session.send(&w.data);
    }

    /// The inventory's first item called `name` used as the item menu's Use or
    /// Equip uses it (`use_item`, 0x003E with 0); false when none is so named.
    /// A playshot's `EQOA_USE`.
    pub fn use_item_named(&mut self, name: &str) -> bool {
        let Some(i) = self.dump.inventory.items.iter().position(|it| it.item.name.eq_ignore_ascii_case(name)) else { return false };
        self.use_item(i as i32, 0);
        true
    }

    /// What the item menu asked for: `UseItemOn` (0x003C, one at a time),
    /// `SwapItems` (61), `RequestQuickSlot` (`SendMsg(10, ...)`).
    fn item_outs(&mut self, outs: Vec<crate::itemmenu::ItemOut>) {
        use crate::itemmenu::ItemOut;
        let id = |p: &Play, i: i32| p.dump.inventory.items.get(i.max(0) as usize).filter(|_| i >= 0).map(|it| it.inv_index);
        for o in outs {
            match o {
                ItemOut::UseItem(i, b) => self.use_item(i, b),
                ItemOut::UseItemOn(i, n) => {
                    if let (false, Some(slot)) = (self.waiting, id(self, i)) {
                        self.waiting = true;
                        let mut w = net::stream::Writer::op(0x3C);
                        w.u32(slot).u32(n as u32);
                        self.session.send(&w.data);
                    }
                }
                ItemOut::Swap(a, b) => {
                    if let (Some(a), Some(b)) = (id(self, a), id(self, b)) {
                        let mut w = net::stream::Writer::op(61);
                        w.u32(a).u32(b);
                        self.session.send(&w.data);
                    }
                }
                ItemOut::QuickSlot(i, pos) => {
                    let slots = crate::itemquickbar::SLOTS;
                    if let Some(item) = self.dump.inventory.items.get(i as usize) {
                        if (pos as usize) < slots {
                            self.session.send_msg(10, item.inv_index, pos as u8);
                        } else if self.second_item_bar_shown() {
                            self.item_quickbar.assign(pos as usize - slots, item, self.gear.on);
                        }
                    }
                }
                // the live client's RequestGearSet: 0x0021, sets 0-3
                ItemOut::GearSet(set, name) => {
                    if (0..crate::gear::SETS as i32).contains(&set) {
                        eprintln!("play: weapon set {set} prepared as {name:?} (0x0021)");
                        let mut w = net::stream::Writer::op(0x0021);
                        w.u8(set as u8).wide(&name);
                        self.session.send(&w.data);
                    }
                }
                // Link Item (`itemlink`)
                ItemOut::Link(i) => {
                    self.link_item(0, i);
                }
                // Hide Look / Show Look (`hidelook`): the worn item's slot
                ItemOut::HideLook(i, hide) => {
                    if let Some(it) = self.dump.inventory.items.get(i.max(0) as usize).filter(|_| i >= 0) {
                        let slot = i32::try_from(it.equip_slot).unwrap_or(-1);
                        eprintln!("play: {} look of {:?} (equip slot {slot})", if hide { "hide the" } else { "show the" }, it.item.name);
                        self.session.hide_look(slot, hide);
                    }
                }
                ItemOut::Back => {}
                // Give to Merc (`mercwnd::with_give`, `mercplay`)
                ItemOut::Custom(crate::mercwnd::MSG_GIVE, i) => self.merc_give(i),
                ItemOut::Custom(..) => {}
            }
        }
    }

    /// `CloseStartMenu(mode)`: the play camera put back
    /// (`ApplyDefaultCamera`, `start_menu_camera`), `mode`, and the menu down
    /// (an open not shown yet is not shown: the game's is shown at once).
    fn close_start_menu(&mut self, mode: i32) {
        self.race_frame_due.push(false);
        self.mode = mode;
        self.start_open = None;
        if let Some(s) = self.start.as_mut() {
            s.menu.visible = false;
        }
    }

    /// `VIWndGame::SetMode(0)`, for the one window this client keeps apart
    /// from the mode: the start menu (its inventory in it) draws and takes
    /// keys while it is visible, whatever the mode, so it is closed as
    /// `SetMode(0)` closes it (`CloseStartMenu(0)`); every other window runs
    /// in its own mode only and goes with the mode put to 0.
    fn set_mode_zero(&mut self) {
        if self.mode == 13 || self.start.as_ref().is_some_and(|s| s.menu.visible) {
            self.close_start_menu(0);
        } else {
            self.mode = 0;
        }
    }

    /// `Msg000D` in play (a respawn, a server's restart resumed where the
    /// player stands): `m_wndGame->SetMode(1)` closes every window, the
    /// quick-chat menus (`m_menu4`) among them, and play has the keys. This
    /// client closed the others with the mode (`set_mode_0`) but kept the
    /// quick-chat menus open where they stood, their branch and its pressed
    /// direction: a press after the dump went on where the menus were left,
    /// and a pet's Passive was sent where the player meant the root's choice
    /// (petition 2618, at a server's keep restart). The menus closed here,
    /// the keys they held dropped, as a pointer's hold on one of them.
    fn windows_closed_by_dump(&mut self) {
        self.set_mode_zero();
        self.quick.close();
        self.quick_held = None;
    }

    /// What the start menu asked of the camera since it was last looked at,
    /// done in the order asked (`race_frame_due`), as the game does each at
    /// once: `ApplyRaceCamera` (the camera saved, then the character framed
    /// in orbit mode 1 by the race's record, the walk and the camera held)
    /// and `ApplyDefaultCamera` (the camera saved put back, both let go). So
    /// every OpenStartMenu frames (a return from the spell book or the
    /// trainer too) and every CloseStartMenu restores, an entry's window
    /// included (its message closes the menu first), the windows opened from
    /// it drawn over the play camera; a menu opened and closed between two
    /// frames leaves the camera as it was. A preset is applied only once one
    /// was saved (no race table, none).
    fn start_menu_camera<S: vi::scene::Scene<Ee>>(&mut self, cam: &mut WalkCamera<Ee>, scene: &mut S) {
        let rc = self.race_camera();
        for frame in std::mem::take(&mut self.race_frame_due) {
            if frame {
                if let Some(p) = crate::camstyle::apply_race(cam, rc, scene) {
                    self.cam_preset = p;
                    self.race_framed = true;
                    self.locks = (false, false);
                }
            } else if self.race_framed {
                crate::camstyle::apply(cam, &self.cam_preset);
                self.locks = (true, true);
            }
        }
    }

    /// `VIWndGame::SetMode(0)` as a message calls it over whatever is up (a
    /// server's move, a death): back to play, the windows going with the
    /// mode, and out of the start menu (13) by `CloseStartMenu(0)`, whose
    /// `ApplyDefaultCamera` puts the play camera back now, before the message
    /// moves the camera itself (`Respawn`: behind the player at the
    /// arrival); then `UpdateMode`'s play: the walk and the camera let go.
    /// With the mode set to 0 alone, the menu stayed drawn over play taking
    /// no keys, the character framed (orbit mode 1) and the walk held, and
    /// Start then saved that framing as the camera to put back: closed, the
    /// camera orbited on its own round a player who walked and turned under
    /// it (F3 20261028-021802, a coach taken with the inventory up).
    fn set_mode_0(&mut self, walker: &mut Walker) {
        if self.mode == 13 {
            self.close_start_menu(0);
        }
        self.start_menu_camera(&mut walker.cam, &mut walker.scene);
        self.mode = 0;
        self.locks = (true, true);
    }

    /// The start menu's waiting work, with the raster: the open, then each
    /// key to the focused menu; 260 from it closes it, 261 is
    /// `VIWndGame::OnMessage`'s mode-13 path.
    fn run_start_menu(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster, loc: &crate::startmenu::Location) -> Vec<(u32, i32)> {
        let now = self.session.now() as i64;
        let expansion = self.session.expansion;
        // OpenStartMenu: the bank's tables when the bank has the auction
        // (GetBank()->GetP78CC()); the live client's feature word's bit 0x01
        // when a server sends one (`live`)
        let bank_tables = crate::live::features().auction(self.dump.bank.p78cc);
        // and its first entry, TEST, while the GM's channel is enabled
        let test = self.admin.part.test_entry();
        // Give to Merc on the items not worn while the merc's windows are offered (`mercwnd`)
        let give_on = self.merc_give_on();
        let second_item_slots = self.second_item_slots();
        let mut actions = Vec::new();
        let Some(s) = self.start.as_mut() else { return actions };
        let attack_words = s.attack_words.clone();
        // UpdateQuickBars' item menus, every frame
        let inv = &self.dump.inventory;
        let pl = &self.dump.player;
        let flags = net::session::EXPANSION_FLAGS;
        // each tab holds the definition's 40, or every record of a pack past
        // them (`inventory::pack_cap`)
        let counts = s.item_counts.map(|c| c.max(crate::inventory::pack_cap() as i32));
        // Link Item in every item's popup where links are made (`itemlink`)
        let link = crate::settings::item_links() && self.session.item_links_offer;
        let built = crate::itemmenu::build_linked(
            inv,
            counts,
            &|k| crate::inventory::item_icon(&inv.items[k], flags) as i32,
            &|k| crate::inventory::can_use(&inv.items[k], pl.class, pl.race, pl.level),
            link,
        );
        // Hide Look / Show Look on a worn item where the server offers it (`hidelook`)
        let built = crate::mercwnd::with_give(built, inv, give_on);
        self.items.set_built(crate::hidelook::with_rows(built, inv, &self.session.hide_look));
        self.items.set_gear(self.gear.view(inv, &vui.words, vui.language));
        self.items.set_second_item_slots(second_item_slots, inv);
        // Compare Gear's (`compare`): who would wear it
        self.items.set_player(pl.class, pl.race, pl.level);
        let info = crate::infotext::Info {
            words: &vui.words,
            inv,
            hp: [self.stats.stat[7], self.stats.stat[8], self.stats.stat[9], self.stats.stat[10]],
            base: &self.stats.base,
            class: pl.class,
            level: pl.level,
            attack_words: &attack_words,
        };
        let mut outs = Vec::new();
        if let Some(reset) = self.start_open.take() {
            s.pick_test(bank_tables, expansion, test);
            liveplay::group_menu(&mut s.menus);
            s.menu.visible = true;
            // ShowMain: the items put away (m_items->SetVisible(false)), so
            // an inventory the menu was closed over never opens with it
            self.items.visible = false;
            s.menu.show_main(vui, r, reset, now, loc);
        }
        let mut cues = Vec::new();
        for (key, down) in std::mem::take(&mut self.start_keys) {
            if !s.menu.visible {
                continue;
            }
            if self.items.visible {
                let mut o = Vec::new();
                self.items.key(vui, r, key, down, inv, &info, self.waiting, &mut cues, &mut o);
                if o.contains(&crate::itemmenu::ItemOut::Back) {
                    // VIWndStartMenu::OnMessage 260 from the items: ShowMain(0)
                    self.items.visible = false;
                    s.menu.show_main(vui, r, false, now, loc);
                }
                outs.extend(o);
                continue;
            }
            match s.menu.key(vui, r, &s.menus, key, down, now, loc, &mut cues) {
                crate::startmenu::Up::Items => {
                    // ShowItems
                    self.items.open(vui, r);
                    self.waiting = false;
                }
                crate::startmenu::Up::Back => {
                    s.menu.visible = false;
                    actions.push((0, 0));
                }
                crate::startmenu::Up::Action(msg, id) => {
                    s.menu.visible = false;
                    actions.push((msg, id));
                }
                _ => {}
            }
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        self.item_outs(outs);
        actions
    }

    /// A key for the spell book (the game's codes), down or up.
    pub fn book_key(&mut self, key: i32, down: bool) {
        self.book_keys.push((key, down));
    }

    /// What the spell book asked for.
    fn book_actions(&mut self, out: Vec<crate::spellbook::Out>) {
        use crate::spellbook::Out;
        for o in out {
            match o {
                Out::Sound(n) => self.cues.push(crate::sound::Cue::Ui(n)),
                Out::Send0033(index, slot) => {
                    if slot >= 10 {
                        self.slot_asked = Some((index, slot, self.session.now() as i64));
                    }
                    self.send_memorize(index, slot);
                }
                Out::Send003A(from, to) => {
                    // only to a display index the list has
                    if self.abilities.values().any(|a| a.display_index == to) {
                        let mut w = net::stream::Writer::op(0x003A);
                        w.u32(self.ability_token).u8(from as u8).u8(to as u8);
                        self.session.send(&w.data);
                    }
                }
                Out::Send00FE => {
                    let mut w = net::stream::Writer::op(0x00FE);
                    w.u32(self.ability_token);
                    self.session.send(&w.data);
                }
                Out::Word(id) => self.show_word(id),
                Out::Red(id) => self.warn(id),
                Out::Close => {
                    // VIWndGame::OnMessage 260 from the book: the start menu again
                    self.book.visible = false;
                    self.mode = 0;
                    self.open_start_menu(false);
                }
            }
        }
    }

    /// What came out of the start menu: (0, 0) closed it, else an entry's
    /// message.
    fn start_actions(&mut self, actions: Vec<(u32, i32)>) {
        let now = self.session.now() as i64;
        for (msg, id) in actions {
            self.close_start_menu(0);
            match msg {
                0 => {}
                0x0801_0000 => {
                    // the spell book (mode 5)
                    self.mode = 5;
                    self.book_open = true;
                }
                0x0A01_0000 => {
                    // Quit: word 722 as a Yes/No prompt
                    let text = self.words.as_ref().map_or_else(Vec::new, |w| crate::ui::wide(w.get(722, 0)));
                    self.mbox.prompt(&text, 1, 0, 0xA010000, now);
                    self.mode = 14;
                }
                // the edit box: a name (the target's) or a line
                // OpenPanel34 (the battle music's Unload is the sound's own),
                // OpenPanel18 and m_p38300.OpenPanel: the windows
                0x0B0D_0002 => self.open_panel(34),
                0x0B05_0000 => self.open_panel(18),
                0x0B05_3000 => self.open_panel(26),
                0x0B05_3001 => self.open_edit(msg, 24, 67, true),
                0x0B05_3002 => self.open_edit(msg, 24, 613, true),
                0x0B04_0000 => self.open_edit(msg, 24, 86, true),
                0x0B0B_1002 => self.open_edit(msg, 24, 1470, true),
                0x0301_0000 => {
                    self.open_edit(0xB0F0000, 128, -1, false);
                    self.edit.title = self.chat_title();
                }
                // OpenPanel40: the list asked for, the window (mode 40)
                0x0208_0000 => {
                    if let Some(m) = self.cm.open() {
                        self.session.send(&m);
                    }
                    self.cm_open = true;
                    self.mode = 40;
                }
                // VIClientPart4F078::Command -> OpenFaction: page 0, mode 41
                0xAA00_0001 => {
                    self.factions.reset();
                    let m = self.factions.request(0);
                    self.session.send(&m);
                    self.faction_open = true;
                    self.mode = 41;
                }
                // OpenTrainer: mode 12
                0x0302_0000 => {
                    self.trainer_open = true;
                    self.mode = 12;
                }
                // VIClientPart3834C::Use: the recipe book of a skill (its
                // list asked for) or the experiment
                m if crate::craft::Craft::is_mine(m) => {
                    let inv = self.dump.inventory.clone();
                    let out = self.craft.use_id(m, id, &inv);
                    self.craft_outs.extend(out);
                }
                // OpenQuestLog: mode 22
                0x0B0A_0000 => {
                    self.quest_open = true;
                    self.mode = 22;
                }
                0x0B05_1000..=0x0B05_100C if msg != 0x0B05_1001 => self.guild_action(msg, id),
                // Mail > Compose and Inbox, Tell and Reply
                0x0B0B_0000 => self.open_mail(23),
                0x0B0B_0002 => self.open_mail(24),
                0x0B0D_0000 => self.open_mail(28),
                0x0B0D_0001 => self.open_mail(29),
                // Support: the CS request form (31) and inbox (32)
                0x0B0B_1000 => self.open_support(31),
                0x0B0B_1001 => self.open_support(32),
                _ => self.do_action(msg, id),
            }
        }
    }

    /// 0x00DB: the attacker, the amount (zigzag) and the defender.
    /// `DamageFromSelf` when the player hit: over the defender; else
    /// `DamageFromOther`: over the player, only from a walk camera not in
    /// first person (`m_cameraMode` 0) and no manual camera (mode 38,
    /// `IsModal`). Both off under the options' `m_x92`.
    fn damage_indication(&mut self, data: &[u8], camera_mode: i32) {
        self.damage_indication_tagged(data, camera_mode, self.session.number_tags_offer);
    }

    /// `damage_indication`, a byte after the body read as the number's tag
    /// when `tags` (the server offered them: `number_tag`).
    fn damage_indication_tagged(&mut self, data: &[u8], camera_mode: i32, tags: bool) {
        let mut r = net::stream::Reader::new(data);
        let (attacker, amount, defender) = (r.u32(), r.signed() as i32, r.u32());
        if r.error {
            return;
        }
        let rest = &r.data[r.pos..];
        let patch = crate::s2::get().damage_rgb;
        let choices = crate::settings::number_colors();
        let mut rgb = number_rgb(patch, rest, tags, &choices);
        // Damage Taken (Heirloom petition 3081): a hit another made on the
        // player, in its row's colour (no tag says it; never while a patch
        // colours the numbers)
        if !patch && rgb.is_none() && amount < 0 && Some(defender) == self.self_id32() && Some(attacker) != self.self_id32() {
            rgb = crate::numcolor::taken_rgb(&choices);
        }
        // `EQOA_DAMAGE_TRACE`: each one as read, what followed its body and the
        // colour it is drawn in (none: the game's), on stderr
        if std::env::var_os("EQOA_DAMAGE_TRACE").is_some() {
            let after: String = rest.iter().map(|b| format!("{b:02x}")).collect();
            let paint = rgb.map_or_else(|| "game".to_string(), |c| format!("{:02x}{:02x}{:02x}", c[0], c[1], c[2]));
            eprintln!("damage: {attacker:08x} {amount:+} {defender:08x} after [{after}] colour {paint}");
        }
        // who fights whom, for auto-cast and auto targeting (`autocast`): a
        // hit alone (a damage figure is negative, a heal's positive), so a
        // creature that heals the player (a familiar, the server's Healbot) is
        // never taken for one fighting it (petition 2378)
        if amount < 0 {
            self.auto_hit(attacker, defender);
        }
        let me = self.self_id32();
        // the player's or its pet's hit: the guide's kill when it dies
        if amount > 0 && (Some(attacker) == me || (attacker == self.pet_id && self.pet_id != u32::MAX)) {
            self.guide.hit(defender, self.session.now());
        }
        // the player's own hit: after a swap the swing timer follows the
        // server's rounds (`attackclock`), whatever the damage numbers show
        if Some(attacker) == me {
            let delay = self.attack.kind().map_or(3500, |k| if vi::swing::swing_effect(k) == 0 { 3500 } else { vi::swing::swing_delay(k) });
            self.attack.own_hit(self.session.now(), delay as u32);
        }
        if self.options.no_damage != 0 {
            return;
        }
        // Mercenary Numbers off (Options > Game): the figure alone is not
        // drawn; all that follows the hit above went as ever
        let tag = if patch { None } else { net::session::number_tag(rest, tags) };
        if self.merc_numbers_hidden() && self.merc_number(attacker, tag) {
            return;
        }
        // the size of its kind (`numsize`)
        let size = crate::numsize::scale(amount, Some(attacker) == me, &crate::settings::number_sizes());
        if Some(attacker) == me {
            self.damage.add_sized(defender, amount, 0, rgb, size);
        } else if camera_mode != 0 && self.mode != 38
            && let Some(me) = me
        {
            self.damage.add_sized(me, amount, 1, rgb, size);
        }
    }

    /// Whether mercenaries' numbers are kept off the screen: Mercenary
    /// Numbers off, on a server that has mercenaries (the only one whose
    /// Options show the row).
    fn merc_numbers_hidden(&self) -> bool {
        !crate::settings::merc_numbers() && self.session.mercs.is_some()
    }

    /// Whether a mercenary made a number: the player's own merc's, or damage
    /// by that merc's own pet (layout 3), as its tag says (a hit or a tick
    /// comes from the player itself), or one from
    /// another player's merc on the screen (its heal on the player,
    /// untagged).
    fn merc_number(&self, attacker: u32, tag: Option<net::session::NumberTag>) -> bool {
        tag.is_some_and(|t| t.merc) || self.entities.slots.iter().flatten().any(|e| e.id == attacker && a_merc(e, self.session.mercs.as_ref()))
    }

    /// A 0x00DB as if the server had sent it (`EQOA_DAMAGE` in a playshot):
    /// `self` and `target` name the player and its target, anything else is
    /// an id in hex.
    /// `EQOA_DIE`: the player's death as 0x005E brings it (a test without
    /// a fight).
    pub fn fake_death(&mut self, walker: &mut Walker) {
        self.msg_005e(walker);
    }

    pub fn fake_damage(&mut self, attacker: &str, amount: i64, defender: &str, camera_mode: i32) {
        self.fake_damage_tagged(attacker, amount, defender, None, camera_mode);
    }

    /// `fake_damage` with a tag after the body (`EQOA_DAMAGE`'s fourth
    /// field, in hex), read as a server that offered tags sends it.
    pub fn fake_damage_tagged(&mut self, attacker: &str, amount: i64, defender: &str, tag: Option<u8>, camera_mode: i32) {
        let id = |s: &str| match s {
            "self" => self.self_id32().unwrap_or(u32::MAX),
            "target" => self.target,
            _ => u32::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(u32::MAX),
        };
        let mut w = net::stream::Writer::default();
        w.u32(id(attacker)).signed(amount).u32(id(defender));
        match tag {
            Some(t) => {
                w.u8(t);
                self.damage_indication_tagged(&w.data, camera_mode, true);
            }
            None => self.damage_indication(&w.data, camera_mode),
        }
    }

    /// Effects as if state channel 0x43 had brought them
    /// (`EQOA_EFFECTS=<icon>:<name>|...` in a playshot, the icon a DictID in
    /// hex): the channel's value built and read.
    pub fn fake_effects(&mut self, spec: &str) {
        let parts: Vec<(u32, &str)> = spec.split('|').filter_map(|p| p.split_once(':')).filter_map(|(i, n)| Some((u32::from_str_radix(i.trim_start_matches("0x"), 16).ok()?, n))).collect();
        let mut v = (parts.len() as u32).to_le_bytes().to_vec();
        for (icon, name) in parts {
            let mut r = icon.to_le_bytes().to_vec();
            let w: Vec<u16> = name.encode_utf16().collect();
            r.extend((w.len() as u32).to_le_bytes());
            r.extend(w.iter().flat_map(|c| c.to_le_bytes()));
            r.resize(132, 0);
            v.extend(r);
        }
        net::dump::read_effects(&mut self.effects, &v);
    }

    /// Quests as if 0x007C had brought them (`EQOA_QUESTS=a|b|...` in a
    /// playshot).
    pub fn fake_quests(&mut self, spec: &str) {
        for q in spec.split('|') {
            self.quests.add(crate::ui::wide(q));
        }
    }

    /// A character window is up (the trainer, mode 12; the quest journal,
    /// mode 22).
    pub fn char_window(&self) -> bool {
        matches!(self.mode, 6 | 12 | 22 | 37 | 40 | 41)
    }

    /// A key for the character window up, handled with the next HUD frame.
    pub fn char_key(&mut self, key: i32, down: bool) {
        match self.mode {
            12 => self.trainer_keys.push((key, down)),
            40 => self.cm_keys.push((key, down)),
            41 => self.faction_keys.push((key, down)),
            22 => self.quest_keys.push((key, down)),
            6 | 37 => self.craft_keys.push((key, down)),
            _ => {}
        }
    }

    /// Class Mastery's replies, the window's open, keys and drawing, and
    /// what it asks.
    fn run_class_mastery(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = self.session.now() as i64;
        let mut cues = Vec::new();
        if std::mem::take(&mut self.cm_open) {
            self.cm_wnd.open(vui, r, &self.cm);
        }
        for data in std::mem::take(&mut self.cm_msgs) {
            match self.cm.recv(&data) {
                // Recv03: `ShowNotice(text, 7)`: sound 7, then the text in
                // a dialog opened without its own sound (`ShowDialog(0,
                // text, 0, 0)`), queued behind one already up
                Some(crate::classmastery::PartUp::Points(d)) => {
                    let text = self.words.as_ref().map_or_else(String::new, |w| if d > 1 { w.get(1627, 0).replace("%d", &d.to_string()) } else { w.get(1628, 0).to_string() });
                    cues.push(7);
                    self.show_dialog_b(&vi::ui::wide(&text), false);
                }
                // ShowNode < 0: the node cleared
                Some(crate::classmastery::PartUp::Node) if !self.cm_wnd.show_node(vui, r, &self.cm, self.mode == 40) => self.cm.node = None,
                // Recv05, Recv06: `m_owner->SetSpeed(m_speed)`
                Some(crate::classmastery::PartUp::Speed(v)) => self.set_speed(v),
                _ => {}
            }
        }
        let mut ups = Vec::new();
        // the base statistics "Buy all available ranks" holds the ranks to
        self.cm.base = std::array::from_fn(|i| self.stats.base[i]);
        for (k, down) in std::mem::take(&mut self.cm_keys) {
            if self.mode != 40 {
                break;
            }
            ups.extend(self.cm_wnd.key(vui, r, &mut self.cm, k, down, now, &mut cues));
        }
        // "Buy all available ranks": its next request once the last is
        // answered, its wait timed afresh (sent in the frame the answer came,
        // so `expire_wait` never sees the wait end between them)
        if self.mode == 40
            && let Some(up) = self.cm_wnd.pump(&mut self.cm, now)
        {
            self.cm_wait_since = None;
            ups.push(up);
        }
        // a wait whose answer was lost lets go (`classmastery::expire_wait`)
        crate::classmastery::expire_wait(&mut self.cm.pending, &mut self.cm_wait_since, now);
        if self.mode == 40 {
            self.cm_wnd.draw(vui, r, &self.cm, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up {
                // ClosePanel6C0: Close, then CloseClassMastery
                crate::classmastery::CmUp::Close => {
                    self.cm.close();
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                crate::classmastery::CmUp::Send(m) => self.session.send(&m),
                crate::classmastery::CmUp::Warn(id) => self.warn(id),
            }
        }
    }

    /// The faction window's open, keys, drawing and what it asks.
    fn run_factions(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = self.session.now() as i64;
        if std::mem::take(&mut self.faction_open) {
            self.faction_wnd.open(vui, r);
        }
        let mut ups = Vec::new();
        let mut cues = Vec::new();
        for (k, down) in std::mem::take(&mut self.faction_keys) {
            if self.mode != 41 {
                break;
            }
            ups.extend(self.faction_wnd.key(&mut self.factions, k, down, &mut cues));
        }
        if self.mode == 41 {
            self.faction_wnd.tracked = self.faction_follow.name().to_string();
            self.faction_wnd.draw(vui, r, &self.factions, now, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up {
                // CloseFaction: reset, back to the start menu
                crate::faction::FactionUp::Close => {
                    self.factions.reset();
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                crate::faction::FactionUp::Send(m) => self.session.send(&m),
                // the client's own: the faction followed on the HUD
                crate::faction::FactionUp::Track(name) => self.follow_faction(&name, true),
            }
        }
    }

    /// The trainer's open, refresh, keys, drawing and what it asks.
    fn run_trainer(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = self.session.now() as i64;
        let empty = Vec::new();
        let slot_words = self.start.as_ref().map_or(&empty, |s| &s.slot_words);
        let pl = &self.dump.player;
        let d = crate::trainer::Data {
            name: &pl.name,
            class: pl.class as i32,
            race: pl.race as i32,
            level: pl.level as i32,
            base: &self.stats.base,
            cur: &self.stats.stat,
            p40: pl.p40 as i32,
            p44: pl.p44 as i32,
            mastery: &self.cm.m.stats,
            bonuses: &self.cm.m.bonuses,
            inv: &self.dump.inventory,
            slot_words,
        };
        if std::mem::take(&mut self.trainer_open) {
            self.trainer.open(vui, r, &d, now);
        }
        if std::mem::take(&mut self.trainer_refresh) {
            self.trainer.refresh(&d);
        }
        let mut ups = Vec::new();
        let mut cues = Vec::new();
        for (k, down) in std::mem::take(&mut self.trainer_keys) {
            if self.mode != 12 {
                break;
            }
            ups.extend(self.trainer.key(&d, k, down, now, &mut cues));
        }
        if self.mode == 12 {
            self.trainer.draw(vui, r, &d, now, &mut cues);
        }
        let p40 = d.p40;
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up {
                // 260: CloseTrainer, back to the start menu
                crate::trainer::TrainUp::Close => {
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                crate::trainer::TrainUp::Train(points) => {
                    if let Some(m) = crate::trainer::train_stats(&points, p40) {
                        self.session.send(&m);
                    }
                }
            }
        }
    }

    /// The tradeskill windows: what the part said (requests, lines, windows
    /// to open, boxes), then the open window's keys, drawing and asks.
    fn run_craft(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        use crate::craft::CraftOut;
        use crate::craftwnd::CraftUp;
        let now = self.session.now() as i64;
        let flags = self.session.expansion & net::session::EXPANSION_FLAGS;
        let mut cues = Vec::new();
        let mut ups: Vec<CraftUp> = std::mem::take(&mut self.craft_outs).into_iter().map(CraftUp::Out).collect();
        let attack_words = self.start.as_ref().map(|s| s.attack_words.clone()).unwrap_or_default();
        let pl = &self.dump.player;
        let info = crate::infotext::Info {
            words: &vui.words,
            inv: &self.dump.inventory,
            hp: [self.stats.stat[7], self.stats.stat[8], self.stats.stat[9], self.stats.stat[10]],
            base: &self.stats.base,
            class: pl.class,
            level: pl.level,
            attack_words: &attack_words,
        };
        let items = self.craft.items.clone();
        let icon = |i: usize| items.items.get(i).map_or(-1, |it| crate::inventory::item_icon(it, flags) as i32);
        let mut k = 0;
        // the part's outs, applied in turn (a window opened first)
        while k < ups.len() {
            if let CraftUp::Out(o) = ups[k].clone() {
                match o {
                    CraftOut::OpenRecipe(skill) => {
                        // VIWndGame::OpenRecipe: SetSkill, mode 6
                        self.recipe_wnd.skill = skill;
                        self.recipe_wnd.open(vui, r);
                        self.mode = 6;
                    }
                    CraftOut::OpenExperiment => {
                        self.exp_wnd.open(vui, r, &self.craft, &icon, now);
                        self.mode = 37;
                    }
                    CraftOut::RecipeMessage(text, _) => self.recipe_wnd.message(&text, now),
                    CraftOut::RecipeInspect => self.recipe_wnd.inspect(vui, r, &self.craft),
                    CraftOut::Notify(text, _) => self.exp_wnd.notify(&text, now),
                    CraftOut::Ask(text, p1, p2, _) => self.exp_wnd.ask(&text, p1, p2, now),
                    _ => {}
                }
            }
            k += 1;
        }
        for (key, down) in std::mem::take(&mut self.craft_keys) {
            match self.mode {
                6 => ups.extend(self.recipe_wnd.key(vui, &mut self.craft, key, down, now, &mut cues)),
                37 => ups.extend(self.exp_wnd.key(vui, r, &mut self.craft, &info, key, down, now, &mut cues)),
                _ => break,
            }
        }
        let name = self.dump.player.name.clone();
        match self.mode {
            6 => self.recipe_wnd.draw(vui, r, &self.craft, &name, now, &mut cues),
            37 => self.exp_wnd.draw(vui, r, &self.craft, &info, &icon, now, &mut cues),
            _ => {}
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up {
                // ClosePanel708 / 70C: CloseRecipe / CloseExperiment, back to
                // the start menu
                CraftUp::Close => {
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                CraftUp::Out(CraftOut::Send(m)) => self.session.send(&m),
                CraftUp::Out(CraftOut::ShowWord(w)) => self.show_word(w),
                CraftUp::Out(CraftOut::Chat(t, c)) => self.add_chat(t, c),
                CraftUp::Out(_) => {}
            }
        }
    }

    /// The journal's open, keys, drawing and what it asks.
    fn run_quests(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = self.session.now() as i64;
        if std::mem::take(&mut self.quest_open) {
            self.quest_log.open(vui, r);
        }
        let mut ups = Vec::new();
        let mut cues = Vec::new();
        for (k, down) in std::mem::take(&mut self.quest_keys) {
            if self.mode != 22 {
                break;
            }
            ups.extend(self.quest_log.key(vui, &self.quests, k, down, now, &mut cues));
        }
        if self.mode == 22 {
            let progress = &self.session.quest_progress;
            let quests = &self.quests;
            let tracked = |i: i32| usize::try_from(i).ok().and_then(|i| progress.get(i)).map(|q| quests.untracked.tracked(&q.name));
            self.quest_log.draw(vui, r, &self.quests, &tracked, now, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up {
                // ClosePanel6DC: CloseQuestLog, back to the start menu (to
                // the world when the quest tracker opened it)
                crate::questlog::QuestUp::Close => {
                    self.mode = 0;
                    if !std::mem::take(&mut self.quest_from_hud) {
                        self.open_start_menu(false);
                    }
                }
                crate::questlog::QuestUp::Drop(i) => {
                    let m = self.quests.send_remove(i);
                    self.session.send(&m);
                }
                // □ (petition 3013): the tracker's quest at its place
                crate::questlog::QuestUp::Track(i) => {
                    self.quests.untracked.character(self.player.server_id, &self.dump.player.name);
                    let name = usize::try_from(i).ok().and_then(|i| self.session.quest_progress.get(i)).map(|q| q.name.clone());
                    match name {
                        Some(n) => {
                            let on = self.quests.untracked.toggle(&n);
                            self.add_chat(format!("{n}: {} the quest tracker.", if on { "back on" } else { "off" }), [1.0; 4]);
                        }
                        None => self.cues.push(crate::sound::Cue::Ui(9)),
                    }
                }
            }
        }
    }

    /// A key for the who list, handled with the next HUD frame.
    pub fn who_key(&mut self, key: i32, down: bool) {
        self.who_keys.push((key, down));
    }

    /// The who list's open, keys, drawing and what it asks.
    fn run_who(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let now = self.session.now() as i64;
        if std::mem::take(&mut self.who_open) {
            self.who_wnd.open(vui, r);
        }
        let mut ups = Vec::new();
        let mut cues = Vec::new();
        for (k, down) in std::mem::take(&mut self.who_keys) {
            if self.mode != 35 {
                break;
            }
            ups.extend(self.who_wnd.key(vui, r, &self.who, k, down, now, &mut cues));
        }
        if self.mode == 35 {
            self.who_wnd.draw(vui, r, &self.who, now, true, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up {
                crate::wholist::WhoUp::Close => {
                    // ClosePanel704: CloseWhoList, back to the start menu
                    self.who.close();
                    self.search_mode = false;
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                // the player search asks again (`playersearch`), the who list its own
                crate::wholist::WhoUp::Refresh if self.search_mode => {
                    self.who.pending = true;
                    self.session.send(&crate::playersearch::search_levels(self.dump.player.level as i32));
                }
                crate::wholist::WhoUp::Refresh => {
                    let req = self.who.open();
                    self.session.send(&req);
                }
                crate::wholist::WhoUp::Tell(name) => {
                    // Tell: one row, 128 long, centred on the list
                    self.open_edit(0xB0F0000, 128, -1, false);
                    self.who_tell = Some(name);
                }
                crate::wholist::WhoUp::Invite(name, id) => self.invite_to_group(id, &name),
                crate::wholist::WhoUp::Mail(name) => eprintln!("play: mail to {name}: the gram window is not ported"),
            }
        }
    }

    /// Whether this player may invite into its group: CLIENT's rule, not in
    /// one or its leader (`InviteEntity`, `InviteToGroup`: else word 640), or
    /// any member where the server lets one (`members_invite`).
    fn may_invite(&self) -> bool {
        !self.group.in_group || self.group.leader || self.members_invite()
    }

    /// Whether a member of this player's group invites into it: on a server
    /// that offered it (`Session::member_invites`), unless it told that the
    /// group's leader lets only the leader invite (`Session::group_reg`, a
    /// GM's petition 1476: "Allow anyone in my group to invite").
    fn members_invite(&self) -> bool {
        self.session.member_invites && self.session.group_reg.is_none_or(|g| g.members_invite)
    }

    /// `InviteToGroup(rec)`: as `InviteEntity`, by the record's id and name.
    fn invite_to_group(&mut self, id: u32, name: &str) {
        if Some(id) == self.self_id32() {
            self.show_word(679);
            return;
        }
        if !self.may_invite() {
            self.show_word(640);
            return;
        }
        if self.group.members.iter().take(self.group.count()).any(|m| m.id == id) {
            self.show_word_name(1023, name);
            return;
        }
        if !self.group.in_group {
            self.group.leader = true;
            self.group.in_group = true;
        }
        self.show_word_name(637, name);
        let mut w = net::stream::Writer::op(0x0625);
        w.u32(id).string(name.as_bytes());
        self.session.send(&w.data);
        self.refuse_invites();
    }

    /// The edit box for `purpose`: `max` long, titled with a word (-1 none),
    /// holding the target's name when `name` and the target is a creature.
    fn open_edit(&mut self, purpose: u32, max: usize, title: i32, name: bool) {
        let target = if name { self.target_name().unwrap_or_default() } else { String::new() };
        let e = &mut self.edit;
        e.clear();
        e.set_max_length(max);
        e.set_text(&crate::ui::wide(&target));
        e.title = if title >= 0 { self.words.as_ref().map_or_else(Vec::new, |w| crate::ui::wide(w.get(title, 0))) } else { Vec::new() };
        e.purpose = purpose;
        e.focus(self.session.now() as i64);
        self.mode = 2;
    }

    /// `VIWndGame::OnKeyDown`'s keyboard chat keys, the edit box R3 opens
    /// (`0xB0F0000`, 128 long, a line for `ChatLine`): Enter (13, as R3) and
    /// `/` (47, the line begun with it) titled with the channel
    /// (`SetEditTitle(1)`), R (82, "/reply ") and T (84, "/tell ") untitled.
    pub fn chat_key(&mut self, text: &str, titled: bool) {
        self.open_edit(0xB0F0000, 128, -1, false);
        if titled {
            self.edit.title = self.chat_title();
        }
        self.edit.set_text(&crate::ui::wide(text));
        // a plain open (Enter) holds the line kept with its links (`itemlink`)
        if text.is_empty()
            && let Some((t, l)) = self.link_draft.clone()
        {
            self.edit.set_linked(&t, &l);
        }
    }

    /// Keyboard Enter, slash, Tell or Reply in the world. Controller and touch
    /// chat continue through the game's edit window.
    pub fn keyboard_chat_key(&mut self, text: &str) {
        let inline = self.mode == 0 && self.keyboard && self.wnd_chat.is_some() && crate::settings::pc_mode() && crate::settings::client().inline_chat;
        self.chat_key(text, text.is_empty() || text == "/");
        self.edit.inline_chat = inline;
    }

    fn inline_label(&self) -> &'static str {
        let draft = &self.edit.text;
        if draft.first() == Some(&(b'/' as u16)) {
            let end = draft.iter().position(|&c| c == b' ' as u16).unwrap_or(draft.len());
            let word = String::from_utf16_lossy(&draft[..end]);
            return crate::chat::Channel::command(&word).map_or("Command", |c| c.label());
        }
        match self.channel { 1 => "Tell", 2 => "Group", 3 => "Shout", 4 => "Guild", _ => "Say" }
    }

    /// A channel shortcut submitted on its own keeps the inline editor open
    /// for its message. A shortcut with a body uses the ordinary chat sender.
    fn inline_shortcut(&mut self, text: &str) -> bool {
        use crate::chat::Channel;
        let (word, body) = text.trim_end().split_once(' ').unwrap_or((text.trim_end(), ""));
        let Some(channel) = Channel::command(word) else { return false };
        // Keep an undeliverable draft in the editor so it can be corrected.
        if channel == Channel::Group && self.group.count() < 2 {
            self.show_word(629);
            return true;
        }
        if channel == Channel::Guild && !self.guild.in_guild {
            self.show_word(570);
            return true;
        }
        if channel == Channel::Reply && self.reply_name.is_empty() {
            self.add_chat("No one has sent you a tell to reply to.".into(), [1.0; 4]);
            return true;
        }
        if !body.is_empty() {
            return false;
        }
        if let Some(mode) = channel.mode() {
            self.group_changed(mode);
            self.edit.clear();
        } else if channel == Channel::Tell {
            self.edit.set_text(&crate::ui::wide("/t "));
        } else {
            self.edit.set_text(&crate::ui::wide(&format!("/t {} ", self.reply_name)));
        }
        true
    }

    /// Whether a server's player search is up (`searchwnd`): it has the
    /// keys and the pointer.
    pub fn search_open(&self) -> bool {
        self.search.open
    }

    /// A key for a server's player search while it is up (S2's FD4B8,
    /// which takes `OnKeyDown`s only): what it asks, done at once.
    pub fn search_key(&mut self, key: i32, down: bool) {
        use crate::searchwnd::Out;
        if !down || !self.search.open {
            return;
        }
        match self.search.key(key) {
            Some(Out::Close) => self.close_search(),
            Some(Out::Send(m)) => {
                self.session.send(&m);
                // `EQOA_SEARCH_FOUND=<n>`: a test's answer, at once, from a
                // server that has none (0x1501, then n players)
                if let Some(n) = std::env::var("EQOA_SEARCH_FOUND").ok().and_then(|v| v.parse::<usize>().ok()) {
                    self.search.clear();
                    for b in crate::searchwnd::test_players(n) {
                        self.search.found(&b);
                    }
                }
            }
            // FAA40: the window closed, then `OnKeyDown(84)`'s chat line,
            // its text the tell's
            Some(Out::Tell(text)) => {
                self.close_search();
                self.chat_key(&String::from_utf16_lossy(&text), false);
            }
            Some(Out::Invite(id, name)) => {
                self.invite_to_group(id, &name);
                self.close_search();
            }
            None => {}
        }
    }

    /// FD178: the search's window down and its list let go, the player and
    /// the camera let go (its FD13C(1)); the HUD's menu is drawn again.
    fn close_search(&mut self) {
        self.search.close();
        self.locks = (true, true);
    }

    /// The HUD is up (SUPPORT's atlas has come): its windows can be drawn.
    pub fn hud_ready(&self) -> bool {
        self.hud.is_some()
    }

    /// `SetEditTitle(1)`: the channel's word and "message".
    fn chat_title(&self) -> Vec<u16> {
        let Some(w) = self.words.as_ref() else { return Vec::new() };
        let word = match self.channel {
            0 => 106,
            1 => 109,
            2 => 107,
            3 => 108,
            4 => 512,
            _ => return Vec::new(),
        };
        crate::ui::wide(&format!("{} {}", w.get(word, 0), w.get(522, 0)))
    }

    /// The edit box shows the compact legend (no soft keyboard).
    pub fn edit_pad_only(&self) -> bool {
        self.inline_editing() || crate::editbox::pad_only()
    }

    pub fn inline_editing(&self) -> bool {
        self.mode == 2 && self.edit.inline_chat
    }

    /// A physical controller opened a chat editor in a browser with a touch keyboard.
    #[cfg(target_arch = "wasm32")]
    pub fn note_controller_chat(&mut self) -> bool {
        if self.mode != 2 || self.edit.purpose != 0x0B0F_0000 || !crate::web::has_touch_keyboard() {
            return false;
        }
        self.edit.controller_chat = true;
        self.edit.inline_chat = false;
        true
    }

    #[cfg(target_arch = "wasm32")]
    pub fn controller_chat(&self) -> bool {
        self.mode == 2 && self.edit.controller_chat
    }

    #[cfg(target_arch = "wasm32")]
    pub fn controller_chat_text_at(&self, at: [f32; 2]) -> bool {
        self.controller_chat()
            && self.pc_windows.input(self.pc_window().map(|(id, _)| id), at).is_some_and(|point| self.edit.text_contains(point))
    }

    /// A key for the edit box (the game's codes), handled with the next HUD
    /// frame.
    pub fn edit_key(&mut self, key: i32, down: bool) {
        self.edit_keys.push((key, down));
    }

    /// The edit box's keys, with the raster; what is done with its text
    /// (`VIWndGame::OnMessage` 259), or its cancel (260).
    fn run_edit(&mut self, vui: &vi::ui::Vui, r: &dyn vi::ui::Raster) {
        let now = self.session.now() as i64;
        let mut cues = Vec::new();
        if self.inline_editing() {
            self.edit.take_asks(now, &mut cues);
        }
        for (key, down) in std::mem::take(&mut self.edit_keys) {
            if self.mode != 2 {
                break;
            }
            if !down {
                self.edit.key_up(key);
                continue;
            }
            match self.edit.key(vui, r, key, now, &mut cues) {
                crate::editbox::EditUp::Done(purpose) => self.edit_done(purpose),
                crate::editbox::EditUp::Cancel => {
                    let purpose = self.edit.purpose;
                    // the chat line given up with a link in it is kept (`itemlink`)
                    if purpose == 0x0B0F_0000 {
                        self.keep_link_draft();
                    }
                    if !self.native_mercenary_edit_done(purpose, false) && !self.map_edit_done(purpose, false) && !self.paste_code_done(purpose, false) {
                        self.mode = if self.who_tell.take().is_some() { 35 } else { 0 };
                    }
                }
                _ => {}
            }
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
    }

    /// 259: the edit box's text to where it was for.
    fn edit_done(&mut self, purpose: u32) {
        // a settings code pasted (`acctplay`)
        if self.paste_code_done(purpose, true) {
            return;
        }
        // a community marker's name and note (`mapsuggest`)
        if self.native_mercenary_edit_done(purpose, true) { return; }
        if self.map_edit_done(purpose, true) {
            return;
        }
        let text = String::from_utf16_lossy(&self.edit.text);
        if purpose == 0x0B0F_0000 && self.edit.inline_chat && self.inline_shortcut(&text) {
            return;
        }
        // the chat line sent (or emptied): no line kept with its links
        // (`itemlink`)
        let links = if purpose == 0x0B0F_0000 {
            self.link_draft = None;
            std::mem::take(&mut self.edit.links)
        } else {
            Vec::new()
        };
        // VIWndWhoList::SendTell, back to the list
        if let Some(name) = self.who_tell.take() {
            if !text.is_empty() {
                self.chat_line(&format!("/t {name} {text}"));
            }
            self.mode = 35;
            return;
        }
        let mut keep = false;
        if !text.is_empty() {
            match purpose {
                0x0B0F_0000 => {
                    self.chat_line_linked(&text, &links);
                    // /bug opened F3's form (support.rs): it keeps its mode
                    if self.mode == 31 {
                        self.edit.title.clear();
                        keep = true;
                    }
                }
                0x0B04_0000 => match self.buddies.add(&self.dump.player.name, &text) {
                    Ok(req) => self.session.send(&req),
                    Err((word, name)) => {
                        let fmt = self.words.as_ref().map_or_else(|| format!("(word {word})"), |w| w.get(word, 0).to_string());
                        self.add_chat(fmt.replacen("%s", &name, 1), [1.0, 0.25, 0.25, 1.0]);
                    }
                },
                // the guild's: Create, SetMotd, Say, Invite
                0x0B05_1009 => self.session.send(&crate::guild::Cmds::create(&text)),
                0x0B05_100B => self.session.send(&crate::guild::Cmds::text(11, &text)),
                0x0B05_1006 => self.session.send(&crate::guild::Cmds::text(12, &text)),
                0x0B05_1000 => match crate::guild::Cmds::invite(&self.dump.player.name, &text, &self.guild) {
                    Ok(m) => self.session.send(&m),
                    Err(word) => {
                        let w = self.words.as_ref().map_or_else(|| format!("(word {word})"), |w| w.get(word, 0).to_string());
                        self.add_chat(w, [1.0, 0.25, 0.25, 1.0]);
                    }
                },
                // VIClientPart38300::Add and Remove (by name, any case)
                0x0B05_3001 => self.session.send(&crate::social::Ignore::add(&text)),
                0x0B05_3002 => {
                    if let Some(req) = self.ignore.remove(&text) {
                        self.session.send(&req);
                    }
                }
                0x0B0E_000A => self.alarm_command(&text),
                // 259: a GM command's text, to DoText (`adminplay`)
                p if crate::admin::is_command(p) => {
                    let t = self.edit.text.clone();
                    self.admin_text(p, &t);
                }
                0x0B0B_1002 => {
                    // the report asks first (word 1472)
                    let w = self.words.as_ref().map_or_else(Vec::new, |w| crate::ui::wide(w.get(1472, 0)));
                    self.mbox.prompt(&w, 1, 0, 0xB0B1002, self.session.now() as i64);
                    self.mode = 14;
                    keep = true;
                }
                _ => {}
            }
        }
        if !keep {
            self.edit.title.clear();
            self.mode = 0;
        }
    }

    /// `SendReport(to)` (0x00F0): the player, who, and the chat log as
    /// "Text=" and the lines '|'-separated; not oneself (word 1471).
    fn send_report(&mut self, to: &str) {
        if to.eq_ignore_ascii_case(&self.dump.player.name) {
            self.warn(1471);
            return;
        }
        let mut text = String::from("Text=");
        for (line, _) in &self.chat {
            text.push_str(line);
            text.push('|');
        }
        let mut w = net::stream::Writer::op(240);
        w.string(self.dump.player.name.as_bytes()).string(to.as_bytes()).string(text.as_bytes());
        self.session.send(&w.data);
    }

    /// `VIClient::DoAction`: what an entry's message does (the menus'
    /// commands; those that open a window not ported say so).
    pub fn do_action(&mut self, id: u32, arg: i32) {
        // VIClientPart382E8's ids first, and the TEST menu's own (`adminplay`)
        if self.admin_action(id, arg) {
            return;
        }
        // the live client's duel part (`IsMine`, `Use`): Community > Duel
        if self.duel_action(id) {
            return;
        }
        // Character > Combat Record (`recordplay`)
        if self.record_action(id) {
            return;
        }
        // Character > Bestiary (`bestiaryplay`)
        if self.bestiary_action(id) {
            return;
        }
        // Community > Group > Raid (`raidplay`)
        if self.raid_action(id) {
            return;
        }
        // Community > Group > Dismiss Mercenary (`mercplay`)
        if self.merc_action(id) {
            return;
        }
        let target = self.target;
        match id {
            // VIBankControl::IsCommand / Do: the auction search
            0xA801_0000 | 0xA802_0000 | 0xA803_0000 => self.open_auction_search(id),
            0x0701_0000 | 0x0704_0000 | 0x0705_0000 | 0x0706_0000 => self.group_action(id),
            // the group chat's Show and Hide, the live group search (`liveplay`)
            0x0707_0000 | 0x0209_0000 | 0x020A_0000 | 0x020B_0000 => self.lfg_action(id, arg),
            0x0B01_0000 => self.group_changed(0),
            0x0B02_0000 => self.group_changed(1),
            0x0B03_0000 => {
                if self.group.in_group && self.group.count() >= 2 {
                    self.group_changed(2);
                } else {
                    self.show_word(629);
                }
            }
            0x0B03_0001 => self.group_changed(3),
            // OpenPanel35: the who list asked for, and shown
            0x0B03_0004 => {
                let req = self.who.open();
                self.session.send(&req);
                self.search_mode = false;
                self.who_open = true;
                self.mode = 35;
            }
            // a server's patch's Group menu (`s2`, the reference server's player
            // search): Search, in the patch's window (`searchwnd`) on the
            // player's levels, or in the who window when the patch's window
            // is not this shape; Register, Unregister
            0xFF00_0001 if crate::s2::get().player_search => {
                let level = self.dump.player.level as i32;
                match crate::searchwnd::Art::current() {
                    Some(art) => self.search.open(level, art),
                    None => {
                        self.who.close();
                        self.who.pending = true;
                        self.session.send(&crate::playersearch::search_levels(level));
                        self.search_mode = true;
                        self.who_open = true;
                        self.mode = 35;
                    }
                }
            }
            0xFF00_0002 if crate::s2::get().player_search => self.session.send(&crate::playersearch::register()),
            0xFF00_0003 if crate::s2::get().player_search => self.session.send(&crate::playersearch::unregister()),
            // m_p2EF24.CanChat: in a guild its channel (word 599), else
            // word 570; any other answer "Guild error: n" (word 835)
            0x0B03_0002 => match crate::guild::Cmds::can_member(&self.guild) {
                0 => self.group_changed(4),
                3 => self.show_word(570),
                r => {
                    let w = self.words.as_ref().map_or_else(String::new, |w| w.get(835, 0).to_string());
                    self.add_chat(format!("{w}: {r}"), [1.0; 4]);
                }
            },
            0x0B06_0000 => self.request_trade(),
            0x0508_0000 => {
                if target != u32::MAX {
                    self.session.send_op_int(0x0004, target);
                }
            }
            0x0503_0000 | 0x050A_0000 | 0x050B_0000 | 0x050C_0000 | 0x050D_0000 | 0x050E_0000 | 0x050F_0000 | 0x050F_1000 => self.pet_command(id),
            0x0601_0000 | 0x0602_0000 | 0x0603_0000 | 0x0604_0000 => {
                // PlayEmote: the opcode; the player's own action follows
                let k = ((id >> 16) & 0xF) as usize - 1;
                self.session.send_opcode([30, 66, 67, 68][k]);
                self.emote = Some([56, 57, 60, 61][k]);
            }
            // a duel on or set surrendered first (the live client's)
            0x0A01_0000 => {
                self.duel_logout();
                self.logout();
            }
            0x0B05_2000 => self.session.send_opcode(69),
            // the guild roster: ShowInvite (OpenGuildMenu, mode 21), or word 570
            0x0B05_1001 => {
                if self.guild.in_guild {
                    self.open_guild(21);
                } else {
                    self.show_word(570);
                }
            }
            // Assist Leader (123, 0x007B) and Assist Target (203, 0x00CB):
            // the server answers with whom to target (Msg007B)
            0x0B09_0000 => self.session.send_op_int(123, target),
            0x0B0E_0000 => self.session.send_opcode(198),
            0x0B0E_0001 => self.session.send_opcode(222),
            0x0B0E_0003 => self.session.send_opcode(200),
            0x0B0E_0006 => self.session.send_op_int(203, target),
            0x0B0E_0007 => self.toggle_follow(),
            0x0905_0000 | 0x0509_1004 | 0x0B0E_0002 => {}
            0x0509_1005 => {
                let w = self.words.as_ref().map_or_else(String::new, |w| w.get(836, 0).to_string());
                self.add_chat(format!("{w} 1.108 Protocol=18"), [1.0; 4]);
            }
            0x0902_0000 => {
                let p = self.player.pos;
                self.add_chat(format!("{:.1} {:.1} {:.1}", p[0], p[1], p[2]), [1.0; 4]);
            }
            // VIWndGame::OnMessage 261 in play, where DoAction hands these:
            // the chat line with the channel's title, Tell, Reply
            0x0301_0000 => {
                self.open_edit(0xB0F0000, 128, -1, false);
                self.edit.title = self.chat_title();
            }
            0x0B0D_0000 => self.open_mail(28),
            0x0B0D_0001 => self.open_mail(29),
            // m_p38300.OpenPanel: the ignore list; ShowTargetPlayerName:
            // the edit box with the target's name, "Ignore Target" (995)
            0x0B05_3000 => self.open_panel(26),
            0x0B05_3001 => self.open_edit(id, 24, 995, true),
            // Stop Ignoring: DoAction has no case for it (the start menu's
            // entry asks for a name on its own path)
            0x0B05_3002 => {}
            // VIClientPart2EFCC::SendFlag: shouts heard or not (0x0C01, 1);
            // the client keeps the choice (the game keeps none: the server
            // forgets it at the next login), told again at each login
            // (`tell_shouts`), and drops what shouts still come meanwhile
            0x0B03_0003 => {
                self.send_shout_flag(arg != 0);
                self.shouts_told = true;
                match crate::settings::set_shouts(arg != 0) {
                    Ok(()) => eprintln!("chat: shouts {} (kept)", if arg != 0 { "heard" } else { "ignored" }),
                    Err(e) => eprintln!("chat: shouts {}, not kept: {e}", if arg != 0 { "heard" } else { "ignored" }),
                }
            }
            // m_p2EF24.SetChat: the guild's chat heard or not
            0x0B05_100C => self.session.send(&crate::guild::Cmds::set_chat(arg != 0)),
            // DefaultTextSets: the built-in quick-chat menus, sent
            0x0B08_0000 => {
                for m in crate::quickchat::default_text_sets(&mut self.quick.sets) {
                    self.session.send(&m);
                }
                self.keep_shortcuts();
            }
            // VITimeOfDay::GetLocalTime, to the chat box
            0x0B0E_0008 => {
                let t = crate::alarm::local_time_text(crate::alarm::local_time());
                self.add_chat(t, [1.0; 4]);
            }
            // the alarm: off, or the edit box for its time (ShowNameClear,
            // word 1199, 256 long)
            0x0B0E_0009 => {
                if self.alarm.on {
                    let words = self.words.clone();
                    let w = move |n: i32| words.as_ref().map_or_else(|| format!("(word {n})"), |t| t.get(n, 0).to_string());
                    let now = self.session.now() as i64;
                    let outs = self.alarm.set(false, 0, 0, now, &w);
                    self.alarm_outs(outs);
                } else {
                    self.open_edit(0x0B0E_000A, 256, 1199, false);
                }
            }
            _ => eprintln!("play: DoAction {id:#x} ({arg}) not ported"),
        }
    }

    /// `PetCommand`: op 0x41 with the command, with a pet (else word 1021);
    /// dismissing asks first (word 830).
    fn pet_command(&mut self, id: u32) {
        if self.pet_id == u32::MAX {
            self.show_word(1021);
            return;
        }
        match id {
            0x0503_0000 => self.session.send_op_byte(0x41, 0),
            0x050A_0000 => self.session.send_op_byte(0x41, 1),
            0x050B_0000 => self.session.send_op_byte(0x41, 2),
            0x050C_0000 => self.session.send_op_byte(0x41, 3),
            0x050D_0000 => self.session.send_op_byte(0x41, 4),
            0x050E_0000 => {
                let w = self.words.as_ref().map_or_else(String::new, |w| w.get(830, 0).to_string());
                let now = self.session.now() as i64;
                self.mbox.prompt(&crate::ui::wide(&format!("{w}?")), 1, 0, 0x050E0000, now);
                self.mode = 14;
            }
            0x050F_0000 => self.session.send_op_byte(0x41, 7),
            0x050F_1000 => {
                let mut w = net::stream::Writer::op(0x41);
                w.u8(8).u32(self.target);
                self.session.send(&w.data);
            }
            _ => {}
        }
    }

    /// The start menu's group actions (`DoAction`): 0x07010000 invite the
    /// target (`InviteEntity`), 0x07040000 remove it (0x0626), 0x07050000
    /// disband (0x0627), 0x07060000 leave (0x0623).
    pub fn group_action(&mut self, action: u32) {
        match action {
            0x0701_0000 => self.invite_entity(self.target),
            0x0704_0000 => {
                if !self.group.in_group {
                    self.show_word(629);
                } else if self.target != u32::MAX {
                    if self.group.leader {
                        self.session.send_op_int(0x0626, self.target);
                    } else {
                        self.show_word(638);
                    }
                }
            }
            0x0705_0000 => {
                if !self.group.in_group {
                    self.show_word(629);
                } else if self.group.leader && self.disband_refused() {
                    // a raid in combat (`raidplay`): the leader stays in it
                } else if self.group.leader {
                    self.session.send_opcode(0x0627);
                    self.left_group();
                } else {
                    self.show_word(639);
                }
            }
            0x0706_0000 => {
                if self.group.in_group {
                    self.session.send_opcode(0x0623);
                    self.left_group();
                } else {
                    self.show_word(629);
                }
            }
            _ => {}
        }
    }

    /// `InviteEntity`: a player, not yet in the group, invited (0x0625 with
    /// the id and name); the inviter forms the group and leads it.
    fn invite_entity(&mut self, id: u32) {
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == id) else {
            self.show_word(678);
            return;
        };
        let Some(c) = e.creature.clone() else {
            self.show_word(588);
            return;
        };
        if c.p256 != 2 {
            self.show_word(1015);
            return;
        }
        if c.p264 == 0 {
            self.show_word(1014);
            return;
        }
        if Some(id) == self.self_id32() {
            self.show_word(679);
            return;
        }
        if !self.may_invite() {
            self.show_word(640);
            return;
        }
        if self.group.members.iter().take(self.group.count()).any(|m| m.id == id) {
            self.show_word_name(1023, &c.name);
            return;
        }
        if !self.group.in_group {
            self.group.leader = true;
            self.group.in_group = true;
        }
        self.show_word_name(637, &c.name);
        let mut w = net::stream::Writer::op(0x0625);
        w.u32(id).string(c.name.as_bytes());
        self.session.send(&w.data);
        self.refuse_invites();
    }

    /// `ShowText(word)`: a word to the chat log.
    fn show_word(&mut self, id: i32) {
        let text = self.word_text(id);
        self.add_chat(text, [1.0; 4]);
    }

    /// Word `id`'s text (`(word <id>)` with no words).
    fn word_text(&self, id: i32) -> String {
        self.words.as_ref().map_or_else(|| format!("(word {id})"), |w| w.get(id, 0).to_string())
    }

    /// `Msg00B4`: the ability at display index `index` goes onto `slot` or
    /// off it (it toggles), and any other on that slot comes off; word 824
    /// (on) or 825 (off) with its name, and sound 6.
    fn ability_slot(&mut self, index: i64, slot: i64) {
        let Some(found) = self.abilities.iter().find(|(_, a)| a.display_index == index).map(|(k, _)| *k) else { return };
        let mut displaced = None;
        for a in self.abilities.values_mut() {
            if a.slot == slot && a.display_index != index {
                if a.valid != 0 {
                    displaced = Some(a.id);
                }
                a.valid = 0;
                a.slot = -1;
            }
        }
        let a = self.abilities.get_mut(&found).unwrap();
        a.valid = (a.valid == 0) as i64;
        a.slot = slot;
        let (valid, name) = (a.valid != 0, a.name.clone());
        eprintln!("play: {name:?} {} slot {slot} (0x00B4)", if valid { "onto" } else { "off" });
        // a macro gem on the slot comes off: the slot is the server's
        if valid {
            self.macro_slot_taken(slot);
        }
        let fmt = self.words.as_ref().map_or_else(|| "%S".to_string(), |w| w.get(if valid { 824 } else { 825 }, 0).to_string());
        self.add_chat(fmt.replacen("%S", &name, 1).replacen("%s", &name, 1), [1.0; 4]);
        self.cues.push(crate::sound::Cue::Ui(6));
        self.spell_gem_acknowledged(index, slot, displaced);
    }

    fn send_memorize(&mut self, index: i64, slot: i64) {
        let name = self.abilities.values().find(|a| a.display_index == index).map_or("", |a| a.name.as_str());
        eprintln!("play: memorize {name:?} (display index {index}) onto slot {slot}");
        let mut w = net::stream::Writer::op(0x0033);
        w.u32(self.ability_token).u8(index as u8).u8(slot as u8);
        self.session.send(&w.data);
    }

    /// `Send0032`: use an ability, by its slot, on the target, with
    /// `use_skill_tail`'s bytes after.
    fn send_0032(&mut self, id: i64) {
        if self.carried_gem() == Some(id) {
            return;
        }
        let Some(ability) = self.abilities.get(&id) else { return };
        let slot = ability.slot;
        eprintln!("play: use slot {slot} ({:?})", ability.name);
        // The cast request has its own target. Self-only abilities name the
        // caster, and Mouseover Casting can redirect a targeted heal, buff or
        // friend's utility spell.
        let at = if ability.scope == 0 {
            self.self_id32().unwrap_or(u32::MAX)
        } else {
            self.mouseover_target(ability).unwrap_or(self.target)
        };
        // Attack With Abilities (petition 3015): an attack ability at a
        // hostile target, its start of the auto-attack waiting on the
        // server's lockout for it
        self.attack.ability_sent = self.abilities.get(&id).filter(|a| crate::settings::attack_abilities() && !self.auto_attack && at == self.target && starts_attack(a) && self.hostile(at)).map(|_| (id, at, self.session.now()));
        let mut w = net::stream::Writer::op(0x0032);
        w.u32(self.ability_token).u8(slot as u8).u32(at);
        self.use_skill_tail(&mut w);
        self.session.send(&w.data);
    }

    /// 0x0032's bytes after the target, a press's and Auto-Cast's alike
    /// (`autoplay`'s `auto_send`): on a server whose patch has it, S2's record
    /// of the pad (the live S2's cave before SendRaw: 11 bytes). Else, with
    /// Auto Weapon Swap on (Extended > Other > Combat; jibrish, 2026-12-07),
    /// one byte, `AUTO_WEAPON_SWAP`: the server takes up the first weapon set
    /// that holds the weapon the ability needs when the hands do not
    /// (go-eqoa-server's `gearauto.go`); an old server reads the ability
    /// alone. Auto-Cast once sent neither (jibrish, 2026-12-08: "It works
    /// perfectly if manually hitting the ability, but does not work on
    /// autocast").
    fn use_skill_tail(&self, w: &mut net::stream::Writer) {
        if crate::s2::get().use_skill_record {
            w.bytes(&self.presses.tail());
        } else if crate::settings::auto_weapon_swap() {
            w.u8(AUTO_WEAPON_SWAP);
        }
    }

    /// A keyboard's or a pointer's key for the HUD's quick menus (the
    /// arrows, E, a click), into S2's record as the pad key it stands for
    /// (on a PS2 each is that key through SetKey: the d-pad, circle).
    pub fn note_hud_key(&mut self, key: crate::hudmenu::Key, down: bool) {
        use crate::hudmenu::Key as H;
        let code = match key {
            H::Up => 138,
            H::Down => 139,
            H::Left => 136,
            H::Right => 137,
            H::Use => 135,
        };
        // E held a second on a bar's ability turns its auto (`autoplay`)
        if key == H::Use {
            self.auto_use_held(down);
        }
        if !self.is_dead() {
            self.presses.key(code, down, self.session.timer() as u32, crate::input::from_device());
        }
    }

    /// Chat Expand held in play (99 for the keyboard, 143 for the pad):
    /// mode 33, with movement and the camera allowed. The chat box gets the
    /// scroll keys and releasing Chat Expand returns to play.
    pub fn chat_history_key(&mut self, key: i32, down: bool) {
        match self.mode {
            0 if down && matches!(key, 99 | 143) => {
                self.mode = 33;
                self.locks = (true, true);
                if let Some(c) = self.wnd_chat.as_mut() {
                    c.begin_history(key == 99 || crate::settings::pc_mode());
                }
            }
            33 => self.chat_scroll_key(key, down),
            _ => {}
        }
    }

    /// Keyboard shortcuts specific to an expanded chat. D-pad actions and
    /// UI elements that already own the arrows still use chat_scroll_key.
    pub fn chat_history_shortcut(&mut self, key: crate::chat::HistoryKey, size: (u32, u32)) -> bool {
        use crate::chat::HistoryKey::*;
        if self.mode != 33 || self.typing.is_some() || self.search.open || self.map.open || self.loading.up()
            || crate::hideui::hidden() || self.buffs.focused() || self.rolls_focused() || self.chat_dragging()
        {
            return false;
        }
        if !matches!(key, NextTab) && (!crate::settings::pc_mode() || self.link_walking()
            || matches!(key, PageDown) && self.rolls_up())
        {
            return false;
        }
        let Some(c) = self.wnd_chat.as_mut() else { return false };
        match key {
            NextTab => {
                let beyond = crate::hudlayout::Beyond::of(size);
                c.cycle_history(|pane, local| crate::hudlayout::frame_point(Self::chat_piece(pane), local, beyond)[0]);
            }
            PageUp => c.history_mut().page_history(true),
            PageDown => c.history_mut().page_history(false),
        }
        true
    }

    /// `VIWndGame::OnKeyDown`'s L2 (the keyboard's Z) in play: the
    /// quick-chat menus over the root's set, with the keys (mode 30; the
    /// effects' bar goes while they are up). In mode 30 the key reaches the
    /// menus, which pass it up to close them.
    ///
    /// Not while the loading screen is up: the game's frame stops there (no
    /// key reaches a window), and here the menus are neither run nor drawn
    /// under it, so a menu opened then took every key unseen and ran them
    /// all at once as the screen came down (petition 2618).
    pub fn open_quick_chat(&mut self) {
        if self.mode == 0 && !self.loading.up() && self.quick.open() {
            self.mode = 30;
        }
    }

    /// A key for the quick-chat menus (the game's codes; the keyboard's
    /// cursor keys 17-20 are directions as the d-pad's are).
    pub fn quick_key(&mut self, key: i32, down: bool) {
        if self.mode == 30 {
            self.quick.key(key, down);
        }
    }

    /// The quick-chat editor's edit box has the keys: the keyboard types.
    pub fn quick_typing(&mut self) -> bool {
        self.mode == 30 && self.quick.typing()
    }

    /// The start menu's item menu has a weapon set's name editor up (the
    /// live client's): the keyboard types into it.
    pub fn items_typing(&self) -> bool {
        self.mode == 13 && self.items.typing()
    }

    /// A quick-chat menu (not its editor) has the keys: a direction is held
    /// there to edit its choice, so the wheel and a finger's drag step
    /// nothing (`window_wheel`).
    pub fn quick_dpad(&mut self) -> bool {
        self.mode == 30 && self.quick.menu_has_keys()
    }

    /// `EQOA_QUICK_TEXT=a|b`: each piece typed into the quick-chat editor's
    /// edit box as it opens, a character a frame, then Enter.
    pub fn quick_script_step(&mut self, text: &str) {
        if !self.quick_typing() {
            if self.quick_typed.1 > 0 {
                self.quick_typed = (self.quick_typed.0 + 1, 0);
            }
            return;
        }
        let (piece, k) = self.quick_typed;
        let Some(t) = text.split('|').nth(piece) else { return };
        match t.chars().nth(k) {
            Some(c) => self.quick.key(c as i32, true),
            None if k == t.chars().count() => self.quick.key(13, true),
            None => return,
        }
        self.quick_typed.1 += 1;
    }

    /// The quick-chat menus' keys and drawing, on one of the game's frames
    /// (each window there counts frames); what they asked, for after it.
    fn run_quick(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) -> Vec<crate::quickchat::Out> {
        if self.mode != 30 {
            if self.quick.visible() {
                self.quick.close();
            }
            return Vec::new();
        }
        let (mut cues, mut outs) = (Vec::new(), Vec::new());
        let mut ctx = crate::quickchat::Ctx { vui, now: self.session.now() as i64, cues: &mut cues, outs: &mut outs };
        self.quick.run(r, &mut ctx);
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        outs
    }

    /// What the quick-chat menus asked: a line said (`VIClientText::Expand`
    /// first, `ChatLine`), 258 (closed, then the command's `DoAction`), the
    /// server's messages, and the keys they passed up to `VIWndGame`: in
    /// mode 30 Escape, △, L2 and Z close them, Enter and R3 open the chat
    /// line in their place; ✕ and □ let go stop the attack and the target's
    /// details.
    fn quick_outs(&mut self, outs: Vec<crate::quickchat::Out>) {
        use crate::quickchat::Out;
        // an edit sent: the account's copy kept too (Same Shortcuts, ticket 1987)
        let edited = outs.iter().any(|o| matches!(o, Out::Send(_)));
        for o in outs {
            match o {
                Out::Say(line) => {
                    let text = vi::ui::expand(&line, 256, false, &self.expand_context());
                    self.chat_line(&String::from_utf16_lossy(&text));
                }
                Out::Done(msg, arg) => {
                    if self.mode == 30 {
                        self.mode = 0;
                        if msg != -1 {
                            self.do_action(msg as u32, arg);
                        }
                    }
                }
                Out::Send(m) => self.session.send(&m),
                Out::Bar(name, line) => self.hold_macro(name, line),
                Out::Key(k, true) => match k {
                    27 | 132 | 141 | 90 | 122 if self.mode == 30 => self.mode = 0,
                    13 | 147 => self.open_chat_line(),
                    _ => {}
                },
                Out::Key(k, false) => match k {
                    134 => self.attack_release(),
                    133 => self.info_let_go(),
                    _ => {}
                },
            }
        }
        if edited {
            self.keep_shortcuts();
        }
    }

    /// What `VIClientText::Expand` reads off the client: the player's name,
    /// level and class (WORDS.TXT 165 + the class), the target's name.
    fn expand_context(&self) -> vi::ui::ExpandContext {
        let cls = self.dump.player.class;
        let class_name = match crate::classlabel::long(&self.dump.player.name) {
            Some(own) => own, // a class the game does not have (`classlabel`)
            None if (0..=14).contains(&cls) => self.words.as_ref().map_or_else(String::new, |w| w.get(165 + cls as i32, 0).to_string()),
            None => String::new(),
        };
        vi::ui::ExpandContext { player_name: self.dump.player.name.clone(), level: self.dump.player.level as i32, class_name, target_name: self.target_name().unwrap_or_default() }
    }

    /// A mouse button pressed at window pixel `at`: on a quick-chat choice it
    /// holds that direction until it is let go (`point_release`), as the
    /// d-pad would: a click is a tap, a press of half a second the editor.
    /// True when it took the press (its click is then not a click).
    pub fn point_press(&mut self, at: (f64, f64), size: (u32, u32)) -> bool {
        if self.mode != 30 || self.quick_held.is_some() {
            return false;
        }
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        let Some(f) = self.pc_windows.input(self.pc_window().map(|(id, _)| id), f) else { return false };
        let Some(k) = self.quick.choice_key(f) else { return false };
        self.keyboard = true;
        self.quick.key(k, true);
        self.quick_held = Some(k);
        true
    }

    /// The button let go: a held choice's direction let go. True when the
    /// press was one (its click is dropped).
    pub fn point_release(&mut self) -> bool {
        let Some(k) = self.quick_held.take() else { return false };
        if self.mode == 30 {
            self.quick.key(k, false);
        }
        true
    }

    /// The alarm's lines and its ring (`VIAlarm`'s `ShowMsg`, `ShowText`,
    /// `PromptText`).
    fn alarm_outs(&mut self, outs: Vec<crate::alarm::AlarmOut>) {
        use crate::alarm::AlarmOut;
        for o in outs {
            match o {
                AlarmOut::Word(w) => self.show_word(w),
                AlarmOut::Text(t) => self.add_chat(t, [1.0; 4]),
                AlarmOut::Prompt(t) => {
                    let now = self.session.now() as i64;
                    self.mbox.prompt(&crate::ui::wide(&t), 0, 0, 0, now);
                    self.mode = 14;
                }
            }
        }
    }

    /// `VIAlarm::Command`: `/alarm`'s and the edit box's text.
    fn alarm_command(&mut self, arg: &str) {
        let words = self.words.clone();
        let w = move |n: i32| words.as_ref().map_or_else(|| format!("(word {n})"), |t| t.get(n, 0).to_string());
        let off = w(552);
        let now = self.session.now() as i64;
        let outs = self.alarm.command(arg, &off, now, &w);
        self.alarm_outs(outs);
    }

    /// `SelectTarget(which)`, the keyboard's 1 to 6 in play: 1 the player,
    /// 2 to 5 the group's others in roster order (a place holding the player
    /// gives the next), 6 the pet; past the group, or anything else, none.
    /// The auto-attack stops; 0x0010 with the token and the choice.
    pub fn select_target(&mut self, which: i32) {
        let me = self.self_id32();
        let ids: Vec<u32> = self.group.members[..self.group.count()].iter().map(|m| m.id).collect();
        let n = ids.len() as i32;
        self.target = match which {
            1 => me.unwrap_or(u32::MAX),
            2..=5 if which <= n => {
                let k = (which - 2) as usize;
                if Some(ids[k]) == me { ids.get(k + 1).copied().unwrap_or(u32::MAX) } else { ids[k] }
            }
            6 => self.pet_id,
            _ => u32::MAX,
        };
        self.auto_attack = false;
        self.target_info = None;
        let mut w = net::stream::Writer::op(0x0010);
        w.u32(0).u32(self.target);
        self.session.send(&w.data);
    }

    /// The ability bars the HUD and the spell book show: one, or with the
    /// expansion mask's bit 1 the game's two, or as many as the Extended
    /// page's Ability Bars asks (their slots the server's to keep).
    pub fn ability_bars(&self) -> i32 {
        if let Some(slots) = self.pc_slot_capacity() {
            return (slots / 5).min(crate::hudmenu::MAX_BARS);
        }
        if (self.session.expansion >> 1) & 1 != 0 { (crate::settings::ability_bars() as i32).clamp(2, crate::hudmenu::MAX_BARS) } else { 1 }
    }

    /// Expanded PC spell books and bars share one capacity. The server confirms
    /// each equipped spell through its normal memorize reply.
    fn pc_slot_capacity(&self) -> Option<i32> {
        crate::binds::pc_shortcuts().then(|| {
            if self.session.expansion & 2 == 0 { 5 } else { i32::from(crate::settings::pc_action_rows()) * 10 }
        })
    }

    /// What the HUD's carousel holds: the ability bars (`ability_bars`) and
    /// the weapon sets (a server that keeps them).
    pub fn hud_bars(&self) -> crate::hudmenu::Bars {
        crate::hudmenu::Bars {
            abilities: self.ability_bars(),
            gear: self.gear.on,
            second_item_bar: self.second_item_bar_shown(),
        }
    }

    fn second_item_bar_shown(&self) -> bool {
        crate::settings::client().second_item_bar && self.stacked_bars()
    }

    fn second_item_slots(&self) -> Option<[Option<usize>; crate::itemquickbar::SLOTS]> {
        self.second_item_bar_shown().then(|| {
            std::array::from_fn(|slot| self.item_quickbar.find(slot, &self.dump.inventory, self.gear.on))
        })
    }

    /// The live client's `UseGearSet` (0x012C3418): 0x0022 with the set
    /// (4 bare hands).
    fn use_gear_set(&mut self, set: i64) {
        let back = crate::settings::weapon_swap_back();
        if let Some(data) = crate::gear::use_message(set, back) {
            eprintln!("play: weapon set {set} taken up (0x0022{})", if back { ", swap back" } else { "" });
            self.session.send(&data);
        }
    }

    /// A pad key for the HUD's quick menus in play (`VIWndHUDMenu::OnKeyDown`
    /// and `VIWndGame`'s left and right): using an ability sends 0x0032.
    pub fn hud_key(&mut self, key: crate::hudmenu::Key) {
        // in play, and in the manual camera (`UpdateMode` 38 gives the menu
        // the keys as 0 does), where left and right switch nothing
        if self.mode != 0 && self.mode != 38 {
            return;
        }
        // a macro gem held (`macrogems`): ○ or E (a click's) puts it on the
        // selected slot of the bar up
        if key == crate::hudmenu::Key::Use && self.macro_gems.held.is_some()
            && let Some(slot) = self.hud_menus.selected_slot() && self.place_macro(slot) {
            return;
        }
        let now = self.session.now() as i64;
        let bars = self.hud_bars();
        let mut cues = Vec::new();
        let used = self.hud_menus.key(key, now, bars, self.mode == 0, &mut cues);
        self.cues.extend(cues);
        if let Some((msg, id)) = used {
            self.use_hud_entry(msg, id);
        }
    }

    /// What a HUD menu's entry says, done: an ability's 0x0032, an item used,
    /// a weapon set taken up.
    fn use_hud_entry(&mut self, msg: u32, id: i64) {
        if self.macro_entry(msg, id) {
            return;
        }
        match msg {
            0x8060000 => self.send_0032(id),
            0x2030000 => self.use_item(id as i32, 1),
            crate::itemquickbar::USE if self.second_item_bar_shown() => {
                if let Some(i) = self.item_quickbar.find(id as usize, &self.dump.inventory, self.gear.on) {
                    self.use_item(i as i32, 1);
                }
            }
            crate::gear::MSG => self.use_gear_set(id),
            _ => {}
        }
    }

    /// A key on an ability bar's slot (`binds::bar_slot`, a GM's ticket
    /// 1913; bars 3 and 4, the server owner's of 2026-11-18): in play (and the
    /// manual camera), the ability on it used as a click on it uses it, its
    /// bar's selection on it (bars 3 and 4 are menus 4 and 5,
    /// `hudmenu::BAR_MENUS`), and in S2's record as the click's circle,
    /// pressed and let go (`note_hud_key`; a 0x0032 carries it where the S2
    /// asks); nothing for an empty slot, a bar Ability Bars does not show, or
    /// with a window up. The Utility Bars' keys the same (the same day:
    /// "otherwise work the same way"): an item quick slot's item used as a
    /// click on it uses it (`hudmenu::ITEMS_BAR`), a weapon set taken up
    /// (`hudmenu::SETS_BAR`, on a server that keeps them).
    pub(crate) fn keyboard_slot_edge(&mut self, bar: usize, slot: usize, down: bool, repeat: bool) {
        self.keyboard = true;
        if down && !repeat { self.bar_slot_key(bar, slot); }
    }

    pub fn bar_slot_key(&mut self, bar: usize, slot: usize) {
        if (self.mode != 0 && self.mode != 38) || self.typing.is_some() || self.map.open {
            return;
        }
        // a macro gem held (`macrogems`): the slot's key (or a click on a
        // computer's cell) puts it there
        if self.macro_gems.held.is_some() && let Some(s) = Self::macro_key_slot(bar, slot) && self.place_macro(s) {
            return;
        }
        if (crate::hudmenu::PC_ACTION_BAR..crate::hudmenu::PC_ACTION_BAR + 2).contains(&bar) {
            if slot < 10 { self.cast_pc_slot(20 + (bar - crate::hudmenu::PC_ACTION_BAR) * 10 + slot); }
            return;
        }
        let shown = match bar {
            crate::hudmenu::ITEMS_BAR => true,
            crate::hudmenu::SECOND_ITEMS_BAR => self.second_item_bar_shown(),
            crate::hudmenu::SETS_BAR => self.gear.on,
            b if crate::binds::pc_shortcuts() && b < crate::hudmenu::MAX_BARS as usize => {
                slot < 5 && self.pc_slot_capacity().is_some_and(|n| b * 5 + slot < n as usize)
            }
            b => b < self.ability_bars() as usize,
        };
        if !shown {
            return;
        }
        let Some(menu) = crate::hudmenu::key_menu(bar) else { return };
        if crate::binds::pc_shortcuts() && bar < crate::hudmenu::MAX_BARS as usize && slot < 5 {
            self.hud_menus.sel = menu as i32;
            self.hud_menus.menus[menu].sel = slot as i32;
            self.cast_pc_slot(bar * 5 + slot);
            return;
        }
        let Some((msg, id)) = self.hud_menus.slot_entry(bar, slot) else { return };
        if crate::binds::pc_shortcuts() { self.hud_menus.sel = menu as i32; }
        self.hud_menus.menus[menu].sel = slot as i32;
        eprintln!("play: bar {} slot {} key: {msg:#x} {id}", bar + 1, slot + 1);
        self.press_bar_entry(msg, id);
    }

    fn press_bar_entry(&mut self, msg: u32, id: i64) {
        // circle (135) as the click's, without its hold (`auto_use_held`
        // reads the menu up, not this bar)
        let noted = !self.is_dead();
        if noted {
            self.presses.key(135, true, self.session.timer() as u32, crate::input::from_device());
        }
        self.use_hud_entry(msg, id);
        if noted {
            self.presses.key(135, false, self.session.timer() as u32, crate::input::from_device());
        }
    }

    /// A keyboard press and a click read the same confirmed gem, even if a
    /// memorize reply arrived after the last HUD frame.
    fn cast_pc_slot(&mut self, slot: usize) {
        if let Some(capacity) = self.pc_slot_capacity() && slot < capacity as usize {
            if let Some(spell) = self.gem_in_slot(slot as i64) {
                self.press_bar_entry(0x8060000, spell.id);
            } else if self.macro_gems.get(slot as i64).is_some() {
                // a macro gem (`macrogems`): run as its quick-chat choice is
                self.run_macro_gem(slot as i64);
            }
        }
    }

    /// Stacked Spell Bars are drawn (`hudmenu`'s doc, ticket 1913): the
    /// Extended row on, on a computer, whatever was pressed last but a finger:
    /// a controller walks and uses the stacked bars with its d-pad as the
    /// arrows do (a player's petition 2448: they fell back to the carousel at
    /// the pad's first press). A finger on the touch screen keeps the
    /// carousel, whose taps it plays with; never on a phone.
    pub fn stacked_bars(&self) -> bool {
        crate::binds::pc_shortcuts() || stacked_for(crate::settings::stacked_bars(), self.touched)
    }

    /// A memorize past the game's ten slots that the server left unanswered
    /// for three seconds (`slot_asked`): said in red, the client's words, as
    /// the server did not keep it.
    fn slot_unanswered(&mut self) {
        let Some((_, slot, at)) = self.slot_asked else { return };
        if (self.session.now() as i64) - at < 3000 {
            return;
        }
        self.slot_asked = None;
        eprintln!("play: no 0x00B4 for slot {slot}");
        self.add_chat(format!("The server has not confirmed spell gem {}.", slot + 1), [1.0, 0.25, 0.25, 1.0]);
    }

    /// A line the client writes itself: word `id`, in red as the game's
    /// warnings are.
    fn warn(&mut self, id: i32) {
        let text = self.words.as_ref().map_or_else(|| format!("(word {id})"), |w| w.get(id, 0).to_string());
        self.add_chat(text, [1.0, 0.25, 0.25, 1.0]);
    }

    /// 0x0020: `m_player`'s level and experience (the dump's), a rise
    /// heard as the game's level-up sound.
    fn level_exp(&mut self, level: i64, exp: i64) {
        if self.dump.player.level < level {
            self.cues.push(crate::sound::Cue::Ui(16));
        }
        self.dump.player.level = level;
        self.dump.player.exp = exp;
    }

    /// `GetSwing` as AutoAttackTick calls it: `m_player`'s class and level
    /// (the dump's, which 0x0020 keeps: a level gained in play counts at
    /// once, F3 20261026-135808: a character reaching 35 swung twice until a
    /// relog, read off the world entry's copy) and what is worn, by equip
    /// slot 14, 15, 16, 17, 18, 19, 20.
    fn get_swing(&self, worn: [bool; 7]) -> i32 {
        let [b14, b15, b16, b17, b18, b19, b20] = worn;
        vi::swing::get_swing(self.dump.player.class as i32, self.dump.player.level as i32, b14, b15, b16, b18, b17, b19, b20)
    }

    /// `AutoAttackTick`, each frame while auto-attack is held: when the
    /// swing is due, what is worn picks the swing (`GetSwing`), and with
    /// the target in reach its spell effect plays, the player on the target
    /// (and the time is kept); otherwise the swing's animation plays and
    /// 0x00D8 goes out, and the next is 2 s off.
    fn auto_attack_tick(&mut self, walker: &mut Walker, now: u32) {
        if !self.auto_attack || !self.attack.is_due(now) {
            return;
        }
        let (mut b14, mut b15, mut b16, mut b17, mut b18, mut b19, mut b20) = (false, false, false, false, false, false, false);
        let mut slot: i32 = -1;
        let mut anim = 23;
        let mut delay = 3500;
        let mut no_effect = false;
        for (i, it) in self.dump.inventory.items.iter().enumerate() {
            match it.equip_slot {
                14 | 16 | 18 => {
                    match it.equip_slot {
                        14 => b14 = true,
                        16 => b16 = true,
                        _ => b18 = true,
                    }
                    anim = vi::swing::attack_anim(it.item.attack_type as i32, false);
                    if slot == -1 {
                        slot = i as i32;
                    }
                }
                15 => b15 = true,
                17 => b17 = true,
                19 => {
                    no_effect = true;
                    b19 = true;
                }
                20 => b20 = true,
                _ => {}
            }
        }
        let swing = self.get_swing([b14, b15, b16, b17, b18, b19, b20]);
        // a swing other than the last tick's (a swap) has the timer follow
        // the server's rounds for the rest of the fight
        self.attack.swing(swing);
        if vi::swing::swing_effect(swing) == 0 {
            no_effect = true;
        } else {
            delay = vi::swing::swing_delay(swing);
        }
        if self.target_in_range(walker, slot) && !no_effect {
            let effect = vi::swing::swing_effect(swing);
            let me = self.self_id32();
            let found = |id: Option<u32>| self.entities.slots.iter().flatten().any(|e| Some(e.id) == id);
            if self.spells.as_ref().is_some_and(|s| s.has(effect)) && found(me) && found(Some(self.target)) {
                self.casts.push(crate::spells::Cast { effect, time: 0, caster: me.unwrap(), target: self.target, targets: Vec::new() });
                self.swung = now;
            }
        } else {
            // With no weapon (slot -1) the game reads the slot before the
            // list's first, whatever that holds; taken here as not ranged.
            let ranged = slot >= 0 && self.dump.inventory.items[slot as usize].equip_slot == 18;
            if !ranged && !no_effect {
                walker.set_action(anim);
            }
            self.session.send(&net::stream::Writer::op(0x00D8).data);
            delay = 2000;
        }
        self.attack.add(delay as u32);
    }

    /// `TargetInRange(slot)`: melee within 4.5 (plus 3 or 5 for a large
    /// target, npc flags 0x400 / 0x800), a ranged weapon within its range
    /// with the power and the ammunition for it.
    fn target_in_range(&mut self, walker: &Walker, slot: i32) -> bool {
        // `extra` starts from an uninitialised stack float in the game;
        // taken as 0.
        let mut extra = 0.0f32;
        if self.target == u32::MAX {
            return false;
        }
        let me = self.self_id32();
        let Some(t) = self.entities.slots.iter().flatten().find(|e| e.id == self.target) else { return false };
        if t.p19 == 0 || Some(t.id) == me {
            return false;
        }
        let Some(m) = self.entities.slots.iter().flatten().find(|e| Some(e.id) == me) else { return false };
        let (Some(tc), Some(mc)) = (&t.creature, &m.creature) else { return false };
        // a player against a player or a pet: none, but the duel's (the live
        // client's `IsDueling`)
        if mc.p256 == 2 && !self.is_dueling(t.id) && (tc.p256 == 2 || tc.p256 == 3) {
            return false;
        }
        if tc.npc_flags & 0x400 != 0 {
            extra += 3.0;
        } else if tc.npc_flags & 0x800 != 0 {
            extra += 5.0;
        }
        // The player's entity stands where the walk camera last put it.
        let a = walker.cam.walk.committed.position.to_array();
        let b = t.pos;
        let d = (a[0] - b[0]) * (a[0] - b[0]) + (a[1] - b[1]) * (a[1] - b[1]) + (a[2] - b[2]) * (a[2] - b[2]);
        let mut max = (extra + 4.5) * (extra + 4.5);
        let mut ranged_type = None;
        if slot >= 0 {
            let (attack_type, range) = {
                let item = &self.dump.inventory.items[slot as usize].item;
                (item.attack_type, item.range)
            };
            match attack_type {
                1..=6 => {}
                7 | 9 | 10 => {
                    let r = range as f32;
                    max = (r + extra) * (r + extra);
                    if !self.check_power() || !self.has_ammo_for(attack_type) {
                        return false;
                    }
                    ranged_type = Some(attack_type);
                }
                _ => return false,
            }
        }
        if 0.0 <= d && d <= max {
            return true;
        }
        if ranged_type.is_some() {
            self.warn(723);
        }
        false
    }

    /// `CheckPower`: a tenth of the power pool at least.
    fn check_power(&mut self) -> bool {
        if self.stats.stat[9] >= (self.stats.stat[10] as f32 / 10.0) as i32 {
            return true;
        }
        self.warn(731);
        false
    }

    /// `HasAmmoFor`: arrows (type 1) for a bow, bolts (2) for a crossbow,
    /// carried and not worn.
    fn has_ammo_for(&mut self, attack_type: i64) -> bool {
        let want = match attack_type {
            7 => 1,
            9 => 2,
            10 => return true,
            _ => -1,
        };
        if want >= 0 && self.dump.inventory.items.iter().any(|i| i.item.p18 == want && i.item.wear_slot == -1) {
            return true;
        }
        self.warn(if attack_type == 7 { 724 } else { 725 });
        false
    }

    /// `MaybeStopAutoAttack`: the button released, unless the Auto Attack
    /// option is on.
    pub fn attack_release(&mut self) {
        if self.options.auto_attack == 0 {
            self.auto_attack = false;
        }
    }

    /// Attack With Abilities (Heirloom petition 3015): the server took
    /// ability `id` (its lockout came); when it is the attack ability sent at
    /// a hostile target a moment ago (`send_0032`), the target unchanged,
    /// still hostile and not being fought, the auto-attack starts as the
    /// attack button starts it (`attack_press`), and with the button held
    /// (the game's way) it is on until the target dies, the target changes
    /// or the button is pressed and let go.
    fn attack_with_ability(&mut self, id: i64) {
        let Some((sent, target, at)) = self.attack.ability_sent else { return };
        if sent != id {
            return;
        }
        self.attack.ability_sent = None;
        let now = self.session.now();
        if now.wrapping_sub(at) > ABILITY_ATTACK_WAIT_MS || !crate::settings::attack_abilities() || self.auto_attack || target != self.target || !self.hostile(target) || self.is_dead() {
            return;
        }
        eprintln!("play: an attack ability taken: the auto-attack on (Attack With Abilities)");
        self.attack_press();
    }

    /// Whether `id` is a creature to fight: not the player nor its side
    /// (`own_side`), not a player, alive, not a corpse, attackable (not
    /// flagged 0x80, which the attack button passes over).
    fn hostile(&self, id: u32) -> bool {
        if id == u32::MAX || Some(id) == self.self_id32() {
            return false;
        }
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == id) else { return false };
        let Some(c) = e.creature.as_ref() else { return false };
        e.p18 & 2 == 0 && e.p19 != 0 && c.npc_flags & 0x80 == 0 && c.p256 != 2 && !self.own_side(e)
    }

    /// Send the faction and loot filters after world entry and when either changes.
    fn options_tick(&mut self) {
        let on = (self.options.no_faction == 0, self.options.no_loot == 0);
        let sent = self.filters_sent;
        let mut send = |op: u16, on: bool, b: u8| {
            let mut w = net::stream::Writer::op(op);
            w.u8(!on as u8).u8(b);
            self.session.send(&w.data);
        };
        match sent {
            None => {
                send(201, on.0, 0);
                send(202, on.1, 0);
            }
            Some(s) => {
                if s.0 != on.0 {
                    send(201, on.0, 1);
                }
                if s.1 != on.1 {
                    send(202, on.1, 1);
                }
            }
        }
        self.filters_sent = Some(on);
    }

    /// `VIClientPart2EFCC::SendFlag(b)`: 0x0C01, 1, whether shouts are heard.
    fn send_shout_flag(&mut self, heard: bool) {
        let mut w = net::stream::Writer::op(0x0C01);
        w.u8(1).u8(heard as u8);
        self.session.send(&w.data);
    }

    /// Ignore Shouts kept (`settings::shouts`): the server told once a login,
    /// as the player in the world, as if Ignore Shouts were chosen again. A
    /// login and not each dump: the server keeps the flag while the session
    /// stands (the PS2 sends it only when chosen), and what a server answers
    /// to it is in no capture, so a reply line at every respawn and world
    /// change could follow; a server that forgets meanwhile has its shouts
    /// dropped (`Event::Chat`).
    fn tell_shouts(&mut self) {
        if self.shouts_told {
            return;
        }
        self.shouts_told = true;
        if !crate::settings::shouts() {
            eprintln!("chat: shouts ignored (kept): the server told again");
            self.send_shout_flag(false);
        }
    }

    /// `Msg076F`: a buddy request. Busy (any window up) refuses it with
    /// word 649, a full list (32) with reason 8; else `ShowBuddyRequest`
    /// (mode 17).
    fn buddy_request(&mut self, data: &[u8]) {
        self.buddies.recv_request(data);
        if self.mode != 0 {
            let name = self.buddies.request_name.clone();
            eprintln!("play: a buddy request from {name} while busy (mode {})", self.mode);
            self.show_word_name(649, &name);
            let req = self.buddies.refuse(1);
            self.session.send(&req);
        } else if self.buddies.count() >= 32 {
            let req = self.buddies.refuse(8);
            self.session.send(&req);
        } else {
            let now = self.hud_last;
            let words = self.words.clone();
            let w = |id: i32| words.as_ref().map_or_else(String::new, |w| w.get(id, 0).to_string());
            let name = self.buddies.request_name.clone();
            self.buddy_wnd.show_request(&w, &name, now);
            self.mode = 17;
        }
    }

    /// `OpenOptions` (34), `OpenBuddyList` (18), `OpenIgnoreList` (26):
    /// the mode, the window set up with the next HUD frame.
    /// A guild text: `ShowMsg`/`ShowText` to the chat, a chat line in the
    /// guild colour.
    fn guild_out(&mut self, o: crate::guild::Out) {
        match o {
            crate::guild::Out::Msg(w) => self.show_word(w),
            crate::guild::Out::Word(w, args) => {
                let mut t = self.words.as_ref().map_or_else(|| format!("(word {w})"), |x| x.get(w, 0).to_string());
                for a in args {
                    // VIString::snprintf16: %s, %S and %u each take the next
                    if let Some(i) = ["%s", "%S", "%u", "%d"].iter().filter_map(|f| t.find(f)).min() {
                        t.replace_range(i..i + 2, &a);
                    }
                }
                self.add_chat(t, [1.0; 4]);
            }
            crate::guild::Out::Chat(t) => self.add_chat(t, crate::guild::CHAT_COLOR),
        }
    }

    /// `OpenGuild` (20, the invitation) and `OpenGuildMenu` (21, the
    /// roster): `SetMode(0)`, then the window with the next HUD frame.
    fn open_guild(&mut self, mode: i32) {
        self.mode = mode;
        self.guild_open = Some(mode);
        self.guild_keys.clear();
    }

    /// The start menu's guild entries (`VIWndGame::OnMessage` 261): each
    /// asks its `Can*` first.
    fn guild_action(&mut self, msg: u32, id: i32) {
        use crate::guild::Cmds;
        let me = self.dump.player.id as i32;
        let g = &self.guild;
        let now = self.session.now() as i64;
        let word_box = |p: &mut Self, word: i32, kind: i32, purpose: i32| {
            let t = p.words.as_ref().map_or_else(Vec::new, |w| crate::ui::wide(w.get(word, 0)));
            p.mbox.prompt(&t, kind, 0, purpose, now);
            p.mode = 14;
        };
        let err = match msg {
            0x0B05_1000 => Cmds::can_invite(g, me),
            0x0B05_1006 | 0x0B05_1008 | 0x0B05_100A => Cmds::can_member(g),
            0x0B05_1009 => Cmds::can_create(g, self.dump.player.p34, self.group.in_group && self.group.count() == 4, self.group.leader),
            0x0B05_1007 | 0x0B05_100B => Cmds::can_lead(g, me),
            0x0B05_100C => {
                self.session.send(&Cmds::set_chat(id != 0));
                return;
            }
            _ => return,
        };
        match (msg, err) {
            (0x0B05_1000, 0) => self.open_edit(msg, 24, 86, true),
            (0x0B05_1000, 3 | 11 | 5) => self.show_word([570, 584, 546][[3, 11, 5].iter().position(|&e| e == err).unwrap()]),
            (0x0B05_1006, 0) => self.open_edit(msg, 128, -1, false),
            (0x0B05_1009, 0) => self.open_edit(msg, 64, 1027, false),
            (0x0B05_1009, 4) => self.show_word(569),
            (0x0B05_1009, 6) => self.guild_out(crate::guild::Out::Word(567, vec![crate::guild::COST.to_string()])),
            (0x0B05_1009, 7) => self.show_word(568),
            (0x0B05_1007, 0) => word_box(self, 543, 1, 0xB051007),
            (0x0B05_1008, 0) => word_box(self, 542, 1, 0xB051008),
            // List: Prompt(motd), an OK box
            (0x0B05_100A, 0) => {
                let t = crate::ui::wide(&self.guild.motd);
                self.mbox.prompt(&t, 0, 0, 0, now);
                self.mode = 14;
            }
            (0x0B05_100B, 0) => self.open_edit(msg, 64, 1028, false),
            (_, 3) => self.show_word(570),
            (_, 5) => self.show_word(546),
            _ => {}
        }
    }

    /// `VIWndGuild` in modes 20 and 21: its opening, keys, drawing and what
    /// it asks.
    fn run_guild(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        if !matches!(self.mode, 20 | 21) {
            self.guild_keys.clear();
            return;
        }
        let Some(start) = self.start.as_ref() else { return };
        let menus = &start.menus;
        let now = vui.time;
        let words = |id: i32| vui.words.get(id, vui.language).to_string();
        let mut cues = Vec::new();
        let mut ups = Vec::new();
        match self.guild_open.take() {
            // UpdateMode 20: the invitation box
            Some(20) => self.guild_wnd.show_invite(&words, &self.guild_cmds, now),
            // UpdateMode 21: Close, the roster
            Some(21) => self.guild_wnd.close(vui, r, now),
            _ => {}
        }
        let me = self.dump.player.id as i32;
        for (k, down) in std::mem::take(&mut self.guild_keys) {
            ups.extend(self.guild_wnd.key(menus, &self.guild, me, &words, k, down, now, &mut cues));
        }
        ups.extend(self.guild_wnd.draw(vui, r, menus, &self.guild, now, &mut cues));
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        use crate::guild::Up;
        for up in ups {
            match up {
                // HideInvite: CloseGuildMenu (back to the start menu), the
                // invitation forgotten
                Up::Hide => self.close_guild_menu(),
                Up::NotInGuild => {
                    self.show_word(570);
                    self.close_guild_menu();
                }
                // 305: CloseGuildMenu, the edit box holding "/t name "
                Up::Tell(name) => {
                    self.close_guild_menu();
                    self.close_start_menu(2);
                    self.open_edit(0xB0F0000, 128, -1, false);
                    self.edit.set_text(&crate::ui::wide(&format!("/t {name} ")));
                }
                Up::Member(sub, id) => self.session.send(&crate::guild::Cmds::member_op(sub, id)),
                Up::Text(w) => self.show_word(w),
                // the answer: CloseGuild (mode 0), then 9 (join) or 10 (refuse)
                Up::Join => {
                    self.guild_wnd.mbox_visible = false;
                    self.mode = 0;
                    let m = self.guild_cmds.join();
                    self.session.send(&m);
                }
                Up::Refuse => {
                    self.guild_wnd.mbox_visible = false;
                    self.mode = 0;
                    let m = self.guild_cmds.refuse(1);
                    self.session.send(&m);
                }
            }
        }
    }

    /// A test's guild command (`EQOA_GUILD`): `create <name>` or
    /// `invite <name>`, sent as the client's senders send them.
    pub fn guild_test(&mut self, cmd: &str) {
        match cmd.split_once(' ') {
            Some(("create", name)) => self.session.send(&crate::guild::Cmds::create(name)),
            Some(("invite", name)) => {
                if let Ok(m) = crate::guild::Cmds::invite(&self.dump.player.name, name, &self.guild) {
                    self.session.send(&m);
                }
            }
            _ => eprintln!("play: EQOA_GUILD: {cmd:?} is not create or invite"),
        }
    }

    /// `CloseGuildMenu` (with `HideInvite`'s forgetting the inviter): the
    /// window reset and hidden, the start menu again.
    fn close_guild_menu(&mut self) {
        self.guild_wnd.reset();
        self.guild_cmds.inviter = u32::MAX;
        self.mode = 0;
        self.open_start_menu(false);
    }

    fn open_panel(&mut self, mode: i32) {
        self.mode = mode;
        self.panel_open = true;
        self.panel_keys.clear();
    }

    /// F1 in play, or the HUD's "F1 Controls": the Options window on its
    /// Controls page (the client's own; F1 makes no key code in the game's
    /// keyboard table, `VIKeyboard::Read`). Not without the start menu's
    /// CLIENT, nor over another window.
    pub fn open_controls(&mut self) {
        if self.start.is_some() && self.hud_ready() && self.mode == 0 && !self.is_dead() {
            self.open_panel(34);
            self.controls_open = true;
        }
    }

    /// macOS's Settings… (⌘,): the Options window on its menu, as the start
    /// menu's Options entry opens it; as F1's Controls page, not over another
    /// window, the start menu included (its Options are there), nor dead.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn open_options(&mut self) {
        if self.start.is_some() && self.hud_ready() && self.mode == 0 && !self.is_dead() {
            self.open_panel(34);
        }
    }

    /// What the Controls or Macros page waits for, if anything: a key
    /// pressed then is its (`capture_key`), a controller's button too
    /// (`capture_button`), and for a trigger their releases and the sticks
    /// (`capture_key_up`, `capture_button_up`, `capture_axes`).
    pub fn capturing(&self) -> Option<crate::bindpage::Column> {
        if self.mode == 34 { self.options_wnd.capturing() } else { None }
    }

    /// A key pressed while the Controls page waits, by its name.
    pub fn capture_key(&mut self, name: &str) {
        let mut cues = Vec::new();
        if let Some(h) = self.hud.as_ref() {
            self.options_wnd.capture_key(&h.0, name, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
    }

    /// A controller's button pressed while the Controls page waits (its bit
    /// index as the controller has it).
    pub fn capture_button(&mut self, phys: u8) {
        let mut cues = Vec::new();
        if let Some(h) = self.hud.as_ref() {
            self.options_wnd.capture_button(&h.0, phys, &mut cues);
        }
        self.keyboard = false;
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
    }

    /// A key let go while the Macros page waits for a trigger, by its name:
    /// one of the trigger's, and it is kept.
    pub fn capture_key_up(&mut self, name: &str) {
        let mut cues = Vec::new();
        if let Some(h) = self.hud.as_ref() {
            self.options_wnd.capture_key_up(&h.0, name, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
    }

    /// A controller's button let go while the Macros page waits for a
    /// trigger.
    pub fn capture_button_up(&mut self, phys: u8) {
        let mut cues = Vec::new();
        if let Some(h) = self.hud.as_ref() {
            self.options_wnd.capture_button_up(&h.0, phys, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
    }

    /// The controllers' sticks while the Macros page waits for a trigger
    /// (a stick pushed past half is one of it).
    pub fn capture_axes(&mut self, sticks: [f32; 4]) {
        let mut cues = Vec::new();
        if let Some(h) = self.hud.as_ref() {
            self.options_wnd.capture_axes(&h.0, sticks, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
    }

    /// Whether the keyboard is typing into an edit box (the edit box, the
    /// quick chat's, the bank's, the NPC windows', support's and mail's
    /// editors, the plain line before the HUD): its keys are never remapped
    /// (`binds`).
    pub fn keyboard_typing(&mut self) -> bool {
        self.typing.is_some()
            || self.mode == 2
            || self.quick_typing()
            || (self.bank_owns() && self.bank_typing())
            || (self.npcw_owns() && self.npcw_typing())
            || self.duel_typing()
            || (self.support_owns() && self.support_typing())
            || (self.mail_owns() && self.mail_typing())
            || (self.fishing_owns() && self.fishing_typing())
            || (self.admin_owns() && self.admin_typing())
            || (self.lfg_owns() && self.lfg_typing())
    }

    /// The modes whose window takes the start menu's keys.
    pub fn panel_up(&self) -> bool {
        matches!(self.mode, 17 | 18 | 20 | 21 | 26 | 34)
    }

    /// A key for the window of a panel mode, handled with the next HUD
    /// frame.
    pub fn panel_key(&mut self, key: i32, down: bool) {
        if matches!(self.mode, 20 | 21) {
            self.guild_keys.push((key, down));
            return;
        }
        self.panel_keys.push((key, down));
    }

    /// The panels' opening, keys, drawing and what they ask.
    fn run_panels(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        let Some(start) = self.start.as_ref() else { return };
        let menus = &start.menus;
        self.buddy_wnd.menu.menu = start.buddy_menu;
        self.ignore_wnd.menu.menu = start.ignore_menu;
        // the HUD's clock, which the windows' tick pulses are drawn on
        let now = vui.time;
        let words = |id: i32| vui.words.get(id, vui.language).to_string();
        let mut cues = Vec::new();
        let (mut buddy_ups, mut ignore_ups, mut option_ups) = (Vec::new(), Vec::new(), Vec::new());
        if std::mem::take(&mut self.panel_open) {
            match self.mode {
                18 => self.buddy_wnd.open(vui, r),
                26 => self.ignore_wnd.open(vui, r),
                34 if std::mem::take(&mut self.controls_open) => self.options_wnd.open_controls(vui, r, &self.options),
                34 => self.options_wnd.open(vui, r, &self.options),
                _ => {}
            }
        }
        for (k, down) in std::mem::take(&mut self.panel_keys) {
            match self.mode {
                17 | 18 => buddy_ups.extend(self.buddy_wnd.key(menus, &self.buddies, &words, k, down, now, &mut cues)),
                26 => ignore_ups.extend(self.ignore_wnd.key(menus, &self.ignore, &words, k, down, now, &mut cues)),
                34 if down => self.options_wnd.key(vui, r, &mut self.options, k, now, &mut cues, &mut option_ups),
                34 => self.options_wnd.release(k),
                _ => {}
            }
        }
        match self.mode {
            17 | 18 => buddy_ups.extend(self.buddy_wnd.draw(vui, r, menus, &self.buddies, now, &mut cues)),
            26 => self.ignore_wnd.draw(vui, r, menus, &self.ignore, now, &mut cues),
            34 => {
                self.options_wnd.draw(vui, r, &self.options, &mut option_ups);
                cues.extend(self.options_wnd.take_cues());
            }
            _ => {}
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        use crate::social::{BuddyUp, IgnoreUp};
        for up in buddy_ups {
            match up {
                BuddyUp::Close => {
                    // ClosePanel6D0: CloseBuddyList, back to the start menu
                    self.buddy_wnd.hide();
                    self.buddies.request = u32::MAX;
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                BuddyUp::Tell(name) => {
                    // 304: CloseBuddyList, the edit box holding "/t name "
                    self.buddy_wnd.hide();
                    self.open_edit(0xB0F0000, 128, -1, false);
                    self.edit.set_text(&crate::ui::wide(&format!("/t {name} ")));
                }
                BuddyUp::Mail(name) => self.buddy_mail(name),
                BuddyUp::Remove(n) => {
                    if let Some(req) = self.buddies.remove(n) {
                        self.session.send(&req);
                    }
                }
                BuddyUp::Accept => {
                    let req = self.buddies.accept();
                    self.session.send(&req);
                    // HideBuddyRequest
                    self.buddy_wnd.hide();
                    self.mode = 0;
                }
                BuddyUp::Reject => {
                    let req = self.buddies.refuse(2);
                    self.session.send(&req);
                    self.buddy_wnd.hide();
                    self.mode = 0;
                }
            }
        }
        for up in ignore_ups {
            match up {
                IgnoreUp::Close => {
                    // CloseIgnoreList
                    self.mode = 0;
                    self.open_start_menu(false);
                }
                IgnoreUp::Remove(id) => self.session.send(&crate::social::Ignore::remove_id(id)),
            }
        }
        for up in option_ups {
            if up == crate::options::OptionsUp::Apply {
                // ApplyOptions: CloseOptions, the battle music, the camera
                self.mode = 0;
                self.apply_camera = true;
                self.sound_ops.push(crate::options::OptionsUp::PreviewEnd);
            } else if let crate::options::OptionsUp::Transfer(row) = up {
                // Settings Transfer's rows (`acctplay`)
                self.account_settings_up(row);
            } else {
                self.sound_ops.push(up);
            }
        }
    }

    /// The Options window's Sound page preview ended once the window is not
    /// the mode, however it closed: a teleport's `mode = 0` (and every other
    /// close that is not its own Save or Triangle) left the battle track the
    /// preview asked for playing over all other music (petition 2129).
    fn end_options_preview(&mut self) {
        if self.mode != 34 && self.options_wnd.take_preview() {
            self.sound_ops.push(crate::options::OptionsUp::PreviewEnd);
        }
    }

    /// The map's frame (`map.rs`): its build behind the game, and while it
    /// is up its view and quads, the player and the group on it. It closes
    /// when a window comes up (the server's, a dialog) or the player dies.
    /// With Extended's Map off none of it: an open map closes and lets go of
    /// what it made (`Map::off`), and nothing is built, drawn or asked for.
    /// The quest guide's frame runs first, whatever the Map (the Quest
    /// Helper's tracker is the HUD's).
    #[allow(clippy::too_many_arguments)]
    pub fn map_frame(&mut self, walker: &Walker, lib: &Library, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, size: (u32, u32), dt: f32, sticks: [f32; 4]) {
        let now = self.session.now();
        self.guide_frame(walker, now);
        // the character's tracked quests (petition 3013)
        self.quests.untracked.character(self.player.server_id, &self.dump.player.name);
        if !crate::settings::map() {
            self.map.off();
            return;
        }
        if self.map.open && (self.mode != 0 || self.is_dead()) {
            self.map.close();
        }
        // a community marker the map asked to suggest: the edit box for its
        // name (`mapsuggest`); the group's waypoint asked, said to the group,
        // and kept while its sender is in the group (`groupmark`)
        self.take_map_suggest();
        self.take_map_level();
        self.take_map_group_waypoint();
        self.keep_group_waypoint();
        // a GM's travel by the map (Ctrl+click), while the server offers it
        self.map.travel = self.session.map_travel;
        self.take_map_travel();
        let guide_on = self.guide_on(now);
        let p = &walker.cam.walk.phys;
        let me = self.self_id32();
        let world = self.world_id();
        let group = self.group.members[..self.group.count()]
            .iter()
            .enumerate()
            .filter(|(_, m)| Some(m.id) != me)
            .filter_map(|(index, m)| {
                // the entity's actor while it has one, else channel 0x40's place in this world
                let pos = self.actor_pos(m.id).or_else(|| (m.x == world).then_some(m.pos))?;
                Some((pos, index))
            })
            .collect();
        let origin = walker.scene.grid.as_ref().map_or([1000.0, 1000.0], |g| [g.origin.x.0, g.origin.z.0]);
        let cx = crate::map::Context {
            lib,
            device,
            queue,
            format,
            size,
            dt,
            // the dart the way the walk faces, or the camera looks (Map Pointer)
            player: Some(([p.position.x.0, p.position.y.0, p.position.z.0], crate::map::pointer_heading(p.angles.x.0, camera_heading(walker)))),
            world,
            origin,
            group,
            in_group: self.group.in_group && self.group.count() > 0,
            target: self.actor_pos(self.target).filter(|_| Some(self.target) != me).map(|t| [t[0], t[2]]),
            sticks,
            keyboard: self.keyboard,
            words: self.words.as_ref(),
            vui: self.hud.as_ref().map(|h| &h.0),
            quest_marks: quest_marks_of(&self.session, &self.guide, guide_on),
        };
        self.map.frame(&cx);
        // the minimap where the quick menus are, not under Hide UI
        if self.minimap_up() && !crate::hideui::hidden() {
            let mv = self.mini_view();
            self.map.mini_frame(&cx, &mv);
        } else {
            self.map.mini_off();
        }
    }

    /// The minimap inside (`map::indoor`), before the frame's draw: the
    /// ceiling over the player probed in the collision world while the minimap
    /// is up (its state let go while it is not).
    pub fn indoor_probe(&mut self, walker: &mut Walker, dt: f32) {
        if !(crate::settings::map() && self.minimap_up() && !crate::hideui::hidden()) {
            self.map.indoor.idle();
            return;
        }
        let p = walker.cam.walk.phys.position;
        self.map.indoor.probe(&mut walker.scene, [p.x.0, p.y.0, p.z.0], dt);
    }

    /// The minimap's picture inside drawn again when stale (`map::indoor`):
    /// the zones `items` through the game's `renderer`, after `map_frame` and
    /// before the frame's own draw.
    #[allow(clippy::too_many_arguments)]
    pub fn indoor_draw(&mut self, walker: &Walker, renderer: &render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, items: &[render::Draw]) {
        let p = walker.cam.walk.phys.position;
        self.map.indoor_draw(renderer, device, queue, format, items, [p.x.0, p.y.0, p.z.0]);
    }

    /// The map's travel ask (a GM's Ctrl+click, `Map::take_travel_ask`): the
    /// spot asked of the server (`Session::map_travel_to`), which moves a GM's
    /// character there on the ground's floor and says so in the chat, and the
    /// map closed so the GM sees where it lands. Nothing of a server that no
    /// longer offers it.
    fn take_map_travel(&mut self) {
        let Some(spot) = self.map.take_travel_ask() else { return };
        if spot.world < 0 || !self.session.map_travel_to(spot.world as u32, spot.at[0], spot.at[1]) {
            eprintln!("map: no travel asked: the server offers none, or world {}", spot.world);
            return;
        }
        eprintln!("map: travel asked to x {:.0}, z {:.0} in world {}", spot.at[0], spot.at[1], spot.world);
        self.map.close();
    }

    /// Whether the minimap is up (`map::mini`): Extended's Map and Minimap
    /// on, in play where the HUD's quick menus are (no window up, no player
    /// search), the HUD made, the map not up and no loading screen.
    pub fn minimap_up(&self) -> bool {
        crate::settings::minimap() && self.right_hud_up()
    }

    /// Whether the HUD's right side under the quick menus is up: the game's
    /// own play (mode 0, the quick chat's 30, the manual camera's 38), no
    /// search, map or loading screen over it, the HUD made.
    fn right_hud_up(&self) -> bool {
        (self.mode == 0 || self.mode == 30 || self.mode == 38) && !self.search.open && !self.map.open && !self.loading.up() && self.hud.is_some()
    }

    /// The quest tracker's quests while it is up (`tracker`): the Quest
    /// Helper and its Quest Tracker on, where the minimap could be.
    fn tracker_quests(&self) -> Vec<net::session::TrackedQuest> {
        if !crate::settings::quest_tracker() || !self.right_hud_up() {
            Vec::new()
        } else if self.guide_on(self.session.now()) {
            self.guide.estimate.tracker.clone()
        } else {
            // less the quests the player untracked (petition 3013)
            self.quests.untracked.filter(self.session.quest_progress.clone())
        }
    }

    /// The quest marks for the map and the minimap now (`quest_marks_of`).
    fn quest_marks(&self, now: u32) -> Option<&[net::session::QuestMark]> {
        quest_marks_of(&self.session, &self.guide, self.guide_on(now))
    }

    /// The Quest Helper: a server that offers quest marks and the quest
    /// tracker told whether to send them, at once and whenever that changes
    /// (none while a scripted run has the guide make them; the marks only
    /// with the Map on, which shows them). Off from the start, a server is
    /// told nothing, as by a client without them.
    fn agree_quests(&mut self) {
        let forced = self.guide_forced;
        self.session.agree_quest_marks(crate::settings::quest_markers() && crate::settings::map() && !forced);
        self.session.agree_quest_progress(crate::settings::quest_tracker() && !forced);
    }

    /// The guide off for good once this server offers its own quest marks or
    /// tracker; its wait begun once the player is in the world.
    fn guide_wait(&mut self, now: u32) {
        self.server_quests |= !self.guide_forced && (self.session.quest_marks_offer || self.session.quest_progress_offer);
        if self.guide_from.is_none() && self.self_id32().is_some() && !self.loading.up() {
            self.guide_from = Some(now.wrapping_add(GUIDE_WAIT_MS));
        }
    }

    /// Whether the quest guide makes the marks and the tracker: the Quest
    /// Helper on, this server never offered its own in the session (a
    /// scripted run may say it did not), and the wait into the world is over.
    fn guide_on(&self, now: u32) -> bool {
        crate::settings::quest_helper() && !self.server_quests && self.guide_from.is_some_and(|t| now.wrapping_sub(t) as i32 >= 0)
    }

    /// The guide's frame while it is on: the journal, the player and its
    /// items as they are, and the creatures the player hit that lie dead.
    fn guide_frame(&mut self, walker: &Walker, now: u32) {
        if !self.guide_on(now) {
            return;
        }
        self.guide.character(self.player.server_id, &self.dump.player.name);
        let p = &walker.cam.walk.phys.position;
        let journal: Vec<String> = self.quests.titles.iter().map(|t| String::from_utf16_lossy(t)).collect();
        let input = crate::questguide::Input {
            journal: &journal,
            class: self.dump.player.class,
            race: self.dump.player.race,
            level: self.dump.player.level,
            world: self.world_id(),
            at: [p.x.0, p.z.0],
            items: &self.dump.inventory.items,
            tunar: self.dump.player.p34,
        };
        let entities = &self.entities;
        let dead = |id: u32| entities.slots.iter().flatten().find(|e| e.id == id && e.p18 & 2 != 0).and_then(|e| e.creature.as_ref()).map(|c| c.name.clone());
        self.guide.frame(&input, &dead, now);
    }

    /// The game's "You have finished a quest!" (0x0046): the guide's quest
    /// whose line left the journal is finished.
    fn guide_finished(&mut self, now: u32) {
        if !self.guide_on(now) {
            return;
        }
        let journal: Vec<String> = self.quests.titles.iter().map(|t| String::from_utf16_lossy(t)).collect();
        let at = self.dump.player.pos;
        let input = crate::questguide::Input {
            journal: &journal,
            class: self.dump.player.class,
            race: self.dump.player.race,
            level: self.dump.player.level,
            world: self.world_id(),
            at: [at[0], at[2]],
            items: &self.dump.inventory.items,
            tunar: self.dump.player.p34,
        };
        self.guide.finished_notice(&input, now);
    }

    /// What the minimap shows of the entities: every creature and player in
    /// the scene but the player and the group (the minimap draws those as
    /// the map does) and corpses, in its name's colour (`plates`), and the
    /// target.
    ///
    /// A friendly NPC's square is its role's colour (Minimap Colors, Heirloom
    /// petition 3092: `minimapcolor::role`, from its name, its flags, the
    /// server's spell merchants and its quest mark), Default its name's; and
    /// its name and role are the minimap's tooltip under the mouse's pointer
    /// (petition 3093).
    fn mini_view(&self) -> crate::map::mini::MiniView {
        let me = self.self_id32();
        let group: Vec<u32> = self.group.members[..self.group.count()].iter().map(|m| m.id).collect();
        let (colors, mine) = crate::settings::minimap_colors();
        let mine = mine.then_some(self.dump.player.class as u8);
        let mut names = Vec::new();
        let dots = self
            .entities
            .slots
            .iter()
            .flatten()
            .filter(|e| Some(e.id) != me && !group.contains(&e.id) && e.p18 & 2 == 0 && self.in_scene(e))
            .filter_map(|e| {
                let c = e.creature.as_ref()?;
                let at = [e.actor_pos[0], e.actor_pos[2]];
                let npc = crate::minimapcolor::Npc {
                    name: &c.name,
                    npc_flags: c.npc_flags,
                    p256: c.p256,
                    spell_class: self.session.spell_merchants.get(&c.name).copied(),
                    quest_mark: self.session.head_mark(e.id).is_some(),
                };
                let role = crate::minimapcolor::role(&npc, mine);
                if c.npc_flags & 0x80 != 0 && c.p256 < 2 && !c.name.is_empty() {
                    names.push((at, c.name.clone(), role.map_or(String::new(), |r| mini_role_line(r, npc.spell_class))));
                }
                Some((at, role.and_then(|r| crate::minimapcolor::rgba(r, &colors)).unwrap_or_else(|| self.name_color(c))))
            })
            .collect();
        let target = self.actor_pos(self.target).filter(|_| Some(self.target) != me).map(|p| [p[0], p[2]]);
        crate::map::mini::MiniView { dots, target, marks: self.mini_marks(), names, sizing_tip: self.hud_moving() }
    }

    /// The marks on the minimap (`map::mini::Mark`: a kind, a world, a place
    /// and a tooltip), every source's: the map's XP camps and coach stops,
    /// the quests' to take and steps to do. Each source appends its own here;
    /// the minimap draws what it is given (the quests' over the rest, on its
    /// rim while farther).
    fn mini_marks(&self) -> Vec<crate::map::mini::Mark> {
        let mut out = Vec::new();
        // the quests' (`map::quests`, the server's or the guide's), while
        // the Quest Helper and its Quest Markers are on
        if let Some(m) = self.quest_marks(self.session.now()) {
            out.extend(crate::map::quests::mini_marks(m));
        }
        out
    }

    /// Builds the HUD on the viewer's device: the 2D layer, UI.CSF's and
    /// ITEMICON.ESF's surfaces (the item icons the client's icon cache
    /// would stream), ADDART.CSF's (the compass's patch), FX.CSF's damage
    /// font and "ArialUI" out of the loaded files, uploaded the first time
    /// (as the viewer gets its device); then `VIUI` over them, once
    /// SUPPORT's atlas is here. The viewer calls it every frame.
    pub fn attach_ui(&mut self, renderer: &mut render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, lib: &Library) {
        // the art swapped since the layer was made (F9, `era`), or a texture
        // pack turned on or off (`texpack`): the layer and its surfaces made
        // again in the art and the textures now, the HUD's windows kept
        if self.ui_art.is_some_and(|a| a != (lib.view(), crate::texpack::generation())) {
            self.ui_art = Some((lib.view(), crate::texpack::generation()));
            if let Some(hud) = self.hud.as_mut() {
                let (ui, mut assets) = ui_layer(device, queue, format, lib);
                assets.glyphs = Some(crate::pointer::GlyphTable::new(&hud.0));
                hud.1 = assets;
                renderer.ui = Some(ui);
            } else if self.ui_assets.take().is_some() {
                renderer.ui = None;
            }
        }
        if self.hud.is_none() && self.ui_assets.is_none() && (self.ui_textures.is_some() || self.ui_data.is_some()) {
            let (ui, assets) = ui_layer(device, queue, format, lib);
            renderer.ui = Some(ui);
            self.ui_assets = Some(assets);
            self.ui_art = Some((lib.view(), crate::texpack::generation()));
        }
        if self.hud.is_none()
            && self.ui_data.is_some()
            && let Some(assets) = self.ui_assets.take()
        {
            let (atlas, textures) = self.ui_data.take().unwrap();
            let words = self.words.clone().unwrap_or_default();
            let vui = crate::ui::Vui::new(words, textures, atlas);
            let mut assets = assets;
            assets.glyphs = Some(crate::pointer::GlyphTable::new(&vui));
            self.hud = Some((vui, assets, crate::hud::Hud::new()));
            self.wnd_chat = Some(crate::chat::WndChat::new());
        }
        // the texture pack's stand-ins read since, in the layer's place of
        // the surfaces' own (`UiAssets::poll`)
        if let Some(ui) = renderer.ui.as_mut()
            && let Some(assets) = self.hud.as_mut().map(|h| &mut h.1).or(self.ui_assets.as_mut())
        {
            assets.poll(ui, device, queue);
        }
    }

    /// The touch screen's pad over the HUD (`touch.rs`): its discs, and the
    /// atlas's glyphs once SUPPORT's atlas is here.
    pub fn draw_touch(&self, ui: &mut render::ui::Ui, device: &render::wgpu::Device, queue: &render::wgpu::Queue, touch: &mut crate::touch::TouchPad, size: (u32, u32)) {
        let parts = self.hud.as_ref().map(|(vui, assets, _)| (vui, assets));
        crate::touch::draw_pad(ui, device, queue, touch, size, self.window_up(), parts);
    }

    /// The HUD on a frame drawn: on one of the game's (`step`, `frames.rs`)
    /// made again and kept, else the kept quads drawn again; and either way
    /// the damage numbers under it, placed through this frame's view.
    pub fn hud(&mut self, ui: &mut render::ui::Ui, walker: &Walker, time_ms: i64, view_proj: glam::Mat4, size: (u32, u32), step: bool) {
        // the loading screen up or down since the quads kept: made again now
        if step || self.loading.kept != self.loading.up() {
            self.loading.kept = self.loading.up();
            self.draw_hud(ui, walker, time_ms, view_proj, size);
            ui.keep();
        } else {
            ui.again();
        }
        if !self.loading.up() {
            let under = self.damage.place(view_proj, size, |id| self.drawn_at(id));
            ui.quads.splice(0..0, under);
        }
    }

    /// The raid list's rows this frame: the roster's members, its mercs only
    /// with Extended's Raid Mercenaries Shown (the owner, 2026-11-13: "lets
    /// hide mercs from raid group display"; Hidden by default). Hidden, a merc
    /// stays in `group.raid`, so L1's group cycle still reaches it, and the
    /// groups' counts and Move to Group take players alone either way.
    pub(super) fn raid_rows(&self, me: Option<u32>, power_bars: bool) -> Vec<crate::raidlist::Row> {
        let show_mercs = crate::settings::raid_mercs();
        self.group
            .raid
            .iter()
            .filter(|m| show_mercs || !m.merc)
            .map(|m| crate::raidlist::Row {
                id: m.id,
                name: m.name.clone(),
                hp: m.hp,
                // the roster's, with Extended's Power Bars on
                power: power_bars.then_some(m.power),
                is_target: m.id == self.target,
                seen: self.sees_entity(m.id),
                me: Some(m.id) == me,
                marks: self.raid_marks(m.id),
                class: m.class,
                group: m.group,
                dragged: self.raid.drag.is_some_and(|d| d.moved && d.id == m.id),
                merc: m.merc,
            })
            .collect()
    }

    /// The HUD's quads for one of the game's frames (`VIWndGame::OnDrawSelf`),
    /// its windows stepped (their pulses, animations and scrolls count
    /// frames).
    fn draw_hud(&mut self, ui: &mut render::ui::Ui, walker: &Walker, time_ms: i64, view_proj: glam::Mat4, size: (u32, u32)) {
        ui.begin(size);
        if self.pc_window().is_none() { self.pc_windows.clear(); }
        self.bar_follow_tick();
        // the pieces this frame draws, where (`hudlayout`)
        crate::hudlayout::frame_begin();
        // LoadingProgress in place of the game's frame: no HUD, no windows
        if self.loading.up() {
            crate::hudlayout::frame_end();
            let hud = self.hud.as_ref();
            if let Some(assets) = hud.map(|h| &h.1).or(self.ui_assets.as_ref()) {
                let mut r = assets.raster(ui);
                // the Frontiers layout, its logo too; the original game's in
                // the 2002 art (`era`)
                crate::loading::draw_2d(hud.map(|h| &h.0), &mut r, net::session::EXPANSION_FLAGS & 2 != 0 && self.ui_art.map(|a| a.0) != Some(esf::Era::Y2002));
            }
            ui.end();
            return;
        }
        // UpdateGame's manual camera all the way in: `TargetCentre`, its
        // crosshair drawn below (`DrawReticle`)
        let reticle = (self.mode == 38 && walker.cam.effect.manual_terp == F::ONE).then(|| self.target_centre(walker, view_proj));
        // VIWndEdit::OnDrawSelf's `sPadOnly`: a keyboard in use and the
        // options' Soft Keyboard on show the compact face
        let compact = crate::editbox::compact_face(self.keyboard, self.options.compact != 0);
        #[cfg(target_arch = "wasm32")]
        let compact = compact && !self.controller_chat();
        crate::editbox::set_pad_only(compact);
        let under_liquid = walker.cam.walk.is_under_liquid();
        let (start_stats, start_loc) = self.start_view(walker);
        let pc = crate::settings::pc_mode();
        let show_info = self.info_wanted() || (pc && self.hud_moving());
        let info_text = if show_info || self.info_window.open > 0.0 { self.target_info_text() } else { None };
        let me = self.self_id32();
        let find = |id: Option<u32>| self.entities.slots.iter().flatten().find(|e| Some(e.id) == id);
        let me_e = find(me);
        let target = find(Some(self.target));
        // VIClient's frame: a pet with no name takes its creature's
        let pet_e = find(Some(self.pet_id)).filter(|_| self.pet_id != u32::MAX);
        if self.pet_id != u32::MAX && self.pet_name.is_empty() {
            self.pet_name = pet_e.and_then(|e| e.creature.as_ref()).map(|c| c.name.chars().take(23).collect()).unwrap_or_default();
        }
        let pet = (self.pet_id != u32::MAX).then(|| crate::hud::PetState {
            name: self.pet_name.clone(),
            is_target: self.target == self.pet_id,
            creature: pet_e.and_then(|e| e.creature.as_ref().map(|c| (e.p19 as i32, c.flags262 & 4 != 0, c.flags262 & 8 != 0))),
            // the client's own: the effects on it the server sent, those not
            // over yet, for the row under its bar (Extended's Pet Effects)
            effects: self.pet_effects(),
            power: self.session.power_of(self.pet_id),
        });
        let power_bars = crate::settings::power_bars();
        let heading = camera_heading(walker);
        let state = crate::hud::HudState {
            has_self: me_e.is_some(),
            self_hp: me_e.map_or(0, |e| e.p19 as i32),
            power: self.stats.stat[9],
            max_power: self.stats.stat[10],
            level: self.dump.player.level as i32,
            exp: self.dump.player.exp as i32,
            heading,
            chat_open: self.wnd_chat.as_ref().is_some_and(|c| c.mode != 0),
            target_name: target.and_then(|e| e.creature.as_ref()).map(|c| c.name.clone()),
            target_level: self.target_level(crate::settings::target_level()),
            target_hp: target.map_or(0, |e| e.p19 as i32),
            target_effects: self.target_effects(target.filter(|e| e.creature.is_some()).map(|e| e.id)),
            target_info: self.target_info,
            self_targeted_flag: Some(self.target) == me && self.dump.player.p2c > 0,
            pet,
            group_count: self.group.count() as i32,
            group: self.group.members[..self.group.count()]
                .iter()
                .filter(|m| Some(m.id) != me && m.active)
                .map(|m| {
                    let flags = find(Some(m.id)).and_then(|e| e.creature.as_ref()).map_or(0, |c| c.flags262);
                    crate::hud::MemberState { id: m.id, name: m.name.clone(), is_target: m.id == self.target, hp: (m.hp_known != 0).then_some((m.hp, flags & 4 != 0, flags & 8 != 0)), marks: self.raid_marks(m.id), power: self.session.power_of(m.id), effects: self.member_effects(m.id) }
                })
                .collect(),
            raid: self.raid_rows(me, power_bars),
            raid_drop: self.raid_drag_shown().0,
            raid_new_group: self.raid_drag_shown().1,
            patches: self.group.members[..self.group.count()]
                .iter()
                .enumerate()
                .map(|(index, m)| {
                    // the entity's actor while it has one, else channel 0x40's place in this world
                    let actor = if Some(m.id) == me { self.self_at.map(|a| a.0) } else { self.actor_pos(m.id) };
                    let pos = actor.or_else(|| (m.x == self.world_id()).then_some(m.pos));
                    crate::hud::PatchMember { index, id: m.id, pos }
                })
                .collect(),
            self_id: me,
            target: self.target,
            camera: walker.eye.position.to_array(),
            time_ms,
            duel: self.duel_patch(),
            // the map's waypoints on the compass, none with the Map off (one
            // put before it was turned off stays the map's, unshown)
            waypoint: self.map.waypoint(self.world_id()).filter(|_| crate::settings::map()),
            group_waypoint: self.map.group_waypoint(self.world_id()).filter(|_| crate::settings::map()),
            minimap: self.minimap_up(),
            tracker: self.tracker_quests(),
            meter: self.meter_shown(),
            faction: self.faction_shown(),
        };
        let now = self.session.now();
        let dt = ((time_ms - self.hud_last).clamp(0, 250)) as f32 / 1000.0;
        self.hud_last = time_ms;
        let mut actions = Vec::new();
        let mut quick_outs = Vec::new();
        if let Some((mut vui_o, assets, mut hud_o)) = self.hud.take() {
            let (vui, hud) = (&mut vui_o, &mut hud_o);
            vui.time = time_ms;
            // VIClient's m_p4FD28.Process: after the scene, before the windows
            let font = assets.surface(vi::hash::hash_resource_id("damage_font.tga"));
            let (slots, puppets, self_at, me, world) = (&self.entities.slots, &self.puppets, self.self_at, self.self_id32(), self.player.world);
            self.damage.frame(font, time_ms, view_proj, |id| {
                let k = slots.iter().position(|e| e.as_ref().is_some_and(|e| e.id == id))?;
                if Some(id) == me {
                    return self_at.map(|(pos, slot4)| crate::damage::Target { pos, slot4 });
                }
                // an actor (`in_scene`), slot 4 when its body has one
                let e = slots[k].as_ref().filter(|e| e.world as i64 == world)?;
                Some(crate::damage::Target { pos: e.actor_pos, slot4: puppets.get(k).and_then(|p| p.as_ref()).and_then(|p| p.slot4_at) })
            });
            let mut r = assets.raster(ui);
            // A window wider than 4:3 has the HUD at its sides (`Anchor`):
            // the frame, the gauges, the group, the effects and the target's
            // bar at the left (`Hud::draw`); the chat box, the quick menus,
            // the breath gauge and the target's details at the right; the
            // boxes and the menus in the middle, with the frame, and a menu
            // takes back under it what it covers on a 4:3 screen (`end`). A
            // window narrower than 4:3 has them at its top and bottom
            // (`Vertical`): the frame, the gauges, the group, the effects, the
            // quick menus and the breath gauge up with the top; the target's
            // bar and the chat box down with the bottom;
            // the target's details, the boxes and the menus in the middle.
            // DrawReticle, before the HUD: ADDART.CSF's AT_Reticle.tga in the
            // middle of the frame (blend 3, no dither), at full on a new
            // target, then 0.05 less a frame of the game's down to half (the
            // damage numbers, placed again every frame drawn, go under it
            // here; the PS2 draws them after it)
            if let Some(flash) = reticle {
                use vi::ui::Raster;
                let id = vi::ui::icon_id("AT_Reticle");
                if r.has(id) {
                    let (a, next) = reticle_step(self.reticle_alpha, flash);
                    r.ui.anchor = Anchor::Middle;
                    r.blit_full(id, 4, [320 - 16, 224 - 16], 3, a.0);
                    self.reticle_alpha = next;
                }
            }
            // UpdateGame, before the HUD: while dead, "You have died." on a
            // bar in the middle, coming up over its first two seconds
            if let Some(d) = self.death.as_ref() {
                r.ui.anchor = Anchor::Middle;
                let a = (d.time() * 0.5).min(1.0);
                let text = crate::ui::wide(vui.words.get(501, vui.language));
                let w = vui.string_width(&r, &text);
                vui.blit_bar(&mut r, &text, [0.8, 0.8, 0.8, a], [320 - ((w + 50) >> 1), 229], 33, 34, w + 50, 3, a, 0, true);
            }
            hud.draw(vui, &mut r, &state);
            if crate::settings::target_of_target_bar() {
                let moving = self.hud_moving();
                let health = if moving { None } else { self.target_of_target(target) };
                if moving || health.is_some() {
                    crate::hud::draw_target_of_target(vui, &mut r, health);
                }
            }
            // a server's player search (`searchwnd`), drawn where S2 draws
            // it, in `VIWndGame::OnDrawSelf` before the windows it owns (the
            // effects, the chat box); while it is up the player and the
            // camera are held, every frame (its FD13C)
            if self.search.open {
                self.locks = (false, false);
                r.ui.anchor = Anchor::Middle;
                let window = self.pc_window().map(|(key, title)| (crate::pcwindows::begin(&mut r), key, title));
                self.search.draw(vui, &mut r);
                if let Some((layer, key, title)) = window {
                    self.pc_windows.show(&mut r, layer, Some((key, title)));
                }
            }
            r.ui.anchor = Anchor::Left;
            r.ui.vertical = Vertical::Top;
            if crate::influence::shown(self.mode) {
                let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::Effects);
                // the client's own buff window where the server sends its set
                // (`buffwnd`, petition 1761), else the game's strip
                if self.buff_window_on() {
                    self.draw_buffs(vui, &mut r);
                } else {
                    crate::influence::draw(vui, &mut r, &self.effects);
                }
                crate::hudlayout::end(r.ui, m);
            } else if self.buffs.focused() {
                self.buffs.let_go();
            }
            // the Stat Window (`statwnd`, petition 2925), where the effects
            // are shown
            self.stat_panel = None;
            if crate::settings::stat_window() && crate::influence::shown(self.mode) {
                let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::Stats);
                let mut facts = crate::statwnd::facts(&self.stats.stat, &self.stats.base);
                facts.figures = self.session.stat_figures;
                let word = |w: i32| vui.words.get(w, vui.language).to_string();
                self.stat_panel = Some(crate::statwnd::draw(&mut r, &facts, crate::statwnd::TITLE, &word));
                crate::hudlayout::end(r.ui, m);
            }
            // the focus target's window (`focus`, petition 3038), while one holds
            if crate::influence::shown(self.mode)
                && let Some(f) = self.focus_shown()
            {
                let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::Focus);
                crate::focus::draw(&mut r, &f);
                crate::hudlayout::end(r.ui, m);
            }
            // Freecam's notice (`freecam`): how to leave it, at the
            // top in the middle, while its view is the one drawn (not under
            // the start menu's framing of the character)
            if walker.freecam_drawn() {
                crate::freecam::draw(&mut r, self.freecam_key.as_deref());
            }
            r.ui.anchor = Anchor::Right;
            r.ui.vertical = Vertical::Bottom;
            let in_play = matches!(self.mode, 0 | 33);
            if let Some(c) = self.wnd_chat.as_mut() {
                if self.mode != 33 { c.end_history(); }
                // a selection is play's: a window up ends it
                if !in_play {
                    c.clear_selection(false);
                }
                // item links drawn as links, or the line's plain words (`itemlink`)
                c.show_links = crate::settings::item_links();
                // a speaker's name a click's tell, in the PC interface (Heirloom 3140)
                c.click_names = crate::settings::pc_mode();
                // the chat tabs (ticket 1951), each line into its kind's
                let opts = crate::settings::client().display_ui();
                // The configured PC fade owns visibility while enabled: keep
                // the frame and its hit areas available through the delay.
                let arranging = crate::hudlayout::unlocked();
                c.always = crate::chat::WndChat::hold_open(crate::settings::chat_always(), arranging, pc, opts.chat_fade_seconds);
                let screen_width = render::ui::SCREEN_W + 2.0 * r.ui.side();
                let pane_size = |tab| {
                    let percent = crate::hudlayout::piece_scale_percent(Self::chat_piece(tab));
                    crate::chat::ChatSize::from_dimensions(&opts, screen_width * 100.0 / f32::from(percent), crate::settings::chat_pane_size(tab))
                };
                // Chat Text Size (the client's own): every chat window's text,
                // wrapped and laid out at it (`ui::TextScale`)
                let text_size = crate::settings::chat_text_size();
                let text_scale = crate::settings::chat_text_scale();
                let measure = |r: &crate::ui::UiRaster, s: &[u16]| crate::ui::TextScale::width_at(vi::ui::Raster::string_width(r, s), text_scale);
                c.set_text_size(text_size, |s| measure(&r, s));
                c.resize(pane_size(0), |s| measure(&r, s));
                c.opacity = opts.chat_opacity;
                c.typing = self.mode == 2 && self.edit.inline_chat;
                c.set_tabs(opts.chat_tabs, opts.chat_tab_names);
                c.set_wake_on_message(pc && opts.chat_wake_on_message);
                c.set_wake_any_tab(opts.chat_wake_any_tab);
                c.pc_tabs = pc;
                for t in 1..=crate::chat::TABS {
                    c.set_detached(t, pc && opts.chat_detached[t - 1]);
                }
                for (text, color, at, links, name, here) in self.chat_pending.drain(..) {
                    let rr = &r;
                    if here {
                        c.add_line_here(&text, color, at, |s| measure(rr, s), &links, name);
                    } else {
                        c.add_line_named(&text, color, at, |s| measure(rr, s), &links, name);
                    }
                }
                let composing = self.mode == 2 && self.edit.purpose == 0x0B0F_0000;
                let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::Chat);
                let first = r.ui.quads.len();
                {
                    let mut t = crate::ui::TextScale::new(&mut r, text_scale);
                    c.draw(vui, &mut t, now, dt);
                    c.draw_selection(&mut t);
                    c.draw_pane_control(vui, &mut t, pc);
                }
                let alpha = c.fade_alpha(now, opts.chat_fade_seconds, pc, arranging || composing);
                crate::chat::fade_quads(&mut r.ui.quads[first..], alpha);
                crate::hudlayout::end(r.ui, m);
                self.cues.extend(c.cues.drain(..).map(crate::sound::Cue::Ui));
                for t in 1..=crate::chat::TABS {
                    if let Some(pane) = c.pane_mut(t) {
                        if !in_play { pane.clear_selection(false); }
                        pane.show_links = crate::settings::item_links();
                        pane.click_names = crate::settings::pc_mode();
                        pane.opacity = opts.chat_opacity;
                        pane.set_text_size(text_size, |s| measure(&r, s));
                        pane.resize(pane_size(t), |s| measure(&r, s));
                        let m = crate::hudlayout::begin(r.ui, Self::chat_piece(t));
                        let first = r.ui.quads.len();
                        {
                            let mut ts = crate::ui::TextScale::new(&mut r, text_scale);
                            pane.draw(vui, &mut ts, now, dt);
                            pane.draw_selection(&mut ts);
                            pane.draw_pane_control(vui, &mut ts, true);
                        }
                        let alpha = pane.fade_alpha(now, opts.chat_fade_seconds, pc, arranging);
                        crate::chat::fade_quads(&mut r.ui.quads[first..], alpha);
                        crate::hudlayout::end(r.ui, m);
                        self.cues.extend(pane.cues.drain(..).map(crate::sound::Cue::Ui));
                    }
                }
            }
            r.ui.anchor = Anchor::Middle;
            r.ui.vertical = Vertical::Middle;
            // a raid's loot rolls (`raidplay`), under every window; while the
            // player lies dead, over the death's fade instead (below)
            let rolls_over_fade = self.rolls_over_fade();
            if !rolls_over_fade {
                let mark = pc.then(|| crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::RaidPrompts));
                self.run_rolls(vui, &mut r);
                if let Some(m) = mark { crate::hudlayout::end(r.ui, m); }
            }
            // the item links' windows (`itemlink`), at the top middle
            let side = crate::ui::Layout::side(&r);
            self.run_links(vui, &mut r, side);
            // a creature's details (`mobwnd`), over the item links' band
            if self.mobwnd.is_open() && matches!(self.mode, 0 | 33 | 38) && !crate::hideui::hidden() {
                self.mobwnd.draw(vui, &mut r, side);
            }
            let window_layer = (!self.search.open && self.pc_window().is_some()).then(|| crate::pcwindows::begin(&mut r));
            if self.mode == 9 {
                self.priv_chat.draw(vui, &mut r);
            }
            if self.mode == 7 {
                self.response.draw(vui, &mut r);
            }
            if self.mode == 14 {
                self.mbox.draw(vui, &mut r, now as i64);
            }
            quick_outs = self.run_quick(vui, &mut r);
            actions = self.run_start_menu(vui, &mut r, &start_loc);
            self.run_who(vui, &mut r);
            self.run_quests(vui, &mut r);
            self.run_craft(vui, &mut r);
            self.run_trainer(vui, &mut r);
            self.run_class_mastery(vui, &mut r);
            self.run_factions(vui, &mut r);
            self.run_record(vui, &mut r);
            self.run_bestiary(vui, &mut r);
            self.run_merc_windows(vui, &mut r);
            self.run_dyepick(vui, &mut r);
            self.run_npcw(vui, &mut r);
            self.run_duel(vui, &mut r);
            self.run_bank(vui, &mut r);
            self.run_panels(vui, &mut r);
            self.run_guild(vui, &mut r);
            self.run_mail(vui, &mut r);
            self.run_support(vui, &mut r);
            self.run_fishing(vui, &mut r, walker);
            self.run_admin(vui, &mut r);
            self.run_group_search(vui, &mut r, &start_loc);
            self.run_edit(vui, &r);
            if self.mode == 2 {
                let mut cues = Vec::new();
                if self.edit.inline_chat && let Some(chat) = &self.wnd_chat {
                    // the typed line at Chat Text Size, as the box's rows are
                    let text_scale = crate::settings::chat_text_scale();
                    let rect = chat.input_rect(vui, &crate::ui::TextScale::new(&mut r, text_scale));
                    let label = self.inline_label();
                    r.ui.anchor = Anchor::Right;
                    r.ui.vertical = Vertical::Bottom;
                    let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::Chat);
                    self.edit.draw_inline(vui, &mut crate::ui::TextScale::new(&mut r, text_scale), rect, label, now as i64);
                    crate::hudlayout::end(r.ui, m);
                    r.ui.anchor = Anchor::Middle;
                    r.ui.vertical = Vertical::Middle;
                } else {
                    self.edit.draw(vui, &mut r, now as i64, &mut cues);
                }
                self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
            }
            // the spell book: opened, its keys, drawn; what it asks for
            let now_ms = now as i64;
            let expansion = self.session.expansion;
            let bars = self.ability_bars();
            self.book.set_pc_slot_capacity(self.pc_slot_capacity());
            if std::mem::take(&mut self.book_open) {
                self.book.open(vui, &r, expansion, now_ms);
            }
            let mut book_out = Vec::new();
            for (k, down) in std::mem::take(&mut self.book_keys) {
                if self.mode == 5 {
                    book_out.extend(self.book.key(&self.abilities, bars, k, down, now_ms));
                }
            }
            if self.mode == 5 {
                book_out.extend(self.book.draw(vui, &mut r, &self.abilities, self.dump.player.class as i32, bars, now_ms));
            }
            self.book_actions(book_out);
            self.slot_unanswered();
            if let Some(s) = self.start.as_mut() {
                let mut cues = Vec::new();
                s.menu.draw(vui, &mut r, &s.menus, now as i64, &start_stats, &mut cues);
                if s.menu.visible && self.items.visible {
                    let pl = &self.dump.player;
                    let info = crate::infotext::Info {
                        words: &vui.words,
                        inv: &self.dump.inventory,
                        hp: [self.stats.stat[7], self.stats.stat[8], self.stats.stat[9], self.stats.stat[10]],
                        base: &self.stats.base,
                        class: pl.class,
                        level: pl.level,
                        attack_words: &s.attack_words,
                    };
                    self.items.draw(vui, &mut r, &info, &mut cues);
                }
                self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
            }
            if let Some(layer) = window_layer {
                self.pc_windows.show(&mut r, layer, self.pc_window());
            }
            r.ui.anchor = Anchor::Right;
            r.ui.vertical = Vertical::Top;
            // DrawStatus: under water, the breath gauge
            if under_liquid && (self.mode == 0 || self.mode == 36 || self.mode == 38) {
                let at = [430, 50];
                let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::Breath);
                vui.draw_word_ex(&mut r, 911, at[0], at[1], [1.0; 4], true);
                crate::hud::draw_gauge(vui, &mut r, 9, 136, [at[0], at[1] + 19], true, self.dump.player.p30 as f32 / 255.0);
                crate::hudlayout::end(r.ui, m);
            }
            // the target's info window, in the middle of a tall window's right
            r.ui.vertical = Vertical::Middle;
            if show_info && info_text.is_some() {
                self.info_window.open(false);
            } else {
                self.info_window.close(false);
            }
            if self.info_window.is_open() || self.info_window.is_opening() || self.info_window.is_closing() {
                let w = &mut self.info_window;
                match info_text {
                    None => w.close(true),
                    Some(text) => {
                        let mark = pc.then(|| crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::TargetInfo));
                        let text = crate::ui::wide(&text);
                        let lines = w.count_lines(vui, &mut r, &text, 155);
                        w.init(vui, &r, [500, 235], 195, lines, 1);
                        if text.is_empty() {
                            w.close(true);
                        }
                        w.draw(vui, &mut r);
                        let c = [1.0, 1.0, 1.0, w.open];
                        w.text_box(vui, &mut r, &text, 20, 0, w.size[0] - 40, lines, c, 3);
                        if let Some(m) = mark { crate::hudlayout::end(r.ui, m); }
                    }
                }
            }
            r.ui.vertical = Vertical::Top;
            // UpdateQuickBars, then the menu up (the HUD's, in play; L2's
            // menus open over it without `UpdateMode`, so it stays up there;
            // a server's player search hides them while it is up)
            if (self.mode == 0 || self.mode == 30 || self.mode == 38 || self.mode == 43) && !self.search.open {
                let bars = self.hud_bars();
                self.hud_menus.build(&self.abilities, &self.dump.inventory, &self.gear, bars);
                // the item quick slots' items' own icons (Item Slot Icons,
                // petitions 2926, 2928)
                let item_flags = self.session.expansion & net::session::EXPANSION_FLAGS;
                self.hud_menus.set_item_art(&self.dump.inventory, item_flags);
                let second_item_slots = self.second_item_slots().unwrap_or_default();
                self.hud_menus.set_second_item_entries(&self.dump.inventory, second_item_slots, item_flags);
                if crate::binds::pc_shortcuts() {
                    let held = self.carried_gem();
                    self.hud_menus.sync_pc_slots(&self.abilities, held);
                }
                // the character's macro gems on the slots no spell is on
                // (`macrogems`, the client's own)
                self.macro_gems.character(self.player.server_id, &self.dump.player.name);
                self.hud_menus.place_macros(&self.macro_gems.on);
                let held_text = self.macro_held_text();
                let abilities = &self.abilities;
                let inventory = &self.dump.inventory.items;
                let gear = &self.gear;
                let macro_gems = &self.macro_gems;
                let name = |msg: u32, id: i64| -> Vec<u16> {
                    match msg {
                        0x08060000 => abilities.get(&id).map(|a| crate::ui::wide(&a.name)).unwrap_or_default(),
                        0x02030000 => inventory.get(id as usize).map(|it| crate::ui::wide(&it.item.name)).unwrap_or_default(),
                        crate::itemquickbar::USE => second_item_slots.get(id as usize).copied().flatten()
                            .and_then(|i| inventory.get(i))
                            .map(|it| crate::ui::wide(&it.item.name))
                            .unwrap_or_default(),
                        crate::gear::MSG => crate::ui::wide(&gear.name(id, &vui.words, vui.language)),
                        crate::macrogems::MSG => macro_gems.get(id).map(|g| g.name.clone()).unwrap_or_default(),
                        _ => Vec::new(),
                    }
                };
                // Stacked Spell Bars (ticket 1913): every bar shown in rows
                // above the chat box, stacked or in two columns (Spell Bar
                // Layout, 2026-11-18), no name bar; a piece of their own to
                // move (petition 5229), not the chat box's
                self.hud_menus.stacked = self.stacked_bars();
                // played with a controller (no key, mouse or finger last):
                // the selection's name over the bars (petition 2457)
                self.hud_menus.named = !self.keyboard && !self.touched;
                // Spell Cooldowns (petition 2946): the lockouts as of now
                self.hud_menus.cooldowns.now = self.session.now() as i64;
                self.hud_menus.cooldowns.shown = crate::settings::spell_cooldowns();
                if self.hud_menus.stacked {
                    let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
                    r.ui.anchor = Anchor::Right;
                    r.ui.vertical = Vertical::Bottom;
                    let chat_size = self.wnd_chat.as_ref().map_or(crate::chat::ChatSize::ORIGINAL, |c| c.size);
                    // above the box as tall as Chat Text Size makes it
                    let [left, top] = chat_size.full_top_left(vui, &crate::ui::TextScale::new(&mut r, crate::settings::chat_text_scale()));
                    // the Utility Bars (2026-11-18): the item quick slots and
                    // the weapon sets the carousel held, a piece of their own,
                    // at the upper left or on the chat box under the spell
                    // bars (Utility Bar Layout)
                    let utility = crate::settings::utility_layout();
                    let pc = crate::binds::pc_shortcuts();
                    let lift = crate::hudmenu::HudMenus::utility_height(bars, utility);
                    let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::SpellBars);
                    if pc {
                        self.hud_menus.draw_pc_bars(vui, &mut r, 440, 150, bars, crate::settings::pc_action_rows() as usize);
                    } else {
                        self.hud_menus.draw_stacked(vui, &mut r, top - lift, left, bars, crate::settings::spell_bar_layout());
                    }
                    // the name not counted in the piece: against the screen's
                    // edge it moves, the bars do not (petition 2547)
                    let screen = crate::hudlayout::screen_x(r.ui, &m);
                    let m = crate::hudlayout::seal(r.ui, m);
                    self.hud_menus.draw_name(vui, &mut r, now as i64, false, Some(screen), &name);
                    if pc { self.hud_menus.draw_hover_name(vui, &mut r, Some(screen), &name); }
                    if let Some(t) = &held_text { self.hud_menus.draw_held(vui, &mut r, t, Some(screen)); }
                    crate::hudlayout::end(r.ui, m);
                    if utility == crate::hudmenu::UtilityLayout::UpperLeft {
                        r.ui.anchor = Anchor::Left;
                        r.ui.vertical = Vertical::Top;
                    }
                    let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::UtilityBars);
                    let at = match utility {
                        crate::hudmenu::UtilityLayout::UpperLeft => crate::hudmenu::UPPER_LEFT_AT,
                        crate::hudmenu::UtilityLayout::Below if pc => [469, 270],
                        crate::hudmenu::UtilityLayout::Below => [left, top],
                    };
                    let utility_bars = if pc { crate::hudmenu::Bars { gear: false, ..bars } } else { bars };
                    self.hud_menus.draw_utility(vui, &mut r, utility_bars, utility, at);
                    let screen = crate::hudlayout::screen_x(r.ui, &m);
                    let m = crate::hudlayout::seal(r.ui, m);
                    self.hud_menus.draw_name(vui, &mut r, now as i64, true, Some(screen), &name);
                    // the cell under the mouse named (petitions 2926, 2928)
                    self.hud_menus.draw_utility_hover_name(vui, &mut r, Some(screen), &name);
                    crate::hudlayout::end(r.ui, m);
                    if pc && bars.gear {
                        r.ui.anchor = Anchor::Right;
                        r.ui.vertical = Vertical::Bottom;
                        let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::EquipmentBar);
                        self.hud_menus.draw_equipment(vui, &mut r, bars, [469, 306]);
                        let screen = crate::hudlayout::screen_x(r.ui, &m);
                        let m = crate::hudlayout::seal(r.ui, m);
                        self.hud_menus.draw_equipment_name(vui, &mut r, now as i64, Some(screen), &name);
                        crate::hudlayout::end(r.ui, m);
                    } else {
                        self.hud_menus.hide_equipment();
                    }
                    (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
                } else {
                    self.hud_menus.hide_utility();
                    let m = crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::QuickMenus);
                    self.hud_menus.draw(vui, &mut r, now as i64, &name);
                    // a macro gem held: the banner not counted in the piece,
                    // kept on the screen
                    let screen = crate::hudlayout::screen_x(r.ui, &m);
                    let m = crate::hudlayout::seal(r.ui, m);
                    if let Some(t) = &held_text { self.hud_menus.draw_held(vui, &mut r, t, Some(screen)); }
                    crate::hudlayout::end(r.ui, m);
                }
            } else {
                self.hud_menus.hide_utility();
                self.hud_menus.stacked = false;
            }
            // the buff's name box over the bars (petition 2944)
            if crate::influence::shown(self.mode) && self.buff_window_on() {
                let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
                r.ui.anchor = Anchor::Left;
                r.ui.vertical = Vertical::Top;
                self.draw_buff_info(vui, &mut r);
                (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
            }
            // DrawFade's alpha (drawn last, below), stepped once a frame. While
            // the player lies dead with a loot roll or the ready check up, its
            // black goes here instead, under their strips, so the death's fade
            // does not hide them (`raidplay::rolls_over_fade`)
            let fade = self.fade.step(dt);
            if rolls_over_fade {
                if let Some(tex) = assets.white {
                    draw_fade(r.ui, tex, fade);
                }
                let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
                r.ui.anchor = Anchor::Middle;
                r.ui.vertical = Vertical::Middle;
                let mark = pc.then(|| crate::hudlayout::begin(r.ui, crate::hudlayout::Piece::RaidPrompts));
                self.run_rolls(vui, &mut r);
                if let Some(m) = mark { crate::hudlayout::end(r.ui, m); }
                (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
            }
            // Move HUD (`hudlayout`): the pieces outlined and named, the bar
            // at the top with Lock and Reset, over everything but the fade
            crate::hudlayout::frame_end();
            if self.hud_moving() {
                crate::hudlayout::draw_moving(&mut r);
            } else {
                crate::hudlayout::set_buttons(Vec::new());
            }
            self.draw_cursor_gem(vui, &mut r, size);
            // `EQOA_GLYPHS=1`: the button glyphs drawn, whenever they change
            if std::env::var_os("EQOA_GLYPHS").is_some() && r.glyphs.list != self.glyphs.list {
                let list: Vec<String> = r.glyphs.list.iter().map(|g| format!("{} {:?}", crate::input::key_name(g.key), g.rect.map(|v| v as i32))).collect();
                eprintln!("glyphs (mode {}): {}", self.mode, list.join(", "));
            }
            self.glyphs = std::mem::take(&mut r.glyphs);
            self.bars = std::mem::take(&mut r.bars);
            // DrawFade, last, as `Process` draws it after every window: black
            // over the whole screen at the fade's alpha (the game's spans the
            // wide edges; here past the 4:3 frame's sides)
            if !rolls_over_fade
                && let Some(tex) = assets.white
            {
                draw_fade(r.ui, tex, fade);
            }
            // a Hardcore character's fall (`net::hardcore`), over the black:
            // its lines in the middle, the first in red
            if let Some(f) = self.hc_fall.as_ref() {
                r.ui.anchor = Anchor::Middle;
                for (i, l) in hardcore_fall_lines(f).iter().enumerate() {
                    let c = if i == 0 { [1.0, 0.3, 0.3, 1.0] } else { [0.9, 0.9, 0.9, 1.0] };
                    vui.draw_centered_string_ex(&mut r, &crate::ui::wide(l), 320, 190 + 24 * i as i32, c, 0, true);
                }
            }
            r.ui.end();
            self.hud = Some((vui_o, assets, hud_o));
        } else {
            crate::hudlayout::frame_end();
            self.bars.clear();
        }
        self.start_actions(actions);
        self.quick_outs(quick_outs);
        self.sync_shortcuts();
        self.pump_keys();
    }

    /// Same Shortcuts on Every Character (Piedpiper's ticket 1987), once the
    /// world entry's menus are in and the row is on: the account's menus
    /// given to this character (shown, and sent so the server keeps them as
    /// its own, `quickchat::sync_messages`: nothing when they are the same);
    /// an account with none kept takes this character's, once. Off, nothing:
    /// each character's own, as the server keeps them.
    fn sync_shortcuts(&mut self) {
        if !crate::settings::client().shared_shortcuts {
            self.shortcuts.1 = false;
            return;
        }
        if !self.shortcuts.0 || self.shortcuts.1 || !crate::settings::account_known() {
            return;
        }
        self.shortcuts.1 = true;
        let kept = crate::settings::account_shortcuts().map(|b| crate::quickchat::from_shared_text(&String::from_utf8_lossy(&b))).filter(|s| !s.is_empty());
        let Some(recs) = kept else {
            self.keep_shortcuts();
            crate::say("shortcuts: this character's quick-chat menus kept for the account");
            return;
        };
        let mut want = vi::textset::TextSets::default();
        want.load(&recs);
        let msgs = crate::quickchat::sync_messages(&self.quick.sets, &want);
        if !msgs.is_empty() {
            crate::say(&format!("shortcuts: the account's quick-chat menus given to this character ({} messages)", msgs.len()));
            for m in &msgs {
                self.session.send(m);
            }
            self.quick.sets = want;
        }
    }

    /// The quick-chat menus as they stand kept for the account, while Same
    /// Shortcuts on Every Character is on (an edit, `DefaultTextSets`).
    fn keep_shortcuts(&mut self) {
        if !crate::settings::client().shared_shortcuts || !self.shortcuts.0 {
            return;
        }
        if let Err(e) = crate::settings::set_account_shortcuts(crate::quickchat::shared_text(&self.quick.sets).as_bytes()) {
            crate::say(&format!("shortcuts: not kept for the account: {e}"));
        }
    }

    /// Where the creature `id` is drawn this frame, which its damage numbers
    /// float from (`damage::place`): the player's walk (`self_at`), another's
    /// actor (`actor_pos`), as `Process`'s `GetActorPos` takes them.
    fn drawn_at(&self, id: u32) -> Option<[f32; 3]> {
        if Some(id) == self.self_id32() {
            return self.self_at.map(|s| s.0);
        }
        self.actor_pos(id)
    }

    /// An entity's actor position, while it has an actor (`in_scene`).
    fn actor_pos(&self, id: u32) -> Option<[f32; 3]> {
        self.entities.slots.iter().flatten().find(|e| e.id == id).filter(|e| self.in_scene(e)).map(|e| e.actor_pos)
    }

    /// Whether the entity has an actor in the scene, as every one in the
    /// scene's dimension has on a PS2 (`VIEntity::OnWorldLoaded`: the
    /// world it is in, the channel's byte, is the one loaded): one with no
    /// model too, whose actor holds the null sprite (`VIClientPart06D00::
    /// Create`), so `CycleTarget` and `TargetCentre` take it, the rings go
    /// round it and its numbers float over it, where no body is drawn (F3
    /// 20261024-203920: the reference server's Ice Statue in Geyvax Cave, model 0,
    /// targetable only on a PS2).
    fn in_scene(&self, e: &net::entity::Entity) -> bool {
        e.world as i64 == self.player.world
    }

    /// Where the rings go round a target whose body draws nothing (no puppet)
    /// but has an actor: the top of its sprite's box, as the actor is scaled.
    /// `TrackTarget` puts them at a non-character's position, its origin: the
    /// reference server's blocker (CHAR.ESF's 0x6F412342, a cube of collision
    /// centred on its origin) stood in for a sign or a statue has its origin at
    /// the ground, half its box under it, and the rings lay in the dirt there
    /// (Heirloom petition 3470: Isle of Dread's Graumord signpost, a blocker of
    /// 0.6 inside the village sign; the owner approved lifting them). A target
    /// that draws is the game's: its slot 4, or its position.
    fn blocker_ring_at(&self, walker: &Walker, slot: usize, pos: [f32; 3]) -> Option<[f32; 3]> {
        if self.puppets.get(slot).is_some_and(|p| p.is_some()) {
            return None;
        }
        let a = walker.scene.actors.get(self.actors.get(slot)?.as_ref()?.actor)?;
        let sp = walker.scene.sprites.get(a.sprite?)?;
        let top = (sp.bbox.max.y * a.scale).0;
        (top > 0.0).then_some([pos[0], pos[1] + top, pos[2]])
    }

    /// The slot's character's slot 4 (`CalcSlotWorldTransform(4)`), when its
    /// body is a character's: none for a creature with no body.
    fn slot4_of(&self, slot: usize) -> Option<[f32; 3]> {
        self.puppets.get(slot)?.as_ref().and_then(|p| p.sprite.as_ref().and(p.slot4_at))
    }

    /// NPC/PC Display and Distance against the server's offer
    /// (`net::session::OP_ENTITY_VIEW`): the slots read are the player's
    /// number within the server's most, the game's 24 from a server that
    /// offered none (the reference server, eqoa.live), and a server that offered is told
    /// both whenever either changes (it fills that many from that far from
    /// its next pass; what was past a lowered number is dropped here at once,
    /// and its puppets with it). The view distance draws farther on any
    /// server (`lod::view_dist`); only one that offered sends from farther.
    /// The effects on the pet the server sent (`Session::agree_pet_effects`, which
    /// each frame tells it what Extended's Pet Effects says), those not over now:
    /// their icons in their order, for the row under the pet's bar. None with the
    /// row off, from a server that sends none (the reference server, eqoa.live), or with no
    /// pet; the game shows a pet's effects nowhere, and nor does this client
    /// anywhere else.
    /// With the buff window up they are its third row instead (`buffwnd`).
    fn pet_effects(&self) -> Vec<u32> {
        if !crate::settings::pet_effects() || self.buff_window_on() {
            return Vec::new();
        }
        self.session.pet_effects_left(self.session.now()).into_iter().map(|(icon, _)| icon).collect()
    }

    /// The effects on group member `id` the server sent (`Session::agree_group_effects`,
    /// which each frame tells it what Extended's Group Effects says): their icons in
    /// their order, drawn tiny beside the member's gauges (`hud::member_effects_pieces`),
    /// each with its name and its time left now where the server sends them
    /// (petition 2962), counted down from the set. None with the row off or from a
    /// server that sends none; the game shows another's effects nowhere.
    fn member_effects(&self, id: u32) -> Vec<crate::hud::MemberFx> {
        if !crate::settings::group_effects() {
            return Vec::new();
        }
        let now = self.session.now();
        self.session.effects_of(id, now).into_iter().map(|e| crate::hud::MemberFx { icon: e.icon, name: e.name, left_ms: e.left_ms }).collect()
    }

    /// Debuff Icons in the target box (Heirloom petition 3020): the player's
    /// effects on targeted creature `id` the server sent, with their names and
    /// times left, while Extended's Debuff Icons says Target Window (the
    /// default); none otherwise, or for no creature targeted.
    fn target_effects(&self, id: Option<u32>) -> Vec<crate::hud::MemberFx> {
        let Some(id) = id.filter(|_| crate::settings::debuff_icons() == crate::settings::DebuffIcons::Target) else { return Vec::new() };
        let now = self.session.now();
        self.session.npc_debuffs_of(id, now).into_iter().map(|e| crate::hud::MemberFx { icon: e.icon, name: e.name, left_ms: e.left_ms }).collect()
    }

    /// Number Colors: the server told to tag the numbers while a row is not
    /// Default, and to stop when every one is (`numcolor::wanted`); also
    /// while Mercenary Numbers is off, whose numbers the tags tell.
    fn agree_number_tags(&mut self) {
        let want = crate::numcolor::wanted(&crate::settings::number_colors()) || self.merc_numbers_hidden();
        self.session.agree_number_tags(want);
        self.options_wnd.mercs = self.session.mercs.is_some();
    }

    /// Spell Effects: a server that offered to hear it told the client's
    /// number at once and whenever the row moves (24, the PS2's; more, and it
    /// may send its PC-only visuals).
    fn agree_spell_effects(&mut self) {
        self.session.agree_spell_effects(crate::settings::spell_effects() as u8);
    }

    /// The DPS Meter: the server told what the Extended row says (off, the
    /// fights kept forgotten); a reset Extended asked done; and the Combat
    /// page's note while this server keeps no meter.
    fn agree_dps_meter(&mut self) {
        let want = crate::settings::dps_meter();
        self.session.agree_dps_meter(want);
        if !want {
            self.meter = Default::default();
        }
        if crate::dpsmeter::take_reset() {
            self.dps_reset();
        }
        let note = (!self.session.dps_meter_offer).then_some("This server keeps no meter");
        if self.options_wnd.meter_note.as_deref() != note {
            self.options_wnd.meter_note = note.map(str::to_string);
        }
        // a meter of damage alone (layout 1): no healing or power to show
        let heal_note = (self.session.dps_meter_offer && self.session.dps_meter_layout < 2).then_some("This server's meter counts damage alone");
        if self.options_wnd.meter_heal_note.as_deref() != heal_note {
            self.options_wnd.meter_heal_note = heal_note.map(str::to_string);
        }
        self.options_wnd.meter_merc_note = (self.session.dps_meter_offer && self.session.dps_meter_layout < net::session::DPS_METER_MERC_LINES)
            .then_some("Mercenary breakdown requires a newer server");
        self.options_wnd.meter_merc_rows_note = (self.session.dps_meter_offer && self.session.dps_meter_layout < net::session::DPS_METER_MERC_ROWS)
            .then_some("Each merc's own row requires a newer server");
    }

    /// The Faction Tracker: the character's followed faction read, the server
    /// told it (none while the row is off), and the page's note.
    fn agree_faction_track(&mut self) {
        self.faction_follow.character(self.player.server_id, &self.dump.player.name);
        let (on, _) = crate::settings::faction_track();
        let name = if on { self.faction_follow.name().to_string() } else { String::new() };
        self.session.agree_faction_track(&name);
        let note = if !self.session.faction_track_offer {
            "This server keeps no faction tracker".to_string()
        } else if self.faction_follow.name().is_empty() {
            "Pick a faction in the faction window (Track), or /track faction <name>".to_string()
        } else {
            format!("Tracking {}", self.faction_follow.name())
        };
        if self.options_wnd.faction_note.as_deref() != Some(note.as_str()) {
            self.options_wnd.faction_note = Some(note);
        }
    }

    /// Follows `name` on the HUD ("" none), kept for the character; `on`
    /// turns the Faction Tracker on with it. A line says so.
    fn follow_faction(&mut self, name: &str, on: bool) {
        self.faction_follow.character(self.player.server_id, &self.dump.player.name);
        self.faction_follow.set(name);
        self.faction_heard = None;
        self.faction_page_heard();
        let line = if name.trim().is_empty() {
            "No faction is tracked.".to_string()
        } else {
            if on {
                crate::settings::set_client(crate::settings::ClientOptions { faction_track: true, ..crate::settings::client() });
            }
            if self.session.faction_track_offer {
                format!("Tracking faction: {}.", name.trim())
            } else {
                format!("Tracking faction: {} (this server keeps no faction tracker; it shows on servers that do).", name.trim())
            }
        };
        self.add_chat(line, [1.0; 4]);
    }

    /// The server's word on the followed faction: its standing, by the
    /// faction's own name (a part typed becomes the whole name, kept), or that
    /// the words name no one faction.
    fn faction_track_heard(&mut self, known: bool, name: String, standing: i32) {
        let followed = self.faction_follow.name().to_string();
        if followed.is_empty() {
            return;
        }
        if known && !name.trim().is_empty() && !name.trim().eq_ignore_ascii_case(&followed) {
            // `/track faction militia`: the faction it names, by its own name
            self.faction_follow.set(&name);
        } else if !known && !name.trim().eq_ignore_ascii_case(&followed) {
            return; // an answer to words since changed
        }
        let name = if known { name } else { followed };
        self.faction_heard = Some(crate::factiontrack::Heard { name, standing, known });
    }

    /// The faction window's page, when it lists the followed faction: its
    /// standing heard.
    fn faction_page_heard(&mut self) {
        let followed = self.faction_follow.name();
        if followed.is_empty() || !self.factions.ready {
            return;
        }
        if let Some((n, v)) = self.factions.list.iter().find(|(n, _)| String::from_utf16_lossy(n).trim().eq_ignore_ascii_case(followed)) {
            self.faction_heard = Some(crate::factiontrack::Heard { name: String::from_utf16_lossy(n).trim().to_string(), standing: *v, known: true });
        }
    }

    /// What the faction tracker shows while it is up: the row on, a faction
    /// followed and heard, a server that keeps a tracker, the HUD's right side
    /// up.
    fn faction_shown(&self) -> Option<crate::factiontrack::Shown> {
        let (on, style) = crate::settings::faction_track();
        let followed = self.faction_follow.name();
        if !on || followed.is_empty() || !self.session.faction_track_offer || !self.right_hud_up() {
            return None;
        }
        let heard = self.faction_heard.clone().filter(|h| h.is(followed))?;
        Some(crate::factiontrack::Shown { heard, style })
    }

    /// `/track faction <name>`, `/track off`, `/track on`.
    fn track_command(&mut self, arg: &str) {
        use crate::factiontrack::Command;
        match crate::factiontrack::command(arg) {
            Command::Faction(name) => self.follow_faction(&name, true),
            Command::Stop => self.follow_faction("", false),
            Command::On => {
                crate::settings::set_client(crate::settings::ClientOptions { faction_track: true, ..crate::settings::client() });
                let line = if self.faction_follow.name().is_empty() { crate::factiontrack::HELP.to_string() } else { format!("Tracking faction: {}.", self.faction_follow.name()) };
                self.add_chat(line, [1.0; 4]);
            }
            Command::Help => self.add_chat(crate::factiontrack::HELP.to_string(), [1.0; 4]),
        }
    }

    /// Whether the HUD's pieces move now (`hudlayout`): Move HUD on, in play
    /// with no window up and the HUD shown.
    pub fn hud_moving(&self) -> bool {
        crate::hudlayout::unlocked() && self.mode == 0 && !self.search.open && !self.map.open && !crate::hideui::hidden() && !self.loading.up()
    }

    fn pc_window(&self) -> Option<(i32, &'static str)> {
        if !crate::settings::pc_mode() || self.map.open || self.loading.up() { return None; }
        if self.search.open { return Some((1000, "Player Search")); }
        if self.mode == 13 && self.items.visible { return Some((1013, "Inventory")); }
        let title = match self.mode {
            0 | 33 | 36 | 38 => return None,
            2 if self.edit.inline_chat => return None,
            2 => "Text Entry",
            5 => "Spell Book",
            6 => "Recipes",
            7 | 9 => "Conversation",
            11 => "Bank",
            12 => "Trainer",
            13 => "Start Menu",
            14 => "Message",
            17 | 18 => "Friends",
            20 | 21 => "Guild",
            22 => "Quests",
            26 => "Ignore List",
            30 => "Quick Chat",
            34 => "Options",
            35 => "Who",
            37 => "Experiment",
            40 => "Class Mastery",
            41 => "Factions",
            recordplay::MODE => "Character Record",
            bestiaryplay::MODE => "Bestiary",
            crate::memoryboard::MODE => "Board of Memories",
            // The model preview uses the disc's frame coordinates.
            crate::mercenarymenu::MODE => return None,
            mercplay::ITEMS_MODE => "Mercenary Equipment",
            mercplay::SPELLS_MODE => "Mercenary Spells",
            dyeplay::MODE => "Dye",
            _ => "Game Window",
        };
        Some((self.mode, title))
    }

    /// A press (the mouse's left button, a finger) at window pixels `at`
    /// while the HUD moves: true when it was Move HUD's (a piece picked up,
    /// the bar's Lock or Reset), and so nothing else's.
    pub fn hud_press(&mut self, at: [f32; 2], size: (u32, u32)) -> bool {
        use crate::hudlayout::{Beyond, Button, Press};
        let f = render::ui::frame_from_window(size, at);
        if matches!(self.mode, 0 | 33 | 38) && !self.search.open && !crate::hideui::hidden() && self.links.press(f) { return true; }
        if self.bar_press(at, size) { return true; }
        let key = self.pc_window().map(|(id, _)| id);
        if self.pc_windows.press(key, f) { return true; }
        // the dyers' colour picker up: every press is its (`dyeplay`)
        if self.dyepick_owns() {
            return self.pc_windows.input(key, f).is_none_or(|p| self.dyepick_press(p));
        }
        if !self.hud_moving() {
            // a raid list's row held to move it (`raidplay`, petition 1687)
            return self.raid_drag_press(f);
        }
        match crate::hudlayout::press(f, Beyond::of(size)) {
            Press::None => false,
            Press::Piece(_) => true,
            Press::Button(b) => {
                self.cues.push(crate::sound::Cue::Ui(8));
                if b == Button::Reset {
                    self.add_chat("The HUD is back where the game puts it.".to_string(), [1.0; 4]);
                }
                true
            }
        }
    }

    /// The pointer at window pixels `at` while a piece is dragged: it goes
    /// with it. False with none dragged.
    pub fn hud_drag(&mut self, at: [f32; 2], size: (u32, u32)) -> bool {
        let f = render::ui::frame_from_window(size, at);
        if self.links.drag(f) { return true; }
        if self.bar_drag(at, size) { return true; }
        let key = self.pc_window().map(|(id, _)| id);
        if self.pc_windows.drag(key, f) { return true; }
        if self.dyepick_owns() && self.pc_windows.input(key, f).is_some_and(|p| self.dyepick_drag(p)) {
            return true;
        }
        if !crate::hudlayout::dragging() {
            return self.raid_drag_move(render::ui::frame_from_window(size, at));
        }
        crate::hudlayout::drag_to(render::ui::frame_from_window(size, at), crate::hudlayout::Beyond::of(size));
        true
    }

    /// A press (the mouse's left button, a finger) at window pixels `at` on a
    /// scroll bar's knob (`scrollbar`): the chat box's (and its panes') history
    /// goes where the pointer holds the knob, a window's list follows by the
    /// d-pad's steps (`bar_follow_tick`); a press on the chat's track pages it.
    /// True when it was a bar's.
    fn bar_press(&mut self, at: [f32; 2], size: (u32, u32)) -> bool {
        use crate::scrollbar::{Follow, SLOP};
        let f = render::ui::frame_from_window(size, at);
        let pt = (at[0] as f64, at[1] as f64);
        // the chat box, in play or in its history, as `chat_press` has it
        let lines = ((self.mode == 0 && !self.search.open) || self.mode == 33) && !crate::hideui::hidden();
        if lines && !self.links.covers(f) {
            let now = self.session.now();
            if let Some(c) = self.wnd_chat.as_mut() {
                for t in (1..=crate::chat::TABS).rev() {
                    let p = Self::chat_pane_point(pt, size, t);
                    if let Some(pane) = c.pane_mut(t)
                        && pane.bar_press(p)
                    {
                        pane.activity(now);
                        return true;
                    }
                }
                if c.bar_press(Self::chat_point(pt, size)) {
                    c.activity(now);
                    return true;
                }
            }
        }
        // a window's: its knob, as drawn (the chat's is not among them)
        if !self.bars.is_empty() && self.mode != 0 {
            let key = self.pc_window().map(|(id, _)| id);
            if let Some(w) = self.pc_windows.input(key, f)
                && let Some(g) = Follow::press(&self.bars, w, SLOP)
            {
                self.bar_follow = Some(g);
                return true;
            }
        }
        false
    }

    /// The pointer at window pixels `at` while a knob is held: false with none.
    fn bar_drag(&mut self, at: [f32; 2], size: (u32, u32)) -> bool {
        let pt = (at[0] as f64, at[1] as f64);
        let mut took = false;
        if let Some(c) = self.wnd_chat.as_mut() {
            for t in 1..=crate::chat::TABS {
                let p = Self::chat_pane_point(pt, size, t);
                if let Some(pane) = c.pane_mut(t).filter(|p| p.bar_dragging()) {
                    took |= pane.bar_moved(p);
                }
            }
            if c.bar_dragging() {
                took |= c.bar_moved(Self::chat_point(pt, size));
            }
        }
        if self.bar_follow.is_some() {
            let key = self.pc_window().map(|(id, _)| id);
            if let Some(w) = self.pc_windows.input(key, render::ui::frame_from_window(size, at))
                && let Some(g) = self.bar_follow.as_mut()
            {
                g.moved(w);
            }
            took = true;
        }
        took
    }

    /// The knob let go. False with none held.
    fn bar_release(&mut self) -> bool {
        let mut took = self.bar_follow.take().is_some();
        if let Some(c) = self.wnd_chat.as_mut() {
            for t in 1..=crate::chat::TABS {
                if let Some(pane) = c.pane_mut(t) {
                    took |= pane.bar_release();
                }
            }
            took |= c.bar_release();
        }
        took
    }

    /// A frame's start with a window's knob held: the key (Up or Down) that
    /// brings its list a step to the pointer, as the d-pad would.
    fn bar_follow_tick(&mut self) {
        use crate::scrollbar::Step;
        let Some(g) = self.bar_follow.as_mut() else { return };
        // a key still being let go is the last step's: its answer is not drawn yet
        if self.held.is_some() || !self.key_queue.is_empty() {
            return;
        }
        match g.tick(&self.bars) {
            Step::Key(k) => self.press(&[k]),
            Step::Wait => {}
            Step::Gone => self.bar_follow = None,
        }
    }

    /// The press let go: a dragged piece stays, kept. False with none.
    pub fn hud_release(&mut self) -> bool {
        self.bar_release() || self.links.release() || self.pc_windows.release() || self.dyepick_release() || crate::hudlayout::release() || self.raid_drag_release()
    }

    /// The meter cleared, and the server told to drop the fight under way.
    fn dps_reset(&mut self) {
        self.meter.reset();
        self.session.reset_dps_meter();
    }

    /// What the DPS meter's panel shows while it is up: the DPS Meter on, a
    /// server that keeps one, the HUD's right side up (`right_hud_up`).
    fn meter_shown(&self) -> Option<crate::dpsmeter::Shown> {
        let c = crate::settings::client();
        (c.dps_meter && self.session.dps_meter_offer && self.right_hud_up()).then(|| {
            let hide_mercs = (self.session.dps_meter_layout >= net::session::DPS_METER_MERC_LINES).then_some(c.dps_hide_mercenary);
            let own_rows = self.session.dps_meter_layout >= net::session::DPS_METER_MERC_ROWS && c.dps_merc_rows;
            let s = self.meter.shown_with(c.dps_view, &self.pet_name, c.dps_columns, c.dps_sort, hide_mercs, own_rows);
            crate::dpsmeter::Shown { most_rows: c.dps_lines, ..s }
        })
    }

    /// The meter's other view (Fight or Overall), from its list's top.
    fn dps_toggle_view(&mut self) {
        let mut c = crate::settings::client();
        c.dps_view = c.dps_view.other();
        crate::settings::set_client(c);
        self.meter.first = 0;
    }

    /// A click or a tap on the DPS meter (`hud::Pick::Meter`): its title's view
    /// the other, Reset, or a page on through its rows.
    fn meter_point(&mut self, hit: crate::dpsmeter::Hit) {
        use crate::dpsmeter::Hit;
        match hit {
            Hit::View => self.dps_toggle_view(),
            Hit::Reset => self.dps_reset(),
            Hit::HideMercs => {
                crate::settings::toggle_dps_hide_mercenary();
                self.meter.first = 0;
            }
            Hit::Rows => {
                let first = self.meter.first;
                self.meter.first = self.hud.as_ref().map_or(0, |h| h.2.meter_page(first));
            }
        }
        self.cues.push(crate::sound::Cue::Ui(8));
    }

    /// The wheel's `lines` over the DPS meter (`Hud::meter_wheel`): true when
    /// it took it.
    pub fn meter_wheel(&mut self, at: (f64, f64), size: (u32, u32), lines: f32) -> bool {
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        let first = self.meter.first;
        match self.hud.as_ref().filter(|_| self.mode == 0).and_then(|h| h.2.meter_wheel(f, lines, first)) {
            Some(to) => {
                self.meter.first = to;
                true
            }
            None => false,
        }
    }

    /// `/dps` (`dpsmeter::command`): the meter's other view, a view named, a
    /// reset, the meter on or off (as the Extended row, kept by Save Changes),
    /// or how to type it; each said in the chat box, and that the meter is off
    /// when a view or a reset was asked of it off.
    /// `/tab [n|name]` (ticket 1951): the chat tab of that number (0 or
    /// "main" Main) or name shown; none, the next tab there.
    fn tab_command(&mut self, arg: &str) {
        let Some(c) = self.wnd_chat.as_mut() else { return };
        let tabs: Vec<_> = c.tab_names().into_iter().filter(|(t, _, _)| *t == 0 || c.pane(*t).is_none()).collect();
        if tabs.len() < 2 {
            self.add_chat(format!("There are no chat tabs: {} sends a kind of line to one.", crate::options::path_of(92).unwrap_or_default()), [1.0; 4]);
            return;
        }
        let a = arg.trim();
        let to = if a.is_empty() {
            let at = tabs.iter().position(|t| t.0 == c.tab()).unwrap_or(0);
            Some(tabs[(at + 1) % tabs.len()].0)
        } else if let Ok(n) = a.parse::<usize>() {
            Some(n)
        } else {
            tabs.iter().find(|t| t.1.eq_ignore_ascii_case(a)).map(|t| t.0)
        };
        if !to.is_some_and(|t| c.show_tab(t)) {
            let names: Vec<String> = tabs.iter().map(|t| format!("{} {}", t.0, t.1)).collect();
            self.add_chat(format!("No such chat tab. The tabs: {}.", names.join(", ")), [1.0; 4]);
        }
    }

    /// `/tabname n name` (ticket 1951): chat tab n (1 to 3) named, eight
    /// characters at most, kept at once; no name, its first kind's again.
    fn tabname_command(&mut self, arg: &str) {
        let (n, name) = arg.trim().split_once(' ').unwrap_or((arg.trim(), ""));
        let line = match n.parse::<usize>().ok().filter(|n| (1..=crate::chat::TABS).contains(n)) {
            None => "To name a chat tab: /tabname 1 Loot (tabs 1 to 3, eight characters at most).".to_string(),
            Some(n) => {
                let kept = crate::settings::set_chat_tab_name(n, name);
                let shown = crate::chat::tab_name_text(&crate::chat::tab_name(name));
                let what = if shown.is_empty() { format!("Chat tab {n} is named after what it shows.") } else { format!("Chat tab {n} is named {shown}.") };
                match kept {
                    Ok(()) => what,
                    Err(e) => format!("{what} (not kept: {e})"),
                }
            }
        };
        self.add_chat(line, [1.0; 4]);
    }

    /// The regional weather's clock: ms since this `Play` began.
    fn regional_ms(&self) -> i64 {
        self.regional_clock.elapsed().as_millis() as i64
    }

    /// The regional weather at (x, z) in the player's world now (a preview's
    /// in its place), before Options' Weather.
    pub fn weather_sample(&self, x: f32, z: f32) -> crate::weather_zones::Sample {
        self.regional.sample(self.world_id(), x, z, self.regional_ms())
    }

    /// `/weatherpreview rain|snow|sand|whiteout|clear [light|moderate|heavy]`
    /// and `/weatherpreview off`: the client's own look at a weather, which
    /// stands in for the server's until off or another world. A rain or snow
    /// preview sets the game's atmosphere too.
    fn weather_preview_command(&mut self, arg: &str) {
        match crate::weather_zones::Preview::parse(arg) {
            Some(Some(p)) => {
                self.regional.preview = Some(p);
                if let Some(b) = p.retail_byte() {
                    self.weather.push(Atmos::Weather(b, true));
                } else {
                    self.weather.push(Atmos::Weather(self.retail_weather, true));
                }
                let line = format!("Weather preview (on this client only): {} at {}. /weatherpreview off ends it.", arg.trim(), p.strength);
                self.add_chat(line, [1.0; 4]);
            }
            Some(None) => self.end_weather_preview("The weather preview is off."),
            None => self.add_chat("Usage: /weatherpreview rain|snow|sand|whiteout|clear [light|moderate|heavy], or off (on this client only).".to_string(), [1.0; 4]),
        }
    }

    /// The regional weather kept for the player's world: another forgets
    /// what was kept and ends a preview.
    fn weather_world(&mut self) {
        if self.regional.set_world(self.world_id()) {
            self.end_weather_preview("The weather preview ended: another world.");
        }
    }

    /// The preview ended: the server's weather back, its byte too.
    fn end_weather_preview(&mut self, line: &str) {
        if self.regional.preview.take().is_some_and(|p| p.retail_byte().is_some()) {
            self.weather.push(Atmos::Weather(self.retail_weather, true));
        }
        self.add_chat(line.to_string(), [1.0; 4]);
    }

    fn dps_command(&mut self, arg: &str) {
        use crate::dpsmeter::{Columns, Command, Metric, View};
        let offer = self.session.dps_meter_offer;
        let cmd = crate::dpsmeter::command(arg);
        let line = match cmd {
            Command::On(on) => {
                crate::settings::set_client(crate::settings::ClientOptions { dps_meter: on, ..crate::settings::client() });
                match (on, offer) {
                    (false, _) => "The DPS meter is off.",
                    (true, true) => "The DPS meter is on.",
                    (true, false) => "The DPS meter is on, but this server keeps no meter.",
                }
            }
            Command::Help => crate::dpsmeter::HELP,
            _ if !offer => "This server keeps no DPS meter.",
            Command::Reset => {
                self.dps_reset();
                "The DPS meter is reset."
            }
            Command::Toggle | Command::Show(_) => {
                let mut c = crate::settings::client();
                c.dps_view = if let Command::Show(v) = cmd { v } else { c.dps_view.other() };
                crate::settings::set_client(c);
                self.meter.first = 0;
                if c.dps_view == View::Fight { "The DPS meter shows the fight." } else { "The DPS meter shows every fight since the login." }
            }
            // healing and power (Heirloom petition 3030): from a server that
            // counts them (layout 2)
            Command::Sort(_) | Command::Columns if self.session.dps_meter_layout < 2 => "This server's DPS meter counts damage alone.",
            // damage taken (Heirloom petition 3397): from a server of layout 6
            Command::Sort(Metric::Taken) if self.session.dps_meter_layout < net::session::DPS_METER_TAKEN => "This server's DPS meter counts no damage taken.",
            Command::Sort(m) => {
                let mut c = crate::settings::client();
                c.dps_columns = c.dps_columns.with(m);
                c.dps_sort = m;
                crate::settings::set_client(c);
                self.meter.first = 0;
                match m {
                    Metric::Damage => "The DPS meter is ranked by damage.",
                    Metric::Healing => "The DPS meter is ranked by healing.",
                    Metric::Power => "The DPS meter is ranked by power given.",
                    Metric::Taken => "The DPS meter is ranked by damage taken.",
                }
            }
            Command::Columns => {
                let mut c = crate::settings::client();
                c.dps_columns = c.dps_columns.step(1);
                crate::settings::set_client(c);
                match c.dps_columns {
                    Columns::Dps => "The DPS meter shows the DPS.",
                    Columns::Hps => "The DPS meter shows the DPS and HPS.",
                    Columns::All => "The DPS meter shows the DPS, HPS and power given a second.",
                    Columns::Taken => "The DPS meter shows the DPS and damage taken a second.",
                }
            }
        };
        self.add_chat(line.to_string(), [1.0; 4]);
        if offer && !crate::settings::dps_meter() && matches!(cmd, Command::Toggle | Command::Show(_) | Command::Reset | Command::Sort(_) | Command::Columns) {
            self.add_chat(format!("The DPS meter is off: {}, or /dps on.", crate::options::path_of(70).unwrap_or_default()), [1.0; 4]);
        }
    }

    /// The Raid List: the server told what the Extended row says, and off, what it
    /// sent forgotten (`group.bars` are drawn again).
    fn agree_raid_roster(&mut self) {
        let want = crate::settings::raid_list();
        self.session.agree_raid_roster(want);
        if !want {
            self.group.raid_page(0, 0, Vec::new());
        }
    }

    /// The wheel's `lines` over the raid list (`Hud::raid_wheel`).
    /// The wheel over the spell book's description (`spellbook::SpellBook::wheel`):
    /// true when it took it.
    pub fn book_wheel(&mut self, at: (f64, f64), size: (u32, u32), lines: f32) -> bool {
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        let at = self.pc_windows.input(self.pc_window().map(|(id, _)| id), f);
        // the item menu's Bags grid (`bags`): its rows
        if self.mode == 13 && self.items.visible {
            let rows = if lines > 0.0 { lines.ceil() } else { lines.floor() } as i32;
            return at.is_some_and(|at| self.items.wheel(at, rows));
        }
        self.mode == 5 && at.is_some_and(|at| self.book.wheel(at, lines))
    }

    pub fn raid_wheel(&mut self, at: (f64, f64), size: (u32, u32), lines: f32) -> bool {
        let f = render::ui::frame_from_window(size, [at.0 as f32, at.1 as f32]);
        self.mode == 0 && self.hud.as_mut().is_some_and(|h| h.2.raid_wheel(f, lines))
    }

    /// Whether the client can see `id`: an entity's on a slot, or its own.
    fn sees_entity(&self, id: u32) -> bool {
        Some(id) == self.self_id32() || self.entities.slots.iter().flatten().any(|e| e.id == id)
    }

    fn agree_entity_view(&mut self) {
        let offer = self.session.entity_view_offer;
        let n = offer.map_or(RETAIL_SLOTS, |(most, _)| crate::settings::entity_slots().min(most as usize)).clamp(RETAIL_SLOTS, MAX_SLOTS);
        let view = crate::settings::entity_view();
        if n != self.entities.limit {
            eprintln!("play: {n} entity slots (NPC/PC Display {}, the server's most {offer:?})", crate::settings::entity_slots());
            self.entities.set_limit(n);
        }
        if offer.is_some() && self.view_sent != Some((n, view)) {
            self.session.send_entity_view(n as u32, view as u32);
            self.view_sent = Some((n, view));
        }
        self.options_wnd.server_note = Some(match offer {
            Some((slots, view)) => format!("This server: {slots} within {view}"),
            None => format!("This server: {RETAIL_SLOTS} (the game's)"),
        });
    }

    /// `VIClient::Process`: the target info goes (`m_targetInfoValid` 0)
    /// while the target is in view with its +0x19 at 0, so a dead one's bar
    /// shows no face beside it (`DrawTarget` draws it only with the info; F3
    /// 20261023-075853) and its rings stop counting; it stays gone until a
    /// 0x0010 sets it again.
    /// The session ends (a logout, a lost connection): every creature's
    /// puppet goes, its loop stopped and its sounds let go (`let_go`), as
    /// the scene releases its sprites. Dropped without it, the device kept
    /// their waves and played their loops on into the game's screens.
    pub fn let_go_sounds(&mut self, s: &mut crate::sound::Sound) {
        for p in &mut self.puppets {
            let_go(s, p);
            *p = None;
        }
    }

    /// Set Focus (`focus`, Heirloom petition 3038: `[`, `/focus`): the target,
    /// a creature, the focus, its con with it while its target info is in;
    /// the focus's own target again, or no target, lets it go. Said in chat.
    pub fn focus_key(&mut self) {
        let target = self.entities.slots.iter().flatten().find(|e| e.id == self.target && self.target != u32::MAX);
        let cand = target.and_then(|e| e.creature.as_ref().map(|c| crate::focus::Candidate { id: e.id, name: c.name.as_str(), alive: e.p19 != 0 }));
        let con = self.target_info.and(self.rings.con);
        let line = match crate::focus::press(&mut self.focus, cand, con) {
            crate::focus::Pressed::Set(name) => format!("Focus target: {name}."),
            crate::focus::Pressed::Cleared => "Focus target cleared.".to_string(),
            crate::focus::Pressed::NoTarget => "You have no target to focus.".to_string(),
            crate::focus::Pressed::Dead(name) => format!("{name} is dead: no focus taken."),
        };
        self.add_chat(line, [1.0; 4]);
    }

    /// Target Focus (`focus`: `]`, `/focus target`): the focus targeted as the
    /// target cycle leaves a choice (`target_id`), the target's details asked
    /// again; with none, said so.
    pub fn target_focus(&mut self) {
        match self.focus.as_ref().map(|f| f.id) {
            Some(id) if id == self.target => {}
            Some(id) => self.target_id(id),
            None => self.add_chat("You have no focus target.".to_string(), [1.0; 4]),
        }
    }

    /// A left click or tap at frame point `f` (the window's own place): on
    /// the drawn focus window it targets the focus (`target_focus`) and is the
    /// window's own. A focus out of view is already let go and its window not
    /// drawn, so such a click is the world's, as a roster name's out of view.
    fn focus_point(&mut self, f: [f32; 2]) -> bool {
        if self.focus_shown().is_none() {
            return false;
        }
        let r = crate::focus::rect();
        if f[0] >= r[0] as f32 && f[0] < r[2] as f32 && f[1] >= r[1] as f32 && f[1] < r[3] as f32 {
            self.target_focus();
            return true;
        }
        false
    }

    /// `/focus` (`focus::command`).
    fn focus_command(&mut self, rest: &str) {
        use crate::focus::Command;
        match crate::focus::command(rest) {
            Command::Press => self.focus_key(),
            Command::Target => self.target_focus(),
            Command::Clear => {
                let line = if self.focus.take().is_some() { "Focus target cleared." } else { "You have no focus target." };
                self.add_chat(line.to_string(), [1.0; 4]);
            }
            Command::Help => self.add_chat(crate::focus::HELP.to_string(), [1.0; 4]),
        }
    }

    /// The focus let go once its creature is (`focus::holds`): out of the
    /// entities, dead, in another world, or its id another's.
    fn drop_lost_focus(&mut self) {
        let Some(f) = self.focus.as_ref() else { return };
        let e = self.entities.slots.iter().flatten().find(|e| e.id == f.id).and_then(|e| e.creature.as_ref().map(|c| (c.name.as_str(), e.p19, e.world as i64)));
        if !crate::focus::holds(f, e, self.player.world) {
            self.focus = None;
        }
    }

    /// The focus window's facts (`focus::Shown`), while a focus holds: its
    /// distance from the player's own place as drawn.
    fn focus_shown(&self) -> Option<crate::focus::Shown> {
        let f = self.focus.as_ref()?;
        let e = self.entities.slots.iter().flatten().find(|e| e.id == f.id)?;
        let distance = self.self_at.map(|(me, _)| {
            let d = [e.actor_pos[0] - me[0], e.actor_pos[1] - me[1], e.actor_pos[2] - me[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        });
        Some(crate::focus::Shown { name: f.name.clone(), con: f.con, hp: e.p19, distance })
    }

    /// Follow the selected creature's target ID in this session's entity stream.
    fn target_of_target(&self, target: Option<&net::entity::Entity>) -> Option<(&str, u8)> {
        let entity = self.target_of_target_entity(target)?;
        let name = entity.creature.as_ref()?.name.as_str();
        Some((name, entity.p19))
    }

    /// The creature the Target of Target bar shows (`target_of_target`): the
    /// living target's own target, in its world and in view.
    fn target_of_target_entity(&self, target: Option<&net::entity::Entity>) -> Option<&net::entity::Entity> {
        let target = target?;
        if target.id == u32::MAX || target.p19 == 0 || target.p18 & 2 != 0 || i64::from(target.world) != self.player.world {
            return None;
        }
        let id = target.creature.as_ref()?.target;
        if matches!(id, 0 | u32::MAX) {
            return None;
        }
        self.entities.slots.iter().flatten().find(|e| e.id == id && e.world == target.world)
    }

    /// A left click or tap at frame point `f` on the Target of Target bar as
    /// last drawn (wherever the player moved it, at its size): the creature it
    /// shows targeted, as a member's bar targets its member, and the click the
    /// bar's own. The bar not drawn (the option off, no target's target, the
    /// HUD being moved), the click is the world's.
    fn target_of_target_point(&mut self, f: [f32; 2]) -> bool {
        if !crate::settings::target_of_target_bar() || self.hud_moving() {
            return false;
        }
        let Some(r) = crate::hudlayout::drawn(crate::hudlayout::Piece::TargetOfTarget) else { return false };
        if !(f[0] >= r[0] && f[0] < r[2] && f[1] >= r[1] && f[1] < r[3]) {
            return false;
        }
        let target = self.entities.slots.iter().flatten().find(|e| e.id == self.target && self.target != u32::MAX);
        if let Some(id) = self.target_of_target_entity(target).map(|e| e.id).filter(|&id| id != self.target) {
            self.target_id(id);
        }
        true
    }

    /// Process the target's latest entity update before the client animates
    /// a swing. Keep the corpse selected so the next press can loot it.
    fn refresh_target_state(&mut self) {
        if self.target == u32::MAX {
            self.auto_attack = false;
            return;
        }
        let target = self.entities.slots.iter().flatten().find(|e| e.id == self.target);
        let dead = target.is_some_and(|e| e.p19 == 0 || e.p18 & 2 != 0 || e.creature.as_ref().is_some_and(|c| c.state == 14));
        if dead {
            self.target_info = None;
        }
        if self.auto_attack && (dead || target.is_none() || Some(self.target) == self.self_id32()) {
            self.auto_attack = false;
        }
    }

    /// The server's word on a monster (`mob_info`) is for the target it came
    /// for, alive: gone once the target moves on, or the monster leaves (its id
    /// may come back on another) or dies. Shown after a tap, it stays
    /// [`MOB_INFO_MS`] from when it came (`now`, the session's clock), and goes
    /// sooner when a menu or a window opens over the game.
    fn drop_stale_mob_info(&mut self, now: u32) {
        if self.mob_info.as_ref().is_some_and(|m| m.0 != self.target || !self.entities.slots.iter().flatten().any(|e| e.id == m.0 && e.p19 != 0)) {
            self.mob_info = None;
            self.mob_shown_at = None;
        }
        if self.mob_shown_at.is_some_and(|at| now.wrapping_sub(at) >= MOB_INFO_MS) || self.window_up() || self.map.open || self.search.open {
            self.mob_shown_at = None;
        }
    }

    /// The target's info window wanted: `m_p678` (□ or Q held on a player, or
    /// on a monster the server answered for), or a monster's name and level
    /// shown for a while after a tap (`mob_shown_at`), for that monster alone.
    fn info_wanted(&self) -> bool {
        self.info_up || (self.mob_shown_at.is_some() && self.mob_info.as_ref().is_some_and(|m| m.0 == self.target))
    }

    /// □ (or Q) let go: the info window closes (`OnKeyUp` 81, 113, 133), and a
    /// monster's name and level the server sends after it opens nothing.
    pub fn info_let_go(&mut self) {
        self.info_up = false;
        self.talk_held = false;
    }

    /// The server's answer to a talk to a monster with nothing to say
    /// (go-eqoa-server's `world.mob_info`, `net::session::OP_MOB_INFO`; a
    /// GM's petition 1459, 2026-11-10: "press the mob information button
    /// on monster ... This should ONLY show the monsters name and level,
    /// nothing else"), for the target it still is: the info window shows them,
    /// as a pet's, for [`MOB_INFO_MS`] from now (`now`, the session's clock)
    /// however short the press (a tap is let go before the answer comes), and
    /// as long as the press is held (`m_p678`, as on a player). An answer for
    /// another than the target is nothing.
    pub fn mob_info_shown(&mut self, id: u32, level: u8, name: String, extra: Vec<String>, now: u32) {
        if self.target != id {
            return;
        }
        if self.talk_held {
            self.info_up = true;
        }
        self.mob_shown_at = Some(now);
        self.mob_info = Some((id, level, name, extra));
    }

    /// The target box's level (Live petition 5130): the target's, a creature's
    /// (the entity channel's level, the one its con colour is of), only on a
    /// server that offered it (`Session::con_level_offer`) and with Extended's
    /// Target Level (`on`); `None`, the game's box.
    fn target_level(&self, on: bool) -> Option<i32> {
        if !on || !self.session.con_level_offer {
            return None;
        }
        let e = self.entities.slots.iter().flatten().find(|e| e.id == self.target)?;
        e.creature.as_ref().map(|c| c.level as i32)
    }

    /// `DrawTargetInfo`'s text: a player's name, guild, race, title or
    /// class and level (the guild and title with 0x0010's answer), a
    /// creature's name and level; `None` closes the window.
    fn target_info_text(&self) -> Option<String> {
        let e = self.entities.slots.iter().flatten().find(|e| e.id == self.target)?;
        let c = e.creature.as_ref()?;
        let word = |id: i32| self.words.as_ref().map_or(String::new(), |w| w.get(id, 0).to_string());
        // GetRace / GetClass: out of range is entry 0; races 10-20 are empty
        const RACE_WORDS: [i32; 10] = [183, 185, 186, 187, 188, 189, 191, 192, 193, 190];
        let race = if (c.race as usize) < 21 { RACE_WORDS.get(c.race as usize).copied().unwrap_or(-1) } else { 183 };
        // a race the game does not have, by the server's word for this name
        let race = crate::racelabel::long(&c.name).unwrap_or_else(|| word(race));
        // and a class, the same (`classlabel`)
        let class = crate::classlabel::long(&c.name).unwrap_or_else(|| word(if c.class < 15 { 165 + c.class as i32 } else { 165 }));
        let level = format!("{} {}", word(503), c.level);
        // the server's lines under the level (`OP_MOB_INFO`'s layout 2, entry
        // 680: the player's own merc's `/merc` commands), for this one alone
        let under: String = self.mob_info.as_ref().filter(|m| m.0 == e.id).map_or_else(String::new, |m| m.3.iter().map(|l| format!("\n{l}")).collect());
        let text = match c.p256 {
            2 => {
                let (guild, title) = if self.target_info.is_some() { (self.target_guild.as_str(), self.target_title.as_str()) } else { ("", "") };
                let rank = if title.is_empty() { class.as_str() } else { title };
                let name = self.plate_name(c);
                Some(if guild.is_empty() { format!("{name}\n{race}\n{rank}\n{level}") } else { format!("{name}\n{guild}\n{race}\n{rank}\n{level}") })
            }
            // a merc's class (and a healer's mode) under its name, where the
            // server tells them (0x7E5B's layout 3: the owner's of 2026-11-12,
            // "for mercs show class also in the square pop up")
            // its Master Class in place of its class once it has one (0x0010's
            // title, entity/mercmaster.go MercTitle; Heirloom petition 3447)
            3 => Some(match self.session.mercs.as_ref().and_then(|m| m.class(&c.name)) {
                Some((k, mode)) => {
                    let title = if self.target_info.is_some() { self.target_title.as_str() } else { "" };
                    let class = if title.is_empty() { word(if k < 15 { 165 + k as i32 } else { 165 }) } else { title.to_string() };
                    match mode {
                        1 => format!("{}\n{class} (Defensive)\n{level}", c.name),
                        2 => format!("{}\n{class} (Offensive)\n{level}", c.name),
                        _ => format!("{}\n{class}\n{level}", c.name),
                    }
                }
                None => format!("{}\n{level}", c.name),
            }),
            // a monster the server said has nothing to say (`mob_info`): its
            // name and level as the server holds them, as a pet's are drawn
            _ => self.mob_info.as_ref().filter(|m| m.0 == e.id).map(|(_, lv, name, _)| format!("{name}\n{} {lv}", word(503))),
        };
        text.map(|t| if c.p256 == 2 { t } else { t + &under })
    }

    /// The target's name, for the screen.
    pub fn target_name(&self) -> Option<String> {
        self.entities.slots.iter().flatten().find(|e| e.id == self.target).and_then(|e| e.creature.as_ref()).map(|c| c.name.clone())
    }

    /// Whether the player is drawn dressed (the caller hides its plain body).
    /// `LeaderByte263` (no group): the player's creature is fighting.
    /// `None` before the player's creature is known (no battle music then).
    pub fn self_fighting(&self) -> Option<bool> {
        let me = self.self_id32()?;
        self.entities.slots.iter().flatten().find(|e| e.id == me)?.creature.as_ref().map(|c| c.p263 != 0)
    }

    /// Every emitter a creature carries this frame, the creatures' as `frame`
    /// posed them, the player's own on its walker's pose (`matrix`, the
    /// centre transform `place_self` takes): each particle sprite in its hands
    /// (each held item's `particles::item_emitters`) under its hand's node,
    /// updated only while its item is drawn (`VICSprite::Raster` rasters what
    /// a drawn sprite holds; an invisible creature's items are still drawn);
    /// and its sprite's own emitters (`particles::part_emitters`) under their
    /// nodes, run while the creature is rastered (`UpdateParticleEmitters`,
    /// from `VICSprite::Raster`), a player-only one on the player alone
    /// (`SetIsPlayer`), in a dyed pet's colour when its body is drawn by them
    /// alone (`Puppet::pet_particles`, petition 3837). An NPC whose tint
    /// names particles carries them too (`aura::body_emitters`: its source's
    /// emitter on its nodes, the Sword of Virtue's by default, in its glow's
    /// hue), run while it is rastered.
    pub fn in_hand(&self, lib: &Library, walker: &Walker, matrix: [[f32; 4]; 4]) -> Vec<crate::particles::InHand> {
        use crate::particles::{How, InHand, OWN};
        let mut out = Vec::new();
        let mut add = |holder: i32, p: &Puppet, cs: &CSprite<Ee>, centre: &Matrix44<Ee>, shown: Option<bool>| {
            for (hand, h) in p.held.iter().enumerate() {
                let Some((item, node)) = *h else { continue };
                let Some(n) = cs.h.nodes.get(node as usize) else { continue };
                let drawn = shown.unwrap_or_else(|| p.attached.iter().any(|a| a.0 == node && a.1.visible));
                let at = Matrix44::mul(&n.world, centre);
                let tint = p.look.as_ref().and_then(|l| crate::aura::hand(l, hand));
                for (k, e) in lib.with_view(p.era, || crate::particles::item_emitters(lib, item)).into_iter().enumerate() {
                    out.push(InHand { key: (holder, hand, item, k), world: Matrix44::mul(&e.member, &at), def: e.def, how: How::Sprite(e.flags), drawn, tint });
                }
                // its hand's aura's particles (`aura::hand_emitters`): an epic's, lent
                // (and its second's: `aura::hand_auras`)
                for (a, off) in crate::aura::hand_auras(&p.pieces, hand) {
                    out.extend(lib.with_view(p.era, || crate::aura::hand_emitters_at(lib, holder, hand, item, &at, &a, drawn, off)));
                }
            }
            let player = holder == crate::spells::SELF;
            for (k, e) in lib.with_view(p.era, || crate::particles::part_emitters(lib, p.model)).into_iter().enumerate() {
                let Some(n) = cs.h.nodes.get(e.node.max(0) as usize).filter(|_| e.node >= 0) else { continue };
                if e.player_only && !player {
                    continue;
                }
                let how = How::Part { use_location: e.use_location, once: e.once };
                out.push(InHand { key: (holder, OWN, p.model, k), world: Matrix44::mul(&n.world, centre), def: e.def, how, drawn: shown.unwrap_or(p.shown), tint: p.pet_particles });
            }
            // its auras' particles: sources looked up only for a body that wears some
            if !p.aura.is_empty() {
                out.extend(crate::aura::worn_emitters(lib, holder, cs, &p.aura, centre, shown.unwrap_or(p.shown)));
            }
        };
        for (slot, p) in self.puppets.iter().enumerate() {
            if let Some(p) = p
                && let Some(cs) = &p.sprite
            {
                add(slot as i32, p, cs, &p.centre, None);
            }
        }
        if let (Some(p), Some(cs)) = (&self.self_puppet, walker.sprite.as_ref()) {
            add(crate::spells::SELF, p, cs, &glam_to_matrix(matrix), Some(self.self_shown));
        }
        out
    }

    /// The decorations' lights this frame (`decorlights`): on the creatures
    /// drawn whose names a string hangs on, and in the player's world, seen
    /// from `eye`, at the game's `ms`.
    pub fn decor_batches(&self, eye: [f32; 3], ms: i64) -> Vec<render::billboard::Batch> {
        // the art the looks and the pets' looks draw, read once
        // (`decorlights::poll_assets`)
        crate::decorlights::poll_assets();
        if !crate::decorlights::any() {
            return Vec::new();
        }
        let holders = self.decor_holders();
        crate::decorlights::batches(&holders, self.player.world, eye, ms)
    }

    /// The decorations' model bulbs this frame (`decorlights::globes`), drawn
    /// as they are (a bulb is its own light).
    pub fn decor_globes(&self, eye: [f32; 3], ms: i64) -> Vec<render::billboard::DecorBatch> {
        if !crate::decorlights::any() {
            return Vec::new();
        }
        let holders = self.decor_holders();
        crate::decorlights::globes(&holders, self.player.world, eye, ms)
    }

    /// The decorations' cords this frame (`decorlights::cords`), unlit.
    pub fn decor_cords(&self, eye: [f32; 3]) -> Vec<render::billboard::Strips> {
        if !crate::decorlights::any() {
            return Vec::new();
        }
        let holders = self.decor_holders();
        crate::decorlights::cords(&holders, self.player.world, eye)
    }

    /// The decorations' presents this frame (`decorlights::presents`), unlit.
    pub fn decor_presents(&self, eye: [f32; 3]) -> Vec<render::billboard::Strips> {
        if !crate::decorlights::any() {
            return Vec::new();
        }
        let holders = self.decor_holders();
        crate::decorlights::presents(&holders, self.player.world, eye)
    }

    /// The Strings of Lights worn this frame (`toys::placed`): each drawn
    /// character's along its cape, skinned where its body is now, the
    /// player's own on its walker's pose (`matrix`, as `in_hand` takes it).
    pub fn worn_lights(&self, walker: &Walker, matrix: [[f32; 4]; 4]) -> net::decor::Decor {
        let world = self.player.world as u8;
        let mut strings = Vec::new();
        for p in self.puppets.iter().flatten() {
            if let (Some(l), Some(cs), true) = (&p.lights, &p.sprite, p.shown) {
                strings.push(crate::toys::placed(l, cs, &p.centre, world));
            }
        }
        if let (Some(p), Some(cs), true) = (&self.self_puppet, walker.sprite.as_ref(), self.self_shown)
            && let Some(l) = &p.lights
        {
            strings.push(crate::toys::placed(l, cs, &glam_to_matrix(matrix), world));
        }
        net::decor::Decor { strings, ..Default::default() }
    }

    /// The Strings of Lights' bulbs this frame (`worn_lights`), as the
    /// decorations' are drawn.
    pub fn worn_light_batches(&self, walker: &Walker, matrix: [[f32; 4]; 4], eye: [f32; 3], ms: i64) -> Vec<render::billboard::Batch> {
        let d = self.worn_lights(walker, matrix);
        if d.strings.is_empty() {
            return Vec::new();
        }
        crate::decorlights::batches_in(&d, self.player.world, eye, ms)
    }

    /// The Strings of Lights' cords this frame, unlit.
    pub fn worn_light_cords(&self, walker: &Walker, matrix: [[f32; 4]; 4], eye: [f32; 3]) -> Vec<render::billboard::Strips> {
        let d = self.worn_lights(walker, matrix);
        if d.strings.is_empty() {
            return Vec::new();
        }
        crate::decorlights::cords_in(&d, self.player.world, eye)
    }

    /// The Strings of Lights' glass this frame (`toys::glass`), unlit.
    pub fn worn_light_glass(&self, walker: &Walker, matrix: [[f32; 4]; 4], ms: i64) -> Vec<render::billboard::Strips> {
        let d = self.worn_lights(walker, matrix);
        if d.strings.is_empty() {
            return Vec::new();
        }
        crate::toys::glass(&d, ms)
    }

    /// The creatures drawn a string may hang on (`decorlights::Holder`).
    fn decor_holders(&self) -> Vec<crate::decorlights::Holder<'_>> {
        let boned = crate::decorlights::boned_keys();
        let mut holders = Vec::new();
        for (slot, e) in self.entities.slots.iter().enumerate() {
            let (Some(e), Some(Some(p))) = (e.as_ref(), self.puppets.get(slot)) else { continue };
            let Some(c) = e.creature.as_ref().filter(|_| !a_player(e)) else { continue };
            // the body's bones as drawn, for a string riding them (a red nose)
            let bones = p.sprite.as_ref().filter(|_| !boned.is_empty() && boned.contains(&net::npctint::key(&c.name))).map(|cs| crate::decorlights::Bones {
                drawn: cs.h.nodes.iter().map(|n| glam::Mat4::from_cols_array_2d(&Matrix44::mul(&n.world, &p.centre).to_cols())).collect(),
                still: c.velocity.iter().all(|v| v.abs() < 0.05),
            });
            holders.push(crate::decorlights::Holder { name: &c.name, at: e.actor_pos, heading: e.actor_hpr[0], scale: if e.scale > 0.0 { e.scale } else { 1.0 }, bones, art: crate::decorlights::is_art(e.drawn_model) });
        }
        holders
    }

    /// The zones of the player's world whose art a decoration wears
    /// (`decorlights::art_zones`), for the walk's streamer to read.
    pub fn decor_zones(&self) -> Vec<usize> {
        crate::decorlights::art_zones(self.player.world)
    }

    pub fn has_self(&self) -> bool {
        self.self_puppet.is_some()
    }

    /// The creatures' sound triggers as the console trips them: inside
    /// `VIHSprite::Process`, which it runs for an actor `VIScene::RasterActor`
    /// rasters (within its off distance, its bound inside the clip volume the
    /// walk reaches it under: `World::raster_actors`, as the shadows' queue
    /// takes it, under the drawn view `view_proj` from `at`), and for the
    /// target (`TrackTarget`'s `CalcSlotWorldTransform`). This client poses
    /// every creature within its off distance whichever way the camera looks,
    /// so one behind the camera or a wall tripped the sounds of its swings,
    /// hits and steps, which a PS2 never plays: the trips of a creature the
    /// console does not raster are let go here, after the frame that posed it
    /// (its sounds are made at the next, `process_sounds`). The rarer ways
    /// the console poses one off screen (a spell effect on it, a damage
    /// number's first frame, the player's walk brushing it) are not followed.
    pub fn keep_rastered_trips(&mut self, walker: &mut Walker, view_proj: glam::Mat4, at: glam::Vec3) {
        let me = self.self_id32();
        let mut drawn = Vec::new();
        for (slot, e) in self.entities.slots.iter().enumerate() {
            let Some(e) = e.as_ref().filter(|e| Some(e.id) != me && e.id != self.target) else { continue };
            let Some(p) = self.puppets[slot].as_ref().filter(|p| p.sprite.as_ref().is_some_and(|cs| cs.h.triggers.iter().any(|t| t.tripped != 0))) else { continue };
            let actor = self.actors[slot].filter(|a| a.id == e.id).map(|a| a.actor);
            drawn.push((slot, actor, F::<Ee>::new(crate::lod::off_dist(&p.gpu.lod_dists))));
        }
        if drawn.is_empty() {
            return;
        }
        let eye = crate::lod::eye(&walker.cam, &walker.eye.position);
        for slot in unrastered(&mut walker.scene, &drawn, view_proj, at, &eye) {
            let Some(cs) = self.puppets[slot].as_mut().and_then(|p| p.sprite.as_mut()) else { continue };
            for i in 0..cs.h.triggers.len() {
                cs.h.reset_trigger(i);
            }
        }
    }

    /// The characters `VIScene::RasterActor` rasters this frame, as
    /// `RenderShadow` reads them (`shadows`), in their slots' order: each
    /// creature drawn (`Puppet::shown`, its actor's bound off the walker's
    /// world), and the player in its slot while its own actor is shown
    /// (`self_shown`: not in first person), on its walker's pose. A Wisp's
    /// (`wisp::is`: the player's by its entity's race look, so from its first
    /// frame) casts none.
    /// Whether the player's own character is drawn as a Wisp (its puppet's
    /// `wisp`): its moving makes no sound (`wisp::Hushed`, the viewer's walker).
    pub fn self_wisp(&self) -> bool {
        self.self_puppet.as_ref().is_some_and(|p| p.wisp)
    }

    /// The bodies the radial flora leans from with Foliage Reacts on
    /// (`flora::React`): the player where the walk has it, and every other
    /// player and creature drawn, each by its feet and a reach off its
    /// actor's bound (half its radius, 0.8 to 4: a rat's little, a giant's
    /// wide). A Wisp's, which has no feet, none.
    pub fn flora_movers(&self, walker: &Walker) -> Vec<crate::flora::Mover> {
        let reach = |actor: Option<usize>| actor.and_then(|a| walker.scene.actors.get(a)).map_or(1.2, |a| (a.bound.r.0 * 0.5).clamp(0.8, 4.0));
        let me = self.self_id32();
        let mut out = Vec::new();
        if self.self_shown && !self.self_puppet.as_ref().is_some_and(|p| p.wisp) {
            let at = walker.cam.walk.phys.position;
            out.push(crate::flora::Mover { at: [at.x.0, at.y.0, at.z.0], reach: reach(self.self_actor.map(|a| a.actor)) });
        }
        for (slot, e) in self.entities.slots.iter().enumerate() {
            let Some(e) = e else { continue };
            if Some(e.id) == me {
                continue;
            }
            let Some(p) = self.puppets[slot].as_ref().filter(|p| p.shown && !p.wisp) else { continue };
            let t = p.actor_m.m[3];
            let actor = self.actors[slot].filter(|a| a.id == e.id).map(|a| a.actor);
            out.push(crate::flora::Mover { at: [t.x.0, t.y.0, t.z.0], reach: reach(actor) });
        }
        out
    }

    pub fn shadow_casters(&self, walker: &mut Walker, lib: &Library) -> Vec<crate::shadows::Caster> {
        let me = self.self_id32();
        let mut out = Vec::new();
        for (slot, e) in self.entities.slots.iter().enumerate() {
            let Some(e) = e else { continue };
            if Some(e.id) == me {
                if self.self_shown {
                    let actor = self.self_actor.map(|a| a.actor).filter(|&a| a < walker.scene.actors.len());
                    let off = self.self_puppet.as_ref().map_or(crate::lod::OFF_DIST, |p| crate::lod::off_dist(&p.gpu.lod_dists));
                    let wisp = crate::wisp::is(lib, e.drawn_model, race_look_of(e, a_player(e)).as_deref());
                    out.extend(crate::shadows::walker_caster(walker, lib, self.self_model).map(|c| c.on(actor, off).casting(!wisp)));
                }
                continue;
            }
            let Some(p) = self.puppets[slot].as_ref().filter(|p| p.shown) else { continue };
            let Some(cs) = p.sprite.as_ref() else { continue };
            let actor = self.actors[slot].filter(|a| a.id == e.id).map(|a| a.actor).filter(|&a| a < walker.scene.actors.len());
            let bound = actor.map(|a| walker.scene.actors[a].bound);
            out.push(crate::shadows::Caster::of(p.actor_m, cs, &p.centre, bound).on(actor, crate::lod::off_dist(&p.gpu.lod_dists)).casting(!p.wisp));
        }
        out
    }

    /// Places the dressed player with the walker's pose: the body at its
    /// model matrix and palette (its LOD level and off distance as
    /// `place_body` takes them), the attachments on the walker's nodes.
    pub fn place_self(&mut self, walker: &Walker, matrix: [[f32; 4]; 4], palette: &[[[f32; 4]; 4]], r: &Renderer, queue: &wgpu::Queue) {
        let me = self.self_id32();
        let skins = skins_shown(self.entities.slots.iter().flatten().find(|e| Some(e.id) == me).and_then(|e| e.creature.as_ref()));
        let Some(p) = &mut self.self_puppet else { return };
        r.set_instances(queue, &p.gpu, &[matrix]);
        if !palette.is_empty() {
            r.set_palette(queue, &p.gpu, palette);
        }
        let shown = place_body(&mut p.gpu, walker, matrix);
        p.gpu.visible &= skins;
        for (_, a) in &mut p.attached {
            a.visible = shown;
        }
        // the cape (`cape`): on the walker's place and palette, drawn with the body
        if let Some((_, Some(cg))) = p.cape.as_mut() {
            r.set_instances(queue, cg, &[matrix]);
            if !palette.is_empty() {
                r.set_palette(queue, cg, palette);
            }
            cg.visible = cape_shown(p.wisp, shown, p.gpu.visible);
        }
        let Some(cs) = walker.sprite.as_ref() else { return };
        let centre = glam_to_matrix(matrix);
        for (node, gpu) in &p.attached {
            if let Some(n) = cs.h.nodes.get(*node as usize) {
                r.set_instances(queue, gpu, &[Matrix44::mul(&n.world, &centre).to_cols()]);
            }
        }
        // a Wisp's wisp as its own sprite was posed this frame (`wisp::Rig`)
        if let (Some(rig), Some(gpu)) = (p.wisp_rig.as_ref(), wisp_model(&p.attached, cs)) {
            r.set_instances(queue, gpu, &[rig.centre.to_cols()]);
            r.set_palette(queue, gpu, &rig.cs.h.blend.iter().map(|m| m.to_cols()).collect::<Vec<_>>());
        }
    }

    pub fn models(&self) -> impl Iterator<Item = &GpuModel> {
        let me = self.self_puppet.as_ref().filter(|_| self.self_shown);
        let flying = self.projectiles.values().flat_map(|(_, pool)| pool);
        self.puppets.iter().flatten().chain(me).flat_map(|p| std::iter::once(&p.gpu).chain(p.attached.iter().map(|a| &a.1)).chain(p.cape.iter().filter_map(|(_, g)| g.as_ref()))).chain(flying)
    }

    pub fn describe(&self) -> String {
        if std::env::var_os("EQOA_INV").is_some() {
            for (k, it) in self.dump.inventory.items.iter().enumerate() {
                eprintln!("inv {k}: {} wear {} equip {} quick {} p4c {} p54 {} qty {} icon {:#x}/{:#x}", it.item.name, it.item.wear_slot, it.equip_slot, it.quick_slot, it.item.p4c, it.item.p54, it.quantity, it.item.icon, it.item.icon2);
            }
            for (k, it) in self.dump.bank.items.items.iter().enumerate() {
                eprintln!("bank {k}: {} qty {} key {}", it.item.name, it.quantity, it.inv_index);
            }
            let [pack, bank] = self.session.item_lists;
            eprintln!("lists: pack {} of {pack}, bank {} of {bank}", self.dump.inventory.items.len(), self.dump.bank.items.items.len());
        }
        let n = self.entities.slots.iter().flatten().count();
        // the characters within their distance this frame (NPC/PC Distance's)
        let drawn = self.puppets.iter().flatten().filter(|p| p.shown).count();
        let on_bar = self.abilities.values().filter(|a| a.valid != 0).count();
        let fx = self.spells.as_ref().map_or_else(String::new, |s| format!(", {}", s.describe()));
        format!("{n} entities ({drawn} drawn), {} items, {} abilities ({on_bar} on a bar), {} packets sent{fx}, {}", self.dump.inventory.items.len(), self.abilities.len(), self.session.packets_sent, self.rings.describe())
    }
}

#[cfg(test)]
mod commands {
    use super::*;
    use crate::controls::Follow;

    /// Play on a session nothing answers, the player 0x100, no words (a
    /// word is said as "(word n)").
    pub(super) fn play() -> Play {
        play_with(Box::default())
    }

    /// `play` entered on `dump`.
    fn play_with(dump: Box<net::dump::MemoryDump>) -> Play {
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        Play::new(s, Player::default(), dump)
    }

    /// The mouse's bindings (petition 3359) act only with the pointer on the
    /// world in play: over the chat box, with a window up, the map open or a
    /// line being typed the wheel and the buttons are the mouse's, as they
    /// were. The control: the same pointer off the chat box is the world's.
    #[test]
    fn mouse_binds_act_only_on_the_world() {
        crate::settings::testing::reset(false);
        let size = (640, 480);
        let mut p = play();
        p.loading.wait = None;
        let mut chat = crate::chat::WndChat::new();
        chat.test_place([320, 400], [400, 100]);
        p.wnd_chat = Some(chat);
        let world = (320.0, 120.0);
        // the chat box's middle, where `chat_point` puts it
        let on_chat = (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x as f64, y as f64)))
            .find(|&at| p.wnd_chat.as_ref().unwrap().contains(Play::chat_point(at, size)))
            .expect("the chat box under some pixel");
        assert!(p.mouse_binds_at(world, size), "the control: on the world, in play");
        assert!(!p.mouse_binds_at(on_chat, size), "over the chat box: the wheel scrolls it");
        p.mode = 38;
        assert!(p.mouse_binds_at(world, size), "the manual camera keeps them");
        p.mode = 34;
        assert!(!p.mouse_binds_at(world, size), "a window up (Options): its list takes the wheel");
        p.mode = 0;
        p.map.open = true;
        assert!(!p.mouse_binds_at(world, size), "the map up: its zoom");
        p.map.open = false;
        p.mode = 2;
        assert!(!p.mouse_binds_at(world, size), "a line typed");
        p.mode = 0;
        assert!(p.mouse_binds_at(world, size));
        // and through the bindings: Wheel Up on the autorun's row is the
        // row's X on the world, the zoom over the chat box
        let mut b = crate::binds::Binds::default();
        b.bind_key(crate::binds::row_named("autorun").unwrap(), "wheelup");
        let mut n = crate::binds::WheelNotches::default();
        let use_at = |p: &mut Play, at, n: &mut crate::binds::WheelNotches| crate::binds::wheel_use(1.0, n, false, p.mouse_binds_at(at, size), (false, false, false), &b, false);
        assert_eq!(use_at(&mut p, world, &mut n), crate::binds::WheelUse::Keys("wheelup".into(), 1));
        assert_eq!(use_at(&mut p, on_chat, &mut n), crate::binds::WheelUse::Mouse);
        crate::settings::testing::reset(false);
    }

    /// A world change that failed (entry 1323) logs out (0x09B0 sent) and
    /// leaves the world; the control: a play that had none stays, nothing sent.
    #[test]
    fn a_failed_world_change_logs_out() {
        let mut p = play();
        p.session.record = Some(Vec::new());
        assert!(!p.quit);
        assert!(p.session.record.as_ref().unwrap().is_empty(), "the control: nothing sent before");
        p.world_change_failed("WORLD14.ESF", "NotFoundError");
        assert!(p.quit, "back to the game's screens, never the loading screen");
        let sent: Vec<Vec<u8>> = p.session.record.take().unwrap().into_iter().map(|(_, m)| m).collect();
        assert_eq!(sent.iter().filter(|m| m[..2] == [0xB0, 0x09]).count(), 1, "0x09B0 once: {sent:?}");
    }

    /// A preview of the Sound page's Battle Music playing when the Options
    /// window closes under it (a teleport's `mode = 0`, petition 2129) is
    /// ended by `Play`'s frame, once. The control: the window still the mode
    /// keeps it.
    #[test]
    fn a_preview_ends_when_options_closes_under_it() {
        use crate::options::OptionsUp;
        use crate::pointer::key;
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let mut p = play();
        p.options.battle = 4;
        p.mode = 34;
        p.options_wnd.open(&vui, &r, &p.options);
        let (mut cues, mut ups) = (Vec::new(), Vec::new());
        for k in [key::DOWN, key::DOWN, key::CROSS] {
            p.options_wnd.key(&vui, &mut r, &mut p.options, k, 0, &mut cues, &mut ups);
        }
        ups.clear();
        p.options_wnd.draw(&vui, &mut r, &p.options, &mut ups);
        assert_eq!(ups, vec![OptionsUp::Preview(4)], "the Sound page previews");
        // what entering asked (the options' volumes)
        p.sound_ops.clear();
        p.end_options_preview();
        assert!(p.sound_ops.is_empty(), "the control: the window up keeps it");
        p.mode = 0;
        p.end_options_preview();
        assert_eq!(p.sound_ops, vec![OptionsUp::PreviewEnd], "ended with the window");
        p.end_options_preview();
        assert_eq!(p.sound_ops.len(), 1, "once");
    }

    /// Petition 2618: a player's quick chat as the server keeps it (the
    /// root's Up "Sendpet" is |30, the pet's attack on the target; Left is
    /// Options, its Left Pet Command, whose Up is Passive, |24), the menus
    /// left open on Pet Command as a server's keep restart resumes with a
    /// MemoryDump where the player stands. The dump closes them, as
    /// `Msg000D`'s `SetMode(1)` does, so the next press of the d-pad's up
    /// sends nothing and L2 then up sends the root's Sendpet. The control:
    /// without the dump's close, the same up sends the pet's Passive (0x0041
    /// command 1), the stray command the server logged.
    #[test]
    fn a_dump_closes_the_quick_chat_menus() {
        use crate::pointer::key;
        use crate::pointer::testing::{NullRaster, vui};
        crate::settings::testing::reset(false);
        let vui = vui();
        let mut r = NullRaster;
        let set = |id: i64, e: [(&str, &str); 4]| net::dump::TextSet { id, entries: e.iter().enumerate().map(|(k, &(label, text))| net::dump::TextEntry { id: k as i64, text: text.into(), label: label.into() }).collect() };
        let sets = vec![
            set(0, [("Sendpet", "|30"), ("Options", " "), ("Group", " "), ("Communicate", " ")]),
            set(5, [("Chat Mode", " "), ("Pet Command", " "), ("Grouping", " "), ("Chat Filter", " ")]),
            set(22, [("Passive", "|24"), ("More Pet Commands", " "), ("Defensive", "|25"), ("Aggressive", "|26")]),
        ];
        let mut p = play_with(Box::new(net::dump::MemoryDump { text_sets: sets, ..Default::default() }));
        p.take_abilities();
        // the world entry's loading screen down
        assert!(p.loading.end(true, i64::MAX).is_some());
        p.pet_id = 0x200;
        p.target = 0x300;
        p.session.record = Some(Vec::new());
        let tap = |p: &mut Play, r: &mut NullRaster, k: i32| {
            p.quick_key(k, true);
            p.quick_key(k, false);
            let outs = p.run_quick(&vui, r);
            p.quick_outs(outs);
        };
        // the pet's commands sent (0x0041's command byte)
        let pet = |p: &mut Play| -> Vec<u8> { std::mem::take(p.session.record.as_mut().unwrap()).into_iter().map(|(_, m)| m).filter(|m| m.len() >= 3 && m[0] == 0x41 && m[1] == 0).map(|m| m[2]).collect() };
        let on_pet_command = |p: &mut Play, r: &mut NullRaster| {
            p.open_quick_chat();
            tap(p, r, key::LEFT);
            tap(p, r, key::LEFT);
            assert_eq!(p.mode, 30, "the menus up on Pet Command");
        };
        on_pet_command(&mut p, &mut r);
        tap(&mut p, &mut r, key::UP);
        assert_eq!((pet(&mut p), p.mode), (vec![1], 0), "the control: up there sends Passive");
        on_pet_command(&mut p, &mut r);
        p.windows_closed_by_dump();
        assert!(p.mode == 0 && !p.quick.visible(), "the dump closed them");
        tap(&mut p, &mut r, key::UP);
        assert_eq!(pet(&mut p), Vec::<u8>::new(), "up after the dump sends nothing");
        p.open_quick_chat();
        tap(&mut p, &mut r, key::UP);
        assert_eq!((pet(&mut p), p.mode), (vec![8], 0), "L2 then up: Sendpet, the root's");
    }

    /// Petition 2618: L2 under the loading screen opens no quick-chat menu,
    /// which would take every key unseen (the menus are not run under it)
    /// and run them all as it came down. The control: once it is down, L2
    /// opens them.
    #[test]
    fn the_quick_chat_does_not_open_under_the_loading_screen() {
        crate::settings::testing::reset(false);
        let mut p = play();
        // the world entry's own loading screen up, as it comes
        assert!(p.loading.up());
        p.open_quick_chat();
        assert_eq!((p.mode, p.quick.visible()), (0, false), "under the loading screen");
        assert!(p.loading.end(true, i64::MAX).is_some());
        p.open_quick_chat();
        assert_eq!((p.mode, p.quick.visible()), (30, true), "the control: once it is down");
    }

    /// A character wears the cape the server's set names for its id
    /// (`cape_of`): a player's, while the session took capes. The controls: a
    /// creature (name colour not a player's) with the same id wears none, nor
    /// does anyone on a session that never took them (every server without
    /// capes), nor an id the set leaves out.
    #[test]
    fn a_cape_is_a_players_and_only_where_capes_are_offered() {
        let mut p = play();
        let cape = net::cape::Cape { style: 2, color: 0xB018_18FF };
        p.session.capes_in_view.insert(0x200, cape);
        let who = |id: u32, p256: u8| net::entity::Entity { id, kind: net::entity::TYPE_CREATURE, creature: Some(net::entity::Creature { p256, ..Default::default() }), ..Default::default() };
        assert_eq!(cape_of(&p.session, &who(0x200, 2)), None, "the control: capes never taken");
        p.session.capes = true;
        assert_eq!(cape_of(&p.session, &who(0x200, 2)), Some(cape));
        assert_eq!(cape_of(&p.session, &who(0x200, 0)), None, "the control: not a player's character");
        assert_eq!(cape_of(&p.session, &who(0x201, 2)), None, "the control: not in the set");
    }

    /// A member who does not lead its group invites only on a server that
    /// offered it (`OP_MEMBER_INVITES`): else CLIENT's word 640 and nothing
    /// sent; offered, the invite goes (word 637 with the name), as the
    /// leader's always does. The control: the leader invites unoffered.
    #[test]
    fn a_member_invites_where_the_server_offers_it() {
        let said = |p: &Play, w: &str| p.chat.back().is_some_and(|(t, _)| t.starts_with(w));
        let mut p = play();
        p.group.in_group = true;
        p.group.leader = true;
        p.invite_to_group(0x200, "Bren");
        assert!(said(&p, "(word 637) Bren"), "the control: the leader invites: {:?}", p.chat.back());
        p.group.leader = false;
        p.invite_to_group(0x201, "Cael");
        assert!(said(&p, "(word 640)"), "a member, unoffered: {:?}", p.chat.back());
        assert!(!p.may_invite());
        p.session.member_invites = true;
        p.invite_to_group(0x201, "Cael");
        assert!(said(&p, "(word 637) Cael"), "a member, offered: {:?}", p.chat.back());
        assert!(p.may_invite(), "InviteEntity's rule too");
    }

    /// The plain human body is drawn only for a walk with no server: in play
    /// the player is the server's entity for it, so between the world entry
    /// and that entity's first update nothing stands in for it (F3
    /// 20261028-231959: a gnome was drawn a human first), and once it has
    /// come the dressed body is drawn (`has_self`). The control: with no
    /// play the plain body is the walk's character.
    #[test]
    fn the_plain_body_is_never_drawn_in_play() {
        assert!(plain_body_shown(None), "the control: a walk with no server draws it");
        let p = play();
        assert!(!p.has_self(), "no entity for the player yet");
        assert!(!plain_body_shown(Some(&p)), "in play, before the player's entity, no plain body");
    }

    /// The cast window as the console keeps it (longs): a cast at `now`
    /// walks the body for its time and then lets it run; a shorter cast in a
    /// longer one keeps the longer's end. A player's report of 2026-10-28
    /// ("it makes you walk while casting, but it wont let them run after"):
    /// on the session's clock past 2^31 (from 00:54 UTC) the u32 port kept
    /// the window open for good after the first cast; this holds on any
    /// clock. The control: that port, on that clock, never lets go.
    #[test]
    fn a_cast_walks_for_its_time_on_any_clock() {
        for now in [1_000i64, (1 << 31) - 500, (1 << 31) + 232_000, (1 << 32) - 900, 1 << 40] {
            let w = cast_window((0, 0), now, 1500);
            assert!(casting(w, now) && casting(w, now + 1499), "{now}: walking through the cast");
            assert!(!casting(w, now + 1500) && !casting(w, now - 1), "{now}: running after it, and before");
            let longer = cast_window(cast_window((0, 0), now, 5000), now + 100, 1000);
            assert_eq!(longer.1, now + 5000, "{now}: the longer cast's end kept");
        }
        // the control: the u32 port, the session's clock at 00:58 UTC
        let old = |w: (u32, u32), now: u32, time: i32| {
            let mut end = now.wrapping_add(time as u32);
            if (end.wrapping_sub(w.1) as i32) < 0 {
                end = w.1;
            }
            (now, end)
        };
        let old_casting = |w: (u32, u32), now: u32| now.wrapping_sub(w.0) as i32 >= 0 && (now.wrapping_sub(w.1) as i32) < 0;
        let now = 2_147_717_568u32;
        assert!(old_casting(old((0, 0), now, 1500), now + 60_000), "the u32 port: walking still, a minute on");
        assert!(!old_casting(old((0, 0), 1_000, 1500), 61_000), "and below 2^31 it let go");
    }

    /// The window is on `m_p07568`, VITimer's 983.04 ticks a second, and the
    /// console adds the cast's time to it as it comes: a 2000 cast walks the
    /// body 2.0345 s, not 2 (the client had it on milliseconds, 34 ms short).
    /// The control: on milliseconds the walk is over by 2.030 s.
    #[test]
    fn a_casts_time_is_vitimer_ticks() {
        let at = |us: i64| net::session::ticks(us);
        let w = cast_window((0, 0), at(0), 2000);
        assert!(casting(w, at(2_030_000)), "2.030 s on: 1995 ticks, walking still");
        assert!(!casting(w, at(2_040_000)), "2.040 s on: 2005 ticks, running");
        assert_eq!(at(1_000_000), 983, "983.04 ticks a second");
        let ms = cast_window((0, 0), 0, 2000);
        assert!(!casting(ms, 2_030), "the control: on milliseconds it is over by 2.030 s");
    }

    /// What `UpdateControls` reads: walking only through the player's own
    /// cast, on the game's clock (VITimer's ticks). The control: no cast, no
    /// walk.
    #[test]
    fn the_walk_walks_only_through_the_players_cast() {
        let mut p = play();
        let now = p.session.timer();
        assert!(!p.control_client().casting, "the control: no cast yet");
        p.cast_window = cast_window(p.cast_window, now, 60_000);
        assert!(p.control_client().casting, "a cast a minute long: walking");
        p.cast_window = cast_window((0, 0), now - 10_000, 1500);
        assert!(!p.control_client().casting, "a cast over: running");
    }

    /// GetSwing takes `m_player`'s level, which 0x0020 writes: a warrior who
    /// reaches 35 in play swings four times at once, not after a relog (F3
    /// 20261026-135808), and the level-up sound plays; with a shield, two.
    /// The control: the world entry's copy of the level stays
    /// where it was (the swing used to read it).
    #[test]
    fn a_level_gained_in_play_swings_at_once() {
        let mut p = play();
        p.dump.player.class = 0;
        p.dump.player.level = 34;
        p.player.level = 34;
        let bare = [false; 7];
        assert_eq!(p.get_swing(bare), 4, "below 35: two hits (Attack2)");
        p.cues.clear();
        p.level_exp(35, 1_000);
        assert_eq!(p.get_swing(bare), 5, "35: four hits (Attack4)");
        assert_eq!(vi::swing::swing_effect(p.get_swing(bare)), vi::hash::hash_resource_id("Attack4"));
        assert!(p.cues.iter().any(|c| matches!(c, crate::sound::Cue::Ui(16))), "the level-up sound");
        let shield = [false, false, false, true, false, false, false];
        assert_eq!(p.get_swing(shield), 2, "a shield: two (Attack3)");
        assert_eq!(p.player.level, 34, "the world entry's copy is not what the swing reads");
        p.cues.clear();
        p.level_exp(35, 2_000);
        assert!(p.cues.is_empty(), "no sound for experience alone");
    }

    /// The quest guide speaks only where the server does not (the user's
    /// "so [the reference server] can benefit without server additions"; no mixing): its
    /// marks once the wait into the world is over on a server that offered
    /// none; the server's alone, the guide off for good, once it offers its
    /// own, even after a world change takes the offer back; a scripted run's
    /// `EQOA_QUEST_GUIDE` the guide's whatever the server offers. With the
    /// Quest Helper off, none of either and no guide.
    #[test]
    fn the_quest_guide_speaks_only_where_the_server_does_not() {
        crate::settings::testing::reset(false);
        let mark = |npc: &str| net::session::QuestMark { kind: 1, world: 0, x: 0.0, z: 0.0, npc: npc.into(), quests: Vec::new() };
        let npcs = |m: Option<&[net::session::QuestMark]>| m.map(|m| m.iter().map(|m| m.npc.clone()).collect::<Vec<_>>());
        let mut p = play();
        p.guide.estimate.marks = vec![mark("Commander Nothard (guide)")];
        p.guide_wait(500);
        assert_eq!((p.guide_from, npcs(p.quest_marks(500))), (None, None), "under the loading screen: no wait yet, no Quests button");
        p.loading.wait = None;
        p.guide_wait(1000);
        assert_eq!(p.guide_from, Some(1000 + GUIDE_WAIT_MS));
        assert!(!p.guide_on(1000 + GUIDE_WAIT_MS - 1), "the wait");
        assert_eq!(npcs(p.quest_marks(1000 + GUIDE_WAIT_MS)), Some(vec!["Commander Nothard (guide)".to_string()]), "Sandstorm: the guide's");
        // a server's own: its alone, for good
        p.session.quest_marks_offer = true;
        p.session.quest_marks = vec![mark("Commander Nothard")];
        p.guide_wait(9000);
        assert!(!p.guide_on(9000));
        assert_eq!(npcs(p.quest_marks(9000)), Some(vec!["Commander Nothard".to_string()]), "the server's, none of the guide's");
        p.session.quest_marks_offer = false;
        p.guide_wait(9100);
        assert_eq!(npcs(p.quest_marks(9100)), None, "a world change: still not the guide's");
        // Quest Markers off: none of either
        crate::settings::set_client(crate::settings::ClientOptions { quest_markers: false, ..Default::default() });
        let mut q = play();
        q.guide.estimate.marks = vec![mark("Commander Nothard (guide)")];
        q.loading.wait = None;
        q.guide_wait(0);
        assert_eq!(npcs(q.quest_marks(GUIDE_WAIT_MS)), Some(Vec::new()), "off: the button, no marks");
        // the Quest Helper off: no guide, no marks, no Quests button, a
        // server's offer or not
        crate::settings::set_client(crate::settings::ClientOptions { quest_helper: false, ..Default::default() });
        let mut h = play();
        h.guide.estimate.marks = vec![mark("Commander Nothard (guide)")];
        h.loading.wait = None;
        h.guide_wait(0);
        assert!(!h.guide_on(GUIDE_WAIT_MS), "the Quest Helper off: no guide");
        assert_eq!(npcs(h.quest_marks(GUIDE_WAIT_MS)), None, "nor its marks");
        h.session.quest_marks_offer = true;
        h.session.quest_marks = vec![mark("Commander Nothard")];
        assert_eq!(npcs(h.quest_marks(GUIDE_WAIT_MS)), None, "nor a server's");
        assert!(h.tracker_quests().is_empty(), "nor a tracker");
        crate::settings::testing::reset(false);
        // a scripted run's: the guide's, the server's offer ignored
        let mut r = play();
        r.guide_forced = true;
        r.session.quest_marks_offer = true;
        r.loading.wait = None;
        r.guide_wait(0);
        assert!(r.guide_on(GUIDE_WAIT_MS));
    }

    /// What the Quest Helper asks of a server that offered quest marks and
    /// the tracker (`agree_quests`): both while it is on (the marks only with
    /// the Map on, which shows them), each once; nothing at all with it off
    /// from the start, as a client without it answers (no 0 either); turned
    /// off after asking, a 0 for each. The control: on, the same offers are
    /// answered.
    #[test]
    fn the_quest_helper_asks_only_while_it_is_on() {
        crate::settings::testing::reset(false);
        let asked = |p: &mut Play| -> Vec<Vec<u8>> {
            p.session.flush();
            let sent = p.session.record.replace(Vec::new()).unwrap_or_default();
            sent.into_iter().map(|(_, m)| m).filter(|m| m.len() == 6 && m[1] == 0x7E && matches!(m[0], 0x03 | 0x05)).collect()
        };
        let offered = |helper: bool, map: bool| {
            crate::settings::set_client(crate::settings::ClientOptions { quest_helper: helper, map, ..Default::default() });
            let mut p = play();
            p.session.record = Some(Vec::new());
            p.session.quest_marks_offer = true;
            p.session.quest_progress_offer = true;
            p
        };
        let mut off = offered(false, true);
        off.agree_quests();
        off.agree_quests();
        assert_eq!(asked(&mut off), Vec::<Vec<u8>>::new(), "off from the start: nothing said");
        let mut on = offered(true, true);
        on.agree_quests();
        on.agree_quests();
        assert_eq!(asked(&mut on), vec![vec![0x03, 0x7E, 1, 0, 0, 0], vec![0x05, 0x7E, 1, 0, 0, 0]], "the control: on, each asked once");
        crate::settings::set_client(crate::settings::ClientOptions { quest_helper: false, ..Default::default() });
        on.agree_quests();
        assert_eq!(asked(&mut on), vec![vec![0x03, 0x7E, 0, 0, 0, 0], vec![0x05, 0x7E, 0, 0, 0, 0]], "turned off: each stopped");
        let mut no_map = offered(true, false);
        no_map.agree_quests();
        assert_eq!(asked(&mut no_map), vec![vec![0x05, 0x7E, 1, 0, 0, 0]], "the Map off: the tracker alone");
        crate::settings::testing::reset(false);
    }

    /// A click on the map while it is up, on no button of its, puts the
    /// waypoint under it (`Map::click`) and is the map's; a right click is
    /// △ (it closes the map) and puts none. The control: the map not up,
    /// the same click puts none.
    #[test]
    fn a_click_on_the_map_puts_the_waypoint() {
        use crate::mouse::Click;
        crate::settings::testing::reset(false);
        let size = (1280, 720);
        let mut p = play();
        p.point(Click::Target(900.0, 300.0), size, false);
        assert_eq!(p.map.waypoint(0), None, "the control: the map not up");
        p.map = crate::map::testing::up(size);
        assert!(p.point(Click::Target(900.0, 300.0), size, false), "the map's");
        let at = p.map.waypoint(0).expect("put");
        assert!(p.point(Click::Right(200.0, 200.0), size, false));
        assert_eq!(p.map.waypoint(0), Some(at), "a right click puts none");
        assert!(!p.map.open, "a right click is △: the map closed");
        p.map.show();
        assert!(p.point(Click::Target(400.0, 500.0), size, true), "a finger's tap");
        assert_ne!(p.map.waypoint(0), Some(at), "moved by the tap");
    }

    /// Extended's Map off: the compass's click is the world's, the map does
    /// not come up (M, the minimap's click and a script all `Map::show`), an
    /// open one goes (`Map::off`), and nothing of it wants the UI. The
    /// control: on, the same click on the compass opens the map.
    #[test]
    fn with_the_map_off_the_map_never_comes_up() {
        crate::settings::testing::reset(false);
        let compass = crate::mouse::Click::Target(39.0, 54.0);
        let mut p = play();
        p.hud = Some((crate::ui::Vui::new(Default::default(), Default::default(), Vec::new()), crate::ui::UiAssets::default(), crate::hud::Hud::new()));
        crate::settings::set_client(crate::settings::ClientOptions { map: false, ..Default::default() });
        assert!(!p.point(compass, (640, 448), false), "off: the compass is the world's");
        p.map.show();
        assert!(!p.map.open && !p.wants_ui(), "off: no map");
        crate::settings::testing::reset(false);
        assert!(p.point(compass, (640, 448), false), "the control: on, the HUD's");
        assert!(p.map.open && p.wants_ui(), "and the compass opens the map");
        crate::settings::set_client(crate::settings::ClientOptions { map: false, ..Default::default() });
        p.map.off();
        assert!(!p.map.open, "turned off: it closes");
        crate::settings::testing::reset(false);
    }

    fn last_line(p: &Play) -> &str {
        p.chat.back().map_or("", |l| l.0.as_str())
    }

    /// `UpdateMode`'s holds (F3 20261025-045748: "When the NPC dialogue
    /// window is opened, the player should stop running and not be able to
    /// move until they clear out the dialogues"): an NPC's words (0x0046's
    /// `ShowDialog`, mode 9) hold the walk and the camera until they are
    /// answered, as every window does but the chat line, a tell or a reply,
    /// the quick chat and the chat box's history; fishing holds the walk
    /// only. The controls: play lets both go, and the client's own holds
    /// (`locks`) still count there.
    #[test]
    fn a_window_holds_the_walk_and_the_camera_as_update_mode_does() {
        let held = |p: &Play| {
            let c = p.control_client();
            (c.move_ok, c.look_ok)
        };
        let mut p = play();
        assert_eq!(held(&p), (true, true), "in play");
        p.show_dialog(&"Hail, traveller".encode_utf16().collect::<Vec<u16>>());
        assert_eq!((p.mode, held(&p)), (9, (false, false)), "held while the NPC's words are up");
        p.close_dialog();
        assert_eq!((p.mode, held(&p)), (0, (true, true)), "answered: let go");
        let modes = [(7, (false, false)), (14, (false, false)), (1, (false, false)), (10, (false, false)), (11, (false, false)), (5, (false, false)), (38, (false, false)), (2, (true, true)), (28, (true, true)), (29, (true, true)), (30, (true, true)), (33, (true, true)), (36, (false, true))];
        for (mode, want) in modes {
            p.mode = mode;
            assert_eq!(held(&p), want, "mode {mode}");
        }
        p.mode = 0;
        p.locks = (false, true);
        assert_eq!(held(&p), (false, true), "the client's own hold");
    }

    /// A far 0x00B2 move in the same world (Freeport's open ground to the
    /// Highpass road, 3,600 away, 2 under the ground there): its zones are
    /// not in when it lands, so its floor cast meets nothing and the server's
    /// height stands (the control: where the client left it, under the
    /// ground, to fall through it); once they are in and the screen comes
    /// down the floor is cast again and it stands on the ground, as the game
    /// casts after `EnterWorld` has streamed them. A dump's arrival (`Msg000D`'s
    /// `SetLocation`) stays as given.
    #[test]
    fn a_far_teleport_lands_on_the_floor_once_its_zones_are_in() {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        }
        let (a, b) = ((25275.115f32, 15766.627f32), (23533.45f32, 18890.77f32));
        let mut lib = Library::new();
        let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
        let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
        crate::stream::fill(&mut lib, w, a.0, a.1, &mut src);
        let at_a = || Walker::arrive(vi::world::World::load(&lib, w).unwrap(), Spawn::ground(a.0, a.1, 0.0));
        let mut walker = at_a();
        let mut also = at_a();
        crate::stream::fill(&mut lib, w, b.0, b.1, &mut src);
        let with_b = || vi::world::World::load(&lib, w).unwrap();
        let floor = crate::walker::ground(&mut with_b(), b.0, b.1).unwrap();
        let pos = [b.0, floor - 2.0, b.1];
        let mut p = play();
        // the world entry's own screen down first, as in play
        p.loading_step(&mut walker, true);
        assert!(!p.loading());
        // made FAR_HOLD_MS ago: the far move's hold is past
        let ago = p.session.now() as i64 - crate::loading::FAR_HOLD_MS;
        p.teleport(&mut walker, 0, pos, [0.5, 0.0, 0.0], ago);
        assert!(p.loading());
        assert_eq!(walker.cam.walk.phys.position.y.0, floor - 2.0, "the control: no floor met, the server's height");
        // the zones round the arrival come in (the streamer's), and the screen comes down
        walker.scene = with_b();
        p.loading_step(&mut walker, true);
        assert!(!p.loading());
        let y = walker.cam.walk.phys.position.y.0;
        assert!((y - floor).abs() < 0.3, "on the ground at {floor}: {y}");
        // made now, the far move's hold keeps the screen up a second though
        // its zones are in (F3 20261025-171303); a short hop's does not
        let mut held = play();
        let mut w2 = Walker::arrive(with_b(), Spawn::ground(a.0, a.1, 0.0));
        held.loading_step(&mut w2, true);
        let now = held.session.now() as i64;
        held.teleport(&mut w2, 0, pos, [0.5, 0.0, 0.0], now);
        held.loading_step(&mut w2, true);
        assert!(held.loading(), "a far port: held");
        let mut hop = play();
        let mut w3 = Walker::arrive(with_b(), Spawn::ground(b.0, b.1, 0.0));
        let near = [b.0 + 50.0, floor, b.1];
        hop.loading_step(&mut w3, true);
        let now = hop.session.now() as i64;
        hop.teleport(&mut w3, 0, near, [0.5, 0.0, 0.0], now);
        hop.loading_step(&mut w3, true);
        assert!(!hop.loading(), "the control: a 50-unit hop comes down at once");
        // Instant (Extended > UI > Loading Screens): the far port's screen
        // comes down as its zones are in
        let mut c = crate::settings::client();
        c.loading_longer = false;
        crate::settings::set_client(c);
        let mut quick = play();
        let mut w4 = Walker::arrive(with_b(), Spawn::ground(a.0, a.1, 0.0));
        quick.loading_step(&mut w4, true);
        let now = quick.session.now() as i64;
        quick.teleport(&mut w4, 0, pos, [0.5, 0.0, 0.0], now);
        quick.loading_step(&mut w4, true);
        assert!(!quick.loading(), "Instant: a far port's screen down at once");
        c.loading_longer = true;
        crate::settings::set_client(c);
        // a dump's arrival there: as given
        let mut d = play();
        d.loading.begin(pos, 0.5, false, false, 0);
        also.place(pos, 0.5);
        also.scene = with_b();
        d.loading_step(&mut also, true);
        assert_eq!(also.cam.walk.phys.position.y.0, floor - 2.0, "a dump's SetLocation as it is");
    }

    /// the reference server's boon (F3 pass 25): "A great wind stirs across Freeport.",
    /// then every player there is moved (0x00B2) 71 up into its sky, all to
    /// one point. From Freeport's coach, 358 away, a PS2 reads no zone for it
    /// (the four round the point are in its cache: `loading::needs_read`) and
    /// shows its loading screen for a moment; here the screen comes down as
    /// the zones are in, the move is answered with its first 0x40 from the air
    /// at once, and the walk falls. Held its second, the walk stood in the air
    /// with nothing sent, and the players the boon moved after it were put on
    /// it there (their `Respawn` casts meet its capsule). Control: the same
    /// move from Highpass, 3,871 away, reads them all and is held.
    #[test]
    fn the_boons_move_across_freeport_is_not_held() {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        }
        crate::s2::with_rules(crate::s2::Rules::retail(), || {
            let (coach, highpass) = ((25273.0f32, 15723.0f32), (23533.45f32, 18890.77f32));
            let boon = [25619.072f32, 125.0, 15629.557];
            let mut lib = Library::new();
            let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
            let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
            crate::stream::fill(&mut lib, w, coach.0, coach.1, &mut src);
            crate::stream::fill(&mut lib, w, highpass.0, highpass.1, &mut src);
            let tunaria = || vi::world::World::load(&lib, w).unwrap();
            let answer = |token: i64| {
                let mut w = net::stream::Writer::op(0x0049);
                w.signed(token);
                (drdp::TYPE_GUARANTEED, w.data)
            };
            let mut p = play();
            p.session.record = Some(Vec::new());
            let mut walker = Walker::arrive(tunaria(), Spawn::ground(coach.0, coach.1, 0.0));
            p.loading_step(&mut walker, true);
            p.session.record.as_mut().unwrap().clear();
            let now = p.session.now() as i64;
            p.msg_00b2(&mut walker, 0, boon, [0.0; 3], 7, now);
            assert!(p.loading(), "up for the move");
            p.loading_step(&mut walker, true);
            assert!(!p.loading(), "down as its zones are in: a PS2 reads none");
            let c = walker.cam.walk.committed.position;
            assert_eq!([c.x.0, c.y.0, c.z.0], boon, "in the air where the server put it");
            let at = vi::selfstate::encode(0, &walker.cam.walk.committed, 0, p.target);
            assert_eq!(std::mem::take(p.session.record.as_mut().unwrap()), [answer(7), (0x40, at)], "answered, and the 0x40 from the air");
            // control: from Highpass the zones round the point are read, and
            // the screen stays up its second
            let mut q = play();
            let mut from_hp = Walker::arrive(tunaria(), Spawn::ground(highpass.0, highpass.1, 0.0));
            q.loading_step(&mut from_hp, true);
            let now = q.session.now() as i64;
            q.msg_00b2(&mut from_hp, 0, boon, [0.0; 3], 8, now);
            q.loading_step(&mut from_hp, true);
            assert!(q.loading(), "control: from Highpass, held");
        });
    }

    /// `SendPosition` every `m_p07578` ticks of the game's clock: 100 until
    /// 0x07B2 sets another, the first at once (`m_p07570` -1 from
    /// `Connect`). Controls: one tick short of the interval sends nothing,
    /// and a 0x07B2 cut short leaves the interval as it was.
    #[test]
    fn the_0x40_goes_every_interval_0x07b2_sets() {
        let mut p = play();
        p.session.record = Some(Vec::new());
        let walk = vi::walk::WalkPhysics::<Ee>::default();
        let sent = |p: &mut Play, clock: i64| {
            p.position_due(&walk, clock);
            std::mem::take(p.session.record.as_mut().unwrap()).iter().filter(|m| m.0 == 0x40).count()
        };
        assert_eq!(p.send_interval, 100, "the constructor's");
        assert_eq!(sent(&mut p, 5), 1, "the first at once");
        assert_eq!(sent(&mut p, 104), 0, "control: a tick short");
        assert_eq!(sent(&mut p, 105), 1, "100 ticks on");
        p.msg_07b2(&250u32.to_le_bytes());
        assert_eq!(p.send_interval, 250);
        assert_eq!(sent(&mut p, 354), 0, "a tick short of 250");
        assert_eq!(sent(&mut p, 355), 1, "250 on");
        p.msg_07b2(&[1, 0, 0]);
        assert_eq!(p.send_interval, 250, "control: cut short, unchanged");
        p.msg_07b2(&0u32.to_le_bytes());
        assert_eq!((sent(&mut p, 355), sent(&mut p, 355)), (1, 1), "0: every frame");
    }

    /// `Msg00B2` answers its token once `Respawn` is done, and no 0x40 goes
    /// out until then: within a world (a far port) and across worlds
    /// (Tunaria's Freeport to Odus), the answer is handed on with the first
    /// 0x40 from the arrival and nothing between them, so the two leave in
    /// one packet, as the reference server's captures show a PS2 sending them. Sent at
    /// once on the 0x00B2, with the old world's place sent as the new
    /// world's meanwhile, is what the reference server kicked with 0x07D2. Answered at
    /// once: a world the table lacks (no move), and no self. Controls: the
    /// 0x40 goes out every update before the move and after it, so the
    /// silence between is the move's; the 0x40 at the arrival is the walk's
    /// own state there.
    #[test]
    fn a_move_is_answered_with_its_first_position_from_the_arrival() {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        }
        crate::s2::with_rules(crate::s2::Rules::retail(), || {
            let mut p = play();
            p.session.record = Some(Vec::new());
            let sent = |p: &mut Play| std::mem::take(p.session.record.as_mut().unwrap());
            let answer = |token: i64| {
                let mut w = net::stream::Writer::op(0x0049);
                w.signed(token);
                (drdp::TYPE_GUARANTEED, w.data)
            };
            let positions = |d: &[(u8, Vec<u8>)]| d.iter().filter(|m| m.0 == 0x40).count();
            let answers = |d: &[(u8, Vec<u8>)]| d.iter().filter(|m| m.0 == drdp::TYPE_GUARANTEED && m.1.starts_with(&[0x49, 0x00])).cloned().collect::<Vec<_>>();

            let (a, b) = ((25275.115f32, 15766.627f32), (23533.45f32, 18890.77f32));
            let mut lib = Library::new();
            let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
            let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
            crate::stream::fill(&mut lib, w, a.0, a.1, &mut src);
            crate::stream::fill(&mut lib, w, b.0, b.1, &mut src);
            let tunaria = || vi::world::World::load(&lib, w).unwrap();
            let mut walker = Walker::arrive(tunaria(), Spawn::ground(a.0, a.1, 0.0));
            // the world entry's own screen down first, as in play: a move
            // while it is up is held from when it went up (`Screen::begin`)
            p.loading_step(&mut walker, true);
            assert!(!p.loading());
            // the game's clock (`Session::timer`), which the arrival's 0x40
            // reads too: a frame's never behind it
            let mut now = 0i64;
            let mut tick = |p: &mut Play, walker: &Walker, n: u32| {
                for _ in 0..n {
                    now = now.max(p.session.timer()) + i64::from(p.send_interval);
                    p.position_due(&walker.cam.walk.committed, now);
                }
            };

            // the control: in play, a 0x40 every update
            tick(&mut p, &walker, 3);
            assert_eq!(sent(&mut p).iter().map(|m| m.0).collect::<Vec<_>>(), [0x40; 3], "the control: a position every update in play");

            // a far port within the world: nothing until the screen comes down
            let floor = crate::walker::ground(&mut tunaria(), b.0, b.1).unwrap();
            // made FAR_HOLD_MS ago (the far move's hold past)
            let ago = |p: &Play| p.session.now() as i64 - crate::loading::FAR_HOLD_MS;
            p.msg_00b2(&mut walker, 0, [b.0, floor + 1.0, b.1], [0.5, 0.0, 0.0], 7, ago(&p));
            assert!(p.loading());
            tick(&mut p, &walker, 5);
            assert_eq!(sent(&mut p), [], "no answer and no 0x40 before the arrival");
            p.loading_step(&mut walker, true);
            assert!(!p.loading());
            let at = vi::selfstate::encode(0, &walker.cam.walk.committed, 0, p.target);
            assert_eq!(sent(&mut p), [answer(7), (0x40, at)], "the answer, then the 0x40 from the arrival");
            let pos = walker.cam.walk.committed.position;
            assert!((pos.x.0 - b.0).abs() < 0.01 && (pos.z.0 - b.1).abs() < 0.01 && (pos.y.0 - floor).abs() < 0.3, "{pos:?} on the floor at {floor}");
            // then in play again
            tick(&mut p, &walker, 2);
            assert_eq!(positions(&sent(&mut p)), 2, "positions again after the arrival");

            // into Odus (world 2): the old world's walk goes on meanwhile,
            // and none of it is sent; the answer and the 0x40 come from the
            // new world's walk at the arrival
            let odus = [7338.18f32, 54.21, 11124.25];
            p.msg_00b2(&mut walker, 2, odus, [1.0, 0.0, 0.0], 0x1234, ago(&p));
            assert!(p.world_pending());
            let (file, spawn) = p.take_world_change().expect("a world change");
            assert_eq!(file, "ODUS.ESF");
            tick(&mut p, &walker, 5);
            assert_eq!(sent(&mut p), [], "nothing while Odus is read");
            // the viewer's world entry: a walk begun there (Tunaria's
            // geometry stands in for Odus's: the messages are the test)
            let mut there = Walker::arrive(tunaria(), spawn);
            p.world_entered(&mut there);
            tick(&mut p, &there, 2);
            assert_eq!(sent(&mut p), [], "nothing until the zones round the arrival are in");
            p.loading_step(&mut there, true);
            let at = vi::selfstate::encode(2, &there.cam.walk.committed, 0, p.target);
            assert_eq!(sent(&mut p), [answer(0x1234), (0x40, at)], "world 2, from the arrival");
            let pos = there.cam.walk.committed.position;
            assert!((pos.x.0 - odus[0]).abs() < 0.01 && (pos.z.0 - odus[2]).abs() < 0.01);

            // two moves before the first is done: both answered, in order
            p.msg_00b2(&mut there, 2, [odus[0] + 50.0, odus[1], odus[2]], [0.0; 3], 1, 0);
            p.msg_00b2(&mut there, 2, [odus[0] + 90.0, odus[1], odus[2]], [0.0; 3], 2, 0);
            tick(&mut p, &there, 2);
            assert_eq!(sent(&mut p), []);
            p.loading_step(&mut there, true);
            let d = sent(&mut p);
            assert_eq!(answers(&d), [answer(1), answer(2)]);
            assert_eq!(d.last().map(|m| m.0), Some(0x40));
            assert!((there.cam.walk.committed.position.x.0 - (odus[0] + 90.0)).abs() < 0.01, "at the second's arrival");

            // a world the table lacks: no move, answered at once, play goes on
            p.msg_00b2(&mut there, 9, odus, [0.0; 3], 3, 0);
            assert!(!p.loading());
            assert_eq!(sent(&mut p), [answer(3)]);
            tick(&mut p, &there, 1);
            assert_eq!(positions(&sent(&mut p)), 1);

            // no self (`m_selfId` -1): nothing moves, answered at once
            p.session.self_id = None;
            let before = there.cam.walk.committed.position;
            p.msg_00b2(&mut there, 2, [odus[0] + 300.0, odus[1], odus[2]], [0.0; 3], 4, 0);
            assert!(!p.loading());
            assert_eq!(there.cam.walk.committed.position, before);
            assert_eq!(sent(&mut p), [answer(4)]);
        });
    }

    /// Petition 5512 ("upon death I stayed floating in blue space"): a
    /// respawn's move into another world carries no token, and while a page
    /// read the world its 0x40s went out with the new world's number at the
    /// old world's place; the server took that place and, once the world was
    /// in, moved the player back to it with an 0x00B2, which the client took
    /// as a move within the new world, off its ground, falling for minutes.
    /// Now nothing is sent until the world is entered, and a move into the
    /// world being entered goes to it (a world change again, at its place),
    /// never to the old world's walk; then the answer and the 0x40 from the
    /// arrival, in the new world. Controls: a 0x40 every update before, and
    /// again after.
    #[test]
    fn nothing_is_sent_from_the_old_world_while_another_is_entered() {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        }
        crate::s2::with_rules(crate::s2::Rules::retail(), || {
            let mut p = play();
            p.session.record = Some(Vec::new());
            let sent = |p: &mut Play| std::mem::take(p.session.record.as_mut().unwrap());
            let positions = |d: &[(u8, Vec<u8>)]| d.iter().filter(|m| m.0 == 0x40).count();
            let answer = |token: i64| {
                let mut w = net::stream::Writer::op(0x0049);
                w.signed(token);
                (drdp::TYPE_GUARANTEED, w.data)
            };
            let (a, b) = ((25275.115f32, 15766.627f32), (23533.45f32, 18890.77f32));
            let mut lib = Library::new();
            let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
            let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
            crate::stream::fill(&mut lib, w, a.0, a.1, &mut src);
            let tunaria = || vi::world::World::load(&lib, w).unwrap();
            let mut walker = Walker::arrive(tunaria(), Spawn::ground(a.0, a.1, 0.0));
            p.loading_step(&mut walker, true);
            let mut now = 0i64;
            let mut tick = |p: &mut Play, walker: &Walker, n: u32| {
                for _ in 0..n {
                    now = now.max(p.session.timer()) + i64::from(p.send_interval);
                    p.position_due(&walker.cam.walk.committed, now);
                }
            };
            let ago = |p: &Play| p.session.now() as i64 - crate::loading::FAR_HOLD_MS;
            tick(&mut p, &walker, 2);
            assert_eq!(positions(&sent(&mut p)), 2, "the control: a position every update in play");

            // the respawn's move into world 1 (no token, as a dump's)
            let bind = [8792.4f32, 62.1, 7355.0];
            assert!(p.teleport(&mut walker, 1, bind, [0.0; 3], ago(&p)));
            assert!(p.world_pending());
            let (file, _) = p.take_world_change().expect("a world change");
            tick(&mut p, &walker, 5);
            assert_eq!(sent(&mut p), [], "nothing while the new world is read: it would carry world 1 at the old world's place");

            // the server's move to a place of world 1 while it is read: the
            // world change goes there, the old world's walk untouched
            let old = walker.cam.walk.committed.position;
            let back = [b.0, 60.0, b.1];
            p.msg_00b2(&mut walker, 1, back, [0.5, 0.0, 0.0], 7, ago(&p));
            assert_eq!(walker.cam.walk.committed.position, old, "the old world's walk not moved");
            let (again, spawn) = p.take_world_change().expect("the move goes to the world being entered");
            assert_eq!((again, spawn.pos), (file, back));
            tick(&mut p, &walker, 3);
            assert_eq!(sent(&mut p), [], "still nothing");

            // entered there (Tunaria's geometry standing in): the answer and
            // the 0x40 from the arrival, world 1
            let mut there = Walker::arrive(tunaria(), spawn);
            p.world_entered(&mut there);
            p.loading_step(&mut there, true);
            let at = vi::selfstate::encode(1, &there.cam.walk.committed, 0, p.target);
            assert_eq!(sent(&mut p), [answer(7), (0x40, at)], "answered from the arrival, in world 1");
            let c = there.cam.walk.committed.position;
            assert!((c.x.0 - back[0]).abs() < 0.01 && (c.z.0 - back[2]).abs() < 0.01, "{c:?}");
            tick(&mut p, &there, 2);
            assert_eq!(positions(&sent(&mut p)), 2, "the control: positions again after");
        });
    }

    /// A death in the follow orbit: the death camera starts from where the
    /// camera looked (`ResetCamera`'s `m_camDir`, `m_camera.m_dir`, which
    /// `VICamera::CalcAxes` keeps unit) and looks somewhere every frame, a
    /// unit direction eased onto the body. The eye's direction is the body
    /// less the eye (`set_camera`), as long as the camera is far, and the
    /// ease reads its y as the pitch's sine. The control: a death camera
    /// started on the direction as the eye has it looks nowhere (NaN) in its
    /// first frames (2026-11-03: "when you die the screen glitches").
    #[test]
    fn a_death_in_the_follow_orbit_looks_from_the_camera_onto_the_body() {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        }
        let (x, z) = (25275.115f32, 15766.627f32);
        let mut lib = Library::new();
        let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
        let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
        crate::stream::fill(&mut lib, w, x, z, &mut src);
        let mut walker = Walker::arrive(vi::world::World::load(&lib, w).unwrap(), Spawn::ground(x, z, 0.5));
        let mut p = play();
        // the follow orbit (the first entry's `ToggleCameraStyle`), 8 out
        p.cam_saved = crate::camstyle::toggle(&mut walker.cam, false, None, &mut walker.scene);
        p.cam_entered = true;
        walker.cam.set_orbit_distance(F::new(8.0));
        walker.eye = walker.cam.process(&mut walker.scene);
        assert_eq!(walker.cam.camera_mode, 3);
        let given = walker.eye.direction;
        let mut unit = given;
        unit.normalize();
        let body = walker.cam.walk.phys.smooth_location().to_array();
        assert!(given.magnitude().0 > 4.0 && unit.y.0 < 0.0, "the eye looks down at the body from 8 out: {:?}", given.to_array());
        let frames = |mut d: crate::death::DeathCam| (0..240).map(|_| d.step(body, 1.0 / 30.0).1.to_array()).collect::<Vec<_>>();
        let raw = frames(crate::death::DeathCam::new(walker.eye.position.to_array(), given.to_array(), body));
        assert!(raw[..30].iter().any(|d| d.iter().any(|v| v.is_nan())), "the control: on the eye's direction it looks nowhere");
        p.msg_005e(&mut walker);
        let looks = frames(p.death.expect("dead"));
        for (k, d) in looks.iter().enumerate() {
            let m = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            assert!(d.iter().all(|v| v.is_finite()) && (m - 1.0).abs() < 1e-3, "frame {k}: {d:?}");
        }
        let u = unit.to_array();
        assert!(looks[0].iter().zip(u).all(|(a, b)| (a - b).abs() < 1e-3), "it starts where the camera looked: {:?} against {u:?}", looks[0]);
    }

    /// A coach taken with the start menu's inventory up (F3 20261028-021802,
    /// Liav's: "your camera becomes detached from your character"):
    /// `Msg00B2`'s `SetMode(0)` closes the start menu before `Respawn`
    /// (`CloseStartMenu(0)`'s `ApplyDefaultCamera`: the play camera put back,
    /// the walk and the camera let go), so after the coach's two moves the
    /// camera is the follow orbit (mode 3) behind the player at the distance
    /// it had, the menu down; opened again, the menu frames the character
    /// with its item menu down, and closed it puts the follow orbit back.
    /// Across worlds (a boat) the walk built there takes the follow orbit; a
    /// death with the menu up closes it the same way. Opened again over
    /// itself the menu is closed first, and opened and closed between two
    /// frames it leaves the camera as it was. The controls: the move as the
    /// client made it (`Respawn` alone, the mode set to 0 and the menu left
    /// up) leaves the framing (orbit mode 1) on in play under the menu, the
    /// walk held, and the menu opened and closed again puts the framing back
    /// as the play camera (the camera orbiting on its own round a player who
    /// walks and turns under it); a boat taken so carries the framing; a
    /// framing saved over the framing puts a framing back; and the close
    /// alone puts back the camera the open before saved.
    #[test]
    fn a_coach_taken_with_the_inventory_up_leaves_the_camera_behind_the_player() {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let client = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&client).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        }
        crate::s2::with_rules(crate::s2::Rules::retail(), || {
            let (a, b) = ((25275.115f32, 15766.627f32), (23533.45f32, 18890.77f32));
            let mut lib = Library::new();
            let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
            let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
            crate::stream::fill(&mut lib, w, a.0, a.1, &mut src);
            crate::stream::fill(&mut lib, w, b.0, b.1, &mut src);
            let tunaria = || vi::world::World::load(&lib, w).unwrap();
            let at_a = [a.0, crate::walker::ground(&mut tunaria(), a.0, a.1).unwrap() + 1.0, a.1];
            let at_b = [b.0, crate::walker::ground(&mut tunaria(), b.0, b.1).unwrap() + 1.0, b.1];
            let odus = [7338.18f32, 54.21, 11124.25];
            // in play at Freeport: the first entry's follow orbit
            // (`ToggleCameraStyle`), zoomed out to 8
            let in_play = || {
                let mut p = play();
                p.client_data(&img);
                let mut walker = Walker::arrive(tunaria(), Spawn::ground(a.0, a.1, 0.5));
                p.loading_step(&mut walker, true);
                let rc = p.race_camera();
                p.cam_saved = crate::camstyle::toggle(&mut walker.cam, false, rc, &mut walker.scene);
                p.cam_entered = true;
                walker.cam.set_orbit_distance(F::new(8.0));
                walker.eye = walker.cam.process(&mut walker.scene);
                (p, walker)
            };
            // what the frame's end does with the camera
            let frame_end = |p: &mut Play, walker: &mut Walker| p.start_menu_camera(&mut walker.cam, &mut walker.scene);
            // the start menu up (its HUD frame showing it, its frame's end
            // framing the character), then its inventory (`ShowItems`)
            let inventory_up = |p: &mut Play, walker: &mut Walker| {
                p.open_start_menu(true);
                if p.start_open.take().is_some() {
                    p.start.as_mut().unwrap().menu.visible = true;
                }
                frame_end(p, walker);
                p.items.visible = true;
            };
            let menu_up = |p: &Play| p.start.as_ref().is_some_and(|s| s.menu.visible);
            // the follow orbit's angle off straight behind the walk's heading
            let off_behind = |walker: &Walker| {
                let c = &walker.cam;
                let d = (c.cur.orbit.x.0 - c.walk.committed.angles.x.0 - std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
                d.min(std::f32::consts::TAU - d)
            };
            // the far hold of each move past (FAR_HOLD_MS ago)
            let ago = |p: &Play| p.session.now() as i64 - crate::loading::FAR_HOLD_MS;
            // a coach: two moves, each come down before the next
            let hops = [(at_b, 2.0f32), (at_a, 4.0)];

            let (mut p, mut walker) = in_play();
            inventory_up(&mut p, &mut walker);
            assert_eq!((walker.cam.camera_mode, p.locks, menu_up(&p)), (1, (false, false), true), "the character framed, the walk and the camera held");
            for (k, (to, heading)) in hops.into_iter().enumerate() {
                let since = ago(&p);
                p.msg_00b2(&mut walker, 0, to, [heading, 0.0, 0.0], k as u32, since);
                p.loading_step(&mut walker, true);
                frame_end(&mut p, &mut walker);
                assert!(!p.loading());
                assert_eq!((walker.cam.camera_mode, walker.cam.cur.dist.0), (3, 8.0), "move {k}: the follow orbit, at the 8 it had");
                assert!(off_behind(&walker) < 1e-3, "move {k}: behind the player at the arrival, {} off", off_behind(&walker));
            }
            assert_eq!((p.mode, menu_up(&p), p.start_open, p.locks), (0, false, None, (true, true)), "the menu down, the walk and the camera let go");
            let c = p.control_client();
            assert!(c.move_ok && c.look_ok);
            // opened again: framed, its item menu down; closed: the follow orbit
            p.open_start_menu(true);
            assert!(!p.items.visible, "ShowMain: the item menu down");
            frame_end(&mut p, &mut walker);
            assert_eq!(walker.cam.camera_mode, 1, "framed");
            p.close_start_menu(0);
            frame_end(&mut p, &mut walker);
            assert_eq!((walker.cam.camera_mode, walker.cam.cur.dist.0, p.locks), (3, 8.0, (true, true)), "the follow orbit put back");
            // opened again over itself: closed first, so what is put back is
            // still the follow orbit
            for _ in 0..2 {
                p.open_start_menu(true);
                frame_end(&mut p, &mut walker);
            }
            assert_eq!(walker.cam.camera_mode, 1);
            p.close_start_menu(0);
            frame_end(&mut p, &mut walker);
            assert_eq!(walker.cam.camera_mode, 3, "the follow orbit, not the framing");
            // zoomed in to 5 since the last open; the control: the close
            // alone (the open's ask overwritten by it, as the client kept
            // one) puts back the camera the open before saved, at 8
            walker.cam.set_orbit_distance(F::new(5.0));
            p.race_frame_due.push(false);
            frame_end(&mut p, &mut walker);
            assert_eq!(walker.cam.cur.dist.0, 8.0, "the control: the camera of the open before");
            // opened and closed between two frames: the camera as it was
            walker.cam.set_orbit_distance(F::new(5.0));
            p.open_start_menu(true);
            p.close_start_menu(0);
            frame_end(&mut p, &mut walker);
            assert_eq!((walker.cam.camera_mode, walker.cam.cur.dist.0, p.start_open), (3, 5.0, None), "as it was, the open not shown");

            // the control: the move as the client made it, `Respawn` alone
            let (mut q, mut w2) = in_play();
            inventory_up(&mut q, &mut w2);
            for (to, heading) in hops {
                let since = ago(&q);
                q.teleport(&mut w2, 0, to, [heading, 0.0, 0.0], since);
                q.loading_step(&mut w2, true);
                frame_end(&mut q, &mut w2);
            }
            assert_eq!((w2.cam.camera_mode, q.mode, menu_up(&q)), (1, 0, true), "the control: the framing on in play, under the menu");
            assert!(!q.control_client().move_ok, "the control: the walk held");
            // Start in play, and the menu closed again
            q.open_start_menu(true);
            frame_end(&mut q, &mut w2);
            q.close_start_menu(0);
            frame_end(&mut q, &mut w2);
            assert_eq!(w2.cam.camera_mode, 1, "the control: the framing put back as the play camera");
            // the control: a framing saved over the framing puts a framing back
            let (mut q, mut w2) = in_play();
            q.open_start_menu(true);
            frame_end(&mut q, &mut w2);
            q.race_frame_due.push(true);
            frame_end(&mut q, &mut w2);
            q.close_start_menu(0);
            frame_end(&mut q, &mut w2);
            assert_eq!(w2.cam.camera_mode, 1, "the control: the framing put back");

            // a boat into Odus with the menu up: the walk built there (on
            // Tunaria's geometry: the camera is the test) takes the follow
            // orbit; taken as the client took it, the framing
            for msg in [true, false] {
                let (mut p, mut walker) = in_play();
                inventory_up(&mut p, &mut walker);
                let since = ago(&p);
                if msg {
                    p.msg_00b2(&mut walker, 2, odus, [1.0, 0.0, 0.0], 9, since);
                } else {
                    p.teleport(&mut walker, 2, odus, [1.0, 0.0, 0.0], since);
                }
                let (file, spawn) = p.take_world_change().expect("a world change");
                assert_eq!(file, "ODUS.ESF");
                let mut there = Walker::arrive(tunaria(), spawn);
                p.world_entered(&mut there);
                frame_end(&mut p, &mut there);
                let want = if msg { (3, 8.0) } else { (1, walker.cam.cur.dist.0) };
                assert_eq!((there.cam.camera_mode, there.cam.cur.dist.0), want, "{}", if msg { "the follow orbit carried" } else { "the control: the framing carried" });
            }

            // a death with the menu up: closed, the play camera put back for
            // the death camera to start from
            let (mut p, mut walker) = in_play();
            inventory_up(&mut p, &mut walker);
            p.msg_005e(&mut walker);
            assert_eq!((walker.cam.camera_mode, walker.cam.cur.dist.0, p.mode, menu_up(&p)), (3, 8.0, 0, false));
            assert!(p.death.is_some());
        });
    }

    /// A creature with no body (model 0: the reference server's Ice Statue in Geyvax
    /// Cave, 0x101076) is targeted as on a PS2, where its actor holds the
    /// null sprite and `CycleTarget` asks only for an actor: R1 picks it, the
    /// mouse finds it (an upright two high where its body would stand), and
    /// its place is its actor's for the rings and the numbers, with no slot
    /// 4. The control: one in another world has no actor here and is left
    /// out (the statue alone is cycled to); the old rule, a body drawn, left
    /// the statue out too (R1 found nothing).
    #[test]
    fn a_creature_with_no_body_is_targeted() {
        let mut p = play();
        let creature = |id: u32, world: i8, at: [f32; 3], name: &str| net::entity::Entity {
            id,
            kind: 130,
            world,
            p18: 1,
            p19: 1,
            pos: at,
            actor_pos: at,
            creature: Some(net::entity::Creature { name: name.into(), ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(creature(0x0020_0001, 2, [1.0, 0.0, -10.0], "Elsewhere"));
        p.entities.slots[1] = Some(creature(0x0010_1076, 0, [0.0, 0.0, -10.0], "Ice Statue"));
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::NEG_Z, glam::Vec3::Y);
        p.cycle_target(false, glam::Vec3::ZERO, glam::Vec3::NEG_Z, vp, vp);
        assert_eq!(p.target, 0x0010_1076, "R1: the statue");
        p.cycle_target(false, glam::Vec3::ZERO, glam::Vec3::NEG_Z, vp, vp);
        assert_eq!(p.target, 0x0010_1076, "R1 again: still the only one with an actor");
        // a click a unit up its upright
        let c = vp * glam::Vec4::new(0.0, 1.0, -10.0, 1.0);
        let at = (((c.x / c.w + 1.0) * 0.5 * 640.0) as f64, ((1.0 - c.y / c.w) * 0.5 * 480.0) as f64);
        assert_eq!(p.creature_at(at, (640, 480), vp), Some(0x0010_1076));
        assert_eq!(p.actor_pos(0x0010_1076), Some([0.0, 0.0, -10.0]));
        assert_eq!(p.slot4_of(1), None, "no body, no slot 4");
        assert_eq!(p.actor_pos(0x0020_0001), None, "the control: another world's has no actor here");
    }

    /// Mouseover Casting (petition 2960): a heal cast from the bars with
    /// the pointer on the player's pet goes to the pet (0x0032 names it),
    /// the target kept, and a friend's utility spell (petition 3350:
    /// invisibility, levitation, an illusion) too, never a lull or a charm; Target First casts at a friendly target instead, and
    /// at the pet when the target is a foe. The controls: Off, a harmful
    /// spell, the Controller interface, the pointer off the pet, a stranger
    /// under it: the target, as ever.
    #[test]
    fn mouseover_casting_heals_the_friend_under_the_mouse() {
        use crate::settings::{ClientOptions, MouseoverCast, client, set_client};
        crate::settings::testing::reset(false);
        let mut p = play();
        p.session.record = Some(Vec::new());
        let creature = |id: u32, z: f32, x: f32, name: &str| net::entity::Entity { id, kind: 130, p18: 1, p19: 1, pos: [x, 0.0, z], actor_pos: [x, 0.0, z], creature: Some(net::entity::Creature { name: name.into(), ..Default::default() }), ..Default::default() };
        let (pet, foe, mate, stranger) = (0x0010_0003, 0x0010_0005, 0x0000_0102, 0x0010_0009);
        p.entities.slots[0] = Some(creature(pet, -10.0, 0.0, "Gobbler"));
        p.entities.slots[1] = Some(creature(foe, -10.0, 6.0, "an orc pawn"));
        p.entities.slots[2] = Some(creature(mate, -10.0, -6.0, "Groupmate"));
        p.entities.slots[3] = Some(creature(stranger, -10.0, 3.0, "Someone"));
        p.pet_id = pet;
        p.group.in_group = true;
        p.group.members = vec![crate::group::Member { id: mate, name: "Groupmate".into(), ..Default::default() }];
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::new(0.0, 1.0, 0.0), glam::Vec3::NEG_Z, glam::Vec3::Y);
        let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let at = |x: f32| {
            let c = m * glam::Vec4::new(x, 0.5, -10.0, 1.0);
            (((c.x / c.w + 1.0) * 0.5 * 640.0) as f64, ((1.0 - c.y / c.w) * 0.5 * 480.0) as f64)
        };
        p.pointer_view = Some((m, (640, 480)));
        p.pointer = Some(at(0.0));
        let heal = net::dump::Ability { id: 9, scope: 1, name: "Minor Healing".into(), desc: "Heals the target for 50 hit points".into(), ..Default::default() };
        let bolt = net::dump::Ability { id: 10, scope: 1, name: "Fire Bolt".into(), desc: "Target, decrease hitpoints by 40 (fire damage)".into(), ..Default::default() };
        p.target = foe;
        let set = |m: MouseoverCast, pc: bool| set_client(ClientOptions { mouseover_cast: m, pc_mode: pc, ..client() });
        set(MouseoverCast::Off, true);
        assert_eq!(p.mouseover_target(&heal), None, "the control: Off");
        let invis = net::dump::Ability { id: 12, scope: 1, name: "Invisibility".into(), desc: "Invisibility".into(), ..Default::default() };
        assert_eq!(p.mouseover_target(&invis), None, "the control: Off, a utility spell too");
        set(MouseoverCast::MouseoverFirst, true);
        assert_eq!(p.mouseover_target(&heal), Some(pet), "the pet under the mouse");
        assert_eq!(p.mouseover_target(&bolt), None, "the control: a harm goes at the target");
        // a friend's utility spell too (petition 3350), never one on a creature
        let utility = |name: &str, desc: &str| net::dump::Ability { id: 11, scope: 1, name: name.into(), desc: desc.into(), ..Default::default() };
        for (name, desc) in [("Superior Invisibility", "Target, invis, 10min"), ("Levitate", "Target, Levitate, 10min"), ("Illusion: Dwarf", "Target, Dwarf form, Faction Change, 10min")] {
            assert_eq!(p.mouseover_target(&utility(name, desc)), Some(pet), "{name}: the pet under the mouse");
        }
        for (name, desc) in [("Lull", "Reduces Aggression towards you."), ("Charm", "Target, Charm ; Increase 25% based on CHA, 2.2min")] {
            assert_eq!(p.mouseover_target(&utility(name, desc)), None, "the control: {name} goes at the target");
        }
        p.target = mate;
        assert_eq!(p.mouseover_target(&heal), Some(pet), "Mouseover First: the pet over the friendly target");
        set(MouseoverCast::TargetFirst, true);
        assert_eq!(p.mouseover_target(&heal), None, "Target First: the friendly target");
        p.target = foe;
        assert_eq!(p.mouseover_target(&heal), Some(pet), "Target First: a foe targeted, the pet");
        p.pointer = Some(at(3.0));
        assert_eq!(p.mouseover_target(&heal), None, "the control: a stranger under the mouse");
        p.pointer = None;
        assert_eq!(p.mouseover_target(&heal), None, "the control: the mouse off the window");
        p.pointer = Some(at(0.0));
        set(MouseoverCast::MouseoverFirst, false);
        assert_eq!(p.mouseover_target(&heal), None, "the control: the Controller interface");
        crate::settings::testing::reset(false);
    }

    /// Attack With Abilities (Heirloom petition 3015): which abilities start
    /// the auto-attack: attacks at a target (a nuke, a taunt, a kick by
    /// name), never a heal, a buff, the player's own or the group's.
    #[test]
    fn attack_abilities_are_the_harms_at_a_target() {
        let ab = |scope: i64, name: &str, desc: &str| net::dump::Ability { id: 1, scope, name: name.into(), desc: desc.into(), ..Default::default() };
        assert!(starts_attack(&ab(1, "Fire Bolt", "Target, decrease hitpoints by 40 (fire damage)")));
        assert!(starts_attack(&ab(1, "Taunt", "Taunts the target, increasing its hate")));
        assert!(starts_attack(&ab(1, "Kick", "")), "a melee art by its name");
        assert!(starts_attack(&ab(1, "Shield Bash", "")));
        assert!(!starts_attack(&ab(1, "Minor Healing", "Heals the target for 50 hit points")), "a heal");
        assert!(!starts_attack(&ab(1, "Strength", "Increases the target's strength for 30 min")), "a buff");
        assert!(!starts_attack(&ab(0, "Kick", "")), "the player's own");
        assert!(!starts_attack(&ab(2, "Fire Storm", "decrease hitpoints by 40 (fire damage)")), "the group's");
    }

    /// Attack With Abilities: off by default nothing starts; on, an attack
    /// ability at a foe starts the auto-attack (0x000F, as the button) once
    /// the server's lockout for it comes, not before; never a heal, never at
    /// a friend, never where the server turns automation off (`qol`), never
    /// for another ability's lockout.
    #[test]
    fn an_attack_ability_starts_the_auto_attack() {
        use crate::settings::{ClientOptions, client, qol, set_client};
        crate::settings::testing::reset(false);
        let mut p = play();
        p.session.record = Some(Vec::new());
        let creature = |id: u32, name: &str| net::entity::Entity { id, kind: 130, p18: 1, p19: 1, creature: Some(net::entity::Creature { name: name.into(), ..Default::default() }), ..Default::default() };
        let (foe, pet) = (0x0010_0005, 0x0010_0003);
        p.entities.slots[0] = Some(creature(foe, "an orc pawn"));
        p.entities.slots[1] = Some(creature(pet, "Gobbler"));
        p.pet_id = pet;
        let kick = net::dump::Ability { id: 10, slot: 0, valid: 1, scope: 1, name: "Kick".into(), ..Default::default() };
        let heal = net::dump::Ability { id: 11, slot: 1, valid: 1, scope: 1, name: "Minor Healing".into(), desc: "Heals the target for 50 hit points".into(), ..Default::default() };
        p.abilities.insert(10, kick);
        p.abilities.insert(11, heal);
        let sent_000f = |p: &mut Play| p.session.record.as_mut().map(std::mem::take).unwrap_or_default().iter().any(|(_, m)| m.starts_with(&[0x0F, 0x00]));
        let try_ = |p: &mut Play, id: i64, target: u32| {
            p.auto_attack = false;
            p.target = target;
            p.send_0032(id);
            let before = p.auto_attack;
            p.attack_with_ability(id);
            (before, p.auto_attack)
        };
        assert_eq!(try_(&mut p, 10, foe), (false, false), "off by default");
        set_client(ClientOptions { attack_abilities: true, ..client() });
        sent_000f(&mut p);
        assert_eq!(try_(&mut p, 10, foe), (false, true), "on: started when the server took it");
        assert!(sent_000f(&mut p), "as the attack button: 0x000F");
        assert_eq!(try_(&mut p, 11, foe), (false, false), "a heal");
        assert_eq!(try_(&mut p, 10, pet), (false, false), "at the pet");
        p.auto_attack = false;
        p.target = foe;
        p.send_0032(10);
        p.attack_with_ability(11);
        assert!(!p.auto_attack, "another ability's lockout");
        qol::set_off(qol::AUTO_CAST);
        assert_eq!(try_(&mut p, 10, foe), (false, false), "locked off by the server");
        qol::set_off(0);
        crate::settings::testing::reset(false);
    }

    #[test]
    fn a_finished_fight_stops_local_swings_and_keeps_the_corpse_lootable() {
        for toggle in [0, 1] {
            let mut p = play();
            let id: u32 = 0x200;
            p.options.auto_attack = toggle;
            p.session.record = Some(Vec::new());
            p.entities.slots[4] = Some(net::entity::Entity {
                id, kind: net::entity::TYPE_CREATURE, p18: 1, p19: 255,
                creature: Some(Default::default()), ..Default::default()
            });
            p.target_id(id);
            p.attack_press();
            p.refresh_target_state();
            assert!(p.auto_attack, "a live target is still being fought");

            // The server keeps the same entity and ID for looting.
            let corpse = p.entities.slots[4].as_mut().unwrap();
            corpse.p18 = 3;
            corpse.p19 = 0;
            corpse.creature.as_mut().unwrap().state = 14;
            p.refresh_target_state();
            assert!(!p.auto_attack, "swings continued on the corpse with toggle={toggle}");
            assert_eq!(p.target, id);
            p.attack_press();
            assert!(p.session.record.as_ref().unwrap().iter().any(|(_, m)| m.starts_with(&[0x15, 0])));

            let foe = p.entities.slots[4].as_mut().unwrap();
            foe.p18 = 1;
            foe.p19 = 255;
            foe.creature.as_mut().unwrap().state = 0;
            p.attack_press();
            p.clear_target();
            p.refresh_target_state();
            assert!(!p.auto_attack, "swings continued after clearing the target");
        }
    }

    /// Heirloom 2897: a dead pickclaw shaman with the player's merc standing
    /// over it could not be right-clicked to loot. A right click passes the
    /// player's own side over (its merc, its pet, a group member, a group
    /// member's merc) for the corpse behind them; anything else competes as
    /// before, the nearest the camera: a live goblin or a merchant in front
    /// of the corpse wins it, and a stranger's merc is not passed over. A
    /// left click is unchanged: the nearest, the merc.
    #[test]
    fn a_right_click_loots_the_corpse_under_a_merc() {
        let mut p = play();
        let me: u32 = 0x1DCD_6501;
        p.session.self_id = Some(u64::from(me));
        p.player.name = "Rollotomasi".into();
        let creature = |id: u32, z: f32, name: &str, p18: u8, p256: u8, npc_flags: u16| net::entity::Entity {
            id,
            kind: 130,
            p18,
            p19: 1,
            pos: [0.0, 0.0, z],
            actor_pos: [0.0, 0.0, z],
            creature: Some(net::entity::Creature { name: name.into(), p256, npc_flags, ..Default::default() }),
            ..Default::default()
        };
        let (corpse, merc, pet, mate, mate_merc, goblin) = (0x0010_0001, 0x0010_0002, 0x0010_0003, 0x1DCD_6502, 0x0010_0004, 0x0010_0005);
        p.session.mercs = Some(net::session::Mercs { own: true, names: vec!["Ralthas".into(), "Brann".into(), "Stranger".into()], owners: vec!["Rollotomasi".into(), "Groupmate".into(), "Someone".into()], ..Default::default() });
        p.entities.slots[0] = Some(creature(corpse, -12.0, "pickclaw shaman", 3, 0, 0));
        p.entities.slots[1] = Some(creature(merc, -9.0, "Ralthas", 1, 3, 0));
        p.pet_id = pet;
        p.group.in_group = true;
        p.group.members = vec![crate::group::Member { id: mate, name: "Groupmate".into(), ..Default::default() }];
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::new(0.0, 1.0, 0.0), glam::Vec3::NEG_Z, glam::Vec3::Y);
        let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let c = m * glam::Vec4::new(0.0, 0.5, -12.0, 1.0);
        let at = (((c.x / c.w + 1.0) * 0.5 * 640.0) as f64, ((1.0 - c.y / c.w) * 0.5 * 480.0) as f64);
        let right = |p: &Play| p.creature_at_for(at, (640, 480), m, true);
        assert_eq!(right(&p), Some(corpse), "the corpse behind the player's merc");
        assert_eq!(p.creature_at_for(at, (640, 480), m, false), Some(merc), "a left click: the nearest, as before");
        assert_eq!(p.creature_at(at, (640, 480), m), Some(merc));
        // the whole side in front: the pet, a group member and its merc too
        p.entities.slots[2] = Some(creature(pet, -9.5, "Gobaner", 1, 3, 0));
        p.entities.slots[3] = Some(creature(mate, -10.0, "Groupmate", 1, 2, 0));
        p.entities.slots[4] = Some(creature(mate_merc, -10.5, "Brann", 1, 3, 0));
        assert_eq!(right(&p), Some(corpse), "the corpse behind the pet, a group member and its merc");
        p.entities.slots[1] = None;
        p.entities.slots[3] = None;
        p.entities.slots[4] = None;
        assert_eq!(right(&p), Some(corpse), "the corpse behind the pet alone");
        // the click itself: the corpse targeted (its loot asked, 0x0015)
        p.click(right(&p), true);
        assert_eq!(p.target, corpse, "the corpse targeted, the loot asked");
        // a live goblin in front of the corpse wins, the nearest as before
        p.entities.slots[5] = Some(creature(goblin, -11.0, "pickclaw warrior", 1, 0, 0));
        assert_eq!(right(&p), Some(goblin), "a live goblin in front of the corpse");
        // a merchant in front of the corpse is talked to
        p.entities.slots[5] = Some(creature(goblin, -11.0, "Merchant Merb", 1, 0, 0x80));
        assert_eq!(right(&p), Some(goblin), "a merchant in front of the corpse");
        p.click(right(&p), true);
        assert_eq!(p.target, goblin, "the merchant targeted and talked to");
        // a stranger's merc in front of the corpse is not the player's side
        p.entities.slots[5] = Some(creature(goblin, -11.0, "Stranger", 1, 3, 0));
        assert_eq!(right(&p), Some(goblin), "a stranger's merc competes as anyone");
        // with only the player's side under the cursor, its nearest
        p.entities.slots[0] = None;
        p.entities.slots[5] = None;
        p.entities.slots[1] = Some(creature(merc, -9.0, "Ralthas", 1, 3, 0));
        assert_eq!(right(&p), Some(merc), "only the side: its nearest");
    }

    /// A small body's upright is picked `MIN_PICK_HEIGHT` tall at least (a
    /// 0.9 pickclaw's name plate sat low, Heirloom 2897); a tall one's plate
    /// is kept, and one with no plate stands two high.
    #[test]
    fn a_small_body_is_picked_at_least_min_height() {
        let foot = glam::Vec3::new(3.0, 5.0, -7.0);
        let low = pick_head(foot, Some([3.1, 5.9, -7.0]));
        assert_eq!(low, glam::Vec3::new(3.1, 5.0 + MIN_PICK_HEIGHT, -7.0), "raised to the least height");
        assert_eq!(pick_head(foot, Some([3.0, 8.0, -7.0])), glam::Vec3::new(3.0, 8.0, -7.0), "a tall one's plate kept");
        assert_eq!(pick_head(foot, None), foot + glam::Vec3::Y * 2.0, "no plate: two high");
        // a click a little above a lying corpse's plate still finds it
        let mut p = play();
        p.entities.slots[0] = Some(net::entity::Entity {
            id: 0x0010_0009,
            kind: 130,
            p18: 3,
            p19: 1,
            pos: [0.0, 0.0, -30.0],
            actor_pos: [0.0, 0.0, -30.0],
            creature: Some(net::entity::Creature { name: "pickclaw shaman".into(), ..Default::default() }),
            ..Default::default()
        });
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::new(0.0, 1.0, 0.0), glam::Vec3::NEG_Z, glam::Vec3::Y);
        let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let c = m * glam::Vec4::new(0.0, 1.5, -30.0, 1.0);
        let at = (((c.x / c.w + 1.0) * 0.5 * 640.0) as f64, ((1.0 - c.y / c.w) * 0.5 * 480.0) as f64);
        assert_eq!(p.creature_at_for(at, (640, 480), m, true), Some(0x0010_0009));
    }

    /// No target cycle takes a familiar (petitions 1881, 1902, 1903): Tab and
    /// R1 pass Healbot by (an NPC-bit NPC of that name), L1 the player's own
    /// wizard's Familiar; a click on Healbot still targets it. The controls:
    /// a merchant (the NPC bit too) and a creature of the world named
    /// "Familiar" (no pet: it fights) are still Tab's, and a wizard's
    /// Guardian (a combat pet) still L1's.
    #[test]
    fn no_target_cycle_takes_a_familiar() {
        let mut p = play();
        let me = 0x1DCD_6501;
        p.session.self_id = Some(u64::from(me));
        let creature = |id: u32, x: f32, name: &str, npc_flags: u16, p256: u8| net::entity::Entity {
            id,
            kind: 130,
            p18: 1,
            p19: 1,
            pos: [x, 0.0, -12.0],
            actor_pos: [x, 0.0, -12.0],
            creature: Some(net::entity::Creature { name: name.into(), npc_flags, p256, ..Default::default() }),
            ..Default::default()
        };
        let (healbot, merchant, wild, pet) = (0x0010_0001, 0x0010_0002, 0x0010_0003, 0x0010_0004);
        p.entities.slots[0] = Some(creature(healbot, 0.0, "Healbot", 0x80, 0));
        p.entities.slots[1] = Some(creature(merchant, 3.0, "Merchant Merb", 0x80, 0));
        p.entities.slots[2] = Some(creature(wild, -3.0, "Familiar", 0, 0));
        p.entities.slots[3] = Some(creature(pet, 1.5, "Lesser Familiar", 0, 3));
        p.pet_id = pet;
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::NEG_Z, glam::Vec3::Y);
        let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let cycle = |p: &mut Play, group: bool| -> Vec<u32> {
            (0..6)
                .map(|_| {
                    p.cycle_target(group, glam::Vec3::ZERO, glam::Vec3::NEG_Z, m, m);
                    p.target
                })
                .collect()
        };
        let tab = cycle(&mut p, false);
        assert!(!tab.contains(&healbot), "Tab passes Healbot by: {tab:x?}");
        assert!(tab.contains(&merchant) && tab.contains(&wild), "but not a merchant or a wild Familiar: {tab:x?}");
        assert!(!tab.contains(&pet), "nor takes the pet, as before: {tab:x?}");
        let l1 = cycle(&mut p, true);
        assert!(!l1.contains(&pet), "L1 passes the wizard's Familiar by: {l1:x?}");
        assert!(l1.contains(&me), "and still takes the player: {l1:x?}");
        // the control: a wizard's Guardian fights, and is L1's
        p.entities.slots[3] = Some(creature(pet, 1.5, "Lesser Guardian", 0, 3));
        assert!(cycle(&mut p, true).contains(&pet), "L1 takes a combat pet");
        // a click on Healbot still targets it
        let c = m * glam::Vec4::new(0.0, 1.0, -12.0, 1.0);
        let at = (((c.x / c.w + 1.0) * 0.5 * 640.0) as f64, ((1.0 - c.y / c.w) * 0.5 * 480.0) as f64);
        assert_eq!(p.creature_at(at, (640, 480), m), Some(healbot), "the mouse still finds Healbot");
        // the rule itself
        let c = |name: &str, npc_flags: u16, p256: u8| net::entity::Creature { name: name.into(), npc_flags, p256, ..Default::default() };
        for (name, flags, p256, want) in [
            ("Healbot", 0x80, 0, true),
            ("healbot ", 0x80, 0, true),
            ("Healbot", 0, 0, false), // no NPC bit: a creature of that name
            ("Arch Familiar", 0, 3, true),
            ("Gargoyle Familiar", 0, 3, true),
            ("Crazy Contraption", 0, 3, true),
            ("Invention", 0, 3, true),
            ("Swamp Friend", 0, 3, true),
            ("Gargoyle Guardian", 0, 3, false),
            ("Fire Elemental", 0, 3, false),
            ("Familiar", 0, 0, false),
            ("Merchant Merb", 0x80, 0, false),
        ] {
            assert_eq!(is_familiar(&c(name, flags, p256)), want, "{name:?} flags {flags:#x} p256 {p256}");
        }
    }

    /// R1 and Tab in a window wider than 4:3 go in the console's order (F3
    /// 20261026-154639, a tester at 1707x932: "a *slightly* higher preference to
    /// targeting mobs in front of you and close"). How far off the middle a
    /// creature is counts as the game's camera measures it
    /// (`walker.game_view(4/3)`); the window's projection draws its x at 4/3 over
    /// the aspect of that (0.73 at the tester's shape, x squared 0.53), and at the
    /// game's in a window narrower than 4:3. From a camera at the origin
    /// looking along -z: A, 40 ahead (0.28), then B, 13 away and 5 to the
    /// side (0.405), then C, past the 4:3 picture's side, which only the
    /// wide window shows (1.63: still cycled to); in a narrower window A and
    /// B, C out of its sides. The control: x measured as drawn, B came first
    /// (0.257), the order before.
    #[test]
    fn tab_goes_by_the_games_camera_in_a_wide_window() {
        let mut p = play();
        let creature = |id: u32, at: [f32; 3]| net::entity::Entity {
            id,
            kind: 130,
            p18: 1,
            p19: 1,
            pos: at,
            actor_pos: at,
            creature: Some(net::entity::Creature { name: format!("{id:x}"), ..Default::default() }),
            ..Default::default()
        };
        let (a, b, c) = (0x0010_0001, 0x0010_0002, 0x0010_0003);
        let b_at = [5.0, 0.0, -12.0];
        p.entities.slots[0] = Some(creature(b, b_at));
        p.entities.slots[1] = Some(creature(a, [0.0, 0.0, -40.0]));
        p.entities.slots[2] = Some(creature(c, [17.85, 0.0, -20.0]));
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::NEG_Z, glam::Vec3::Y);
        let aspect = 1707.0 / 932.0;
        let game = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let wide = crate::walker::projection_to(aspect, 6000.0) * view;
        let tall = crate::walker::projection_to(540.0 / 960.0, 6000.0) * view;
        // the scale: Hor+ draws x at 4/3 over the aspect, Vert+ at the game's
        let x = |m: glam::Mat4| {
            let h = m * glam::Vec3::from(b_at).extend(1.0);
            h.x / h.w
        };
        assert!((x(wide) - x(game) * (4.0 / 3.0) / aspect).abs() < 1e-6, "{} against {}", x(wide), x(game));
        assert!((x(tall) - x(game)).abs() < 1e-6, "{} against {}", x(tall), x(game));
        // four presses from no target
        let order = |p: &mut Play, game: glam::Mat4, drawn: glam::Mat4| -> Vec<u32> {
            p.target = u32::MAX;
            (0..4)
                .map(|_| {
                    p.cycle_target(false, glam::Vec3::ZERO, glam::Vec3::NEG_Z, game, drawn);
                    p.target
                })
                .collect()
        };
        assert_eq!(order(&mut p, game, wide), [a, b, c, a], "measured by the game's camera, in view as drawn");
        assert_eq!(order(&mut p, game, tall), [a, b, a, b], "narrower than 4:3: C out of view");
        assert_eq!(order(&mut p, wide, wide), [b, a, c, b], "the control: measured as drawn, B first");
    }

    fn cycle_creature(id: u32, at: [f32; 3], selectable: bool) -> net::entity::Entity {
        net::entity::Entity {
            id, kind: net::entity::TYPE_CREATURE, p18: u8::from(selectable), p19: 1,
            pos: at, actor_pos: at, creature: Some(Default::default()), ..Default::default()
        }
    }

    #[test]
    fn tab_and_r1_target_along_the_camera_from_the_character() {
        use std::f32::consts::PI;
        let (mut p, mut cam, mut room) = aim_rig(3);
        let feet = Vect3::of(10.0, 0.0, 10.0);
        let (rudolph, grimefod, nearer_off_axis, far_centre) = (0x201, 0x202, 0x203, 0x204);
        for (slot, (id, at, selectable)) in [
            (rudolph, [10.0, 0.0, 8.0], true),       // between the follow camera and the player
            (grimefod, [10.0, 0.0, 31.0], true),     // on the camera's heading through the player
            (nearer_off_axis, [13.0, 0.0, 18.0], true),
            (far_centre, [10.0, 0.0, 209.0], true),  // in reach of the player
            (0x205, [10.0, 0.0, 11.0], false),       // decorative reindeer
            (0x206, [10.0, 0.0, 210.0], true),       // exactly at the exclusive range limit
        ].into_iter().enumerate() {
            p.entities.slots[slot + 1] = Some(cycle_creature(id, at, selectable));
        }

        let towards_grimefod = [grimefod, nearer_off_axis, far_centre, grimefod];
        for (heading, orbit, zoom, expected) in [
            (0.0, PI, 12.0, towards_grimefod),
            (0.0, PI, 4.0, towards_grimefod),  // only the follow distance changes
            (PI, PI, 4.0, towards_grimefod),   // the character turns to face the same camera
            (PI, 0.0, 12.0, [rudolph; 4]),     // the camera orbits to look the other way
        ] {
            cam.set_location(feet, Vect3::of(heading, 0.0, 0.0), &mut room);
            cam.set_orbit_pitch_angle(F::ZERO);
            cam.set_orbit_distance(F::new(zoom));
            cam.set_orbit_angle(F::new(orbit));
            let eye = cam.process(&mut room);
            // The follow camera returns the displacement to its look-at point.
            // Walker::view normalizes it before constructing the view matrix.
            let dir = glam::Vec3::from(eye.direction.to_array()).normalize_or(glam::Vec3::Z);
            let view = glam::camera::rh::view::look_to_mat4(eye.position.to_array().into(), dir, glam::Vec3::Y);
            let game = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
            let drawn = crate::walker::projection_to(16.0 / 9.0, 6000.0) * view;
            p.select_target(1);
            assert_eq!(p.target, 0x100, "start on self");
            for id in expected {
                p.cycle_target_from_character(false, &cam.walk.phys, game, drawn);
                assert_eq!(p.target, id, "heading {heading}, camera orbit {orbit}, distance {zoom}");
            }
            if orbit == 0.0 {
                p.entities.slots[1] = None;
                p.cycle_target_from_character(false, &cam.walk.phys, game, drawn);
                assert_eq!(p.target, u32::MAX, "no eligible target ahead of the player");
            }
        }
    }

    #[test]
    fn zooming_in_keeps_the_first_tab_and_r1_target_ahead_of_the_character() {
        use std::path::PathBuf;

        let checkout = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Some(iso) = std::env::var_os("EQOA_ISO").map(PathBuf::from).or_else(|| checkout.is_file().then_some(checkout)) else {
            eprintln!("SKIP: set EQOA_ISO or provide run/eqoa.iso for the input test");
            return;
        };
        let mut lib = esf::Library::new();
        let tunaria = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
        let scene = vi::world::World::load(&lib, tunaria).unwrap();
        let at = [25275.0, 200.0, 15766.0];
        let mut walker = Walker::arrive(scene, Spawn { pos: at, heading: 0.0, placing: Placing::AsGiven });
        walker.cam.set_orbit_pitch_angle(F::new(0.12));
        walker.cam.set_orbit_distance(F::new(12.0));
        walker.cam.set_orbit_angle_behind();
        walker.eye = walker.cam.process(&mut walker.scene);

        const RUDOLPH: u32 = 0x201;
        const GRIMEFOD: u32 = 0x202;
        let mut p = play();
        for (slot, (id, depth, selectable)) in [
            (RUDOLPH, -5.5, true), (GRIMEFOD, 20.0, true), (0x203, 1.0, false),
        ].into_iter().enumerate() {
            let pos = [at[0], at[1], at[2] + depth];
            p.entities.slots[slot + 1] = Some(cycle_creature(id, pos, selectable));
        }
        fn first_picks(p: &mut Play, walker: &mut Walker) -> [u32; 2] {
            let aspect = 16.0 / 10.0;
            p.select_target(1);
            p.target_key(false, walker, aspect);
            let tab = p.target;
            p.target_key_up(walker);
            p.select_target(1);
            p.set_key(142, true, walker, aspect);
            let r1 = p.target;
            p.set_key(142, false, walker, aspect);
            [tab, r1]
        }

        let wide_eye = walker.eye_position();
        let orbit = walker.cam.cur.orbit.to_array();
        // the control: the Controller interface keeps the PS2's `CycleTarget`,
        // from the camera, which has Rudolph in front of it first
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: false, ..crate::settings::client() });
        assert_eq!(first_picks(&mut p, &mut walker), [RUDOLPH; 2], "the PS2's, from the camera");
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, ..crate::settings::client() });
        let wide = first_picks(&mut p, &mut walker);
        crate::mouse::zoom(&mut walker.cam, &mut walker.reach, 10.0);
        walker.eye = walker.cam.process(&mut walker.scene);
        let close_eye = walker.eye_position();
        assert!(wide_eye.z < at[2] - 5.5 && close_eye.z > at[2] - 5.5, "the zoom passes Rudolph: {wide_eye:?} -> {close_eye:?}");
        assert_eq!(walker.cam.cur.orbit.to_array(), orbit);
        assert_eq!(walker.cam.walk.phys.position.to_array(), at);
        let close = first_picks(&mut p, &mut walker);
        assert_eq!([wide, close], [[GRIMEFOD; 2]; 2], "first [Tab, R1] picks when zoomed out and in (PC interface)");
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: false, ..crate::settings::client() });
    }

    #[test]
    fn a_pitched_target_ray_passes_through_the_character() {
        use glam::Vec3;
        let mut p = play();
        let origin = Vec3::new(10.0, 20.0, 30.0);
        let body = WalkPhysics {
            position: v3((origin + Vec3::Y * 4.0).to_array()),
            height_offset: F::new(-4.0), // step smoothing draws the character at origin
            ..Default::default()
        };
        let forward = Vec3::new(0.0, -0.6, 0.8);
        let camera_offset = Vec3::new(0.0, 0.8, 0.6) * 4.0; // perpendicular to the view
        let eye = origin - forward * 12.0 + camera_offset;
        let view = glam::camera::rh::view::look_to_mat4(eye, forward, Vec3::Y);
        let vp = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let (player_ray, camera_ray) = (0x301, 0x302);
        p.entities.slots[0] = Some(cycle_creature(camera_ray, (origin + forward * 8.0 + camera_offset).to_array(), true));
        p.entities.slots[1] = Some(cycle_creature(player_ray, (origin + forward * 20.0).to_array(), true));
        // Below and just behind the character on a slope, yet in front of the camera.
        p.entities.slots[2] = Some(cycle_creature(0x303, (origin + Vec3::new(0.0, -2.0, -0.3)).to_array(), true));
        p.cycle_target_from_character(false, &body, vp, vp);
        assert_eq!(p.target, player_ray);
        p.cycle_target_from_character(false, &body, vp, vp);
        assert_eq!(p.target, camera_ray, "the nearer off-axis target is still in the cycle");
        p.cycle_target_from_character(false, &body, vp, vp);
        assert_eq!(p.target, player_ray, "the target downhill behind the player stays out of the cycle");
    }

    /// The raid list's: the wholeness of the roster, what a click may target, L1's
    /// cycle over those the client can see and Tab past them; off, the server told
    /// and what it sent forgotten. The controls: one out of sight, a player no one's
    /// group holds, and the roster's own four as ever.
    #[test]
    fn a_raid_group_reaches_past_the_roster_for_those_it_sees() {
        use net::entity::{Entity, TYPE_CREATURE};
        use net::session::RaidMember;
        let mut p = play();
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let me = 0x1DCD_6501;
        p.session.self_id = Some(u64::from(me));
        grouped(&mut p, &[0x100, me, 0x101, 0x102]);
        let at = |id: u32, x: f32| {
            Some(Entity { id, kind: TYPE_CREATURE, creature: Some(net::entity::Creature { name: format!("{id:x}"), ..Default::default() }), p18: 1, actor_pos: [x, 0.0, -12.0], ..Default::default() })
        };
        p.entities.slots[0] = at(0x100, 0.0);
        p.entities.slots[1] = at(0x103, 3.0); // a raid member past the roster, in sight
        p.entities.slots[2] = at(0x200, -3.0); // a stranger
        p.entities.slots[3] = at(0x105, -6.0); // a merc of the raid, in sight
        let row = |id: u32| RaidMember { id, name: format!("m{id}"), ..Default::default() };
        let merc = RaidMember { merc: true, ..row(0x105) };
        p.group.raid_page(6, 0, vec![row(0x100), row(me), row(0x101), row(0x103), merc, row(0x7F00_0104)]);
        assert!(p.sees_entity(0x103) && p.sees_entity(me), "in sight, and itself");
        assert!(!p.sees_entity(0x7F00_0104), "out of sight: its id is a stand-in");
        let cycle = |p: &mut Play, group: bool| -> Vec<u32> {
            let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::NEG_Z, glam::Vec3::Y);
            let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
            (0..7)
                .map(|_| {
                    p.cycle_target(group, glam::Vec3::ZERO, glam::Vec3::NEG_Z, m, m);
                    p.target
                })
                .collect()
        };
        let group = cycle(&mut p, true);
        assert!(group.contains(&0x103), "L1 reaches the raid member it sees: {group:x?}");
        assert!(!group.contains(&0x105), "but, Mercs in Raid List Off, not another group's merc: {group:x?}");
        assert!(!group.contains(&0x7F00_0104), "not one out of sight: {group:x?}");
        assert!(!group.contains(&0x200), "not a stranger: {group:x?}");
        crate::settings::set_client(crate::settings::ClientOptions { raid_mercs: true, ..Default::default() });
        let shown = cycle(&mut p, true);
        assert!(shown.contains(&0x105), "On, the raid's merc it sees: {shown:x?}");
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let tab = cycle(&mut p, false);
        assert!(tab.contains(&0x200), "Tab finds the stranger: {tab:x?}");
        assert!(!tab.contains(&0x103), "and passes the raid member: {tab:x?}");
        // off: the server told, what it sent forgotten, L1 back to the roster
        p.session.raid_roster_offer = true;
        crate::settings::set_client(crate::settings::ClientOptions { raid_list: false, ..Default::default() });
        p.agree_raid_roster();
        assert!(p.group.raid.is_empty());
        assert!(!cycle(&mut p, true).contains(&0x103), "the control: the roster's own");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// Raid Mercenaries (the owner, 2026-11-13: "lets hide mercs from raid group
    /// display"): Hidden by default, the raid list's rows are its players' alone
    /// while the roster keeps its merc, which L1's group cycle still reaches
    /// (the player's own group's; the others' see the next test);
    /// Shown, the merc's row too, with its coin. The control: every player's row
    /// either way.
    #[test]
    fn a_raids_mercs_are_hidden_from_its_list_unless_shown() {
        use net::entity::{Entity, TYPE_CREATURE};
        use net::session::RaidMember;
        let mut p = play();
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let me = 0x1DCD_6501;
        p.session.self_id = Some(u64::from(me));
        grouped(&mut p, &[me, 0x101]);
        let at = |id: u32, x: f32| {
            Some(Entity { id, kind: TYPE_CREATURE, creature: Some(net::entity::Creature { name: format!("{id:x}"), ..Default::default() }), p18: 1, actor_pos: [x, 0.0, -12.0], ..Default::default() })
        };
        p.entities.slots[0] = at(0x105, -3.0); // the raid's merc, in sight
        let row = |id: u32, class: u8| RaidMember { id, name: format!("m{id}"), class, group: 1, ..Default::default() };
        let merc = RaidMember { merc: true, ..row(0x105, 9) };
        p.group.raid_page(5, 0, vec![row(me, 0), row(0x101, 9), merc, row(0x102, 13), row(0x103, 2)]);
        let ids = |rows: &[crate::raidlist::Row]| rows.iter().map(|r| r.id).collect::<Vec<_>>();

        let hidden = p.raid_rows(Some(me), true);
        assert_eq!(ids(&hidden), [me, 0x101, 0x102, 0x103], "Hidden by default: the players' rows alone");
        assert_eq!(p.group.raid.len(), 5, "the roster keeps the merc");
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::NEG_Z, glam::Vec3::Y);
        let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let reached: Vec<u32> = (0..4)
            .map(|_| {
                p.cycle_target(true, glam::Vec3::ZERO, glam::Vec3::NEG_Z, m, m);
                p.target
            })
            .collect();
        assert!(reached.contains(&0x105), "L1 still reaches the hidden merc: {reached:x?}");

        crate::settings::set_client(crate::settings::ClientOptions { raid_mercs: true, ..Default::default() });
        let shown = p.raid_rows(Some(me), true);
        assert_eq!(ids(&shown), [me, 0x101, 0x105, 0x102, 0x103], "Shown: the merc's row in its place");
        assert_eq!(crate::raidlist::row_role(&shown[2]), crate::raidlist::Role::Merc, "with its coin");
        assert_eq!(crate::raidlist::row_role(&shown[1]), crate::raidlist::Role::Healer, "a player of its class keeps its role");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    /// L1's group cycle in a raid (a raid player's ticket, 2026-12-08: "after
    /// everyone I have to cycle through all the mercs too"): with Mercs in
    /// Raid List Off (the default) it passes the other groups' mercs by, as
    /// the list does, but keeps the player's own group's merc and the other
    /// groups' players; On, every merc in sight again. Tab passes every raid
    /// member by either way, and a click still targets the merc.
    #[test]
    fn l1_passes_the_other_groups_mercs_unless_shown() {
        use net::entity::{Entity, TYPE_CREATURE};
        use net::session::RaidMember;
        let mut p = play();
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let me = 0x1DCD_6501;
        p.session.self_id = Some(u64::from(me));
        grouped(&mut p, &[me, 0x101]);
        let at = |id: u32, x: f32| {
            Some(Entity { id, kind: TYPE_CREATURE, creature: Some(net::entity::Creature { name: format!("{id:x}"), ..Default::default() }), p18: 1, actor_pos: [x, 0.0, -12.0], ..Default::default() })
        };
        // in sight: the own group's merc, another group's player and its merc,
        // a third group's merc, and a stranger
        let (own_merc, other_player, other_merc, third_merc, stranger) = (0x105, 0x201, 0x205, 0x305, 0x900);
        for (i, (id, x)) in [(own_merc, -4.0), (other_player, -2.0), (other_merc, 0.0), (third_merc, 2.0), (stranger, 4.0)].into_iter().enumerate() {
            p.entities.slots[i] = at(id, x);
        }
        let row = |id: u32, group: u8| RaidMember { id, name: format!("m{id}"), class: 9, group, ..Default::default() };
        let merc = |id: u32, group: u8| RaidMember { merc: true, ..row(id, group) };
        p.group.raid_page(6, 0, vec![row(me, 1), row(0x101, 1), merc(own_merc, 1), row(other_player, 2), merc(other_merc, 2), merc(third_merc, 3)]);
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::NEG_Z, glam::Vec3::Y);
        let m = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let cycle = |p: &mut Play, group: bool| -> Vec<u32> {
            (0..10)
                .map(|_| {
                    p.cycle_target(group, glam::Vec3::ZERO, glam::Vec3::NEG_Z, m, m);
                    p.target
                })
                .collect()
        };

        let l1 = cycle(&mut p, true);
        assert!(!l1.contains(&other_merc) && !l1.contains(&third_merc), "Off: L1 passes the other groups' mercs by: {l1:x?}");
        assert!(l1.contains(&me) && l1.contains(&0x101) && l1.contains(&own_merc) && l1.contains(&other_player), "but keeps the player, its group, its merc and the raid's players: {l1:x?}");
        let tab = cycle(&mut p, false);
        assert_eq!(tab.iter().copied().collect::<std::collections::BTreeSet<_>>(), [stranger].into(), "Tab: the stranger alone, as before: {tab:x?}");

        crate::settings::set_client(crate::settings::ClientOptions { raid_mercs: true, ..Default::default() });
        let l1 = cycle(&mut p, true);
        assert!(l1.contains(&other_merc) && l1.contains(&third_merc) && l1.contains(&own_merc), "On: every merc in sight again: {l1:x?}");
        let tab = cycle(&mut p, false);
        assert!(!tab.contains(&other_merc), "and Tab still passes them by: {tab:x?}");

        // the control: a click on another group's merc targets it, Off too
        crate::settings::set_client(crate::settings::ClientOptions::default());
        let c = m * glam::Vec4::new(0.0, 1.0, -12.0, 1.0);
        let px = ((c.x / c.w + 1.0) * 0.5 * 640.0, (1.0 - c.y / c.w) * 0.5 * 480.0);
        assert_eq!(p.creature_at((f64::from(px.0), f64::from(px.1)), (640, 480), m), Some(other_merc), "a click still targets it");
        crate::settings::set_client(crate::settings::ClientOptions::default());
    }

    fn grouped(p: &mut Play, ids: &[u32]) {
        p.group.in_group = true;
        p.group.members = ids.iter().map(|&id| crate::group::Member { id, ..Default::default() }).collect();
    }

    /// 0x0036 (case 0x0036, `QuestStage`): the training points as the server
    /// now has them, a refund's as a level's. A change sets them, says word
    /// The player (0x100) in, drawn at (10, 0, 10), and a walk camera on the
    /// test room there facing 0.5, in camera mode `mode`. The `Play` is
    /// boxed: a test that makes several in one frame overflowed a debug
    /// build's 2 MB test thread once `Play` grew (CI, b6251ea0).
    fn aim_rig(mode: i32) -> (Box<Play>, WalkCamera<Ee>, crate::camreach::testing::Room) {
        let mut p = Box::new(play());
        p.entities.slots[0] = Some(net::entity::Entity { id: 0x100, kind: 130, ..Default::default() });
        p.self_at = Some(([10.0, 0.0, 10.0], None));
        let mut room = crate::camreach::testing::Room { t: 0, wall: f32::INFINITY };
        let mut cam = WalkCamera::<Ee>::default();
        cam.init(Vect3::of(10.0, 0.0, 10.0), Vect3::of(0.5, 0.0, 0.0), &mut room);
        cam.set_camera_mode(mode);
        (p, cam, room)
    }

    /// `VIWndGame::OnDrawSelf`'s hold: L1 or R1 pressed in play and still
    /// held more than 300 ms on (a frame of the game's) begins the manual
    /// camera (`BeginManualCamera`): mode 38, movement and the camera locked,
    /// the eye at the player's (the race camera's 1.68 without CLIENT's
    /// table), looking the walk's way in first person and the fixed follow,
    /// at once from first person and over 0.2 s otherwise; the orbit camera
    /// looks along the view, read back off its basis (here straight down
    /// +z, heading 0, and a view 30 degrees down: pitch 30). The controls:
    /// 200 ms is not yet, a frame not the game's waits, a window up gives the
    /// hold up, the free orbit (mode 1) and no player begin nothing.
    #[test]
    fn a_hold_of_300_ms_begins_the_manual_camera() {
        let along_z = Vect3::of(0.0, 0.0, 1.0);
        for mode in [0, 2] {
            let (mut p, mut cam, _) = aim_rig(mode);
            p.aim_hold = true;
            p.aim_at = p.session.now().wrapping_sub(200);
            p.manual_frame_on(&mut cam, along_z, true);
            assert_eq!((p.mode, p.aim_hold), (0, true), "mode {mode}: 200 ms, not yet");
            p.aim_at = p.session.now().wrapping_sub(301);
            p.manual_frame_on(&mut cam, along_z, false);
            assert_eq!(p.mode, 0, "mode {mode}: not a frame of the game's");
            p.manual_frame_on(&mut cam, along_z, true);
            assert_eq!((p.mode, p.locks, p.aim_hold), (38, (false, false), false), "mode {mode}");
            let e = cam.effect;
            assert_eq!(e.manual_xyz.to_array(), [10.0, 1.68, 10.0]);
            assert_eq!(e.manual_hpr.x.0, 0.5, "mode {mode}: the walk's heading");
            let (terp, rate) = if mode == 0 { (1.0, 0.0) } else { (0.0, (F::<Ee>::ONE / F::new(0.2)).0) };
            assert_eq!((e.manual_terp.0, e.manual_terp_rate.0), (terp, rate), "mode {mode}");
        }
        // the orbit camera: the view's way, its pitch read off the basis
        let (mut p, mut cam, _) = aim_rig(3);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(301);
        let down = Vect3::of(0.0, -(30f32.to_radians().sin()), 30f32.to_radians().cos());
        p.manual_frame_on(&mut cam, down, true);
        assert_eq!(p.mode, 38);
        let h = cam.effect.manual_hpr;
        assert!(h.x.0.abs() < 1e-6 && (h.y.0 - 30f32.to_radians()).abs() < 1e-5, "{h:?}");
        // the pitch held short of straight down
        let (mut p, mut cam, _) = aim_rig(3);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(301);
        p.manual_frame_on(&mut cam, Vect3::of(0.0, -1.0, 1e-4), true);
        assert_eq!(cam.effect.manual_hpr.y.0, 1.5607964);
        // a window up: the hold given up
        let (mut p, mut cam, _) = aim_rig(0);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(400);
        p.mode = 12;
        p.manual_frame_on(&mut cam, along_z, true);
        assert_eq!((p.mode, p.aim_hold), (12, false));
        // the free orbit, and no player: nothing
        let (mut p, mut cam, _) = aim_rig(1);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(400);
        p.manual_frame_on(&mut cam, along_z, true);
        assert_eq!((p.mode, p.aim_hold, cam.effect.manual_terp.0), (0, false, 0.0));
        let (mut p, mut cam, _) = aim_rig(0);
        p.entities.slots[0] = None;
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(400);
        p.manual_frame_on(&mut cam, along_z, true);
        assert_eq!(p.mode, 0);
    }

    /// `ResetView`, L1 or R1 let go: out of the orbit camera the walk faces
    /// the look's heading and the follow camera is put behind it, blended out
    /// over 0.2 s (first person at once); the orbit camera is put behind the
    /// look and its body keeps its heading; play again with movement and the
    /// camera free. Let go in play, the hold is given up. The control:
    /// without the player nothing changes.
    #[test]
    fn letting_go_ends_the_manual_camera_facing_the_look() {
        let along_z = Vect3::of(0.0, 0.0, 1.0);
        let begun = |mode: i32| {
            let (mut p, mut cam, room) = aim_rig(mode);
            p.aim_hold = true;
            p.aim_at = p.session.now().wrapping_sub(301);
            p.manual_frame_on(&mut cam, along_z, true);
            assert_eq!(p.mode, 38, "mode {mode}");
            cam.effect.manual_terp = F::ONE;
            cam.effect.manual_terp_rate = F::ZERO;
            cam.effect.manual_hpr.x = F::new(1.25);
            (p, cam, room)
        };
        for mode in [0, 2, 3] {
            let (mut p, mut cam, mut room) = begun(mode);
            p.target_key_up_on(&mut cam, &mut room);
            assert_eq!((p.mode, p.locks, p.manual_on), (0, (true, true), false), "mode {mode}");
            let heading = cam.walk.committed.angles.x.0;
            assert_eq!(heading, if mode == 3 { 0.5 } else { 1.25 }, "mode {mode}: the body's heading");
            let rate = cam.effect.manual_terp_rate.0;
            if mode == 0 {
                assert_eq!((cam.effect.manual_terp.0, rate), (0.0, 0.0), "first person: at once");
            } else {
                assert_eq!((cam.effect.manual_terp.0, rate), (1.0, (F::<Ee>::new(-1.0) / F::new(0.2)).0), "mode {mode}: blended out");
                // the camera behind: the body's heading in 2, the look's in 3
                let behind = (F::<Ee>::new(if mode == 3 { 1.25 } else { heading }) + F::new(std::f32::consts::PI)).fmodf(F::new(std::f32::consts::TAU));
                assert!((cam.cur.orbit.x.0 - behind.0).abs() < 1e-5, "mode {mode}: orbit {} behind {}", cam.cur.orbit.x.0, behind.0);
            }
        }
        // let go in play: the hold given up
        let (mut p, mut cam, mut room) = aim_rig(0);
        p.aim_hold = true;
        p.target_key_up_on(&mut cam, &mut room);
        assert_eq!((p.mode, p.aim_hold), (0, false));
        // the control: no player
        let (mut p, mut cam, mut room) = begun(0);
        p.entities.slots[0] = None;
        p.target_key_up_on(&mut cam, &mut room);
        assert_eq!((p.mode, cam.walk.committed.angles.x.0), (38, 0.5));
    }

    /// The manual camera a frame drawn: the eye follows the player's place
    /// (`SetManualXyz`); a window's `SetMode` taking mode 38 from it ends it
    /// at once (the client's), but a blend out after `ResetView` goes on
    /// (the control); a camera built again under it leaves mode 38.
    #[test]
    fn the_manual_eye_follows_the_player_and_is_never_left_behind() {
        let along_z = Vect3::of(0.0, 0.0, 1.0);
        let (mut p, mut cam, mut room) = aim_rig(2);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(301);
        p.manual_frame_on(&mut cam, along_z, true);
        p.self_at = Some(([12.0, 1.0, 9.0], None));
        p.manual_frame_on(&mut cam, along_z, false);
        assert_eq!(cam.effect.manual_xyz.to_array(), [12.0, (F::<Ee>::new(1.0) + F::new(1.68)).0, 9.0]);
        // a window's SetMode
        cam.effect.manual_terp = F::ONE;
        cam.effect.manual_terp_rate = F::ZERO;
        p.mode = 0;
        p.manual_frame_on(&mut cam, along_z, false);
        assert_eq!((cam.effect.manual_terp.0, p.manual_on), (0.0, false), "ended at once");
        // the control: ResetView's blend out goes on
        let (mut p, mut cam, _) = aim_rig(2);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(301);
        p.manual_frame_on(&mut cam, along_z, true);
        cam.effect.manual_terp = F::ONE;
        p.reset_view_on(&mut cam, &mut room);
        p.manual_frame_on(&mut cam, along_z, false);
        assert_eq!((cam.effect.manual_terp.0, cam.effect.manual_terp_rate.0), (1.0, (F::<Ee>::new(-1.0) / F::new(0.2)).0), "still blending out");
        // a camera built again (a world change): mode 38 left
        let (mut p, mut cam, _) = aim_rig(2);
        p.aim_hold = true;
        p.aim_at = p.session.now().wrapping_sub(301);
        p.manual_frame_on(&mut cam, along_z, true);
        cam.effect = Default::default();
        p.manual_frame_on(&mut cam, along_z, false);
        assert_eq!((p.mode, p.locks), (0, (true, true)));
    }

    /// `TargetCentre`'s choice, from a camera at the origin looking along +z
    /// (the game's 55 degrees and 10/7; a 16:9 window drawn Hor+): the
    /// selectable creature in view nearest the picture's middle, measured in
    /// the game's picture: B, 0.3 up at 10, beats A, 0.5 to the side (in the
    /// 4:3 picture's units, 0.058 against 0.067); the player, the pet, one of
    /// a player's side, one not selectable and one behind the camera never;
    /// one at the wide window's edge only when nothing else is in view, and
    /// none at all is none. The controls: measured through the 16:9 view as
    /// drawn, A would be nearer. Nothing 200 or more from the camera, Tab's
    /// reach, though nearer the middle (just inside it is the control).
    #[test]
    fn the_target_is_the_creature_nearest_the_middle() {
        let view = glam::camera::rh::view::look_to_mat4(glam::Vec3::ZERO, glam::Vec3::Z, glam::Vec3::Y);
        let game = crate::walker::projection_to(4.0 / 3.0, 6000.0) * view;
        let drawn = crate::walker::projection_to(16.0 / 9.0, 6000.0) * view;
        let seen = |id: u32, at: [f32; 3]| Seen { id, at, selectable: true, side: false, d2: glam::Vec3::from(at).length_squared() };
        let a = seen(1, [0.5, 0.0, 10.0]);
        let b = seen(2, [0.0, 0.3, 10.0]);
        let others = [
            seen(0x100, [0.0, 0.0, 10.0]),
            seen(7, [0.0, 0.0, 10.0]),
            Seen { side: true, ..seen(3, [0.0, 0.0, 10.0]) },
            Seen { selectable: false, ..seen(4, [0.0, 0.0, 10.0]) },
            seen(5, [0.0, 0.0, -10.0]),
        ];
        let mut all = vec![a, b];
        all.extend(others);
        assert_eq!(centre_choice(&all, Some(0x100), 7, game, drawn), Some(2));
        // the wide window's edge: past the 4:3 picture's side, in the 16:9 one
        let edge = seen(6, [8.5, 0.0, 10.0]);
        assert_eq!(centre_choice(&[edge, a], Some(0x100), 7, game, drawn), Some(1));
        assert_eq!(centre_choice(&[edge], Some(0x100), 7, game, drawn), Some(6));
        assert_eq!(centre_choice(&others, Some(0x100), 7, game, drawn), None);
        // the control: measured as drawn
        assert_eq!(centre_choice(&[a, b], Some(0x100), 7, drawn, drawn), Some(1));
        // Tab's reach: dead ahead at 250 is passed over for one off to the
        // side at 20; just inside 200 it is taken; alone at 250, nothing
        let far = seen(8, [0.0, 0.0, 250.0]);
        let side = seen(9, [3.0, 0.0, 20.0]);
        assert_eq!(centre_choice(&[far, side], Some(0x100), 7, game, drawn), Some(9));
        assert_eq!(centre_choice(&[seen(8, [0.0, 0.0, 199.0]), side], Some(0x100), 7, game, drawn), Some(8));
        assert_eq!(centre_choice(&[far], Some(0x100), 7, game, drawn), None);
    }

    /// The target box's level (Live petition 5130): the target creature's,
    /// once the server offered it, with Target Level on. The controls: no
    /// offer (the reference server, any other server), Target Level off, no target, a
    /// target that is not a creature: none, the game's box.
    #[test]
    fn the_target_box_has_its_level_only_where_the_server_offered_it() {
        let mut p = play();
        let creature = net::entity::Creature { level: 32, ..Default::default() };
        p.entities.slots[2] = Some(net::entity::Entity { id: 0x22, kind: net::entity::TYPE_CREATURE, creature: Some(creature), ..Default::default() });
        p.entities.slots[3] = Some(net::entity::Entity { id: 0x33, ..Default::default() });
        p.target = 0x22;
        assert_eq!(p.target_level(true), None, "no offer: the game's box");
        p.session.con_level_offer = true;
        assert_eq!(p.target_level(true), Some(32));
        assert_eq!(p.target_level(false), None, "Target Level off");
        p.target = 0x33;
        assert_eq!(p.target_level(true), None, "no creature");
        p.target = u32::MAX;
        assert_eq!(p.target_level(true), None, "no target");
    }

    /// The game's own UI (go-eqoa-server's 0x7EA0): what the session was told
    /// is off is off each frame, the target's level with it; a session told
    /// nothing (any other server) turns nothing off; out of the world nothing
    /// stays off.
    #[test]
    fn the_server_turns_the_additions_off_for_its_session() {
        use crate::settings::qol;
        crate::settings::testing::reset(false);
        let mut p = play();
        let creature = net::entity::Creature { level: 32, ..Default::default() };
        p.entities.slots[2] = Some(net::entity::Entity { id: 0x22, kind: net::entity::TYPE_CREATURE, creature: Some(creature), ..Default::default() });
        p.target = 0x22;
        p.session.con_level_offer = true;
        p.session.expansion = 2;
        crate::settings::set_client(crate::settings::ClientOptions { ability_bars: 4, ..crate::settings::client() });
        p.server_ui();
        assert!(!qol::off(qol::MAP) && crate::settings::map(), "nothing said: the map");
        assert_eq!(p.ability_bars(), 4, "and four bars");
        assert_eq!(p.target_level(crate::settings::client().target_level), Some(32), "and the level");
        p.session.qol_off = 0xFFF;
        p.server_ui();
        assert_eq!(p.ability_bars(), 2, "the game's two bars");
        assert!(qol::off(qol::MAP) && !crate::settings::map() && !crate::settings::quest_tracker(), "told: none (the map off by default)");
        assert_eq!(p.target_level(crate::settings::client().target_level), None, "nor the level");
        assert_eq!(crate::trainer::stat_text(343, 435), "343", "the stat's value alone");
        drop(p);
        assert!(!qol::off(qol::MAP) && crate::settings::map(), "out of the world: back");
        assert_eq!(crate::settings::ability_bars(), 4, "the four bars chosen");
        assert_eq!(crate::trainer::stat_text(343, 435), "343/435");
    }

    /// The choice made the target: a change stops the attack and drops the
    /// target's info (and asks the server, 0x0010), none too; the same
    /// again changes nothing.
    #[test]
    fn a_new_centre_target_stops_the_attack() {
        let mut p = play();
        p.target = 5;
        p.auto_attack = true;
        p.target_info = Some(3);
        assert!(!p.centre_target(Some(5)), "the same: nothing");
        assert_eq!((p.auto_attack, p.target_info), (true, Some(3)));
        assert!(p.centre_target(Some(6)));
        assert_eq!((p.target, p.auto_attack, p.target_info), (6, false, None));
        assert!(p.centre_target(None), "none is a change too");
        assert_eq!(p.target, u32::MAX);
    }

    /// `DrawReticle`'s alpha, a frame of the game's: full on a new target,
    /// then 0.05 less a frame (the EE's arithmetic), never under half; ten
    /// frames from full to half, at 30 and at 165 frames a second drawn (it
    /// steps with the HUD, `frames.rs`). The control: stepped every frame
    /// drawn, 165 Hz reaches half in a sixth of the time.
    #[test]
    fn the_crosshair_flashes_and_fades_to_half_a_frame_of_the_games() {
        let (a, next) = reticle_step(F::new(0.5), true);
        assert_eq!((a.0, next.0), (1.0, (F::<Ee>::ONE - F::new(0.05)).0));
        assert_eq!(reticle_step(F::new(0.5), false), (F::new(0.5), F::new(0.5)), "held at half");
        let mut alpha = F::<Ee>::ONE;
        let mut steps = 0;
        while alpha > F::new(0.5) {
            alpha = reticle_step(alpha, false).1;
            steps += 1;
        }
        assert_eq!(steps, 10);
        let half_at = |hz: f64, every_frame: bool| {
            let mut clock = crate::frames::Frames::default();
            let mut alpha = F::<Ee>::ONE;
            for i in 0..hz as usize * 2 {
                let t = i as f64 * 1000.0 / hz;
                if (clock.due(t) || every_frame) && alpha > F::new(0.5) {
                    alpha = reticle_step(alpha, false).1;
                    if alpha == F::new(0.5) {
                        return t;
                    }
                }
            }
            f64::INFINITY
        };
        for hz in [30.0, 165.0] {
            assert!((half_at(hz, false) - 300.0).abs() < 40.0, "{hz} Hz: {}", half_at(hz, false));
        }
        assert!(half_at(165.0, true) < 70.0, "the control");
    }

    /// 625 in a dialog opened without sound 15 (`b` 0), plays sound 7 when the
    /// byte asks, and refreshes the trainer; queued behind an open window, the
    /// dialog waits its turn. The controls: the same points again change
    /// nothing, a byte of 0 plays no sound 7, and a message cut short is
    /// read as nothing.
    #[test]
    fn training_points_come_from_0x0036() {
        let msg = |flag: u8, points: i64| {
            let mut w = net::stream::Writer::op(0x0036);
            w.u8(flag).signed(points);
            w.data[2..].to_vec()
        };
        let sevens = |p: &Play| p.cues.iter().filter(|c| matches!(c, crate::sound::Cue::Ui(7))).count();
        let fifteens = |p: &Play| p.cues.iter().filter(|c| matches!(c, crate::sound::Cue::Ui(15))).count();
        let mut p = play();
        let (mut cam, mut room) = (WalkCamera::<Ee>::default(), crate::camreach::testing::Room { t: 0, wall: f32::INFINITY });
        p.dump.player.p40 = 3;
        p.msg_0036(&msg(1, 10), &mut cam, &mut room);
        assert_eq!(p.dump.player.p40, 10, "the refund's points");
        assert_eq!((sevens(&p), fifteens(&p)), (1, 0), "sound 7 for the byte, no sound 15 (b 0)");
        assert_eq!(p.mode, 9, "word 625 in the dialog, in play at once");
        assert!(std::mem::take(&mut p.trainer_refresh), "the trainer refreshed");
        // the same points again: QuestStage only on a change
        p.mode = 0;
        p.cues.clear();
        p.msg_0036(&msg(1, 10), &mut cam, &mut room);
        assert_eq!((p.dump.player.p40, sevens(&p), p.mode, p.trainer_refresh), (10, 0, 0, false));
        // a byte of 0: the dialog, no sound 7; behind the trainer it waits
        p.mode = 12;
        p.msg_0036(&msg(0, 4), &mut cam, &mut room);
        assert_eq!((p.dump.player.p40, sevens(&p), p.mode), (4, 0, 12));
        let want = vi::ui::expand(&vi::ui::wide("(word 625)"), 218, true, &vi::ui::ExpandContext::default());
        assert_eq!(p.dialogs.back(), Some(&want), "queued");
        // cut short: nothing read
        p.msg_0036(&[1], &mut cam, &mut room);
        assert_eq!(p.dump.player.p40, 4);
        // go-eqoa-server's buildTrainingPoints(true, 25) after its opcode:
        // the byte 1, then zigzag 25
        p.msg_0036(&[0x01, 50], &mut cam, &mut room);
        assert_eq!(p.dump.player.p40, 25);
    }

    /// 0x001C: the trainer's stat cap (`m_p44`), four raw bytes; cut short,
    /// nothing (the control).
    /// The guaranteed messages in the client's datagrams, each starting
    /// with its opcode (read as `net`'s own tests read them; a state
    /// message ends the datagram's reading, none goes out here).
    pub(super) fn guaranteed(datagrams: &[Vec<u8>]) -> Vec<Vec<u8>> {
        use drdp::buffer::Buffer;
        let mut out = Vec::new();
        for d in datagrams {
            let mut b = Buffer::reader(&d[..d.len().saturating_sub(4)]);
            b.u16();
            b.u16();
            while b.remaining() > 0 && !b.overflow {
                let h = drdp::read_segment_header(&mut b, 0, 0);
                let mut s = Buffer::reader(&b.rest()[..(h.size as usize).min(b.rest().len())]);
                b.skip(h.size as usize);
                if h.flags & 0x30000 != 0 || s.max == 0 {
                    continue;
                }
                let f = s.u8();
                if f & 0x40 != 0 {
                    s.u32();
                }
                s.u16();
                if f & 1 != 0 {
                    s.u16();
                    if f & 4 != 0 {
                        s.packed();
                    }
                }
                if f & 2 != 0 {
                    s.u16();
                    if f & 8 != 0 {
                        s.packed();
                    }
                }
                if f & 0x10 != 0 {
                    while s.u8() != 248 && !s.overflow {
                        s.u16();
                    }
                }
                while s.remaining() > 0 && !s.overflow {
                    let ty = s.u8();
                    let size = s.size() as usize;
                    if ty.wrapping_add(7) < 3 {
                        s.u16();
                        if ty == drdp::TYPE_GUARANTEED {
                            out.push(s.rest()[..size.min(s.rest().len())].to_vec());
                        }
                        s.skip(size);
                    } else if ty == 252 {
                        s.skip(size);
                    } else {
                        break;
                    }
                }
            }
        }
        out
    }

    /// NPC/PC Display and Distance against the server: one that offered
    /// nothing (the control: the reference server's, eqoa.live's) is told nothing and the
    /// game's 24 are read; an offer is answered once with the player's numbers
    /// (the slots within it), again when either changes; a lowered number
    /// drops what was past it.
    #[test]
    fn npc_pc_display_agrees_with_the_server() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        let mut p = Play::new(s, Player::default(), Box::default());
        let asked = |p: &mut Play| -> Vec<Vec<u8>> {
            p.session.flush();
            let out = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x00, 0x7E])).collect();
            sent.borrow_mut().clear();
            out
        };
        asked(&mut p);
        crate::settings::set_client(crate::settings::ClientOptions { entity_slots: 128, ..Default::default() });

        p.agree_entity_view();
        assert!(asked(&mut p).is_empty(), "the control: no offer, nothing sent");
        assert_eq!(p.entities.limit, 24);
        assert_eq!(p.options_wnd.server_note.as_deref(), Some("This server: 24 (the game's)"));

        p.session.entity_view_offer = Some((204, 1000));
        p.agree_entity_view();
        assert_eq!(asked(&mut p), [vec![0x00, 0x7E, 128, 0, 0, 0, 200, 0, 0, 0]], "128 within the default 200");
        assert_eq!(p.entities.limit, 128);
        assert_eq!(p.options_wnd.server_note.as_deref(), Some("This server: 204 within 1000"));
        p.agree_entity_view();
        assert!(asked(&mut p).is_empty(), "told once");
        crate::settings::set_client(crate::settings::ClientOptions { entity_slots: 128, entity_view: 600, ..Default::default() });
        p.agree_entity_view();
        assert_eq!(asked(&mut p), [vec![0x00, 0x7E, 128, 0, 0, 0, 0x58, 0x02, 0, 0]], "the distance changed: told again");

        p.entities.slots[100] = Some(net::entity::Entity { id: 0x4242, kind: 130, ..Default::default() });
        p.entities.slots[50] = Some(net::entity::Entity { id: 0x4343, kind: 130, ..Default::default() });
        crate::settings::set_client(crate::settings::ClientOptions { entity_slots: 64, entity_view: 600, ..Default::default() });
        p.agree_entity_view();
        assert_eq!(asked(&mut p), [vec![0x00, 0x7E, 64, 0, 0, 0, 0x58, 0x02, 0, 0]]);
        assert!(p.entities.slots[100].is_none() && p.entities.slots[50].is_some(), "past 64 dropped, within kept");

        p.session.entity_view_offer = Some((40, 500));
        p.agree_entity_view();
        assert_eq!(asked(&mut p), [vec![0x00, 0x7E, 40, 0, 0, 0, 0x58, 0x02, 0, 0]], "the server's most slots; the distance is the server's to cap");
        assert_eq!(p.entities.limit, 40);
    }

    /// Case 0x077A, the server's OutMatched: word 1196 ("You are
    /// outmatched...") in red, auto-attack off, and 0x077B (1915) sent
    /// back, as CLIENT's case does. The control: the same flush with
    /// nothing received sends no 0x077B and leaves the attack on.
    #[test]
    fn outmatched_says_so_stops_the_attack_and_answers() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        let mut p = Play::new(s, Player::default(), Box::default());
        p.session.flush();
        assert!(guaranteed(&sent.borrow()).iter().any(|m| m.starts_with(&[0x04, 0x09])), "the reader reads the login");
        sent.borrow_mut().clear();
        p.auto_attack = true;
        // the control: nothing received, nothing answered, the attack on
        p.session.flush();
        assert!(!guaranteed(&sent.borrow()).iter().any(|m| m[..] == [0x7B, 0x07]));
        assert!(p.auto_attack);
        p.msg_077a();
        assert_eq!(p.chat.back(), Some(&("(word 1196)".to_string(), [1.0, 0.25, 0.25, 1.0])), "word 1196 in red");
        assert!(!p.auto_attack, "auto-attack off");
        p.session.flush();
        let msgs = guaranteed(&sent.borrow());
        assert!(msgs.iter().any(|m| m[..] == [0x7B, 0x07]), "0x077B answered: {msgs:02x?}");
    }

    /// 0x0032 on the rules of a patch with S2's record of the pad carries its
    /// 11 bytes after the target: the press E made (circle's low bits, the
    /// pad read, pressed this frame). The control: retail's rules send the
    /// game's 0x0032 alone, the same bytes up to the target.
    #[test]
    fn use_skill_carries_s2s_record_of_the_pad() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        let mut p = Play::new(s, Player::default(), Box::default());
        p.abilities.insert(7, net::dump::Ability { slot: 1, scope: 1, name: "Minor Healing".into(), ..Default::default() });
        p.ability_token = 0x55;
        p.target = 0x4242;
        let used = |p: &mut Play, r: crate::s2::Rules| -> Vec<u8> {
            crate::s2::with_rules(r, || {
                p.session.flush();
                sent.borrow_mut().clear();
                p.note_hud_key(crate::hudmenu::Key::Use, true);
                p.send_0032(7);
                p.note_hud_key(crate::hudmenu::Key::Use, false);
                p.session.flush();
            });
            guaranteed(&sent.borrow()).into_iter().find(|m| m.starts_with(&[0x32, 0x00])).expect("0x0032 sent")
        };
        let retail = used(&mut p, crate::s2::Rules::retail());
        assert_eq!(retail, [0x32, 0x00, 0x55, 0, 0, 0, 1, 0x42, 0x42, 0, 0], "the control: the game's");
        let live = used(&mut p, crate::s2::Rules { use_skill_record: true, ..crate::s2::Rules::retail() });
        assert_eq!(live.len(), 22);
        assert_eq!(live[..11], retail[..]);
        assert_eq!(live[21] & !1, 0x76, "circle, the pad read, pressed this frame");
    }

    /// Auto Weapon Swap (jibrish, 2026-12-07): on, 0x0032 is the game's with
    /// one byte more, 1, after the target; off, the game's alone (the
    /// control). On a patch whose 0x0032 carries S2's record of the pad, the
    /// record alone follows the target: that server's bytes are never moved.
    #[test]
    fn use_skill_asks_for_auto_weapon_swap_when_on() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        // each use on a session of its own, as a login's first
        let used = |on: bool, r: crate::s2::Rules| -> Vec<u8> {
            crate::settings::set_client(crate::settings::ClientOptions { auto_weapon_swap: on, ..crate::settings::client() });
            let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
            s.self_id = Some(0x100);
            let mut p = Play::new(s, Player::default(), Box::default());
            p.abilities.insert(7, net::dump::Ability { slot: 3, scope: 1, name: "Arrow Art".into(), ..Default::default() });
            p.ability_token = 0x55;
            p.target = 0x4242;
            crate::s2::with_rules(r, || {
                p.session.flush();
                sent.borrow_mut().clear();
                p.send_0032(7);
                p.session.flush();
            });
            let found = guaranteed(&sent.borrow()).into_iter().find(|m| m.starts_with(&[0x32, 0x00]));
            found.expect("0x0032 sent")
        };
        let game = [0x32, 0x00, 0x55, 0, 0, 0, 3, 0x42, 0x42, 0, 0];
        assert!(!crate::settings::ClientOptions::default().auto_weapon_swap, "off by default");
        assert_eq!(used(false, crate::s2::Rules::retail()), game, "the control: off, the game's");
        let on = used(true, crate::s2::Rules::retail());
        assert_eq!(on[..11], game[..], "the game's bytes first");
        assert_eq!(on[11..], [AUTO_WEAPON_SWAP], "then the byte");
        let record = used(true, crate::s2::Rules { use_skill_record: true, ..crate::s2::Rules::retail() });
        assert_eq!((record.len(), &record[..11]), (22, &game[..]), "the record alone after the target");
    }

    /// A key put on a bar's slot (the server owner, 2026-11-18: "When players
    /// cast their keybinded spell, it should cast"): with Ability Bars at 4,
    /// bar 3's first slot's key uses slot 10's ability and bar 4's fifth slot
    /// 19's, each 0x0032 the game's with that slot, the selection put on that
    /// bar's own menu (4, 5) and the items' left; on a patch with S2's record
    /// it carries circle pressed this frame, as a click's does. A bar Ability
    /// Bars does not show, an empty slot and a window up send nothing.
    #[test]
    fn a_bar_slots_key_casts_its_spell() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { ability_bars: 4, ..crate::settings::client() });
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        // a session of its own for each case (its first sends; nothing
        // acknowledges them here), the bars built as a frame builds them;
        // boxed, as the test holds several (a debug build's test thread
        // has 2 MB of stack)
        let fresh = || -> Box<Play> {
            let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
            s.self_id = Some(0x100);
            s.expansion = 2;
            let mut p = Box::new(Play::new(s, Player::default(), Box::default()));
            p.mode = 0;
            for (id, slot, scope, name) in [(1, 0, 1, "Fire Bolt"), (2, 10, 1, "Ice Comet"), (3, 19, 1, "Lightning Strike"), (4, 7, 0, "Gate")] {
                p.abilities.insert(id, net::dump::Ability { id, valid: 1, slot, scope, name: name.into(), icon_front: 100 + id, ..Default::default() });
            }
            p.ability_token = 0x55;
            p.target = 0x4242;
            let bars = p.hud_bars();
            p.hud_menus.build(&p.abilities, &p.dump.inventory, &p.gear, bars);
            p
        };
        let key = |p: &mut Play, bar: usize, slot: usize, r: crate::s2::Rules| -> Option<Vec<u8>> {
            crate::s2::with_rules(r, || {
                p.session.flush();
                sent.borrow_mut().clear();
                p.bar_slot_key(bar, slot);
                p.session.flush();
            });
            guaranteed(&sent.borrow()).into_iter().find(|m| m.starts_with(&[0x32, 0x00]))
        };
        let retail = crate::s2::Rules::retail;
        let used = |slot: u8| {
            let target: u32 = if slot == 7 { 0x100 } else { 0x4242 };
            let mut msg = vec![0x32, 0x00, 0x55, 0, 0, 0, slot];
            msg.extend_from_slice(&target.to_le_bytes());
            Some(msg)
        };

        let mut p = fresh();
        p.hud_menus.menus[2].sel = 3;
        assert_eq!(key(&mut p, 0, 0, retail()), used(0), "the control: bar 1's first slot");
        let bindings = crate::binds::Binds::default();
        for (digit, expected) in [("1", 0), ("8", 7)] {
            let crate::binds::Alias::Slot(bar, slot) = bindings.profile_alias(digit, true) else { panic!("PC number must map to a spell slot") };
            assert_eq!(key(&mut fresh(), bar, slot, retail()), used(expected), "PC number {digit} reaches the existing cast packet");
        }
        let vui = crate::pointer::testing::vui();
        let mut raster = crate::pointer::testing::NullRaster;
        let mut clicked = fresh();
        clicked.hud_menus.stacked = true;
        let shown = clicked.hud_bars();
        clicked.hud_menus.draw_pc_bars(&vui, &mut raster, 440, 150, shown, 2);
        let click = clicked.hud_menus.point([150.0 + 7.0 * 34.0 + 1.0, 420.0]).expect("slot 8 hit");
        clicked.session.flush();
        sent.borrow_mut().clear();
        clicked.hud_key(click);
        clicked.session.flush();
        assert_eq!(guaranteed(&sent.borrow()).into_iter().find(|m| m.starts_with(&[0x32, 0x00])), used(7), "the self-only spell names the caster");
        assert_eq!(clicked.target, 0x4242, "casting Gate keeps the selected target");
        assert_eq!(key(&mut p, 2, 0, retail()), used(10), "bar 3's first slot: slot 10");
        assert_eq!((p.hud_menus.menus[4].sel, p.hud_menus.menus[2].sel), (0, 3), "bar 3's menu selected, the items' left");
        assert_eq!(key(&mut p, 3, 4, retail()), used(19), "bar 4's fifth slot: slot 19");
        assert_eq!(p.hud_menus.menus[5].sel, 4);

        let mut p = fresh();
        let live = key(&mut p, 2, 0, crate::s2::Rules { use_skill_record: true, ..retail() }).expect("0x0032 sent");
        assert_eq!(live.len(), 22);
        assert_eq!(live[21] & !1, 0x76, "circle, the pad read, pressed this frame, as a click's");

        // nothing sent, each followed by the same session's control
        let mut p = fresh();
        assert_eq!(key(&mut p, 2, 1, retail()), None, "an empty slot");
        p.mode = 1;
        assert_eq!(key(&mut p, 2, 0, retail()), None, "a window up");
        p.mode = 0;
        assert_eq!(key(&mut p, 2, 0, retail()), used(10), "the control: in play");

        crate::settings::set_client(crate::settings::ClientOptions { ability_bars: 2, ..crate::settings::client() });
        let mut p = fresh();
        assert_eq!(key(&mut p, 2, 0, retail()), None, "two bars shown: no third");
        assert_eq!(key(&mut p, 1, 2, retail()), used(7), "the control: bar 2's third slot (7)");

        // the Utility Bars' keys (2026-11-18): an item quick slot's item used
        // as a click uses it (0x003E with 1), a weapon set taken up (0x0022);
        // nothing for an empty slot, nor for the sets on a server without them
        let sends = |p: &mut Play, bar: usize, slot: usize| -> Vec<Vec<u8>> {
            p.session.flush();
            sent.borrow_mut().clear();
            p.bar_slot_key(bar, slot);
            p.session.flush();
            guaranteed(&sent.borrow())
        };
        let op = |m: Vec<Vec<u8>>, code: u8| m.into_iter().find(|m| m.starts_with(&[code, 0x00]));
        let (items, sets) = (crate::hudmenu::ITEMS_BAR, crate::hudmenu::SETS_BAR);
        let mut p = fresh();
        p.dump.inventory.items.push(net::dump::NetItem { quick_slot: 1, inv_index: 9, quantity: 1, item: net::dump::Item { name: "Healing Potion".into(), p4c: 2, ..Default::default() }, ..Default::default() });
        let bars = p.hud_bars();
        p.hud_menus.build(&p.abilities, &p.dump.inventory, &p.gear, bars);
        assert_eq!(op(sends(&mut p, items, 0), 0x3E), None, "an empty item slot");
        assert_eq!(op(sends(&mut p, sets, 4), 0x22), None, "no weapon sets on this server");
        assert_eq!(op(sends(&mut p, items, 1), 0x3E), Some(vec![0x3E, 0x00, 9, 0, 0, 0, 0x42, 0x42, 0, 0, 1]), "the second item slot's potion used");
        assert_eq!(p.hud_menus.menus[2].sel, 1);
        p.gear.on = true;
        let bars = p.hud_bars();
        p.hud_menus.build(&p.abilities, &p.dump.inventory, &p.gear, bars);
        assert_eq!(op(sends(&mut p, sets, 4), 0x22), Some(vec![0x22, 0x00, 4]), "bare hands taken up");

        let second = crate::hudmenu::SECOND_ITEMS_BAR;
        crate::settings::set_client(crate::settings::ClientOptions { stacked_bars: true, second_item_bar: true, ..crate::settings::client() });
        let original_potion = p.dump.inventory.items[0].clone();
        let mut p = fresh();
        p.dump.inventory.items.push(original_potion);
        p.dump.inventory.items.push(net::dump::NetItem {
            quick_slot: -1, inv_index: 18, quantity: 1,
            item: net::dump::Item { id: 8, p4c: 2, ..Default::default() }, ..Default::default()
        });
        sent.borrow_mut().clear();
        p.item_outs(vec![crate::itemmenu::ItemOut::QuickSlot(1, 4)]);
        p.session.flush();
        assert_eq!(op(guaranteed(&sent.borrow()), 0x0A), None, "the extra slot is prepared locally");
        let bars = p.hud_bars();
        let slots = p.second_item_slots().unwrap();
        p.hud_menus.set_second_item_entries(&p.dump.inventory, slots, 0);
        p.hud_menus.stacked = true;
        p.hud_menus.draw_utility(&vui, &mut raster, bars, crate::hudmenu::UtilityLayout::Below, [469, 270]);
        // The item moved after the last frame. Both entry points resolve it using the current inventory.
        p.dump.inventory.items.swap(0, 1);
        p.dump.inventory.items[0].inv_index = 17;
        let packet = vec![0x3E, 0x00, 17, 0, 0, 0, 0x42, 0x42, 0, 0, 1];
        assert_eq!(op(sends(&mut p, second, 0), 0x3E), Some(packet.clone()));
        let click = p.hud_menus.point_utility([477.0, 252.0]).unwrap();
        sent.borrow_mut().clear();
        p.hud_key(click);
        p.session.flush();
        assert_eq!(op(guaranteed(&sent.borrow()), 0x3E), Some(packet.clone()));
        crate::settings::set_client(crate::settings::ClientOptions { second_item_bar: false, ..crate::settings::client() });
        assert_eq!(op(sends(&mut p, second, 0), 0x3E), None);
        crate::settings::set_client(crate::settings::ClientOptions { second_item_bar: true, ..crate::settings::client() });
        assert_eq!(op(sends(&mut p, second, 0), 0x3E), Some(packet));

        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, pc_action_rows: 4, ability_bars: 4, ..crate::settings::client() });
        for slot in 20..40 {
            let mut pc = fresh();
            let (bar, cell) = (crate::hudmenu::PC_ACTION_BAR + (slot - 20) / 10, slot % 10);
            pc.abilities.insert(120, net::dump::Ability { id: 120, display_index: 22, slot: -1, scope: 1, valid: 0, ..Default::default() });
            pc.book_actions(vec![crate::spellbook::Out::Send0033(22, slot as i64)]);
            pc.session.flush();
            assert_eq!(op(guaranteed(&sent.borrow()), 0x33), Some(vec![0x33, 0, 0x55, 0, 0, 0, 22, slot as u8]));
            assert_eq!(key(&mut pc, bar, cell, retail()), None, "slot {} is pending", slot + 1);
            pc.ability_slot(22, slot as i64);
            assert_eq!(key(&mut pc, bar, cell, retail()), used(slot as u8), "acknowledged slot {}", slot + 1);
        }
        let mut limited = fresh();
        limited.abilities.insert(120, net::dump::Ability { id: 120, slot: 39, scope: 1, valid: 1, ..Default::default() });
        limited.session.expansion = 0;
        assert_eq!(limited.pc_slot_capacity(), Some(5));
        assert_eq!(key(&mut limited, crate::hudmenu::PC_ACTION_BAR + 1, 9, retail()), None);
        limited.session.expansion = 2;
        crate::settings::set_client(crate::settings::ClientOptions { pc_action_rows: 2, ..crate::settings::client() });
        assert_eq!(key(&mut limited, crate::hudmenu::PC_ACTION_BAR + 1, 9, retail()), None, "row four is hidden");
        crate::settings::set_client(crate::settings::ClientOptions { pc_action_rows: 4, ..crate::settings::client() });
        assert_eq!(key(&mut limited, crate::hudmenu::PC_ACTION_BAR + 1, 9, retail()), used(39), "revealing the row restores access");
        let mut gear_click = fresh();
        gear_click.gear.on = true;
        let bars = gear_click.hud_bars();
        gear_click.hud_menus.build(&gear_click.abilities, &gear_click.dump.inventory, &gear_click.gear, bars);
        gear_click.hud_menus.draw_equipment(&vui, &mut raster, bars, [469, 306]);
        let click = gear_click.hud_menus.point_equipment([469.0 + 4.0 * 34.0 + 1.0, 286.0]).unwrap();
        gear_click.session.flush();
        sent.borrow_mut().clear();
        gear_click.hud_key(click);
        gear_click.session.flush();
        assert_eq!(op(guaranteed(&sent.borrow()), 0x22), Some(vec![0x22, 0, 4]), "independent equipment row uses the real bare-hands switch");
        crate::settings::testing::reset(false);
    }

    #[test]
    fn pc_modifier_bindings_capture_reload_and_cast_exactly_once() {
        use crate::binds::{Alias, Binds, KeyEdge, Sent};
        use winit::keyboard::{Key, KeyCode};
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) { self.0.borrow_mut().push(d.to_vec()); }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> { None }
        }
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: true, pc_action_rows: 4, ability_bars: 2, ..crate::settings::client() });
        let vui = crate::pointer::testing::vui();
        let cases = [
            ("bar3_slot1", KeyCode::Digit1, "!", (false, false, true), "shift+1", 10u8),
            ("pcbar3_slot1", KeyCode::Digit2, "2", (true, false, false), "ctrl+2", 20u8),
            ("pcbar4_slot10", KeyCode::Digit0, ")", (true, true, true), "ctrl+alt+shift+0", 39u8),
        ];
        for (row_id, physical, logical, modifiers, expected, _) in &cases {
            let mut page = crate::bindpage::ControlsPage::default();
            page.row = crate::binds::row_named(row_id).unwrap() as i32;
            let mut cues = Vec::new();
            page.key(13, true, 0, &mut cues);
            assert_eq!(page.capture, Some(crate::bindpage::Column::Keyboard));
            let logical = Key::Character((*logical).into());
            let base = crate::binds::base_name(*physical);
            let name = crate::viewer::binding_input_name(&logical, base, *modifiers, true, false, &crate::settings::binds(), true).unwrap();
            assert_eq!(&name, expected);
            page.capture_key(&vui, &name, &mut cues);
            assert!(page.capture.is_none());
        }
        let kept = crate::settings::binds();
        let saved = kept.to_text();
        let loaded = Binds::from_text(&saved);
        assert_eq!(loaded, kept, "the captured chords survive a keys.opt round trip");
        assert_eq!(loaded.profile_alias("1", true), Alias::Slot(0, 0));
        assert_eq!(loaded.profile_alias("2", true), Alias::Slot(0, 1));
        assert_eq!(loaded.alias("1"), Alias::Same, "controller self targeting remains");
        assert_eq!(loaded.alias("2"), Alias::Same, "controller group targeting remains");
        for (_, physical, logical, modifiers, expected, slot) in cases.into_iter().chain([
            ("", KeyCode::Digit1, "1", (false, false, false), "1", 0u8),
            ("", KeyCode::Digit2, "2", (false, false, false), "2", 1u8),
        ]) {
            let logical = Key::Character(logical.into());
            let base = crate::binds::base_name(physical);
            let input = crate::viewer::binding_input_name(&logical, base, modifiers, false, false, &loaded, true).unwrap();
            assert_eq!(input, expected, "playing resolves the same physical chord");
            let typed = crate::viewer::binding_input_name(&logical, base, modifiers, false, true, &loaded, true).unwrap();
            assert_eq!(typed, logical.to_text().unwrap(), "typing keeps the logical character");
            let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
            s.self_id = Some(0x100);
            s.expansion = 2;
            let mut p = Play::new(s, Player::default(), Box::default());
            p.mode = 0;
            p.ability_token = 0x55;
            p.target = 0x4242;
            p.abilities.insert(200, net::dump::Ability { id: 200, slot: slot as i64, scope: 1, valid: 1, icon_front: 101, ..Default::default() });
            let bars = p.hud_bars();
            p.hud_menus.build(&p.abilities, &p.dump.inventory, &p.gear, bars);
            p.hud_menus.sync_pc_slots(&p.abilities, None);
            p.session.flush();
            sent.borrow_mut().clear();
            let mut edge = KeyEdge::default();
            edge.pc_mode = true;
            p.keyboard_chat_key("");
            assert!(p.keyboard_typing(), "the keyboard chat editor owns input");
            assert_eq!(edge.key(&typed, true, false, p.keyboard_typing(), &loaded), Some(Sent::Key(typed.clone())));
            for c in typed.chars() { p.edit_key(c as i32, true); }
            p.run_edit(&vui, &crate::pointer::testing::NullRaster);
            assert_eq!(String::from_utf16_lossy(&p.edit.text), typed, "the logical character reached the chat editor");
            let _ = edge.key(&typed, false, false, p.keyboard_typing(), &loaded);
            p.session.flush();
            assert!(!guaranteed(&sent.borrow()).iter().any(|m| m.starts_with(&[0x32, 0])), "typing cannot cast");
            p.edit_key(27, true);
            p.run_edit(&vui, &crate::pointer::testing::NullRaster);
            assert!(!p.keyboard_typing(), "closing chat restores the bindings");
            let down = edge.key(&input, true, false, false, &loaded).unwrap();
            let Sent::Slot(bar, gem) = down else { panic!("{input} is not a slot") };
            p.keyboard_slot_edge(bar, gem, true, false);
            if let Some(Sent::Slot(bar, gem)) = edge.key(&input, true, true, false, &loaded) { p.keyboard_slot_edge(bar, gem, true, true); }
            if let Some(Sent::Slot(bar, gem)) = edge.key(&input, false, false, false, &loaded) { p.keyboard_slot_edge(bar, gem, false, false); }
            p.session.flush();
            let casts: Vec<_> = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x32, 0])).collect();
            assert_eq!(casts, vec![vec![0x32, 0, 0x55, 0, 0, 0, slot, 0x42, 0x42, 0, 0]], "{input} casts once without repeats");
        }
        crate::settings::testing::reset(false);
    }

    /// ConnectShard's hello: the patch's bytes after the opcode when it has
    /// them, before 0x0001 (as the session records what it sends). The
    /// control: none sends retail's DiscVersion 18.
    #[test]
    fn the_shard_hello_is_the_patch_s() {
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        // two shards: the one just closed is not opened again at once
        let hello = |s: &mut Session, drdp_port: u16, h: Option<&[u8]>| -> Vec<Vec<u8>> {
            s.record = Some(Vec::new());
            s.connect_shard(drdp::address_to_endpoint([127, 0, 0, 1], 10070, drdp_port), h);
            s.record.take().unwrap().into_iter().filter(|(t, _)| *t == drdp::TYPE_GUARANTEED).map(|(_, m)| m).collect()
        };
        let retail = hello(&mut s, 1, None);
        assert_eq!(retail[0], [0, 0, 18, 0, 0, 0], "the control: retail's");
        assert!(retail[1].starts_with(&[0x01, 0x00]), "then 0x0001");
        let patch = [21, 0, 0, 0, 3, 0, 0, 0, 0x31, 0, 0, 0, 9, 9];
        let live = hello(&mut s, 2, Some(&patch));
        assert_eq!(live[0][..2], [0, 0]);
        assert_eq!(live[0][2..], patch);
        assert!(live[1].starts_with(&[0x01, 0x00]));
        assert_eq!(live.len(), 2);
    }

    /// Ignore Shouts (the quick chat's |10, DoAction 0x0B030003 with 0) sends
    /// the game's 0x0C01 [1, 0] and is kept; the next login tells the server
    /// again, once, and a shout the server still sends is dropped while the
    /// player's own and a say are not; Restore Shouts (1) sends [1, 1] and
    /// brings them back. The control: a login with shouts heard tells the
    /// server nothing.
    #[test]
    fn ignore_shouts_stays_until_restored() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        let login = |sent: &std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>| {
            let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
            s.self_id = Some(0x100);
            let mut p = Play::new(s, Player { name: "Gnolie".into(), ..Default::default() }, Box::default());
            p.session.flush();
            sent.borrow_mut().clear();
            p
        };
        let flags = |p: &mut Play, sent: &std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>| -> Vec<Vec<u8>> {
            p.session.flush();
            let out = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x01, 0x0C, 0x01])).collect();
            sent.borrow_mut().clear();
            out
        };
        let green = [63.0 / 255.0, 1.0, 63.0 / 255.0, 1.0];
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        // the control: shouts heard, a login tells nothing, a shout is shown
        let mut p = login(&sent);
        p.tell_shouts();
        assert!(flags(&mut p, &sent).is_empty(), "the control: nothing told");
        p.server_line("Powerbrick shouts: yrs?".into(), green);
        assert_eq!(last_line(&p), "Powerbrick shouts: yrs?");
        // Ignore Shouts: sent and kept
        p.do_action(0x0B03_0003, 0);
        assert_eq!(flags(&mut p, &sent), [vec![0x01, 0x0C, 0x01, 0x00]], "the game's 0x0C01 [1, 0]");
        assert!(!crate::settings::shouts(), "kept");
        // the next login: told once, shouts dropped, own and says kept
        let mut p = login(&sent);
        p.tell_shouts();
        p.tell_shouts();
        assert_eq!(flags(&mut p, &sent), [vec![0x01, 0x0C, 0x01, 0x00]], "told again, once");
        p.server_line("Powerbrick shouts: yrs?".into(), green);
        assert_eq!(last_line(&p), "", "someone else's shout dropped");
        p.server_line("Gnolie shouts: lfg".into(), green);
        assert_eq!(last_line(&p), "Gnolie shouts: lfg", "the player's own kept");
        p.server_line("Powerbrick: no shouts: here".into(), [1.0; 4]);
        assert_eq!(last_line(&p), "Powerbrick: no shouts: here", "a say kept");
        // Restore Shouts: sent, kept, heard again
        p.do_action(0x0B03_0003, 1);
        assert_eq!(flags(&mut p, &sent), [vec![0x01, 0x0C, 0x01, 0x01]], "the game's 0x0C01 [1, 1]");
        assert!(crate::settings::shouts());
        p.server_line("Powerbrick shouts: back".into(), green);
        assert_eq!(last_line(&p), "Powerbrick shouts: back");
        let mut p = login(&sent);
        p.tell_shouts();
        assert!(flags(&mut p, &sent).is_empty(), "restored: the next login tells nothing");
        crate::settings::testing::reset(false);
    }

    #[test]
    fn the_stat_cap_comes_from_0x001c() {
        let mut p = play();
        p.dump.player.p44 = 11;
        p.msg_001c(&40u32.to_le_bytes());
        assert_eq!(p.dump.player.p44, 40);
        p.msg_001c(&[7, 0]);
        assert_eq!(p.dump.player.p44, 40);
    }

    /// The player's own hit (0x00DB, the player the attacker) reaches the
    /// swing timer, with the damage numbers turned off too: after a swap
    /// (the bow's swing, then a melee weapon's) the round's first hit puts
    /// the next swing a fresh press's 660 ms before it, one melee delay on.
    /// The control: another attacker's hit moves nothing.
    #[test]
    fn an_own_hit_reaches_the_swing_timer() {
        let hit = |attacker: u32| {
            let mut w = net::stream::Writer::default();
            w.u32(attacker).signed(-30).u32(0x200);
            w.data
        };
        let mut p = play();
        p.options.no_damage = 1;
        let me = p.self_id32().expect("the player's id");
        p.attack.press(0);
        p.attack.swing(9);
        p.attack.add(5000);
        p.attack.swing(4);
        let due = p.attack.due;
        p.damage_indication(&hit(me ^ 1), 0);
        assert_eq!(p.attack.due, due, "another's hit");
        let now = p.session.now();
        p.damage_indication(&hit(me), 0);
        assert_eq!(p.attack.due, now.wrapping_sub(crate::attackclock::PRESS_TO_FIRST_HIT).wrapping_add(4000), "the player's own");
    }

    /// A server's patch's Group menu (`s2`, the reference server's player search):
    /// Search opens the who window on the search's results (mode 35, the
    /// request out), and the who list proper takes the window back; without
    /// the patch (the control) its message does nothing, as no retail menu
    /// carries it.
    #[test]
    fn a_patchs_search_opens_the_who_window() {
        let search = crate::s2::Rules { player_search: true, ..crate::s2::Rules::retail() };
        crate::s2::with_rules(search, || {
            let mut p = play();
            p.do_action(0xFF00_0001, 0);
            assert_eq!((p.mode, p.search_mode, p.who_open, p.who.pending), (35, true, true, true));
            p.do_action(0x0B03_0004, 0);
            assert!(!p.search_mode);
        });
        let mut p = play();
        p.do_action(0xFF00_0001, 0);
        assert_eq!((p.mode, p.search_mode, p.who_open), (0, false, false));
    }

    /// the reference server's live S2 (`searchwnd`): its Search opens the patch's own
    /// window over play, on the player's own levels, with nothing asked
    /// yet (the who window stays shut); while it is up it has the keys, its
    /// Search asks with its filter, and △ closes it and lets the player
    /// and the camera go. The control: a patch whose window is not that
    /// shape (its search flag alone) shows the search in the who window,
    /// asked for the player's levels too.
    #[test]
    fn the_live_patchs_search_window() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let Some(patch) = crate::searchwnd::testing::live() else { return };
        crate::s2::with_rules(crate::s2::Rules::from_patch(&patch), || {
            let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
            s.self_id = Some(0x100);
            let mut p = Play::new(s, Player::default(), Box::default());
            p.dump.player.level = 60;
            p.do_action(0xFF00_0001, 0);
            assert!(p.search_open());
            assert_eq!((p.mode, p.who_open, p.search_mode), (0, false, false));
            let searches = |sent: &std::cell::RefCell<Vec<Vec<u8>>>| guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x02, 0x15])).collect::<Vec<_>>();
            p.session.flush();
            assert!(searches(&sent).is_empty(), "nothing asked on opening");
            // down to Search, ✕
            for k in [139, 139, 139, 139, 134] {
                assert!(p.window_key(k, true), "the window has the key");
                p.window_key(k, false);
            }
            p.session.flush();
            assert_eq!(searches(&sent), vec![vec![0x02, 0x15, 0xFF, 0xFF, 45, 60]]);
            // a frame drawn holds the player; △ lets go
            p.locks = (false, false);
            p.window_key(132, true);
            assert!(!p.search_open());
            assert_eq!(p.locks, (true, true));
            assert!(!p.window_key(134, true), "closed: play has the keys");
        });
        let flag = crate::s2::Rules { player_search: true, ..crate::s2::Rules::retail() };
        crate::s2::with_rules(flag, || {
            let mut p = play();
            p.dump.player.level = 60;
            p.do_action(0xFF00_0001, 0);
            assert!(!p.search_open());
            assert_eq!((p.mode, p.search_mode), (35, true));
        });
    }

    /// A server's patch that colours damage (`s2`: the reference server's S2) has the
    /// three bytes after 0x00DB's body colour the number, the player's own
    /// hit and one taken alike; without it (the control) they are passed
    /// over and the number is the game's white.
    #[test]
    fn a_patchs_damage_colour() {
        let hit = |attacker: u32, defender: u32| {
            let mut w = net::stream::Writer::default();
            w.u32(attacker).signed(-30).u32(defender).bytes(&[255, 128, 0]);
            w.data
        };
        let shown = |p: &mut Play, id: u32| {
            p.damage.step(33, |e| (e == id).then_some(crate::damage::Target { pos: [0.0; 3], slot4: None }))
        };
        let colored = crate::s2::Rules { damage_rgb: true, ..crate::s2::Rules::retail() };
        let (s, me) = crate::s2::with_rules(colored, || {
            let mut p = play();
            let me = p.self_id32().expect("the player's id");
            p.damage_indication(&hit(me, 0x200), 0);
            (shown(&mut p, 0x200), me)
        });
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].color, [1.0, 128.0 / 255.0, 0.0, 1.0]);
        let mut p = play();
        p.damage_indication(&hit(me, 0x200), 0);
        let s = shown(&mut p, 0x200);
        assert_eq!((s.len(), s[0].color), (1, [1.0; 4]));
    }

    /// Own Name Plate (Heirloom petition 3081): off by default, no plate of
    /// the player's own (the game's); on, its name at its name node in its
    /// name's colour, while its body is drawn; not from a first person camera
    /// (the body hidden) and not without a name node.
    #[test]
    fn own_name_plate_is_drawn_as_the_others() {
        crate::settings::testing::reset(false);
        let mut p = play();
        // the world entry's loading screen down
        assert!(p.loading.end(true, i64::MAX).is_some());
        let me = p.self_id32().unwrap();
        p.entities.slots[0] = Some(net::entity::Entity { id: me, kind: net::entity::TYPE_CREATURE, creature: Some(net::entity::Creature { name: "Dabtest".into(), p256: 2, ..Default::default() }), ..Default::default() });
        p.self_name_at = Some([1.0, 2.5, 3.0]);
        assert!(p.plates().iter().all(|pl| pl.name != "Dabtest"), "off: the game's, none");
        let mut c = crate::settings::client();
        c.own_plate = true;
        crate::settings::set_client(c);
        let mine: Vec<Plate> = p.plates().into_iter().filter(|pl| pl.name == "Dabtest").collect();
        assert_eq!(mine.len(), 1, "on: the player's own");
        assert_eq!((mine[0].at, mine[0].color, mine[0].tag.clone()), ([1.0, 2.5, 3.0], NAME_COLORS[1], None), "at its name node, a player's colour");
        p.self_shown = false;
        assert!(p.plates().iter().all(|pl| pl.name != "Dabtest"), "the body hidden (first person): none");
        p.self_shown = true;
        p.self_name_at = None;
        assert!(p.plates().iter().all(|pl| pl.name != "Dabtest"), "no name node: none");
        crate::settings::testing::reset(false);
    }

    /// A surname the server told (go-eqoa-server's `/surname`, Live petition
    /// 5648) after a player's name on its plate and in its details box, its
    /// tags before the name read past; none for a merc or a pet of the name,
    /// none for a player without one (the control).
    #[test]
    fn a_surname_follows_a_players_name() {
        let mut p = play();
        let player = net::entity::Creature { p256: 2, name: "[OG] Cora".into(), ..Default::default() };
        let bert = net::entity::Creature { p256: 2, name: "Bert".into(), ..Default::default() };
        let pet = net::entity::Creature { p256: 3, name: "Cora".into(), ..Default::default() };
        assert_eq!(p.plate_name(&player), "[OG] Cora", "the control: nothing told");
        p.session.surnames.insert("cora".into(), "Stoneheart".into());
        assert_eq!(p.plate_name(&player), "[OG] Cora Stoneheart");
        assert_eq!(p.plate_name(&bert), "Bert");
        assert_eq!(p.plate_name(&pet), "Cora", "a pet or a merc: its own name");
        // a merc's own surname (Heirloom petition 3430), a pet of no merc's name still none
        let merc = net::entity::Creature { p256: 3, name: "Carian".into(), ..Default::default() };
        p.session.surnames.insert("carian".into(), "Vale".into());
        assert_eq!(p.plate_name(&merc), "Carian", "not a merc the list names: its own name");
        p.session.mercs = Some(net::session::Mercs { own: false, names: vec!["Carian".into()], owners: vec!["Owner".into()], classes: vec![(13, 0)] });
        assert_eq!(p.plate_name(&merc), "Carian Vale");
        assert_eq!(p.plate_name(&pet), "Cora", "a pet the merc list does not name");
    }

    /// Coach Talk on Arrival (Heirloom petition 3091): a 0x00B2 while the
    /// coachman talked to is the target arms it; once the ride is answered and
    /// the world in, the coachman by the landing (not the one who sent it, not
    /// one farther than the reach) is targeted and talked to, 0x0004 with his
    /// id, once. The controls: off, or a move with another target, sends
    /// nothing; armed, no coachman near sends nothing until one comes.
    #[test]
    fn coach_talk_on_arrival_talks_to_the_coachman_there() {
        let npc = |id: u32, name: &str, at: [f32; 3]| net::entity::Entity { id, kind: net::entity::TYPE_CREATURE, pos: at, actor_pos: at, creature: Some(net::entity::Creature { name: name.into(), npc_flags: 0x180, ..Default::default() }), ..Default::default() };
        let talks = |p: &mut Play| -> Vec<u32> {
            p.session.record.take().unwrap_or_default().into_iter().map(|(_, m)| m).filter(|m| m[..2] == [0x04, 0x00]).map(|m| u32::from_le_bytes([m[2], m[3], m[4], m[5]])).collect()
        };
        let arm = |p: &mut Play, from: u32| {
            p.target = from;
            p.arm_coach_talk(1000);
        };
        crate::settings::testing::reset(false);
        let mut p = play();
        assert!(p.loading.end(true, i64::MAX).is_some(), "the world entry's loading screen down");
        assert!(p.coach_talk.is_none() && p.arrival.is_empty() && p.world_change.is_none());
        p.entities.slots[1] = Some(npc(0x51, "Coachman Ronks", [5000.0, 0.0, 5000.0]));
        p.entities.slots[2] = Some(npc(0x52, "Coachman Doba", [100.0, 0.0, 105.0]));
        p.entities.slots[3] = Some(npc(0x53, "Merchant Perry", [100.0, 0.0, 101.0]));
        arm(&mut p, 0x51);
        assert_eq!(p.coach_talk, None, "off by default: not armed");
        let mut c = crate::settings::client();
        c.coach_talk = true;
        crate::settings::set_client(c);
        arm(&mut p, 0x53);
        assert_eq!(p.coach_talk, None, "another target (a merchant): not armed");
        arm(&mut p, 0x51);
        assert_eq!(p.coach_talk, Some((1000 + COACH_TALK_MS, 0x51)), "the coachman talked to: armed");
        p.session.record = Some(Vec::new());
        p.coach_talk_frame([100.0, 0.0, 100.0], 2000);
        assert_eq!((talks(&mut p), p.target, p.coach_talk), (vec![0x52], 0x52, None), "the coachman by the landing, targeted and talked to");
        p.session.record = Some(Vec::new());
        p.coach_talk_frame([100.0, 0.0, 100.0], 2100);
        assert!(talks(&mut p).is_empty(), "once");
        // none near yet: waits, then gives up
        arm(&mut p, 0x51);
        p.session.record = Some(Vec::new());
        p.coach_talk_frame([300.0, 0.0, 300.0], 2000);
        assert!(talks(&mut p).is_empty() && p.coach_talk.is_some(), "no coachman within reach: waits");
        p.coach_talk_frame([300.0, 0.0, 300.0], 1000 + COACH_TALK_MS + 1);
        assert_eq!(p.coach_talk, None, "given up after its time");
        // the ride's own coachman beside the landing is not the one
        arm(&mut p, 0x52);
        p.session.record = Some(Vec::new());
        p.coach_talk_frame([100.0, 0.0, 100.0], 2000);
        assert!(talks(&mut p).is_empty(), "the coachman who sent the ride: not him");
        // locked with the automation (`qol::AUTO_CAST`)
        crate::settings::qol::set_off(crate::settings::qol::AUTO_CAST);
        arm(&mut p, 0x51);
        assert_eq!(p.coach_talk, None, "the game's own UI: off");
        crate::settings::qol::set_off(0);
        crate::settings::testing::reset(false);
    }

    /// Minimap Colors (Heirloom petitions 3092, 3093): a friendly NPC's square
    /// is its role's colour, a spell merchant known from the server's list,
    /// Default its name's; its name and role go with it for the tooltip; a
    /// creature's is its name's colour and nameless.
    #[test]
    fn minimap_squares_by_role_and_named() {
        crate::settings::testing::reset(false);
        let npc = |id: u32, name: &str, flags: u16, at: [f32; 3]| net::entity::Entity { id, kind: net::entity::TYPE_CREATURE, pos: at, actor_pos: at, creature: Some(net::entity::Creature { name: name.into(), npc_flags: flags, ..Default::default() }), ..Default::default() };
        let mut p = play();
        p.entities.slots[1] = Some(npc(0x61, "Merchant Timmerin", 0x81, [10.0, 0.0, 0.0]));
        p.entities.slots[2] = Some(npc(0x62, "Banker Lars", 0x82, [20.0, 0.0, 0.0]));
        p.entities.slots[3] = Some(npc(0x63, "orc pawn", 0, [30.0, 0.0, 0.0]));
        p.session.spell_merchants.insert("Merchant Timmerin".into(), 13);
        let mv = p.mini_view();
        let colour = |x: f32| mv.dots.iter().find(|d| d.0 == [x, 0.0]).map(|d| d.1).unwrap();
        let rgba = |k: &str| { let c = crate::numcolor::PALETTE.iter().find(|q| q.key == k).unwrap().rgb; [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0] };
        assert_eq!(colour(10.0), rgba("purple"), "a spell merchant the server named: Spell Merchants' purple");
        assert_eq!(colour(20.0), rgba("cyan"), "a banker: Bankers' cyan");
        assert_eq!(colour(30.0), NAME_COLORS[0], "a creature: its name's colour");
        assert_eq!(mv.names, vec![([10.0, 0.0], "Merchant Timmerin".to_string(), "Spell Merchant (Wizard)".to_string()), ([20.0, 0.0], "Banker Lars".to_string(), "Banker".to_string())]);
        // the control: unnamed by the server, a merchant; Default, the name's colour
        p.session.spell_merchants.clear();
        let mut c = crate::settings::client();
        c.minimap_colors[crate::minimapcolor::Role::Bankers as usize] = 0;
        crate::settings::set_client(c);
        let mv = p.mini_view();
        assert_eq!(mv.dots.iter().find(|d| d.0 == [10.0, 0.0]).unwrap().1, rgba("yellow"), "a merchant: Merchants' yellow");
        assert_eq!(mv.dots.iter().find(|d| d.0 == [20.0, 0.0]).unwrap().1, NAME_COLORS[0], "Bankers Default: the name's colour");
        crate::settings::testing::reset(false);
    }

    /// Damage Taken (Heirloom petition 3081): a creature's hit on the player,
    /// drawn over the player, in the row's colour; Default, the game's yellow.
    /// Not a heal another gave, not the player's own hit, not a hit on another
    /// (the controls), and not while a patch colours the numbers.
    #[test]
    fn damage_taken_is_its_rows_colour() {
        let num = |attacker: u32, amount: i64, defender: u32| {
            let mut w = net::stream::Writer::default();
            w.u32(attacker).signed(amount).u32(defender);
            w.data
        };
        let shown = |p: &mut Play, id: u32| p.damage.step(33, |e| (e == id).then_some(crate::damage::Target { pos: [0.0; 3], slot4: None }));
        crate::settings::testing::reset(false);
        let mut c = crate::settings::client();
        c.number_colors[crate::numcolor::TAKEN] = crate::numcolor::from_key("cyan").unwrap();
        crate::settings::set_client(c);
        let cyan = [0.0, 240.0 / 255.0, 240.0 / 255.0, 1.0];
        let yellow = [0.8, 0.8, 0.1, 1.0];
        let mut p = play();
        let me = p.self_id32().expect("the player's id");
        p.damage_indication(&num(0x300, -40, me), 1);
        let s = shown(&mut p, me);
        assert_eq!((s.len(), s[0].color), (1, cyan), "a creature's hit on the player: Damage Taken's");
        let mut p = play();
        p.damage_indication(&num(0x300, 25, me), 1);
        assert_eq!(shown(&mut p, me)[0].color, [0.0, 1.0, 0.0, 1.0], "the control: another's heal stays green");
        let mut p = play();
        p.damage_indication(&num(me, -40, 0x300), 1);
        assert_eq!(shown(&mut p, 0x300)[0].color, [1.0; 4], "the control: the player's own hit stays white");
        let mut p = play();
        p.damage_indication(&num(0x300, -40, 0x301), 1);
        assert_eq!(shown(&mut p, me)[0].color, yellow, "the control: a hit on another, the game's yellow");
        let colored = crate::s2::Rules { damage_rgb: true, ..crate::s2::Rules::retail() };
        let s = crate::s2::with_rules(colored, || {
            let mut p = play();
            p.damage_indication(&num(0x300, -40, me), 1);
            shown(&mut p, me)
        });
        assert_eq!(s[0].color, yellow, "a patch colours the numbers: Damage Taken not read");
        crate::settings::testing::reset(false);
        let mut p = play();
        p.damage_indication(&num(0x300, -40, me), 1);
        assert_eq!(shown(&mut p, me)[0].color, yellow, "Default: the game's yellow");
    }

    /// Number sizes (Heirloom petition 3807): the player's hit and heal, and
    /// another's hit and heal on the player, each at its own row's size, what
    /// the player does to itself its own; tagged (a pet's, a mercenary's) or
    /// not, with nothing asked of the server for them. As they come, the
    /// game's size (the control).
    #[test]
    fn each_kind_of_number_is_its_rows_size() {
        crate::settings::testing::reset(false);
        let sizes = |p: &mut Play| {
            let me = p.self_id32().expect("the player's id");
            let mut send = |attacker: u32, amount: i64, defender: u32, tag: Option<u8>| {
                let mut w = net::stream::Writer::default();
                w.u32(attacker).signed(amount).u32(defender);
                if let Some(t) = tag {
                    w.u8(t);
                }
                p.damage_indication_tagged(&w.data, 1, tag.is_some());
            };
            send(me, -40, 0x300, None); // a hit dealt
            send(0x300, -40, me, None); // one taken
            send(me, 25, 0x301, None); // a heal done
            send(0x301, 25, me, None); // one taken
            send(me, 25, me, None); // the player's own on itself
            send(me, -40, 0x300, Some(0x81)); // its pet's hit
            send(me, 25, me, Some(0x46)); // its mercenary's heal on it
            let all = p.damage.step(33, |_| Some(crate::damage::Target { pos: [0.0; 3], slot4: None }));
            all.iter().map(|s| s.size).collect::<Vec<_>>()
        };
        assert_eq!(sizes(&mut play()), [1.0; 7], "the control: as they come, the game's");
        let mut c = crate::settings::client();
        c.number_sizes = [50, 80, 150, 200];
        c.number_colors = [0; crate::numcolor::ROWS];
        crate::settings::set_client(c);
        assert_eq!(sizes(&mut play()), [0.5, 0.8, 1.5, 2.0, 1.5, 0.5, 1.5]);
        assert!(!crate::numcolor::wanted(&crate::settings::number_colors()), "no tags asked for");
        crate::settings::testing::reset(false);
    }

    /// What colours a number (`number_rgb`): a patch's three bytes when it
    /// colours them, whatever else is chosen, and no tag read then (the reference server's
    /// path as it was); else a tag's row's colour from a server that offered
    /// tags, Default the game's (none); a byte from a server that made no
    /// offer, no byte, or three bytes are no tag.
    #[test]
    fn a_numbers_colour_is_the_patchs_or_its_rows() {
        let mut c = [0; crate::numcolor::ROWS];
        c[1] = crate::numcolor::from_key("red").unwrap();
        c[3] = crate::numcolor::from_key("purple").unwrap();
        let red = Some([255, 48, 48]);
        assert_eq!(number_rgb(true, &[255, 128, 0], true, &c), Some([255, 128, 0]), "the patch's");
        assert_eq!(number_rgb(true, &[0x05], true, &c), None, "a patch colours: no tag read");
        assert_eq!(number_rgb(true, &[], false, &[0; crate::numcolor::ROWS]), None, "a patch's number with no colour: the game's");
        assert_eq!(number_rgb(false, &[0x05], true, &c), red, "a proc: Your Procs");
        assert_eq!(number_rgb(false, &[0x81], true, &c), Some([176, 96, 255]), "its pet's swing: Pet Damage");
        assert_eq!(number_rgb(false, &[0x85], true, &c), None, "Pet Procs Default: the game's");
        assert_eq!(number_rgb(false, &[0x05], false, &c), None, "no offer: no tag");
        assert_eq!(number_rgb(false, &[], true, &c), None, "untagged");
        assert_eq!(number_rgb(false, &[255, 128, 0], true, &c), None, "no patch: three bytes are nothing");
        assert_eq!(number_rgb(false, &[0x05], true, &[0; crate::numcolor::ROWS]), None, "every row Default");
        // the merc's (layout 2, bit 6), as the rows come: Light Blue, Purple
        let d = crate::numcolor::DEFAULTS;
        assert_eq!(number_rgb(false, &[0x41], true, &d), Some([130, 190, 255]), "its merc's swing: Merc Damage");
        assert_eq!(number_rgb(false, &[0x42], true, &d), Some([130, 190, 255]), "its merc's spell");
        assert_eq!(number_rgb(false, &[0x46], true, &d), Some([176, 96, 255]), "its merc's heal: Merc Heals");
        assert_eq!(number_rgb(false, &[0x01], true, &d), None, "its own swing: the game's");
        assert_eq!(number_rgb(false, &[0x81], true, &d), None, "the control: a layout 1 server's merc hit (the pet's bit) is Pet Damage, Default");
        assert_eq!(number_rgb(true, &[0x41], true, &d), None, "a patch colours: no tag read");
    }

    /// Number Colors on the screen (`numcolor`, go-eqoa-server's tags): with
    /// every row Default a tagged number is drawn as an untagged one, white
    /// made, yellow taken, green a heal (the game's); a row chosen paints its
    /// own figures in it, the pet's heal on the player too (drawn over the
    /// player, from the pet), and nothing else: an untagged one, one of
    /// another row, and a number taken keep the game's.
    #[test]
    fn number_colors_paint_the_tagged_numbers() {
        crate::settings::testing::reset(false);
        let msg = |attacker: u32, amount: i64, defender: u32, tag: Option<u8>| {
            let mut w = net::stream::Writer::default();
            w.u32(attacker).signed(amount).u32(defender);
            if let Some(t) = tag {
                w.u8(t);
            }
            w.data
        };
        let colors = |p: &mut Play, me: u32, foe: u32| -> Vec<[f32; 4]> {
            p.damage.step(33, |e| (e == me || e == foe).then_some(crate::damage::Target { pos: [0.0; 3], slot4: None })).iter().map(|s| s.color).collect()
        };
        let (white, yellow, green) = ([1.0; 4], [0.8, 0.8, 0.1, 1.0], [0.0, 1.0, 0.0, 1.0]);
        let run = |p: &mut Play, tags: [Option<u8>; 5]| -> Vec<[f32; 4]> {
            let me = p.self_id32().expect("the player's id");
            let (foe, pet) = (0x200, 0x300);
            p.pet_id = pet;
            p.damage_indication(&msg(me, -40, foe, tags[0]), 1); // its hit
            p.damage_indication(&msg(me, -9, foe, tags[1]), 1); // its proc
            p.damage_indication(&msg(me, 25, me, tags[2]), 1); // its heal on itself
            p.damage_indication(&msg(pet, 30, me, tags[3]), 1); // its pet's heal on it
            p.damage_indication(&msg(foe, -12, me, tags[4]), 1); // a hit taken
            colors(p, me, foe)
        };
        let tagged = [Some(0x01), Some(0x05), Some(0x06), Some(0x86), None];
        // every row Default: the game's colours, tags or none
        let mut c = crate::settings::client();
        assert_eq!(c.number_colors, crate::numcolor::DEFAULTS, "as they come");
        let as_they_came = c.clone();
        c.number_colors = [0; crate::numcolor::ROWS];
        crate::settings::set_client(c);
        let mut p = play();
        p.session.number_tags_offer = true;
        let game = run(&mut p, tagged);
        assert_eq!(game, [white, white, green, green, yellow]);
        let mut p = play();
        assert_eq!(run(&mut p, [None; 5]), game, "Default draws exactly as untagged numbers");
        // Your Procs red, Pet Heals cyan: those two alone
        let mut c = crate::settings::client();
        c.number_colors[1] = crate::numcolor::from_key("red").unwrap();
        c.number_colors[5] = crate::numcolor::from_key("cyan").unwrap();
        crate::settings::set_client(c);
        let (red, cyan) = ([1.0, 48.0 / 255.0, 48.0 / 255.0, 1.0], [0.0, 240.0 / 255.0, 240.0 / 255.0, 1.0]);
        let mut p = play();
        p.session.number_tags_offer = true;
        assert_eq!(run(&mut p, tagged), [white, red, green, cyan, yellow]);
        // the control: the same rows chosen, the numbers untagged (another server): the game's
        let mut p = play();
        p.session.number_tags_offer = true;
        assert_eq!(run(&mut p, [None; 5]), game);
        // and tagged numbers from a server that made no offer: the byte is not read
        let mut p = play();
        assert_eq!(run(&mut p, tagged), game);
        // the merc's (petition 1613), with the rows as they come: its hit from
        // the player (as the server tells it) Light Blue, its heal on the
        // player (from the merc) Purple, the player's own hit and heal the
        // game's white and green
        crate::settings::set_client(as_they_came);
        let (light_blue, purple) = ([130.0 / 255.0, 190.0 / 255.0, 1.0, 1.0], [176.0 / 255.0, 96.0 / 255.0, 1.0, 1.0]);
        let mut p = play();
        p.session.number_tags_offer = true;
        let me = p.self_id32().expect("the player's id");
        let (foe, merc) = (0x200, 0x400);
        p.damage_indication(&msg(me, -40, foe, Some(0x01)), 1); // its own hit
        p.damage_indication(&msg(me, -50, foe, Some(0x41)), 1); // its merc's hit
        p.damage_indication(&msg(merc, 125, me, Some(0x46)), 1); // its merc's heal on it
        p.damage_indication(&msg(me, 25, me, Some(0x06)), 1); // its own heal
        assert_eq!(colors(&mut p, me, foe), [white, light_blue, purple, green]);
        // the control: the same from an older server (layout 1: the merc's hit
        // with the pet's bit, its heal untagged): the game's
        let mut p = play();
        p.session.number_tags_offer = true;
        p.damage_indication(&msg(me, -40, foe, Some(0x01)), 1);
        p.damage_indication(&msg(me, -50, foe, Some(0x81)), 1);
        p.damage_indication(&msg(merc, 125, me, None), 1);
        p.damage_indication(&msg(me, 25, me, Some(0x06)), 1);
        assert_eq!(colors(&mut p, me, foe), [white, white, green, green]);
        crate::settings::testing::reset(false);
    }

    /// Mercenary Numbers off (Options > Game): its merc's hits, ticks, procs
    /// and heals are not drawn, nor its merc's pet's hits, nor another player's merc's heal on it; its
    /// own, its pet's, a player's heal and a hit taken are. The controls: On
    /// draws all of them, and Off on a server with no mercenaries too.
    #[test]
    fn mercenary_numbers_off_hides_the_mercs_alone() {
        crate::settings::testing::reset(false);
        let (foe, pet, merc, others, healer) = (0x200, 0x300, 0x400, 0x500, 0x600);
        let run = |shown: bool, mercs: bool| -> Vec<i32> {
            let mut c = crate::settings::client();
            c.merc_numbers = shown;
            crate::settings::set_client(c);
            let mut p = play();
            p.session.number_tags_offer = true;
            if mercs {
                p.session.mercs = Some(net::session::Mercs { own: true, names: vec!["Ralthas".into(), "Kel".into()], ..Default::default() });
            }
            for (slot, id, name, p256) in [(1, others, "Kel", 3), (2, healer, "Kel", 0)] {
                p.entities.slots[slot] = Some(net::entity::Entity {
                    id,
                    creature: Some(net::entity::Creature { name: name.into(), p256, ..Default::default() }),
                    ..Default::default()
                });
            }
            let me = p.self_id32().expect("the player's id");
            p.pet_id = pet;
            let mut tell = |attacker: u32, amount: i64, defender: u32, tag: Option<u8>| {
                let mut w = net::stream::Writer::default();
                w.u32(attacker).signed(amount).u32(defender);
                if let Some(t) = tag {
                    w.u8(t);
                }
                p.damage_indication(&w.data, 1);
            };
            // its merc's swing, spell, tick, shield and proc; its heal on the
            // player and its heal over time's tick, on the player and a merc
            for (k, tag) in (0x41..=0x45).enumerate() {
                tell(me, -(101 + k as i64), foe, Some(tag));
            }
            tell(merc, 106, me, Some(0x46));
            tell(me, 107, me, Some(0x47));
            tell(me, 108, merc, Some(0x47));
            tell(others, 109, me, None); // another's merc's heal
            // its merc's pet's swing, spell, tick, shield and proc (layout 3)
            for (k, tag) in (0xC1..=0xC5).enumerate() {
                tell(me, -(110 + k as i64), foe, Some(tag));
            }
            // the rest: its own hit and heal, its pet's hit and heal, a
            // player's heal (of a merc's name), a hit taken
            tell(me, -1, foe, Some(0x01));
            tell(me, 2, me, Some(0x06));
            tell(me, -3, foe, Some(0x81));
            tell(pet, 4, me, Some(0x86));
            tell(healer, 5, me, None);
            tell(foe, -6, me, None);
            let all = |_| Some(crate::damage::Target { pos: [0.0; 3], slot4: None });
            p.damage.step(33, all).iter().map(|s| s.amount).collect()
        };
        let rest = [-1, 2, -3, 4, 5, -6];
        let mut every = vec![-101, -102, -103, -104, -105, 106, 107, 108, 109, -110, -111, -112, -113, -114];
        every.extend(rest);
        assert_eq!(run(true, true), every, "the control: On, every one");
        assert_eq!(run(false, true), rest, "Off: all but the mercs'");
        assert_eq!(run(false, false), every, "the control: no mercenaries on this server");
        crate::settings::testing::reset(false);
    }

    /// Number Colors asks the server for the tags while a row is not Default
    /// and stops it when every row is again (0x7E39), only once it offered
    /// them (0x7E38); the control: no offer, nothing asked.
    #[test]
    fn number_colors_ask_the_server_while_a_row_is_chosen() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        let mut p = Play::new(s, Player::default(), Box::default());
        let answers = |p: &mut Play| -> Vec<Vec<u8>> {
            p.session.flush();
            let m = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x39, 0x7E])).collect();
            sent.borrow_mut().clear();
            m
        };
        let set = |row: usize, key: &str| {
            let mut c = crate::settings::client();
            c.number_colors[row] = crate::numcolor::from_key(key).unwrap();
            crate::settings::set_client(c);
        };
        // as the rows come (the merc's coloured): asked; every row Default:
        // stopped; one chosen: asked again
        p.agree_number_tags();
        assert!(answers(&mut p).is_empty(), "no offer: nothing asked");
        p.session.number_tags_offer = true;
        p.agree_number_tags();
        p.agree_number_tags();
        assert_eq!(answers(&mut p), vec![vec![0x39, 0x7E, 1]], "as they come (the merc's rows): asked once");
        set(6, "default");
        set(7, "default");
        p.agree_number_tags();
        assert_eq!(answers(&mut p), vec![vec![0x39, 0x7E, 0]], "every row Default: stopped");
        set(0, "orange");
        p.agree_number_tags();
        assert_eq!(answers(&mut p), vec![vec![0x39, 0x7E, 1]], "a row chosen: asked");
        crate::settings::testing::reset(false);
    }

    /// Spell Effects tells a server that offered to hear it (0x7EE8) the row's
    /// number (0x7EE9), at once and again when the row moves; the control: no
    /// offer, nothing told.
    #[test]
    fn spell_effects_tell_the_server_the_number() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        let mut p = Play::new(s, Player::default(), Box::default());
        let answers = |p: &mut Play| -> Vec<Vec<u8>> {
            p.session.flush();
            let m = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0xE9, 0x7E])).collect();
            sent.borrow_mut().clear();
            m
        };
        let set = |n: u8| crate::settings::set_client(crate::settings::ClientOptions { spell_effects: n, ..crate::settings::client() });
        p.agree_spell_effects();
        assert!(answers(&mut p).is_empty(), "the control: no offer, nothing told");
        p.session.spell_effects_offer = true;
        p.agree_spell_effects();
        p.agree_spell_effects();
        assert_eq!(answers(&mut p), vec![vec![0xE9, 0x7E, 64]], "the default 64, told once");
        set(24);
        p.agree_spell_effects();
        assert_eq!(answers(&mut p), vec![vec![0xE9, 0x7E, 24]], "the PS2's: told");
        set(96);
        p.agree_spell_effects();
        p.agree_spell_effects();
        assert_eq!(answers(&mut p), vec![vec![0xE9, 0x7E, 96]], "moved: told once");
        crate::settings::testing::reset(false);
    }

    /// Mercenary Numbers off asks for the tags with every colour Default, where
    /// there are mercenaries alone (the control: nothing asked), and on again
    /// stops them.
    #[test]
    fn mercenary_numbers_off_asks_the_server_for_the_tags() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        let mut p = Play::new(s, Player::default(), Box::default());
        let answers = |p: &mut Play| -> Vec<Vec<u8>> {
            p.session.flush();
            let m = guaranteed(&sent.borrow()).into_iter().filter(|m| m.starts_with(&[0x39, 0x7E])).collect();
            sent.borrow_mut().clear();
            m
        };
        let set = |row: usize, key: &str| {
            let mut c = crate::settings::client();
            c.number_colors[row] = crate::numcolor::from_key(key).unwrap();
            crate::settings::set_client(c);
        };
        let mercs = |on: bool| {
            let mut c = crate::settings::client();
            c.merc_numbers = on;
            crate::settings::set_client(c);
        };
        set(6, "default");
        set(7, "default");
        mercs(false);
        p.session.number_tags_offer = true;
        p.agree_number_tags();
        assert_eq!(answers(&mut p), vec![vec![0x39, 0x7E, 0]], "the control: a server with no mercenaries");
        assert!(!p.options_wnd.mercs, "nor the row");
        p.session.mercs = Some(Default::default());
        p.agree_number_tags();
        assert_eq!(answers(&mut p), vec![vec![0x39, 0x7E, 1]], "mercenaries: asked");
        assert!(p.options_wnd.mercs, "and the row");
        mercs(true);
        p.agree_number_tags();
        assert_eq!(answers(&mut p), vec![vec![0x39, 0x7E, 0]], "on again: stopped");
        crate::settings::testing::reset(false);
    }

    /// The Faction Tracker (petition 3216): nothing asked before the offer
    /// (the control) nor while no faction is picked; the faction window's
    /// Track names it to the server (0x7E87, once), turns the row on and says
    /// so; a part typed (`/track faction militia`) becomes the faction's own
    /// name when the server answers with it; the choice is the character's,
    /// read back by a new session (a re-login); the window's page sets the
    /// standing too; `/track off` stops it (an empty name).
    #[test]
    fn the_faction_tracker_names_its_faction_and_keeps_it() {
        struct Rec;
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        crate::settings::testing::reset(false);
        // what the game sent, as the session records it (DRDP's window holds
        // a guaranteed message back once several are unacknowledged)
        let new_play = || {
            let mut s = Session::connect_with(Box::new(Rec), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
            s.self_id = Some(0x100);
            s.record = Some(Vec::new());
            let mut p = Play::new(s, Player { server_id: 42, ..Player::default() }, Box::default());
            p.dump.player.name = "Cucumber".into();
            p
        };
        let mut p = new_play();
        let ours = |p: &mut Play| -> Vec<Vec<u8>> {
            let r = p.session.record.replace(Vec::new()).unwrap_or_default();
            r.into_iter().map(|(_, m)| m).filter(|m| m.len() >= 2 && m[1] == 0x7E && m[0] == 0x87).collect()
        };
        let answer = |name: &str| {
            let mut w = net::stream::Writer::op(net::session::OP_FACTION_TRACK_ANSWER);
            w.wide(name);
            w.data
        };
        let said = |p: &Play| p.chat.back().map(|(t, _)| t.clone()).unwrap_or_default();
        p.agree_faction_track();
        assert!(ours(&mut p).is_empty(), "no offer: nothing asked");
        assert_eq!(p.options_wnd.faction_note.as_deref(), Some("This server keeps no faction tracker"));
        p.session.faction_track_offer = true;
        p.agree_faction_track();
        assert_eq!(ours(&mut p), vec![answer("")], "offered, off: none named");
        assert!(!crate::settings::faction_track().0, "off by default");
        // the window's Track
        p.follow_faction("The Freeport Militia", true);
        assert!(crate::settings::faction_track().0, "picking one turns it on");
        assert_eq!(said(&p), "Tracking faction: The Freeport Militia.");
        p.agree_faction_track();
        p.agree_faction_track();
        assert_eq!(ours(&mut p), vec![answer("The Freeport Militia")], "named once");
        assert_eq!(p.options_wnd.faction_note.as_deref(), Some("Tracking The Freeport Militia"));
        p.faction_track_heard(true, "The Freeport Militia".into(), -49);
        assert_eq!(p.faction_heard.as_ref().map(|h| (h.name.as_str(), h.standing)), Some(("The Freeport Militia", -49)));
        // a part typed: the server's name for it kept
        p.chat_line("/track faction citizens of free");
        p.agree_faction_track();
        assert_eq!(ours(&mut p), vec![answer("citizens of free")]);
        p.faction_track_heard(true, "Citizens of Freeport".into(), 120);
        assert_eq!(p.faction_follow.name(), "Citizens of Freeport");
        p.agree_faction_track();
        assert_eq!(ours(&mut p), vec![answer("Citizens of Freeport")], "the whole name told");
        // a re-login reads it back
        let mut q = new_play();
        q.session.faction_track_offer = true;
        q.agree_faction_track();
        assert_eq!(ours(&mut q), vec![answer("Citizens of Freeport")], "kept by name for the character");
        // the window's page
        q.factions.ready = true;
        q.factions.list = vec![(vi::ui::wide("Citizens of Freeport"), 300)];
        q.faction_page_heard();
        assert_eq!(q.faction_heard.as_ref().map(|h| h.standing), Some(300));
        // off
        q.chat_line("/track off");
        q.agree_faction_track();
        assert_eq!((said(&q), ours(&mut q)), ("No faction is tracked.".to_string(), vec![answer("")]));
        q.chat_line("/track what");
        assert_eq!(said(&q), crate::factiontrack::HELP);
    }

    /// The DPS Meter asks a server that offered a meter (0x7E3A) for it while
    /// the Extended row is on (0x7E3B 1, once) and stops it off (0, the fights
    /// kept forgotten); Extended's Reset and `/dps reset` clear it and tell the
    /// server (0x7E3D); `/dps` turns its view and says so; the Combat page says
    /// when this server keeps none. The controls: no offer, nothing asked, no
    /// reset sent, and `/dps` says the server keeps none.
    #[test]
    fn the_dps_meter_asks_resets_and_answers_dps() {
        struct Rec(std::rc::Rc<std::cell::RefCell<Vec<Vec<u8>>>>);
        impl net::session::Datagrams for Rec {
            fn send_to(&mut self, d: &[u8], _: [u8; 4], _: u16) {
                self.0.borrow_mut().push(d.to_vec());
            }
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        use crate::dpsmeter::View;
        crate::settings::testing::reset(false);
        let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut s = Session::connect_with(Box::new(Rec(sent.clone())), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        let mut p = Play::new(s, Player::default(), Box::default());
        let ours = |p: &mut Play| -> Vec<Vec<u8>> {
            p.session.flush();
            let m = guaranteed(&sent.borrow()).into_iter().filter(|m| m.len() >= 2 && m[1] == 0x7E && matches!(m[0], 0x3B | 0x3D)).collect();
            sent.borrow_mut().clear();
            m
        };
        let fight = |n: u32, over: bool| net::session::DpsMeter {
            fight: n,
            over,
            length_ms: 4000,
            total: 400,
            count: 1,
            place: 1,
            lines: vec![net::session::DpsLine { own: true, class: 3, damage: 400, name: "Dab".into(), ..Default::default() }],
            ..Default::default()
        };
        let said = |p: &Play| p.chat.back().map(|(t, _)| t.clone()).unwrap_or_default();
        // off by default: nothing asked, offer or none
        p.agree_dps_meter();
        assert!(ours(&mut p).is_empty());
        assert_eq!(p.options_wnd.meter_note.as_deref(), Some("This server keeps no meter"));
        crate::settings::set_client(crate::settings::ClientOptions { dps_meter: true, ..crate::settings::client() });
        p.agree_dps_meter();
        assert!(ours(&mut p).is_empty(), "no offer: nothing asked");
        p.chat_line("/dps reset");
        assert_eq!((said(&p), ours(&mut p)), ("This server keeps no DPS meter.".to_string(), vec![]), "no offer: no reset sent");
        p.session.dps_meter_offer = true;
        p.agree_dps_meter();
        p.agree_dps_meter();
        assert_eq!(ours(&mut p), vec![vec![0x3B, 0x7E, 1]], "on: asked once");
        assert_eq!(p.options_wnd.meter_note, None);
        // a fight, then Extended's Reset: cleared and the server told
        p.meter.take(fight(5, false));
        assert_eq!(p.meter.shown(View::Fight, "").rows.len(), 1);
        crate::dpsmeter::ask_reset();
        p.agree_dps_meter();
        assert_eq!(ours(&mut p), vec![vec![0x3D, 0x7E, 1]], "Extended's Reset: the server told");
        assert!(p.meter.shown(View::Fight, "").rows.is_empty() && !crate::dpsmeter::take_reset(), "cleared, the ask taken");
        // /dps: the views, a reset, off and on
        p.meter.take(fight(6, true));
        p.chat_line("/dps");
        assert_eq!((crate::settings::dps_view(), said(&p)), (View::Overall, "The DPS meter shows every fight since the login.".to_string()));
        assert_eq!(p.meter.shown(View::Overall, "").rows[0].damage, 400, "the ended fight in Overall");
        p.chat_line("/dps fight");
        assert_eq!(crate::settings::dps_view(), View::Fight);
        p.chat_line("/dps reset");
        assert_eq!((said(&p), ours(&mut p)), ("The DPS meter is reset.".to_string(), vec![vec![0x3D, 0x7E, 1]]));
        assert!(p.meter.shown(View::Overall, "").rows.is_empty());
        p.chat_line("/dps what");
        assert_eq!(said(&p), crate::dpsmeter::HELP);
        // healing and power (Heirloom petition 3030): a server of layout 1 counts
        // damage alone (the Combat page says so on their rows), one of layout 2
        // is answered 2, and /dps hps, power and columns turn the panel's
        {
            use crate::dpsmeter::{Columns, Metric};
            p.agree_dps_meter();
            assert_eq!(p.options_wnd.meter_heal_note.as_deref(), Some("This server's meter counts damage alone"));
            p.chat_line("/dps hps");
            assert_eq!((said(&p), crate::settings::dps_columns()), ("This server's DPS meter counts damage alone.".to_string(), Columns::Dps));
            p.session.dps_meter_layout = 2;
            p.agree_dps_meter();
            assert_eq!(p.options_wnd.meter_heal_note, None, "layout 2: no note");
            p.chat_line("/dps hps");
            assert_eq!((said(&p), crate::settings::dps_columns(), crate::settings::dps_sort()), ("The DPS meter is ranked by healing.".to_string(), Columns::Hps, Metric::Healing));
            p.chat_line("/dps power");
            assert_eq!((crate::settings::dps_columns(), crate::settings::dps_sort()), (Columns::All, Metric::Power), "power widens the columns");
            p.chat_line("/dps taken");
            assert_eq!(said(&p), "This server's DPS meter counts no damage taken.", "layout 2: no damage taken");
            p.chat_line("/dps columns");
            assert_eq!((said(&p), crate::settings::dps_columns()), ("The DPS meter shows the DPS and damage taken a second.".to_string(), Columns::Taken));
            p.chat_line("/dps columns");
            assert_eq!((said(&p), crate::settings::dps_columns(), crate::settings::dps_sort()), ("The DPS meter shows the DPS.".to_string(), Columns::Dps, Metric::Damage), "round to the DPS alone: by damage");
            p.session.dps_meter_layout = net::session::DPS_METER_TAKEN;
            p.chat_line("/dps taken");
            assert_eq!((said(&p), crate::settings::dps_columns(), crate::settings::dps_sort()), ("The DPS meter is ranked by damage taken.".to_string(), Columns::Taken, Metric::Taken), "layout 6: by damage taken");
            p.chat_line("/dps damage");
            assert_eq!(said(&p), "The DPS meter is ranked by damage.");
        }
        assert_eq!(p.options_wnd.meter_merc_note, Some("Mercenary breakdown requires a newer server"));
        p.session.dps_meter_layout = 4;
        p.agree_dps_meter();
        assert_eq!(p.options_wnd.meter_merc_note, None);
        p.meter.first = 5;
        p.meter_point(crate::dpsmeter::Hit::HideMercs);
        assert!(crate::settings::client().dps_hide_mercenary);
        assert_eq!(p.meter.first, 0);
        assert!(ours(&mut p).is_empty(), "the filter is local to the client");
        p.meter_point(crate::dpsmeter::Hit::HideMercs);
        assert!(!crate::settings::client().dps_hide_mercenary);
        p.chat_line("/dps off");
        assert!(!crate::settings::dps_meter());
        p.meter.take(fight(7, false));
        p.agree_dps_meter();
        assert_eq!(ours(&mut p), vec![vec![0x3B, 0x7E, 0]], "off: stopped");
        assert!(p.meter.shown(View::Fight, "").rows.is_empty(), "off: its fights forgotten");
        p.chat_line("/dps overall");
        assert_eq!(said(&p), "The DPS meter is off: Extended > Combat > DPS Meter, or /dps on.");
        crate::settings::testing::reset(false);
    }

    /// 0x1402 sub-op 3 (`VIClientPart4EC58::Recv03`): a rise in Class
    /// Mastery points is `ShowNotice(text, 7)`: sound 7, then word 1628
    /// for one point or 1627 for several (`%d` the rise) in a dialog opened
    /// without sound 15 (`ShowDialog(0, text, 0, 0)`), queued behind a
    /// window already up (F3 20261023-082704: it went to the chat box, no
    /// dialog). The controls: the same points again, and fewer, say
    /// nothing.
    #[test]
    fn a_class_mastery_point_is_a_dialog() {
        let msg = |points: u32| {
            let mut v = vec![3u8];
            v.extend(points.to_le_bytes());
            v.extend(0u32.to_le_bytes());
            v
        };
        let sevens = |p: &Play| p.cues.iter().filter(|c| matches!(c, crate::sound::Cue::Ui(7))).count();
        let fifteens = |p: &Play| p.cues.iter().filter(|c| matches!(c, crate::sound::Cue::Ui(15))).count();
        let mut lines = vec![String::new(); 1628];
        lines[1626] = "You have earned %d mastery points.".into();
        lines[1627] = "You have earned 1 mastery point.".into();
        let mut p = play();
        p.words = vi::strtab::StringTable::parse(lines.join("\n").as_bytes());
        let vui = crate::pointer::testing::vui();
        let mut r = crate::pointer::testing::NullRaster;
        let said = |s: &str| vi::ui::expand(&vi::ui::wide(s), 218, true, &vi::ui::ExpandContext::default());
        // one point, nothing up: the dialog at once, sound 7, no sound 15
        p.cm_msgs.push(msg(1));
        p.run_class_mastery(&vui, &mut r);
        assert_eq!((sevens(&p), fifteens(&p), p.mode), (1, 0, 9), "word 1628 in the dialog");
        assert!(p.chat_pending.is_empty(), "not in the chat box");
        // the same points again: no rise, nothing said
        p.mode = 0;
        p.cues.clear();
        p.cm_msgs.push(msg(1));
        p.run_class_mastery(&vui, &mut r);
        assert_eq!((sevens(&p), p.mode, p.dialogs.len()), (0, 0, 0));
        // three more behind the trainer: word 1627 with the rise, queued
        p.mode = 12;
        p.cm_msgs.push(msg(4));
        p.run_class_mastery(&vui, &mut r);
        assert_eq!((sevens(&p), p.mode), (1, 12));
        assert_eq!(p.dialogs.back(), Some(&said("You have earned 3 mastery points.")));
        // fewer (a point spent): nothing
        p.cues.clear();
        p.cm_msgs.push(msg(2));
        p.run_class_mastery(&vui, &mut r);
        assert_eq!((sevens(&p), p.dialogs.len()), (0, 1));
    }

    /// The start menu's Location and the compass's group patches go by the
    /// world the client is in (`m_worldId`): after a teleport into Rathe
    /// (`Msg00B2` sets the player's world, the dump keeps the login's) a
    /// cell is named from Rathe's grid. The control: the dump's world,
    /// Tunaria, which named a Rathe cell "Anu Village" (F3 20261023-053742).
    #[test]
    fn the_location_is_the_world_the_client_is_in() {
        let mut p = play();
        p.dump.player.world = 0;
        p.player.world_path = "data\\tunaria.esf".into();
        // what Msg00B2 into world 1 sets
        p.player.world = 1;
        assert_eq!(p.world_id(), 1);
        let here = crate::zones::zone(p.world_id(), 1, 1);
        assert_eq!(here, Some(1178), "Rathe's grid");
        assert_ne!(crate::zones::zone(p.dump.player.world as i32, 1, 1), here, "the control: Tunaria's grid names it otherwise");
    }

    /// A dead target's bar shows no face: `Process` drops the target info
    /// while the target's +0x19 is 0, and it stays dropped until a 0x0010
    /// (F3 20261023-075853). The control: a living target keeps it.
    #[test]
    fn a_dead_targets_info_goes() {
        let mut p = play();
        p.target = 0x13B875E;
        p.target_info = Some(1);
        p.entities.slots[4] = Some(net::entity::Entity { id: 0x13B875E, kind: 130, p19: 40, ..Default::default() });
        p.refresh_target_state();
        assert_eq!(p.target_info, Some(1), "the control: alive, the face stays");
        p.entities.slots[4].as_mut().unwrap().p19 = 0;
        p.refresh_target_state();
        assert_eq!(p.target_info, None, "dead: no face");
        p.entities.slots[4].as_mut().unwrap().p19 = 40;
        p.refresh_target_state();
        assert_eq!(p.target_info, None, "and not back before a 0x0010");
        // another creature at 0 is not the target's death
        p.target_info = Some(1);
        p.entities.slots[5] = Some(net::entity::Entity { id: 0x42, kind: 130, p19: 0, ..Default::default() });
        p.refresh_target_state();
        assert_eq!(p.target_info, Some(1));
    }

    /// The chat mode's Guild (`|17`, the start menu's): the guild's channel
    /// when in one (word 599), else word 570 and the channel as it was.
    #[test]
    fn guild_chat_is_the_guilds_channel_in_a_guild_only() {
        let mut p = play();
        p.do_action(0x0B03_0002, 0);
        assert_eq!((p.channel, last_line(&p)), (0, "(word 570)"));
        p.guild.in_guild = true;
        p.do_action(0x0B03_0002, 0);
        assert_eq!((p.channel, last_line(&p)), (4, "(word 599)"));
        p.do_action(0x0B01_0000, 0);
        assert_eq!((p.channel, last_line(&p)), (0, "(word 595)"), "Say takes it back");
    }

    #[test]
    fn chat_history_keyboard_shortcuts_are_scoped_to_the_ui_and_hold() {
        use crate::chat::{HistoryKey, Kind, KINDS, TAB_NAME_MOST, TABS, WndChat};
        let size = (960, 540);
        for pc in [false, true] {
            crate::settings::testing::reset(false);
            crate::settings::set_ui_mode(pc).unwrap();
            crate::settings::set_client(crate::settings::ClientOptions { r2_channels: true, ..crate::settings::client() });
            let mut p = play();
            p.loading.wait = None;
            let mut chat = WndChat::new();
            let mut routes = [0; KINDS];
            routes[Kind::Tells.index()] = 2;
            chat.set_tabs(routes, [['\0'; TAB_NAME_MOST]; TABS]);
            assert!(chat.show_tab(2));
            p.wnd_chat = Some(chat);
            assert!(!p.chat_history_shortcut(HistoryKey::NextTab, size), "Tab is still a gameplay key");
            p.chat_history_key(99, true);
            assert_eq!(p.wnd_chat.as_ref().unwrap().tab(), 0, "the keyboard opens Main before Tab in either interface");
            assert!(p.chat_history_shortcut(HistoryKey::NextTab, size));
            assert_eq!(p.wnd_chat.as_ref().unwrap().tab(), 2, "the first Tab advances past Main and skips unconfigured tabs");
            assert_eq!(p.chat_history_shortcut(HistoryKey::PageUp, size), pc);
            assert_eq!(p.chat_history_shortcut(HistoryKey::PageDown, size), pc);
            assert_eq!(p.channel, 0, "paging doesn't change the channel");
            assert!(p.window_key(137, true), "the D-pad still gets R2 Channel Switch");
            assert_eq!(p.channel, 3);
            p.map.open = true;
            assert!(!p.chat_history_shortcut(HistoryKey::NextTab, size), "the map owns its keys");
            p.map.open = false;
            p.session.ready_offer = true;
            p.ready_check(net::readycheck::Check { id: 4, seconds: 30, asker: "Ann".into() });
            assert!(!p.chat_history_shortcut(HistoryKey::PageDown, size), "Right can still focus a ready check");
            p.chat_history_key(18, true);
            assert!(p.rolls_focused());
            assert!(!p.chat_history_shortcut(HistoryKey::NextTab, size), "a focused prompt owns its keys");
            p.chat_history_key(99, false);
            assert!(!p.rolls_focused());
            assert!(!p.chat_history_shortcut(HistoryKey::NextTab, size));
            p.chat_history_key(99, true);
            assert_eq!(p.wnd_chat.as_ref().unwrap().tab(), 0, "each keyboard hold returns to Main");
            p.chat_history_key(99, false);
            assert!(p.wnd_chat.as_mut().unwrap().show_tab(2));
            p.chat_history_key(143, true);
            assert_eq!(p.wnd_chat.as_ref().unwrap().tab(), if pc { 0 } else { 2 }, "a pad in Controller mode can scroll the tab shown");
            p.chat_history_key(143, false);
        }
        crate::settings::testing::reset(false);
    }

    /// R2 Channel Switch (the server owner, 2026-11-18): off, as by default,
    /// R2 held with left and right changes no channel (the controls: R2 alone
    /// opens and closes the history as ever); on, right steps Say, Shout,
    /// Guild (in a guild), Say, left back, each said in the box (words 595+),
    /// and R2 let go is the game's; a loot roll's strip up keeps right.
    #[test]
    fn r2_with_left_and_right_steps_the_channel_when_on() {
        crate::settings::testing::reset(false);
        let mut p = play();
        let r2 = |p: &mut Play, down: bool| {
            if down {
                p.chat_history_key(99, true);
            } else {
                p.chat_history_key(143, false);
            }
        };
        let tap = |p: &mut Play, k: i32| {
            p.window_key(k, true);
            p.window_key(k, false);
        };
        // off: R2 alone opens the history and lets it go
        r2(&mut p, true);
        assert_eq!(p.mode, 33, "R2: the history");
        tap(&mut p, 137);
        tap(&mut p, 136);
        assert_eq!(p.channel, 0, "off: no channel stepped");
        r2(&mut p, false);
        assert_eq!(p.mode, 0, "R2 let go");
        // on
        crate::settings::set_client(crate::settings::ClientOptions { r2_channels: true, ..crate::settings::client() });
        p.guild.in_guild = true;
        r2(&mut p, true);
        tap(&mut p, 137);
        assert_eq!((p.channel, last_line(&p)), (3, "(word 598)"), "right: Shout (no group)");
        tap(&mut p, 137);
        assert_eq!((p.channel, last_line(&p)), (4, "(word 599)"), "right: Guild");
        tap(&mut p, 137);
        assert_eq!((p.channel, last_line(&p)), (0, "(word 595)"), "right: round to Say");
        tap(&mut p, 136);
        assert_eq!(p.channel, 4, "left: back to Guild");
        assert_eq!(p.mode, 33, "the history still held");
        r2(&mut p, false);
        assert_eq!(p.mode, 0, "R2 let go as ever");
        // with R2 not held the d-pad is play's: no channel
        p.window_key(137, true);
        assert_eq!(p.channel, 4);
        crate::settings::testing::reset(false);
    }

    /// Heirloom petition 4282: R2 Channel Switch's word goes to the box the
    /// player is looking at (`add_chat_here`, `WndChat::add_line_here`), not
    /// to its kind's tab. The control: the game's other lines go by their
    /// kinds as ever.
    #[test]
    fn the_r2_channel_word_is_for_the_box_looked_at() {
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { r2_channels: true, ..crate::settings::client() });
        let mut p = play();
        p.chat_history_key(143, true);
        assert_eq!(p.mode, 33, "R2 held");
        p.window_key(137, true);
        p.window_key(137, false);
        let (text, .., here) = p.chat_pending.last().unwrap();
        assert_eq!((text.as_str(), *here), ("(word 598)", true), "Shout, for the box looked at");
        p.add_chat("Bob: hi".into(), [1.0; 4]);
        assert!(!p.chat_pending.last().unwrap().5, "the control: a line by its kind");
        p.chat_history_key(143, false);
        assert_eq!(p.mode, 0);
        crate::settings::testing::reset(false);
    }

    /// The run speed is the server's, as `UpdateGame` hands `m_speed` to
    /// the walk each frame: the dump's at world entry (the reference server's
    /// 8.833333), then 0x00F8's `SetSpeed` (Spirit of the Wolf's 11.483333
    /// and a snare's 7.243333 in a reference server capture, the walk speed 3 with
    /// either; a stop, 0, stops the walk too), and a dump's again (Msg000D:
    /// no SetSpeed, the walk speed kept). The control is the walk's own
    /// speed, the client's until 2026-10-23, which no buff moved (the user:
    /// "sow and invis seems to have no effect on toons").
    #[test]
    fn the_run_speed_is_the_servers() {
        let at = |p: &Play| (p.control_client().run_speed.to_bits(), p.control_client().walk_speed);
        let mut p = play_with(Box::new(net::dump::MemoryDump { speed: f32::from_bits(0x410D5555), ..Default::default() }));
        assert_eq!(at(&p), (0x410D5555, 3.0));
        p.set_speed(f32::from_bits(0x4137BBBB));
        assert_eq!(at(&p), (0x4137BBBB, 3.0));
        assert_ne!(p.control_client().run_speed, vi::walk::RUN_SPEED, "the control: the walk's own speed");
        p.set_speed(f32::from_bits(0x40E7C963));
        assert_eq!(at(&p), (0x40E7C963, 3.0));
        p.set_speed(0.0);
        assert_eq!(at(&p), (0, 0.0));
        // a denormal is 0 to the EE's compare
        p.set_speed(f32::from_bits(1));
        assert_eq!(at(&p).1, 0.0);
        p.speed = f32::from_bits(0x410D5555);
        assert_eq!(at(&p), (0x410D5555, 0.0), "a dump's speed leaves the walk speed as SetSpeed left it");
    }

    /// `ApplyLook`'s `Flag1` (state byte 154, bit 1): an invisible creature's
    /// skins are hidden. The pet bits beside it (4 and 8) hide nothing; no
    /// creature yet is shown. The control is the client until 2026-10-23,
    /// which drew every body whatever the byte said.
    #[test]
    fn an_invisible_creature_has_its_skins_hidden() {
        let c = |flags262: u8| net::entity::Creature { flags262, ..Default::default() };
        assert!(!skins_shown(Some(&c(1))));
        assert!(!skins_shown(Some(&c(0x1D))));
        assert!(skins_shown(Some(&c(0))) && skins_shown(Some(&c(4))) && skins_shown(Some(&c(8))));
        assert!(skins_shown(None));
    }

    /// An invisible Wisp keeps its cape (the owner, 2026-11-11: "let the capes
    /// be visible on wisp players"): its skins hidden, the cape is drawn while
    /// the Wisp is shown at all, as its wisp and what it holds are. The
    /// controls: anyone else's cape goes with its hidden skins, and a Wisp out
    /// of sight (past its off distance) shows none.
    #[test]
    fn an_invisible_wisp_keeps_its_cape() {
        let invisible = net::entity::Creature { flags262: 1, ..Default::default() };
        let body = |shown: bool| shown && skins_shown(Some(&invisible));
        assert!(cape_shown(true, true, body(true)), "an invisible Wisp's cape");
        assert!(!cape_shown(false, true, body(true)), "the control: an invisible human's");
        assert!(!cape_shown(true, false, body(false)), "the control: a Wisp out of sight");
        assert!(cape_shown(false, true, true) && cape_shown(true, true, true), "anyone seen");
    }

    /// `ToggleFollow`: a targeted member of the group is followed; the
    /// player itself, someone outside the group who is no player in the
    /// scene, or nothing is word 1195. Again, off.
    #[test]
    fn follow_takes_a_targeted_group_member() {
        let mut p = play();
        grouped(&mut p, &[0x100, 0x200]);
        for t in [u32::MAX, 0x100, 0x300] {
            p.target = t;
            p.chat.clear();
            p.do_action(0x0B0E_0007, 0);
            assert!(!p.following && last_line(&p) == "(word 1195)", "target {t:#x}");
        }
        p.target = 0x200;
        p.chat.clear();
        p.do_action(0x0B0E_0007, 0);
        assert!(p.following && p.follow_id == 0x200 && p.chat.is_empty());
        p.do_action(0x0B0E_0007, 0);
        assert!(!p.following && p.chat.is_empty(), "again: off, nothing said");
        // and `/follow` is the same command
        p.chat_line("/follow");
        assert!(p.following);
    }

    /// Any player may be followed, in a group or not (the owner, 2026-11-11:
    /// "any player can follow any player"): a player in the scene outside
    /// the group is followed and steered to; gone from the scene, lost. The
    /// controls: an NPC, a pet or a merc (its plate not a player's) outside
    /// the group is word 1195.
    /// A line's speaker (Heirloom 3140): a player's name a click opens a tell
    /// to, "/tell <name> " in the chat line, its tags left out. The controls:
    /// the player's own say; an NPC in view of that name (an NPC's say reads as
    /// a player's), but a player of it there too; the tell out of the world.
    #[test]
    fn a_speakers_name_opens_a_tell() {
        crate::settings::testing::reset(false);
        let mut p = play();
        p.player.name = "Dab".into();
        let put = |p: &mut Play, k: usize, name: &str, p256: u8| {
            p.entities.slots[k] = Some(net::entity::Entity { id: 0x400 + k as u32, creature: Some(net::entity::Creature { p256, name: name.into(), ..Default::default() }), ..Default::default() });
        };
        assert_eq!(p.speaker_of("Ann: hi", [1.0; 4]), Some((0, 3)), "out of view: a player's");
        assert_eq!(p.speaker_of("Dab: hi", [1.0; 4]), None, "the player's own");
        put(&mut p, 0, "Valrean", 0);
        assert_eq!(p.speaker_of("Valrean: welcome, traveler", [1.0; 4]), None, "an NPC in view");
        put(&mut p, 1, "[GM] Ann", 2);
        assert_eq!(p.speaker_of("[GM] Ann: hi", [1.0; 4]), Some((5, 3)), "a player in view, tagged");
        put(&mut p, 2, "Ann", 0);
        assert_eq!(p.speaker_of("Ann: hi", [1.0; 4]), Some((0, 3)), "a player and an NPC of the name: the player's");
        p.hud = Some((crate::ui::Vui::new(Default::default(), Default::default(), Vec::new()), crate::ui::UiAssets::default(), crate::hud::Hud::new()));
        p.mode = 5;
        p.tell_to("Ann");
        assert_eq!(p.mode, 5, "out of the world: nothing");
        p.mode = 0;
        p.tell_to("[OG] Ann");
        assert_eq!(p.mode, 2);
        assert_eq!(String::from_utf16_lossy(&p.edit.text), "/tell Ann ");
    }

    #[test]
    fn follow_takes_any_player_in_view() {
        let mut p = play();
        p.self_at = Some(([0.0; 3], None));
        let put = |p: &mut Play, k: usize, id: u32, p256: u8| {
            p.entities.slots[k] = Some(net::entity::Entity { id, creature: Some(net::entity::Creature { p256, ..Default::default() }), ..Default::default() });
        };
        put(&mut p, 0, 0x400, 2);
        put(&mut p, 1, 0x500, 0);
        put(&mut p, 2, 0x600, 3);
        for t in [0x500, 0x600] {
            p.target = t;
            p.chat.clear();
            p.do_action(0x0B0E_0007, 0);
            assert!(!p.following && last_line(&p) == "(word 1195)", "a creature {t:#x} outside the group");
        }
        p.target = 0x400;
        p.chat.clear();
        p.do_action(0x0B0E_0007, 0);
        assert!(p.following && p.follow_id == 0x400 && p.chat.is_empty(), "a player outside the group");
        assert_ne!(p.control_client().follow, Follow::Lost, "steered to while in the scene");
        p.entities.slots[0] = None;
        assert_eq!(p.control_client().follow, Follow::Lost, "gone from the scene: lost");
    }

    /// On a server that says group members only (`qol::FOLLOW_GROUP_ONLY`,
    /// Live's; Live petition 5400, the owner 2026-11-21: group only on Live): a
    /// player in the scene outside the group is word 1195, as CLIENT's
    /// `ToggleFollow` has it, and a group member is still followed. The
    /// controls: told nothing, or told other bits only, that player is
    /// followed (an older server keeps today's rule).
    #[test]
    fn follow_takes_group_members_only_where_the_server_says() {
        let mut p = play();
        p.self_at = Some(([0.0; 3], None));
        let put = |p: &mut Play, k: usize, id: u32| {
            p.entities.slots[k] = Some(net::entity::Entity { id, creature: Some(net::entity::Creature { p256: 2, ..Default::default() }), ..Default::default() });
        };
        put(&mut p, 0, 0x400);
        put(&mut p, 1, 0x200);
        grouped(&mut p, &[0x100, 0x200]);
        let follow = |p: &mut Play, t: u32| {
            p.following = false;
            p.target = t;
            p.chat.clear();
            p.do_action(0x0B0E_0007, 0);
        };
        for (bits, any) in [(0, true), (crate::settings::qol::SPELL_BARS | 0xFFF, true), (crate::settings::qol::FOLLOW_GROUP_ONLY, false), (0x7FFF | crate::settings::qol::FOLLOW_GROUP_ONLY, false)] {
            p.session.qol_off = bits;
            crate::settings::qol::set_off(bits);
            follow(&mut p, 0x400);
            if any {
                assert!(p.following && p.follow_id == 0x400 && p.chat.is_empty(), "bits {bits:#x}: a player outside the group");
            } else {
                assert!(!p.following && last_line(&p) == "(word 1195)", "bits {bits:#x}: a player outside the group refused");
            }
            follow(&mut p, 0x200);
            assert!(p.following && p.follow_id == 0x200 && p.chat.is_empty(), "bits {bits:#x}: a group member");
            assert_ne!(p.control_client().follow, Follow::Lost, "bits {bits:#x}: the member steered to");
        }
        crate::settings::qol::set_off(0);
    }

    /// What `UpdateControls` is given: off; the member gone from the group
    /// or not in the scene, lost; and while following the run is 1.05 times
    /// the speed the server gave (the dump's, the reference server's 8.833333).
    #[test]
    fn the_follow_handed_to_the_controls() {
        let speed = f32::from_bits(0x410D5555);
        let mut p = play_with(Box::new(net::dump::MemoryDump { speed, ..Default::default() }));
        assert_eq!((p.control_client().follow, p.control_client().run_speed), (Follow::Off, speed));
        grouped(&mut p, &[0x100, 0x200]);
        p.target = 0x200;
        p.do_action(0x0B0E_0007, 0);
        let c = p.control_client();
        // no entity 0x200 in the scene: lost, for UpdateControls to end it
        assert_eq!(c.follow, Follow::Lost);
        assert_eq!(c.run_speed, (F::<Ee>::new(speed) * F::new(1.05)).0);
        assert!(c.run_speed > speed);
        p.controls_changed(crate::controls::Changed { autorun: false, follow: true });
        assert_eq!(p.control_client().follow, Follow::Off);
        // a follow that ends autorun says so, as the stick's does
        p.autorun = true;
        p.controls_changed(crate::controls::Changed { autorun: true, follow: false });
        assert!(!p.autorun && last_line(&p) == "(word 720): (word 552)");
    }

    /// `Msg007B`: the id targeted, the attack left on; -1 is word 838.
    #[test]
    fn an_assist_answer_targets_its_id() {
        let mut p = play();
        p.target = 0x200;
        p.auto_attack = true;
        p.msg_007b(0x300);
        assert_eq!((p.target, p.auto_attack), (0x300, true));
        p.msg_007b(u32::MAX);
        assert_eq!((p.target, last_line(&p)), (0x300, "(word 838)"));
    }

    #[test]
    fn target_of_target_follows_the_current_entity_and_health() {
        use net::entity::{Creature, Entity, TYPE_CREATURE};

        let mut p = play();
        let world = p.player.world as i8;
        let actor = |id, name: &str, hp, target| Entity {
            id, kind: TYPE_CREATURE, world, p19: hp,
            creature: Some(Creature { name: name.into(), target, ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(actor(0x100, "Adventurer", 175, 0));
        p.entities.slots[1] = Some(actor(0x300, "Guard", 128, 0));
        let mut target = actor(0x200, "Attacker", 255, 0x100);
        assert_eq!(p.target_of_target(None), None);
        assert_eq!(p.target_of_target(Some(&target)), Some(("Adventurer", 175)));

        target.creature.as_mut().unwrap().target = 0x300;
        assert_eq!(p.target_of_target(Some(&target)), Some(("Guard", 128)));
        p.entities.slots[1].as_mut().unwrap().p19 = 0;
        assert_eq!(p.target_of_target(Some(&target)), Some(("Guard", 0)));
        p.entities.slots[1].as_mut().unwrap().world = world.wrapping_add(1);
        assert_eq!(p.target_of_target(Some(&target)), None);
        p.entities.slots[1] = None;
        assert_eq!(p.target_of_target(Some(&target)), None);

        for id in [0, u32::MAX] {
            target.creature.as_mut().unwrap().target = id;
            assert_eq!(p.target_of_target(Some(&target)), None);
        }
        target.creature.as_mut().unwrap().target = 0x100;
        target.p18 |= 2;
        assert_eq!(p.target_of_target(Some(&target)), None);
    }

    /// Focus Target (`focus`, Heirloom petition 3038): Set Focus takes the
    /// target with its con, Target Focus targets it again, the window shows
    /// its name, health and distance; it goes when its creature dies or
    /// leaves, and `/focus clear` lets it go. The controls: no target is no
    /// focus, and a living focus in view is kept.
    #[test]
    fn a_focus_is_set_targeted_and_let_go_with_its_creature() {
        let mut p = play();
        let world = p.player.world as i8;
        let gnoll = |hp| net::entity::Entity { id: 0x500, kind: 130, p19: hp, world, actor_pos: [3.0, 0.0, 4.0], creature: Some(net::entity::Creature { name: "a gnoll".into(), ..Default::default() }), ..Default::default() };
        p.entities.slots[4] = Some(gnoll(200));
        p.focus_key();
        assert_eq!((p.focus.is_none(), last_line(&p)), (true, "You have no target to focus."));
        p.target = 0x500;
        p.target_info = Some(1);
        p.rings.con = Some(0);
        p.focus_key();
        assert_eq!(p.focus, Some(crate::focus::Focus { id: 0x500, name: "a gnoll".into(), con: Some(0) }));
        assert_eq!(last_line(&p), "Focus target: a gnoll.");
        p.self_at = Some(([0.0; 3], None));
        let shown = p.focus_shown().expect("the window while a focus holds");
        assert_eq!((shown.hp, shown.distance, shown.con), (200, Some(5.0), Some(0)));
        // another target, then Target Focus brings the focus back
        p.target_id(0x600);
        p.target_focus();
        assert_eq!(p.target, 0x500);
        p.drop_lost_focus();
        assert!(p.focus.is_some(), "the control: alive and in view, kept");
        // dead: gone
        p.entities.slots[4] = Some(gnoll(0));
        p.drop_lost_focus();
        assert_eq!((p.focus.is_none(), p.focus_shown()), (true, None));
        // set again, then out of view: gone, and Target Focus says so
        p.entities.slots[4] = Some(gnoll(200));
        p.focus_key();
        assert!(p.focus.is_some());
        p.entities.slots[4] = None;
        p.drop_lost_focus();
        assert!(p.focus.is_none(), "despawned or out of view");
        p.target_focus();
        assert_eq!(last_line(&p), "You have no focus target.");
        // the same target twice lets it go; /focus clear too
        p.entities.slots[4] = Some(gnoll(200));
        p.target = 0x500;
        p.focus_key();
        p.focus_key();
        assert_eq!((p.focus.is_none(), last_line(&p)), (true, "Focus target cleared."));
        p.chat_line("/focus");
        assert!(p.focus.is_some(), "/focus is Set Focus");
        p.chat_line("/focus clear");
        assert!(p.focus.is_none());
    }

    /// A left click on the focus window targets the focus (Heirloom petition
    /// 3228): on it, the window's own; off it, the world's; a focus gone,
    /// the window is not there to click.
    #[test]
    fn a_click_on_the_focus_window_targets_the_focus() {
        let mut p = play();
        let world = p.player.world as i8;
        let gnoll = net::entity::Entity { id: 0x500, kind: 130, p19: 200, world, actor_pos: [3.0, 0.0, 4.0], creature: Some(net::entity::Creature { name: "a gnoll".into(), ..Default::default() }), ..Default::default() };
        p.entities.slots[4] = Some(gnoll);
        p.target = 0x500;
        p.focus_key();
        p.target_id(0x600);
        let r = crate::focus::rect();
        let inside = [(r[0] + 10) as f32, (r[1] + 5) as f32];
        assert!(!p.focus_point([(r[2] + 5) as f32, inside[1]]), "off it: the world's");
        assert_eq!(p.target, 0x600);
        assert!(p.focus_point(inside), "on it: its own");
        assert_eq!(p.target, 0x500, "the focus is the target");
        assert!(p.focus_point(inside), "again: still its own, nothing resent");
        p.entities.slots[4] = None;
        p.drop_lost_focus();
        p.target_id(0x600);
        assert!(!p.focus_point(inside), "gone: no window, the world's");
        assert_eq!(p.target, 0x600);
    }

    /// A left click on the Target of Target bar, where it was last drawn,
    /// targets the creature it shows. The controls: the option off, off the
    /// bar, the UI hidden, each the world's click; the bar's creature already
    /// the target (its own target none), the bar's click and nothing changed.
    #[test]
    fn a_click_on_the_target_of_target_bar_targets_its_creature() {
        use crate::hudlayout::{self, Piece};
        use crate::mouse::Click;
        use net::entity::{Creature, Entity, TYPE_CREATURE};

        let mut p = play();
        let world = p.player.world as i8;
        let actor = |id, name: &str, target| Entity {
            id, kind: TYPE_CREATURE, world, p19: 200,
            creature: Some(Creature { name: name.into(), target, ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(actor(0x100, "Adventurer", 0));
        p.entities.slots[1] = Some(actor(0x200, "a gnoll", 0x100));
        p.target = 0x200;
        let size = (640, 480);
        hudlayout::frame_begin();
        hudlayout::note(Piece::TargetOfTarget, [60.0, 430.0, 180.0, 450.0], [0.0; 2]);
        hudlayout::frame_end();
        let at = |f: [f32; 2]| {
            let w = render::ui::window_from_frame(size, f);
            Click::Target(w[0].into(), w[1].into())
        };
        let (on, off) = (at([120.0, 440.0]), at([200.0, 440.0]));

        assert!(!p.point(on, size, false), "the option off: the world's");
        assert_eq!(p.target, 0x200);
        crate::settings::set_client(crate::settings::ClientOptions { target_of_target_bar: true, ..crate::settings::client() });
        assert!(!p.point(off, size, false), "off the bar: the world's");
        assert_eq!(p.target, 0x200);
        crate::hideui::toggle();
        assert!(!p.point(on, size, false), "the UI hidden: the world's");
        crate::hideui::toggle();
        assert_eq!(p.target, 0x200);

        assert!(p.point(on, size, false), "on the bar: its own");
        assert_eq!(p.target, 0x100, "the gnoll's target is the target");
        assert!(p.point(on, size, false), "again: the bar's, nothing to change");
        assert_eq!(p.target, 0x100);
    }

    /// Hide UI (`hideui`): a click on the quick menu's title bar turns to the
    /// next menu only while the HUD is shown; hidden, no HUD button is there
    /// and the click is the world's. The control: shown, the same click
    /// turns the menu.
    #[test]
    fn hidden_the_huds_buttons_take_no_click() {
        let mut p = play();
        // the title bar (430..592, 25..53 of the frame) in a 4:3 window
        let title = crate::mouse::Click::Target(510.0, 42.0);
        crate::hideui::toggle();
        assert!(crate::hideui::hidden());
        assert!(!p.point(title, (640, 480), false), "hidden: the world's click");
        assert_eq!(p.hud_menus.sel, 0);
        crate::hideui::toggle();
        assert!(p.point(title, (640, 480), false), "the control: shown, the HUD's");
        assert_ne!(p.hud_menus.sel, 0, "and the title bar turns to the next menu");
    }

    /// What shows the UI again (`Play::wants_ui`): a mode of the game's but
    /// the manual camera's, the target's details, a line typed; and a world
    /// entry. The control: play alone wants none.
    /// The info window's race line: the race list's word for the target's name,
    /// else the game's; the title (0x0010's) stands where the class would, as sent.
    /// The controls: a name not on the list, and no list.
    #[test]
    fn the_info_window_says_a_race_label() {
        let mut p = play();
        p.words = Some(crate::groupsearch::tests::numbered());
        let target = |id: u32, name: &str| net::entity::Entity {
            id,
            creature: Some(net::entity::Creature { name: name.into(), race: 9, class: 9, level: 60, p256: 2, ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(target(0x10, "Lagerbottoms"));
        p.entities.slots[1] = Some(target(0x11, "Plainogre"));
        p.target = 0x10;
        p.target_info = Some(1);
        p.target_title = "Titan".into();
        assert_eq!(p.target_info_text().as_deref(), Some("Lagerbottoms\nw190\nTitan\nw503 60"), "no list");
        crate::racelabel::tests::given(&[("Hill Giant", "HGT", &["Lagerbottoms"])]);
        assert_eq!(p.target_info_text().as_deref(), Some("Lagerbottoms\nHill Giant\nTitan\nw503 60"));
        p.target_title.clear();
        assert_eq!(p.target_info_text().as_deref(), Some("Lagerbottoms\nHill Giant\nw174\nw503 60"), "no title: the class");
        p.target = 0x11;
        assert_eq!(p.target_info_text().as_deref(), Some("Plainogre\nw190\nw174\nw503 60"), "a name not on the list");
        crate::racelabel::clear();
    }

    /// A merc's Master Class (0x0010's title) stands where its class would
    /// (Heirloom petition 3447), its healer's mode kept; the controls: no
    /// title, the class; and no target info yet, the class.
    #[test]
    fn a_mercs_master_class_stands_for_its_class() {
        let mut p = play();
        p.words = Some(crate::groupsearch::tests::numbered());
        p.session.mercs = Some(net::session::Mercs { own: true, names: vec!["Carian".into()], owners: vec!["Owner".into()], classes: vec![(13, 0)] });
        p.entities.slots[0] = Some(net::entity::Entity {
            id: 0x20,
            creature: Some(net::entity::Creature { name: "Carian".into(), level: 60, p256: 3, ..Default::default() }),
            ..Default::default()
        });
        p.target = 0x20;
        assert_eq!(p.target_info_text().as_deref(), Some("Carian\nw178\nw503 60"), "no target info yet: the class");
        p.target_info = Some(1);
        p.target_title = "Sorcerer".into();
        assert_eq!(p.target_info_text().as_deref(), Some("Carian\nSorcerer\nw503 60"));
        p.target_title.clear();
        assert_eq!(p.target_info_text().as_deref(), Some("Carian\nw178\nw503 60"), "no title: the class");
        p.session.mercs = Some(net::session::Mercs { own: true, names: vec!["Carian".into()], owners: vec!["Owner".into()], classes: vec![(9, 1)] });
        p.target_title = "Templar".into();
        assert_eq!(p.target_info_text().as_deref(), Some("Carian\nTemplar (Defensive)\nw503 60"), "a healer's mode kept");
    }

    /// The server's lines under the level (`OP_MOB_INFO` layout 2, entry 680):
    /// the player's own merc's `/merc` commands drawn one per line under its
    /// class and level, and under a monster's level too; the controls: an
    /// answer with no lines (layout 1) draws the level last, and lines for
    /// another id are not drawn.
    #[test]
    fn the_info_window_draws_the_servers_lines_under_the_level() {
        let mut p = play();
        p.words = Some(crate::groupsearch::tests::numbered());
        let creature = |id: u32, name: &str, p256: u8| net::entity::Entity {
            id,
            p19: 255,
            creature: Some(net::entity::Creature { name: name.into(), level: 20, p256, ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(creature(0x40, "Karn", 3));
        p.entities.slots[1] = Some(creature(0x41, "moss snake", 0));
        p.target = 0x40;
        assert_eq!(p.target_info_text().as_deref(), Some("Karn\nw503 20"), "the control: no lines");
        p.mob_info_shown(0x40, 20, "Karn".into(), vec!["/merc".into(), "/merc dismiss".into()], 1000);
        assert!(p.info_wanted());
        assert_eq!(p.target_info_text().as_deref(), Some("Karn\nw503 20\n/merc\n/merc dismiss"));
        p.target = 0x41;
        assert!(p.target_info_text().is_none(), "the lines were the merc's: another is not shown them");
        p.mob_info_shown(0x41, 3, "moss snake".into(), Vec::new(), 2000);
        assert_eq!(p.target_info_text().as_deref(), Some("moss snake\nw503 3"), "layout 1: the level last");
    }

    /// A monster the server says has nothing to say (go-eqoa-server's
    /// `world.mob_info`, petition 1459): its name and the server's level alone in
    /// the info window, as a pet's are drawn; with the press still held at the
    /// answer it stays while held, past `MOB_INFO_MS` too, and goes at the
    /// release. The controls: no answer yet, nothing (a creature's window closes,
    /// as CLIENT's); an answer for another than the target is nothing; the answer
    /// is gone once the target moves on (and back) or the monster dies; a
    /// player's window is as it was.
    #[test]
    fn the_info_window_shows_a_monsters_name_and_level() {
        let mut p = play();
        p.words = Some(crate::groupsearch::tests::numbered());
        let creature = |id: u32, name: &str, p256: u8| net::entity::Entity {
            id,
            p19: 255,
            creature: Some(net::entity::Creature { name: name.into(), level: 9, p256, ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(creature(0x20, "moss snake", 0));
        p.entities.slots[1] = Some(creature(0x21, "fruit bat", 0));
        p.entities.slots[2] = Some(creature(0x22, "Plainogre", 2));
        p.target = 0x20;
        p.interact_with_target(); // Q down: a talk sent
        p.drop_stale_mob_info(1000);
        assert!(!p.info_wanted() && p.target_info_text().is_none(), "the control: no answer yet, nothing");
        p.mob_info_shown(0x20, 3, "moss snake".into(), Vec::new(), 1000);
        p.drop_stale_mob_info(1000);
        assert!(p.info_up && p.info_wanted(), "the answer with the press held: the window up");
        assert_eq!(p.target_info_text().as_deref(), Some("moss snake\nw503 3"), "the name and the server's level, nothing else");
        p.drop_stale_mob_info(1000 + MOB_INFO_MS + 2000);
        assert!(p.info_wanted(), "held past MOB_INFO_MS: still up");
        p.info_let_go(); // Q up
        assert!(!p.info_wanted(), "let go: closed");

        p.interact_with_target();
        p.mob_info_shown(0x21, 2, "fruit bat".into(), Vec::new(), 9000);
        p.drop_stale_mob_info(9000);
        assert!(!p.info_wanted(), "an answer for another than the target shows nothing");
        assert_ne!(p.target_info_text().as_deref(), Some("fruit bat\nw503 2"), "and is not kept");

        p.mob_info_shown(0x20, 3, "moss snake".into(), Vec::new(), 9100);
        assert!(p.info_wanted());
        p.target = 0x21; // Tab with Q still held
        p.drop_stale_mob_info(9200);
        assert_eq!(p.target_info_text(), None, "another monster: the window closes, as CLIENT's");
        p.target = 0x20;
        assert_eq!(p.target_info_text(), None, "and back: the answer was gone with its target");

        p.mob_info_shown(0x20, 3, "moss snake".into(), Vec::new(), 9300);
        p.entities.slots[0].as_mut().unwrap().p19 = 0; // it died
        p.drop_stale_mob_info(9400);
        assert_eq!(p.target_info_text(), None, "a dead monster: nothing");
        p.info_let_go();

        p.target = 0x22;
        p.interact_with_target();
        assert!(p.info_up, "a player: the window up at the press, as ever");
        assert_eq!(p.target_info_text().as_deref(), Some("Plainogre\nw183\nw165\nw503 9"));
        p.info_let_go();
        assert!(!p.info_wanted(), "and closed at the release, as ever");
    }

    /// A tap of □ or Q on a monster, let go before the server's answer comes (the
    /// petition's press): its name and level from the answer for `MOB_INFO_MS`,
    /// then gone; sooner at another press of □ or Q (whose own answer shows them
    /// again), a change of target (not back with it), a menu or the map opened,
    /// the monster's death or its leaving view; a click is a tap. The control:
    /// nothing before the answer, which comes after the release, so with the
    /// window held by the press alone a tap shows nothing at all.
    #[test]
    fn a_tap_shows_a_monsters_name_and_level_for_a_while() {
        let mut p = play();
        p.words = Some(crate::groupsearch::tests::numbered());
        let creature = |id: u32, name: &str| net::entity::Entity {
            id,
            p19: 255,
            creature: Some(net::entity::Creature { name: name.into(), level: 9, ..Default::default() }),
            ..Default::default()
        };
        p.entities.slots[0] = Some(creature(0x30, "moss snake"));
        p.entities.slots[1] = Some(creature(0x31, "fruit bat"));
        let shown = |p: &Play| p.info_wanted() && p.target_info_text().is_some();
        let snake = |p: &mut Play, at: u32| p.mob_info_shown(0x30, 3, "moss snake".into(), Vec::new(), at);
        p.target = 0x30;
        p.interact_with_target(); // Q down
        p.info_let_go(); // and up, before the answer
        p.drop_stale_mob_info(1000);
        assert!(!shown(&p), "the control: nothing before the answer");
        snake(&mut p, 1000);
        p.drop_stale_mob_info(1000);
        assert!(!p.info_up && shown(&p), "the answer after the release: shown all the same");
        assert_eq!(p.target_info_text().as_deref(), Some("moss snake\nw503 3"));
        p.drop_stale_mob_info(1000 + MOB_INFO_MS - 1);
        assert!(shown(&p), "still up just before MOB_INFO_MS");
        p.drop_stale_mob_info(1000 + MOB_INFO_MS);
        assert!(!p.info_wanted(), "gone at MOB_INFO_MS");

        snake(&mut p, 5000);
        assert!(p.info_wanted());
        p.interact_with_target();
        assert!(!p.info_wanted(), "another press: gone");
        p.info_let_go();
        snake(&mut p, 5200);
        assert!(p.info_wanted(), "until its own answer shows it again");

        p.target = 0x31;
        p.drop_stale_mob_info(5300);
        assert!(!p.info_wanted(), "another target: gone");
        p.target = 0x30;
        p.drop_stale_mob_info(5400);
        assert!(!p.info_wanted(), "and not back with the target");

        snake(&mut p, 6000);
        p.mode = 13; // the start menu
        p.drop_stale_mob_info(6100);
        p.mode = 0;
        assert!(!p.info_wanted(), "a menu opened: gone");
        snake(&mut p, 6200);
        p.map.open = true;
        p.drop_stale_mob_info(6300);
        p.map.open = false;
        assert!(!p.info_wanted(), "the map opened: gone");

        snake(&mut p, 7000);
        p.entities.slots[0].as_mut().unwrap().p19 = 0;
        p.drop_stale_mob_info(7100);
        assert!(!p.info_wanted(), "dead: gone");
        p.entities.slots[0].as_mut().unwrap().p19 = 255;
        snake(&mut p, 7200);
        let left = p.entities.slots[0].take();
        p.drop_stale_mob_info(7300);
        assert!(!p.info_wanted(), "out of view: gone");
        p.entities.slots[0] = left;

        p.click(Some(0x30), true);
        snake(&mut p, 8000);
        p.drop_stale_mob_info(8000);
        assert!(!p.info_up && p.info_wanted(), "a click: shown, nothing held");
        p.drop_stale_mob_info(8000 + MOB_INFO_MS);
        assert!(!p.info_wanted(), "and gone at MOB_INFO_MS");
    }

    /// 0x7E1D reaches the list through the frame's events, and a world entry starts
    /// with none.
    #[test]
    fn a_world_entry_starts_with_no_race_labels() {
        crate::racelabel::tests::given(&[("Hill Giant", "HGT", &["Lagerbottoms"])]);
        let _ = play();
        assert_eq!(crate::racelabel::long("Lagerbottoms"), None);
    }

    #[test]
    fn a_window_up_shows_the_ui_again() {
        let mut p = play();
        assert!(!p.wants_ui(), "the control: play alone");
        p.mode = 13;
        assert!(p.wants_ui(), "the start menu");
        p.mode = 38;
        assert!(!p.wants_ui(), "the manual camera is play's");
        p.mode = 0;
        p.map.open = true;
        assert!(p.wants_ui(), "the map");
        p.map.open = false;
        p.info_up = true;
        assert!(p.wants_ui(), "the target's details");
        p.info_up = false;
        p.typing = Some(String::new());
        assert!(p.wants_ui(), "a line typed");
        p.typing = None;
        crate::hideui::toggle();
        assert!(crate::hideui::frame(false), "hidden, play alone");
        p.mode = 1;
        assert!(!crate::hideui::frame(p.wants_ui()), "a corpse's window: shown again");
        crate::hideui::toggle();
        let _ = play();
        assert!(!crate::hideui::hidden(), "a world entry shows it");
    }
}

/// A Hardcore character's fall as its player is told (`net::hardcore`): the
/// first line, then what took it and where (each left out that is empty), then
/// that it is over.
pub fn hardcore_fall_lines(f: &net::hardcore::FallNotice) -> Vec<String> {
    let mut out = vec!["You have fallen.".to_string()];
    match (f.killer.is_empty(), f.place.is_empty()) {
        (false, false) => out.push(format!("Slain by {} in {}.", f.killer, f.place)),
        (false, true) => out.push(format!("Slain by {}.", f.killer)),
        (true, false) => out.push(format!("In {}.", f.place)),
        (true, true) => {}
    }
    out.push("This Hardcore character's journey is over.".to_string());
    out
}

#[cfg(test)]
mod hardcore_tests {
    use super::*;

    #[test]
    fn the_fall_reads() {
        let f = net::hardcore::FallNotice { at: 0, killer: "a Zek sentry".into(), place: "Tallon's fortress".into(), secs: 12 };
        assert_eq!(hardcore_fall_lines(&f), ["You have fallen.", "Slain by a Zek sentry in Tallon's fortress.", "This Hardcore character's journey is over."]);
        let none = net::hardcore::FallNotice { killer: String::new(), place: String::new(), ..f };
        assert_eq!(hardcore_fall_lines(&none), ["You have fallen.", "This Hardcore character's journey is over."], "nothing known: no middle line");
    }
}

/// Whether the Stacked Spell Bars are drawn: the row on, the last input no
/// finger, not on a phone (`Play::stacked_bars`).
fn stacked_for(on: bool, touched: bool) -> bool {
    on && !touched && !cfg!(target_os = "android")
}

#[cfg(test)]
mod stacked_pad_tests {
    /// Petition 2448: a controller's press keeps the stacked bars; a finger
    /// gives way to the carousel. The control: the row off, never stacked.
    #[test]
    fn a_controller_keeps_the_stacked_bars() {
        if cfg!(target_os = "android") {
            return;
        }
        assert!(super::stacked_for(true, false), "a pad or a key since: stacked");
        assert!(!super::stacked_for(true, true), "a finger: the carousel");
        assert!(!super::stacked_for(false, false), "the control: the row off");
    }
}

#[cfg(test)]
#[path = "offline_hud_test.rs"]
mod offline_hud_test;
