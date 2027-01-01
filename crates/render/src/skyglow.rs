//! Improved Sky (eqoa's Graphics > World option, `sky::improved`): the game's sky
//! shaded instead of one colour from horizon to horizon. Drawn after the
//! dome's layers (`skyglow.wgsl`): the hour's sky colour deeper overhead and
//! paler by the horizon, a halo round the sun, at sunrise and sunset a warm
//! band low on the sun's side and the far side cooler, a halo round the moon,
//! a faint band of far stars by night. The world's distance fog takes the
//! same colour by the horizon (shader.wgsl's `fog_rgb`, through the frame's
//! ambient w: `frame_word`), so the sky and the land meet without a seam. The
//! dome's textures, its sun, corona, moon and stars are the game's, drawn as
//! they are.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

/// This frame's look: what the hour and the weather make the sky.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyLook {
    /// The hour's sky colour (the clear the dome is drawn over).
    pub sky: Vec3,
    /// Toward the sun (unit; below the horizon by night, the moon opposite).
    pub to_sun: Vec3,
    /// The sun's colour.
    pub sun: Vec3,
    /// 0 to 1: how much of the look (0 the game's sky).
    pub strength: f32,
    /// 0 overcast (or a storm overhead) to 1 clear: the halos and bands go
    /// with it, the shading overhead and by the horizon stays.
    pub clear: f32,
    /// The night's band of far stars (0 none).
    pub band: f32,
}

static LOOK: std::sync::Mutex<Option<SkyLook>> = std::sync::Mutex::new(None);

/// The look the next frames draw (`None`: the game's sky): eqoa's
/// `viewer::lit` sets it for each frame of the world, the character select's
/// stage clears it.
pub fn set_look(l: Option<SkyLook>) {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner()) = l;
}

pub fn look() -> Option<SkyLook> {
    *LOOK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The frame's ambient w for the world's shaders (shader.wgsl's `sky_look`):
/// the strength in hundredths as its whole part, how clear the sky is as its
/// fraction; 0 off.
pub(crate) fn frame_word(l: Option<SkyLook>) -> f32 {
    match l {
        Some(l) if l.strength > 0.0 => (l.strength.clamp(0.0, 1.0) * 100.0).round().max(1.0) + l.clear.clamp(0.0, 0.999),
        _ => 0.0,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    inv: [[f32; 4]; 4],
    sky: [f32; 4],
    to_sun: [f32; 4],
    sun: [f32; 4],
    night: [f32; 4],
}

/// skyglow.wgsl with shader.wgsl's `sky_tint` part in it.
pub(crate) fn source() -> String {
    let ps2 = crate::lf(include_str!("shader.wgsl"));
    let (a, b) = ("// --- sky tint", "// --- end sky tint ---");
    let start = ps2.find(a).expect("shader.wgsl's sky tint");
    let end = ps2.find(b).expect("shader.wgsl's sky tint's end") + b.len();
    crate::lf(include_str!("skyglow.wgsl")).replace("// --- sky tint goes here ---", &ps2[start..end])
}

/// The cloud layer (`fs_cloud`): the dome's texture, how much of it, and
/// where its palest channel turns to cloud (the clear sky's blue is pale in
/// red, its clouds white; the dark clouds' greys all pale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    pub texture: i32,
    pub amount: f32,
    pub from: f32,
    pub to: f32,
}

/// The sky's shade, its glow and its cloud layer.
pub(crate) struct Pipelines {
    mul: wgpu::RenderPipeline,
    add: wgpu::RenderPipeline,
    cloud: wgpu::RenderPipeline,
}

pub(crate) struct SkyGlow {
    pipelines: Pipelines,
    layout: wgpu::BindGroupLayout,
    buf: wgpu::Buffer,
    bg: wgpu::BindGroup,
    /// a material group's uniform the cloud's group is made with (unread)
    pub(crate) layer_buf: wgpu::Buffer,
    pub(crate) clouds: Option<(Clouds, wgpu::BindGroup)>,
}

impl SkyGlow {
    /// Its pipelines, the depth tested by `compare`: always passed, or
    /// (`depthfirst`) only where nothing solid was drawn.
    pub(crate) fn pipelines(&self, device: &wgpu::Device, format: wgpu::TextureFormat, material_layout: &wgpu::BindGroupLayout, compare: wgpu::CompareFunction) -> Pipelines {
        Self::make(device, format, &self.layout, material_layout, compare)
    }

    fn make(device: &wgpu::Device, format: wgpu::TextureFormat, layout: &wgpu::BindGroupLayout, material_layout: &wgpu::BindGroupLayout, compare: wgpu::CompareFunction) -> Pipelines {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("improved sky"), source: wgpu::ShaderSource::Wgsl(source().into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("improved sky"), bind_group_layouts: &[Some(layout)], immediate_size: 0 });
        let cloud_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("improved sky clouds"), bind_group_layouts: &[Some(layout), Some(material_layout)], immediate_size: 0 });
        use wgpu::{BlendComponent as C, BlendFactor as Fa, BlendOperation as Op};
        let keep = C { src_factor: Fa::Zero, dst_factor: Fa::One, operation: Op::Add };
        let make = |entry: &str, color: C, pl: &wgpu::PipelineLayout| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("improved sky"),
                layout: Some(pl),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState { color, alpha: keep }), write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        let mul = make("fs_mul", C { src_factor: Fa::Zero, dst_factor: Fa::Src, operation: Op::Add }, &pl);
        let add = make("fs_add", C { src_factor: Fa::One, dst_factor: Fa::One, operation: Op::Add }, &pl);
        let cloud = make("fs_cloud", C { src_factor: Fa::SrcAlpha, dst_factor: Fa::OneMinusSrcAlpha, operation: Op::Add }, &cloud_pl);
        Pipelines { mul, add, cloud }
    }

    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat, material_layout: &wgpu::BindGroupLayout) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("improved sky"),
            entries: &[crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let pipelines = Self::make(device, format, &layout, material_layout, wgpu::CompareFunction::Always);
        let layer_buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("improved sky clouds"), size: 80, usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false });
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("improved sky"),
            size: std::mem::size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("improved sky"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }],
        });
        SkyGlow { pipelines, layout, buf, bg, layer_buf, clouds: None }
    }

    /// The look through the sky's view-projection `vp` at `time` seconds.
    pub(crate) fn write(&self, queue: &wgpu::Queue, vp: Mat4, l: &SkyLook, time: f32) {
        let u = Uniform {
            inv: vp.inverse().to_cols_array_2d(),
            sky: l.sky.extend(l.strength.clamp(0.0, 1.0)).to_array(),
            to_sun: l.to_sun.normalize_or(Vec3::NEG_Y).extend(l.clear.clamp(0.0, 1.0)).to_array(),
            sun: l.sun.extend(time).to_array(),
            night: {
                let k = l.strength.clamp(0.0, 1.0);
                let c = self.clouds.as_ref().map_or(Clouds { texture: 0, amount: 0.0, from: 0.0, to: 1.0 }, |(c, _)| *c);
                [l.band.max(0.0) * k * l.clear.clamp(0.0, 1.0), c.amount * k, c.from, c.to.max(c.from + 1e-3)]
            },
        };
        crate::pieces::write(queue, &self.buf, 0, bytemuck::bytes_of(&u));
    }

    /// Both passes, over what the dome drew.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, tested: Option<&Pipelines>) {
        let p = tested.unwrap_or(&self.pipelines);
        pass.set_bind_group(0, &self.bg, &[]);
        pass.set_pipeline(&p.mul);
        pass.draw(0..3, 0..1);
        if let Some((c, g)) = self.clouds.as_ref().filter(|(c, _)| c.amount > 0.0) {
            let _ = c;
            pass.set_pipeline(&p.cloud);
            pass.set_bind_group(1, g, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_pipeline(&p.add);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    /// The world's word: off at no strength, else the strength in
    /// hundredths and how clear as the fraction.
    #[test]
    fn the_frame_word_carries_strength_and_clearness() {
        use super::{SkyLook, frame_word};
        let l = |strength: f32, clear: f32| Some(SkyLook { sky: glam::Vec3::ONE, to_sun: glam::Vec3::Y, sun: glam::Vec3::ONE, strength, clear, band: 0.0 });
        assert_eq!(frame_word(None), 0.0);
        assert_eq!(frame_word(l(0.0, 1.0)), 0.0);
        let w = frame_word(l(1.0, 0.25));
        assert_eq!((w.floor(), (w.fract() * 100.0).round()), (100.0, 25.0));
        let w = frame_word(l(0.5, 1.0));
        assert!(w.floor() == 50.0 && w.fract() > 0.99, "{w}");
    }

    /// The pass's source has shader.wgsl's sky tint in it.
    #[test]
    fn the_source_takes_the_sky_tint() {
        let s = super::source();
        assert!(s.contains("fn sky_tint(") && !s.contains("sky tint goes here"));
    }
}
