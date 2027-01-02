//! How a new character is played (jibrish, 2026-12-31: "if a new character is
//! created it should offer them 3 choices: PC UI, controller UI, or original"):
//! the setups the last create page offers (`pregame::client::create::style`),
//! and what each puts on.
//!
//! The choice is kept by the character's name when Create is pressed
//! (`settings::keep_play_style`), since the server gives its id only later,
//! and is put on once, as the character's own settings are first made
//! (`settings::set_character`). Only the interface's rows, item links and two
//! limits are set: the graphics, the sound, the keys and accessibility stay as
//! this device has them.

use crate::settings::{ClientOptions, SPELL_FX_DEFAULT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// The PC interface: three rows of ten, chat tabs, typing in the box.
    Pc,
    /// The Controller's: three bars of five in a column, chat tabs.
    Controller,
    /// The game's own interface. Also what closing the page means.
    Original,
    /// Everything as the character last played here has it.
    Same,
}

/// The characters shown and spell effects the PC and Controller setups ask
/// for at least (jibrish: "spell effect limit is set to at least 56, character
/// limit ... at least 96"), and what a weak device is asked for instead.
pub const LIMITS: (u8, u8) = (96, SPELL_FX_DEFAULT);
pub const LIMITS_WEAK: (u8, u8) = (48, 56);

impl Style {
    pub const ALL: [Style; 4] = [Style::Pc, Style::Controller, Style::Original, Style::Same];

    /// Its name where the choice is kept.
    pub fn key(self) -> &'static str {
        match self {
            Style::Pc => "pc",
            Style::Controller => "controller",
            Style::Original => "original",
            Style::Same => "same",
        }
    }

    pub fn from_key(s: &str) -> Option<Style> {
        Style::ALL.into_iter().find(|p| p.key() == s.trim())
    }

    /// Where the setup stands its HUD's pieces (`hudlayout`), where that is not
    /// where they stand by themselves: the Controller's bars at the right edge
    /// over the chat box's tabs, off the character and off the tabs, with the
    /// items and weapon sets beside them.
    pub fn hud(self, phone: bool) -> Option<&'static str> {
        (self == Style::Controller && !phone).then_some("spellbars r 232 b -30\nutilitybars r 165 b 34\n")
    }

    /// `c`, the settings the character starts from, set up this way; `phone`,
    /// a touch-first device, `weak`, one the Low preset is for.
    pub fn apply(self, c: ClientOptions, phone: bool, weak: bool) -> ClientOptions {
        use crate::chat::Kind;
        let plain = ClientOptions::default();
        match self {
            Style::Same => c,
            Style::Original => c.with_interface(plain),
            Style::Pc => raised(c.with_interface(ClientOptions { pc_action_rows: 3, ability_bars: 3, chat_width: 70, ..plain.first_pc() }), weak),
            Style::Controller => {
                let mut tabs = plain.chat_tabs;
                // on a phone the box is closed most of the time and its tabs with
                // it, so what a player must see stays in Main
                let routes: &[(Kind, u8)] = if phone { &[(Kind::Combat, 2)] } else { &[(Kind::Tells, 1), (Kind::Combat, 2), (Kind::System, 3)] };
                for &(kind, tab) in routes {
                    tabs[kind.index()] = tab;
                }
                let ui = ClientOptions { ability_bars: 3, stacked_bars: true, chat_always: !phone, chat_tabs: tabs, ..plain };
                raised(c.with_interface(ui), weak)
            }
        }
    }
}

/// `c` with item links on, and its two limits raised to the setups' least (one
/// already higher stays).
pub fn raised(c: ClientOptions, weak: bool) -> ClientOptions {
    let (slots, effects) = if weak { LIMITS_WEAK } else { LIMITS };
    ClientOptions {
        // both: a server may have links off until the player turns them on there
        item_links: true,
        item_links_here: true,
        entity_slots: c.entity_slots.max(slots),
        spell_effects: c.spell_effects.max(effects),
        ..c
    }
}

/// The setup marked Suggested: the Controller's on a phone or when a pad was
/// last used, else the PC's.
pub fn suggested(phone: bool, keyboard: bool) -> Style {
    if phone || !keyboard { Style::Controller } else { Style::Pc }
}

/// A touch-first device: the Android app, or one whose touch pad is up.
pub fn phone() -> bool {
    cfg!(target_os = "android") || crate::touch::used()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presets::Preset;

    #[test]
    fn each_setup_sets_what_it_says() {
        let was = ClientOptions { brightness: 3, hud_scale: 60, pc_mode: true, ..Default::default() };
        let pc = Style::Pc.apply(ClientOptions::default(), false, false);
        assert!(pc.pc_mode && pc.stacked_bars && pc.item_links && pc.item_links_here);
        assert_eq!((pc.pc_action_rows, pc.entity_slots, pc.spell_effects), (3, 96, 64));
        assert!(pc.chat_tabs.iter().filter(|&&t| t != 0).count() == 4, "Tells, Combat, System and LFG");
        let pad = Style::Controller.apply(was, false, false);
        assert!(!pad.pc_mode && pad.stacked_bars && pad.chat_always && pad.item_links_here);
        assert_eq!((pad.ability_bars, pad.spell_bar_layout, pad.chat_tabs), (3, crate::hudmenu::Layout::Stacked, pc.chat_tabs));
        assert_eq!(pad.brightness, 3, "what is no part of the interface stays");
        let og = Style::Original.apply(was, false, false);
        assert_eq!(og, ClientOptions { brightness: 3, ..Default::default() }, "the game's own");
        assert_eq!(Style::Same.apply(was, false, false), was);
    }

    /// The limits: at least the setups', less on a weak device, and never
    /// lower than they were.
    #[test]
    fn the_limits_are_only_raised() {
        let low = Preset::Low.apply(Default::default());
        for style in [Style::Pc, Style::Controller] {
            let c = style.apply(low, false, true);
            assert_eq!((c.entity_slots, c.spell_effects), (48, 56), "{style:?}");
            let c = style.apply(Preset::Ultra.apply(Default::default()), false, false);
            assert_eq!((c.entity_slots, c.spell_effects), (crate::settings::ENTITY_SLOTS_MAX, 96), "{style:?}");
        }
        assert_eq!(Style::Original.apply(low, false, true).entity_slots, 24);
    }

    /// A tell, a server's notice: never in a tab a phone keeps out of sight.
    #[test]
    fn a_phone_keeps_tells_in_main() {
        use crate::chat::Kind;
        let c = Style::Controller.apply(Default::default(), true, true);
        assert_eq!((c.chat_tabs[Kind::Tells.index()], c.chat_tabs[Kind::System.index()], c.chat_tabs[Kind::Combat.index()]), (0, 0, 2));
        assert!(!c.chat_always);
    }

    /// The Graphics menu still names the preset after a setup.
    #[test]
    fn a_setup_leaves_the_preset_its_name() {
        for (p, weak) in [(Preset::Low, true), (Preset::Medium, false), (Preset::High, false)] {
            let c = Style::Pc.apply(p.apply(Default::default()), false, weak);
            assert_eq!(Preset::of(&c), Some(p));
        }
        let odd = ClientOptions { entity_slots: 72, ..Preset::Medium.apply(Default::default()) };
        assert_eq!(Preset::of(&odd), None, "the control: a number of the player's own");
    }

    #[test]
    fn the_suggestion_follows_the_device() {
        assert_eq!(suggested(false, true), Style::Pc);
        assert_eq!(suggested(false, false), Style::Controller);
        assert_eq!(suggested(true, true), Style::Controller);
        for s in Style::ALL {
            assert_eq!(Style::from_key(s.key()), Some(s));
        }
    }
}
