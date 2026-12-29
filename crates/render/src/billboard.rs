//! Particles, as the billboard program draws them (`VIRaster::BeginBillboards`
//! and the VU1 program `VIBbRender`, read in `decomp/vu`): a screen-aligned
//! quad per particle at its own view depth, its UVs one of seven
//! sprite-sheet layouts, its colour the particle's, the material's GS state
//! (blend mode, Z test and write) per emitter. Drawn after everything else,
//! as `VIParticleSystem::Render` runs at the end of the scene.
//!
//! With the options' Particles at PS2 (`Renderer::set_ps2_particles`), the
//! world's runs of blend mode 3 that do not write Z are blended as the GS
//! blends them into the PS2's 16-bit frame (`fog16`, as the ground fog's
//! fans): a particle's material is `SetDither(0)`'s, so each blend adds the
//! pixel's DIMX entry (0 to 3) and cuts the low three bits, and many faint
//! particles stop short of their colour, each its own, where eight bits a
//! channel pile them up into a darker mass (the Red Swarming Death's swarm:
//! some fifty puffs of a tenth to a quarter on a pixel). The four entries'
//! frames are averaged, as a television showed them, so the matrix leaves no
//! pattern of columns on the screen (`fog16`).

use crate::{DEPTH_FORMAT, Renderer, Textures};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use std::sync::Arc;

/// The 28 corner UVs of the seven layouts (`BeginBillboards`' constant
/// block), four a layout: (left, bottom), (left, top), (right, bottom),
/// (right, top). Layout 0 is the whole sheet, 1-4 its quadrants, 5-6 its
/// halves.
const UVS: [[f32; 2]; 28] = [
    [0.0, 1.0], [0.0, 0.0], [1.0, 1.0], [1.0, 0.0],
    [0.0, 0.5], [0.0, 0.0], [0.5, 0.5], [0.5, 0.0],
    [0.5, 0.5], [0.5, 0.0], [1.0, 0.5], [1.0, 0.0],
    [0.0, 1.0], [0.0, 0.5], [0.5, 1.0], [0.5, 0.5],
    [0.5, 1.0], [0.5, 0.5], [1.0, 1.0], [1.0, 0.5],
    [0.0, 1.0], [0.0, 0.0], [0.5, 1.0], [0.5, 0.0],
    [0.5, 1.0], [0.5, 0.0], [1.0, 1.0], [1.0, 0.0],
];

/// The pipeline a run takes as the GS draws its material: `key` is (blend,
/// Z test, Z write) as the material says, `textured` whether its texture is
/// there. `VIMaterial::ConstructTextPass` gives a textured layer that blends
/// the TEST that fails every pixel's alpha test and keeps its colour only
/// (ATST never, AFAIL RGB only), so it never writes Z whatever its Z-write
/// flag; a solid layer (`ConstructSolidFillPass`) and an opaque one write as
/// the flag says.
pub(crate) fn gs_key(key: (usize, bool, bool), textured: bool) -> (usize, bool, bool) {
    let (blend, ztest, zwrite) = key;
    (blend, ztest, zwrite && (blend == 0 || !textured))
}

/// One particle: its centre (world), half-size, frame (`m_frame << 2`, the
/// first of its four UVs) and colour.
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub center: [f32; 3],
    pub half: [f32; 2],
    pub frame: i32,
    pub color: [f32; 4],
}

/// An emitter's particles and its material.
#[derive(Clone, Debug)]
pub struct Batch {
    /// the texture's DictID (0 none: white)
    pub texture: i32,
    /// 0 opaque (alpha-tested), 1 add, 2 subtract, 3 alpha, 4 multiply
    pub blend: usize,
    pub ztest: bool,
    pub zwrite: bool,
    pub quads: Vec<Quad>,
}

/// Triangle strips in world space (`VIRaster::BeginTriStrip` as
/// `VILightning::Render` and `VITrailFx::Render` use it), one colour or a
/// colour per vertex, drawn through the billboard program with the corners
/// at zero.
#[derive(Clone, Debug)]
pub struct Strips {
    /// the texture's DictID (0 none: white)
    pub texture: i32,
    /// as `Batch::blend`
    pub blend: usize,
    pub ztest: bool,
    pub zwrite: bool,
    pub color: [f32; 4],
    /// each strip's vertices: (u, v), (x, y, z)
    pub strips: Vec<Vec<([f32; 2], [f32; 3])>>,
    /// a colour per vertex, in place of `color` (`VIRaster::Color` before
    /// each `Vertex`); empty for one colour
    pub colors: Vec<Vec<[f32; 4]>>,
}

/// One copy of an opaque decoration model's material. Its triangle list
/// (UV and offset from the model's centre) is shared by all its bulbs.
pub struct DecorInstance {
    pub triangles: Arc<[([f32; 2], Vec3)]>,
    pub center: Vec3,
    pub scale: f32,
    pub color: [f32; 4],
}

pub struct DecorBatch {
    pub texture: i32,
    pub instances: Vec<DecorInstance>,
}

#[derive(Default)]
pub struct Decorations {
    pub cords_and_presents: Vec<Strips>,
    pub globes: Vec<DecorBatch>,
    pub worn_glass: Vec<Strips>,
}

/// A run of vertices to draw: the pipeline (blend, Z test, Z write), the
/// texture, the first vertex and the end, and whether it is blended as the
/// PS2's 16-bit frame keeps a blend (`fog16`).
type Run = ((usize, bool, bool), i32, u32, u32, bool);

/// A run as `draw_verts` draws it: its key as the GS takes it (`gs_key`),
/// its vertices, its texture's key and view, and whether it is a PS2 run.
type Draw = ((usize, bool, bool), u32, u32, Option<u64>, Option<wgpu::TextureView>, bool);

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vert {
    center: [f32; 3],
    corner: [f32; 2],
    uv: [f32; 2],
    color: [f32; 4],
}

impl Decorations {
    fn vertices(&self, verts: &mut Vec<Vert>, draws: &mut Vec<Run>) {
        append_strips(&self.cords_and_presents, verts, draws);
        for batch in &self.globes {
            let start = verts.len() as u32;
            verts.reserve(batch.instances.iter().map(|i| i.triangles.len()).sum());
            for bulb in &batch.instances {
                verts.extend(bulb.triangles.iter().map(|&(uv, offset)| Vert {
                    center: (bulb.center + offset * bulb.scale).to_array(),
                    corner: [0.0; 2],
                    uv,
                    color: bulb.color,
                }));
            }
            if verts.len() as u32 > start {
                draws.push(((0, true, true), batch.texture, start, verts.len() as u32, false));
            }
        }
        append_strips(&self.worn_glass, verts, draws);
    }
}

/// The frame's matrix from the eye, and `verts` moved to that eye: what the
/// billboard program draws. The matrix is worked as the models' is
/// (`from_eye`), so a ribbon or a ball keeps its place on what it hangs on. A
/// view with no translation (the sky's) has its eye at 0: nothing moves.
fn eye_relative(view: Mat4, proj: Mat4, verts: &[Vert]) -> (Mat4, Vec<Vert>) {
    let o = view.as_dmat4().inverse().transform_point3(glam::DVec3::ZERO).as_vec3();
    let o = if o.is_finite() { o } else { Vec3::ZERO };
    let verts = verts.iter().map(|v| Vert { center: (Vec3::from(v.center) - o).to_array(), ..*v }).collect();
    (crate::from_eye(proj, view, o), verts)
}

fn append_strips(strips: &[Strips], verts: &mut Vec<Vert>, draws: &mut Vec<Run>) {
    for s in strips {
        let start = verts.len() as u32;
        for (k, strip) in s.strips.iter().enumerate() {
            let v = |i: usize| Vert { center: strip[i].1, corner: [0.0, 0.0], uv: strip[i].0, color: s.colors.get(k).and_then(|c| c.get(i)).copied().unwrap_or(s.color) };
            for i in 2..strip.len() {
                verts.extend([v(i - 2), v(i - 1), v(i)]);
            }
        }
        if verts.len() as u32 > start {
            draws.push(((s.blend.min(4), s.ztest, s.zwrite), s.texture, start, verts.len() as u32, false));
        }
    }
}

#[cfg(test)]
mod decor_tests {
    use super::*;

    /// The billboard program puts a point where the models' program puts it,
    /// seen from a camera stepping 2 mm at a time by Freeport's Christmas
    /// tree: the same place on the screen and the same depth, at every step.
    /// The controls are how it was: the models through `proj * view` in
    /// floats and the billboards through the view and the projection apart,
    /// tens of centimetres apart in depth, a different way at each step (the
    /// tree's ribbon, cords and balls fought the boughs as the camera moved;
    /// the owner, 2026-12-23), and the whole picture that far off where it
    /// should have been.
    #[test]
    fn billboards_are_drawn_where_the_models_are() {
        let tree = glam::DVec3::new(25270.0, 68.0, 15755.0);
        let proj = glam::camera::rh::proj::directx::perspective(40f32.to_radians(), 16.0 / 9.0, 0.3, 800.0);
        let vert = |p: Vec3| Vert { center: p.to_array(), corner: [0.0; 2], uv: [0.0; 2], color: [1.0; 4] };
        // how far along the view a depth of this projection is
        let distance = |c: glam::Vec4| f64::from(proj.w_axis.z) / (f64::from(c.z / c.w) + f64::from(proj.z_axis.z));
        let (mut screen, mut depth, mut apart, mut wobble) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for k in 0..200 {
            let eye = (tree + glam::DVec3::new(-30.0, 10.0, -30.0 - 0.002 * k as f64)).as_vec3();
            let view = glam::camera::rh::view::look_at_mat4(eye, tree.as_vec3(), Vec3::Y);
            let p = (tree + glam::DVec3::new(-5.0, 3.0, -6.0)).as_vec3();
            // the models': the frame's `View`, as `viewer::lit` makes it
            let frame = crate::View { camera: Some((proj, view)), eye: view.inverse().w_axis.truncate(), ..crate::View::daylight(proj * view) };
            let want = frame.from_eye() * (p - frame.eye).extend(1.0);
            let (rel, verts) = eye_relative(view, proj, &[vert(p)]);
            let got = rel * Vec3::from(verts[0].center).extend(1.0);
            screen = screen.max(f64::from((got.truncate() / got.w - want.truncate() / want.w).truncate().length()));
            depth = depth.max((distance(got) - distance(want)).abs());
            // as it was
            let old = crate::View { camera: None, ..frame };
            let old_models = old.from_eye() * (p - old.eye).extend(1.0);
            let o = view.as_dmat4().inverse().transform_point3(glam::DVec3::ZERO);
            let own = (view.as_dmat4() * glam::DMat4::from_translation(o)).as_mat4();
            let old_billboard = proj * (own * (p - o.as_vec3()).extend(1.0));
            apart = apart.max((distance(old_billboard) - distance(old_models)).abs());
            wobble = wobble.max((distance(old_models) - distance(want)).abs());
        }
        eprintln!("billboards off the models by at most {screen:e} of the screen, {depth:.5} m of depth; as it was {apart:.3} m apart, the picture {wobble:.3} m off");
        assert!(screen < 1e-5, "on the screen: {screen} off the models'");
        assert!(depth < 0.01, "in depth: {depth} m off the models'");
        assert!(apart > 0.1, "the control, as it was: {apart} m apart");
        assert!(wobble > 0.1, "the control, `proj * view` in floats: {wobble} m off");
        // the sky's view (no translation): nothing moves
        let sky = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let p = vert(Vec3::new(1.0, 2.0, -3.0));
        let (rel, verts) = eye_relative(sky, proj, &[p]);
        assert!(rel.abs_diff_eq(proj * sky, 1e-6), "{rel} {}", proj * sky);
        assert_eq!(verts[0].center, p.center);
    }

    #[test]
    fn shared_bulbs_keep_the_vertex_bytes_and_draw_order() {
        let uv = [[0.0, 1.0], [0.5, 0.0], [1.0, 1.0]];
        let mesh: Arc<[_]> = Arc::from([(uv[0], Vec3::X), (uv[1], Vec3::Y), (uv[2], Vec3::Z)]);
        let mut legacy = Strips { texture: 7, blend: 0, ztest: true, zwrite: true, color: [1.0; 4], strips: vec![], colors: vec![] };
        let mut instances = Vec::new();
        for (center, scale, color) in [(Vec3::splat(25319.16), 0.17, [1.5, 0.1, 0.2, 1.0]), (Vec3::ZERO, 4.0, [0.1, 1.1, 0.3, 1.0])] {
            legacy.strips.push(mesh.iter().map(|&(uv, p)| (uv, (center + p * scale).to_array())).collect());
            legacy.colors.push(vec![color; 3]);
            instances.push(DecorInstance { triangles: Arc::clone(&mesh), center, scale, color });
        }
        let cord = Strips { texture: 9, ..legacy.clone() };
        let glass = Strips { texture: 0, ..legacy.clone() };
        let mut expected = Vec::new();
        let mut expected_runs = Vec::new();
        append_strips(&[cord.clone(), legacy, glass.clone()], &mut expected, &mut expected_runs);
        let decor = Decorations {
            cords_and_presents: vec![cord], globes: vec![DecorBatch { texture: 7, instances }], worn_glass: vec![glass],
        };
        let mut actual = Vec::new();
        let mut actual_runs = Vec::new();
        decor.vertices(&mut actual, &mut actual_runs);
        assert_eq!(bytemuck::cast_slice::<Vert, u8>(&actual), bytemuck::cast_slice::<Vert, u8>(&expected));
        assert_eq!(actual_runs, expected_runs);
    }

    /// Two eyes of one frame (`Renderer::set_eye`) each draw the strips and
    /// the decorations queued for it, and the last lets them go. The control:
    /// two frames of one view, the second has neither. Needs a graphics
    /// adapter; without one it says so and passes.
    #[test]
    fn what_is_queued_for_a_frame_is_drawn_for_each_of_its_eyes() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        let strip = |x: f32| Strips { texture: 0, blend: 0, ztest: true, zwrite: true, color: [1.0; 4], strips: vec![vec![([0.0; 2], [x, -0.5, -2.0]), ([0.0; 2], [x, 0.5, -2.0]), ([0.0; 2], [x + 0.4, -0.5, -2.0])]], colors: vec![] };
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 1.0, 0.1, 100.0);
        // the pixels drawn left and right of the middle: a decoration, a strip
        let mut draw = |eyes: [(u32, u32); 2]| {
            r.strips = vec![strip(0.2)];
            r.set_decor(Decorations { cords_and_presents: vec![strip(-0.6)], ..Default::default() });
            eyes.map(|(k, n)| {
                r.set_eye(k, n, None);
                let size = wgpu::Extent3d { width: 64, height: 64, depth_or_array_layers: 1 };
                let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
                let target = device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: crate::TARGET_FORMAT, usage, view_formats: &[] });
                let (color, depth) = (target.create_view(&Default::default()), crate::depth_view(&device, 64, 64));
                let mut enc = device.create_command_encoder(&Default::default());
                r.draw(&queue, &mut enc, &color, &depth, &crate::View { clear: Vec3::ZERO, ..crate::View::daylight(proj) }, &[]);
                r.draw_decor(&device, &queue, &mut enc, &color, &depth, Mat4::IDENTITY, proj, &|_: i32| None);
                r.draw_queued_strips(&device, &queue, &mut enc, &color, &depth, Mat4::IDENTITY, proj, &|_: i32| None);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 64 * 256, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                enc.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(64) } }, size);
                queue.submit([enc.finish()]);
                buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
                device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
                let px = crate::read_mapped(&buffer).expect("mapped");
                let lit = |right: bool| px.chunks(4).enumerate().filter(|(i, p)| (i % 64 >= 32) == right && p[0] > 0).count();
                (lit(false), lit(true))
            })
        };
        let [left, right] = draw([(0, 2), (1, 2)]);
        assert!(left.0 > 50 && left.1 > 50, "{left:?}");
        assert_eq!(left, right, "the second eye the same");
        let [first, second] = draw([(0, 1), (0, 1)]);
        assert_eq!(first, left);
        assert_eq!(second, (0, 0), "the control: let go by the first");
        assert!(r.strips.is_empty() && r.decor.is_empty());
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameU {
    view_proj: [[f32; 4]; 4],
    proj: [[f32; 4]; 4],
    flags: [f32; 4],
    fog: [f32; 4],
    fog_color: [f32; 4],
}

pub(crate) struct Billboards {
    shader: wgpu::ShaderModule,
    frame_layout: wgpu::BindGroupLayout,
    tex_layout: wgpu::BindGroupLayout,
    layout: wgpu::PipelineLayout,
    pipelines: std::collections::HashMap<(usize, bool, bool), wgpu::RenderPipeline>,
    sampler: wgpu::Sampler,
    /// what each of a frame's draws keeps from frame to frame (`Slot`)
    slots: [Option<Kept>; 5],
    /// a texture's bind group by its key (`Textures::key`; none: white),
    /// made once, until the texture is let go (`forget_texture`)
    groups: std::collections::HashMap<Option<u64>, wgpu::BindGroup>,
    /// the PS2 particles' sums (`fs_sums`, into `fog16`'s two targets) and
    /// their colours' spread over those sums (`fs_spread`), by whether they
    /// are Z tested, made at the first
    sums: std::collections::HashMap<bool, wgpu::RenderPipeline>,
    spread: std::collections::HashMap<bool, wgpu::RenderPipeline>,
}

/// A frame's draws through the billboard program, each with buffers of its
/// own kept between frames (made anew every frame, they were 31 uniform
/// buffers, 62 bind groups and a vertex buffer a frame under the Lavastorm's
/// fireballs, which in a page held it near 50 fps at Klick'Anon, F3
/// 20261027-025514). Each is drawn at most once a submit: its buffers are
/// written by the queue, which writes before the submit's commands run.
#[derive(Clone, Copy)]
enum Slot {
    /// the sky's billboards (stars, the weather's lightning patches)
    Sky = 0,
    /// the world's triangle strips (lightning, weapon trails)
    Strips = 1,
    /// the world's billboards (particles, rain, snow, fireballs)
    World = 2,
    /// the world's billboards drawn after the shadows (the weather's,
    /// `draw_late_billboards`)
    Late = 3,
    /// the world's own opaque strips (a server's decorations: the lights'
    /// cords, the presents), drawn with the world, before the name plates
    /// (`draw_decor`)
    Decor = 4,
}

/// A slot's vertex buffer (grown, never shrunk) and its two frame
/// uniforms with their bind groups: an opaque run's (blend 0) and the rest's.
struct Kept {
    verts: wgpu::Buffer,
    capacity: u64,
    frames: [(wgpu::Buffer, wgpu::BindGroup); 2],
}

impl Billboards {
    /// The texture under `key` let go (`Renderer::let_go`, a pack's past
    /// its budget): its bind group made again when next drawn.
    pub(crate) fn forget_texture(&mut self, key: u64) {
        self.groups.remove(&Some(key));
    }

    /// The slots' kept vertex buffers, in bytes.
    pub(crate) fn kept_bytes(&self) -> u64 {
        self.slots.iter().flatten().map(|k| k.capacity).sum()
    }

    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("billboard.wgsl"));
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("billboard frame"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("billboard texture"),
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
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("billboards"),
            bind_group_layouts: &[Some(&frame_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        Billboards {
            shader,
            frame_layout,
            tex_layout,
            layout,
            pipelines: Default::default(),
            sampler,
            slots: [None, None, None, None, None],
            groups: Default::default(),
            sums: Default::default(),
            spread: Default::default(),
        }
    }

    /// A PS2 particle's sums pipeline (`second` false: `fs_sums`, adding into
    /// `fog16`'s two targets) or its spread's (`fs_spread`, into its third,
    /// the sums read through `sums_layout`): the particles as they are
    /// drawn, Z tested as their material says and never written.
    fn ps2_pipeline(&mut self, device: &wgpu::Device, ztest: bool, second: bool, sums_layout: &wgpu::BindGroupLayout) {
        let (shader, frame_layout, tex_layout, layout) = (&self.shader, &self.frame_layout, &self.tex_layout, &self.layout);
        let made = if second { &mut self.spread } else { &mut self.sums };
        made.entry(ztest).or_insert_with(|| {
            let spread_layout;
            let layout = if second {
                spread_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("billboards spread"),
                    bind_group_layouts: &[Some(frame_layout), Some(tex_layout), Some(sums_layout)],
                    immediate_size: 0,
                });
                &spread_layout
            } else {
                layout
            };
            let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4];
            let add = wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add };
            let blend = Some(wgpu::BlendState { color: add, alpha: add });
            let sums_targets = [
                Some(wgpu::ColorTargetState { format: crate::fog16::SUMS_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL }),
                Some(wgpu::ColorTargetState { format: crate::fog16::SQUARES_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL }),
            ];
            let spread_targets = [Some(wgpu::ColorTargetState { format: crate::fog16::COLOURS_FORMAT, blend, write_mask: wgpu::ColorWrites::ALL })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(if second { "billboards spread" } else { "billboards sums" }),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(if ztest { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Always }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(if second { "fs_spread" } else { "fs_sums" }),
                    compilation_options: Default::default(),
                    targets: if second { &spread_targets } else { &sums_targets },
                }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        });
    }

    fn pipeline(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat, key: (usize, bool, bool)) -> &wgpu::RenderPipeline {
        let (blend, ztest, zwrite) = key;
        self.pipelines.entry(key).or_insert_with(|| {
            let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x2, 3 => Float32x4];
            let state = crate::blend_state(blend);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("billboard"),
                layout: Some(&self.layout),
                vertex: wgpu::VertexState {
                    module: &self.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })],
                },
                primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleList, cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(zwrite),
                    depth_compare: Some(if ztest { wgpu::CompareFunction::LessEqual } else { wgpu::CompareFunction::Always }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &self.shader,
                    entry_point: Some(if blend == 4 { "fs_dims" } else { "fs_main" }),
                    compilation_options: Default::default(),
                    // colour only: the target's alpha stays 1 (render's model pipelines)
                    targets: &[Some(wgpu::ColorTargetState { format, blend: state, write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        })
    }
}

impl Renderer {
    /// Whether the world's particles of blend mode 3 that do not write Z are
    /// blended as the GS blends them into the PS2's 16-bit frame (`fog16`:
    /// the frame as five bits a channel, DTHE on, a particle's material
    /// under the DIMX matrix of `SetDither(0)`), where the renderer can add
    /// their sums up (`set_ps2_sums`): the options' Particles at PS2. The
    /// other blend modes, and every particle while it is off, are drawn as
    /// they are.
    pub fn set_ps2_particles(&mut self, on: bool) {
        self.ps2_particles = on;
    }

    /// The particles, over what `draw` drew (`view` and `proj` are the frame's
    /// own, not composed), in the order given; `strips` first.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_billboards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        batches: &[Batch],
        textures: &Textures,
    ) {
        self.billboards(device, queue, encoder, target, depth, view, proj, batches, textures, Slot::World, None);
    }

    /// `draw_billboards` into the rectangle `rect` of the target (x, y,
    /// width, height in its pixels), as `draw_viewport` draws a window's 3D:
    /// the particles of character select's arena and of the items in the
    /// figure's hands (`VIRaster::Viewport`), `view` and `proj` the window's.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_billboards_viewport(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        batches: &[Batch],
        textures: &Textures,
        rect: [u32; 4],
    ) {
        self.billboards(device, queue, encoder, target, depth, view, proj, batches, textures, Slot::World, Some(rect));
    }

    /// The world's billboards after the shadows and the strips
    /// (`VIScene::Render`: the weather after `RenderShadows`, the spell
    /// effects and the trails), as `draw_billboards` draws them but through a
    /// buffer of their own.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_late_billboards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        batches: &[Batch],
        textures: &Textures,
    ) {
        self.billboards(device, queue, encoder, target, depth, view, proj, batches, textures, Slot::Late, None);
    }

    /// Billboards that belong to the sky (`VIAtmosphere::RenderStars`: the
    /// stars and the lightning patches, Z off, drawn before the world): at
    /// the far plane, so drawn after the world they still land only where
    /// nothing else did. `view` is the sky's, its translation zeroed.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sky_billboards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        batches: &[Batch],
        textures: &Textures,
    ) {
        self.billboards(device, queue, encoder, target, depth, view, proj, batches, textures, Slot::Sky, None);
    }

    /// The billboards; `far` puts them at the far plane with Z off. The
    /// strips are not drawn here: the sky's view has no translation, so taken
    /// there they went where nothing is (F3 20261026-041245: no spell's bolt
    /// was ever seen in the world), and the world's are drawn after the
    /// particles and the shadows (`draw_queued_strips`).
    #[allow(clippy::too_many_arguments)]
    fn billboards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        batches: &[Batch],
        textures: &Textures,
        slot: Slot,
        rect: Option<[u32; 4]>,
    ) {
        let far = matches!(slot, Slot::Sky);
        // the world's particles of mode 3 that do not write Z, blended as the
        // PS2's 16-bit frame keeps them (`fog16`, the options' Particles at
        // PS2), where the renderer can add their sums up; never a window's
        let ps2_on = self.ps2_particles && self.ps2_sums && rect.is_none() && matches!(slot, Slot::World | Slot::Late);
        let mut verts: Vec<Vert> = Vec::new();
        let mut draws = Vec::new();
        // the PS2 particles' corners in view space, four a particle in their
        // order: the rectangle `fog16` copies and draws over
        let mut ps2_corners: Vec<[f32; 3]> = Vec::new();
        for b in batches.iter().filter(|b| !b.quads.is_empty()) {
            let start = verts.len() as u32;
            let ps2 = ps2_on && b.blend == 3 && !b.zwrite;
            for q in &b.quads {
                let k = (q.frame.clamp(0, 24) as usize) & !3;
                let [w, h] = q.half;
                // (left, bottom), (left, top), (right, bottom), (right, top)
                let corners = [[-w, -h], [-w, h], [w, -h], [w, h]];
                let v = |i: usize| Vert { center: q.center, corner: corners[i], uv: UVS[k + i], color: q.color };
                verts.extend([v(0), v(1), v(2), v(2), v(1), v(3)]);
                if ps2 {
                    let c = view * glam::Vec4::new(q.center[0], q.center[1], q.center[2], 1.0);
                    ps2_corners.extend(corners.iter().map(|o| [c.x + o[0], c.y + o[1], c.z]));
                }
            }
            let key = if far { (b.blend.min(4), true, false) } else { (b.blend.min(4), b.ztest, b.zwrite) };
            draws.push((key, b.texture, start, verts.len() as u32, ps2));
        }
        self.draw_verts(device, queue, encoder, target, depth, view, proj, &verts, &draws, &ps2_corners, textures, slot, rect);
    }

    /// The strips queued for this frame (`strips`: the spell lightning, then
    /// the weapon trails), drawn and let go.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_queued_strips(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        textures: &Textures,
    ) {
        let strips = std::mem::take(&mut self.strips);
        if !strips.is_empty() {
            self.draw_strips(device, queue, encoder, target, depth, view, proj, &strips, textures);
        }
        if !self.last_eye() {
            self.strips = strips;
        }
    }

    /// Queue the world's solid decorations in their original depth-write order.
    pub fn set_decor(&mut self, decor: Decorations) {
        self.decor = decor.cords_and_presents;
        self.decor_globes = decor.globes;
        self.decor_worn_glass = decor.worn_glass;
    }

    /// The decorations' strips queued for this frame (`decor`: a server's
    /// lights' cords and presents), drawn and let go. They are solid things
    /// standing in the world, Z tested and written, so they go with the
    /// world, before the effect volumes and the name plates: drawn after the
    /// plates (which test Z and do not write it), a present behind a name
    /// painted over it (the owner, 2026-11-16: "the presents are hiding
    /// players/npcs name plates").
    #[allow(clippy::too_many_arguments)]
    pub fn draw_decor(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        textures: &Textures,
    ) {
        let decor = Decorations {
            cords_and_presents: std::mem::take(&mut self.decor),
            globes: std::mem::take(&mut self.decor_globes),
            worn_glass: std::mem::take(&mut self.decor_worn_glass),
        };
        let mut verts = Vec::new();
        let mut draws = Vec::new();
        decor.vertices(&mut verts, &mut draws);
        self.draw_verts(device, queue, encoder, target, depth, view, proj, &verts, &draws, &[], textures, Slot::Decor, None);
        if !self.last_eye() {
            self.set_decor(decor);
        }
    }

    /// Triangle strips (lightning), over what `draw` drew, in the order given.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_strips(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        strips: &[Strips],
        textures: &Textures,
    ) {
        let mut verts = Vec::new();
        let mut draws = Vec::new();
        append_strips(strips, &mut verts, &mut draws);
        self.draw_verts(device, queue, encoder, target, depth, view, proj, &verts, &draws, &[], textures, Slot::Strips, None);
    }

    /// The billboard program over `verts`, a run of them per (pipeline key,
    /// texture), through `slot`'s kept buffers; the sky's at the far plane;
    /// into `rect` of the target when one is given. A run marked for the
    /// PS2's frame (`fog16`, four of `ps2_corners` a particle, in view space)
    /// is blended as the GS blends it into the 16-bit frame, where the target
    /// can be copied: the runs before the first drawn as they are, then the
    /// PS2 runs' sums and the GS's steps over them, then the other runs after
    /// it, as `draw_fans` draws the ground fog.
    #[allow(clippy::too_many_arguments)]
    fn draw_verts(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: Mat4,
        proj: Mat4,
        verts: &[Vert],
        runs: &[Run],
        ps2_corners: &[[f32; 3]],
        textures: &Textures,
        slot: Slot,
        rect: Option<[u32; 4]>,
    ) {
        if runs.is_empty() || verts.is_empty() {
            return;
        }
        let far = matches!(slot, Slot::Sky);
        let mut draws = Vec::new();
        for &(key, texture, start, end, ps2) in runs {
            let tex = self.texture(device, queue, texture, textures);
            let key = gs_key(key, tex.is_some());
            draws.push((key, start, end, tex.is_some().then(|| textures.key(texture)), tex, ps2));
        }
        let (format, sequential, one_view) = (self.format, self.ps2_sequential, self.eye_pass.1 <= 1);
        let white = self.white.clone();
        // the renderer's one copy and sums (the fans' too, `draw_fans`)
        let fog16 = &mut self.fog16;
        let bb = self.billboards.get_or_insert_with(|| Billboards::new(device));
        // the vertices from the eye, through the models' matrix (`eye_relative`)
        let (rel, verts) = eye_relative(view, proj, verts);
        let bytes: &[u8] = bytemuck::cast_slice(&verts);
        let size = bytes.len() as u64;
        let kept = &mut bb.slots[slot as usize];
        if kept.as_ref().is_none_or(|k| k.capacity < size) {
            let capacity = size.next_power_of_two().max(64 << 10);
            let verts = device.create_buffer(&wgpu::BufferDescriptor { label: Some("billboards"), size: capacity, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            let frames = match kept.take() {
                Some(k) => k.frames,
                None => [0, 1].map(|_| {
                    let ub = device.create_buffer(&wgpu::BufferDescriptor { label: Some("billboard frame"), size: std::mem::size_of::<FrameU>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bb.frame_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() }] });
                    (ub, bg)
                }),
            };
            *kept = Some(Kept { verts, capacity, frames });
        }
        let Some(kept) = bb.slots[slot as usize].as_ref() else { return };
        crate::pieces::write(queue, &kept.verts, 0, bytes);
        // the world's particles behind a storm's fog (not the weather's own,
        // `Late`, nor the sky's)
        let (fog, fog_color) = match self.storm.get().filter(|_| rect.is_none() && !matches!(slot, Slot::Sky | Slot::Late)) {
            Some((near, far, share, c)) => ([near, far, share, 0.0], c.extend(1.0).to_array()),
            None => ([0.0, 1.0, 0.0, 0.0], [0.0; 4]),
        };
        // an opaque run alpha-tests at 128 (the TEST of an unblended layer)
        for (i, opaque) in [true, false].into_iter().enumerate() {
            if draws.iter().any(|d| (d.0.0 == 0) == opaque) {
                let u = FrameU { view_proj: rel.to_cols_array_2d(), proj: proj.to_cols_array_2d(), flags: [opaque as i32 as f32, far as i32 as f32, crate::effects_lod_k(), 0.0], fog, fog_color };
                crate::pieces::write(queue, &kept.frames[i].0, 0, bytemuck::bytes_of(&u));
            }
        }
        for (_, _, _, id, tex, _) in &draws {
            if !bb.groups.contains_key(id) {
                let tbg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &bb.tex_layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(tex.as_ref().unwrap_or(&white)) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&bb.sampler) },
                    ],
                });
                bb.groups.insert(*id, tbg);
            }
        }
        for (key, _, _, _, _, _) in &draws {
            bb.pipeline(device, format, *key);
        }
        // The PS2 runs where the target can be copied (`fog16`); elsewhere
        // every run is drawn as it is.
        let t = target.texture();
        let copyable = one_view && t.usage().contains(wgpu::TextureUsages::COPY_SRC) && t.format() == format && u64::from(t.width()) * u64::from(t.height()) <= crate::fog16::MAX_PIXELS;
        let first = if copyable { draws.iter().position(|d| d.5) } else { None };
        let frame_size = (t.width(), t.height());
        let ps2_rect = first.and_then(|_| crate::fog16::rect_quads(ps2_corners, proj, frame_size));
        if ps2_rect.is_some() {
            let layout = fog16.get_or_insert_with(|| crate::fog16::Fog16::new(device, format)).sums_layout().clone();
            for d in draws.iter().filter(|d| d.5) {
                bb.ps2_pipeline(device, d.0.1, false, &layout);
                bb.ps2_pipeline(device, d.0.1, true, &layout);
            }
        }
        let bb = &*bb;
        let Some(kept) = bb.slots[slot as usize].as_ref() else { return };
        let (before, after) = draws.split_at(first.unwrap_or(draws.len()));
        let ps2 = first.is_some();
        // runs drawn as they are, in one pass, each by its own pipeline
        let plain = |encoder: &mut wgpu::CommandEncoder, runs: &[&Draw]| {
            if runs.is_empty() {
                return;
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("billboards"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some([x, y, w, h]) = rect {
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                pass.set_scissor_rect(x, y, w, h);
            }
            pass.set_vertex_buffer(0, kept.verts.slice(..size));
            for (key, start, end, id, _, _) in runs.iter().copied() {
                pass.set_pipeline(&bb.pipelines[key]);
                pass.set_bind_group(0, &kept.frames[(key.0 != 0) as usize].1, &[]);
                pass.set_bind_group(1, &bb.groups[id], &[]);
                pass.draw(*start..*end, 0..1);
            }
        };
        plain(encoder, &before.iter().collect::<Vec<_>>());
        if let Some(r) = ps2_rect {
            let fog = fog16.as_mut().expect("made above");
            // the PS2 runs' particles twice: their sums, then their colours'
            // spread over them (`range` a run's vertices, or one particle's)
            let draw = |pass: &mut wgpu::RenderPass<'_>, second: bool, d: &Draw, range: std::ops::Range<u32>| {
                let (key, _, _, id, _, _) = d;
                pass.set_pipeline(if second { &bb.spread[&key.1] } else { &bb.sums[&key.1] });
                pass.set_bind_group(0, &kept.frames[1].1, &[]);
                pass.set_bind_group(1, &bb.groups[id], &[]);
                pass.set_vertex_buffer(0, kept.verts.slice(..size));
                pass.draw(range, 0..1);
            };
            let runs: Vec<&Draw> = after.iter().filter(|d| d.5).collect();
            if sequential {
                // each particle alone, over the frame as the last left it
                let mut j = 0;
                for d in &runs {
                    for start in (d.1..d.2).step_by(6) {
                        if let Some(r) = ps2_corners.get(4 * j..4 * j + 4).and_then(|c| crate::fog16::rect_quads(c, proj, frame_size)) {
                            fog.draw(device, encoder, target, depth, r, true, |pass, second| draw(pass, second, d, start..start + 6));
                        }
                        j += 1;
                    }
                }
            } else {
                fog.draw(device, encoder, target, depth, r, false, |pass, second| {
                    for d in &runs {
                        draw(pass, second, d, d.1..d.2);
                    }
                });
            }
        }
        plain(encoder, &after.iter().filter(|d| !(ps2 && d.5)).collect::<Vec<_>>());
    }
}
