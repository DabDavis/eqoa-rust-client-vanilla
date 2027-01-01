//! A model's draws kept as a render bundle while they stay the same.
//!
//! In a browser every call a pass is given (a pipeline, a bind group, a
//! buffer, a draw) goes from the program to the page's WebGPU and on to the
//! browser's own graphics process, on the game's one thread: a creature is
//! some 20 to 40 of them, in each pass that draws it (the world's, each of the
//! sun's shadow maps), the same from frame to frame but for the bytes in its
//! buffers. Recorded once in a bundle they are one entry of one call.
//!
//! What is drawn is the same: a bundle holds the very commands the model
//! would be drawn with, and is used only while they still are those. That is
//! not worked out from what may change them (a level of detail, a layer the
//! sky's fade takes away, a texture come in, another lighting's pipelines),
//! but seen: the commands are listed each frame, as they would be given, and
//! compared with the bundle's (`Kept::same`), which costs a look at each and
//! no call. The first frame of a new list is drawn as ever, and the second
//! records it, so what changes each frame is never recorded.
//!
//! In a browser on WebGPU only (`Renderer::keeps`): natively and on WebGL2 the
//! commands of a bundle are gone through again by wgpu itself.

/// One of a model's draws: through `pipeline`, with `layer` in group 1 (none:
/// what the draw before it bound stays), these of `indices`: a batch's own
/// buffer, or its place in the model's one (`GpuModel::joined`).
#[derive(Clone)]
pub(crate) struct Cmd<'a> {
    pub pipeline: &'a wgpu::RenderPipeline,
    pub layer: Option<wgpu::BindGroup>,
    pub indices: &'a wgpu::Buffer,
    pub range: std::ops::Range<u32>,
}

struct Own {
    pipeline: wgpu::RenderPipeline,
    layer: Option<wgpu::BindGroup>,
    indices: wgpu::Buffer,
    range: std::ops::Range<u32>,
}

/// A model's draws in one pass (`Kept::place`), as last given.
pub(crate) struct Kept {
    /// Which pass: `WORLD` and the one after it (the opaque half, the blended
    /// one), `SUN` and on (a cascade each),
    /// `LAMPS` and on (a face of a lamp's map each).
    place: u32,
    groups: [Option<wgpu::BindGroup>; 2],
    cmds: Vec<Own>,
    /// The frame it was last asked for in (`let_go`).
    used: u64,
    bundle: Option<wgpu::RenderBundle>,
}

pub(crate) const WORLD: u32 = 0;
pub(crate) const SUN: u32 = 2;
pub(crate) const LAMPS: u32 = 8;

impl Kept {
    fn same(&self, groups: [Option<&wgpu::BindGroup>; 2], cmds: &[Cmd]) -> bool {
        self.groups[0].as_ref() == groups[0]
            && self.groups[1].as_ref() == groups[1]
            && self.cmds.len() == cmds.len()
            && self.cmds.iter().zip(cmds).all(|(a, b)| a.range == b.range && a.indices == *b.indices && a.pipeline == *b.pipeline && a.layer == b.layer)
    }
}

/// Frames a place's draws are kept unasked for: about a second.
const IDLE: u64 = 60;

/// Lets go of what `m` keeps for the passes that have not drawn it for a while
/// (`IDLE`) by the frame `now`: a shadow map it walked out of would else hold the
/// textures it was last drawn there with, though others are bound since.
pub(crate) fn let_go(m: &crate::GpuModel, now: u64) {
    m.kept.borrow_mut().retain(|k| now < k.used + IDLE);
}

/// The bundle of `m`'s draws `cmds` in the pass `place`, whose groups 0 and 3
/// are `groups`: the one kept while they are the same, one recorded now when
/// they are the last frame's, or none, for the caller to draw them itself.
/// `color` is the pass's colour format (none: depth alone), `depth` its depth's;
/// `now` the frame (`let_go`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn bundle(now: u64, device: &wgpu::Device, m: &crate::GpuModel, place: u32, groups: [Option<&wgpu::BindGroup>; 2], cmds: &[Cmd], color: Option<wgpu::TextureFormat>, depth: wgpu::TextureFormat) -> Option<wgpu::RenderBundle> {
    let mut all = m.kept.borrow_mut();
    let k = match all.iter().position(|k| k.place == place) {
        Some(k) => k,
        None => {
            all.push(Kept { place, groups: [None, None], cmds: Vec::new(), used: now, bundle: None });
            all.len() - 1
        }
    };
    let kept = &mut all[k];
    kept.used = now;
    if !kept.same(groups, cmds) {
        kept.groups = groups.map(|g| g.cloned());
        kept.cmds.clear();
        kept.cmds.extend(cmds.iter().map(|c| Own { pipeline: c.pipeline.clone(), layer: c.layer.clone(), indices: c.indices.clone(), range: c.range.clone() }));
        kept.bundle = None;
        return None;
    }
    if kept.bundle.is_none() {
        let formats = [color];
        let mut e = device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
            label: Some("a model"),
            color_formats: if color.is_some() { &formats } else { &[] },
            depth_stencil: Some(wgpu::RenderBundleDepthStencil { format: depth, depth_read_only: false, stencil_read_only: true }),
            sample_count: 1,
            multiview: None,
        });
        for (at, g) in [0, 3].into_iter().zip(groups) {
            if let Some(g) = g {
                e.set_bind_group(at, g, &[]);
            }
        }
        encode(&mut e, m, cmds, &mut None);
        kept.bundle = crate::finish_bundle(device, e, "a model");
    }
    kept.bundle.clone()
}

/// `m`'s draws `cmds` into a pass or a bundle whose groups 0 and 3 are set;
/// `current` is the pipeline set.
pub(crate) fn encode<'a, E: wgpu::util::RenderEncoder<'a> + crate::modeltex::BindLayer>(e: &mut E, m: &'a crate::GpuModel, cmds: &[Cmd<'a>], current: &mut Option<&'a wgpu::RenderPipeline>) {
    e.set_vertex_buffer(0, Some(m.vertices.slice(..)));
    e.set_vertex_buffer(1, Some(m.instances.slice(..)));
    e.set_vertex_buffer(2, Some(m.statics.slice(..)));
    e.set_bind_group(2, Some(&m.palette_bg), &[]);
    let mut indices = None;
    for c in cmds {
        if indices != Some(c.indices) {
            e.set_index_buffer(c.indices.slice(..), wgpu::IndexFormat::Uint32);
            indices = Some(c.indices);
        }
        if *current != Some(c.pipeline) {
            e.set_pipeline(c.pipeline);
            *current = Some(c.pipeline);
        }
        if let Some(l) = &c.layer {
            e.bind_layer(l);
        }
        e.draw_indexed(c.range.clone(), 0, 0..m.instance_count);
    }
}

#[cfg(test)]
mod tests {
    use crate::{Draw, IDENTITY, Renderer, View};
    use glam::Vec3;

    /// What a model keeps for a pass that no longer draws it goes after about a
    /// second, the rest stays: drawn with the sun's maps, then with them off, then
    /// hidden, then drawn again. The controls: a frame before, it is all there; and
    /// the picture is the first one's at the end.
    #[test]
    fn what_is_not_drawn_is_let_go() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let layer = esf::Layer { flags: 0, texture: 0, wrap: 1, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
        let flat = esf::Model {
            pos: vec![[-1.0, 0.0, -1.0], [-1.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 0.0, -1.0]],
            uv: vec![[0.0; 2]; 4],
            normal: vec![[0.0, 1.0, 0.0]; 4],
            color: vec![[0.0, 0.0, 0.0, 1.0]; 4],
            batches: vec![esf::Batch { material: 0, layers: vec![layer], indices: vec![0, 1, 2, 0, 2, 3], lod: None }],
            ..Default::default()
        };
        let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        r.set_keeps(true);
        r.set_dynamic_lighting(&device, true);
        r.set_sun_shadows(&device, true);
        let mut m = r.upload(&device, &queue, &flat, &[IDENTITY], &|_| None);
        let eye = Vec3::new(0.0, 4.0, 3.0);
        let vp = glam::camera::rh::proj::directx::perspective(60f32.to_radians(), 1.0, 0.3, 200.0) * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
        let view = View { eye, sun: Vec3::splat(0.7), sun_dir: Vec3::new(0.2, -1.0, 0.3).normalize(), lights: Some(crate::lit::Lights::new(&[])), ..View::daylight(vp) };
        let shot = |r: &mut Renderer, m: &crate::GpuModel| crate::capture(&device, &queue, r, 64, 64, &view, &[Draw::Model(m)], None);
        let places = |m: &crate::GpuModel| m.kept.borrow().iter().map(|k| (k.place, k.bundle.is_some())).collect::<Vec<_>>();
        let first = shot(&mut r, &m);
        assert_eq!(shot(&mut r, &m), first);
        let all = places(&m);
        assert!(all.contains(&(super::WORLD, true)) && all.iter().any(|p| p.0 >= super::SUN), "kept for the world and a map of the sun's: {all:?}");
        r.set_sun_shadows(&device, false);
        for k in 1..super::IDLE {
            shot(&mut r, &m);
            assert_eq!(places(&m).len(), all.len(), "the control: {k} frames on, all there still");
        }
        shot(&mut r, &m);
        assert_eq!(places(&m), [(super::WORLD, true)], "the sun's let go, the world's kept");
        m.visible = false;
        for _ in 0..super::IDLE {
            shot(&mut r, &m);
        }
        assert_eq!(places(&m), [], "hidden: nothing kept");
        m.visible = true;
        r.set_sun_shadows(&device, true);
        for k in 0..3 {
            assert_eq!(shot(&mut r, &m), first, "drawn again, frame {k}");
        }
        assert_eq!(places(&m), all);
    }
}
