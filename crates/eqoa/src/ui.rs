//! `vi::ui`'s `Raster` on the renderer's 2D layer: UI.CSF's surfaces by
//! DictID, "ArialUI" as a packed font, and each call made into quads as
//! `VIRaster` makes it (a blit's texel rectangle over the surface's size,
//! mirrored by its flags; a string's glyphs one pixel apart; the viewport
//! as the GS's offset and scissor), and drawn or not as VU1's `VIRFan`
//! draws it (`drawn`: a blit or a fill turned over on one axis is not).

use render::ui::{Anchor, Quad, Ui};
use render::wgpu;
use std::collections::HashMap;
pub use vi::ui::{Raster, Vui, icon_id, wide};

/// A raster a window lays itself out on across a window wider than 4:3
/// (the client's own: the game drew for a 4:3 picture): how far the target
/// reaches past the frame's sides, and where the quads made next go
/// (`render::ui::Anchor`). A 4:3 target, or none, reaches 0 past them, and
/// the window is drawn as the game draws it.
pub trait Layout: Raster {
    /// The whole frame pixels the target shows beyond each side of the
    /// frame (0 on a 4:3 target).
    fn side(&self) -> i32 {
        0
    }
    /// Where the quads made from now go.
    fn anchor(&mut self, _a: Anchor) {}
    /// A window's 3D goes here (`pregame::Scene`): the quads made so far
    /// are drawn under it, the rest over it.
    fn mark_split(&mut self) {}
    /// A solid quad at float corners (fan order) in blend `mode`: what a
    /// window draws through a solid-fill material of its own (`VIFader`'s
    /// black, blended, where `FillRectangle`'s material is opaque).
    fn solid(&mut self, _mode: i32, _color: [f32; 4], _corners: [[f32; 2]; 4]) {}
    /// Surface `id` on a quad at float corners (fan order), `uv` over the
    /// whole surface (0..1), in blend `mode`: what a window draws through a
    /// material of its own (the title's bobbing island, `VISplashFx`).
    fn textured(&mut self, _id: u32, _mode: i32, _color: [f32; 4], _corners: [[f32; 2]; 4], _uv: [[f32; 2]; 4]) {}
    /// A solid fill in a material of its own that blends by the colour's
    /// alpha (STATION's `VIGUIObject::FillRect` and `VIFader` make theirs
    /// with `SetLayerBlendMode(0, 3)`), where `fill_fan`'s, the UI's solid
    /// fill, is opaque.
    fn fill_blended(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
        self.fill_fan(color, corners)
    }
    /// Surface `id`'s texels `texels` (fan order, in the surface's own
    /// pixels) on a quad at frame corners `corners` past the frame's sides,
    /// in blend `mode`, cut only to the target: what the client lays beside
    /// a full-screen picture in a wider window (`pregame::wide`).
    fn beyond(&mut self, _id: u32, _mode: i32, _corners: [[f32; 2]; 4], _texels: [[f32; 2]; 4]) {}
}

/// A raster that lays nothing at or below frame line `below` (the client's
/// own): each blit made through it loses the rows of its quad that would
/// fall there, with the texels drawn on them (the texture's last rows, or
/// its first under a vertical mirror), its place and its other rows as made;
/// a fill is cut there too; the rest passes on as it is. A window's frame is
/// drawn through one to end at its bottom rail's bar
/// (`startmenu::RAIL_BAR`).
pub struct Cut<'a> {
    r: &'a mut dyn Layout,
    below: i32,
}

impl<'a> Cut<'a> {
    pub fn new(r: &'a mut dyn Layout, below: i32) -> Self {
        Cut { r, below }
    }

    /// How many of the `h` rows from line `y` fall at or below the cut.
    fn over(&self, y: i32, h: i32) -> i32 {
        (y + h - self.below).clamp(0, h.max(0))
    }

    fn corners(&self, c: [[i32; 2]; 4]) -> [[i32; 2]; 4] {
        c.map(|p| [p[0], p[1].min(self.below)])
    }
}

impl Layout for Cut<'_> {
    fn side(&self) -> i32 {
        self.r.side()
    }
    fn anchor(&mut self, a: Anchor) {
        self.r.anchor(a);
    }
    fn mark_split(&mut self) {
        self.r.mark_split();
    }
    fn solid(&mut self, mode: i32, color: [f32; 4], corners: [[f32; 2]; 4]) {
        self.r.solid(mode, color, corners);
    }
    fn textured(&mut self, id: u32, mode: i32, color: [f32; 4], corners: [[f32; 2]; 4], uv: [[f32; 2]; 4]) {
        self.r.textured(id, mode, color, corners, uv);
    }
    fn fill_blended(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
        let c = self.corners(corners);
        self.r.fill_blended(color, c);
    }
    fn beyond(&mut self, id: u32, mode: i32, corners: [[f32; 2]; 4], texels: [[f32; 2]; 4]) {
        self.r.beyond(id, mode, corners, texels);
    }
}

impl Raster for Cut<'_> {
    fn drawn(&self) -> usize {
        self.r.drawn()
    }
    fn stepped(&mut self, from: usize, by: [i32; 2]) {
        self.r.stepped(from, by);
    }
    fn native_list_scrollbars(&self) -> bool { self.r.native_list_scrollbars() }
    fn note_vscroll(&mut self, bar: vi::ui::VBar) { self.r.note_vscroll(bar) }
    fn note_caret(&mut self, at: [i32; 4]) { self.r.note_caret(at) }
    fn blit(&mut self, id: u32, flags: u32, at: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        let over = self.over(at[1], b[1]);
        if over > 0 && over == b[1] {
            return;
        }
        let a = if flags & 2 != 0 { [a[0], a[1] + over] } else { a };
        self.r.blit(id, flags, at, a, [b[0], b[1] - over], mode, alpha);
    }
    fn stretch_blit(&mut self, id: u32, flags: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        let over = self.over(at[1], size[1]);
        if over > 0 && over == size[1] {
            return;
        }
        // the texel rows on the rows cut, in proportion
        let t = if over == 0 { 0 } else { (b[1] as i64 * over as i64 / size[1] as i64) as i32 };
        let a = if flags & 2 != 0 { [a[0], a[1] + t] } else { a };
        self.r.stretch_blit(id, flags, at, [size[0], size[1] - over], a, [b[0], b[1] - t], mode, alpha);
    }
    fn fill_fan(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
        let c = self.corners(corners);
        self.r.fill_fan(color, c);
    }
    fn blit_full(&mut self, id: u32, flags: u32, at: [i32; 2], mode: i32, alpha: f32) {
        self.r.blit_full(id, flags, at, mode, alpha);
    }
    fn draw_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16]) {
        self.r.draw_string(at, color, s);
    }
    fn draw_centered_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16], mode: u32) {
        self.r.draw_centered_string(at, color, s, mode);
    }
    fn string_width(&self, s: &[u16]) -> i32 {
        self.r.string_width(s)
    }
    fn point_size(&self) -> i32 {
        self.r.point_size()
    }
    fn viewport(&self) -> [i32; 4] {
        self.r.viewport()
    }
    fn set_viewport(&mut self, v: [i32; 4]) {
        self.r.set_viewport(v);
    }
    fn has(&self, id: u32) -> bool {
        self.r.has(id)
    }
}

/// A raster whose text is drawn `scale` times the font's size (the client's
/// own: Chat Text Size, `settings::chat_text_scale`): its font's height, each
/// string's width and the strings drawn all scaled, so a window laid out
/// through it (its rows, its wrapping, its hit rows) grows and shrinks with
/// its text. The rest passes on as it is; at 1 it is the raster beneath,
/// exactly.
pub struct TextScale<'a> {
    r: &'a mut dyn Layout,
    scale: f32,
}

impl<'a> TextScale<'a> {
    pub fn new(r: &'a mut dyn Layout, scale: f32) -> Self {
        TextScale { r, scale }
    }

    fn plain(&self) -> bool {
        self.scale == 1.0
    }

    /// A string `w` wide at the font's own size, `scale` times it (-1, the
    /// font lacking it, as it is).
    pub fn width_at(w: i32, scale: f32) -> i32 {
        if scale == 1.0 || w < 0 { w } else { (w as f32 * scale).ceil() as i32 }
    }
}

impl Layout for TextScale<'_> {
    fn side(&self) -> i32 {
        self.r.side()
    }
    fn anchor(&mut self, a: Anchor) {
        self.r.anchor(a);
    }
    fn mark_split(&mut self) {
        self.r.mark_split();
    }
    fn solid(&mut self, mode: i32, color: [f32; 4], corners: [[f32; 2]; 4]) {
        self.r.solid(mode, color, corners);
    }
    fn textured(&mut self, id: u32, mode: i32, color: [f32; 4], corners: [[f32; 2]; 4], uv: [[f32; 2]; 4]) {
        self.r.textured(id, mode, color, corners, uv);
    }
    fn fill_blended(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
        self.r.fill_blended(color, corners);
    }
    fn beyond(&mut self, id: u32, mode: i32, corners: [[f32; 2]; 4], texels: [[f32; 2]; 4]) {
        self.r.beyond(id, mode, corners, texels);
    }
}

impl Raster for TextScale<'_> {
    fn drawn(&self) -> usize {
        self.r.drawn()
    }
    fn stepped(&mut self, from: usize, by: [i32; 2]) {
        self.r.stepped(from, by);
    }
    fn native_list_scrollbars(&self) -> bool { self.r.native_list_scrollbars() }
    fn note_vscroll(&mut self, bar: vi::ui::VBar) { self.r.note_vscroll(bar) }
    fn note_caret(&mut self, at: [i32; 4]) { self.r.note_caret(at) }
    fn blit(&mut self, id: u32, flags: u32, at: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        self.r.blit(id, flags, at, a, b, mode, alpha);
    }
    fn stretch_blit(&mut self, id: u32, flags: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        self.r.stretch_blit(id, flags, at, size, a, b, mode, alpha);
    }
    fn fill_fan(&mut self, color: [f32; 4], corners: [[i32; 2]; 4]) {
        self.r.fill_fan(color, corners);
    }
    fn blit_full(&mut self, id: u32, flags: u32, at: [i32; 2], mode: i32, alpha: f32) {
        self.r.blit_full(id, flags, at, mode, alpha);
    }
    fn draw_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16]) {
        if self.plain() {
            self.r.draw_string(at, color, s);
        } else {
            self.r.draw_string_scaled([at[0] as f32, at[1] as f32], color, s, self.scale);
        }
    }
    fn draw_centered_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16], mode: u32) {
        if self.plain() {
            return self.r.draw_centered_string(at, color, s, mode);
        }
        // `UiRaster`'s centring, on the scaled width and height
        let w = self.string_width(s);
        if w < 0 {
            return;
        }
        let h = self.point_size();
        let at = match mode {
            1 => [at[0], at[1] - (h >> 1)],
            2 => [at[0] - (w >> 1), at[1]],
            0 | 3 => [at[0] - (w >> 1), at[1] - (h >> 1)],
            _ => return,
        };
        self.draw_string(at, color, s);
    }
    fn draw_string_scaled(&mut self, at: [f32; 2], color: [f32; 4], s: &[u16], scale: f32) {
        self.r.draw_string_scaled(at, color, s, scale * self.scale);
    }
    fn string_width(&self, s: &[u16]) -> i32 {
        Self::width_at(self.r.string_width(s), self.scale)
    }
    fn point_size(&self) -> i32 {
        let h = self.r.point_size();
        if self.plain() { h } else { (h as f32 * self.scale).round() as i32 }
    }
    fn viewport(&self) -> [i32; 4] {
        self.r.viewport()
    }
    fn set_viewport(&mut self, v: [i32; 4]) {
        self.r.set_viewport(v);
    }
    fn has(&self, id: u32) -> bool {
        self.r.has(id)
    }
}

/// Whether the layer takes surface `id` out of the library's file `f`
/// (`UiAssets::add_surfaces_of`): any of a disc's own file, and of a 2002 file
/// standing in for another only one the library's view answers with it.
pub fn takes_surface(lib: &esf::Library, f: usize, id: i32) -> bool {
    lib.stands_for(f).is_none() || lib.lookup(id).is_some_and(|r| r.file == f)
}

/// What the layer holds for the UI: surfaces by DictID, and the font.
#[derive(Default)]
pub struct UiAssets {
    surfaces: HashMap<u32, usize>,
    pub font: Option<usize>,
    /// A white texel, for `FillRectangle`'s solid fill.
    pub white: Option<usize>,
    /// The atlas's button glyphs, once SUPPORT's atlas is here: the raster
    /// notes where each is drawn (`pointer::Glyphs`).
    pub glyphs: Option<crate::pointer::GlyphTable>,
    /// Layer textures drawn as the surface's own while a texture pack's
    /// stand-in for it is read (`texpack::picture`), put in place once read
    /// (`poll`).
    pending: Vec<(usize, crate::texpack::Wanted)>,
}

/// A surface into the layer: its picture (a texture pack's, `texpack`, else
/// its own) at the size the game's own has, which the atlas's rectangles are
/// in (a pack's larger picture drawn over the same rectangles); and while
/// the pack's is still being read, what to ask for it by (`poll`).
fn add_texture(ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<(usize, Option<crate::texpack::Wanted>)> {
    let (picture, wanted) = crate::texpack::picture(device, queue, c, s, era)?;
    Some((ui.add_picture(device, (s.width.max(1) as u32, s.height.max(1) as u32), picture), wanted))
}

impl UiAssets {
    /// Every surface of a UI file (off the disc of `era`) into the layer, by DictID.
    pub fn add_surfaces(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, c: &esf::Container, era: esf::Era) {
        for s in &c.surfaces {
            if self.surfaces.contains_key(&(s.dict_id as u32)) {
                continue;
            }
            if let Some(t) = add_texture(ui, device, queue, c, s, era) {
                self.took(s.dict_id as u32, t);
            }
        }
    }

    /// Every surface of the library's file `f` into the layer (`add_surfaces`),
    /// but of a 2002 file standing in for another (`era`) only those the
    /// library's view answers with that file: none its namesake has in the
    /// same bytes, none it keeps Frontiers' (`era::kept`).
    pub fn add_surfaces_of(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, lib: &esf::Library, f: usize) {
        let c = lib.file(f);
        if lib.stands_for(f).is_none() {
            // the icons off the 2002 disc's copy while the rest is Frontiers'
            // (Item Art, `era::dress`): the copy is not in that view's order
            if let Some(s) = lib.stand_in_of(f) {
                self.add_surfaces_of(ui, device, queue, lib, s);
            }
            return self.add_surfaces(ui, device, queue, c, lib.era_of(f));
        }
        for s in &c.surfaces {
            if self.surfaces.contains_key(&(s.dict_id as u32)) || !takes_surface(lib, f, s.dict_id) {
                continue;
            }
            if let Some(t) = add_texture(ui, device, queue, c, s, lib.era_of(f)) {
                self.took(s.dict_id as u32, t);
            }
        }
    }

    /// One surface of a file into the layer, by its DictID (what the HUD
    /// draws from a file that is not the UI's: FX.CSF's damage font).
    pub fn add_surface(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, c: &esf::Container, id: u32, era: esf::Era) {
        if self.surfaces.contains_key(&id) {
            return;
        }
        if let Some(t) = c.surfaces.iter().find(|s| s.dict_id as u32 == id).and_then(|s| add_texture(ui, device, queue, c, s, era)) {
            self.took(id, t);
        }
    }

    /// A surface's layer texture kept, and waited on while its stand-in is
    /// read (`add_texture`).
    fn took(&mut self, id: u32, (t, wanted): (usize, Option<crate::texpack::Wanted>)) {
        self.surfaces.insert(id, t);
        if let Some(w) = wanted {
            self.pending.push((t, w));
        }
    }

    /// The texture pack's stand-ins the layer drew surfaces' own for while
    /// they were read, each put in its texture's place once read
    /// (`Ui::replace_picture`): called each frame the layer is drawn.
    pub fn poll(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.pending.retain(|(t, w)| match crate::texpack::ready_picture(device, queue, w) {
            None => true,
            Some(Some(picture)) => {
                ui.replace_picture(device, *t, picture);
                false
            }
            Some(None) => false,
        });
        // and the letters the font lacked, drawn since (`letters`)
        if let Some(f) = self.font {
            crate::letters::pump(ui, f, device, queue);
        }
    }

    /// A picture of the client's own into the layer as surface `id`, once.
    pub fn add_picture(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, id: u32, picture: impl FnOnce() -> Option<esf::Image>) {
        if !self.surfaces.contains_key(&id)
            && let Some(p) = picture()
        {
            // opaque: `read_png` gives a picture without alpha the GS's 0x80
            let rgba: Vec<u8> = p.rgba.as_chunks::<4>().0.iter().flat_map(|c| [c[0], c[1], c[2], 255]).collect();
            self.surfaces.insert(id, ui.add_texture(device, queue, p.width, p.height, &rgba));
        }
    }

    /// The white texel solid fills draw with.
    pub fn add_white(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.white = Some(ui.add_texture(device, queue, 1, 1, &[255; 4]));
    }

    /// A picture of the client's own (width, height, RGBA) as surface `id`.
    pub fn add_own(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, id: u32, (w, h, rgba): (u32, u32, Vec<u8>)) {
        self.surfaces.insert(id, ui.add_texture(device, queue, w, h, &rgba));
    }

    /// Surface `id` drawn smooth (`Ui::set_smooth`).
    pub fn set_smooth(&self, ui: &mut Ui, id: u32) {
        if let Some(t) = self.surface(id) {
            ui.set_smooth(t);
        }
    }

    /// The layer texture of a surface DictID (`m_dict->Find`).
    pub fn surface(&self, id: u32) -> Option<usize> {
        self.surfaces.get(&id).copied()
    }

    pub fn raster<'a>(&'a self, ui: &'a mut Ui) -> UiRaster<'a> {
        UiRaster { assets: self, ui, glyphs: Default::default(), native_list_scrollbars: true, bars: Vec::new() }
    }
}

/// `text` broken into lines no wider than `width` (at a space, else at a
/// character), measured as the window measures (`TextWidth`, the inline
/// glyphs counted).
pub(crate) fn wrap(w: &vi::ui::Window, vui: &vi::ui::Vui, r: &dyn vi::ui::Raster, text: &[u16], width: i32) -> Vec<Vec<u16>> {
    let t = lang::tr(text);
    let text = t.as_deref().unwrap_or(text);
    let _keep = lang::keep();
    let mut out = Vec::new();
    let mut cur: Vec<u16> = Vec::new();
    // a word, and in a language without spaces the pieces it may be broken in
    let words = text.split(|&c| c == b' ' as u16).filter(|w| !w.is_empty()).flat_map(|w| {
        let pieces: Vec<Vec<u16>> = if lang::on() { crate::language::pieces(&String::from_utf16_lossy(w)).iter().map(|p| vi::ui::wide(p)).collect() } else { vec![w.to_vec()] };
        pieces.into_iter().enumerate().map(|(k, p)| (k == 0, p))
    });
    for (spaced, word) in words {
        let word = &word[..];
        let mut next = cur.clone();
        if !next.is_empty() && spaced {
            next.push(b' ' as u16);
        }
        next.extend_from_slice(word);
        if cur.is_empty() || w.text_width(vui, r, &next) <= width {
            cur = next;
        } else {
            out.push(std::mem::take(&mut cur));
            cur = word.to_vec();
        }
        // a word wider than the line on its own: cut after the last '/'
        // that fits (an address), else at the character
        while w.text_width(vui, r, &cur) > width && cur.len() > 1 {
            let mut k = cur.len() - 1;
            while k > 1 && w.text_width(vui, r, &cur[..k]) > width {
                k -= 1;
            }
            if let Some(j) = cur[..k].iter().rposition(|&c| c == b'/' as u16).filter(|&j| j > 0) {
                k = j + 1;
            }
            out.push(cur[..k].to_vec());
            cur = cur[k..].to_vec();
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

pub struct UiRaster<'a> {
    pub(crate) native_list_scrollbars: bool,
    /// The scroll bars drawn this frame (`Raster::note_vscroll`), for the pointer.
    pub(crate) bars: Vec<vi::ui::VBar>,
    pub assets: &'a UiAssets,
    pub ui: &'a mut Ui,
    /// The button glyphs drawn, where (for a pointer).
    pub glyphs: crate::pointer::Glyphs,
}

impl UiRaster<'_> {
    fn text(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16]) {
        if let Some(f) = self.assets.font {
            self.ui.text(f, at[0], at[1], color, s);
            if color[3] > 0.0 {
                let (w, h) = (self.string_width(s).max(0), self.point_size());
                let (a, b) = (self.ui.placed([at[0] as f32, at[1] as f32]), self.ui.placed([(at[0] + w) as f32, (at[1] + h) as f32]));
                self.glyphs.string([a[0], a[1], b[0], b[1]]);
            }
        }
    }

    /// A blit's glyph noted (a button glyph at its own size, not wholly
    /// faded: a pulsing arrow stays a button at its faintest), or
    /// that something else was blitted.
    fn note(&mut self, id: u32, flags: u32, at: [i32; 2], a: [i32; 2], b: [i32; 2], alpha: f32) {
        match self.assets.glyphs.as_ref().and_then(|t| t.key(id, a, b, flags)).filter(|_| alpha > 0.0) {
            Some(key) => {
                let (p, q) = (self.ui.placed([at[0] as f32, at[1] as f32]), self.ui.placed([(at[0] + b[0]) as f32, (at[1] + b[1]) as f32]));
                self.glyphs.glyph([p[0], p[1], q[0], q[1]], key);
            }
            None => self.glyphs.other(),
        }
    }
}

impl Layout for UiRaster<'_> {
    fn side(&self) -> i32 {
        self.ui.side() as i32
    }
    fn anchor(&mut self, a: Anchor) {
        self.ui.anchor = a;
    }
    fn mark_split(&mut self) {
        self.ui.mark_split();
    }
    fn solid(&mut self, mode: i32, color: [f32; 4], corners: [[f32; 2]; 4]) {
        let Some(tex) = self.assets.white else { return };
        self.ui.push(Quad { tex, blend: mode as u8, pos: corners, uv: [[0.5, 0.5]; 4], color, clip: None });
        self.glyphs.other();
    }
    fn textured(&mut self, id: u32, mode: i32, color: [f32; 4], corners: [[f32; 2]; 4], uv: [[f32; 2]; 4]) {
        let Some(tex) = self.assets.surface(id) else { return };
        self.ui.push(Quad { tex, blend: mode as u8, pos: corners, uv, color, clip: None });
        self.glyphs.other();
    }
    fn fill_blended(&mut self, color: [f32; 4], c: [[i32; 2]; 4]) {
        if !drawn(c) {
            return;
        }
        let Some(tex) = self.assets.white else { return };
        let pos = c.map(|p| [p[0] as f32, p[1] as f32]);
        self.ui.push(Quad { tex, blend: 3, pos, uv: [[0.5, 0.5]; 4], color, clip: None });
        self.glyphs.other();
    }
    fn beyond(&mut self, id: u32, mode: i32, corners: [[f32; 2]; 4], texels: [[f32; 2]; 4]) {
        let Some(tex) = self.assets.surface(id) else { return };
        let (w, h) = self.ui.texture_size(tex);
        let uv = texels.map(|t| [t[0] / w as f32, t[1] / h as f32]);
        self.ui.push_whole(Quad { tex, blend: mode as u8, pos: corners, uv, color: [1.0; 4], clip: None });
        self.glyphs.other();
    }
}

/// Whether VU1's `VIRFan` draws a fan whose corners go round the frame as
/// `c`'s do: it culls by the winding on the screen with one parity, the 2D
/// layer's fans included, so a blit or a fill turned over on one axis (a
/// negative width or height, not both) is drawn on no PS2, while vanilla's
/// 2D layer drew it (the maintainer's notes).
/// The case seen: the fishing window's message box, which `VIUIWindow::Init`
/// sizes (-1, -1), its fill one blit (-25, 23) under the message's bar, a
/// small dark square in vanilla alone (the user, 2026-11-02: "the fishing
/// overlay, where it says "You cast your line" etc. has a small black box
/// underneathe, lets remove that"). A blit mirrored by its flags is its
/// texels turned, not its corners: drawn.
fn drawn(c: [[i32; 2]; 4]) -> bool {
    // twice the signed area, y down: a blit's corners (top left, top right,
    // bottom right, bottom left) give it positive
    let twice: i64 = (0..4).map(|k| {
        let (p, q) = (c[k], c[(k + 1) % 4]);
        p[0] as i64 * q[1] as i64 - q[0] as i64 * p[1] as i64
    }).sum();
    twice >= 0
}

/// A blit or a stretched blit `size` big, as `drawn` judges its corners.
fn drawn_size(size: [i32; 2]) -> bool {
    (size[0] < 0) == (size[1] < 0)
}

impl Raster for UiRaster<'_> {
    fn native_list_scrollbars(&self) -> bool { self.native_list_scrollbars }
    fn drawn(&self) -> usize { self.ui.quads.len() }
    fn stepped(&mut self, from: usize, by: [i32; 2]) { self.ui.gliding(from, [by[0] as f32, by[1] as f32]); }
    fn note_vscroll(&mut self, bar: vi::ui::VBar) { self.bars.push(bar); }
    fn note_caret(&mut self, at: [i32; 4]) {
        let p = |x: i32, y: i32| self.ui.placed([x as f32, y as f32]);
        crate::ime::caret_drawn(self.ui, p(at[0], at[1]), p(at[2], at[3]));
    }
    fn blit(&mut self, id: u32, flags: u32, at: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        if !drawn_size(b) {
            return;
        }
        let Some(tex) = self.assets.surface(id) else { return };
        let (w, h) = self.ui.texture_size(tex);
        let (iw, ih) = (1.0 / w as f32, 1.0 / h as f32);
        let (x0, y0) = (at[0] as f32, at[1] as f32);
        let (x1, y1) = (x0 + b[0] as f32, y0 + b[1] as f32);
        let (u0, v0) = (a[0] as f32 * iw, a[1] as f32 * ih);
        let (u1, v1) = ((a[0] + b[0]) as f32 * iw, (a[1] + b[1]) as f32 * ih);
        let uv = match flags & 3 {
            0 => [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
            1 => [[u1, v0], [u0, v0], [u0, v1], [u1, v1]],
            2 => [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
            _ => [[u1, v1], [u0, v1], [u0, v0], [u1, v0]],
        };
        self.ui.push(Quad { tex, blend: mode as u8, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv, color: [1.0, 1.0, 1.0, alpha], clip: None });
        self.note(id, flags, at, a, b, alpha);
    }

    fn stretch_blit(&mut self, id: u32, flags: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], mode: i32, alpha: f32) {
        if !drawn_size(size) {
            return;
        }
        let Some(tex) = self.assets.surface(id) else { return };
        let (w, h) = self.ui.texture_size(tex);
        let (iw, ih) = (1.0 / w as f32, 1.0 / h as f32);
        let (x0, y0) = (at[0] as f32, at[1] as f32);
        let (x1, y1) = (x0 + size[0] as f32, y0 + size[1] as f32);
        let (u0, v0) = (a[0] as f32 * iw, a[1] as f32 * ih);
        let (u1, v1) = ((a[0] + b[0]) as f32 * iw, (a[1] + b[1]) as f32 * ih);
        let uv = match flags & 3 {
            0 => [[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
            1 => [[u1, v0], [u0, v0], [u0, v1], [u1, v1]],
            2 => [[u0, v1], [u1, v1], [u1, v0], [u0, v0]],
            _ => [[u1, v1], [u0, v1], [u0, v0], [u1, v0]],
        };
        self.ui.push(Quad { tex, blend: mode as u8, pos: [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], uv, color: [1.0, 1.0, 1.0, alpha], clip: None });
        self.glyphs.other();
    }

    fn fill_fan(&mut self, color: [f32; 4], c: [[i32; 2]; 4]) {
        if !drawn(c) {
            return;
        }
        let Some(tex) = self.assets.white else { return };
        let pos = c.map(|p| [p[0] as f32, p[1] as f32]);
        // m_solidFillUIMaterial: InitSolidFill's blend 0 (opaque)
        self.ui.push(Quad { tex, blend: 0, pos, uv: [[0.5, 0.5]; 4], color, clip: None });
        self.glyphs.other();
    }

    fn blit_full(&mut self, id: u32, flags: u32, at: [i32; 2], mode: i32, alpha: f32) {
        let Some(tex) = self.assets.surface(id) else { return };
        let (w, h) = self.ui.texture_size(tex);
        self.blit(id, flags, at, [0, 0], [w as i32, h as i32], mode, alpha);
    }

    fn draw_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16]) {
        self.text(at, color, s);
    }

    fn draw_centered_string(&mut self, at: [i32; 2], color: [f32; 4], s: &[u16], mode: u32) {
        let w = self.string_width(s);
        if w < 0 {
            return;
        }
        let h = self.point_size();
        let at = match mode {
            1 => [at[0], at[1] - (h >> 1)],
            2 => [at[0] - (w >> 1), at[1]],
            0 | 3 => [at[0] - (w >> 1), at[1] - (h >> 1)],
            _ => return,
        };
        self.text(at, color, s);
    }

    fn string_width(&self, s: &[u16]) -> i32 {
        self.assets.font.map_or(0, |f| self.ui.fonts[f].string_width(s))
    }

    fn draw_string_scaled(&mut self, at: [f32; 2], color: [f32; 4], s: &[u16], scale: f32) {
        if let Some(f) = self.assets.font {
            self.ui.text_scaled(f, at[0], at[1], scale, color, s);
        }
    }

    fn point_size(&self) -> i32 {
        self.assets.font.map_or(0, |f| self.ui.fonts[f].height as i32)
    }

    fn viewport(&self) -> [i32; 4] {
        self.ui.viewport.unwrap_or([0, 0, 639, 447])
    }

    fn set_viewport(&mut self, v: [i32; 4]) {
        // the whole screen is none: what `viewport` answers for none, set
        // back, leaves a frame-wide backdrop free to run the target's width
        self.ui.viewport = render::ui::viewport_of(v);
    }

    fn has(&self, id: u32) -> bool {
        self.assets.surface(id).is_some()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A layer on the machine's GPU (any backend), as a window lays itself out
    /// on it; None without an adapter.
    pub(crate) fn layer() -> Option<Ui> {
        layer_with(&[]).map(|(ui, _)| ui)
    }

    /// `layer`, and what draws solid fills and these surfaces' blits on it
    /// (each a white 32 by 32).
    pub(crate) fn layer_with(ids: &[u32]) -> Option<(Ui, UiAssets)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        let mut ui = Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
        let mut assets = UiAssets::default();
        assets.add_white(&mut ui, &device, &queue);
        for &id in ids {
            let tex = ui.add_texture(&device, &queue, 32, 32, &[255; 32 * 32 * 4]);
            assets.surfaces.insert(id, tex);
        }
        Some((ui, assets))
    }

    /// Quads put under a frame's (the damage numbers, heads' icons) leave a
    /// window's 3D where it was among the rest, and the frames between the
    /// game's have it there again: the mercenary window's picture was hidden by
    /// its own window's back while a number was up. Needs a graphics adapter.
    #[test]
    fn quads_put_under_leave_a_windows_picture_in_its_place() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some((mut ui, assets)) = layer_with(&[]) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let mark = |x: f32| render::ui::Quad { tex: assets.white.unwrap(), blend: 3, pos: [[x, 0.0]; 4], uv: [[0.0; 2]; 4], color: [1.0; 4], clip: None };
        ui.begin((640, 448));
        ui.push(mark(1.0)); // the window's back
        ui.push(mark(2.0));
        ui.mark_split();
        ui.push(mark(3.0)); // over the picture
        ui.end();
        ui.keep();
        for numbers in [2, 0, 3] {
            ui.under(vec![mark(9.0); numbers]);
            ui.under(vec![mark(8.0)]);
            let split = ui.split.unwrap();
            assert_eq!((split, ui.quads.len()), (numbers + 3, numbers + 4));
            assert_eq!((ui.quads[split - 1].pos[0][0], ui.quads[split].pos[0][0]), (2.0, 3.0));
            ui.again();
            assert_eq!((ui.split, ui.quads.len()), (Some(2), 3));
        }
        ui.lifted = Some(1..2);
        ui.under(vec![mark(9.0)]);
        assert_eq!(ui.lifted, Some(2..3));
        ui.begin((640, 448));
        ui.end();
        ui.keep();
        ui.under(vec![mark(9.0)]);
        assert_eq!((ui.split, ui.lifted.clone()), (None, None), "the control: no picture");
    }

    /// A name scrolled (`VIUITextScroll`: the viewport saved, cut to its
    /// window, set back) leaves the layer with no viewport, and a frame starts
    /// with none: a full-screen window's backdrop made after it runs a wide
    /// window's whole width. F3 2026-10-21 (Class Mastery, Factions, the
    /// tradeskills): the scroll left the whole screen set as a viewport, kept
    /// from frame to frame, and every backdrop stopped at the 4:3 frame's
    /// sides. Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn a_scrolled_name_leaves_no_viewport_behind() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let assets = UiAssets::default();
        ui.begin((1920, 1080));
        {
            let mut r = assets.raster(&mut ui);
            let saved = r.viewport();
            assert_eq!(saved, [0, 0, 639, 447], "none answers the whole screen");
            r.set_viewport([430, 25, 600, 50]);
            assert_eq!(r.viewport(), [430, 25, 600, 50]);
            r.set_viewport(saved);
        }
        assert_eq!(ui.viewport, None, "set back, the whole screen is none");
        // a viewport left over from the frame before is gone at the next
        ui.viewport = Some([430, 25, 600, 50]);
        ui.begin((1920, 1080));
        assert_eq!(ui.viewport, None);
    }

    /// Text that scrolls moves on every frame of the display's, not only on
    /// the game's 30 a second (live petition 8365, the start menu's row of
    /// effects at 240 Hz): the frames between two steps have it on the way
    /// from the one to the other, cut to its window as it was; the rest of
    /// the layer stays, the kept quads are left as made, and a step that is
    /// no glide (a row gone round to its window's far side, a row that did
    /// not move) is drawn as made. Needs a graphics adapter; without one it
    /// says so and passes.
    #[test]
    fn a_scrolling_text_moves_on_every_frame_of_the_display() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some((mut ui, assets)) = layer_with(&[7]) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        // a row of three pieces moved `by` with this frame, and one that stays
        let step = |ui: &mut Ui, x: i32, by: i32| {
            ui.begin((640, 448));
            let mut r = assets.raster(ui);
            r.blit(7, 0, [300, 200], [0, 0], [25, 23], 3, 1.0);
            let from = r.drawn();
            r.set_viewport([100, 50, 260, 70]);
            for k in 0..3 {
                r.blit(7, 0, [x + 40 * k, 2], [0, 0], [32, 16], 3, 1.0);
            }
            r.stepped(from, [by, 0]);
            r.set_viewport([0, 0, 639, 447]);
            ui.end();
            ui.keep();
        };
        let mut seen = Vec::new();
        for game in 0..4 {
            step(&mut ui, -2 * game, -2);
            for k in 0..8 {
                if k > 0 {
                    ui.again();
                }
                ui.glide(k as f32 / 8.0);
                assert_eq!(ui.quads[0].pos[0], [300.0, 200.0], "what does not scroll stays");
                assert!(ui.quads[1..].iter().all(|q| q.clip == ui.quads[1].clip && q.clip.is_some()), "cut to its window still");
                assert_eq!(ui.quads[3].pos[0][0] - ui.quads[1].pos[0][0], 80.0, "the row moves as one");
                seen.push(ui.quads[1].pos[0][0]);
            }
        }
        for w in seen.windows(2) {
            assert!((w[1] - w[0] + 0.25).abs() < 1e-4, "a quarter pixel a frame, eight frames a step: {seen:?}");
        }
        // the control: drawn as made it stands still for seven frames of eight
        ui.again();
        assert_eq!(ui.quads[1].pos[0][0], 100.0 - 6.0, "the kept quads are the last step's own");
        // no glide: a step of none
        step(&mut ui, -8, 0);
        ui.glide(0.0);
        assert_eq!(ui.quads[1].pos[0][0], 100.0 - 8.0);
    }

    /// A blit or a fill turned over on one axis is drawn as `VIRFan` draws
    /// it, not at all: a negative width alone, a negative height alone, a
    /// stretched blit's, a fill's and a blended fill's corners the other way
    /// round. The controls: the same calls the right way round are drawn,
    /// and so is one turned on both axes (half a turn: the same winding) and
    /// a blit mirrored by its flags (its texels turned, not its corners).
    /// Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn a_blit_turned_over_is_drawn_as_virfan_draws_it_not_at_all() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut ui = Ui::new(&device, render::TARGET_FORMAT, render::DEPTH_FORMAT);
        let mut assets = UiAssets::default();
        assets.add_white(&mut ui, &device, &queue);
        let tex = ui.add_texture(&device, &queue, 32, 32, &[255; 32 * 32 * 4]);
        assets.surfaces.insert(7, tex);
        let drawn = |ui: &mut Ui, call: &dyn Fn(&mut UiRaster)| {
            ui.begin((640, 448));
            call(&mut assets.raster(ui));
            ui.quads.len()
        };
        let fan = |a: [i32; 2], b: [i32; 2]| [a, [b[0], a[1]], b, [a[0], b[1]]];
        // the fishing message box's fill, and its kin
        for b in [[-25, 23], [25, -23]] {
            assert_eq!(drawn(&mut ui, &|r| r.blit(7, 0, [331, 230], [0, 0], b, 3, 0.75)), 0, "a blit {b:?}");
            assert_eq!(drawn(&mut ui, &|r| r.stretch_blit(7, 0, [331, 230], b, [0, 0], [8, 8], 3, 0.75)), 0, "a stretched blit {b:?}");
        }
        assert_eq!(drawn(&mut ui, &|r| r.fill_fan([0.0, 0.0, 0.0, 1.0], fan([20, 10], [10, 30]))), 0, "a fill right to left");
        assert_eq!(drawn(&mut ui, &|r| r.fill_fan([0.0, 0.0, 0.0, 1.0], fan([10, 30], [20, 10]))), 0, "a fill bottom to top");
        assert_eq!(drawn(&mut ui, &|r| r.fill_blended([0.0, 0.0, 0.0, 0.5], fan([20, 10], [10, 30]))), 0, "a blended fill right to left");
        // the controls
        for b in [[25, 23], [-25, -23]] {
            assert_eq!(drawn(&mut ui, &|r| r.blit(7, 0, [331, 230], [0, 0], b, 3, 0.75)), 1, "a blit {b:?}");
            assert_eq!(drawn(&mut ui, &|r| r.stretch_blit(7, 0, [331, 230], b, [0, 0], [8, 8], 3, 0.75)), 1, "a stretched blit {b:?}");
        }
        for flags in 1..4 {
            assert_eq!(drawn(&mut ui, &|r| r.blit(7, flags, [331, 230], [0, 0], [25, 23], 3, 0.75)), 1, "mirrored by flags {flags}");
        }
        assert_eq!(drawn(&mut ui, &|r| r.stretch_blit(7, 0, [331, 230], [25, 23], [8, 8], [-8, -8], 3, 0.75)), 1, "its texels turned");
        assert_eq!(drawn(&mut ui, &|r| r.fill_fan([0.0, 0.0, 0.0, 1.0], fan([10, 10], [20, 30]))), 1, "a fill");
        assert_eq!(drawn(&mut ui, &|r| r.fill_fan([0.0, 0.0, 0.0, 1.0], fan([20, 30], [10, 10]))), 1, "a fill turned half round");
        assert_eq!(drawn(&mut ui, &|r| r.fill_blended([0.0, 0.0, 0.0, 0.5], fan([10, 10], [20, 30]))), 1, "a blended fill");
        assert_eq!(drawn(&mut ui, &|r| r.blit_full(7, 0, [5, 5], 3, 1.0)), 1, "a whole surface");
    }

    /// A call a raster was asked: (call, flags, at, size, texels from,
    /// texels big), a fill's corners as (`fill`, 0, top-left, bottom-right,
    /// ..).
    type Call = (&'static str, u32, [i32; 2], [i32; 2], [i32; 2], [i32; 2]);

    /// What a raster was asked, and the anchor it was left at.
    #[derive(Default)]
    struct Calls(Vec<Call>, Anchor);

    impl Layout for Calls {
        fn side(&self) -> i32 {
            106
        }
        fn anchor(&mut self, a: Anchor) {
            self.1 = a;
        }
    }

    impl Raster for Calls {
        fn blit(&mut self, _: u32, flags: u32, at: [i32; 2], a: [i32; 2], b: [i32; 2], _: i32, _: f32) {
            self.0.push(("blit", flags, at, b, a, b));
        }
        fn stretch_blit(&mut self, _: u32, flags: u32, at: [i32; 2], size: [i32; 2], a: [i32; 2], b: [i32; 2], _: i32, _: f32) {
            self.0.push(("stretch", flags, at, size, a, b));
        }
        fn fill_fan(&mut self, _: [f32; 4], c: [[i32; 2]; 4]) {
            self.0.push(("fill", 0, c[0], c[2], [0, 0], [0, 0]));
        }
        fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
        fn draw_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16]) {}
        fn draw_centered_string(&mut self, _: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {}
        fn string_width(&self, _: &[u16]) -> i32 {
            0
        }
        fn point_size(&self) -> i32 {
            16
        }
        fn viewport(&self) -> [i32; 4] {
            [0, 0, 639, 447]
        }
        fn set_viewport(&mut self, _: [i32; 4]) {}
    }

    /// A raster's text at Chat Text Size (`TextScale`): at 1 every call the
    /// raster beneath's own; at another scale the font's height and each
    /// string's width scaled (a part pixel a whole one more), a string drawn
    /// through the raster's scaled text, a centred one about its scaled size,
    /// and the rest passed on as it is.
    #[test]
    fn a_text_scaled_raster_scales_only_its_text() {
        #[derive(Default)]
        struct Text(Vec<(&'static str, [f32; 2], f32)>);
        impl Layout for Text {}
        impl Raster for Text {
            fn blit(&mut self, _: u32, _: u32, at: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {
                self.0.push(("blit", [at[0] as f32, at[1] as f32], 1.0));
            }
            fn stretch_blit(&mut self, _: u32, _: u32, _: [i32; 2], _: [i32; 2], _: [i32; 2], _: [i32; 2], _: i32, _: f32) {}
            fn fill_fan(&mut self, _: [f32; 4], _: [[i32; 2]; 4]) {}
            fn blit_full(&mut self, _: u32, _: u32, _: [i32; 2], _: i32, _: f32) {}
            fn draw_string(&mut self, at: [i32; 2], _: [f32; 4], _: &[u16]) {
                self.0.push(("string", [at[0] as f32, at[1] as f32], 1.0));
            }
            fn draw_centered_string(&mut self, at: [i32; 2], _: [f32; 4], _: &[u16], _: u32) {
                self.0.push(("centred", [at[0] as f32, at[1] as f32], 1.0));
            }
            fn draw_string_scaled(&mut self, at: [f32; 2], _: [f32; 4], _: &[u16], scale: f32) {
                self.0.push(("scaled", at, scale));
            }
            fn string_width(&self, s: &[u16]) -> i32 {
                if s.is_empty() { -1 } else { s.len() as i32 * 7 }
            }
            fn point_size(&self) -> i32 {
                21
            }
            fn viewport(&self) -> [i32; 4] {
                [0, 0, 639, 447]
            }
            fn set_viewport(&mut self, _: [i32; 4]) {}
        }
        let abc = wide("abc");
        let mut t = Text::default();
        {
            let mut s = TextScale::new(&mut t, 1.0);
            assert_eq!((s.point_size(), s.string_width(&abc)), (21, 21));
            s.draw_string([10, 20], [1.0; 4], &abc);
            s.draw_centered_string([10, 20], [1.0; 4], &abc, 0);
        }
        assert_eq!(t.0, vec![("string", [10.0, 20.0], 1.0), ("centred", [10.0, 20.0], 1.0)]);
        t.0.clear();
        {
            let mut s = TextScale::new(&mut t, 28.0 / 21.0);
            assert_eq!(s.point_size(), 28);
            assert_eq!(s.string_width(&abc), 28);
            assert_eq!(s.string_width(&wide("ab")), 19, "18.67, a whole pixel");
            assert_eq!(s.string_width(&[]), -1, "a string the font lacks");
            s.draw_string([10, 20], [1.0; 4], &abc);
            // mode 0: about its 28 wide and 28 high
            s.draw_centered_string([100, 50], [1.0; 4], &abc, 0);
            s.draw_string_scaled([5.0, 6.0], [1.0; 4], &abc, 0.5);
            s.blit(1, 0, [3, 4], [0, 0], [8, 8], 0, 1.0);
        }
        let k = 28.0 / 21.0;
        assert_eq!(
            t.0,
            vec![("scaled", [10.0, 20.0], k), ("scaled", [86.0, 36.0], k), ("scaled", [5.0, 6.0], 0.5 * k), ("blit", [3.0, 4.0], 1.0)]
        );
    }

    /// The same calls on `r`: the bottom rail's bar on line 313 (atlas 40's
    /// 18 rows from texel row 11), its corner mirrored both ways, a panel
    /// above the cut, a piece wholly under it, a stretched one across it,
    /// and a fill across it.
    fn frame(r: &mut dyn Layout) {
        r.anchor(Anchor::Frame);
        r.blit(1, 0, [-1, 313], [0, 11], [177, 18], 0, 1.0);
        r.blit(2, 3, [440, 313], [107, 293], [11, 18], 0, 1.0);
        r.blit(3, 0, [-1, 48], [0, 0], [176, 265], 0, 1.0);
        r.blit(4, 0, [16, 330], [0, 0], [64, 8], 0, 1.0);
        r.stretch_blit(5, 0, [0, 319], [10, 12], [0, 0], [10, 24], 0, 1.0);
        r.fill_fan([1.0; 4], [[0, 300], [10, 300], [10, 340], [0, 340]]);
    }

    /// A raster cut at a line loses, of each blit across it, the rows under
    /// it with their texels (a texture's last rows, a vertically mirrored
    /// one's first), keeps its place and the rest, drops a blit wholly under
    /// it, cuts a stretched blit's texels in proportion and a fill at the
    /// line, and passes the anchor on. The control: the same calls on the
    /// raster itself reach line 331.
    #[test]
    fn a_cut_raster_draws_nothing_below_its_line() {
        let mut cut = Calls::default();
        frame(&mut Cut::new(&mut cut, 325));
        assert_eq!(cut.1, Anchor::Frame, "the anchor passed on");
        assert_eq!(
            cut.0,
            vec![
                ("blit", 0, [-1, 313], [177, 12], [0, 11], [177, 12]),
                ("blit", 3, [440, 313], [11, 12], [107, 299], [11, 12]),
                ("blit", 0, [-1, 48], [176, 265], [0, 0], [176, 265]),
                ("stretch", 0, [0, 319], [10, 6], [0, 0], [10, 12]),
                ("fill", 0, [0, 300], [10, 325], [0, 0], [0, 0]),
            ]
        );
        assert!(cut.0.iter().filter(|c| c.0 != "fill").all(|c| c.2[1] + c.3[1] <= 325), "nothing at or below line 325");
        let mut whole = Calls::default();
        frame(&mut whole);
        assert!(whole.0.iter().any(|c| c.2[1] + c.3[1] == 331), "the control: uncut, the rail reaches 331");
        assert_eq!(whole.0.len(), 6, "the control: the piece under the line drawn");
    }

    /// A 2002 file gives the layer only the surfaces the library's view
    /// answers with it; the control: its namesake gives every one of its own.
    #[test]
    fn a_2002_file_gives_the_layer_only_what_its_view_takes() {
        let surface = |id: u32, fill: u8| -> (u16, Vec<u8>) {
            let mut b = id.to_le_bytes().to_vec();
            b.extend([fill; 16]);
            (0x1000, b)
        };
        let container = |records: &[(u16, Vec<u8>)]| {
            let mut d = b"FJBO".to_vec();
            d.resize(24, 0);
            d[16..24].copy_from_slice(&24i64.to_le_bytes());
            for (ty, body) in records {
                d.extend_from_slice(&ty.to_le_bytes());
                d.extend_from_slice(&0i16.to_le_bytes());
                d.extend_from_slice(&(body.len() as i32).to_le_bytes());
                d.extend_from_slice(&0u32.to_le_bytes());
                d.extend_from_slice(body);
            }
            esf::Container::parse(d).unwrap()
        };
        let mut lib = esf::Library::new();
        let ui = lib.add("UI.CSF", container(&[surface(1, 1), surface(2, 2), surface(3, 3)]));
        let s = lib.stand_in(ui, container(&[surface(1, 9), surface(2, 2), surface(3, 8)]));
        lib.keep_frontiers(&[3]);
        lib.set_view(esf::Era::Y2002);
        // 1 changed: the 2002 file's; 2 the same bytes and 3 kept: Frontiers'
        assert_eq!([1, 2, 3].map(|id| takes_surface(&lib, s, id)), [true, false, false]);
        assert_eq!([1, 2, 3].map(|id| takes_surface(&lib, ui, id)), [true; 3]);
    }
}

/// The backdrop a full-screen window puts under itself: `BlitRect` of atlas
/// entry 32 over the frame's top 332 lines, `width` wide (642; 641 in Class
/// Mastery, and blended (mode 3, at full alpha) in the buddy list and the
/// mail's compose and inbox), which on a TV hides the world behind the
/// window. The client leaves it out, so the world shows round the window
/// (the user's choice, F3 20261021-043455, once the wide fix had run it to
/// the window's sides; the blended three until 2026-10-23, their backdrop
/// across a wide window and the compass under it); the start menu keeps its
/// own band, and the strip under a fixed chat box goes too (`chat_strip`).
pub fn window_backdrop(_vui: &vi::ui::Vui, _r: &mut dyn vi::ui::Raster, _width: i32) {}

/// The strip under the chat box while a window fixes it (`VIWndChat::
/// OnDrawSelf`'s `BlitEx` of atlas entry 32 at (200, 331), 442 by 118, with
/// `m_mode` set) and `VIWndGame`'s left piece of it under the target (at
/// (-1, 331), 203 by 125): the lower part of the backdrop that the merchant,
/// the bank, the auction and a trade cover the screen with on a TV. The
/// client leaves it out with that backdrop (`window_backdrop`), so the world
/// shows under the chat box and the target there too (the user, F3
/// 20261023-080729: "seeing green background bottom part of merchant
/// screen"); the chat box keeps its own box.
pub fn chat_strip(_vui: &vi::ui::Vui, _r: &mut dyn vi::ui::Raster, _at: [i32; 2], _size: [i32; 2]) {}
