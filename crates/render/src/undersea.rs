//! Improved Water seen from under it (Options > Extended > Graphics > World;
//! `undersea.wgsl`): the water's haze over the finished world, the sun's
//! shafts and its net of light, the surface from beneath and the specks that
//! drift in it. Drawn while the eye is in the water (`Under`, which the
//! client works out: `eqoa::undersea`), from Improved Water's opaque copy and
//! right after it: what blends (spells, auras, a jellyfish) comes over it. A
//! look only; with the option off none of this is made or run.

use crate::{View, water::Water};
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::cell::RefCell;

/// The water the eye is in, for a frame (`Renderer::under`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    /// Its surface's height in the world, and how deep it is there.
    pub level: f32,
    pub deep: f32,
    /// How murky: a river or a pond, 1; the sea, 0.
    pub fresh: f32,
    /// How rough the surface is, 0 to 1 (a storm's).
    pub rough: f32,
    /// How much of the sun gets to it, 0 (a storm, a cave) to 1.
    pub sunny: f32,
}

/// How far over the surface the eye's near edge may still be in the water.
pub const LAPS: f32 = 0.45;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    inverse_view_proj: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    touch: [f32; 4],
    sun_dir: [f32; 4],
    sun: [f32; 4],
    deep: [f32; 4],
    shallow: [f32; 4],
    takes: [f32; 4],
    sky: [f32; 4],
    size: [f32; 4],
    sea: [f32; 4],
    beams: [[f32; 4]; 2],
}

/// The specks: and on a chip built into the processor.
const SPECKS: [u32; 2] = [900, 350];

pub(crate) struct Undersea {
    device: wgpu::Device,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    dim: wgpu::RenderPipeline,
    haze: wgpu::RenderPipeline,
    speck: wgpu::RenderPipeline,
    /// The surface over the eye, in the depth alone, and the depth there as it
    /// was before (`lid`).
    lid: wgpu::RenderPipeline,
    unlid: wgpu::RenderPipeline,
    /// Its group over the copy's textures, and the one of them it is for.
    bg: RefCell<Option<(wgpu::BindGroup, wgpu::TextureView)>>,
    light: bool,
}

/// What the water does to light: what a unit takes of each colour, and its
/// own colour looking down and up, in full day.
fn colours(fresh: f32) -> [Vec3; 3] {
    let mix = |a: [f32; 3], b: [f32; 3]| Vec3::from(a).lerp(Vec3::from(b), fresh.clamp(0.0, 1.0));
    [mix([0.050, 0.020, 0.016], [0.070, 0.036, 0.050]), mix([0.022, 0.285, 0.440], [0.060, 0.220, 0.190]), mix([0.200, 0.720, 0.860], [0.330, 0.660, 0.520])]
}

impl Undersea {
    pub(crate) fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Undersea {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let texture = |binding, filterable, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fs,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension, multisampled: false },
            count: None,
        };
        let sampler = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None };
        let (flat, array) = (wgpu::TextureViewDimension::D2, wgpu::TextureViewDimension::D2Array);
        let layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("undersea"),
            entries: &[crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT), texture(1, true, flat), texture(2, false, flat), sampler(3), texture(4, true, flat), texture(5, true, array), sampler(6)],
        });
        let text = include_str!("undersea.wgsl").to_string();
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("undersea"), source: wgpu::ShaderSource::Wgsl(text.into()) });
        let pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("undersea"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        use wgpu::BlendFactor::{Dst, One, OneMinusSrcAlpha, Src, Zero};
        let keep = wgpu::BlendComponent { src_factor: Zero, dst_factor: One, operation: wgpu::BlendOperation::Add };
        let make = |label, vs, fragment, (src_factor, dst_factor), topology| {
            crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(wgpu::BlendState { color: wgpu::BlendComponent { src_factor, dst_factor, operation: wgpu::BlendOperation::Add }, alpha: keep }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        let depth = |compare| wgpu::DepthStencilState { format: crate::DEPTH_FORMAT, depth_write_enabled: Some(true), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() };
        let lidded = |label, fragment, compare, targets: &[Option<wgpu::ColorTargetState>]| {
            crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_lid"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: Some(depth(compare)),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fragment), compilation_options: Default::default(), targets }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        let (whole, strip) = (wgpu::PrimitiveTopology::TriangleList, wgpu::PrimitiveTopology::TriangleStrip);
        Undersea {
            uniform: device.create_buffer(&wgpu::BufferDescriptor { label: Some("undersea"), size: size_of::<Uniform>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
            // (twice source times what is there: up to double it)
            dim: make("undersea, dimmed", "vs_whole", "fs_dim", (Dst, Src), whole),
            haze: make("undersea, haze", "vs_whole", "fs_haze", (One, OneMinusSrcAlpha), whole),
            speck: make("undersea, specks", "vs_speck", "fs_speck", (One, One), strip),
            lid: lidded("undersea, its surface", "fs_lid", wgpu::CompareFunction::LessEqual, &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::empty() })]),
            unlid: lidded("undersea, its surface gone", "fs_unlid", wgpu::CompareFunction::Always, &[]),
            layout,
            device: device.clone(),
            bg: RefCell::new(None),
            light: crate::device_info(device).device_type == wgpu::DeviceType::IntegratedGpu,
        }
    }

    /// The water round the eye over `target`, once the world's solid half is
    /// drawn there and copied.
    pub(crate) fn draw(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, w: &Water, u: &Under, view: &View, ripples: &crate::Ripples, clock: f64) {
        let Some(c) = w.copied() else { return };
        let mut bg = self.bg.borrow_mut();
        if bg.as_ref().is_none_or(|b| b.1 != *c.scene) {
            use wgpu::BindingResource::{Sampler, TextureView};
            let touch = c.touch.create_view(&Default::default());
            let all = [self.uniform.as_entire_binding(), TextureView(c.scene), TextureView(c.depth), Sampler(c.linear), TextureView(&touch), TextureView(c.grain), Sampler(c.repeat)];
            let entries: Vec<_> = all.into_iter().enumerate().map(|(k, resource)| wgpu::BindGroupEntry { binding: k as u32, resource }).collect();
            *bg = Some((self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("undersea"), layout: &self.layout, entries: &entries }), c.scene.clone()));
        }
        let k = self.light as usize;
        crate::pieces::write(queue, &self.uniform, 0, bytemuck::bytes_of(&uniform(u, view, ripples, clock, c.frame, c.copy)));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("undersea"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &bg.as_ref().expect("made above").0, &[]);
        pass.set_pipeline(&self.dim);
        pass.draw(0..3, 0..1);
        pass.set_pipeline(&self.haze);
        pass.draw(0..3, 0..1);
        if u.level > view.eye.y {
            pass.set_pipeline(&self.speck);
            pass.draw(0..4, 0..SPECKS[k]);
        }
    }

    /// The surface over the eye put in the depth, first of the blended pass:
    /// what blends over the water (a torch on a pier) is behind it.
    pub(crate) fn lid<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>) {
        if let Some(b) = self.bg.borrow().as_ref() {
            pass.set_pipeline(&self.lid);
            pass.set_bind_group(0, &b.0, &[]);
            pass.draw(0..4, 0..1);
        }
    }

    /// The depth as it was before `lid`, out of the copy: names are seen
    /// through the surface.
    pub(crate) fn unlid(&self, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView) {
        let bg = self.bg.borrow();
        let Some(b) = bg.as_ref() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("undersea, its surface gone"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.unlid);
        pass.set_bind_group(0, &b.0, &[]);
        pass.draw(0..4, 0..1);
    }

    /// The copy it read let go, as Improved Water lets go of it.
    pub(crate) fn release(&self) {
        *self.bg.borrow_mut() = None;
    }
}

/// What the water does to what is seen through it, for `sealife`: what a unit
/// takes, and its own light looking down and up, as `uniform` gives them.
pub(crate) fn haze(u: &Under, view: &View) -> [[f32; 4]; 3] {
    let k = uniform(u, view, &Default::default(), 0.0, (1, 1), (1, 1));
    [k.takes, k.deep, k.shallow]
}

fn uniform(u: &Under, view: &View, ripples: &crate::Ripples, clock: f64, frame: (u32, u32), copy: (u32, u32)) -> Uniform {
    let rel = view.from_eye().as_dmat4();
    let eye = view.eye;
    // the day: the sun's light and the sky's, as the world has them
    // (its colour less than the world's: the night's is a deep violet, and
    // the water has its own; a dark day's a little lifted, as an eye would)
    let day = (view.ambient * 0.6 + view.sun * 0.7).min(Vec3::ONE);
    let grey = Vec3::splat(day.dot(Vec3::new(0.3, 0.5, 0.2)));
    let day = day.lerp(grey, 0.55).max(Vec3::splat(0.004)).powf(0.72);
    let toward = -view.sun_dir.normalize_or(Vec3::NEG_Y);
    // (the light bends down as it comes in, by water's 1.333)
    let flat = Vec3::new(toward.x, 0.0, toward.z) / 1.333;
    let down = Vec3::new(flat.x, (1.0 - flat.length_squared()).max(0.1).sqrt(), flat.z).normalize();
    let e = down.cross(Vec3::new(0.31, 0.0, 0.95)).normalize();
    let sun = u.sunny.clamp(0.0, 1.0) * ((toward.y + 0.05) / 0.35).clamp(0.0, 1.0);
    let [takes, deep, shallow] = colours(u.fresh);
    // less light where the eye is deeper
    let low = (-(u.level - eye.y).max(0.0) * 0.014).exp();
    let map = (crate::RIPPLE_CELLS as f32) * crate::RIPPLE_CELL;
    let at = |v: f32| (v / map).rem_euclid(1.0);
    let on = ripples.any && ripples.plane.is_some_and(|p| (p - u.level).abs() < 0.5);
    Uniform {
        inverse_view_proj: rel.inverse().as_mat4().to_cols_array_2d(),
        view_proj: rel.as_mat4().to_cols_array_2d(),
        eye: [eye.x.rem_euclid(512.0), u.level - eye.y, eye.z.rem_euclid(512.0), (clock % 7200.0) as f32],
        touch: [at(eye.x), on as i32 as f32, at(eye.z), 0.0],
        sun_dir: down.extend(sun).to_array(),
        sun: view.sun.min(Vec3::ONE).extend(0.0).to_array(),
        deep: (deep * day * low).extend(0.0).to_array(),
        shallow: (shallow * day * low).extend(0.0).to_array(),
        takes: takes.extend(1.0).to_array(),
        sky: view.clear.extend(1.0).to_array(),
        size: [frame.0 as f32, frame.1 as f32, copy.0 as f32, copy.1 as f32],
        sea: [u.rough, u.deep, 1.0, 0.0],
        beams: [e.extend(0.0).to_array(), down.cross(e).extend(0.0).to_array()],
    }
}
