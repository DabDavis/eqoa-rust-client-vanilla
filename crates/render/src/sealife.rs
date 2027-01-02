//! The life in the water (Options > Extended > Graphics > Effects, Underwater
//! Life; `sealife.wgsl`): the client hands over a few shapes and their skins
//! once (`Art`), then each frame where each creature is and how it moves
//! (`Life::bodies`). A look only: nothing here can be met or picked, and with
//! the option off none of it is made or drawn.

use crate::View;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::cell::{Cell, RefCell};
use std::ops::Range;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// How far along the body, and how loose it hangs (`sealife.wgsl`).
    pub part: [f32; 2],
}

/// How a body moves (`sealife.wgsl`'s `motion.w`).
pub mod moves {
    pub const FISH: f32 = 0.0;
    pub const PLANT: f32 = 1.0;
    pub const LEGS: f32 = 2.0;
    pub const JELLY: f32 = 3.0;
    pub const RAY: f32 = 4.0;
    pub const STILL: f32 = 5.0;
}

/// One creature or plant in a frame.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct Body {
    /// Its place in the world (less the eye by the time it is drawn), its size.
    pub at: [f32; 3],
    pub size: f32,
    /// The way it heads, of length 1, and how tall it is stretched.
    pub ahead: [f32; 3],
    pub tall: f32,
    pub tint: [f32; 4],
    /// Its stroke, how hard it swims or sways, how it turns, and its `moves`.
    pub motion: [f32; 4],
    /// Its skin, its shine, and a number of its own.
    pub look: [f32; 4],
}

/// A skin's texels each way.
pub const SKIN: usize = 128;

/// The shapes and the skins.
#[derive(Clone, Debug, Default)]
pub struct Art {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    /// Each shape's indices, and whether it is seen through (drawn last).
    pub shapes: Vec<(Range<u32>, bool)>,
    /// `SKIN` by `SKIN` RGBA each.
    pub skins: Vec<Vec<u8>>,
}

/// This frame's life (`Renderer::life`).
#[derive(Default)]
pub struct Life {
    /// Each shape's bodies, by `Art::shapes`.
    pub bodies: Vec<Vec<Body>>,
    /// The swimmer the plants give way to, and how far round.
    pub swimmer: Option<(Vec3, f32)>,
}

impl Life {
    pub fn clear(&mut self) {
        self.bodies.iter_mut().for_each(Vec::clear);
        self.swimmer = None;
    }

    pub fn any(&self) -> bool {
        self.bodies.iter().any(|b| !b.is_empty())
    }
}

/// The most bodies drawn in a frame.
pub const MOST: usize = 6000;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sun_dir: [f32; 4],
    sun: [f32; 4],
    ambient: [f32; 4],
    fog_color: [f32; 4],
    fog: [f32; 4],
    swimmer: [f32; 4],
    haze: [[f32; 4]; 3],
}

pub(crate) struct Sealife {
    bg: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    solid: wgpu::RenderPipeline,
    clear: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    bodies: wgpu::Buffer,
    shapes: Vec<(Range<u32>, bool)>,
    /// This frame's: each shape's bodies in the buffer.
    runs: RefCell<Vec<(usize, Range<u32>)>>,
    scratch: RefCell<Vec<Body>>,
    pub(crate) drawn: Cell<(u32, u32)>,
}

impl Sealife {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat, art: &Art) -> Sealife {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("sea life"),
            entries: &[
                crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: fs, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let module = crate::kept::shader_module(device, wgpu::include_wgsl!("sealife.wgsl"));
        let pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("sea life"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        const MESH: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2];
        const EACH: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let make = |label, fragment, blend| {
            crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_life"),
                    compilation_options: Default::default(),
                    buffers: &[
                        Some(wgpu::VertexBufferLayout { array_stride: size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &MESH }),
                        Some(wgpu::VertexBufferLayout { array_stride: size_of::<Body>() as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &EACH }),
                    ],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::LessEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        let buffer = |label, bytes: &[u8], usage| {
            let b = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: (bytes.len() as u64).next_multiple_of(4), usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&b, 0, bytes);
            b
        };
        let mut indices = art.indices.clone();
        indices.resize(indices.len().next_multiple_of(2), 0);
        let skins = upload_skins(device, queue, &art.skins);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor { label: Some("sea life"), size: size_of::<Uniform>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sea life"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Sealife {
            bg: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sea life"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&skins) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) },
                ],
            }),
            uniform,
            solid: make("sea life", "fs_life", None),
            clear: make("sea life, seen through", "fs_clear", Some(wgpu::BlendState::ALPHA_BLENDING)),
            vertices: buffer("sea life's shapes", bytemuck::cast_slice(&art.vertices), wgpu::BufferUsages::VERTEX),
            indices: buffer("sea life's indices", bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX),
            bodies: device.create_buffer(&wgpu::BufferDescriptor { label: Some("sea life's bodies"), size: (MOST * size_of::<Body>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            shapes: art.shapes.clone(),
            runs: Default::default(),
            scratch: Default::default(),
            drawn: Default::default(),
        }
    }

    /// This frame's bodies and light given to the card, before its passes.
    pub(crate) fn ready(&self, queue: &wgpu::Queue, life: &Life, view: &View, clock: f64, haze: Option<[[f32; 4]; 3]>) {
        let (mut runs, mut all) = (self.runs.borrow_mut(), self.scratch.borrow_mut());
        runs.clear();
        all.clear();
        let eye = view.eye;
        // the solid first, then what is seen through
        for clear in [false, true] {
            for (k, bodies) in life.bodies.iter().enumerate().filter(|(k, _)| self.shapes.get(*k).is_some_and(|s| s.1 == clear)) {
                let from = all.len();
                all.extend(bodies.iter().take(MOST - from).map(|b| Body { at: (Vec3::from(b.at) - eye).to_array(), ..*b }));
                if all.len() > from {
                    runs.push((k, from as u32..all.len() as u32));
                }
            }
        }
        self.drawn.set((all.len() as u32, runs.iter().map(|(k, r)| self.shapes[*k].0.len() as u32 / 3 * r.len() as u32).sum()));
        if all.is_empty() {
            return;
        }
        crate::pieces::write(queue, &self.bodies, 0, bytemuck::cast_slice(&all));
        let (fog_color, fog) = view.fog.map_or(([0.0; 4], [0.0, 1.0, 0.0, 0.0]), |(n, f, c)| (c.extend(1.0).to_array(), [n, f.max(n + 1e-3), 0.0, 0.0]));
        let toward = -view.sun_dir.normalize_or(Vec3::NEG_Y);
        let u = Uniform {
            view_proj: view.from_eye().to_cols_array_2d(),
            eye: [eye.x.rem_euclid(512.0), eye.y, eye.z.rem_euclid(512.0), (clock % 7200.0) as f32],
            sun_dir: toward.extend(0.16).to_array(),
            sun: view.sun.extend(0.0).to_array(),
            ambient: view.ambient.extend(0.0).to_array(),
            fog_color,
            fog,
            haze: haze.unwrap_or_default(),
            swimmer: life.swimmer.map_or([0.0, -1e6, 0.0, 0.01], |(p, r)| (p - eye).extend(r).to_array()),
        };
        crate::pieces::write(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Drawn in the world's opaque pass, and what is seen through with it or
    /// (`some` true alone) first over the water's haze, which goes by what is
    /// behind; the draws made.
    pub(crate) fn draw<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, some: &[bool]) -> u32 {
        let runs = self.runs.borrow();
        let runs = || runs.iter().filter(|(k, _)| some.contains(&self.shapes[*k].1));
        if runs().next().is_none() {
            return 0;
        }
        pass.set_bind_group(0, &self.bg, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_vertex_buffer(1, self.bodies.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        let mut clear = None;
        for (k, r) in runs() {
            let (indices, seen_through) = &self.shapes[*k];
            if clear.replace(*seen_through) != Some(*seen_through) {
                pass.set_pipeline(if *seen_through { &self.clear } else { &self.solid });
            }
            pass.draw_indexed(indices.clone(), 0, r.clone());
        }
        runs().count() as u32
    }
}

/// The skins as the layers of a texture, with their smaller levels: each the
/// mean of four, by how much of each there is (a cut edge takes no colour
/// from what was cut away), as much of it kept as at full size.
fn upload_skins(device: &wgpu::Device, queue: &wgpu::Queue, skins: &[Vec<u8>]) -> wgpu::TextureView {
    let levels = SKIN.trailing_zeros() + 1;
    // (six square layers, or any number of sixes, OpenGL is given as the sides
    // of a cube, and reads another skin for each: one more then, left empty)
    let layers = skins.len().max(2);
    let layers = if layers % 6 == 0 { layers + 1 } else { layers };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sea life's skins"),
        size: wgpu::Extent3d { width: SKIN as u32, height: SKIN as u32, depth_or_array_layers: layers as u32 },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (layer, skin) in skins.iter().enumerate() {
        let (mut side, mut texels) = (SKIN, skin.clone());
        for level in 0..levels {
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
                &texels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 4), rows_per_image: None },
                wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
            );
            side /= 2;
            let from = |x: usize, y: usize| -> [f32; 4] { std::array::from_fn(|k| texels[(y * side * 2 + x) * 4 + k] as f32) };
            texels = (0..side * side)
                .flat_map(|i| {
                    let (x, y) = (i % side * 2, i / side * 2);
                    let four = [from(x, y), from(x + 1, y), from(x, y + 1), from(x + 1, y + 1)];
                    let a: f32 = four.iter().map(|t| t[3]).sum();
                    let rgb = |k: usize| four.iter().map(|t| t[k] * (t[3] + 0.01)).sum::<f32>() / (a + 0.04);
                    [rgb(0), rgb(1), rgb(2), (a * 0.25 * 1.12).min(255.0)].map(|v| v.round() as u8)
                })
                .collect();
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}
