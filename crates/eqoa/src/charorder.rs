//! The player's own order of their characters at character select (Heirloom
//! ticket 3622, approved by the server owner 2026-12-08: "move your characters
//! up and down in the character selection list"). The client's alone: the
//! server and a PS2 see nothing new. Character select's list is the server's
//! (go-eqoa-server's: the most recently played first) until the player moves a
//! character (Shift+Up/Down, L1/R1, or the arrows on the selected bar,
//! `pregame::client::select`); from then on that account's list on that server
//! comes in the player's order, kept in the account's own file beside its
//! options (`acct_<server>+<login>.charorder.opt`, `settings::char_order_text`),
//! a line a game server (the shard the list picked: its characters' ids are its
//! own), `<shard>=<id> <id> ...`.
//!
//! What the server sends is the truth: a character the order lacks (a new one)
//! goes after the ordered ones, in the server's order, and is kept there from
//! then on; one the server no longer lists (deleted, here or elsewhere) is not
//! shown, and a delete here takes it out of the order. Playing, deleting and
//! customising go by the character's server id (0x002A and 0x002D carry it),
//! never by its place in the list, so the order never changes who is played.
//!
//! Not in Settings Transfer's set (`settings::transfer`): a set's code can be
//! pasted into another account, whose characters' ids mean other characters.

/// The ids a list shows (a character being made, id -1, has none yet).
pub fn ids<T>(list: &[T], id: impl Fn(&T) -> i64) -> Vec<i64> {
    list.iter().map(id).filter(|&i| i != -1).collect()
}

/// `list` (the server's order) in the order `saved`: the characters `saved`
/// names first, in its order; then the others (new ones, and a character
/// being made, last of all) in the server's order. Nothing saved: the
/// server's order as it came.
pub fn arrange<T>(list: Vec<T>, saved: &[i64], id: impl Fn(&T) -> i64) -> Vec<T> {
    if saved.is_empty() {
        return list;
    }
    let rank = |t: &T| {
        let i = id(t);
        match saved.iter().position(|&s| s == i) {
            Some(p) if i != -1 => (0, p),
            _ if i == -1 => (2, 0),
            _ => (1, 0),
        }
    };
    let mut keyed: Vec<((usize, usize), usize, T)> = list.into_iter().enumerate().map(|(k, t)| (rank(&t), k, t)).collect();
    // stable: the unsaved keep the server's order among themselves
    keyed.sort_by_key(|(r, k, _)| (*r, *k));
    keyed.into_iter().map(|(_, _, t)| t).collect()
}

/// The order to keep once the list shows `shown` (its ids, in the order on
/// the screen): the places in `saved` that hold a shown character take the
/// shown ones in their new order, the ids of characters not shown now (a
/// list that came short) keep their places, and a shown one `saved` lacks
/// goes at the end. With nothing saved, the shown order itself.
pub fn merge(saved: &[i64], shown: &[i64]) -> Vec<i64> {
    let mut next = shown.iter().filter(|i| saved.contains(i));
    let mut out: Vec<i64> = saved.iter().map(|s| if shown.contains(s) { *next.next().unwrap_or(s) } else { *s }).collect();
    let mut seen = std::collections::HashSet::new();
    out.retain(|i| seen.insert(*i));
    out.extend(shown.iter().filter(|i| !saved.contains(i) && **i != -1));
    out
}

/// Where the character at `at` of `count` goes one place up (`d` -1) or down
/// (1): None at either end, or where the place is a character being made's
/// (`making`: its index, it stays last).
pub fn moved(at: usize, d: i32, count: usize, making: Option<usize>) -> Option<usize> {
    if at >= count || Some(at) == making {
        return None;
    }
    let to = at as i64 + d as i64;
    if to < 0 || to >= count as i64 || Some(to as usize) == making {
        return None;
    }
    Some(to as usize)
}

/// A shard's name as the file keeps it: one line, no `=`.
fn clean(shard: &str) -> String {
    shard.trim().chars().map(|c| if c == '=' || c.is_control() { '_' } else { c }).collect()
}

/// The order kept for `shard` in the file's `text`: None when the player has
/// never moved a character there.
pub fn parse(text: &str, shard: &str) -> Option<Vec<i64>> {
    let shard = clean(shard);
    text.lines().filter_map(|l| l.rsplit_once('=')).find(|(s, _)| s.trim() == shard).map(|(_, ids)| ids.split_whitespace().filter_map(|i| i.parse().ok()).collect())
}

/// The file's `text` with `shard`'s order `ids` in place of what it kept for
/// it (the other shards' lines as they were).
pub fn with_shard(text: &str, shard: &str, ids: &[i64]) -> String {
    let shard = clean(shard);
    let mut out: String = text.lines().filter(|l| !l.trim().is_empty() && l.rsplit_once('=').is_none_or(|(s, _)| s.trim() != shard)).map(|l| format!("{l}\n")).collect();
    out.push_str(&format!("{shard}={}\n", ids.iter().map(|i| i.to_string()).collect::<Vec<_>>().join(" ")));
    out
}

/// The order this account keeps for `shard`, if any (`settings`'s account
/// file).
pub fn saved(shard: &str) -> Option<Vec<i64>> {
    parse(&crate::settings::char_order_text(), shard)
}

/// Keeps `ids` as this account's order on `shard`: whether it was kept.
pub fn keep(shard: &str, ids: &[i64]) -> bool {
    let text = with_shard(&crate::settings::char_order_text(), shard, ids);
    crate::settings::save_char_order_text(&text)
}

/// The list `list` came from `shard`'s server: in the kept order, and a new
/// character added to the order where it now stands (the end), so it stays
/// there while the server's order moves. Nothing kept: the server's.
pub fn arrive<T>(list: Vec<T>, shard: &str, id: impl Fn(&T) -> i64 + Copy) -> Vec<T> {
    let Some(order) = saved(shard).filter(|o| !o.is_empty()) else { return list };
    let list = arrange(list, &order, id);
    let now = merge(&order, &ids(&list, id));
    if now != order {
        keep(shard, &now);
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[(i64, &'static str)]) -> Vec<&'static str> {
        list.iter().map(|c| c.1).collect()
    }

    /// The kept order puts the list in place; the control: nothing kept, the
    /// server's order as it came.
    #[test]
    fn a_kept_order_arranges_the_list() {
        let server = vec![(3, "Cid"), (1, "Ash"), (7, "Gil"), (5, "Eve")];
        assert_eq!(names(&arrange(server.clone(), &[], |c| c.0)), ["Cid", "Ash", "Gil", "Eve"], "the control: the server's");
        assert_eq!(names(&arrange(server, &[5, 7, 1, 3], |c| c.0)), ["Eve", "Gil", "Ash", "Cid"]);
    }

    /// A new character (one the order lacks) goes after the ordered ones in
    /// the server's order; a character being made (id -1) last of all; a
    /// deleted one (in the order, not in the list) is not shown.
    #[test]
    fn new_characters_go_last_and_deleted_ones_drop_out() {
        let server = vec![(9, "New2"), (-1, "Making"), (3, "Cid"), (8, "New1"), (1, "Ash")];
        let got = arrange(server, &[1, 4, 3], |c| c.0);
        assert_eq!(names(&got), ["Ash", "Cid", "New2", "New1", "Making"]);
        assert_eq!(ids(&got, |c| c.0), [1, 3, 9, 8], "a character being made has no id yet");
    }

    /// Moving keeps the order of what is shown and the places of characters
    /// a short list left out; a new one joins at the end; the control:
    /// nothing kept, the list as shown.
    #[test]
    fn merge_keeps_what_the_list_did_not_show() {
        assert_eq!(merge(&[], &[4, 2, 6]), [4, 2, 6], "the control: nothing kept");
        assert_eq!(merge(&[1, 2, 3, 4], &[1, 4, 3]), [1, 2, 4, 3], "2 not shown keeps its place");
        assert_eq!(merge(&[1, 2, 3], &[3, 2, 1, 9]), [3, 2, 1, 9], "9 is new: at the end");
        assert_eq!(merge(&[1, 2], &[2, 1, -1]), [2, 1], "a character being made is never kept");
    }

    /// Up and down stop at the ends and at a character being made.
    #[test]
    fn a_move_stops_at_the_ends() {
        assert_eq!(moved(1, -1, 4, None), Some(0));
        assert_eq!(moved(1, 1, 4, None), Some(2));
        assert_eq!(moved(0, -1, 4, None), None, "the top");
        assert_eq!(moved(3, 1, 4, None), None, "the bottom");
        assert_eq!(moved(2, 1, 4, Some(3)), None, "a character being made stays last");
        assert_eq!(moved(3, -1, 4, Some(3)), None, "and is not moved");
        assert_eq!(moved(4, -1, 4, None), None, "an empty slot");
    }

    /// The file keeps a line a shard; another shard's order is its own and
    /// stays when one is kept; the control: a shard never kept has none.
    #[test]
    fn each_shard_keeps_its_own_order() {
        let t = with_shard("", "Heirloom", &[5, 2, 9]);
        let t = with_shard(&t, "Live", &[2, 1]);
        assert_eq!(parse(&t, "Heirloom"), Some(vec![5, 2, 9]));
        assert_eq!(parse(&t, "Live"), Some(vec![2, 1]));
        assert_eq!(parse(&t, "Sandbox"), None, "the control: never kept");
        let t = with_shard(&t, "Heirloom", &[9, 5]);
        assert_eq!((parse(&t, "Heirloom"), parse(&t, "Live")), (Some(vec![9, 5]), Some(vec![2, 1])));
        assert_eq!(t.lines().count(), 2);
        // a name with '=' in it reads back as itself
        let t = with_shard(&t, "A=B", &[7]);
        assert_eq!(parse(&t, "A=B"), Some(vec![7]));
        assert_eq!(parse(&t, "Live"), Some(vec![2, 1]));
    }

    /// Kept per account and per server: one account's order is not
    /// another's, nor another server's of the same name; the control: the
    /// account that kept it reads it back.
    #[test]
    fn each_account_and_server_keeps_its_own() {
        crate::settings::testing::reset(false);
        crate::settings::set_account("example.test", "first");
        assert!(keep("Heirloom", &[3, 1, 2]));
        assert_eq!(saved("Heirloom"), Some(vec![3, 1, 2]), "the control: read back");
        crate::settings::set_account("example.test", "second");
        assert_eq!(saved("Heirloom"), None, "another account");
        crate::settings::set_account("other.test", "first");
        assert_eq!(saved("Heirloom"), None, "the same login on another server");
        crate::settings::set_account("example.test", "first");
        assert_eq!(saved("Heirloom"), Some(vec![3, 1, 2]));
    }

    /// A list arriving: in the kept order, a new character kept at the end
    /// from then on (so the server's most-recent-first order no longer moves
    /// it), a deleted one dropped from the screen; the control: nothing kept,
    /// the server's order, and nothing written.
    #[test]
    fn a_list_arrives_in_the_kept_order() {
        crate::settings::testing::reset(false);
        crate::settings::set_account("example.test", "player");
        let server = vec![(1, "Ash"), (2, "Bo"), (3, "Cid")];
        assert_eq!(names(&arrive(server.clone(), "Heirloom", |c| c.0)), ["Ash", "Bo", "Cid"], "the control");
        assert_eq!(crate::settings::char_order_text(), "", "nothing kept until a move");
        keep("Heirloom", &[3, 1, 2]);
        assert_eq!(names(&arrive(server, "Heirloom", |c| c.0)), ["Cid", "Ash", "Bo"]);
        let server = vec![(4, "Dot"), (1, "Ash"), (3, "Cid")];
        assert_eq!(names(&arrive(server, "Heirloom", |c| c.0)), ["Cid", "Ash", "Dot"], "Bo deleted, Dot new at the end");
        assert_eq!(saved("Heirloom"), Some(vec![3, 1, 2, 4]), "Dot kept at the end");
        let server = vec![(1, "Ash"), (4, "Dot"), (3, "Cid")];
        assert_eq!(names(&arrive(server, "Heirloom", |c| c.0)), ["Cid", "Ash", "Dot"], "the server's order moved, ours did not");
    }
}
