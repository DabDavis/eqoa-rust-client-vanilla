//! A picture laid into another: opaque, an eye into the window and the flat
//! frame into the headset's panel; with its alpha, the 2D layer into it.

use render::wgpu;

pub struct Blit {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    /// `lay_over`'s, for a runtime that blends light and one that blends the
    /// colours as they are.
    over: [wgpu::RenderPipeline; 2],
    sampler: wgpu::Sampler,
}

const WGSL: &str = "
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var linear_: sampler;
struct V { @builtin(position) at: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> V {
    let uv = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0;
    return V(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}
@fragment fn fs_main(v: V) -> @location(0) vec4<f32> {
    return vec4<f32>(textureSampleLevel(picture, linear_, v.uv, 0.0).rgb, 1.0);
}
@fragment fn fs_over(v: V) -> @location(0) vec4<f32> {
    return textureSampleLevel(picture, linear_, v.uv, 0.0);
}
fn light(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}
@fragment fn fs_over_light(v: V) -> @location(0) vec4<f32> {
    let p = textureSampleLevel(picture, linear_, v.uv, 0.0);
    let through = light(min(p.rgb + 1.0 - p.a, vec3<f32>(1.0))) - light(p.rgb);
    return vec4<f32>(p.rgb, 1.0 - dot(through, vec3<f32>(1.0 / 3.0)));
}
";

/// Where a picture of size `from` goes in one of size `to`: x, y, width and
/// height, as large as fits with its shape kept, in the middle.
pub(super) fn fitted(from: (u32, u32), to: (u32, u32)) -> [f32; 4] {
    let [fw, fh, tw, th] = [from.0, from.1, to.0, to.1].map(|v| v.max(1) as f32);
    let k = (tw / fw).min(th / fh);
    let (w, h) = ((fw * k).min(tw), (fh * k).min(th));
    [(tw - w) * 0.5, (th - h) * 0.5, w, h]
}

impl Blit {
    /// Into targets of `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Blit {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::FRAGMENT, ty, count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vr blit"),
            entries: &[
                entry(0, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }),
                entry(1, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering)),
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("vr blit"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("vr blit"), source: wgpu::ShaderSource::Wgsl(WGSL.into()) });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("vr blit"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let make = |entry: &str| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("vr blit"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None,
            cache: None,
        });
        Blit { pipeline: make("fs_main"), over: [make("fs_over_light"), make("fs_over")], layout, sampler }
    }

    /// `from` into the middle of `to`, each with its size, the rest black.
    pub fn lay(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, from: (&wgpu::TextureView, (u32, u32)), to: (&wgpu::TextureView, (u32, u32))) {
        self.draw(&self.pipeline, device, encoder, from, to);
    }

    /// `from`, whose colours are multiplied by its alpha, into `to` of its own
    /// `size`, for the runtime to lay over the world. `light`: it blends light
    /// (an sRGB picture), where the game blends colours as they are; the alpha
    /// is then what lets through as much over black and over white as the
    /// game's does, near it between.
    pub fn lay_over(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, from: &wgpu::TextureView, to: &wgpu::TextureView, size: (u32, u32), light: bool) {
        self.draw(&self.over[usize::from(!light)], device, encoder, (from, size), (to, size));
    }

    fn draw(&self, pipeline: &wgpu::RenderPipeline, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, from: (&wgpu::TextureView, (u32, u32)), to: (&wgpu::TextureView, (u32, u32))) {
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vr blit"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(from.0) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("vr blit"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to.0,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let [x, y, w, h] = fitted(from.1, to.1);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.set_viewport(x, y, w, h, 0.0, 1.0);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::fitted;

    #[test]
    fn a_picture_fits_with_its_shape_kept() {
        assert_eq!(fitted((1280, 720), (1280, 720)), [0.0, 0.0, 1280.0, 720.0]);
        assert_eq!(fitted((1000, 1000), (1280, 640)), [320.0, 0.0, 640.0, 640.0]);
        assert_eq!(fitted((1600, 800), (400, 400)), [0.0, 100.0, 400.0, 200.0]);
        for from in [(1680, 1760), (3, 7), (0, 0)] {
            for to in [(1279, 717), (1, 1), (333, 1001)] {
                let [x, y, w, h] = fitted(from, to);
                assert!(x >= 0.0 && y >= 0.0 && x + w <= to.0 as f32 && y + h <= to.1 as f32, "{from:?} in {to:?}");
            }
        }
    }
}
