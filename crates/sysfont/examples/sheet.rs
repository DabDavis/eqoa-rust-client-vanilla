//! The disc's letters beside made ones: `EQOA_ISO=<image> cargo run -p sysfont
//! --example sheet -- <out.png>`.
use esf::font::Font;

const SCALE: usize = 3;

fn disc() -> Font {
    let path = std::env::var_os("EQOA_ISO").expect("EQOA_ISO");
    let c = esf::Container::open(iso::Iso::open(path).unwrap().read("ARIALUI.CSF").unwrap()).unwrap();
    (0..c.nodes.len()).filter(|&i| c.nodes[i].ty == 0x7000).find_map(|i| esf::font::read(&c, i)).unwrap()
}

/// `s` at (x, y) as `render::ui` lays it out; a made glyph in `tint`.
fn text(img: &mut [u8], w: usize, f: &Font, made: &[u16], mut x: usize, y: usize, scale: usize, s: &str) {
    for c in s.encode_utf16() {
        let Some(g) = f.glyph(c).or_else(|| f.glyph('?' as u16)) else { continue };
        let gw = g.width as usize;
        let ink = if made.contains(&c) { [255.0, 226.0, 150.0] } else { [255.0f32; 3] };
        for py in 0..f.height as usize * scale {
            for px in 0..gw * scale {
                let a = g.rgba[((py / scale) * gw + px / scale) * 4 + 3] as f32 / 255.0;
                let i = ((y + py) * w + x + px) * 3;
                if x + px < w && i + 3 <= img.len() {
                    for k in 0..3 {
                        img[i + k] = (img[i + k] as f32 * (1.0 - a) + ink[k] * a) as u8;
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
        ("es", "Añadir ¿Qué? Options 0123"),
        ("ru", "Настройки"),
        ("ja", "設定 キャンセル"),
        ("ko", "설정 취소 확인 캐릭터 뷁"),
        ("zh-CN", "设置 取消 确认 魔法 骑士 龙战斗"),
        ("fr", "Cœur Œuvre — „Größe“ •™"),
    ];
    let (w, line) = (1120, 24);
    let h = rows.len() * 2 * line * SCALE + 12;
    let mut img: Vec<u8> = [24u8, 30, 58].repeat(w * h);
    let mut y = 6;
    for (lang, s) in rows {
        // as the client draws it, then every letter made, none the disc's
        let mut f = disc.clone();
        let lost = sysfont::fill(&mut f, s.chars(), lang);
        let anew = |g: &&esf::font::Glyph| disc.glyph(g.code).is_none_or(|d| d.rgba != g.rgba);
        let made: Vec<u16> = f.glyphs.iter().filter(anew).map(|g| g.code).collect();
        text(&mut img, w, &f, &made, 6, y, SCALE, s);
        let mut all = disc.clone();
        all.glyphs.retain(|g| "H国 ".contains(char::from_u32(g.code as u32).unwrap()));
        let before = all.glyphs.len();
        sysfont::fill(&mut all, s.chars(), lang);
        let codes: Vec<u16> = all.glyphs[before..].iter().map(|g| g.code).collect();
        text(&mut img, w, &all, &codes, 6, y + line * SCALE, SCALE, s);
        text(&mut img, w, &f, &made, 830, y, 1, s);
        text(&mut img, w, &all, &codes, 830, y + line, 1, s);
        println!("{lang}: made {} not found {lost:?}", made.len());
        y += 2 * line * SCALE;
    }
    let file = std::fs::File::create(out).unwrap();
    let mut e = png::Encoder::new(file, w as u32, h as u32);
    e.set_color(png::ColorType::Rgb);
    e.write_header().unwrap().write_image_data(&img).unwrap();
}
