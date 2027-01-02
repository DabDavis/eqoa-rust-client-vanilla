//! The zones' solid layers drawn as depth alone before the frame's colours,
//! on a built-in card: the lit programs are its largest single cost (Material
//! Detail's five reads, the sun's and the lamps' comparisons), and drawn in
//! the zones' own order they were run for every wall behind the wall that is
//! seen. With the nearest solid depth there first, a fragment behind it is
//! refused before its program runs; and the sky, which every wall was drawn
//! over, is drawn only where no depth was.
//!
//! The same picture to the bit. Let D be a pixel's nearest opaque depth. A
//! frame's last opaque fragment there is the last drawn at D; it passes
//! whatever is in the buffer, which is never nearer than D, and covers all
//! drawn before it. What is drawn after it is tested against D, as before.
//! So only what that fragment covered is left out. It rests on two things:
//! - what is drawn here is drawn again by the pass after it, whole: only
//!   layers no texel of which fails the alpha test (`solid`), of batches that
//!   pass draws opaque, never water, whose programs are its own (`draws`);
//!   and only of runs that pass draws through the lit programs (`draw`);
//! - the two put it at the same depth to the bit: one vertex program
//!   (`vs_lit`, the same text in every lit module, the traced ones too:
//!   `the_vertex_program_is_one`), its position marked `@invariant` in each
//!   (`placed`).
//!
//! Not on a card of its own, where the processor is the limit and these draws
//! are its; nor on a tile-based one (Apple's, a phone's), which finds what is
//! hidden by itself and would store and load the depth for it.

use crate::{DEPTH_FORMAT, Draw, GpuGroup, Part, Renderer, Shade, in_view, lit, model_pipeline_depth, skyglow};

/// Set once a renderer of this program draws so: the lit modules made from then
/// on have their position marked (`placed`).
static MARKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn mark_from_now_on() {
    MARKED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// A lit module's text as it is made: where the depth is drawn first, its
/// vertex's position `@invariant`, so that no compiler works it out in two ways
/// in two programs. Elsewhere the text as it is.
pub(crate) fn placed(text: &str) -> String {
    if MARKED.load(std::sync::atomic::Ordering::Relaxed) { mark(text) } else { text.to_string() }
}

fn mark(text: &str) -> String {
    crate::lf(text).replacen("struct LitOut {\n    @builtin(position) clip", "struct LitOut {\n    @builtin(position) @invariant clip", 1)
}

pub(crate) struct DepthFirst {
    solid: wgpu::RenderPipeline,
    /// `Renderer::sky_pipelines`, and Improved Sky's, passed only at the
    /// depth the buffer is cleared to.
    pub(crate) sky: Vec<wgpu::RenderPipeline>,
    pub(crate) glow: Option<skyglow::Pipelines>,
    /// The last frame's runs drawn.
    pub(crate) drawn: std::cell::Cell<u32>,
}

/// Whether `info` names a PC's built-in card, not a tile-based one: its time
/// is the frame's, where a card of its own waits for the processor.
pub(crate) fn built_in(info: &wgpu::AdapterInfo) -> bool {
    !cfg!(any(target_arch = "wasm32", target_os = "android")) && info.device_type == wgpu::DeviceType::IntegratedGpu && matches!(info.backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12)
}

impl DepthFirst {
    /// Its programs, Improved Sky's with them where there is one (`glow`).
    pub(crate) fn new(device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 3], glow: bool, format: wgpu::TextureFormat) -> DepthFirst {
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("lit"), source: wgpu::ShaderSource::Wgsl(placed(lit::LIT_WGSL).into()) });
        let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("depth first"),
            bind_group_layouts: &[Some(layouts[0]), Some(layouts[1]), Some(layouts[2])],
            immediate_size: 0,
        });
        let nothing_there = wgpu::CompareFunction::LessEqual;
        let sky = (0..5).map(|m| crate::model_pipeline_tested(device, &layout, &module, ("vs_main", "fs_main"), m, Some(nothing_there), format)).collect();
        let glow = glow.then(|| skyglow::SkyGlow::pipelines(device, format, layouts[1], nothing_there));
        DepthFirst { solid: model_pipeline_depth(device, &layout, &module), sky, glow, drawn: Default::default() }
    }

    /// The solid depth of the runs in view, in a pass of its own that clears
    /// the buffer. `false`: nothing to draw, the buffer not touched.
    pub(crate) fn draw(&self, r: &Renderer, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView, shade: Shade, sun: bool, items: &[Draw], planes: &[glam::Vec4; 5]) -> bool {
        let bundles: Vec<&wgpu::RenderBundle> = items
            .iter()
            .filter_map(|i| if let Draw::Group(g) = i { Some(*g) } else { None })
            .flat_map(|g| g.runs.iter().filter(move |x| x.bounds.is_some_and(|b| in_view(planes, b)) && r.lit_bundles(g, x, shade, sun).is_some_and(|b| b[0].is_some())))
            .filter_map(|x| x.first.as_ref())
            .collect();
        self.drawn.set(bundles.len() as u32);
        if bundles.is_empty() {
            return false;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("depth first"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.execute_bundles(bundles);
        true
    }

    /// The solid layers of `part` of `g`, as `Renderer::encode_run` draws
    /// them in the opaque pass: a batch's once, however many of its layers
    /// are solid, and neighbours in the index buffer in one draw. `None` for
    /// none.
    pub(crate) fn bundle(&self, r: &Renderer, device: &wgpu::Device, g: &GpuGroup, part: &Part) -> Option<wgpu::RenderBundle> {
        let draws = draws(g, part);
        if draws.is_empty() {
            return None;
        }
        let mut e = device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
            label: Some("depth first"),
            color_formats: &[],
            depth_stencil: Some(wgpu::RenderBundleDepthStencil { format: DEPTH_FORMAT, depth_read_only: false, stencil_read_only: true }),
            sample_count: 1,
            multiview: None,
        });
        e.set_pipeline(&self.solid);
        e.set_bind_group(0, &r.frame_bg, &[]);
        // (its kind alone is read, and a zone's layers' all place a vertex
        // as no layer's does: `ground_position`, `ground_clip`)
        e.set_bind_group(1, &r.plain_bg, &[]);
        e.set_bind_group(2, &r.identity_palette, &[]);
        e.set_vertex_buffer(0, g.vertices.slice(..));
        e.set_vertex_buffer(1, g.instances.slice(..));
        e.set_vertex_buffer(2, g.statics.slice(..));
        e.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint32);
        for (range, instances) in draws {
            e.draw_indexed(range, 0, instances);
        }
        crate::finish_bundle(device, e, "depth first")
    }
}

/// `DepthFirst::bundle`'s draws: index ranges and instances.
fn draws(g: &GpuGroup, part: &Part) -> Vec<(std::ops::Range<u32>, std::ops::Range<u32>)> {
    let mut out: Vec<(std::ops::Range<u32>, std::ops::Range<u32>)> = Vec::new();
    for m in g.members[part.span.clone()].iter().filter(|m| m.instances > 0) {
        let instances = m.instance0..m.instance0 + m.instances;
        for b in part.batches.clone().unwrap_or(0..m.batches.len()) {
            let (range, passes) = &m.batches[b];
            if passes.first().is_none_or(|p| p.blend != 0) || m.water.get(b).copied().unwrap_or(false) {
                continue;
            }
            let Some(layer) = passes.iter().position(|p| p.blend == 0 && p.solid) else { continue };
            let range = match &part.slice {
                Some((l, _)) if *l != layer => continue,
                Some((_, some)) => some,
                None => range,
            };
            match out.last_mut() {
                Some((last, i)) if last.end == range.start && *i == instances => last.end = range.end,
                _ => out.push((range.clone(), instances.clone())),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    /// Every module the lit zones are drawn through has lit.wgsl's vertex
    /// program and what it calls, letter for letter: what its depth being the
    /// same rests on.
    #[test]
    fn the_vertex_program_is_one() {
        let lit = crate::lf(crate::lit::LIT_WGSL);
        let of = |text: &str, from: &str| {
            let at = text.find(from).unwrap_or_else(|| panic!("no {from}"));
            text[at..at + text[at..].find("\n}\n").unwrap()].to_string()
        };
        let parts = ["struct Frame {", "struct VsIn {", "struct LitOut {", "struct Layer {", "struct Palette {", "fn ground_position(", "fn ground_clip(", "fn vs_lit("];
        let filters = [crate::lightshadow::Filter::of(false, false, wgpu::Backend::Vulkan), crate::lightshadow::Filter::of(false, false, wgpu::Backend::Dx12)];
        let mut modules = vec![crate::sunshadow::receivers_wgsl(), crate::rt::receivers_wgsl()];
        for f in filters {
            for (sun, traced) in [(false, false), (true, false), (true, true)] {
                modules.push(crate::lightshadow::receivers_wgsl_traced(sun, traced, f));
            }
        }
        for (k, m) in modules.into_iter().enumerate() {
            let m = crate::lf(&m.unwrap_or_else(|| panic!("module {k} is made")));
            assert_eq!(super::mark(&m).matches("@invariant").count(), 1, "module {k}: its position marked, once");
            for p in parts {
                assert_eq!(of(&m, p), of(&lit, p), "module {k}");
            }
        }
    }
}
