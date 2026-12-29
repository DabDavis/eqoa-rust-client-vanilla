//! Improved Water (eqoa's Options > Extended > Graphics > World, off by
//! default; the owner's of 2026-12-07: the water of the November liquids
//! pilot, which the owner passed, brought to this renderer, its lava, slime,
//! mud and disease left out). `water.wgsl` says what is drawn.
//!
//! Only the first layer of a batch the client tagged as water
//! (`esf::Model::water_batches`, `eqoa::water_surfaces`) is drawn through
//! the pipelines here; with the option off none is made, no tag is asked
//! for and nothing is drawn or copied differently. The pilot slowed the game
//! where it was on, and this keeps what it showed at a fraction of the cost:
//! - a zone's runs stay recorded in their bundles, the water drawn in them
//!   through its own pipelines (the pilot drew every run again each frame
//!   while any water option was on); a run with water in it is recorded
//!   again only when the option, the copy's textures or a lighting's
//!   pipelines change (`Renderer::rewater`, `GpuGroup`'s runs' `water_gen`);
//! - every other fragment runs the game's shaders, unchanged (the pilot's
//!   ran all five liquids' code in every fragment of the world);
//! - no extra vertices (the pilot cut each water triangle into up to 256 for
//!   its swells, kept on the GPU even with the options off);
//! - the opaque copy the reflections and the shoreline read is made only in
//!   a frame some water is in view, at the window's size or less (`Capture`),
//!   by one pass;
//! - the reflections' ray is cheaper and runs only where it would show
//!   (`water.wgsl`).

use bytemuck::{Pod, Zeroable};
use std::cell::Cell;

/// The PS2's light (Dynamic Lighting off): shader.wgsl, water.wgsl, then
/// water_ps2.wgsl's entry points.
pub(crate) const PS2_WGSL: &str = concat!(include_str!("shader.wgsl"), "\n", include_str!("water.wgsl"), "\n", include_str!("water_ps2.wgsl"));

/// The lit modules' part: water.wgsl, then water_lit.wgsl's entry points,
/// after the module's own text (`lit_source`).
const LIT_PART: &str = concat!(include_str!("water.wgsl"), "\n", include_str!("water_lit.wgsl"));

/// The sun's visibility the glints take: the vertices' (colour.a × static.a),
/// or with Sun Shadows the lesser of that and the map's.
const SEEN: &str = "fn water_sun_seen(i: LitOut, n: vec3<f32>) -> f32 {\n    return clamp(i.base.w, 0.0, 1.0);\n}\n";
const SEEN_SHADOWED: &str = "fn water_sun_seen(i: LitOut, n: vec3<f32>) -> f32 {\n    return min(clamp(i.base.w, 0.0, 1.0), sun_shadow(i, n));\n}\n";

/// A lit module's text `source` (lit.rs's, or a receivers' with the sun's
/// map when `sun`) with the water's entry points after it.
pub(crate) fn lit_source(source: &str, sun: bool) -> String {
    [source, LIT_PART, if sun { SEEN_SHADOWED } else { SEEN }].join("\n")
}

/// The screen-space ray's call in `water_colour`, which Traced Reflections
/// put their ray in place of (`traced_source`).
const SCREEN_RAY: &str = "water_scene_reflection(rel, n, reflected, length(rel))";
/// Where `water_colour` asks for the scene only where it would show.
const GATE: &str = "if (share > 0.06 && fog > 0.02) {";

/// A traced receivers' text `source` (`rt::receivers_wgsl_in(false)`, its
/// structure giving a hit's vertices back: `rt::vertex_return`) with the
/// water's entry points after it, its reflections traced
/// (`waterrt.wgsl`'s `water_traced_reflection` for the screen's ray). `None`
/// if the call or its gate is not there once.
pub(crate) fn traced_source(source: &str) -> Option<String> {
    (LIT_PART.matches(SCREEN_RAY).count() == 1 && LIT_PART.matches(GATE).count() == 1).then(|| {
        // the debug view's second way (`rt::reflect_debug` 2): every
        // fragment of the water sends its ray, past the gate
        let part = LIT_PART
            .replace(SCREEN_RAY, "water_traced_reflection(rel, n, reflected, length(rel))")
            .replace(GATE, "if ((share > 0.06 && fog > 0.02) || sun.lamps.z == 2u) {");
        [source, &part, SEEN_SHADOWED, include_str!("waterrt.wgsl")].join("\n")
    })
}

/// water.wgsl's `Water`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Default)]
pub(crate) struct WaterUniform {
    pub(crate) inverse_view_proj: [[f32; 4]; 4],
    pub(crate) sky: [f32; 4],
    pub(crate) size: [f32; 4],
    pub(crate) march: [u32; 4],
    /// Character Reflections (`Renderer::set_character_reflections`): x 1
    /// when on (`water.wgsl`'s `water_surface`), y 1 when this frame's
    /// mirrored characters were drawn, w the plane's height less the eye's.
    pub(crate) mirror: [f32; 4],
}

/// The reflections' ray: its steps and its halvings (`water.wgsl`).
pub(crate) const MARCH: [u32; 4] = [12, 4, 0, 0];

/// The largest copy each way before it is halved (`Capture::size_for`).
const COPY_MOST: (u32, u32) = (2560, 1600);

/// The copy's textures are made this much larger than asked each way, and
/// only ever grow, so a window dragged larger makes them again a few times,
/// not each frame (each time, the water's runs are recorded again).
const COPY_STEP: u32 = 256;

/// The opaque copy's textures: the scene's colour (the reflections') and its
/// depth in RGBA8 (the reflections' ray and the shoreline), at least `size`;
/// while Character Reflections is on, its mirror target too.
pub(crate) struct Capture {
    pub(crate) size: (u32, u32),
    scene: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// Character Reflections' target: the characters near the water drawn
    /// mirrored under its plane (`Renderer::draw_mirror`), its colour and
    /// its depth (read as the copy pass reads the frame's: by a nearest
    /// sampler, as every backend can); `None` while it is off.
    mirror: Option<(wgpu::TextureView, wgpu::TextureView)>,
}

impl Capture {
    /// The copy's size for a frame of `frame` pixels: the frame's, halved
    /// each way while it is larger than `COPY_MOST` (Render Scale x2 or x4,
    /// a large display): the reflections and the shoreline at about the
    /// window's size, a quarter or a sixteenth of the memory and the copying.
    pub(crate) fn size_for(frame: (u32, u32)) -> (u32, u32) {
        let (mut w, mut h) = (frame.0.max(1), frame.1.max(1));
        while w > COPY_MOST.0 || h > COPY_MOST.1 {
            w = w.div_ceil(2);
            h = h.div_ceil(2);
        }
        (w, h)
    }

    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32), mirror: bool) -> Capture {
        let size = (size.0.max(1).next_multiple_of(COPY_STEP), size.1.max(1).next_multiple_of(COPY_STEP));
        let texture = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Capture {
            size,
            scene: texture("water's opaque scene", format),
            depth: texture("water's opaque depth", wgpu::TextureFormat::Rgba8Unorm),
            mirror: mirror.then(|| (texture("character reflections", format), texture("character reflections' depth", crate::DEPTH_FORMAT))),
        }
    }

    /// Bytes on the GPU.
    pub(crate) fn bytes(&self) -> u64 {
        self.size.0 as u64 * self.size.1 as u64 * if self.mirror.is_some() { 16 } else { 8 }
    }
}

/// What `Renderer::prepare_water` readied for one frame's world: its target
/// and depth, their size, the copy's, and the copy pass's sources.
struct Armed {
    target: wgpu::TextureView,
    depth: wgpu::TextureView,
    frame: (u32, u32),
    copy: (u32, u32),
    sources: wgpu::BindGroup,
}

/// The water's pipelines, its group 0 and its copy.
pub(crate) struct Water {
    /// Group 0 of its pipelines: the frame's uniform (binding 0, as the
    /// game's), the water's, the copy's scene and depth, a linear sampler.
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) bg: wgpu::BindGroup,
    pub(crate) uniform: wgpu::Buffer,
    frame_buf: wgpu::Buffer,
    linear: wgpu::Sampler,
    nearest: wgpu::Sampler,
    /// The layer's pipeline with the PS2's light.
    pub(crate) ps2: wgpu::RenderPipeline,
    /// With Dynamic Lighting's, Sun Shadows', Light Shadows' and both
    /// shadows' (`[unbaked, baked]`), made once each is (`Renderer::make_water`).
    pub(crate) lit: Option<[wgpu::RenderPipeline; 2]>,
    pub(crate) sun: Option<[wgpu::RenderPipeline; 2]>,
    pub(crate) points: Option<[wgpu::RenderPipeline; 2]>,
    pub(crate) both: Option<[wgpu::RenderPipeline; 2]>,
    copy_layout: wgpu::BindGroupLayout,
    copy: wgpu::RenderPipeline,
    /// A texel, bound until the first copy and after `release`.
    blank: wgpu::TextureView,
    /// A depth texel, the mirrored characters' depth while there is none.
    blank_depth: wgpu::TextureView,
    /// Character Reflections: whether the copy is to carry the mirror target
    /// (`Renderer::set_character_reflections`; the next `prepare` makes it).
    pub(crate) mirror_wanted: bool,
    pub(crate) capture: Option<Capture>,
    armed: Option<Armed>,
    /// Whether this frame's copy was made (`take`), for `finish`'s count.
    pub(crate) copied: Cell<u64>,
    format: wgpu::TextureFormat,
}

impl Water {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, frame_buf: &wgpu::Buffer, layouts: [&wgpu::BindGroupLayout; 2], format: wgpu::TextureFormat) -> Water {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fs,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("water frame"),
            entries: &[
                crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                crate::uniform_entry(1, fs),
                texture(2, true),
                texture(3, false),
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                // Character Reflections: the mirrored characters' colour,
                // their depth, and the nearest sampler that reads it
                texture(5, true),
                texture(6, false),
                wgpu::BindGroupLayoutEntry { binding: 7, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering), count: None },
            ],
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water"),
            size: size_of::<WaterUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("water nearest"), ..Default::default() });
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("water"), source: wgpu::ShaderSource::Wgsl(PS2_WGSL.into()) });
        let pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(&layout), Some(layouts[0]), Some(layouts[1])],
            immediate_size: 0,
        });
        let ps2 = crate::model_pipeline(device, &pipeline_layout, &module, ("vs_water", "fs_water"), 3, false, format);
        let copy_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("water copy"),
            entries: &[
                texture(0, true),
                texture(1, false),
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering), count: None },
                crate::uniform_entry(4, fs),
            ],
        });
        let copy_module = crate::kept::shader_module(device, wgpu::include_wgsl!("water_copy.wgsl"));
        let copy_pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("water copy"), bind_group_layouts: &[Some(&copy_layout)], immediate_size: 0 });
        let target = |format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let copy = crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
            label: Some("water copy"),
            layout: Some(&copy_pipeline_layout),
            vertex: wgpu::VertexState { module: &copy_module, entry_point: Some("vs_copy"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &copy_module,
                entry_point: Some("fs_copy"),
                compilation_options: Default::default(),
                targets: &[target(format), target(wgpu::TextureFormat::Rgba8Unorm)],
            }),
            multiview_mask: None,
            cache: crate::pipecache::of(device).as_ref(),
        });
        // until the first copy: a texel each
        let blank = crate::upload_rgba(device, queue, 1, 1, &[0; 4]);
        let blank_depth = crate::depth_view(device, 1, 1);
        let bg = Self::group(device, &layout, frame_buf, &uniform, [&blank, &blank, &blank, &blank_depth], [&linear, &nearest]);
        Water {
            layout,
            bg,
            uniform,
            frame_buf: frame_buf.clone(),
            linear,
            nearest,
            ps2,
            lit: None,
            sun: None,
            points: None,
            both: None,
            copy_layout,
            copy,
            blank,
            blank_depth,
            mirror_wanted: false,
            capture: None,
            armed: None,
            copied: Cell::new(0),
            format,
        }
    }

    /// `views`: the copy's scene and depth, the mirrored characters' colour
    /// and depth; `samplers`: linear, nearest.
    fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, frame: &wgpu::Buffer, uniform: &wgpu::Buffer, views: [&wgpu::TextureView; 4], samplers: [&wgpu::Sampler; 2]) -> wgpu::BindGroup {
        let [scene, depth, mirror, mirror_depth] = views;
        let [linear, nearest] = samplers;
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water frame"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(linear) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(mirror) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(mirror_depth) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(nearest) },
            ],
        })
    }

    /// A lit module's two water pipelines (`[unbaked, baked]`) over its text
    /// `source` (with the sun's map when `sun`) and its group 3, `layout3`.
    pub(crate) fn lit_pipelines(&self, device: &wgpu::Device, source: &str, sun: bool, layouts: [&wgpu::BindGroupLayout; 2], layout3: &wgpu::BindGroupLayout) -> [wgpu::RenderPipeline; 2] {
        self.pipelines_over(device, &lit_source(source, sun), layouts, layout3)
    }

    /// The pipelines over the `k`th lighting, where there is one: 0 Dynamic
    /// Lighting alone, 1 with Sun Shadows, 2 with Light Shadows, 3 with both
    /// (`Renderer::make_water`, and `ahead`'s).
    pub(crate) fn over_lighting(&self, device: &wgpu::Device, k: usize, layouts: [&wgpu::BindGroupLayout; 2], lit: Option<&crate::lit::Lit>, sun: Option<&crate::sunshadow::Sun>, points: Option<&crate::lightshadow::Points>) -> Option<[wgpu::RenderPipeline; 2]> {
        use crate::{lit, rt, sunshadow};
        Some(match k {
            0 => self.lit_pipelines(device, lit::LIT_WGSL, false, layouts, &lit?.layout3),
            1 => {
                let s = sun?;
                match &s.water3 {
                    // traced: the top level in its own group 3 (`Sun::water3`),
                    // and with Traced Reflections the water's ray through it
                    Some((layout3, _)) if s.water_rf => self.pipelines_over(device, &traced_source(&rt::vertex_return(&rt::receivers_wgsl_in(false)?)?)?, layouts, layout3),
                    Some((layout3, _)) => self.lit_pipelines(device, &rt::receivers_wgsl_in(false)?, true, layouts, layout3),
                    None => self.lit_pipelines(device, &sunshadow::receivers_wgsl()?, true, layouts, &s.layout3),
                }
            }
            2 => {
                let r = &points?.receivers;
                self.lit_pipelines(device, &r.source, false, layouts, &r.layout3)
            }
            _ => {
                let r = points?.with_sun.as_ref()?;
                self.lit_pipelines(device, &r.source, true, layouts, &r.layout3)
            }
        })
    }

    /// `lit_pipelines` over a whole module's text `text` (the water's
    /// entry points in it already: `lit_source`, `traced_source`).
    pub(crate) fn pipelines_over(&self, device: &wgpu::Device, text: &str, layouts: [&wgpu::BindGroupLayout; 2], layout3: &wgpu::BindGroupLayout) -> [wgpu::RenderPipeline; 2] {
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("lit water"), source: wgpu::ShaderSource::Wgsl(text.into()) });
        let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("lit water"),
            bind_group_layouts: &[Some(&self.layout), Some(layouts[0]), Some(layouts[1]), Some(layout3)],
            immediate_size: 0,
        });
        ["fs_lit_water", "fs_lit_water_baked"].map(|fs| crate::model_pipeline(device, &layout, &module, ("vs_lit", fs), 3, false, self.format))
    }

    /// Readies the copy for a world drawn into `target` over `depth`: its
    /// textures made (larger) if they are too small, then `true` (its group
    /// 0 is new: what records it must be recorded again). A target the copy
    /// cannot read (a window's own surface) readies nothing; nor does
    /// `None`, which forgets the last.
    pub(crate) fn prepare(&mut self, device: &wgpu::Device, at: Option<(&wgpu::TextureView, &wgpu::TextureView)>) -> bool {
        let Some((target, depth)) = at.filter(|(t, _)| t.texture().usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)) else {
            self.armed = None;
            return false;
        };
        let t = target.texture();
        let frame = (t.width(), t.height());
        let copy = Capture::size_for(frame);
        let mut remade = false;
        // made again larger, or with the mirror target come or gone
        if !self.capture.as_ref().is_some_and(|c| c.size.0 >= copy.0 && c.size.1 >= copy.1 && c.mirror.is_some() == self.mirror_wanted) {
            let grown = self.capture.as_ref().map_or(copy, |c| (c.size.0.max(copy.0), c.size.1.max(copy.1)));
            let c = Capture::new(device, self.format, grown, self.mirror_wanted);
            let (mirror, mirror_depth) = c.mirror.as_ref().map_or((&self.blank, &self.blank_depth), |(m, d)| (m, d));
            self.bg = Self::group(device, &self.layout, &self.frame_buf, &self.uniform, [&c.scene, &c.depth, mirror, mirror_depth], [&self.linear, &self.nearest]);
            self.capture = Some(c);
            self.armed = None;
            remade = true;
        }
        if !self.armed.as_ref().is_some_and(|a| a.target == *target && a.depth == *depth && a.frame == frame) {
            let sources = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water copy"),
                layout: &self.copy_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(target) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.linear) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.nearest) },
                    wgpu::BindGroupEntry { binding: 4, resource: self.uniform.as_entire_binding() },
                ],
            });
            self.armed = Some(Armed { target: target.clone(), depth: depth.clone(), frame, copy, sources });
        }
        remade
    }

    /// The copy's textures let go (Improved Water turned off): the bind
    /// group 0 is new, so what records it is recorded again.
    pub(crate) fn release(&mut self, device: &wgpu::Device) {
        self.capture = None;
        self.armed = None;
        self.bg = Self::group(device, &self.layout, &self.frame_buf, &self.uniform, [&self.blank, &self.blank, &self.blank, &self.blank_depth], [&self.linear, &self.nearest]);
    }

    /// The frame's and the copy's sizes when a world drawn into `target`
    /// over `depth` can be copied this frame (`prepare` readied them).
    pub(crate) fn ready_for(&self, target: &wgpu::TextureView, depth: &wgpu::TextureView) -> Option<((u32, u32), (u32, u32))> {
        let a = self.armed.as_ref().filter(|a| a.target == *target && a.depth == *depth)?;
        self.capture.as_ref()?;
        Some((a.frame, a.copy))
    }

    /// Character Reflections' target: its colour and depth, and the part of
    /// them this frame draws (the copy's size), when readied with it.
    pub(crate) fn mirror_target(&self) -> Option<(&wgpu::TextureView, &wgpu::TextureView, (u32, u32))> {
        let (a, c) = (self.armed.as_ref()?, self.capture.as_ref()?);
        let (m, d) = c.mirror.as_ref()?;
        Some((m, d, a.copy))
    }

    /// The opaque copy, between the opaque layers and the blended ones.
    pub(crate) fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        let (Some(a), Some(c)) = (self.armed.as_ref(), self.capture.as_ref()) else { return };
        let attachment = |view| {
            Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water's opaque copy"),
            color_attachments: &[attachment(&c.scene), attachment(&c.depth)],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_viewport(0.0, 0.0, a.copy.0 as f32, a.copy.1 as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, a.copy.0, a.copy.1);
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &a.sources, &[]);
        pass.draw(0..3, 0..1);
        self.copied.set(self.copied.get() + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_copy_is_the_window_s_size_or_halved_past_it() {
        assert_eq!(Capture::size_for((1280, 720)), (1280, 720));
        assert_eq!(Capture::size_for((2560, 1440)), (2560, 1440));
        // Render Scale x2 and x4 of a 1080p window: the window's again
        assert_eq!(Capture::size_for((3840, 2160)), (1920, 1080));
        assert_eq!(Capture::size_for((7680, 4320)), (1920, 1080));
        assert_eq!(Capture::size_for((0, 0)), (1, 1));
        assert_eq!(Capture::size_for((2561, 10)), (1281, 5));
    }

    /// Traced Reflections' module (the traced receivers' text, its
    /// structure giving a hit's vertices back, the water's entry points
    /// with the traced ray in place of the screen's) as naga takes it with
    /// ray queries; and the plain traced one still calls the screen's ray.
    #[test]
    fn the_traced_reflections_module_validates() {
        use wgpu::naga::{self, valid::Capabilities};
        let receivers = crate::rt::receivers_wgsl_in(false).expect("the traced receivers");
        let text = traced_source(&crate::rt::vertex_return(&receivers).expect("one structure")).expect("one call");
        assert!(text.starts_with("enable wgpu_ray_query_vertex_return;"), "the directive first");
        assert!(text.contains("water_traced_reflection(rel, n, reflected, length(rel))") && !text.contains(SCREEN_RAY), "the traced ray in its place");
        assert!(text.contains("acceleration_structure<vertex_return>"));
        let plain = lit_source(&receivers, true);
        assert!(plain.contains(SCREEN_RAY) && !plain.contains("fn water_traced_reflection"));
        for (name, src) in [("traced", text), ("plain", plain)] {
            let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), Capabilities::RAY_QUERY | Capabilities::RAY_HIT_VERTEX_POSITION)
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        // the water's group 3: its top level gives the hit's vertices back
        // only while the reflections are traced
        let tlas = |rf| crate::rt::water_entries(rf).into_iter().find(|e| e.binding == 1).map(|e| e.ty);
        assert_eq!(tlas(true), Some(wgpu::BindingType::AccelerationStructure { vertex_return: true }));
        assert_eq!(tlas(false), Some(wgpu::BindingType::AccelerationStructure { vertex_return: false }));
    }

    /// Every water module as naga takes it, and as a page's WebGL2 is
    /// handed it (GLSL ES 3.00): the PS2's, and the lit ones' over lit.rs's,
    /// Sun Shadows' and Light Shadows' (alone and with the sun's) texts.
    #[test]
    fn the_water_modules_parse_and_validate() {
        use wgpu::naga::{self, back::glsl};
        use crate::lightshadow::Filter;
        let mut sources = vec![("ps2".to_string(), PS2_WGSL.to_string())];
        sources.push(("lit".into(), lit_source(crate::lit::LIT_WGSL, false)));
        sources.push(("sun".into(), lit_source(&crate::sunshadow::receivers_wgsl().unwrap(), true)));
        for filter in [Filter::Wide, Filter::Narrow, Filter::One] {
            sources.push((format!("points {filter:?}"), lit_source(&crate::lightshadow::receivers_wgsl(false, filter).unwrap(), false)));
            sources.push((format!("both {filter:?}"), lit_source(&crate::lightshadow::receivers_wgsl(true, filter).unwrap(), true)));
        }
        sources.push(("copy".into(), include_str!("water_copy.wgsl").into()));
        for (name, src) in sources {
            let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let options = glsl::Options {
                version: glsl::Version::Embedded { version: 300, is_webgl: true },
                writer_flags: glsl::WriterFlags::ADJUST_COORDINATE_SPACE | glsl::WriterFlags::FORCE_POINT_SIZE,
                binding_map: Default::default(),
                zero_initialize_workgroup_memory: true,
            };
            assert!(!module.entry_points.is_empty(), "{name}: no entry points");
            for ep in &module.entry_points {
                let pipeline = glsl::PipelineOptions { shader_stage: ep.stage, entry_point: ep.name.clone(), multiview: None };
                let mut text = String::new();
                glsl::Writer::new(&mut text, &module, &info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default())
                    .and_then(|mut w| w.write().map(|_| ()))
                    .unwrap_or_else(|e| panic!("{name} {}: {e:?}", ep.name));
                assert!(text.starts_with("#version 300 es"), "{name} {}", ep.name);
            }
        }
    }
}
