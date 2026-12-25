//! HUD frame, layout rects and visibility for `eqoa.hud.frame()`, `eqoa.hud.layout()`, `eqoa.hud.visible()`.
use serde_json::{Value as Json, json};

pub const SCREEN_W: f32 = 640.0;
pub const SCREEN_H: f32 = 448.0;

static WINDOW_SIZE: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new((640u64 << 32) | 448u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudState {
    pub right_hud_up: bool,
    pub hud_up: bool,
    pub in_raid: bool,
    pub pet_y: i32,
    pub pet_h: i32,
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            right_hud_up: true,
            hud_up: true,
            in_raid: false,
            pet_y: 285,
            pet_h: 20,
        }
    }
}

/// What the layout record is worked out from besides the five stock pieces' moves and sizes: HUD Scale (percent), the
/// interface, Move HUD, the other pieces' rectangles as last drawn, the Utility Bar Layout (which side the utility bars
/// are kept at) and the size of the window they were drawn in.
type Extras = (u8, bool, bool, Vec<(u8, [f32; 4])>, crate::hudmenu::UtilityLayout, (u32, u32));
type LayoutKey = ((u32, u32), HudState, [[f32; 2]; 5], [f32; 5], Extras);

/// The pieces `eqoa.hud.layout()` gives a rectangle for beyond the five it always lists, under `pieces`, by the name
/// `eqoa.hud.hide` has for the same thing (`quest_tracker`, `dps_meter`, `stat_window`, `effects`, `chat`, `breath`,
/// `spell_bars`, `utility_bars`); a piece `hide` has no element for has `Piece`'s own name in snake_case (`chat1`,
/// `chat2`, `chat3`, `settings`, `quick_menus`, `equipment_bar`, `target_info`, `raid_prompts`, `focus`, `map_tooltip`, `hit_row`, `taken_row`). Each is there
/// only while the game draws it; a future piece is a new key.
const EXTRA_PIECES: [(crate::hudlayout::Piece, &str); 20] = {
    use crate::hudlayout::Piece::*;
    [
        (Quests, "quest_tracker"),
        (Meter, "dps_meter"),
        (Effects, "effects"),
        (Chat, "chat"),
        (Chat1, "chat1"),
        (Chat2, "chat2"),
        (Chat3, "chat3"),
        (Settings, "settings"),
        (Breath, "breath"),
        (QuickMenus, "quick_menus"),
        (SpellBars, "spell_bars"),
        (UtilityBars, "utility_bars"),
        (EquipmentBar, "equipment_bar"),
        (TargetInfo, "target_info"),
        (RaidPrompts, "raid_prompts"),
        (Stats, "stat_window"),
        (Focus, "focus"),
        (MapTooltip, "map_tooltip"),
        (HitRow, "hit_row"),
        (TakenRow, "taken_row"),
    ]
};

/// The anchor words `transform_rect` takes for the sides a piece is kept at.
fn anchor_words(piece: crate::hudlayout::Piece) -> (&'static str, &'static str) {
    use crate::hudlayout::Edge;
    let (h, v) = piece.own();
    (
        match h {
            Edge::Start => "left",
            Edge::Middle => "center",
            Edge::End => "right",
        },
        match v {
            Edge::Start => "top",
            Edge::Middle => "center",
            Edge::End => "bottom",
        },
    )
}

thread_local! {
    // JSON and Lua records stay reusable until a piece actually moves, the
    // window changes size or the live HUD state changes.
    static LAYOUT_CACHE: std::cell::RefCell<Option<(LayoutKey, std::rc::Rc<Json>)>> = const { std::cell::RefCell::new(None) };
    static HUD_STATE: std::cell::Cell<HudState> = const {
        std::cell::Cell::new(HudState {
            right_hud_up: true,
            hud_up: true,
            in_raid: false,
            pet_y: 285,
            pet_h: 20,
        })
    };
}

pub fn set_hud_state(right_hud_up: bool, hud_up: bool, in_raid: bool, pet_y: i32, pet_h: i32) {
    HUD_STATE.with(|s| {
        s.set(HudState {
            right_hud_up,
            hud_up,
            in_raid,
            pet_y,
            pet_h,
        });
    });
}

pub fn get_hud_state() -> HudState {
    HUD_STATE.with(|s| s.get())
}

pub fn set_window_size(w: u32, h: u32) {
    let val = ((w as u64) << 32) | (h as u64);
    WINDOW_SIZE.store(val, std::sync::atomic::Ordering::Release);
}

pub fn get_window_size() -> (u32, u32) {
    let val = WINDOW_SIZE.load(std::sync::atomic::Ordering::Acquire);
    ((val >> 32) as u32, val as u32)
}

pub fn frame_metrics(window_size: (u32, u32)) -> (f32, f32, f32, f32, f32, f32) {
    let (tw, th) = (window_size.0 as f32, window_size.1 as f32);
    let fw = (th * 4.0 / 3.0).min(tw);
    let fh = if fw < th * 4.0 / 3.0 {
        fw * 3.0 / 4.0
    } else {
        th
    };
    let ox = (tw - fw) / 2.0;
    let oy = (th - fh) / 2.0;
    let sx = fw / SCREEN_W;
    let sy = fh / SCREEN_H;
    let side = if sx > 0.0 { (ox / sx).floor() } else { 0.0 };
    let top = if sy > 0.0 { (oy / sy).floor() } else { 0.0 };
    (ox, oy, sx, sy, side, top)
}

pub fn transform_point(
    p: [f32; 2],
    anchor: &str,
    vertical: &str,
    metrics: (f32, f32, f32, f32, f32, f32),
) -> [f32; 2] {
    let (ox, oy, sx, sy, side, top) = metrics;
    let x_placed = match anchor {
        "left" => p[0] - side,
        "right" => p[0] + side,
        _ => p[0],
    };
    let y_placed = match vertical {
        "top" => p[1] - top,
        "bottom" => p[1] + top,
        _ => p[1],
    };
    [ox + x_placed * sx, oy + y_placed * sy]
}

pub fn transform_rect(
    r: [f32; 4],
    anchor: &str,
    vertical: &str,
    metrics: (f32, f32, f32, f32, f32, f32),
) -> [f32; 4] {
    let p0 = transform_point([r[0], r[1]], anchor, vertical, metrics);
    let p1 = transform_point([r[0] + r[2], r[1] + r[3]], anchor, vertical, metrics);
    [p0[0], p0[1], p1[0] - p0[0], p1[1] - p0[1]]
}

pub fn hud_frame_json(window_size: (u32, u32)) -> Json {
    let (ox, oy, sx, sy, side, top) = frame_metrics(window_size);
    json!({
        "width": 640,
        "height": 448,
        "offset_x": ox,
        "offset_y": oy,
        "scale_x": sx,
        "scale_y": sy,
        "side": side,
        "top": top,
        "window_width": window_size.0,
        "window_height": window_size.1,
    })
}

/// The screen beyond the frame, as `hudlayout::Beyond::of` gives it, but never NaN: a window with no size (a minimised
/// window) has none beyond the frame. Every place and scale below is worked out from this one value, so no field of
/// `eqoa.hud.layout()` can be NaN (which JSON writes as null) in either interface, moved or not.
pub(crate) fn beyond_of(window_size: (u32, u32)) -> crate::hudlayout::Beyond {
    if window_size.0 == 0 || window_size.1 == 0 {
        return crate::hudlayout::Beyond::default();
    }
    crate::hudlayout::Beyond::of(window_size)
}

pub fn hud_layout_json(window_size: (u32, u32)) -> std::rc::Rc<Json> {
    let m = frame_metrics(window_size);
    let beyond = beyond_of(window_size);
    let state = get_hud_state();
    use crate::hudlayout::Piece;
    let shifts = [
        Piece::Player,
        Piece::Group,
        Piece::Target,
        Piece::Pet,
        Piece::Minimap,
    ]
    .map(|piece| crate::hudlayout::shift(piece, beyond));
    // HUD Scale (either interface) and the PC's per-piece size: drawn about the piece's own corner
    let sizes = [Piece::Player, Piece::Group, Piece::Target, Piece::Pet, Piece::Minimap]
        .map(|piece| crate::hudlayout::scale(piece, beyond).factor);
    let hud_scale_percent = crate::settings::client().display_ui().hud_scale;
    let pc_mode = crate::settings::pc_mode();
    let unlocked = crate::hudlayout::unlocked();
    // the other pieces as the last HUD frame drew them (frame pixels, after the side and top they are kept at)
    let drawn: Vec<(u8, [f32; 4])> = crate::hudlayout::drawn_all()
        .into_iter()
        .filter_map(|(piece, r)| {
            let k = EXTRA_PIECES.iter().position(|(p, _)| *p == piece)?;
            r.iter().all(|v| v.is_finite()).then_some((k as u8, r))
        })
        .collect();
    // The other pieces were drawn in the game's window, so their rectangles are measured with that window's side and
    // top (`drawn_in`), whatever size is asked for: asked for another size they are projected into it, not laid out
    // again (the five above are worked out for the size asked).
    let drawn_in = get_window_size();
    let key = (
        window_size,
        state,
        shifts,
        sizes,
        (hud_scale_percent, pc_mode, unlocked, drawn, crate::settings::utility_layout(), drawn_in),
    );
    if let Some(value) = LAYOUT_CACHE.with(|c| {
        c.borrow()
            .as_ref()
            .filter(|(k, _)| *k == key)
            .map(|(_, j)| j.clone())
    }) {
        return value;
    }
    let to_rect = |piece: Piece, x: f32, y: f32, w: f32, h: f32, anc: &str, vert: &str| {
        let size = crate::hudlayout::scale(piece, beyond).factor;
        let [dx, dy] = shifts[match piece {
            Piece::Player => 0,
            Piece::Group => 1,
            Piece::Target => 2,
            Piece::Pet => 3,
            Piece::Minimap => 4,
            _ => unreachable!("only the documented stock rectangles"),
        }];
        let (x, y, w, h) = if size == 1.0 || !size.is_finite() || !beyond.side.is_finite() || !beyond.top.is_finite() {
            // not scaled (or no window to measure): moved only, as before
            (x + dx, y + dy, w, h)
        } else {
            // The piece's drawing coordinates, moved and scaled about its corner as `hudlayout::begin` draws it
            // (`frame_point` gives frame pixels with the screen's side added; the anchor's own offset comes off).
            let (own_h, own_v) = piece.own();
            let off = |e: crate::hudlayout::Edge, span: f32| match e {
                crate::hudlayout::Edge::Start => -span,
                crate::hudlayout::Edge::Middle => 0.0,
                crate::hudlayout::Edge::End => span,
            };
            let (ox, oy) = (off(own_h, beyond.side), off(own_v, beyond.top));
            let placed = |px: f32, py: f32| {
                let q = crate::hudlayout::frame_point(piece, [px, py], beyond);
                [q[0] - ox, q[1] - oy]
            };
            let (p0, p1) = (placed(x, y), placed(x + w, y + h));
            (p0[0], p0[1], p1[0] - p0[0], p1[1] - p0[1])
        };
        let out = transform_rect([x, y, w, h], anc, vert, m);
        json!({
            "frame_x": x,
            "frame_y": y,
            "frame_width": w,
            "frame_height": h,
            "x": out[0],
            "y": out[1],
            "width": out[2],
            "height": out[3],
        })
    };

    let mut members = Vec::with_capacity(4);
    for k in 0..4 {
        let base_y = 93.0 + 48.0 * k as f32;
        members.push(json!({
            "index": k + 1,
            "panel": to_rect(crate::hudlayout::Piece::Group, 20.0, base_y, 174.0, 46.0, "left", "top"),
            "health": to_rect(crate::hudlayout::Piece::Group, 30.0, base_y + 25.0, 136.0, 8.0, "left", "top"),
            "power": to_rect(crate::hudlayout::Piece::Group, 30.0, base_y + 35.0, 136.0, 8.0, "left", "top"),
        }));
    }

    let mut result = json!({
        "hud_scale": f32::from(hud_scale_percent) / 100.0,
        "pc_mode": pc_mode,
        "hud_unlocked": unlocked,
        "player": {
            "panel": to_rect(crate::hudlayout::Piece::Player, 10.0, 15.0, 190.0, 65.0, "left", "top"),
            "health": to_rect(crate::hudlayout::Piece::Player, 69.0, 36.0, 136.0, 8.0, "left", "top"),
            "power": to_rect(crate::hudlayout::Piece::Player, 69.0, 46.0, 136.0, 8.0, "left", "top"),
            "exp": to_rect(crate::hudlayout::Piece::Player, 69.0, 56.0, 136.0, 8.0, "left", "top"),
        },
        "minimap": to_rect(Piece::Minimap, crate::map::mini::FRAME[0] as f32, crate::map::mini::FRAME[1] as f32, (crate::map::mini::FRAME[2]-crate::map::mini::FRAME[0]) as f32, (crate::map::mini::FRAME[3]-crate::map::mini::FRAME[1]) as f32, "right", "top"),
        "group_members": members,
        "target": {
            "panel": to_rect(crate::hudlayout::Piece::Target, 20.0, 348.0, 174.0, 75.0, "left", "bottom"),
            "health": to_rect(crate::hudlayout::Piece::Target, 30.0, 398.0, 136.0, 8.0, "left", "bottom"),
            "power": to_rect(crate::hudlayout::Piece::Target, 30.0, 408.0, 136.0, 8.0, "left", "bottom"),
        },
        "pet": {
            "panel": to_rect(crate::hudlayout::Piece::Pet, 20.0, state.pet_y as f32, 174.0, state.pet_h as f32, "left", "top"),
        },
    });
    // The other pieces, as the game last drew them (moved and scaled already), under `pieces`. `frame_*` are in the
    // piece's own drawing coordinates, as the five above give theirs; `x`..`height` are window pixels.
    let mut pieces = serde_json::Map::new();
    let drawn_beyond = beyond_of(drawn_in);
    for &(k, r) in &key.4.3 {
        let (piece, name) = EXTRA_PIECES[k as usize];
        let (own_h, own_v) = piece.own();
        let off = |e: crate::hudlayout::Edge, span: f32| match e {
            crate::hudlayout::Edge::Start => -span,
            crate::hudlayout::Edge::Middle => 0.0,
            crate::hudlayout::Edge::End => span,
        };
        let (fx, fy) = (r[0] - off(own_h, drawn_beyond.side), r[1] - off(own_v, drawn_beyond.top));
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        let (anc, vert) = anchor_words(piece);
        let out = transform_rect([fx, fy, w, h], anc, vert, m);
        pieces.insert(name.to_string(), json!({"frame_x": fx, "frame_y": fy, "frame_width": w, "frame_height": h, "x": out[0], "y": out[1], "width": out[2], "height": out[3]}));
    }
    result["pieces"] = Json::Object(pieces);
    let result = std::rc::Rc::new(result);
    LAYOUT_CACHE.with(|c| *c.borrow_mut() = Some((key, result.clone())));
    result
}

pub fn hud_element_visible(element: &str) -> bool {
    if crate::hideui::hidden() {
        return false;
    }
    let state = get_hud_state();
    if !state.hud_up {
        return false;
    }
    let v = crate::modhost::ui::hud_claims::effective_visibility();
    match element {
        "hud" => true,
        "minimap" => crate::settings::minimap() && !v.minimap,
        "player" => !v.player_hidden(),
        "health" | "health_bar" => !v.health_bar,
        "power" | "power_bar" => !v.power_bar,
        "experience_main" | "exp" | "main_exp_bar" => !v.main_exp_bar,
        "experience_secondary" | "secondary_exp_bar" => !v.secondary_exp_bar,
        "target" | "target_nameplate" | "target_of_target" => !v.target,
        "group_panel" | "group" | "group_member_panel" => !v.group_panel && !state.in_raid,
        "group_markers" | "group_compass_marks" => !v.group_compass_marks,
        "raid_list" => !v.raid_list && state.in_raid,
        "pet" | "pet_panel" => !v.pet,
        "compass" | "compass_face" | "compass_back" => !v.compass,
        "active_effects" | "effects" => !v.active_effects,
        "chat" | "chat_window" => !v.chat,
        "hotbar" | "ability_bar" | "hotbar_draw_compact" | "hotbar_draw_expanded" => !v.ability_bar,
        "spell_bars" => !v.ability_bar && !v.spell_bars,
        "utility_bars" => !v.ability_bar && !v.utility_bars,
        "quest_tracker" | "quests" => !v.quest_tracker,
        "dps_meter" | "meter" => !v.dps_meter,
        "breath" => !v.breath,
        "name_plates" => !v.name_plates,
        "damage_numbers" => !v.damage_numbers,
        "target_rings" => !v.target_rings,
        "stat_window" => !v.stat_window || crate::modhost::api::window_takeover::use_game_windows(),
        "plain_play" => state.right_hud_up,
        name if crate::modhost::build_slots::hud_right_side_names().contains(&name) => state.right_hud_up,
        "mana_bars" => true,
        "all" => {
            !v.health_bar
                && !v.power_bar
                && !v.main_exp_bar
                && !v.secondary_exp_bar
                && !v.compass
                && !v.target
                && !v.group_panel
                && !v.group_compass_marks
                && !v.pet
                && !v.chat
                && !v.ability_bar
                && !v.active_effects
        }
        "all_pieces" => {
            !v.health_bar
                && !v.power_bar
                && !v.main_exp_bar
                && !v.secondary_exp_bar
                && !v.compass
                && !v.target
                && !v.group_panel
                && !v.group_compass_marks
                && !v.raid_list
                && !v.pet
                && !v.chat
                && !v.ability_bar
                && !v.spell_bars
                && !v.utility_bars
                && !v.active_effects
                && !v.quest_tracker
                && !v.dps_meter
                && !v.breath
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moved_stock_parts_report_their_frame_and_window_positions() {
        crate::settings::testing::reset(false);
        crate::hudlayout::testing_reset();
        for size in [(640, 480), (1280, 720), (768, 1024)] {
            crate::settings::save_hud_layout("");
            crate::hudlayout::testing_reset();
            let before = hud_layout_json(size);
            let frame = hud_frame_json(size);
            crate::settings::save_hud_layout(
                "player l 35 t 28\ngroup l 60 t 50\ntarget l 80 b -40\npet l 25 t 12\n",
            );
            crate::hudlayout::testing_reset();
            let after = hud_layout_json(size);
            for (key, dx, dy) in [
                ("player", 35.0, 28.0),
                ("target", 80.0, -40.0),
                ("pet", 25.0, 12.0),
            ] {
                let a = &before[key]["panel"];
                let z = &after[key]["panel"];
                assert_eq!(
                    z["frame_x"].as_f64().unwrap() - a["frame_x"].as_f64().unwrap(),
                    dx
                );
                assert_eq!(
                    z["frame_y"].as_f64().unwrap() - a["frame_y"].as_f64().unwrap(),
                    dy
                );
            }
            for (old, new) in before["group_members"]
                .as_array()
                .unwrap()
                .iter()
                .zip(after["group_members"].as_array().unwrap())
            {
                for key in ["panel", "health", "power"] {
                    assert_eq!(
                        new[key]["frame_x"].as_f64().unwrap()
                            - old[key]["frame_x"].as_f64().unwrap(),
                        60.0
                    );
                    assert_eq!(
                        new[key]["frame_y"].as_f64().unwrap()
                            - old[key]["frame_y"].as_f64().unwrap(),
                        50.0
                    );
                }
            }
            for key in ["player", "target", "pet"] {
                for rect in after[key].as_object().unwrap().values() {
                    let expected = transform_point(
                        [
                            rect["frame_x"].as_f64().unwrap() as f32,
                            rect["frame_y"].as_f64().unwrap() as f32,
                        ],
                        "left",
                        if key == "target" { "bottom" } else { "top" },
                        frame_metrics(size),
                    );
                    assert!((rect["x"].as_f64().unwrap() - expected[0] as f64).abs() < 0.001);
                    assert!((rect["y"].as_f64().unwrap() - expected[1] as f64).abs() < 0.001);
                }
            }
            assert_eq!(
                frame,
                hud_frame_json(size),
                "moving pieces keeps the frame transform"
            );
            crate::settings::save_hud_layout("");
            crate::hudlayout::testing_reset();
            assert_eq!(
                hud_layout_json(size),
                before,
                "negative control: reset restores every stock rectangle"
            );
        }
    }

    fn no_null(path: &str, v: &Json, bad: &mut Vec<String>) {
        match v {
            Json::Null => bad.push(path.to_string()),
            Json::Array(a) => a.iter().enumerate().for_each(|(i, x)| no_null(&format!("{path}[{i}]"), x, bad)),
            Json::Object(o) => o.iter().for_each(|(k, x)| no_null(&format!("{path}.{k}"), x, bad)),
            _ => {}
        }
    }

    /// M4 of the delta review: with a window of no size (a minimised window) no field of the layout is NaN
    /// (JSON null), in the PC interface or the Controller's, with the HUD as it stands and with pieces moved. Negative
    /// control (run red): with `Beyond::of` in place of `beyond_of` the PC target and every moved piece gave null.
    #[test]
    fn a_window_with_no_size_gives_no_null_field_in_either_interface_moved_or_not() {
        for pc in [false, true] {
            for layout in ["", "player l 35 t 28\ngroup l 60 t 50\ntarget l 80 b -40\npet l 25 t 12\nminimap r 20 t 20\n"] {
                crate::settings::testing::reset(false);
                crate::settings::set_ui_mode(pc).unwrap();
                crate::settings::save_hud_layout(layout);
                crate::hudlayout::testing_reset();
                for size in [(0, 0), (0, 480), (640, 0), (1280, 720)] {
                    let mut bad = Vec::new();
                    no_null("layout", &hud_layout_json(size), &mut bad);
                    no_null("frame", &hud_frame_json(size), &mut bad);
                    assert!(bad.is_empty(), "pc={pc} moved={} size={size:?}: {bad:?}", !layout.is_empty());
                }
            }
        }
        crate::settings::testing::reset(false);
        crate::hudlayout::testing_reset();
    }
}
