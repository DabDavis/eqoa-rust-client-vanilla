//! Two eyes' pictures and their depth, and both laid side by side in a
//! target (the window under `EQOA_STEREO`).

use render::wgpu;

pub struct Pair {
    /// Each eye's size.
    pub size: (u32, u32),
    pub color: [wgpu::TextureView; 2],
    pub depth: [wgpu::TextureView; 2],
    binds: [wgpu::BindGroup; 2],
    pipeline: wgpu::RenderPipeline,
}

const WGSL: &str = "
@group(0) @binding(0) var eye: texture_2d<f32>;
struct V { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> V {
    let uv = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0;
    return V(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}
@fragment fn fs_main(v: V) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(eye));
    return textureLoad(eye, vec2<i32>(clamp(v.uv * size, vec2<f32>(0.0), size - 1.0)), 0);
}
";

impl Pair {
    /// Two eyes of `size` in `format`, to be laid into a target of it.
    pub fn new(device: &wgpu::Device, size: (u32, u32), format: wgpu::TextureFormat) -> Pair {
        let size = (size.0.max(1), size.1.max(1));
        let color = [0, 1].map(|_| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("eye"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            t.create_view(&Default::default())
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("eyes"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            }],
        });
        let binds = [0, 1].map(|k: usize| device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("eye"), layout: &layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&color[k]) }] }));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("eyes"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("eyes"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("eyes"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None,
            cache: None,
        });
        Pair { size, color, depth: [0, 1].map(|_| render::depth_view(device, size.0, size.1)), binds, pipeline }
    }

    /// The left eye on the left half of `target` (`size` pixels), the right on
    /// the right.
    pub fn lay(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, size: (u32, u32)) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("eyes side by side"),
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
        pass.set_pipeline(&self.pipeline);
        let half = (size.0 / 2).max(1);
        for (k, b) in self.binds.iter().enumerate() {
            let x = if size.0 < 2 { 0 } else { k as u32 * half };
            pass.set_viewport(x as f32, 0.0, half as f32, size.1.max(1) as f32, 0.0, 1.0);
            pass.set_bind_group(0, b, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
