//! Model layers bind their native texture until a pack replacement can be
//! bound in its own format. Transfers and layer updates share a frame budget.

use crate::{LayerUniform, Renderer, level_shift, made_safely, packed, packmem};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, OnceLock, Weak};
use web_time::Instant;

pub(super) type Upgrade = Arc<OnceLock<Binding>>;

pub(super) struct Binding {
    pub bg: wgpu::BindGroup,
    pub shift: f32,
    pub alpha: u8,
    pub hold: Option<packmem::Hold>,
}

struct Waiter {
    layer: Weak<OnceLock<Binding>>,
    uniform: wgpu::Buffer,
    sampler: usize,
    lod: f32,
}

struct Request {
    native: Option<(u32, u32)>,
    layers: Vec<Waiter>,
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
}

impl Stream {
    pub fn active(&self) -> bool {
        self.generation != 0
    }

    pub fn requested(&self, key: u64) -> bool {
        self.waiting.contains_key(&key)
    }

    pub fn register(&mut self, key: u64, native: Option<(u32, u32)>, uniform: &wgpu::Buffer, sampler: usize, lod: f32) -> Upgrade {
        let layer = Arc::new(OnceLock::new());
        let request = self.waiting.entry(key).or_insert_with(|| Request { native, layers: Vec::new() });
        request.layers.push(Waiter { layer: Arc::downgrade(&layer), uniform: uniform.clone(), sampler, lod });
        layer
    }

    pub fn reserved_bytes(&self) -> u64 {
        self.upload.as_ref().map_or(0, |u| u.bytes)
    }

    fn live_request(&self, key: u64) -> Option<&Request> {
        self.waiting.get(&key).filter(|r| r.layers.iter().any(|w| w.layer.strong_count() > 0))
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
                let lod = waiter.lod + *shift;
                let offset = std::mem::offset_of!(LayerUniform, flags) + 2 * size_of::<f32>();
                queue.write_buffer(&waiter.uniform, offset as u64, bytemuck::bytes_of(&lod));
                let alpha = renderer.texture_alpha.get(&key).copied().unwrap_or(0);
                let hold = renderer.pack.touch(key);
                let _ = layer.set(Binding { bg, shift: *shift, alpha, hold });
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
                self.waiting.remove(&key);
                continue;
            };
            let started = Instant::now();
            let (w, h, _) = pixels.size();
            let most = (level_shift((w, h), native).max(0.0).floor() as u32).min(pixels.droppable());
            let Some(k) = renderer.room_for(most, |k| pixels.bytes_without(k)) else {
                self.waiting.remove(&key);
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
                self.waiting.remove(&key);
            }
            renderer.upload_budget.record(0, started);
        }
    }

    fn finish(&mut self, key: u64) {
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
}
