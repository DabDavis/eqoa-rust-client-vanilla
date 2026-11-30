//! The mod host's part of `Play`: the observer that tells the host what the game does, the snapshot of the world

//! the host reads each frame, and the two questions the host's keys ask of the play. It reads `Play`; no mod reaches it.

use super::Play;



/// The host's part of the observer list: what it does at each of the game's moments (`hooks::Observer`), and the

/// state that belongs to one `Play`'s lifetime: the health the server last told (channel 0x42).

#[derive(Default)]

pub(crate) struct HostObserver {

    health: std::cell::RefCell<crate::modhost::ui::game_health::GameHealth>,

}



pub(crate) fn observer() -> Box<dyn crate::hooks::Observer> {

    Box::new(HostObserver::default())

}



impl crate::hooks::Observer for HostObserver {

    fn event(&self, _play: &Play, event: &net::session::Event) {

        use net::session::Event;

        match event {

            Event::State { channel: 0x42, data } => self.health.borrow_mut().receive(data),

            Event::Disconnected(_) | Event::WorldEntry { .. } => self.health.borrow_mut().reset(),

            _ => {}

        }

    }

}



/// The host's observer in `list`, found by upcasting each (`Observer: Any`); `None` when the list has none. The cast is

/// of the observer itself (`&**o`), not of the `Box` that holds it: a `Box<dyn Observer>` is its own `Any`.

fn find_host_observer(list: &[Box<dyn crate::hooks::Observer>]) -> Option<&HostObserver> {

    list.iter().find_map(|o| (&**o as &dyn std::any::Any).downcast_ref::<HostObserver>())

}



impl Play {

    fn host_observer(&self) -> &HostObserver {

        find_host_observer(&self.observers).expect("the host's observer is in every play's list")

    }

    /// The health this play was told of (channel 0x42): the host's observer holds it, so it ends with the `Play`.

    pub(crate) fn host_health(&self) -> std::cell::Ref<'_, crate::modhost::ui::game_health::GameHealth> {

        self.host_observer().health.borrow()

    }



    /// Whether the world is up: connected, the HUD built and no loading screen over it.

    pub(crate) fn in_world_now(&self) -> bool {

        self.session.self_id.is_some()

            && self.disconnected.is_none()

            && !self.quit

            && self.hud_ready()

            && !self.loading_up()

    }



    /// What the host needs of the game each frame: whether the world is ready, which character is playing, whether a

    /// game window or the map is up, and the health the server last sent.

    pub(crate) fn host_snapshot(&self, _walker: Option<&crate::walker::Walker>) -> crate::modhost::vm::host::Snapshot {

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



    /// The Mods & Addons key works only where its window would be shown and usable: not on the loading screen, not with

    /// the full map up (the window would open unseen behind it), not while the world changes. (Character select, and a

    /// game window or typing, are not plain play at all.)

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

