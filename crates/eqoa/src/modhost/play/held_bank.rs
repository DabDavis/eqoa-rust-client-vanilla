//! `pass` for the bank window (`eqoa.windows.pass`, `crate::modhost::api::window_sessions`): a child of `bankplay` (one
//! declaration line there), because the flag that makes the game open the bank window on the next step is private to
//! that module. See `held_npcw.rs`.
use super::Play;

/// The bank window opens, as 0x124D's handler leaves it when no mod holds the window.
pub(in crate::play) fn show_bank(play: &mut Play) {
    play.cues.push(crate::sound::Cue::Ui(15));
    play.bank.open = true;
    play.bank.state = 0;
    play.mode = 11;
}
