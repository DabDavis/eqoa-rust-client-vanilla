//! Every language's letters under a line in the disc's own font, at the
//! game's size and three times it: `EQOA_ISO=<image> cargo run -p sysfont
//! --example faces -- <out.png> [ARIAL.CSF]`. White is the disc's glyph, yellow a made one.
use esf::font::Font;

fn disc() -> Font {
    let path = std::env::var_os("EQOA_ISO").expect("EQOA_ISO");
    let file = std::env::args().nth(2).unwrap_or_else(|| "ARIALUI.CSF".into());
    let c = esf::Container::open(iso::Iso::open(path).unwrap().read(&file).unwrap()).unwrap();
    (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(&c, i)).unwrap()
}

const W: usize = 1360;

fn text(img: &mut [u8], f: &Font, made: &[u16], mut x: usize, y: usize, scale: usize, s: &str) {
    for c in s.encode_utf16() {
        let Some(g) = f.glyph(c).or_else(|| f.glyph('?' as u16)) else { continue };
        let gw = g.width as usize;
        let ink = if made.contains(&c) { [255.0, 226.0, 150.0] } else { [255.0f32; 3] };
        for py in 0..f.height as usize * scale {
            for px in 0..gw * scale {
                let p = &g.rgba[((py / scale) * gw + px / scale) * 4..][..4];
                let (a, l) = (p[3] as f32 / 255.0, p[0] as f32 / 255.0);
                let i = ((y + py) * W + x + px) * 3;
                if x + px < W && i + 3 <= img.len() {
                    for k in 0..3 {
                        img[i + k] = (img[i + k] as f32 * (1.0 - a) + ink[k] * l * a) as u8;
                    }
                }
            }
        }
        x += (gw + 1) * scale;
    }
}

fn main() {
    let out = std::env::args().nth(1).expect("an output file");
    let disc = disc();
    let rows = [
        ("en", "Guards say, 'Hail, brave traveler!'"),
        ("es", "\u{bf}Qui\u{e9}n vende pociones? \u{a1}A\u{f1}o!"),
        ("pt-BR", "N\u{e3}o h\u{e1} po\u{e7}\u{f5}es, irm\u{e3}o"),
        ("fr", "O\u{f9} est l'\u{153}uf ? \u{c0} bient\u{f4}t"),
        ("de", "Gr\u{fc}\u{df}e, m\u{fc}der K\u{e4}mpfer \u{201e}\u{d6}l\u{201c}"),
        ("pl", "Za\u{17c}\u{f3}\u{142}\u{107} g\u{119}\u{15b}l\u{105} ja\u{17a}\u{144} \u{141}\u{d3}D\u{179} \u{104}\u{118}"),
        ("tr", "\u{130}yi \u{15f}anslar, da\u{11f} \u{131}\u{15f}\u{131}\u{11f}\u{131} \u{11e}\u{15e}"),
        ("ru", "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{433}\u{434}\u{435} \u{449}\u{438}\u{442}? \u{401}\u{436}"),
        ("ja", "\u{8ae6}\u{3081}\u{308b}\u{306a}\u{3001}\u{9a0e}\u{58eb}\u{3088}\u{ff01} \u{525d}\u{5653}\u{586b}"),
        ("ko", "\u{c548}\u{b155}\u{d558}\u{c138}\u{c694}, \u{c804}\u{c0ac}\u{b2d8}! \u{bdc1}\u{ca4c}"),
        ("zh-CN", "\u{4f60}\u{597d}\u{ff0c}\u{9a91}\u{58eb}\u{ff01}\u{8c01}\u{5356}\u{836f}\u{6c34}\u{ff1f}\u{9b54}\u{9f99}"),
    ];
    let row = disc.height as usize * 3 + 6;
    let h = rows.len() * row + 12;
    let mut img: Vec<u8> = [24u8, 30, 58].repeat(W * h);
    for (k, (lang, s)) in rows.into_iter().enumerate() {
        let mut f = disc.clone();
        let lost = sysfont::fill(&mut f, s.chars(), lang);
        let anew = |g: &&esf::font::Glyph| disc.glyph(g.code).is_none_or(|d| d.rgba != g.rgba);
        let made: Vec<u16> = f.glyphs.iter().filter(anew).map(|g| g.code).collect();
        let y = 6 + k * row;
        text(&mut img, &f, &[], 6, y + 20, 1, lang);
        text(&mut img, &f, &made, 66, y, 3, s);
        // the disc's line over it, at the game's size
        text(&mut img, &disc, &[], 1070, y + 8, 1, "Guards say, 'Hail, brave traveler!'");
        text(&mut img, &f, &made, 1070, y + 32, 1, s);
        println!("{lang}: made {} not found {lost:?}", made.len());
    }
    let file = std::fs::File::create(out).unwrap();
    let mut e = png::Encoder::new(file, W as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&img).unwrap();
}
