//! The armour trim's aura (`render::trimglow`) and a dark aura's shell
//! (`render::shell`, `PartOf::dark`), drawn on a sphere whose texture has a
//! gold band round its equator (the trim) on grey steel. A trim aura lights
//! the band and nothing far from it, in one draw call more; a dark trim
//! darkens the band; taking it away leaves the picture bit for bit as before.
//! A dark shell darkens about the silhouette against a bright background and
//! adds no light there. Needs a GPU adapter (any backend); without one it says
//! so and passes.

use render::{Draw, Renderer, TextureSource, View};

fn camera(z: f32, fovy: f32, aspect: f32) -> glam::Mat4 {
    let (near, far) = (0.1f32, 100.0f32);
    let f = 1.0 / (fovy / 2.0).tan();
    let proj = glam::Mat4::from_cols_array_2d(&[[f / aspect, 0.0, 0.0, 0.0], [0.0, f, 0.0, 0.0], [0.0, 0.0, far / (near - far), -1.0], [0.0, 0.0, near * far / (near - far), 0.0]]);
    proj * glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.0, -z))
}

/// A unit sphere at the origin, textured with `texture` (u round it, v from
/// its top to its bottom).
fn sphere(texture: i32) -> esf::Model {
    let (rings, segs) = (24u32, 32u32);
    let mut m = esf::Model::default();
    for i in 0..=rings {
        let th = std::f32::consts::PI * i as f32 / rings as f32;
        for j in 0..=segs {
            let ph = 2.0 * std::f32::consts::PI * j as f32 / segs as f32;
            let n = [th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin()];
            m.pos.push(n);
            m.normal.push(n);
            m.uv.push([j as f32 / segs as f32, i as f32 / rings as f32]);
            m.color.push([0.0, 0.0, 0.0, 1.0]);
        }
    }
    let mut idx = Vec::new();
    for i in 0..rings {
        for j in 0..segs {
            let a = i * (segs + 1) + j;
            let b = a + segs + 1;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    let layer = esf::Layer { flags: 0, texture, wrap: 0, blend: 0, color: [128, 128, 128, 255], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
    m.batches.push(esf::Batch { material: 0, layers: vec![layer], indices: idx, lod: None });
    m
}

const PLATE: i32 = 0x5151;

/// The plate's texture: grey steel with a gold band across v 0.44..0.56.
fn plate() -> esf::Image {
    let (w, h) = (64u32, 64u32);
    let mut rgba = Vec::new();
    for y in 0..h {
        for _ in 0..w {
            let gold = (28..36).contains(&y);
            rgba.extend_from_slice(&if gold { [210, 160, 50, 255] } else { [120, 124, 130, 255] });
        }
    }
    esf::Image { width: w, height: h, rgba, alpha: false }
}

/// The plate and its trim's mask, as `LibraryTextures` resolves them.
struct Plate(i32);

impl TextureSource for Plate {
    fn image(&self, id: i32) -> Option<esf::Image> {
        let p = plate();
        if id == PLATE {
            return Some(p);
        }
        (id == self.0).then(|| esf::Image { rgba: render::recolor::trim_mask(&p.rgba, p.width, p.height), ..p })
    }
}

#[test]
fn a_trim_lights_its_band_and_a_dark_aura_darkens() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    r.scroll_time = Some(1.0);
    let mask = render::recolor::recolored(PLATE, render::recolor::TRIM_MASK << 24, |_| false);
    let tex = Plate(mask);
    let body = sphere(PLATE);
    let mut m = r.upload(&device, &queue, &body, &[render::IDENTITY], &tex);
    let n = 64u32;
    let vp = camera(4.0, 0.9, 1.0);
    let view = View { eye: glam::Vec3::new(0.0, 0.0, 4.0), clear: glam::Vec3::splat(0.75), ..View::daylight(vp) };
    let shot = |r: &mut Renderer, m: &render::GpuModel| (render::capture(&device, &queue, r, n, n, &view, &[Draw::Model(m)], None), r.drawn.get().1);
    let (before, draws) = shot(&mut r, &m);
    let at = |x: u32, y: u32| ((y * n + x) * 4) as usize;
    let lum = |px: &[u8], x: u32, y: u32| {
        let i = at(x, y);
        px[i] as i32 + px[i + 1] as i32 + px[i + 2] as i32
    };
    let band = |px: &[u8]| (24..40).map(|x| lum(px, x, n / 2)).sum::<i32>();
    let pole = |px: &[u8]| (28..36).map(|x| lum(px, x, n / 2 - 15)).sum::<i32>();

    // a glowing gold trim
    let trims = [render::trimglow::TrimOf { color: [255, 190, 60], dark: false, batches: vec![(0, mask)] }];
    r.set_trims(&device, &queue, &mut m, &body, &trims, &tex);
    assert_eq!(m.trim.as_ref().map(|t| t.parts()), Some(1));
    let (lit, draws_lit) = shot(&mut r, &m);
    assert_eq!(draws_lit, draws + 1, "one draw call more");
    eprintln!("band {} -> {}, pole {} -> {}", band(&before), band(&lit), pole(&before), pole(&lit));
    assert!(band(&lit) > band(&before) + 16 * 60, "the band lit");
    assert_eq!(pole(&lit), pole(&before), "far from the trim: nothing");
    for y in 0..n {
        for x in 0..n {
            let i = at(x, y);
            assert!(lit[i] >= before[i] && lit[i + 1] >= before[i + 1], "a glow only adds, at {x},{y}");
        }
    }

    // the same in black: the band darkened
    let dark = [render::trimglow::TrimOf { color: [0, 0, 0], dark: true, batches: vec![(0, mask)] }];
    r.set_trims(&device, &queue, &mut m, &body, &dark, &tex);
    let (shadow, _) = shot(&mut r, &m);
    eprintln!("dark band {} -> {}", band(&before), band(&shadow));
    assert!(band(&shadow) < band(&before) * 6 / 10, "the band darkened");
    assert_eq!(pole(&shadow), pole(&before), "far from the trim: nothing");

    // taken away: bit for bit as before; a trim of no batch is none
    r.set_trims(&device, &queue, &mut m, &body, &[], &tex);
    assert!(m.trim.is_none());
    let (after, draws_after) = shot(&mut r, &m);
    assert_eq!(draws_after, draws);
    assert!(after == before, "no trim: bit for bit as before");
    r.set_trims(&device, &queue, &mut m, &body, &[render::trimglow::TrimOf { color: [255; 3], dark: false, batches: vec![(0, 0x7777)] }], &tex);
    assert!(m.trim.is_none(), "a mask that resolves to nothing: none");

    // a dark shell against the bright background: about the silhouette
    // darker, nowhere much lighter
    r.set_shells(&device, &mut m, &body, &[render::shell::PartOf { color: [0, 0, 0], batches: None, dark: true }]);
    let (smoke, draws_smoke) = shot(&mut r, &m);
    assert_eq!(draws_smoke, draws + 1);
    let mut darker = 0;
    for y in 0..n {
        for x in 0..n {
            let (b, s) = (lum(&before, x, y), lum(&smoke, x, y));
            assert!(s <= b + 24, "a shadow adds little light: {b} -> {s} at {x},{y}");
            darker += (s + 30 < b) as u32;
        }
    }
    eprintln!("{darker} pixels darker");
    assert!(darker > 100, "{darker} pixels darker");
}

/// The plate and its trim's mask with a texture pack in: the mask a recolour
/// of the pack's plate, four times the game's each way and empty (no trim:
/// so that which of the two is drawn shows), `derived`, its own key apart
/// from the game's; the game's own mask under the game's.
struct PackedPlate(i32);

const SCALE: u32 = 4;

fn scaled(i: &esf::Image, k: u32) -> esf::Image {
    let (w, h) = (i.width * k, i.height * k);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let at = (((y / k) * i.width + x / k) * 4) as usize;
            rgba.extend_from_slice(&i.rgba[at..at + 4]);
        }
    }
    esf::Image { width: w, height: h, rgba, alpha: i.alpha }
}

impl TextureSource for PackedPlate {
    fn image(&self, id: i32) -> Option<esf::Image> {
        self.levels(id).into_iter().next()
    }
    fn levels(&self, id: i32) -> Vec<esf::Image> {
        Plate(self.0).image(id).map(|i| if id == self.0 { esf::Image { rgba: vec![0; i.rgba.len() * (SCALE * SCALE) as usize], ..scaled(&i, SCALE) } } else { i }).into_iter().collect()
    }
    fn own_levels(&self, id: i32) -> Vec<esf::Image> {
        Plate(self.0).image(id).into_iter().collect()
    }
    fn key(&self, id: i32) -> u64 {
        id as u32 as u64 | if id == self.0 { 1 << 40 } else { 0 }
    }
    fn own_key(&self, id: i32) -> u64 {
        id as u32 as u64
    }
    fn native_size(&self, _: i32) -> Option<(u32, u32)> {
        Some((64, 64))
    }
    fn derived(&self, id: i32) -> bool {
        id == self.0
    }
}

struct OnePack;

impl render::Pack for OnePack {
    fn levels(&self, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> Option<Vec<esf::Image>> {
        None
    }
    fn replaces(&self, _: u64, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> bool {
        true
    }
    fn generation(&self) -> u64 {
        1
    }
}

/// A trim's mask made from a pack's stand-in waits for the frame's
/// allowance as a model's dyes do (`Renderer::make_deferred`): the frame
/// that gives a model its trim makes nothing of the pack's and the band
/// glows off the game's own mask; the next makes the pack's, the one after
/// binds it, and the picture is then bit for bit the one the pack's mask
/// (empty here, so the swap shows) made at once draws (the control: no `make_deferred` running, as in a
/// viewer that never calls it, made in the frame).
#[test]
fn a_trims_mask_from_a_pack_waits_for_the_frames_allowance() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    render::set_pack(Some(std::sync::Arc::new(OnePack)));
    let mask = render::recolor::recolored(PLATE, render::recolor::TRIM_MASK << 24, |_| false);
    let tex = PackedPlate(mask);
    let body = sphere(PLATE);
    let n = 64u32;
    let vp = camera(4.0, 0.9, 1.0);
    let view = View { eye: glam::Vec3::new(0.0, 0.0, 4.0), clear: glam::Vec3::splat(0.75), ..View::daylight(vp) };
    let trims = [render::trimglow::TrimOf { color: [255, 190, 60], dark: false, batches: vec![(0, mask)] }];
    let pack_mask: u64 = (64 * SCALE * 64 * SCALE * 4) as u64;
    let band = |px: &[u8]| (24..40).map(|x| ((n / 2 * n + x) * 4) as usize).map(|i| px[i] as i32 + px[i + 1] as i32 + px[i + 2] as i32).sum::<i32>();

    // the control: the pack's mask made in the frame that asks
    let mut c = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    c.scroll_time = Some(1.0);
    c.take_stand_ins(&device, &queue);
    let mut cm = c.upload(&device, &queue, &body, &[render::IDENTITY], &tex);
    let plain = render::capture(&device, &queue, &mut c, n, n, &view, &[Draw::Model(&cm)], None);
    c.set_trims(&device, &queue, &mut cm, &body, &trims, &tex);
    assert_eq!(c.stand_in_uploads().0, pack_mask, "the control: the pack's mask in the frame");
    let at_once = render::capture(&device, &queue, &mut c, n, n, &view, &[Draw::Model(&cm)], None);
    assert!(band(&at_once) < band(&plain) + 16 * 10, "the control: the pack's empty mask lights nothing");

    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    r.scroll_time = Some(1.0);
    r.take_stand_ins(&device, &queue);
    r.make_deferred(&device, &queue, &tex);
    let mut m = r.upload(&device, &queue, &body, &[render::IDENTITY], &tex);
    r.set_trims(&device, &queue, &mut m, &body, &trims, &tex);
    assert_eq!(r.stand_in_uploads().0, 0, "nothing of the pack's in the frame that asked");
    assert_eq!(m.trim.as_ref().map(|t| t.parts()), Some(1));
    let meanwhile = render::capture(&device, &queue, &mut r, n, n, &view, &[Draw::Model(&m)], None);
    assert!(band(&meanwhile) > band(&plain) + 16 * 60, "the band lit meanwhile, off the game's own mask");
    // the next frame makes it, the one after binds it
    r.take_stand_ins(&device, &queue);
    r.make_deferred(&device, &queue, &tex);
    assert_eq!(r.stand_in_uploads().0, pack_mask, "made within the next frame's allowance");
    r.take_stand_ins(&device, &queue);
    r.make_deferred(&device, &queue, &tex);
    assert_eq!(r.stand_in_uploads().0, 0, "made once");
    let after = render::capture(&device, &queue, &mut r, n, n, &view, &[Draw::Model(&m)], None);
    assert!(after == at_once, "bound: bit for bit as the pack's mask made at once");
    assert!(band(&after) < band(&meanwhile) - 16 * 60, "the pack's mask drawn now, not the game's");
    eprintln!("band: plain {}, own mask {}, pack's {}", band(&plain), band(&meanwhile), band(&after));
    render::set_pack(None);
}
