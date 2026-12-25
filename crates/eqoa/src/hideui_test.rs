//! Hide UI's parts (`hideui::Part`): what holding one back takes from the HUD
//! and no more, and that a click where it was is not taken. The picture tests
//! draw the HUD (`Hud::draw`) on a graphics adapter (a software one counts) and
//! SKIP, loudly, without one.

use crate::hideui::{Part, Parts, hold, shows};
use crate::hudlayout::{Piece, piece_shows};
use crate::hud::{Hud, HudState, MemberState, PatchMember, PetState, Pick};

struct Rig {
    ui: render::ui::Ui,
    assets: crate::ui::UiAssets,
    vui: crate::ui::Vui,
}

impl Rig {
    fn new() -> Option<Rig> {
        let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Some(adapter) = pollster::block_on(instance.request_adapter(&render::wgpu::RequestAdapterOptions::default())).ok() else {
            eprintln!("SKIP: no graphics adapter");
            return None;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        let mut ui = render::ui::Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
        let mut assets = crate::ui::UiAssets::default();
        // a one-texel picture for each the HUD asks for, in a file of its own made here
        let mut file = esf::Container::parse_records(Vec::new());
        file.data = vec![255, 255, 255, 255, 0];
        for name in ["(null)", "", "sheet1", "Patch_Art"] {
            file.surfaces.push(esf::Surface {
                dict_id: vi::ui::icon_id(name) as i32,
                width: 1,
                height: 1,
                depth: 8,
                mips: 1,
                pal_off: 0,
                pal_entries: 1,
                row_bytes: 1,
                pix_off: 4,
                bpp: 8,
            });
        }
        assets.add_surfaces(&mut ui, &device, &queue, &file, esf::Era::default());
        let atlas = (0..252).map(|_| vi::ui::UiTexEntry { uv1: [16, 16], ..Default::default() }).collect();
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), atlas);
        Some(Rig { ui, assets, vui })
    }

    /// The HUD of `state` at 1280 by 720 as quads (each as text, in order), and
    /// the pointer's finds over the whole frame.
    fn draw(&mut self, state: &HudState) -> (Vec<String>, Vec<Pick>) {
        self.ui.begin((1280, 720));
        let mut hud = Hud::new();
        hud.draw(&self.vui, &mut self.assets.raster(&mut self.ui), state);
        let quads = self.ui.quads.iter().map(|q| format!("{q:?}")).collect();
        let mut found = Vec::new();
        for y in (0..480).step_by(3) {
            for x in (0..640).step_by(3) {
                if let Some(pick) = hud.pick([x as f32, y as f32]) {
                    if !found.contains(&pick) {
                        found.push(pick);
                    }
                }
            }
        }
        (quads, found)
    }
}

/// A HUD with something in every part this draws.
fn full() -> HudState {
    HudState {
        has_self: true,
        self_hp: 200,
        power: 80,
        max_power: 100,
        level: 10,
        exp: 500,
        heading: 0.5,
        chat_open: true,
        group_count: 2,
        group: vec![MemberState { id: 2, name: "Ally".into(), is_target: false, hp: Some((200, false, false)), power: None, marks: 0, effects: Vec::new() }],
        pet: Some(PetState { name: "Bub".into(), is_target: false, creature: Some((200, false, false)), power: None, effects: Vec::new() }),
        target_name: Some("Casil".into()),
        target_hp: 128,
        target_info: Some(0),
        patches: vec![PatchMember { index: 1, id: 2, pos: Some([0.0, 0.0, 100.0]) }],
        ..Default::default()
    }
}

/// `quads` less `held` (each held quad takes one equal quad off), or None when
/// `held` has a quad that `quads` has not.
fn less(quads: &[String], held: &[String]) -> Option<Vec<String>> {
    let mut rest = quads.to_vec();
    for q in held {
        let at = rest.iter().position(|r| r == q)?;
        rest.remove(at);
    }
    Some(rest)
}

#[test]
fn nothing_held_is_the_picture_as_it_was() {
    let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = Rig::new() else { return };
    hold(Parts::NONE);
    let first = rig.draw(&full());
    assert!(first.0.len() > 20, "the HUD drew: {}", first.0.len());
    // holding the empty set again changes nothing, and says so
    assert!(!hold(Parts::NONE));
    assert_eq!(rig.draw(&full()), first);
    // the control: a part held is not the same picture
    assert!(hold(Parts::NONE.with(Part::Health)));
    assert_ne!(rig.draw(&full()).0, first.0);
    hold(Parts::NONE);
}

#[test]
fn a_part_held_takes_its_quads_and_no_others() {
    let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = Rig::new() else { return };
    hold(Parts::NONE);
    let (base, _) = rig.draw(&full());
    let mut gone = Vec::new();
    for part in [Part::Compass, Part::Health, Part::Power, Part::Exp, Part::ExpSecond, Part::Group, Part::GroupMarks, Part::Pet, Part::Target] {
        hold(Parts::NONE.with(part));
        let (held, _) = rig.draw(&full());
        let Some(removed) = less(&base, &held) else { panic!("{part:?} held drew a quad the HUD did not draw without it") };
        assert!(!removed.is_empty(), "{part:?} held took nothing");
        // every quad that stays is where and what it was: the order too
        assert!(held.iter().zip(base.iter().filter(|q| !removed.contains(q))).all(|(a, b)| a == b), "{part:?}: the rest moved");
        gone.push((part, removed));
    }
    // a gauge's quads belong to that gauge alone
    for a in [Part::Health, Part::Power, Part::Exp, Part::ExpSecond, Part::Pet, Part::Target, Part::Group] {
        for b in [Part::Health, Part::Power, Part::Exp, Part::ExpSecond, Part::Pet, Part::Target, Part::Group] {
            if a != b {
                let (ra, rb) = (&gone.iter().find(|g| g.0 == a).unwrap().1, &gone.iter().find(|g| g.0 == b).unwrap().1);
                assert!(ra.iter().all(|q| !rb.contains(q)), "{a:?} and {b:?} took the same quad");
            }
        }
    }
    hold(Parts::NONE);
}

#[test]
fn a_click_on_a_held_part_is_not_taken() {
    let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = Rig::new() else { return };
    hold(Parts::NONE);
    let (_, all) = rig.draw(&full());
    for pick in [Pick::Me, Pick::Member(2), Pick::Pet] {
        assert!(all.contains(&pick), "the control: {pick:?} is found with none held, in {all:?}");
    }
    // the group's bar, then the pet's
    hold(Parts::NONE.with(Part::Group));
    let found = rig.draw(&full()).1;
    assert!(!found.contains(&Pick::Member(2)) && found.contains(&Pick::Pet) && found.contains(&Pick::Me), "{found:?}");
    hold(Parts::NONE.with(Part::Pet));
    let found = rig.draw(&full()).1;
    assert!(!found.contains(&Pick::Pet) && found.contains(&Pick::Member(2)) && found.contains(&Pick::Me), "{found:?}");
    // the player's frame is its five parts: one held leaves it, all go
    hold(Parts::NONE.with(Part::Health));
    assert!(rig.draw(&full()).1.contains(&Pick::Me));
    hold(Parts::NONE.with(Part::Compass).with(Part::Health).with(Part::Power).with(Part::Exp).with(Part::ExpSecond));
    let found = rig.draw(&full()).1;
    assert!(!found.contains(&Pick::Me) && found.contains(&Pick::Pet), "{found:?}");
    hold(Parts::NONE);
}

#[test]
fn the_call_lines_stand_where_the_game_is() {
    let source = include_str!("play.rs").replace("\r\n", "\n");
    let start = source.find("pub fn hud(&mut self, ui: &mut render::ui::Ui, walker: &Walker").expect("Play::hud");
    let body = &source[start..start + source[start..].find("\n    }\n").unwrap()];
    let at = |line: &str| body.find(line).unwrap_or_else(|| panic!("`{line}` is not in Play::hud"));
    let held = at("let held = crate::hideui::hold(self.observers.iter().fold(crate::hideui::Parts::NONE, |a, o| a | o.held(self)));");
    let ask = at("if step || self.loading.kept != self.loading.up() ||");
    let draw = at("self.draw_hud(ui, walker, time_ms, view_proj, size);");
    assert!(held < ask && ask < draw, "the set is taken, then asked, then the HUD made");
    assert!(body[ask..].lines().next().unwrap().contains("|| held"), "a change of the set makes the HUD again");
    // its own line: nothing else on it
    assert!(body[..held].ends_with("        "), "the line stands alone");
}

/// The player's piece goes only when all its gauges are held; a piece with no
/// part of its own is never held. The control: with none held every piece is
/// drawn.
#[test]
fn a_piece_goes_with_its_parts() {
    hold(Parts::NONE);
    assert!(crate::hudlayout::PIECES.iter().all(|&p| piece_shows(p)), "the control: none held");
    hold(Parts::NONE.with(Part::Health));
    assert!(piece_shows(Piece::Player), "one gauge held, the piece stays");
    hold(Parts::NONE.with(Part::Compass).with(Part::Health).with(Part::Power).with(Part::Exp).with(Part::ExpSecond));
    assert!(!piece_shows(Piece::Player));
    hold(Parts::NONE.with(Part::Chat));
    assert!(!piece_shows(Piece::Chat3) && piece_shows(Piece::Pet));
    hold(Parts::NONE);
}

/// Whoever holds only the ability bars gets the spell and utility bars held
/// with them, so what is drawn and what takes a click agree: the pieces are
/// blank, the menus are not shown, and every part a click asks for is held.
/// The control: the spell bars alone leave the utility bars.
#[test]
fn the_ability_bars_hold_the_bars_for_draw_and_click_alike() {
    hold(Parts::NONE.with(Part::SpellBars));
    assert!(!piece_shows(Piece::SpellBars) && piece_shows(Piece::UtilityBars) && shows(Part::UtilityBars));
    hold(Parts::NONE.with(Part::AbilityBar));
    for piece in [Piece::QuickMenus, Piece::SpellBars, Piece::UtilityBars, Piece::EquipmentBar] {
        assert!(!piece_shows(piece), "{piece:?} is drawn");
    }
    assert!(!shows(Part::UtilityBars) && !shows(Part::SpellBars), "a click is taken on a bar that is not drawn");
    assert!(!crate::hudmenu::HudMenus::default().shown());
    hold(Parts::NONE);
}

/// Each place the game asks Hide UI's parts, by how many times its guard is
/// written there: a guard lost in a merge, or one added without being listed,
/// is a different count. (The pictures and clicks above run the HUD's own
/// draw; the rest of the guards are in `Play`'s and the window's draws, which
/// need a world and a window to run, so they are counted in place.)
#[test]
fn every_guard_stands_where_the_game_asks() {
    let play = include_str!("play.rs").replace("\r\n", "\n");
    let hud = include_str!("hud.rs").replace("\r\n", "\n");
    let viewer = include_str!("viewer.rs").replace("\r\n", "\n");
    let layout = include_str!("hudlayout.rs").replace("\r\n", "\n");
    let table: &[(&str, &str, &[(&str, usize)])] = &[
        ("play.rs", &play, &[
            ("Part::Rings)", 1), ("Part::Plates)", 1), ("Part::Damage)", 1), ("Part::Meter)", 1), ("Part::Effects)", 4),
            ("Part::Chat)", 5), ("Part::UtilityBars)", 3), ("Part::Compass)", 1), ("Part::Minimap)", 1),
            ("Part::StatWindow)", 1), ("self.hud_menus.shown()", 6), ("crate::chat::Unseen", 1),
        ]),
        ("hud.rs", &hud, &[
            ("Part::Raid)", 2), ("Part::Compass)", 2), ("Part::Health)", 2), ("Part::Power)", 1), ("Part::ExpSecond)", 1),
            ("Part::Exp)", 1), ("Part::Chat)", 1), ("Part::Group)", 2), ("Part::Pet)", 2), ("Part::Target)", 1),
            ("Part::GroupMarks)", 1), ("!pick_shows(what)", 1), ("end_shown(", 1),
        ]),
        ("viewer.rs", &viewer, &[("Part::Minimap)", 2), (".shown()", 1)]),
        ("hudlayout.rs", &layout, &[("!piece_shows(m.piece)", 2)]),
    ];
    for (name, source, guards) in table {
        for (guard, times) in *guards {
            assert_eq!(source.matches(guard).count(), *times, "{name}: `{guard}`");
        }
    }
}

/// The group's piece is the group's bars or the raid's list, and the HUD says
/// which it drew: with a raid present, holding the raid blanks the list where
/// it stands (the quads stay, emptied) and holding the group leaves it; with
/// no raid, holding the group takes its bars. The control: the list is drawn
/// with nothing held.
#[test]
fn the_raid_list_goes_with_the_raid_and_not_with_the_group() {
    let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = Rig::new() else { return };
    let mut raid = full();
    raid.raid = vec![crate::raidlist::Row { id: 2, name: "Ally".into(), hp: 200, seen: true, ..Default::default() }];
    hold(Parts::NONE);
    let (base, _) = rig.draw(&raid);
    assert!(base.len() > 20, "the HUD with a raid drew: {}", base.len());
    hold(Parts::NONE.with(Part::Group));
    let (group_held, _) = rig.draw(&raid);
    assert_eq!(group_held, base, "holding the group leaves the raid's list");
    hold(Parts::NONE.with(Part::Raid));
    let (raid_held, _) = rig.draw(&raid);
    assert_eq!(raid_held.len(), base.len(), "its quads stay where they are, emptied");
    assert_ne!(raid_held, base, "holding the raid blanks its list");
    // with no raid the same hold takes nothing: it is the group's bars that are drawn
    let (no_raid_base, _) = {
        hold(Parts::NONE);
        rig.draw(&full())
    };
    hold(Parts::NONE.with(Part::Raid));
    assert_eq!(rig.draw(&full()).0, no_raid_base, "holding the raid leaves the group's bars");
    hold(Parts::NONE);
}
