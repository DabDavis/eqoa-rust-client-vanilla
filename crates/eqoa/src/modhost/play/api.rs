//! What the host's observer and the game's loop reach for: event capture, the window and session helpers, the held-back
//! request sweeps, the camera, the atlas, the combat adapter. Moved out of `play.rs` (the observer shell, the host's
//! snapshot and the two key questions stay there); every name is still reached as `modplay::NAME`.
use super::dispatch::*;
use super::*;

#[cfg(desktop)]
#[derive(Clone, Copy)]
pub(super) struct CachedCycleView {
    pub(super) eye: glam::Vec3,
    pub(super) dir: glam::Vec3,
    pub(super) feet: f32,
    pub(super) vp: glam::Mat4,
}

#[cfg(desktop)]
#[derive(Clone, Copy, Debug)]
pub(super) enum PendingNpcwTx {
    LootOne { key: u32, count: i32 },
    LootAll,
    Buy { ware_key: u32, count: i32 },
    Sell { item_key: u32, count: i32 },
}

#[cfg(desktop)]
#[derive(Clone, Copy, Debug)]
pub(super) enum PendingBankTx {
    Move { from_bank: bool, item_key: u32, count: i32 },
    Money { dir: u8, amount: i32 },
}

#[cfg(desktop)]
#[derive(Clone, Copy, Debug)]
pub(super) struct PendingCameraReq {
    pub(super) mode: Option<i32>,
    pub(super) heading: Option<f32>,
    pub(super) pitch: Option<f32>,
    pub(super) distance: Option<f32>,
}

#[cfg(desktop)]
thread_local! {
    pub(super) static CACHED_CYCLE_VIEW: std::cell::Cell<Option<CachedCycleView>> = const { std::cell::Cell::new(None) };
    pub(super) static LOOT_BUSY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(super) static PENDING_NPCW_TX: std::cell::RefCell<Option<PendingNpcwTx>> = const { std::cell::RefCell::new(None) };
    pub(super) static PENDING_BANK_TX: std::cell::RefCell<Option<PendingBankTx>> = const { std::cell::RefCell::new(None) };
    pub(super) static PENDING_CAMERA: std::cell::Cell<Option<PendingCameraReq>> = const { std::cell::Cell::new(None) };
    /// `Play::mode` as the event now being applied found it (L4): a window already open natively
    /// before a packet is never taken over by that packet. -1 outside an event.
    pub(super) static MODE_BEFORE_EVENT: std::cell::Cell<i32> = const { std::cell::Cell::new(-1) };
}

#[cfg(desktop)]
pub(crate) enum BrokerReply {
    Assist(u32),
    AbilitySlot { index: u8, slot: u8 },
    AbilityClearBar,
    AbilityMoveIndex { from: u8, to: u8 },
    MasterLoot(bool),
    InvAdd { item_id: i64 },
    InvTook { sound: u8, in_shop: bool },
    LootOpen { mode_before: i32 },
    OpenLootRefused { code: &'static str, reason: String },
    MerchantOpen,
    BankOpen,
    LootOne { confirmed_key: Option<u32> },
    LootAll { corpse_before: Vec<(u32, i64)> },
    LootClose,
    LootBlocked(String, u8),
    TxCancel,
    BankMove {
        is_deposit: bool,
        added_item: Option<(i64, i64)>,
        withdrawn: Option<(u32, i64, i64)>,
    },
    BankMoney,
}

#[cfg(desktop)]
pub(crate) struct GameEventCapture {
    api: capture::ChangeCapture,
    a7: social::EventNote,
    broker_reply: Option<BrokerReply>,
    loot_inv_add: Option<(i64, i64)>,
}

#[cfg(desktop)]
pub(crate) fn begin_game_event(play: &Play, event: &net::session::Event) -> GameEventCapture {
    MODE_BEFORE_EVENT.with(|m| m.set(play.mode));
    // The item links a chat line carries are told with the event before it
    if let net::session::Event::ChatLinks(links) = event {
        let spans: Vec<(u16, u16, u32)> = links.iter().map(|l| (l.start, l.len, l.id)).collect();
        crate::modhost::api::start_chat::stash_links(&spans);
    } else {
        crate::modhost::api::start_chat::event_boundary();
    }
    // What a dialog or offer this packet brings looks like before the game handles it
    dialogs::pre_event(play, event);
    // What a held trade, duel or blacksmith looks like before the packet
    trade::pre_event(play, event);
    merc_dye_fishing::pre_event(play, event);
    let api = capture::begin_game_event(play, event);
    if matches!(
        event,
        net::session::Event::WorldEntry { .. }
            | net::session::Event::Teleport { .. }
            | net::session::Event::Disconnected(_)
    ) {
        // Clear `merc_dye_fishing::LOCAL` right after `api_capture` / `window_takeover::release_all` has ended any
        // held sessions (same-world teleports and respawns never set `play.world_change`); on world entry / teleport,
        // queue Cancel for any held dye picker just as the native picker cancels when mode becomes 0
        merc_dye_fishing::world_changed(!matches!(event, net::session::Event::Disconnected(_)));
    }
    let a7 = social::begin_event(play, event);
    if let net::session::Event::MasterLoot(m) = event {
        crate::modhost::api::broker::set_master_loot(m.is_some());
        crate::modhost::api::raid::set_master_loot_detail(m.clone());
    } else if matches!(
        event,
        net::session::Event::Opcode { op: 0x0016 | 0x0018, .. }
            | net::session::Event::WorldEntry { .. }
            | net::session::Event::Teleport { .. }
            | net::session::Event::Disconnected(_)
    ) {
        crate::modhost::api::raid::set_master_loot_detail(None);
        if !matches!(event, net::session::Event::Opcode { .. }) {
            crate::modhost::api::raid::reset();
        }
    }
    let loot_inv_add = match event {
        net::session::Event::InvAdd(item) => Some((item.item.id, item.quantity)),
        _ => None,
    };
    let check_reopen = matches!(
        event,
        net::session::Event::Opcode {
            op: 0x0018 | 0x0085,
            ..
        }
    );
    let broker_reply = if crate::modhost::api::broker::has_in_flight() || check_reopen {
        match event {
            net::session::Event::Assist(id) => Some(BrokerReply::Assist(*id)),
            net::session::Event::AbilitySlot { index, slot, .. } => {
                Some(BrokerReply::AbilitySlot {
                    index: *index,
                    slot: *slot,
                })
            }
            net::session::Event::AbilityClearBar { .. } => Some(BrokerReply::AbilityClearBar),
            net::session::Event::AbilityMoveIndex { from, to, .. } => {
                Some(BrokerReply::AbilityMoveIndex {
                    from: *from,
                    to: *to,
                })
            }
            net::session::Event::MasterLoot(m) => Some(BrokerReply::MasterLoot(m.is_some())),
            net::session::Event::InvAdd(item) => Some(BrokerReply::InvAdd {
                item_id: item.item.id,
            }),
            net::session::Event::InvTook { sound, .. } => Some(BrokerReply::InvTook {
                sound: *sound,
                in_shop: play.npcw.shop.id.is_some() && *sound != 0,
            }),
            net::session::Event::Opcode { op: 0x0018, .. } => Some(BrokerReply::LootOpen { mode_before: play.mode }),
            // the live server's answer to a corpse asked for from too far (no 0x0085; a log of the live game)
            net::session::Event::Chat(text, _)
                if text.trim() == "Out of range." && crate::modhost::api::broker::open_loot_in_flight() =>
            {
                Some(BrokerReply::OpenLootRefused { code: "out_of_range", reason: text.trim().to_string() })
            }
            net::session::Event::Opcode { op: 0x00B7, .. } => Some(BrokerReply::MerchantOpen),
            net::session::Event::Opcode { op: 0x124D, .. } => Some(BrokerReply::BankOpen),
            net::session::Event::Opcode { op: 0x0019, data } => {
                let confirmed_key = data.first().copied().and_then(|slot| {
                    play.npcw
                        .corpse
                        .as_ref()
                        .and_then(|c| c.items.get(slot as usize))
                        .map(|it| it.inv_index)
                });
                Some(BrokerReply::LootOne { confirmed_key })
            }
            net::session::Event::Opcode { op: 0x001A, .. } => {
                let corpse_before: Vec<(u32, i64)> = play
                    .npcw
                    .corpse
                    .as_ref()
                    .map(|c| c.items.iter().map(|it| (it.inv_index, it.quantity)).collect())
                    .unwrap_or_default();
                Some(BrokerReply::LootAll { corpse_before })
            }
            net::session::Event::Opcode { op: 0x0016, .. } => Some(BrokerReply::LootClose),
            net::session::Event::Opcode { op: 0x0085, data } => {
                let code = data.first().copied().unwrap_or(0);
                let word_id = match code {
                    1 => Some(673),
                    2 => Some(674),
                    3 => Some(675),
                    _ => None,
                };
                let reason = word_id
                    .and_then(|id| {
                        play.words
                            .as_ref()
                            .map(|w| w.get(id, 0))
                            .filter(|s| !s.is_empty())
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| match code {
                        1 => "That corpse is too far away.".into(),
                        2 => "Someone else is already looting that corpse.".into(),
                        3 => "You cannot loot that corpse.".into(),
                        _ => "Loot blocked by server.".into(),
                    });
                Some(BrokerReply::LootBlocked(reason, code))
            }
            net::session::Event::Opcode { op: 0x00D7, .. } => Some(BrokerReply::TxCancel),
            net::session::Event::Opcode { op: 0x1250, data } => {
                let mut r = net::stream::Reader::new(data);
                let slot = r.u8() as usize;
                let n = r.signed() as i64;
                let withdrawn = (!r.error)
                    .then(|| play.dump.bank.items.items.get(slot))
                    .flatten()
                    .map(|it| (it.inv_index, it.item.id, n));
                Some(BrokerReply::BankMove {
                    is_deposit: false,
                    added_item: None,
                    withdrawn,
                })
            }
            net::session::Event::Opcode { op: 0x1251, data } => {
                let mut r = net::stream::Reader::new(data);
                let item = net::dump::read_net_item(&mut r);
                Some(BrokerReply::BankMove {
                    is_deposit: true,
                    added_item: Some((item.item.id, item.quantity)),
                    withdrawn: None,
                })
            }
            net::session::Event::Opcode { op: 0x1253, .. } => Some(BrokerReply::BankMoney),
            _ => None,
        }
    } else {
        None
    };
    GameEventCapture {
        api,
        a7,
        broker_reply,
        loot_inv_add,
    }
}

thread_local! {
    static TRAINER_BY_HOST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// The Summary was opened by a mod (the `summary`, `trainer` or `skills` window): closed, it goes back to the world, not
/// to the start menu (`Play`'s close of the trainer asks `take_trainer_from_host`).
pub(crate) fn trainer_opened_by_host() {
    TRAINER_BY_HOST.with(|f| f.set(true));
}
/// The game's own opening of the Summary (`OpenTrainer`) is not a mod's.
pub(crate) fn trainer_from_host_clear() {
    TRAINER_BY_HOST.with(|f| f.set(false));
}
/// Whether the Summary being closed was opened by a mod; the answer is given once.
pub(crate) fn take_trainer_from_host() -> bool {
    TRAINER_BY_HOST.with(|f| f.replace(false))
}

/// Right after the game handled a packet and before its window state is read (`end_game_event`), a dialog or
/// offer the packet opened or queued is taken for the mod that holds its kind. The one upstream line for A2.
#[cfg(desktop)]
pub(crate) fn divert_event(play: &mut Play) {
    dialogs::post_event(play);
    trade::post_event(play);
    merc_dye_fishing::post_event(play);
}

/// Number Colors' tags (`Session::agree_number_tags`) are asked for while an enabled mod listens to `combat.hit`, whatever
/// the player's Number Colors rows say: the tag is the only thing that tells a pet's or mercenary's hit from the player's
/// (`combat.hit.by_player`). Asking changes only what the server appends to each figure (one byte); the colour a figure
/// is drawn in stays the row's (`numcolor::rgb`: Default is the game's own). The one upstream line for it.
#[cfg(desktop)]
pub(crate) fn number_tags_wanted() -> bool {
    crate::modhost::api::events::interested("combat.hit")
}

/// The Stat Window's offense and defense figures (`Session::agree_stat_figures`) are asked for while a mod holds the
/// game's Stat Window back (`hud.hide("stat_window")`), whatever the player's own Stat Window setting says: the mod draws
/// its own and reads `eqoa.player.stats().figures`, and F4 and `/stats` do nothing while it holds the window, so the
/// setting cannot be turned on from the game. A server that turns the window off (`qol::STAT_CAPS`) is not asked, and
/// the player's "Use the game's windows" gives the game's window back (`stat_window_visible`). The one upstream line for it.
#[cfg(desktop)]
pub(crate) fn stat_figures_wanted() -> bool {
    !crate::settings::qol::off(crate::settings::qol::STAT_CAPS) && !crate::hud::modhud::stat_window_visible()
}

#[cfg(desktop)]
pub(crate) fn end_game_event(play: &Play, capture: GameEventCapture) {
    MODE_BEFORE_EVENT.with(|m| m.set(-1));
    capture::end_game_event(play, capture.api);
    social::end_event(play, capture.a7);
    if let Some((item_id, qty)) = capture.loot_inv_add {
        capture::items::note_loot_inv_add(item_id, qty);
    }
    match capture.broker_reply {
        Some(BrokerReply::Assist(id)) => {
            crate::modhost::api::broker::resolve_server_assist(id);
        }
        Some(BrokerReply::AbilitySlot { index, slot }) => {
            crate::modhost::api::broker::resolve_server_ability_slot(index, slot);
        }
        Some(BrokerReply::AbilityClearBar) => {
            crate::modhost::api::broker::resolve_server_ability_clear();
        }
        Some(BrokerReply::AbilityMoveIndex { from, to }) => {
            crate::modhost::api::broker::resolve_server_ability_move(from, to);
        }
        Some(BrokerReply::MasterLoot(active)) => {
            crate::modhost::api::broker::set_master_loot(active);
        }
        Some(BrokerReply::InvAdd { item_id }) => {
            crate::modhost::api::broker::mark_loot_inv_added(item_id);
            let inv_total: i64 = play
                .dump
                .inventory
                .items
                .iter()
                .filter(|it| it.item.id == item_id)
                .map(|it| it.quantity)
                .sum();
            crate::modhost::api::broker::resolve_server_merchant_buy(
                item_id,
                !play.npcw.shop.pending,
                inv_total,
            );
        }
        Some(BrokerReply::InvTook { sound, in_shop }) => {
            if in_shop || (play.npcw.shop.id.is_some() && sound != 0) {
                crate::modhost::api::window_takeover::touch_hidden_session(
                    crate::modhost::api::window_takeover::TakeoverKind::Merchant,
                );
                crate::modhost::api::broker::resolve_server_merchant_sell(
                    !play.npcw.shop.pending,
                    |key| {
                        play.dump
                            .inventory
                            .items
                            .iter()
                            .find(|it| it.inv_index == key)
                            .map_or(0, |it| it.quantity)
                    },
                );
            }
        }
        Some(BrokerReply::LootOne { confirmed_key }) => {
            LOOT_BUSY.with(|b| b.set(false));
            crate::modhost::api::window_takeover::touch_hidden_session(
                crate::modhost::api::window_takeover::TakeoverKind::Loot,
            );
            if confirmed_key.is_some()
                || crate::modhost::api::broker::is_player_activity(
                    crate::modhost::api::broker::Subsystem::Loot,
                )
            {
                crate::modhost::api::broker::resolve_server_loot_one(
                    confirmed_key,
                    Some(true),
                    None,
                    |k| {
                        play.npcw
                            .corpse
                            .as_ref()
                            .and_then(|c| c.items.iter().find(|it| it.inv_index == k))
                            .map_or(0, |it| it.quantity)
                    },
                );
            }
        }
        Some(BrokerReply::LootAll { corpse_before }) => {
            LOOT_BUSY.with(|b| b.set(false));
            crate::modhost::api::window_takeover::touch_hidden_session(
                crate::modhost::api::window_takeover::TakeoverKind::Loot,
            );
            let corpse_after: Vec<(u32, i64)> = play
                .npcw
                .corpse
                .as_ref()
                .map(|c| c.items.iter().map(|it| (it.inv_index, it.quantity)).collect())
                .unwrap_or_default();
            let state_changed = !corpse_before.is_empty() && corpse_after != corpse_before;
            crate::modhost::api::broker::resolve_server_loot_all(
                Some(true),
                None,
                state_changed,
            );
        }
        Some(BrokerReply::OpenLootRefused { code, reason }) => {
            tlog!("takeover: the server refused the corpse open: {reason}");
            let _ = crate::modhost::loot_open::note_refusal(crate::modhost::loot_open::Refusal::OutOfRange, open_waits);
            crate::modhost::api::window_takeover::clear_pending_open(
                crate::modhost::api::window_takeover::TakeoverKind::Loot,
            );
            crate::modhost::api::broker::resolve_server_open_loot_refused(code, &reason);
        }
        // the game turns a corpse's list away when another of its windows is up (`npcw` 0x0018 outside mode 0
        // answers 0x0016): the open is refused at once, never left waiting (upstream's mercenary windows and dye
        // picker, modes 61 to 63, are such windows)
        Some(BrokerReply::LootOpen { mode_before })
            if mode_before != 0 && crate::modhost::api::broker::open_loot_in_flight() =>
        {
            tlog!("takeover: corpse list turned away by the game (mode {mode_before}: another window is up); the open is refused");
            crate::modhost::loot_open::drop_probe();
            crate::modhost::api::window_takeover::clear_pending_open(
                crate::modhost::api::window_takeover::TakeoverKind::Loot,
            );
            crate::modhost::api::broker::resolve_server_open_loot_refused(
                "busy",
                "another game window was open; the corpse was closed",
            );
        }
        Some(BrokerReply::LootOpen { .. }) => {
            crate::modhost::loot_open::note_list_reply(capture::items::loot_source_named(), open_waits);
            crate::modhost::api::window_takeover::touch_hidden_session(
                crate::modhost::api::window_takeover::TakeoverKind::Loot,
            );
            let is_empty = play
                .npcw
                .corpse
                .as_ref()
                .is_none_or(|c| c.items.is_empty());
            let opened_corpse_id = capture::items::current_loot_source_id(play);
            crate::modhost::api::broker::resolve_server_loot_open(
                opened_corpse_id,
                is_empty,
            );
        }
        Some(BrokerReply::LootClose) => {
            LOOT_BUSY.with(|b| b.set(false));
            crate::modhost::api::broker::set_master_loot(false);
            crate::modhost::api::raid::set_master_loot_detail(None);
            crate::modhost::api::broker::resolve_server_loot_close();
        }
        Some(BrokerReply::MerchantOpen) => {
            crate::modhost::api::window_takeover::touch_hidden_session(
                crate::modhost::api::window_takeover::TakeoverKind::Merchant,
            );
            crate::modhost::api::broker::resolve_server_talk_open(
                crate::modhost::api::broker::TalkKind::Merchant,
                play.npcw.shop.id,
            );
        }
        Some(BrokerReply::BankOpen) => {
            crate::modhost::api::window_takeover::touch_hidden_session(
                crate::modhost::api::window_takeover::TakeoverKind::Bank,
            );
            crate::modhost::api::broker::resolve_server_talk_open(
                crate::modhost::api::broker::TalkKind::Bank,
                None,
            );
        }
        Some(BrokerReply::LootBlocked(reason, code)) => {
            LOOT_BUSY.with(|b| b.set(false));
            use crate::modhost::loot_open::Refusal;
            let kind = match code {
                1 => Refusal::OutOfRange,
                2 => Refusal::Understood,
                _ => Refusal::Unclear,
            };
            if crate::modhost::loot_open::note_refusal(kind, open_waits) {
                // the by-id open was refused without a reason: the old request goes out at the next step and the
                // mod's open stays in flight (it ends with that request's answer)
                tlog!("takeover: the server refused the by-id corpse open without a reason ({reason}); asking the old way");
            } else {
                crate::modhost::api::window_takeover::clear_pending_open(
                    crate::modhost::api::window_takeover::TakeoverKind::Loot,
                );
                crate::modhost::api::broker::resolve_server_loot_blocked(Some(&reason));
            }
        }
        Some(BrokerReply::TxCancel) => {
            LOOT_BUSY.with(|b| b.set(false));
            crate::modhost::api::broker::resolve_server_d7();
        }
        Some(BrokerReply::BankMove {
            is_deposit,
            added_item,
            withdrawn,
        }) => {
            crate::modhost::api::window_takeover::touch_hidden_session(
                crate::modhost::api::window_takeover::TakeoverKind::Bank,
            );
            crate::modhost::api::broker::resolve_server_bank_move(
                is_deposit,
                play.bank.state == 0,
                added_item,
                withdrawn,
                |key| {
                    play.dump
                        .bank
                        .items
                        .items
                        .iter()
                        .find(|it| it.inv_index == key)
                        .map_or(0, |it| it.quantity)
                },
            );
        }
        Some(BrokerReply::BankMoney) => {
            crate::modhost::api::broker::resolve_server_bank_money(
                play.bank.state == 0,
                play.dump.player.p38,
            );
        }
        None => {}
    }
}
#[cfg(desktop)]
pub(super) struct NoopRaster;
#[cfg(desktop)]
impl vi::ui::Raster for NoopRaster {
    fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
    fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
    fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
    fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
    fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
    fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
    fn string_width(&self, _: &[u16]) -> i32 { 0 }
    fn point_size(&self) -> i32 { 12 }
    fn viewport(&self) -> [i32; 4] { [0, 0, 639, 447] }
    fn set_viewport(&mut self, _: [i32; 4]) {}
}

pub(crate) fn window_taken(play: &Play, mode: i32) -> bool {
    #[cfg(desktop)]
    {
        use crate::modhost::api::window_takeover::{self, TakeoverKind};
        if !window_takeover::has_activity() {
            return false;
        }
        let Some(kind) = TakeoverKind::from_mode(mode) else {
            return false;
        };
        // L4: the window was already open natively before this packet: it is the player's
        if MODE_BEFORE_EVENT.with(std::cell::Cell::get) == mode {
            tlog!(
                "takeover: {} window left to the game (already open before the reply)",
                kind.name()
            );
            return false;
        }
        let observed_target = match kind {
            TakeoverKind::Loot => crate::modhost::loot_source::peek_single(),
            TakeoverKind::Merchant => play.npcw.shop.id,
            _ => None,
        };
        let fallback_player_target = (play.target != u32::MAX).then_some(play.target);
        let decision = window_takeover::decide_open(
            kind,
            observed_target,
            fallback_player_target,
            play.self_at.map(|(p, _)| p),
        );
        // always on, like the game's own packet lines, so the log explains a window that did or did not show
        match decision {
            window_takeover::OpenDecision::NoHolder => {}
            window_takeover::OpenDecision::Accepted(why) => tlog!(
                "takeover: {} window HIDDEN for the mod ({why}; observed {observed_target:?}, player target {fallback_player_target:?})",
                kind.name()
            ),
            window_takeover::OpenDecision::Declined(why) => tlog!(
                "takeover: {} window left to the game ({why}; observed {observed_target:?}, player target {fallback_player_target:?})",
                kind.name()
            ),
        }
        decision.accepted()
    }
}

pub(crate) fn bank_taken_tick(play: &mut Play, vui: &crate::ui::Vui) -> bool {
    #[cfg(desktop)]
    {
        use crate::modhost::api::window_takeover;
        if play.mode != 0 || !window_takeover::has_activity() {
            return false;
        }
        let Some(banker_id) = window_takeover::hidden_bank_session() else {
            return false;
        };
        let saved_target = play.target;
        if banker_id != u32::MAX {
            play.target = banker_id;
        }
        play.mode = 11;
        let mut noop = NoopRaster;
        play.run_bank(vui, &mut noop);
        play.mode = 0;
        if banker_id != u32::MAX {
            play.target = saved_target;
        }
        true
    }
}

pub(crate) fn loot_session_open(play: &Play) -> bool {
    #[cfg(desktop)]
    {
        (play.mode == 1
            || crate::modhost::api::window_takeover::is_hidden_active(
                crate::modhost::api::window_takeover::TakeoverKind::Loot,
            ))
            && play.npcw.corpse.is_some()
    }
}

pub(crate) fn merchant_session_open(play: &Play) -> bool {
    #[cfg(desktop)]
    {
        (play.mode == 10
            || crate::modhost::api::window_takeover::is_hidden_active(
                crate::modhost::api::window_takeover::TakeoverKind::Merchant,
            ))
            && play.npcw.shop.id.is_some()
    }
}

pub(crate) fn bank_session_open(play: &Play) -> bool {
    #[cfg(desktop)]
    {
        play.mode == 11
            || crate::modhost::api::window_takeover::is_hidden_active(
                crate::modhost::api::window_takeover::TakeoverKind::Bank,
            )
    }
}

#[cfg(desktop)]
fn close_hidden_session(
    play: &mut Play,
    kind: crate::modhost::api::window_takeover::TakeoverKind,
    owed: crate::modhost::api::window_takeover::OwedClose,
) {
    use crate::modhost::api::window_takeover::TakeoverKind;
    if !owed.had_session {
        // released with no hidden session up: there is nothing of the mod's to close or to send
        tlog!(
            "takeover: {} released with no hidden session ({}); nothing to close",
            kind.name(),
            owed.reason
        );
        return;
    }
    match kind {
        TakeoverKind::Loot => {
            // one 0x0016 per session, and none when the server already closed the corpse (its own 0x0016 cleared it)
            let sent = play.npcw.corpse.is_some();
            if sent {
                play.session.send_opcode(0x0016);
            }
            tlog!(
                "takeover: loot hidden session closed ({}); 0x0016 {}",
                owed.reason,
                if sent {
                    "sent"
                } else {
                    "not sent: the server had closed the corpse"
                }
            );
            if sent {
                crate::modhost::loot_open::mark_close("mod");
                let _ = play.npcw_opcode(0x0016, &[]);
            }
            LOOT_BUSY.with(|b| b.set(false));
            crate::modhost::api::broker::set_master_loot(false);
            crate::modhost::api::raid::set_master_loot_detail(None);
            crate::modhost::loot_source::closed();
        }
        TakeoverKind::Merchant => {
            tlog!("takeover: merchant hidden session closed ({})", owed.reason);
            crate::play::npcw::held::merchant_mut(&mut play.npcw).visible = false;
            play.npcw.shop = Default::default();
        }
        TakeoverKind::Bank => {
            tlog!("takeover: bank hidden session closed ({})", owed.reason);
            play.bank.state = 0;
        }
        _ => {}
    }
}

#[cfg(desktop)]
fn sync_hidden_sessions(play: &mut Play) {
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    if !window_takeover::has_activity() {
        return;
    }
    let self_pos = play.self_at.map(|(p, _)| p);
    // the opens a mod's request still waits for: a pending claim without one (refused, timed out,
    // cancelled) is dropped, so it can never claim a window the player opens (M2)
    let waiting = crate::modhost::api::broker::open_requests_waiting();
    // the server closes a corpse after every take (0x0016) and the holder's batch is waiting for it to be listed
    // again: that close is part of the cycle, not the end of the session
    let reopen_expected = waiting.iter().any(|(_, kinds)| kinds[TakeoverKind::Loot as usize]);
    window_takeover::sync_sessions_with(
        |kind, _target_id, opened_pos| {
            // only the player's own walk since the open ends a session (never how far the corpse or NPC
            // was when it opened: the server decides what it allows, and a far corpse must still show)
            match kind {
                TakeoverKind::Loot if play.npcw.corpse.is_none() && !reopen_expected => {
                    return Err("the server closed the corpse");
                }
                TakeoverKind::Merchant if play.npcw.shop.id.is_none() => {
                    return Err("the merchant session is gone");
                }
                _ => {}
            }
            if let Some(pos) = self_pos {
                if let Some(orig) = opened_pos
                    && ee::lt(625.0, ee_dist_sq(pos, orig))
                {
                    return Err("walked away (more than 25 units)");
                }
            }
            Ok(())
        },
        |vm, kind| {
            waiting
                .iter()
                .any(|(w_vm, kinds)| *w_vm == vm && kinds[kind as usize])
        },
    );
    // M3: an ended session's close waits while a native window is up (it would disturb it) and
    // is sent the moment none is; it is never forgotten
    if play.mode == 0 {
        let owed = window_takeover::take_owed_closes();
        for kind in TakeoverKind::ALL {
            if let Some(o) = owed[kind as usize] {
                close_hidden_session(play, kind, o);
            }
        }
        // M1: the mod is done: the player's own target comes back, unless they chose another
        let restores = window_takeover::take_restorable(|vm| {
            crate::modhost::api::broker::vm_is_idle(vm)
        });
        for r in restores {
            let prev_ok = play
                .entities
                .slots
                .iter()
                .flatten()
                .any(|e| e.id == r.prev && play.in_scene(e) && e.p18 & 2 == 0);
            if play.target == r.mod_target && prev_ok {
                play.target_id(r.prev);
            }
        }
    }
}

/// Whether the mod's `open_loot` for `corpse` is still waiting for the server (what a by-id probe may be judged by).
#[cfg(desktop)]
fn open_waits(vm: u64, corpse: u32) -> bool {
    crate::modhost::api::broker::open_loot_waiting(vm, corpse)
}

/// The loot request (0x0015) for `corpse_id` itself, with no target set first: what `Play::attack_press` sends for a
/// targeted corpse, minus the target (`loot_by_id`). The request is noted as the client's own, as `attack_press` notes it.
#[cfg(desktop)]
pub(crate) fn send_loot_request_by_id(play: &mut Play, corpse_id: u32) {
    crate::modhost::loot_requested(corpse_id);
    let mut w = net::stream::Writer::op(0x0015);
    w.u32(corpse_id);
    play.session.send(&w.data);
}

/// The by-id open got no usable answer: ask again the old way (target the corpse, loot, the target comes back later).
#[cfg(desktop)]
fn retry_open_the_old_way(play: &mut Play, fb: crate::modhost::loot_open::Fallback) {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    let valid = play
        .entities
        .slots
        .iter()
        .flatten()
        .any(|e| e.id == fb.corpse && play.in_scene(e) && (e.p18 & 1 != 0) && (e.p18 & 2 != 0));
    if !valid || !matches!(play.mode, 0 | 38) || play.is_dead() || play.control_client().casting {
        // nothing can be sent: the mod's open ends now with the reason, and nothing was tried the old way, so the method is
        // undecided again instead of left on a fallback nobody tried
        tlog!("takeover: by-id fallback for corpse {:#x}: the corpse or the player is not ready; the open is refused", fb.corpse);
        crate::modhost::loot_open::abandon_fallback(fb.corpse);
        window_takeover::clear_pending_open(window_takeover::TakeoverKind::Loot);
        let (code, reason) = if valid {
            ("not_ready", "cannot open corpse right now")
        } else {
            ("not_found", "the corpse is no longer in the scene")
        };
        action_broker::resolve_server_open_loot_refused(code, reason);
        return;
    }
    // the first request's late answer, if any, still names this corpse; nothing is waiting but this one
    crate::modhost::loot_source::clear();
    if play.target != fb.corpse {
        let prev = play.target;
        play.target_id(fb.corpse);
        window_takeover::note_retarget(fb.vm, prev, fb.corpse);
    }
    let _ = window_takeover::arm_pending_open(window_takeover::TakeoverKind::Loot, fb.vm, fb.corpse);
    tlog!("takeover: fallback open_loot -> corpse {:#x}, opcode 0x0015 after targeting it", fb.corpse);
    play.attack_press();
    crate::modhost::loot_open::note_sent_retarget(fb.vm, fb.corpse);
    action_broker::set_open_loot_method(fb.corpse, "retarget");
}

pub(crate) fn begin_iteration(_play: &mut Play, _game_step: bool) {
    // others' power is asked for by upstream's Power Bars row alone (`settings::power_bars`);
    // a second request here would contradict it every frame
    #[cfg(desktop)]
    {
        sync_hidden_sessions(_play);
        social::hide_taken_requests(_play);
        windows::tick(_play);
        start_chat::tick(_play);
        world_map::tick(_play);
        social::tick(_play);
        trade::tick(_play);
        dialogs::tick(_play);
        craft::tick(_play, _game_step);
        merc_dye_fishing::tick(_play, _game_step);
        mail_auction::tick(_play, _game_step);
        capture::character::tick(_play);
        if crate::modhost::api::core::capture_requested()
            || crate::modhost::api::window_takeover::has_activity()
        {
            super::super::raidplay::held::snapshot_raid(_play);
        }
        // the change events of crafting, mail, the auction, the raid and the factions: one a step each
        crate::modhost::api::change_events::flush();
        // a mod's text box takes the character's stops (an attack, autorun, a follow); the chat line is not one: the
        // game's own chat box keeps them going, so a mod's line does too
        if crate::modhost::ui::input::is_text_capture_active() && !start_chat::chat_line_open() {
            _play.attack_release();
            _play.info_up = false;
            _play.aim_hold = false;
            _play.autorun = false;
            _play.following = false;
        }
        let has_pet = _play.pet_id != u32::MAX;
        let effects_height = if has_pet {
            crate::hud::pet_effects_height(_play.pet_effects().len())
        } else {
            0
        };
        // the PC interface draws the pet at its own place (`hud.rs` PC_PET_AT), not under the group or raid
        let pet_y = if crate::settings::pc_mode() {
            93
        } else if _play.group.raid.is_empty() {
            93 + ((_play.group.count() as i32 - 1) * 48).max(0)
        } else {
            let below = if has_pet {
                crate::raidlist::PET_H + effects_height
            } else {
                0
            };
            crate::raidlist::Fit::under(_play.group.raid.len(), below).bounds([20, 93])[3] + 2
        };
        // Hud's effect strip begins at y=48; an unbuffed pet panel ends at 46.
        let pet_h = if !has_pet {
            0
        } else if effects_height == 0 {
            46
        } else {
            48 + effects_height
        };
        crate::modhost::ui::hud_layout::set_hud_state(
            _play.right_hud_up(),
            _play.right_hud_up(),
            _play.group.in_group && !_play.group.raid.is_empty(),
            pet_y,
            pet_h,
        );
        let snapshot = native_action_snapshot(_play);
        crate::modhost::api::broker::update_native_snapshot(snapshot);
        crate::modhost::api::core::iteration(_game_step);
        if _game_step {
            // only against pins the map has read: a fresh map after a login holds none yet
            if _play.map.api_waypoints_loaded() {
                crate::modhost::api::map_waypoint::reconcile(|world| _play.map.waypoint(world));
            }
            if let Some(pending) = PENDING_BANK_TX.with(|b| {
                if !bank_session_open(_play) {
                    b.borrow_mut().take()
                } else {
                    None
                }
            }) {
                let kind = match pending {
                    PendingBankTx::Move { .. } => "bank_move",
                    PendingBankTx::Money { .. } => "bank_money",
                };
                crate::modhost::api::broker::resolve_in_flight_window_closed(
                    kind,
                    "bank window is not open",
                );
            }
            if let Some(pending) = PENDING_NPCW_TX.with(|p| {
                let mut b = p.borrow_mut();
                match *b {
                    Some(PendingNpcwTx::LootOne { .. })
                        if !loot_session_open(_play) =>
                    {
                        b.take()
                    }
                    Some(PendingNpcwTx::LootAll)
                        if !loot_session_open(_play) =>
                    {
                        b.take()
                    }
                    Some(PendingNpcwTx::Buy { .. } | PendingNpcwTx::Sell { .. })
                        if !merchant_session_open(_play) =>
                    {
                        b.take()
                    }
                    _ => None,
                }
            }) {
                let (kind, msg) = match pending {
                    PendingNpcwTx::LootOne { .. } => ("loot", "corpse window is not open"),
                    PendingNpcwTx::LootAll => ("loot_all", "corpse window is not open"),
                    PendingNpcwTx::Buy { .. } => ("buy", "merchant window is not open"),
                    PendingNpcwTx::Sell { .. } => ("sell", "merchant window is not open"),
                };
                crate::modhost::api::broker::resolve_in_flight_window_closed(
                    kind, msg,
                );
            }
            let ready = _play.in_world_now();
            if crate::modhost::api::broker::take_loot_timeout_expired() {
                LOOT_BUSY.with(|b| b.set(false));
            }
            // a by-id corpse open that nobody answers, or that the server refused without a reason, goes out again the
            // old way (target the corpse, loot) for the rest of the session
            crate::modhost::loot_open::step();
            let fallback = crate::modhost::loot_open::take_retry().or_else(|| {
                crate::modhost::loot_open::poll_timeout(|vm, corpse| {
                    crate::modhost::api::broker::open_loot_waiting(vm, corpse)
                })
            });
            if let Some(fb) = fallback {
                retry_open_the_old_way(_play, fb);
            }
            // a corpse opened by id is not the player's target: it is the one the mod asked for
            let by_id_corpse = crate::modhost::api::window_takeover::by_id_corpse().filter(|id| {
                _play
                    .entities
                    .slots
                    .iter()
                    .flatten()
                    .any(|e| e.id == *id && e.p18 & 2 != 0)
            });
            let corpse_target = by_id_corpse.or_else(|| {
                (_play.target != 0
                    && _play
                        .entities
                        .slots
                        .iter()
                        .flatten()
                        .any(|e| e.id == _play.target && e.p18 & 2 != 0))
                .then_some(_play.target)
            });
            crate::modhost::api::broker::set_corpse_target_id(corpse_target);
            if _play.map.open || _play.mode == 38 {
                crate::modhost::api::broker::abort_corpse_reopen(
                    "not_ready",
                    "stopped: map or camera open",
                );
            } else if ready && _play.mode != 0 && _play.mode != 1 {
                crate::modhost::api::broker::abort_corpse_reopen(
                    "window_closed",
                    "stopped: non-play mode active",
                );
            } else if ready
                && _play.mode == 0
                && let Some((reopen_vm, reopen_cid)) =
                    crate::modhost::api::broker::take_corpse_reopen_ask()
                && corpse_target == Some(reopen_cid)
            {
                if by_id_corpse == Some(reopen_cid) {
                    // the session was opened by id: the corpse is asked for again by id, the target stays as it is
                    let _ = crate::modhost::api::window_takeover::arm_pending_open_by_id(reopen_vm, reopen_cid);
                    send_loot_request_by_id(_play, reopen_cid);
                } else {
                    let _ = crate::modhost::api::window_takeover::arm_pending_open(
                        crate::modhost::api::window_takeover::TakeoverKind::Loot,
                        reopen_vm,
                        reopen_cid,
                    );
                    _play.attack_press();
                }
            }
            let wheel = crate::modhost::ui::pointer::take_wheel();
            if ready && wheel != 0.0 {
                _play.map.mini_wheel(wheel);
            }
            crate::modhost::api::broker::step_tick(snapshot, |kind| {
                dispatch_broker_action(_play, kind)
            });
            discard_expired_staged();
            let reqs = crate::modhost::api::actions::take_action_requests();
            drain_released_waypoints(_play);
            if ready {
                if reqs.map && crate::settings::map() && _play.addon_input_available() {
                    if !world_map::open_for_mod(_play) {
                        _play.map.show();
                    }
                }
                if reqs.assist && matches!(_play.mode, 0 | 38) {
                    _play.assist_target();
                }
                if reqs.summary
                    && _play.mode == 0
                    && !_play.map.open
                    && !crate::modhost::ui::input::is_text_capture_active()
                    && !_play.search.open
                    && _play.typing.is_none()
                    && _play.death.is_none()
                {
                    _play.trainer_open = true;
                    trainer_opened_by_host();
                    _play.mode = 12;
                }
            }
            if !ready {
                LOOT_BUSY.with(|b| b.set(false));
                PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                PENDING_BANK_TX.with(|b| *b.borrow_mut() = None);
                PENDING_CAMERA.with(|c| c.set(None));
                crate::modhost::api::chat_out::cancel_outgoing_chat(
                    "world became unavailable before queued chat could be sent",
                );
            } else if _play.mode != 60 {
                for msg in crate::modhost::api::chat_out::take_outgoing_chat() {
                    if !crate::modhost::api::chat_out::report_route(&msg) {
                        _play.chat_line(&msg);
                    }
                }
            }
        }
    }
}

/// Called from upstream's `impl Drop for Play`: the session recorder writes
/// what is still queued before the world goes.
pub(in crate::play) fn dropped(_play: &mut Play) {
    // a mod disabled since the last game step: its pins go before the world does (a logout)
    #[cfg(desktop)]
    drain_released_waypoints(_play);
    // No mod window, held request, question or controller focus outlives the world
    #[cfg(desktop)]
    {
        let leaving = _play.quit || _play.disconnected.is_some();
        social::play_dropped(_play, leaving);
        trade::play_dropped(_play, leaving);
        windows::play_dropped(leaving);
    }
    // Nothing of a mod's crafting window is left to read
    #[cfg(desktop)]
    craft::dropped();
    // Nothing of a mod's mail or auction window is left to read
    #[cfg(desktop)]
    mail_auction::dropped();
    // Nor of a mercenary, dye or fishing window
    #[cfg(desktop)]
    merc_dye_fishing::dropped();
    // the clears above tell a mod's `changed` events (`open = false`); the world they belong to is gone, so none
    // is left for the next one
    #[cfg(desktop)]
    crate::modhost::api::change_events::world_changed();
}

/// Whether a window the server opens (a mercenary's, the dye picker, a fishing session) must act as the game
/// acts with a window up, because a hidden session of a mod holds the game while its mode reads 0 (`merc_dye_fishing::blocked`).
#[cfg(desktop)]
pub(crate) fn server_window_blocked(what: &'static str) -> bool {
    merc_dye_fishing::blocked(what)
}


/// The server asked to open a mercenary window (`mode` 61 inventory, 62 spells) while a hidden session holds
/// the game: true means "do not open it now"; it opens when the hidden session ends (`merc_dye_fishing::tick`).
#[cfg(desktop)]
pub(crate) fn merc_open_waits(_play: &mut Play, mode: i32) -> bool {
    merc_dye_fishing::merc_waits(mode)
}


/// A fishing window a mod holds has no drawing; its cast logic runs here, once a frame (the one upstream
/// line in `fishing_frame`).
#[cfg(desktop)]
pub(crate) fn fishing_hidden_frame(play: &mut Play, walker: &crate::walker::Walker) {
    merc_dye_fishing::hidden_fishing_frame(play, walker);
}


/// A fishing session starting while a hidden session holds the game is cancelled as under any window, and
/// the player is told why in one chat line.
#[cfg(desktop)]
pub(crate) fn fishing_start_blocked(play: &mut Play) -> bool {
    merc_dye_fishing::fishing_blocked(play)
}


/// A mod holds its own auction window, so the auction's search pages are kept (the one line in
/// `bankplay.rs`: the game keeps a page only while its own search window, mode 39, is up).
#[cfg(desktop)]
pub(crate) fn auction_reading() -> bool {
    mail_auction::auction_reading()
}


/// The server's crafting reply (0x1102), offered to a mod's crafting window before the game's own
/// reading, which takes it only while the game's recipe book or experiment is up (`craft::reply`). True when a
/// mod's window took it.
#[cfg(desktop)]
pub(crate) fn craft_reply(play: &mut Play, data: &[u8]) -> bool {
    craft::reply(play, data)
}


/// Clears the pins disabled mods still own, once the map has read the window's pins; until then the
/// released records wait (for this map's first frame, or the next login's).
#[cfg(desktop)]
fn drain_released_waypoints(play: &mut Play) {
    if !play.map.api_waypoints_loaded() {
        return;
    }
    for world in crate::modhost::api::map_waypoint::take_released(|world| play.map.waypoint(world)) {
        play.map.api_set_waypoint(world, None);
    }
}

/// Drops staged native sends whose broker request already ended (cancelled, timed out, its batch stopped).
/// Runs each step and again right before the merchant, loot and bank send hooks, so a stop that lands
/// between the step and the native window's frame is not sent anyway.
#[cfg(desktop)]
fn discard_expired_staged() {
    for expired_kind in crate::modhost::api::broker::take_expired_staged_kinds() {
        clear_staged_for_kind(expired_kind);
    }
}

#[cfg(desktop)]
fn clear_staged_for_kind(kind_name: &'static str) {
    match kind_name {
        "loot" => PENDING_NPCW_TX.with(|p| {
            if matches!(*p.borrow(), Some(PendingNpcwTx::LootOne { .. })) {
                *p.borrow_mut() = None;
            }
        }),
        "loot_all" => PENDING_NPCW_TX.with(|p| {
            if matches!(*p.borrow(), Some(PendingNpcwTx::LootAll)) {
                *p.borrow_mut() = None;
            }
        }),
        "buy" => PENDING_NPCW_TX.with(|p| {
            if matches!(*p.borrow(), Some(PendingNpcwTx::Buy { .. })) {
                *p.borrow_mut() = None;
            }
        }),
        "sell" => PENDING_NPCW_TX.with(|p| {
            if matches!(*p.borrow(), Some(PendingNpcwTx::Sell { .. })) {
                *p.borrow_mut() = None;
            }
        }),
        "bank_move" => PENDING_BANK_TX.with(|b| {
            if matches!(*b.borrow(), Some(PendingBankTx::Move { .. })) {
                *b.borrow_mut() = None;
            }
        }),
        "bank_money" => PENDING_BANK_TX.with(|b| {
            if matches!(*b.borrow(), Some(PendingBankTx::Money { .. })) {
                *b.borrow_mut() = None;
            }
        }),
        "set_camera" => PENDING_CAMERA.with(|c| c.set(None)),
        _ => {}
    }
}

/// Pushes staged broker loot/merchant requests immediately before `npcw.rs`'s native loops.
pub(crate) fn npcw_requests(
    _play: &Play,
    _loot_out: &mut Vec<crate::loot::LootOut>,
    _merch_out: &mut Vec<crate::merchant::MerchantOut>,
) {
    #[cfg(desktop)]
    {
        use crate::modhost::api::broker::{
            Subsystem, is_master_loot_active, mark_deferred_sent, mark_player_activity,
            resolve_in_flight_window_closed, resolve_staged_refusal,
        };
        if !_loot_out.is_empty() {
            mark_player_activity(Subsystem::Loot);
            for o in _loot_out.iter() {
                match *o {
                    crate::loot::LootOut::Close => {
                        // this list holds only what the player's own use of the game's window asked for: the mod's
                        // staged requests are added after it
                        crate::modhost::loot_open::mark_close("player");
                        capture::items::clear_pending_loot()
                    }
                    crate::loot::LootOut::One(key, n) => {
                        capture::items::note_loot_send(_play, Some(key as u32), n as i64, false);
                    }
                    crate::loot::LootOut::All => {
                        capture::items::note_loot_send(_play, None, 0, true);
                    }
                    _ => {}
                }
            }
        }
        if !_merch_out.is_empty() {
            mark_player_activity(Subsystem::Merchant);
        }
        discard_expired_staged();
        let Some(req) = PENDING_NPCW_TX.with(|p| *p.borrow()) else {
            return;
        };
        match req {
            PendingNpcwTx::LootOne { key, count } => {
                if !loot_session_open(_play) {
                    PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                    resolve_in_flight_window_closed("loot", "corpse window is not open");
                    return;
                }
                if is_master_loot_active() {
                    PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                    resolve_staged_refusal(
                        "loot",
                        "permission_denied",
                        "corpse is under master loot rules",
                    );
                    return;
                }
                if LOOT_BUSY.with(|b| b.get()) || !_loot_out.is_empty() {
                    return;
                }
                PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                if _play
                    .npcw
                    .corpse
                    .as_ref()
                    .is_some_and(|c| c.items.iter().any(|it| it.inv_index == key))
                {
                    LOOT_BUSY.with(|b| b.set(true));
                    capture::items::note_loot_send(_play, Some(key), count as i64, false);
                    _loot_out.push(crate::loot::LootOut::One(key as i32, count));
                    mark_deferred_sent("loot");
                } else {
                    resolve_staged_refusal("loot", "stale_handle", "item is no longer on corpse");
                }
            }
            PendingNpcwTx::LootAll => {
                if !loot_session_open(_play) {
                    PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                    resolve_in_flight_window_closed("loot_all", "corpse window is not open");
                    return;
                }
                if is_master_loot_active() {
                    PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                    resolve_staged_refusal(
                        "loot_all",
                        "permission_denied",
                        "corpse is under master loot rules",
                    );
                    return;
                }
                if LOOT_BUSY.with(|b| b.get()) || !_loot_out.is_empty() {
                    return;
                }
                PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                if _play
                    .npcw
                    .corpse
                    .as_ref()
                    .is_some_and(|c| !c.items.is_empty())
                {
                    LOOT_BUSY.with(|b| b.set(true));
                    capture::items::note_loot_send(_play, None, 0, true);
                    _loot_out.push(crate::loot::LootOut::All);
                    mark_deferred_sent("loot_all");
                } else {
                    resolve_staged_refusal("loot_all", "not_found", "corpse has no items to loot");
                }
            }
            PendingNpcwTx::Buy { ware_key, count } => {
                if !merchant_session_open(_play) {
                    PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                    resolve_in_flight_window_closed("buy", "merchant window is not open");
                    return;
                }
                if _play.npcw.shop.pending || !_merch_out.is_empty() {
                    return;
                }
                PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                if let Some(pos) = _play
                    .npcw
                    .shop
                    .wares
                    .items
                    .iter()
                    .position(|it| it.inv_index == ware_key)
                {
                    _merch_out.push(crate::merchant::MerchantOut::Buy(pos as i32, count));
                    mark_deferred_sent("buy");
                    crate::modhost::api::window_takeover::note_merchant_transaction_sent();
                } else {
                    resolve_staged_refusal(
                        "buy",
                        "stale_handle",
                        "ware is no longer offered by merchant",
                    );
                }
            }
            PendingNpcwTx::Sell { item_key, count } => {
                if !merchant_session_open(_play) {
                    PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                    resolve_in_flight_window_closed("sell", "merchant window is not open");
                    return;
                }
                if _play.npcw.shop.pending || !_merch_out.is_empty() {
                    return;
                }
                PENDING_NPCW_TX.with(|p| *p.borrow_mut() = None);
                if let Some(slot) = _play
                    .dump
                    .inventory
                    .items
                    .iter()
                    .position(|it| it.inv_index == item_key && it.quantity >= count as i64)
                {
                    // the native loop (`npcw.rs`) sends only while the stack still holds `count`
                    _merch_out.push(crate::merchant::MerchantOut::Sell(slot as i32, count));
                    mark_deferred_sent("sell");
                    crate::modhost::api::window_takeover::note_merchant_transaction_sent();
                } else {
                    resolve_staged_refusal(
                        "sell",
                        "stale_handle",
                        "item is no longer in inventory or the stack is smaller than requested",
                    );
                }
            }
        }
        let _ = crate::modhost::api::broker::has_in_flight;
    }
}

/// Pushes staged broker bank requests immediately before `bankplay.rs`'s native loop.
pub(crate) fn bank_requests(_play: &Play, _out: &mut Vec<crate::bank::BankOut>) {
    #[cfg(desktop)]
    {
        use crate::modhost::api::broker::{
            Subsystem, mark_deferred_sent, mark_player_activity,
            resolve_in_flight_window_closed, resolve_staged_refusal,
        };
        if !_out.is_empty() {
            mark_player_activity(Subsystem::Bank);
        }
        discard_expired_staged();
        let Some(req) = PENDING_BANK_TX.with(|b| *b.borrow()) else {
            return;
        };
        if !bank_session_open(_play) {
            PENDING_BANK_TX.with(|b| *b.borrow_mut() = None);
            let kind = match req {
                PendingBankTx::Move { .. } => "bank_move",
                PendingBankTx::Money { .. } => "bank_money",
            };
            resolve_in_flight_window_closed(kind, "bank window is not open");
            return;
        }
        if _play.bank.state != 0 || !_out.is_empty() {
            return;
        }
        PENDING_BANK_TX.with(|b| *b.borrow_mut() = None);
        match req {
            PendingBankTx::Move {
                from_bank,
                item_key,
                count,
            } => {
                let list = if from_bank {
                    &_play.dump.bank.items
                } else {
                    &_play.dump.inventory
                };
                if let Some(slot) = list.items.iter().position(|it| it.inv_index == item_key) {
                    _out.push(crate::bank::BankOut::Move(
                        u8::from(from_bank),
                        slot as i32,
                        count,
                    ));
                    mark_deferred_sent("bank_move");
                } else {
                    resolve_staged_refusal(
                        "bank_move",
                        "stale_handle",
                        "item is no longer in source container",
                    );
                }
            }
            PendingBankTx::Money { dir, amount } => {
                _out.push(bank_money_out(dir, amount));
                mark_deferred_sent("bank_money");
            }
        }
    }
}

/// The game's own request for a tunar move. The broker's `dir` is 1 for a deposit and 2 for a withdraw; the wire byte
/// is the game's `fromBank` (`VIBankControl::MoveMoney`): 0 puts tunar into the bank, 1 takes it out (the deposit form
/// sends 0 and the withdraw form 1, `trade.rs`). Sending the broker's `dir` as it stood made a deposit a withdraw.
#[cfg(desktop)]
pub(crate) fn bank_money_out(dir: u8, amount: i32) -> crate::bank::BankOut {
    crate::bank::BankOut::MoveMoney(u8::from(dir == 2), amount)
}

/// A skill the Class Mastery list's reply opened is kept (not dropped for want of the game's window) while a mod
/// holds a Class Mastery window session (`play.rs` calls this where it drops the node).
pub(crate) fn mastery_node_kept(_play: &Play) -> bool {
    #[cfg(desktop)]
    {
        capture::character::node_kept(_play)
    }
}

/// Applies a one-shot broker camera request through native WalkCamera/camstyle setters.
pub(crate) fn apply_camera(_play: &mut Play, _walker: &mut crate::walker::Walker) {
    #[cfg(desktop)]
    {
        capture::frames::apply_jump(_play, _walker);
        let Some(req) = PENDING_CAMERA.with(|c| c.take()) else {
            return;
        };
        if !matches!(_play.mode, 0 | 38) || _play.is_dead() {
            crate::modhost::api::broker::resolve_staged_refusal(
                "set_camera",
                "busy",
                "camera cannot change in current state",
            );
            return;
        }
        crate::modhost::api::broker::mark_deferred_sent("set_camera");
        if let Some(mode) = req.mode {
            let rc = _play.race_cams.as_ref().and_then(|t| {
                crate::camstyle::race_camera(
                    t,
                    _play.dump.player.race as i32,
                    _play.session.expansion & net::session::EXPANSION_FLAGS,
                )
            });
            crate::camstyle::set_style(&mut _walker.cam, mode, rc, &mut _walker.scene);
        }
        if let Some(pitch) = req.pitch {
            let min_p = _walker.cam.walk.min_pitch.0;
            let max_p = _walker.cam.walk.max_pitch.0;
            let clamped = pitch.clamp(min_p, max_p);
            _walker
                .cam
                .set_orbit_pitch_angle(vi::fpu::F::<vi::fpu::Ee>::new(clamped));
        }
        if let Some(distance) = req.distance {
            _walker
                .cam
                .set_orbit_distance(vi::fpu::F::<vi::fpu::Ee>::new(distance));
        }
        if let Some(heading) = req.heading {
            _walker
                .cam
                .set_orbit_angle(vi::fpu::F::<vi::fpu::Ee>::new(heading));
        }
        crate::modhost::api::broker::resolve_server_camera(true, None);
    }
}
pub(crate) fn observe_text(_text: &str, _color: [f32; 4], _speaker: Option<(u16, u16)>) {
    #[cfg(desktop)]
    crate::modhost::api::core::observe_text_from(_text, _color, _speaker);
}


#[cfg(desktop)]
use std::sync::atomic::{AtomicU64, Ordering};

#[cfg(desktop)]
static ATLAS_REBUILD_COUNT: AtomicU64 = AtomicU64::new(0);

#[cfg(desktop)]
#[allow(dead_code)]
pub fn atlas_rebuild_count() -> u64 {
    ATLAS_REBUILD_COUNT.load(Ordering::Relaxed)
}

#[cfg(desktop)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum AtlasKey {
    None,
    Hud(usize),
    UiData(usize),
}

#[cfg(desktop)]
thread_local! {
    static CACHED_ATLAS_KEY: std::cell::Cell<AtlasKey> = const { std::cell::Cell::new(AtlasKey::None) };
    static CACHED_ATLAS: std::cell::RefCell<Option<std::sync::Arc<crate::modhost::ui::icons::SafeAtlas>>> = const { std::cell::RefCell::new(None) };
}

pub(crate) fn frame_library(
    _play: &Play,
    _lib: &esf::Library,
    _walker: Option<&crate::walker::Walker>,
) {
    #[cfg(desktop)]
    {
        crate::modhost::api::core::CORE.with(|c| {
            let mut c = c.borrow_mut();
            if crate::modhost::api::core::capture_requested() && c.words.is_none() {
                c.words = _play.words.clone();
            }
            if c.attack_words.is_empty()
                && let Some(start) = _play.start.as_ref()
                && crate::modhost::api::core::capture_requested()
            {
                c.attack_words = start.attack_words.clone();
            }
        });
        if crate::modhost::api::core::capture_requested()
            && let Some(walker) = _walker
        {
            let (proj, view) = walker.view(4.0 / 3.0);
            CACHED_CYCLE_VIEW.with(|c| {
                c.set(Some(CachedCycleView {
                    eye: walker.eye_position(),
                    dir: glam::Vec3::from(walker.eye.direction.to_array()),
                    feet: walker.cam.walk.phys.smooth_location().to_array()[1],
                    vp: proj * view,
                }));
            });
        }
        let current_key = if let Some((vui, _, _)) = &_play.hud {
            AtlasKey::Hud(&vui.textures as *const _ as usize)
        } else if let Some((_, textures)) = &_play.ui_data {
            AtlasKey::UiData(textures as *const _ as usize)
        } else {
            AtlasKey::None
        };

        let prev_key = CACHED_ATLAS_KEY.with(|k| k.get());
        let atlas = if current_key != prev_key {
            CACHED_ATLAS_KEY.with(|k| k.set(current_key));
            let built = match current_key {
                AtlasKey::Hud(_) => {
                    let (vui, _, _) = _play.hud.as_ref().unwrap();
                    let mut entries = Vec::with_capacity(252);
                    for i in 0..252 {
                        entries.push(vui.entry(i));
                    }
                    Some(std::sync::Arc::new(
                        crate::modhost::ui::icons::SafeAtlas {
                            entries,
                            textures: vui.textures.clone(),
                        },
                    ))
                }
                AtlasKey::UiData(_) => {
                    let (entries, textures) = _play.ui_data.as_ref().unwrap();
                    Some(std::sync::Arc::new(
                        crate::modhost::ui::icons::SafeAtlas {
                            entries: entries.clone(),
                            textures: textures.clone(),
                        },
                    ))
                }
                AtlasKey::None => None,
            };
            ATLAS_REBUILD_COUNT.fetch_add(1, Ordering::Relaxed);
            CACHED_ATLAS.with(|ca| *ca.borrow_mut() = built.clone());
            built
        } else {
            None
        };

        let prefetch_ids = crate::modhost::ui::icons::get_cached_or_collect_prefetch_ids(
            &_play.abilities,
            &_play.hud_menus,
            &_play.effects,
            &_play.dump.inventory.items,
        );
        crate::modhost::ui::icons::update_live_data(_lib, atlas, &prefetch_ids);
    }
}
/// Taps a chat-history key for the mods before the stock window consumes it (`Play::chat_scroll_key`, mode 33 only).
pub(crate) fn chat_history_key(key: i32, down: bool) {
    crate::modhost::chat_history::key(key, down);
}
/// The chat window's step each frame: the history keys' repeat is stepped on the game's clock, and a window whose part
/// is held back goes on stepping: it is closed and at its end.
pub(crate) fn chat_hidden_step(wnd: &mut crate::chat::WndChat, dt: f32, mode: i32) {
    crate::modhost::chat_history::tick(dt, mode);
    if !crate::hideui::shows(crate::hideui::Part::Chat) {
        if wnd.mode != 0 {
            wnd.mode = 0;
        }
        wnd.set_scroll(0);
    }
}

pub(crate) fn art_changed() {
    #[cfg(desktop)]
    crate::modhost::api::core::CORE.with(|c| c.borrow_mut().words = None);
    #[cfg(desktop)]
    crate::modhost::ui::icons::notify_art_changed();
}

#[cfg(desktop)]
pub(super) fn native_action_snapshot(play: &Play) -> crate::modhost::api::broker::NativeSnapshot {
    let loot_open = loot_session_open(play);
    if !loot_open {
        LOOT_BUSY.with(|b| b.set(false));
    }
    crate::modhost::api::broker::NativeSnapshot {
        in_world: play.in_world_now(),
        mode: play.mode,
        bank_busy: play.bank.state != 0,
        merchant_pending: play.npcw.shop.pending,
        loot_busy: LOOT_BUSY.with(|b| b.get()),
        inventory_busy: play.waiting,
        merchant_open: merchant_session_open(play),
        bank_open: bank_session_open(play),
        loot_open,
        master_loot_active: crate::modhost::api::broker::is_master_loot_active(),
    }
}

#[cfg(desktop)]
pub(super) fn lookup_ability<'a>(
    play: &'a Play,
    spec: &crate::modhost::api::broker::AbilityLookup,
) -> Option<&'a net::dump::Ability> {
    if let Some(id) = spec.id
        && let Some(a) = play.abilities.get(&id)
    {
        return Some(a);
    }
    if let Some(idx) = spec.index
        && let Some(a) = play.abilities.values().find(|a| a.display_index == idx)
    {
        return Some(a);
    }
    if let Some(name) = &spec.name
        && let Some(a) = play
            .abilities
            .values()
            .find(|a| a.name.eq_ignore_ascii_case(name))
    {
        return Some(a);
    }
    None
}

#[cfg(desktop)]
pub(super) fn ee_dist_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = ee::sub(a[0], b[0]);
    let dy = ee::sub(a[1], b[1]);
    let dz = ee::sub(a[2], b[2]);
    ee::add(ee::add(ee::mul(dx, dx), ee::mul(dy, dy)), ee::mul(dz, dz))
}

impl Play {
    pub fn entity_name(&self, id: u32) -> Option<String> {
        if id == 0 || id == u32::MAX {
            return None;
        }
        self.entities
            .slots
            .iter()
            .flatten()
            .find(|e| e.id == id)
            .and_then(|e| e.creature.as_ref())
            .map(|c| c.name.clone())
    }
    pub(in crate::play) fn host_combat_event(
        &self,
        _attacker: u32,
        _amount: i32,
        _defender: u32,
        _color: Option<[u8; 3]>,
        _tag: Option<net::session::NumberTag>,
    ) {
        #[cfg(desktop)]
        // the tag byte is read only where the game's own number colours read it (`number_rgb`): never on a server whose
        // client patch carries the colour itself (S2 `damage_rgb`)
        crate::modhost::api::core::observe_hit_numbered(
            _attacker,
            _defender,
            _amount,
            _color,
            _tag.filter(|_| !crate::s2::get().damage_rgb),
        );
    }
}

#[cfg(desktop)]
impl Play {
    pub(crate) fn draw_map_addon_hud(&self, ui: &mut render::ui::Ui) {
        if !self.map.open || self.loading.up() {
            return;
        }
        if let Some((vui, assets, _)) = &self.hud {
            let mut r = assets.raster(ui);
            crate::modhost::ui::hud_layer::draw(vui, &mut r);
        }
    }
}

#[cfg(test)]
impl Play {
    pub(crate) fn test_map_search_surface(&mut self, open: bool) {
        self.map.open = open;
    }
}

impl Play {
    /// What the game's plate over this creature carries besides its name, as `Play::plates` reads it: the quest mark
    /// ("!" to take, "?" to hand in; only while Extended's Quest Markers is on) and a mercenary's hirer tag.
    pub(crate) fn host_plate_extras(&self, e: &net::entity::Entity) -> (Option<&'static str>, Option<String>) {
        let mark = crate::settings::head_marks().then(|| self.session.head_mark(e.id)).flatten().and_then(net::headmarks::sign);
        (mark, e.creature.as_ref().and_then(|c| self.merc_tag(c)))
    }

    #[cfg(desktop)]
    pub(crate) fn host_plate_points(&self) -> Vec<(u32, [f32; 3])> {
        if self.loading.up() {
            return Vec::new();
        }
        crate::modhost::api::world_overlays::plate_points_of(self.entities.slots.iter().enumerate().filter_map(|(slot, e)| {
            let (e, p) = (e.as_ref()?, self.puppets.get(slot)?.as_ref()?);
            Some(crate::modhost::api::world_overlays::PlateSource {
                id: e.id,
                has_creature: e.creature.is_some(),
                name_empty: e.creature.as_ref().is_none_or(|c| c.name.is_empty()),
                shown: p.shown,
                name_at: p.name_at,
            })
        }))
    }
}

#[cfg(test)]
mod trainer_flag_tests {
    use super::*;

    /// A Summary a mod opened is told once to the close that follows; the game's own opening clears it, and with no mod's
    /// opening there is nothing to tell (the control).
    #[test]
    fn the_summary_a_mod_opened_goes_back_to_the_world_once() {
        trainer_from_host_clear();
        assert!(!take_trainer_from_host(), "control: nothing a mod opened");
        trainer_opened_by_host();
        assert!(take_trainer_from_host(), "a mod opened it");
        assert!(!take_trainer_from_host(), "told once");
        trainer_opened_by_host();
        trainer_from_host_clear();
        assert!(!take_trainer_from_host(), "the game's own opening clears it");
    }
}
