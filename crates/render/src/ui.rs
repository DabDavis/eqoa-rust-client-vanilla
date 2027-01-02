//! The 2D layer `VIRaster` draws between `Begin2D` and `End2D`: textured
//! quads in the PS2's 640x448 pixels (`Blit`, `StretchBlit`, a font's
//! glyphs, the HUD's own fans and strips), each with a blend mode and a
//! colour, drawn in the order they were made, scaled to the target. Blend
//! modes are the material layer's (0 alpha tested at 128, 1 add, 2
//! subtract, 3 alpha, 4 multiply), with the same GS arithmetic as the 3D
//! path: texture times colour, alpha as stored.
//!
//! A font is packed into one texture (`add_font`) and laid out as
//! `VIRaster::DrawString` lays it out: each glyph its width wide and the
//! font's height tall, one pixel apart.
//!
//! The frame keeps its 4:3 shape in a wider target, in the middle, and a
//! quad made under an `Anchor` other than the middle's moves out with the
//! side it belongs to: the HUD reaches the window's edges. A quad with the
//! frame that is the frame's whole width (a window's backdrop, which on a TV
//! runs off both sides) runs the target's whole width; one made under
//! `Anchor::Frame` (the start menu's and the merchant's art) stays the
//! frame's. In a target narrower than 4:3 (two windows side by side, a phone
//! held upright) the frame fills the width, in the middle of the height, and
//! the HUD's pieces keep to the target's top or bottom the same way
//! (`Vertical`).

use bytemuck::{Pod, Zeroable};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use crate::BufferInit;

pub const SCREEN_W: f32 = 640.0;
pub const SCREEN_H: f32 = 448.0;

/// A quad's clip that is the whole target (`Ui::push_whole`).
pub const WHOLE: [i32; 4] = [i32::MIN / 4, i32::MIN / 4, i32::MAX / 4, i32::MAX / 4];

/// `VIRaster::Viewport(x1, y1, x2, y2)` as the layer keeps it (`Ui::viewport`):
/// the whole screen is no viewport. A window that saves the viewport and sets
/// it back (`VIUITextScroll` round a long name) leaves the layer as it found
/// it, so a backdrop the frame's width made after it still runs the target's
/// (`widen`); kept as a viewport, every backdrop after the first long name
/// stopped at the frame's sides.
pub fn viewport_of(v: [i32; 4]) -> Option<[i32; 4]> {
    (v != [0, 0, SCREEN_W as i32 - 1, SCREEN_H as i32 - 1]).then_some(v)
}

/// Where the frame sits in a `size` target: its offset and its scale. The
/// frame keeps its 4:3 shape (a PS2 shows it on a 4:3 picture): the full
/// height, in the middle of a wider target (the decomp's native build's widescreen does the
/// same with the HUD).
fn frame(size: (u32, u32)) -> (f32, f32, f32, f32) {
    let (tw, th) = (size.0 as f32, size.1 as f32);
    let fw = (th * 4.0 / 3.0).min(tw);
    let fh = if fw < th * 4.0 / 3.0 { fw * 3.0 / 4.0 } else { th };
    ((tw - fw) / 2.0, (th - fh) / 2.0, fw / SCREEN_W, fh / SCREEN_H)
}

/// A point of a `size` target, in normalised device coordinates (y up), as
/// a point of the frame: off its sides in a wider target.
pub fn frame_from_ndc(size: (u32, u32), ndc: [f32; 2]) -> [f32; 2] {
    let (tw, th) = (size.0 as f32, size.1 as f32);
    let (ox, oy, sx, sy) = frame(size);
    [((ndc[0] + 1.0) * 0.5 * tw - ox) / sx, ((1.0 - ndc[1]) * 0.5 * th - oy) / sy]
}

/// A point of a `size` target in its own pixels (y down), as a point of the
/// frame: what is laid out against the window's edges (`Ui::push_whole`).
pub fn frame_from_window(size: (u32, u32), px: [f32; 2]) -> [f32; 2] {
    let (ox, oy, sx, sy) = frame(size);
    [(px[0] - ox) / sx, (px[1] - oy) / sy]
}

/// A point of the frame as a point of a `size` target in its own pixels (y
/// down): `frame_from_window` undone.
pub fn window_from_frame(size: (u32, u32), p: [f32; 2]) -> [f32; 2] {
    let (ox, oy, sx, sy) = frame(size);
    [ox + p[0] * sx, oy + p[1] * sy]
}

/// How far up and left every quad is drawn, in frame pixels. The GS samples
/// a frame pixel at its texel's centre (`VIRaster::Blit` puts the corners
/// half a pixel in), but in a target scaled from 640x448 some pixel centres
/// fall on a texel's edge, and the edge of a quad on one of them samples the
/// texel past it: an atlas's black line round a sprite (the title's sail
/// sailing right showed one at its stern), or the other side of a surface
/// through the repeat. A hair up and left, each pixel takes the texel its
/// frame pixel's centre would; at 640x448 nothing moves. That moves the
/// edge, not the case: at other sizes a pixel's centre falls on the moved
/// edge (1918x1078: frame x 363 less the hair, the start menu's title plate's
/// mirrored right cap), where a mirrored quad takes the uv of its far end,
/// the texel past it. So a quad also keeps to its own texels (`ui.wgsl`,
/// `Vertex::rect`).
pub const SAMPLE_BIAS: f32 = 1.0 / 32.0;

/// How the game's fonts are drawn scaled to the target: every 2D layer's
/// (the HUD, the windows, the pregame, the map) and the labels' and name
/// plates' (`text`). The game's fonts hold whole texels only (ArialUI white
/// or clear, Arial with a grey edge as well), two texels to a stroke, drawn
/// one texel to a pixel on the PS2's 640x448 and softened by the TV.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextFilter {
    /// Crisp: a texel's own colour across it, the next one's mixed in only
    /// round its edge ("sharp bilinear", `ui.wgsl`), so from two pixels a
    /// texel every texel is as wide as every other; the nearest texel alone
    /// makes some a pixel wider than the rest (at 1.5 a two-texel stroke is
    /// two, three or four pixels wide, letter by letter). Nearer one pixel a
    /// texel the mix narrows to none, the nearest texel, as at a whole scale.
    #[default]
    Sharp,
    /// Each texel blended with its neighbours across its whole width, as the
    /// GS magnifies a font's texture (`VIRFont`'s material filters its
    /// magnification): smooth, as text looks on a TV or upscaled.
    Smooth,
}

thread_local! {
    static COVERING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// `draw`, with the 2D layers it draws (`Ui`, the labels, the map) made for a
/// target of their own, cleared to nothing: colours multiplied by their alpha,
/// and in the alpha how much of what is behind they hide (`cover_state`), to be
/// laid over a picture after. Off, they draw straight over the frame.
pub fn covering<R>(draw: impl FnOnce() -> R) -> R {
    let before = COVERING.replace(true);
    let r = draw();
    COVERING.set(before);
    r
}

pub(crate) fn is_covering() -> bool {
    COVERING.get()
}

/// How `ui.wgsl` takes a quad's texel, by filter, in the order of
/// `Ui::covers`: `pipelines`, `sharp`, `smooth`, `art_sharp`.
const TEXELS: [&str; 4] = ["textureSample(tex, samp, own(i))", "textureSample(tex, samp, sharp(i))", "textureSample(tex, samp, i.uv)", "mix_clear(art_sharp(i))"];

/// `ui.wgsl` with the fragments of `covering` whose alpha is not the texel's:
/// `cover<filter>_<mode>` for modes 0, 2 and 4 (`cover_state`).
fn cover_wgsl() -> String {
    let mut s = String::from(include_str!("ui.wgsl"));
    for (k, texel) in TEXELS.iter().enumerate() {
        let entry = |mode: usize, body: &str| format!("@fragment fn cover{k}_{mode}(i: VsOut) -> @location(0) vec4<f32> {{ let c = {texel} * i.color; {body} }}\n");
        s += &entry(0, "if (c.a < 0.5) { discard; } return vec4<f32>(c.rgb, 1.0);");
        s += &entry(2, "let s = clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * clamp(c.a, 0.0, 1.0); return vec4<f32>(s, dot(s, vec3<f32>(1.0 / 3.0)));");
        s += &entry(4, "return vec4<f32>(0.0, 0.0, 0.0, 1.0 - c.a);");
    }
    s
}

/// A quad's pipeline through `module`'s fragment `entry`.
fn quad_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, module: &wgpu::ShaderModule, label: &str, entry: &str, depth: wgpu::TextureFormat, target: wgpu::ColorTargetState) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x4],
            })],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: depth,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(target)],
        }),
        multiview_mask: None,
        cache: crate::pipecache::of(device).as_ref(),
    })
}

/// A font's glyphs packed into rows of a `width`-wide RGBA8 atlas, each
/// with a ring of clear texels of its own round all four sides, so a glyph's quad filtered
/// (`TextFilter`) mixes in only clear texels past its edges, never another
/// glyph's: the atlas, its height, and each code's width and texture
/// rectangle (the first glyph of a code kept, as `FindChar` finds it). A
/// clear texel next to ink takes the ink's colour and stays clear: mixed
/// with it, the ink fades out where straight alpha would also darken it
/// toward the clear texel's black. Nearest, a clear texel is clear whatever
/// its colour.
pub(crate) fn pack(font: &esf::font::Font, width: u32) -> (Vec<u8>, u32, HashMap<u16, (u32, [f32; 4])>) {
    let h = font.height;
    let (mut x, mut row) = (1u32, 0u32);
    let mut places = Vec::new();
    for g in &font.glyphs {
        if x + g.width as u32 + 1 > width {
            x = 1;
            row += 1;
        }
        places.push((x, row));
        x += g.width as u32 + 2;
    }
    let ah = (row + 1) * (h + 2);
    let mut atlas = vec![0u8; (width * ah * 4) as usize];
    let mut glyphs = HashMap::new();
    for (g, &(gx, gr)) in font.glyphs.iter().zip(&places) {
        let gy = 1 + gr * (h + 2);
        for y in 0..h {
            for xx in 0..g.width as u32 {
                let s = ((y * g.width as u32 + xx) * 4) as usize;
                let d = (((gy + y) * width + gx + xx) * 4) as usize;
                atlas[d..d + 4].copy_from_slice(&g.rgba[s..s + 4]);
            }
        }
        let uv = [gx as f32 / width as f32, gy as f32 / ah as f32, (gx + g.width as u32) as f32 / width as f32, (gy + h) as f32 / ah as f32];
        glyphs.entry(g.code).or_insert((g.width as u32, uv));
    }
    // each glyph's clear texels, its ring's too, coloured by the ink round
    // them (the mean of their eight neighbours' that are not clear)
    let ink = atlas.clone();
    let at = |x: u32, y: u32| ((y * width + x) * 4) as usize;
    for (g, &(gx, gr)) in font.glyphs.iter().zip(&places) {
        let gy = 1 + gr * (h + 2);
        for y in gy - 1..=gy + h {
            for x in gx - 1..=gx + g.width as u32 {
                if ink[at(x, y) + 3] != 0 {
                    continue;
                }
                let (mut sum, mut n) = ([0u32; 3], 0);
                for (nx, ny) in (y.saturating_sub(1)..=(y + 1).min(ah - 1)).flat_map(|ny| (x.saturating_sub(1)..=(x + 1).min(width - 1)).map(move |nx| (nx, ny))) {
                    let i = at(nx, ny);
                    if ink[i + 3] != 0 {
                        for k in 0..3 {
                            sum[k] += ink[i + k] as u32;
                        }
                        n += 1;
                    }
                }
                if n > 0 {
                    let i = at(x, y);
                    for k in 0..3 {
                        atlas[i + k] = (sum[k] / n) as u8;
                    }
                }
            }
        }
    }
    (atlas, ah, glyphs)
}

/// How the 2D layer's other textures (the HUD, the windows, the pregame's
/// pictures: every one but the fonts', `TextFilter`) are drawn scaled to the
/// target. The GS samples them at the nearest texel (the blit material's
/// filters), one texel to a pixel on the PS2's 640x448; at a scale that is
/// not whole the nearest texel makes some texels a pixel wider than the rest
/// (at 1080p, 2.41 pixels a texel: two pixels or three).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HudFilter {
    /// The nearest texel, as the GS takes it: the game's.
    #[default]
    Nearest,
    /// The fonts' Sharp (`TextFilter::Sharp`, `ui.wgsl`'s `sharp`): every
    /// texel as wide as every other, its own colour across it and the next
    /// one's mixed in only round its edge, kept to the quad's own texels as
    /// the nearest texel is (an atlas packs its cells edge to edge), and a
    /// clear texel mixed in by its clearness alone, not its colour (`ui.wgsl`'s
    /// `mix_clear`: the art's clear texels are often black). At a whole
    /// scale, the nearest texel.
    Sharp,
}

impl HudFilter {
    /// The other one (the options' HUD turned over).
    pub fn other(self) -> HudFilter {
        match self {
            HudFilter::Nearest => HudFilter::Sharp,
            HudFilter::Sharp => HudFilter::Nearest,
        }
    }
}

impl TextFilter {
    /// The other one (the options' Text turned over).
    pub fn other(self) -> TextFilter {
        match self {
            TextFilter::Sharp => TextFilter::Smooth,
            TextFilter::Smooth => TextFilter::Sharp,
        }
    }
}

/// A font's quad (an upright rectangle, its uvs running with its corners; or
/// one leaning, as an eye sees it)
/// drawn one texel wider all round, onto the clear ring round its glyph
/// (`pack`): a mix at the glyph's edge (`TextFilter`) reaches half a pixel or
/// more past it, and drawn only to its edge an edge column lost that light.
/// The quad the game made, which the layer keeps, is its glyph's.
fn ringed(q: &Quad, w: u32, h: u32) -> Quad {
    let mut r = *q;
    let (dx, dy) = (q.pos[1][0] - q.pos[0][0], q.pos[3][1] - q.pos[0][1]);
    let (du, dv) = (q.uv[1][0] - q.uv[0][0], q.uv[3][1] - q.uv[0][1]);
    if dx == 0.0 || dy == 0.0 || du == 0.0 || dv == 0.0 {
        return r;
    }
    if q.pos[0][1] != q.pos[1][1] || q.pos[0][0] != q.pos[3][0] {
        // a texel along its top and down its side
        let (tw, th) = ((du * w as f32).abs(), (dv * h as f32).abs());
        let along = [dx / tw, (q.pos[1][1] - q.pos[0][1]) / tw];
        let down = [(q.pos[3][0] - q.pos[0][0]) / th, dy / th];
        for (i, (a, b)) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].into_iter().enumerate() {
            r.pos[i] = [q.pos[i][0] + a * along[0] + b * down[0], q.pos[i][1] + a * along[1] + b * down[1]];
            r.uv[i] = [q.uv[i][0] + a * du.signum() / w as f32, q.uv[i][1] + b * dv.signum() / h as f32];
        }
        return r;
    }
    // a texel across and down in frame pixels, and which way the uvs run
    let (kx, ky) = ((dx / (du * w as f32)).abs(), (dy / (dv * h as f32)).abs());
    let (su, sv) = ((du / dx).signum(), (dv / dy).signum());
    let (cx, cy) = ((q.pos[0][0] + q.pos[2][0]) / 2.0, (q.pos[0][1] + q.pos[2][1]) / 2.0);
    for i in 0..4 {
        let (ex, ey) = (if q.pos[i][0] > cx { 1.0 } else { -1.0 }, if q.pos[i][1] > cy { 1.0 } else { -1.0 });
        r.pos[i] = [q.pos[i][0] + ex * kx, q.pos[i][1] + ey * ky];
        r.uv[i] = [q.uv[i][0] + ex * su / w as f32, q.uv[i][1] + ey * sv / h as f32];
    }
    r
}

/// The fonts' filter (`TextFilter`): 0 Sharp, 1 Smooth.
static TEXT_FILTER: AtomicU8 = AtomicU8::new(0);

/// Sets how every layer's fonts and the labels are drawn from now on (the
/// options' Text).
pub fn set_text_filter(f: TextFilter) {
    TEXT_FILTER.store(f as u8, Ordering::Relaxed);
}

pub fn text_filter() -> TextFilter {
    match TEXT_FILTER.load(Ordering::Relaxed) {
        1 => TextFilter::Smooth,
        _ => TextFilter::Sharp,
    }
}

/// The other textures' filter (`HudFilter`): 0 Nearest, 1 Sharp.
static HUD_FILTER: AtomicU8 = AtomicU8::new(0);

/// Sets how every layer's textures but the fonts are drawn from now on (the
/// options' HUD).
pub fn set_hud_filter(f: HudFilter) {
    HUD_FILTER.store(f as u8, Ordering::Relaxed);
}

pub fn hud_filter() -> HudFilter {
    match HUD_FILTER.load(Ordering::Relaxed) {
        1 => HudFilter::Sharp,
        _ => HudFilter::Nearest,
    }
}

/// The whole frame pixels a `size` target shows beyond each side of the
/// frame: none when it is 4:3 or narrower.
pub fn side(size: (u32, u32)) -> f32 {
    let (ox, _, sx, _) = frame(size);
    (ox / sx).floor()
}

/// The whole frame pixels a `size` target shows above and below the frame:
/// none when it is 4:3 or wider.
pub fn top(size: (u32, u32)) -> f32 {
    let (_, oy, _, sy) = frame(size);
    (oy / sy).floor()
}

/// Where the HUD's pieces made now go up a target taller than the frame
/// (`Ui::vertical`): the game lays its HUD out for a 4:3 picture, and in a
/// narrower window each piece keeps its distance from the top of the screen
/// or from its bottom, as an `Anchor` keeps it from a side in a wider one.
/// Only what goes to a side (`Left`, `Right`, `Span`) moves: the frame's own
/// (`Middle`, `Frame`, `Wide`: the boxes, the menus, the windows) stays in
/// the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Vertical {
    /// With the frame, in the middle of the target's height.
    #[default]
    Middle,
    /// With the target's top.
    Top,
    /// With the target's bottom.
    Bottom,
}

impl Vertical {
    /// Where frame y `y` goes, `top` frame pixels showing above and below
    /// the frame.
    pub fn place(self, y: f32, top: f32) -> f32 {
        match self {
            Vertical::Middle => y,
            Vertical::Top => y - top,
            Vertical::Bottom => y + top,
        }
    }
}

/// Where the quads made now go across a target wider than the frame
/// (`Ui::anchor`). The game lays its HUD out for a 4:3 picture; in a wider
/// one each piece keeps its distance from its own side of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Anchor {
    /// With the frame, in the middle (the menus and the boxes).
    #[default]
    Middle,
    /// With the target's left side.
    Left,
    /// With the target's right side.
    Right,
    /// Frame x `.0` with the left side and `.1` with the right, stretched
    /// between: a backdrop that joins a left piece to a right one.
    Span(i32, i32),
    /// With the frame, but cut to the target's sides rather than the
    /// frame's: what is laid out at a wider width than the frame's (STATION's
    /// fader, across the whole window).
    Wide,
    /// With the frame and cut to it, as a 4:3 screen shows it: a full-screen
    /// window's art kept 4:3 in a wider target (the start menu, its
    /// inventory, the spell book, the merchant). Never widened, even the
    /// frame's whole width (the start menu's band, the merchant's rails), and
    /// no window that takes the HUD back (`settle`): the compass and the rest
    /// stay at the target's sides, beside the picture (the user, 2026-10-23).
    Frame,
}

impl Anchor {
    /// Where frame x `x` goes, `side` frame pixels showing beyond each side
    /// of the frame.
    pub fn place(self, x: f32, side: f32) -> f32 {
        match self {
            Anchor::Middle | Anchor::Frame | Anchor::Wide => x,
            Anchor::Left => x - side,
            Anchor::Right => x + side,
            Anchor::Span(a, b) => x - side + 2.0 * side * (x - a as f32) / (b - a).max(1) as f32,
        }
    }

    /// Whether quads under it reach the target's left side, or its right.
    fn reaches(self) -> (bool, bool) {
        match self {
            Anchor::Middle | Anchor::Frame => (false, false),
            Anchor::Left => (true, false),
            Anchor::Right => (false, true),
            Anchor::Span(..) | Anchor::Wide => (true, true),
        }
    }

    /// Whether it is a HUD piece's, one that goes to a side (and up or down
    /// a taller target, `Vertical`), rather than the frame's.
    fn hud(self) -> bool {
        matches!(self, Anchor::Left | Anchor::Right | Anchor::Span(..))
    }
}

/// `Ui::push`'s placing: relative to the viewport's corner and cut to it
/// (the GS's offset and scissor), then across the target by `anchor`, the
/// cut too (the whole frame's, without a viewport). A cut at the frame's own
/// side, moved out to the target's, takes the target's edge (past the whole
/// frame pixels of `side`, its fraction of one). With the frame (`Middle`)
/// and no viewport, a quad the frame's whole width runs the target's
/// (`widen`); under `Frame` it stays the frame's.
fn place(q: &mut Quad, viewport: Option<[i32; 4]>, anchor: Anchor, side: f32) {
    if let Some([x1, y1, x2, y2]) = viewport {
        for p in &mut q.pos {
            p[0] += x1 as f32;
            p[1] += y1 as f32;
        }
        q.clip = Some([x1, y1, x2 + 1, y2 + 1]);
    } else {
        q.clip = None;
    }
    if side > 0.0 && !matches!(anchor, Anchor::Middle | Anchor::Frame) {
        for p in &mut q.pos {
            p[0] = anchor.place(p[0], side);
        }
        let [x0, y0, x1, y1] = q.clip.unwrap_or([0, 0, SCREEN_W as i32, SCREEN_H as i32]);
        let x = |v: i32| anchor.place(v as f32, side).round() as i32;
        let (left, right) = anchor.reaches();
        let edge = side as i32 + 1;
        let l = if left && x0 <= 0 { -edge } else { x(x0) };
        let r = if right && x1 >= SCREEN_W as i32 { SCREEN_W as i32 + edge } else { x(x1) };
        q.clip = Some([l, y0, r, y1]);
    } else if side > 0.0 && viewport.is_none() && anchor == Anchor::Middle {
        widen(q, side);
    }
}

/// `Ui::push`'s placing up a target taller than the frame, after `place`: a
/// HUD piece's quad (`Anchor::hud`) moved by `vertical` to the target's top
/// or its bottom, its cut too (the whole frame's, without a viewport); a cut
/// at the frame's own top or bottom, moved out, takes the target's edge (past
/// the whole frame pixels of `top`, its fraction of one). The frame's quads
/// stay where `place` put them, and nothing moves in a target 4:3 or wider.
fn rise(q: &mut Quad, anchor: Anchor, vertical: Vertical, top: f32) {
    if top <= 0.0 || vertical == Vertical::Middle || !anchor.hud() {
        return;
    }
    for p in &mut q.pos {
        p[1] = vertical.place(p[1], top);
    }
    let [x0, y0, x1, y1] = q.clip.unwrap_or([0, 0, SCREEN_W as i32, SCREEN_H as i32]);
    let y = |v: i32| vertical.place(v as f32, top).round() as i32;
    let edge = top as i32 + 1;
    let t = if vertical == Vertical::Top && y0 <= 0 { -edge } else { y(y0) };
    let b = if vertical == Vertical::Bottom && y1 >= SCREEN_H as i32 { SCREEN_H as i32 + edge } else { y(y1) };
    q.clip = Some([x0, t, x1, b]);
}

/// `Ui::push`'s last move: the quad and its cut `by` frame pixels (a HUD
/// piece the player moved). A quad cut to nothing but the frame is cut to
/// the target instead, so a piece moved past the frame's side in a wider
/// target is not cut there. Nothing for no move.
fn shift(q: &mut Quad, by: [f32; 2]) {
    if by == [0.0; 2] {
        return;
    }
    for p in &mut q.pos {
        p[0] += by[0];
        p[1] += by[1];
    }
    q.clip = Some(match q.clip {
        None => WHOLE,
        Some(c) if c == WHOLE => WHOLE,
        Some([x0, y0, x1, y1]) => {
            let (dx, dy) = (by[0].round() as i32, by[1].round() as i32);
            [x0 + dx, y0 + dy, x1 + dx, y1 + dy]
        }
    });
}

/// Uniform scale about a HUD piece's anchored corner, before its drag offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HudScale {
    pub origin: [f32; 2],
    pub factor: f32,
}

impl HudScale {
    pub const IDENTITY: Self = Self { origin: [0.0; 2], factor: 1.0 };

    pub fn point(self, p: [f32; 2]) -> [f32; 2] {
        if self.factor == 1.0 {
            return p;
        }
        let [x, y] = self.origin;
        [x + (p[0] - x) * self.factor, y + (p[1] - y) * self.factor]
    }

    pub fn inverse(self, p: [f32; 2]) -> [f32; 2] {
        Self { factor: self.factor.recip(), ..self }.point(p)
    }

    pub fn quad(self, q: &mut Quad) {
        if self.factor == 1.0 {
            return;
        }
        for p in &mut q.pos {
            *p = self.point(*p);
        }
        if let Some([l, t, r, b]) = q.clip.filter(|c| *c != WHOLE) {
            let a = self.point([l as f32, t as f32]);
            let b = self.point([r as f32, b as f32]);
            q.clip = Some([a[0], a[1], b[0], b[1]].map(|v| v.round() as i32));
        }
    }
}

/// A quad with the frame that is the frame's whole width (a window's
/// backdrop or band: on a TV it runs off both sides) run across the target's
/// whole width, its texture carried on at its own scale (a blit's texels
/// repeat). An axis-aligned quad only.
fn widen(q: &mut Quad, side: f32) {
    let (lo, hi) = q.pos.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let ([a, _], [b, _]) = (q.pos[0], q.pos[1]);
    if lo > 0.0 || hi < SCREEN_W || q.pos[0][1] != q.pos[1][1] || a == b {
        return;
    }
    let k = [(q.uv[1][0] - q.uv[0][0]) / (b - a), (q.uv[1][1] - q.uv[0][1]) / (b - a)];
    let e = side + 1.0;
    for (p, uv) in q.pos.iter_mut().zip(q.uv.iter_mut()) {
        let d = if p[0] == lo { -e } else { e };
        p[0] += d;
        uv[0] += d * k[0];
        uv[1] += d * k[1];
    }
    q.clip = Some(WHOLE);
}

/// The frame rectangle an opaque quad covers (its bounds within its cut):
/// alpha tested, or blended at full alpha.
fn opaque_rect(q: &Quad) -> Option<[f32; 4]> {
    if !(q.blend == 0 || (q.blend == 3 && q.color[3] >= 1.0)) {
        return None;
    }
    let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for p in &q.pos {
        r = [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])];
    }
    if let Some([x0, y0, x1, y1]) = q.clip {
        r = [r[0].max(x0 as f32), r[1].max(y0 as f32), r[2].min(x1 as f32), r[3].min(y1 as f32)];
    }
    Some(r)
}

/// What `Ui::push` notes of quad `i` for `end`: how far it went to a side,
/// or, placed with the frame (`Middle`), what it covers when it is a
/// full-screen window's backdrop (opaque, the frame's whole width: `widen`'s).
/// A box (the edit box, a dialog, the quick chat, the options) leaves the
/// HUD at the window's edges, where its 4:3 place is not covered (F3
/// 2026-10-21: the say box took the compass and the gauges back under it),
/// and so does a window kept 4:3 (`Frame`).
fn note(i: usize, q: &Quad, anchor: Anchor, side: f32, sided: &mut Vec<(usize, f32)>, opaque: &mut Vec<(usize, [f32; 4])>) {
    match anchor {
        Anchor::Left | Anchor::Right if side > 0.0 => sided.push((i, anchor.place(0.0, side))),
        Anchor::Middle => opaque.extend(opaque_rect(q).filter(|r| r[0] <= 0.0 && r[2] >= SCREEN_W).map(|r| (i, r))),
        _ => {}
    }
}

/// What `Ui::push` notes for `end` of a quad `rise` moved: how far it went up
/// or down, for a piece at a side (`Left`, `Right`), as `note` notes how far
/// one went to its side.
fn rose(anchor: Anchor, vertical: Vertical, top: f32) -> Option<f32> {
    (top > 0.0 && vertical != Vertical::Middle && matches!(anchor, Anchor::Left | Anchor::Right)).then(|| vertical.place(0.0, top))
}

/// `Ui::end`: each quad moved `dx` to a side goes back with the frame when a
/// full-screen window's backdrop made after it (`note`) covers its middle, as
/// that window covers it on a 4:3 screen.
fn settle(quads: &mut [Quad], sided: &[(usize, f32)], opaque: &[(usize, [f32; 4])]) {
    settle_along(quads, sided, opaque, 0);
}

/// `settle` along `axis` (0 across, 1 up and down: what `rise` moved).
fn settle_along(quads: &mut [Quad], moved: &[(usize, f32)], opaque: &[(usize, [f32; 4])], axis: usize) {
    for &(i, d) in moved {
        let q = &mut quads[i];
        let mut c = [q.pos.iter().map(|p| p[0]).sum::<f32>() / 4.0, q.pos.iter().map(|p| p[1]).sum::<f32>() / 4.0];
        c[axis] -= d;
        if opaque.iter().any(|&(j, r)| j > i && c[0] >= r[0] && c[0] < r[2] && c[1] >= r[1] && c[1] < r[3]) {
            for p in &mut q.pos {
                p[axis] -= d;
            }
            // back with the frame, cut to it
            if let Some(c) = &mut q.clip {
                let (lo, hi, max) = if axis == 0 { (0, 2, SCREEN_W) } else { (1, 3, SCREEN_H) };
                c[lo] = (c[lo] - d as i32).max(0);
                c[hi] = (c[hi] - d as i32).min(max as i32);
            }
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
    /// The quad's texture rectangle (its corners' least and greatest uv):
    /// what the fragment keeps to (`ui.wgsl`).
    rect: [f32; 4],
}

/// One quad: its corners in screen pixels and texture coordinates, in fan
/// order (the first, second, third and fourth vertex the game sends).
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub tex: usize,
    pub blend: u8,
    pub pos: [[f32; 2]; 4],
    pub uv: [[f32; 2]; 4],
    pub color: [f32; 4],
    /// The viewport it was drawn under (`VIRaster::Viewport`), screen
    /// pixels x0, y0, x1, y1 (exclusive); None for the whole screen.
    pub clip: Option<[i32; 4]>,
}

/// A picture on the graphics card, which several layers may draw (the HUD's
/// and the map's: `Ui::add_picture`).
pub struct Picture {
    view: wgpu::TextureView,
    device: wgpu::Device,
}

impl Picture {
    /// `width` x `height` RGBA8.
    pub fn rgba(device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32, rgba: &[u8]) -> Arc<Picture> {
        let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let p = Picture::clear(device, width, height);
        queue.write_texture(p.view.texture().as_image_copy(), rgba, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: Some(height) }, size);
        p
    }

    /// `width` x `height` clear texels, to be written over.
    fn clear(device: &wgpu::Device, width: u32, height: u32) -> Arc<Picture> {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Arc::new(Picture { view: tex.create_view(&Default::default()), device: device.clone() })
    }

    /// Part of an RGBA8 picture written over.
    fn write(&self, queue: &wgpu::Queue, at: [u32; 2], size: [u32; 2], rgba: &[u8]) {
        let to = wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: at[0], y: at[1], z: 0 }, ..self.view.texture().as_image_copy() };
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: Some(size[1]) };
        queue.write_texture(to, rgba, layout, wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 });
    }

    /// A texture pack's in the form it is kept in: its blocks as they are,
    /// nothing decoded.
    pub fn packed(device: &wgpu::Device, queue: &wgpu::Queue, p: &crate::packed::Packed) -> Arc<Picture> {
        Arc::new(Picture { view: crate::packed::upload(device, queue, p), device: device.clone() })
    }

    /// Whether `device` made it, by wgpu's number for it: two devices of two
    /// instances can carry one number (a page's after a loss), so a new
    /// device's pictures are also forgotten first (`texpack::redraw_all`).
    pub fn of(&self, device: &wgpu::Device) -> bool {
        self.device == *device
    }
}

struct Texture {
    /// Kept while the layer draws it, for another layer to find.
    _picture: Arc<Picture>,
    bg: wgpu::BindGroup,
    /// The same texture through the filtering sampler, which a font's quads
    /// take under either `TextFilter` and the others' under `HudFilter::Sharp`.
    filtered: wgpu::BindGroup,
    /// A font's (`add_font`).
    font: bool,
    /// A picture of the client's own, larger than it is drawn: its texels mixed
    /// under every `HudFilter` (`set_smooth`).
    smooth: bool,
    width: u32,
    height: u32,
}

/// A font packed into one of the layer's textures.
pub struct Font {
    pub tex: usize,
    pub height: u32,
    glyphs: HashMap<u16, (u32, [f32; 4])>,
    /// The letters added as they were met (`Ui::add_letters`), once the
    /// client has asked for them (`ask_letters`). None: the font as packed.
    later: Option<Later>,
}

/// The most letters a font asks for at once (`Font::wanted`): the rest of what
/// is drawn asks again next frame.
const WANTED_MOST: usize = 256;
/// A page of letters' width and height, and the most pages a font has: a
/// megabyte each, some 600 Han characters, made as they are needed. All full,
/// the oldest is used again. (A Chinese interface draws 1,400 of its own.)
pub(crate) const PAGE: u32 = 512;
pub(crate) const PAGES: usize = 8;

/// What a font has beside its own atlas, which is never touched: letters on
/// pages of their own.
#[derive(Default)]
pub(crate) struct Later {
    /// each letter's page, width and texture rectangle
    glyphs: HashMap<u16, (usize, u32, [f32; 4])>,
    /// the pages (textures of the layer), the one being filled last
    pages: Vec<Page>,
    /// the font's own glyphs that a letter is to stand in for
    instead: HashSet<u16>,
    /// letters no font on the device has: drawn as the game draws them
    none: HashSet<u16>,
    /// letters met and not here yet
    wanted: std::sync::Mutex<BTreeSet<u16>>,
    /// how far on the next glyph starts after a letter not here yet: as wide
    /// as the widest, so a line wrapped meanwhile still fits
    square: u32,
    letter: u32,
}

struct Page {
    tex: usize,
    x: u32,
    y: u32,
    codes: Vec<u16>,
}

impl Later {
    /// The letter's page's texture, its width and its texture rectangle.
    pub(crate) fn get(&self, code: u16) -> Option<(usize, u32, [f32; 4])> {
        self.glyphs.get(&code).map(|&(page, width, uv)| (self.pages[page].tex, width, uv))
    }

    /// Whether a letter that is not here is still to come, and noted as
    /// wanted: not one no font has, and one that is a letter at all.
    /// (0xe000 to 0xf8ff are no one's letters, and a surrogate is half of one.)
    pub(crate) fn want(&self, code: u16) -> bool {
        let could = code >= 0xa0 && !(0xd800..0xf900).contains(&code) && !self.none.contains(&code);
        if could && let Ok(mut w) = self.wanted.lock() && w.len() < WANTED_MOST {
            w.insert(code);
        }
        could
    }

    pub(crate) fn wanted(&self) -> Vec<u16> {
        self.wanted.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default().into_iter().collect()
    }

    pub(crate) fn no_letters(&mut self, codes: impl IntoIterator<Item = u16>) {
        self.none.extend(codes);
    }

    /// Room for `g`, `h` tall, in its ring of clear texels, on the last page,
    /// else on one more (`new` makes its texture), else on the oldest, wiped:
    /// the texture, the ring's corner and size, and its texels. None for one
    /// that is here, or is no glyph of this height.
    pub(crate) fn place(&mut self, g: &esf::font::Glyph, h: u32, new: impl FnOnce() -> usize) -> Option<(usize, [u32; 2], [u32; 2], Vec<u8>)> {
        let (w, rh) = (g.width as u32 + 2, h + 2);
        if w > PAGE || rh > PAGE || self.glyphs.contains_key(&g.code) || g.rgba.len() != (g.width as u32 * h * 4) as usize {
            return None;
        }
        if self.pages.last().is_none_or(|p| (if p.x + w > PAGE { p.y + rh } else { p.y }) + rh > PAGE) {
            let mut page = if self.pages.len() < PAGES {
                Page { tex: new(), x: 0, y: 0, codes: Vec::new() }
            } else {
                let p = self.pages.remove(0);
                for c in &p.codes {
                    self.glyphs.remove(c);
                }
                for v in self.glyphs.values_mut() {
                    v.0 -= 1;
                }
                p
            };
            (page.x, page.y) = (0, 0);
            page.codes.clear();
            self.pages.push(page);
        }
        let at = self.pages.len() - 1;
        let p = &mut self.pages[at];
        if p.x + w > PAGE {
            (p.x, p.y) = (0, p.y + rh);
        }
        // the glyph in its ring of clear texels, as in the font's own atlas
        let (ringed, ph, _) = pack(&esf::font::Font { id: 0, height: h, glyphs: vec![g.clone()] }, w);
        debug_assert_eq!(ph, rh);
        let s = PAGE as f32;
        let uv = [(p.x + 1) as f32 / s, (p.y + 1) as f32 / s, (p.x + 1 + g.width as u32) as f32 / s, (p.y + 1 + h) as f32 / s];
        self.glyphs.insert(g.code, (at, g.width as u32, uv));
        p.codes.push(g.code);
        let corner = [p.x, p.y];
        p.x += w;
        Some((p.tex, corner, [w, rh], ringed))
    }
}

/// Where a glyph is and how wide, and how far on the next one starts.
struct Place {
    /// None: a letter on its way, its room left clear
    tex: Option<usize>,
    uv: [f32; 4],
    width: u32,
    advance: u32,
}

/// Whether a character fills a square (Han, kana, Hangul, full width forms).
fn square(c: u16) -> bool {
    matches!(c, 0x1100..=0x11ff | 0x2e80..=0xa4cf | 0xac00..=0xd7ff | 0xf900..=0xfaff | 0xff00..=0xffef)
}

impl Font {
    /// `FindChar`, with `'?'` for a character the font lacks; where the
    /// client adds letters (`later`), one that may come is noted as wanted and
    /// its room left clear meanwhile, as wide as the widest.
    fn find(&self, code: u16) -> Option<Place> {
        let own = |c: u16| self.glyphs.get(&c).map(|&(width, uv)| Place { tex: Some(self.tex), uv, width, advance: width });
        let Some(l) = &self.later else { return own(code).or_else(|| own(b'?' as u16)) };
        if let Some((tex, width, uv)) = l.get(code) {
            return Some(Place { tex: Some(tex), uv, width, advance: width });
        }
        if let Some(have) = own(code) {
            if l.instead.contains(&code) {
                l.want(code);
            }
            return Some(have);
        }
        let p = own(b'?' as u16)?;
        if !l.want(code) {
            return Some(p);
        }
        Some(Place { tex: None, advance: p.advance.max(if square(code) { l.square } else { l.letter }), ..p })
    }

    /// From now on a letter the font lacks is noted as it is met (`wanted`)
    /// for the client to add (`Ui::add_letters`), and so is one of `instead`,
    /// which the font has in another language's shape.
    pub fn ask_letters(&mut self, instead: HashSet<u16>) {
        let w = |c: char, or: u32| self.glyphs.get(&(c as u16)).map_or(or, |g| g.0);
        self.later = Some(Later { instead, square: w('\u{56fd}', self.height), letter: w('m', self.height / 2), ..Default::default() });
    }

    /// Whether `ask_letters` was called.
    pub fn asks(&self) -> bool {
        self.later.is_some()
    }

    /// The letters met since the last call that are not here, and not known
    /// to be nowhere.
    pub fn wanted(&self) -> Vec<u16> {
        self.later.as_ref().map(Later::wanted).unwrap_or_default()
    }

    /// No font on the device has these: not asked for again.
    pub fn no_letters(&mut self, codes: impl IntoIterator<Item = u16>) {
        if let Some(l) = &mut self.later {
            l.no_letters(codes);
        }
    }

    /// `VIRFont::GetStringWidth(s, 1)`: each glyph's width plus one; -1
    /// when even `'?'` is missing.
    /// (Of `s` in the player's language, as it is drawn: `lang`.)
    pub fn string_width(&self, s: &[u16]) -> i32 {
        let t = lang::tr(s);
        let s = t.as_deref().unwrap_or(s);
        let mut w = 0;
        for &c in s {
            let Some(g) = self.find(c) else { return -1 };
            w += g.advance as i32 + 1;
        }
        w
    }
}

pub struct Ui {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// `Texture::filtered`'s: linear.
    filtering: wgpu::Sampler,
    pipelines: Vec<wgpu::RenderPipeline>,
    /// A font's quads by blend mode, under `TextFilter::Sharp` and `Smooth`.
    sharp: Vec<wgpu::RenderPipeline>,
    smooth: Vec<wgpu::RenderPipeline>,
    /// The other textures' quads by blend mode under `HudFilter::Sharp`.
    art_sharp: Vec<wgpu::RenderPipeline>,
    /// The four sets above, five modes each, into a layer of their own
    /// (`covering`), each made when first drawn there, and their shader.
    covers: [std::sync::OnceLock<wgpu::RenderPipeline>; 20],
    cover_module: std::sync::OnceLock<wgpu::ShaderModule>,
    /// The target's format and its depth's.
    formats: [wgpu::TextureFormat; 2],
    textures: Vec<Texture>,
    pub fonts: Vec<Font>,
    pub quads: Vec<Quad>,
    /// `VIRaster::Viewport(x1, y1, x2, y2)` (inclusive) as quads are made:
    /// they are placed relative to (x1, y1) and cut to the rectangle, as the
    /// GS's offset and scissor do. None is the whole screen.
    pub viewport: Option<[i32; 4]>,
    /// Where the quads made now go across a wider target.
    pub anchor: Anchor,
    /// Where the HUD's pieces made now go up a taller target.
    pub vertical: Vertical,
    /// How far the quads made now go from where `anchor` and `vertical` put
    /// them, in frame pixels: a HUD piece the player moved (`eqoa`'s
    /// `hudlayout`). Nothing by default; `begin` puts it back.
    pub shift: [f32; 2],
    pub hud_scale: HudScale,
    /// The target's frame pixels beyond each side of the frame, and above
    /// and below it (`begin`).
    side: f32,
    top: f32,
    /// The quads moved to a side, and how far, the quads moved up or down,
    /// and how far; the opaque quads placed with the frame, and what they
    /// cover (`end`).
    sided: Vec<(usize, f32)>,
    risen: Vec<(usize, f32)>,
    opaque: Vec<(usize, [f32; 4])>,
    /// The quads `keep` kept, which `again` makes the frame's, and where the
    /// 3D went among them (`split`).
    kept: Vec<Quad>,
    kept_split: Option<usize>,
    /// The quads that move a step a frame of the game's (a scrolling text's),
    /// and how far this one moved each run of them, in frame pixels.
    gliding: Vec<(std::ops::Range<usize>, [f32; 2])>,
    /// Where a window's 3D goes among the quads (character select's and
    /// creation's scene, drawn into its viewport): the quads before it are
    /// under it, the rest over it. None: no 3D.
    pub split: Option<usize>,
    /// Quads drawn after the full-screen map rather than with the rest of
    /// the layer (the touch pad's while the map is up: Heirloom 5010), set
    /// each frame by whoever makes them. None: every quad with the layer.
    pub lifted: Option<std::ops::Range<usize>>,
    /// This layer's own number (`serial`).
    serial: u64,
    /// The frames' vertex buffers, destroyed a few frames on (`Retire`).
    retire: crate::Retire,
}

/// The layers made so far (`Ui::serial`), the name plates' (`text::Text`)
/// among them.
pub(crate) static LAYERS: AtomicU64 = AtomicU64::new(0);

impl Ui {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat, depth: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui"),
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
        // Texels to pixels one for one at 640x448, so the nearest texel;
        // a rotated quad (the compass) the GS also samples point. Repeating,
        // as the blit material's layer does (`InitSolidFill`'s flags 1, so
        // CLAMP_1 is 0): a blit bigger than its surface tiles it, which is
        // how the menus' panels and frame edges are drawn (every UI surface
        // is a power of two, as the GS's wrap needs).
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("ui.wgsl"));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ui"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        // `Texture::filtered`'s: a font's quads mix texels (`TextFilter`), and
        // the others' under the HUD's Sharp (`HudFilter`).
        let filtering = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // A pipeline for each blend mode, mode 0 alpha tested (`tested`), the
        // others through `main`.
        let set = |label: &str, tested: &str, main: &str| -> Vec<wgpu::RenderPipeline> {
            (0..5)
                .map(|mode| quad_pipeline(device, &pl, &shader, label, if mode == 0 { tested } else { main }, depth, crate::flat_target(format, mode, false)))
                .collect()
        };
        let pipelines = set("ui", "fs_tested", "fs_main");
        let sharp = set("ui sharp text", "fs_sharp_tested", "fs_sharp");
        let smooth = set("ui smooth text", "fs_smooth_tested", "fs_smooth");
        let art_sharp = set("ui sharp", "fs_art_sharp_tested", "fs_art_sharp");
        Ui { layout, sampler, filtering, pipelines, sharp, smooth, art_sharp, covers: Default::default(), cover_module: Default::default(), formats: [format, depth], textures: Vec::new(), fonts: Vec::new(), quads: Vec::new(), viewport: None, anchor: Anchor::Middle, vertical: Vertical::Middle, shift: [0.0; 2], hud_scale: HudScale::IDENTITY, side: 0.0, top: 0.0, sided: Vec::new(), risen: Vec::new(), opaque: Vec::new(), kept: Vec::new(), kept_split: None, gliding: Vec::new(), split: None, lifted: None, serial: LAYERS.fetch_add(1, Ordering::Relaxed), retire: Default::default() }
    }

    /// The pipeline of `filter` (`TEXELS`) and blend `mode` under `covering`.
    fn cover(&self, device: &wgpu::Device, filter: usize, mode: usize) -> &wgpu::RenderPipeline {
        self.covers[filter * 5 + mode].get_or_init(|| {
            let module = self.cover_module.get_or_init(|| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui cover"), source: wgpu::ShaderSource::Wgsl(cover_wgsl().into()) }));
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ui"), bind_group_layouts: &[Some(&self.layout)], immediate_size: 0 });
            let entry = match mode {
                1 | 3 => ["fs_main", "fs_sharp", "fs_smooth", "fs_art_sharp"][filter].to_string(),
                _ => format!("cover{filter}_{mode}"),
            };
            let [format, depth] = self.formats;
            quad_pipeline(device, &layout, module, "ui cover", &entry, depth, crate::flat_target(format, mode, true))
        })
    }

    /// A new frame's quads, for a `size` target: none yet, and those made
    /// next go with the frame (`anchor`, `vertical`) under the whole screen
    /// (`viewport`).
    pub fn begin(&mut self, size: (u32, u32)) {
        self.quads.clear();
        self.sided.clear();
        self.risen.clear();
        self.opaque.clear();
        self.side = side(size);
        self.top = top(size);
        self.anchor = Anchor::Middle;
        self.vertical = Vertical::Middle;
        self.shift = [0.0; 2];
        self.hud_scale = HudScale::IDENTITY;
        self.viewport = None;
        self.split = None;
        self.lifted = None;
        self.gliding.clear();
    }

    /// The quads made from the `from`th on moved `by` frame pixels with this
    /// frame of the game's, one step of many: `glide` draws them on the way.
    pub fn gliding(&mut self, from: usize, by: [f32; 2]) {
        if from < self.quads.len() && by != [0.0; 2] {
            let k = self.hud_scale.factor;
            self.gliding.push((from..self.quads.len(), [by[0] * k, by[1] * k]));
        }
    }

    /// The gliding quads drawn `part` of the way from where the game's frame
    /// before had them to where its last has them (1, as made), each cut to
    /// its viewport as before: on every frame of the display's, after `keep`
    /// or `again`, the kept ones left as they are.
    pub fn glide(&mut self, part: f32) {
        let back = 1.0 - part.clamp(0.0, 1.0);
        for (run, by) in &self.gliding {
            let Some(quads) = self.quads.get_mut(run.clone()) else { continue };
            for p in quads.iter_mut().flat_map(|q| &mut q.pos) {
                p[0] -= by[0] * back;
                p[1] -= by[1] * back;
            }
        }
    }

    /// The 3D goes here: the quads made so far are drawn under it.
    pub fn mark_split(&mut self) {
        self.split = Some(self.quads.len());
    }

    /// The whole frame pixels the target shows beyond each side of the
    /// frame this frame (`side`): none on a 4:3 target.
    pub fn side(&self) -> f32 {
        self.side
    }

    /// The whole frame pixels the target shows above and below the frame
    /// this frame (`top`): none on a target 4:3 or wider.
    pub fn top(&self) -> f32 {
        self.top
    }

    /// The frame's quads are made: a piece moved to a side (or up or down a
    /// taller target) that a full-screen window made after it covers on a
    /// 4:3 screen goes back under that window, so a menu hides what it hides
    /// there (and the piece is not cut by its edge); what no such window
    /// covers, a box's 4:3 place included, stays at the side.
    pub fn end(&mut self) {
        settle(&mut self.quads, &self.sided, &self.opaque);
        settle_along(&mut self.quads, &self.risen, &self.opaque, 1);
        self.sided.clear();
        self.risen.clear();
        self.opaque.clear();
    }

    /// The quads made so far kept for the frames that follow (`again`): the
    /// game makes its 2D layer once a frame of its own, 30 a second, and a
    /// faster display draws the same quads in between.
    pub fn keep(&mut self) {
        self.kept.clone_from(&self.quads);
        self.kept_split = self.split;
    }

    /// The kept quads made this frame's, in place of making them again.
    pub fn again(&mut self) {
        self.quads.clone_from(&self.kept);
        self.split = self.kept_split;
    }

    /// Quads drawn under all those made so far; a window's 3D (`split`) and
    /// the quads `lifted` stay where they are among the rest.
    pub fn under(&mut self, quads: Vec<Quad>) {
        let n = quads.len();
        self.quads.splice(0..0, quads);
        self.split = self.split.map(|s| s + n);
        self.lifted = self.lifted.take().map(|r| r.start + n..r.end + n);
    }

    /// A texture for the layer: RGBA8, top row first. Its index.
    pub fn add_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32, rgba: &[u8]) -> usize {
        self.add_texture_as(device, queue, (width, height), width, height, rgba, false)
    }

    /// `add_texture` of a picture `width` x `height` standing in for one of
    /// `size` (a texture pack's, larger: `texture_size` answers `size`, which
    /// the quads' texel coordinates are in, and the picture is sampled over
    /// the same rectangles).
    pub fn add_texture_sized(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32), width: u32, height: u32, rgba: &[u8]) -> usize {
        self.add_texture_as(device, queue, size, width, height, rgba, false)
    }

    /// `add_texture`, a font's if `font`, its size `logical` to the quads.
    #[allow(clippy::too_many_arguments)]
    fn add_texture_as(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, logical: (u32, u32), width: u32, height: u32, rgba: &[u8], font: bool) -> usize {
        self.add_picture_as(device, logical, Picture::rgba(device, queue, width, height, rgba), font)
    }

    /// `add_texture_sized` of a picture already on the card, this layer's or
    /// another's.
    pub fn add_picture(&mut self, device: &wgpu::Device, size: (u32, u32), picture: Arc<Picture>) -> usize {
        self.add_picture_as(device, size, picture, false)
    }

    fn add_picture_as(&mut self, device: &wgpu::Device, logical: (u32, u32), picture: Arc<Picture>, font: bool) -> usize {
        let bind = |sampler: &wgpu::Sampler| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ui"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&picture.view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
                ],
            })
        };
        let (bg, filtered) = (bind(&self.sampler), bind(&self.filtering));
        let (width, height) = logical;
        self.textures.push(Texture { _picture: picture, bg, filtered, font, smooth: false, width, height });
        self.textures.len() - 1
    }

    /// Texture `tex`'s picture replaced by one `width` x `height` (a
    /// texture pack's stand-in, read after the layer drew the surface's own:
    /// `eqoa`'s `texpack`), from the next quads drawn: its size to the quads
    /// stays the one it was added at. Nothing for an index the layer does
    /// not hold.
    pub fn replace_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tex: usize, width: u32, height: u32, rgba: &[u8]) {
        if tex < self.textures.len() {
            self.replace_picture(device, tex, Picture::rgba(device, queue, width, height, rgba));
        }
    }

    /// Texture `tex` drawn with its texels mixed whatever the HUD's filter: a picture of
    /// the client's own made larger than it is drawn, which the nearest texel would thin.
    pub fn set_smooth(&mut self, tex: usize) {
        if let Some(t) = self.textures.get_mut(tex) {
            t.smooth = true;
        }
    }

    /// `replace_texture` by a picture already on the card.
    pub fn replace_picture(&mut self, device: &wgpu::Device, tex: usize, picture: Arc<Picture>) {
        let Some(t) = self.textures.get(tex) else { return };
        let (logical, font, smooth) = ((t.width, t.height), t.font, t.smooth);
        let at = self.add_picture_as(device, logical, picture, font);
        let mut t = self.textures.pop().expect("just added");
        t.smooth = smooth;
        debug_assert_eq!(at, self.textures.len());
        self.textures[tex] = t;
    }

    /// This layer's own number among every layer made. A texture index is
    /// good only on the layer that made it, and a layer goes with its session
    /// (the next one's HUD makes another), so what keeps an index from frame
    /// to frame (the touch pad's discs) keeps the number with it.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// How many textures the layer holds.
    pub fn texture_count(&self) -> usize {
        self.textures.len()
    }

    /// A texture's size.
    pub fn texture_size(&self, tex: usize) -> (u32, u32) {
        let t = &self.textures[tex];
        (t.width, t.height)
    }

    /// A font, packed into rows of a 2048-wide texture (`pack`). Its index.
    pub fn add_font(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, font: &esf::font::Font) -> usize {
        let (atlas, ah, glyphs) = pack(font, 2048);
        let tex = self.add_texture_as(device, queue, (2048, ah), 2048, ah, &atlas, true);
        self.fonts.push(Font { tex, height: font.height, glyphs, later: None });
        self.fonts.len() - 1
    }

    /// Letters for a font that asked for them (`Font::ask_letters`), its
    /// height tall, onto its pages; the font's own atlas stays as it is.
    pub fn add_letters(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, font: usize, letters: &[esf::font::Glyph]) {
        let Some(h) = self.fonts.get(font).filter(|f| f.asks()).map(|f| f.height) else { return };
        let Some(mut l) = self.fonts[font].later.take() else { return };
        for g in letters {
            let new = || self.add_picture_as(device, (PAGE, PAGE), Picture::clear(device, PAGE, PAGE), true);
            if let Some((tex, at, size, ringed)) = l.place(g, h, new) {
                self.textures[tex]._picture.write(queue, at, size, &ringed);
            }
        }
        self.fonts[font].later = Some(l);
    }

    /// `VIRaster::DrawString`: the glyphs from (x, y), each its width, one
    /// pixel apart, alpha-blended in `color` (`'?'` for a character the
    /// font lacks; nothing when it lacks that too).
    /// In the player's language, looked up whole (`lang`): what is wrapped or
    /// cut before it gets here is looked up there.
    pub fn text(&mut self, font: usize, x: i32, y: i32, color: [f32; 4], s: &[u16]) {
        let t = lang::tr(s);
        let s = t.as_deref().unwrap_or(s);
        let f = &self.fonts[font];
        let h = f.height as f32;
        let mut x0 = x as f32;
        let y0 = y as f32;
        let mut quads = Vec::new();
        for &c in s {
            let Some(Place { tex, uv, width, advance }) = f.find(c) else { return };
            let x1 = x0 + width as f32;
            let from = x0;
            x0 += advance as f32 + 1.0;
            let Some(tex) = tex else { continue };
            quads.push(Quad {
                tex,
                blend: 3,
                pos: [[from, y0], [x1, y0], [x1, y0 + h], [from, y0 + h]],
                uv: [[uv[0], uv[1]], [uv[2], uv[1]], [uv[2], uv[3]], [uv[0], uv[3]]],
                color,
                clip: None,
            });
        }
        for q in quads {
            self.push(q);
        }
    }

    /// `text` drawn `scale` times its size from (x, y): its glyphs, their
    /// widths and the pixel between them all scaled (1 is `text` exactly).
    pub fn text_scaled(&mut self, font: usize, x: f32, y: f32, scale: f32, color: [f32; 4], s: &[u16]) {
        for q in self.text_quads(font, x, y, scale, color, s) {
            self.push(q);
        }
    }

    /// `text_scaled`'s quads, at frame point (x, y) as given: not placed,
    /// cut or pushed (for what floats over the world, `push_whole`'s kind);
    /// none when the font lacks even `'?'`.
    /// In the player's language, as `text`.
    pub fn text_quads(&self, font: usize, x: f32, y: f32, scale: f32, color: [f32; 4], s: &[u16]) -> Vec<Quad> {
        let t = lang::tr(s);
        let s = t.as_deref().unwrap_or(s);
        let f = &self.fonts[font];
        let h = f.height as f32 * scale;
        let mut x0 = x;
        let mut quads = Vec::new();
        for &c in s {
            let Some(Place { tex, uv, width, advance }) = f.find(c) else { return Vec::new() };
            let x1 = x0 + width as f32 * scale;
            if let Some(tex) = tex {
                quads.push(Quad {
                    tex,
                    blend: 3,
                    pos: [[x0, y], [x1, y], [x1, y + h], [x0, y + h]],
                    uv: [[uv[0], uv[1]], [uv[2], uv[1]], [uv[2], uv[3]], [uv[0], uv[3]]],
                    color,
                    clip: None,
                });
            }
            // (added as it always was where nothing is missing, float for float)
            x0 = if advance == width { x1 } else { x0 + advance as f32 * scale } + scale;
        }
        quads
    }

    /// Quads from `first` already have final screen positions and scissors
    /// inside a player-positioned window. Exclude their previous positions
    /// from the retail HUD's end-of-frame edge and overlap adjustments.
    pub fn finish_floating_layer(&mut self, first: usize) {
        self.sided.truncate(self.sided.partition_point(|(i, _)| *i < first));
        self.risen.truncate(self.risen.partition_point(|(i, _)| *i < first));
        self.opaque.truncate(self.opaque.partition_point(|(i, _)| *i < first));
    }

    /// A quad cut only to the target, not to the frame or a viewport: for
    /// what floats over the world, which reaches past the frame's sides in a
    /// wider window. Its place is its own (no `anchor`).
    pub fn push_whole(&mut self, mut q: Quad) {
        q.clip = Some(WHOLE);
        self.quads.push(q);
    }

    /// Where frame point `p` made now lands, as a frame point: `push`'s
    /// placing of a quad's corner (the viewport's corner, then `anchor`,
    /// then `vertical`). For what is picked on the screen later.
    pub fn placed(&self, p: [f32; 2]) -> [f32; 2] {
        let (mut x, mut y) = (p[0], p[1]);
        if let Some([x1, y1, _, _]) = self.viewport {
            x += x1 as f32;
            y += y1 as f32;
        }
        if self.side > 0.0 && self.anchor != Anchor::Middle {
            x = self.anchor.place(x, self.side);
        }
        if self.top > 0.0 && self.anchor.hud() {
            y = self.vertical.place(y, self.top);
        }
        let p = self.hud_scale.point([x, y]);
        [p[0] + self.shift[0], p[1] + self.shift[1]]
    }

    /// A quad, placed in and cut to the current viewport, then moved across
    /// a wider target by `anchor`, or up a taller one by `vertical`.
    pub fn push(&mut self, mut q: Quad) {
        place(&mut q, self.viewport, self.anchor, self.side);
        rise(&mut q, self.anchor, self.vertical, self.top);
        self.hud_scale.quad(&mut q);
        shift(&mut q, self.shift);
        note(self.quads.len(), &q, self.anchor, self.side, &mut self.sided, &mut self.opaque);
        if let Some(dy) = rose(self.anchor, self.vertical, self.top) {
            self.risen.push((self.quads.len(), dy));
        }
        self.quads.push(q);
    }

    /// Draws the frame's quads into `pass` (a `size` target) and keeps them
    /// (the caller clears `quads` when it rebuilds them).
    pub fn draw<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, size: (u32, u32)) {
        self.draw_range(device, pass, size, 0..self.quads.len());
    }

    /// The ranges `draw` covers: every quad, less those `lifted` (drawn
    /// later, over the map, by `draw_range`).
    pub fn unlifted(&self) -> [std::ops::Range<usize>; 2] {
        let n = self.quads.len();
        match &self.lifted {
            Some(r) => [0..r.start.min(n), r.end.min(n)..n],
            None => [0..n, n..n],
        }
    }

    /// `draw`, less the quads `lifted`.
    pub fn draw_unlifted<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, size: (u32, u32)) {
        for r in self.unlifted() {
            self.draw_range(device, pass, size, r);
        }
    }

    /// `draw`, for the quads in `range` only (around a window's 3D, `split`).
    pub fn draw_range<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, size: (u32, u32), range: std::ops::Range<usize>) {
        let range = range.start.min(self.quads.len())..range.end.min(self.quads.len());
        self.draw_quads(device, pass, size, &self.quads[range]);
    }

    /// `draw`, for `quads`, already placed, in this layer's textures.
    pub fn draw_quads<'a>(&'a self, device: &wgpu::Device, pass: &mut wgpu::RenderPass<'a>, size: (u32, u32), quads: &[Quad]) {
        if quads.is_empty() {
            return;
        }
        let (tw, th) = (size.0 as f32, size.1 as f32);
        let (ox, oy, sx, sy) = frame(size);
        let hud = hud_filter();
        let mut v = Vec::with_capacity(quads.len() * 6);
        for q in quads {
            let rect = q.uv.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, t| [r[0].min(t[0]), r[1].min(t[1]), r[2].max(t[0]), r[3].max(t[1])]);
            // a font's quad as its filter draws it (`ringed`), with no bias:
            // that picks a nearest texel, and a font's mixes are its filter's;
            // under the HUD's Sharp the others' with none either, a whole
            // scale's pixel centres then on their texels' (the nearest texel)
            let t = &self.textures[q.tex];
            let (q, bias) = match (t.font, hud) {
                _ if t.smooth => (*q, 0.0),
                (true, _) => (ringed(q, t.width, t.height), 0.0),
                (false, HudFilter::Sharp) => (*q, 0.0),
                (false, HudFilter::Nearest) => (*q, SAMPLE_BIAS),
            };
            let p = |i: usize| Vertex {
                pos: [(ox + (q.pos[i][0] - bias) * sx) / tw * 2.0 - 1.0, 1.0 - (oy + (q.pos[i][1] - bias) * sy) / th * 2.0],
                uv: q.uv[i],
                color: q.color,
                rect,
            };
            v.extend([p(0), p(1), p(2), p(0), p(2), p(3)]);
        }
        let buf = device.buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("ui"), contents: bytemuck::cast_slice(&v), usage: wgpu::BufferUsages::VERTEX });
        pass.set_vertex_buffer(0, buf.slice(..));
        self.retire.keep(buf);
        // Runs of one texture, blend mode and viewport, in order.
        let mut i = 0;
        while i < quads.len() {
            let (tex, blend, clip) = (quads[i].tex, quads[i].blend, quads[i].clip);
            let mut j = i;
            while j < quads.len() && quads[j].tex == tex && quads[j].blend == blend && quads[j].clip == clip {
                j += 1;
            }
            let [x0, y0, x1, y1] = clip.unwrap_or([0, 0, SCREEN_W as i32, SCREEN_H as i32]);
            let px = |v: i32, o: f32, k: f32, max: u32| (o + v as f32 * k).clamp(0.0, max as f32) as u32;
            let (a, b) = (px(x0, ox, sx, size.0), px(y0, oy, sy, size.1));
            let (c, d) = (px(x1, ox, sx, size.0), px(y1, oy, sy, size.1));
            if c <= a || d <= b {
                i = j;
                continue;
            }
            pass.set_scissor_rect(a, b, c - a, d - b);
            // a font's quads through its filter, the rest through the HUD's
            let t = &self.textures[tex];
            let (pipelines, bg, filter) = match (t.font, text_filter(), hud) {
                _ if t.smooth => (&self.smooth, &t.filtered, 2),
                (true, TextFilter::Sharp, _) => (&self.sharp, &t.filtered, 1),
                (true, TextFilter::Smooth, _) => (&self.smooth, &t.filtered, 2),
                (false, _, HudFilter::Sharp) => (&self.art_sharp, &t.filtered, 3),
                (false, _, HudFilter::Nearest) => (&self.pipelines, &t.bg, 0),
            };
            let mode = blend.min(4) as usize;
            pass.set_pipeline(match is_covering() {
                false => &pipelines[mode],
                true => self.cover(device, filter, mode),
            });
            pass.set_bind_group(0, bg, &[]);
            pass.draw((i * 6) as u32..(j * 6) as u32, 0..1);
            i = j;
        }
        pass.set_scissor_rect(0, 0, size.0, size.1);
    }
}

#[cfg(test)]
mod tests {
    use super::{Anchor, HudFilter, HudScale, Quad, TextFilter, Ui, Vertical, WHOLE, note, pack, place, rise, rose, settle, settle_along, shift, side, top, viewport_of};

    /// A glyph `w` wide and 3 tall: every texel ink of colour `c` but its
    /// middle row's first, clear.
    fn glyph(code: u16, w: u8, c: [u8; 3]) -> esf::font::Glyph {
        let mut rgba = Vec::new();
        for y in 0..3 {
            for x in 0..w {
                rgba.extend(if y == 1 && x == 0 { [0, 0, 0, 0] } else { [c[0], c[1], c[2], 255] });
            }
        }
        esf::font::Glyph { code, width: w, rgba }
    }

    /// Whether every texel of the ring round `r` (x0, y0, x1, y1 exclusive)
    /// in a `width`-wide atlas is clear.
    fn ring_clear(atlas: &[u8], width: u32, r: [u32; 4]) -> bool {
        let a = |x: u32, y: u32| atlas[((y * width + x) * 4 + 3) as usize];
        (r[0] - 1..=r[2]).all(|x| a(x, r[1] - 1) == 0 && a(x, r[3]) == 0) && (r[1] - 1..=r[3]).all(|y| a(r[0] - 1, y) == 0 && a(r[2], y) == 0)
    }

    /// What `draw` leaves in a 32x32 target cleared to `clear`.
    fn drawn<'a>(device: &wgpu::Device, queue: &wgpu::Queue, clear: [f64; 4], draw: impl FnOnce(&mut wgpu::RenderPass<'a>)) -> Vec<u8> {
        let size = wgpu::Extent3d { width: 32, height: 32, depth_or_array_layers: 1 };
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        let target = device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: crate::TARGET_FORMAT, usage, view_formats: &[] });
        let depth = crate::depth_view(device, 32, 32);
        let mut enc = device.create_command_encoder(&Default::default());
        let [r, g, b, a] = clear;
        let pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
            ..Default::default()
        });
        let mut pass: wgpu::RenderPass<'a> = pass.forget_lifetime();
        draw(&mut pass);
        drop(pass);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 32 * 256, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        enc.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(32) } }, size);
        queue.submit([enc.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        crate::read_mapped(&buffer).expect("mapped").chunks(256).flat_map(|row| row[..128].to_vec()).collect()
    }

    /// The most a colour of `draw`'s differs, in 1/255s, drawn into a layer of
    /// its own (`covering`, or as over a frame) and laid over `behind` after,
    /// from drawn straight over it.
    fn apart<'a>(device: &wgpu::Device, queue: &wgpu::Queue, behind: [f64; 3], covering: bool, draw: &dyn Fn(&mut wgpu::RenderPass<'a>)) -> f64 {
        let [r, g, b] = behind;
        let straight = drawn(device, queue, [r, g, b, 1.0], |p| draw(p));
        let layer = drawn(device, queue, [0.0; 4], |p| if covering { super::covering(|| draw(p)) } else { draw(p) });
        assert!(behind == [0.0; 3] || straight.chunks(4).any(|p| (0..3).any(|k| (p[k] as f64 - behind[k] * 255.0).abs() > 20.0)), "nothing drawn");
        straight.chunks(4).zip(layer.chunks(4)).flat_map(|(s, l)| (0..3).map(move |k| (s[k] as f64 - (l[k] as f64 + (255.0 - l[3] as f64) * behind[k]).min(255.0).round()).abs())).fold(0.0, f64::max)
    }

    /// Every blend mode under every filter, the labels and the map: drawn into
    /// a layer of its own and laid over a picture after, it is what drawing
    /// straight over the picture gives, whatever the picture. Subtract (2) is
    /// that only over what the layer itself hides whole, or a grey over white;
    /// over the rest it dims by its strength instead. The control: the layer
    /// drawn as over a frame, its alpha never written, is far off in each.
    /// Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn a_layer_drawn_apart_covers_what_it_would_straight() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut ui = Ui::new(&device, crate::TARGET_FORMAT, crate::DEPTH_FORMAT);
        // sixteen colours and alphas, clear to whole; greys of the same
        let px = |grey: bool| (0..16u8).flat_map(|i| if grey { [i * 9, i * 9, i * 9, i * 17] } else { [255 - i * 16, i * 15, i.wrapping_mul(71) % 200, i * 17] }).collect::<Vec<u8>>();
        let art = ui.add_texture(&device, &queue, 4, 4, &px(false));
        let greys = ui.add_texture(&device, &queue, 4, 4, &px(true));
        let font = esf::font::Font { id: 0, height: 3, glyphs: vec![glyph(65, 3, [250, 120, 30])] };
        let letters = ui.add_font(&device, &queue, &font);
        let letters = ui.fonts[letters].tex;
        let quad = |tex, blend, x: [f32; 2], color| Quad { tex, blend, pos: [[x[0], 0.0], [x[1], 0.0], [x[1], 448.0], [x[0], 448.0]], uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], color, clip: None };
        let behinds = [[0.0; 3], [1.0; 3], [0.2, 0.7, 0.45]];
        let worst = |ui: &Ui, behinds: &[[f64; 3]], covering| behinds.iter().map(|&b| apart(&device, &queue, b, covering, &|p| ui.draw(&device, p, (32, 32)))).fold(0.0, f64::max);
        // half of it over a part-clear backdrop, itself drawn over an opaque strip
        let tint = [1.0, 0.9, 0.8, 0.95];
        let (hud, text) = (super::hud_filter(), super::text_filter());
        for (tex, sharp) in [(art, false), (art, true), (letters, false), (letters, true)] {
            super::set_hud_filter(if sharp { HudFilter::Sharp } else { HudFilter::Nearest });
            super::set_text_filter(if sharp { TextFilter::Sharp } else { TextFilter::Smooth });
            let what = |mode: u8| format!("mode {mode}, texture {tex}, sharp {sharp}");
            for mode in [0, 1, 3, 4] {
                ui.quads = vec![quad(art, 0, [0.0, 200.0], [1.0; 4]), quad(art, 3, [100.0, 420.0], [0.4, 0.4, 0.4, 0.8]), quad(tex, mode, [0.0, 640.0], tint)];
                // (an added light past white over the picture is lost there
                // alike, but not the backdrop's half of it: a darker add)
                if mode == 1 {
                    ui.quads[2].color = [0.3, 0.3, 0.3, 0.5];
                }
                let (off, control) = (worst(&ui, &behinds, true), worst(&ui, &behinds, false));
                assert!(off <= 2.0, "{}: {off}", what(mode));
                assert!(control > 20.0, "the control, {}: {control}", what(mode));
            }
            // subtract: over the layer's own opaque part, whatever is behind
            let solid = quad(ui_white(&mut ui, &device, &queue), 0, [0.0, 640.0], [0.8, 0.9, 0.7, 1.0]);
            ui.quads = vec![solid, quad(tex, 2, [0.0, 640.0], tint)];
            assert!(worst(&ui, &behinds, true) <= 2.0, "{}: {}", what(2), worst(&ui, &behinds, true));
            assert!(worst(&ui, &behinds, false) > 20.0, "the control, {}", what(2));
        }
        super::set_hud_filter(HudFilter::Nearest);
        // and a grey over nothing before white; before a darker picture it
        // takes too little, never too much
        ui.quads = vec![quad(greys, 2, [0.0, 640.0], [1.0; 4])];
        assert!(worst(&ui, &behinds[1..2], true) <= 2.0);
        assert!(worst(&ui, &behinds[1..2], false) > 20.0, "the control, a subtract over white");
        assert!(worst(&ui, &behinds[2..], true) > 20.0, "the exception is one");
        super::set_hud_filter(hud);
        super::set_text_filter(text);

        let mut labels = crate::text::Text::new(&device, &queue, crate::TARGET_FORMAT, crate::DEPTH_FORMAT, &font);
        let label = |x: f32, color| crate::text::Label { at: [x, 0.0, 0.0], color, text: "AAA".into(), size: 60.0 };
        labels.labels = vec![label(-0.2, [0.9, 0.5, 0.3, 0.6]), label(0.2, [0.2, 1.0, 0.6, 0.7])];
        let mut map = crate::map::MapLayer::new(&device, crate::TARGET_FORMAT);
        let tex = map.texture(&device, 4, 4, 1);
        map.write(&queue, tex, [0, 0], 4, 4, &px(false));
        map.quads = [[0.0, 0.0, 24.0, 24.0], [8.0, 8.0, 32.0, 32.0]].map(|r| crate::map::MapQuad::rect(tex, r, [0.0, 0.0, 1.0, 1.0], [1.0, 0.8, 0.9, 0.9])).to_vec();
        for behind in behinds {
            for what in ["labels", "map"] {
                let draw: &dyn Fn(&mut _) = if what == "labels" { &|p| labels.draw(&device, p, (32, 32)) } else { &|p| map.draw(&device, p, (32, 32)) };
                let off = apart(&device, &queue, behind, true, draw);
                assert!(off <= 2.0, "{what}: {off}");
                if behind != [0.0; 3] {
                    let control = apart(&device, &queue, behind, false, draw);
                    assert!(control > 20.0, "the control, {what}: {control}");
                }
            }
        }
    }

    /// A white texel's texture.
    fn ui_white(ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue) -> usize {
        ui.add_texture(device, queue, 1, 1, &[255; 4])
    }

    /// Each glyph is its own texels, at its rectangle, inside a clear ring
    /// (rows filled to the atlas's last column included), the clear texels
    /// next to its ink of the ink's colour; a code's first glyph is kept.
    /// The control: ink planted in a ring is seen.
    #[test]
    fn a_packed_glyph_keeps_a_clear_ring_of_its_inks_colour() {
        let red = [200, 10, 10];
        // the first two fill a 16-wide row, ring and all (1 + 6 + 2 + 6 + 1)
        let font = esf::font::Font { id: 1, height: 3, glyphs: vec![glyph(65, 6, red), glyph(66, 6, [10, 200, 10]), glyph(67, 1, [10, 10, 200]), glyph(68, 5, red), glyph(65, 2, [0, 0, 0])] };
        let (atlas, ah, glyphs) = pack(&font, 16);
        assert_eq!(ah, 2 * 5, "two rows of 3, each glyph's ring above and below");
        assert_eq!(glyphs[&65].0, 6, "a code's first glyph");
        for (k, g) in font.glyphs.iter().take(4).enumerate() {
            let uv = glyphs[&g.code].1;
            let r = [(uv[0] * 16.0).round() as u32, (uv[1] * ah as f32).round() as u32, (uv[2] * 16.0).round() as u32, (uv[3] * ah as f32).round() as u32];
            assert_eq!((r[2] - r[0], r[3] - r[1]), (g.width as u32, 3), "glyph {k}");
            for y in 0..3 {
                for x in 0..g.width as u32 {
                    let (d, s) = ((((r[1] + y) * 16 + r[0] + x) * 4) as usize, ((y * g.width as u32 + x) * 4) as usize);
                    let ink = g.rgba.chunks(4).find(|t| t[3] != 0).unwrap();
                    let want = if g.rgba[s + 3] == 0 { [ink[0], ink[1], ink[2], 0] } else { [g.rgba[s], g.rgba[s + 1], g.rgba[s + 2], 255] };
                    assert_eq!(atlas[d..d + 4], want, "glyph {k} texel {x},{y}: its own, a clear one of its ink's colour");
                }
            }
            assert!(ring_clear(&atlas, 16, r), "glyph {k}'s ring");
            let left = (((r[1] + 1) * 16 + r[0] - 1) * 4) as usize;
            let ink = g.rgba.chunks(4).find(|t| t[3] != 0).unwrap();
            assert_eq!(atlas[left..left + 3], ink[..3], "glyph {k}: the ring by its ink takes its colour");
        }
        let uv = glyphs[&66].1;
        assert_eq!((uv[2] * 16.0).round() as u32, 15, "the second glyph's ring is the row's last column");
        assert_eq!((glyphs[&67].1[1] * ah as f32).round() as u32, 6, "the third glyph on the next row");
        // the control
        let r = [1, 1, 7, 4];
        let mut planted = atlas.clone();
        planted[((4 * 16 + 3) * 4 + 3) as usize] = 255;
        assert!(ring_clear(&atlas, 16, r) && !ring_clear(&planted, 16, r), "ink in the ring is seen");
    }

    fn quad(x0: f32, x1: f32) -> Quad {
        Quad { tex: 0, blend: 0, pos: [[x0, 10.0], [x1, 10.0], [x1, 20.0], [x0, 20.0]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None }
    }

    #[test]
    fn hud_scale_moves_quads_and_scissors_about_the_same_corner() {
        let mut q = quad(100.0, 200.0);
        q.clip = Some([120, 10, 190, 20]);
        let scale = HudScale { origin: [640.0, 0.0], factor: 0.5 };
        scale.quad(&mut q);
        assert_eq!(q.pos[0], [370.0, 5.0]);
        assert_eq!(q.clip, Some([380, 5, 415, 10]));
        let original = q.pos;
        HudScale::IDENTITY.quad(&mut q);
        assert_eq!(q.pos, original);
        q.clip = Some(WHOLE);
        scale.quad(&mut q);
        assert_eq!(q.clip, Some(WHOLE));
    }

    #[test]
    fn a_target_shows_whole_frame_pixels_beyond_the_frame_only_when_wider() {
        assert_eq!(side((640, 480)), 0.0);
        assert_eq!(side((1280, 960)), 0.0);
        assert_eq!(side((540, 960)), 0.0);
        // 16:9: the frame is 720 of 960 at 9/8 a pixel, 120 / 1.125 beyond each side
        assert_eq!(side((960, 540)), 106.0);
        assert_eq!(side((1920, 1080)), 106.0);
        assert_eq!(side((2560, 1080)), 248.0);
    }

    #[test]
    fn a_four_by_three_target_places_every_anchor_as_the_frame() {
        for a in [Anchor::Middle, Anchor::Left, Anchor::Right, Anchor::Span(-1, 202), Anchor::Wide, Anchor::Frame] {
            let (mut q, mut v) = (quad(5.0, 25.0), quad(5.0, 25.0));
            place(&mut q, None, a, 0.0);
            assert_eq!((q.pos, q.clip), (quad(5.0, 25.0).pos, None), "{a:?}");
            place(&mut v, Some([100, 200, 299, 259]), a, 0.0);
            assert_eq!(v.pos[0], [105.0, 210.0], "{a:?}");
            assert_eq!(v.clip, Some([100, 200, 300, 260]), "{a:?}");
        }
    }

    #[test]
    fn an_anchored_quad_keeps_its_distance_from_its_side() {
        let s = 106.0;
        let mut l = quad(10.0, 69.0);
        place(&mut l, None, Anchor::Left, s);
        assert_eq!([l.pos[0][0], l.pos[1][0]], [10.0 - s, 69.0 - s]);
        // cut to the frame moved with it: the target's left side, the
        // fraction of a pixel past the whole ones too
        assert_eq!(l.clip, Some([-107, 0, 534, 448]));
        let mut r = quad(430.0, 592.0);
        place(&mut r, Some([400, 20, 599, 59]), Anchor::Right, s);
        assert_eq!([r.pos[0][0], r.pos[1][0]], [830.0 + s, 992.0 + s]);
        assert_eq!(r.clip, Some([506, 20, 706, 60]));
        // the middle stays the frame's
        let mut m = quad(300.0, 340.0);
        place(&mut m, None, Anchor::Middle, s);
        assert_eq!((m.pos[0][0], m.clip), (300.0, None));
        // wide: placed as the frame, cut to the target's sides
        let mut w = quad(176.0 - s, 451.0 + s);
        place(&mut w, None, Anchor::Wide, s);
        assert_eq!([w.pos[0][0], w.pos[1][0]], [176.0 - s, 451.0 + s]);
        assert_eq!(w.clip, Some([-107, 0, 747, 448]));
    }

    /// A backdrop the frame's whole width runs the target's, its texture at
    /// its own scale (one texel a pixel, mirrored or not); a quad short of
    /// either side, under a viewport or on a 4:3 target stays as made.
    #[test]
    fn a_quad_the_frames_whole_width_runs_the_targets() {
        let s = 106.0;
        let mut b = quad(-1.0, 641.0);
        b.uv = [[0.0, 0.0], [642.0 / 64.0, 0.0], [642.0 / 64.0, 1.0], [0.0, 1.0]];
        place(&mut b, None, Anchor::Middle, s);
        assert_eq!([b.pos[0][0], b.pos[1][0], b.pos[2][0], b.pos[3][0]], [-108.0, 748.0, 748.0, -108.0]);
        let texel = 1.0 / 64.0;
        assert_eq!(b.uv[0], [-107.0 * texel, 0.0]);
        assert_eq!(b.uv[1][0], (642.0 + 107.0) * texel);
        assert_eq!(b.uv[3], [-107.0 * texel, 1.0]);
        assert!(b.clip.is_some_and(|c| c[0] < -1000 && c[2] > 1000), "cut to the target, {:?}", b.clip);
        // mirrored (u runs back)
        let mut m = quad(0.0, 640.0);
        m.uv = [[10.0, 0.0], [0.0, 0.0], [0.0, 1.0], [10.0, 1.0]];
        place(&mut m, None, Anchor::Middle, s);
        assert_eq!((m.uv[0][0], m.uv[1][0]), (10.0 + 107.0 / 64.0, -107.0 / 64.0));
        // the controls
        for (x0, x1, vp, side) in [(-1.0, 639.0, None, s), (1.0, 641.0, None, s), (-1.0, 641.0, Some([0, 0, 639, 447]), s), (-1.0, 641.0, None, 0.0)] {
            let mut q = quad(x0, x1);
            place(&mut q, vp, Anchor::Middle, side);
            assert_eq!([q.pos[0][0], q.pos[1][0]], [x0, x1], "{x0}..{x1} {vp:?} {side}");
        }
    }

    /// Under `Frame` a quad stays the frame's, cut to it: the frame's whole
    /// width too (the start menu's band), where the same quad with the frame
    /// (`Middle`) runs the target's (the control); a post at its edge stays
    /// at the edge.
    #[test]
    fn a_quad_kept_four_by_three_stays_the_frames() {
        let s = 106.0;
        let mut band = quad(-1.0, 641.0);
        place(&mut band, None, Anchor::Frame, s);
        assert_eq!(([band.pos[0][0], band.pos[1][0]], band.clip), ([-1.0, 641.0], None));
        let mut wide = quad(-1.0, 641.0);
        place(&mut wide, None, Anchor::Middle, s);
        assert_eq!([wide.pos[0][0], wide.pos[1][0]], [-108.0, 748.0]);
        let mut post = quad(629.0, 640.0);
        place(&mut post, None, Anchor::Frame, s);
        assert_eq!(([post.pos[0][0], post.pos[1][0]], post.clip), ([629.0, 640.0], None));
    }

    /// A window kept 4:3 (`Frame`) leaves the HUD at the target's sides,
    /// the compass included, even under art the frame's whole height and
    /// width (the user, 2026-10-23: "dont make compass hide"); the same
    /// backdrop made with the frame (`Middle`, a full-screen window's) takes
    /// the compass back under it (the control).
    #[test]
    fn a_window_kept_four_by_three_leaves_the_hud_at_the_sides() {
        let s = 106.0;
        let compass = (10.0, 69.0, 15.0, 84.0, 0, 1.0, Anchor::Left);
        let gauges = (69.0, 205.0, 36.0, 46.0, 0, 1.0, Anchor::Left);
        let band = (-1.0, 641.0, -1.0, 47.0, 0, 1.0, Anchor::Frame);
        let panel = (-1.0, 175.0, 48.0, 313.0, 0, 1.0, Anchor::Frame);
        let q = layer(s, &[compass, gauges, band, panel]);
        assert_eq!((q[0].pos[0][0], q[1].pos[0][0]), (10.0 - s, 69.0 - s), "the compass and the gauges at the side");
        assert_eq!([q[2].pos[0][0], q[2].pos[1][0]], [-1.0, 641.0], "the band the frame's");
        let whole = (-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Frame);
        assert_eq!(layer(s, &[compass, whole])[0].pos[0][0], 10.0 - s);
        let backdrop = (-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Middle);
        assert_eq!(layer(s, &[compass, backdrop])[0].pos[0][0], 10.0);
    }

    /// The whole screen set as the viewport (what `VIUITextScroll` leaves:
    /// it saves the viewport, cuts to its window and sets it back) is no
    /// viewport, so a backdrop the frame's width made after it still runs the
    /// target's; a smaller viewport stays one.
    #[test]
    fn the_whole_screen_set_back_is_no_viewport() {
        assert_eq!(viewport_of([0, 0, 639, 447]), None);
        assert_eq!(viewport_of([10, 20, 300, 400]), Some([10, 20, 300, 400]));
        assert_eq!(viewport_of([0, 0, 640, 448]), Some([0, 0, 640, 448]));
        let s = 106.0;
        let mut b = quad(-1.0, 641.0);
        place(&mut b, viewport_of([0, 0, 639, 447]), Anchor::Middle, s);
        assert_eq!([b.pos[0][0], b.pos[1][0]], [-108.0, 748.0]);
        // control: kept as a viewport (before 2026-10-21) the backdrop
        // stayed the frame's, the world showing at its sides
        let mut k = quad(-1.0, 641.0);
        place(&mut k, Some([0, 0, 639, 447]), Anchor::Middle, s);
        assert_eq!([k.pos[0][0], k.pos[1][0]], [-1.0, 641.0]);
    }

    /// On a 4:3 target neither change moves a pixel: a viewport set back to
    /// the whole screen cuts to the frame as no viewport does, and nothing is
    /// moved to a side for a window to take back.
    #[test]
    fn a_four_by_three_target_is_the_games_whatever_the_viewport() {
        for vp in [None, Some([0, 0, 639, 447]), viewport_of([0, 0, 639, 447])] {
            let mut q = quad(-1.0, 641.0);
            place(&mut q, vp, Anchor::Middle, 0.0);
            assert_eq!([q.pos[0][0], q.pos[1][0]], [-1.0, 641.0]);
            assert_eq!(q.clip.unwrap_or([0, 0, 640, 448]), [0, 0, 640, 448], "{vp:?}");
        }
        let compass = (10.0, 69.0, 15.0, 84.0, 0, 1.0, Anchor::Left);
        let edit = (17.0, 468.0, 28.0, 140.0, 0, 1.0, Anchor::Middle);
        let backdrop = (-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Middle);
        assert_eq!(layer(0.0, &[compass, edit])[0].pos[0], [10.0, 15.0]);
        assert_eq!(layer(0.0, &[compass, backdrop])[0].pos[0], [10.0, 15.0]);
    }

    #[test]
    fn a_span_is_one_stretch_so_tiles_stay_edge_to_edge_and_reach_the_right_piece() {
        // The chat backdrop: the HUD's piece at -1..202 (tiled as BlitRect
        // tiles 64-wide art), the chat's at 200..642 with the right side.
        let s = 213.0;
        let a = Anchor::Span(-1, 202);
        let edges = [-1.0, 63.0, 127.0, 191.0, 202.0];
        let mut tiles: Vec<Quad> = edges.windows(2).map(|e| quad(e[0], e[1])).collect();
        for t in &mut tiles {
            place(t, None, a, s);
        }
        for w in tiles.windows(2) {
            assert_eq!(w[0].pos[1][0], w[1].pos[0][0]);
        }
        assert_eq!(tiles[0].pos[0][0], -1.0 - s);
        let mut chat = quad(200.0, 642.0);
        place(&mut chat, None, Anchor::Right, s);
        let end = tiles.last().unwrap().pos[1][0];
        assert!(end >= chat.pos[0][0] && end - chat.pos[0][0] == 2.0, "{end} vs {}", chat.pos[0][0]);
        // each tile stretched on its own would leave the strip in pieces
        let mut alone = quad(63.0, 127.0);
        place(&mut alone, None, Anchor::Span(63, 127), s);
        assert_ne!(alone.pos[0][0], tiles[1].pos[0][0]);
    }

    /// Quads made as `Ui::push` makes them (each `(x0, x1, y0, y1, blend,
    /// alpha, anchor)`), then `Ui::end`'s settling; their left edges.
    fn layer(side: f32, made: &[(f32, f32, f32, f32, u8, f32, Anchor)]) -> Vec<Quad> {
        let (mut quads, mut sided, mut opaque) = (Vec::new(), Vec::new(), Vec::new());
        for &(x0, x1, y0, y1, blend, alpha, a) in made {
            let mut q = Quad { tex: 0, blend, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv: [[0.0; 2]; 4], color: [1.0, 1.0, 1.0, alpha], clip: None };
            place(&mut q, None, a, side);
            note(quads.len(), &q, a, side, &mut sided, &mut opaque);
            quads.push(q);
        }
        settle(&mut quads, &sided, &opaque);
        quads
    }

    #[test]
    fn a_menu_takes_back_under_it_the_pieces_it_covers_on_a_four_by_three_screen() {
        let s = 106.0;
        // the compass, then a full-screen window's backdrop (642x332 at -1,-1)
        let compass = (10.0, 69.0, 15.0, 84.0, 0, 1.0, Anchor::Left);
        let backdrop = (-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Middle);
        let q = layer(s, &[compass, backdrop]);
        assert_eq!(q[0].pos[0], [10.0, 15.0]);
        assert_eq!(q[0].clip, Some([0, 0, 640, 448]));
        // the target's bar below it stays at the side, and so does the chat box at the right
        let target = (20.0, 194.0, 373.0, 399.0, 3, 1.0, Anchor::Left);
        let chat = (191.0, 653.0, 380.0, 449.0, 3, 1.0, Anchor::Right);
        let q = layer(s, &[target, chat, backdrop]);
        assert_eq!((q[0].pos[0][0], q[1].pos[0][0]), (20.0 - s, 191.0 + s));
        // nothing moves on a 4:3 screen
        let q = layer(0.0, &[compass, backdrop]);
        assert_eq!((q[0].pos[0][0], q[0].clip), (10.0, None));
    }

    /// A box over a piece's 4:3 place leaves it at its side: only a
    /// full-screen window, whose backdrop is the frame's whole width, takes
    /// it back. F3 2026-10-21: the say box (`VIWndEdit` at the top) took the
    /// compass and the gauges back under itself, off the window's edge.
    #[test]
    fn a_box_leaves_the_hud_at_the_sides() {
        let s = 213.0;
        let compass = (10.0, 69.0, 15.0, 84.0, 0, 1.0, Anchor::Left);
        let gauges = (72.0, 130.0, 30.0, 70.0, 0, 1.0, Anchor::Left);
        // the say box's frame, opaque, over both on a 4:3 screen
        let edit = (17.0, 468.0, 28.0, 140.0, 0, 1.0, Anchor::Middle);
        let q = layer(s, &[compass, gauges, edit]);
        assert_eq!((q[0].pos[0][0], q[1].pos[0][0]), (10.0 - s, 72.0 - s));
        // a full-screen window's backdrop still takes them back (its own
        // runs the target's width over the sides)
        let backdrop = (-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Middle);
        let q = layer(s, &[compass, gauges, edit, backdrop]);
        assert_eq!((q[0].pos[0][0], q[1].pos[0][0]), (10.0, 72.0));
        // one under the whole screen's viewport (cut to the frame, not
        // widened) is still a full-screen window's
        let mut quads = vec![Quad { tex: 0, blend: 0, pos: [[10.0, 15.0], [69.0, 15.0], [69.0, 84.0], [10.0, 84.0]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None }];
        let mut b = Quad { tex: 0, blend: 0, pos: [[-1.0, -1.0], [641.0, -1.0], [641.0, 331.0], [-1.0, 331.0]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None };
        let (mut sided, mut opaque) = (Vec::new(), Vec::new());
        place(&mut quads[0], None, Anchor::Left, s);
        note(0, &quads[0], Anchor::Left, s, &mut sided, &mut opaque);
        place(&mut b, Some([0, 0, 639, 447]), Anchor::Middle, s);
        note(1, &b, Anchor::Middle, s, &mut sided, &mut opaque);
        quads.push(b);
        settle(&mut quads, &sided, &opaque);
        assert_eq!(quads[0].pos[0][0], 10.0);
    }

    #[test]
    fn only_an_opaque_window_made_after_a_piece_covers_it() {
        let s = 106.0;
        let compass = (10.0, 69.0, 15.0, 84.0, 0, 1.0, Anchor::Left);
        // a box that leaves the corner alone (the options)
        let boxed = layer(s, &[compass, (120.0, 520.0, 100.0, 330.0, 0, 1.0, Anchor::Middle)]);
        assert_eq!(boxed[0].pos[0][0], 10.0 - s);
        // a backdrop drawn before the piece is under it, not over it
        let before = layer(s, &[(-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Middle), compass]);
        assert_eq!(before[1].pos[0][0], 10.0 - s);
        // a translucent box does not hide it; one blended at full alpha does
        let dim = layer(s, &[compass, (-1.0, 641.0, -1.0, 331.0, 3, 0.75, Anchor::Middle)]);
        assert_eq!(dim[0].pos[0][0], 10.0 - s);
        let full = layer(s, &[compass, (-1.0, 641.0, -1.0, 331.0, 3, 1.0, Anchor::Middle)]);
        assert_eq!(full[0].pos[0][0], 10.0);
        // a piece of another side is no window
        let sided = layer(s, &[compass, (-1.0, 641.0, -1.0, 331.0, 0, 1.0, Anchor::Right)]);
        assert_eq!(sided[0].pos[0][0], 10.0 - s);
    }

    #[test]
    fn a_target_shows_whole_frame_pixels_above_and_below_only_when_narrower() {
        assert_eq!(top((640, 480)), 0.0);
        assert_eq!(top((1920, 1080)), 0.0);
        assert_eq!(top((640, 448)), 0.0);
        // two windows side by side: the frame 798 by 598.5 of 828, 114.75
        // above it at 1.336 a frame pixel
        assert_eq!(top((798, 828)), 85.0);
        // a phone held upright (9:16)
        assert_eq!(top((540, 960)), 306.0);
        // and the sides then show nothing beyond the frame
        assert_eq!((side((798, 828)), side((540, 960))), (0.0, 0.0));
    }

    /// A HUD piece's quad (made under `Left` or `Right`) in a taller target
    /// keeps its distance from the top or the bottom, its cut moved with it
    /// to the target's edge (past the whole frame pixels, the fraction of
    /// one too); `Middle` leaves it with the frame.
    #[test]
    fn a_hud_piece_keeps_its_distance_from_the_top_or_the_bottom() {
        let t = 85.0;
        let mut compass = quad(10.0, 69.0);
        place(&mut compass, None, Anchor::Left, 0.0);
        rise(&mut compass, Anchor::Left, Vertical::Top, t);
        assert_eq!([compass.pos[0], compass.pos[2]], [[10.0, 10.0 - t], [69.0, 20.0 - t]]);
        assert_eq!(compass.clip, Some([0, -86, 640, 363]));
        let mut target = quad(20.0, 194.0);
        place(&mut target, Some([0, 300, 300, 420]), Anchor::Left, 0.0);
        rise(&mut target, Anchor::Left, Vertical::Bottom, t);
        assert_eq!(target.pos[0], [20.0, 310.0 + t]);
        assert_eq!(target.clip, Some([0, 385, 301, 506]));
        let mut chat = quad(191.0, 653.0);
        place(&mut chat, None, Anchor::Right, 0.0);
        rise(&mut chat, Anchor::Right, Vertical::Bottom, t);
        assert_eq!((chat.pos[0], chat.clip), ([191.0, 10.0 + t], Some([0, 85, 640, 448 + 86])));
        let mut middle = quad(300.0, 340.0);
        place(&mut middle, None, Anchor::Left, 0.0);
        rise(&mut middle, Anchor::Left, Vertical::Middle, t);
        assert_eq!((middle.pos[0], middle.clip), ([300.0, 10.0], None));
        assert_eq!(rose(Anchor::Left, Vertical::Top, t), Some(-t));
        assert_eq!(rose(Anchor::Right, Vertical::Bottom, t), Some(t));
        assert_eq!(rose(Anchor::Left, Vertical::Middle, t), None);
    }

    /// The frame's own quads never rise (the boxes, the menus, a window kept
    /// 4:3, a band across the whole target), whatever `vertical` is left at;
    /// and a target 4:3 or wider moves nothing up or down (the control:
    /// the same piece rises in a taller one).
    #[test]
    fn only_a_hud_piece_rises_and_only_in_a_taller_target() {
        for a in [Anchor::Middle, Anchor::Frame, Anchor::Wide] {
            let mut q = quad(5.0, 25.0);
            rise(&mut q, a, Vertical::Top, 85.0);
            assert_eq!((q.pos, q.clip), (quad(5.0, 25.0).pos, None), "{a:?}");
            assert_eq!(rose(a, Vertical::Bottom, 85.0), None, "{a:?}");
        }
        for (a, s) in [(Anchor::Left, 0.0), (Anchor::Right, 0.0), (Anchor::Left, 106.0), (Anchor::Right, 106.0)] {
            let (mut q, mut want) = (quad(5.0, 25.0), quad(5.0, 25.0));
            place(&mut q, None, a, s);
            place(&mut want, None, a, s);
            rise(&mut q, a, Vertical::Top, 0.0);
            assert_eq!((q.pos, q.clip), (want.pos, want.clip), "{a:?} {s}");
            assert_eq!(rose(a, Vertical::Bottom, 0.0), None);
        }
        let mut q = quad(5.0, 25.0);
        rise(&mut q, Anchor::Left, Vertical::Top, 85.0);
        assert_ne!(q.pos, quad(5.0, 25.0).pos);
    }

    /// Quads made under `Left` (and `vertical`) in a taller target, then a
    /// full-screen window's backdrop with the frame: `Ui::end`'s settling up
    /// and down, their top edges.
    fn risen(t: f32, made: &[(f32, f32, f32, f32, u8, Anchor, Vertical)]) -> Vec<Quad> {
        let (mut quads, mut moved, mut sided, mut opaque) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for &(x0, x1, y0, y1, blend, a, v) in made {
            let mut q = Quad { tex: 0, blend, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None };
            place(&mut q, None, a, 0.0);
            rise(&mut q, a, v, t);
            note(quads.len(), &q, a, 0.0, &mut sided, &mut opaque);
            moved.extend(rose(a, v, t).map(|d| (quads.len(), d)));
            quads.push(q);
        }
        assert!(sided.is_empty(), "nothing to a side in a taller target");
        settle_along(&mut quads, &moved, &opaque, 1);
        quads
    }

    /// As across a wider target: a full-screen window's backdrop made after a
    /// risen piece takes it back under it where it covers its 4:3 place, cut
    /// to the frame again; a box leaves it up, and so does a backdrop made
    /// before it, or one kept 4:3 (`Frame`).
    #[test]
    fn a_menu_takes_back_what_it_covers_up_and_down_too() {
        let t = 85.0;
        let compass = (10.0, 69.0, 15.0, 84.0, 0, Anchor::Left, Vertical::Top);
        let report = (20.0, 160.0, 421.0, 441.0, 0, Anchor::Left, Vertical::Bottom);
        let backdrop = (-1.0, 641.0, -1.0, 449.0, 0, Anchor::Middle, Vertical::Middle);
        let q = risen(t, &[compass, report, backdrop]);
        assert_eq!((q[0].pos[0][1], q[1].pos[0][1]), (15.0, 421.0));
        assert_eq!((q[0].clip, q[1].clip), (Some([0, 0, 640, 448]), Some([0, 0, 640, 448])), "cut to the frame again");
        let edit = (17.0, 468.0, 28.0, 140.0, 0, Anchor::Middle, Vertical::Middle);
        let q = risen(t, &[compass, report, edit]);
        assert_eq!((q[0].pos[0][1], q[1].pos[0][1]), (15.0 - t, 421.0 + t));
        let q = risen(t, &[backdrop, compass]);
        assert_eq!(q[1].pos[0][1], 15.0 - t);
        let kept = (-1.0, 641.0, -1.0, 449.0, 0, Anchor::Frame, Vertical::Middle);
        assert_eq!(risen(t, &[compass, kept])[0].pos[0][1], 15.0 - t);
    }

    /// A moved HUD piece's quad goes `by` with its cut (a viewport's text
    /// box stays cut to its own box); one cut to nothing but the frame is cut
    /// to the target, so a piece moved past a wide target's frame shows
    /// there. The control: no move leaves the quad as placed.
    #[test]
    fn a_moved_piece_takes_its_cut_with_it() {
        let s = 106.0;
        let mut l = quad(10.0, 69.0);
        place(&mut l, Some([20, 30, 80, 50]), Anchor::Left, s);
        let (pos, clip) = (l.pos, l.clip.unwrap());
        shift(&mut l, [40.0, -12.0]);
        assert_eq!([l.pos[0][0], l.pos[0][1]], [pos[0][0] + 40.0, pos[0][1] - 12.0]);
        assert_eq!(l.clip, Some([clip[0] + 40, clip[1] - 12, clip[2] + 40, clip[3] - 12]));
        let mut m = quad(300.0, 340.0);
        place(&mut m, None, Anchor::Middle, 0.0);
        assert_eq!(m.clip, None);
        let kept = m;
        shift(&mut m, [0.0, 0.0]);
        assert_eq!((m.pos, m.clip), (kept.pos, None), "the control: no move");
        shift(&mut m, [400.0, 0.0]);
        assert_eq!((m.pos[0][0], m.clip), (700.0, Some(WHOLE)), "past the frame's side, cut to the target");
    }
}
