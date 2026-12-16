//! The optional second item quickbar's assignments on this device.

use net::dump::{ItemList, NetItem};

pub const SLOTS: usize = 4;
/// A HUD entry that resolves a local slot against the current inventory.
pub const USE: u32 = 0x0203_0001;

pub struct ItemQuickbar {
    file: String,
    /// Item template IDs survive inventory reordering and replacing a stack.
    items: [Option<i64>; SLOTS],
}

impl ItemQuickbar {
    pub fn load(character: i64, name: &str) -> Self {
        let file = crate::settings::item_quickbar_file(character, name);
        let saved = crate::settings::store_read(&file).unwrap_or_default();
        let saved = String::from_utf8_lossy(&saved);
        let mut lines = saved.lines();
        let items = std::array::from_fn(|_| lines.next().and_then(|id| id.parse().ok()));
        Self { file, items }
    }

    pub fn assign(&mut self, slot: usize, item: &NetItem, live: bool) {
        if !crate::inventory::fits_quick_slot(item, slot, live) {
            return;
        }
        let id = item.item.id;
        self.items[slot] = (self.items[slot] != Some(id)).then_some(id);
        let mut saved = String::new();
        for id in self.items {
            if let Some(id) = id {
                saved.push_str(&id.to_string());
            }
            saved.push('\n');
        }
        if let Err(error) = crate::settings::store_write(&self.file, saved.as_bytes()) {
            crate::say(&format!("Could not save item quickbar: {error}"));
        }
    }

    pub fn find(&self, slot: usize, inventory: &ItemList, live: bool) -> Option<usize> {
        let id = (*self.items.get(slot)?)?;
        inventory.items.iter().position(|item| item.item.id == id && crate::inventory::fits_quick_slot(item, slot, live))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assignments_follow_item_templates_and_are_kept_per_character() {
        crate::settings::testing::reset(false);
        crate::settings::set_account("example.test", "player");
        let item = |id, inv_index| NetItem {
            inv_index,
            item: net::dump::Item { id, p4c: 2, ..Default::default() },
            ..Default::default()
        };
        let mut quickbar = ItemQuickbar::load(42, "Adventurer");
        quickbar.assign(0, &item(8, 2), true);
        quickbar.assign(1, &item(12, 3), true);
        quickbar.assign(2, &item(8, 2), true);

        let inventory = ItemList { items: vec![item(12, 2), item(8, 7)], ..Default::default() };
        let mut reopened = ItemQuickbar::load(42, "Adventurer");
        assert_eq!(reopened.find(0, &inventory, true), Some(1));
        assert_eq!(reopened.find(1, &inventory, true), Some(0));
        assert_eq!(reopened.find(2, &inventory, true), None);
        assert_eq!(ItemQuickbar::load(43, "Other").find(0, &inventory, true), None);
        assert_eq!(reopened.find(0, &ItemList::default(), true), None);
        reopened.assign(0, &item(8, 7), true);
        assert_eq!(ItemQuickbar::load(42, "Adventurer").find(0, &inventory, true), None);
    }
}
