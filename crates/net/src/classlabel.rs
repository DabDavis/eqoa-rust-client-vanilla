//! go-eqoa-server's own, no retail message: a class the server has and the
//! game does not (the Totemcaller, the owner's of 2026-11-28), by its own words
//! ([`crate::session::OP_CLASS_LABELS`]). On the wire such a class passes as one
//! of the game's (the Totemcaller as the Shaman): what it wears, its icon and the
//! game's tables are that class's on every client, and nothing here changes
//! them. The server tells a client that answered its offer, by character name,
//! who reads differently and what their class's words are; the game asks
//! `classlabel` (eqoa) first wherever it shows a named character's class. A
//! server that sends no list is the game's fifteen classes as ever.

use std::collections::HashMap;
use std::rc::Rc;

/// A class's words: its id as the server keeps it (15 the Totemcaller), the
/// game's class it passes as, the class line's word and the short columns'.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Label {
    pub id: i32,
    pub wire: i32,
    pub long: String,
    pub short: String,
}

/// The list: each character's class's words, by its name as the server spells
/// it everywhere.
pub type Labels = HashMap<String, Rc<Label>>;

/// 0x7E99's body: a u8 count of classes, then each class's u8 id and u8 wire
/// class, its name and short name, a u16 count of its characters and each one's
/// name (a string is a u8 byte count and UTF-8). `None` for one cut short.
pub fn read(data: &[u8]) -> Option<Labels> {
    let mut at = 0;
    let mut bytes = |n: usize| {
        let b = data.get(at..at + n)?;
        at += n;
        Some(b)
    };
    let mut labels = Labels::new();
    let classes = bytes(1)?[0];
    for _ in 0..classes {
        let head = bytes(2)?;
        let (id, wire) = (head[0] as i32, head[1] as i32);
        let n = bytes(1)?[0] as usize;
        let long = String::from_utf8_lossy(bytes(n)?).into_owned();
        let n = bytes(1)?[0] as usize;
        let short = String::from_utf8_lossy(bytes(n)?).into_owned();
        let label = Rc::new(Label { id, wire, long, short });
        let names = u16::from_le_bytes(bytes(2)?.try_into().ok()?);
        for _ in 0..names {
            let n = bytes(1)?[0] as usize;
            labels.insert(String::from_utf8_lossy(bytes(n)?).into_owned(), label.clone());
        }
    }
    Some(labels)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The list's bytes as go-eqoa-server writes them (`encodeClassLabels`):
    /// `(id, wire, name, short, names)` a class.
    pub(crate) fn list(classes: &[(u8, u8, &str, &str, &[&str])]) -> Vec<u8> {
        let mut b = vec![classes.len() as u8];
        let s = |b: &mut Vec<u8>, t: &str| {
            b.push(t.len() as u8);
            b.extend(t.as_bytes());
        };
        for (id, wire, long, short, names) in classes {
            b.extend([*id, *wire]);
            s(&mut b, long);
            s(&mut b, short);
            b.extend((names.len() as u16).to_le_bytes());
            for n in *names {
                s(&mut b, n);
            }
        }
        b
    }

    /// The server's bytes read, each name its class's words; every cut is
    /// refused, never half read; an empty list reads empty.
    #[test]
    fn the_servers_list_reads() {
        let whole = list(&[(15, 8, "Totemcaller", "TOT", &["Totemguy", "[AFK] Totemguy"])]);
        let l = read(&whole).expect("read");
        let t = &l["Totemguy"];
        assert_eq!((t.id, t.wire, t.long.as_str(), t.short.as_str()), (15, 8, "Totemcaller", "TOT"));
        assert!(l.contains_key("[AFK] Totemguy") && !l.contains_key("totemguy"));
        for cut in 0..whole.len() {
            assert_eq!(read(&whole[..cut]), None, "cut at {cut}");
        }
        assert_eq!(read(&[0]), Some(Labels::new()));
    }
}
