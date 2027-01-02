//! Model layers bind their native texture until a pack replacement can be
//! bound in its own format. Transfers and layer updates share a frame budget.

use crate::{LayerUniform, Renderer, level_shift, made_safely, packed, packmem};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, Weak};
use web_time::Instant;

pub(super) type Upgrade = Arc<Slot>;

/// What a layer is drawn with in place of its own: nothing until a pack's is
/// in, and from then on whichever part of it (`detail`) was last bound.
pub(super) struct Slot {
    bound: Mutex<Option<Arc<Binding>>>,
    /// The least depth it was drawn at since last looked at, an `f32`'s bits.
    depth: AtomicU32,
}

/// Not drawn since: farther than any depth.
const UNSEEN: u32 = u32::MAX;

impl Slot {
    fn new() -> Slot {
        Slot { bound: Mutex::new(None), depth: AtomicU32::new(UNSEEN) }
    }

    pub fn get(&self) -> Option<Arc<Binding>> {
        self.bound.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set(&self, b: Binding) {
        *self.bound.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(b));
    }

    /// Drawn with all of it `depth` or farther before the camera.
    pub fn seen(&self, depth: f32) {
        self.depth.fetch_min(depth.max(0.0).to_bits(), Ordering::Relaxed);
    }

    fn take_depth(&self) -> Option<f32> {
        Some(self.depth.swap(UNSEEN, Ordering::Relaxed)).filter(|&d| d != UNSEEN).map(f32::from_bits)
    }
}

/// A layer's bind group set for as long as the call: what is bound through a
/// `Slot` can change, so it is not the model's to lend for a pass's life
/// (`wgpu::util::RenderEncoder`'s own asks for that).
pub(super) trait BindLayer {
    fn bind_layer(&mut self, bg: &wgpu::BindGroup);
}

impl BindLayer for wgpu::RenderPass<'_> {
    fn bind_layer(&mut self, bg: &wgpu::BindGroup) {
        self.set_bind_group(1, bg, &[]);
    }
}

impl BindLayer for wgpu::RenderBundleEncoder<'_> {
    fn bind_layer(&mut self, bg: &wgpu::BindGroup) {
        self.set_bind_group(1, bg, &[]);
    }
}

/// What came of looking at a layer (`Stream::look_at`).
enum Looked {
    Done,
    /// Not drawn since it was last looked at.
    Unseen,
    /// Another view's to ask for.
    Elsewhere,
    Gone,
}

/// A model's layer whose pack texture is bound by parts (`detail`).
struct Watch {
    layer: Weak<Slot>,
    uniform: wgpu::Buffer,
    sampler: usize,
    lod: f32,
    id: i32,
    /// The whole stand-in's key.
    key: u64,
    most: u32,
    reach: f32,
    opaque: bool,
    native: Option<(u32, u32)>,
    /// The part it waits for.
    asked: Option<u32>,
}

pub(super) struct Binding {
    pub bg: wgpu::BindGroup,
    pub shift: f32,
    pub alpha: u8,
    pub hold: Option<packmem::Hold>,
    /// The part of the stand-in it is, where it is bound by parts.
    pub skip: Option<u32>,
}

struct Waiter {
    layer: Weak<Slot>,
    uniform: wgpu::Buffer,
    sampler: usize,
    /// a layer's level bias, written into its uniform once bound (with the
    /// texture's shift); none for a trim's mask (`trimglow`), whose uniform
    /// is its own
    lod: Option<f32>,
    skip: Option<u32>,
}

struct Request {
    native: Option<(u32, u32)>,
    layers: Vec<Waiter>,
    /// A zone's (`detail`), which looks for it itself.
    part: bool,
}

struct Upload {
    key: u64,
    pixels: packed::Packed,
    original_bytes: u64,
    bytes: u64,
    texture: wgpu::Texture,
    mip: usize,
    row: u32,
}

#[derive(Default)]
pub(super) struct Stream {
    generation: u64,
    waiting: HashMap<u64, Request>,
    upload: Option<Upload>,
    bind: VecDeque<(u64, Waiter)>,
    /// The parts that could not be made, and the frame that was found in.
    refused: HashMap<u64, u64>,
    /// The models' layers bound by parts: those not looked at yet, and the
    /// rest, a few a frame from `next`.
    fresh: Vec<Watch>,
    watch: Vec<Watch>,
    next: usize,
}

impl Stream {
    pub fn active(&self) -> bool {
        self.generation != 0
    }

    pub fn requested(&self, key: u64) -> bool {
        self.waiting.contains_key(&key)
    }

    pub fn register(&mut self, key: u64, native: Option<(u32, u32)>, uniform: &wgpu::Buffer, sampler: usize, lod: f32) -> Upgrade {
        let layer = Arc::new(Slot::new());
        let request = self.waiting.entry(key).or_insert_with(|| Request { native, layers: Vec::new(), part: false });
        request.layers.push(Waiter { layer: Arc::downgrade(&layer), uniform: uniform.clone(), sampler, lod: Some(lod), skip: None });
        layer
    }

    /// A trim's mask (`trimglow::Part`) waiting for `key`: bound to it as a
    /// layer is, its uniform left as it is.
    pub fn register_trim(&mut self, key: u64, uniform: &wgpu::Buffer) -> Upgrade {
        let layer = Arc::new(Slot::new());
        let request = self.waiting.entry(key).or_insert_with(|| Request { native: None, layers: Vec::new(), part: false });
        request.layers.push(Waiter { layer: Arc::downgrade(&layer), uniform: uniform.clone(), sampler: 0, lod: None, skip: None });
        layer
    }

    /// A layer whose pack texture is bound by parts, by how near it is drawn
    /// (`look_over`): texture `id`, whole under `key`, `most` levels of it to
    /// leave out at most, and a level at a depth of `reach` past its log.
    #[allow(clippy::too_many_arguments)]
    pub fn register_parts(&mut self, id: i32, key: u64, (most, reach): (u32, f32), opaque: bool, native: Option<(u32, u32)>, uniform: &wgpu::Buffer, sampler: usize, lod: f32) -> Upgrade {
        let layer = Arc::new(Slot::new());
        self.fresh.push(Watch { layer: Arc::downgrade(&layer), uniform: uniform.clone(), sampler, lod, id, key, most, reach, opaque, native, asked: None });
        layer
    }

    /// `layer` bound at once to a part that is in.
    pub fn bind_now(&self, layer: &Upgrade, b: Binding) {
        layer.set(b);
    }

    /// A part of a zone's texture asked for under `key` (`detail`): made when
    /// it comes, bound by whoever asked.
    pub fn register_part(&mut self, key: u64, native: Option<(u32, u32)>) {
        self.waiting.entry(key).or_insert_with(|| Request { native, layers: Vec::new(), part: true }).part = true;
        self.refused.remove(&key);
    }

    /// The frame `key` was found not to be made in, if it was.
    pub fn refused(&self, key: u64) -> Option<u64> {
        self.refused.get(&key).copied()
    }

    fn refuse(&mut self, key: u64, frame: u64) {
        if self.waiting.remove(&key).is_some() {
            self.refused.insert(key, frame);
        }
    }

    pub fn reserved_bytes(&self) -> u64 {
        self.upload.as_ref().map_or(0, |u| u.bytes)
    }

    /// Whether a layer still waits for `key`.
    pub fn live(&self, key: u64) -> bool {
        self.live_request(key).is_some()
    }

    /// `key` no longer waited for.
    pub fn forget(&mut self, key: u64) {
        self.waiting.remove(&key);
    }

    fn live_request(&self, key: u64) -> Option<&Request> {
        self.waiting.get(&key).filter(|r| r.part || r.layers.iter().any(|w| w.layer.strong_count() > 0))
    }

    pub fn advance(&mut self, renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, pack: Option<&dyn crate::Pack>) {
        let generation = pack.map_or(0, |p| p.generation());
        if self.generation != generation {
            *self = Self { generation, ..Self::default() };
        }
        while renderer.upload_budget.stripe_room() > 0 {
            if let Some((key, waiter)) = self.bind.pop_front() {
                let (Some(layer), Some(Some((view, shift)))) = (waiter.layer.upgrade(), renderer.textures.get(&key)) else { continue };
                let started = Instant::now();
                let bg = renderer.layer_group(device, view, &waiter.uniform, waiter.sampler);
                if let Some(lod) = waiter.lod {
                    let lod = lod + *shift;
                    let offset = std::mem::offset_of!(LayerUniform, flags) + 2 * size_of::<f32>();
                    queue.write_buffer(&waiter.uniform, offset as u64, bytemuck::bytes_of(&lod));
                }
                let alpha = renderer.texture_alpha.get(&key).copied().unwrap_or(0);
                let hold = renderer.pack.touch(key);
                layer.set(Binding { bg, shift: *shift, alpha, hold, skip: waiter.skip });
                renderer.upload_budget.record(0, started);
                continue;
            }

            if let Some(mut upload) = self.upload.take() {
                if self.live_request(upload.key).is_none() {
                    self.waiting.remove(&upload.key);
                    continue;
                }
                if renderer.textures.contains_key(&upload.key) {
                    self.finish(upload.key);
                    continue;
                }
                let block = if upload.pixels.format.compressed() { 4 } else { 1 };
                let level = &upload.pixels.levels[upload.mip];
                let rows = level.height.div_ceil(block);
                let stride = upload.pixels.format.row_bytes(level.width);
                let count = ((renderer.upload_budget.stripe_room() / u64::from(stride)) as u32).min(rows - upload.row);
                if count == 0 {
                    self.upload = Some(upload);
                    break;
                }
                let started = Instant::now();
                let bytes = packed::write_rows(queue, &upload.texture, &upload.pixels, upload.mip, upload.row, count);
                renderer.upload_budget.record(bytes, started);
                upload.row += count;
                if upload.row == rows {
                    upload.mip += 1;
                    upload.row = 0;
                }
                if upload.mip == upload.pixels.levels.len() {
                    let (w, h, _) = upload.pixels.size();
                    let native = self.waiting[&upload.key].native;
                    let view = upload.texture.create_view(&Default::default());
                    renderer.textures.insert(upload.key, Some((view, level_shift((w, h), native))));
                    renderer.texture_alpha.insert(upload.key, upload.pixels.alpha_min);
                    renderer.pack.insert(upload.key, upload.bytes, upload.original_bytes);
                    self.finish(upload.key);
                } else {
                    self.upload = Some(upload);
                }
                continue;
            }

            let Some((key, data)) = pack.and_then(|p| p.take_model()) else { break };
            let Some(native) = self.live_request(key).map(|r| r.native) else {
                self.waiting.remove(&key);
                continue;
            };
            if renderer.textures.contains_key(&key) {
                self.finish(key);
                continue;
            }
            let Some(pixels) = data.filter(|p| p.valid() && (!p.format.compressed() || renderer.bc)) else {
                self.refuse(key, renderer.pack.frame());
                continue;
            };
            let started = Instant::now();
            let (w, h, _) = pixels.size();
            let most = (level_shift((w, h), native).max(0.0).floor() as u32).min(pixels.droppable());
            let Some(k) = renderer.room_for(key, most, |k| pixels.bytes_without(k)) else {
                self.refuse(key, renderer.pack.frame());
                renderer.upload_budget.record(0, started);
                continue;
            };
            let original_bytes = pixels.bytes();
            let pixels = pixels.without(k);
            let bytes = pixels.bytes();
            if let Some(texture) = made_safely(device, || packed::create_texture(device, &pixels)) {
                self.upload = Some(Upload { key, pixels, original_bytes, bytes, texture, mip: 0, row: 0 });
            } else {
                renderer.ran_out("a texture pack's model replacement");
                self.refuse(key, renderer.pack.frame());
                // the next would be refused too: the rest wait for a frame
                renderer.upload_budget.record(0, started);
                break;
            }
            renderer.upload_budget.record(0, started);
        }
    }

    /// The models' layers looked over, a twelfth a frame and each new one the
    /// frame after it is first drawn: the part its depth wants asked of `src`
    /// (the library in the view the layer was made in: the others wait for
    /// theirs), or bound where it is in.
    pub fn look_over(&mut self, renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, src: &crate::Textures) {
        let mut watch = std::mem::take(&mut self.watch);
        let n = watch.len().div_ceil(crate::detail::SWEEP).min(watch.len());
        for k in 0..n {
            let i = (self.next + k) % watch.len();
            self.look_at(&mut watch[i], renderer, device, queue, src);
        }
        for mut w in std::mem::take(&mut self.fresh) {
            match self.look_at(&mut w, renderer, device, queue, src) {
                Looked::Done => watch.push(w),
                Looked::Gone => {}
                Looked::Unseen | Looked::Elsewhere => self.fresh.push(w),
            }
        }
        self.watch = watch;
    }

    /// On to the next of them; once a frame.
    pub fn turn(&mut self) {
        self.next += self.watch.len().div_ceil(crate::detail::SWEEP);
        if self.next >= self.watch.len() {
            self.next = 0;
            self.watch.retain(|w| w.layer.strong_count() > 0);
        }
    }

    fn look_at(&mut self, w: &mut Watch, renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue, src: &crate::Textures) -> Looked {
        let Some(layer) = w.layer.upgrade() else { return Looked::Gone };
        let Some(depth) = layer.take_depth() else { return Looked::Unseen };
        let bound = layer.get();
        let have = bound.as_ref().and_then(|b| b.skip);
        let want = |lead: f32| renderer.skip_for((depth - lead).max(0.0), w.reach, w.most, w.opaque, bound.as_ref().is_some_and(|b| !crate::solid(b.alpha, 1.0)));
        let near = want(crate::detail::LEAD);
        let target = match have {
            Some(h) if near >= h => want(crate::detail::LEAD + crate::detail::SLACK).max(h),
            _ => near,
        };
        if have == Some(target) {
            w.asked = None;
            return Looked::Done;
        }
        let key = crate::detail::part_key(w.key, target);
        let waiter = || Waiter { layer: w.layer.clone(), uniform: w.uniform.clone(), sampler: w.sampler, lod: Some(w.lod), skip: Some(target) };
        if matches!(renderer.textures.get(&key), Some(Some(_))) {
            renderer.pack.touch(key);
            if w.asked != Some(target) || !self.bind.iter().any(|(k, x)| *k == key && x.layer.ptr_eq(&w.layer)) {
                self.bind.push_back((key, waiter()));
            }
            w.asked = Some(target);
            return Looked::Done;
        }
        if w.asked == Some(target) && self.waiting.contains_key(&key) {
            return Looked::Done;
        }
        if self.refused(key).is_some_and(|f| renderer.pack.frame() <= f + crate::detail::AGAIN) {
            return Looked::Done;
        }
        if src.key(w.id) != w.key {
            // its own library's view will ask: seen still
            layer.seen(depth);
            return Looked::Elsewhere;
        }
        if self.waiting.contains_key(&key) || src.request_part(w.id, key, target) {
            self.waiting.entry(key).or_insert_with(|| Request { native: w.native, layers: Vec::new(), part: false }).layers.push(waiter());
            w.asked = Some(target);
        } else {
            self.refused.insert(key, renderer.pack.frame());
        }
        Looked::Done
    }

    /// `key` made (`renderer.textures` has it): its layers bound to it, in
    /// turn, within the frame's allowance (`advance`).
    pub fn finish(&mut self, key: u64) {
        if let Some(request) = self.waiting.remove(&key) {
            self.bind.extend(request.layers.into_iter().map(|waiter| (key, waiter)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Pack(Mutex<Option<(u64, Arc<packed::Packed>)>>);

    impl crate::Pack for Pack {
        fn levels(&self, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> Option<Vec<esf::Image>> { None }
        fn replaces(&self, _: u64, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> bool { true }
        fn generation(&self) -> u64 { 1 }
        fn take_model(&self) -> Option<(u64, Option<Arc<packed::Packed>>)> {
            self.0.lock().unwrap().take().map(|(key, pixels)| (key, Some(pixels)))
        }
    }

    struct Source;

    impl crate::TextureSource for Source {
        fn image(&self, _: i32) -> Option<esf::Image> {
            Some(esf::Image { width: 32, height: 32, rgba: vec![255; 32 * 32 * 4], alpha: false })
        }
        fn key(&self, id: i32) -> u64 { (1 << 40) | id as u64 }
        fn own_key(&self, id: i32) -> u64 { id as u64 }
        fn request_model(&self, _: i32, _: u64) -> bool { true }
    }

    #[test]
    fn a_model_keeps_its_native_binding_until_the_whole_upload_is_ready() {
        // the pack's budget its own for the test (another test sets a small one)
        let _globals = crate::PACK_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&packed::device_descriptor(&adapter))).unwrap();
        let mut renderer = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        eprintln!("model texture test: {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
        assert!(renderer.take_model_pack_refresh());
        assert!(!renderer.take_model_pack_refresh());
        renderer.take_stand_ins(&device, &queue);
        assert!(renderer.take_model_pack_refresh());
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        for (id, format) in [(7, packed::Format::Rgba8), (8, packed::Format::Bc3)] {
            if format.compressed() && !packed::bc_supported(&device) {
                continue;
            }
            let pack = Pack(Mutex::new(None));
            let mut stream = std::mem::take(&mut renderer.model_textures);
            stream.advance(&mut renderer, &device, &queue, Some(&pack));
            renderer.model_textures = stream;
            let (fallback, key) = renderer.model_texture(&device, &queue, id, &Source);
            assert_eq!(fallback.unwrap().0.texture().width(), 32);
            let key = key.unwrap();
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: None, size: size_of::<LayerUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
            });
            let mut stream = std::mem::take(&mut renderer.model_textures);
            let binding = stream.register(key, Some((32, 32)), &uniform, 0, 0.0);
            let levels = (0..12).map(|m| {
                let side = 2048 >> m;
                packed::Level { width: side, height: side, data: packed::Bytes::owned(vec![0; format.level_bytes(side, side) as usize]) }
            }).collect();
            let pixels = Arc::new(packed::Packed { format, levels, alpha_min: 0 });
            *pack.0.lock().unwrap() = Some((key, pixels.clone()));
            let mut frames = 0;
            let mut total = 0;
            while binding.get().is_none() {
                assert!(frames < 128, "the replacement should eventually be bound");
                assert!(!renderer.textures.contains_key(&key) || stream.upload.is_none(), "a partial upload is never visible");
                renderer.upload_budget = Default::default();
                stream.advance(&mut renderer, &device, &queue, Some(&pack));
                let n = renderer.upload_budget.bytes;
                assert!(n <= 8 << 20, "a frame's upload must fit the byte cap");
                total += n;
                frames += 1;
                queue.submit([]);
            }
            assert_eq!(total, pixels.bytes());
            if format == packed::Format::Rgba8 {
                assert!(frames >= 3, "a 2048² RGBA texture spans at least three frames");
            }
            let (view, _) = renderer.textures[&key].as_ref().unwrap();
            assert_eq!(view.texture().width(), 2048);
            assert_eq!(view.texture().format(), format.wgpu());
            assert_eq!(binding.get().unwrap().shift, 6.0);
            assert!(binding.get().unwrap().hold.is_some());
            eprintln!("{format:?}: {total} bytes in {frames} frames");
        }
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert!(pollster::block_on(scope.pop()).is_none(), "all striped writes must pass GPU validation");
    }
    /// A crowd's dyed and tinted armour (`TextureSource::derived`: a
    /// texture made from another, which none of the pack's ways in knows)
    /// made from a pack's stand-ins, 40 of them asked for in one frame: with
    /// `make_deferred` running, each model is given the game's own at once
    /// and the pack's within the frame's 8 MiB, one frame after another,
    /// each bound to its layers once made. The control: with none running
    /// (a viewer that never calls it), all 40 are made in the one frame, as
    /// every frame did before (Heirloom 4521/4522: 80-220 MiB, 1-3 s).
    #[test]
    fn a_crowds_recolours_wait_for_the_frames_allowance() {
        let _globals = crate::PACK_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&packed::device_descriptor(&adapter))).unwrap();

        struct NoModels;
        impl crate::Pack for NoModels {
            fn levels(&self, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> Option<Vec<esf::Image>> { None }
            fn replaces(&self, _: u64, _: &esf::Container, _: &esf::Surface, _: esf::Era) -> bool { true }
            fn generation(&self) -> u64 { 1 }
            fn take_model(&self) -> Option<(u64, Option<Arc<packed::Packed>>)> { None }
        }
        /// ids 100 and up recolours of a pack's 512 x 512 stand-in for a
        /// 32 x 32 surface; their own the surface's
        struct Crowd;
        const PACK: u32 = 512;
        fn levels(side: u32) -> Vec<esf::Image> {
            (0..).map(|m| side >> m).take_while(|s| *s > 0).map(|s| esf::Image { width: s, height: s, rgba: vec![200; (s * s * 4) as usize], alpha: false }).collect()
        }
        impl crate::TextureSource for Crowd {
            fn image(&self, id: i32) -> Option<esf::Image> { self.levels(id).into_iter().next() }
            fn levels(&self, _: i32) -> Vec<esf::Image> { levels(PACK) }
            fn own_levels(&self, _: i32) -> Vec<esf::Image> { levels(32) }
            fn key(&self, id: i32) -> u64 { (1 << 62) | id as u64 }
            fn own_key(&self, id: i32) -> u64 { id as u64 }
            fn native_size(&self, _: i32) -> Option<(u32, u32)> { Some((32, 32)) }
            fn derived(&self, id: i32) -> bool { id >= 100 }
        }
        crate::set_pack(Some(Arc::new(NoModels)));
        let ids = 100..140;
        let one = levels(PACK).iter().map(|l| u64::from(l.width) * u64::from(l.height) * 4).sum::<u64>();
        let uniform = || device.create_buffer(&wgpu::BufferDescriptor {
            label: None, size: size_of::<LayerUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false,
        });

        // the control: nothing serves them, so all are made in the frame
        let mut before = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        before.take_stand_ins(&device, &queue);
        for id in ids.clone() {
            let (made, key) = before.model_texture(&device, &queue, id, &Crowd);
            assert_eq!((made.unwrap().0.texture().width(), key), (PACK, None), "the control: the pack's at once");
        }
        assert_eq!(before.upload_budget.bytes, 40 * one, "the control: 40 in one frame, past the allowance");
        assert!(before.upload_budget.bytes > 8 << 20);

        let mut renderer = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        renderer.take_stand_ins(&device, &queue);
        renderer.make_deferred(&device, &queue, &Crowd);
        let mut layers = Vec::new();
        for id in ids.clone() {
            let (made, key) = renderer.model_texture(&device, &queue, id, &Crowd);
            assert_eq!(made.unwrap().0.texture().width(), 32, "the game's own meanwhile");
            let key = key.expect("waits for the pack's");
            let u = uniform();
            let mut stream = std::mem::take(&mut renderer.model_textures);
            layers.push(stream.register(key, Some((32, 32)), &u, 0, 0.0));
            renderer.model_textures = stream;
        }
        assert_eq!(renderer.upload_budget.bytes, 0, "nothing of the pack's in the frame that asked");
        // a second model asking for one already waiting: not queued twice
        let (_, again) = renderer.model_texture(&device, &queue, 100, &Crowd);
        assert!(again.is_some());
        assert_eq!(renderer.derived.len(), 40);

        let mut frames = 0;
        let mut most = 0;
        while layers.iter().any(|l| l.get().is_none()) {
            assert!(frames < 200, "every recolour bound in the end");
            renderer.take_stand_ins(&device, &queue);
            renderer.make_deferred(&device, &queue, &Crowd);
            most = most.max(renderer.upload_budget.bytes);
            assert!(renderer.upload_budget.bytes <= 8 << 20, "frame {frames}: {} bytes, past the allowance", renderer.upload_budget.bytes);
            frames += 1;
            queue.submit([]);
        }
        for (l, id) in layers.iter().zip(ids) {
            let b = l.get().unwrap();
            assert_eq!(b.shift, 4.0, "id {id}: the pack's 512 for a surface's 32");
            let (view, _) = renderer.textures[&crate::TextureSource::key(&Crowd, id)].as_ref().unwrap();
            assert_eq!(view.texture().width(), PACK);
        }
        assert!(renderer.derived.is_empty());
        assert!(frames >= 40 * one as usize / (8 << 20), "{frames} frames for {} bytes", 40 * one);
        eprintln!("40 recolours of {one} bytes: {frames} frames, at most {most} bytes a frame");
        crate::set_pack(None);
    }
}
