//! The mod host's part of the HUD: the held-back Stat Window, the chat-history key tap, and the drawing of the mods' layer.
use super::{HudState, UiRaster};
#[cfg(test)]
use vi::ui::{Raster, Vui};

/// A mod holds the game's own Stat Window (F4, `/stats`): it is not drawn, takes no click, and F4 does nothing.
/// The player's "Use the game's windows" switch gives the game's window back whatever a mod holds.
pub(crate) fn stat_window_visible() -> bool {
    #[cfg(desktop)]
    {
        crate::modhost::api::window_takeover::use_game_windows()
            || !crate::modhost::ui::hud_claims::effective_visibility().stat_window
    }
    #[cfg(not(desktop))]
    {
        true
    }
}

/// The key or `/stats` alone: true while a mod holds the window (the game does nothing).
pub(crate) fn stat_window_toggle_held() -> bool {
    stat_window_held()
}

/// `/stats on` or `/stats off`, and a click on the window's X (`Play::set_stat_window`): true while a mod holds the window.
pub(crate) fn stat_window_set_held(_on: bool) -> bool {
    stat_window_held()
}

/// The player asked for the Stat Window (F4 or the key it is rebound to, `/stats`): while a mod holds the window back
/// (`stat_window_visible` is false) the game does nothing and the caller stops; false leaves the game's window as it
/// always was.
fn stat_window_held() -> bool {
    !stat_window_visible()
}


/// The group's compass patches the last HUD frame was given (`Hud::draw_patch` asks `compass_visible` first), for
/// the tests of the places they are filled from.
#[cfg(test)]
thread_local! {
    pub(crate) static PATCHES_DRAWN: std::cell::RefCell<Option<Vec<(u32, Option<[f32; 3]>)>>> = const { std::cell::RefCell::new(None) };
}


pub(crate) fn draw(vui: &crate::ui::Vui, ui: &mut UiRaster<'_>, _s: &HudState, target_alpha: f32) {
    // the group's patches this frame was given, for the tests of where they are filled from
    #[cfg(test)]
    PATCHES_DRAWN.with(|p| *p.borrow_mut() = Some(_s.patches.iter().map(|m| (m.id, m.pos)).collect()));
    #[cfg(desktop)]
    {
        crate::modhost::ui::hud_layer::draw_with_target_alpha(vui, ui, target_alpha);
    }
    #[cfg(not(desktop))]
    {
        let _ = (vui, ui, target_alpha);
    }
}

/// What the HUD asked of the host's visibility before it asked `hideui`, for the tests that still ask it
/// that way: each answers from the parts held back now.
#[cfg(test)]
mod asked {
    use super::super::HudState;
    use crate::hideui::{Part, shows};
    use vi::ui::{Raster, Vui};

    macro_rules! visible {
        ($($name:ident: $part:expr),* $(,)?) => {$(
            #[allow(dead_code)]
            pub(crate) fn $name(_s: &HudState) -> bool { shows($part) }
        )*};
    }
    visible! {
        health_visible: Part::Health, power_bar_visible: Part::Power, main_exp_bar_visible: Part::Exp,
        secondary_exp_bar_visible: Part::ExpSecond, target_visible: Part::Target, group_visible: Part::Group,
        pet_visible: Part::Pet, group_compass_marks_visible: Part::GroupMarks, compass_visible: Part::Compass,
    }
    macro_rules! hidden {
        ($($name:ident: $part:expr),* $(,)?) => {$(
            #[allow(dead_code)]
            pub(crate) fn $name() -> bool { !shows($part) }
        )*};
    }
    hidden! { plates_hidden: Part::Plates, damage_hidden: Part::Damage, rings_hidden: Part::Rings, raid_hidden: Part::Raid, meter_hidden: Part::Meter }
    pub(crate) fn exp_bar_visible(_s: &HudState) -> bool { shows(Part::Exp) && shows(Part::ExpSecond) }
    pub(crate) fn chat_window_visible() -> bool { shows(Part::Chat) }
    pub(crate) fn ability_bar_visible() -> bool { shows(Part::AbilityBar) }
    pub(crate) fn utility_bar_visible() -> bool { shows(Part::UtilityBars) }
    pub(crate) fn active_effects_visible() -> bool { shows(Part::Effects) }
    pub(crate) fn hud_menu_visible(menus: &crate::hudmenu::HudMenus) -> bool { menus.shown() }
    pub(crate) fn utility_point(menus: &mut crate::hudmenu::HudMenus, at: [f32; 2]) -> Option<crate::hudmenu::Key> {
        if shows(Part::UtilityBars) { menus.point_utility(at) } else { None }
    }
    pub(crate) fn draw_hud_menus(menus: &mut crate::hudmenu::HudMenus, vui: &Vui, r: &mut dyn Raster, now: i64, name: &dyn Fn(u32, i64) -> Vec<u16>) {
        if menus.shown() { menus.draw(vui, r, now, name); }
    }
    pub(crate) fn draw_active_effects(vui: &Vui, r: &mut dyn Raster, fx: &net::dump::Effects) {
        if shows(Part::Effects) { crate::influence::draw(vui, r, fx); }
    }
    /// The chat window's draw in play, for the tests: the history keys' clock stepped (as in chat-history mode, 33), then the
    /// window drawn or held back.
    pub(crate) fn draw_chat_window_stepped(wnd: &mut crate::chat::WndChat, vui: &Vui, r: &mut dyn crate::ui::Layout, now: u32, dt: f32) {
        crate::modhost::chat_history::tick(dt, 33);
        draw_chat_window(wnd, vui, r, now, dt);
    }
    pub(crate) fn draw_chat_window(wnd: &mut crate::chat::WndChat, vui: &Vui, r: &mut dyn crate::ui::Layout, now: u32, dt: f32) {
        if !shows(Part::Chat) {
            wnd.mode = 0;
            wnd.set_scroll(0);
        }
        if shows(Part::Chat) { wnd.draw(vui, r, now, dt); } else { wnd.draw(vui, &mut crate::chat::Unseen, now, dt); }
    }
}
#[cfg(test)]
pub(crate) use asked::*;

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Hud, HudState, MemberState, PatchMember, PetState};
    use crate::modhost::ui::claims::InstanceToken;
    use crate::modhost::ui::hud_claims::HudClaimsRegistry;

    fn set_claims(elements: &[&str]) {
        let mut reg = HudClaimsRegistry::new();
        let token = InstanceToken::next().unwrap();
        for el in elements {
            reg.disable(el, token, "test");
        }
        crate::modhost::ui::hud_claims::publish_claims(&reg);
    }

    fn clear_claims() {
        crate::modhost::ui::hud_claims::publish_claims(&HudClaimsRegistry::new());
    }

    #[derive(Default)]
    struct BlitRecorder {
        blits: Vec<(u32, [i32; 2])>,
        centered: Vec<(String, [i32; 2])>,
    }

    impl crate::ui::Layout for BlitRecorder {}
    impl Raster for BlitRecorder {
        fn blit(&mut self, id: u32, _flags: u32, at: [i32; 2], _a: [i32; 2], _b: [i32; 2], _mode: i32, _alpha: f32) {
            self.blits.push((id, at));
        }
        fn stretch_blit(&mut self, id: u32, _flags: u32, at: [i32; 2], _size: [i32; 2], _a: [i32; 2], _b: [i32; 2], _mode: i32, _alpha: f32) {
            self.blits.push((id, at));
        }
        fn fill_fan(&mut self, _color: [f32; 4], _corners: [[i32; 2]; 4]) {}
        fn blit_full(&mut self, id: u32, _flags: u32, at: [i32; 2], _mode: i32, _alpha: f32) {
            self.blits.push((id, at));
        }
        fn draw_string(&mut self, at: [i32; 2], _color: [f32; 4], s: &[u16]) {
            self.centered.push((String::from_utf16_lossy(s), at));
        }
        fn draw_centered_string(&mut self, at: [i32; 2], _color: [f32; 4], s: &[u16], _mode: u32) {
            self.centered.push((String::from_utf16_lossy(s), at));
        }
        fn string_width(&self, _s: &[u16]) -> i32 { 0 }
        fn point_size(&self) -> i32 { 12 }
        fn viewport(&self) -> [i32; 4] { [0, 0, 639, 447] }
        fn set_viewport(&mut self, _v: [i32; 4]) {}
    }

    fn test_vui() -> Vui {
        let atlas = (0..252)
            .map(|_| vi::ui::UiTexEntry {
                uv1: [16, 16],
                ..Default::default()
            })
            .collect();
        Vui::new(Default::default(), Default::default(), atlas)
    }

    /// A layer on the machine's GPU (any backend) with device and queue so
    /// tests can upload placeholder surfaces; None without an adapter.
    fn layer_with_device() -> Option<(render::ui::Ui, render::wgpu::Device, render::wgpu::Queue)> {
        let instance = render::wgpu::Instance::new(render::wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&render::wgpu::RequestAdapterOptions::default())).ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        let ui = render::ui::Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
        Some((ui, device, queue))
    }


    #[test]
    #[cfg(desktop)]
    fn hud_visibility_queries_mirror_claims() {
        clear_claims();
        assert!(compass_visible(&HudState::default()));
        assert!(group_compass_marks_visible(&HudState::default()));
        assert!(target_visible(&HudState::default()));
        assert!(group_visible(&HudState::default()));
        assert!(pet_visible(&HudState::default()));
        assert!(power_bar_visible(&HudState::default()));
        assert!(exp_bar_visible(&HudState::default()));
        assert!(chat_window_visible());
        assert!(ability_bar_visible());
        assert!(active_effects_visible());

        set_claims(&[
            "compass_face",
            "compass_back",
            "group_compass_marks",
            "target_nameplate",
            "group_member_panel",
            "pet_panel",
            "power_bar",
            "main_exp_bar",
            "secondary_exp_bar",
            "chat_window",
            "hotbar_draw_compact",
            "hotbar_draw_expanded",
            "active_effects",
        ]);
        assert!(!compass_visible(&HudState::default()));
        assert!(!group_compass_marks_visible(&HudState::default()));
        assert!(!target_visible(&HudState::default()));
        assert!(!group_visible(&HudState::default()));
        assert!(!pet_visible(&HudState::default()));
        assert!(!power_bar_visible(&HudState::default()));
        assert!(!exp_bar_visible(&HudState::default()));
        assert!(!chat_window_visible());
        assert!(!ability_bar_visible());
        assert!(!active_effects_visible());

        clear_claims();
        assert!(compass_visible(&HudState::default()));
        assert!(chat_window_visible());
    }

    #[test]
    #[cfg(desktop)]
    fn hud_active_effects_wrapper_draws_only_while_unclaimed() {
        let vui = test_vui();
        let mut fx = net::dump::Effects::default();
        fx.count = 1;
        fx.icon[0] = 123;

        clear_claims();
        let mut r = BlitRecorder::default();
        draw_active_effects(&vui, &mut r, &fx);
        let shown = r.blits.len();
        assert!(shown > 0, "active effects bar draws when unclaimed");

        set_claims(&["active_effects"]);
        let mut r = BlitRecorder::default();
        draw_active_effects(&vui, &mut r, &fx);
        assert_eq!(r.blits.len(), 0, "active effects bar does not draw when claimed");

        clear_claims();
        let mut r = BlitRecorder::default();
        draw_active_effects(&vui, &mut r, &fx);
        assert_eq!(r.blits.len(), shown, "releasing the claim restores drawing");
    }

    #[test]
    #[cfg(desktop)]
    fn hud_chat_window_wrapper_draws_only_while_unclaimed() {
        let vui = test_vui();
        let mut wnd = crate::chat::WndChat::new();
        wnd.mode = 1;
        for i in 0..6 {
            wnd.text.add_text(&crate::ui::wide(&format!("hello {i}")), [1.0; 4], 0, |_| 0);
        }

        clear_claims();
        let mut r = BlitRecorder::default();
        draw_chat_window(&mut wnd, &vui, &mut r, 0, 0.0);
        let shown = r.blits.len() + r.centered.len();
        assert!(shown > 0, "chat window draws when unclaimed");

        set_claims(&["chat_window"]);
        let mut hidden_wnd = crate::chat::WndChat::new();
        for i in 0..6 {
            hidden_wnd.text.add_text(&crate::ui::wide(&format!("line {i}")), [1.0; 4], 0, |_| 0);
        }
        assert_eq!(hidden_wnd.text.line(0).unwrap().kind, 1);
        let mut r = BlitRecorder::default();
        // Step at t=1000ms with dt=0.5s: window opens and animates height while hidden
        draw_chat_window(&mut hidden_wnd, &vui, &mut r, 1000, 0.5);
        assert_eq!(r.blits.len() + r.centered.len(), 0, "chat window does not draw when claimed");
        assert!(hidden_wnd.contains([422.0, 440.0]), "open/close state still advances while hidden");
        // Hold R2 scroll-up key (19) and step 0.5s while hidden. Upstream's `set_scroll(0)` (the wrapper's, every hidden
        // frame) lets go of the held key, so the hidden stock box makes no scroll cue of its own.
        hidden_wnd.set_scroll(1);
        hidden_wnd.key_down(19);
        hidden_wnd.cues.clear();
        draw_chat_window(&mut hidden_wnd, &vui, &mut r, 25_000, 0.5);
        assert_eq!(r.blits.len() + r.centered.len(), 0, "still no draw calls while hidden");
        assert_eq!(hidden_wnd.text.line(0).unwrap().kind, 0, "text.age still advances while hidden");
        assert!(hidden_wnd.cues.is_empty(), "the hidden stock box makes no scroll cue: its held key was let go");

        clear_claims();
        let mut r = BlitRecorder::default();
        draw_chat_window(&mut wnd, &vui, &mut r, 0, 0.0);
        assert_eq!(r.blits.len() + r.centered.len(), shown, "releasing the claim restores drawing");
    }

    #[test]
    #[cfg(desktop)]
    fn hud_menus_wrapper_draws_only_ability_bars_while_unclaimed() {
        use crate::hudmenu::HudMenus;
        let vui = test_vui();
        let mut menus = HudMenus::default();
        menus.build(&Default::default(), &Default::default(), &Default::default(), Default::default());
        // Menu 0 is the first ability bar.
        menus.sel = 0;

        clear_claims();
        let mut r = BlitRecorder::default();
        draw_hud_menus(&mut menus, &vui, &mut r, 0, &|_, _| Vec::new());
        let shown = r.blits.len();
        assert!(shown > 0, "ability bar menu draws when unclaimed");

        set_claims(&["hotbar_draw_compact", "hotbar_draw_expanded"]);
        let mut r = BlitRecorder::default();
        draw_hud_menus(&mut menus, &vui, &mut r, 0, &|_, _| Vec::new());
        assert_eq!(r.blits.len(), 0, "ability bar menu does not draw when claimed");

        // Items menu (2) and weapon sets (3) must NOT draw while ability bars are claimed.
        menus.sel = 2;
        let mut r = BlitRecorder::default();
        draw_hud_menus(&mut menus, &vui, &mut r, 0, &|_, _| Vec::new());
        assert_eq!(r.blits.len(), 0, "items menu does not draw while ability bars are claimed");

        menus.sel = 3;
        let mut r = BlitRecorder::default();
        draw_hud_menus(&mut menus, &vui, &mut r, 0, &|_, _| Vec::new());
        assert_eq!(r.blits.len(), 0, "weapon sets menu does not draw while ability bars are claimed");

        clear_claims();
        menus.sel = 0;
        let mut r = BlitRecorder::default();
        draw_hud_menus(&mut menus, &vui, &mut r, 0, &|_, _| Vec::new());
        assert_eq!(r.blits.len(), shown, "releasing the claim restores drawing");
    }










    #[test]
    #[cfg(desktop)]
    fn utility_bar_clicks_do_nothing_while_an_addon_hides_the_bars() {
        use crate::hudmenu::{Bars, Entry, Key, MenuDef, UtilityLayout, UPPER_LEFT_AT};
        crate::settings::testing::reset(false);
        let vui = test_vui();
        let mut menus = crate::hudmenu::HudMenus::default();
        menus.stacked = true;
        let item = Entry { icon_back: -1, art: -1, icon2: -1, x08: -1, msg: 0x2030000, id: 3, count: -1 };
        menus.defs[2] = MenuDef { count: 1, entries: vec![item] };
        let bars = Bars { abilities: 2, gear: false, second_item_bar: false };
        clear_claims();
        let mut r = BlitRecorder::default();
        menus.draw_utility(&vui, &mut r, bars, UtilityLayout::UpperLeft, UPPER_LEFT_AT);
        let at = [UPPER_LEFT_AT[0] as f32 + 2.0, UPPER_LEFT_AT[1] as f32 + 2.0];

        // shown: the click finds the cell
        assert_eq!(utility_point(&mut menus, at), Some(Key::Use), "shown bars take the click");
        // hidden by a mod: the same stale cell does nothing
        set_claims(&["hotbar_draw_compact", "hotbar_draw_expanded"]);
        assert_eq!(utility_point(&mut menus, at), None, "hidden bars take no click");
        clear_claims();
        assert_eq!(utility_point(&mut menus, at), Some(Key::Use), "shown again, the click works");
    }

    #[test]
    #[cfg(desktop)]
    fn hud_carousel_item_and_weapon_menus_hide_when_ability_bars_claimed() {
        let vui = test_vui();
        let name = |_msg: u32, _id: i64| -> Vec<u16> { Vec::new() };

        for sel in [2, 3] {
            let mut menus = crate::hudmenu::HudMenus::default();
            menus.sel = sel;

            // 1. Unclaimed: item menu (2) and weapon-set menu (3) are visible and draw
            clear_claims();
            assert!(hud_menu_visible(&menus), "unclaimed menu {sel} must be visible");
            let mut r = BlitRecorder::default();
            draw_hud_menus(&mut menus, &vui, &mut r, 0, &name);
            assert!(
                !r.blits.is_empty(),
                "unclaimed menu {sel} must emit draw blits, got 0"
            );

            // 2. Claimed: item menu (2) and weapon-set menu (3) must be hidden!
            set_claims(&["hotbar_draw_compact", "hotbar_draw_expanded"]);
            assert!(
                !hud_menu_visible(&menus),
                "claimed menu {sel} must NOT be visible"
            );
            let mut r = BlitRecorder::default();
            draw_hud_menus(&mut menus, &vui, &mut r, 0, &name);
            assert_eq!(
                r.blits.len(),
                0,
                "claimed menu {sel} must emit 0 draw blits when ability bars are claimed"
            );

            // 3. Clear claim: restores visibility
            clear_claims();
            assert!(hud_menu_visible(&menus), "restoring claim must restore visibility of menu {sel}");
            let mut r = BlitRecorder::default();
            draw_hud_menus(&mut menus, &vui, &mut r, 0, &name);
            assert!(
                !r.blits.is_empty(),
                "restoring claim must restore draw blits for menu {sel}"
            );
        }
    }

}
