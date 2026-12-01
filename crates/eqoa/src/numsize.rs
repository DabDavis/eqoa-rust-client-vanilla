//! Number sizes (Extended > UI > Interface Size; Heirloom petition 3807: "Can
//! we get a slider to resize DMG numbers?"; jibrish, 2026-12-01: "give them the
//! option to resize damage, healing both outbound and inbound"): the floating
//! numbers (`damage`) drawn at a percent of the game's size, a row for each of
//! damage dealt, damage taken, healing done and healing taken.
//!
//! Which row a number is of needs no tag: 0x00DB's attacker says whether the
//! player made it (`DamageFromSelf`; a pet's and a mercenary's reach their
//! owner as the owner's own) or not (`DamageFromOther`, over the player), and
//! its sign whether it is a heal (above zero). What the player does to itself
//! is its own. So it works on any server and asks nothing of one. 100, the
//! default, is the game's size, every quad where it was.

/// The rows, in the page's order, and each one's key in `client.opt`.
pub const ROWS: usize = 4;
pub const LABELS: [&str; ROWS] = ["Damage Dealt %", "Damage Taken %", "Healing Done %", "Healing Taken %"];
pub const KEYS: [&str; ROWS] = ["dealt", "taken", "healing_done", "healing_taken"];

/// The rows' Extended items (370, not the next free: sibling lanes take the
/// next ones).
pub const ITEMS: [i32; ROWS] = [370, 371, 372, 373];

/// A size's least, most and step, and the game's own, in percent.
pub const MIN: u8 = 50;
pub const MAX: u8 = 200;
pub const STEP: u8 = 10;
pub const GAME: u8 = 100;

/// The row of an Extended item, none for another's.
pub fn row_of_item(item: i32) -> Option<usize> {
    ITEMS.iter().position(|&i| i == item)
}

/// The row of a number of `amount` (0x00DB's: above zero a heal) the player
/// made (`own`) or another did.
pub fn row(amount: i32, own: bool) -> usize {
    match (amount > 0, own) {
        (false, true) => 0,
        (false, false) => 1,
        (true, true) => 2,
        (true, false) => 3,
    }
}

/// How much larger than the game's such a number is drawn with the rows
/// `sizes`.
pub fn scale(amount: i32, own: bool, sizes: &[u8; ROWS]) -> f32 {
    sizes[row(amount, own)].clamp(MIN, MAX) as f32 / GAME as f32
}

/// The size a `client.opt` value says, none for one the slider cannot show.
pub fn from_key(v: &str) -> Option<u8> {
    v.parse().ok().filter(|n| (MIN..=MAX).contains(n) && n % STEP == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dealt, taken, done and taken are told apart by the sign and by who
    /// made it, each its own size; a size past the slider's ends is its end.
    #[test]
    fn each_number_is_its_rows_size() {
        let sizes = [50, 80, 150, 200];
        assert_eq!(scale(-40, true, &sizes), 0.5, "dealt");
        assert_eq!(scale(-40, false, &sizes), 0.8, "taken");
        assert_eq!(scale(40, true, &sizes), 1.5, "healing done");
        assert_eq!(scale(40, false, &sizes), 2.0, "healing taken");
        assert_eq!((row(0, true), row(0, false)), (0, 1), "a hit for nothing is a hit");
        assert_eq!([scale(-1, true, &[GAME; ROWS]), scale(1, false, &[GAME; ROWS])], [1.0; 2], "100: the game's, exactly");
        assert_eq!((scale(-1, true, &[0; ROWS]), scale(-1, true, &[255; ROWS])), (0.5, 2.0));
    }

    /// The values the slider can show are read, others are not; every row has
    /// its own label, key and item.
    #[test]
    fn the_keys_and_the_items() {
        let mut v = MIN;
        loop {
            assert_eq!(from_key(&v.to_string()), Some(v));
            if v == MAX {
                break;
            }
            v += STEP;
        }
        for bad in ["40", "210", "105", "300", "-100", "", "big"] {
            assert_eq!(from_key(bad), None, "{bad:?}");
        }
        for i in 0..ROWS {
            assert_eq!(row_of_item(ITEMS[i]), Some(i));
            assert!((0..i).all(|j| LABELS[i] != LABELS[j] && KEYS[i] != KEYS[j]));
        }
        assert_eq!(row_of_item(369), None);
    }
}
