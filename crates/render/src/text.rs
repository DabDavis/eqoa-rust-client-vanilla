//! Text: a font packed into one texture, and labels drawn as screen-space
//! glyph quads the way `VIRaster::DrawCenteredString` lays them out (each
//! glyph its width, one pixel apart, centred on a projected point), in the
//! PS2's 640x448 pixels scaled to the target's height.

use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3, Vec3};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use crate::BufferInit;
use crate::ui::{Later, PAGE};

/// The PS2 frame the game lays text out on.
pub const SCREEN_H: f32 = 448.0;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
}

/// One string to draw: centred on `at` (clip space after the divide: x, y
/// in -1..1, z the depth), in `color`, at `size` of the list's scale (1:
/// the font's own height; a merc's tag under its name is smaller).
#[derive(Clone, Debug)]
pub struct Label {
    pub at: [f32; 3],
    pub color: [f32; 4],
    pub text: String,
    pub size: f32,
}

/// A place in the world where something is laid out flat, in the PS2's pixels
/// right and down from it: for a picture drawn for two eyes, each of which sees
/// it through its own camera.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    at: DVec3,
    /// A pixel to the right, and one up.
    right: DVec3,
    up: DVec3,
}

impl Stand {
    /// At `at`, square to `from`, its right level (`side` where `at` is right
    /// above or below), a pixel `pixel` of its distance.
    pub fn before(at: Vec3, from: DVec3, side: DVec3, pixel: f64) -> Stand {
        let at = at.as_dvec3();
        let ahead = at - from;
        let size = ahead.length() * pixel;
        let ahead = ahead.normalize_or(DVec3::NEG_Z);
        let level = ahead.cross(DVec3::Y);
        let right = if level.length_squared() > 1e-6 { level.normalize() } else { side };
        Stand { at, right: right * size, up: right.cross(ahead) * size }
    }

    /// Its pixel `px` through `to_clip`, in normalised device coordinates (y
    /// up); None behind the camera.
    pub fn seen(&self, to_clip: &DMat4, px: [f32; 2]) -> Option<[f32; 2]> {
        let c = *to_clip * (self.at + self.right * px[0] as f64 - self.up * px[1] as f64).extend(1.0);
        (c.w > 0.05).then(|| [(c.x / c.w) as f32, (c.y / c.w) as f32])
    }

    /// The depth of the place itself, which all of it is drawn at.
    fn depth(&self, to_clip: &DMat4) -> f32 {
        let c = *to_clip * self.at.extend(1.0);
        (c.z / c.w) as f32
    }
}

struct Glyph {
    width: u32,
    uv: [f32; 4],
}

pub struct Text {
    /// The glyphs' quads under the options' Text (`ui::TextFilter`), Sharp
    /// and Smooth, both through the filtering sampler (`bg`).
    sharp: wgpu::RenderPipeline,
    smooth: wgpu::RenderPipeline,
    /// `sharp` and `smooth` into a layer of its own (`ui::covering`), made
    /// when first drawn there.
    cover: std::sync::OnceLock<[wgpu::RenderPipeline; 2]>,
    layout: wgpu::BindGroupLayout,
    /// The target's format and its depth's.
    formats: [wgpu::TextureFormat; 2],
    bg: wgpu::BindGroup,
    glyphs: HashMap<u16, Glyph>,
    height: u32,
    /// The screen's text (the chat, the target's name), drawn over the
    /// whole frame (`Renderer::draw_text`).
    pub labels: Vec<Label>,
    /// The name plates, drawn in the scene where `VIScene::Render` draws
    /// them (`VINameSprite::RasterDeferred`): after the world, before the
    /// particles, the lightning, the trails and the weather
    /// (`Renderer::draw_plates`).
    pub plates: Vec<Label>,
    /// The plates' size against the game's (1: the PS2's 448 lines to the
    /// target's height, as every label), one for all of them: the zoom's
    /// (the client's `lod::plate_scale`).
    pub plate_scale: f32,
    /// The name plates of a frame drawn for two eyes (`plates` then has none),
    /// each `at` its pixels right and down from where it stands and at its
    /// whole `size`, and the eye they are drawn through (`draw_plates`).
    pub standing: Vec<(Stand, Label)>,
    pub through: DMat4,
    /// A texel of the atlas in uv, across and down: each glyph's quad is
    /// drawn a texel wider all round, onto its clear ring (`ui::pack`).
    texel: [f32; 2],
    /// The frames' vertex buffers, destroyed a few frames on (`Retire`).
    retire: crate::Retire,
    /// Letters the font lacks, on pages of their own, once the client asks
    /// for them (`ask_letters`): only in a language. None: one the font lacks
    /// is left out, as it always was.
    later: Option<Later>,
    /// Those pages, `Later`'s textures by their place here.
    pages: Vec<(wgpu::Texture, wgpu::BindGroup)>,
    sampler: wgpu::Sampler,
    serial: u64,
}

/// Glyphs' quads; and how far each run of them on one picture goes (its page,
/// none the font's atlas), in the order they are drawn in.
#[derive(Default)]
struct Quads {
    v: Vec<Vertex>,
    runs: Vec<(Option<usize>, u32)>,
}

/// An RGBA8 picture to put glyphs on.
fn sheet(device: &wgpu::Device, w: u32, h: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("font"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: crate::TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn bind(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, sampler: &wgpu::Sampler, tex: &wgpu::Texture) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("font"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&tex.create_view(&Default::default())) },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// The labels' pipelines, Sharp and Smooth, over the frame or (`cover`) into a
/// layer of its own.
fn pipelines(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, [format, depth]: [wgpu::TextureFormat; 2], cover: bool) -> [wgpu::RenderPipeline; 2] {
    let shader = device.create_shader_module(wgpu::include_wgsl!("text.wgsl"));
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("text"), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
    let make = |entry: &str| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("text"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x4],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[Some(match cover {
                    false => wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR },
                    true => crate::flat_target(format, 3, true),
                })],
            }),
            multiview_mask: None,
            cache: crate::pipecache::of(device).as_ref(),
        })
    };
    ["fs_sharp", "fs_smooth"].map(make)
}

impl Text {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, depth: wgpu::TextureFormat, font: &esf::font::Font) -> Self {
        // Pack the glyphs into rows of a 512-wide atlas, each with a clear
        // texel round it (`ui::pack`).
        let w = 512u32;
        let (atlas, ah, packed) = crate::ui::pack(font, w);
        let texel = [1.0 / w as f32, 1.0 / ah as f32];
        let glyphs: HashMap<u16, Glyph> = packed.into_iter().map(|(c, (width, uv))| (c, Glyph { width, uv })).collect();
        let size = wgpu::Extent3d { width: w, height: ah, depth_or_array_layers: 1 };
        let tex = sheet(device, w, ah);
        queue.write_texture(tex.as_image_copy(), &atlas, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(ah) }, size);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("font"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let bg = bind(device, &layout, &sampler, &tex);
        let formats = [format, depth];
        let [sharp, smooth] = pipelines(device, &layout, formats, false);
        Text { sharp, smooth, cover: Default::default(), formats, bg, glyphs, height: font.height, labels: Vec::new(), plates: Vec::new(), plate_scale: 1.0, standing: Vec::new(), through: DMat4::IDENTITY, texel, retire: Default::default(), later: None, pages: Vec::new(), layout, sampler, serial: crate::ui::LAYERS.fetch_add(1, Ordering::Relaxed) }
    }

    /// `GetStringWidth`, in PS2 pixels.
    pub fn width(&self, s: &str) -> u32 {
        s.chars().filter_map(|c| self.find(c)).map(|g| g.1 + 1).sum()
    }

    /// A character's page (none: the font's own atlas), width and rectangle.
    fn find(&self, c: char) -> Option<(Option<usize>, u32, [f32; 4])> {
        match self.glyphs.get(&(c as u16)) {
            Some(g) => Some((None, g.width, g.uv)),
            None => self.later.as_ref()?.get(c as u16).map(|(page, width, uv)| (Some(page), width, uv)),
        }
    }

    /// This text's own number among the layers (`ui::Ui::serial`).
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// From now on `ready` notes the letters the font lacks (`wanted`), for
    /// the client to add (`add_letters`).
    pub fn ask_letters(&mut self) {
        self.later.get_or_insert_default();
    }

    /// Whether every letter of `s` is here to be drawn; those that are not are
    /// noted as wanted. For good not, where no font on the device has one.
    pub fn ready(&self, s: &str) -> bool {
        let mut all = true;
        for c in s.chars().filter(|&c| self.find(c).is_none()) {
            all = false;
            if let (Some(l), Ok(code)) = (&self.later, u16::try_from(c as u32)) {
                l.want(code);
            }
        }
        all
    }

    /// The letters `ready` met since the last call that are not here.
    pub fn wanted(&self) -> Vec<u16> {
        self.later.as_ref().map(Later::wanted).unwrap_or_default()
    }

    /// No font on the device has these: not asked for again.
    pub fn no_letters(&mut self, codes: impl IntoIterator<Item = u16>) {
        if let Some(l) = &mut self.later {
            l.no_letters(codes);
        }
    }

    /// Letters the font lacks, its height tall, onto the pages.
    pub fn add_letters(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, letters: &[esf::font::Glyph]) {
        let Some(l) = &mut self.later else { return };
        for g in letters {
            let pages = &mut self.pages;
            let new = || {
                let tex = sheet(device, PAGE, PAGE);
                let bg = bind(device, &self.layout, &self.sampler, &tex);
                pages.push((tex, bg));
                pages.len() - 1
            };
            if let Some((page, at, size, ringed)) = l.place(g, self.height, new) {
                let to = wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: at[0], y: at[1], z: 0 }, ..self.pages[page].0.as_image_copy() };
                let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: Some(size[1]) };
                queue.write_texture(to, &ringed, layout, wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 });
            }
        }
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// `labels`' quads for a target `size` (pixels), at `scale` of the
    /// game's size.
    fn quads(&self, labels: &[Label], size: (u32, u32), scale: f32) -> Quads {
        let (tw, th) = (size.0 as f32, size.1 as f32);
        let k = th / SCREEN_H * scale;
        let mut out = Quads::default();
        for l in labels {
            // The centre in target pixels.
            let cx = (l.at[0] * 0.5 + 0.5) * tw;
            let cy = (-l.at[1] * 0.5 + 0.5) * th;
            self.lay(l, [cx, cy], k * l.size, |px, py| Some([px / tw * 2.0 - 1.0, 1.0 - py / th * 2.0, l.at[2]]), &mut out);
        }
        out
    }

    /// `standing`'s quads through `through`.
    fn standing_quads(&self) -> Quads {
        let mut out = Quads::default();
        for (stand, l) in &self.standing {
            let z = stand.depth(&self.through);
            self.lay(l, [l.at[0], l.at[1]], l.size, |px, py| stand.seen(&self.through, [px, py]).map(|[x, y]| [x, y, z]), &mut out);
        }
        out
    }

    /// `l`'s glyphs centred on (cx, cy), `k` to a pixel of the font's, each
    /// corner where `place` puts it; a glyph with one it does not is left out.
    fn lay(&self, l: &Label, [cx, cy]: [f32; 2], k: f32, place: impl Fn(f32, f32) -> Option<[f32; 3]>, out: &mut Quads) {
        // the string's left edge
        let mut x = cx - (self.width(&l.text) / 2) as f32 * k;
        let y = cy - (self.height / 2) as f32 * k;
        for ch in l.text.chars() {
            let Some((page, width, uv)) = self.find(ch) else { continue };
            let x1 = x + width as f32 * k;
            let y1 = y + self.height as f32 * k;
            let v = |p: [f32; 3], u: f32, w: f32| Vertex { pos: p, uv: [u, w], color: l.color };
            // a texel wider all round, onto the glyph's clear ring: the
            // Sharp and Smooth mixes at its edges reach past them, and
            // drawn only to them an edge column lost that light (`ui`'s
            // `ringed`); the advance stays the game's
            let (tu, tv) = if page.is_none() { (self.texel[0], self.texel[1]) } else { (1.0 / PAGE as f32, 1.0 / PAGE as f32) };
            if let (Some(a), Some(b), Some(c), Some(d)) = (place(x - k, y - k), place(x1 + k, y - k), place(x1 + k, y1 + k), place(x - k, y1 + k)) {
                let (a, b, c, d) = (
                    v(a, uv[0] - tu, uv[1] - tv),
                    v(b, uv[2] + tu, uv[1] - tv),
                    v(c, uv[2] + tu, uv[3] + tv),
                    v(d, uv[0] - tu, uv[3] + tv),
                );
                out.v.extend([a, b, c, a, c, d]);
                match out.runs.last_mut().filter(|r| r.0 == page) {
                    Some(r) => r.1 = out.v.len() as u32,
                    None => out.runs.push((page, out.v.len() as u32)),
                }
            }
            x = x1 + k;
        }
    }

    /// Draws the labels into `pass`.
    pub fn draw<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, size: (u32, u32)) {
        self.draw_list(device, pass, &self.labels, size, 1.0);
    }

    /// Draws the name plates into `pass`, at `plate_scale`, and the `standing`.
    pub fn draw_plates<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, size: (u32, u32)) {
        self.draw_list(device, pass, &self.plates, size, self.plate_scale);
        self.draw_quads(device, pass, self.standing_quads());
    }

    fn draw_list<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, labels: &[Label], size: (u32, u32), scale: f32) {
        self.draw_quads(device, pass, self.quads(labels, size, scale));
    }

    fn draw_quads<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, Quads { v, runs }: Quads) {
        if v.is_empty() {
            return;
        }
        let buf = device.buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("text"), contents: bytemuck::cast_slice(&v), usage: wgpu::BufferUsages::VERTEX });
        let [sharp, smooth] = match crate::ui::is_covering() {
            false => [&self.sharp, &self.smooth],
            true => self.cover.get_or_init(|| pipelines(device, &self.layout, self.formats, true)).each_ref(),
        };
        pass.set_pipeline(match crate::ui::text_filter() {
            crate::ui::TextFilter::Sharp => sharp,
            crate::ui::TextFilter::Smooth => smooth,
        });
        pass.set_vertex_buffer(0, buf.slice(..));
        let mut from = 0;
        for (page, to) in runs {
            pass.set_bind_group(0, page.map_or(&self.bg, |p| &self.pages[p].1), &[]);
            pass.draw(from..to, 0..1);
            from = to;
        }
        self.retire.keep(buf);
    }
}
