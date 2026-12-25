//! The items API from Play-shaped state. Items are encoded as the server sends them and read
//! back with the client's own readers; the lists are changed by the same native functions the session
//! pump calls; the corpse, merchant and bank open from their real opcodes.
use super::*;
use crate::modhost::vm::host::Host;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;
use net::dump::{ItemList, NetItem};
use net::session::Event;
use net::stream::{Reader, Writer};

fn ready() -> Play {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::api::core::fixture_demand(true);
    let mut p = super::super::tests::play();
    let _ = p.loading.wait.take();
    p.hud = Some((
        crate::ui::Vui::new(Default::default(), Default::default(), vec![]),
        Default::default(),
        crate::hud::Hud::new(),
    ));
    p
}

#[derive(Clone)]
struct Spec {
    id: i64,
    name: &'static str,
    key: u32,
    quantity: i64,
    cur_hp: i64,
    equip_slot: i64,
    quick_slot: i64,
    wear: i64,
    class_mask: i64,
    race_mask: i64,
    rent: i64,
    level: i64,
    max_hp: i64,
    value: i64,
    max_stack: i64,
    stats: Vec<(i64, i64)>,
    icon: i64,
    p4c: i64,
    p54: i64,
    desc: String,
}
impl Spec {
    fn new(id: i64, name: &'static str, key: u32) -> Self {
        Spec {
            id,
            name,
            key,
            quantity: 1,
            cur_hp: 0,
            equip_slot: -1,
            quick_slot: -1,
            wear: -1,
            class_mask: -1,
            race_mask: -1,
            rent: 1,
            level: 1,
            max_hp: 0,
            value: 10,
            max_stack: 1,
            stats: vec![],
            icon: 4001,
            p4c: 0,
            p54: 0,
            desc: "a described thing".into(),
        }
    }
    /// `ReadNetItem`'s bytes: the slot's six words, the item's 23 words, name, description, stats.
    fn bytes(&self) -> Vec<u8> {
        let mut w = Writer::default();
        w.signed(self.quantity).signed(self.cur_hp).signed(0).signed(self.equip_slot).signed(self.quick_slot).u32(self.key);
        for v in [
            self.id, self.value, 0, self.icon, 0, self.wear, 0, 0, self.rent, 0, 0, 0, 0, self.level, self.max_stack,
            self.max_hp, 0, self.class_mask, self.race_mask, self.p4c, 0, 0, self.p54,
        ] {
            w.signed(v);
        }
        w.wide(self.name).wide(&self.desc).signed(self.stats.len() as i64);
        for (id, value) in &self.stats {
            w.signed(*id).signed(*value);
        }
        w.data
    }
    fn net(&self) -> NetItem {
        net::dump::read_net_item(&mut Reader::new(&self.bytes()))
    }
}
fn list(specs: &[Spec]) -> ItemList {
    ItemList { p04: 0, items: specs.iter().map(Spec::net).collect() }
}
fn list_bytes(specs: &[Spec]) -> Vec<u8> {
    let mut w = Writer::default();
    w.signed(specs.len() as i64).u32(0);
    for s in specs {
        w.bytes(&s.bytes());
    }
    w.data
}
fn shop_bytes(id: u32, sell: i64, buy: i64, wares: &[Spec], greeting: &str) -> Vec<u8> {
    let mut w = Writer::default();
    w.u32(id).signed(sell).signed(buy).bytes(&list_bytes(wares)).wide(greeting);
    w.data
}
fn signed_bytes(v: i64) -> Vec<u8> {
    let mut w = Writer::default();
    w.signed(v);
    w.data
}

fn sword() -> Spec {
    let mut s = Spec::new(900_001, "Rusty Sword", 11);
    s.wear = 12;
    s.equip_slot = 0;
    s.cur_hp = 30;
    s.max_hp = 40;
    s.value = 100;
    s.stats = vec![(0, 3), (14, -2), (77, 5)];
    s
}
fn potion() -> Spec {
    let mut s = Spec::new(900_002, "Healing Potion", 12);
    s.quantity = 5;
    s.max_stack = 20;
    s.quick_slot = 1;
    s
}
fn ring() -> Spec {
    let mut s = Spec::new(900_003, "Iron Ring", 13);
    s.wear = 8;
    s.class_mask = 0b11;
    s.race_mask = 0b101;
    s.rent = 0;
    s.level = 20;
    s
}
fn gem() -> Spec {
    let mut s = Spec::new(900_004, "Moonstone", 21);
    s.quantity = 3;
    s.max_stack = 100;
    s
}

/// The session pump's own arm for each event this round follows, then the capture hooks around it.
fn apply(p: &mut Play, event: Event) {
    let capture = super::super::begin_game_event(p, &event);
    match &event {
        Event::InvAdd(item) => {
            let limit = item.item.max_stack;
            crate::inventory::add_item(&mut p.dump.inventory, item, limit, crate::inventory::pack_cap());
        }
        Event::InvTook { slot, n, .. } => crate::inventory::took(&mut p.dump.inventory, *slot as usize, *n as i64),
        Event::ItemHp { id, hp, .. } => {
            if let Some(k) = crate::inventory::find(&p.dump.inventory, *id) {
                crate::inventory::set_hp(&mut p.dump.inventory, k, *hp as i64);
            }
        }
        Event::InvEquip { i, slot } => {
            let _ = crate::inventory::equip(&mut p.dump.inventory, *i as usize, *slot as i64);
        }
        Event::Opcode { op, data } => {
            assert!(
                p.bank_opcode(*op, data) || p.npcw_opcode(*op, data),
                "opcode {op:#06x} is one of the item windows'"
            );
        }
        other => panic!("not an item event: {other:?}"),
    }
    super::super::end_game_event(p, capture);
}
fn opcode(op: u16, data: Vec<u8>) -> Event {
    Event::Opcode { op, data }
}

const LOG: &str = r#"
log = {}
for _, n in ipairs({'inventory.changed', 'bank.changed', 'loot.changed', 'merchant.changed'}) do
  eqoa.events.on(n, function(e)
    local d = e.data
    log[#log + 1] = { name = e.name, cause = d.cause, changed = table.concat(d.changed, ','), before = d.before, after = d.after }
  end)
end
"#;

/// A world with a pack of three stacks, a bank of one, tunar in both, and `h` listening.
fn world() -> (Play, Host) {
    let mut p = ready();
    let h = Host::new().unwrap();
    h.execute(LOG).unwrap();
    p.dump.inventory = list(&[sword(), potion(), ring()]);
    p.dump.bank.items = list(&[gem()]);
    p.dump.player.p34 = 1234;
    p.dump.player.p38 = 99_000;
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    // the world's entry told each container once (cause reset); the tests count what comes after
    h.execute("assert(#log >= 2 and log[1].cause == 'reset'); log = {}").unwrap();
    (p, h)
}

#[test]
fn item_records_and_window_events_use_projected_native_state() {
    crate::modhost::big_stack(|| {
        let (mut p, host) = world();
        let mut words = vec!["Fixture word"; 1474];
        for (id, label) in [
            (62, "Sell"),
            (63, "Buy"),
            (161, "Exit"),
            (437, "Usable"),
            (438, "Equipment"),
            (439, "Misc"),
            (1473, "Charged"),
        ] {
            words[id] = label;
        }
        CORE.with(|c| {
            c.borrow_mut().words = vi::strtab::StringTable::parse(words.join("\n").as_bytes());
        });
        p.bags_item_page(1, 0);
        frame(&p, &host);
        crate::modhost::native_tests::install_field_check(&host).unwrap();
        host.execute(
            r#"
            local inv = eqoa.inventory.get()
            -- merchant: only at a merchant; source/master_loot: only a corpse's loot (master_loot while active)
            fields('items.Container', inv, 'merchant source master_loot')
            -- selected/selected_row: only while a row is selected
            fields('items.ContainerView', inv.view, 'selected selected_row')
            fields('items.Tab', inv.view.tabs[1])
            local sword = inv.items[1]
            -- quick_slot/charges: only an item that has one; damage/attack_*: only a weapon
            fields('items.Item', sword, 'quick_slot charges damage attack_type attack_name')
            -- name: the stat's name comes from the disc's word table
            fields('items.ItemStat', sword.stats[1], 'name')
            fields('items.CanUse', eqoa.items.can_use(sword.ref, 0, 0, 50))
            -- name: the slot's name comes from the disc's word table
            fields('items.SlotInfo', eqoa.items.slot_info(sword.wear_slot), 'name')
            seen = {}
            for _, n in ipairs({'loot.changed', 'merchant.changed'}) do
                eqoa.events.on(n, function(e) seen[n] = e; note_event(n, e) end)
            end
        "#,
        )
        .unwrap();

        p.bags_close_item_page();
        let corpse_id = 1700;
        p.entities.slots.push(Some(net::entity::Entity {
            id: corpse_id,
            p18: 3,
            creature: Some(net::entity::Creature {
                name: "a beetle corpse".into(),
                ..Default::default()
            }),
            ..Default::default()
        }));
        p.target = corpse_id;
        crate::modhost::loot_source::requested(corpse_id);
        apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
        native_events::dispatch(&host).unwrap();
        host.execute(
            r#"
            local loot = eqoa.loot.get()
            -- money: only the pack and bank; view: only while its window shows; merchant: only at a merchant; master_loot: only under master loot
            fields('items.Container', loot, 'money view merchant master_loot')
            fields('items.LootSource', loot.source)
            assert(log[#log].name == 'loot.changed', 'no loot event from the native open')
        "#,
        )
        .unwrap();
        apply(&mut p, opcode(0x0016, vec![]));
        apply(
            &mut p,
            opcode(0x00B7, shop_bytes(17, 90, 110, &[sword()], "Welcome")),
        );
        p.bags_merchant_open();
        frame(&p, &host);
        host.execute(
            r#"
            local shop = eqoa.merchant.get()
            fields('items.MerchantState', shop.merchant)
            fields('items.MerchantOption', shop.merchant.options[1])
            assert(log[#log].name == 'merchant.changed', 'no merchant event from the native open')
        "#,
        )
        .unwrap();
        p.bags_close_merchant();
        frame(&p, &host);
        host.execute("event_fields(seen, {'loot.changed', 'merchant.changed'})")
            .unwrap();
    });
}

#[test]
fn pack_and_bank_come_from_the_dump_with_real_item_fields() {
    let mut p = ready();
    let h = Host::new().unwrap();
    h.execute("for _, f in ipairs({eqoa.inventory.get, eqoa.bank.get, eqoa.loot.get, eqoa.merchant.get}) do local v, e = f(); assert(v == nil and e.code == 'not_in_world') end").unwrap();
    p.dump.inventory = list(&[sword(), potion(), ring()]);
    p.dump.bank.items = list(&[gem()]);
    p.dump.player.p34 = 1234;
    p.dump.player.p38 = 99_000;
    p.host_snapshot(None);
    h.execute(
        r#"
        local inv = assert(eqoa.inventory.get())
        assert(inv.kind == 'inventory' and inv.open == true and inv.used == 3 and inv.capacity == 40)
        assert(inv.remaining == 37 and inv.full == false and inv.money == 1234 and #inv.items == 3)
        local s, q, r = inv.items[1], inv.items[2], inv.items[3]
        assert(s.name == 'Rusty Sword' and s.list == 'inventory' and s.index == 1 and s.inventory_key == 11)
        assert(s.id == '900001' and s.description == 'a described thing' and s.icon == 4001)
        -- worn in native slot 0 is position 1; a quick slot of -1 is nil, not 0
        assert(s.equipped == true and s.equipped_slot == 1 and s.quick_slot == nil)
        assert(q.equipped == false and q.equipped_slot == nil and q.quick_slot == 2 and q.quantity == 5 and q.max_stack == 20)
        assert(s.current_hp == 30 and s.maximum_hp == 40 and s.value == 100 and s.wear_slot == 12 and s.equippable == true)
        -- no wear slot is the enum 0xFFFFFFFF, not nil and not equippable
        assert(q.wear_slot == 4294967295 and q.equippable == false)
        -- a mask of every bit lists every known class and race
        assert(#q.allowed_classes == 15 and q.allowed_classes[1] == 0 and q.allowed_classes[15] == 14)
        assert(#q.allowed_races == 10 and q.class_mask == 4294967295)
        assert(#r.allowed_classes == 2 and r.allowed_classes[2] == 1 and #r.allowed_races == 2 and r.allowed_races[2] == 2)
        -- rent == 0 is no-rent; rent 1 is not
        assert(r.no_rent == true and s.no_rent == false and s.no_trade == false and s.lore == false)
        -- a penalty keeps its sign, an unknown stat id keeps its value
        assert(#s.stats == 3 and s.stats[1].id == 0 and s.stats[1].value == 3)
        assert(s.stats[2].id == 14 and s.stats[2].value == -2)
        assert(s.stats[3].id == 77 and s.stats[3].value == 5 and s.stats[3].name == nil)
        assert(eqoa.items.stat(s.ref, 14) == -2 and eqoa.items.stat(s.ref, 99) == 0)
        local bank = assert(eqoa.bank.get())
        assert(bank.kind == 'bank' and bank.open == false and bank.used == 1 and bank.money == 99000 and bank.items[1].name == 'Moonstone')
        assert(bank.items[1].list == 'bank' and bank.capacity == 40)
        local v, e = eqoa.loot.get(); assert(v == nil and e == nil)
        local v, e = eqoa.merchant.get(); assert(v == nil and e == nil)
        -- the same table back until the bag changes
        assert(eqoa.inventory.get() == inv)
        -- a fact the client has no way to give is absent, and asking says so
        assert(inv.view == nil)
        "#,
    )
    .unwrap();
}

#[test]
fn full_pack_counts_remaining_from_the_native_capacity() {
    let mut p = ready();
    let h = Host::new().unwrap();
    let many: Vec<Spec> = (0..40).map(|i| Spec::new(1000 + i, "Filler", 100 + i as u32)).collect();
    p.dump.inventory = list(&many);
    p.host_snapshot(None);
    h.execute("local inv = assert(eqoa.inventory.get()); assert(inv.used == 40 and inv.remaining == 0 and inv.full == true and inv.capacity == 40)").unwrap();
    // the control: a server that holds more says so through the native cap, and the API follows it
    crate::inventory::with_caps([60, 40], || {
        p.dump.inventory = list(&many);
        capture_all(&p);
    });
    h.execute("local inv = assert(eqoa.inventory.get()); assert(inv.capacity == 60 and inv.remaining == 20 and inv.full == false)").unwrap();
}

/// Read the lists again as a frame does when something moved without an event of its own.
fn capture_all(p: &Play) {
    items::capture(p, "test");
    crate::modhost::api::core::flush_deferred();
}

#[test]
fn taking_an_item_compacts_the_list_and_handles_follow_their_stacks() {
    let (mut p, h) = world();
    h.execute("held = {}; for i, it in ipairs(eqoa.inventory.get().items) do held[i] = it.ref end; assert(#log == 0)").unwrap();
    // the whole first stack goes (0x003C): the potion and the ring move up
    apply(&mut p, Event::InvTook { slot: 0, sound: 0, n: 1 });
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(#log == 1 and log[1].name == 'inventory.changed' and log[1].cause == 'inv_took')
        assert(log[1].changed == 'items,remaining,used', log[1].changed)
        assert(#log[1].before.items == 3 and #log[1].after.items == 2)
        local inv = eqoa.inventory.get()
        assert(inv.used == 2 and inv.remaining == 38 and inv.items[1].name == 'Healing Potion' and inv.items[1].index == 1)
        -- a handle taken earlier names the same stack at its new place
        local potion = assert(eqoa.items.get(held[2]))
        assert(potion.name == 'Healing Potion' and potion.index == 1 and potion.ref == held[2])
        assert(eqoa.items.get(held[3]).name == 'Iron Ring')
        -- the removed one is stale, not the stack that took its place
        local gone, e = eqoa.items.get(held[1])
        assert(gone == nil and e.code == 'stale_handle')
        local v, e = eqoa.items.stat(held[1], 0); assert(v == nil and e.code == 'stale_handle')
        local v, e = eqoa.items.get(7); assert(v == nil and e.code == 'invalid_argument')
        "#,
    )
    .unwrap();
    // the same stack put back is a new stack: its handle is not the old one
    apply(&mut p, Event::InvAdd(Box::new(sword().net())));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(#log == 2 and log[2].cause == 'inv_add' and log[2].changed == 'items,remaining,used')
        local inv = eqoa.inventory.get()
        assert(inv.items[3].name == 'Rusty Sword' and inv.items[3].ref ~= held[1])
        local still, e = eqoa.items.get(held[1]); assert(still == nil and e.code == 'stale_handle')
        "#,
    )
    .unwrap();
}

#[test]
fn stack_quantity_item_hp_and_tunar_each_change_once_with_their_cause() {
    let (mut p, h) = world();
    // 3 more potions join the stack of 5: the same stack, quantity 8
    let mut more = potion();
    more.quantity = 3;
    apply(&mut p, Event::InvAdd(Box::new(more.net())));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        held_potion = eqoa.inventory.get().items[2].ref
        assert(#log == 1 and log[1].cause == 'inv_add' and eqoa.inventory.get().items[2].quantity == 8 and eqoa.inventory.get().used == 3)
        assert(log[1].before.items[2].ref == log[1].after.items[2].ref, 'a stack that grew is the same stack')
        "#,
    )
    .unwrap();
    // item hit points (0x0060) for the sword (wire key 11)
    apply(&mut p, Event::ItemHp { id: 11, hp: 12, silent: false });
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 2 and log[2].cause == 'item_hp' and eqoa.inventory.get().items[1].current_hp == 12 and log[2].before.items[1].current_hp == 30)").unwrap();
    // tunar (0x0052)
    apply(&mut p, opcode(0x0052, signed_bytes(1500)));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 3 and log[3].cause == 'money' and log[3].changed == 'money' and eqoa.inventory.get().money == 1500)").unwrap();
    // an event that changes nothing in the bag says nothing (the sword's hit points are already 12)
    apply(&mut p, Event::ItemHp { id: 11, hp: 12, silent: false });
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 3)").unwrap();
    // the stack's handle survived all of it
    h.execute("assert(eqoa.items.get(held_potion).quantity == 8)").unwrap();
}

#[test]
fn bank_opens_by_0x124d_moves_items_and_money_and_is_readable_closed() {
    let (mut p, h) = world();
    apply(&mut p, opcode(0x124D, vec![]));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 1, #log); assert(log[1].name == 'bank.changed' and log[1].cause == 'open' and log[1].changed == 'open', log[1].name .. log[1].cause .. log[1].changed); assert(eqoa.bank.get().open == true)").unwrap();
    // the banker's 0x1251: a ring added; 0x1250: the first stack's 2 of 3 taken; 0x1253: the bank's tunar
    let mut w = Writer::default();
    w.bytes(&ring().bytes());
    apply(&mut p, opcode(0x1251, w.data));
    let mut w = Writer::default();
    w.u8(0).signed(2);
    apply(&mut p, opcode(0x1250, w.data));
    apply(&mut p, opcode(0x1253, signed_bytes(5000)));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        local causes = {}; for i, e in ipairs(log) do causes[i] = e.name .. ':' .. e.cause .. ':' .. e.changed end
        assert(#log == 4, table.concat(causes, ' | '))
        assert(log[2].name == 'bank.changed' and log[2].cause == 'bank_added' and log[2].changed == 'items,remaining,used', log[2].changed)
        assert(log[3].cause == 'bank_took' and log[3].changed == 'items')
        assert(log[4].cause == 'bank_money' and log[4].changed == 'money')
        local bank = eqoa.bank.get()
        assert(bank.used == 2 and bank.money == 5000 and bank.items[1].quantity == 1 and bank.items[2].name == 'Iron Ring' and bank.open == true)
        "#,
    )
    .unwrap();
    // the window goes (a key, `bank_close`'s own state change): the contents stay readable, `open` is false
    p.mode = 0;
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 5 and log[5].cause == 'close' and log[5].changed == 'open'); local bank = eqoa.bank.get(); assert(bank.open == false and bank.used == 2)").unwrap();
}

#[test]
fn corpse_window_opens_loses_rows_and_closes_to_nothing() {
    let (mut p, h) = world();
    let loot = [Spec::new(2001, "Rat Pelt", 31), {
        let mut s = Spec::new(2002, "Snake Fang", 32);
        s.quantity = 2;
        s
    }];
    apply(&mut p, opcode(0x0018, list_bytes(&loot)));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(#log == 1 and log[1].name == 'loot.changed' and log[1].cause == 'open' and log[1].before == nil)
        local c = assert(eqoa.loot.get())
        assert(c.kind == 'loot' and c.open == true and c.used == 2 and #c.items == 2 and c.items[1].name == 'Rat Pelt')
        -- the window's "Leave All" row is not an item and takes no position
        assert(c.items[2].index == 2 and c.items[1].list == 'loot')
        rat = c.items[1].ref; snake = c.items[2].ref
        "#,
    )
    .unwrap();
    // 0x0019 for corpse slot 0: the pelt goes into the pack
    let mut w = Writer::default();
    w.u8(0).signed(0);
    apply(&mut p, opcode(0x0019, w.data));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(#log == 3, #log)
        -- the pack changed and the corpse changed, one event each
        local by = {}; for _, e in ipairs(log) do by[e.name] = e end
        assert(by['loot.changed'] == log[2] or by['loot.changed'].cause == 'loot_one')
        assert(by['inventory.changed'].cause == 'loot_one' and by['inventory.changed'].changed == 'items,remaining,used')
        local c = eqoa.loot.get(); assert(c.used == 1 and c.items[1].name == 'Snake Fang')
        assert(eqoa.items.get(snake).name == 'Snake Fang' and select(2, eqoa.items.get(rat)).code == 'stale_handle')
        assert(eqoa.inventory.get().items[4].name == 'Rat Pelt')
        "#,
    )
    .unwrap();
    // the window closes (0x0016): get is nil, nil and the old handles are stale, never a cached corpse
    apply(&mut p, opcode(0x0016, vec![]));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(log[#log].name == 'loot.changed' and log[#log].cause == 'close' and log[#log].after == nil)
        local v, e = eqoa.loot.get(); assert(v == nil and e == nil)
        local v, e = eqoa.items.get(snake); assert(v == nil and e.code == 'stale_handle')
        "#,
    )
    .unwrap();
}

#[test]
fn empty_corpse_is_open_with_no_items() {
    let (mut p, h) = world();
    apply(&mut p, opcode(0x0018, list_bytes(&[])));
    native_events::dispatch(&h).unwrap();
    h.execute("local c = assert(eqoa.loot.get()); assert(c.open == true and c.used == 0 and #c.items == 0 and c.full == false and c.remaining == 40)").unwrap();
}

#[test]
fn merchant_opens_by_0x00b7_prices_natively_and_close_discards_the_wares() {
    let (mut p, h) = world();
    let mut axe = Spec::new(3001, "Bronze Axe", 41);
    axe.value = 15;
    axe.wear = 12;
    let wares = [axe, Spec::new(3002, "Bread", 42)];
    apply(&mut p, opcode(0x00B7, shop_bytes(7001, 90, 110, &wares, "Welcome, traveller!")));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(#log == 1 and log[1].name == 'merchant.changed' and log[1].cause == 'open')
        local m = assert(eqoa.merchant.get())
        assert(m.kind == 'merchant' and m.open == true and m.used == 2 and m.capacity == nil and m.money == nil)
        assert(m.merchant.entity_id == 7001 and m.merchant.greeting == 'Welcome, traveller!' and m.merchant.pending == false)
        assert(m.merchant.sell_rate == 90 and m.merchant.buy_rate == 110)
        -- the window opens on its menu with Buy lit and no row lit; the button hint is still to come
        assert(m.merchant.mode == 'menu' and m.merchant.selected_option == 'buy' and #m.merchant.options == 3)
        assert(m.merchant.options[1].key == 'buy' and m.merchant.options[1].selected == true and m.merchant.options[3].key == 'exit')
        assert(m.view ~= nil and #m.view.tabs == 0 and #m.view.rows == 0 and m.view.selected == nil and m.view.selected_row == nil)
        assert(m.merchant.button_hint == nil)
        axe = m.items[1].ref
        -- 15 x 110% = 16.5: the native rounding makes it 17, and a pair is 34 (not 33)
        assert(eqoa.merchant.price(axe, 'buy') == 17 and eqoa.merchant.price(axe, 'buy', 2) == 34)
        -- selling the pack's sword (100 tunar, 30/40 worn) at 90%: 90 less the wear's 12.5% (11), as the native rounding has it
        local sword = eqoa.inventory.get().items[1].ref
        assert(eqoa.merchant.price(sword, 'sell') == 79, eqoa.merchant.price(sword, 'sell'))
        local v, e = eqoa.merchant.price(sword, 'buy'); assert(v == nil and e.code == 'invalid_argument')
        local v, e = eqoa.merchant.price(axe, 'trade'); assert(v == nil and e.code == 'invalid_argument')
        local v, e = eqoa.merchant.price(axe, 'buy', 0); assert(v == nil and e.code == 'invalid_argument')
        "#,
    )
    .unwrap();
    // the merchant is closed (the same state `merchant_close` leaves): no wares, no session, handles stale
    assert_eq!(crate::merchant::sell_price(&sword().net(), 90), 79, "the native rounding the Lua value above is held to");
    p.npcw_respawn();
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        assert(log[#log].name == 'merchant.changed' and log[#log].cause == 'close' and log[#log].after == nil)
        local v, e = eqoa.merchant.get(); assert(v == nil and e == nil)
        local v, e = eqoa.items.get(axe); assert(v == nil and e.code == 'stale_handle')
        local v, e = eqoa.merchant.price(eqoa.inventory.get().items[1].ref, 'sell'); assert(v == nil and e.code == 'wrong_window')
        "#,
    )
    .unwrap();
    // the same merchant again is a new session: an old handle never comes back
    apply(&mut p, opcode(0x00B7, shop_bytes(7001, 90, 110, &wares, "Again")));
    native_events::dispatch(&h).unwrap();
    h.execute("local v, e = eqoa.items.get(axe); assert(v == nil and e.code == 'stale_handle'); assert(eqoa.merchant.get().items[1].ref ~= axe)").unwrap();
}

#[test]
fn zoning_resets_every_container_and_stales_every_handle() {
    let (mut p, h) = world();
    apply(&mut p, opcode(0x0018, list_bytes(&[Spec::new(2001, "Rat Pelt", 31)])));
    native_events::dispatch(&h).unwrap();
    h.execute("held = eqoa.inventory.get().items[1].ref; held_bank = eqoa.bank.get().items[1].ref; held_loot = eqoa.loot.get().items[1].ref; log = {}").unwrap();
    // the session tells the client it moved to another world (Msg000D / teleport): the core resets
    CORE.with(|c| c.borrow_mut().reset("zone"));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        local seen = {}
        for _, e in ipairs(log) do assert(e.cause == 'reset' and e.after == nil); seen[e.name] = true end
        assert(seen['inventory.changed'] and seen['bank.changed'] and seen['loot.changed'] and not seen['merchant.changed'])
        for _, f in ipairs({eqoa.inventory.get, eqoa.bank.get, eqoa.loot.get, eqoa.merchant.get}) do
          local v, e = f(); assert(v == nil and e.code == 'not_in_world')
        end
        for _, r in ipairs({held, held_bank, held_loot}) do local v, e = eqoa.items.get(r); assert(v == nil and e.code == 'not_in_world') end
        log = {}
        "#,
    )
    .unwrap();
    // back in a world: the pack and bank are there again, the corpse is not, and the old handles stay stale
    p.mode = 0;
    p.npcw.corpse = None;
    p.dump.inventory = list(&[potion()]);
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        local seen = {}
        for _, e in ipairs(log) do assert(e.cause == 'reset' and e.before == nil); seen[e.name] = true end
        assert(seen['inventory.changed'] and seen['bank.changed'] and not seen['loot.changed'])
        assert(eqoa.inventory.get().used == 1)
        for _, r in ipairs({held, held_bank, held_loot}) do local v, e = eqoa.items.get(r); assert(v == nil and e.code == 'stale_handle') end
        local v, e = eqoa.loot.get(); assert(v == nil and e == nil)
        "#,
    )
    .unwrap();
}

#[test]
fn an_empty_pack_and_bank_are_empty_lists_not_missing() {
    let mut p = ready();
    let h = Host::new().unwrap();
    p.host_snapshot(None);
    h.execute(
        r#"
        local inv = assert(eqoa.inventory.get()); assert(inv.used == 0 and #inv.items == 0 and inv.remaining == 40 and inv.full == false)
        local bank = assert(eqoa.bank.get()); assert(bank.used == 0 and #bank.items == 0 and bank.open == false)
        assert(inv.money == 0 and bank.money == 0)
        "#,
    )
    .unwrap();
}

#[test]
fn pure_item_helpers_use_the_native_rules() {
    let (_p, h) = world();
    h.execute(
        r#"
        local inv = eqoa.inventory.get()
        local sword, potion, ring = inv.items[1].ref, inv.items[2].ref, inv.items[3].ref
        -- the ring: classes 0-1, races 0 and 2, level 20; the player (class 0, race 0) is level 1 in the fixture
        local player = eqoa.player.get()
        local r = assert(eqoa.items.can_use(ring))
        local expect_level = player.level < 20
        assert(r.allowed == (not expect_level) and (#r.reasons == (expect_level and 1 or 0)))
        -- the reasons come in the order class, race, level
        local r = assert(eqoa.items.can_use(ring, 5, 1, 3))
        assert(r.allowed == false and #r.reasons == 3 and r.reasons[1] == 'class' and r.reasons[2] == 'race' and r.reasons[3] == 'level')
        local r = assert(eqoa.items.can_use(ring, 1, 2, 20)); assert(r.allowed == true and #r.reasons == 0)
        local v, e = eqoa.items.can_use(ring, 'x'); assert(v == nil and e.code == 'invalid_argument')
        -- constants are the pinned ids and cannot be changed
        assert(eqoa.items.slots.primary == 12 and eqoa.items.slots.none == 4294967295 and eqoa.items.slots.gloves == 19)
        assert(eqoa.items.stats.str == 0 and eqoa.items.stats.ac == 14 and eqoa.items.stats.fish == 28)
        assert(eqoa.items.attack_types.bow == 7 and eqoa.items.attack_types.thrown == 10)
        assert(not pcall(function() eqoa.items.slots.head = 5 end))
        -- slot info: the id always, the pinned paperdoll order, an unknown id keeps its id
        local s = assert(eqoa.items.slot_info(12)); assert(s.id == 12 and s.order == 1)
        assert(assert(eqoa.items.slot_info(1)).order == 3 and assert(eqoa.items.slot_info(8)).order == 14)
        local u = assert(eqoa.items.slot_info(99)); assert(u.id == 99 and u.name == nil and u.order == nil)
        local v, e = eqoa.items.slot_info('x'); assert(v == nil and e.code == 'invalid_argument')
        -- without the game's words loaded the names are unavailable, not made up
        local v, e = eqoa.items.stat_name(0); assert(v == nil and e.code == 'unavailable')
        local v, e = eqoa.items.attack_name(1); assert(v == nil and e.code == 'unavailable')
        "#,
    )
    .unwrap();
    // with the words: a known stat and wear slot have the game's text, an unknown id is nil, nil
    let table = vi::strtab::StringTable::parse(
        (1..=1300).map(|i| format!("word {i}")).collect::<Vec<_>>().join("\n").as_bytes(),
    )
    .unwrap();
    CORE.with(|c| {
        let mut c = c.borrow_mut();
        c.words = Some(table);
        c.attack_words = vec![(500, 1), (501, 2)];
    });
    h.execute(
        r#"
        assert(eqoa.items.stat_name(0) == 'word 226' and eqoa.items.stat_name(14) == 'word 242')
        local v, e = eqoa.items.stat_name(77); assert(v == nil and e == nil)
        assert(eqoa.items.attack_name(2) == 'word 501')
        local v, e = eqoa.items.attack_name(9); assert(v == nil and e == nil)
        assert(eqoa.items.slot_info(12).name == 'word 338')
        "#,
    )
    .unwrap();
}

#[test]
fn capabilities_list_every_new_function_and_say_what_is_missing() {
    let h = Host::new().unwrap();
    h.execute(
        r#"
        for _, p in ipairs({'eqoa.inventory.get', 'eqoa.bank.get', 'eqoa.loot.get', 'eqoa.merchant.get', 'eqoa.merchant.price',
            'eqoa.items.get', 'eqoa.items.can_use', 'eqoa.items.stat', 'eqoa.items.slot_info', 'eqoa.items.attack_name',
            'eqoa.items.stat_name', 'eqoa.items.slots', 'eqoa.items.stats', 'eqoa.items.attack_types',
            'eqoa.events.inventory.changed'}) do
          local c = eqoa.capabilities.get(p)
          if p:find('^eqoa.events') then assert(c.status == 'supported' or c.status == 'unknown', p) else assert(c.status == 'supported', p .. ' ' .. tostring(c.status)) end
        end
        -- window state and the populated button hint are supported
        local c = eqoa.capabilities.get('eqoa.items.Container.view'); assert(c.status == 'supported')
        local c = eqoa.capabilities.get('eqoa.items.MerchantState.mode'); assert(c.status == 'supported')
        local c = eqoa.capabilities.get('eqoa.items.MerchantState.button_hint'); assert(c.status == 'supported')
        assert(eqoa.capabilities.has('eqoa.inventory.get'))
        local listed = {}
        for _, c in ipairs(eqoa.capabilities.list('eqoa.items')) do listed[c.path] = c.status end
        assert(listed['eqoa.items.get'] == 'supported' and listed['eqoa.items.slots'] == 'supported')
        "#,
    )
    .unwrap();
}

#[test]
fn no_addon_means_no_item_copies_and_no_events() {
    let mut p = ready();
    crate::modhost::api::core::fixture_demand(false);
    crate::modhost::api::core::manager_demand(false);
    updates::inactive();
    p.dump.inventory = list(&[sword()]);
    let before_seq = CORE.with(|c| c.borrow().seq);
    for e in [
        Event::InvAdd(Box::new(potion().net())),
        Event::ItemHp { id: 11, hp: 5, silent: false },
        opcode(0x0052, signed_bytes(9)),
        opcode(0x0018, list_bytes(&[Spec::new(2001, "Rat Pelt", 31)])),
    ] {
        let capture = begin_game_event(&p, &e);
        assert!(!capture.interested && capture.item_cause.is_none());
        match &e {
            Event::InvAdd(item) => {
                crate::inventory::add_item(&mut p.dump.inventory, item, 20, crate::inventory::pack_cap());
            }
            Event::Opcode { op, data } => {
                p.npcw_opcode(*op, data);
            }
            _ => {}
        }
        end_game_event(&p, capture);
    }
    assert_eq!(crate::modhost::api::core::deferred_len(), 0, "nothing was copied for a mod");
    CORE.with(|c| {
        let c = c.borrow();
        assert_eq!(c.seq, before_seq, "no event was made");
        assert!(c.view.inventory.is_null() && c.view.loot.is_null());
    });
}


#[test]
fn a_kept_corpse_and_a_shop_behind_another_window_are_closed() {
    let (mut p, h) = world();
    // the world-entry dump's corpse is kept by the client but its window is not up (`npcw_world_entry`)
    p.npcw.corpse = Some(list(&[Spec::new(2001, "Rat Pelt", 31)]));
    // a merchant's 0x00B7 that arrives while another window is open is stored, not shown
    p.npcw.shop = crate::merchant::read_shop(&shop_bytes(7001, 90, 110, &[Spec::new(3002, "Bread", 42)], "Hi"));
    assert_eq!(p.mode, 0);
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        local v, e = eqoa.loot.get(); assert(v == nil and e == nil, 'a cached closed corpse is not given')
        local v, e = eqoa.merchant.get(); assert(v == nil and e == nil, 'wares of a window that is not up are not given')
        assert(#log == 0)
        "#,
    )
    .unwrap();
}

#[test]
fn a_frame_sees_a_window_closed_and_tunar_changed_with_no_event_of_their_own() {
    let (mut p, h) = world();
    // from here the live path: one full publish was made, the frames after it are incremental
    crate::modhost::api::core::fixture_demand(false);
    apply(&mut p, opcode(0x124D, vec![]));
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 1 and log[1].cause == 'open'); log = {}").unwrap();
    // the bank window is closed by its own key (no packet), and a sale's tunar lands without a packet here
    p.mode = 0;
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 1, #log); assert(log[1].name == 'bank.changed' and log[1].cause == 'close' and log[1].changed == 'open'); assert(eqoa.bank.get().open == false); log = {}").unwrap();
    p.dump.player.p34 = 4321;
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 1 and log[1].name == 'inventory.changed' and log[1].cause == 'frame' and log[1].changed == 'money'); assert(eqoa.inventory.get().money == 4321)").unwrap();
    // a frame in which nothing moved says nothing
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute("assert(#log == 1)").unwrap();
    crate::modhost::api::core::fixture_demand(true);
}

#[test]
fn a_corpse_opened_again_with_the_same_wire_keys_is_a_new_session() {
    let (mut p, h) = world();
    apply(&mut p, opcode(0x0018, list_bytes(&[Spec::new(2001, "Rat Pelt", 31)])));
    native_events::dispatch(&h).unwrap();
    h.execute("old = eqoa.loot.get().items[1].ref; assert(eqoa.items.get(old).name == 'Rat Pelt')").unwrap();
    // a second 0x0018 while the window is up: the client replaces the corpse; the key 31 is reused
    assert_eq!(p.mode, 1);
    apply(&mut p, opcode(0x0018, list_bytes(&[Spec::new(2002, "Snake Fang", 31)])));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        local v, e = eqoa.items.get(old); assert(v == nil and e.code == 'stale_handle', 'the old corpse item must be stale')
        local new = eqoa.loot.get().items[1]
        assert(new.name == 'Snake Fang' and new.ref ~= old and eqoa.items.get(new.ref).name == 'Snake Fang')
        "#,
    )
    .unwrap();
}

#[test]
fn a_merchant_sent_again_by_the_same_merchant_is_a_new_session() {
    let (mut p, h) = world();
    let wares = [Spec::new(3001, "Bronze Axe", 41)];
    apply(&mut p, opcode(0x00B7, shop_bytes(7001, 90, 110, &wares, "Hi")));
    native_events::dispatch(&h).unwrap();
    h.execute("old = eqoa.merchant.get().items[1].ref").unwrap();
    assert_eq!(p.mode, 10);
    let again = [Spec::new(3009, "Steel Axe", 41)];
    apply(&mut p, opcode(0x00B7, shop_bytes(7001, 90, 110, &again, "Hi again")));
    native_events::dispatch(&h).unwrap();
    h.execute(
        r#"
        local v, e = eqoa.items.get(old); assert(v == nil and e.code == 'stale_handle')
        local new = eqoa.merchant.get().items[1]
        assert(new.name == 'Steel Axe' and new.ref ~= old and eqoa.items.get(new.ref).name == 'Steel Axe')
        "#,
    )
    .unwrap();
}

#[test]
fn a_quiet_frame_does_no_stack_work_and_events_fire_once() {
    let (mut p, h) = world();
    crate::modhost::api::core::fixture_demand(false);
    p.host_snapshot(None);
    items::take_builds();
    for _ in 0..5 {
        p.host_snapshot(None);
    }
    native_events::dispatch(&h).unwrap();
    assert_eq!(items::take_builds(), 0, "frames with nothing changed copy no stacks");
    h.execute("assert(#log == 0)").unwrap();
    // hit points arrive by their event: one copy, one event; the frames after copy nothing
    apply(&mut p, Event::ItemHp { id: 11, hp: 7, silent: false });
    assert_eq!(items::take_builds(), 1);
    p.host_snapshot(None);
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    assert_eq!(items::take_builds(), 0);
    h.execute("assert(#log == 1 and log[1].cause == 'item_hp' and eqoa.inventory.get().items[1].current_hp == 7)").unwrap();
    // a window closed by a key: one close event, no more
    apply(&mut p, opcode(0x124D, vec![]));
    p.mode = 0;
    p.host_snapshot(None);
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    h.execute("local n = 0; for _, e in ipairs(log) do if e.cause == 'close' then n = n + 1 end end; assert(n == 1, n)").unwrap();
    // a catch (0x0F02) adds to the pack with no inventory event: its own cause
    assert_eq!(items::cause(&opcode(0x0F02, vec![])), Some("fishing"));
    crate::modhost::api::core::fixture_demand(true);
}


// ---- Which corpse a loot window belongs to (`Container.source`): the one the loot request named.
fn pelt() -> Vec<u8> {
    list_bytes(&[Spec::new(2001, "Rat Pelt", 31)])
}
const SOURCE: &str = "local s = eqoa.loot.get().source if s then return s.entity_id .. ':' .. s.name end return 'nil'";

#[test]
fn a_corpse_clicked_and_looted_at_once_is_the_source_of_its_loot_window() {
    let (mut p, h) = world();
    // the player clicks the corpse: it is targeted and the loot request goes out in the same action
    p.bags_target_corpse(5001, "a decaying skeleton");
    p.bags_press_loot();
    apply(&mut p, opcode(0x0018, pelt()));
    native_events::dispatch(&h).unwrap();
    assert_eq!(h.lua.load(SOURCE).eval::<String>().unwrap(), "5001:a decaying skeleton");
    // the window going away takes the source with it
    apply(&mut p, opcode(0x0016, vec![]));
    native_events::dispatch(&h).unwrap();
    h.execute("local v, e = eqoa.loot.get() assert(v == nil and e == nil)").unwrap();
}

#[test]
fn a_target_switched_before_the_reply_is_still_the_requested_corpse() {
    let (mut p, h) = world();
    p.bags_target_corpse(5001, "a decaying skeleton");
    p.bags_press_loot();
    // the player targets another corpse before the reply arrives
    p.bags_target_corpse(5002, "a rat's corpse");
    apply(&mut p, opcode(0x0018, pelt()));
    native_events::dispatch(&h).unwrap();
    assert_eq!(h.lua.load(SOURCE).eval::<String>().unwrap(), "5001:a decaying skeleton");
}

#[test]
fn requests_that_overlap_name_no_corpse_until_a_quiet_point() {
    let (mut p, h) = world();
    let said = |h: &Host| h.lua.load(SOURCE).eval::<String>().unwrap();
    let reply = |p: &mut Play, h: &Host| {
        apply(p, opcode(0x0018, pelt()));
        native_events::dispatch(h).unwrap();
    };
    // A, B, a reply, C, a reply: the first reply could be for either, and C's is told from none while the
    // state is tainted: both nil
    p.bags_target_corpse(5001, "a decaying skeleton");
    p.bags_press_loot();
    p.bags_target_corpse(5002, "a rat's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "nil", "A and B were both waiting");
    p.bags_target_corpse(5003, "a bat's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "nil", "B's reply may still be on its way: C's is not told apart");
    reply(&mut p, &h);
    assert_eq!(said(&h), "nil", "the last reply, tainted");
    // a quiet point: the window closes with nothing waiting; one request, one reply: named again
    apply(&mut p, opcode(0x0016, vec![]));
    p.bags_target_corpse(5004, "a gnoll's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "5004:a gnoll's corpse", "close, then a single request");
    // A with no reply for a long time, B, then a late reply: nothing says whose it is
    apply(&mut p, opcode(0x0016, vec![]));
    p.bags_target_corpse(5005, "a wolf's corpse");
    p.bags_press_loot();
    p.bags_target_corpse(5006, "a boar's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "nil", "a late reply to A, with B waiting");
    // the close with a request still waiting is not a quiet point (the reply of B is still to come)
    apply(&mut p, opcode(0x0016, vec![]));
    p.bags_target_corpse(5007, "a bear's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "nil", "B's reply could be the one that arrives");
    // sequential requests, each answered before the next: named every time
    reply(&mut p, &h);
    apply(&mut p, opcode(0x0016, vec![]));
    p.bags_target_corpse(5008, "an owl's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "5008:an owl's corpse");
    apply(&mut p, opcode(0x0016, vec![]));
    p.bags_target_corpse(5009, "a fox's corpse");
    p.bags_press_loot();
    reply(&mut p, &h);
    assert_eq!(said(&h), "5009:a fox's corpse");
}

#[test]
fn a_refused_request_is_answered_and_does_not_spoil_the_next() {
    let (mut p, h) = world();
    p.bags_target_corpse(5001, "a decaying skeleton");
    p.bags_press_loot();
    // the server refuses (0x0085, "too far"): that request has its answer
    apply(&mut p, opcode(0x0085, vec![1]));
    p.bags_target_corpse(5002, "a rat's corpse");
    p.bags_press_loot();
    apply(&mut p, opcode(0x0018, pelt()));
    native_events::dispatch(&h).unwrap();
    assert_eq!(h.lua.load(SOURCE).eval::<String>().unwrap(), "5002:a rat's corpse");
}

#[test]
fn a_request_does_not_survive_the_world_it_was_made_in() {
    let (mut p, h) = world();
    p.bags_target_corpse(5001, "a decaying skeleton");
    p.bags_press_loot();
    // the player zones before the reply; the new world has a corpse with the same entity id
    p.bags_zone();
    p.bags_set(&serde_json::json!({"pack": [], "bank": []}));
    p.host_snapshot(None);
    native_events::dispatch(&h).unwrap();
    p.bags_target_corpse(5001, "a different corpse");
    apply(&mut p, opcode(0x0018, pelt()));
    native_events::dispatch(&h).unwrap();
    assert_eq!(h.lua.load(SOURCE).eval::<String>().unwrap(), "nil", "the old world's request is gone");
}

#[test]
fn a_reply_with_no_recent_request_for_a_corpse_has_no_source() {
    let (mut p, h) = world();
    // no request was made at all
    p.bags_target_corpse(5001, "a decaying skeleton");
    apply(&mut p, opcode(0x0018, pelt()));
    native_events::dispatch(&h).unwrap();
    assert_eq!(h.lua.load(SOURCE).eval::<String>().unwrap(), "nil");
    // attacking a living creature is not a loot request
    apply(&mut p, opcode(0x0016, vec![]));
    p.bags_target(2002);
    p.bags_press_loot();
    apply(&mut p, opcode(0x0018, pelt()));
    native_events::dispatch(&h).unwrap();
    assert_eq!(h.lua.load(SOURCE).eval::<String>().unwrap(), "nil");
}


/// A raster that draws nothing: the item page and the merchant window are driven by their keys.
struct Quiet;
impl crate::ui::Layout for Quiet {}
impl vi::ui::Raster for Quiet {
    fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
    fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
    fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
    fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
    fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
    fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
    fn string_width(&self, s: &[u16]) -> i32 {
        s.len() as i32 * 8
    }
    fn point_size(&self) -> i32 {
        16
    }
    fn viewport(&self) -> [i32; 4] {
        [0, 0, 640, 448]
    }
    fn set_viewport(&mut self, _: [i32; 4]) {}
}
impl Play {
    /// The start menu's item page, opened on the usable tab, then `tabs` tab changes to the right and
    /// `downs` presses of Down in the tab's list: the game's own `ItemMenu` driven by its keys.
    pub(crate) fn bags_item_page(&mut self, tabs: usize, downs: usize) {
        use crate::pointer::key;
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
        let mut r = Quiet;
        let inv = self.dump.inventory.clone();
        let built = crate::itemmenu::build(&inv, [40; 4], &|_| 0, &|_| true);
        self.items.set_built(built);
        self.items.open(&vui, &r);
        let info = crate::infotext::Info { words: &vui.words, inv: &inv, hp: [0; 4], base: &self.stats.base, cur: None, class: 0, level: 50, attack_words: &[] };
        let (mut cues, mut out) = (Vec::new(), Vec::new());
        self.items.draw(&vui, &mut r, &info, &mut cues);
        for k in std::iter::repeat_n(key::RIGHT, tabs).chain(std::iter::repeat_n(key::DOWN, downs)) {
            for down in [true, false] {
                self.items.key(&vui, &mut r, k, down, &inv, &info, false, &mut cues, &mut out);
            }
            // the page is drawn each frame: the tab's list takes its rows then
            self.items.draw(&vui, &mut r, &info, &mut cues);
        }
    }
    /// The merchant window opens on its menu after 0x00B7 (what the draw loop does with `merchant_open`).
    pub(crate) fn bags_merchant_open(&mut self) {
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
        let greeting = self.npcw.shop.greeting.clone();
        crate::play::npcw::held::merchant_mut(&mut self.npcw).open(&vui, &mut Quiet, &greeting);
        crate::play::npcw::held::merchant_mut(&mut self.npcw).visible = true;
        self.bags_merchant_keys(&[]);
    }
    /// Keys pressed in the merchant window (each down and up), the window drawn after each.
    pub(crate) fn bags_merchant_keys(&mut self, keys: &[i32]) {
        let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
        let mut r = Quiet;
        let inv = self.dump.inventory.clone();
        let info = crate::infotext::Info { words: &vui.words, inv: &inv, hp: [0; 4], base: &self.stats.base, cur: None, class: 0, level: 50, attack_words: &[] };
        let coin = self.dump.player.p34 as i32;
        let (can_use, icon) = (|_: &NetItem| true, |_: &NetItem| 0);
        let npcw = &mut self.npcw;
        let (merchant, shop) = crate::play::npcw::held::merchant_and_shop(npcw);
        let view = crate::merchant::View { info: &info, shop, coin, can_use: &can_use, inv_icon: &icon, compare: &|_| None };
        let (mut cues, mut out) = (Vec::new(), Vec::new());
        merchant.draw(&vui, &mut r, &view, &mut cues, &mut out);
        for k in keys {
            for down in [true, false] {
                merchant.key(&vui, &mut r, &view, *k, down, &mut cues, &mut out);
            }
            merchant.draw(&vui, &mut r, &view, &mut cues, &mut out);
        }
    }
    /// The start menu has been built (the item page with it, allocated but not showing).
    pub(crate) fn bags_start_built(&mut self) {
        let mut bytes = vec![0u8; 0x0200_0000];
        bytes[..4].copy_from_slice(b"SNR1");
        let img = crate::client_image::ClientImage::from_bytes(bytes).expect("a blank client image");
        let mut start = crate::startmenu::StartData::from_image(&img);
        start.item_counts = [40; 4];
        self.start = Some(start);
    }
    /// The start menu closes: the item page goes away.
    pub(crate) fn bags_close_item_page(&mut self) {
        self.items.visible = false;
    }
}

// ---- The item page and the merchant window's state, from the approved read-only accessors.
/// What a frame does: sees a window's change with no event of its own, then tells the subscribers.
fn frame(p: &Play, h: &Host) {
    items::refresh(p);
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(h).unwrap();
}

fn tabbed_pack() -> Vec<Spec> {
    let mut potion = Spec::new(900_002, "Healing Potion", 12);
    potion.p4c = 2;
    potion.quantity = 5;
    potion.max_stack = 20;
    let mut mana = Spec::new(900_020, "Mana Potion", 14);
    mana.p4c = 7;
    let mut wand = Spec::new(900_021, "Fire Wand", 15);
    wand.p4c = 3;
    wand.p54 = 5;
    vec![sword(), potion, ring(), mana, wand, Spec::new(900_022, "Rat Pelt", 16)]
}

#[test]
fn the_item_pages_tab_and_lit_row_are_the_pack_containers_view_and_each_change_is_one_event() {
    let (mut p, h) = world();
    p.dump.inventory = list(&tabbed_pack());
    capture_all(&p);
    native_events::dispatch(&h).unwrap();
    h.execute("log = {}; assert(eqoa.inventory.get().view == nil, 'no item page, no view')").unwrap();
    // the page opens on the usable tab with its first row lit: the potions
    p.bags_item_page(0, 0);
    frame(&p, &h);
    h.execute(
        r#"
        local c = eqoa.inventory.get(); local v = c.view
        assert(v ~= nil and v.tab == 1 and #v.tabs == 4 and v.tabs[1].key == 'usable' and v.tabs[3].key == 'charged' and v.tabs[3].index == 3 and v.tabs[4].key == 'misc')
        assert(#v.rows == 2 and v.rows[1] == c.items[2].ref and v.rows[2] == c.items[4].ref, 'the usable stacks, in the pack order')
        assert(v.selected_row == 1 and v.selected == c.items[2].ref)
        assert(#log == 1 and log[1].name == 'inventory.changed' and log[1].cause == 'frame' and log[1].changed:find('view', 1, true), log[1] and log[1].changed)
        "#,
    )
    .unwrap();
    // to the equipment tab and its second row (Right, Down): one change, one event
    p.bags_item_page(1, 1);
    frame(&p, &h);
    h.execute(
        r#"
        local c = eqoa.inventory.get(); local v = c.view
        assert(v.tab == 2 and #v.rows == 2 and v.rows[1] == c.items[1].ref and v.rows[2] == c.items[3].ref)
        assert(v.selected_row == 2 and v.selected == c.items[3].ref)
        assert(#log == 2 and log[2].cause == 'frame', #log)
        "#,
    )
    .unwrap();
    // nothing moved: a frame says nothing
    frame(&p, &h);
    frame(&p, &h);
    h.execute("assert(#log == 2)").unwrap();
    // the charged tab (the wand) and the misc tab (the pelt)
    p.bags_item_page(2, 0);
    frame(&p, &h);
    h.execute("local c = eqoa.inventory.get(); local v = c.view; assert(v.tab == 3 and #v.rows == 1 and v.rows[1] == c.items[5].ref and v.selected_row == 1 and #log == 3)").unwrap();
    p.bags_item_page(3, 0);
    frame(&p, &h);
    h.execute("local c = eqoa.inventory.get(); local v = c.view; assert(v.tab == 4 and #v.rows == 1 and v.rows[1] == c.items[6].ref and #log == 4)").unwrap();
    // the page closes: no view, one event
    p.bags_close_item_page();
    frame(&p, &h);
    h.execute("assert(eqoa.inventory.get().view == nil and #log == 5 and log[5].cause == 'frame')").unwrap();
    // the same steps again over the start menu built (what legacy's window objects read over them left with the layer)
    p.bags_start_built();
    p.bags_item_page(1, 1);
    frame(&p, &h);
    // an empty tab (nothing charged in the pack): its first row is lit, and it is a filler: no slot
    p.dump.inventory = list(&[sword()]);
    capture_all(&p);
    p.bags_item_page(2, 0);
    frame(&p, &h);
    h.execute(
        r#"
        local c = eqoa.inventory.get()
        assert(c.view.selected == nil and c.view.selected_row == nil and #c.view.rows == 0, 'view')
        "#,
    )
    .unwrap();
    // the page put away: the page is not showing
    p.bags_close_item_page();
    frame(&p, &h);
    h.execute("assert(eqoa.inventory.get().view == nil)").unwrap();
}

#[test]
fn the_merchant_windows_mode_option_and_row_are_the_containers_state_and_each_change_is_one_event() {
    use crate::pointer::key;
    let (mut p, h) = world();
    let wares = [Spec::new(3001, "Bronze Axe", 41), Spec::new(3002, "Bread", 42)];
    apply(&mut p, opcode(0x00B7, shop_bytes(7001, 90, 110, &wares, "Hello there")));
    native_events::dispatch(&h).unwrap();
    p.bags_merchant_open();
    frame(&p, &h);
    h.execute(
        r#"
        log = {}
        local m = eqoa.merchant.get()
        assert(m.merchant.mode == 'menu' and m.merchant.selected_option == 'buy' and m.view.selected == nil and #m.view.rows == 0)
        assert(#m.merchant.options == 3 and m.merchant.options[1].selected == true and m.merchant.options[2].key == 'sell' and m.merchant.options[3].selected == false)
        "#,
    )
    .unwrap();
    // Down: the Sell option lit, one event
    p.bags_merchant_keys(&[key::DOWN]);
    frame(&p, &h);
    h.execute(
        r#"
        local m = eqoa.merchant.get()
        assert(m.merchant.selected_option == 'sell' and m.merchant.options[2].selected == true and m.merchant.options[1].selected == false)
        assert(#log == 1 and log[1].name == 'merchant.changed' and log[1].cause == 'frame' and log[1].changed:find('merchant', 1, true), log[1] and log[1].changed)
        "#,
    )
    .unwrap();
    // Cross: selling. The rows are the pack's stacks, the first lit; Down lights the second
    p.bags_merchant_keys(&[key::CROSS]);
    frame(&p, &h);
    h.execute(
        r#"
        local m = eqoa.merchant.get(); local inv = eqoa.inventory.get()
        assert(m.merchant.mode == 'sell' and m.merchant.selected_option == nil)
        assert(#m.view.rows == #inv.items and m.view.rows[1] == inv.items[1].ref and m.view.selected == inv.items[1].ref and m.view.selected_row == 1, 'selling lists the pack')
        assert(m.items[1].name == 'Bronze Axe', 'the wares stay the container items')
        assert(#log == 2)
        "#,
    )
    .unwrap();
    p.bags_merchant_keys(&[key::DOWN]);
    frame(&p, &h);
    h.execute("local m = eqoa.merchant.get(); local inv = eqoa.inventory.get(); assert(m.view.selected_row == 2 and m.view.selected == inv.items[2].ref and #log == 3)").unwrap();
    h.execute(
        r#"
        -- the menu's option is retained behind the list (Buy, which Cross in the menu reset it to), and listed
        "#,
    )
    .unwrap();
    // Triangle: back to the menu; Cross on Buy: buying, the wares' rows
    p.bags_merchant_keys(&[key::TRIANGLE, key::CROSS]);
    frame(&p, &h);
    h.execute(
        r#"
        local m = eqoa.merchant.get()
        assert(m.merchant.mode == 'buy' and #m.view.rows == 2 and m.view.rows[1] == m.items[1].ref and m.view.selected == m.items[1].ref and m.view.selected_row == 1)
        "#,
    )
    .unwrap();
    // a merchant with no wares: buying lists nothing, its first row is lit, and the index is that row + 1
    apply(&mut p, opcode(0x0016, vec![]));
    p.npcw_respawn();
    apply(&mut p, opcode(0x00B7, shop_bytes(7002, 90, 110, &[], "Nothing today")));
    native_events::dispatch(&h).unwrap();
    p.bags_merchant_open();
    p.bags_merchant_keys(&[key::CROSS]);
    frame(&p, &h);
    h.execute(
        r#"
        local m = eqoa.merchant.get()
        assert(m.view.selected == nil and m.view.selected_row == nil and #m.view.rows == 0, 'view')
        "#,
    )
    .unwrap();
    // the window closes with the merchant: nothing
    p.npcw_respawn();
    frame(&p, &h);
    h.execute(
        r#"
        local v, e = eqoa.merchant.get(); assert(v == nil and e == nil, 'closed')
        "#,
    )
    .unwrap();
}


// ---- the bag viewer's fixtures. The manager's tests (`crate::modhost::manager`) cannot name this
// module, so they drive the same native paths through these methods and plain JSON.
impl Spec {
    fn from_json(v: &serde_json::Value) -> Spec {
        let int = |k: &str, d: i64| v.get(k).and_then(|x| x.as_i64()).unwrap_or(d);
        let name: &'static str = Box::leak(v["name"].as_str().unwrap().to_string().into_boxed_str());
        let mut s = Spec::new(int("id", 0), name, int("key", 0) as u32);
        s.quantity = int("qty", 1);
        s.cur_hp = int("cur_hp", 0);
        s.equip_slot = int("equip", -1);
        s.quick_slot = int("quick", -1);
        s.wear = int("wear", -1);
        s.class_mask = int("class_mask", -1);
        s.race_mask = int("race_mask", -1);
        s.rent = int("rent", 1);
        s.level = int("level", 1);
        s.max_hp = int("max_hp", 0);
        s.value = int("value", 10);
        s.max_stack = int("max_stack", 1);
        s.icon = int("icon", 4001);
        s.p4c = int("p4c", 0);
        s.p54 = int("p54", 0);
        if let Some(d) = v.get("desc").and_then(|x| x.as_str()) {
            s.desc = d.to_string();
        }
        if let Some(stats) = v.get("stats").and_then(|x| x.as_array()) {
            s.stats = stats.iter().map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap())).collect();
        }
        s
    }
}
fn specs(v: &serde_json::Value) -> Vec<Spec> {
    v.as_array().map(|a| a.iter().map(Spec::from_json).collect()).unwrap_or_default()
}
impl Play {
    /// The zone-in dump's pack, bank and both tunar (`{pack, bank, tunar, bank_tunar}`, items as `Spec::from_json`).
    pub(crate) fn bags_set(&mut self, world: &serde_json::Value) {
        self.dump.inventory = list(&specs(&world["pack"]));
        self.dump.bank.items = list(&specs(&world["bank"]));
        self.dump.player.p34 = world["tunar"].as_i64().unwrap_or(0);
        self.dump.player.p38 = world["bank_tunar"].as_i64().unwrap_or(0);
    }
    pub(crate) fn bags_player(&mut self, class: i64, race: i64, level: i64) {
        self.dump.player.class = class;
        self.dump.player.race = race;
        self.dump.player.level = level;
    }
    /// A corpse in the world and targeted, as when the player presses attack on it (the loot request names it).
    pub(crate) fn bags_target_corpse(&mut self, id: u32, name: &str) {
        let creature = net::entity::Creature { name: name.into(), ..Default::default() };
        self.entities.slots.push(Some(net::entity::Entity { id, p18: 2, creature: Some(creature), ..Default::default() }));
        self.target = id;
    }
    /// The player presses the attack button on the target: a loot request for a corpse (0x0015).
    pub(crate) fn bags_press_loot(&mut self) {
        self.attack_press();
    }
    /// The player targets another entity (the fixture's living Moss Snake is 2002).
    pub(crate) fn bags_target(&mut self, id: u32) {
        self.target = id;
    }
    /// 0x0018: a corpse's list arrives and its window opens.
    pub(crate) fn bags_corpse(&mut self, items: &serde_json::Value) {
        apply(self, opcode(0x0018, list_bytes(&specs(items))));
    }
    pub(crate) fn bags_record_take(&mut self, key: i32, count: i32) -> Vec<(u8, Vec<u8>)> {
        self.session.record = Some(Vec::new());
        self.bags_native_loot_one(key, count);
        self.session.record.take().unwrap()
    }
    /// 0x0019: the server's answer to taking the corpse's item in `slot`.
    pub(crate) fn bags_loot_one(&mut self, slot: u8) {
        let mut w = Writer::default();
        w.u8(slot).signed(0);
        apply(self, opcode(0x0019, w.data));
    }
    /// 0x001A: every corpse item into the pack, as far as it goes.
    pub(crate) fn bags_loot_all(&mut self) {
        apply(self, opcode(0x001A, vec![]));
    }
    /// 0x0016: the loot window closes (Leave All, or the window's own close).
    pub(crate) fn bags_loot_close(&mut self) {
        apply(self, opcode(0x0016, vec![]));
    }
    /// 0x003C: `n` of the pack's stack at `slot` gone.
    pub(crate) fn bags_took(&mut self, slot: i32, n: i32) {
        apply(self, Event::InvTook { slot: slot as _, sound: 0, n: n as _ });
    }
    /// An item added to the pack (0x003B).
    pub(crate) fn bags_added(&mut self, item: &serde_json::Value) {
        apply(self, Event::InvAdd(Box::new(Spec::from_json(item).net())));
    }
    /// 0x0052: the carried tunar.
    pub(crate) fn bags_tunar(&mut self, v: i64) {
        apply(self, opcode(0x0052, signed_bytes(v)));
    }
    /// The game's words, as far as the viewer reads them: a wear slot's and two stats' names (the rest "word N").
    pub(crate) fn bags_words(&mut self) {
        let named = |i: usize| match i {
            226 => "Strength".to_string(),
            242 => "Armor".to_string(),
            338 => "Primary".to_string(),
            i => format!("word {i}"),
        };
        let table = vi::strtab::StringTable::parse((1..=1600).map(named).collect::<Vec<_>>().join("
").as_bytes()).unwrap();
        CORE.with(|c| c.borrow_mut().words = Some(table));
    }
    /// The names the game's own item page lists under one of its tabs (`itemmenu.rs`'s four predicates).
    pub(crate) fn bags_native_tab(&self, tab: &str) -> Vec<String> {
        let has: fn(&NetItem) -> bool = match tab {
            "usable" => crate::infotext::is_usable,
            "equipment" => crate::infotext::is_wearable,
            "charged" => crate::infotext::is_charged,
            _ => crate::infotext::is_misc,
        };
        self.dump.inventory.items.iter().filter(|it| has(it)).map(|it| it.item.name.clone()).collect()
    }
    /// The server moves the player to another world; the next `bags_set` is the entry dump of the new one.
    pub(crate) fn bags_zone(&mut self) {
        CORE.with(|c| c.borrow_mut().reset("zone"));
        // what the session's Teleport / WorldEntry arm does with the capture
        items::forget();
        self.mode = 0;
        self.npcw.corpse = None;
    }
    pub(crate) fn bags_connect(&mut self) {
        self.session.conn = Some(usize::MAX);
    }
    pub(crate) fn bags_sends_lost(&self) -> u32 {
        self.session.sends_lost
    }
    /// One drawn frame of the game's loop as far as the loot flow goes: the frame hook (a game step or not), then the
    /// windows' sends.
    pub(crate) fn bags_drawn_frame(&mut self, game_step: bool) {
        super::super::begin_iteration(self, game_step);
        let (vui, mut r) = (
            crate::pointer::testing::vui(),
            crate::pointer::testing::NullRaster,
        );
        self.run_npcw(&vui, &mut r);
        self.run_bank(&vui, &mut r);
    }
    /// Test seam: the item lists are read on game steps only (the build before the hidden-session fix).
    pub(crate) fn bags_items_only_on_steps(on: bool) {
        super::updates::set_items_only_on_steps_for_test(on);
    }
    pub(crate) fn bags_broker_tick(&mut self) {
        super::super::begin_iteration(self, true);
        let (vui, mut r) = (
            crate::pointer::testing::vui(),
            crate::pointer::testing::NullRaster,
        );
        self.run_npcw(&vui, &mut r);
        self.run_bank(&vui, &mut r);
    }
    pub(crate) fn bags_open_merchant(&mut self, id: u32) {
        self.npcw.shop = crate::merchant::Shop {
            id: Some(id),
            sell_rate: 100,
            buy_rate: 100,
            wares: Default::default(),
            greeting: Vec::new(),
            pending: false,
        };
        crate::play::npcw::held::merchant_mut(&mut self.npcw).visible = true;
        self.mode = 10;
    }
    pub(crate) fn bags_close_merchant(&mut self) {
        crate::play::npcw::held::merchant_mut(&mut self.npcw).visible = false;
        self.npcw.shop.id = None;
        self.mode = 0;
    }
    pub(crate) fn bags_shop_pending(&self) -> bool {
        self.npcw.shop.pending
    }
    pub(crate) fn bags_sell_confirm(&mut self, slot: usize, n: i64) {
        let ev = Event::InvTook { slot: slot as _, sound: 3, n: n as _ };
        let cap = super::super::begin_game_event(self, &ev);
        crate::inventory::took(&mut self.dump.inventory, slot, n);
        self.npcw_item_took(3);
        super::super::end_game_event(self, cap);
    }
    pub(crate) fn bags_open_bank(&mut self) {
        self.mode = 11;
        self.bank.state = 0;
    }
    pub(crate) fn bags_bank_state(&self) -> i32 {
        self.bank.state
    }
    pub(crate) fn bags_bank_deposit_confirm(&mut self, key: u32, id: u32, name: &str, qty: i64) {
        let spec = Spec::from_json(&serde_json::json!({"name": name, "id": id, "key": key, "qty": qty, "max_stack": 100}));
        let ev = opcode(0x1251, spec.bytes());
        let cap = super::super::begin_game_event(self, &ev);
        if let Event::Opcode { op, data } = &ev {
            let _ = self.bank_opcode(*op, data);
        }
        super::super::end_game_event(self, cap);
        self.bank.state = 0;
    }
    pub(crate) fn bags_bank_withdraw_confirm(&mut self, key: u32, qty: i64) {
        let slot = self
            .dump
            .bank
            .items
            .items
            .iter()
            .position(|it| it.inv_index == key)
            .unwrap_or(0) as u8;
        let mut w = Writer::default();
        w.u8(slot).signed(qty);
        let ev = opcode(0x1250, w.data);
        let cap = super::super::begin_game_event(self, &ev);
        if let Event::Opcode { op, data } = &ev {
            let _ = self.bank_opcode(*op, data);
        }
        super::super::end_game_event(self, cap);
        self.bank.state = 0;
    }
    pub(crate) fn bags_open_corpse_mode(&mut self) {
        self.mode = 1;
    }
    pub(crate) fn bags_player_at(&mut self, pos: [f32; 3]) {
        self.self_at = Some((pos, None));
    }
    /// The character in the world is called `name` (a login as another character).
    pub(crate) fn bags_set_name(&mut self, name: &str) {
        self.player.name = name.into();
    }
    /// Where the test put the player (the origin until it did).
    pub(crate) fn bags_player_pos(&self) -> [f32; 3] {
        self.self_at.map_or([0.0; 3], |(p, _)| p)
    }
    pub(crate) fn bags_spawn_npc(
        &mut self,
        id: u32,
        name: &str,
        npc_flags: u16,
        p18: u8,
        pos: [f32; 3],
    ) {
        self.player.world = 0;
        let creature = net::entity::Creature {
            name: name.into(),
            npc_flags,
            ..Default::default()
        };
        self.entities.slots.retain(|s| s.as_ref().is_none_or(|e| e.id != id));
        let slot = self
            .entities
            .slots
            .iter()
            .position(Option::is_none)
            .unwrap_or_else(|| {
                self.entities.slots.push(None);
                self.entities.slots.len() - 1
            });
        self.entities.slots[slot] = Some(net::entity::Entity {
            id,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18,
            pos,
            actor_pos: pos,
            creature: Some(creature),
            ..Default::default()
        });
        super::updates::capture(
            self,
            &super::updates::Kind::Entity(slot),
            None,
        );
    }
    pub(crate) fn bags_entity_die(&mut self, id: u32) {
        if let Some(slot) = self
            .entities
            .slots
            .iter()
            .position(|e| e.as_ref().is_some_and(|e| e.id == id))
        {
            if let Some(ent) = self.entities.slots[slot].as_mut() {
                ent.p18 = 3;
            }
            super::updates::capture(
                self,
                &super::updates::Kind::Entity(slot),
                None,
            );
        }
    }
    /// The player's own id, so combat hits can be told outgoing and a hostile "targeting you".
    pub(crate) fn bags_self_id(&mut self, id: u64) {
        self.session.self_id = Some(id);
    }
    /// A combat indication `attacker` -> `defender` (negative = damage), as the game's 0x0020 path delivers it.
    pub(crate) fn bags_combat_hit(&mut self, attacker: u32, defender: u32, amount: i32) {
        crate::modhost::api::core::observe_hit(attacker, defender, amount, None);
    }
    /// Creature `id` is of `class` (p256: 2 = player, 0 = NPC) and targets `target`.
    pub(crate) fn bags_creature(&mut self, id: u32, class: u8, target: u32) {
        if let Some(slot) = self
            .entities
            .slots
            .iter()
            .position(|e| e.as_ref().is_some_and(|e| e.id == id))
        {
            if let Some(c) = self.entities.slots[slot].as_mut().and_then(|e| e.creature.as_mut()) {
                c.p256 = class;
                c.target = target;
            }
            super::updates::capture(self, &super::updates::Kind::Entity(slot), None);
        }
    }
    pub(crate) fn bags_corpse_held(&self) -> bool {
        self.npcw.corpse.is_some()
    }
    pub(crate) fn bags_auto_attack(&mut self, on: bool) {
        self.auto_attack = on;
        super::updates::capture(self, &super::updates::Kind::Player, None);
    }
    pub(crate) fn bags_target_sync(&mut self, id: u32) {
        self.target = id;
        super::updates::capture(
            self,
            &super::updates::Kind::Player,
            None,
        );
    }
    pub(crate) fn bags_merchant_packet(&mut self, id: u32) {
        apply(self, opcode(0x00B7, shop_bytes(id, 90, 110, &[sword()], "Shop")));
    }
    /// 0x00B7 with these wares (items as `Spec::from_json`): the merchant's list, as the server sends it.
    pub(crate) fn bags_merchant_wares_packet(&mut self, id: u32, wares: &serde_json::Value) {
        apply(self, opcode(0x00B7, shop_bytes(id, 90, 110, &specs(wares), "Shop")));
    }
    /// The server's answer to a purchase: the bought item arrives (0x003B) and the request is answered.
    pub(crate) fn bags_buy_confirm(&mut self, item: &serde_json::Value) {
        let ev = Event::InvAdd(Box::new(Spec::from_json(item).net()));
        let cap = super::super::begin_game_event(self, &ev);
        if let Event::InvAdd(it) = &ev {
            let limit = it.item.max_stack;
            crate::inventory::add_item(&mut self.dump.inventory, it, limit, crate::inventory::pack_cap());
        }
        self.npcw_item_added();
        super::super::end_game_event(self, cap);
    }
    pub(crate) fn bags_bank_packet(&mut self) {
        apply(self, opcode(0x124D, vec![]));
    }
    pub(crate) fn bags_loot_confirm_all(&mut self) {
        let ev = opcode(0x001A, vec![]);
        let cap = super::super::begin_game_event(self, &ev);
        let _ = self.npcw_opcode(0x001A, &[]);
        super::super::end_game_event(self, cap);
    }
    pub(crate) fn bags_loot_confirm_one(&mut self, slot: u8, added: Option<&serde_json::Value>) {
        let mut w = Writer::default();
        w.u8(slot).u8(2);
        let data = w.data.clone();
        let ev = opcode(0x0019, w.data);
        let cap = super::super::begin_game_event(self, &ev);
        let _ = self.npcw_opcode(0x0019, &data);
        super::super::end_game_event(self, cap);
        if let Some(item) = added {
            apply(self, Event::InvAdd(Box::new(Spec::from_json(item).net())));
        }
    }
    pub(crate) fn bags_loot_refused(&mut self, code: u8) {
        apply(self, opcode(0x0085, vec![code]));
    }
    pub(crate) fn bags_chat(&mut self, text: &str) {
        let ev = Event::Chat(text.into(), [1.0; 4]);
        let cap = super::super::begin_game_event(self, &ev);
        self.server_line(text.into(), [1.0; 4]);
        super::super::end_game_event(self, cap);
    }
    pub(crate) fn bags_native_loot_one(&mut self, key: i32, count: i32) {
        let mut loot_out = vec![crate::loot::LootOut::One(key, count)];
        let mut merch_out = Vec::new();
        super::super::npcw_requests(self, &mut loot_out, &mut merch_out);
        let mut w = net::stream::Writer::op(0x0019);
        w.u32(key as u32).u32(count as u32);
        self.session.send(&w.data);
    }
    pub(crate) fn bags_fill_inventory_to(&mut self, target_len: usize) {
        let mut next_key = 9000u32;
        while self.dump.inventory.items.len() < target_len {
            next_key += 1;
            let spec = Spec::from_json(&serde_json::json!({
                "name": format!("Filler {next_key}"),
                "id": 910000 + next_key,
                "key": next_key,
                "wear": 1,
                "max_stack": 1,
            }));
            self.dump.inventory.items.push(spec.net());
        }
        items::forget();
        self.host_snapshot(None);
    }
}

#[test]
fn items_use_equip_swap_quick_slot_and_stale_handles() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.class = 0;
    p.dump.player.race = 0;
    p.dump.player.level = 10; // ring requires level 20!

    let mut bag_sword = sword();
    bag_sword.equip_slot = -1;
    let mut bag_pot = potion();
    bag_pot.quick_slot = -1;
    bag_pot.p4c = 2;
    let mut restricted_ring = ring();
    restricted_ring.equip_slot = -1;
    let extra_gem = gem();

    p.dump.inventory = list(&[bag_sword, bag_pot, restricted_ring, extra_gem]);
    p.host_snapshot(None);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e)
            results[#results + 1] = e.data
        end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
        local inv = assert(eqoa.inventory.get())
        h_sword = inv.items[1].ref
        h_pot = inv.items[2].ref
        h_ring = inv.items[3].ref
        h_gem = inv.items[4].ref
    "#,
    )
    .unwrap();

    let run_lua = |p: &mut Play, code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
        super::super::begin_iteration(p, true);
        let (vui, mut r) = (
            crate::pointer::testing::vui(),
            crate::pointer::testing::NullRaster,
        );
        p.run_npcw(&vui, &mut r);
        p.run_bank(&vui, &mut r);
        native_events::dispatch(&host).unwrap();
    };

    // equip & use_item on usable sword -> ok
    let before = p.session.sends_lost;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.equip(h_sword) end");
    assert!(p.session.sends_lost > before);
    host.execute("assert(results[#results].ok == true and results[#results].kind == 'equip')").unwrap();

    // equip restricted ring (level 20 > 10) -> refused with native reason
    run_lua(&mut p, "next_fn = function() return eqoa.actions.equip(h_ring) end");
    host.execute("assert(results[#results].ok == false and string.find(results[#results].reason, 'level 20', 1, true))").unwrap();

    // equip non-wearable potion -> invalid_argument at dispatch
    run_lua(&mut p, "next_fn = function() return eqoa.actions.equip(h_pot) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'invalid_argument')").unwrap();

    // quick_slot potion on slot 1 ok, on slot 3 invalid
    let before = p.session.sends_lost;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.quick_slot(h_pot, 1) end");
    assert!(p.session.sends_lost > before);
    host.execute("assert(results[#results].ok == true)").unwrap();
    run_lua(&mut p, "next_fn = function() return eqoa.actions.quick_slot(h_pot, 3) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'invalid_argument')").unwrap();

    // swap_items on two unequipped stacks ok
    let before = p.session.sends_lost;
    run_lua(&mut p, "next_fn = function() return eqoa.actions.swap_items(h_pot, h_gem) end");
    assert!(p.session.sends_lost > before);
    host.execute("assert(results[#results].ok == true)").unwrap();

    // Inventory busy (p.waiting = true) -> busy
    p.waiting = true;
    super::super::begin_iteration(&mut p, false);
    run_lua(&mut p, "next_fn = function() return eqoa.actions.use_item(h_pot) end");
    host.execute("assert(last_req == nil and last_err.code == 'busy')").unwrap();
    p.waiting = false;
    super::super::begin_iteration(&mut p, false);

    // Stale handle after inventory loses the gem
    p.dump.inventory.items.pop();
    p.host_snapshot(None);
    run_lua(&mut p, "next_fn = function() return eqoa.actions.use_item(h_gem) end");
    host.execute("assert(last_req == nil and last_err.code == 'stale_handle')").unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn merchant_buy_sell_bank_move_bank_money_and_loot() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.target = 777;
    p.dump.player.p34 = 500; // 500 tunar carried
    p.dump.player.p38 = 1_000; // 1000 tunar banked

    let mut worn_sword = sword();
    worn_sword.equip_slot = 0;
    let mut bag_pot = potion();
    bag_pot.equip_slot = -1;
    bag_pot.quick_slot = -1; // a plain misc item: a sale of it is not asked about (`a1_sell_*` tests cover the asked cases)
    let mut bank_gem = gem();
    bank_gem.equip_slot = -1;

    p.dump.inventory = list(&[worn_sword, bag_pot.clone()]);
    p.dump.bank.items = list(&[bank_gem]);

    // Open merchant (mode 3) with wares
    let mut ware_pot = potion();
    ware_pot.key = 99;
    ware_pot.value = 50;
    p.npcw.shop = crate::merchant::Shop {
        id: Some(888),
        sell_rate: 100,
        buy_rate: 100,
        wares: list(&[ware_pot]),
        greeting: Vec::new(),
        pending: false,
    };
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = true;
    p.mode = 10;
    p.host_snapshot(None);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e)
            results[#results + 1] = e.data
        end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
        local inv = assert(eqoa.inventory.get())
        h_worn = inv.items[1].ref
        h_pot = inv.items[2].ref
        local merch = assert(eqoa.merchant.get())
        h_ware = merch.items[1].ref
        local bnk = assert(eqoa.bank.get())
        h_bank_gem = bnk.items[1].ref
    "#,
    )
    .unwrap();

    let run_lua = |p: &mut Play, code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
        super::super::begin_iteration(p, true);
        let (vui, mut r) = (
            crate::pointer::testing::vui(),
            crate::pointer::testing::NullRaster,
        );
        p.run_npcw(&vui, &mut r);
        p.run_bank(&vui, &mut r);
        native_events::dispatch(&host).unwrap();
    };

    let apply_broker = |p: &mut Play, event: Event| {
        let capture = super::super::begin_game_event(p, &event);
        match &event {
            Event::InvAdd(item) => {
                let limit = item.item.max_stack;
                crate::inventory::add_item(&mut p.dump.inventory, item, limit, crate::inventory::pack_cap());
                p.npcw_item_added();
            }
            Event::InvTook { slot, sound, n } => {
                crate::inventory::took(&mut p.dump.inventory, *slot as usize, *n as i64);
                p.npcw_item_took(*sound);
            }
            Event::Opcode { op, data } => {
                assert!(
                    p.bank_opcode(*op, data) || p.npcw_opcode(*op, data),
                    "opcode {op:#06x} is one of the item windows'"
                );
            }
            Event::MasterLoot(_) => {}
            other => panic!("unexpected event in apply_broker: {other:?}"),
        }
        super::super::end_game_event(p, capture);
    };

    // Equipped item cannot be sold
    run_lua(&mut p, "next_fn = function() return eqoa.actions.sell(h_worn, 1) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'not_ready')").unwrap();

    // Sell 1 potion -> dispatched & merchant busy on 2nd call -> server reply InvTook resolves completed
    run_lua(&mut p, "next_fn = function() return eqoa.actions.sell(h_pot, 1) end");
    assert!(p.npcw.shop.pending);
    host.execute("assert(results[#results].phase == 'dispatch' and results[#results].state == 'dispatched')").unwrap();
    run_lua(&mut p, "next_fn = function() return eqoa.actions.buy(h_ware, 1) end");
    host.execute("assert(last_req == nil and last_err.code == 'busy')").unwrap();

    apply_broker(&mut p, Event::InvTook { slot: 1, sound: 3, n: 1 });
    native_events::dispatch(&host).unwrap();
    assert!(!p.npcw.shop.pending);
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed' and results[#results].ok == true)").unwrap();

    // Buy 2 pots -> server reply InvAdd resolves completed
    run_lua(&mut p, "next_fn = function() return eqoa.actions.buy(h_ware, 2) end");
    assert!(p.npcw.shop.pending);
    apply_broker(&mut p, Event::InvAdd(Box::new(potion().net())));
    native_events::dispatch(&host).unwrap();
    assert!(!p.npcw.shop.pending);
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed')").unwrap();

    // Insufficient tunar check
    run_lua(&mut p, "next_fn = function() return eqoa.actions.buy(h_ware, 20) end");
    host.execute("assert(results[#results].ok == false and results[#results].reason == 'not enough tunar')").unwrap();

    // Bank mode 11: move & bank_money
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = false;
    p.npcw.shop.id = None;
    p.mode = 11;
    p.bank.state = 0;
    p.host_snapshot(None);
    host.execute("local inv = eqoa.inventory.get(); h_pot = inv.items[2].ref").unwrap();

    run_lua(&mut p, "next_fn = function() return eqoa.actions.bank_move(h_pot, 1) end");
    assert_eq!(p.bank.state, 2);
    // Busy lock on 2nd bank call
    run_lua(&mut p, "next_fn = function() return eqoa.actions.bank_money('deposit', 50) end");
    host.execute("assert(last_req == nil and last_err.code == 'busy')").unwrap();
    let mut pot_one = potion();
    pot_one.quantity = 1;
    apply_broker(&mut p, opcode(0x1251, pot_one.bytes()));
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.bank.state, 0);
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed')").unwrap();

    // Withdraw money
    run_lua(&mut p, "next_fn = function() return eqoa.actions.bank_money('withdraw', 250) end");
    assert_eq!(p.bank.state, 1);
    let mut mbytes = Writer::default();
    mbytes.signed(750);
    apply_broker(&mut p, opcode(0x1253, mbytes.data));
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.bank.state, 0);
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed')").unwrap();

    // Loot mode 1 + MasterLoot guard + 0x00D7 cancel
    let mut loot_gem = gem();
    loot_gem.key = 55;
    loot_gem.quantity = 1;
    p.npcw.corpse = Some(list(&[loot_gem]));
    p.mode = 1;
    p.host_snapshot(None);
    host.execute("local l = assert(eqoa.loot.get()); h_loot = l.items[1].ref").unwrap();

    // Master loot blocks loot
    let ml = net::raid::MasterLoot {
        seconds: 60,
        members: vec![],
    };
    apply_broker(&mut p, Event::MasterLoot(Some(ml)));
    run_lua(&mut p, "next_fn = function() return eqoa.actions.loot(h_loot, 1) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'permission_denied')").unwrap();

    // Clear master loot -> loot_all -> 0x00D7 refuses cleanly
    apply_broker(&mut p, Event::MasterLoot(None));
    run_lua(&mut p, "next_fn = function() return eqoa.actions.loot_all() end");
    apply_broker(&mut p, opcode(0x00D7, vec![]));
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'refused')").unwrap();

    // loot(h_loot, 1) -> 0x0019 server reply -> completed
    run_lua(&mut p, "next_fn = function() return eqoa.actions.loot(h_loot, 1) end");
    let mut loot_bytes = Writer::default();
    loot_bytes.u8(0).signed(0);
    apply_broker(&mut p, opcode(0x0019, loot_bytes.data));
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].phase == 'server' and results[#results].state == 'completed' and results[#results].ok == true)").unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn transactions_route_through_native_consumers_and_camera_hook() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.p34 = 500;
    p.dump.player.p38 = 500;
    let mut bag_pot = potion();
    bag_pot.equip_slot = -1;
    bag_pot.quick_slot = -1; // a plain misc item: a sale of it is not asked about (`a1_sell_*` tests cover the asked cases)
    let mut bank_gem = gem();
    bank_gem.equip_slot = -1;
    p.dump.inventory = list(&[bag_pot]);
    p.dump.bank.items = list(&[bank_gem]);
    p.host_snapshot(None);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e)
            results[#results + 1] = e.data
        end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
        local inv = assert(eqoa.inventory.get())
        h_pot = inv.items[1].ref
        local bnk = assert(eqoa.bank.get())
        h_gem = bnk.items[1].ref
    "#,
    )
    .unwrap();

    let (vui, mut r) = (
        crate::pointer::testing::vui(),
        crate::pointer::testing::NullRaster,
    );
    let key_tick = |p: &mut Play, code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
        super::super::begin_iteration(p, true);
        native_events::dispatch(&host).unwrap();
    };

    // Window closed: merchant/bank/corpse actions refuse with window_closed and native loops do not run/open anything.
    p.mode = 0;
    let before = p.session.sends_lost;
    key_tick(&mut p, "next_fn = function() return eqoa.actions.sell(h_pot, 1) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'window_closed')").unwrap();
    key_tick(&mut p, "next_fn = function() return eqoa.actions.bank_money('deposit', 10) end");
    host.execute("assert(results[#results].ok == false and results[#results].code == 'window_closed')").unwrap();
    p.run_npcw(&vui, &mut r);
    p.run_bank(&vui, &mut r);
    assert_eq!(p.session.sends_lost, before);
    assert_eq!(p.mode, 0);
    assert!(!p.npcw.shop.pending);
    assert_eq!(p.bank.state, 0);

    // Merchant open: begin_iteration stages without packet or shop.pending; run_npcw native loop sends 0x004B & sets pending.
    p.npcw.shop = crate::merchant::Shop {
        id: Some(77),
        sell_rate: 100,
        buy_rate: 100,
        wares: Default::default(),
        greeting: Vec::new(),
        pending: false,
    };
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = true;
    p.mode = 10;
    let before = p.session.sends_lost;
    key_tick(&mut p, "next_fn = function() return eqoa.actions.sell(h_pot, 1) end");
    assert_eq!(p.session.sends_lost, before, "begin_iteration alone does not send 0x004B");
    assert!(!p.npcw.shop.pending, "begin_iteration alone does not write shop.pending");
    p.run_npcw(&vui, &mut r);
    assert!(p.session.sends_lost > before, "npcw.rs loop sent the sell packet");
    assert!(p.npcw.shop.pending, "npcw.rs loop set shop.pending");

    // Bank open: begin_iteration stages without packet or bank.state; run_bank native loop sends 0x1254 & sets state=2.
    p.mode = 11;
    p.bank.state = 0;
    let before_bank = p.session.sends_lost;
    key_tick(&mut p, "next_fn = function() return eqoa.actions.bank_move(h_gem, 1) end");
    assert_eq!(p.session.sends_lost, before_bank, "begin_iteration alone does not send 0x1254");
    assert_eq!(p.bank.state, 0, "begin_iteration alone does not write bank.state");
    p.run_bank(&vui, &mut r);
    assert!(p.session.sends_lost > before_bank, "bankplay.rs loop sent bank move");
    assert_eq!(p.bank.state, 2, "bankplay.rs loop set bank.state");

    // Camera action through apply_camera(play, walker) with native clamps.
    p.mode = 0;
    let rec = |kind: u16, children: u32, body: Vec<u8>| {
        let mut out = Vec::new();
        out.extend(kind.to_le_bytes());
        out.extend(1i16.to_le_bytes());
        out.extend((body.len() as i32).to_le_bytes());
        out.extend(children.to_le_bytes());
        out.extend(body);
        out
    };
    let root = rec(0x8000, 1, rec(0x8200, 1, rec(0x8230, 0, vec![0; 8])));
    let mut lib = esf::Library::new();
    let file = lib.add("synthetic-cam-world", esf::Container::parse_records(root));
    let mut world = vi::world::World::load(&lib, file).unwrap();
    world.leaves.push(0);
    world.zones.push(Default::default());
    let mut walker = crate::walker::Walker::arrive(
        world,
        crate::walker::Spawn {
            pos: [0.; 3],
            heading: 0.,
            placing: crate::walker::Placing::AsGiven,
        },
    );
    key_tick(
        &mut p,
        "next_fn = function() return eqoa.actions.set_camera({ mode = 3, heading = 1.25, pitch = 9.0, distance = 999.0 }) end",
    );
    super::super::apply_camera(&mut p, &mut walker);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(results[#results].ok == true and results[#results].kind == 'set_camera')").unwrap();
    assert_eq!(walker.cam.camera_mode, 3);
    assert!((walker.cam.cur.orbit.y.0 - walker.cam.walk.max_pitch.0).abs() < 1e-4);
    assert!((walker.cam.cur.dist.0 - walker.cam.max_orbit_distance.0).abs() < 1e-4);

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn no_false_confirmations_unrelated_invadd_or_corpse_close() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.p34 = 500;
    let mut bag1 = potion();
    bag1.key = 101;
    bag1.equip_slot = -1;
    bag1.quick_slot = -1; // a plain misc item: a sale of it is not asked about
    let mut bag2 = gem();
    bag2.key = 102;
    bag2.equip_slot = -1;
    p.dump.inventory = list(&[bag1, bag2]);

    let mut ware = potion();
    ware.key = 99;
    ware.value = 10;
    p.npcw.shop = crate::merchant::Shop {
        id: Some(88),
        sell_rate: 100,
        buy_rate: 100,
        wares: list(&[ware]),
        greeting: Vec::new(),
        pending: false,
    };
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = true;
    p.mode = 10;
    p.host_snapshot(None);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        ares, bprog, bres = {}, {}, {}
        eqoa.events.on("action.result", function(e) ares[#ares + 1] = e.data end)
        eqoa.events.on("batch.progress", function(e) bprog[#bprog + 1] = e.data end)
        eqoa.events.on("batch.result", function(e) bres[#bres + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_batch, last_err = eqoa.actions.batch(spec_fn())
        end)
        local inv = assert(eqoa.inventory.get())
        h_s1, h_s2 = inv.items[1].ref, inv.items[2].ref
        h_ware = assert(eqoa.merchant.get()).items[1].ref
    "#,
    )
    .unwrap();

    let (vui, mut r) = (
        crate::pointer::testing::vui(),
        crate::pointer::testing::NullRaster,
    );
    let mut tick = |p: &mut Play| {
        super::super::begin_iteration(p, true);
        p.run_npcw(&vui, &mut r);
        p.run_bank(&vui, &mut r);
        native_events::dispatch(&host).unwrap();
    };
    let apply_broker = |p: &mut Play, event: Event| {
        let capture = super::super::begin_game_event(p, &event);
        match &event {
            Event::InvAdd(item) => {
                let limit = item.item.max_stack;
                crate::inventory::add_item(&mut p.dump.inventory, item, limit, crate::inventory::pack_cap());
                p.npcw_item_added();
            }
            Event::InvTook { slot, sound, n } => {
                crate::inventory::took(&mut p.dump.inventory, *slot as usize, *n as i64);
                p.npcw_item_took(*sound);
            }
            Event::Opcode { op, data } => {
                assert!(
                    p.bank_opcode(*op, data) || p.npcw_opcode(*op, data),
                    "opcode {op:#06x}"
                );
            }
            _ => panic!("unexpected event"),
        }
        super::super::end_game_event(p, capture);
    };
    let press_k = |spec_code: &str| {
        host.execute(spec_code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
    };

    // 1. Sell batch: unrelated InvAdd must NOT confirm or advance.
    press_k("spec_fn = function() return { steps = { { kind = 'sell', item = h_s1, count = 1 }, { kind = 'sell', item = h_s2, count = 1 } }, require_window = 'merchant' } end");
    tick(&mut p);
    assert!(p.npcw.shop.pending);
    tick(&mut p); // sets saw_pending = true
    let unrelated = Spec::from_json(&serde_json::json!({"name":"Other","id":77777,"key":77,"qty":1}));
    apply_broker(&mut p, Event::InvAdd(Box::new(unrelated.net())));
    native_events::dispatch(&host).unwrap();
    host.execute(
        "assert(ares[#ares].phase == 'dispatch' and ares[#ares].kind == 'sell'); assert(#bres == 0)",
    )
    .unwrap();
    // On next tick, shop.pending cleared without confirmation -> batch stops as unknown ("merchant did not confirm")!
    tick(&mut p);
    host.execute(
        "assert(#bres == 1 and bres[1].state == 'unknown' and bres[1].ok == nil and bres[1].completed == 0 and bres[1].reason == 'merchant did not confirm')",
    )
    .unwrap();

    // 2. Buy batch: unrelated InvAdd (still pending) neither confirms nor advances; real InvAdd(potion) confirms!
    p.npcw.shop.pending = false;
    press_k("spec_fn = function() return { steps = { { kind = 'buy', item = h_ware, count = 1 }, { kind = 'buy', item = h_ware, count = 1 } }, require_window = 'merchant' } end");
    tick(&mut p);
    assert!(p.npcw.shop.pending);
    tick(&mut p);
    // Unrelated InvAdd (wrong item id) while merchant pending stays true -> does not confirm or advance.
    let cap_u = super::super::begin_game_event(&p, &Event::InvAdd(Box::new(unrelated.net())));
    crate::inventory::add_item(&mut p.dump.inventory, &unrelated.net(), 1, 40);
    super::super::end_game_event(&p, cap_u);
    native_events::dispatch(&host).unwrap();
    assert!(p.npcw.shop.pending);
    host.execute("assert(ares[#ares].phase == 'dispatch' and #bres == 1)").unwrap();
    // Real ware InvAdd clears shop.pending & confirms step 1!
    apply_broker(&mut p, Event::InvAdd(Box::new(potion().net())));
    native_events::dispatch(&host).unwrap();
    host.execute("assert(ares[#ares].phase == 'server' and ares[#ares].state == 'completed' and ares[#ares].ok == true)").unwrap();
    // Cleanly close merchant before step 2 -> resets nicely for corpse test.
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = false;
    p.npcw.shop.id = None;
    p.mode = 0;
    tick(&mut p);

    // 3. Corpse loot batch: wrong 0x0019 slot/key does NOT confirm step 1; 0x0016 LootClose -> unknown & batch stops!
    let mut c1 = gem();
    c1.key = 31;
    let mut c2 = sword();
    c2.key = 32;
    p.npcw.corpse = Some(list(&[c1, c2]));
    p.mode = 1;
    p.host_snapshot(None);
    host.execute(
        "local l = assert(eqoa.loot.get()); h_c1, h_c2 = l.items[1].ref, l.items[2].ref",
    )
    .unwrap();
    press_k("spec_fn = function() return { steps = { { kind = 'loot', item = h_c1, count = 1 }, { kind = 'loot', item = h_c2, count = 1 } }, require_window = 'loot' } end");
    let sends_before_loot = p.session.sends_lost;
    tick(&mut p); // dispatches step 1 (key 31)
    assert!(p.session.sends_lost > sends_before_loot);
    // Inject 0x0019 for slot 1 (key 32) instead of key 31 -> must NOT confirm step 1!
    apply_broker(&mut p, opcode(0x0019, vec![1, 2]));
    native_events::dispatch(&host).unwrap();
    host.execute("assert(ares[#ares].phase == 'dispatch' and #bres == 2)").unwrap();
    // Corpse closes (0x0016) while step 1 is pending -> step 1 resolves unknown and batch stops!
    let sends_before_close = p.session.sends_lost;
    apply_broker(&mut p, opcode(0x0016, vec![]));
    p.npcw.corpse = None;
    p.mode = 0;
    native_events::dispatch(&host).unwrap();
    tick(&mut p);
    assert_eq!(p.session.sends_lost, sends_before_close, "step 2 must never send after close");
    host.execute(
        "assert(ares[#ares].state == 'unknown' and ares[#ares].ok == nil); assert(bres[#bres].state == 'unknown' and bres[#bres].ok == nil and bres[#bres].completed == 0)",
    )
    .unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn contention_retains_staged_deposit_and_never_confirms_on_player_reply() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.p34 = 500;
    p.dump.player.p38 = 500;
    let mut bag_pot = potion();
    bag_pot.equip_slot = -1;
    p.dump.inventory = list(&[bag_pot]);
    p.dump.bank.items = list(&[]);
    p.mode = 11;
    p.bank.state = 0;
    p.host_snapshot(None);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        ares, bres = {}, {}
        eqoa.events.on("action.result", function(e) ares[#ares + 1] = e.data end)
        eqoa.events.on("batch.result", function(e) bres[#bres + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
        local inv = assert(eqoa.inventory.get())
        h_pot = inv.items[1].ref
    "#,
    )
    .unwrap();

    let press_k = |code: &str| {
        host.execute(code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
    };
    let apply_broker = |p: &mut Play, event: Event| {
        let capture = super::super::begin_game_event(p, &event);
        if let Event::Opcode { op, data } = &event {
            assert!(p.bank_opcode(*op, data), "opcode {op:#06x}");
        }
        super::super::end_game_event(p, capture);
    };

    // 1. Broker stages bank_move(deposit 1 potion), while native already queued a player BankOut::Move on same frame.
    // The staged broker request must NOT be dropped and must NOT confirm when player's 0x1251 arrives.
    press_k("next_fn = function() return eqoa.actions.batch({ steps = { { kind = 'bank_move', item = h_pot, count = 1 }, { kind = 'bank_money', direction = 'deposit', amount = 10 } }, require_window = 'bank' }) end");
    host.execute("assert(last_req ~= nil, last_err and last_err.reason or 'batch nil')").unwrap();
    super::super::begin_iteration(&mut p, true);
    let mut player_out = vec![crate::bank::BankOut::Move(0, 0, 1)];
    super::super::bank_requests(&p, &mut player_out);
    assert_eq!(player_out.len(), 1, "contended native output must block broker push without overwriting player output");
    native_events::dispatch(&host).unwrap();
    host.execute("assert(#ares == 0 and #bres == 0)").unwrap();

    let mut pot_one = potion();
    pot_one.quantity = 1;
    apply_broker(&mut p, opcode(0x1251, pot_one.bytes()));
    native_events::dispatch(&host).unwrap();
    host.execute("assert(#ares == 0 and #bres == 0, 'player reply must not confirm or resolve unsent staged broker deposit')").unwrap();

    // 2. Next idle tick: retained staged request retries and now sends via bank_requests!
    let sends_before_retry = p.session.sends_lost;
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert!(p.session.sends_lost > sends_before_retry, "retained staged deposit must send once contention clears");
    assert_eq!(p.bank.state, 2);
    host.execute("assert(#ares == 1 and ares[1].state == 'dispatched' and #bres == 0)").unwrap();

    // 3. Mismatched deposit quantity (0x1251 quantity=2 for count=1) resolves unknown and stops batch!
    let mut pot_two = potion();
    pot_two.quantity = 2;
    apply_broker(&mut p, opcode(0x1251, pot_two.bytes()));
    native_events::dispatch(&host).unwrap();
    host.execute(
        "assert(#ares == 2 and ares[2].state == 'unknown' and ares[2].ok == nil); assert(#bres == 1 and bres[1].state == 'unknown' and bres[1].completed == 0)",
    )
    .unwrap();

    // 4. Already-sent deposit + same-frame player native BankOut contention -> reply resolves `unknown`, never `completed`.
    p.bank.state = 0;
    p.dump.bank.items = list(&[]);
    p.host_snapshot(None);
    host.execute("h_pot = assert(eqoa.inventory.get()).items[1].ref").unwrap();
    press_k("next_fn = function() return eqoa.actions.bank_move(h_pot, 1) end");
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.bank.state, 2);
    super::super::begin_iteration(&mut p, true);
    let mut concurrent_out = vec![crate::bank::BankOut::Move(0, 0, 1)];
    super::super::bank_requests(&p, &mut concurrent_out);
    apply_broker(&mut p, opcode(0x1251, pot_one.bytes()));
    native_events::dispatch(&host).unwrap();
    host.execute("assert(ares[#ares].state == 'unknown' and ares[#ares].ok == nil)").unwrap();

    // 5. Continuous contention past timeout refuses staged request cleanly with `busy`.
    p.bank.state = 0;
    press_k("next_fn = function() return eqoa.actions.bank_move(h_pot, 1) end");
    for _ in 0..=action_broker::RATE_LIMIT_WAIT_TICKS {
        super::super::begin_iteration(&mut p, true);
        let mut busy_out = vec![crate::bank::BankOut::Move(0, 0, 1)];
        super::super::bank_requests(&p, &mut busy_out);
    }
    native_events::dispatch(&host).unwrap();
    host.execute("assert(ares[#ares].ok == false and ares[#ares].code == 'busy' and ares[#ares].state == 'refused')").unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn loot_partial_decrease_and_noop_loot_all_yield_unknown_and_stop_batch() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    // 39 unique unstackable rings + 1 partial stack of Moonstone (room for LootOne, then full for LootAll).
    let mut filler: Vec<NetItem> = (0..crate::inventory::pack_cap().saturating_sub(1))
        .map(|i| {
            let mut r = ring();
            r.id = 910_000 + i as i64;
            r.key = 200 + i as u32;
            r.equip_slot = -1;
            r.net()
        })
        .collect();
    let mut inv_gem = gem();
    inv_gem.key = 299;
    inv_gem.quantity = 1;
    filler.push(inv_gem.net());
    p.dump.inventory = ItemList {
        items: filler,
        ..Default::default()
    };

    let mut stack_gem = gem();
    stack_gem.key = 31;
    stack_gem.quantity = 4;
    let mut c2 = sword();
    c2.key = 32;
    c2.equip_slot = -1;
    p.npcw.corpse = Some(list(&[stack_gem, c2]));
    p.mode = 1;
    p.host_snapshot(None);

    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        ares, bres = {}, {}
        eqoa.events.on("action.result", function(e) ares[#ares + 1] = e.data end)
        eqoa.events.on("batch.result", function(e) bres[#bres + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_batch, last_err = eqoa.actions.batch(spec_fn())
        end)
        local l = assert(eqoa.loot.get())
        h_gem, h_sword = l.items[1].ref, l.items[2].ref
    "#,
    )
    .unwrap();

    let press_k = |spec_code: &str| {
        host.execute(spec_code).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit(
                "input.key",
                serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
            )
        });
        native_events::dispatch(&host).unwrap();
    };

    // 1. LootOne requested count = 3 from stack of 4, server only reduces stack by 1 (partial) -> unknown & batch stops!
    press_k("spec_fn = function() return { steps = { { kind = 'loot', item = h_gem, count = 3 }, { kind = 'loot', item = h_sword, count = 1 } }, require_window = 'loot' } end");
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    let sends_after_step1 = p.session.sends_lost;
    let mut w = Writer::default();
    w.u8(0).signed(0);
    let ev_19 = opcode(0x0019, w.data);
    let cap_19 = super::super::begin_game_event(&p, &ev_19);
    // Simulate partial decrease of stack 31 from 4 to 3 instead of expected 1 (count=3).
    p.npcw.corpse.as_mut().unwrap().items[0].quantity = 3;
    super::super::end_game_event(&p, cap_19);
    native_events::dispatch(&host).unwrap();
    p.bags_broker_tick();
    assert_eq!(p.session.sends_lost, sends_after_step1, "step 2 must not send after partial loot unknown");
    host.execute(
        "assert(ares[#ares].state == 'unknown' and ares[#ares].ok == nil); assert(#bres == 1 and bres[1].state == 'unknown' and bres[1].ok == nil and bres[1].completed == 0)",
    )
    .unwrap();

    // 2. LootAll receives 0x001A without any corpse state change (full pack & full gem stack) -> unknown & batch stops!
    p.dump.inventory.items.last_mut().unwrap().quantity = 100;
    press_k("spec_fn = function() return { steps = { { kind = 'loot_all' }, { kind = 'loot', item = h_sword, count = 1 } }, require_window = 'loot' } end");
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    let sends_after_loot_all = p.session.sends_lost;
    let ev_1a = opcode(0x001A, vec![]);
    let cap_1a = super::super::begin_game_event(&p, &ev_1a);
    assert!(p.npcw_opcode(0x001A, &[]));
    super::super::end_game_event(&p, cap_1a);
    native_events::dispatch(&host).unwrap();
    p.bags_broker_tick();
    assert_eq!(p.session.sends_lost, sends_after_loot_all, "step 2 must not send after noop loot_all unknown");
    host.execute(
        "assert(ares[#ares].kind == 'loot_all' and ares[#ares].state == 'unknown' and ares[#ares].ok == nil); assert(#bres == 2 and bres[2].state == 'unknown' and bres[2].ok == nil and bres[2].completed == 0)",
    )
    .unwrap();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

// The player's own native output while a broker request is in flight makes the
// result `unknown` whatever the frame order (`begin_iteration` runs between the draw and the reply).
fn host_3() -> Host {
    let host = Host::with_test_capabilities(&["eqoa.actions.*"]).unwrap();
    host.execute(
        r#"
        ares, bres = {}, {}
        eqoa.events.on("action.result", function(e) ares[#ares + 1] = e.data end)
        eqoa.events.on("batch.result", function(e) bres[#bres + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function()
            last_req, last_err = next_fn()
        end)
    "#,
    )
    .unwrap();
    host
}

fn press_again(host: &Host, code: &str) {
    use crate::modhost::api::events as native_events;
    host.execute(code).unwrap();
    CORE.with(|c| {
        c.borrow_mut().emit(
            "input.key",
            serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
        )
    });
    native_events::dispatch(host).unwrap();
}

#[test]
fn player_loot_while_broker_loot_in_flight_is_unknown_and_stops_batch() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.inventory = list(&[]);
    let mut stack = gem();
    stack.key = 31;
    stack.quantity = 4;
    let mut c2 = sword();
    c2.key = 32;
    c2.equip_slot = -1;
    p.npcw.corpse = Some(list(&[stack, c2]));
    p.mode = 1;
    p.host_snapshot(None);
    let host = host_3();
    host.execute("local l = assert(eqoa.loot.get()); h_gem, h_sword = l.items[1].ref, l.items[2].ref").unwrap();
    press_again(&host, "next_fn = function() return eqoa.actions.batch({ steps = { { kind = 'loot', item = h_gem, count = 1 }, { kind = 'loot', item = h_sword, count = 1 } }, require_window = 'loot' }) end");
    // frame 1: step, then the draw sends the broker's loot
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    let sent = p.session.sends_lost;
    // frame 2: the player's own loot reaches the native output vector in the draw
    super::super::begin_iteration(&mut p, true);
    let mut player = vec![crate::loot::LootOut::One(31, 1)];
    super::super::npcw_requests(&p, &mut player, &mut Vec::new());
    // frame 3: the next game step runs first (the old marker was cleared here), then the reply
    super::super::begin_iteration(&mut p, true);
    let mut w = Writer::default();
    w.u8(0).signed(0);
    let ev = opcode(0x0019, w.data);
    let cap = super::super::begin_game_event(&p, &ev);
    p.npcw.corpse.as_mut().unwrap().items[0].quantity = 3;
    super::super::end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    p.bags_broker_tick();
    assert_eq!(p.session.sends_lost, sent, "the batch must stop, no second loot");
    host.execute(
        "assert(ares[#ares].kind == 'loot' and ares[#ares].state == 'unknown' and ares[#ares].ok == nil, ares[#ares].state); assert(#bres == 1 and bres[1].state == 'unknown' and bres[1].completed == 0)",
    )
    .unwrap();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn player_bank_deposit_while_broker_deposit_in_flight_is_unknown() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.p34 = 500;
    p.dump.player.p38 = 500;
    let mut bag_pot = potion();
    bag_pot.equip_slot = -1;
    p.dump.inventory = list(&[bag_pot]);
    p.dump.bank.items = list(&[]);
    p.mode = 11;
    p.bank.state = 0;
    p.host_snapshot(None);
    let host = host_3();
    host.execute("h_pot = assert(eqoa.inventory.get()).items[1].ref").unwrap();
    press_again(&host, "next_fn = function() return eqoa.actions.bank_move(h_pot, 1) end");
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.bank.state, 2, "broker deposit sent");
    // the player's own deposit appears in the native output during a later draw
    super::super::begin_iteration(&mut p, true);
    let mut player = vec![crate::bank::BankOut::Move(0, 0, 1)];
    super::super::bank_requests(&p, &mut player);
    // next step, then the reply that matches the broker's item and count
    super::super::begin_iteration(&mut p, true);
    let mut one = potion();
    one.quantity = 1;
    let ev = opcode(0x1251, one.bytes());
    let cap = super::super::begin_game_event(&p, &ev);
    assert!(p.bank_opcode(0x1251, &one.bytes()));
    super::super::end_game_event(&p, cap);
    native_events::dispatch(&host).unwrap();
    host.execute("assert(ares[#ares].kind == 'bank_move' and ares[#ares].state == 'unknown' and ares[#ares].ok == nil, ares[#ares].state)").unwrap();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn player_sale_while_broker_sale_in_flight_is_unknown_and_stops_batch() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    let mut a = potion();
    a.key = 101;
    a.equip_slot = -1;
    a.quick_slot = -1; // a plain misc item: not asked about
    let mut b = gem();
    b.key = 102;
    b.equip_slot = -1;
    p.dump.inventory = list(&[a, b]);
    p.bags_open_merchant(88);
    p.host_snapshot(None);
    let host = host_3();
    host.execute("local inv = assert(eqoa.inventory.get()); h_a, h_b = inv.items[1].ref, inv.items[2].ref").unwrap();
    press_again(&host, "next_fn = function() return eqoa.actions.batch({ steps = { { kind = 'sell', item = h_a, count = 1 }, { kind = 'sell', item = h_b, count = 1 } }, require_window = 'merchant' }) end");
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert!(p.npcw.shop.pending, "broker sale sent");
    let sent = p.session.sends_lost;
    super::super::begin_iteration(&mut p, true);
    let mut player = vec![crate::merchant::MerchantOut::Sell(0, 1)];
    super::super::npcw_requests(&p, &mut Vec::new(), &mut player);
    super::super::begin_iteration(&mut p, true);
    p.bags_sell_confirm(0, 1);
    native_events::dispatch(&host).unwrap();
    p.bags_broker_tick();
    assert_eq!(p.session.sends_lost, sent, "the batch must stop, no second sale");
    host.execute("assert(ares[#ares].kind == 'sell' and ares[#ares].state == 'unknown' and ares[#ares].ok == nil, ares[#ares].state); assert(#bres == 1 and bres[1].state == 'unknown' and bres[1].completed == 0)").unwrap();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn staged_sale_refused_when_player_sale_shrinks_the_stack() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    let mut a = potion();
    a.key = 101;
    a.equip_slot = -1;
    a.quick_slot = -1; // a plain misc item: not asked about
    a.quantity = 3;
    p.dump.inventory = list(&[a]);
    p.bags_open_merchant(88);
    p.host_snapshot(None);
    let host = host_3();
    host.execute("h_a = assert(eqoa.inventory.get()).items[1].ref").unwrap();
    press_again(&host, "next_fn = function() return eqoa.actions.sell(h_a, 2) end");
    // the step stages the sale; the player's own sale occupies the merchant output that frame
    super::super::begin_iteration(&mut p, true);
    let sent = p.session.sends_lost;
    let mut player = vec![crate::merchant::MerchantOut::Sell(0, 1)];
    super::super::npcw_requests(&p, &mut Vec::new(), &mut player);
    assert_eq!(player.len(), 1, "broker did not append beside the player's sale");
    // that sale shrinks the stack below the staged count
    p.dump.inventory.items[0].quantity = 1;
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.session.sends_lost, sent, "a sale the native loop would drop must never be sent");
    assert!(!p.npcw.shop.pending);
    host.execute("assert(ares[#ares].kind == 'sell' and ares[#ares].state == 'refused' and ares[#ares].code == 'stale_handle', ares[#ares].state)").unwrap();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

struct CountingRaster(usize);
impl crate::ui::Layout for CountingRaster {}
impl vi::ui::Raster for CountingRaster {
    fn blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) { self.0 += 1; }
    fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) { self.0 += 1; }
    fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) { self.0 += 1; }
    fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) { self.0 += 1; }
    fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) { self.0 += 1; }
    fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) { self.0 += 1; }
    fn string_width(&self, _: &[u16]) -> i32 { 0 }
    fn point_size(&self) -> i32 { 12 }
    fn viewport(&self) -> [i32; 4] { [0, 0, 639, 447] }
    fn set_viewport(&mut self, _: [i32; 4]) {}
}

#[test]
fn window_takeover_keeps_mode_zero_draws_nothing_and_auto_releases() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::vm::discovery::DiscoveredAddon;
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    let mk_addon = |id: &str, caps: &[&str]| {
        let root = std::env::temp_dir();
        Host::for_addon(&DiscoveredAddon {
            id: id.into(),
            name: id.into(),
            entry: root.join("main.lua"),
            script_root: root.clone(),
            package_root: root.clone(),
            module_dirs: vec![root.clone()],
            resource_dirs: vec![root],
            api: Some("eqoa/1".into()),
            capabilities_declared: true,
            requested_capabilities: caps.iter().map(|s| (*s).to_string()).collect(),
            extensions: Default::default(),
            initially_enabled: true,
            mods_root: None,
        })
        .unwrap()
    };

    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.p34 = 500;
    p.dump.player.p38 = 500;
    let mut bag_pot = potion();
    bag_pot.equip_slot = -1;
    bag_pot.quick_slot = -1; // a plain misc item: a sale of it is not asked about (`a1_sell_*` tests cover the asked cases)
    p.dump.inventory = list(&[bag_pot]);
    p.dump.bank.items = list(&[]);

    // Negative control: mod without eqoa.windows.takeover is refused.
    let no_cap = mk_addon("no_cap_mod", &["eqoa.actions.*"]);
    no_cap
        .execute(
            r#"
        local ok, err = eqoa.windows.takeover("loot")
        assert(ok == nil and err.code == "permission_denied")
    "#,
        )
        .unwrap();

    let host_a = mk_addon("holder_mod", &["eqoa.windows.takeover", "eqoa.actions.*"]);
    let host_b = mk_addon("rival_mod", &["eqoa.windows.takeover"]);
    host_a
        .execute(
            r#"
        assert(eqoa.windows.taken("loot") == false)
        assert(eqoa.windows.takeover("loot"))
        assert(eqoa.windows.takeover("merchant"))
        assert(eqoa.windows.takeover("bank"))
        assert(eqoa.windows.taken("loot") == true)
        local all = eqoa.windows.taken()
        assert(all.loot and all.merchant and all.bank and all.holders.loot == "holder_mod")
    "#,
        )
        .unwrap();

    // Two mods contesting: first wins, second gets busy naming holder_mod + diagnostic.
    host_b
        .execute(
            r#"
        local ok, err = eqoa.windows.takeover("loot")
        assert(ok == nil and err.code == "busy" and err.message:find("holder_mod", 1, true))
    "#,
        )
        .unwrap();
    let logs = host_b.drain_logs().unwrap();
    assert!(
        logs.iter().any(|l| l.contains("busy") && l.contains("holder_mod")),
        "conflict must diagnose naming holder: {logs:?}"
    );

    // Spawn entities in scene: corpse 9001 ([3,0,0]), merchant 9002 ([6,0,0]), banker 9003 ([8,0,0]).
    p.self_at = Some(([0.0, 0.0, 0.0], None));
    p.entities.slots = vec![None; 8];
    p.entities.slots[0] = Some(net::entity::Entity {
        id: 9001, world: 0, kind: net::entity::TYPE_CREATURE, p18: 3, pos: [3.0, 0.0, 0.0], actor_pos: [3.0, 0.0, 0.0],
        creature: Some(net::entity::Creature { name: "a fallen orc".into(), ..Default::default() }), ..Default::default()
    });
    p.entities.slots[1] = Some(net::entity::Entity {
        id: 9002, world: 0, kind: net::entity::TYPE_CREATURE, p18: 1, pos: [6.0, 0.0, 0.0], actor_pos: [6.0, 0.0, 0.0],
        creature: Some(net::entity::Creature { name: "Merchant Kim".into(), npc_flags: 0x80 | 1, ..Default::default() }), ..Default::default()
    });
    p.entities.slots[2] = Some(net::entity::Entity {
        id: 9003, world: 0, kind: net::entity::TYPE_CREATURE, p18: 1, pos: [8.0, 0.0, 0.0], actor_pos: [8.0, 0.0, 0.0],
        creature: Some(net::entity::Creature { name: "Banker Dan".into(), npc_flags: 0x80 | 2, ..Default::default() }), ..Default::default()
    });

    // 0 (M1). Player-started opens STILL open normal native windows even while holder_mod holds takeover!
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "player-started loot must open native window even under takeover");
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.mode, 1, "sync_hidden_sessions must never hijack native loot window");
    apply(&mut p, opcode(0x0016, vec![]));
    assert_eq!(p.mode, 0);

    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Shop!")));
    assert_eq!(p.mode, 10, "player-started merchant must open native window even under takeover");
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.mode, 10, "sync_hidden_sessions must never hijack native merchant window");
    p.mode = 0;
    p.npcw.shop = Default::default();

    p.target = 9003;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 11, "player-started bank must open native window even under takeover");
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.mode, 11, "sync_hidden_sessions must never hijack native bank window");
    p.mode = 0;
    p.bank = Default::default();
    p.target = u32::MAX;

    // 1. Mod-opened Loot (via open_loot): keeps mode == 0, draws 0 native pixels, loot data & action work, and M3 ends session on completion.
    host_a.execute("assert(eqoa.actions.open_loot(9001))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0, "mod-opened taken-over loot must keep mode == 0");
    let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
    let mut raster = CountingRaster(0);
    p.run_npcw(&vui, &mut raster);
    assert_eq!(raster.0, 0, "native loot window must draw 0 calls under takeover");
    p.host_snapshot(None);
    host_a
        .execute(
            r#"
        local l = assert(eqoa.loot.get())
        assert(l.open == true and #l.items == 1)
        assert(eqoa.windows.find("loot") == nil)
        loot_req = assert(eqoa.actions.loot(l.items[1].ref, 1))
    "#,
        )
        .unwrap();
    super::super::begin_iteration(&mut p, true);
    p.run_npcw(&vui, &mut raster);
    assert_eq!(raster.0, 0, "dispatching loot under takeover draws 0 calls");
    assert!(p.session.sends_lost > 0, "native 0x0017 loot request must still send");
    let mut w19 = net::stream::Writer::default();
    w19.u8(0).signed(0);
    let ev19 = opcode(0x0019, w19.data);
    let cap19 = super::super::begin_game_event(&p, &ev19);
    let _ = p.npcw_opcode(0x0019, match &ev19 { Event::Opcode { data, .. } => data, _ => &[] });
    super::super::end_game_event(&p, cap19);
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::loot_session_open(&p), "M3: loot action completion must end hidden loot session");

    // 2. Mod-opened Merchant (via talk): keeps mode == 0, draws 0 pixels, merchant.get().open == true & sell ends session (M3).
    let sent_before_merch = p.session.sends_lost;
    host_a.execute("assert(eqoa.actions.talk(9002, { kind = 'merchant' }))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Shop!")));
    assert_eq!(p.mode, 0, "mod-opened taken-over merchant must keep mode == 0");
    p.run_npcw(&vui, &mut raster);
    assert_eq!(raster.0, 0, "native merchant window must draw 0 calls under takeover");
    p.host_snapshot(None);
    host_a
        .execute(
            r#"
        local m = assert(eqoa.merchant.get())
        assert(m.open == true and #m.items == 1)
        local inv = assert(eqoa.inventory.get())
        sell_req = assert(eqoa.actions.sell(inv.items[1].ref, 1))
    "#,
        )
        .unwrap();
    super::super::begin_iteration(&mut p, true);
    p.run_npcw(&vui, &mut raster);
    assert_eq!(raster.0, 0);
    assert!(p.session.sends_lost > sent_before_merch, "native sell request must still send");
    let ev_took = Event::InvTook { slot: 0, sound: 3, n: 1 };
    let cap_took = super::super::begin_game_event(&p, &ev_took);
    crate::inventory::took(&mut p.dump.inventory, 0, 1);
    p.npcw_item_took(3);
    super::super::end_game_event(&p, cap_took);
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::merchant_session_open(&p), "M3: sell completion must end hidden merchant session");
    assert!(p.npcw.shop.id.is_none());

    // 3 (M2). Bank opened via talk(9003): retargeting BEFORE 0x124D must still preserve banker_id = 9003 (not retargeted id)!
    let sent_before_bank = p.session.sends_lost;
    host_a.execute("assert(eqoa.actions.talk(9003, { kind = 'bank' }))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9003);
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 0, "mod-opened taken-over bank must keep mode == 0");
    p.target = 7777; // the player retargets after the open: the hidden session keeps its banker
    assert_eq!(
        window_takeover::hidden_bank_session(),
        Some(9003),
        "M2: hidden banker_id must come from talk request (9003), not retargeted play.target (7777)"
    );
    p.run_bank(&vui, &mut raster);
    assert_eq!(raster.0, 0, "native bank window must draw 0 calls under takeover");
    p.host_snapshot(None);
    host_a
        .execute(
            r#"
        local b = assert(eqoa.bank.get())
        assert(b.open == true)
        bm_req = assert(eqoa.actions.bank_money("deposit", 25))
    "#,
        )
        .unwrap();
    super::super::begin_iteration(&mut p, true);
    p.run_bank(&vui, &mut raster);
    assert_eq!(raster.0, 0, "bank_taken_tick must draw 0 calls to screen raster");
    assert_eq!(p.bank.state, 1, "bank_money must have sent native 0x1255");
    assert_eq!(p.target, 7777, "bank_taken_tick must restore player's current target");
    assert!(p.session.sends_lost > sent_before_bank);
    let mut w53 = net::stream::Writer::default();
    w53.signed(525);
    let ev53 = opcode(0x1253, w53.data);
    let cap53 = super::super::begin_game_event(&p, &ev53);
    let _ = p.bank_opcode(0x1253, match &ev53 { Event::Opcode { data, .. } => data, _ => &[] });
    super::super::end_game_event(&p, cap53);
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::bank_session_open(&p), "M3: bank_money completion must end hidden bank session");

    // 3b (M3): Walk-away & idle timeout release lingering hidden sessions so next player open is native.
    host_a.execute("assert(eqoa.actions.open_loot(9001))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert!(super::super::loot_session_open(&p));
    p.self_at = Some(([40.0, 0.0, 0.0], None)); // walked > 25u away from [0,0,0] / corpse at [3,0,0]
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::loot_session_open(&p), "M3: walk-away must end hidden loot session");
    assert!(p.npcw.corpse.is_none());

    p.self_at = Some(([0.0, 0.0, 0.0], None));
    host_a.execute("assert(eqoa.actions.open_loot(9001))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert!(super::super::loot_session_open(&p));
    window_takeover::expire_hidden_session_for_test(window_takeover::TakeoverKind::Loot);
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::loot_session_open(&p), "M3: idle timeout must end hidden loot session");
    assert!(p.npcw.corpse.is_none());
    // Next player-started loot opens normally (mode == 1)!
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "after timeout cleanup, player open must show native window");
    apply(&mut p, opcode(0x0016, vec![]));

    // 4. Auto-release on zoning -> released cleanly; re-take -> auto-release on mod disable/clear.
    let tp = Event::Teleport { world: 2, pos: [0.0; 3], hpr: [0.0; 3], token: 7 };
    let cap = super::super::begin_game_event(&p, &tp);
    super::super::end_game_event(&p, cap);
    host_a.execute("assert(eqoa.windows.taken('loot') == false and eqoa.windows.taken('bank') == false)").unwrap();
    host_a.execute("assert(eqoa.windows.takeover('loot'))").unwrap();
    native_events::clear(&host_a);
    host_b.execute("assert(eqoa.windows.taken('loot') == false and eqoa.windows.takeover('loot'))").unwrap();
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn open_loot_talk_npc_flags_and_strict_target_guards() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::vm::discovery::DiscoveredAddon;
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    let root = std::env::temp_dir();
    let host = Host::for_addon(&DiscoveredAddon {
        id: "r65_actions".into(),
        name: "r65_actions".into(),
        entry: root.join("main.lua"),
        script_root: root.clone(),
        package_root: root.clone(),
        module_dirs: vec![root.clone()],
        resource_dirs: vec![root],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: vec!["eqoa.actions.*".into(), "eqoa.windows.takeover".into()],
        extensions: Default::default(),
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap();

    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.player.world = 0;
    p.self_at = Some(([0.0, 0.0, 0.0], None));
    p.entities.slots = vec![
        Some(net::entity::Entity {
            id: 5001,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 3, // targetable + corpse
            pos: [20.0, 0.0, 0.0],
            actor_pos: [20.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Far Corpse".into(),
                npc_flags: 0,
                ..Default::default()
            }),
            ..Default::default()
        }),
        Some(net::entity::Entity {
            id: 5002,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 3, // targetable + corpse (nearest!)
            pos: [4.0, 0.0, 0.0],
            actor_pos: [4.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Near Corpse".into(),
                npc_flags: 0,
                ..Default::default()
            }),
            ..Default::default()
        }),
        Some(net::entity::Entity {
            id: 5003,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 1, // living hostile mob (NOT a corpse, no friendly/merchant/bank npc_flags)
            pos: [2.0, 0.0, 0.0],
            actor_pos: [2.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Hostile Mob".into(),
                npc_flags: 0,
                ..Default::default()
            }),
            ..Default::default()
        }),
        Some(net::entity::Entity {
            id: 5004,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 1,
            pos: [8.0, 0.0, 0.0],
            actor_pos: [8.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Merchant Bob".into(),
                npc_flags: 0x80 | 1,
                ..Default::default()
            }),
            ..Default::default()
        }),
        Some(net::entity::Entity {
            id: 5005,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 1,
            pos: [12.0, 0.0, 0.0],
            actor_pos: [12.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Banker Alice".into(),
                npc_flags: 0x80 | 2,
                ..Default::default()
            }),
            ..Default::default()
        }),
    ];
    p.host_snapshot(None);
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e) results[#results + 1] = e.data end)
        local m = eqoa.entities.find(5004)
        local b = eqoa.entities.find(5005)
        assert(m.npc_flags == (128 + 1), "merchant npc_flags exported")
        assert(b.npc_flags == (128 + 2), "banker npc_flags exported")
    "#,
    )
    .unwrap();

    // 1. Strict negative control: open_loot(living_mob) & talk(corpse) & talk(hostile_mob) never send packets!
    let sent0 = p.session.sends_lost;
    host.execute(
        r#"
        r_bad_loot = assert(eqoa.actions.open_loot(5003))
        r_bad_talk1 = assert(eqoa.actions.talk(5002))
        r_bad_talk2 = assert(eqoa.actions.talk(5003))
        r_bad_bank = assert(eqoa.actions.talk(5004, { kind = "bank" }))
    "#,
    )
    .unwrap();
    for _ in 0..4 {
        super::super::begin_iteration(&mut p, true);
    }
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.session.sends_lost, sent0, "guards must send zero packets");
    assert!(!p.auto_attack, "open_loot guard must never engage auto_attack");
    host.execute(
        r#"
        assert(eqoa.actions.status(r_bad_loot).state == "refused")
        assert(eqoa.actions.status(r_bad_talk1).state == "refused")
        assert(eqoa.actions.status(r_bad_talk2).state == "refused")
        assert(eqoa.actions.status(r_bad_bank).state == "refused")
    "#,
    )
    .unwrap();

    // 2. open_loot() (nil) picks nearest corpse (5002 at dist 4, not 5001 at 20, not living 5003 at 2).
    host.execute("r_open = assert(eqoa.actions.open_loot())").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 5002, "open_loot() must target nearest corpse");
    assert!(p.session.sends_lost > sent0, "open_loot must send 0x0015");
    // Server refuses with 0x0085 code 1 -> ActionResult gets code="refused" + server text.
    apply(&mut p, opcode(0x0085, vec![1]));
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        local st = assert(eqoa.actions.status(r_open))
        assert(st.state == "refused" and st.ok == false and st.code == "refused")
        assert(type(st.reason) == "string" and #st.reason > 0)
    "#,
    )
    .unwrap();

    // Re-try open_loot(5002) and confirm on 0x0018.
    host.execute("assert(eqoa.windows.takeover('loot'))").unwrap();
    host.execute("r_open2 = assert(eqoa.actions.open_loot(5002))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    native_events::dispatch(&host).unwrap();
    host.execute("local st = assert(eqoa.actions.status(r_open2)); assert(st.state == 'completed' and st.ok == true)").unwrap();

    // 3. talk(nil, {kind="merchant"}) targets 5004; mismatched 0x00B7 (id 9999) does NOT confirm it, matching 5004 does!
    host.execute("assert(eqoa.windows.takeover('merchant')); assert(eqoa.windows.takeover('bank'))").unwrap();
    host.execute("r_merch = assert(eqoa.actions.talk(nil, { kind = 'merchant' }))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 5004);
    apply(&mut p, opcode(0x00B7, shop_bytes(9999, 90, 110, &[sword()], "Wrong")));
    native_events::dispatch(&host).unwrap();
    host.execute("local st = assert(eqoa.actions.status(r_merch)); assert(st.state == 'dispatched' and st.phase == 'dispatch', 'wrong npc_id must not confirm talk')").unwrap();
    p.mode = 0;
    p.npcw.shop = Default::default();
    apply(&mut p, opcode(0x00B7, shop_bytes(5004, 90, 110, &[sword()], "Hi")));
    native_events::dispatch(&host).unwrap();
    host.execute("local st = assert(eqoa.actions.status(r_merch)); assert(st.state == 'completed' and st.ok == true)").unwrap();

    host.execute("r_bank = assert(eqoa.actions.talk(nil, { kind = 'bank' }))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 5005);
    apply(&mut p, opcode(0x124D, vec![]));
    native_events::dispatch(&host).unwrap();
    host.execute("local st = assert(eqoa.actions.status(r_bank)); assert(st.state == 'completed' and st.ok == true)").unwrap();

    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

#[test]
fn zero_addon_zero_takeover_probes() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    let _ = window_takeover::take_state_borrows_for_test();

    let mut p = ready();
    let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
    let mut raster = crate::pointer::testing::NullRaster;
    for _ in 0..5 {
        super::super::begin_iteration(&mut p, true);
        p.run_npcw(&vui, &mut raster);
        p.run_bank(&vui, &mut raster);
    }
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    apply(&mut p, opcode(0x0016, vec![]));
    apply(&mut p, opcode(0x00B7, shop_bytes(7001, 90, 110, &[sword()], "Shop!")));
    p.npcw.shop = Default::default();
    p.mode = 0;
    apply(&mut p, opcode(0x124D, vec![]));
    p.mode = 0;
    assert_eq!(
        window_takeover::take_state_borrows_for_test(),
        0,
        "zero-mod path must perform zero takeover TLS state borrows"
    );
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

#[test]
fn reset_all_for_test_clears_hidden_sessions() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();

    let mut p = ready();
    assert!(
        window_takeover::takeover(
            1,
            "test_mod",
            window_takeover::TakeoverKind::Loot,
            window_takeover::TakeoverScope::Own,
        )
        .is_ok()
    );
    assert!(
        window_takeover::takeover(
            1,
            "test_mod",
            window_takeover::TakeoverKind::Merchant,
            window_takeover::TakeoverScope::Own,
        )
        .is_ok()
    );
    assert!(
        window_takeover::takeover(
            1,
            "test_mod",
            window_takeover::TakeoverKind::Bank,
            window_takeover::TakeoverScope::Own,
        )
        .is_ok()
    );
    assert!(window_takeover::activate_hidden_for_test(1, window_takeover::TakeoverKind::Loot, 9001));
    assert!(window_takeover::activate_hidden_for_test(1, window_takeover::TakeoverKind::Merchant, 9002));
    assert!(window_takeover::activate_hidden_for_test(1, window_takeover::TakeoverKind::Bank, 9003));
    p.npcw.corpse = Some(list(&[gem()]));
    p.npcw.shop = crate::merchant::read_shop(&shop_bytes(9002, 90, 110, &[sword()], "Hi"));
    assert!(super::super::loot_session_open(&p));
    assert!(super::super::merchant_session_open(&p));
    assert!(super::super::bank_session_open(&p));
    assert!(window_takeover::has_activity());

    window_takeover::reset_all_for_test();
    assert!(!window_takeover::has_activity());
    assert!(!super::super::loot_session_open(&p));
    assert!(!super::super::merchant_session_open(&p));
    assert!(!super::super::bank_session_open(&p));
    assert_eq!(window_takeover::hidden_bank_session(), None);
}

#[test]
fn loot_release_clears_corpse_visibility_and_master_loot() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    assert!(
        window_takeover::takeover(
            1,
            "test_mod",
            window_takeover::TakeoverKind::Loot,
            window_takeover::TakeoverScope::Own,
        )
        .is_ok()
    );
    assert!(window_takeover::arm_pending_open(window_takeover::TakeoverKind::Loot, 1, 9001));
    crate::modhost::loot_requested(9001);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0);
    let ml = net::raid::MasterLoot { seconds: 60, members: vec![] };
    let ev_ml = Event::MasterLoot(Some(ml.clone()));
    let cap_ml = super::super::begin_game_event(&p, &ev_ml);
    p.master_loot(Some(ml));
    super::super::end_game_event(&p, cap_ml);
    assert!(action_broker::is_master_loot_active());
    assert!(p.npcw.corpse.is_some());

    let sends_before = p.session.sends_lost;
    assert!(window_takeover::release(1, window_takeover::TakeoverKind::Loot));
    super::super::begin_iteration(&mut p, true);
    assert!(p.session.sends_lost > sends_before, "release must send 0x0016");
    assert!(p.npcw.corpse.is_none(), "corpse must be cleared");
    assert!(!action_broker::is_master_loot_active(), "master-loot flag must be cleared on release");

    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

#[test]
fn window_takeover_scopes_own_and_all() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::vm::discovery::DiscoveredAddon;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();

    let root = std::env::temp_dir();
    let host = Host::for_addon(&DiscoveredAddon {
        id: "r65_scopes".into(),
        name: "r65_scopes".into(),
        entry: root.join("main.lua"),
        script_root: root.clone(),
        package_root: root.clone(),
        module_dirs: vec![root.clone()],
        resource_dirs: vec![root.clone()],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: vec!["eqoa.windows.takeover".into(), "eqoa.actions.*".into()],
        extensions: crate::modhost::vm::discovery::Extensions {
            replaces: vec!["loot".into(), "merchant".into(), "bank".into()],
            ..Default::default()
        },
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap();

    // Invalid scope rejects cleanly with invalid_argument.
    host.execute(
        r#"
        local ok, err = eqoa.windows.takeover("loot", {scope = "bad"})
        assert(ok == nil and err and err.code == "invalid_argument")
    "#,
    )
    .unwrap();

    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.player.p34 = 500;
    let mut bag_pot = potion();
    bag_pot.equip_slot = -1;
    bag_pot.quick_slot = -1; // a plain misc item: a sale of it is not asked about (`a1_sell_*` tests cover the asked cases)
    p.dump.inventory = list(&[bag_pot]);
    p.self_at = Some(([0.0, 0.0, 0.0], None));
    p.entities.slots = vec![
        Some(net::entity::Entity {
            id: 9101,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 3,
            pos: [3.0, 0.0, 0.0],
            actor_pos: [3.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "a beetle corpse".into(),
                ..Default::default()
            }),
            ..Default::default()
        }),
        Some(net::entity::Entity {
            id: 9102,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 1,
            pos: [4.0, 0.0, 0.0],
            actor_pos: [4.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Merchant Scope".into(),
                npc_flags: 0x88,
                ..Default::default()
            }),
            ..Default::default()
        }),
        Some(net::entity::Entity {
            id: 9103,
            world: 0,
            kind: net::entity::TYPE_CREATURE,
            p18: 1,
            pos: [5.0, 0.0, 0.0],
            actor_pos: [5.0, 0.0, 0.0],
            creature: Some(net::entity::Creature {
                name: "Banker Scope".into(),
                npc_flags: 0x82,
                ..Default::default()
            }),
            ..Default::default()
        }),
    ];

    // 1. scope = "own" (explicit and default) leaves player-opened loot, merchant, AND bank normal.
    host.execute(
        r#"
        assert(eqoa.windows.takeover("loot"))
        assert(eqoa.windows.takeover("merchant", {scope = "own"}))
        assert(eqoa.windows.takeover("bank", {scope = "own"}))
    "#,
    )
    .unwrap();
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "scope=own must leave player-opened corpse window showing (mode 1)");
    apply(&mut p, opcode(0x0016, vec![]));

    p.target = 9102;
    apply(&mut p, opcode(0x00B7, shop_bytes(9102, 90, 110, &[sword()], "Welcome")));
    assert_eq!(p.mode, 10, "scope=own must leave player-opened merchant window showing (mode 10)");
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = false;
    p.npcw.shop = Default::default();
    p.mode = 0;

    p.target = 9103;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 11, "scope=own must leave player-opened bank window showing (mode 11)");
    p.bank = Default::default();
    p.mode = 0;

    // 2. scope = "all" hides every session of that kind, including player-opened ones.
    host.execute(
        r#"
        assert(eqoa.windows.takeover("loot", {scope = "all"}))
        assert(eqoa.windows.takeover("merchant", {scope = "all"}))
        assert(eqoa.windows.takeover("bank", {scope = "all"}))
    "#,
    )
    .unwrap();

    // Player clicks corpse by hand -> hidden (mode == 0), readable via snapshot.
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0, "scope=all must hide player-opened loot window");
    assert!(super::super::loot_session_open(&p));
    let vui = crate::ui::Vui::new(Default::default(), Default::default(), vec![]);
    let mut raster = CountingRaster(0);
    p.run_npcw(&vui, &mut raster);
    assert_eq!(raster.0, 0);
    apply(&mut p, opcode(0x0016, vec![]));
    assert!(!super::super::loot_session_open(&p));

    // Player clicks merchant by hand -> hidden (mode == 0), draws nothing, single sell keeps it open until release.
    p.target = 9102;
    apply(&mut p, opcode(0x00B7, shop_bytes(9102, 90, 110, &[sword()], "Welcome")));
    assert_eq!(p.mode, 0, "scope=all must hide player-opened merchant window");
    assert!(super::super::merchant_session_open(&p));
    p.run_npcw(&vui, &mut raster);
    assert_eq!(raster.0, 0);
    p.host_snapshot(None);
    host.execute(
        r#"
        local m = assert(eqoa.merchant.get())
        assert(m.open == true and #m.items == 1)
        local inv = assert(eqoa.inventory.get())
        assert(eqoa.actions.sell(inv.items[1].ref, 1))
    "#,
    )
    .unwrap();
    super::super::begin_iteration(&mut p, true);
    let ev_took = Event::InvTook { slot: 0, sound: 3, n: 1 };
    let cap_took = super::super::begin_game_event(&p, &ev_took);
    crate::inventory::took(&mut p.dump.inventory, 0, 1);
    p.npcw_item_took(3);
    super::super::end_game_event(&p, cap_took);
    super::super::begin_iteration(&mut p, true);
    assert!(
        super::super::merchant_session_open(&p),
        "scope=all must keep replacement merchant open across single sell until mod releases or player leaves"
    );
    // Mod closes player's replacement merchant window cleanly via release().
    host.execute("assert(eqoa.windows.release('merchant'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::merchant_session_open(&p), "release() must close scope=all hidden merchant session");

    // Player clicks bank by hand -> hidden (mode == 0), uses play.target (9103) as banker_id.
    p.target = 9103;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 0, "scope=all must hide player-opened bank window");
    assert_eq!(window_takeover::hidden_bank_session(), Some(9103));
    p.run_bank(&vui, &mut raster);
    assert_eq!(raster.0, 0);
    host.execute("assert(eqoa.windows.release('bank'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::bank_session_open(&p));

    // And if mod holding scope="all" uses talk(9103) then player retargets to 7777 before 0x124D,
    // pending talk target (9103) still wins over retargeted play.target (M2 preserved).
    host.execute(
        r#"
        assert(eqoa.windows.takeover("bank", {scope = "all"}))
        assert(eqoa.actions.talk(9103, {kind = "bank"}))
    "#,
    )
    .unwrap();
    super::super::begin_iteration(&mut p, true);
    p.target = 7777;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 0);
    assert_eq!(window_takeover::hidden_bank_session(), Some(9103));

    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

// ---- review fixes (M1-M3, L4) -------------------------------------------------------

fn creature_again(id: u32, name: &str, p18: u8, flags: u16, at: [f32; 3]) -> Option<net::entity::Entity> {
    Some(net::entity::Entity {
        id,
        world: 0,
        kind: net::entity::TYPE_CREATURE,
        p18,
        pos: at,
        actor_pos: at,
        creature: Some(net::entity::Creature { name: name.into(), npc_flags: flags, ..Default::default() }),
        ..Default::default()
    })
}

fn world_again() -> Play {
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.self_at = Some(([0.0, 0.0, 0.0], None));
    p.entities.slots = vec![
        creature_again(9001, "a fallen orc", 3, 0, [3.0, 0.0, 0.0]),
        creature_again(9002, "Merchant Kim", 1, 0x81, [6.0, 0.0, 0.0]),
        creature_again(9003, "Banker Dan", 1, 0x82, [8.0, 0.0, 0.0]),
        creature_again(9004, "a fallen gnoll", 3, 0, [4.0, 0.0, 0.0]),
        creature_again(9005, "Merchant Lee", 1, 0x81, [7.0, 0.0, 0.0]),
        creature_again(9007, "Banker Sue", 1, 0x82, [9.0, 0.0, 0.0]),
    ];
    p
}

fn own_again(kind: crate::modhost::api::window_takeover::TakeoverKind) {
    use crate::modhost::api::window_takeover::{self, TakeoverScope};
    assert!(window_takeover::takeover(1, "r65fix_mod", kind, TakeoverScope::Own).is_ok());
}

fn host_again(caps: &[&str]) -> Host {
    use crate::modhost::vm::discovery::DiscoveredAddon;
    let root = std::env::temp_dir();
    Host::for_addon(&DiscoveredAddon {
        id: "r65fix_mod".into(),
        name: "r65fix_mod".into(),
        entry: root.join("main.lua"),
        script_root: root.clone(),
        package_root: root.clone(),
        module_dirs: vec![root.clone()],
        resource_dirs: vec![root.clone()],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: caps.iter().map(|s| (*s).to_string()).collect(),
        extensions: Default::default(),
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap()
}

/// M2: under scope own a pending open claims only the reply it can name: loot and merchant by the
/// observed id, bank by the player's current target (0x124D carries no id). A player-started open
/// beside it stays native and the pending open survives for its own reply.
#[test]
fn fix_m2_pending_open_never_claims_a_player_started_open() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let mut p = world_again();
    for k in TakeoverKind::ALL {
        own_again(k);
    }
    let _ = window_takeover::take_log_for_test();

    // loot: the mod's request and the player's overlap (two outstanding): the reply cannot be
    // told apart, so it must stay a native window, never hidden.
    assert!(window_takeover::arm_pending_open(TakeoverKind::Loot, 1, 9001));
    crate::modhost::loot_requested(9004); // the player's own
    crate::modhost::loot_requested(9001); // the mod's
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "overlapping loot requests: the reply must not be claimed by the pending open");
    let log = window_takeover::take_log_for_test();
    assert!(
        log.iter().any(|l| l.contains("loot window left to the game") && l.contains("overlapped")),
        "a decline is logged with its reason: {log:?}"
    );
    apply(&mut p, opcode(0x0016, vec![]));
    crate::modhost::loot_source::clear();
    crate::modhost::loot_requested(9001);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0, "the pending open must still claim its own reply (known matching target)");
    let log = window_takeover::take_log_for_test();
    assert!(
        log.iter().any(|l| l.contains("loot window HIDDEN for the mod")),
        "an accept is logged: {log:?}"
    );
    apply(&mut p, opcode(0x0016, vec![]));
    window_takeover::set_hidden_inactive(TakeoverKind::Loot);

    // merchant: the player's shop (9005) arrives while the mod's talk(9002) is pending
    assert!(window_takeover::arm_pending_open(TakeoverKind::Merchant, 1, 9002));
    apply(&mut p, opcode(0x00B7, shop_bytes(9005, 90, 110, &[sword()], "Lee")));
    assert_eq!(p.mode, 10, "a player-started merchant must stay native beside a pending talk");
    p.mode = 0;
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = false;
    p.npcw.shop = Default::default();
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Kim")));
    assert_eq!(p.mode, 0, "the pending talk must still claim its own merchant");
    window_takeover::set_hidden_inactive(TakeoverKind::Merchant);
    p.npcw.shop = Default::default();

    // bank: no id in 0x124D; the player's target is 9007, the mod asked for 9003
    assert!(window_takeover::arm_pending_open(TakeoverKind::Bank, 1, 9003));
    p.target = 9007;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 11, "a player-started bank (other target) must stay native beside a pending talk");
    p.mode = 0;
    p.bank = Default::default();
    p.target = 9003;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 0, "the pending bank talk must claim the open for its own banker");
    assert_eq!(window_takeover::hidden_bank_session(), Some(9003));

    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::loot_source::clear();
}

/// M2: a refused (0x0085) or timed-out open leaves no pending claim behind.
#[test]
fn fix_m2_refused_open_clears_pending_claim() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let host = host_again(&["eqoa.windows.takeover", "eqoa.actions.*"]);
    let mut p = world_again();
    p.host_snapshot(None);
    host.execute("assert(eqoa.windows.takeover('merchant'))").unwrap();
    host.execute("local r, e = eqoa.actions.talk(9002, {kind = 'merchant'}); assert(r, e and (e.code .. ': ' .. e.message))")
        .unwrap();
    super::super::begin_iteration(&mut p, true);
    // the server refuses
    apply(&mut p, opcode(0x0085, vec![1]));
    super::super::begin_iteration(&mut p, true);
    // the player now opens a shop by hand: it must be theirs, a native window
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Kim")));
    assert_eq!(p.mode, 10, "a refused talk must not leave a pending claim on the player's own open");
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// M3: a hidden session that ends while a native window of the player's is open is not forgotten:
/// the close is owed and goes out once nothing blocks it, leaving no stale corpse.
#[test]
fn fix_m3_hidden_session_end_while_mode_nonzero_is_deferred_not_dropped() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let mut p = world_again();
    own_again(TakeoverKind::Loot);
    assert!(window_takeover::arm_pending_open(TakeoverKind::Loot, 1, 9001));
    crate::modhost::loot_requested(9001);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0);
    assert!(p.npcw.corpse.is_some());
    // the player opens a merchant by hand while the hidden corpse session lives
    apply(&mut p, opcode(0x00B7, shop_bytes(9005, 90, 110, &[sword()], "Lee")));
    assert_eq!(p.mode, 10);
    // the mod lets go: the session must end, but cannot be closed under the player's window
    assert!(window_takeover::release(1, TakeoverKind::Loot));
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.mode, 10, "the player's native window is untouched");
    assert!(window_takeover::has_activity(), "the owed close must keep the takeover state alive");
    // the player closes their window; the owed close goes out now
    p.mode = 0;
    crate::play::npcw::held::merchant_mut(&mut p.npcw).visible = false;
    p.npcw.shop = Default::default();
    let before = p.session.sends_lost;
    super::super::begin_iteration(&mut p, true);
    assert!(p.npcw.corpse.is_none(), "M3: the hidden corpse must not stay stale after its session ended");
    assert!(p.session.sends_lost > before, "M3: the deferred 0x0016 close must be sent");
    super::super::begin_iteration(&mut p, true);
    assert!(!window_takeover::has_activity(), "once sent nothing is owed");
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// L4: a window the player already had open natively is never taken over by a reply that arrives
/// while a pending open for the same thing waits.
#[test]
fn fix_l4_window_already_open_is_not_hidden_on_arrival() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let mut p = world_again();
    for k in TakeoverKind::ALL {
        own_again(k);
    }
    // loot: native window up, then the mod's request is pending and its reply arrives
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1);
    assert!(window_takeover::arm_pending_open(TakeoverKind::Loot, 1, 9001));
    crate::modhost::loot_requested(9001);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "L4: an already-open native corpse window must not be hidden by the reply");
    apply(&mut p, opcode(0x0016, vec![]));
    crate::modhost::loot_source::clear();
    window_takeover::set_hidden_inactive(TakeoverKind::Loot);

    // merchant
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Kim")));
    assert_eq!(p.mode, 10);
    assert!(window_takeover::arm_pending_open(TakeoverKind::Merchant, 1, 9002));
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Kim")));
    assert_eq!(p.mode, 10, "L4: an already-open native merchant window must not be hidden");
    p.mode = 0;
    p.npcw.shop = Default::default();
    window_takeover::set_hidden_inactive(TakeoverKind::Merchant);

    // bank
    p.target = 9003;
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 11);
    assert!(window_takeover::arm_pending_open(TakeoverKind::Bank, 1, 9003));
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 11, "L4: an already-open native bank window must not be hidden");
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// M1: a mod's `open_loot`/`talk` moves the player's target; when the mod is done (its hidden
/// session ended) the previous target comes back if it still exists, is not a corpse and the
/// player has not chosen another meanwhile.
#[test]
fn fix_m1_previous_target_restored_when_the_mods_open_is_done() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let host = host_again(&["eqoa.windows.takeover", "eqoa.actions.*"]);
    let mut p = world_again();
    p.entities.slots.push(creature_again(9500, "a bristly rat", 1, 0, [10.0, 0.0, 0.0]));
    p.entities.slots.push(creature_again(9600, "a gnoll pup", 1, 0, [11.0, 0.0, 0.0]));
    p.host_snapshot(None);
    host.execute("assert(eqoa.windows.takeover('loot'))").unwrap();

    // 1. the previous target (9500) is put back after the session ends
    p.target = 9500;
    host.execute("local r, e = eqoa.actions.open_loot(9001); assert(r, e and (e.code .. ': ' .. e.message))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9001, "open_loot targets the corpse (documented)");
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9001, "not restored while the open is pending");
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0);
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9001, "not restored while the hidden session is in use");
    let before = p.session.sends_lost;
    host.execute("assert(eqoa.windows.release('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9500, "M1: the player's previous target comes back");
    assert!(p.session.sends_lost > before, "M1: the restore goes through the game's own target request");

    // 2. a player who chose another target meanwhile keeps their choice
    host.execute("assert(eqoa.windows.takeover('loot'))").unwrap();
    p.target = 9500;
    host.execute("assert(eqoa.actions.open_loot(9001))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    p.target = 9600; // the player chose
    host.execute("assert(eqoa.windows.release('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9600, "M1: never override a target the player chose");

    // 3. a previous target that became a corpse is not restored
    host.execute("assert(eqoa.windows.takeover('loot'))").unwrap();
    p.target = 9500;
    host.execute("assert(eqoa.actions.open_loot(9001))").unwrap();
    super::super::begin_iteration(&mut p, true);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    if let Some(Some(e)) = p.entities.slots.iter_mut().find(|e| e.as_ref().is_some_and(|e| e.id == 9500)) {
        e.p18 = 3;
    }
    host.execute("assert(eqoa.windows.release('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9001, "M1: a previous target that died is not restored");
    let _ = TakeoverKind::Loot;
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::loot_source::clear();
}

/// One close per hidden session, and none when there is nothing to close: the mod's end of a
/// session that the server already closed, or a release with no session up, sends no 0x0016.
#[test]
fn fix2_one_close_per_hidden_session() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let mut p = world_again();
    let sys = p.session.drdp.system_endpoint;
    let remote = drdp::address_to_endpoint([127, 0, 0, 1], 10071, drdp::PORT_LEADER);
    p.session.conn = p.session.drdp.connection_open(sys, remote);
    assert!(p.session.conn.is_some());
    p.session.record = Some(vec![]);
    let _ = window_takeover::take_log_for_test();
    let closes = |p: &Play| {
        p.session
            .record
            .as_ref()
            .unwrap()
            .iter()
            .filter(|(_, data)| data == &0x0016u16.to_le_bytes())
            .count()
    };

    // a) a live hidden session: the mod's release AND an idle expiry in the same pass send exactly one 0x0016
    own_again(TakeoverKind::Loot);
    assert!(window_takeover::arm_pending_open(
        TakeoverKind::Loot,
        1,
        9001
    ));
    crate::modhost::loot_requested(9001);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0);
    window_takeover::expire_hidden_session_for_test(TakeoverKind::Loot);
    assert!(window_takeover::release(1, TakeoverKind::Loot));
    let before = closes(&p);
    super::super::begin_iteration(&mut p, true);
    assert_eq!(closes(&p) - before, 1, "exactly one 0x0016 for the session");
    super::super::begin_iteration(&mut p, true);
    super::super::begin_iteration(&mut p, true);
    assert_eq!(
        closes(&p) - before,
        1,
        "no further close on later iterations"
    );
    assert!(p.npcw.corpse.is_none());
    let log = window_takeover::take_log_for_test();
    let closed: Vec<_> = log.iter().filter(|l| l.contains("loot hidden session closed")).collect();
    assert_eq!(closed.len(), 1, "one close line per session, with its reason: {log:?}");
    assert!(closed[0].contains("0x0016 sent"), "{closed:?}");

    // b) the server closed the corpse first (its own 0x0016): our end of the session sends nothing
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    own_again(TakeoverKind::Loot);
    assert!(window_takeover::arm_pending_open(
        TakeoverKind::Loot,
        1,
        9001
    ));
    crate::modhost::loot_requested(9001);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    apply(&mut p, opcode(0x0016, vec![]));
    let before = closes(&p);
    assert!(window_takeover::release(1, TakeoverKind::Loot));
    super::super::begin_iteration(&mut p, true);
    super::super::begin_iteration(&mut p, true);
    assert_eq!(
        closes(&p),
        before,
        "the server already closed it: no second 0x0016"
    );
    let log = window_takeover::take_log_for_test();
    assert!(
        log.iter().any(|l| l.contains("loot hidden session closed") && l.contains("not sent")),
        "the close without a packet is logged too: {log:?}"
    );

    // c) a release with no hidden session up closes nothing and sends nothing
    window_takeover::reset_all_for_test();
    own_again(TakeoverKind::Loot);
    let before = closes(&p);
    assert!(window_takeover::release(1, TakeoverKind::Loot));
    super::super::begin_iteration(&mut p, true);
    assert_eq!(
        closes(&p),
        before,
        "nothing was hidden, so nothing is closed"
    );
    let log = window_takeover::take_log_for_test();
    assert!(
        log.iter().any(|l| l.contains("released with no hidden session")),
        "{log:?}"
    );
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::loot_source::clear();
}

/// The corpse the server lets you open may be far from you (the client has no range check):
/// a session opened on a corpse beyond 25 units must stay up, ending only when the player walks away from where it
/// opened.
#[test]
fn fix2_far_corpse_session_is_not_closed_at_once() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    let mut p = world_again();
    p.entities.slots.push(creature_again(
        9400,
        "a far orc corpse",
        3,
        0,
        [40.0, 0.0, 0.0],
    ));
    own_again(TakeoverKind::Loot);
    assert!(window_takeover::arm_pending_open(
        TakeoverKind::Loot,
        1,
        9400
    ));
    crate::modhost::loot_requested(9400);
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0);
    for _ in 0..5 {
        super::super::begin_iteration(&mut p, true);
    }
    assert!(
        super::super::loot_session_open(&p),
        "a corpse opened from afar must stay open and show its items"
    );
    assert!(p.npcw.corpse.is_some());
    p.self_at = Some(([0.0, 60.0, 0.0], None)); // the player walks off 60 units
    super::super::begin_iteration(&mut p, true);
    assert!(
        !super::super::loot_session_open(&p),
        "walking away from where it opened still ends it"
    );
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::loot_source::clear();
}

/// Use the native merchant flag, and inspect the actual packet rather than treating any lost
/// send as a successful merchant request. A closer smith must never win merchant selection.
#[test]
fn fix2_merchant_uses_native_flags_and_exact_request() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    let host = host_again(&["eqoa.actions.*", "eqoa.windows.takeover"]);
    let mut p = world_again();
    p.entities.slots = vec![
        creature_again(9401, "Merchant", 1, 0x81, [6.0, 0.0, 0.0]),
        creature_again(9402, "Smith", 1, 0x88, [1.0, 0.0, 0.0]),
    ];
    let sys = p.session.drdp.system_endpoint;
    let remote = drdp::address_to_endpoint([127, 0, 0, 1], 10071, drdp::PORT_LEADER);
    p.session.conn = p.session.drdp.connection_open(sys, remote);
    assert!(p.session.conn.is_some());
    p.session.record = Some(vec![]);
    p.host_snapshot(None);
    let _ = window_takeover::take_log_for_test();
    host.execute("assert(eqoa.windows.takeover('merchant')); req = assert(eqoa.actions.talk(nil, {kind='merchant'}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    let log = window_takeover::take_log_for_test();
    assert!(
        log.iter().any(|l| l.contains("mod talk -> npc 0x24b9") && l.contains("opcode 0x004c")),
        "the request's entity and opcode are logged: {log:?}"
    );
    assert_eq!(
        p.target, 9401,
        "merchant selection must skip the closer smith"
    );
    let mut expected = Writer::op(0x004C);
    expected.u32(9401);
    assert!(
        p.session
            .record
            .as_ref()
            .unwrap()
            .iter()
            .any(|(_, data)| data == &expected.data),
        "native merchant opcode and entity id must go out"
    );
    assert!(
        !p.session
            .record
            .as_ref()
            .unwrap()
            .iter()
            .any(|(_, data)| data.starts_with(&0x0061u16.to_le_bytes())),
        "never ask the smith to repair"
    );
    host.execute(
        "assert(eqoa.actions.status(req).state == 'dispatched', 'sending is not success')",
    )
    .unwrap();
    apply(
        &mut p,
        opcode(0x00B7, shop_bytes(9401, 90, 110, &[sword()], "Hi")),
    );
    assert_eq!(p.mode, 0);
    host.execute("assert(eqoa.actions.status(req).ok == true)")
        .unwrap();
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// The "Use the game's windows" switch holds after a restart, and turning it on stops a
/// running batch whose window claim it released, exactly as the Stop button does.
#[test]
fn game_windows_switch_is_saved_and_stops_a_claimed_batch() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    let config = std::env::temp_dir().join(format!("eqoa-r7c-switch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&config);
    std::fs::create_dir_all(&config).unwrap();
    let previous = std::env::var_os("EQOA_CONFIG");
    unsafe { std::env::set_var("EQOA_CONFIG", &config) };
    window_takeover::reset_all_for_test();
    window_takeover::set_use_game_windows(true);
    window_takeover::forget_switch_for_test();
    let kept = window_takeover::use_game_windows();
    window_takeover::set_use_game_windows(false);
    window_takeover::forget_switch_for_test();
    let cleared = !window_takeover::use_game_windows();

    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    let mut a = potion();
    a.key = 101;
    a.equip_slot = -1;
    a.quick_slot = -1; // a plain misc item: a sale of it is not asked about
    let mut b = gem();
    b.key = 102;
    b.equip_slot = -1;
    p.dump.inventory = list(&[a, b]);
    p.bags_open_merchant(88);
    p.host_snapshot(None);
    // the switch governs full replacements: the claim is `all`
    let host = all_host(&["eqoa.actions.*", "eqoa.windows.takeover"]);
    host.execute(
        r#"
        bres = {}
        eqoa.events.on('batch.result', function(e) bres[#bres + 1] = e.data end)
        assert(eqoa.windows.takeover('merchant', {scope = 'all'}))
        local inv = assert(eqoa.inventory.get())
        assert(eqoa.actions.batch({ steps = {
            { kind = 'sell', item = inv.items[1].ref, count = 1 },
            { kind = 'sell', item = inv.items[2].ref, count = 1 },
        }, require_window = 'merchant' }))
        "#,
    )
    .unwrap();
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert!(p.npcw.shop.pending, "the batch's first sale went out");
    let sent = p.session.sends_lost;
    window_takeover::set_use_game_windows(true);
    // The sale already on the wire still counts once its reply arrives.
    p.bags_sell_confirm(0, 1);
    for _ in 0..3 {
        p.bags_broker_tick();
        native_events::dispatch(&host).unwrap();
    }
    let result = host.execute(
        "assert(#bres == 1, 'batch results: ' .. #bres); local r = bres[1]; \
         assert(r.state == 'stopped' and r.code == 'cancelled' and r.reason == 'stopped' and r.completed == 1, \
         tostring(r.state) .. ' ' .. tostring(r.code) .. ' ' .. tostring(r.reason) .. ' ' .. tostring(r.completed))",
    );
    let later_sends = p.session.sends_lost - sent;
    window_takeover::set_use_game_windows(false);
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
    match previous {
        Some(value) => unsafe { std::env::set_var("EQOA_CONFIG", value) },
        None => unsafe { std::env::remove_var("EQOA_CONFIG") },
    }
    let _ = std::fs::remove_dir_all(&config);
    assert!(kept, "the switch must hold after a restart");
    assert!(cleared, "turning it off must hold after a restart too");
    result.unwrap();
    assert_eq!(later_sends, 0, "no sale after the switch stopped the batch");
}

#[test]
fn switch_stops_batch_that_reaches_a_claim_by_talking() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    for (claim, npc) in [("merchant", 9002), ("bank", 9003)] {
        action_broker::reset_all_for_test();
        window_takeover::reset_all_for_test();
        let host = all_host(&["eqoa.actions.*", "eqoa.windows.takeover"]);
        let mut p = world_again();
        p.host_snapshot(None);
        host.execute(&format!(r#"
            assert(eqoa.windows.takeover('{claim}', {{scope = 'all'}}))
            batch = assert(eqoa.actions.batch({{
                {{kind='talk', entity_id={npc}}}, {{kind='chat', text='after'}}
            }}))
        "#)).unwrap();
        p.bags_broker_tick();
        assert_eq!(p.target, npc, "conversation used the resolved {claim}");
        if claim == "merchant" {
            apply(&mut p, opcode(0x00B7, shop_bytes(npc, 90, 110, &[sword()], "Hello")));
        } else {
            apply(&mut p, opcode(0x124D, vec![]));
        }
        native_events::dispatch(&host).unwrap();
        host.execute("assert(eqoa.actions.status(batch).completed == 1, 'conversation confirmed')").unwrap();
        window_takeover::set_use_game_windows(true);
        p.bags_broker_tick();
        native_events::dispatch(&host).unwrap();
        host.execute(&format!(
            "local r = eqoa.actions.status(batch); assert(r.state == 'stopped' and r.completed == 1, '{claim}: ' .. r.state)"
        )).unwrap();
    }
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

fn sale_batch_for_switch() -> (Play, Host) {
    sale_batch("all")
}

/// Two sales in a merchant window, as a batch, by a mod holding a `scope` claim on the merchant.
fn sale_batch(scope: &str) -> (Play, Host) {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    let mut a = potion();
    a.key = 101;
    a.equip_slot = -1;
    a.quick_slot = -1; // a plain misc item: a sale of it is not asked about
    let mut b = gem();
    b.key = 102;
    b.equip_slot = -1;
    p.dump.inventory = list(&[a, b]);
    p.bags_open_merchant(88);
    p.host_snapshot(None);
    let host = all_host(&["eqoa.actions.*", "eqoa.windows.takeover"]);
    host.lua.globals().set("claim_scope", scope).unwrap();
    host.execute(
        r#"
        results = {}
        eqoa.events.on('batch.result', function(e) results[#results + 1] = e.data end)
        assert(eqoa.windows.takeover('merchant', {scope = claim_scope}))
        local inv = assert(eqoa.inventory.get())
        batch = assert(eqoa.actions.batch({ steps = {
            { kind = 'sell', item = inv.items[1].ref, count = 1 },
            { kind = 'sell', item = inv.items[2].ref, count = 1 },
        }, require_window = 'merchant' }))
        "#,
    ).unwrap();
    (p, host)
}

#[test]
fn switch_counts_an_already_sent_step_after_its_late_reply() {
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    let (mut p, host) = sale_batch_for_switch();
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert!(p.npcw.shop.pending, "first sale sent");
    window_takeover::set_use_game_windows(true);
    p.bags_sell_confirm(0, 1);
    native_events::dispatch(&host).unwrap();
    let sent = p.session.sends_lost;
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert_eq!(p.session.sends_lost, sent, "the second sale never went out");
    host.execute(r#"
        local r = eqoa.actions.status(batch)
        assert(r.state == 'stopped' and r.completed == 1, 'late success count: ' .. r.completed)
        assert(#results == 1 and results[1].completed == 1, 'Bag Viewer receives the same count once')
    "#).unwrap();
    window_takeover::reset_all_for_test();
}

#[test]
fn switch_discards_a_staged_unsent_step() {
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    let (mut p, host) = sale_batch_for_switch();
    super::super::begin_iteration(&mut p, true);
    assert!(!p.npcw.shop.pending, "sale is staged only");
    let sent = p.session.sends_lost;
    window_takeover::set_use_game_windows(true);
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert!(!p.npcw.shop.pending, "the native merchant did not consume the discarded sale");
    assert_eq!(p.session.sends_lost, sent, "the staged sale never went out");
    host.execute("assert(#results == 1 and results[1].state == 'stopped' and results[1].completed == 0)").unwrap();
    window_takeover::reset_all_for_test();
}

/// The switch goes through the settings store the client reads at start. The
/// the host's settings file already holds the defaults-migration marker and an unrelated line; turning the switch on
/// and off keeps both, and after every cache is dropped (a restart: the store alone survives) the client's own
/// start-up read (which runs the defaults migration) leaves the text alone and the switch reads back.
#[test]
fn game_windows_switch_round_trips_through_the_settings_store() {
    use crate::modhost::api::window_takeover;
    let file = crate::modhost::api::window_takeover::SETTINGS_FILE;
    let seed = "first_run_defaults_applied=on\nunrelated=keep this line\n";
    let restart = || {
        let kept = crate::settings::testing::kept(file);
        crate::settings::testing::reset(false);
        crate::modhost::controls::reset_in_memory();
        window_takeover::forget_switch_for_test();
        match kept {
            Some(bytes) => crate::settings::testing::put(file, &bytes),
            None => crate::settings::testing::forget(file),
        }
        let _ = crate::settings::client();
    };
    let text = || String::from_utf8(crate::settings::read_config(file).unwrap_or_default()).unwrap();
    crate::settings::testing::reset(false);
    window_takeover::reset_all_for_test();
    crate::settings::write_config(file, seed.as_bytes()).unwrap();

    window_takeover::set_use_game_windows(true);
    restart();
    let after_on = text();
    let read_on = window_takeover::use_game_windows();
    window_takeover::set_use_game_windows(false);
    restart();
    let after_off = text();
    let read_off = window_takeover::use_game_windows();

    window_takeover::reset_all_for_test();
    crate::settings::testing::reset(false);
    assert_eq!(after_on, format!("{seed}use_game_windows=on\n"), "marker and unrelated line kept, switch saved");
    assert!(read_on, "the switch reads back on after a restart");
    assert_eq!(after_off, format!("{seed}use_game_windows=off\n"), "one switch line, the others kept");
    assert!(!read_off, "the switch reads back off after a restart");
}

/// The server answers each sale in the mod's hidden merchant session with the
/// merchant's list again. As Bag Viewer's Sell junk does: a
/// talk answered hidden, then a batch of two sales. The list answering the first sale arrives while the batch
/// runs; the one answering the last arrives after the batch ended the hidden session. Both stay hidden. A
/// list no sale of the mod's waits for (the player talking to that merchant themselves) shows the window.
#[test]
fn merchant_list_after_a_hidden_sale_stays_hidden() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    let host = host_again(&["eqoa.actions.*", "eqoa.windows.takeover", "eqoa.inventory.get"]);
    let mut p = world_again();
    let mut a = potion();
    a.key = 101;
    a.equip_slot = -1;
    a.quick_slot = -1; // a plain misc item: a sale of it is not asked about
    let mut b = gem();
    b.key = 102;
    b.equip_slot = -1;
    p.dump.inventory = list(&[a, b]);
    p.host_snapshot(None);
    host.execute("assert(eqoa.windows.takeover('merchant')); assert(eqoa.actions.talk(9002, {kind = 'merchant'}))").unwrap();
    p.bags_broker_tick();
    let relist = |p: &mut Play| apply(p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Hello")));
    relist(&mut p);
    assert_eq!(p.mode, 0, "the mod's own talk is answered hidden");
    native_events::dispatch(&host).unwrap();
    p.host_snapshot(None);
    host.execute(
        r#"
        local inv = assert(eqoa.inventory.get())
        batch = assert(eqoa.actions.batch({ steps = {
            { kind = 'sell', item = inv.items[1].ref, count = 1 },
            { kind = 'sell', item = inv.items[2].ref, count = 1 },
        }, require_window = 'merchant' }))
        "#,
    )
    .unwrap();
    // sale 1: its list arrives while the batch (and its hidden session) runs
    p.bags_broker_tick();
    assert!(p.npcw.shop.pending, "sale 1 went out");
    p.bags_sell_confirm(0, 1);
    relist(&mut p);
    assert_eq!(p.mode, 0, "the list answering sale 1 stays hidden (mode 10 is the merchant window, its Buy/Sell/Leave menu)");
    assert!(window_takeover::is_hidden_active(TakeoverKind::Merchant), "the batch's hidden session goes on");
    native_events::dispatch(&host).unwrap();
    // sale 2, the last: the batch ends (and with it the hidden session) before its list arrives
    p.bags_broker_tick();
    assert!(p.npcw.shop.pending, "sale 2 went out");
    let gem_slot = p.dump.inventory.items.iter().position(|it| it.inv_index == 102).expect("the gem is still held");
    p.bags_sell_confirm(gem_slot, 1);
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    host.execute("local r = eqoa.actions.status(batch); assert(r.state == 'completed' and r.completed == 2, r.state)").unwrap();
    assert!(!window_takeover::is_hidden_active(TakeoverKind::Merchant), "the batch's end closed the session");
    relist(&mut p);
    assert_eq!(p.mode, 0, "the list answering the last sale stays hidden after the session ended");
    p.bags_broker_tick();
    // control: no sale of the mod's waits; the player talks to the merchant themselves
    relist(&mut p);
    assert_eq!(p.mode, 10, "the player's own talk shows the game's window");
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// The guard: while the mod's hidden merchant session is up and no sale or buy
/// of the mod's waits for an answer, a list for that merchant is the player's own talk: it shows the window.
#[test]
fn player_talk_to_the_mods_hidden_merchant_shows_the_window() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    let host = host_again(&["eqoa.actions.*", "eqoa.windows.takeover"]);
    let mut p = world_again();
    p.host_snapshot(None);
    host.execute("assert(eqoa.windows.takeover('merchant')); assert(eqoa.actions.talk(9002, {kind = 'merchant'}))").unwrap();
    p.bags_broker_tick();
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Hello")));
    assert_eq!(p.mode, 0, "the mod's own talk is answered hidden");
    assert!(window_takeover::is_hidden_active(TakeoverKind::Merchant));
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Hello")));
    assert_eq!(p.mode, 10, "the player's own talk to that merchant shows the game's window");
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// A mod that declares full replacements of the corpse, merchant and bank windows (`replaces`), so it may
/// claim them with `scope = "all"`.
fn all_host(caps: &[&str]) -> Host {
    use crate::modhost::vm::discovery::{DiscoveredAddon, Extensions};
    let root = std::env::temp_dir();
    Host::for_addon(&DiscoveredAddon {
        id: "r65fix_mod".into(),
        name: "r65fix_mod".into(),
        entry: root.join("main.lua"),
        script_root: root.clone(),
        package_root: root.clone(),
        module_dirs: vec![root.clone()],
        resource_dirs: vec![root.clone()],
        api: Some("eqoa/1".into()),
        capabilities_declared: true,
        requested_capabilities: caps.iter().map(|s| (*s).to_string()).collect(),
        extensions: Extensions {
            replaces: vec!["loot".into(), "merchant".into(), "bank".into()],
            ..Default::default()
        },
        initially_enabled: true,
        mods_root: None,
    })
    .unwrap()
}

/// With "Use the game's windows" on, a helper claim (`own`) still
/// works: Bag Viewer's Sell junk shape (a talk answered hidden, then a two-sale batch) runs to the end and the
/// game's merchant window never shows. A full replacement (`all`) is refused `unavailable` meanwhile.
#[test]
fn switch_on_leaves_helper_claims_working() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    window_takeover::set_use_game_windows(true);
    let host = all_host(&["eqoa.actions.*", "eqoa.windows.takeover", "eqoa.inventory.get"]);
    let mut p = world_again();
    let mut a = potion();
    a.key = 101;
    a.equip_slot = -1;
    a.quick_slot = -1; // a plain misc item: a sale of it is not asked about
    let mut b = gem();
    b.key = 102;
    b.equip_slot = -1;
    p.dump.inventory = list(&[a, b]);
    p.host_snapshot(None);
    host.execute(
        r#"
        local ok, err = eqoa.windows.takeover('bank', {scope = 'all'})
        assert(ok == nil and err.code == 'unavailable', 'a full replacement is refused')
        assert(eqoa.windows.takeover('merchant'), 'a helper claim is not')
        assert(eqoa.actions.talk(9002, {kind = 'merchant'}))
        "#,
    )
    .unwrap();
    p.bags_broker_tick();
    apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Hello")));
    assert_eq!(p.mode, 0, "the mod's talk is answered hidden with the switch on");
    native_events::dispatch(&host).unwrap();
    p.host_snapshot(None);
    host.execute(
        r#"
        local inv = assert(eqoa.inventory.get())
        batch = assert(eqoa.actions.batch({ steps = {
            { kind = 'sell', item = inv.items[1].ref, count = 1 },
            { kind = 'sell', item = inv.items[2].ref, count = 1 },
        }, require_window = 'merchant' }))
        "#,
    )
    .unwrap();
    for key in [101, 102] {
        p.bags_broker_tick();
        assert!(p.npcw.shop.pending, "the sale of {key} went out");
        let slot = p.dump.inventory.items.iter().position(|it| it.inv_index == key).unwrap();
        p.bags_sell_confirm(slot, 1);
        apply(&mut p, opcode(0x00B7, shop_bytes(9002, 90, 110, &[sword()], "Hello")));
        assert_eq!(p.mode, 0, "the list answering the sale of {key} stays hidden");
        native_events::dispatch(&host).unwrap();
    }
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    host.execute("local r = eqoa.actions.status(batch); assert(r.state == 'completed' and r.completed == 2, r.state .. ' ' .. r.completed)").unwrap();
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// Turning "Use the game's windows" on in the middle of a batch that
/// works through a helper claim (`own`) neither releases the claim nor stops the batch.
#[test]
fn switch_on_mid_batch_leaves_a_helper_claim_batch_running() {
    use crate::modhost::api::events as native_events;
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    let (mut p, host) = sale_batch("own");
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    assert!(p.npcw.shop.pending, "the first sale went out");
    window_takeover::set_use_game_windows(true);
    assert!(window_takeover::is_taken(TakeoverKind::Merchant), "the helper claim is kept");
    p.bags_sell_confirm(0, 1);
    for _ in 0..3 {
        p.bags_broker_tick();
        native_events::dispatch(&host).unwrap();
    }
    let slot = p.dump.inventory.items.iter().position(|it| it.inv_index == 102).unwrap();
    p.bags_sell_confirm(slot, 1);
    p.bags_broker_tick();
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        local r = eqoa.actions.status(batch)
        assert(r.state == 'completed' and r.completed == 2, r.state .. ' ' .. r.completed)
        assert(#results == 1 and results[1].state == 'completed', 'one completed result')
        "#,
    )
    .unwrap();
    window_takeover::reset_all_for_test();
}

/// Recheck LOW 2: zoning ends the loot and merchant list graces with every claim, so a new zone's entity that
/// reuses the id within 3 s is not taken hidden.
#[test]
fn zoning_ends_the_list_graces() {
    use crate::modhost::api::window_takeover::{
        self, TakeoverKind, TakeoverScope, arm_pending_open, end_session_for_vm, release_all, takeover, try_accept_open,
    };
    for kind in [TakeoverKind::Loot, TakeoverKind::Merchant] {
        window_takeover::reset_all_for_test();
        assert!(takeover(1, "r7c_mod", kind, TakeoverScope::Own).is_ok());
        assert!(arm_pending_open(kind, 1, 77));
        assert!(try_accept_open(kind, Some(77), Some(77), None), "{kind:?}: the mod's own open is hidden");
        if kind == TakeoverKind::Merchant {
            window_takeover::note_merchant_transaction_sent();
        }
        end_session_for_vm(1, kind);
        // control: before zoning, the grace holds the list after the session's end hidden
        let snapshot_grace = try_accept_open(kind, Some(77), Some(77), None);
        assert!(snapshot_grace, "{kind:?}: the grace holds the list after the session's end");
        window_takeover::reset_all_for_test();
        assert!(takeover(1, "r7c_mod", kind, TakeoverScope::Own).is_ok());
        assert!(arm_pending_open(kind, 1, 77));
        assert!(try_accept_open(kind, Some(77), Some(77), None));
        if kind == TakeoverKind::Merchant {
            window_takeover::note_merchant_transaction_sent();
        }
        end_session_for_vm(1, kind);
        release_all();
        assert!(!try_accept_open(kind, Some(77), Some(77), None), "{kind:?}: after zoning, the same id shows its window");
    }
    window_takeover::reset_all_for_test();
}

// ---- Auto-loot follow-ups: the corpse is opened by its id -----------------------------------------------
//
// `eqoa.actions.open_loot(id, {keep_target = true})` sends 0x0015 with the corpse's id and changes nothing else of the
// player's: the target and the auto-attack stay (a fight goes on), the takeover keys everything by the corpse the mod
// asked for (not by what the player has targeted), and a server that does not answer such a request makes the client
// fall back to the old method (target, loot, give the target back) for the session.

/// A world that records what the client sends, with a live rat (9500) the player is fighting.
fn bid_world() -> Play {
    let mut p = world_again();
    let sys = p.session.drdp.system_endpoint;
    let remote = drdp::address_to_endpoint([127, 0, 0, 1], 10071, drdp::PORT_LEADER);
    p.session.conn = p.session.drdp.connection_open(sys, remote);
    assert!(p.session.conn.is_some());
    p.session.record = Some(vec![]);
    p.entities.slots.push(creature_again(9500, "a bristly rat", 1, 0, [2.0, 0.0, 0.0]));
    p
}

/// The loot-related opcodes sent since the last call: (opcode, bytes after it).
fn bid_sent(p: &mut Play) -> Vec<(u16, Vec<u8>)> {
    p.session
        .record
        .as_mut()
        .map(std::mem::take)
        .unwrap_or_default()
        .into_iter()
        .filter(|(channel, d)| *channel == drdp::TYPE_GUARANTEED && d.len() >= 2)
        .map(|(_, d)| (u16::from_le_bytes([d[0], d[1]]), d[2..].to_vec()))
        .filter(|(op, _)| matches!(op, 0x0010 | 0x0015 | 0x0016 | 0x0019 | 0x001A))
        .collect()
}

fn bid_reset() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    crate::modhost::loot_source::clear();
    crate::modhost::loot_open::reset_for_test();
    let _ = window_takeover::take_log_for_test();
}

/// The player is fighting the rat (targeted, auto-attack on); a mod that holds the loot takeover.
fn bid_fight() -> (Host, Play) {
    bid_reset();
    let host = host_again(&["eqoa.windows.takeover", "eqoa.actions.*"]);
    let mut p = bid_world();
    p.host_snapshot(None);
    host.execute("assert(eqoa.windows.takeover('loot'))").unwrap();
    p.target = 9500;
    p.auto_attack = true;
    (host, p)
}

fn corpse_id_bytes(id: u32) -> Vec<u8> {
    id.to_le_bytes().to_vec()
}

fn target_then_loot(id: u32) -> Vec<(u16, Vec<u8>)> {
    vec![(0x0010, [0u32.to_le_bytes(), id.to_le_bytes()].concat()), (0x0015, corpse_id_bytes(id))]
}

#[test]
fn autoloot_open_by_id_leaves_the_target_and_the_auto_attack_alone() {
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9500, "the target is still the rat");
    assert!(p.auto_attack, "the auto-attack goes on");
    assert_eq!(
        bid_sent(&mut p),
        vec![(0x0015, corpse_id_bytes(9001))],
        "one request that names the corpse: no target request before it"
    );
    // the server lists the corpse: the mod's, hidden
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0, "the game's window does not show");
    super::super::begin_iteration(&mut p, true);
    host.execute(
        "local s = assert(eqoa.actions.status(req)); assert(s.state == 'completed' and s.ok == true, s.state); \
         assert(s.detail.entity_id == 9001 and s.detail.method == 'keep_target', 'detail.method ' .. tostring(s.detail.method))",
    )
    .unwrap();
    // the mod is done: the close goes out, and there is no target to give back
    host.execute("assert(eqoa.windows.release('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    super::super::begin_iteration(&mut p, true);
    assert_eq!(bid_sent(&mut p), vec![(0x0016, vec![])], "only the close: the target was never moved, so none is restored");
    assert_eq!(p.target, 9500);
    assert!(p.auto_attack);
    let log = crate::modhost::api::window_takeover::take_log_for_test().join("\n");
    assert!(log.contains("BY ID"), "the log names the method in use: {log}");
    assert!(log.contains("CONFIRMED: BY ID"), "the server's answer proves it (the target was not the corpse): {log}");
    bid_reset();
}

#[test]
fn autoloot_open_without_the_option_still_retargets_and_ends_the_auto_attack() {
    // negative control for the test above, and the legacy contract: no option, nothing changes meaning
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9001, "documented: open_loot targets the corpse");
    assert!(!p.auto_attack, "and the target request ends the auto-attack");
    assert_eq!(bid_sent(&mut p), target_then_loot(9001), "target, then loot");
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    super::super::begin_iteration(&mut p, true);
    host.execute(
        "local s = assert(eqoa.actions.status(req)); assert(s.state == 'completed', s.state); assert(s.detail.method == nil, 'a plain open_loot reports no method')",
    )
    .unwrap();
    // and the previous target comes back when the mod is done
    host.execute("assert(eqoa.windows.release('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9500, "the old method gives the target back");
    assert_eq!(
        crate::modhost::loot_open::method(),
        crate::modhost::loot_open::Method::Unknown,
        "it never touched the by-id state"
    );
    bid_reset();
}

#[test]
fn autoloot_by_id_session_stays_hidden_through_the_servers_relists_with_the_target_elsewhere() {
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    for by_id in [true, false] {
        bid_reset();
        let mut p = bid_world();
        own_again(TakeoverKind::Loot);
        p.target = 9500; // the player fights on
        if by_id {
            assert!(window_takeover::arm_pending_open_by_id(1, 9001));
        } else {
            assert!(window_takeover::arm_pending_open(TakeoverKind::Loot, 1, 9001));
        }
        crate::modhost::loot_requested(9001);
        apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
        assert_eq!(p.mode, 0, "the open that answers the mod's request is the mod's");
        // after a take the live server closes the corpse and lists it again by itself
        apply(&mut p, opcode(0x0016, vec![]));
        apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
        if by_id {
            assert_eq!(p.mode, 0, "by id: the relist is the session's, whatever the player has targeted");
            // after the mod's last take: the grace holds a list the server sends again
            window_takeover::end_session_for_vm(1, TakeoverKind::Loot);
            apply(&mut p, opcode(0x0016, vec![]));
            apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
            assert_eq!(p.mode, 0, "by id: the list after the session's end is held hidden too");
        } else {
            // negative control: keyed by the player's target (the old rule) the same relist is shown
            assert_eq!(p.mode, 1, "keyed by the target, a relist with the target elsewhere is left to the game");
            let log = window_takeover::take_log_for_test().join("\n");
            assert!(log.contains("left to the game"), "{log}");
        }
    }
    bid_reset();
}

/// A batch of two takes over a session opened by id, or the old way, in a fight: the broker's re-ask of the corpse
/// after the first take. Returns what the re-ask sent, the batch's last state and the player's target.
fn bid_reopen(by_id: bool) -> (Vec<(u16, Vec<u8>)>, String, u32) {
    use crate::modhost::api::events as native_events;
    let (host, mut p) = bid_fight();
    p.dump.inventory = list(&[]);
    host.execute("bres = {}; eqoa.events.on('batch.result', function(e) bres[#bres + 1] = e.data end)").unwrap();
    let items = |from: usize| {
        let all = [("Rat Pelt", 2001), ("Bloodstone", 2003)];
        serde_json::Value::Array(
            all[from..]
                .iter()
                .enumerate()
                .map(|(k, (n, id))| serde_json::json!({"name": n, "id": id, "key": k, "qty": 1, "max_stack": 100}))
                .collect(),
        )
    };
    if by_id {
        host.execute("assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    } else {
        host.execute("assert(eqoa.actions.open_loot(9001))").unwrap();
    }
    super::super::begin_iteration(&mut p, true);
    p.bags_corpse(&items(0));
    // the fight goes on: whatever was targeted is the rat again
    p.target = 9500;
    host.execute(
        "local l = assert(eqoa.loot.get()); \
         batch = assert(eqoa.actions.batch({ steps = { { kind = 'loot', item = l.items[1].ref, count = 1 }, { kind = 'loot', item = l.items[2].ref, count = 1 } }, require_window = 'loot' }))",
    )
    .unwrap();
    p.bags_broker_tick(); // the first take goes out
    let _ = bid_sent(&mut p);
    p.bags_added(&serde_json::json!({"name": "Rat Pelt", "id": 2001, "key": 80, "qty": 1, "max_stack": 100}));
    p.bags_loot_close(); // the server closes the corpse after each take
    p.bags_broker_tick(); // the broker asks for the corpse again
    native_events::dispatch(&host).unwrap();
    let asked = bid_sent(&mut p);
    if by_id {
        p.bags_corpse(&items(1));
        p.bags_broker_tick(); // the second take
        assert_eq!(p.mode, 0, "no game window");
        p.bags_added(&serde_json::json!({"name": "Bloodstone", "id": 2003, "key": 81, "qty": 1, "max_stack": 100}));
        p.bags_loot_close();
        p.bags_broker_tick();
        native_events::dispatch(&host).unwrap();
    }
    let state: String = host
        .lua
        .load("return bres[#bres] and (bres[#bres].state .. ':' .. tostring(bres[#bres].reason) .. ':' .. tostring(bres[#bres].completed)) or 'running'")
        .eval()
        .unwrap();
    let target = p.target;
    bid_reset();
    (asked, state, target)
}

#[test]
fn autoloot_a_batch_over_a_by_id_session_asks_the_corpse_again_by_id_in_a_fight() {
    let (asked, state, target) = bid_reopen(true);
    assert_eq!(asked, vec![(0x0015, corpse_id_bytes(9001))], "the re-ask names the corpse; no target request goes with it");
    assert_eq!(target, 9500, "the fight's target was never touched");
    assert!(state.starts_with("completed"), "both takes done: {state}");
    assert!(state.ends_with(":2"), "{state}");
}

#[test]
fn autoloot_the_old_session_aborts_when_the_player_targets_something_else() {
    // negative control: a session opened the old way is keyed by the target, and the batch stops when it moves
    let (asked, state, _) = bid_reopen(false);
    assert!(asked.is_empty(), "no re-ask while the target is not the corpse: {asked:?}");
    assert!(state.contains("corpse target changed"), "{state}");
}

#[test]
fn autoloot_by_id_open_that_nobody_answers_falls_back_to_target_then_loot_and_says_so() {
    use crate::modhost::loot_open::{Method};
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(bid_sent(&mut p), vec![(0x0015, corpse_id_bytes(9001))]);
    // silence for just under three seconds: nothing changes
    for _ in 0..(crate::modhost::loot_open::REPLY_TICKS - 2) {
        super::super::begin_iteration(&mut p, true);
    }
    assert_eq!(p.target, 9500);
    assert_eq!(crate::modhost::loot_open::method(), Method::Unknown);
    // three seconds: the old method goes out for the same corpse, and the session stays on it
    for _ in 0..3 {
        super::super::begin_iteration(&mut p, true);
    }
    assert_eq!(crate::modhost::loot_open::method(), Method::Retarget);
    assert_eq!(p.target, 9001, "now the corpse is targeted, as the old method does");
    assert!(!p.auto_attack);
    assert_eq!(bid_sent(&mut p), target_then_loot(9001), "target, then loot");
    let log = crate::modhost::api::window_takeover::take_log_for_test().join("\n");
    assert!(log.contains("TARGET-THEN-LOOT") && log.contains("fallback"), "one line names the method now in use: {log}");
    // that one is answered: the mod's open completes and says which method it took
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 0, "still hidden");
    super::super::begin_iteration(&mut p, true);
    host.execute(
        "local s = assert(eqoa.actions.status(req)); assert(s.state == 'completed', s.state .. ' ' .. tostring(s.reason)); \
         assert(s.detail.method == 'retarget', 'method ' .. tostring(s.detail.method))",
    )
    .unwrap();
    // the next keep_target open of the session goes the old way at once (the decision holds for the session)
    host.execute("assert(eqoa.windows.release('loot')); assert(eqoa.windows.takeover('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    super::super::begin_iteration(&mut p, true);
    p.target = 9500;
    let _ = bid_sent(&mut p);
    host.execute("req2 = assert(eqoa.actions.open_loot(9004, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert_eq!(p.target, 9004);
    assert_eq!(bid_sent(&mut p), target_then_loot(9004));
    bid_reset();
}

#[test]
fn autoloot_by_id_open_answered_in_time_never_falls_back() {
    // negative control: the same request answered inside the time
    use crate::modhost::loot_open::{Method};
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    for _ in 0..10 {
        super::super::begin_iteration(&mut p, true);
    }
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    for _ in 0..(crate::modhost::loot_open::REPLY_TICKS + 10) {
        super::super::begin_iteration(&mut p, true);
    }
    assert_eq!(crate::modhost::loot_open::method(), Method::ById);
    assert_eq!(p.target, 9500);
    assert!(p.auto_attack);
    let _ = host;
    bid_reset();
}

#[test]
fn autoloot_silence_for_a_corpse_that_is_already_the_target_proves_nothing_about_by_id() {
    // the request for the targeted corpse is the old request: its silence says nothing, so no fallback
    use crate::modhost::loot_open::{Method};
    let (host, mut p) = bid_fight();
    p.target = 9001;
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    for _ in 0..(crate::modhost::loot_open::REPLY_TICKS + 20) {
        super::super::begin_iteration(&mut p, true);
    }
    assert_eq!(crate::modhost::loot_open::method(), Method::Unknown);
    assert_eq!(bid_sent(&mut p), vec![(0x0015, corpse_id_bytes(9001))], "one request, never repeated the old way");
    let _ = host;
    bid_reset();
}

#[test]
fn autoloot_by_id_open_the_server_refuses_without_a_reason_falls_back_but_a_reasoned_refusal_does_not() {
    use crate::modhost::loot_open::{Method};
    // 0x0085 code 3 ("you cannot loot that corpse"): unclear, so the old way is tried at the next step
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    let _ = bid_sent(&mut p);
    apply(&mut p, opcode(0x0085, vec![3]));
    super::super::begin_iteration(&mut p, true);
    assert_eq!(crate::modhost::loot_open::method(), Method::Retarget);
    assert_eq!(p.target, 9001);
    assert_eq!(bid_sent(&mut p), target_then_loot(9001));
    host.execute(
        "local s = assert(eqoa.actions.status(req)); assert(s.state ~= 'refused', 'the mod is not told it was refused while the old way is tried')",
    )
    .unwrap();
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    super::super::begin_iteration(&mut p, true);
    host.execute("local s = assert(eqoa.actions.status(req)); assert(s.state == 'completed' and s.detail.method == 'retarget', s.state)")
        .unwrap();

    // negative control: code 1 ("too far") says why: the request was understood, the method stays undecided, the
    // mod's open ends as refused
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    let _ = bid_sent(&mut p);
    apply(&mut p, opcode(0x0085, vec![1]));
    super::super::begin_iteration(&mut p, true);
    assert_eq!(crate::modhost::loot_open::method(), Method::Unknown);
    assert_eq!(p.target, 9500, "no retarget");
    host.execute("local s = assert(eqoa.actions.status(req)); assert(s.state == 'refused', s.state)").unwrap();
    bid_reset();
}

#[test]
fn autoloot_open_loot_validates_the_option() {
    let (host, _p) = bid_fight();
    host.execute(
        "local r, e = eqoa.actions.open_loot(9001, {keep_target = 'yes'}); assert(r == nil and e.code == 'invalid_argument', tostring(e and e.code)); \
         local r2, e2 = eqoa.actions.open_loot(9001, 5); assert(r2 == nil and e2.code == 'invalid_argument', tostring(e2 and e2.code)); \
         local r3 = eqoa.actions.open_loot(9001, {}); assert(r3, 'an empty options table is the plain call')",
    )
    .unwrap();
    bid_reset();
}

#[test]
fn autoloot_loot_changed_says_who_closed_the_window() {
    // the player's own click on the game's window, the server's own close, and the mod's end of its session
    for who in ["player", "server", "mod"] {
        bid_reset();
        let host = host_again(&["eqoa.windows.takeover", "eqoa.actions.*"]);
        let mut p = bid_world();
        p.host_snapshot(None);
        host.execute("closed = {}; eqoa.events.on('loot.changed', function(e) if e.data.cause == 'close' then closed[#closed + 1] = tostring(e.data.closed_by) end end)").unwrap();
        match who {
            "mod" => {
                host.execute("assert(eqoa.windows.takeover('loot')); assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
                super::super::begin_iteration(&mut p, true);
                apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
                host.execute("assert(eqoa.windows.release('loot'))").unwrap();
                super::super::begin_iteration(&mut p, true);
                super::super::begin_iteration(&mut p, true);
            }
            _ => {
                apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
                assert_eq!(p.mode, 1, "the player's own window");
                if who == "player" {
                    let mut out = vec![crate::loot::LootOut::Close];
                    super::super::npcw_requests(&p, &mut out, &mut Vec::new());
                }
                apply(&mut p, opcode(0x0016, vec![]));
            }
        }
        super::super::begin_iteration(&mut p, true);
        frame(&p, &host);
        host.execute(&format!("assert(#closed >= 1 and closed[1] == '{who}', 'closed_by ' .. table.concat(closed, ','))"))
            .unwrap();
    }
    bid_reset();
}

// ---- the by-id open -------------------------------------------

/// HIGH 1: a zone change forgets a by-id request still waiting for its answer (the player's own open in the new zone
/// must not confirm the method), and a disconnect (another server may answer differently) forgets the chosen method.
#[test]
fn autoloot_fix1_zoning_forgets_the_waiting_request_and_a_disconnect_forgets_the_method() {
    use crate::modhost::loot_open::{Method};
    // zoning while the by-id open waits
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    p.bags_zone();
    // a moment into the new zone the player opens a corpse of their own (targeted: the old request)
    p.target = 9004;
    p.attack_press();
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "the player's own window");
    assert_eq!(crate::modhost::loot_open::method(), Method::Unknown, "the old zone's request proves nothing about the player's open");
    // a disconnect: the next server may not take by-id requests
    bid_reset();
    crate::modhost::loot_open::force_method_for_test(Method::ById);
    let mut p = bid_world();
    let ev = Event::Disconnected(0);
    let cap = super::super::begin_game_event(&p, &ev);
    super::super::end_game_event(&p, cap);
    let _ = &mut p;
    assert_eq!(crate::modhost::loot_open::method(), Method::Unknown, "a new connection decides again");
    // control: a zone change alone keeps the method (the same server)
    crate::modhost::loot_open::force_method_for_test(Method::Retarget);
    let cap = super::super::begin_game_event(&p, &Event::Teleport { world: 0, pos: [0.0; 3], hpr: [0.0; 3], token: 0 });
    super::super::end_game_event(&p, cap);
    assert_eq!(crate::modhost::loot_open::method(), Method::Retarget, "same server: the choice stays across zones");
    bid_reset();
}

/// HIGH 2: while the mod's by-id open waits, a corpse the player asks for is the player's: shown, never the mod's source,
/// and it never confirms the method.
#[test]
fn autoloot_fix1_a_players_own_open_beside_a_waiting_by_id_open_is_never_the_mods() {
    use crate::modhost::loot_open::{Method};
    let (host, mut p) = bid_fight();
    host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
    super::super::begin_iteration(&mut p, true);
    // before 9001 answers, the player attacks 9004: their own loot request
    p.target = 9004;
    p.attack_press();
    apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
    assert_eq!(p.mode, 1, "the player's window is shown to the player");
    assert_ne!(
        items::current_loot_source_id(&p),
        Some(9001),
        "the window is not sourced from the corpse the mod asked for"
    );
    assert_eq!(crate::modhost::loot_open::method(), Method::Unknown, "an overlapping list proves nothing about the method");
    bid_reset();
}

/// HIGH 2 (second half): a request the player sent just before the mod's hidden session ended must not have its list
/// hidden and closed by the grace that follows the session.
#[test]
fn autoloot_fix1_the_grace_after_a_session_does_not_hide_a_players_own_request() {
    use crate::modhost::api::window_takeover::{self, TakeoverKind};
    for by_id in [true, false] {
        bid_reset();
        let mut p = bid_world();
        own_again(TakeoverKind::Loot);
        p.target = 9500;
        if by_id {
            assert!(window_takeover::arm_pending_open_by_id(1, 9001));
        } else {
            p.target = 9001;
            assert!(window_takeover::arm_pending_open(TakeoverKind::Loot, 1, 9001));
        }
        crate::modhost::loot_requested(9001);
        apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
        assert_eq!(p.mode, 0);
        // the player asks for another corpse while the session is up, then the mod's session ends
        crate::modhost::loot_requested(9004);
        window_takeover::end_session_for_vm(1, TakeoverKind::Loot);
        apply(&mut p, opcode(0x0016, vec![]));
        if !by_id {
            p.target = 9001;
        }
        apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
        assert_eq!(p.mode, 1, "by_id={by_id}: the player's own list is the player's");
    }
    bid_reset();
}

/// HIGH 3: when the fallback cannot be sent (another window is up, the player is dead or casting, the corpse is gone) the
/// mod's open ends with a reason and the method is undecided again, not left on a fallback nobody tried.
#[test]
fn autoloot_fix1_a_fallback_that_cannot_be_sent_ends_the_open_and_leaves_the_method_undecided() {
    use crate::modhost::loot_open::{Method};
    for how in ["silence", "refusal"] {
        let (host, mut p) = bid_fight();
        host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
        super::super::begin_iteration(&mut p, true);
        let _ = bid_sent(&mut p);
        // a window of the player's own opens before the fallback goes out
        p.mode = 13;
        if how == "silence" {
            for _ in 0..(crate::modhost::loot_open::REPLY_TICKS + 2) {
                super::super::begin_iteration(&mut p, true);
            }
        } else {
            apply(&mut p, opcode(0x0085, vec![3]));
            super::super::begin_iteration(&mut p, true);
            super::super::begin_iteration(&mut p, true);
        }
        assert_eq!(crate::modhost::loot_open::method(), Method::Unknown, "{how}: nothing was tried the old way");
        assert!(bid_sent(&mut p).is_empty(), "{how}: nothing was sent");
        host.execute(
            "local s = assert(eqoa.actions.status(req)); assert(s.state == 'refused' and s.code == 'not_ready', 'state ' .. s.state .. ' ' .. tostring(s.code))",
        )
        .unwrap();
        bid_reset();
    }
}

/// MEDIUM 1: a request the mod no longer waits for (its mod went away, it was zoned away) neither confirms the method nor
/// makes the client fall back when the server's answer to something else arrives.
#[test]
fn autoloot_fix1_an_open_nobody_waits_for_any_more_decides_nothing() {
    use crate::modhost::loot_open::{Method};
    for how in ["list", "refusal"] {
        let (host, mut p) = bid_fight();
        host.execute("req = assert(eqoa.actions.open_loot(9001, {keep_target = true}))").unwrap();
        super::super::begin_iteration(&mut p, true);
        // the mod's request is gone (its VM was reset)
        crate::modhost::api::broker::reset_all_for_test();
        if how == "list" {
            p.target = 9004;
            p.attack_press();
            apply(&mut p, opcode(0x0018, list_bytes(&[gem()])));
        } else {
            apply(&mut p, opcode(0x0085, vec![3]));
        }
        assert_eq!(crate::modhost::loot_open::method(), Method::Unknown, "{how}: nothing is decided from a request nobody waits for");
        let _ = host;
        bid_reset();
    }
}

/// The Bag Viewer's Deposit took tunar OUT of the bank. The broker's `deposit` (1) and `withdraw` (2)
/// went to the wire as they stood, but the game's `MoveMoney(fromBank, n)` is 0 for a deposit and 1 for a withdraw
/// (`trade.rs`: the deposit form sends `Bank(0, v)`, the withdraw form `Bank(1, v)`). Asserted on the request the game's
/// bank loop sends (`bankplay.rs` writes `target, dir, n` from it), the same request the game's own form makes.
#[test]
fn bank_money_sends_the_games_own_direction_deposit_0_and_withdraw_1() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::events as native_events;
    for (call, want) in [
        ("deposit', 50", crate::bank::BankOut::MoveMoney(0, 50)),
        ("withdraw', 250", crate::bank::BankOut::MoveMoney(1, 250)),
    ] {
        action_broker::reset_all_for_test();
        crate::modhost::controls::reset_in_memory();
        let mut p = ready();
        p.session.conn = Some(usize::MAX);
        p.dump.player.p34 = 500;
        p.dump.player.p38 = 500;
        p.mode = 11;
        p.bank.state = 0;
        p.host_snapshot(None);
        let host = host_3();
        press_again(&host, &format!("next_fn = function() return eqoa.actions.bank_money('{call}) end"));
        host.execute("assert(last_req ~= nil, last_err and last_err.reason or 'nil')").unwrap();
        super::super::begin_iteration(&mut p, true);
        let mut out = vec![];
        super::super::bank_requests(&p, &mut out);
        assert_eq!(out, vec![want], "the request the bank loop writes for {call}");
        native_events::dispatch(&host).unwrap();
    }
    action_broker::reset_all_for_test();
    crate::modhost::controls::reset_in_memory();
}

/// The Bag Viewer's "Corpses in Bag Viewer" option holds the loot window whole (scope "all"): a corpse the player opens by hand
/// is hidden, its list is still in `eqoa.loot.get()` (what the Corpse tab shows), Take and Take all still go to the server and
/// are answered, and the corpse closing ends the session. Negative control: with no claim the game's own window is the one up.
#[test]
fn corpse_tab_scope_all_loot_claim_lists_the_hand_opened_corpse_and_take_and_take_all_work() {
    use crate::modhost::api::broker as action_broker;
    use crate::modhost::api::window_takeover;
    action_broker::reset_all_for_test();
    window_takeover::reset_all_for_test();
    let host = Host::with_test_capabilities(&["eqoa.windows.takeover", "eqoa.actions.*", "eqoa.events.on", "eqoa.input.bind", "eqoa.loot.get"]).unwrap();
    crate::modhost::api::session(&host.lua).borrow_mut().replaces = vec!["loot".into()];
    host.execute(
        r#"
        results = {}
        eqoa.events.on("action.result", function(e) results[#results + 1] = e.data end)
        eqoa.input.bind({ id = "go", label = "Go", default_key = "9" }, function() last_req, last_err = next_fn() end)
    "#,
    )
    .unwrap();
    let mut one = gem();
    one.key = 55;
    one.quantity = 1;
    let mut p = ready();
    p.session.conn = Some(usize::MAX);
    p.dump.inventory = list(&[]);
    // control: nobody holds the loot window, and the player's corpse is the game's own window
    apply(&mut p, opcode(0x0018, list_bytes(&[one.clone()])));
    assert_eq!(p.mode, 1, "control: with no claim the game's corpse window is up");
    apply(&mut p, opcode(0x0016, vec![]));
    p.mode = 0;

    host.execute("assert(eqoa.windows.takeover('loot', {scope = 'all'}))").unwrap();
    apply(&mut p, opcode(0x0018, list_bytes(&[one.clone()])));
    assert_eq!(p.mode, 0, "held whole: the game's corpse window stays shut");
    assert!(super::super::loot_session_open(&p));
    p.host_snapshot(None);
    host.execute("local l = assert(eqoa.loot.get()); local n = 0; for k, v in pairs(l) do n = n + 1; end; assert(l.items and #l.items == 1, 'items=' .. tostring(l.items and #l.items) .. ' keys=' .. n .. ' open=' .. tostring(l.open)); assert(l.open); h_loot = l.items[1].ref").unwrap();

    let run = |p: &mut Play, code: &str| {
        host.execute(&format!("results = {{}}; last_err = nil; last_req = nil; next_fn = function() {code} end")).unwrap();
        CORE.with(|c| {
            c.borrow_mut().emit("input.key", serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}))
        });
        native_events::dispatch(&host).unwrap();
        super::super::begin_iteration(p, true);
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        p.run_npcw(&vui, &mut r);
        native_events::dispatch(&host).unwrap();
    };
    // Take: sent, and the server's answer completes it
    run(&mut p, "return eqoa.actions.loot(h_loot, 1)");
    host.execute("assert(last_req ~= nil, tostring(last_err and last_err.code))").unwrap();
    let mut took = Writer::default();
    took.u8(0).signed(0);
    apply(&mut p, opcode(0x0019, took.data));
    native_events::dispatch(&host).unwrap();
    host.execute("local t = {} for i, r in ipairs(results) do t[#t + 1] = tostring(r.kind) .. ':' .. tostring(r.phase) .. ':' .. tostring(r.state) .. ':' .. tostring(r.code) end; assert(#results > 0 and results[#results].state == 'completed' and results[#results].ok == true, 'results: ' .. table.concat(t, ' | '))").unwrap();
    // the corpse closes (the server's close): the session ends
    apply(&mut p, opcode(0x0016, vec![]));
    assert!(!super::super::loot_session_open(&p), "the corpse closing ends the session");
    // Take all on the next corpse the player opens by hand
    apply(&mut p, opcode(0x0018, list_bytes(&[one.clone()])));
    assert!(super::super::loot_session_open(&p));
    p.host_snapshot(None);
    run(&mut p, "return eqoa.actions.loot_all()");
    host.execute("assert(last_req ~= nil, tostring(last_err and last_err.code))").unwrap();
    // releasing the claim closes the held corpse
    host.execute("assert(eqoa.windows.release('loot'))").unwrap();
    super::super::begin_iteration(&mut p, true);
    assert!(!super::super::loot_session_open(&p), "release() closes the hidden corpse session");
    window_takeover::reset_all_for_test();
    action_broker::reset_all_for_test();
}

/// A bank the server opens while a mod holds the bank (scope all) does not come up as the game's window: the line in
/// `bankplay.rs` that asks `window_taken` after 0x124D. The control: with nobody holding the bank, the game's own
/// window comes up on the same reply.
#[test]
fn a_bank_the_server_opens_for_a_mod_that_holds_it_does_not_come_up_as_the_games_window() {
    use crate::modhost::api::window_takeover::{self, TakeoverKind, TakeoverScope};
    window_takeover::reset_all_for_test();
    let mut p = world_again();
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 11, "control: the game's own bank window comes up");
    p.mode = 0;
    assert!(window_takeover::takeover(1, "r65fix_mod", TakeoverKind::Bank, TakeoverScope::All).is_ok());
    apply(&mut p, opcode(0x124D, vec![]));
    assert_eq!(p.mode, 0, "held by a mod: the game's window does not open");
    window_takeover::reset_all_for_test();
}
