//! A disc font's texels, brightness and alpha: which there are, and letters
//! by brightness: `EQOA_ISO=<image> cargo run -p sysfont --example tones -- <file> <letters>`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let c = esf::Container::open(iso::Iso::open(std::env::var_os("EQOA_ISO").expect("EQOA_ISO")).unwrap().read(&a[1]).unwrap()).unwrap();
    let f = (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(&c, i)).unwrap();
    let mut n = std::collections::BTreeMap::new();
    for g in &f.glyphs {
        for p in g.rgba.chunks(4) {
            *n.entry([p[0], p[1], p[2], p[3]]).or_insert(0) += 1;
        }
    }
    println!("{n:?}");
    let glyphs: Vec<_> = a[2].chars().filter_map(|c| f.glyph(c as u32 as u16)).collect();
    for y in 0..f.height as usize {
        let row = |g: &&esf::font::Glyph| (0..g.width as usize).map(|x| { let p = &g.rgba[(y * g.width as usize + x) * 4..]; if p[3] == 0 { '.' } else { (b'0' + p[0] / 26) as char } }).collect::<String>();
        println!("{y:2} {}", glyphs.iter().map(row).collect::<Vec<_>>().join("  "));
    }
}
