//! The corpse, merchant and trade windows in play: `VIClient`'s halves of
//! them (the opcodes, the requests) and `VIWndGame`'s (the modes: 1 the
//! corpse, 10 the merchant, 15 trading, 16 asked to trade). The windows are
//! `loot`, `merchant` and `trade`; this is what ties them to the session.
//! A child of `play`, for `Play`'s fields.

use super::Play;
use crate::loot::{AutoLoot, Loot, LootOut};
use crate::merchant::{Merchant, MerchantOut, Shop};
use crate::trade::{Trade, TradeMsg, TradeOut, TradeState};
use net::dump::ItemList;
#[path = "modhost/play/held_npcw.rs"] pub(in crate::play) mod held;

/// The three windows and what they read.
#[derive(Default)]
pub struct NpcWindows {
    /// `HaveCorpse` and `m_corpse`
    pub corpse: Option<ItemList>,
    loot: Loot,
    loot_open: bool,
    /// Auto Loot over the corpse open (`loot::AutoLoot`)
    auto_loot: AutoLoot,
    /// `m_merchant` and its fields (0x00B7)
    pub shop: Shop,
    merchant: Merchant,
    merchant_open: bool,
    /// `VIClient`'s trade fields
    pub trade_state: TradeState,
    trade: Trade,
    trade_start: bool,
    trade_ask: bool,
    keys: Vec<(i32, bool)>,
}

impl NpcWindows {
    /// The merchant window's mode, its menu's lit option and its list's lit row.
    pub fn merchant_state(&self) -> (i32, i32, i32) { self.merchant.read_state() }
    /// The corpse window's two lists: the inventory's and the loot's.
    pub fn loot_lists(&self) -> (&crate::wndlist::WndList, &crate::wndlist::WndList) { self.loot.read_list() }
}

/// The modes these windows own.
pub fn owns(mode: i32) -> bool {
    matches!(mode, 1 | 10 | 15 | 16)
}

impl Play {
    /// A key for the corpse, merchant or trade window, handled with the
    /// next HUD frame.
    pub fn npcw_key(&mut self, key: i32, down: bool) {
        self.npcw.keys.push((key, down));
    }

    /// A pointer at frame point `f` on the corpse, merchant or trade window
    /// (`pointer`), as its keys go: what is under it selected, and the keys
    /// to press.
    pub fn npcw_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        match self.mode {
            1 => self.npcw.loot.point(f),
            10 => self.npcw.merchant.point(f),
            15 | 16 => self.npcw.trade.point(f),
            _ => Vec::new(),
        }
    }

    /// The server's word on the corpse open (0x7E47): this player its master
    /// looter, with whom it may give its items to, or no longer (`masterloot`).
    /// None while no corpse is open.
    pub(super) fn master_loot(&mut self, m: Option<net::raid::MasterLoot>) {
        if self.npcw.corpse.is_none() && m.is_some() {
            eprintln!("play: a master looter's list with no corpse open, not kept");
            return;
        }
        eprintln!("play: master looter of the corpse open: {}", m.as_ref().map_or("no longer".to_string(), |m| format!("{} players, {} s", m.members.len(), m.seconds)));
        self.npcw.loot.ml.set(m);
    }

    /// The mode is one of these windows'.
    pub fn npcw_owns(&self) -> bool {
        owns(self.mode)
    }

    /// The trade's chat line is up (it takes the keyboard).
    pub fn npcw_typing(&self) -> bool {
        matches!(self.mode, 15 | 16) && self.npcw.trade.typing()
    }

    /// The trade window (modes 15, 16) or the duel's wager (44, the trade's
    /// copy) has the keys itself, so its chat line opens on its key (32,
    /// 147): the client's chat keys may open it (`window_chat`).
    pub fn window_chat_ready(&self) -> bool {
        (matches!(self.mode, 15 | 16) && self.npcw.trade.on_window()) || (self.mode == 44 && self.duel.wnd.on_wager())
    }

    /// The trade's or the wager's chat line opened, begun with `text`, by the
    /// keys and the click that open the chat line in play (Enter, `/`, T, R,
    /// the chat box): CLIENT opens it by Space or R3 alone, and a keyboard's
    /// player could not find the way to chat in a trade (the owner,
    /// 2026-11-12: "im not able to chat when in a trade"). False, nothing
    /// done, where no such window has the keys.
    pub fn window_chat(&mut self, text: &str) -> bool {
        if !self.window_chat_ready() {
            return false;
        }
        if self.mode == 44 {
            self.duel.wnd.begin_chat(text);
            self.duel_key(147, true);
            self.duel_key(147, false);
        } else {
            self.npcw.trade.begin_chat(text);
            self.npcw_key(147, true);
            self.npcw_key(147, false);
        }
        true
    }

    fn coin(&self) -> i32 {
        self.dump.player.p34 as i32
    }

    /// `VIWndGame::SetChatMode` (288): the chat box fixed (1) or live (0).
    fn chat_mode(&mut self, m: i32) {
        if let Some(c) = self.wnd_chat.as_mut() {
            c.mode = m;
        }
    }

    /// The opcodes these windows read; true when handled.
    pub(super) fn npcw_opcode(&mut self, op: u16, data: &[u8]) -> bool {
        let mut r = net::stream::Reader::new(data);
        if matches!(op, 0x0016 | 0x0018 | 0x0019 | 0x001A | 0x0085 | 0x00B7 | 0x00D7 | 0x0056 | 0x0057) {
            eprintln!("play: {op:#06x} ({} bytes) in mode {}", data.len(), self.mode);
        }
        match op {
            0x0019 => {
                // Msg0019(slot, b): the server's answer to LootOne, the
                // corpse's item in that slot taken (`b` is not read)
                let slot = r.u8() as usize;
                let _ = r.signed();
                if !r.error {
                    self.msg_0019(slot);
                    self.npcw.auto_loot.answered();
                }
            }
            0x0085 => {
                // LootOptions: why the corpse did not open, in the chat box
                // (`VIWndGame::LootOption`, `VIWndChat::AddWord`); any other
                // byte says nothing
                let word = match r.u8() {
                    1 => Some(673),
                    2 => Some(674),
                    3 => Some(675),
                    _ => None,
                };
                if let Some(id) = word.filter(|_| !r.error) {
                    let text = self.words.as_ref().map_or_else(|| format!("(word {id})"), |w| w.get(id, 0).to_string());
                    self.add_chat(text, [1.0; 4]);
                }
            }
            0x0018 => {
                // the corpse: the window when in play, else LootNoWindow; a
                // master looter's list comes after it again (0x7E47)
                self.npcw.corpse = Some(net::dump::read_item_list(&mut r));
                self.npcw.loot.ml.set(None);
                if self.mode == 0 {
                    self.npcw.loot_open = true;
                    self.mode = 1;
                    // Auto Loot (petition 3008): its takes from the next frames
                    self.npcw.auto_loot = AutoLoot::default();
                    if crate::settings::auto_loot() {
                        if self.npcw.corpse.is_some() {
                            self.npcw.auto_loot.arm();
                        }
                    }
                } else {
                    self.session.send_opcode(0x0016);
                }
                if self.mode == 1 && super::modplay::window_taken(self, 1) { self.npcw.loot_open = false; self.mode = 0; }
            }
            0x0016 => {
                // LootClose, and the corpse forgotten
                if self.mode == 1 {
                    self.mode = 0;
                }
                self.npcw.loot.visible = false;
                self.npcw.auto_loot = AutoLoot::default();
                self.npcw.corpse = None;
                self.npcw.loot.ml.set(None);
            }
            0x001A => {
                // Msg001A: every corpse item into the inventory, as far as
                // it goes
                if let Some(c) = self.npcw.corpse.as_mut() {
                    let mut i = 0;
                    while i < c.items.len() {
                        let mut item = c.items[i].clone();
                        item.equip_slot = -1;
                        let limit = item.item.max_stack;
                        let n = crate::inventory::add_item(&mut self.dump.inventory, &item, limit, crate::inventory::pack_cap());
                        crate::inventory::took(c, i, n);
                        if n != item.quantity {
                            i += 1;
                        }
                    }
                }
            }
            0x0052 => self.dump.player.p34 = r.signed(),
            0x00B7 => {
                // MerchantOpen: only from play
                self.npcw.shop = crate::merchant::read_shop(data);
                if self.mode == 0 {
                    self.cues.push(crate::sound::Cue::Ui(15));
                    self.npcw.merchant_open = true;
                    self.mode = 10;
                    self.npcw.shop.pending = false;
                }
                if self.mode == 10 && super::modplay::window_taken(self, 10) { self.npcw.merchant_open = false; self.mode = 0; }
            }
            0x00D7 => {
                // Msg00D7: the pending flags cleared
                self.npcw.shop.pending = false;
                self.waiting = false;
            }
            0x0057 => {
                let partner = r.u32();
                let id = r.u32();
                self.trade_offered(partner, id);
            }
            0x0056 => {
                let coin = self.coin();
                if let Some(m) = self.npcw.trade_state.message(data, coin) {
                    self.trade_message(m);
                }
            }
            _ => return false,
        }
        true
    }

    /// `Msg0019`: the corpse's item in `slot` into the inventory as far as
    /// it goes (`AddItem` with its own stack limit, the pack's slots: 40, or
    /// what the server holds, `inventory::pack_cap`; unequipped),
    /// and `Took` that many off the corpse. The corpse window shows the list
    /// as it is left. `VIItemList::Get` hands over only an item a slot holds:
    /// another slot (an assert in CLIENT's `Took`) changes nothing.
    pub(super) fn msg_0019(&mut self, slot: usize) {
        let Some(corpse) = self.npcw.corpse.as_mut() else { return };
        let Some(item) = corpse.items.get(slot).filter(|it| it.quantity > 0) else {
            eprintln!("play: 0x0019 for corpse slot {slot}, which holds nothing");
            return;
        };
        let mut item = item.clone();
        item.equip_slot = -1;
        let limit = item.item.max_stack;
        let n = crate::inventory::add_item(&mut self.dump.inventory, &item, limit, crate::inventory::pack_cap());
        crate::inventory::took(corpse, slot, n);
        eprintln!("play: looted {n} of {} ({} on the corpse)", item.item.name, corpse.items.len());
    }

    /// 0x003B with the merchant open: sound 3, and the request answered.
    pub(super) fn npcw_item_added(&mut self) {
        if self.npcw.shop.id.is_some() {
            self.cues.push(crate::sound::Cue::Ui(3));
            self.npcw.shop.pending = false;
        }
    }

    /// 0x003C (`Msg003C`): with the merchant open and a sound, sound 3 and
    /// the sale answered; else the destroy.
    pub(super) fn npcw_item_took(&mut self, sound: u8) {
        if self.npcw.shop.id.is_some() && sound != 0 {
            self.cues.push(crate::sound::Cue::Ui(3));
            self.npcw.shop.pending = false;
        } else {
            self.waiting = false;
        }
    }

    /// The MemoryDump's corpse: kept, and `LootNoWindow`.
    pub(super) fn npcw_world_entry(&mut self) {
        self.npcw.corpse = self.dump.corpse.clone();
        if self.npcw.corpse.is_some() {
            self.session.send_opcode(0x0016);
        }
    }

    /// Msg00B2's tail: a trade cancelled, a corpse let go, the merchant
    /// closed.
    pub(super) fn npcw_respawn(&mut self) {
        self.npcw.shop.pending = false;
        if self.npcw.trade_state.with != u32::MAX {
            self.trade_cancel();
        }
        if self.npcw.corpse.is_some() {
            self.session.send_opcode(0x0016);
        }
        if self.npcw.shop.id.is_some() {
            self.merchant_close();
        }
    }

    /// `MerchantClose`.
    fn merchant_close(&mut self) {
        if self.mode == 10 {
            self.mode = 0;
        }
        self.npcw.merchant.visible = false;
        self.npcw.shop.id = None;
    }

    /// `RequestTrade` (0x0B060000): the target must be a player and not the
    /// player; any trade going is cancelled; word 837 in purple, and 0x0057
    /// to the server.
    ///
    /// Or the player's own merc (Heirloom petition 3306, a player: "could you
    /// make it to where you just send a trade to a merc to trade them
    /// items?", the owner's yes 2026-11-27): a pet-side creature (`m_p256`
    /// 3) whose hirer the server names as the player (`own_merc`, as □'s
    /// talk to it), so the trade window hands it items as the merc's own
    /// window does. CLIENT's `RequestTrade` asks only an `m_p256` 2, so the
    /// PS2 never asks a merc; go-eqoa-server's `merctrade.go` answers this
    /// one (the window opens at once, the merc offering nothing and
    /// accepting) and refuses any other. Another's merc, a pet and an NPC
    /// are not asked, as before.
    pub fn request_trade(&mut self) {
        let Some(e) = self.entities.slots.iter().flatten().find(|e| e.id == self.target) else { return };
        let Some(c) = &e.creature else { return };
        let own_merc = c.p256 == 3 && self.own_merc(&c.name);
        if (c.p256 != 2 && !own_merc) || Some(self.target) == self.self_id32() {
            return;
        }
        let name = c.name.clone();
        if self.npcw.trade_state.with != u32::MAX {
            self.trade_cancel();
        }
        let fmt = self.words.as_ref().map_or_else(|| "%s".to_string(), |w| w.get(837, 0).to_string());
        self.add_chat(fmt.replacen("%s", &name, 1).replacen("%S", &name, 1), [0.5, 0.2, 0.78, 1.0]);
        self.npcw.trade_state.asked = true;
        self.npcw.trade_state.with = self.target;
        self.session.send_op_int(0x0057, self.target);
    }

    /// `TradeName`: the partner's name, or "Unknown".
    fn trade_name(&self) -> String {
        let with = self.npcw.trade_state.with;
        self.entities.slots.iter().flatten().find(|e| e.id == with && with != u32::MAX).and_then(|e| e.creature.as_ref()).map_or_else(|| "Unknown".to_string(), |c| c.name.clone())
    }

    /// `Msg0057`: someone asks to trade. In play, the ask (mode 16); else
    /// word 626 with the name, "busy" (sub 20) to them, and forgotten.
    fn trade_offered(&mut self, partner: u32, id: u32) {
        let st = &mut self.npcw.trade_state;
        st.partner = partner;
        st.with = id;
        if self.mode == 0 {
            st.asked = false;
            self.mode = 16;
            self.npcw.trade_ask = true;
        } else {
            let name = self.entities.slots.iter().flatten().find(|e| e.id == id).and_then(|e| e.creature.as_ref()).map_or_else(|| "Someone".to_string(), |c| c.name.clone());
            let fmt = self.words.as_ref().map_or_else(|| "%s".to_string(), |w| w.get(626, 0).to_string());
            self.add_chat(fmt.replacen("%s", &name, 1).replacen("%S", &name, 1), [1.0; 4]);
            let msg = self.npcw.trade_state.send_sub(20);
            self.session.send(&msg);
            self.npcw.trade_state.reset();
        }
    }

    /// `Trade16`: the window put away (from mode 15 or 16), the chat box
    /// live again; the trade forgotten.
    fn trade_done(&mut self) {
        if self.mode == 15 || self.mode == 16 {
            self.npcw.trade.hide();
            self.chat_mode(0);
            self.mode = 0;
        }
        self.npcw.trade_state.reset();
    }

    /// `TradeCancel`: sub 1 to the partner, then `Trade16`.
    fn trade_cancel(&mut self) {
        let msg = self.npcw.trade_state.send_sub(1);
        self.session.send(&msg);
        self.trade_done();
    }

    /// `TradeSend2`/`6`/`7`: a sub-opcode to the partner, or `Trade16` when
    /// there is no trade.
    fn trade_send(&mut self, sub: u8) {
        if self.npcw.trade_state.with == u32::MAX {
            self.trade_done();
        } else {
            let msg = self.npcw.trade_state.send_sub(sub);
            self.session.send(&msg);
        }
    }

    /// The 0x0056 cases the dispatcher handles itself.
    fn trade_message(&mut self, m: TradeMsg) {
        match m {
            TradeMsg::Accepted(id) => {
                // Trade02: SetMode(0), whatever was up put away (the start
                // menu and its inventory stayed beside the trade, and an item
                // picked looked doubled: the user, 2026-10-29), the partner's
                // id, the setup, mode 15 (Start)
                self.set_mode_zero();
                let coin = self.coin();
                let st = &mut self.npcw.trade_state;
                st.partner = id;
                st.setup(&self.dump.inventory, coin);
                self.mode = 15;
                self.chat_mode(1);
                self.npcw.trade_start = true;
            }
            TradeMsg::Cancelled | TradeMsg::Done => self.trade_done(),
            TradeMsg::Busy => {
                // Trade20
                let st = &self.npcw.trade_state;
                if st.asked && st.with != u32::MAX {
                    let name = self.trade_name();
                    let fmt = self.words.as_ref().map_or_else(|| "%s".to_string(), |w| w.get(651, 0).to_string());
                    self.add_chat(fmt.replacen("%s", &name, 1).replacen("%S", &name, 1), [1.0; 4]);
                }
                self.npcw.trade_state.reset();
            }
            TradeMsg::Refused(word) => {
                // Trade17/21/22
                self.warn(word);
                self.npcw.trade.clear_accepted();
            }
            TradeMsg::Unaccepted => self.npcw.trade.clear_accepted(),
            TradeMsg::TheyAccepted => self.npcw.trade.they_accepted = true,
            TradeMsg::Changed => {}
        }
    }

    /// The three windows' opens, keys, drawing and what they ask.
    pub(super) fn run_npcw(&mut self, vui: &vi::ui::Vui, r: &mut dyn crate::ui::Layout) {
        let now = vui.time;
        let flags = net::session::EXPANSION_FLAGS;
        if std::mem::take(&mut self.npcw.loot_open) {
            self.npcw.loot.open(vui, r, now);
        }
        if std::mem::take(&mut self.npcw.merchant_open) {
            // VIWndMercMenu::Refresh: the greeting expanded
            let ctx = vi::ui::ExpandContext { player_name: self.dump.player.name.clone(), ..Default::default() };
            let greeting = vi::ui::expand(&self.npcw.shop.greeting, 256, true, &ctx);
            self.npcw.merchant.open(vui, r, &greeting);
        }
        if std::mem::take(&mut self.npcw.trade_ask) {
            let name = self.trade_name();
            self.npcw.trade.ask(&name, &vui.words, now);
        }
        if std::mem::take(&mut self.npcw.trade_start) {
            self.npcw.trade.start(vui, r, now);
        }
        let attack_words = self.start.as_ref().map(|s| s.attack_words.clone()).unwrap_or_default();
        let pl = &self.dump.player;
        let (class, race, level) = (pl.class, pl.race, pl.level);
        let mut cues = Vec::new();
        let mut loot_out = Vec::new();
        let mut merch_out = Vec::new();
        let mut trade_out = Vec::new();
        {
            let info = crate::infotext::Info {
                words: &vui.words,
                inv: &self.dump.inventory,
                hp: [self.stats.stat[7], self.stats.stat[8], self.stats.stat[9], self.stats.stat[10]],
                base: &self.stats.base,
                cur: Some(&self.stats.stat),
                class,
                level,
                attack_words: &attack_words,
            };
            let icon = |it: &net::dump::NetItem| crate::inventory::item_icon(it, flags) as i32;
            let can_use = |it: &net::dump::NetItem| crate::inventory::can_use(it, class, race, level);
            let compare = |it: &net::dump::NetItem| crate::compare::Inspection::new(info.inv, it, class, race, level);
            let w = &mut self.npcw;
            let empty = ItemList::default();
            for (k, down) in std::mem::take(&mut w.keys) {
                match self.mode {
                    1 => {
                        let describe = |it: &net::dump::NetItem| info.inspect_item(it);
                        loot_out.extend(w.loot.key(k, down, w.corpse.as_ref().unwrap_or(&empty), &describe, now, &mut cues));
                    }
                    10 => {
                        let view = crate::merchant::View { info: &info, shop: &w.shop, coin: self.dump.player.p34 as i32, can_use: &can_use, inv_icon: &icon, compare: &compare };
                        w.merchant.key(vui, r, &view, k, down, &mut cues, &mut merch_out);
                    }
                    15 | 16 => w.trade.key(vui, r, &w.trade_state, k, down, &mut cues, &mut trade_out),
                    _ => {}
                }
            }
            match self.mode {
                1 => {
                    let corpse = w.corpse.as_ref().unwrap_or(&empty);
                    let inv = &self.dump.inventory;
                    w.loot.draw(vui, r, &info, corpse, &|k| icon(&inv.items[k]), &|k| icon(&corpse.items[k]), now, &mut cues);
                    // Auto Loot's next take (or the emptied corpse closed)
                    let ml = w.loot.ml.on() || w.loot.ml.busy();
                    loot_out.extend(w.auto_loot.step(now, crate::settings::auto_loot(), ml, corpse, inv, crate::inventory::pack_cap()));
                }
                10 => {
                    let view = crate::merchant::View { info: &info, shop: &w.shop, coin: self.dump.player.p34 as i32, can_use: &can_use, inv_icon: &icon, compare: &compare };
                    w.merchant.draw(vui, r, &view, &mut cues, &mut merch_out);
                }
                15 | 16 => w.trade.draw(vui, r, &w.trade_state, &info, &icon, &can_use, &mut cues),
                _ => {}
            }
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        super::modplay::npcw_requests(self, &mut loot_out, &mut merch_out);
        for o in loot_out {
            eprintln!("play: loot request {o:?}");
            match o {
                LootOut::Close => self.session.send_opcode(0x0016),
                LootOut::One(key, n) => {
                    // SendLoot(25, key, n)
                    let mut w = net::stream::Writer::op(0x0019);
                    w.u32(key as u32).u32(n as u32);
                    self.session.send(&w.data);
                }
                LootOut::All => self.session.send_opcode(0x001A),
                // the master looter's (`masterloot`): to the server, which says
                // what it did in raid chat and sends the corpse again
                LootOut::Assign { key, id } => {
                    self.session.send_raid_command(net::raid::Command::Assign { key, id });
                }
                LootOut::Abandon => {
                    self.session.send_raid_command(net::raid::Command::Abandon);
                }
            }
        }
        for o in merch_out {
            match o {
                MerchantOut::Close => self.merchant_close(),
                MerchantOut::ChatMode(m) => self.chat_mode(m),
                MerchantOut::Buy(i, n) => {
                    // MerchantRequest: SendOpSigned2Int(74, i, n, id)
                    let mut w = net::stream::Writer::op(0x004A);
                    w.signed(i as i64).signed(n as i64).u32(self.npcw.shop.id.unwrap_or(u32::MAX));
                    self.session.send(&w.data);
                    self.npcw.shop.pending = true;
                }
                MerchantOut::Sell(i, n) => {
                    // SellItem: SendOpIntSignedInt(75, key, n, id), while it holds that many
                    if let Some(it) = self.dump.inventory.items.get(i.max(0) as usize).filter(|it| i >= 0 && it.quantity >= n as i64) {
                        let mut w = net::stream::Writer::op(0x004B);
                        w.u32(it.inv_index).signed(n as i64).u32(self.npcw.shop.id.unwrap_or(u32::MAX));
                        self.session.send(&w.data);
                        self.npcw.shop.pending = true;
                    }
                }
                MerchantOut::Word(id) => self.show_word(id),
            }
        }
        for o in trade_out {
            match o {
                TradeOut::Cancel => self.trade_cancel(),
                TradeOut::Agree => {
                    // 268 from the ask: TradeSetup, TradeSend2, Start, chat 1
                    let coin = self.coin();
                    self.npcw.trade_state.setup(&self.dump.inventory, coin);
                    self.trade_send(2);
                    if self.mode == 16 {
                        self.npcw.trade.start(vui, r, now);
                        self.chat_mode(1);
                    }
                }
                TradeOut::Add(i, n) => match self.npcw.trade_state.send_add(i, n) {
                    Some(m) if self.npcw.trade_state.with != u32::MAX => self.session.send(&m),
                    _ => self.trade_done(),
                },
                TradeOut::Remove(i) => {
                    if self.npcw.trade_state.with == u32::MAX {
                        self.trade_done();
                    } else if let Some(m) = self.npcw.trade_state.send_remove(i) {
                        self.session.send(&m);
                    }
                }
                TradeOut::Money(x) => {
                    if self.npcw.trade_state.with == u32::MAX {
                        self.trade_done();
                    } else {
                        let m = self.npcw.trade_state.send_money(x);
                        self.session.send(&m);
                    }
                }
                TradeOut::Accept => self.trade_send(6),
                TradeOut::Unaccept => self.trade_send(7),
                TradeOut::Chat(text) => {
                    if !text.is_empty() {
                        self.chat_line(&text);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::dump::{Item, NetItem};
    use net::session::{Player, Session};

    /// Play on a session nothing answers (as `play`'s own tests make it).
    fn play() -> Play {
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        s.record = Some(Vec::new());
        Play::new(s, Player::default(), Box::default())
    }

    /// What `p` has sent since the last look.
    fn sent(p: &mut Play) -> Vec<Vec<u8>> {
        p.session.record.as_mut().map(std::mem::take).unwrap_or_default().into_iter().map(|(_, d)| d).collect()
    }

    /// A corpse record as 0x0018 carries it: the server's key in `m_invIndex`.
    fn record(id: i64, quantity: i64, key: u32, max_stack: i64, name: &str) -> NetItem {
        let item = Item { id, max_stack, name: name.into(), ..Default::default() };
        NetItem { quantity, equip_slot: -1, quick_slot: -1, inv_index: key, item, ..Default::default() }
    }

    fn ids(l: &ItemList) -> Vec<(i64, i64)> {
        l.items.iter().map(|i| (i.item.id, i.quantity)).collect()
    }

    /// 0x0019, the server's answer to a `LootOne` (Return Home's
    /// `ServerLootItem`: the corpse slot's byte, then 1 as a 7-bit number,
    /// zigzag 2): `Msg0019` moves that record into the inventory, whole, as
    /// `Msg001A` does every record, and takes it off the corpse, so the
    /// window shows what is left and the next request names a record the
    /// server still has (vanilla dropped 0x0019: the looted record stayed on
    /// the window and asking for it again had the reference server answer "item not
    /// found"). The controls: a slot the corpse does not hold changes
    /// nothing, and a message cut short is read as nothing.
    #[test]
    fn a_looted_record_goes_into_the_inventory() {
        let mut p = play();
        p.npcw.corpse = Some(ItemList { p04: 0, items: vec![record(7, 1, 3, 1, "Snake Fang"), record(9, 4, 5, 20, "Snake Scale")] });
        assert!(p.npcw_opcode(0x0019, &[1, 0x02]));
        assert_eq!(ids(p.npcw.corpse.as_ref().unwrap()), vec![(7, 1)], "the scales off the corpse");
        let inv: Vec<_> = p.dump.inventory.items.iter().map(|i| (i.item.id, i.quantity, i.equip_slot)).collect();
        assert_eq!(inv, vec![(9, 4, -1)], "the stack of four in the inventory");
        // a slot past the corpse's: nothing moves
        assert!(p.npcw_opcode(0x0019, &[5, 0x02]));
        assert_eq!((ids(p.npcw.corpse.as_ref().unwrap()).len(), p.dump.inventory.items.len()), (1, 1));
        // cut short (the slot and no count): nothing read
        assert!(p.npcw_opcode(0x0019, &[0]));
        assert_eq!((ids(p.npcw.corpse.as_ref().unwrap()).len(), p.dump.inventory.items.len()), (1, 1));
        // the fang, now in slot 0
        assert!(p.npcw_opcode(0x0019, &[0, 0x02]));
        assert!(p.npcw.corpse.as_ref().unwrap().items.is_empty());
        assert_eq!(p.dump.inventory.items.len(), 2);
    }

    /// A stack the inventory cannot take whole (`AddItem` on the record's
    /// own limit) leaves the rest on the corpse, as `Took` takes only what
    /// went in; the control: a limit large enough takes it all.
    #[test]
    fn a_stack_too_big_for_the_inventory_leaves_the_rest() {
        let mut p = play();
        let have = record(9, 18, 1, 20, "Snake Scale");
        p.dump.inventory.items.push(have);
        p.npcw.corpse = Some(ItemList { p04: 0, items: vec![record(9, 5, 2, 20, "Snake Scale")] });
        assert!(p.npcw_opcode(0x0019, &[0, 0x02]));
        assert_eq!(ids(p.npcw.corpse.as_ref().unwrap()), vec![(9, 3)], "two went in, three stay");
        assert_eq!(ids(&p.dump.inventory), vec![(9, 20)]);
        let mut q = play();
        q.dump.inventory.items.push(record(9, 18, 1, 99, "Snake Scale"));
        q.npcw.corpse = Some(ItemList { p04: 0, items: vec![record(9, 5, 2, 99, "Snake Scale")] });
        assert!(q.npcw_opcode(0x0019, &[0, 0x02]));
        assert!(q.npcw.corpse.as_ref().unwrap().items.is_empty());
        assert_eq!(ids(&q.dump.inventory), vec![(9, 23)]);
    }

    /// Trade asks one's own merc (Heirloom petition 3306): 0x0057 with its id,
    /// as a player is asked, the trade remembered as asked of it. The
    /// controls: another's merc, a pet and an NPC are not asked (nothing
    /// sent, as CLIENT's `RequestTrade`), and a player is asked as before.
    #[test]
    fn trade_asks_ones_own_merc() {
        let creature = |id: u32, name: &str, p256: u8| net::entity::Entity {
            id,
            creature: Some(net::entity::Creature { name: name.into(), p256, ..Default::default() }),
            ..Default::default()
        };
        let mut p = play();
        p.player.name = "Jibrish".into();
        p.entities.slots[0] = Some(creature(0x30, "Jorador", 3));
        p.entities.slots[1] = Some(creature(0x31, "Haldor", 3));
        p.entities.slots[2] = Some(creature(0x32, "Fire Elemental", 3));
        p.entities.slots[3] = Some(creature(0x33, "Merchant Ravnous", 0));
        p.entities.slots[4] = Some(creature(0x34, "Tmac", 2));
        p.session.mercs = Some(net::session::Mercs {
            own: true,
            names: vec!["Jorador".into(), "Haldor".into()],
            owners: vec!["Jibrish".into(), "Tmac".into()],
            ..Default::default()
        });
        sent(&mut p);
        for (id, what) in [(0x31, "another's merc"), (0x32, "a pet"), (0x33, "an NPC")] {
            p.target = id;
            p.request_trade();
            assert!(sent(&mut p).is_empty(), "{what}: asked");
            assert_eq!(p.npcw.trade_state.with, u32::MAX, "{what}: remembered");
        }
        p.target = 0x30;
        p.request_trade();
        assert_eq!(sent(&mut p), vec![vec![0x57, 0x00, 0x30, 0, 0, 0]], "one's own merc: asked");
        assert_eq!(p.npcw.trade_state.with, 0x30);
        // the control: a player, as before
        let mut q = play();
        q.entities.slots[4] = Some(creature(0x34, "Tmac", 2));
        sent(&mut q);
        q.target = 0x34;
        q.request_trade();
        assert_eq!(sent(&mut q), vec![vec![0x57, 0x00, 0x34, 0, 0, 0]], "a player: asked");
    }

    /// `Trade02` puts the start menu away first (`SetMode(0)`): an inventory
    /// opened while the trade was asked stayed up beside the trade window and
    /// took the keys too, so an item picked looked doubled (the user,
    /// 2026-10-29). Opened again, the start menu shows its main menu, not the
    /// inventory it was closed over (`ShowMain`). The control: with nothing
    /// open the trade opens the same. Needs `run/client.bin` (SKIPs without).
    #[test]
    fn an_accepted_trade_puts_the_start_menu_away() {
        use crate::pointer::testing::{NullRaster, vui};
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/client.bin");
        let Some(img) = std::fs::read(&path).ok().and_then(crate::client_image::ClientImage::from_bytes) else {
            eprintln!("SKIP: no run/client.bin");
            return;
        };
        let mut p = play();
        p.start = Some(crate::startmenu::StartData::from_image(&img));
        p.start.as_mut().unwrap().menu.visible = true;
        p.items.visible = true;
        p.mode = 13;
        p.trade_message(TradeMsg::Accepted(0x99));
        assert_eq!((p.mode, p.npcw.trade_state.partner), (15, 0x99));
        assert!(!p.start.as_ref().unwrap().menu.visible, "the start menu (and the inventory in it) put away");
        // the trade done, the start menu opened again: its main menu, not the inventory
        p.trade_message(TradeMsg::Done);
        assert_eq!(p.mode, 0);
        p.start_open = Some(false);
        let (vui, mut r) = (vui(), NullRaster);
        let loc = crate::startmenu::Location { world: 0, pos: [0.0; 3], cols: 1, rows: 1, cell: 1.0, origin: [0.0; 3], bounds: None };
        p.run_start_menu(&vui, &mut r, &loc);
        assert!(p.start.as_ref().unwrap().menu.visible && !p.items.visible, "the main menu, the items put away");
        // the control: nothing was open
        let mut q = play();
        q.trade_message(TradeMsg::Accepted(0x99));
        assert_eq!(q.mode, 15);
    }

    /// The attack's key in the corpse's window is ✕ (`viewer::npcw_key_of`;
    /// G, and Space as G while the jump's row has it: in a window Space makes
    /// no jump, `binds::KeyEdge::space_attacks`), as on the pad the attack
    /// that opened the corpse (✕) is the window's ✕ too: on LEAVE ALL, where
    /// the window opens, it leaves the corpse (0x0016), on an item takes that
    /// item (0x0019, the server's key and the count), on TAKE ALL takes
    /// everything (0x001A), each row chosen as a pointer chooses it. The
    /// control: the key as the game's 32 (what it was until 2026-10-29:
    /// `VIWndLoot` takes no 32) sends nothing and leaves the window up (F3
    /// 20261029-024647).
    #[test]
    fn space_takes_from_the_corpse_as_cross_does() {
        use crate::pointer::testing::{NullRaster, vui};
        use winit::keyboard::Key;
        let (vui, mut r) = (vui(), NullRaster);
        let mut edge = crate::binds::KeyEdge::default();
        edge.space_attacks = true;
        let Some(crate::binds::Sent::Key(as_key)) = edge.key("space", true, false, false, &crate::binds::Binds::default()) else { panic!("Space sent nothing") };
        let space = crate::viewer::npcw_key_of(&Key::Character(as_key.into()), 1).unwrap();
        assert_eq!(space, crate::pointer::key::CROSS);
        // the corpse's window up on two records, row `row` chosen by the
        // pointer; Space's key pressed and let go: what was sent
        let mut press = |key: i32, row: i32| {
            let mut p = play();
            p.npcw.corpse = Some(ItemList { p04: 0, items: vec![record(7, 1, 3, 1, "Snake Fang"), record(9, 4, 5, 20, "Snake Scale")] });
            p.mode = 1;
            p.npcw.loot_open = true;
            p.run_npcw(&vui, &mut r);
            if row != 0 {
                // the corpse list at (144, 10), its rows 44 high (`loot`'s test)
                let at = [144.0 + 57.0, 10.0 + 44.0 * row as f32 + 22.0];
                assert_eq!(p.npcw_point(at), vec![crate::pointer::MOVED], "row {row} chosen");
            }
            sent(&mut p);
            for down in [true, false] {
                p.npcw_key(key, down);
                p.run_npcw(&vui, &mut r);
            }
            (sent(&mut p), p.mode)
        };
        let op = |o: u16| o.to_le_bytes().to_vec();
        let mut one = op(0x0019);
        one.extend(5u32.to_le_bytes());
        one.extend(4u32.to_le_bytes());
        assert_eq!(press(space, 0).0, vec![op(0x0016)], "LEAVE ALL: the corpse left");
        assert_eq!(press(space, 2).0, vec![one], "the scales: taken, four of them");
        assert_eq!(press(space, 3).0, vec![op(0x001A)], "TAKE ALL");
        for row in [0, 2, 3] {
            assert_eq!(press(32, row), (vec![], 1), "the control, row {row}: the game's 32 sends nothing, the window stays");
        }
    }

    /// Chatting in a trade (the owner, 2026-11-12: "im not able to chat when
    /// in a trade"): the client's chat keys open the trade's own chat line
    /// (`window_chat`: Enter empty, T `/tell `, `/` with it), what is typed
    /// goes there and none of it to the window (Q, the accept's key, typed;
    /// E, ✕, typed), Enter sends the line as the chat line in play sends it
    /// (`chat_line`), and the trade stays up with the window's keys back;
    /// Escape takes the chat line away first and the trade second, as
    /// before. The controls: the corpse's and the merchant's windows have no
    /// chat line (CLIENT's have none), so nothing opens there; with the
    /// trade's question up the keys stay the question's.
    #[test]
    fn a_trade_chats_and_stays_up() {
        use crate::pointer::testing::{NullRaster, vui};
        let (vui, mut r) = (vui(), NullRaster);
        let mut p = play();
        p.trade_message(TradeMsg::Accepted(0x99));
        p.run_npcw(&vui, &mut r);
        assert_eq!(p.mode, 15);
        assert!(p.window_chat_ready() && !p.npcw_typing());
        sent(&mut p);
        // T: the chat line begun with /tell
        assert!(p.window_chat("/tell "));
        p.run_npcw(&vui, &mut r);
        p.run_npcw(&vui, &mut r);
        assert!(p.npcw_typing() && p.keyboard_typing(), "the chat line has the keyboard");
        assert_eq!(p.npcw.trade.chat_text(), "/tell ");
        assert!(!p.window_chat_ready(), "the window's keys are the line's now");
        for c in "Bob qe".chars() {
            p.npcw_key(c as i32, true);
            p.run_npcw(&vui, &mut r);
            p.npcw_key(c as i32, false);
            p.run_npcw(&vui, &mut r);
        }
        assert_eq!(p.npcw.trade.chat_text(), "/tell Bob qe");
        assert!(!p.npcw.trade.i_accepted && sent(&mut p).is_empty(), "Q typed accepted nothing, nothing sent");
        p.npcw_key(13, true);
        p.run_npcw(&vui, &mut r);
        p.npcw_key(13, false);
        p.run_npcw(&vui, &mut r);
        let out = sent(&mut p);
        let wide: Vec<u8> = "qe".encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        assert!(out.iter().any(|m| m.windows(wide.len()).any(|w| w == wide.as_slice()) || m.windows(2).any(|w| w == b"qe")), "the tell went: {out:?}");
        assert_eq!(p.mode, 15, "the trade stays up");
        assert!(!p.npcw_typing() && p.window_chat_ready(), "the window has its keys back");
        // Enter: an empty line; Escape takes it away, the trade stays
        assert!(p.window_chat(""));
        p.run_npcw(&vui, &mut r);
        p.run_npcw(&vui, &mut r);
        assert_eq!((p.npcw_typing(), p.npcw.trade.chat_text().as_str()), (true, ""));
        p.npcw_key(27, true);
        p.run_npcw(&vui, &mut r);
        p.npcw_key(27, false);
        p.run_npcw(&vui, &mut r);
        assert_eq!((p.mode, p.npcw_typing()), (15, false), "Escape: the chat line first");
        assert!(sent(&mut p).is_empty());
        // the controls: no chat line in the corpse's or the merchant's window
        let mut q = play();
        for mode in [1, 10] {
            q.mode = mode;
            assert!(!q.window_chat_ready() && !q.window_chat(""), "mode {mode}");
        }
        // Escape again: the trade's own cancel, as before
        p.npcw_key(27, true);
        p.run_npcw(&vui, &mut r);
        p.npcw_key(27, false);
        p.run_npcw(&vui, &mut r);
        assert!(p.mode == 15 && !p.window_chat_ready() && !p.npcw_typing(), "Escape on the window: the trade's own (its cancel's question)");
        assert!(!p.window_chat("/"), "the question up: no chat line over it");
    }

    /// 0x0085 (`LootOptions`): why a corpse did not open, as a line in the
    /// chat box: 1 word 673 ("That corpse is already being looted by
    /// another player"), 2 word 674 ("That entity is not lootable"), 3 word
    /// 675 ("That corpse belongs to another player or group"). The
    /// controls: any other byte, or none, says nothing.
    #[test]
    fn a_corpse_that_does_not_open_says_why() {
        let mut p = play();
        for (b, want) in [(1u8, "(word 673)"), (2, "(word 674)"), (3, "(word 675)")] {
            assert!(p.npcw_opcode(0x0085, &[b]));
            assert_eq!(p.chat.back().map(|l| l.0.as_str()), Some(want));
        }
        let lines = p.chat.len();
        assert!(p.npcw_opcode(0x0085, &[0]));
        assert!(p.npcw_opcode(0x0085, &[4]));
        assert!(p.npcw_opcode(0x0085, &[]));
        assert_eq!(p.chat.len(), lines, "nothing said");
    }

    /// The merchant window's state read through `merchant_state` is the window's own mode, lit option and lit row.
    #[test]
    fn the_merchant_state_is_the_windows_mode_option_and_row() {
        let mut p = play();
        assert_eq!(p.npcw.merchant_state(), p.npcw.merchant.read_state());
        p.npcw.merchant.mode = 2;
        assert_eq!(p.npcw.merchant_state().0, 2, "its mode");
        assert_eq!(p.npcw.merchant_state(), p.npcw.merchant.read_state());
    }
}
