//! The 2D layer (the HUD, the windows, the chat, the minimap, the map up) on a
//! panel that floats before the seat: drawn apart into a picture of its own,
//! its alpha what it hides (`render::ui::covering`), which the headset lays
//! over the world itself, and the window and `EQOA_STEREO`'s eyes here.

use super::eyes::{self, Eye};
use glam::{DMat4, Mat4, Vec3};
use render::{BufferInit, wgpu};

/// The panel's picture, whatever the window's size: what the HUD is laid out on.
pub const SIZE: (u32, u32) = (1440, 1080);
/// How wide the panel is, and its middle's place ahead of the level base
/// camera and below it, in metres.
pub const WIDTH: f32 = 2.2;
pub const AHEAD: f32 = 2.0;
pub const BELOW: f32 = 0.15;

/// Its middle on the base camera; it faces the seat squarely.
pub fn middle() -> Vec3 {
    Vec3::new(0.0, -BELOW, -AHEAD)
}

/// Its width and height, in metres.
pub fn metres() -> (f32, f32) {
    (WIDTH, WIDTH * SIZE.1 as f32 / SIZE.0 as f32)
}

/// Where its middle is in the picture of an eye that sees `tan` (`Eye::tan`)
/// and looks straight at the seat's ahead: parts of the width and height.
pub fn seen_at([l, r, u, d]: [f32; 4]) -> [f32; 2] {
    let m = middle();
    [(m.x / -m.z - l) / (r - l), (u - m.y / -m.z) / (u - d)]
}

/// Its corners in `eye`'s picture (clip space): top left, top right, bottom
/// left, bottom right.
fn corners(eye: &Eye) -> [[f32; 4]; 4] {
    let m = eyes::projection(eye.tan, 0.05, 100.0) * eyes::eye_view(DMat4::IDENTITY, eye).as_mat4() * Mat4::from_translation(middle());
    let (w, h) = metres();
    [(-0.5, 0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)].map(|(x, y)| (m * Vec3::new(x * w, y * h, 0.0).extend(1.0)).to_array())
}

pub struct Panel {
    pub color: wgpu::TextureView,
    pub depth: wgpu::TextureView,
    bind: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}

// each pixel the mean of four taps: an eye's picture holds fewer of them than
// the panel's has
const WGSL: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var linear_: sampler;
struct V { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_main(@builtin(vertex_index) i: u32, @location(0) at: vec4<f32>) -> V {
    return V(at, vec2<f32>(f32(i & 1u), f32(i >> 1u)));
}
@fragment fn fs_main(v: V) -> @location(0) vec4<f32> {
    let x = dpdx(v.uv) * 0.25;
    let y = dpdy(v.uv) * 0.25;
    return 0.25 * (textureSampleLevel(picture, linear_, v.uv - x - y, 0.0) + textureSampleLevel(picture, linear_, v.uv + x - y, 0.0)
        + textureSampleLevel(picture, linear_, v.uv - x + y, 0.0) + textureSampleLevel(picture, linear_, v.uv + x + y, 0.0));
}
";

impl Panel {
    /// For drawing over targets of `format`, its own picture's too.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Panel {
        let color = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("vr panel"),
                size: wgpu::Extent3d { width: SIZE.0, height: SIZE.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vr panel"),
            entries: &[
                entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("vr panel"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vr panel"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("vr panel"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("vr panel"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vr panel"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &wgpu::vertex_attr_array![0 => Float32x4] })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Panel { color, depth: render::depth_view(device, SIZE.0, SIZE.1), bind, pipeline }
    }

    /// Nothing on it, for a frame's 2D layer to be drawn into.
    pub fn clear(&self, encoder: &mut wgpu::CommandEncoder) {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vr panel clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &self.depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }

    /// Over `eye`'s picture, which fills `rect` (x, y, width, height) of
    /// `target`, where the headset shows it.
    pub fn draw_over(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, [x, y, w, h]: [f32; 4], eye: &Eye) {
        let at: Vec<u8> = corners(eye).iter().flatten().flat_map(|v| v.to_ne_bytes()).collect();
        let at = device.buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("vr panel"), contents: &at, usage: wgpu::BufferUsages::VERTEX });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vr panel"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: target, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_vertex_buffer(0, at.slice(..));
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.draw(0..4, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    /// The panel's left edge as each of two eyes `ipd` apart sees it, in
    /// halves of its picture (a tangent of 1 to each side).
    fn left_edge(ipd: f32) -> [f32; 2] {
        [-0.5, 0.5].map(|k| {
            let c = corners(&Eye { tan: [-1.0, 1.0, 1.0, -1.0], offset: Vec3::new(k * ipd, 0.0, 0.0), turn: Quat::IDENTITY });
            c[0][0] / c[0][3]
        })
    }

    /// Its middle in a lopsided eye's picture, as its corners have it.
    #[test]
    fn seen_where_its_corners_are() {
        let tan = [-1.2, 0.9, 0.8, -1.1];
        let c = corners(&Eye { tan, offset: Vec3::ZERO, turn: Quat::IDENTITY });
        let mid = [0, 1].map(|k| (c[0][k] / c[0][3] + c[3][k] / c[3][3]) * 0.5);
        let at = seen_at(tan);
        assert!((at[0] - (mid[0] + 1.0) * 0.5).abs() < 1e-5 && (at[1] - (1.0 - mid[1]) * 0.5).abs() < 1e-5, "{at:?} {mid:?}");
    }

    /// The panel stands where its constants say, by where its corners fall,
    /// and by how far they shift between two eyes. The control: eyes in one
    /// place shift nothing, so the depth is the shift's.
    #[test]
    fn the_panel_is_as_far_as_its_shift_says() {
        let c = corners(&Eye { tan: [-1.0, 1.0, 1.0, -1.0], offset: Vec3::ZERO, turn: Quat::IDENTITY });
        let at = c.map(|c| [c[0] / c[3], c[1] / c[3]]);
        let (w, h) = metres();
        let want = [[-0.5 * w / AHEAD, (0.5 * h - BELOW) / AHEAD], [0.5 * w / AHEAD, (-0.5 * h - BELOW) / AHEAD]];
        for k in 0..2 {
            assert!((at[0][k] - want[0][k]).abs() < 1e-5 && (at[3][k] - want[1][k]).abs() < 1e-5, "{at:?} {want:?}");
        }
        let [l, r] = left_edge(0.064);
        assert!((0.064 / (l - r) - AHEAD).abs() < 1e-3, "{}", 0.064 / (l - r));
        let [l, r] = left_edge(0.0);
        assert_eq!(l, r, "the control");
    }
}
