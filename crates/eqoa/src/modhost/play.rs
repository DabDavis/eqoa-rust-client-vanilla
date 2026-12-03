//! The mod host's part of `Play`: the observer that tells the host what the game does, the snapshot of the world
//! the host reads each frame, and the two questions the host's keys ask of the play. It reads `Play`; no mod reaches it.
use super::Play;

/// `tlog!("takeover: ...")`: an always-on takeover diagnostic (see `window_takeover::log`).
#[allow(unused_macros)]
macro_rules! tlog {
    ($($a:tt)*) => {
        crate::modhost::api::window_takeover::log(format!($($a)*))
    };
}

#[cfg(desktop)]
#[path = "play/capture.rs"]
mod capture;

#[cfg(desktop)]
#[path = "play/windows.rs"]
mod windows;
#[cfg(desktop)]
#[path = "play/start_chat.rs"]
mod start_chat;
#[cfg(desktop)]
#[path = "play/plain_blockers.rs"]
mod plain_blockers;
#[cfg(desktop)]
#[path = "play/world_map.rs"]
mod world_map;

#[cfg(desktop)]
#[path = "play/social.rs"]
mod social;

#[cfg(all(test, desktop))]
#[path = "play/social_tests.rs"]
mod social_tests;

#[cfg(desktop)]
#[path = "play/trade.rs"]
mod trade;

#[cfg(all(test, desktop))]
#[path = "play/trade_tests.rs"]
mod trade_tests;

#[cfg(desktop)]
#[path = "play/dialogs.rs"]
mod dialogs;

#[cfg(desktop)]
#[path = "play/craft.rs"]
mod craft;

#[cfg(desktop)]
#[path = "play/mail_auction.rs"]
mod mail_auction;

#[cfg(desktop)]
#[path = "play/merc_dye_fishing.rs"]
mod merc_dye_fishing;

#[cfg(all(test, desktop))]
#[path = "play/capture_tests.rs"]
mod native_tests;
#[cfg(all(test, desktop))]
#[path = "play/hud_pieces_tests.rs"]
mod hud_pieces_tests;
#[cfg(all(test, desktop))]
#[path = "play/sync_fix_tests.rs"]
mod sync_fix_tests;
#[cfg(all(test, desktop))]
#[path = "play/api_codes_tests.rs"]
mod api_codes_tests;
#[cfg(all(test, desktop))]
#[path = "play/stat_window_hide_tests.rs"]
mod stat_window_hide_tests;
#[cfg(all(test, desktop))]
#[path = "play/number_tags_tests.rs"]
mod number_tags_tests;
#[path = "play/api.rs"]
mod api;
#[path = "play/dispatch.rs"]
mod dispatch;
pub(crate) use api::*;
#[cfg(test)]
use dispatch::*;
/// The host's part of the observer list: what it does at each of the game's moments (`hooks::Observer`), and the
/// state that belongs to one `Play`'s lifetime: the health the server last told (channel 0x42).
/// The change one event began is held in `capture`, from `event` to `handled`.
#[cfg(desktop)]
#[derive(Default)]
pub(crate) struct HostObserver {
    health: std::cell::RefCell<crate::modhost::ui::game_health::GameHealth>,
    capture: std::cell::RefCell<Option<GameEventCapture>>,
}

#[cfg(desktop)]
pub(crate) fn observer() -> Box<dyn crate::hooks::Observer> {
    Box::new(HostObserver::default())
}

#[cfg(desktop)]
impl crate::hooks::Observer for HostObserver {
    fn frame(&self, play: &Play, walker: &crate::walker::Walker, lib: &esf::Library, _game_frame: bool) {
        frame_library(play, lib, Some(walker));
    }
    fn event(&self, _play: &Play, event: &net::session::Event) {
        use net::session::Event;
        // the change this event makes, from the state before it
        *self.capture.borrow_mut() = Some(begin_game_event(_play, event));
        match event {
            Event::State { channel: 0x42, data } => self.health.borrow_mut().receive(data),
            Event::Disconnected(_) | Event::WorldEntry { .. } => self.health.borrow_mut().reset(),
            _ => {}
        }
    }
    fn handled(&self, play: &Play) {
        // taken before it is used: its end may tell events of its own
        let capture = self.capture.borrow_mut().take();
        if let Some(capture) = capture {
            end_game_event(play, capture);
        }
    }
    fn text(&self, text: &str, color: [f32; 4], speaker: Option<(u16, u16)>) {
        observe_text(text, color, speaker);
    }
    fn hit(&self, play: &Play, attacker: u32, amount: i32, defender: u32, rgb: Option<[u8; 3]>, tag: Option<net::session::NumberTag>) {
        play.host_combat_event(attacker, amount, defender, rgb, tag);
    }
    fn art_changed(&self) {
        art_changed();
    }
    fn held(&self, _play: &Play) -> crate::hideui::Parts {
        crate::modhost::ui::hud_parts::held_parts(&crate::modhost::ui::hud_claims::effective_visibility())
    }
}

#[cfg(desktop)]
/// The host's observer in `list`, found by upcasting each (`Observer: Any`); `None` when the list has none. The cast is
/// of the observer itself (`&**o`), not of the `Box` that holds it: a `Box<dyn Observer>` is its own `Any`.
fn find_host_observer(list: &[Box<dyn crate::hooks::Observer>]) -> Option<&HostObserver> {
    list.iter().find_map(|o| (&**o as &dyn std::any::Any).downcast_ref::<HostObserver>())
}

#[cfg(desktop)]
impl Play {
    fn host_observer(&self) -> &HostObserver {
        find_host_observer(&self.observers).expect("the host's observer is in every play's list")
    }
    /// The health this play was told of (channel 0x42): the host's observer holds it, so it ends with the `Play`.
    pub(crate) fn host_health(&self) -> std::cell::Ref<'_, crate::modhost::ui::game_health::GameHealth> {
        self.host_observer().health.borrow()
    }
    pub(crate) fn host_health_mut(&self) -> std::cell::RefMut<'_, crate::modhost::ui::game_health::GameHealth> {
        self.host_observer().health.borrow_mut()
    }
    /// Whether the world is up: connected, the HUD built and no loading screen over it.
    pub(crate) fn in_world_now(&self) -> bool {
        self.session.self_id.is_some()
            && self.disconnected.is_none()
            && !self.quit
            && self.hud_ready()
            && !self.loading_up()
    }
    // Same dispatch target as hud_key's gear::MSG arm. Navigation remains native.
    fn host_use_weapon_set(&mut self, set: i64) -> bool {
        if self.session.self_id.is_none()
            || self.disconnected.is_some()
            || self.quit
            || !matches!(self.mode, 0 | 38)
            || !self.gear.on
            || !(0..crate::gear::ENTRIES as i64).contains(&set)
            || (set != crate::gear::BARE_HANDS && self.gear.empty(set))
        {
            return false;
        }
        self.hud_menus.menus[3].sel = set as i32;
        self.use_gear_set(set);
        true
    }

    /// What the host needs of the game each frame: whether the world is ready, which character is playing, whether a
    /// game window or the map is up, and the health the server last sent.
    pub(crate) fn host_snapshot(&self, _walker: Option<&crate::walker::Walker>) -> crate::modhost::vm::host::Snapshot {
        if let Some(snapshot) = self.host_snapshot_capturing(_walker) {
            return snapshot;
        }
        capture::updates::inactive();
        let connected = self.session.self_id.is_some() && self.disconnected.is_none() && !self.quit;
        let ready = self.in_world_now();
        let start_menu = ready
            && (is_menu_mode(self.mode)
                || self.map.open
                || self.start.as_ref().is_some_and(|s| s.menu.visible));
        let ui_mode = if !ready {
            0
        } else if self.mode != 0 {
            self.mode as u32
        } else if self.start.as_ref().is_some_and(|s| s.menu.visible) {
            13
        } else {
            0
        };
        let ui_busy = ready
            && (ui_mode != 0
                || start_menu
                || self.map.open
                || crate::modhost::ui::input::is_text_capture_active()
                || self.search.open
                || self.typing.is_some());
        crate::modhost::vm::host::Snapshot {
            capture_pending: true,
            character: crate::modhost::profiles::CharacterSnapshot::new(connected, &self.player.name, self.dump.player.class),
            in_game: ready,
            start_menu,
            ui_mode,
            ui_busy,
            health: self.host_health().snapshot(connected, ready),
            ..Default::default()
        }
    }
    /// The snapshot when the mods ask for the full capture: the kept one between two of the game's steps, else rebuilt.
    /// `None` when no mod asked for it.
    fn host_snapshot_capturing(&self, walker: Option<&crate::walker::Walker>) -> Option<crate::modhost::vm::host::Snapshot> {
        if !crate::modhost::api::core::capture_requested() {
            return None;
        }
        capture::updates::refresh(self, walker);
        let timed_build = crate::modhost::perf::section("snapshot.build");
        // Between two of the game's 30 Hz steps the last snapshot is reused.
        if !capture::updates::stepped()
            && let Some(snapshot) = capture::updates::latest()
        {
            drop(timed_build);
            return Some(snapshot);
        }
        let key = capture::updates::key(self, walker);
        if let Some(snapshot) = capture::updates::cached(key) {
            drop(timed_build);
            return Some(snapshot);
        }
        let connected = self.session.self_id.is_some() && self.disconnected.is_none() && !self.quit;
        let hud_ready = self.hud_ready() && !self.loading_up();
        let in_game = connected && hud_ready;

        // The full-screen map counts as a menu: on the PS2 it is a page of the start menu.
        let start_menu = in_game
            && (is_menu_mode(self.mode)
                || self.start.as_ref().is_some_and(|s| s.menu.visible)
                || self.map.open);
        let ui_mode = if !in_game {
            0
        } else if self.mode != 0 {
            self.mode as u32
        } else if self.start.as_ref().is_some_and(|s| s.menu.visible) {
            0x0D
        } else {
            0
        };
        let ui_busy = in_game
            && (ui_mode != 0
                || start_menu
                || self.map.open
                || crate::modhost::ui::input::is_text_capture_active()
                || self.search.open
                || self.typing.is_some());

        let snapshot = crate::modhost::vm::host::Snapshot {
            capture_pending: false,
            character: crate::modhost::profiles::CharacterSnapshot::new(
                connected,
                &self.player.name,
                self.dump.player.class,
            ),
            in_game,
            start_menu,
            ui_mode,
            ui_busy,
            health: self.host_health().snapshot(connected, hud_ready),
            weapon_sets: self
                .hud
                .as_ref()
                .map(|(vui, _, _)| {
                    crate::modhost::api::weapon_sets::WeaponSetsSnapshot::from_native(
                        &self.gear,
                        &self.dump.inventory,
                        &self.hud_menus,
                        in_game,
                        &vui.words,
                        vui.language,
                    )
                })
                .unwrap_or_default(),
        };
        capture::updates::cache(key, snapshot);
        capture::updates::note_build();
        Some(snapshot)
    }
    /// The Mods & Addons key works only where its window would be shown and usable: not on the loading screen, not with
    /// the full map up (the window would open unseen behind it), not while the world changes. (Character select, and a
    /// game window or typing, are not plain play at all.)
    /// This does NOT change `addon_input_available`, which ordinary mod keys use.
    pub(crate) fn manager_key_blocked(&mut self) -> bool {
        self.loading.up() || self.map.open || self.world_change.is_some()
    }
    /// Whether a mod's key may act now: plain play, with no game window, search, typing or death in the way.
    pub(crate) fn addon_input_available(&mut self) -> bool {
        matches!(self.mode, 0 | 38)
            && !self.window_up()
            && !self.search.open
            && !self.info_wanted()
            && self.info_window.open <= 0.0
            && !self.keyboard_typing()
            && !self.is_dead()
    }
}

/// The game windows that count as a menu, for the snapshot's `start_menu`.
fn is_menu_mode(mode: i32) -> bool {
    matches!(
        mode,
        1    // Corpse loot window (VIWndLoot)
        | 4  // GM Goto window (VIWndGoto, adminplay.rs:7,78,263; not trainer.rs:364 internal sub-mode)
        | 5  // Spellbook / abilities (VIWndSpellBook)
        | 6  // Recipe book (VIWndRecipeBook)
        | 10 // Merchant (VIWndMerchant)
        | 11 // Bank (VIWndBank)
        | 12 // Trainer / Character Summary (VIWndTrainer)
        | 13 // Start menu (VIWndMainMenu)
        | 14 // Confirm / message box (VIWndMBox)
        | 15 // Trade window (VIWndTrade)
        | 16 // Trade ask
        | 17 // Buddy request
        | 18 // Buddy list (VIWndBuddy)
        | 19 // Blacksmith (VIWndBlacksmith, support.rs:3,37,121)
        | 20 // Guild invitation
        | 21 // Guild roster (VIWndGuild)
        | 22 // Quest journal (VIWndQuestLog)
        | 23 // Mail compose
        | 24 // Mail inbox
        | 26 // Ignore list (VIWndIgnoreList)
        | 27 // GM Buff PC window (VIWndBuffPC, adminplay.rs:6,78,190)
        | 28 // Mail tell
        | 29 // Mail reply
        | 31 // CS request form (support.rs:4,37)
        | 32 // CS inbox (support.rs:4,37)
        | 34 // Options (VIWndOptions)
        | 35 // Who list (VIWndWhoList)
        | 37 // Tradeskills experiment (VIWndExperiment)
        | 39 // Auction search (VIWndAuctionSearch)
        | 40 // Class Mastery (VIWndClassMastery)
        | 41 // Factions (VIWndFaction)
        | 42 // Live group search (VIWndGroupSearch)
        | 43 // Duel invite (duelplay.rs:3,31)
        | 44 // Duel window / wager (VIWndDuel, duelplay.rs:3,31)
    )
}

pub(super) fn health_hidden(play: &Play) -> bool {
    #[cfg(desktop)]
    {
        play.host_health()
            .snapshot(
                play.session.self_id.is_some() && play.disconnected.is_none() && !play.quit,
                play.in_world_now(),
            )
            .is_available()
            && crate::modhost::ui::hud_claims::published_health_hidden()
    }
}

/// The mods' part of whether the HUD's kept picture is stale: a window the mods asked to close, the HUD or the visible
/// parts changed, the mods' layer dirty. It does the host's per-frame work every time it is called (the held-back
/// request sweeps, the readiness publication), so it is called on a line of its own, never as a term of a condition
/// that can skip it. The game's own terms (a game step, the loading screen up or down) are not in it: `play.rs` adds
/// them to its own condition.
pub(super) fn hud_stale(play: &mut Play) -> bool {
    #[cfg(desktop)]
    {
        social::hide_taken_requests(play);
        trade::hide_taken(play);
        let options_closed =
            if crate::modhost::take_close_options_on_open() && play.mode == 34 {
                play.mode = 0;
                play.apply_camera = true;
                play.sound_ops.push(crate::options::OptionsUp::PreviewEnd);
                true
            } else {
                false
            };
        let ready = play
            .host_health()
            .snapshot(
                play.session.self_id.is_some() && play.disconnected.is_none() && !play.quit,
                play.in_world_now(),
            )
            .is_available();
        crate::modhost::ui::hud_claims::set_play_ready(ready);
        let hidden = health_hidden(play);
        let vis = if ready {
            crate::modhost::ui::hud_claims::published_visibility()
        } else {
            Default::default()
        };
        let hud_changed = play.host_health_mut().hud_changed(hidden);
        let vis_changed = play.host_health_mut().vis_changed(vis);
        let layer_dirty = crate::modhost::ui::hud_layer::take_dirty();
        hud_changed || vis_changed || layer_dirty || options_closed
    }
}

/// `hud_stale` with the game's own terms: the whole "is the kept HUD stale" answer, for the tests that drive it.
#[cfg(test)]
pub(super) fn health_redraw(play: &mut Play, step: bool, loading_changed: bool) -> bool {
    let stale = hud_stale(play);
    stale || step || loading_changed
}
#[cfg(test)]
#[path = "play/tests.rs"]
mod tests;
