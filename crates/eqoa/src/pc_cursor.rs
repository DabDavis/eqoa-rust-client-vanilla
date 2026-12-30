//! PC mouse pointers. Each window owns its pointer. Camera drags only
//! change visibility, so the same image returns on release or focus loss.

use winit::{event_loop::ActiveEventLoop, window::Window};

struct Art {
    key: &'static str,
    name: &'static str,
    design: Design,
}

enum Design {
    Inlay(&'static [u8]),
    MenuArrow,
}

const ART: [Art; 4] = [
    Art { key: "qeynos-crest", name: "Qeynos Crest", design: Design::Inlay(include_bytes!("cursors/qeynos-crest.map.png")) },
    Art { key: "faydark-leaf", name: "Faydark Leaf", design: Design::Inlay(include_bytes!("cursors/faydark-leaf.map.png")) },
    Art { key: "neriak-fang", name: "Neriak Fang", design: Design::Inlay(include_bytes!("cursors/neriak-fang.map.png")) },
    Art { key: "menu-arrow", name: "Menu Arrow", design: Design::MenuArrow },
];

// Each original 128-square drawing stores (material, u, v, light), not
// disc pixels. Zero material is clear. Sample the player's UI.CSF at the
// chosen texel. Use flat base colors if the sheet isn't available yet.
fn material(slot: u8) -> Option<(i32, [u8; 3])> {
    let (id, base): (u32, _) = match slot {
        1 => (0x68d6f15b, [166, 101, 47]), // copper
        2 => (0x199dbe21, [184, 154, 8]), // gold
        3 => (0xc8971345, [68, 68, 77]), // dark metal
        4 => (0x1a37e69a, [135, 135, 135]), // silver
        5 => (0x4adb729c, [111, 139, 126]), // green stone
        6 => (0x8286a12a, [146, 116, 82]), // wood
        8 => (0xa1ce9ce1, [25, 115, 41]), // green
        10 => (0x235cfe6a, [105, 18, 113]), // violet
        11 => (0x1d050f5f, [124, 27, 54]), // red
        13 => (0xdbecf591, [89, 54, 21]), // bark
        15 => (0xf3828ce0, [164, 153, 130]), // parchment
        _ => return None,
    };
    Some((id as i32, base))
}

const SIDE: usize = 128;

// Window::tick_r draws entry 89 to the left of the selected row. Read
// that same rectangle from the player's sheet, at full opacity, without
// the menu's time-based pulse. Rotate the pointer only, never the menu.
fn menu_arrow(ui: &esf::Container, vui: &vi::ui::Vui, n: u16) -> Option<Vec<u8>> {
    let tile = vui.entry(89);
    let sheet = ui.surface(vui.entry_id(&tile) as i32)?;
    let [x, y] = tile.uv0;
    let [w, h] = tile.uv1;
    if x < 0 || y < 0 || w <= 0 || h <= 0 || x.checked_add(w)? > sheet.width || y.checked_add(h)? > sheet.height {
        return None;
    }
    let image = sheet.decode(&ui.data)?;
    let n = usize::from(n);
    let mut pixels = Vec::with_capacity(n * n * 4);
    // Rotate 116.565 degrees counterclockwise so the long left edge is
    // upright. Inverse-map a 4x4 grid per pixel to keep the small diagonal
    // crisp. One pixel of dark trim separates the blue face from the sky.
    let side = (n - 2) as f32;
    for row in 0..n {
        for col in 0..n {
            let mut rgb = [0u32; 3];
            let mut alpha = 0u32;
            for k in 0..16 {
                let dx = col as f32 - 1.0 + ((k % 4) as f32 + 0.5) / 4.0;
                let dy = row as f32 - 1.0 + ((k / 4) as f32 + 0.5) / 4.0;
                let u = side - dx * 0.5 - dy;
                let edge = dy - dx * 0.75;
                if dx < -0.86 || u < -1.0 || edge < -1.07 { continue; }
                let color = if dx < 0.0 || u < 0.0 || edge < 0.0 {
                    &[9, 12, 32, 255][..]
                } else {
                    let v = side * 0.5 + dx - dy * 0.5;
                    let tx = (u * w as f32 / side) as i32;
                    let ty = (v * h as f32 / side) as i32;
                    let texel = |r: i32| {
                        let sx = x + tx.clamp(0, w - 1);
                        let sy = y + r.clamp(0, h - 1);
                        let i = (sy as usize * image.width as usize + sx as usize) * 4;
                        &image.rgba[i..i+4]
                    };
                    // The 15 px tile's stair steps can leave a gap just
                    // inside the sloping edge. Sample one row inward there.
                    let p = texel(ty);
                    if p[3] == 0 { texel(ty + (h / 2 - ty).signum()) } else { p }
                };
                let a = u32::from(color[3]);
                for k in 0..3 { rgb[k] += u32::from(color[k]) * a; }
                alpha += a;
            }
            pixels.extend(rgb.map(|c| ((c + alpha / 2) / alpha.max(1)) as u8));
            pixels.push(((alpha + 8) / 16) as u8);
        }
    }
    Some(pixels)
}

impl Art {
    fn paint(&self, ui: Option<&esf::Container>, vui: Option<&vi::ui::Vui>, n: u16) -> Option<Vec<u8>> {
        let Design::Inlay(map_bytes) = self.design else { return menu_arrow(ui?, vui?, n) };
        let mut reader = png::Decoder::new(std::io::Cursor::new(map_bytes)).read_info().ok()?;
        let mut map = vec![0; SIDE * SIDE * 4];
        let f = reader.next_frame(&mut map).ok()?;
        if (f.width, f.height, f.color_type, f.bit_depth) != (128, 128, png::ColorType::Rgba, png::BitDepth::Eight) {
            return None;
        }
        // Decode only the surfaces this design uses, once per selection.
        let surfaces: [std::cell::OnceCell<Option<esf::Image>>; 16] = Default::default();
        for p in map.as_chunks_mut::<4>().0 {
            let [slot, u, v, light] = *p;
            if slot == 0 { continue; }
            let (id, base) = material(slot)?;
            let tex = surfaces.get(slot as usize)?.get_or_init(|| {
                let c = ui?;
                let s = c.surface(id)?;
                if (s.width, s.height) != (64, 64) { return None; }
                s.decode(&c.data)
            });
            let i = 4 * (v as usize * 64 + u as usize);
            let color = tex.as_ref().and_then(|t| t.rgba.get(i..i+3)).unwrap_or(&base);
            // 128 leaves the texel unchanged. Shade toward black or white.
            let l = light as u16;
            for (dst, &channel) in p.iter_mut().zip(color) {
                let c = channel as u16;
                *dst = if l <= 128 { (c * l + 64) / 128 } else { c + ((255 - c) * (l - 128) + 63) / 127 } as u8;
            }
            p[3] = 255;
        }
        Some(shrink(&map, n as usize))
    }
}

// Area average with coverage. Invisible pixels never darken the metal edge.
// Measure overlap in 1/n of a source pixel so 40 and 48 stay sharp too.
fn shrink(map: &[u8], n: usize) -> Vec<u8> {
    let mut out = vec![0; 4 * n * n];
    let cover = |i: usize| {
        let (a, b) = (SIDE * i, SIDE * (i + 1));
        (a / n..b.div_ceil(n)).map(move |j| (j, b.min((j+1)*n) - a.max(j*n)))
    };
    for (i, dst) in out.chunks_exact_mut(4).enumerate() {
        let mut sum = [0; 3];
        let mut weight = 0;
        for (y, h) in cover(i / n) {
            for (x, w) in cover(i % n) {
                let j = (y * SIDE + x) * 4;
                if map[j+3] == 0 { continue; }
                weight += w * h;
                for k in 0..3 { sum[k] += map[j+k] as usize * w * h; }
            }
        }
        if weight > 0 {
            for k in 0..3 { dst[k] = ((sum[k] + weight/2) / weight) as u8; }
            dst[3] = ((weight * 255 + SIDE*SIDE/2) / (SIDE*SIDE)) as u8;
        }
    }
    if n < 32 {
        // Keep the rim and the jewel distinct when a pixel covers several
        // materials. Fade the contrast boost out at the original 32 px.
        let gain = (32 - n) as i32;
        for p in out.chunks_exact_mut(4).filter(|p| p[3] != 0) {
            for c in &mut p[..3] {
                let v = *c as i32;
                *c = (v + (v - 96) * gain / 38).clamp(0, 255) as u8;
            }
            p[3] = (p[3] as i32 + (255 - p[3] as i32) * gain / 62) as u8;
        }
        // The corner is a dark outline. Light the opaque pixel just inside it.
        for c in &mut out[4 * (n + 1)..][..3] { *c = (*c).max(225); }
    }
    out
}

// Size and hotspot in image pixels. Aim at the first solid pixel on the tip.
const SIZES: [(u16, u16); 8] = [(16, 1), (20, 1), (24, 1), (28, 1), (32, 1), (40, 1), (48, 2), (64, 2)];
const DEFAULT_SIZE: u8 = 1; // 20 px

// One row per pointer in Extended > HUD > Mouse, in ART order.
pub const SYSTEM: i32 = 651;
pub const CREST: i32 = 652;
pub const LEAF: i32 = 653;
pub const FANG: i32 = 654;
pub const ARROW: i32 = 655;

pub const fn label(item: i32) -> &'static str {
    if item == SYSTEM { "System" } else { ART[(item - SYSTEM - 1) as usize].name }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    style: u8, // zero is System, then the entries in ART
    size: u8,
}

impl Default for Choice {
    fn default() -> Self { Self { style: 0, size: DEFAULT_SIZE } }
}

impl Choice {
    pub fn is_system(self) -> bool { self.style == 0 }
    pub fn row(self) -> i32 { SYSTEM + i32::from(self.style) }
    #[cfg(test)]
    pub fn name(self) -> &'static str { label(self.row()) }
    pub fn pixels(self) -> u16 { SIZES[self.size as usize].0 }

    fn art(self) -> Option<&'static Art> {
        ART.get(self.style.checked_sub(1)? as usize)
    }

    pub fn select(&mut self, item: i32) {
        if (SYSTEM..=ARROW).contains(&item) { self.style = (item - SYSTEM) as u8; }
    }

    pub fn slider(self) -> (f32, Option<u16>) {
        (f32::from(self.size) / (SIZES.len() - 1) as f32, Some(self.pixels()))
    }

    pub fn step_size(&mut self, d: i32) -> bool {
        let next = (i32::from(self.size) + d.signum()).clamp(0, SIZES.len() as i32 - 1) as u8;
        let moved = next != self.size;
        self.size = next;
        moved
    }

    pub fn load_style(&mut self, key: &str) {
        self.style = ART.iter().position(|a| a.key == key).map_or(0, |i| i as u8 + 1);
    }

    pub fn load_size(&mut self, value: &str) {
        self.size = SIZES.iter().position(|&(n, _)| Some(n) == value.parse().ok()).map_or(DEFAULT_SIZE, |i| i as u8);
    }

    pub fn write(self, s: &mut String) {
        if let Some(a) = self.art() { s.push_str(&format!("mouse_cursor={}\n", a.key)); }
        if self.size != DEFAULT_SIZE { s.push_str(&format!("cursor_size={}\n", self.pixels())); }
    }

    fn frame(self, ui: Option<&esf::Container>, vui: Option<&vi::ui::Vui>) -> Option<(Vec<u8>, [u16; 2])> {
        let (n, tip) = SIZES[self.size as usize];
        let art = self.art()?;
        let hotspot = match art.design {
            Design::MenuArrow => [1, 1],
            Design::Inlay(_) => [tip, tip],
        };
        Some((art.paint(ui, vui, n)?, hotspot))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn source(self, ui: Option<&esf::Container>, vui: Option<&vi::ui::Vui>) -> Option<winit::window::CustomCursorSource> {
        let (pixels, tip) = self.frame(ui, vui)?;
        let n = self.pixels();
        winit::window::CustomCursor::from_rgba(pixels, n, n, tip[0], tip[1]).ok()
    }

    #[cfg(target_arch = "wasm32")]
    fn web_image(self, ui: Option<&esf::Container>, vui: Option<&vi::ui::Vui>) -> Option<(Vec<u8>, [u16; 2])> {
        let (pixels, tip) = self.frame(ui, vui)?;
        let n = self.pixels() as u32;
        let mut bytes = Vec::new();
        {
            let mut png = png::Encoder::new(&mut bytes, n, n);
            png.set_color(png::ColorType::Rgba);
            png.set_depth(png::BitDepth::Eight);
            let mut writer = png.write_header().ok()?;
            writer.write_image_data(&pixels).ok()?;
            writer.finish().ok()?;
        }
        Some((bytes, tip))
    }
}

/// Only allocate an OS cursor or change the canvas style on selection,
/// attachment or when the pregame first supplies the UI textures.
pub fn sync(last: &mut Option<(Choice, bool)>, window: &Window, _el: &ActiveEventLoop, lib: &esf::Library, vui: Option<&vi::ui::Vui>) {
    let c = crate::settings::client();
    let next = if c.pc_mode && !c.pc_cursor.is_system() { c.pc_cursor } else { Choice::default() };
    if *last == Some((next, true)) { return; }
    let ui = if next.is_system() { None } else { lib.file_named("UI.CSF").map(|i| lib.file(i)) };
    let needs_menu = next.art().is_some_and(|a| matches!(a.design, Design::MenuArrow));
    let key = (next, next.is_system() || (ui.is_some() && (!needs_menu || vui.is_some())));
    if *last == Some(key) { return; }
    *last = Some(key);
    #[cfg(not(target_arch = "wasm32"))]
    match next.source(ui, vui) {
        Some(source) => window.set_cursor(_el.create_custom_cursor(source)),
        None => window.set_cursor(winit::window::CursorIcon::Default),
    }
    #[cfg(target_arch = "wasm32")]
    {
        let image = next.web_image(ui, vui);
        crate::web::set_pc_cursor(window, image.as_ref().map(|(png, tip)| (png.as_slice(), *tip)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_cursor_frames_have_a_solid_point_and_clear_corners() {
        let mut c = Choice::default();
        assert!(c.frame(None, None).is_none());
        assert_eq!(c.pixels(), 20);
        for (i, a) in ART.iter().enumerate() {
            c.select(SYSTEM + 1 + i as i32);
            assert_eq!(c.name(), a.name);
            if matches!(a.design, Design::MenuArrow) {
                assert!(c.frame(None, None).is_none(), "use System until the menu loads");
                continue;
            }
            for (n, tip) in SIZES {
                c.load_size(&n.to_string());
                let (buf, point) = c.frame(None, None).unwrap();
                assert_eq!((c.pixels(), point), (n, [tip, tip]));
                #[cfg(not(target_arch = "wasm32"))]
                assert!(c.source(None, None).is_some());
                let alpha = |x: u16, y: u16| buf[4 * usize::from(y * n + x) + 3];
                assert!(alpha(tip, tip) >= 210);
                assert_eq!((alpha(n - 1, 0), alpha(0, n - 1)), (0, 0));
            }
        }
        c.select(SYSTEM);
        c.load_size("20");
        assert_eq!(c, Choice::default());
    }

    #[test]
    #[ignore = "manual real-disc offline check of the HUD materials"]
    fn pc_cursor_reads_the_players_ui() {
        let mut disc = iso::Iso::open(std::env::var("EQOA_ISO").unwrap()).unwrap();
        let ui = esf::Container::open(disc.read("UI.CSF").unwrap()).unwrap();
        for (id, _) in (1..16).filter_map(material) {
            let s = ui.surface(id).unwrap();
            assert_eq!((s.width, s.height), (64, 64));
            assert!(s.decode(&ui.data).is_some());
        }
        let path = std::path::PathBuf::from(std::env::var("EQOA_ISO").unwrap());
        let support = crate::modules::load_now(crate::modules::Module::Support, &path).unwrap();
        let textures = vi::strtab::StringTable::parse(&disc.read("TEXTURES.TXT").unwrap()).unwrap();
        let vui = vi::ui::Vui::new(Default::default(), textures, vi::ui::read_atlas(&support).unwrap());
        let mut c = Choice::default();
        for art in &ART {
            c.load_style(art.key);
            for (n, tip) in SIZES {
                c.load_size(&n.to_string());
                let (pixels, point) = c.frame(Some(&ui), Some(&vui)).unwrap();
                if matches!(art.design, Design::MenuArrow) {
                    assert_eq!(point, [1, 1]);
                    let at = |x: u16, y: u16| &pixels[4 * usize::from(y*n+x)..][..4];
                    assert!(at(1, 1)[3] >= 210);
                    assert!(at(2, n * 3 / 4)[3] >= 210, "upright left edge");
                    assert_eq!(at(n * 3 / 4, n / 4)[3], 0, "clear above the diagonal");
                    assert_eq!(at(n - 1, n / 2)[3], 0, "no right-facing tip");
                    assert_eq!(at(n - 1, 0)[3], 0);
                    assert_eq!(at(n - 1, n - 1)[3], 0);
                    let middle = at(n / 2, n / 2);
                    assert!(middle[2] > middle[0] && middle[2] > middle[1]);
                    continue;
                }
                let plain = art.paint(None, None, n).unwrap();
                assert!(pixels.iter().zip(&plain).filter(|(p, q)| p != q).count() > usize::from(n));
                assert!(pixels.iter().skip(3).step_by(4).eq(plain.iter().skip(3).step_by(4)));
                assert!(pixels[4 * usize::from(tip * n + tip) + 3] >= 210);
            }
        }
    }
}
