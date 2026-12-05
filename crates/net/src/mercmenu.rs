//! Negotiated, server-authoritative mercenary overview and build settings.
use crate::stream::{Reader, Writer};

pub const OFFER: u16 = 0x7EFD;
pub const ASK: u16 = 0x7EFE;
pub const STATE: u16 = 0x7EFF;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub id: u8,
    pub page: u8,
    pub text: bool,
    pub label: String,
    pub value: String,
    pub options: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    pub slot: u8,
    pub hired: u8,
    pub present: bool,
    pub generation: u64,
    pub entity: u32,
    pub name: String,
    pub class: String,
    pub race: String,
    pub status: String,
    pub level: u8,
    pub fields: Vec<Field>,
}

fn string(r: &mut Reader) -> String {
    let n = r.u8() as usize;
    String::from_utf8_lossy(r.bytes(n)).into_owned()
}

fn put_string(w: &mut Writer, value: &str) {
    // Text inputs are bounded before sending. Never cut a UTF-8 character.
    let mut n = value.len().min(255);
    while !value.is_char_boundary(n) { n -= 1; }
    w.u8(n as u8).bytes(&value.as_bytes()[..n]);
}

impl Menu {
    pub fn read(data: &[u8]) -> Option<Self> {
        let mut r = Reader::new(data);
        if r.u8() != 1 { return None; }
        let mut menu = Menu { slot: r.u8(), hired: r.u8(), present: r.u8() == 1, ..Default::default() };
        if !(1..=3).contains(&menu.slot) || menu.hired > 3 { return None; }
        if menu.present {
            menu.generation = r.u64();
            menu.entity = r.u32();
            menu.name = string(&mut r);
            menu.class = string(&mut r);
            menu.race = string(&mut r);
            menu.status = string(&mut r);
            menu.level = r.u8();
            let count = r.u8();
            for _ in 0..count {
                let (id, page, kind) = (r.u8(), r.u8(), r.u8());
                if page > 1 || kind > 1 || menu.fields.iter().any(|f: &Field| f.id == id) { return None; }
                let mut field = Field { id, page, text: kind == 1, label: string(&mut r), value: string(&mut r), options: Vec::new() };
                for _ in 0..r.u8() { field.options.push(string(&mut r)); }
                menu.fields.push(field);
                if r.error { return None; }
            }
        }
        (!r.error && r.pos == data.len()).then_some(menu)
    }

    pub fn set(&self, field: u8, value: &str) -> Vec<u8> {
        let mut w = Writer::op(ASK);
        w.u8(self.slot).u8(1).u32(self.generation as u32).u32((self.generation >> 32) as u32);
        put_string(&mut w, &self.name);
        w.u8(field);
        put_string(&mut w, value);
        w.data
    }
}

pub fn read_slot(slot: u8) -> Vec<u8> {
    let mut w = Writer::op(ASK);
    w.u8(slot).u8(0);
    w.data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_rejects_truncation_and_keeps_hire_identity() {
        let mut w = Writer::default();
        w.u8(1).u8(2).u8(3).u8(1).u32(12).u32(34).u32(56);
        for s in ["Mira", "Cleric", "Human", "Active"] { put_string(&mut w, s); }
        w.u8(60).u8(1).u8(3).u8(0).u8(0);
        for s in ["Mode", "Defensive"] { put_string(&mut w, s); }
        w.u8(2);
        for s in ["Defensive", "Offensive"] { put_string(&mut w, s); }
        let m = Menu::read(&w.data).unwrap();
        assert_eq!((m.slot, m.entity, m.name.as_str(), m.fields[0].options.len()), (2, 56, "Mira", 2));
        for at in 0..w.data.len() { assert!(Menu::read(&w.data[..at]).is_none(), "cut at {at}"); }
        let ask = m.set(3, "Offensive");
        assert_eq!(&ask[..12], &[0xFE, 0x7E, 2, 1, 12, 0, 0, 0, 34, 0, 0, 0]);
        assert_eq!(Menu::read(&[1, 3, 0, 0]).unwrap().present, false);
        assert!(Menu::read(&[1, 4, 0, 0]).is_none());
    }
}
