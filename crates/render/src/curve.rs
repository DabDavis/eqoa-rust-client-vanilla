//! The options' Brightness (the client's own; the PS2 left it to the TV): a
//! curve over the finished scene's colour levels, given as a table of 256
//! (`set`). With a table the scene is drawn into a texture of the target's
//! size (`scene_target`) and then through the table into the target
//! (`apply`), before the labels, the overlay and the 2D layer, which keep the
//! game's own levels. Without one there is no pass at all, and the frame is
//! drawn exactly as before. The lookup is by the stored byte (curve.wgsl), so
//! the result is the table's on every GPU, WebGL2's included; through the
//! table of no change (`set_through`), the scene's texture is a copy any pass
//! may read, where the target cannot be copied (a page's canvas, a GL
//! window): the ground fog a PS2 frame keeps reads the frame (`fog16`).
//!
//! Edge Smoothing and Glow (`finish`) put the scene in the texture too, and
//! run over it there (`finish_scene`) before the name plates; with Glow on,
//! `apply` adds its light as the scene goes through the table.
//!
//! Saturation (`set_saturation`, the client's own, Heirloom ticket 4338)
//! rides with the table: the table texture's second row holds it (its first
//! texel, the percent as a byte), and each pixel is moved from its grey by
//! it before its levels are looked up (curve.wgsl, finish.wgsl's composite).
//! At 100 it changes nothing, and with no table it makes no pass.

/// The table, and the GPU's half once it is first wanted.
pub struct Curve {
    format: wgpu::TextureFormat,
    table: Option<[u8; 256]>,
    /// Saturation in percent (100: the colours as drawn)
    saturation: u8,
    /// the table and saturation the GPU holds (`table_now`)
    uploaded: Option<[u8; 512]>,
    gpu: Option<Gpu>,
    /// `scene_target` gave its texture for this frame: `apply` draws it
    pending: bool,
    /// the scene drawn into the texture without a table, and through no
    /// change into the target (`set_through`)
    through: bool,
    /// Edge Smoothing and Glow (`finish`): set from the options each frame
    pub finish: crate::finish::Finish,
    /// `finish_scene` ran its passes over this frame's scene: `apply` adds
    /// the glow
    finished: bool,
    /// Edge Smoothing left this frame's scene in its own texture (`scene_now`)
    smoothed: bool,
}

struct Gpu {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    table: wgpu::Texture,
    table_view: wgpu::TextureView,
    /// the scene's texture, its size, its view and the bind group reading it
    scene: Option<((u32, u32), wgpu::Texture, wgpu::TextureView, wgpu::BindGroup)>,
    /// Edge Smoothing's own texture and the bind group reading it, for a
    /// scene it left there (`scene_now`) with no Glow
    smoothed: Option<(wgpu::TextureView, wgpu::BindGroup)>,
}

impl Curve {
    pub(crate) fn new(format: wgpu::TextureFormat) -> Self {
        Curve { format, table: None, saturation: 100, uploaded: None, gpu: None, pending: false, through: false, finish: crate::finish::Finish::new(), finished: false, smoothed: false }
    }

    /// The table a level goes through (`None`: none, the picture as drawn).
    pub fn set(&mut self, table: Option<[u8; 256]>) {
        self.table = table;
    }

    pub fn table(&self) -> Option<&[u8; 256]> {
        self.table.as_ref()
    }

    /// Saturation, in percent: 0 grey, 100 the colours as drawn (no pass for
    /// it), 200 twice as far from grey; 255 at most (a byte).
    pub fn set_saturation(&mut self, percent: u8) {
        self.saturation = percent;
    }

    /// For this frame: the scene drawn into the texture even without a table,
    /// and copied into the target unchanged (the table of no change), for a
    /// pass that reads the frame where the target cannot be copied
    /// (`Renderer::fans_read_frame`). Off, a frame without a table has no
    /// pass, as before.
    pub fn set_through(&mut self, on: bool) {
        self.through = on;
    }

    /// The table the frame goes through: the one set, or with Saturation,
    /// `set_through` or Edge Smoothing or Glow on the one of no change; its
    /// second row Saturation's (the texture's, `Gpu::new`).
    fn table_now(&self) -> Option<[u8; 512]> {
        let levels = self.table.or_else(|| (self.saturation != 100 || self.through || self.finish.on()).then(|| std::array::from_fn(|k| k as u8)))?;
        let mut t = [0u8; 512];
        t[..256].copy_from_slice(&levels);
        t[256] = self.saturation;
        Some(t)
    }

    /// Where this frame's scene is drawn: with a table, the curve's texture
    /// of the target's `size` (made, or made again at a new size); without,
    /// `None`, the target itself.
    pub fn scene_target(&mut self, device: &wgpu::Device, size: (u32, u32)) -> Option<wgpu::TextureView> {
        self.finished = false;
        self.smoothed = false;
        // none wanted: the texture let go
        if self.table_now().is_none() {
            if let Some(g) = &mut self.gpu {
                g.scene = None;
                g.smoothed = None;
            }
            self.finish.release();
            return None;
        }
        let format = self.format;
        let g = self.gpu.get_or_insert_with(|| Gpu::new(device, format));
        if g.scene.as_ref().is_none_or(|s| s.0 != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("curve scene"),
                size: wgpu::Extent3d { width: size.0.max(1), height: size.1.max(1), depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                // copied from by the ground fog a PS2 frame keeps (`fog16`)
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&Default::default());
            let bind = g.reads(device, &view);
            g.scene = Some((size, texture, view, bind));
        }
        self.pending = true;
        let view = g.scene.as_ref().map(|s| s.2.clone());
        if let Some(v) = &view {
            self.finish.prepare(device, format, size, v, &g.table_view);
            let own = self.finish.smoothed();
            if g.smoothed.as_ref().map(|(v, _)| v) != own {
                g.smoothed = own.map(|v| (v.clone(), g.reads(device, v)));
            }
        }
        view
    }

    /// Edge Smoothing or Glow runs over this frame's scene (`finish_scene`):
    /// the name plates wait for it, drawn after the particles.
    pub fn finishing(&self) -> bool {
        self.pending && self.finish.on() && self.gpu.as_ref().is_some_and(|g| g.scene.is_some())
    }

    /// Glow's passes from the scene `scene_target` gave this frame, then Edge
    /// Smoothing over it (`finish`); nothing unless `finishing`. Call it
    /// after the particles and before the name plates.
    pub fn finish_scene(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) {
        if !self.finishing() {
            return;
        }
        let Some((_, texture, _, _)) = self.gpu.as_ref().and_then(|g| g.scene.as_ref()) else { return };
        self.finished = self.finish.run(queue, encoder, texture);
        self.smoothed = self.finish.smoothed().is_some();
    }

    /// Where this frame's scene is after `finish_scene`, when that is no
    /// longer where `scene_target` had it drawn: what is drawn over the scene
    /// from then on (the name plates) goes here.
    pub fn scene_now(&self) -> Option<wgpu::TextureView> {
        self.finish.smoothed().filter(|_| self.smoothed).cloned()
    }

    /// The scene's texture, while there is one (a test writes into it).
    pub fn scene_texture(&self) -> Option<&wgpu::Texture> {
        self.gpu.as_ref()?.scene.as_ref().map(|s| &s.1)
    }

    /// The scene `scene_target` gave this frame, through the table, into
    /// `target`, every pixel of it; nothing if it gave none.
    pub fn apply(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        if !std::mem::take(&mut self.pending) {
            return;
        }
        let over = self.scene_now();
        self.smoothed = false;
        let (Some(table), Some(g)) = (self.table_now(), self.gpu.as_ref()) else { return };
        let Some((_, _, _, bind)) = &g.scene else { return };
        if self.uploaded != Some(table) {
            queue.write_texture(
                g.table.as_image_copy(),
                &table,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(256), rows_per_image: Some(2) },
                wgpu::Extent3d { width: 256, height: 2, depth_or_array_layers: 1 },
            );
            self.uploaded = Some(table);
        }
        // Glow: the scene and its light through the table (`finish`)
        if std::mem::take(&mut self.finished) && self.finish.composite(encoder, target, over.is_some()) {
            return;
        }
        let bind = g.smoothed.as_ref().filter(|_| over.is_some()).map_or(bind, |(_, b)| b);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("curve"),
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
        pass.set_pipeline(&g.pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl Gpu {
    /// What the curve's pass reads for the scene in `scene`.
    fn reads(&self, device: &wgpu::Device, scene: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("curve"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.table_view) },
            ],
        })
    }

    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("curve"), entries: &[texture(0), texture(1)] });
        let shader = device.create_shader_module(wgpu::include_wgsl!("curve.wgsl"));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("curve"), bind_group_layouts: &[Some(&layout)], immediate_size: 0 });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("curve"),
            layout: Some(&pl),
            vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: crate::pipecache::of(device).as_ref(),
        });
        let table = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("curve table"),
            // the levels, then Saturation (`table_now`)
            size: wgpu::Extent3d { width: 256, height: 2, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let table_view = table.create_view(&Default::default());
        Gpu { layout, pipeline, table, table_view, scene: None, smoothed: None }
    }
}
