//! Glyphs as text, the disc's (made ones where it has none):
//! `EQOA_ISO=<image> cargo run -p sysfont --example glyphs -- <letters> [language] [ARIAL.CSF]`
//! (the name plates' font; ArialUI else). `+` and `-` are the grey ones.
fn main() {
    let path = std::env::var_os("EQOA_ISO").expect("EQOA_ISO");
    let file = std::env::args().nth(3).unwrap_or_else(|| "ARIALUI.CSF".into());
    let c = esf::Container::open(iso::Iso::open(path).unwrap().read(&file).unwrap()).unwrap();
    let mut f = (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(&c, i)).unwrap();
    println!("{} high, {} glyphs", f.height, f.glyphs.len());
    let s = std::env::args().nth(1).expect("letters");
    let lang = std::env::args().nth(2).unwrap_or_default();
    sysfont::fill(&mut f, s.chars(), &lang);
    let glyphs: Vec<_> = s.chars().filter_map(|c| f.glyph(c as u32 as u16)).collect();
    for y in 0..f.height as usize {
        let row = |g: &&esf::font::Glyph| (0..g.width as usize).map(|x| match g.rgba[(y * g.width as usize + x) * 4 + 3] { 0 => '.', 255 => '#', 128.. => '+', _ => '-' }).collect::<String>();
        println!("{y:2} {}", glyphs.iter().map(row).collect::<Vec<_>>().join("  "));
    }
}
