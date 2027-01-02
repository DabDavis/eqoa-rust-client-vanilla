//! The options' Edge Smoothing and Glow (Extended > Graphics; the client's
//! own, off by default): passes over the finished scene while it is in the
//! Brightness curve's texture (`curve`), which either of them puts it in.
//!
//! - **Edge Smoothing** gives a pixel beside an edge as much of the pixel
//!   over it as the edge would cover (finish.wgsl's `fs_fxaa`): the stairs of
//!   a polygon's side and of an alpha-tested cut-out (a leaf, a fence)
//!   softened, and the detail painted on a surface kept, for one pass a frame.
//!   Against the same scene drawn at 16 samples a pixel (four places, 2026-12-29)
//!   it is nearer than no smoothing on the edges and off them alike; the way
//!   before it, a blend along every contrast, was farther off them. It draws
//!   from the scene into a texture of its own, where the scene then goes on
//!   (`Finish::smoothed`).
//! - **Glow** takes the scene's brightest pixels (a channel past
//!   [`GLOW_THRESHOLD`]) at half its size (`fs_extract`), blurs them there and
//!   again at a quarter, and adds both back, times [`GLOW_STRENGTH`], as the
//!   scene goes through the Brightness table into the frame
//!   (`fs_composite`, in place of curve.wgsl's pass): fires, spells, the sun
//!   and what Dynamic Lighting's lights brighten give off a soft light. Two
//!   looks ([`GlowLook`]): **Halo**, each pixel taking the glow times what its
//!   brightest channel lacks of full (the owner, 2026-12-07: the glow hid the
//!   moon's craters), the dark round a bright thing all of it and the bright
//!   thing itself next to none, so the moon keeps its craters and a bulb its
//!   colour; and **Full**, as Glow was first made, the glow added over the
//!   bright thing as well (the moon's lit half white at even a quarter of
//!   the strength). In lying snow Full goes over to Halo ([`Finish::white`]).
//!
//! Both run before the name plates (`Renderer::draw_plates`), so a name is
//! neither blurred nor made to glow: with either on, the plates are drawn
//! after the particles rather than under them. The labels, the overlay and
//! the 2D layer come after the table, as ever. Off, nothing here is made,
//! and the frame is drawn exactly as before. Every read is a `textureLoad`,
//! so the passes run alike on WebGPU and WebGL2.

use bytemuck::{Pod, Zeroable};

/// Glow: how much of the blurred bright pixels is added back.
pub const GLOW_STRENGTH: f32 = 0.6;
/// Glow: the brightest channel's level (of 1) a pixel starts to glow at;
/// all of it glows at full. High: the game's fogged daylight is pale, and a
/// lower one made sunlit palm trunks and pale stone glow (Freeport's docks).
pub const GLOW_THRESHOLD: f32 = 0.9;

/// Glow's look, the option's values (the owner, 2026-12-07: "add the old
/// glow, and this new glow as options people can choose between").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GlowLook {
    /// none: no pass, the frame as without
    #[default]
    Off,
    /// round bright things: each pixel takes the glow times what its
    /// brightest channel lacks of full, so a bright thing keeps its detail
    Halo,
    /// over them too, as Glow was first made: the bright thing brightened
    /// with what is round it, to white where it was near it
    Full,
}

/// A drunk player's sight (the New Year's champagne; jibrish, 2026-12-27:
/// "turns your screen woozy"): the scene swaying and seen double, its edges
/// soft. The name plates and the 2D layer come after it, so every word stays
/// where it is and sharp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Woozy {
    /// how strong, 0 to 1
    pub amount: f32,
    /// seconds, the sway's clock
    pub time: f32,
    /// false: nothing moves (Screen Shake off), the double sight and the soft
    /// edges alone
    pub sway: bool,
}

/// The two settings and the GPU's half once either is first on.
pub struct Finish {
    pub fxaa: bool,
    pub glow: GlowLook,
    /// The champagne's sway ([`Woozy`]), none sober.
    pub woozy: Option<Woozy>,
    /// How much of the ground about is white with snow, 0 to 1
    /// (`tempest::Tempest::white`): so far Full goes over to Halo. A snow field
    /// is past [`GLOW_THRESHOLD`] by day, so all of it glowed, and by night it
    /// needs little more to be white: a cast took a quarter of the screen to
    /// white (Live petition 8131).
    pub white: f32,
    gpu: Option<Gpu>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    glow: [f32; 4],
    /// the champagne's: its strength, its clock, 1 to sway
    woozy: [f32; 4],
}

struct Gpu {
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
    /// what a pass reads at a binding it does not use
    dummy: wgpu::TextureView,
    fxaa: wgpu::RenderPipeline,
    woozy: wgpu::RenderPipeline,
    extract: wgpu::RenderPipeline,
    down: wgpu::RenderPipeline,
    blur_h: wgpu::RenderPipeline,
    blur_v: wgpu::RenderPipeline,
    composite: wgpu::RenderPipeline,
    buffers: Option<Buffers>,
}

/// One texture of the passes' and its view.
struct Target {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

/// The passes' textures for one scene texture and Brightness table, and the
/// bind groups reading them.
struct Buffers {
    size: (u32, u32),
    scene: wgpu::TextureView,
    table: wgpu::TextureView,
    /// Edge Smoothing's second texture, while it is on, and what reads it:
    /// the smoothed scene (`Finish::smoothed`), or the champagne's copy
    copy: Option<(Target, wgpu::BindGroup)>,
    /// what reads the scene itself, for Edge Smoothing
    whole: wgpu::BindGroup,
    /// Glow's, while it is on
    glow: Option<Glow>,
}

struct Glow {
    half: [Target; 2],
    quarter: [Target; 2],
    extract: wgpu::BindGroup,
    half_h: wgpu::BindGroup,
    half_v: wgpu::BindGroup,
    down: wgpu::BindGroup,
    quarter_h: wgpu::BindGroup,
    quarter_v: wgpu::BindGroup,
    composite: wgpu::BindGroup,
    /// the composite of the smoothed scene, while there is one
    composite_smoothed: Option<wgpu::BindGroup>,
}

impl Default for Finish {
    fn default() -> Self {
        Self::new()
    }
}

impl Finish {
    pub fn new() -> Self {
        Finish { fxaa: false, glow: GlowLook::Off, woozy: None, white: 0.0, gpu: None }
    }

    /// Edge Smoothing and Glow, from the next frame.
    pub fn set(&mut self, fxaa: bool, glow: GlowLook) {
        self.fxaa = fxaa;
        self.glow = glow;
    }

    /// A pass reads a copy of the scene: Edge Smoothing's or the champagne's.
    fn copying(&self) -> bool {
        self.fxaa || self.woozy.is_some()
    }

    /// Glow is on, either look.
    fn glowing(&self) -> bool {
        self.glow != GlowLook::Off
    }

    /// Either is on: the scene goes through the curve's texture.
    pub fn on(&self) -> bool {
        self.copying() || self.glowing()
    }

    /// Readies the passes for the scene drawn in `scene` (`size`) and the
    /// Brightness table `table`: their textures made, or made again for a new
    /// scene texture or size; with both off, let go.
    pub(crate) fn prepare(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32), scene: &wgpu::TextureView, table: &wgpu::TextureView) {
        if !self.on() {
            if let Some(g) = &mut self.gpu {
                g.buffers = None;
            }
            return;
        }
        let (fxaa, glowing) = (self.copying(), self.glowing());
        let g = self.gpu.get_or_insert_with(|| Gpu::new(device, format));
        let fits = g.buffers.as_ref().is_some_and(|b| b.size == size && b.scene == *scene && b.table == *table && b.copy.is_some() == fxaa && b.glow.is_some() == glowing);
        if !fits {
            g.buffers = Some(g.buffers(device, format, size, scene, table, fxaa, glowing));
        }
    }

    /// Lets go of the passes' textures (the curve's texture let go).
    pub(crate) fn release(&mut self) {
        if let Some(g) = &mut self.gpu {
            g.buffers = None;
        }
    }

    /// Where the scene is once `run` has gone over it, when that is not where
    /// it was drawn: Edge Smoothing draws from it into its own texture, and
    /// what comes after goes on there. The champagne reads and draws the
    /// scene's own, so with it on the scene is copied and stays in place.
    pub(crate) fn smoothed(&self) -> Option<&wgpu::TextureView> {
        let b = self.gpu.as_ref()?.buffers.as_ref()?;
        b.copy.as_ref().filter(|_| self.fxaa && self.woozy.is_none()).map(|(t, _)| &t.view)
    }

    /// Glow's passes from the scene (its texture `texture`), then Edge
    /// Smoothing over it (so a small bright thing, softened, glows as much);
    /// nothing for one that is off. True if any ran.
    pub(crate) fn run(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture) -> bool {
        let Some(g) = &self.gpu else { return false };
        let Some(b) = &g.buffers else { return false };
        if self.glowing() || self.woozy.is_some() {
            let halo = if self.glow == GlowLook::Halo { 1.0 } else { self.white.clamp(0.0, 1.0) };
            let woozy = self.woozy.map_or([0.0; 4], |w| [w.amount.clamp(0.0, 1.0), w.time, if w.sway { 1.0 } else { 0.0 }, 0.0]);
            crate::pieces::write(queue, &g.params, 0, bytemuck::bytes_of(&Params { glow: [GLOW_STRENGTH, GLOW_THRESHOLD, halo, 0.0], woozy }));
        }
        if let Some(gl) = b.glow.as_ref().filter(|_| self.glowing()) {
            pass(encoder, &g.extract, &gl.extract, &gl.half[0].view, "glow extract");
            pass(encoder, &g.blur_h, &gl.half_h, &gl.half[1].view, "glow half across");
            pass(encoder, &g.blur_v, &gl.half_v, &gl.half[0].view, "glow half down");
            pass(encoder, &g.down, &gl.down, &gl.quarter[0].view, "glow quarter");
            pass(encoder, &g.blur_h, &gl.quarter_h, &gl.quarter[1].view, "glow quarter across");
            pass(encoder, &g.blur_v, &gl.quarter_v, &gl.quarter[0].view, "glow quarter down");
        }
        if let Some(into) = self.smoothed() {
            pass(encoder, &g.fxaa, &b.whole, into, "edge smoothing");
        } else if let Some((copy, bind)) = b.copy.as_ref() {
            for (_, pipeline, label) in [(self.fxaa, &g.fxaa, "edge smoothing"), (self.woozy.is_some(), &g.woozy, "champagne")].into_iter().filter(|p| p.0) {
                encoder.copy_texture_to_texture(texture.as_image_copy(), copy.texture.as_image_copy(), wgpu::Extent3d { width: b.size.0, height: b.size.1, depth_or_array_layers: 1 });
                pass(encoder, pipeline, bind, &b.scene, label);
            }
        }
        b.copy.is_some() || b.glow.is_some()
    }

    /// The scene with its glow, through the Brightness table, into `target`
    /// (every pixel of it); false, drawing nothing, while Glow has nothing
    /// ready. `smoothed`: the scene is where `smoothed` had it.
    pub(crate) fn composite(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, smoothed: bool) -> bool {
        let Some(g) = &self.gpu else { return false };
        let Some(gl) = g.buffers.as_ref().and_then(|b| b.glow.as_ref()).filter(|_| self.glowing()) else { return false };
        let reads = gl.composite_smoothed.as_ref().filter(|_| smoothed).unwrap_or(&gl.composite);
        pass(encoder, &g.composite, reads, target, "glow composite");
        true
    }
}

/// One full-screen pass of `pipeline` reading `bind` into `target`.
fn pass(encoder: &mut wgpu::CommandEncoder, pipeline: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, target: &wgpu::TextureView, label: &str) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind, &[]);
    pass.draw(0..3, 0..1);
}

fn target(device: &wgpu::Device, size: (u32, u32), format: wgpu::TextureFormat, label: &str, copied_to: bool) -> Target {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    if copied_to {
        usage |= wgpu::TextureUsages::COPY_DST;
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    Target { texture, view }
}

impl Gpu {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &[texture(0), texture(1), texture(2), texture(3), crate::uniform_entry(4, wgpu::ShaderStages::FRAGMENT)],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("finish.wgsl"));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("finish"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = |entry: &str| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry),
                layout: Some(&pl),
                vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("finish params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let dummy = target(device, (1, 1), format, "finish dummy", false).view;
        Gpu {
            fxaa: pipeline("fs_fxaa"),
            woozy: pipeline("fs_woozy"),
            extract: pipeline("fs_extract"),
            down: pipeline("fs_down"),
            blur_h: pipeline("fs_blur_h"),
            blur_v: pipeline("fs_blur_v"),
            composite: pipeline("fs_composite"),
            layout,
            params,
            dummy,
            buffers: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn buffers(&self, device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32), scene: &wgpu::TextureView, table: &wgpu::TextureView, fxaa: bool, glow: bool) -> Buffers {
        let bind = |source: &wgpu::TextureView, half: &wgpu::TextureView, quarter: &wgpu::TextureView, table: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("finish"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(source) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(half) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(quarter) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(table) },
                    wgpu::BindGroupEntry { binding: 4, resource: self.params.as_entire_binding() },
                ],
            })
        };
        let d = &self.dummy;
        let copy = fxaa.then(|| {
            let t = target(device, size, format, "edge smoothing copy", true);
            let b = bind(&t.view, d, d, d);
            (t, b)
        });
        let glow = glow.then(|| {
            let h = (size.0.div_ceil(2), size.1.div_ceil(2));
            let q = (h.0.div_ceil(2), h.1.div_ceil(2));
            let half = [target(device, h, format, "glow half", false), target(device, h, format, "glow half 2", false)];
            let quarter = [target(device, q, format, "glow quarter", false), target(device, q, format, "glow quarter 2", false)];
            Glow {
                extract: bind(scene, d, d, d),
                half_h: bind(&half[0].view, d, d, d),
                half_v: bind(&half[1].view, d, d, d),
                down: bind(&half[0].view, d, d, d),
                quarter_h: bind(&quarter[0].view, d, d, d),
                quarter_v: bind(&quarter[1].view, d, d, d),
                composite: bind(scene, &half[0].view, &quarter[0].view, table),
                composite_smoothed: copy.as_ref().map(|(t, _)| bind(&t.view, &half[0].view, &quarter[0].view, table)),
                half,
                quarter,
            }
        });
        Buffers { size, scene: scene.clone(), table: table.clone(), copy, whole: bind(scene, d, d, d), glow }
    }
}

#[cfg(test)]
mod tests {
    /// Every module these options touch, as naga takes it and as a page's
    /// WebGL2 is handed it (GLSL ES 3.00): the finish passes, the PS2's
    /// world (Texture Filtering), Dynamic Lighting's (HDR Lighting too) and
    /// the shadow receivers made from its text (alone and together).
    #[test]
    fn the_modules_parse_validate_and_write_webgl2() {
        use crate::lightshadow::Filter;
        use wgpu::naga::{self, back::glsl};
        let mut sources = vec![
            ("finish".to_string(), include_str!("finish.wgsl").to_string()),
            ("ps2".to_string(), include_str!("shader.wgsl").to_string()),
            ("lit".to_string(), crate::lit::LIT_WGSL.to_string()),
            ("sun".to_string(), crate::sunshadow::receivers_wgsl().expect("lit.wgsl's sun lines")),
        ];
        for filter in [Filter::Wide, Filter::Narrow, Filter::One] {
            sources.push((format!("points {filter:?}"), crate::lightshadow::receivers_wgsl(false, filter).expect("lit.wgsl's point lines")));
            sources.push((format!("both {filter:?}"), crate::lightshadow::receivers_wgsl(true, filter).expect("lit.wgsl's lines")));
        }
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