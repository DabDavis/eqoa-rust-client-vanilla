//! The mod host's part of `Play` where there is no mod host (a page, Android): each call `Play` and its windows make
//! into `modplay` does nothing, or answers as the game alone would. The host's own file is `play.rs` (desktop systems).
use super::Play;

pub(crate) fn window_taken(_: &Play, _: i32) -> bool {
    false
}
pub(crate) fn loot_session_open(play: &Play) -> bool {
    play.mode == 1 && play.npcw.corpse.is_some()
}
pub(crate) fn merchant_session_open(play: &Play) -> bool {
    play.mode == 10 && play.npcw.shop.id.is_some()
}
pub(crate) fn bank_session_open(play: &Play) -> bool {
    play.mode == 11
}
pub(crate) fn bank_taken_tick(_: &mut Play, _: &crate::ui::Vui) -> bool {
    false
}
pub(super) fn hud_stale(_: &mut Play) -> bool {
    false
}
pub(crate) fn stat_figures_wanted() -> bool {
    false
}
pub(crate) fn number_tags_wanted() -> bool {
    false
}
pub(crate) fn craft_reply(_: &mut Play, _: &[u8]) -> bool {
    false
}
pub(crate) fn auction_reading() -> bool {
    false
}
pub(crate) fn merc_open_waits(_: &mut Play, _: i32) -> bool {
    false
}
pub(crate) fn server_window_blocked(_: &'static str) -> bool {
    false
}
pub(crate) fn fishing_start_blocked(_: &mut Play) -> bool {
    false
}
pub(crate) fn fishing_hidden_frame(_: &mut Play, _: &crate::walker::Walker) {}
pub(crate) fn divert_event(_: &mut Play) {}
pub(crate) fn mastery_node_kept(_: &Play) -> bool {
    false
}
pub(in crate::play) fn dropped(_: &mut Play) {}
pub(crate) fn trainer_from_host_clear() {}
pub(crate) fn take_trainer_from_host() -> bool {
    false
}
pub(crate) fn begin_iteration(_: &mut Play, _: bool) {}
pub(crate) fn apply_camera(_: &mut Play, _: &mut crate::walker::Walker) {}
pub(crate) fn npcw_requests(_: &Play, _: &mut Vec<crate::loot::LootOut>, _: &mut Vec<crate::merchant::MerchantOut>) {}
pub(crate) fn bank_requests(_: &Play, _: &mut Vec<crate::bank::BankOut>) {}
// The body is the desktop one.
pub(crate) fn chat_history_key(_: i32, _: bool) {}
pub(crate) fn chat_hidden_step(wnd: &mut crate::chat::WndChat, _dt: f32, _mode: i32) {
    if !crate::hideui::shows(crate::hideui::Part::Chat) {
        if wnd.mode != 0 {
            wnd.mode = 0;
        }
        wnd.set_scroll(0);
    }
}
