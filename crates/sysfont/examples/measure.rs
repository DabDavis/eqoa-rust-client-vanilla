//! What the disc's font holds: `EQOA_ISO=<image> cargo run -p sysfont --example measure`.
use std::collections::BTreeMap;

fn main() {
    let path = std::env::var_os("EQOA_ISO").expect("EQOA_ISO");
    for file in ["ARIALUI.CSF", "ARIAL.CSF"] {
        let c = esf::Container::open(iso::Iso::open(&path).unwrap().read(file).unwrap()).unwrap();
        for i in (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000) {
            let f = esf::font::read(&c, i).unwrap();
            println!("== {file} id {:#x} height {} glyphs {}", f.id, f.height, f.glyphs.len());
            let codes: Vec<u16> = f.glyphs.iter().map(|g| g.code).collect();
            println!("codes {codes:x?}");
            let mut px = BTreeMap::new();
            for p in f.glyphs.iter().flat_map(|g| g.rgba.chunks(4)) {
                *px.entry([p[0], p[1], p[2], p[3]]).or_insert(0) += 1;
            }
            println!("pixels {px:?}");
            for (name, set) in [("es", "ÁÉÍÑÓÚÜáéíñóúü¿¡«»ªº"), ("pt", "ÀÁÂÃÇÉÊÍÓÔÕÚàáâãçéêíóôõú"), ("fr", "ÀÂÆÇÈÉÊËÎÏÔŒÙÛÜŸàâæçèéêëîïôœùûüÿ«»"), ("de", "ÄÖÜẞäöüß„“‚‘"), ("pl", "ĄĆĘŁŃÓŚŹŻąćęłńóśźż"), ("tr", "ÇĞİÖŞÜçğıöşüÂÎÛâîû"), ("ru", "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдеёжзийклмнопрстуфхцчшщъыьэюя"), ("punctuation", "’‘“”–—…•€·×°™©₺№「」、。・～！？：；（），《》【】")] {
                let lacks: String = set.chars().filter(|&c| f.glyph(c as u32 as u16).is_none()).collect();
                println!("{name}: lacks {lacks:?}");
            }
            for (name, a, b) in [("Latin-1", 0xa1, 0xff), ("Latin Extended", 0x100, 0x24f), ("Greek", 0x370, 0x3ff), ("Cyrillic", 0x400, 0x4ff), ("kana", 0x3041, 0x30fe), ("Han", 0x4e00, 0x9fff), ("Hangul", 0xac00, 0xd7a3), ("full width", 0xff01, 0xffe6)] {
                let n = f.glyphs.iter().filter(|g| (a..=b).contains(&(g.code as u32))).count();
                println!("{name}: {n} of {}", b - a + 1);
            }
            for ch in "HxgÉil.漢Äç|".chars() {
                let Some(g) = f.glyph(ch as u32 as u16) else { continue };
                let (w, h) = (g.width as usize, f.height as usize);
                println!("{ch} width {w}");
                for y in 0..h {
                    println!("  {y:2} {}", (0..w).map(|x| match g.rgba[(y * w + x) * 4 + 3] { 0 => '.', 255 => '#', 128 => '@', _ => '+' }).collect::<String>());
                }
            }
        }
    }
}
