//! `VIWndGame::OnDrawSelf`: the HUD in play, through `ui::Vui`. The
//! portrait frame, the compass, the health, power and experience gauges,
//! the chat window's backdrop and the target's bar, at the game's own
//! positions in its 640x448 frame.
//!
//! The group's and the pet's bars and the group's patches on the compass are
//! here; the breath gauge, the target's details box and the quick menus are
//! drawn by `play`. So is the client's own row of the pet's effects under its
//! bar (`pet_effects_pieces`), which the game has nowhere. The client's own
//! quest tracker (`tracker`) and DPS meter (`dpsmeter`) share a column under
//! the minimap, the meter on its bottom and the tracker over what it leaves.

use crate::hudlayout::Piece;
use crate::ui::{Raster, UiRaster, Vui, icon_id, wide};
use render::ui::{Anchor, Quad, Vertical};
use vi::ui::TextScroll;

/// What the HUD reads off the client this frame.
#[derive(Clone, Debug, Default)]
pub struct HudState {
    /// Whether the player's entity exists (`FindEntity(m_selfId)`).
    pub has_self: bool,
    /// The player's entity's +0x19, its health of 255.
    pub self_hp: i32,
    pub power: i32,
    pub max_power: i32,
    pub level: i32,
    pub exp: i32,
    /// The camera's heading (`m_camera.m_dir.HPR`).
    pub heading: f32,
    /// The chat window is showing (`m_chat->m_mode`).
    pub chat_open: bool,
    /// The target's name when it is a creature (`GetTargetName` answering 0).
    pub target_name: Option<String>,
    /// The target's known difficulty band, independent of disposition and level.
    pub target_con: Option<u8>,
    /// The target's level, drawn after "Target" (Live petition 5130): only a
    /// creature's, only on a server that offered it (`Session::con_level_offer`)
    /// with Extended's Target Level on; `None` is the game's box.
    pub target_level: Option<i32>,
    /// The target's +0x19.
    pub target_hp: i32,
    /// Debuff Icons in the target box (Heirloom petition 3020): the player's
    /// effects on the targeted creature the server sent, drawn as the group's
    /// bars carry their tiny icons, beside its con (`target_effects_pieces`);
    /// none unless Extended's Debuff Icons says Target Window.
    pub target_effects: Vec<MemberFx>,
    /// Public encounter buff, independent of personal debuff and timer settings.
    pub sacrifice_stacks: u8,
    /// `m_targetInfoValid` and `m_targetDisposition`.
    pub target_info: Option<u8>,
    /// The player has targeted themselves and has +0x2C (`m_p2C > 0`).
    pub self_targeted_flag: bool,
    /// `HasPet()`: the pet, when the player has one.
    pub pet: Option<PetState>,
    /// `GetP2BE4C()`: the group's size (0 out of one).
    pub group_count: i32,
    /// The members `DrawGroup` draws: not the player, active.
    pub group: Vec<MemberState>,
    /// Every member, for `DrawPatch`.
    pub patches: Vec<PatchMember>,
    /// A raid group's every member (`raidlist`), drawn in place of `group`'s
    /// bars when there are any.
    pub raid: Vec<crate::raidlist::Row>,
    /// A raid row dragged to another group (`play::raid_drag_*`): the group a new
    /// one would be (an empty group drawn to drop on), and the group the pointer
    /// is over (lit).
    pub raid_new_group: Option<u8>,
    pub raid_drop: Option<u8>,
    /// The live client's duel (0x1502 sub 8): its centre while the duel is on
    /// and in the player's world, for `DrawPatch`'s orange patch (`duel.rs`).
    pub duel: Option<[f32; 3]>,
    /// The map's waypoint in this world (x, z): a dot on the compass's rim
    /// at any distance, the client's own (`map::Map::click`).
    pub waypoint: Option<[f32; 2]>,
    /// The group's waypoint in this world (`map::group_waypoint`), the same
    /// way in its own colour.
    pub group_waypoint: Option<[f32; 2]>,
    /// The minimap is up (`map::mini`, drawn by the map's own layer under
    /// the HUD): its place noted for a pointer, which opens the map there.
    pub minimap: bool,
    /// The group finder's icon at the minimap's corner (`groupfinder`), while the
    /// server has one: a pointer on it opens the finder.
    pub finder: Option<crate::groupfinder::Icon>,
    /// the PC interface's EQOA button and its slots (`eqoamenu`), unless put away
    pub eqoa: Option<crate::eqoamenu::Bar>,
    /// The quest tracker's quests (`tracker`), none while it is not up: drawn
    /// under the minimap, a pointer on it opens the quest journal.
    pub tracker: Vec<net::session::TrackedQuest>,
    /// The DPS meter (`dpsmeter`), while it is up: drawn under the quest
    /// tracker, above the chat box; a pointer on its title shows its other
    /// view or resets it, on its rows pages through them.
    pub meter: Option<crate::dpsmeter::Shown>,
    /// The faction tracker (`factiontrack`), while it is up: drawn above the
    /// DPS meter (or the chat box), under the quest tracker.
    pub faction: Option<crate::factiontrack::Shown>,
    /// The player has mail, or the HUD is being moved: the mail icon at the
    /// bottom right (`mailicon`).
    pub mail: bool,
    /// One-Handed Mode's buttons (`onehand`)
    pub one_hand: Option<crate::onehand::View>,
    /// `m_selfId` and `m_target`.
    pub self_id: Option<u32>,
    pub target: u32,
    /// The camera's position (`m_camera.m_position`).
    pub camera: [f32; 3],
    /// The scene's clock, in ms.
    pub time_ms: i64,
}

/// What `DrawPatch` reads of a group member: its index in the group (which
/// colours its patch), its id, and where it is: its actor's position while
/// it has one, else its last place from channel 0x40 when that is in the
/// player's world (none otherwise).
#[derive(Clone, Debug, Default)]
pub struct PatchMember {
    pub index: usize,
    pub id: u32,
    pub pos: Option<[f32; 3]>,
}

/// One group member's bar: its name, whether it is the target, and its
/// health when known (`GetGroupMemberHPKnown`) with `GroupMemberFlag4/8`.
#[derive(Clone, Debug, Default)]
pub struct MemberState {
    pub id: u32,
    pub name: String,
    pub is_target: bool,
    pub hp: Option<(u8, bool, bool)>,
    /// The client's own: the raid's marks on its bar (`raidlist::draw_marks`),
    /// none outside a raid or on a server that sends no raid state.
    pub marks: u8,
    /// The client's own (Extended's Power Bars): its power of 255 as the
    /// server last sent it (`Session::power_of`), none when there is none to
    /// show.
    pub power: Option<u8>,
    /// The client's own (Extended's Group Effects): the effects on it in their
    /// order, as the server last sent them (`Session::effects_of`), drawn tiny
    /// beside its gauges (`member_effects_pieces`); none with Group Effects
    /// off.
    pub effects: Vec<MemberFx>,
}

/// One effect on a group member as its bar shows it (Extended's Group
/// Effects): its icon (a DictID), and from a server that sends them its name
/// (empty from one that does not) and its time left at this frame
/// (`net::buffs::NO_END`: none), the name shown under the mouse and the time
/// on the icon with Buff Timers on (Heirloom petition 2962, Graga: "the buff
/// icons of group members should reveal the buff when mouse hovering and have
/// timers like the new buff timers").
#[derive(Clone, Debug, PartialEq)]
pub struct MemberFx {
    pub icon: u32,
    pub name: String,
    pub left_ms: u32,
}

/// What `DrawPet` reads: `GetPetName`, whether the pet is the target, and
/// for a creature pet (`PetIsCreature`) its +0x19 and `Flag4`/`Flag8`; and
/// the client's own, the icons (DictIDs) of the effects on the pet in their
/// order, where the server sends them (`net::session::OP_PET_EFFECTS_DATA`),
/// for the row under the bar: none with Extended's Pet Effects off.
#[derive(Clone, Debug, Default)]
pub struct PetState {
    pub name: String,
    pub is_target: bool,
    pub creature: Option<(i32, bool, bool)>,
    pub effects: Vec<u32>,
    /// Power Bars: its power of 255 where the server sends it.
    pub power: Option<u8>,
}

/// Power Bars (the server owner's of 2026-11-12, "lets add power bars to
/// group/raid display"; the game draws no one's power but the player's): a
/// member's or the pet's power in the player's own power art (fill 9 in the
/// gauge's frame 136, 60 by 10) under its health, from its bar's top as the
/// player's own frame stacks them: the health gauge 25 down, the power 10
/// under it, inside the bar's 46 and clear of the pet's effects' row (48).
const POWER_UNDER: [i32; 2] = [10, 35];

/// Where a bar's power gauge goes, for its bar at `at`.
fn power_at(at: [i32; 2]) -> [i32; 2] {
    [at[0] + POWER_UNDER[0], at[1] + POWER_UNDER[1]]
}

/// Where a bar's health gauge sits in it (`DrawGroup`'s, `DrawPet`'s and
/// `DrawTarget`'s 10 in, 25 down), and the gauge's frame (136): 60 by 10.
const GAUGE_IN: [i32; 2] = [10, 25];
const GAUGE: [i32; 2] = [60, 10];

/// Health Numbers (Extended > UI > Group & Raid; Live petition 5393, Spoony:
/// "add the option to overlay health as a number, or percentage, over party
/// bars. Including pets."): a bar's health of 255 as a whole percentage, the
/// nearest, but a living bar never 0 and a hurt one never 100. The client
/// knows another's health only as a share of 255 (the entity's +0x19, the
/// group's and the raid's rosters), so a percentage and no invented points.
pub fn health_percent(hp: u8) -> u8 {
    match hp {
        0 => 0,
        255 => 100,
        hp => ((hp as u32 * 100 + 127) / 255).clamp(1, 99) as u8,
    }
}

/// `health_percent` as it is drawn: "87%".
pub fn health_text(hp: u8) -> String {
    format!("{}%", health_percent(hp))
}

/// A health number (Health Numbers, Live petition 5393): its text and the
/// middle of the gauge it is drawn over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthNumber {
    pub at: [i32; 2],
    pub text: String,
}

/// The height a health number is drawn at (the font scaled to it): the
/// gauge's frame's, so it stays over the gauge, clear of the name over it
/// and the power under it.
const NUMBER_H: f32 = 10.0;

/// The health number over the gauge at `gauge` (its frame's top left) for
/// `hp` of 255 (clamped there), none with Extended's Health Numbers off.
fn health_number(gauge: [i32; 2], hp: i32) -> Option<HealthNumber> {
    if !crate::settings::health_numbers() {
        return None;
    }
    let at = [gauge[0] + GAUGE[0] / 2, gauge[1] + GAUGE[1] / 2];
    Some(HealthNumber { at, text: health_text(hp.clamp(0, 255) as u8) })
}

/// The group's bars' health numbers, for the bars from `at` (`DrawGroup`'s,
/// 48 apart): a member's only while its health is known
/// (`GetGroupMemberHPKnown`), none for one whose is not.
pub fn group_numbers(at: [i32; 2], group: &[MemberState]) -> Vec<HealthNumber> {
    group
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let (hp, _, _) = m.hp?;
            health_number([at[0] + GAUGE_IN[0], at[1] + i as i32 * 48 + GAUGE_IN[1]], hp as i32)
        })
        .collect()
}

/// The pet's bar's health number, for its bar at `at`: a creature pet's (the
/// one with a gauge), none for another.
pub fn pet_number(at: [i32; 2], pet: &PetState) -> Option<HealthNumber> {
    let (hp, _, _) = pet.creature?;
    health_number([at[0] + GAUGE_IN[0], at[1] + GAUGE_IN[1]], hp)
}

/// The target box's health number, for the box at `at` ("Target" there, the
/// bar 25 under it): while a creature is targeted, none without one.
pub fn target_number(at: [i32; 2], s: &HudState) -> Option<HealthNumber> {
    s.target_name.as_ref()?;
    health_number([at[0] + GAUGE_IN[0], at[1] + 25 + GAUGE_IN[1]], s.target_hp)
}

/// The target box's bar (25 under "Target" at `at`) and how many of its status
/// icons show (the con's while the target's disposition is known, the
/// self-target flag's), as `draw_target` draws them.
fn target_bar(at: [i32; 2], s: &HudState) -> ([i32; 2], usize) {
    let status = (s.target_info.is_some() && s.target_name.is_some()) as usize + s.self_targeted_flag as usize;
    ([at[0], at[1] + 25], status)
}

/// Debuff Icons in the target box (Heirloom petition 3020, Cucumber: "It
/// should be moved to their target/con area to align with the group buffs"):
/// the player's effects on the target as a group member's tiny icons sit on its
/// bar (`member_effects_pieces`: the same size, rows and room), right of the
/// health gauge and past the con; none without a creature targeted.
pub fn target_effects_pieces(at: [i32; 2], s: &HudState) -> Vec<FxPiece> {
    if s.target_name.is_none() {
        return Vec::new();
    }
    let (bar, status) = target_bar(at, s);
    let slots = status + usize::from(s.sacrifice_stacks > 0);
    // Beside both con and Sacrifice, 48 pixels remain. Keep all twelve
    // personal effects in view even when both rows would otherwise fill.
    let compact = s.sacrifice_stacks > 0 && slots == 2 && s.target_effects.len() > 8;
    bar_effects_pieces(bar, slots, &s.target_effects.iter().map(|e| e.icon).collect::<Vec<_>>(), compact)
}

pub(crate) const SACRIFICE_ICON: u32 = 0xF343_993F;

/// One full status slot beside the con, ahead of the two rows of small debuffs.
fn sacrifice_piece(at: [i32; 2], s: &HudState) -> Option<FxPiece> {
    s.target_name.as_ref()?;
    if s.sacrifice_stacks == 0 { return None; }
    let (bar, status) = target_bar(at, s);
    let x = bar[0] + MEMBER_FX_AT[0] + 25 * status as i32;
    let y = bar[1] + MEMBER_FX_AT[1];
    Some(FxPiece { art: FxArt::Icon(SACRIFICE_ICON), r: [x as f32, y as f32, 21.0, 21.0] })
}

/// The player's own health gauge's number (the gauge at `PLAYER_GAUGE`),
/// while the player's entity is there.
pub fn self_number(s: &HudState) -> Option<HealthNumber> {
    if !s.has_self {
        return None;
    }
    health_number(PLAYER_GAUGE, s.self_hp)
}

/// The player's own health gauge: the frame's art at (10, 15), the gauge
/// 59 in and 21 down.
const PLAYER_GAUGE: [i32; 2] = [69, 36];

/// Center the percentage on the gauge. For bar markers and high contrast,
/// outline the digits like buff timers so the fill edge stays visible.
fn draw_health_number(ui: &mut UiRaster, n: &HealthNumber) {
    let Some(f) = ui.assets.font else { return };
    let s = wide(&n.text);
    let font = &ui.ui.fonts[f];
    let scale = NUMBER_H / font.height.max(1) as f32;
    let w = font.string_width(&s) as f32 * scale;
    let (x, y) = (n.at[0] as f32 - w / 2.0, n.at[1] as f32 - NUMBER_H / 2.0);
    let vision = crate::accessibility::current();
    if vision.contrast || vision.cue(crate::accessibility::Cue::Meters) {
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            ui.ui.text_scaled(f, x + dx, y + dy, scale, [0.0, 0.0, 0.0, 0.95], &s);
        }
    } else {
        ui.ui.text_scaled(f, x + 1.0, y + 1.0, scale, [0.0, 0.0, 0.0, 0.85], &s);
    }
    ui.ui.text_scaled(f, x, y, scale, [1.0; 4], &s);
}

/// The pet's effects' row (the user, 2026-11-09: "put the buff icons under the
/// pet name plate"; CLIENT shows a pet's effects nowhere, and from petition 1041
/// the server had put them on the player's own effects window, channel 0x43):
/// `VIWndInfluence`'s strip of the player's own (`influence::draw`: the left cap
/// 159, a cell of 157 per effect with its icon 3 in and 6 down, the last cell 3
/// narrower, the right cap 160) at `PET_FX_SCALE` of its size, from the health
/// gauge's left and `PET_FX_AT`'s 48 under the bar's top (the group's bars'
/// stride: clear of the gauge and the status icons), `PET_FX_PER_ROW` to a row,
/// a second row under the first for more, up to `PET_FX_MOST` (the server's most).
const PET_FX_SCALE: f32 = 0.5;
const PET_FX_AT: [i32; 2] = [10, 48];
const PET_FX_PER_ROW: usize = 9;
pub const PET_FX_MOST: usize = 16;
/// A row's height: its icons' (6 down in their cells and 32 high at the
/// scale, so 2 past a cell's 17, as the strip's own hang 4 past its cells),
/// and a pixel between rows.
const PET_FX_ROW_H: i32 = 20;

/// What the row takes under the pet's bar for `n` effects: none for none.
pub fn pet_effects_height(n: usize) -> i32 {
    n.min(PET_FX_MOST).div_ceil(PET_FX_PER_ROW) as i32 * PET_FX_ROW_H
}

/// What a piece of the row is drawn with: an atlas entry's texels, `size` of
/// them from its corner (the strip's art), or an effect's icon, its surface
/// whole.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FxArt {
    Entry(i32, [i32; 2]),
    Icon(u32),
}

/// One piece of the row, over frame rectangle `r` (x, y, width, height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FxPiece {
    pub art: FxArt,
    pub r: [f32; 4],
}

/// The row's pieces for the pet's bar at `at`, in the order the player's strip
/// draws them (each cell over the last icon's 3 pixels past it, as there).
pub fn pet_effects_pieces(vui: &Vui, at: [i32; 2], icons: &[u32]) -> Vec<FxPiece> {
    let k = PET_FX_SCALE;
    let (cap_l, cell, cap_r) = (vui.entry(159), vui.entry(157), vui.entry(160));
    let piece = |art, x: f32, y: f32, w: i32, h: i32| FxPiece { art, r: [x, y, w as f32 * k, h as f32 * k] };
    let mut out = Vec::new();
    for (row, icons) in icons[..icons.len().min(PET_FX_MOST)].chunks(PET_FX_PER_ROW).enumerate() {
        let y = (at[1] + PET_FX_AT[1] + row as i32 * PET_FX_ROW_H) as f32;
        let mut x = (at[0] + PET_FX_AT[0]) as f32;
        out.push(piece(FxArt::Entry(159, cap_l.uv1), x, y, cap_l.uv1[0], cap_l.uv1[1]));
        x += cap_l.uv1[0] as f32 * k;
        for (i, &icon) in icons.iter().enumerate() {
            let w = if i == icons.len() - 1 { cell.uv1[0] - 3 } else { cell.uv1[0] };
            out.push(piece(FxArt::Entry(157, [w, 34]), x, y, w, 34));
            out.push(piece(FxArt::Icon(icon), x + 3.0 * k, y + 6.0 * k, 32, 32));
            x += w as f32 * k;
        }
        out.push(piece(FxArt::Entry(160, cap_r.uv1), x, y, cap_r.uv1[0], cap_r.uv1[1]));
    }
    out
}

/// The row drawn: each piece's texels over its rectangle, in floats (half the
/// strip's size falls between the frame's pixels), as `Blit` draws them.
fn draw_pet_effects(vui: &Vui, ui: &mut UiRaster, at: [i32; 2], icons: &[u32]) {
    let pieces = pet_effects_pieces(vui, at, icons);
    draw_fx_pieces(vui, ui, &pieces, 1.0);
    draw_effect_marks(ui, pieces.iter().filter(|p| matches!(p.art, FxArt::Icon(_))).map(|p| (p.r, crate::accessibility::Effect::Other)));
}

/// Group Effects (jibrish, 2026-11-22: "add very small / tiny icon versions
/// for the buffs group members have"): a member's effects as tiny icons in its
/// bar's room right of its gauges, where `DrawGroup` draws only the two status
/// icons (118 and 119, 25 apart from the gauge's frame's end + 5): each icon
/// whole, `MEMBER_FX` square on a translucent dark tile of its own size
/// (`MEMBER_FX_SHADE`, so it reads over bright ground), `MEMBER_FX_STEP` apart
/// (a pixel between tiles), from `MEMBER_FX_AT` (the health
/// gauge's top, 6 past its frame) and past the status icons the member shows,
/// in `MEMBER_FX_ROWS` rows level with the health and the power gauges, as
/// many to a row as end by the bar's right (`MEMBER_FX_RIGHT`, its 174); what
/// does not fit is left out (nine and nine: the server sends 16 at most). All
/// inside the bar's 174 by 46, so the group's piece is no larger
/// (`hudlayout`).
const MEMBER_FX_AT: [i32; 2] = [76, 25];
const MEMBER_FX: i32 = 10;
const MEMBER_FX_STEP: i32 = 11;
const MEMBER_FX_ROWS: usize = 2;
const MEMBER_FX_RIGHT: i32 = 174;
/// The tiles' alpha: UI.CSF's "black" blended (mode 3), as the buff window's
/// name box draws it (at 0.8 there).
const MEMBER_FX_SHADE: f32 = 0.5;

/// The tiny icons for the member's bar at `at` showing `status` of its status
/// icons (0 to 2), in the order they went on, left to right and the first row
/// first: each icon's rectangle, which is its tile's too.
pub fn member_effects_pieces(at: [i32; 2], status: usize, icons: &[u32]) -> Vec<FxPiece> {
    bar_effects_pieces(at, status.min(2), icons, false)
}

fn bar_effects_pieces(at: [i32; 2], slots: usize, icons: &[u32], compact: bool) -> Vec<FxPiece> {
    let x0 = at[0] + MEMBER_FX_AT[0] + 25 * slots as i32;
    let (size, step) = if compact { (8, 8) } else { (MEMBER_FX, MEMBER_FX_STEP) };
    let per_row = ((at[0] + MEMBER_FX_RIGHT + step - size - x0) / step).max(0) as usize;
    let most = per_row * MEMBER_FX_ROWS;
    let mut out = Vec::new();
    for (i, &icon) in icons.iter().take(most).enumerate() {
        let (col, row) = ((i % per_row) as i32, (i / per_row) as i32);
        let (x, y) = (x0 + col * step, at[1] + MEMBER_FX_AT[1] + row * MEMBER_FX_STEP);
        out.push(FxPiece { art: FxArt::Icon(icon), r: [x as f32, y as f32, size as f32, size as f32] });
    }
    out
}

/// A member's tiny icons drawn: each one's translucent tile, then the icons
/// whole, then with `timers` (Buff Timers) each time left on its icon
/// (`member_fx_times`). The pieces, for a pointer.
fn draw_member_effects(vui: &Vui, ui: &mut UiRaster, at: [i32; 2], status: usize, fx: &[MemberFx], timers: bool) -> Vec<FxPiece> {
    let icons: Vec<u32> = fx.iter().map(|e| e.icon).collect();
    let pieces = member_effects_pieces(at, status, &icons);
    draw_tiny_pieces(vui, ui, &pieces, fx, timers, crate::accessibility::Effect::Other);
    pieces
}

/// Tiny icons' `pieces` drawn (a member's, the target box's): each one's
/// translucent tile, the icons whole, then with `timers` their times.
fn draw_tiny_pieces(vui: &Vui, ui: &mut UiRaster, pieces: &[FxPiece], fx: &[MemberFx], timers: bool, effect: crate::accessibility::Effect) {
    for p in pieces {
        ui.blit(icon_id("black"), 0, [p.r[0] as i32, p.r[1] as i32], [0, 0], [p.r[2] as i32, p.r[3] as i32], 3, MEMBER_FX_SHADE);
    }
    draw_fx_pieces(vui, ui, pieces, 1.0);
    draw_effect_marks(ui, pieces.iter().map(|p| (p.r,effect)));
    if timers {
        draw_icon_times(ui, &member_fx_times(pieces, fx), IconTimes::Tiny);
    }
}

/// Buff Timers on a member's tiny icons: each icon (as `member_effects_pieces`
/// placed it) whose effect has an end, with its time left as the buff
/// window's icons carry theirs (`buffwnd::short_time`: "45s", "12m", "2h").
pub fn member_fx_times(pieces: &[FxPiece], fx: &[MemberFx]) -> Vec<([f32; 4], String)> {
    pieces
        .iter()
        .zip(fx)
        .filter_map(|(p, e)| {
            let t = crate::buffwnd::short_time(e.left_ms);
            (!t.is_empty()).then_some((p.r, t))
        })
        .collect()
}

/// The member's effect whose tiny icon (`pieces`, as drawn) is under frame
/// point `f`, each icon's corners where `placed` puts them on the screen: its
/// rectangle as drawn, its name and its time left; none off the icons or on
/// one the server sent no name for (a server sending icons alone).
pub fn member_fx_at(pieces: &[FxPiece], fx: &[MemberFx], f: [f32; 2], placed: impl Fn([f32; 2]) -> [f32; 2]) -> Option<([f32; 4], String, u32)> {
    pieces.iter().zip(fx).find_map(|(p, e)| {
        let (a, b) = (placed([p.r[0], p.r[1]]), placed([p.r[0] + p.r[2], p.r[1] + p.r[3]]));
        let on = f[0] >= a[0] && f[0] < b[0] && f[1] >= a[1] && f[1] < b[1];
        (on && !e.name.is_empty()).then(|| (p.r, e.name.clone(), e.left_ms))
    })
}

/// Which icons times are drawn on (`draw_icon_times`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconTimes {
    /// the buff window's: a third of the icon high (8 pixels at least), at
    /// the foot of its cell's frame (the icon hangs 4 of its 32 below it), so
    /// the words stand on the icon, not on the world under the bar
    Buffs,
    /// a member's tiny icons (`MEMBER_FX` square): 6 pixels high at the
    /// icon's foot, narrowed to the icon's width and a pixel each side, so a
    /// time stays on its own icon
    Tiny,
}

/// Times drawn on icons (Buff Timers): each at its icon's foot, right
/// aligned, outlined in black; white, yellow in its last minute.
pub fn draw_icon_times(r: &mut UiRaster, times: &[([f32; 4], String)], kind: IconTimes) {
    let Some(font) = r.assets.font else { return };
    let fh = r.ui.fonts[font].height.max(1) as f32;
    for (icon, t) in times {
        let w = wide(t);
        let full = r.ui.fonts[font].string_width(&w) as f32;
        let (h, foot) = match kind {
            IconTimes::Buffs => ((icon[3] * 0.36).max(8.0), icon[3] * 26.0 / 32.0),
            IconTimes::Tiny => (6.0, icon[3]),
        };
        let mut scale = h / fh;
        if kind == IconTimes::Tiny && full > 0.0 {
            scale = scale.min((icon[2] + 2.0) / full);
        }
        let tw = full * scale;
        let (x, y) = (icon[0] + icon[2] - tw - if kind == IconTimes::Tiny { 0.0 } else { 1.0 }, icon[1] + foot - fh * scale);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
            r.ui.text_scaled(font, x + dx, y + dy, scale, [0.0, 0.0, 0.0, 0.9], &w);
        }
        let color = if t.ends_with('s') { [1.0, 0.9, 0.3, 1.0] } else { [1.0; 4] };
        r.ui.text_scaled(font, x, y, scale, color, &w);
    }
}

/// Stacks drawn on icons (`BuffWnd::stacks`): each count at its icon's top
/// right, about half the icon high, gold in a heavy black outline (all eight
/// ways), so it reads apart from the time at the foot (`draw_icon_times`).
pub fn draw_icon_stacks(r: &mut UiRaster, stacks: &[([f32; 4], String)]) {
    let Some(font) = r.assets.font else { return };
    let fh = r.ui.fonts[font].height.max(1) as f32;
    for (icon, n) in stacks {
        let w = wide(n);
        let scale = (icon[3] * 0.45).max(9.0) / fh;
        let tw = r.ui.fonts[font].string_width(&w) as f32 * scale;
        let (x, y) = (icon[0] + icon[2] - tw - 2.0, icon[1] + 1.0);
        for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            r.ui.text_scaled(font, x + dx, y + dy, scale, [0.0, 0.0, 0.0, 0.9], &w);
        }
        r.ui.text_scaled(font, x, y, scale, [1.0, 0.85, 0.2, 1.0], &w);
    }
}

/// Draw a buff tooltip at its bar's position and scale, outside its measured
/// bounds. The frame clip follows the bar when moved or scaled and can cut
/// off a box above it. The box already fits `screen_rect`, so clip just
/// these quads to the display.
pub(crate) fn draw_effect_tooltip(ui: &mut UiRaster, piece: Piece, draw: impl FnOnce(&mut UiRaster, [i32; 4])) {
    let m = crate::hudlayout::begin(ui.ui, piece);
    let m = crate::hudlayout::seal(ui.ui, m);
    let screen = crate::hudlayout::screen_rect(ui.ui, &m);
    let from = ui.ui.quads.len();
    draw(ui, screen);
    for q in &mut ui.ui.quads[from..] {
        q.clip = Some(render::ui::WHOLE);
    }
    crate::hudlayout::end(ui.ui, m);
}

/// The name of a member's effect under the mouse (`Hud::member_fx_hover`), as
/// the buff window names its own (`BuffWnd::draw_info`): its name and its time
/// left (`buffwnd::time_text`; none with no end) in a box under its tiny icon
/// `cell`, over it where the screen ends first, within `screen`.
fn draw_member_fx_name(vui: &Vui, r: &mut UiRaster, cell: [f32; 4], name: &str, left_ms: u32, screen: [i32; 4]) {
    let fh = vui.font_height(r);
    let (name, left) = (wide(name), wide(&crate::buffwnd::time_text(left_ms)));
    let lw = vui.string_width(r, &left);
    let w = vui.string_width(r, &name) + lw + if lw > 0 { 36 } else { 20 };
    let h = fh + 10;
    let at = crate::buffwnd::info_at(cell, [w, h], screen);
    r.blit(icon_id("black"), 0, at, [0, 0], [w, h], 3, 0.8);
    let fp = vi::ui::FrameParam { tl: (101, 0), top: (102, 0), tr: (103, 0), right: (104, 1), br: (106, 0), bottom: (102, 2), bl: (105, 0), left: (104, 0) };
    vui.blit_frame(r, at, [w, h], &fp, 3, 1.0, true);
    vui.draw_string_ex(r, &name, at[0] + 10, at[1] + 5, [1.0, 1.0, 0.0, 1.0], true);
    vui.draw_string_ex(r, &left, at[0] + w - 10 - lw, at[1] + 5, [1.0; 4], true);
}

pub fn draw_effect_marks(ui: &mut UiRaster, marks: impl Iterator<Item=([f32;4],crate::accessibility::Effect)>) {
    use crate::ui::Layout;
    let vision = crate::accessibility::current();
    if !vision.cue(crate::accessibility::Cue::Effects) { return; }
    for (at, effect) in marks {
        crate::accessibility::effect_mark(&vision, effect, at, |[x,y,w,h],color| {
            ui.solid(3, color, [[x,y],[x+w,y],[x+w,y+h],[x,y+h]]);
        });
    }
}

/// Pieces of an effects' row drawn (the pet's, `buffwnd`'s), each at `alpha`.
pub fn draw_fx_pieces(vui: &Vui, ui: &mut UiRaster, pieces: &[FxPiece], alpha: f32) {
    for &p in pieces {
        let (id, texels) = match p.art {
            FxArt::Entry(n, size) => {
                let e = vui.entry(n);
                (vui.entry_id(&e), Some([e.uv0[0], e.uv0[1], size[0], size[1]]))
            }
            FxArt::Icon(id) => (id, None),
        };
        let Some(tex) = ui.assets.surface(id) else { continue };
        let (w, h) = ui.ui.texture_size(tex);
        let t = texels.unwrap_or([0, 0, w as i32, h as i32]).map(|v| v as f32);
        let (u0, v0, u1, v1) = (t[0] / w as f32, t[1] / h as f32, (t[0] + t[2]) / w as f32, (t[1] + t[3]) / h as f32);
        let (x0, y0, x1, y1) = (p.r[0], p.r[1], p.r[0] + p.r[2], p.r[1] + p.r[3]);
        ui.ui.push(Quad { tex, blend: 0, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv: [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], color: [1.0, 1.0, 1.0, alpha], clip: None });
        ui.glyphs.other();
    }
}

/// `ExpForLevel`.
pub fn exp_for_level(level: i32) -> u32 {
    let l = level as u32;
    if level >= 51 {
        l.wrapping_mul(l).wrapping_mul(l).wrapping_mul((l.wrapping_sub(1)).wrapping_mul(27).wrapping_add(20))
    } else {
        l.wrapping_mul(l).wrapping_mul(l).wrapping_mul((l.wrapping_sub(1)).wrapping_mul(28).wrapping_add(25))
    }
}

/// The experience bars' fills, as `OnDrawSelf` works them: the level's (the
/// experience the server sends, 0x0020 and the dump, over `ExpForLevel` of
/// the next level: go-eqoa-server's `CharXPDict`, or at 60 and at 100% to the
/// masteries the way to the next mastery point on the same scale) and how far
/// through its current fifth (a fifth whole at 5 x need / 5 and over, the
/// game's: none).
pub fn exp_gauges(level: i32, exp: i32) -> (f32, f32) {
    let need = exp_for_level(level + 1);
    let v = exp as f32 / need as f32;
    let fifth = (need / 5) as i32;
    let mut part = 0.0f32;
    if exp > 0 {
        if exp < fifth {
            part = exp as f32 / fifth as f32;
        } else {
            let mut i: i32 = 2;
            while i < 6 {
                // the EE's 32-bit products (a GM's level 100 bar passes 2^31)
                if exp < i.wrapping_mul(fifth) {
                    part = exp.wrapping_sub((i - 1).wrapping_mul(fifth)) as f32 / fifth as f32;
                    break;
                }
                i += 1;
            }
        }
    }
    (v, part.clamp(0.0, 1.0))
}

pub struct Hud {
    glow0: f32,
    glow0_on: i32,
    glow1: f32,
    glow1_on: i32,
    glow2: f32,
    glow2_on: i32,
    scroll: TextScroll,
    /// `VIGetGameOptions()->m_region`.
    pub region: i8,
    /// `DrawPatch`'s static `start`: the clock when its material was made.
    patch_start: Option<i64>,
    /// Where the player's frame, the group's bars and the pet's were drawn,
    /// as placed (out at a wide window's left, up or down a tall one), for a
    /// pointer: `Pick`.
    hits: crate::pointer::Hits,
    picks: Vec<Pick>,
    /// The raid list's first row showing, and where it lay at the last frame
    /// (`Hud::raid_wheel`).
    raid_first: usize,
    raid_panel: Option<([f32; 4], usize)>,
    /// how far the wheel steps the raid list at the last frame
    raid_more: usize,
    /// Where the DPS meter's panel lay at the last frame, how many items it
    /// showed and how far its list steps (`Hud::meter_wheel`, `meter_page`).
    meter_panel: Option<([f32; 4], usize, usize)>,
    /// The mouse's frame point while it may name a member's tiny icon (or the
    /// target box's, petition 3020) (`Hud::member_fx_hover`), and the icon it is
    /// over as last drawn: the piece it is in, its rectangle there, its name
    /// and time left.
    fx_point: Option<[f32; 2]>,
    fx_named: Option<(Piece, [f32; 4], String, u32)>,
}

/// What a pointer finds on the HUD's left side (`Hud::pick`): the player's
/// own frame, a group member's bar (its id), the pet's bar. Each is what L1's
/// cycle targets in turn. A raid list's row (its id) is targeted only when the
/// client can see that member.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Me,
    Member(u32),
    Pet,
    Raid(u32),
    /// a raid list's group (its number): its line or the room under its rows
    RaidGroup(u8),
    /// the minimap (`map::mini`): the map opened
    Minimap,
    /// the icon at the minimap's corner (`groupfinder`): the group finder opened
    GroupFinder,
    /// the quest tracker (`tracker`): the quest journal opened
    Quests,
    /// the EQOA button, one of its slots (`eqoamenu`)
    Eqoa(crate::eqoamenu::Hit),
    /// the DPS meter (`dpsmeter`): its title's view or Reset, or its rows
    Meter(crate::dpsmeter::Hit),
    /// one of One-Handed Mode's buttons
    OneHand(crate::onehand::Press),
}

/// Where `DrawGroup` starts the group's bars and `DrawTarget` the target's.
const GROUP_AT: [i32; 2] = [20, 93];
pub(crate) const TARGET_AT: [i32; 2] = [20, 348];
const TARGET_NAMEPLATE_WIDTH: i32 = 174;
/// The pet's fixed origin, its solo position: saved offsets are from it. The
/// Controller's goes down under the group by `hudlayout::stack_pet`.
const PET_AT: [i32; 2] = GROUP_AT;

// Leave room below the target's disposition icon in the Controller layout.
pub(crate) const TARGET_OF_TARGET_AT: [f32; 2] = [46.0, 422.0];
const TARGET_OF_TARGET_ART_SCALE: f32 = 0.70;
pub(crate) const TARGET_OF_TARGET_WIDTH: f32 = TARGET_NAMEPLATE_WIDTH as f32 * TARGET_OF_TARGET_ART_SCALE;

/// The target's nameplate and health gauge at a smaller natural size.
pub(crate) fn draw_target_of_target(vui: &Vui, ui: &mut UiRaster, health: Option<(&str, u8)>) {
    let (anchor, vertical) = (ui.ui.anchor, ui.ui.vertical);
    ui.ui.anchor = Anchor::Left;
    ui.ui.vertical = Vertical::Bottom;
    let mark = crate::hudlayout::begin(ui.ui, Piece::TargetOfTarget);

    // Draw the stock art within the original frame's clipping bounds, then
    // align its scaled top left with the new piece's position.
    let at = [TARGET_AT[0], TARGET_AT[1] + 25];
    let corner = ui.ui.placed(TARGET_OF_TARGET_AT);
    ui.ui.hud_scale.factor *= TARGET_OF_TARGET_ART_SCALE;
    let art_corner = ui.ui.placed(at.map(|v| v as f32));
    for axis in 0..2 {
        ui.ui.shift[axis] += corner[axis] - art_corner[axis];
    }

    let (name, hp) = health.unwrap_or(("", 0));
    let mut name = wide(name);
    // (a name, not a word of the client's: `lang`)
    let _keep = lang::keep();
    while !name.is_empty() && vui.string_width(ui, &name) > TARGET_NAMEPLATE_WIDTH - 16 {
        name.pop();
    }
    vui.blit_bar(ui, &name, [0.0, 0.0, 0.0, 1.0], at, 25, 26, TARGET_NAMEPLATE_WIDTH, 3, 1.0, 0, false);
    let gauge = [at[0] + GAUGE_IN[0], at[1] + GAUGE_IN[1]];
    draw_gauge(vui, ui, 7, 136, gauge, health.is_some(), f32::from(hp) / 255.0);
    if health.is_some() {
        let at = [gauge[0] + GAUGE[0] / 2, gauge[1] + GAUGE[1] / 2];
        draw_health_number(ui, &HealthNumber { at, text: health_text(hp) });
    }

    crate::hudlayout::end(ui.ui, mark);
    (ui.ui.anchor, ui.ui.vertical) = (anchor, vertical);
}

impl Hud {
    pub fn new() -> Self {
        Hud {
            glow0: 0.3,
            glow0_on: -1,
            glow1: 0.3,
            glow1_on: -1,
            glow2: 0.3,
            glow2_on: -1,
            scroll: TextScroll::default(),
            region: 0,
            patch_start: None,
            hits: Default::default(),
            picks: Vec::new(),
            raid_first: 0,
            raid_panel: None,
            raid_more: 0,
            meter_panel: None,
            fx_point: None,
            fx_named: None,
        }
    }

    /// The mouse at frame point `p` (none: off the window, or the HUD not
    /// there to point at): the group member's tiny icon under it named in a
    /// box at the next frame (`draw_member_fx_name`), where the server sent
    /// its name.
    pub fn member_fx_hover(&mut self, p: Option<[f32; 2]>) {
        self.fx_point = p;
    }

    /// The wheel's `lines` (up positive) over the DPS meter at frame point `p`,
    /// its list from `first`: where it goes, an item a notch, while it holds
    /// more than it shows. None when it is not there.
    pub fn meter_wheel(&self, p: [f32; 2], lines: f32, first: usize) -> Option<usize> {
        let (r, _, room) = self.meter_panel?;
        if p[0] < r[0] || p[0] > r[2] || p[1] < r[1] || p[1] > r[3] || room == 0 {
            return None;
        }
        Some((first as i64 - lines.round() as i64).clamp(0, room as i64) as usize)
    }

    /// Where a click on the DPS meter's rows takes its list from `first`: a page
    /// on, back to the top past the last (`dpsmeter::page`).
    pub fn meter_page(&self, first: usize) -> usize {
        self.meter_panel.map_or(0, |(_, shown, room)| crate::dpsmeter::page(first.min(room), shown, room))
    }

    /// The wheel's `lines` (up positive) over the raid list, at frame point `p`:
    /// a row a notch when it holds more than it shows. False when it is not there.
    pub fn raid_wheel(&mut self, p: [f32; 2], lines: f32) -> bool {
        let Some((r, room)) = self.raid_panel else { return false };
        if p[0] < r[0] || p[0] > r[2] || p[1] < r[1] || p[1] > r[3] || room == 0 {
            return false;
        }
        let notch = lines.round() as i64;
        self.raid_first = (self.raid_first as i64 - notch).clamp(0, room as i64) as usize;
        true
    }

    /// What is under frame point `p`, where the pieces were placed.
    pub fn pick(&self, p: [f32; 2]) -> Option<Pick> {
        self.hits.at(p).and_then(|i| self.picks.get(i as usize).copied())
    }

    /// The EQOA button's place, as it was last drawn.
    pub fn eqoa_button(&self) -> Option<[f32; 4]> {
        let i = self.picks.iter().position(|p| *p == Pick::Eqoa(crate::eqoamenu::Hit::Button))?;
        self.hits.rect_of(i as i32)
    }

    /// `what` drawn over frame rectangle `r`, noted where the layer places
    /// it (`Ui::placed`: to a wide window's side, up or down a tall one).
    fn note(&mut self, ui: &UiRaster, r: [i32; 4], what: Pick) {
        let (a, b) = (ui.ui.placed([r[0] as f32, r[1] as f32]), ui.ui.placed([r[2] as f32, r[3] as f32]));
        self.hits.push([a[0], a[1], b[0], b[1]].map(|v| v.round() as i32), self.picks.len() as i32);
        self.picks.push(what);
    }

    /// `UpdateGlow`: each glow brightens while its flag is up and fades to
    /// 0.3.
    fn update_glow(&mut self) {
        for (g, on) in [(&mut self.glow0, self.glow0_on), (&mut self.glow1, self.glow1_on), (&mut self.glow2, self.glow2_on)] {
            *g = if on > 0 { (*g + 0.32).min(1.0) } else { (*g - 0.105).max(0.3) };
        }
    }

    /// `OnDrawSelf`, the drawing half. In a window wider than 4:3 its pieces
    /// keep to the left side (`Anchor`; a menu over them takes them back
    /// under it, `Ui::end`), and in one narrower than 4:3 to its top (the
    /// frame, the compass, the gauges, the group's and the pet's bars) or
    /// its bottom (the target's bar: `Vertical`).
    pub fn draw(&mut self, vui: &Vui, ui: &mut UiRaster, s: &HudState) {
        self.update_glow();
        self.fx_named = None;
        ui.ui.anchor = Anchor::Left;
        ui.ui.vertical = Vertical::Top;
        self.hits.clear();
        self.picks.clear();
        // each piece where the player put it (`hudlayout`)
        let m = crate::hudlayout::begin(ui.ui, Piece::Player);
        let mut p = [10, 15];
        self.note(ui, [10, 15, 200, 80], Pick::Me);
        vui.blit(ui, 6, p);
        if s.has_self {
            self.draw_compass(ui, s.heading);
            self.draw_patch(ui, s);
        }
        p = [p[0] + 59, p[1] + 21];
        draw_gauge(vui, ui, 7, 136, p, true, s.self_hp as f32 / 255.0);
        if let Some(n) = self_number(s) {
            draw_health_number(ui, &n);
        }
        p[1] += 10;
        let v = if s.max_power == 0 { 0.0 } else { s.power as f32 / s.max_power as f32 };
        draw_gauge(vui, ui, 9, 136, p, true, v);
        p[1] += 10;
        let (v, part) = exp_gauges(s.level, s.exp);
        draw_gauge(vui, ui, 152, 151, [p[0], p[1] + 10], true, part);
        draw_gauge(vui, ui, 8, 136, p, true, v);
        crate::hudlayout::end(ui.ui, m);
        let pc = crate::settings::pc_mode();
        let m = crate::hudlayout::begin(ui.ui, Piece::Group);
        let stacked_pet_y = if s.raid.is_empty() {
            self.raid_panel = None;
            self.raid_first = 0;
            self.draw_group(vui, ui, GROUP_AT, s);
            GROUP_AT[1] + ((s.group_count - 1) * 48).max(0)
        } else {
            self.glow1_on = -1;
            // Only the Controller layout reserves room under the raid for the pet.
            let below = if pc { 0 } else {
                s.pet.as_ref().map_or(0, |p| crate::raidlist::PET_H + pet_effects_height(p.effects.len()))
            };
            let sections = crate::raidlist::sections(&s.raid, s.raid_new_group);
            let b = if sections.is_empty() {
                let fit = crate::raidlist::Fit::under(s.raid.len(), below);
                self.raid_first = self.raid_first.min(fit.more);
                for (r, id) in crate::raidlist::draw(vui, ui, GROUP_AT, &fit, &s.raid, self.raid_first) {
                    self.note(ui, r, Pick::Raid(id));
                }
                self.raid_more = fit.more;
                fit.bounds(GROUP_AT)
            } else {
                // in its groups (petition 1687): the wheel steps a group
                let fit = crate::raidlist::GroupFit::under(&sections, s.raid.len(), below, self.raid_first);
                self.raid_first = fit.first;
                for (r, hit) in crate::raidlist::draw_groups(vui, ui, GROUP_AT, &fit, &sections, &s.raid, s.raid_drop) {
                    let pick = match hit {
                        crate::raidlist::Hit::Row(id) => Pick::Raid(id),
                        crate::raidlist::Hit::Group(g) => Pick::RaidGroup(g),
                    };
                    self.note(ui, r, pick);
                }
                self.raid_more = fit.more;
                fit.bounds(GROUP_AT)
            };
            let (a, c) = (ui.ui.placed([b[0] as f32, b[1] as f32]), ui.ui.placed([b[2] as f32, b[3] as f32]));
            self.raid_panel = Some(([a[0], a[1], c[0], c[1]], self.raid_more));
            b[3] + 2
        };
        let corner = |x: i32, y: i32| ui.ui.placed([x as f32, y as f32]);
        let (a, z) = (corner(GROUP_AT[0], GROUP_AT[1]), corner(GROUP_AT[0] + 174, stacked_pet_y));
        crate::hudlayout::end(ui.ui, m);
        let down = if pc { 0 } else { stacked_pet_y - GROUP_AT[1] };
        let b = crate::hudlayout::Beyond { side: ui.ui.side(), top: ui.ui.top() };
        crate::hudlayout::stack_pet(down, [PET_AT[0], PET_AT[1], PET_AT[0] + 174, PET_AT[1] + 46], [a[0], a[1], z[0], z[1]], b);
        let m = crate::hudlayout::begin(ui.ui, Piece::Pet);
        self.draw_pet(vui, ui, PET_AT, s);
        crate::hudlayout::end(ui.ui, m);
        ui.ui.vertical = Vertical::Bottom;
        let p = [-3, 331];
        if s.chat_open {
            // the strip's left piece, left out with the strip (`ui::chat_strip`):
            // the chat box's, and moved with it
            let m = crate::hudlayout::begin(ui.ui, Piece::Chat);
            crate::ui::chat_strip(vui, ui, [p[0] + 2, p[1]], [203, 125]);
            crate::hudlayout::end(ui.ui, m);
        }
        let m = crate::hudlayout::begin(ui.ui, Piece::Target);
        self.draw_target(vui, ui, TARGET_AT, s);
        crate::hudlayout::end(ui.ui, m);
        // the minimap's place, out at a wide window's right and up a tall
        // one's top with the quick menus (`map::mini::FRAME`)
        if s.minimap {
            ui.ui.anchor = Anchor::Right;
            ui.ui.vertical = Vertical::Top;
            let m = crate::hudlayout::begin(ui.ui, Piece::Minimap);
            // all it draws (the scroll's rollers past its frame too)
            let f = crate::map::mini::drawn(crate::settings::minimap_scroll());
            self.note(ui, f, Pick::Minimap);
            // drawn on the map's own layer: noted where it lies
            let (a, b) = (ui.ui.placed([f[0] as f32, f[1] as f32]), ui.ui.placed([f[2] as f32, f[3] as f32]));
            crate::hudlayout::note(Piece::Minimap, [a[0], a[1], b[0], b[1]], ui.ui.shift);
            if let Some(icon) = s.finder {
                crate::groupfinder::draw_icon(vui, ui, icon);
                self.note(ui, crate::groupfinder::icon_rect(crate::settings::minimap_scroll()), Pick::GroupFinder);
            }
            crate::hudlayout::end(ui.ui, m);
            // The tooltip has a variable size and an automatic starting
            // position. Measure its offset from the screen's top left.
            if let Some(r) = crate::map::mini::tip_drawn() {
                crate::hudlayout::note(Piece::MapTooltip, r, [r[0] + ui.ui.side(), r[1] + ui.ui.top()]);
            }
        }
        // the DPS meter (`dpsmeter`) on the column's bottom, above the chat
        // box, in what the quest tracker's quests leave it (`dpsmeter::room`);
        // the tracker over what is left, both placed the same way. Moved off
        // the column (Move HUD), it takes none of it
        let col = crate::tracker::COLUMN;
        let b = crate::hudlayout::Beyond { side: ui.ui.side(), top: ui.ui.top() };
        let placed = |p: Piece| crate::hudlayout::layout().get(p).map_or([0.0; 2], |at| at.shift(p, b));
        let apart = |p: Piece| {
            let (a, o) = (placed(Piece::Meter), placed(p));
            (a[0] - o[0]).abs() >= (col[2] - col[0]) as f32 || (a[1] - o[1]).abs() >= (col[3] - col[1]) as f32
        };
        let meter = s.meter.as_ref().map(|m| {
            let quests = if apart(Piece::Quests) { 0 } else { crate::tracker::height(ui, &s.tracker) };
            let faction = match &s.faction {
                Some(f) if !apart(Piece::Faction) => {
                    let r = crate::factiontrack::panel(f, 0).rect;
                    r[3] - r[1] + crate::factiontrack::GAP
                }
                _ => 0,
            };
            (m, crate::dpsmeter::panel(m, crate::dpsmeter::room(m.most_rows, quests, faction, placed(Piece::Meter) != [0.0; 2] && apart(Piece::Quests))))
        });
        let under = |p: Piece| meter.as_ref().filter(|_| !apart(p)).map_or(col[3], |(_, p)| p.rect[1] - crate::dpsmeter::GAP);
        // the faction tracker (`factiontrack`) on what is left, the quest
        // tracker over it
        let faction = s.faction.as_ref().map(|f| (f, crate::factiontrack::panel(f, under(Piece::Faction))));
        let bottom = faction.as_ref().map_or_else(|| under(Piece::Quests), |(_, p)| p.rect[1] - crate::factiontrack::GAP);
        if let Some((f, p)) = &faction {
            let mark = crate::hudlayout::begin(ui.ui, Piece::Faction);
            crate::factiontrack::draw(ui, f, p);
            crate::hudlayout::end(ui.ui, mark);
        }
        let m = crate::hudlayout::begin(ui.ui, Piece::Quests);
        if let Some(r) = crate::tracker::draw(ui, &s.tracker, bottom) {
            self.note(ui, r, Pick::Quests);
        }
        crate::hudlayout::end(ui.ui, m);
        self.meter_panel = None;
        if let Some((m, p)) = meter {
            let mark = crate::hudlayout::begin(ui.ui, Piece::Meter);
            crate::dpsmeter::draw(ui, m, &p);
            self.note(ui, p.view, Pick::Meter(crate::dpsmeter::Hit::View));
            self.note(ui, p.reset, Pick::Meter(crate::dpsmeter::Hit::Reset));
            if let Some(filter) = p.merc_filter {
                self.note(ui, filter, Pick::Meter(crate::dpsmeter::Hit::HideMercs));
            }
            self.note(ui, p.rows, Pick::Meter(crate::dpsmeter::Hit::Rows));
            let (a, b) = (ui.ui.placed([p.rect[0] as f32, p.rect[1] as f32]), ui.ui.placed([p.rect[2] as f32, p.rect[3] as f32]));
            self.meter_panel = Some(([a[0], a[1], b[0], b[1]], p.shown.len(), p.room));
            crate::hudlayout::end(ui.ui, mark);
        }
        if let Some(b) = &s.eqoa {
            use crate::eqoamenu::{self, Hit};
            ui.ui.anchor = Anchor::Right;
            ui.ui.vertical = Vertical::Bottom;
            let mark = crate::hudlayout::begin(ui.ui, Piece::Settings);
            eqoamenu::draw_bar(vui, ui, b);
            let n = b.slots.len();
            self.note(ui, eqoamenu::BUTTON, Pick::Eqoa(Hit::Button));
            for i in 0..n {
                self.note(ui, eqoamenu::slot_rect(i as i32, n), Pick::Eqoa(Hit::Slot(i as u8)));
            }
            if b.carrying && b.free {
                self.note(ui, eqoamenu::slot_rect(-1, n), Pick::Eqoa(Hit::Free));
            }
            crate::hudlayout::end(ui.ui, mark);
        }
        if s.mail {
            crate::mailicon::draw(vui, ui);
        }
        if let Some(v) = &s.one_hand {
            self.draw_one_hand(vui, ui, v);
        }
        // the member's icon under the mouse named, over the rest of the HUD,
        // at the group's place (or the target box's) but not counted in it
        if let Some((piece, cell, name, left)) = self.fx_named.take() {
            let (anchor, vertical) = (ui.ui.anchor, ui.ui.vertical);
            ui.ui.anchor = Anchor::Left;
            ui.ui.vertical = if piece == Piece::Target { Vertical::Bottom } else { Vertical::Top };
            draw_effect_tooltip(ui, piece, |ui, screen| draw_member_fx_name(vui, ui, cell, &name, left, screen));
            (ui.ui.anchor, ui.ui.vertical) = (anchor, vertical);
        }
    }

    /// One of One-Handed Mode's buttons over `r` (x, y, w, h): a dark field,
    /// an edge that is thick when it is on, and its words, cut to fit.
    fn draw_hand_tile(&mut self, vui: &Vui, ui: &mut UiRaster, r: [i32; 4], t: &crate::onehand::Tile, sel: bool) {
        let [x, y, w, h] = r;
        let a = if t.ready { 1.0 } else { 0.55 };
        vui.fill_rectangle(ui, [[x, y], [x + w, y + h]], [0.04, 0.06, 0.12, 0.82]);
        let edge = if sel { [1.0, 1.0, 1.0, 1.0] } else if t.on { [0.35, 1.0, 0.95, 1.0] } else { [0.55, 0.62, 0.75, a] };
        let thick = if sel || t.on { 2 } else { 1 };
        for [ax, ay, bx, by] in [[x, y, x + w, y + thick], [x, y + h - thick, x + w, y + h], [x, y, x + thick, y + h], [x + w - thick, y, x + w, y + h]] {
            vui.fill_rectangle(ui, [[ax, ay], [bx, by]], edge);
        }
        let line = vui.font_height(ui);
        // in the language before it is parted and cut, and drawn as it is then
        let label = lang::text(&t.label);
        let fits = |ui: &mut UiRaster, s: &str| lang::plain(|| vui.string_width(ui, &wide(s))) <= w - 6;
        // whole on one line, else over two where there is room for them
        let mut lines = vec![label.to_string()];
        if h >= 2 * line && !fits(ui, &label)
            && let Some((a, b)) = label.match_indices(' ').map(|(i, _)| (&label[..i], &label[i + 1..])).min_by_key(|(a, b)| a.len().max(b.len()))
        {
            lines = vec![a.to_string(), b.to_string()];
        }
        let n = lines.len() as i32;
        for (i, l) in lines.iter().enumerate() {
            // one still too long says so
            let mut s = l.clone();
            while s.chars().count() > 1 && !fits(ui, &s) {
                s = s.trim_end_matches('.').to_string();
                s.pop();
                s = format!("{}..", s.trim_end());
                if s.len() <= 3 { break; }
            }
            let at = y + h / 2 - (n - 1) * line / 2 + i as i32 * line;
            lang::plain(|| vui.draw_centered_string_ex(ui, &wide(&s), x + w / 2, at, [1.0, 1.0, 1.0, a], 0, true));
        }
        self.note(ui, [x, y, x + w, y + h], Pick::OneHand(t.press));
    }

    /// One-Handed Mode (`onehand`): the button strip at the hand's side, and
    /// the Action Menu over the middle.
    fn draw_one_hand(&mut self, vui: &Vui, ui: &mut UiRaster, v: &crate::onehand::View) {
        use crate::onehand::{ACROSS, Cue, FOOT, Press, TILES, Tile, WAYS};
        let (anchor, vertical) = (ui.ui.anchor, ui.ui.vertical);
        let left = crate::onehand::current().layout.left();
        if !v.strip.is_empty() || v.cue.is_some() {
            ui.ui.anchor = if left { Anchor::Left } else { Anchor::Right };
            ui.ui.vertical = Vertical::Middle;
            let mark = crate::hudlayout::begin(ui.ui, Piece::OneHand);
            const W: i32 = 74;
            const H: i32 = 20;
            const GAP: i32 = 3;
            let x = if left { 8 } else { 640 - 8 - 2 * W - GAP };
            // its foot stands just over the chat box and the target at every
            // On-Screen Button Size (the piece grows about the screen's
            // middle, 224): a larger one grows up, never under the chat
            const TALL: i32 = H + 8 + 4 * (H + GAP);
            let mut y = 224 + (10300 / i32::from(crate::onehand::current().size.max(1))) - TALL;
            if let Some(cue) = v.cue {
                // beside the strip, toward the middle
                let (x, y) = (if left { x + 2 * W + GAP + 8 } else { x - 2 * W - GAP - 8 }, y + 50);
                let say = |vui: &Vui, ui: &mut UiRaster, s: &str| {
                    vui.fill_rectangle(ui, [[x, y - 50], [x + 2 * W + GAP, y - 28]], [0.0, 0.0, 0.0, 0.85]);
                    vui.draw_centered_string_ex(ui, &wide(s), x + W + GAP / 2, y - 39, [1.0, 1.0, 1.0, 1.0], 0, true);
                };
                match cue {
                    Cue::Walk => say(vui, ui, "Take a few steps"),
                    Cue::Way(asked) => {
                        say(vui, ui, &format!("Press {}", WAYS[asked]));
                        let w = (2 * W + GAP - 3 * GAP) / 4;
                        for (i, name) in ["^", "v", "<", ">"].into_iter().enumerate() {
                            let t = Tile::new(name, Press::Way(i as u8)).lit(i == asked);
                            self.draw_hand_tile(vui, ui, [x + i as i32 * (w + GAP), y - 26, w, H - 1], &t, false);
                        }
                    }
                }
            }
            if let Some((first, rest)) = v.strip.split_first() {
                self.draw_hand_tile(vui, ui, [x, y, 2 * W + GAP, H + 8], first, false);
                if v.wait > 0.0 {
                    let w = ((2 * W + GAP - 8) as f32 * v.wait) as i32;
                    vui.fill_rectangle(ui, [[x + 4, y + H + 2], [x + 4 + w, y + H + 5]], [1.0, 0.85, 0.3, 1.0]);
                }
                y += H + 8 + GAP;
                for (i, t) in rest.iter().enumerate() {
                    let (col, row) = (i as i32 % 2, i as i32 / 2);
                    self.draw_hand_tile(vui, ui, [x + col * (W + GAP), y + row * (H + GAP), W, H], t, false);
                }
            }
            crate::hudlayout::end(ui.ui, mark);
        }
        if let Some(m) = &v.menu {
            ui.ui.anchor = Anchor::Middle;
            ui.ui.vertical = Vertical::Middle;
            const W: i32 = 116;
            const H: i32 = 46;
            const GAP: i32 = 6;
            let wide_all = ACROSS as i32 * (W + GAP) - GAP;
            let (x, y) = (320 - wide_all / 2, 130);
            vui.fill_rectangle(ui, [[x - 8, y - 30], [x + wide_all + 8, y + 3 * (H + GAP) + 2]], [0.0, 0.0, 0.0, 0.7]);
            lang::plain(|| vui.draw_centered_string_ex(ui, &wide(&m.title), 320, y - 14, [1.0, 1.0, 1.0, 1.0], 0, true));
            for (i, t) in m.tiles.iter().enumerate() {
                let r = [x + (i % ACROSS) as i32 * (W + GAP), y + (i / ACROSS) as i32 * (H + GAP), W, H];
                match t {
                    Some(t) => self.draw_hand_tile(vui, ui, r, t, m.sel == i),
                    None => self.draw_hand_tile(vui, ui, r, &Tile::new("", Press::Way(0)).ready(false), m.sel == i),
                }
            }
            let w = (wide_all - 2 * GAP) / 3;
            for (i, (name, press)) in FOOT.iter().enumerate() {
                self.draw_hand_tile(vui, ui, [x + i as i32 * (w + GAP), y + 2 * (H + GAP), w, H], &Tile::new(*name, *press), m.sel == TILES + i);
            }
        }
        (ui.ui.anchor, ui.ui.vertical) = (anchor, vertical);
    }

    /// `DrawGroup`: a bar for each other active member, 48 apart: its name,
    /// its health when known and two status icons; the target's glows.
    fn draw_group(&mut self, vui: &Vui, ui: &mut UiRaster, at: [i32; 2], s: &HudState) {
        let mut p = at;
        let mut glowing = false;
        for m in &s.group {
            let start = p;
            self.note(ui, [p[0], p[1], p[0] + 174, p[1] + 46], Pick::Member(m.id));
            let glow = if m.is_target { self.glow1 } else { 0.3 };
            glowing |= m.is_target;
            vui.blit_bar(ui, &[], [0.0; 4], p, 25, 26, 174, 3, glow, 0, true);
            let mut w = vi::ui::Window::default();
            w.init(vui, ui, [p[0] + 87, p[1] + 12], 160, 1, 0);
            w.open(true);
            lang::plain(|| w.text_box(vui, ui, &wide(&m.name), 0, 0, 160, 1, [0.0, 0.0, 0.0, glow], 10));
            if m.marks != 0 {
                crate::raidlist::draw_marks(ui, p[0] + 168, p[1] + 5, m.marks);
            }
            if let Some(v) = m.power {
                draw_gauge(vui, ui, 9, 136, power_at(start), m.is_target, v as f32 / 255.0);
            }
            if !m.effects.is_empty() {
                let status = m.hp.map_or(0, |(_, f4, f8)| f4 as usize + f8 as usize);
                let pieces = draw_member_effects(vui, ui, start, status, &m.effects, crate::settings::buff_timers());
                // the icon under the mouse, where placed, if the server named it
                if let Some(f) = self.fx_point {
                    let ui = &*ui;
                    if let Some((r, name, left)) = member_fx_at(&pieces, &m.effects, f, |q| ui.ui.placed(q)) {
                        self.fx_named = Some((Piece::Group, r, name, left));
                    }
                }
            }
            if let Some((hp, f4, f8)) = m.hp {
                p = [p[0] + GAUGE_IN[0], p[1] + GAUGE_IN[1]];
                draw_gauge(vui, ui, 7, 136, p, m.is_target, hp as f32 / 255.0);
                p = [p[0] + 65, p[1] + 2];
                if f4 {
                    vui.blit_ex(ui, 118, [p[0], p[1] - 2], 3, glow, 0);
                    p[0] += 25;
                }
                if f8 {
                    vui.blit_ex(ui, 119, p, 3, glow, 0);
                }
            }
            p = [start[0], start[1] + 48];
        }
        for n in group_numbers(at, &s.group) {
            draw_health_number(ui, &n);
        }
        self.glow1_on = if glowing { 1 } else { -1 };
    }

    /// `DrawPet`: the bar, glowing while the pet is the target, its name,
    /// and for a creature its health and two status icons; and the client's
    /// own row of its effects under them (`pet_effects_pieces`), a pointer on
    /// which finds the pet as on its bar.
    fn draw_pet(&mut self, vui: &Vui, ui: &mut UiRaster, at: [i32; 2], s: &HudState) {
        let Some(pet) = &s.pet else {
            self.glow2_on = -1;
            self.glow2 = 0.3;
            return;
        };
        let mut p = at;
        let fx = &pet.effects[..pet.effects.len().min(PET_FX_MOST)];
        let bottom = if fx.is_empty() { 46 } else { PET_FX_AT[1] + pet_effects_height(fx.len()) };
        self.note(ui, [p[0], p[1], p[0] + 174, p[1] + bottom], Pick::Pet);
        self.glow2_on = if pet.is_target { 1 } else { -1 };
        let g = self.glow2;
        vui.blit_bar(ui, &[], [0.0; 4], p, 25, 26, 174, 3, g, 0, true);
        let mut w = vi::ui::Window::default();
        w.init(vui, ui, [p[0] + 87, p[1] + 12], 160, 1, 0);
        w.open(true);
        lang::plain(|| w.text_box(vui, ui, &wide(&pet.name), 0, 0, 160, 1, [0.0, 0.0, 0.0, g], 10));
        draw_pet_effects(vui, ui, p, fx);
        if let Some(v) = pet.power {
            draw_gauge(vui, ui, 9, 136, power_at(p), pet.is_target, v as f32 / 255.0);
        }
        let Some((hp, f4, f8)) = pet.creature else { return };
        let number = pet_number(p, pet);
        p = [p[0] + GAUGE_IN[0], p[1] + GAUGE_IN[1]];
        draw_gauge(vui, ui, 7, 136, p, pet.is_target, hp as f32 / 255.0);
        if let Some(n) = number {
            draw_health_number(ui, &n);
        }
        p = [p[0] + 65, p[1] + 2];
        if f4 {
            vui.blit_ex(ui, 118, [p[0], p[1] - 2], 3, g, 0);
            p[0] += 25;
        }
        if f8 {
            vui.blit_ex(ui, 119, p, 3, g, 0);
        }
    }

    /// `DrawTarget`: "Target", the bar with the name scrolling in it, the
    /// health gauge, the disposition icon.
    fn draw_target(&mut self, vui: &Vui, ui: &mut UiRaster, at: [i32; 2], s: &HudState) {
        let mut p = at;
        let has = s.target_name.is_some();
        self.glow0_on = if has { 1 } else { -1 };
        let name = wide(s.target_name.as_deref().unwrap_or(""));
        let vision = crate::accessibility::current();
        // A con prefix in the scrolling name would vanish on long names.
        // Keep the band stationary and leave room for the server's level.
        let con = vision.con_label(s.target_con.filter(|_| has));
        if let Some(label) = con {
            let target = vui.words.get(408, vui.language);
            let mut title = wide(&format!("{target} [{}]", lang::text(label)));
            if let Some(level) = s.target_level {
                let level = wide(&target_level_text(vui.words.get(503, vui.language), level));
                let available = TARGET_NAMEPLATE_WIDTH - vui.string_width(ui, &level) - 4;
                if vui.string_width(ui, &title) > available {
                    title = wide(&format!("[{}]", lang::text(label)));
                    if vui.string_width(ui, &title) > available { title = wide(label); }
                }
            }
            if vision.contrast {
                let h = vui.font_height(ui);
                vui.fill_rectangle(ui, [p, [p[0]+TARGET_NAMEPLATE_WIDTH,p[1]+h]], [0.0,0.0,0.0,1.0]);
            }
            vui.draw_string_ex(ui, &title, p[0], p[1], [1.0, 1.0, 1.0, self.glow0], true);
        } else {
            vui.draw_word_ex(ui, 408, p[0], p[1], [1.0, 1.0, 1.0, self.glow0], true);
        }
        // a server's: the level, "Level" (word 503) and the number, ending
        // where the bar under it ends (Live petition 5130)
        if let (Some(level), true) = (s.target_level, has) {
            let text = wide(&target_level_text(vui.words.get(503, vui.language), level));
            let x = p[0] + TARGET_NAMEPLATE_WIDTH - vui.string_width(ui, &text);
            vui.draw_string_ex(ui, &text, x, p[1], [1.0, 1.0, 1.0, self.glow0], true);
        }
        p[1] += 25;
        vui.blit_bar(ui, &[], [0.0; 4], p, 25, 26, TARGET_NAMEPLATE_WIDTH, 3, self.glow0, 0, true);
        self.scroll.init(vui, ui, [p[0] + TARGET_NAMEPLATE_WIDTH / 2, p[1] + 12], 160, 0, 1);
        self.scroll.window.open(true);
        if name.is_empty() {
            self.scroll.reset();
        }
        lang::plain(|| self.scroll.text_scroll(vui, ui, &name, [0.0, 0.0, 0.0, self.glow0], 8));
        p = [p[0] + GAUGE_IN[0], p[1] + GAUGE_IN[1]];
        draw_gauge(vui, ui, 7, 136, p, has, s.target_hp as f32 / 255.0);
        if let Some(n) = target_number(at, s) {
            draw_health_number(ui, &n);
        }
        p = [p[0] + 65, p[1] + 2];
        if let (Some(d), true) = (s.target_info, has) {
            let icon = match d {
                0 | 1 => 115,
                4..=6 => 117,
                _ => 116,
            };
            vui.blit_ex(ui, icon, p, 3, self.glow0, 0);
            p[0] += 25;
        }
        if s.self_targeted_flag {
            vui.blit_ex(ui, 211, p, 3, self.glow0, 0);
        }
        if let Some(icon) = sacrifice_piece(at, s) {
            let count = s.sacrifice_stacks;
            ui.blit(icon_id("black"), 0, [icon.r[0] as i32, icon.r[1] as i32], [0, 0], [21, 21], 3, MEMBER_FX_SHADE);
            draw_fx_pieces(vui, ui, &[icon], 1.0);
            draw_icon_stacks(ui, &[(icon.r, count.to_string())]);
            if let Some(f) = self.fx_point {
                let fx = MemberFx { icon: SACRIFICE_ICON, name: format!("Sacrifice ({count}/15)"), left_ms: net::buffs::NO_END };
                if let Some((r, name, left)) = member_fx_at(&[icon], &[fx], f, |q| ui.ui.placed(q)) {
                    self.fx_named = Some((Piece::Target, r, name, left));
                }
            }
        }
        // Debuff Icons (petition 3020): the player's effects on the target
        // beside its con, as a member's bar carries its tiny icons
        let pieces = target_effects_pieces(at, s);
        if !pieces.is_empty() {
            draw_tiny_pieces(vui, ui, &pieces, &s.target_effects, crate::settings::buff_timers(), crate::accessibility::Effect::Debuff);
            if let Some(f) = self.fx_point {
                let ui = &*ui;
                if let Some((r, name, left)) = member_fx_at(&pieces, &s.target_effects, f, |q| ui.ui.placed(q)) {
                    self.fx_named = Some((Piece::Target, r, name, left));
                }
            }
        }
    }

    /// `DrawCompass`: a 44-pixel quad of "sheet1" turned by the heading
    /// about (39, 54); the rose's window in the sheet is the region's.
    fn draw_compass(&self, ui: &mut UiRaster, yaw: f32) {
        let Some(tex) = ui.assets.surface(icon_id("sheet1")) else { return };
        let a = yaw + std::f32::consts::PI;
        let (sn, cs) = (a.sin(), a.cos());
        let at = |x: f32, y: f32| [x * cs - y * sn + 39.0, x * sn + y * cs + 54.0];
        let out = [at(-22.0, 22.0), at(-22.0, -22.0), at(22.0, 22.0), at(22.0, -22.0)];
        let (u0, v0, u1, v1) = match self.region {
            2 => (0.775_390_6, 0.861_328_1, 0.859_375, 0.945_312_5),
            3 => (0.863_281_25, 0.861_328_1, 0.947_265_6, 0.945_312_5),
            _ => (0.046_875, 0.474_609_4, 0.130_859_4, 0.558_593_75),
        };
        // The strip's four vertices (0 1 2 3) as a fan: 0 1 3 2.
        ui.ui.push(Quad {
            tex,
            blend: 0,
            pos: [out[0], out[1], out[3], out[2]],
            uv: [[u0, v1], [u0, v0], [u1, v0], [u1, v1]],
            color: [1.0; 4],
            clip: None,
        });
    }
}

impl Hud {
    /// `DrawPatch`: each other member within 2000 of the camera as a 10x10
    /// patch of "Patch_Art" (ADDART.CSF, 16x16, texels 3 to 13) 27 pixels
    /// out from (39, 55) at its bearing from the camera's heading, in its
    /// index's colour (1 green, 2 blue, 3 cyan, the rest yellow); the
    /// target's is off for the last 150 ms of every 1.5 s, counted from the
    /// first call with the art.
    fn draw_patch(&mut self, ui: &mut UiRaster, s: &HudState) {
        let Some(tex) = ui.assets.surface(icon_id("Patch_Art")) else { return };
        let start = *self.patch_start.get_or_insert(s.time_ms);
        let phase = (s.time_ms - start) % 1500;
        let (uv, size, tex_size) = ([3.0f32, 3.0], [10, 10], 16.0f32);
        let mut patch = |p: [f32; 2], color: [f32; 4]| {
            let (hx, hy) = ((size[0] >> 1) as f32, (size[1] >> 1) as f32);
            let (u0, v0) = (uv[0] / tex_size, uv[1] / tex_size);
            let (u1, v1) = ((uv[0] + size[0] as f32) / tex_size, (uv[1] + size[1] as f32) / tex_size);
            ui.ui.push(Quad {
                tex,
                blend: 0,
                pos: [[p[0] - hx, p[1] - hy], [p[0] + hx, p[1] - hy], [p[0] + hx, p[1] + hy], [p[0] - hx, p[1] + hy]],
                uv: [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
                color,
                clip: None,
            });
        };
        for m in &s.patches {
            if Some(m.id) == s.self_id || (phase > 1350 && s.target == m.id) {
                continue;
            }
            let Some(at) = m.pos else { continue };
            let d = [at[0] - s.camera[0], at[1] - s.camera[1], at[2] - s.camera[2]];
            let Some(p) = patch_point(s.heading, d) else { continue };
            let color = match m.index {
                1 => [0.0, 1.0, 0.0, 1.0],
                2 => [0.0, 0.0, 1.0, 1.0],
                3 => [0.0, 1.0, 1.0, 1.0],
                _ => [1.0, 1.0, 0.0, 1.0],
            };
            patch(p, color);
        }
        // the map's waypoints (the client's own, `map::Map::click`), at any
        // distance: the group's in its orange, the player's own in magenta
        // over it (`waypoint_point`)
        for (w, color) in [(s.group_waypoint, crate::map::group_waypoint::COLOR), (s.waypoint, crate::map::WAYPOINT)] {
            if let Some(w) = w {
                patch(waypoint_point(s.heading, s.camera, w), color);
            }
        }
        // the live client's duel, last (eqoa-live-1500's DrawPatch, 0x0135E124):
        // the duel's centre in orange, at any distance
        if let Some(c) = s.duel {
            let d = [c[0] - s.camera[0], c[1] - s.camera[1], c[2] - s.camera[2]];
            patch(bearing_point(s.heading, d), crate::duel::ORANGE);
        }
    }
}

/// The target box's level: "Level" (WORDS.TXT 503, the game's own word, as
/// `DrawTargetInfo` writes a pet's) and the number.
fn target_level_text(word: &str, level: i32) -> String {
    format!("{word} {level}")
}

/// Where `DrawPatch` puts a member `d` from the camera, whose heading is
/// `yaw`: 27 pixels out from (39, 55) at its bearing (ahead is up); none
/// past 2000. (The game's two wraps, the first testing the heading as read,
/// move the angle by whole turns.)
fn patch_point(yaw: f32, d: [f32; 3]) -> Option<[f32; 2]> {
    if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > 2000.0 {
        return None;
    }
    Some(bearing_point(yaw, d))
}

/// Where the map's waypoint `w` (x, z) goes on the compass seen from the
/// camera at `camera` turned to `yaw`: `DrawPatch`'s rim at its bearing,
/// however far it is (the client's own: a member past 2000 has no patch).
fn waypoint_point(yaw: f32, camera: [f32; 3], w: [f32; 2]) -> [f32; 2] {
    bearing_point(yaw, [w[0] - camera[0], 0.0, w[1] - camera[2]])
}

/// `patch_point` at any distance (the live client's duel patch measures
/// none, nor does the map's waypoint).
fn bearing_point(yaw: f32, d: [f32; 3]) -> [f32; 2] {
    use std::f32::consts::PI;
    let (center, radius) = ([39.0f32, 55.0], 27.0f32);
    // HPR with y zeroed
    let h = d[0].atan2(d[2]);
    let mut x = h;
    if h - yaw > PI {
        x -= 2.0 * PI;
    }
    if x - yaw < -PI {
        x += 2.0 * PI;
    }
    x -= yaw;
    [center[0] - x.sin() * radius, center[1] - x.cos() * radius]
}

/// `DrawGauge`: the frame (`frame`'s art), then `bar`'s art cut to `v` of
/// its width, inset 3,1 for the experience bar (152) and 2,2 otherwise;
/// dimmed to 0.3 unless lit.
pub fn draw_gauge(vui: &Vui, ui: &mut dyn Raster, bar: i32, frame: i32, at: [i32; 2], lit: bool, v: f32) {
    let fill = vui.entry(bar);
    let bx = vui.entry(frame);
    let alpha = if lit { 1.0 } else { 0.3 };
    vui.blit_ex(ui, bx.x00, at, 3, alpha, 0);
    let inset = if bar == 152 { [3, 1] } else { [2, 2] };
    let at = [at[0] + inset[0], at[1] + inset[1]];
    let size = [(fill.uv1[0] as f32 * v) as i32, -1];
    if matches!(bar, 7 | 9) {
        use crate::accessibility::{Cue, Ink};
        let vision = crate::accessibility::current();
        let [x,y] = at;
        let [w,h] = fill.uv1;
        if let Some(color) = vision.color(if bar == 7 { Ink::Health } else { Ink::Power }) {
            vui.fill_rectangle(ui, [at, [x+w, y+h]], [0.025, 0.035, 0.055, 1.0]);
            let width = size[0].clamp(0,w);
            if width > 0 {
                vui.fill_rectangle(ui, [at, [x+width, y+h]], color);
            }
        } else {
            vui.blit_ex_size(ui, fill.x00, at, size, 3, alpha, 0);
        }
        // Power carries three divisions. Health carries a number where allowed.
        if bar == 9 && vision.cue(Cue::Meters) {
            for i in 1..4 {
                let t = x + i*w/4;
                vui.fill_rectangle(ui, [[t,y], [t+1,y+h]], [0.0,0.0,0.0,1.0]);
                vui.fill_rectangle(ui, [[t+1,y], [t+2,y+2]], [1.0;4]);
            }
        }
        return;
    }
    vui.blit_ex_size(ui, fill.x00, at, size, 3, alpha, 0);
}

#[cfg(test)]
mod tests {
    /// The experience bars against the server's tables (go-eqoa-server's
    /// `CharXPDict`, CLIENT's `ExpForLevel`): level 1 to 2 takes 424, 50 to
    /// 51 181,731,870 (the upper branch from 51), 60's bar is drawn over
    /// 372,248,840; a level just begun is empty, one point short of the next
    /// all but full, half way half; the fifths' bar restarts at each fifth and
    /// is empty past the last whole one (the game's: 424 / 5 = 84, 420..423).
    #[test]
    fn the_experience_bars_are_the_levels_share() {
        use super::{exp_for_level, exp_gauges};
        assert_eq!((exp_for_level(2), exp_for_level(51), exp_for_level(61)), (424, 181_731_870, 372_248_840));
        assert_eq!(exp_for_level(50), 174_625_000, "49 to 50, the lower branch");
        assert_eq!(exp_gauges(1, 0), (0.0, 0.0));
        let (v, part) = exp_gauges(1, 423);
        assert!(v < 1.0 && v > 0.99 && part == 0.0, "{v} {part}");
        let (v, part) = exp_gauges(30, 25_769_215 / 2);
        assert!((v - 0.5).abs() < 1e-6 && (part - 0.5).abs() < 1e-3, "{v} {part}");
        let fifth = 25_769_215 / 5;
        assert_eq!(exp_gauges(30, fifth).1, 0.0, "a fifth just made: its bar starts again");
        assert!((exp_gauges(30, fifth + fifth / 2).1 - 0.5).abs() < 1e-3);
        assert_eq!(exp_gauges(1, 84), (84.0 / 424.0, 0.0));
        let (v, _) = exp_gauges(60, 186_124_420);
        assert!((v - 0.5).abs() < 1e-6, "60's bar, half way to the next mastery point: {v}");
        let (v, part) = exp_gauges(100, i32::MAX);
        assert!(v.is_finite() && v > 0.0 && (0.0..=1.0).contains(&part), "a GM's level 100: {v} {part}");
    }

    use super::{FxArt, FxPiece, GROUP_AT, Hud, HudState, MemberState, PetState, Pick, bearing_point, member_effects_pieces, patch_point, pet_effects_height, pet_effects_pieces, power_at, waypoint_point};

    /// Power Bars: a member's (or the pet's) power under its health gauge (25
    /// down, its frame 10 high), inside its 46-high bar and above the pet's
    /// effects' row (48 down); the next member's bar 48 on.
    #[test]
    fn a_power_bar_sits_under_the_health_it_goes_with() {
        let at = [20, 93];
        let health = [at[0] + 10, at[1] + 25];
        let p = power_at(at);
        assert_eq!(p, [health[0], health[1] + 10], "under the health, its left edge");
        assert!(p[1] + 10 <= at[1] + 46, "inside the bar");
        assert!(p[1] + 10 <= at[1] + super::PET_FX_AT[1], "clear of the pet's effects");
        assert!(p[1] + 10 <= at[1] + 48, "clear of the next member's bar");
    }

    /// A bar's health as a percentage (Live petition 5393): the nearest whole
    /// one, but a living bar never 0% and a hurt one never 100%.
    #[test]
    fn health_is_a_percentage_of_255() {
        use super::{health_percent, health_text};
        let got: Vec<u8> = [0u8, 1, 2, 3, 127, 128, 200, 230, 253, 254, 255].iter().map(|&hp| health_percent(hp)).collect();
        assert_eq!(got, [0, 1, 1, 1, 50, 50, 78, 90, 99, 99, 100]);
        assert_eq!((health_text(128), health_text(255), health_text(0)), ("50%".to_string(), "100%".to_string(), "0%".to_string()));
        for hp in 1..255u8 {
            assert!((1..=99).contains(&health_percent(hp)), "{hp}: living and hurt");
        }
    }

    /// Group Effects (jibrish, 2026-11-22: "add very small / tiny icon versions
    /// for the buffs group members have"): a member's icons tiny in its bar's
    /// room right of its gauges, in their order, nine to a row in two rows
    /// level with the health and power gauges, a pixel apart, all inside the
    /// bar's 174 by 46; its status icons push them right, fewer to a row; what
    /// does not fit is left out. The control: none, nothing.
    #[test]
    fn a_members_effects_sit_tiny_beside_its_gauges() {
        let at = GROUP_AT;
        let icons: Vec<u32> = (1..=16).collect();
        let p = member_effects_pieces(at, 0, &icons);
        assert_eq!(p.len(), 16, "the server's most, nine and seven");
        assert_eq!((p[0].art, p[0].r), (FxArt::Icon(1), [(at[0] + 76) as f32, (at[1] + 25) as f32, 10.0, 10.0]), "right of the gauges' frames (10 + 60), level with the health");
        assert_eq!((p[15].art, p[8].r[1]), (FxArt::Icon(16), p[0].r[1]), "in their order, nine to the first row");
        assert_eq!((p[9].r[0], p[9].r[1]), (p[0].r[0], p[0].r[1] + 11.0), "the tenth under the first, level with the power");
        assert_eq!(p[1].r[0] - (p[0].r[0] + p[0].r[2]), 1.0, "a pixel between two");
        for q in &p {
            let inside = q.r[0] >= (at[0] + 75) as f32 && q.r[0] + q.r[2] <= (at[0] + 174) as f32 && q.r[1] >= (at[1] + 25) as f32 && q.r[1] + q.r[3] <= (at[1] + 46) as f32;
            assert!(inside, "inside the bar, right of the gauges: {:?}", q.r);
        }
        let one = member_effects_pieces(at, 1, &icons);
        assert_eq!((one[0].r[0], one.len()), ((at[0] + 101) as f32, 12), "past one status icon: six to a row");
        let two = member_effects_pieces(at, 2, &icons);
        assert_eq!((two[0].r[0], two.len()), ((at[0] + 126) as f32, 8), "past both: four to a row, the rest left out");
        assert_eq!(member_effects_pieces(at, 0, &(1..=30).collect::<Vec<u32>>()).len(), 18, "two rows of nine at most");
        assert!(member_effects_pieces(at, 0, &[]).is_empty(), "the control: none, nothing");
    }

    /// Debuff Icons in the target box (Heirloom petition 3020: "It should be
    /// moved to their target/con area to align with the group buffs"): the
    /// target's effects sit on its bar (25 under "Target") as a member's tiny
    /// icons sit on its bar, the same size, rows and room: right of the health
    /// gauge, pushed past the con (and the self-target flag) when shown, inside
    /// the bar's 174 by 46. The control: no creature targeted, none.
    #[test]
    fn the_targets_debuffs_sit_beside_its_con_as_a_members_icons() {
        use super::{MemberFx, TARGET_AT, target_effects_pieces};
        let fx: Vec<MemberFx> = (1..=16).map(|i| MemberFx { icon: i, name: format!("Debuff {i}"), left_ms: 30_000 }).collect();
        let icons: Vec<u32> = fx.iter().map(|e| e.icon).collect();
        let bar = [TARGET_AT[0], TARGET_AT[1] + 25];
        let s = HudState { target_name: Some("a gnoll".into()), target_effects: fx.clone(), ..Default::default() };
        let p = target_effects_pieces(TARGET_AT, &s);
        assert_eq!(p, member_effects_pieces(bar, 0, &icons), "a member's layout on the target's bar");
        assert_eq!(p[0].r, [(bar[0] + 76) as f32, (bar[1] + 25) as f32, 10.0, 10.0], "right of the gauge, level with it, the group's size");
        for q in &p {
            assert!(q.r[0] + q.r[2] <= (bar[0] + 174) as f32 && q.r[1] + q.r[3] <= (bar[1] + 46) as f32, "inside the bar: {:?}", q.r);
        }
        let con = HudState { target_info: Some(2), ..s.clone() };
        let p = target_effects_pieces(TARGET_AT, &con);
        assert_eq!((p[0].r[0], p.len()), ((bar[0] + 101) as f32, 12), "past the con (115-117, 25 on)");
        let both = HudState { self_targeted_flag: true, ..con.clone() };
        assert_eq!(target_effects_pieces(TARGET_AT, &both)[0].r[0], (bar[0] + 126) as f32, "and past the self-target flag");
        assert!(target_effects_pieces(TARGET_AT, &HudState { target_name: None, ..con }).is_empty(), "the control: no creature targeted");
    }

    #[test]
    fn sacrifice_stacks_have_their_own_slot_even_without_personal_debuffs() {
        use super::{MemberFx, TARGET_AT, sacrifice_piece, target_effects_pieces};
        let mut s = HudState { target_name: Some("The Named King".into()), target_info: Some(2), ..Default::default() };
        assert!(sacrifice_piece(TARGET_AT, &s).is_none());
        s.sacrifice_stacks = 1;
        let icon = sacrifice_piece(TARGET_AT, &s).unwrap();
        assert_eq!(icon.art, FxArt::Icon(0xF343_993F));
        assert_eq!(icon.r, [(TARGET_AT[0] + 101) as f32, (TARGET_AT[1] + 50) as f32, 21.0, 21.0]);
        s.sacrifice_stacks = 15;
        s.target_effects = vec![MemberFx { icon: 1, name: "Slow".into(), left_ms: 9_000 }; 12];
        assert_eq!(sacrifice_piece(TARGET_AT, &s), Some(icon));
        let pieces = target_effects_pieces(TARGET_AT, &s);
        assert_eq!(pieces.len(), 12, "no personal debuffs lost to the stack count");
        assert!(pieces.iter().all(|p| p.r[0] >= icon.r[0] + icon.r[2] && p.r[0] + p.r[2] <= (TARGET_AT[0] + 174) as f32));
        s.target_name = None;
        assert!(sacrifice_piece(TARGET_AT, &s).is_none());
    }

    /// Group Effects' names and times (Heirloom petition 2962): each tiny icon
    /// carries its time left as the buff window's icons do (`short_time`), none
    /// for an effect with no end; the mouse over an icon, where the piece was
    /// placed (here moved and scaled twice), finds its name and time, and
    /// between two icons, off them, or on one with no name (a server sending
    /// icons alone: the control) finds none.
    #[test]
    fn a_members_tiny_icons_carry_times_and_names() {
        use super::{MemberFx, member_fx_at, member_fx_times};
        use net::buffs::NO_END;
        let at = GROUP_AT;
        let fx = vec![
            MemberFx { icon: 1, name: "Courage".into(), left_ms: 44_100 },
            MemberFx { icon: 2, name: "Breeze".into(), left_ms: 12 * 60_000 },
            MemberFx { icon: 3, name: "Marked".into(), left_ms: NO_END },
            MemberFx { icon: 4, name: String::new(), left_ms: NO_END },
        ];
        let p = member_effects_pieces(at, 0, &fx.iter().map(|e| e.icon).collect::<Vec<_>>());
        let t = member_fx_times(&p, &fx);
        assert_eq!(t, [(p[0].r, "45s".to_string()), (p[1].r, "12m".to_string())], "the times on their icons, none with no end");
        let placed = |q: [f32; 2]| [q[0] * 2.0 + 100.0, q[1] * 2.0 + 50.0];
        let centre = |r: [f32; 4]| placed([r[0] + r[2] / 2.0, r[1] + r[3] / 2.0]);
        assert_eq!(member_fx_at(&p, &fx, centre(p[1].r), placed), Some((p[1].r, "Breeze".to_string(), 12 * 60_000)), "the second icon named");
        assert_eq!(member_fx_at(&p, &fx, centre(p[2].r), placed).map(|n| n.1), Some("Marked".to_string()), "no end, still named");
        assert_eq!(member_fx_at(&p, &fx, [p[0].r[0] + p[0].r[2] / 2.0, p[0].r[1] + p[0].r[3] / 2.0], placed), None, "unplaced, the frame point is elsewhere");
        let gap = placed([p[0].r[0] + p[0].r[2] + 0.5, p[0].r[1] + 2.0]);
        assert_eq!(member_fx_at(&p, &fx, gap, placed), None, "between two icons");
        assert_eq!(member_fx_at(&p, &fx, centre(p[3].r), placed), None, "the control: no name sent, nothing to show");
    }

    /// Health Numbers (Live petition 5393, Spoony: "add the option to overlay
    /// health as a number, or percentage, over party bars. Including pets."):
    /// with it on, each group member whose health is known, a creature pet, the
    /// target and the player get their percentage centred on their health
    /// gauge (60 by 10, 10 in and 25 down their bar), inside the gauge's frame
    /// and so clear of the name over it and the power under it; a member whose
    /// health is not known, a pet with no gauge and no target get none. The
    /// control: with it off (the default) there are none at all.
    #[test]
    fn health_numbers_sit_on_the_gauges_only_when_on() {
        use super::{GROUP_AT, HealthNumber, NUMBER_H, PLAYER_GAUGE, TARGET_AT, group_numbers, pet_number, self_number, target_number};
        use crate::settings::{ClientOptions, set_client};
        let member = |id: u32, hp: Option<u8>| MemberState { id, name: format!("m{id}"), hp: hp.map(|h| (h, false, false)), ..Default::default() };
        let group = vec![member(1, Some(128)), member(2, None), member(3, Some(255))];
        let pet = PetState { name: "Swarming Death".into(), creature: Some((1, false, false)), ..Default::default() };
        let s = HudState { has_self: true, self_hp: 200, target_name: Some("a rat".into()), target_hp: 230, ..Default::default() };
        let pet_at = [20, 141];
        let all = |s: &HudState| (group_numbers(GROUP_AT, &group), pet_number(pet_at, &pet), target_number(TARGET_AT, s), self_number(s));
        set_client(ClientOptions::default());
        assert!(!ClientOptions::default().health_numbers);
        assert_eq!(all(&s), (Vec::new(), None, None, None), "the control: off, none drawn");
        set_client(ClientOptions { health_numbers: true, ..Default::default() });
        let n = |at: [i32; 2], text: &str| HealthNumber { at, text: text.into() };
        let (group_got, pet_got, target_got, self_got) = all(&s);
        assert_eq!(group_got, vec![n([60, 123], "50%"), n([60, 219], "100%")], "the first and third members; the second's health is not known");
        assert_eq!(pet_got, Some(n([60, 171], "1%")), "the pet's");
        assert_eq!(target_got, Some(n([60, 403], "90%")), "the target's");
        assert_eq!(self_got, Some(n([99, 41], "78%")), "the player's own");
        assert_eq!(PLAYER_GAUGE, [10 + 59, 15 + 21], "where `draw` puts the player's gauge");
        // each over its gauge, inside the frame: (bar top + 25) .. (+ 35)
        for (num, bar_top) in [(&group_got[0], 93), (&group_got[1], 93 + 96), (pet_got.as_ref().unwrap(), 141), (target_got.as_ref().unwrap(), 348 + 25)] {
            let (top, bottom) = (num.at[1] as f32 - NUMBER_H / 2.0, num.at[1] as f32 + NUMBER_H / 2.0);
            assert!(top >= (bar_top + 25) as f32 && bottom <= (bar_top + 35) as f32, "{num:?} off its gauge");
        }
        assert_eq!(pet_number(pet_at, &PetState { creature: None, ..pet.clone() }), None, "a pet with no gauge");
        assert_eq!(target_number(TARGET_AT, &HudState { target_name: None, ..s.clone() }), None, "no target");
        assert_eq!(self_number(&HudState { has_self: false, ..s.clone() }), None, "no player's entity");
        set_client(ClientOptions::default());
    }

    /// A Vui whose atlas has the player's effects strip's art at the disc's
    /// sizes (SUPPORT's: the cell 157 32x32, the caps 159 5x34 and 160 3x34).
    fn strip_vui() -> crate::ui::Vui {
        let mut atlas = vec![vi::ui::UiTexEntry::default(); 161];
        atlas[157].uv1 = [32, 32];
        atlas[159].uv1 = [5, 34];
        atlas[160].uv1 = [3, 34];
        crate::ui::Vui::new(Default::default(), Default::default(), atlas)
    }

    /// The pet's effects' row: the player's own strip at half its size (the
    /// caps, a cell per effect, the last 3 narrower, each icon 3 in and 6 down
    /// in it, all halved), from the gauge's left 48 under the bar's top, under
    /// the gauge (to 35) and the status icons (to 48) and within the bar's 174;
    /// nine to a row, a second row 20 under the first, sixteen at most. The
    /// control: no effects, no pieces and no height.
    #[test]
    fn the_pets_effects_sit_in_a_row_under_its_bar() {
        let vui = strip_vui();
        let at = [20, 141];
        assert!(pet_effects_pieces(&vui, at, &[]).is_empty(), "the control: none");
        assert_eq!(pet_effects_height(0), 0);
        let got = pet_effects_pieces(&vui, at, &[7, 8, 9]);
        let p = |art, r| FxPiece { art, r };
        let want = vec![
            p(FxArt::Entry(159, [5, 34]), [30.0, 189.0, 2.5, 17.0]),
            p(FxArt::Entry(157, [32, 34]), [32.5, 189.0, 16.0, 17.0]),
            p(FxArt::Icon(7), [34.0, 192.0, 16.0, 16.0]),
            p(FxArt::Entry(157, [32, 34]), [48.5, 189.0, 16.0, 17.0]),
            p(FxArt::Icon(8), [50.0, 192.0, 16.0, 16.0]),
            p(FxArt::Entry(157, [29, 34]), [64.5, 189.0, 14.5, 17.0]),
            p(FxArt::Icon(9), [66.0, 192.0, 16.0, 16.0]),
            p(FxArt::Entry(160, [3, 34]), [79.0, 189.0, 1.5, 17.0]),
        ];
        assert_eq!(got, want);
        assert_eq!(pet_effects_height(3), 20);
        let icons = |v: &[FxPiece]| v.iter().filter(|q| matches!(q.art, FxArt::Icon(_))).count();
        for n in [1, 9, 10, 16, 20] {
            let all: Vec<u32> = (1..=n as u32).collect();
            let v = pet_effects_pieces(&vui, at, &all);
            assert_eq!(icons(&v), n.min(16), "{n}: sixteen at most");
            let rows = if n > 9 { 2 } else { 1 };
            assert_eq!(pet_effects_height(n), rows * 20, "{n}");
            for q in &v {
                assert!(q.r[1] >= (at[1] + 48) as f32, "{n}: {q:?} over the gauge and the status icons");
                assert!(q.r[1] + q.r[3] <= (at[1] + 48 + rows * 20) as f32, "{n}: {q:?} past its rows");
                assert!(q.r[0] >= (at[0] + 10) as f32 && q.r[0] + q.r[2] <= (at[0] + 174) as f32, "{n}: {q:?} out of the bar's width");
            }
        }
        let ten = pet_effects_pieces(&vui, at, &(1..=10).collect::<Vec<u32>>());
        let tenth = ten.iter().find(|q| q.art == FxArt::Icon(10)).unwrap();
        assert_eq!(tenth.r, [34.0, 212.0, 16.0, 16.0], "the tenth starts the second row, as the first did");
        // the first row's icons clear of the second's art
        let first_bottom = ten.iter().filter(|q| q.r[1] < 200.0).map(|q| q.r[1] + q.r[3]).fold(0.0, f32::max);
        let second_top = ten.iter().filter(|q| q.r[1] >= 200.0).map(|q| q.r[1]).fold(f32::MAX, f32::min);
        assert!(first_bottom < second_top, "rows overlap: {first_bottom} over {second_top}");
    }

    /// A pointer on the pet's effects' row finds the pet, as one on its bar
    /// does; the control: with no effects the same place finds nothing. Needs a
    /// graphics adapter; without one it says so and passes.
    #[test]
    fn a_pointer_finds_the_pet_on_its_effects_row() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let vui = strip_vui();
        let assets = crate::ui::UiAssets::default();
        // no group: the pet's bar where the group's start (20, 93), its row 48 under it
        let row = [60.0, 93.0 + 48.0 + 8.0];
        for (effects, want) in [(vec![1, 2, 3], Some(Pick::Pet)), (Vec::new(), None)] {
            ui.begin((640, 480));
            let mut hud = Hud::new();
            let s = HudState { pet: Some(PetState { name: "Swarming Death".into(), effects: effects.clone(), ..Default::default() }), ..Default::default() };
            hud.draw(&vui, &mut assets.raster(&mut ui), &s);
            assert_eq!(hud.pick(row), want, "{} effects", effects.len());
            assert_eq!(hud.pick([60.0, 100.0]), Some(Pick::Pet), "the bar itself");
        }
    }

    /// Heirloom petition 4717: the Controller's pet bar, placed by the player,
    /// was pushed down by every group member. Placed it stays; so it does when
    /// the group is moved clear of it; dragged off the group's foot it starts
    /// from where it was. The controls: with neither moved, or the group only
    /// nudged, it is under the group as ever.
    #[test]
    fn the_controllers_pet_bar_stays_where_it_was_put_as_the_group_changes() {
        use crate::hudlayout::{self, Beyond, Piece};

        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(false).unwrap();
        let vui = strip_vui();
        let assets = crate::ui::UiAssets::default();
        let size = (640, 480);
        let beyond = Beyond::of(size);
        let mut hud = Hud::new();
        let mut draw = |hud: &mut Hud, n: i32| {
            let s = HudState {
                pet: Some(PetState { name: "Grand Animation".into(), creature: Some((255, false, false)), ..Default::default() }),
                group_count: if n == 0 { 0 } else { n + 1 },
                group: (0..n).map(|i| MemberState { id: 100 + i as u32, name: "Mercenary".into(), ..Default::default() }).collect(),
                ..Default::default()
            };
            ui.begin(size);
            hudlayout::frame_begin();
            hud.draw(&vui, &mut assets.raster(&mut ui), &s);
            // the bar's own art is not here: noted where it lies, for the press
            let (a, z) = (hudlayout::frame_point(Piece::Pet, [20.0, 93.0], beyond), hudlayout::frame_point(Piece::Pet, [194.0, 139.0], beyond));
            hudlayout::note(Piece::Pet, [a[0], a[1], z[0], z[1]], hudlayout::shift(Piece::Pet, beyond));
            hudlayout::frame_end();
        };
        let pet = || hudlayout::frame_point(Piece::Pet, [40.0, 105.0], beyond);
        for (layout, stacks) in [
            ("", true),
            ("group l 12 t 5\n", true),
            ("pet l 245 t 125\n", false),
            ("size pet 75\ngroup l 12 t 25\npet l 245 t 125\n", false),
            ("group l 300 t 0\n", false),
        ] {
            assert!(crate::settings::save_hud_layout(layout));
            hudlayout::testing_reset();
            draw(&mut hud, 0);
            let alone = pet();
            for n in [1, 3, 1, 0] {
                draw(&mut hud, n);
                let down = if stacks { 48.0 * n as f32 } else { 0.0 };
                assert_eq!(pet(), [alone[0], alone[1] + down], "{n} other members, layout {layout:?}");
                assert_eq!(hud.pick(pet()), Some(Pick::Pet), "{n} other members, layout {layout:?}");
            }
        }
        // dragged from under a group of three: it goes with the pointer, and
        // stays there as they leave
        assert!(crate::settings::save_hud_layout(""));
        hudlayout::testing_reset();
        draw(&mut hud, 2);
        let from = pet();
        hudlayout::set_unlocked(true);
        assert_eq!(hudlayout::press(from, beyond), hudlayout::Press::Piece(Piece::Pet));
        hudlayout::drag_to([from[0] + 200.0, from[1] + 30.0], beyond);
        assert!(hudlayout::release());
        hudlayout::set_unlocked(false);
        for n in [2, 3, 0] {
            draw(&mut hud, n);
            assert_eq!(pet(), [from[0] + 200.0, from[1] + 30.0], "{n} other members after the drag");
        }
        hudlayout::reset();
    }

    #[test]
    fn the_pc_pet_panel_stays_put_as_the_group_changes() {
        use crate::hudlayout::{self, Beyond, Piece};

        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        crate::settings::testing::reset(false);
        crate::settings::set_ui_mode(true).unwrap();
        let vui = strip_vui();
        let assets = crate::ui::UiAssets::default();
        let size = (640, 480);
        let beyond = Beyond::of(size);
        let mut hud = Hud::new();
        let mut draw = |hud: &mut Hud, s: &HudState| {
            ui.begin(size);
            hudlayout::frame_begin();
            hud.draw(&vui, &mut assets.raster(&mut ui), s);
            hudlayout::frame_end();
        };
        let saved = "group l 12 t 25\npet l 245 t 125\n";
        let resized = "size group 125\nsize pet 75\ngroup l 12 t 25\npet l 245 t 125\n";
        for layout in ["", saved, resized] {
            assert!(crate::settings::save_hud_layout(layout));
            hudlayout::testing_reset();
            let group = hudlayout::frame_point(Piece::Group, [40.0, 105.0], beyond);
            let pet = hudlayout::frame_point(Piece::Pet, [40.0, 105.0], beyond);
            let mut s = HudState {
                pet: Some(PetState { name: "Grand Animation".into(), creature: Some((255, false, false)), power: Some(255), ..Default::default() }),
                ..Default::default()
            };
            for n in [0, 1, 3, 1, 0] {
                s.group_count = if n == 0 { 0 } else { n + 1 };
                s.group = (0..n).map(|i| MemberState { id: 100 + i as u32, name: "Mercenary".into(), ..Default::default() }).collect();
                draw(&mut hud, &s);
                assert_eq!(hud.pick(pet), Some(Pick::Pet), "{n} other members, layout {layout:?}");
                assert_eq!(hud.pick(group), (n > 0).then_some(Pick::Member(100)));
            }
            s.raid = (1..=20).map(|id| crate::raidlist::Row { id, name: format!("Member {id}"), ..Default::default() }).collect();
            draw(&mut hud, &s);
            assert_eq!(hud.pick(pet), Some(Pick::Pet), "the raid keeps the same pet position");
            let raid_panel = hud.raid_panel.expect("raid list");
            s.pet = None;
            draw(&mut hud, &s);
            assert_eq!(hud.raid_panel, Some(raid_panel), "the raid does not reserve room for the PC pet");
        }
    }

    fn near(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
    }

    /// The wheel steps the raid list while it holds more than it shows, only over
    /// the list; with nothing left out it takes no notch.
    #[test]
    fn the_wheel_steps_the_raid_list() {
        let mut h = Hud::new();
        assert!(!h.raid_wheel([30.0, 100.0], 1.0), "no list");
        h.raid_panel = Some(([20.0, 93.0, 300.0, 300.0], 3));
        assert!(!h.raid_wheel([400.0, 100.0], -1.0), "off it");
        assert_eq!(h.raid_first, 0);
        assert!(h.raid_wheel([30.0, 100.0], -2.0));
        assert_eq!(h.raid_first, 2);
        assert!(h.raid_wheel([30.0, 100.0], -5.0));
        assert_eq!(h.raid_first, 3, "no farther than the last");
        assert!(h.raid_wheel([30.0, 100.0], 9.0));
        assert_eq!(h.raid_first, 0, "back to the first");
        h.raid_panel = Some(([20.0, 93.0, 300.0, 300.0], 0));
        assert!(!h.raid_wheel([30.0, 100.0], -1.0), "all showing: the wheel is the camera's");
    }

    #[test]
    fn a_patch_sits_at_its_bearing_from_the_camera() {
        // facing +z: ahead is the top of the rose, +x (to the left, the
        // world is right-handed) its left, behind its foot
        assert!(near(patch_point(0.0, [0.0, 5.0, 100.0]).unwrap(), [39.0, 28.0]));
        assert!(near(patch_point(0.0, [100.0, 0.0, 0.0]).unwrap(), [12.0, 55.0]));
        assert!(near(patch_point(0.0, [0.0, 0.0, -100.0]).unwrap(), [39.0, 82.0]));
        // turned to face +x, a member there is ahead
        assert!(near(patch_point(std::f32::consts::FRAC_PI_2, [100.0, 0.0, 0.0]).unwrap(), [39.0, 28.0]));
        // across the seam, a member 0.083 rad off the heading either way
        let off = 2.0 * std::f32::consts::PI - 6.2;
        let a = patch_point(3.1, [(-3.1f32).sin(), 0.0, (-3.1f32).cos()]).unwrap();
        let b = patch_point(-3.1, [(3.1f32).sin(), 0.0, (3.1f32).cos()]).unwrap();
        assert!(near(a, [39.0 - off.sin() * 27.0, 55.0 - off.cos() * 27.0]), "{a:?}");
        assert!(near(b, [39.0 + off.sin() * 27.0, 55.0 - off.cos() * 27.0]), "{b:?}");
        // 2000 is the edge, measured before y is dropped
        assert!(patch_point(0.0, [0.0, 0.0, 2000.0]).is_some());
        assert!(patch_point(0.0, [0.0, 100.0, 1998.0]).is_none());
        // the live client's duel patch measures no distance: past the edge
        // it is where a member would be within it
        assert!(near(bearing_point(0.0, [100.0, 0.0, 0.0]), [12.0, 55.0]));
        assert!(near(bearing_point(0.0, [4000.0, 0.0, 0.0]), [12.0, 55.0]));
    }

    /// The map's waypoint sits on the rim at its bearing from the camera,
    /// as a member's patch does, but at any distance and whatever the
    /// camera's height: one 5,000 ahead is at the top, one to the east (+x)
    /// at the left facing +z and at the top facing +x. The control: a
    /// member as far has no patch at all.
    #[test]
    fn the_waypoint_sits_on_the_rim_at_any_distance() {
        let cam = [25000.0, 60.0, 15000.0];
        assert!(near(waypoint_point(0.0, cam, [25000.0, 20000.0]), [39.0, 28.0]));
        assert!(near(waypoint_point(0.0, cam, [25100.0, 15000.0]), [12.0, 55.0]));
        assert!(near(waypoint_point(std::f32::consts::FRAC_PI_2, cam, [25100.0, 15000.0]), [39.0, 28.0]));
        assert!(near(waypoint_point(0.0, cam, [25000.0, 15000.0 - 9000.0]), [39.0, 82.0]));
        assert!(patch_point(0.0, [0.0, 0.0, 5000.0]).is_none(), "the control: a member that far has no patch");
    }

    /// The target box's level is the game's word and the number ("Level 32",
    /// as `DrawTargetInfo` writes a pet's).
    #[test]
    fn the_target_level_reads_as_the_games_word() {
        assert_eq!(super::target_level_text("Level", 32), "Level 32");
        assert_eq!(super::target_level_text("Niveau", 7), "Niveau 7");
    }

    /// The minimap's place (`map::mini::FRAME`): a pointer finds it in a
    /// 4:3 window where it is, in a 16:9 one out at the right with the quick
    /// menus (106 frame pixels), in a tall one (798x828) up at the top (85);
    /// the control: with the minimap off nothing is there. Needs a graphics
    /// adapter; without one it says so and passes.
    #[test]
    fn a_pointer_finds_the_minimap_where_the_quick_menus_go() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let mut atlas = vec![vi::ui::UiTexEntry::default(); 27];
        atlas[26].uv1 = [16, 28];
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), atlas);
        let assets = crate::ui::UiAssets::default();
        let f = crate::map::mini::FRAME;
        let mid = [(f[0] + f[2]) as f32 / 2.0, (f[1] + f[3]) as f32 / 2.0];
        for (size, side, up) in [((640, 480), 0.0, 0.0), ((1280, 720), 106.0, 0.0), ((798, 828), 0.0, 85.0)] {
            for (on, want) in [(true, Some(Pick::Minimap)), (false, None)] {
                ui.begin(size);
                let mut hud = Hud::new();
                hud.draw(&vui, &mut assets.raster(&mut ui), &HudState { minimap: on, ..Default::default() });
                assert_eq!(hud.pick([mid[0] + side, mid[1] - up]), want, "{size:?}, minimap {on}");
                if side + up > 0.0 {
                    assert_eq!(hud.pick(mid), None, "{size:?}: not at the frame's own place");
                }
            }
        }
    }

    /// A raid list's rows are where a pointer finds them, past a wide window's left
    /// side too, and take the group's bars' place: no member's bar there. The
    /// wheel knows it only while it is drawn, and off the list the control.
    /// Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn a_pointer_finds_the_raid_lists_rows() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![vi::ui::UiTexEntry::default(); 27]);
        let assets = crate::ui::UiAssets::default();
        let row = |id: u32| crate::raidlist::Row { id, name: format!("m{id}"), hp: 255, seen: true, ..Default::default() };
        // the third row's middle, then the second column's first row's, of twenty
        let fit = crate::raidlist::Fit::under(20, 0);
        assert_eq!((fit.columns, fit.rows), (2, 10));
        let (third, next) = ([40.0, 93.0 + 13.0 + 2.0 * 16.0 + 7.0], [20.0 + 104.0 + 20.0, 93.0 + 13.0 + 7.0]);
        for (size, side) in [((640, 480), 0.0), ((1280, 720), 106.0)] {
            ui.begin(size);
            let mut hud = Hud::new();
            let s = HudState { raid: (1..=20).map(row).collect(), group_count: 4, group: vec![MemberState { id: 99, name: "bar".into(), ..Default::default() }], ..Default::default() };
            hud.draw(&vui, &mut assets.raster(&mut ui), &s);
            assert_eq!(hud.pick([third[0] - side, third[1]]), Some(Pick::Raid(3)), "{size:?}");
            assert_eq!(hud.pick([next[0] - side, next[1]]), Some(Pick::Raid(11)), "{size:?}");
            assert_eq!(hud.picks.iter().filter(|p| matches!(p, Pick::Member(_))).count(), 0, "{size:?}: no bars");
            assert!(hud.raid_panel.is_some());
            // the raid over: the bars again, the panel gone
            ui.begin(size);
            let s = HudState { group_count: 2, group: vec![MemberState { id: 99, name: "bar".into(), ..Default::default() }], ..Default::default() };
            hud.draw(&vui, &mut assets.raster(&mut ui), &s);
            assert_eq!(hud.pick([third[0] - side, 100.0]), Some(Pick::Member(99)), "{size:?}: the control");
            assert!(hud.raid_panel.is_none() && !hud.raid_wheel([third[0] - side, third[1]], -1.0));
        }
    }

    /// The DPS meter's panel sits on the quest tracker's column's bottom, out at
    /// a wide window's right (106 frame pixels) and up a tall one's top (85):
    /// a pointer finds its title's view, its Reset and its rows there; the
    /// wheel steps a list longer than it shows, and a click a page on. The
    /// controls: no meter, nothing there; every line showing, the wheel is the
    /// camera's. Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn a_pointer_finds_the_dps_meter() {
        use crate::dpsmeter::Hit;
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![vi::ui::UiTexEntry::default(); 27]);
        let assets = crate::ui::UiAssets::default();
        let fight = |n: u32| {
            let mut m = crate::dpsmeter::Meter::default();
            let lines = (0..n).map(|i| net::session::DpsLine { own: i == 0, class: 1, damage: 1000 - i, name: format!("N{i}"), ..Default::default() }).collect();
            m.take(net::session::DpsMeter { fight: 1, over: false, length_ms: 5000, total: 3000, count: n as u16, place: 1, lines, ..Default::default() });
            m.shown(crate::dpsmeter::View::Fight, "")
        };
        // three lines: the panel 14 + 3 x 13 + 2 high on the column's bottom (336)
        let (view, reset, row) = ([400.0, 288.0], [570.0, 288.0], [450.0, 310.0]);
        for (size, side, up) in [((640, 480), 0.0, 0.0), ((1280, 720), 106.0, 0.0), ((798, 828), 0.0, 85.0)] {
            let at = |p: [f32; 2]| [p[0] + side, p[1] - up];
            ui.begin(size);
            let mut hud = Hud::new();
            hud.draw(&vui, &mut assets.raster(&mut ui), &HudState { meter: Some(fight(3)), ..Default::default() });
            assert_eq!(hud.pick(at(view)), Some(Pick::Meter(Hit::View)), "{size:?}");
            assert_eq!(hud.pick(at(reset)), Some(Pick::Meter(Hit::Reset)), "{size:?}");
            assert_eq!(hud.pick(at(row)), Some(Pick::Meter(Hit::Rows)), "{size:?}");
            assert_eq!(hud.meter_wheel(at(row), -1.0, 0), None, "{size:?}: every line showing, the wheel is the camera's");
            if side + up > 0.0 {
                assert_eq!(hud.pick(view), None, "{size:?}: not at the frame's own place");
            }
            ui.begin(size);
            let shown = crate::dpsmeter::Shown { hide_mercs: Some(false), ..fight(3) };
            hud.draw(&vui, &mut assets.raster(&mut ui), &HudState { meter: Some(shown), ..Default::default() });
            assert_eq!(hud.pick(at(view)), Some(Pick::Meter(Hit::HideMercs)), "{size:?}");
            assert_eq!(hud.pick(at(row)), Some(Pick::Meter(Hit::Rows)), "{size:?}");
            // twenty lines, DPS Meter Lines 10: ten show, the wheel and a click step them
            ui.begin(size);
            let ten = crate::dpsmeter::Shown { most_rows: 10, ..fight(20) };
            hud.draw(&vui, &mut assets.raster(&mut ui), &HudState { meter: Some(ten), ..Default::default() });
            let r = at([450.0, 300.0]);
            assert_eq!(hud.pick(r), Some(Pick::Meter(Hit::Rows)), "{size:?}");
            assert_eq!(hud.meter_wheel(r, -3.0, 0), Some(3), "{size:?}");
            assert_eq!(hud.meter_wheel(r, 9.0, 3), Some(0), "{size:?}: no farther than the top");
            assert_eq!(hud.meter_wheel(r, -99.0, 0), Some(10), "{size:?}: nor the last");
            assert_eq!(hud.meter_wheel(at([100.0, 300.0]), -1.0, 0), None, "{size:?}: off it");
            assert_eq!((hud.meter_page(0), hud.meter_page(9), hud.meter_page(10)), (9, 10, 0), "{size:?}: a page on, back to the top");
            // the control: no meter
            ui.begin(size);
            hud.draw(&vui, &mut assets.raster(&mut ui), &HudState::default());
            assert_eq!(hud.pick(at(row)), None, "{size:?}: no meter");
            assert_eq!(hud.meter_wheel(at(row), -1.0, 0), None);
        }
    }

    /// A pointer finds the HUD's pieces where they were drawn: in a 4:3
    /// window at the game's places; in a 16:9 one out at the left side (106
    /// frame pixels); in one narrower than 4:3 (two side by side, 798x828:
    /// 85 frame pixels above and below the frame) the player's frame up with
    /// the top, where the game's place no longer holds it (the control).
    /// Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn a_pointer_finds_the_pieces_where_a_tall_window_put_them() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![vi::ui::UiTexEntry::default(); 27]);
        let assets = crate::ui::UiAssets::default();
        let me = [100.0, 40.0];
        for (size, side, up) in [((640, 480), 0.0, 0.0), ((1280, 720), 106.0, 0.0), ((798, 828), 0.0, 85.0)] {
            ui.begin(size);
            let mut hud = Hud::new();
            hud.draw(&vui, &mut assets.raster(&mut ui), &HudState::default());
            assert_eq!(hud.pick([me[0] - side, me[1] - up]), Some(Pick::Me), "{size:?}");
            if side + up > 0.0 {
                assert_eq!(hud.pick(me), None, "{size:?}: the game's place");
            }
        }
    }
}
