//! What `ahead`'s thread compiled, kept for the renderer's own makers.
//!
//! The thread's pipelines were thrown away at first and the driver's cache
//! (`pipecache`) trusted to give them back in a moment. Two drivers compile
//! them all over again (NVIDIA's and Qualcomm's: 8.4 and 6.3 s on the frame;
//! Slagbreath 8138, 8122), and DirectX 12 and Metal have no such cache (8157:
//! 7.9 s in the world at every start). So the thread keeps what it made, by
//! what it was made from, and whoever makes the same asks here first:
//! `lit`, `sunshadow`, `lightshadow`, `water`, `tempest`, `rt` and `rtgi` make
//! their modules, layouts and pipelines through these instead of the device's.
//!
//! - A pipeline is found by its modules (themselves found by their text), its
//!   layout (by its groups' entries) and everything else its descriptor says:
//!   one that differs in anything is another.
//! - What the thread made is kept only when the device refused none of it: a
//!   refused one would be handed over as made, and the frame never hear of it.
//! - It is a renderer's (`Keep`), found only while that renderer makes its own
//!   (`Keep::lend`, from `guarded`), and gone with it. Never by the device:
//!   wgpu's `==` compares ids, which start again with every `wgpu::Instance`,
//!   so the device made after a lost one, or on Vulkan for Ray Tracing, can
//!   equal the one before it.
//! - A page has no such thread: there these are the device's own.

thread_local! {
    /// The pipelines this thread had the driver compile (`compiled`).
    static COMPILED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// How many pipelines this thread has had the driver compile through these.
pub(crate) fn compiled() -> u32 {
    COMPILED.get()
}

#[cfg(target_arch = "wasm32")]
pub(crate) use page::*;

#[cfg(target_arch = "wasm32")]
mod page {
    use super::COMPILED;

    pub(crate) fn shader_module(device: &wgpu::Device, d: wgpu::ShaderModuleDescriptor) -> wgpu::ShaderModule {
        device.create_shader_module(d)
    }
    pub(crate) fn bind_group_layout(device: &wgpu::Device, d: &wgpu::BindGroupLayoutDescriptor) -> wgpu::BindGroupLayout {
        device.create_bind_group_layout(d)
    }
    pub(crate) fn pipeline_layout(device: &wgpu::Device, d: &wgpu::PipelineLayoutDescriptor) -> wgpu::PipelineLayout {
        device.create_pipeline_layout(d)
    }
    pub(crate) fn render_pipeline(device: &wgpu::Device, d: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline {
        COMPILED.set(COMPILED.get() + 1);
        device.create_render_pipeline(d)
    }
    pub(crate) fn compute_pipeline(device: &wgpu::Device, d: &wgpu::ComputePipelineDescriptor) -> wgpu::ComputePipeline {
        COMPILED.set(COMPILED.get() + 1);
        device.create_compute_pipeline(d)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::*;

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::COMPILED;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::hash::Hash;
    use std::sync::{Arc, Mutex, PoisonError};

    /// A pipeline's layout: its groups' layouts, and its immediates' size.
    type Groups = (Vec<Option<wgpu::BindGroupLayout>>, u32);
    /// A pipeline: its layout, its modules (vertex and fragment; compute
    /// alone), and the rest of its descriptor written out.
    type Made = (Option<wgpu::PipelineLayout>, wgpu::ShaderModule, Option<wgpu::ShaderModule>, String);

    #[derive(Default)]
    struct Kept {
        modules: HashMap<String, wgpu::ShaderModule>,
        groups: HashMap<Vec<wgpu::BindGroupLayoutEntry>, wgpu::BindGroupLayout>,
        layouts: HashMap<Groups, wgpu::PipelineLayout>,
        renders: HashMap<Made, wgpu::RenderPipeline>,
        computes: HashMap<Made, wgpu::ComputePipeline>,
    }

    impl Kept {
        fn take_in(&mut self, o: Kept) {
            self.modules.extend(o.modules);
            self.groups.extend(o.groups);
            self.layouts.extend(o.layouts);
            self.renders.extend(o.renders);
            self.computes.extend(o.computes);
        }
    }

    thread_local! {
        /// Whose this thread finds what is kept in: the renderer's that makes
        /// its own (`Keep::lend`), or `ahead`'s thread is at work for.
        static LENT: RefCell<Option<Arc<Mutex<Kept>>>> = const { RefCell::new(None) };
        /// On `ahead`'s thread, what it has made since `begin`.
        static MINE: RefCell<Option<Kept>> = const { RefCell::new(None) };
    }

    /// A renderer's.
    #[derive(Default)]
    pub(crate) struct Keep(Arc<Mutex<Kept>>);

    impl Keep {
        /// The renderer makes its own on this thread for as long as it holds
        /// this: what is kept is found.
        pub(crate) fn lend(&self) -> Lent {
            Lent(LENT.replace(Some(self.0.clone())))
        }

        /// The thread's end of it (`Hand::over`).
        pub(crate) fn hand(&self) -> Hand {
            Hand(self.0.clone())
        }

        /// Whether anyone still holds what is kept here.
        #[cfg(test)]
        pub(crate) fn gone(&self) -> impl Fn() -> bool + use<> {
            let kept = Arc::downgrade(&self.0);
            move || kept.upgrade().is_none()
        }
    }

    /// `Keep::lend`'s: over, whoever's it was before.
    pub(crate) struct Lent(Option<Arc<Mutex<Kept>>>);

    impl Drop for Lent {
        fn drop(&mut self) {
            LENT.set(self.0.take());
        }
    }

    /// What a thread hands what it made to; the renderer gone meanwhile, it
    /// goes with it.
    pub(crate) struct Hand(Arc<Mutex<Kept>>);

    impl Hand {
        /// This thread keeps what it makes from now on, and finds what was
        /// made before it.
        pub(crate) fn begin(&self) {
            LENT.set(Some(self.0.clone()));
            MINE.set(Some(Kept::default()));
        }

        /// It is the renderer's from now on; or, `good` false, nobody's.
        pub(crate) fn over(self, good: bool) {
            LENT.set(None);
            if let Some(mine) = MINE.take().filter(|_| good) {
                self.0.lock().unwrap_or_else(PoisonError::into_inner).take_in(mine);
            }
        }
    }
    /// `key`'s of `of`, where this thread finds it (`MINE`, `LENT`); or made,
    /// and kept where this thread keeps what it makes.
    fn kept_or<K: Hash + Eq, V: Clone>(key: K, of: fn(&mut Kept) -> &mut HashMap<K, V>, make: impl FnOnce() -> V) -> V {
        if let Some(v) = MINE.with_borrow_mut(|m| of(m.as_mut()?).get(&key).cloned()) {
            return v;
        }
        if let Some(k) = LENT.with_borrow(Clone::clone)
            && let Some(v) = of(&mut k.lock().unwrap_or_else(PoisonError::into_inner)).get(&key)
        {
            return v.clone();
        }
        let v = make();
        MINE.with_borrow_mut(|m| {
            if let Some(m) = m {
                of(m).insert(key, v.clone());
            }
        });
        v
    }

    pub(crate) fn shader_module(device: &wgpu::Device, d: wgpu::ShaderModuleDescriptor) -> wgpu::ShaderModule {
        let wgpu::ShaderSource::Wgsl(text) = &d.source else { return device.create_shader_module(d) };
        kept_or(text.to_string(), |k| &mut k.modules, || device.create_shader_module(d))
    }

    pub(crate) fn bind_group_layout(device: &wgpu::Device, d: &wgpu::BindGroupLayoutDescriptor) -> wgpu::BindGroupLayout {
        kept_or(d.entries.to_vec(), |k| &mut k.groups, || device.create_bind_group_layout(d))
    }

    pub(crate) fn pipeline_layout(device: &wgpu::Device, d: &wgpu::PipelineLayoutDescriptor) -> wgpu::PipelineLayout {
        let key = (d.bind_group_layouts.iter().map(|g| g.cloned()).collect(), d.immediate_size);
        kept_or(key, |k| &mut k.layouts, || device.create_pipeline_layout(d))
    }

    /// (every field by name, so that one wgpu adds is not left out unseen)
    pub(crate) fn render_pipeline(device: &wgpu::Device, d: &wgpu::RenderPipelineDescriptor) -> wgpu::RenderPipeline {
        let wgpu::RenderPipelineDescriptor { label, layout, vertex, primitive, depth_stencil, multisample, fragment, multiview_mask, cache: _ } = d;
        let wgpu::VertexState { module, entry_point, compilation_options, buffers } = vertex;
        let drawn = fragment.as_ref().map(|wgpu::FragmentState { module: _, entry_point, compilation_options, targets }| (entry_point, compilation_options, targets));
        let rest = format!("{:?}", (label, entry_point, compilation_options, buffers, primitive, depth_stencil, multisample, drawn, multiview_mask));
        let key = (layout.cloned(), (*module).clone(), fragment.as_ref().map(|f| f.module.clone()), rest);
        kept_or(key, |k| &mut k.renders, || {
            COMPILED.set(COMPILED.get() + 1);
            device.create_render_pipeline(d)
        })
    }

    pub(crate) fn compute_pipeline(device: &wgpu::Device, d: &wgpu::ComputePipelineDescriptor) -> wgpu::ComputePipeline {
        let wgpu::ComputePipelineDescriptor { label, layout, module, entry_point, compilation_options, cache: _ } = d;
        let key = (layout.cloned(), (*module).clone(), None, format!("{:?}", (label, entry_point, compilation_options)));
        kept_or(key, |k| &mut k.computes, || {
            COMPILED.set(COMPILED.get() + 1);
            device.create_compute_pipeline(d)
        })
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    const TEXT: &str = "
        @group(0) @binding(0) var<uniform> tint: vec4<f32>;
        @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32(i), 0.0, 0.0, 1.0); }
        @fragment fn fs() -> @location(0) vec4<f32> { return tint; }
        @fragment fn fs_half() -> @location(0) vec4<f32> { return tint * 0.5; }
        @compute @workgroup_size(1) fn cs() { _ = tint; }
        @compute @workgroup_size(2) fn cs_two() { _ = tint; }
    ";

    fn device() -> Option<wgpu::Device> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return None;
        };
        Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap().0)
    }

    /// What tells one pipeline from another here.
    #[derive(Clone)]
    struct Of {
        text: String,
        fragment: &'static str,
        compute: &'static str,
        seen: wgpu::ShaderStages,
        target: wgpu::ColorTargetState,
        cull: Option<wgpu::Face>,
        offset: Option<u64>,
        scale: f64,
    }

    impl Of {
        fn scaled(&self) -> bool {
            self.text.starts_with("override")
        }
    }

    fn of() -> Of {
        let target = wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba8Unorm, blend: None, write_mask: wgpu::ColorWrites::ALL };
        Of { text: TEXT.into(), fragment: "fs", compute: "cs", seen: wgpu::ShaderStages::all(), target, cull: None, offset: None, scale: 1.0 }
    }

    /// The module, the layouts and the pipelines, all made anew, as a maker
    /// makes its own.
    fn make(device: &wgpu::Device, o: &Of) -> (wgpu::RenderPipeline, wgpu::ComputePipeline) {
        let module = shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("kept"), source: wgpu::ShaderSource::Wgsl(o.text.as_str().into()) });
        let entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: o.seen,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: o.offset.and_then(wgpu::BufferSize::new) },
            count: None,
        };
        let group = bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor { label: Some("kept"), entries: &[entry] });
        let layout = pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("kept"), bind_group_layouts: &[Some(&group)], immediate_size: 0 });
        let constants: &[(&str, f64)] = if o.scaled() { &[("scale", o.scale)] } else { &[] };
        let options = wgpu::PipelineCompilationOptions { constants, ..Default::default() };
        let render = render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("kept"),
                layout: Some(&layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
                primitive: wgpu::PrimitiveState { cull_mode: o.cull, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(o.fragment), compilation_options: options.clone(), targets: &[Some(o.target.clone())] }),
                multiview_mask: None,
                cache: None,
            },
        );
        let compute = compute_pipeline(device, &wgpu::ComputePipelineDescriptor { label: Some("kept"), layout: Some(&layout), module: &module, entry_point: Some(o.compute), compilation_options: options, cache: None });
        (render, compute)
    }

    /// On a thread of its own, as `ahead`'s: made, and handed over (`good`).
    fn ahead(device: &wgpu::Device, keep: &Keep, o: &Of, good: bool) -> (wgpu::RenderPipeline, wgpu::ComputePipeline) {
        let (device, hand, o) = (device.clone(), keep.hand(), o.clone());
        std::thread::spawn(move || {
            hand.begin();
            let made = make(&device, &o);
            let was = compiled();
            assert!(make(&device, &o) == made && compiled() == was, "the thread finds its own");
            hand.over(good);
            made
        })
        .join()
        .unwrap()
    }

    #[test]
    fn the_same_is_found_and_anything_else_is_not() {
        let Some(device) = device() else { return };
        let scaled = format!("override scale: f32 = 1.0;\n{}", TEXT.replace("return tint;", "return tint * scale;").replace("_ = tint;", "_ = tint * scale;"));
        for of in [of(), Of { text: scaled, ..of() }] {
            let keep = Keep::default();
            let made = ahead(&device, &keep, &of, true);
            assert!(make(&device, &of) != made, "found by one it is not lent to");
            let lent = keep.lend();
            let was = compiled();
            assert!(make(&device, &of) == made, "found, by layouts and a module made anew");
            assert_eq!(compiled(), was, "and nothing compiled for it");
            let blend = Some(wgpu::BlendState::ALPHA_BLENDING);
            let red = wgpu::ColorTargetState { write_mask: wgpu::ColorWrites::RED, ..of.target.clone() };
            let bgra = wgpu::ColorTargetState { format: wgpu::TextureFormat::Bgra8Unorm, ..of.target.clone() };
            // (which of the two each differs in)
            for (what, o, render, compute) in [
                ("the text", Of { text: format!("{} ", of.text), ..of.clone() }, true, true),
                ("the fragment's entry", Of { fragment: "fs_half", ..of.clone() }, true, false),
                ("the compute entry", Of { compute: "cs_two", ..of.clone() }, false, true),
                ("the group", Of { offset: Some(16), ..of.clone() }, true, true),
                ("the blend", Of { target: wgpu::ColorTargetState { blend, ..of.target.clone() }, ..of.clone() }, true, false),
                ("the mask", Of { target: red, ..of.clone() }, true, false),
                ("the format", Of { target: bgra, ..of.clone() }, true, false),
                ("the faces", Of { cull: Some(wgpu::Face::Back), ..of.clone() }, true, false),
                ("a constant", Of { scale: 0.5, ..of.clone() }, of.scaled(), of.scaled()),
            ] {
                let was = compiled();
                let (r, c) = make(&device, &o);
                assert_eq!((r != made.0, c != made.1), (render, compute), "{what}");
                assert_eq!(compiled() - was, render as u32 + compute as u32, "{what}");
            }
            // more made ahead: what was made before is found on that thread too
            let again = ahead(&device, &keep, &Of { cull: Some(wgpu::Face::Front), ..of.clone() }, true);
            assert!(again.0 != made.0 && again.1 == made.1);
            drop(lent);
            assert!(make(&device, &of) != made, "lent no more");
        }
    }

    #[test]
    fn what_was_refused_or_is_anothers_is_not_found() {
        let (Some(device), Some(other)) = (device(), device()) else { return };
        let keep = Keep::default();
        let refused = ahead(&device, &keep, &of(), false);
        let lent = keep.lend();
        assert!(make(&device, &of()) != refused, "refused: made again");
        // (made on this thread, which keeps nothing: made each time)
        let was = compiled();
        make(&device, &of());
        assert_eq!(compiled(), was + 2);
        // another renderer's are its own, one inside the other
        let another = Keep::default();
        let theirs = ahead(&other, &another, &of(), true);
        let was = compiled();
        {
            let _inside = another.lend();
            assert!(make(&other, &of()) == theirs);
            assert_eq!(compiled(), was, "found in the one lent last");
        }
        make(&device, &of());
        assert_eq!(compiled(), was + 2, "and not past it");
        drop(lent);
        // a thread done after its renderer is gone hands it to nobody
        let (hand, gone) = (keep.hand(), keep.gone());
        hand.begin();
        make(&device, &of());
        drop(keep);
        hand.over(true);
        assert!(gone(), "nothing held past its renderer");
    }
}
