//! Counts on the HUD's bars (Heirloom petition 4928, Norotunes: "On our Weapon
//! loadout bar, can there be an option to display the number of ammo when a
//! ranged weapon is equipped to the loadout if it uses a consumable ammo
//! source? Would also like this feature for potions, rations, and other
//! consumables on the item bar"; the owner's yes, 2026-12-19): the client's
//! own, drawn in a slot's bottom right corner as the pack draws a stack
//! (`bags`), with Extended's Bar Counts on (the default).
//!
//! What is counted is the pack (the inventory, not the bank): an item quick
//! slot's item, every stack of its record (a stack split in two counts as
//! one), shown when the record stacks (a potion, a ration, a gem that does
//! not stack shows none); a weapon set whose main hand is a bow or a crossbow,
//! its ammunition as `HasAmmoFor` reads it (`play::has_ammo_for`): a bow's
//! arrows, items of kind 1 (`Item::p18`, the field after the wear slot) never
//! worn, a crossbow's bolts kind 2. A thrown weapon or a wand uses none and
//! shows none.

use net::dump::ItemList;

/// The ammunition kind a ranged weapon of attack type `attack_type` uses: 1
/// arrows for a bow (7), 2 bolts for a crossbow (9); None for anything else
/// (a thrown weapon or a wand, 10, uses none).
pub fn ammo_kind(attack_type: i64) -> Option<i64> {
    match attack_type {
        7 => Some(1),
        9 => Some(2),
        _ => None,
    }
}

/// The ammunition in the pack for a weapon of `attack_type`: every stack of
/// its kind, never worn; None when the weapon uses none.
pub fn ammo(inv: &ItemList, attack_type: i64) -> Option<i64> {
    let kind = ammo_kind(attack_type)?;
    Some(inv.items.iter().filter(|i| i.item.p18 == kind && i.item.wear_slot == -1).map(|i| i.quantity.max(0)).sum())
}

/// The pack's count of the item at `index` (its record's every stack, none
/// worn), when the record stacks; None for one that does not or no item.
pub fn item(inv: &ItemList, index: usize) -> Option<i64> {
    let it = inv.items.get(index)?;
    if it.item.max_stack <= 1 {
        return None;
    }
    let id = it.item.id;
    Some(inv.items.iter().filter(|i| i.item.id == id && i.equip_slot < 0).map(|i| i.quantity.max(0)).sum())
}

/// A count as the slot shows it: up to 9999 whole, then in thousands ("12k")
/// or millions ("2m"), so it fits the corner.
pub fn text(n: i64) -> String {
    match n {
        n if n < 10_000 => n.to_string(),
        n if n < 1_000_000 => format!("{}k", n / 1000),
        n => format!("{}m", n / 1_000_000),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::dump::{Item, NetItem};

    fn it(id: i64, qty: i64, max_stack: i64, p18: i64, wear_slot: i64, equip_slot: i64) -> NetItem {
        NetItem { quantity: qty, equip_slot, quick_slot: -1, item: Item { id, max_stack, p18, wear_slot, ..Item::default() }, ..NetItem::default() }
    }

    #[test]
    fn a_potion_counts_every_stack_of_its_record() {
        let inv = ItemList { items: vec![it(5, 20, 20, 0, -1, -1), it(9, 3, 20, 0, -1, -1), it(5, 7, 20, 0, -1, -1)], ..ItemList::default() };
        assert_eq!(item(&inv, 0), Some(27));
        assert_eq!(item(&inv, 2), Some(27), "either stack's slot says the same");
        assert_eq!(item(&inv, 1), Some(3));
        assert_eq!(item(&inv, 7), None, "no item");
    }

    #[test]
    fn an_item_that_does_not_stack_shows_none() {
        let inv = ItemList { items: vec![it(5, 1, 1, 0, -1, -1)], ..ItemList::default() };
        assert_eq!(item(&inv, 0), None);
    }

    #[test]
    fn a_bow_counts_arrows_and_a_crossbow_bolts_never_worn() {
        let inv = ItemList {
            items: vec![
                it(1805, 500, 1000, 1, -1, -1), // arrows
                it(1806, 25, 1000, 1, -1, -1),  // other arrows
                it(1324, 40, 1000, 2, -1, -1),  // bolts
                it(77, 1, 1, 1, 15, 3),         // a bow carrying 1 there, worn: never ammo
            ],
            ..ItemList::default()
        };
        assert_eq!(ammo(&inv, 7), Some(525));
        assert_eq!(ammo(&inv, 9), Some(40));
        assert_eq!(ammo(&inv, 10), None, "a thrown weapon uses none");
        assert_eq!(ammo(&inv, 1), None, "a melee weapon");
        assert_eq!(ammo(&ItemList::default(), 7), Some(0), "a bow and no arrows: 0");
    }

    #[test]
    fn big_counts_fit_the_corner() {
        assert_eq!(text(9999), "9999");
        assert_eq!(text(12_345), "12k");
        assert_eq!(text(2_500_000), "2m");
    }
}
