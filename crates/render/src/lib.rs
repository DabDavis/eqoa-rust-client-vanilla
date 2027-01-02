//! The renderer, on wgpu.
//!
//! Models out of the containers, textured through the dictionary, drawn as the
//! game draws them: the VU1 strip programs' lighting, one PASS PER MATERIAL
//! LAYER with the GS state `VIMaterial::ConstructTextPass` builds for it
//! (alpha test or blend mode, wrap, the UV transform and its scroll), and GPU
//! skinning as `VIRStrip4` does it.
//!
//! Two passes, as the scene draws them: a material whose first layer is
//! opaque draws every layer at once, and one whose first layer blends waits
//! for the second pass (`MaterialHasDepthSort`, `RenderDeferredList`). The
//! second pass goes in model order, where the game's goes rooms, flora, then
//! actors in the order its tree walk met them.

#[cfg(target_os = "android")]
#[macro_use]
extern crate locals;

pub mod ahead;
pub mod ao;
pub mod billboard;
mod bundles;
pub mod curve;
mod depthfirst;
pub mod dropped;
pub mod fans;
pub mod finish;
pub mod fog16;
mod held;
mod kept;
pub mod lightshadow;
pub mod lit;
pub mod map;
pub mod overlay;
pub mod packed;
pub mod packmem;
pub mod petart;
pub mod pipecache;
pub mod recolor;
pub mod rt;
mod rtgi;
pub mod scale;
pub mod shadow;
pub mod shell;
pub mod skinart;
pub mod skyglow;
pub mod standin;
mod modeltex;
pub mod detail;
pub mod pieces;
pub mod sunshadow;
pub mod tattoo;
pub mod tempest;
pub mod text;
pub mod trimart;
pub mod trimglow;
pub mod ui;
pub mod sealife;
pub mod undersea;
mod water;
pub use water::{RIPPLE_CELL, RIPPLE_CELLS, Ripples, SEA_CELL, SEA_CELLS, Sea, moonlit};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};


/// The device taken as lost (eqoa's `gpulost`, as wgpu says so: its lost
/// callback runs inside the call that found the loss), by `device_key`; 0
/// none. A recovery's new device is another key, so what it makes is made
/// (or, on another instance, can be the same one: `gpulost::watch` lets it
/// go then).
static LOST_DEVICE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A device's key for `set_lost_device` (never 0).
pub fn device_key(device: &wgpu::Device) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    device.hash(&mut h);
    h.finish() | 1
}

/// The device of `key` (`device_key`) taken as lost, or none (0).
pub fn set_lost_device(key: u64) {
    LOST_DEVICE.store(key, std::sync::atomic::Ordering::SeqCst);
}

/// Whether `device` is taken as lost (`set_lost_device`).
pub fn device_lost(device: &wgpu::Device) -> bool {
    let lost = LOST_DEVICE.load(std::sync::atomic::Ordering::SeqCst);
    lost != 0 && lost == device_key(device)
}

/// A render bundle finished, or `None` on a lost device (`device_lost`):
/// wgpu's `RenderBundleEncoder::finish` panics there, not through the
/// device's error handler ("Error in RenderBundleEncoder::finish ...
/// Parent device is lost": Yevkassim's crash report 3042 of 2026-11-25, an
/// RX 6900 XT's driver resetting under two windows at once). Nothing is
/// drawn on a lost device, and the recovery makes every bundle again.
///
/// A loss the game has not heard of yet panics there too (Kraaven's Live
/// crash report 5868 of 2026-12-06, the same RX 6900 XT on build 02688c1):
/// the driver resets in the frame, before wgpu's lost callback has run, so
/// `device_lost` still says no. Natively, with the game's `LostCatch` set,
/// that panic is caught: the device taken as lost from then, the game told
/// (its recovery), and `None`. Any other panic goes on as it was.
pub fn finish_bundle(device: &wgpu::Device, e: wgpu::RenderBundleEncoder<'_>, label: &'static str) -> Option<wgpu::RenderBundle> {
    if device_lost(device) {
        return None;
    }
    let desc = wgpu::RenderBundleDescriptor { label: Some(label) };
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(c) = LOST_CATCH.get() {
        let mut e = Some(e);
        let mut out = None;
        return match (c.caught)(&mut || out = e.take().map(|e| e.finish(&desc))) {
            Ok(()) => out,
            Err(m) if is_lost_panic(&m) => {
                set_lost_device(device_key(device));
                (c.lost)("a render bundle found it lost");
                None
            }
            Err(m) if is_refused_panic(&m) => {
                set_lost_device(device_key(device));
                let what = m.lines().map(str::trim).filter(|l| l.contains("is invalid")).next().unwrap_or("").to_string();
                (c.lost)(&format!("a render bundle used something the device had refused to make: {what}"));
                None
            }
            Err(m) => panic!("{m}"),
        };
    }
    Some(e.finish(&desc))
}

/// Whether a panic's message is wgpu's for a call on a lost device: its own
/// words, or DirectX 12's when the loss shows first inside a call that wgpu
/// takes for a shader's fault (Heirloom crash report 4750, "Internal error in
/// ShaderStages(VERTEX | FRAGMENT) shader: The GPU device instance has been
/// suspended"). Those by DXGI's codes, the words being in Windows' language:
/// DEVICE_REMOVED, DEVICE_HUNG, DEVICE_RESET, DRIVER_INTERNAL_ERROR.
pub fn is_lost_panic(message: &str) -> bool {
    ["Parent device is lost", "0x887A0005", "0x887A0006", "0x887A0007", "0x887A0020"].iter().any(|w| message.contains(w))
}

/// Whether a panic's message is wgpu's for a bundle that used an object the
/// device refused to make (an invalid buffer: Noro's crash report 4178 of
/// 2026-12-07, an RTX 3070, "In a set_vertex_buffer command Buffer with
/// 'group vertices' label is invalid", and Meowelle's 4086 of 12-05, the
/// "group indices"). A refusal on a device being recovered, or one a
/// recovery has made, reaches no handler that stops the frame (`gpulost`
/// keeps it, or lets it go while the loss is not over), so the bundle that
/// uses it is where it shows. Taken as the device lost: a recovery makes
/// every object again, or, lost again this soon, the game starts again.
pub fn is_refused_panic(message: &str) -> bool {
    message.contains("RenderBundleEncoder::finish") && message.contains("is invalid")
}

/// How the game steps over wgpu's panic for a lost device (`finish_bundle`):
/// `caught` runs a call with a panic in it caught and handed back as its
/// message, said nowhere (the game's panic hook keeps no crash for it);
/// `lost` takes the device as lost, its recovery begun.
pub struct LostCatch {
    pub caught: fn(&mut dyn FnMut()) -> Result<(), String>,
    pub lost: fn(&str),
}

static LOST_CATCH: std::sync::OnceLock<LostCatch> = std::sync::OnceLock::new();

/// The game's `LostCatch`, set once at its start.
pub fn set_lost_catch(c: LostCatch) {
    let _ = LOST_CATCH.set(c);
}

/// `create_buffer_init` that does not panic on a lost device: wgpu's maps the
/// buffer at its creation and panics when it cannot, which on a device the
/// driver or the browser has just lost it cannot (the native F3 crash
/// 20261024-001640, an upload in the frame that lost it). Here the buffer is
/// left as the lost device makes it (invalid, drawn nowhere) and the client
/// goes on to make a new device (eqoa's `gpulost`).
pub trait BufferInit {
    fn buffer_init(&self, d: &wgpu::util::BufferInitDescriptor) -> wgpu::Buffer;
}

impl BufferInit for wgpu::Device {
    fn buffer_init(&self, d: &wgpu::util::BufferInitDescriptor) -> wgpu::Buffer {
        if d.contents.is_empty() {
            return self.create_buffer(&wgpu::BufferDescriptor { label: d.label, size: 0, usage: d.usage, mapped_at_creation: false });
        }
        let n = d.contents.len() as u64;
        let mask = wgpu::COPY_BUFFER_ALIGNMENT - 1;
        let size = ((n + mask) & !mask).max(wgpu::COPY_BUFFER_ALIGNMENT);
        let buffer = self.create_buffer(&wgpu::BufferDescriptor { label: d.label, size, usage: d.usage, mapped_at_creation: true });
        // In a browser on WebGPU the mapping is written through the page's
        // own `getMappedRange` (`web_write_mapped`), which says when it has
        // no bytes to give; wgpu's view of it is made by a call that cannot
        // fail and throws instead, through the whole frame (the page's "The
        // client stopped: Uint8Array@[native code]
        // __wbg_new_with_byte_offset_and_length", petition 2097).
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = buffer.as_webgpu() {
            // unmapped whatever came of it: a buffer drawn while mapped is a
            // validation error, which wgpu raises as a panic
            web_write_mapped(gpu, d.contents);
            buffer.unmap();
            return buffer;
        }
        let mapped = match buffer.get_mapped_range_mut(..) {
            Ok(mut m) => {
                m.slice(..n as usize).copy_from_slice(d.contents);
                true
            }
            Err(_) => false,
        };
        if mapped {
            buffer.unmap();
        }
        buffer
    }
}

/// A buffer mapped at its creation written with `contents` through the
/// browser's WebGPU itself: whether it was. The
/// mapping's `ArrayBuffer` comes back short, or detached (no bytes at all),
/// when the browser could not give the buffer its memory (its GPU process
/// out of it, the device lost): then nothing is written, and the buffer is
/// left as the browser made it, drawn nowhere, as a lost device's are.
#[cfg(target_arch = "wasm32")]
fn web_write_mapped(gpu: &wgpu::webgpu::GpuBuffer, contents: &[u8]) -> bool {
    let Ok(range) = gpu.get_mapped_range() else { return false };
    if !mapping_holds(range.byte_length() as u64, contents.len() as u64) {
        return false;
    }
    js_sys::Uint8Array::new_with_byte_offset_and_length(&range, 0, contents.len() as u32).copy_from(contents);
    true
}

/// A draw's buffers made a frame (the 2D layer's and the text's vertices),
/// destroyed `RETIRE_AFTER` draws later, when the frames that drew them
/// are long submitted: dropped, a browser's WebGPU keeps each until its
/// garbage collector comes by (wgpu destroys nothing on a drop), 60 to 120
/// a second of a frame's quads.
#[derive(Default)]
pub struct Retire(std::sync::Mutex<std::collections::VecDeque<wgpu::Buffer>>);

/// How many draws a buffer `Retire` keeps outlives: a layer draws two or
/// three times a frame, so its buffer goes ten frames or more after its own.
pub const RETIRE_AFTER: usize = 32;

impl Retire {
    /// `b`, drawn now, kept until `RETIRE_AFTER` draws on; the oldest past
    /// that destroyed.
    pub fn keep(&self, b: wgpu::Buffer) {
        let Ok(mut q) = self.0.lock() else { return };
        q.push_back(b);
        while q.len() > RETIRE_AFTER {
            if let Some(old) = q.pop_front() {
                pieces::destroy(old);
            }
        }
    }

    /// How many are kept.
    pub fn len(&self) -> usize {
        self.0.lock().map_or(0, |q| q.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Whether a mapping of `have` bytes takes the `want` written into it (a
/// detached one has none).
pub fn mapping_holds(have: u64, want: u64) -> bool {
    have >= want
}

/// A mapped `buffer`'s bytes, read through the browser's WebGPU itself
/// where it is the page's (`web_write_mapped`'s reasons): None when the
/// mapping has fewer bytes than the buffer; natively wgpu's.
pub fn read_mapped(buffer: &wgpu::Buffer) -> Option<Vec<u8>> {
    #[cfg(target_arch = "wasm32")]
    if let Some(gpu) = buffer.as_webgpu() {
        let range = gpu.get_mapped_range().ok()?;
        if !mapping_holds(range.byte_length() as u64, buffer.size()) {
            return None;
        }
        return Some(js_sys::Uint8Array::new(&range).to_vec());
    }
    buffer.slice(..).get_mapped_range().ok().map(|d| d.to_vec())
}

pub use lit::{Lights, MAX_LIGHTS, PointLight};
pub use wgpu;

/// Which winding is front, in esf's strip-to-list order. Settled by looking.
pub const FRONT_FACE: wgpu::FrontFace = wgpu::FrontFace::Ccw;

pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Colour is NOT sRGB, anywhere: the GS multiplies, adds and fogs the bytes
/// as they are (modulate is `Ct·Cf/128`) and the TV shows them as they are,
/// so the shader does the same arithmetic on the same numbers. An sRGB
/// target would do it in linear light instead, which lightens every lit or
/// fogged surface.
pub const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Palette size: enough for every character skeleton. A human has 40 nodes;
/// the most on either disc (Frontiers' and 2002's CHAR.ESF) is 68, four tree
/// bodies, the training dummies' among them, whose hands are skinned to nodes
/// 64 and 65. A vertex on a node past the palette was drawn at the model's
/// origin (the shader skips that node but keeps its weight), a thin wedge
/// from the hand down to the feet (`tests/skin_palette.rs`).
pub const MAX_BONES: usize = 72;

/// The GS's level of a texel (`VIEESurfCache::Set`'s TEX1: LCM 0, L 0,
/// MMIN 5, MXL the levels kept less one): LOD = log2(1/|Q|) + K, where 1/Q
/// is the vertex's w, its depth before the camera in world units
/// (`VIRaster::Frustum`'s projection puts z in w, and clip-to-screen keeps
/// it), blended between the two levels round it; at 0 or under, the base
/// magnified. K is `(char)(int)(lodBias * -127.0f)` in sixteenths of a
/// level: the game's default bias 0.8 is -101/16, the base out to about 80
/// units, and a bias past 1.008 wraps round to a positive K, as the char
/// does. (The products of the disc's biases are nowhere near a whole number,
/// so the host's multiply truncates as the EE's does.)
pub fn gs_lod_k(lod_bias: f32) -> f32 {
    ((lod_bias * -127.0) as i32 as i8) as f32 / 16.0
}

/// The bias a layer the game makes in code starts with (`VIMaterial`'s
/// layers: `m_lodBias = 0.8f`): the effect volumes', particles', strips'
/// and the selection rings' materials.
pub const DEFAULT_LOD_BIAS: f32 = 0.8;

/// A K that keeps every texel on the base level (the options' Mipmaps off).
pub const BASE_LEVEL_K: f32 = -16.0;

/// The colour go-eqoa-server sends for a slot dyed White
/// (`database.WhiteDyeWire`, 0xFFFFFEFF; the user, 2026-11-08: "increase the
/// whiteness of the white dye option", "only the people selecting white").
/// A colour multiplies its texture, so white (an undyed slot's tint 0) leaves
/// the armour's own browns and greys as they are: a layer of this colour is
/// drawn bleached instead (`LayerUniform::emissive`'s w, shader.wgsl's
/// `tinted`), and every other colour as ever. A renderer that does not know
/// it draws it as white: a blue of 254 for 255.
pub const WHITE_DYE: [u8; 4] = [0xFF, 0xFF, 0xFE, 0xFF];

/// Whether the textures' mip levels are sampled (Options > Extended > Video
/// > Mipmaps; on, the game's).
static MIPMAPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_mipmaps(on: bool) {
    MIPMAPS.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn mipmaps() -> bool {
    MIPMAPS.load(std::sync::atomic::Ordering::Relaxed)
}

/// Texture Filtering (Options > Extended > Graphics > Video; the client's
/// own): how many samples a texel of a surface seen at a slant takes along
/// the slant, 1 (Off: the GS's one, the game's picture) to 16, while the mip
/// levels are on (shader.wgsl's `gs_texel`).
static ANISOTROPY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// Texture Filtering's steps: Off, then 2x to 16x.
pub const ANISOTROPY_STEPS: [u8; 5] = [1, 2, 4, 8, 16];

pub fn set_anisotropy(n: u8) {
    ANISOTROPY.store(n.clamp(1, 16), std::sync::atomic::Ordering::Relaxed);
}

pub fn anisotropy() -> u8 {
    ANISOTROPY.load(std::sync::atomic::Ordering::Relaxed)
}

/// The frame's `eye.w` (shader.wgsl's `gs_texel`): 0 with the mip levels
/// off (the base always), 1 the GS's level, more Texture Filtering's samples.
pub fn texel_mode() -> f32 {
    if mipmaps() { anisotropy().max(1) as f32 } else { 0.0 }
}

/// HDR Lighting (Options > Extended > Graphics > Lighting; the client's
/// own): with Dynamic Lighting, its lights may light a surface past full,
/// what is past full brightening its colour softly toward white instead of
/// being cut off (lit.wgsl's `lit_range`, shader.wgsl's `hdr_add`); a
/// surface lit to full at most is drawn as without. Off, the PS2's light,
/// full at most.
static HDR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_hdr(on: bool) {
    HDR.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn hdr() -> bool {
    HDR.load(std::sync::atomic::Ordering::Relaxed)
}

/// How near the plane a model's world box must come (under it, over it) and
/// how far from the eye it may stand to be mirrored (`draw_mirror`).
const MIRROR_UNDER: f32 = 3.0;
const MIRROR_OVER: f32 = 10.0;
const MIRROR_REACH: f32 = 80.0;

/// K for a pass the game makes in code (`DEFAULT_LOD_BIAS`), or the base
/// level's with the mip levels off.
pub fn effects_lod_k() -> f32 {
    if mipmaps() { gs_lod_k(DEFAULT_LOD_BIAS) } else { BASE_LEVEL_K }
}

/// What stands in for the game's own textures (the options' Texture Packs:
/// `eqoa`'s `texpack`), asked about every surface a library's texture is
/// made from (`LibraryTextures`) while one is set (`set_pack`). With none
/// set, every texture is the surface's own, as ever.
pub trait Pack: Send + Sync {
    /// The levels to draw in place of the surface `s` (its record's bytes
    /// `c.data`, off the disc of `era`), the base first; `None` for its own.
    fn levels(&self, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<Vec<esf::Image>>;
    /// Whether `levels` has a stand-in for the surface `key` names (a
    /// library's `texture_key`), so that its texture is cached apart from
    /// the surface's own.
    fn replaces(&self, key: u64, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> bool;
    /// What tells this pack's stand-ins apart from an earlier pack's: a
    /// replaced texture's key carries it (`LibraryTextures::key`).
    fn generation(&self) -> u64;
    /// A stand-in still being read for the surface (on the pack's own
    /// thread): its size and level count, `(w, h, n)`, as `levels` will
    /// give them, its read asked for under the texture key `key`
    /// (`take_ready` hands its levels back under it); `None` when the pack
    /// has none for the surface, or has its levels already (`levels`).
    /// A ready replacement with more than `upload_room` bytes also uses the
    /// placeholder path, so its upload can be paced across frames.
    fn request(&self, _key: u64, _c: &esf::Container, _s: &esf::Surface, _era: esf::Era, _upload_room: u64) -> Option<(u32, u32, u32)> {
        None
    }
    /// The stand-ins read since the last call, by the key each was asked
    /// for under (`request`).
    fn take_ready(&self) -> standin::Ready {
        Vec::new()
    }
    /// Request a replacement for a model that can keep binding its native
    /// texture until the replacement is fully uploaded.
    fn request_model(&self, _key: u64, _c: &esf::Container, _s: &esf::Surface, _era: esf::Era) -> bool {
        false
    }
    fn take_model(&self) -> Option<(u64, Option<std::sync::Arc<packed::Packed>>)> {
        None
    }
    /// The size and level count of the stand-in for the surface, as `levels`
    /// would give it, where it can be asked for in parts (`request_part`);
    /// `None` where there is none or the pack makes them as they are asked.
    fn part_size(&self, _c: &esf::Container, _s: &esf::Surface, _era: esf::Era) -> Option<(u32, u32, u32)> {
        None
    }
    /// The stand-in without its first `skip` levels asked for under `key`,
    /// handed back as `request_model`'s are (`detail`).
    fn request_part(&self, _key: u64, _c: &esf::Container, _s: &esf::Surface, _era: esf::Era, _skip: u32) -> bool {
        false
    }
    /// `request_part` of the stand-in with every level of it through
    /// `recipe` first (a dye's, a tint's), off the frame.
    fn request_recoloured(&self, _key: u64, _c: &esf::Container, _s: &esf::Surface, _era: esf::Era, _skip: u32, _recipe: detail::Recipe) -> bool {
        false
    }
    /// The stand-in for the surface already in the pack's memory in a
    /// compressed form (`packed`), its levels as `levels` would give them:
    /// made a texture of that form where the device has it, never decoded.
    /// `None` when there is none, or it is RGBA (`levels` then).
    fn packed(&self, _c: &esf::Container, _s: &esf::Surface, _era: esf::Era) -> Option<std::sync::Arc<packed::Packed>> {
        None
    }
}

static PACK: std::sync::RwLock<Option<std::sync::Arc<dyn Pack>>> = std::sync::RwLock::new(None);

/// Sets what stands in for the game's textures, or with `None` nothing.
/// What is drawn changes as each texture is next made: the textures made
/// already stay until their models are made again (`eqoa`'s
/// `Play::art_changed` makes them again).
pub fn set_pack(p: Option<std::sync::Arc<dyn Pack>>) {
    *PACK.write().unwrap_or_else(|e| e.into_inner()) = p;
}

/// The pack set, if any.
pub fn pack() -> Option<std::sync::Arc<dyn Pack>> {
    PACK.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// How much graphics memory a texture pack's stand-ins may take, and the
/// largest side one is drawn at (Hoofbite's crashes of 2026-11-17, an Iris
/// Xe out of memory in Freeport, the owner: "texture packs are needing
/// cacheing"): every texture a renderer makes is kept for the run, and a
/// pack's are many times a surface's (a 2048 x 2048 one with its levels is
/// 22 MB, the surface it stands for 0.09). A larger stand-in is drawn halved
/// until it fits (its file's levels past it, `eqoa`'s `texpack`); past the
/// budget the least recently drawn are let go, and where what is drawn
/// fills it a new one is made smaller (`packmem`). Set by the adapter
/// (`set_pack_limits`): a graphics chip sharing the system's memory (an
/// integrated one, a page's) gets the small ones. Each time the device runs
/// out of memory the budget halves (`out_of_memory`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackLimits {
    pub budget: u64,
    pub max_side: u32,
}

impl PackLimits {
    /// The limits for a device of this type: a discrete card's 1 GB and
    /// 2048, anything else's (integrated, virtual, software, a page's)
    /// 256 MB and 1024. `EQOA_PACK_BUDGET_MB` and `EQOA_PACK_MAX_SIDE` set
    /// either.
    pub fn for_device(kind: wgpu::DeviceType) -> PackLimits {
        PackLimits::for_adapter(kind, None)
    }

    /// `for_device`, with the card's own memory where its driver says it
    /// (`device_memory`: Vulkan's largest device-local heap): a discrete
    /// card's budget a third of it, from 1 GB to 4 GB (a 4 GB card 1.3 GB,
    /// an 8 GB one 2.7 GB, 12 GB and more 4 GB). An integrated chip's memory
    /// is the system's, so it keeps 256 MB whatever it says.
    pub fn for_adapter(kind: wgpu::DeviceType, memory: Option<u64>) -> PackLimits {
        let discrete = kind == wgpu::DeviceType::DiscreteGpu && cfg!(not(target_arch = "wasm32"));
        let mut l = if discrete { PackLimits { budget: 1 << 30, max_side: 2048 } } else { PackLimits { budget: 256 << 20, max_side: 1024 } };
        if discrete && let Some(m) = memory {
            l.budget = (m / 3).clamp(1 << 30, 4 << 30);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(mb) = std::env::var("EQOA_PACK_BUDGET_MB").ok().and_then(|v| v.parse::<u64>().ok()) {
                l.budget = mb << 20;
            }
            if let Some(n) = std::env::var("EQOA_PACK_MAX_SIDE").ok().and_then(|v| v.parse::<u32>().ok()).filter(|&n| n >= 1) {
                l.max_side = n;
            }
        }
        l
    }
}

/// The card's own memory where its driver says it: on Vulkan the largest
/// heap local to the device (its VRAM on a discrete card); `None` on any
/// other backend, or where it cannot be asked.
pub fn device_memory(device: &wgpu::Device) -> Option<u64> {
    #[cfg(all(not(target_arch = "wasm32"), not(target_vendor = "apple")))]
    {
        // SAFETY: the device's own Vulkan handles, only read from (a
        // physical device's memory properties), nothing made or destroyed
        let hal = unsafe { device.as_hal::<wgpu::hal::api::Vulkan>() }?;
        let instance = hal.shared_instance().raw_instance();
        let props = unsafe { instance.get_physical_device_memory_properties(hal.raw_physical_device()) };
        // VK_MEMORY_HEAP_DEVICE_LOCAL_BIT
        props.memory_heaps[..props.memory_heap_count as usize].iter().filter(|h| h.flags.as_raw() & 1 != 0).map(|h| h.size).max()
    }
    #[cfg(any(target_arch = "wasm32", target_vendor = "apple"))]
    {
        let _ = device;
        None
    }
}

/// The adapter a page's device was made on, as `set_adapter_info` was told
/// it (the page's `adapter.get_info()`, taken before the device is asked
/// for).
static ADAPTER_INFO: std::sync::Mutex<Option<wgpu::AdapterInfo>> = std::sync::Mutex::new(None);

/// Keeps `info` (the adapter's own `get_info()`) as the one `device_info`
/// answers with. The page sets it at every adapter it takes, a lost
/// device's new one included.
pub fn set_adapter_info(info: wgpu::AdapterInfo) {
    *ADAPTER_INFO.lock().unwrap_or_else(|e| e.into_inner()) = Some(info);
}

/// What adapter `device` is on, in place of `device.adapter_info()`, which
/// on WebGPU reads `GPUDevice.adapterInfo`: Chrome and Edge have it only
/// from 132, and on 131 it is undefined and its `description` a TypeError
/// that stopped the client as the renderer was made (Heirloom crash report
/// 3125, Edge 131). The adapter's own `info`, which 131 has, is kept by
/// `set_adapter_info` and answered from; with none kept (natively, the
/// tests) the device is asked.
pub fn device_info(device: &wgpu::Device) -> wgpu::AdapterInfo {
    kept_or(ADAPTER_INFO.lock().unwrap_or_else(|e| e.into_inner()).clone(), || device.adapter_info())
}

/// Whether `info` names a PC's built-in card, not a tile-based one: its time
/// is the frame's, where a card of its own waits for the processor.
pub(crate) fn built_in(info: &wgpu::AdapterInfo) -> bool {
    !cfg!(any(target_arch = "wasm32", target_os = "android")) && info.device_type == wgpu::DeviceType::IntegratedGpu && matches!(info.backend, wgpu::Backend::Vulkan | wgpu::Backend::Dx12)
}

/// `kept`, else what `ask` says (`ask` not called when one is kept).
fn kept_or(kept: Option<wgpu::AdapterInfo>, ask: impl FnOnce() -> wgpu::AdapterInfo) -> wgpu::AdapterInfo {
    kept.unwrap_or_else(ask)
}

static PACK_LIMITS: std::sync::Mutex<PackLimits> = std::sync::Mutex::new(PackLimits { budget: 256 << 20, max_side: 1024 });
/// How many times the device has run out of memory this run.
static OUT_OF_MEMORY: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// How long a refusal stands for those that come after it (`Renderer::ran_out`).
const SHORT: std::time::Duration = std::time::Duration::from_secs(3);
/// The options' Texture Pack Memory in MB (`set_pack_memory`): 0 for Auto,
/// the device's (`PackLimits::for_adapter`).
static PACK_MEMORY_MB: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Sets the pack limits for the device `Renderer::new` is made on.
pub fn set_pack_limits(l: PackLimits) {
    *PACK_LIMITS.lock().unwrap_or_else(|e| e.into_inner()) = l;
}

/// The options' Texture Pack Memory: the pack's budget `mb` MB (held within
/// the card's room, `pack_room`), or with 0 (Auto) the device's. From the
/// next stand-in made.
pub fn set_pack_memory(mb: u64) {
    PACK_MEMORY_MB.store(mb, std::sync::atomic::Ordering::Relaxed);
}

/// Held by the tests that set the pack's process-wide limits
/// (`set_pack_limits`, `set_pack_memory`) and by those whose uploads depend
/// on its budget, so that one never shrinks the other's budget mid-test (a
/// 2048 stand-in made at 256 under another test's budget of two small ones).
#[cfg(test)]
pub(crate) static PACK_GLOBALS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// How many game windows share the graphics card (`set_pack_sharers`).
static PACK_SHARERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The game windows open on this computer, this one with them (`eqoa`'s
/// `multibox`: each a program of its own, whose textures no other can draw
/// with): Auto's budget is the device's split between them, so four windows
/// do not each take a third of the card (the owner's of 2026-11-18, "if
/// multiple vanilla clients open they should share the same texture cache
/// so not duplicating vram"). A budget the options set is each window's,
/// held within the card's room split between them (`pack_room`).
pub fn set_pack_sharers(n: u64) {
    PACK_SHARERS.store(n.max(1), std::sync::atomic::Ordering::Relaxed);
}

/// How many game windows share the card now (`set_pack_sharers`).
pub fn pack_sharers() -> u64 {
    PACK_SHARERS.load(std::sync::atomic::Ordering::Relaxed)
}

/// A discrete card's own memory where its driver says it (`device_memory`);
/// 0 where it does not, or the device is not a discrete card (an integrated
/// chip's memory is the system's). A budget the options set is held within
/// it (`pack_room`).
static PACK_CARD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Keeps the card's memory for `pack_room` (`Renderer::new`, beside
/// `set_pack_limits`): `memory` on a discrete card, else none.
pub fn set_pack_card(kind: wgpu::DeviceType, memory: Option<u64>) {
    let discrete = kind == wgpu::DeviceType::DiscreteGpu && cfg!(not(target_arch = "wasm32"));
    PACK_CARD.store(if discrete { memory.unwrap_or(0) } else { 0 }, std::sync::atomic::Ordering::Relaxed);
}

/// The most a Texture Pack Memory set by hand takes on a card of `card`
/// bytes (its 8 GB, a player's ask of 2026-12-09; the owner: "make sure to
/// flag it that its gpu intensive / memory intensive"): the card's memory
/// less a quarter of it, 2 GB at least, for the game's own drawing (its
/// frames, shadows and own textures), split between the `windows` open; 128
/// MB at least, and never less than Auto gives there (`limits`: a 2 GB card's
/// Auto is 1 GB). An 8 GB card holds 8 GB to 6; 12 GB and more give it whole.
pub fn pack_room(card: u64, windows: u64) -> u64 {
    (card.saturating_sub((card / 4).max(2 << 30)) / windows.clamp(1, 16)).max(128 << 20)
}

/// The limits now: the options' budget (held within the card's room,
/// `pack_room`) or the device's (split between the windows open,
/// `set_pack_sharers`), halved for each time the memory ran out.
pub fn pack_limits() -> PackLimits {
    use std::sync::atomic::Ordering::Relaxed;
    let l = *PACK_LIMITS.lock().unwrap_or_else(|e| e.into_inner());
    limits(l, PACK_MEMORY_MB.load(Relaxed), PACK_CARD.load(Relaxed), PACK_SHARERS.load(Relaxed), OUT_OF_MEMORY.load(Relaxed))
}

/// `pack_limits` from what it reads: the device's limits `l`, the options'
/// budget `set_mb` (0 Auto), the card's memory `card` (0 unknown), the
/// windows open and the times the memory ran out.
fn limits(l: PackLimits, set_mb: u64, card: u64, windows: u64, out_of_memory: u32) -> PackLimits {
    let auto = (l.budget / windows.clamp(1, 16)).max(128 << 20).min(l.budget);
    let budget = match set_mb {
        0 => auto,
        mb if card == 0 => mb << 20,
        mb => (mb << 20).min(pack_room(card, windows).max(auto)),
    };
    PackLimits { budget: budget >> out_of_memory.min(16), max_side: l.max_side }
}

/// The main renderer's pack memory as it last was (`Renderer::publish_pack_memory`),
/// for the Textures page.
static PACK_MEMORY: std::sync::Mutex<packmem::PackMemory> = std::sync::Mutex::new(packmem::PackMemory { used: 0, budget: 0, textures: 0, reduced: 0, evicted: 0 });

/// What a texture pack's stand-ins take now, as the game's renderer last
/// said (`Renderer::publish_pack_memory`).
pub fn pack_memory() -> packmem::PackMemory {
    *PACK_MEMORY.lock().unwrap_or_else(|e| e.into_inner())
}

/// The device ran out of memory (a texture refused, or `eqoa`'s `gpulost`
/// told of it): the pack's budget halves from now on, this device and the
/// next. How many times so far.
pub fn out_of_memory() -> u32 {
    OUT_OF_MEMORY.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1
}

/// How many levels a texture's base is past the size its surface gives
/// (`TextureSource::native_size`): log2 of the larger ratio of their sides,
/// 0 for the surface's own size. A texture twice its surface's size each way
/// is sampled a level farther on at every depth (`fs_main`'s level plus it),
/// so a pack's larger texture keeps the game's texel density at a distance
/// and adds detail only near, where the game magnifies its base.
pub fn level_shift(base: (u32, u32), native: Option<(u32, u32)>) -> f32 {
    match native {
        Some((w, h)) if w > 0 && h > 0 && base.0 > 0 && base.1 > 0 => {
            let r = (base.0 as f32 / w as f32).max(base.1 as f32 / h as f32);
            if r == 1.0 { 0.0 } else { r.log2() }
        }
        _ => 0.0,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    normal: [f32; 3],
    color: [f32; 4],
    /// Skinning: four palette indices (255 unused) and their weights.
    bones: [u8; 4],
    weights: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    /// `View::view_proj` with the camera moved to the origin: the shader
    /// projects positions relative to `eye`.
    view_proj: [[f32; 4]; 4],
    /// The camera, and w = 1 when the textures' mip levels are sampled
    /// (`mipmaps`).
    eye: [f32; 4],
    sun_dir: [f32; 4],
    /// rgb, and w = the time in seconds (for UV scrolling).
    sun: [f32; 4],
    ambient: [f32; 4],
    /// rgb, and w = 1 when fog is on.
    fog_color: [f32; 4],
    /// near, far.
    fog: [f32; 4],
    /// The point light: position and range (0: none), and its colour.
    point: [f32; 4],
    point_color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct LayerUniform {
    tint: [f32; 4],
    /// x: 1 textured, y: 1 blended (no alpha test).
    flags: [f32; 4],
    /// (m0, m1, m3, m4) and (m6, m7, rate u, rate v): u' = u·m0 + v·m3 + m6 +
    /// scroll, v' = u·m1 + v·m4 + m7 + scroll.
    uv0: [f32; 4],
    uv1: [f32; 4],
    /// The material's emissive colour, which the light adds to the ambient
    /// (`VIRaster::UploadPerMaterial`); w (its alpha, which nothing reads):
    /// 1 for a layer dyed White (`WHITE_DYE`), drawn bleached.
    emissive: [f32; 4],
}

/// One layer's pass over a batch.
struct Pass {
    blend: usize,
    bg: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    base: LayerUniform,
    /// the DictID bound, and the sampler (0 repeat, 1 clamp, 2 mirror)
    texture: i32,
    sampler: usize,
    /// The UV mapping the pass was made with (`uv0`, `uv1` and the sampler),
    /// which another pass of the batch can be given (`set_layer`).
    made: UvMapping,
    /// The texture's level shift (`level_shift`), in `base`'s K.
    shift: f32,
    /// The least alpha of its texture's texels, every level (255 for none):
    /// Sun Shadows draw a layer whose alpha test can let nothing through as
    /// depth alone (`Pass::solid`).
    alpha_min: u8,
    upgrade: Option<modeltex::Upgrade>,
}

impl Pass {
    /// Whether no texel of the layer fails the alpha test (`solid`).
    fn solid(&self) -> bool {
        solid(self.upgrade.as_ref().and_then(|u| u.get()).map_or(self.alpha_min, |b| b.alpha), self.base.tint[3])
    }

    fn bind_group(&self) -> wgpu::BindGroup {
        self.upgrade.as_ref().and_then(|u| u.get()).map_or_else(|| self.bg.clone(), |b| b.bg.clone())
    }

    fn bound_uniform(&self) -> LayerUniform {
        let mut uniform = self.base;
        if let Some(binding) = self.upgrade.as_ref().and_then(|u| u.get()) {
            uniform.flags[2] += binding.shift - self.shift;
        }
        uniform
    }

    fn stamp_replacement(&self, frame: u64) {
        if let Some(b) = self.upgrade.as_ref().and_then(|u| u.get())
            && let Some(hold) = b.hold.as_ref()
        {
            hold.store(frame, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// Whether a layer whose texture's least alpha is `alpha_min` and whose
/// colour's alpha is `tint_a` lets every texel through fs_main's alpha test
/// (texel × tint ≥ 0.5 at every level and every filtered place between):
/// Sun Shadows draw it as depth alone, with no fragment to run.
pub(crate) fn solid(alpha_min: u8, tint_a: f32) -> bool {
    alpha_min as f32 / 255.0 * tint_a >= 0.5
}

fn min_alpha(levels: &[esf::Image]) -> u8 {
    levels.iter().flat_map(|l| l.rgba.chunks_exact(4).map(|p| p[3])).min().unwrap_or(255)
}

/// A layer's UV mapping: the transform and scroll (`LayerUniform::uv0`,
/// `uv1`) and its wrap's sampler.
type UvMapping = ([f32; 4], [f32; 4], usize);

/// A layer `VIMaterial::SetNumLayers` made: an identity transform, no scroll,
/// wrapping.
const FRESH_UV: UvMapping = ([1.0, 0.0, 0.0, 1.0], [0.0; 4], 0);

/// One model on the GPU, drawn once per instance (a model matrix each).
pub struct GpuModel {
    vertices: wgpu::Buffer,
    /// The skin palette and its bind group; for an unskinned model, all
    /// identity and never written.
    palette: wgpu::Buffer,
    palette_bg: wgpu::BindGroup,
    pub skinned: bool,
    instances: wgpu::Buffer,
    /// Each instance's static light, rgb added and alpha scaling the sun
    /// term; (0, 0, 0, 1), none, unless set.
    statics: wgpu::Buffer,
    instance_count: u32,
    /// Each batch's indices and their count, its layer passes and its LOD
    /// level (`esf::Batch::lod`).
    batches: Vec<(wgpu::Buffer, u32, Vec<Pass>, Option<u8>)>,
    /// Every batch's indices in one buffer, those of a level together, and
    /// where each batch's are in it: one index buffer to set for a body, and
    /// its solid batches drawn into a shadow map at once (`cast_draws`). None
    /// for one batch, or for ground and flora layers.
    joined: Option<(wgpu::Buffer, Vec<std::ops::Range<u32>>)>,
    /// Bounds of the model itself, before any instance transform.
    pub bounds: (Vec3, Vec3),
    /// Part of the sky: drawn first, through `View::sky_view_proj`, with no
    /// depth test or write and its layers in order (`VIAtmosphere::RenderSky`;
    /// `SetResources` turns Z off on the sky's materials).
    pub sky: bool,
    /// Skipped by `draw` when false.
    pub visible: bool,
    /// How many of each batch's layer passes are drawn (`VIMaterial`'s
    /// layer count, which the sky's fade changes).
    pub passes_used: usize,
    /// The LOD level drawn of a skinned LOD body (`VILODSprite::Raster` draws
    /// one): batches of any other level are skipped, and with `None` every
    /// level is. Level 0, the near mesh, unless set.
    pub level: Option<u8>,
    /// The levels' distances (`esf::Model::lod_dists`), for whoever sets
    /// `level`; empty for a model with no levels.
    pub lod_dists: Vec<f32>,
    /// Its instances' vertex colours are a zone's baked lighting (colour
    /// buffers): Dynamic Lighting adds no fixed light on it (`lit`).
    pub baked: bool,
    /// Part of the ground itself (`upload_ground`): its blended layers go under
    /// the haze of the water the eye is in (`undersea`), not over it.
    pub ground: bool,
    /// Casts into Sun Shadows' and Light Shadows' maps while it is drawn
    /// (`sunshadow`, `lightshadow`); true unless cleared: `eqoa` clears it on
    /// a Wisp's body and everything it wears and holds (`wisp`), whose shadow
    /// would give away the human under its armour.
    pub casts: bool,
    /// The world box its instances cover as last set (`set_instances`), for
    /// Sun Shadows' casters (`sunshadow::world_box`).
    world: std::cell::Cell<Option<(Vec3, Vec3)>>,
    /// The same without a skinned model's room to move: the box its own
    /// bounds make at its instances, which Light Shadows ask whether it holds
    /// a light (`lightshadow`).
    core: std::cell::Cell<Option<(Vec3, Vec3)>>,
    /// A glowing creature's aura shell (`shell`, `Renderer::set_shell`),
    /// drawn after its blended layers; none for every other model.
    pub shell: Option<shell::Shell>,
    /// Its armour trims' auras (`trimglow`, `Renderer::set_trims`), drawn
    /// after its blended layers; none for every other model.
    pub trim: Option<trimglow::Trim>,
    /// The pack's stand-ins it is drawn with, kept while it is and stamped
    /// at each draw (`packmem`): never let go under it.
    holds: Vec<packmem::Hold>,
    /// On a device that traces rays: its instances as last set, and its
    /// bottom level once Ray Tracing has traced it (`rt`).
    mats: std::cell::RefCell<Vec<[[f32; 4]; 4]>>,
    rt: std::cell::RefCell<Option<rt::ModelRt>>,
    /// On a device that traces rays: each batch's alpha test where its
    /// opaque layers are all tested (`rt::Cut`; a character's hair cards).
    cut: Vec<Option<rt::Cut>>,
    /// On a device that traces rays: each batch's colour and glow for the
    /// look test's bounces (`rt::Surface`).
    look: Vec<rt::Surface>,
    /// Some vertex carries a bone's weight: the palette moves it (vs_main
    /// skins by the weights whatever `skinned` says; a walking body built
    /// unflagged was traced in its bind pose), so Ray Tracing poses it.
    weighted: bool,
    /// Set once `destroy` has destroyed its buffers: its writes still held
    /// (`Renderer::hold_writes`) are let go.
    gone: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// A skinned model's pose as last set (`set_palette`, `set_instances`),
    /// for the box its vertices can reach in it (`posed_box`); none for every
    /// other model.
    pose: Option<std::cell::RefCell<Pose>>,
    /// Its draws kept as bundles while they stay the same (`bundles`).
    kept: std::cell::RefCell<Vec<bundles::Kept>>,
}

/// Where a skinned model's vertices can be as its palette places them: each
/// bone that weighs a vertex, the box of those vertices in the model's own
/// space (its middle and half size); the box of those no bone weighs (drawn
/// where they are); and whether some vertex weighs a bone past the palette
/// (`vs_main` leaves that share out, so its blend is pulled toward the
/// model's origin, which the box then holds). A vertex is its bones' places
/// blended by weights that add up to one (or less, toward the origin): inside
/// the box round its bones' boxes as each bone places its own. With the
/// palette as `vs_main` reads it (every matrix as last written: `set_palette`
/// writes the first `n`), and the instances. Sun Shadows' cascades, Light
/// Shadows' faces and the world's passes leave a model out where this box is
/// not in them, as well as where its own box is not.
pub(crate) struct Pose {
    bones: Vec<(usize, Vec3, Vec3)>,
    rest: Option<(Vec3, Vec3)>,
    origin: bool,
    palette: Vec<Mat4>,
    instances: Vec<[[f32; 4]; 4]>,
    /// the world box, once found for this pose (`posed_box`)
    found: Option<Option<(Vec3, Vec3)>>,
}

impl Pose {
    fn of(verts: &[Vertex], instances: &[[[f32; 4]; 4]]) -> Pose {
        let mut boxes: Vec<Option<(Vec3, Vec3)>> = vec![None; MAX_BONES];
        let (mut rest, mut origin) = (None, false);
        let grow = |b: &mut Option<(Vec3, Vec3)>, p: Vec3| *b = Some(b.map_or((p, p), |(lo, hi)| (lo.min(p), hi.max(p))));
        for v in verts {
            let p = Vec3::from(v.pos);
            if v.weights.iter().all(|&w| w == 0) {
                grow(&mut rest, p);
                continue;
            }
            for k in 0..4 {
                if v.weights[k] == 0 {
                    continue;
                }
                match boxes.get_mut(v.bones[k] as usize) {
                    Some(b) => grow(b, p),
                    None => origin = true,
                }
            }
        }
        let bones = boxes.into_iter().enumerate().filter_map(|(b, x)| x.map(|(lo, hi)| (b, (lo + hi) * 0.5, (hi - lo) * 0.5))).collect();
        Pose { bones, rest, origin, palette: vec![Mat4::IDENTITY; MAX_BONES], instances: instances.to_vec(), found: None }
    }

    /// The box in the world its vertices can reach, a little wider (a
    /// chunk's `CHUNK_PAD`: the GPU places them about the eye, the box is in
    /// the world).
    fn world(&mut self) -> Option<(Vec3, Vec3)> {
        if let Some(f) = self.found {
            return f;
        }
        let mut own: Option<(Vec3, Vec3)> = self.rest;
        let mut take = |lo: Vec3, hi: Vec3| own = Some(own.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
        for &(b, c, e) in &self.bones {
            let m = self.palette[b];
            let c = m.transform_point3(c);
            let e = m.x_axis.truncate().abs() * e.x + m.y_axis.truncate().abs() * e.y + m.z_axis.truncate().abs() * e.z;
            take(c - e, c + e);
        }
        if self.origin {
            take(Vec3::ZERO, Vec3::ZERO);
        }
        let pad = Vec3::splat(CHUNK_PAD);
        let f = own.and_then(|b| sunshadow::world_box(b, false, &self.instances)).map(|(lo, hi)| (lo - pad, hi + pad));
        self.found = Some(f);
        f
    }

    /// Where the world segment from `a` to `b` first meets the body as this
    /// pose draws it (`GpuModel::ray_hit`): each bone's box placed by its
    /// matrix and the first instance (the box of those no bone weighs by the
    /// instance alone), every box grown by `pad` world units. The share of
    /// the way from `a` to `b`, or none where it meets none.
    fn ray_hit(&self, a: Vec3, b: Vec3, pad: f32) -> Option<f32> {
        let inst = Mat4::from_cols_array_2d(self.instances.first()?);
        let mut best: Option<f32> = None;
        let mut test = |m: Mat4, c: Vec3, e: Vec3| {
            // the pad in the box's own units: over the matrix's least scale
            let s = m.x_axis.truncate().length().min(m.y_axis.truncate().length()).min(m.z_axis.truncate().length());
            let det = m.determinant();
            if !(s > 1e-6) || !det.is_finite() || det.abs() < 1e-12 {
                return;
            }
            let inv = m.inverse();
            let e = e + Vec3::splat(pad / s);
            if let Some(t) = segment_meets_box(inv.transform_point3(a), inv.transform_point3(b), c - e, c + e) {
                best = Some(best.map_or(t, |x: f32| x.min(t)));
            }
        };
        for &(bone, c, e) in &self.bones {
            test(inst * self.palette[bone], c, e);
        }
        if let Some((lo, hi)) = self.rest {
            test(inst, (lo + hi) * 0.5, (hi - lo) * 0.5);
        }
        best
    }
}

/// Where the segment from `a` to `b` first meets box `lo`..`hi` (a slab
/// test): the share of the way, 0 when `a` is inside it.
fn segment_meets_box(a: Vec3, b: Vec3, lo: Vec3, hi: Vec3) -> Option<f32> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..3 {
        if d[k].abs() < 1e-12 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (mut u, mut v) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
        if u > v {
            std::mem::swap(&mut u, &mut v);
        }
        t0 = t0.max(u);
        t1 = t1.min(v);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

impl Pose {
    #[cfg(test)]
    fn set_palette_for_test(&mut self, palette: &[Mat4]) {
        self.palette[..palette.len()].copy_from_slice(palette);
        self.found = None;
    }
}

impl GpuModel {
    /// The box its vertices can reach in the world in its pose as last set
    /// (`Pose`), a skinned model's; `None` for every other (or no vertex).
    /// Only ever a narrower test beside `world`'s: a model left out where it
    /// is not in it draws nothing there.
    pub(crate) fn posed_box(&self) -> Option<(Vec3, Vec3)> {
        self.pose.as_ref().and_then(|p| p.borrow_mut().world())
    }

    /// Where the world segment from `a` to `b` (a mouse click's ray) first
    /// meets this skinned model as its pose as last set draws it, each
    /// bone's share of the body a box `pad` wider (`Pose::ray_hit`): the
    /// share of the way from `a`, or none where it misses the body. None for
    /// a model with no pose (not skinned).
    pub fn ray_hit(&self, a: [f32; 3], b: [f32; 3], pad: f32) -> Option<f32> {
        self.pose.as_ref().and_then(|p| p.borrow().ray_hit(Vec3::from(a), Vec3::from(b), pad))
    }

    /// Destroys the model's buffers (its vertices, palette, instances,
    /// static lights, and each batch's indices and layers' uniforms), for a
    /// model let go once the work drawing it is submitted (the map's tiles,
    /// `forget_textures`): their memory is the GPU's again when that work is
    /// done. Dropped alone, a model's buffers wait for the page's garbage
    /// collector in a browser (wgpu's WebGPU backend destroys nothing on a
    /// drop), tens of thousands of them a minute while the map is drawn.
    /// Never for a model still to be drawn: a destroyed buffer in a
    /// submission is a validation error.
    pub fn destroy(&self) {
        self.gone.store(true, std::sync::atomic::Ordering::Relaxed);
        for b in self.buffers() {
            b.destroy();
        }
    }

    /// How many batches (each with its layer passes) the model has.
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }

    /// Its own buffers (`destroy`'s).
    fn buffers(&self) -> impl Iterator<Item = &wgpu::Buffer> {
        [&self.vertices, &self.palette, &self.instances, &self.statics]
            .into_iter()
            .chain(self.batches.iter().flat_map(|(indices, _, passes, _)| std::iter::once(indices).chain(passes.iter().map(|p| &p.uniform))))
            .chain(self.joined.as_ref().map(|(b, _)| b))
    }

    /// The draws that put the model into a shadow map: its indices, which of
    /// them, the layer whose alpha is tested and whether it is solid (then
    /// drawn as depth alone, no layer read: any bound will do). The batches
    /// of its level whose first layer is opaque, each by its opaque layers;
    /// but a batch's solid ones once (each writes the same depth), and
    /// neighbours in `joined` such in one draw. `tested`:
    /// every layer apart, none taken as solid (its fragments are cut).
    fn cast_draws(&self, tested: bool) -> Vec<(&wgpu::Buffer, std::ops::Range<u32>, &Pass, bool)> {
        let mut out: Vec<(&wgpu::Buffer, std::ops::Range<u32>, &Pass, bool)> = Vec::new();
        let mut runs: Vec<(std::ops::Range<u32>, &Pass)> = Vec::new();
        for (i, (indices, count, passes, lod)) in self.batches.iter().enumerate() {
            if !passes.first().is_some_and(|p| p.blend == 0) || !level_drawn(*lod, self.level) {
                continue;
            }
            let opaque = || passes.iter().take(self.passes_used).filter(|p| p.blend == 0);
            match (self.joined.as_ref().filter(|_| !tested), opaque().find(|p| p.solid())) {
                (Some((_, at)), Some(p)) => {
                    runs.push((at[i].clone(), p));
                    out.extend(opaque().filter(|p| !p.solid()).map(|p| (indices, 0..*count, p, false)));
                }
                _ => out.extend(opaque().map(|p| (indices, 0..*count, p, p.solid() && !tested))),
            }
        }
        if let Some((all, _)) = &self.joined {
            runs.sort_unstable_by_key(|r| r.0.start);
            let first = out.len();
            for (r, p) in runs {
                match out[first..].last_mut() {
                    Some(last) if last.1.end == r.start => last.1.end = r.end,
                    _ => out.push((all, r, p, true)),
                }
            }
        }
        out
    }
}

/// A page's WebGPU frees nothing on a drop (`dropped`).
impl Drop for GpuModel {
    fn drop(&mut self) {
        dropped::keep(self.buffers());
    }
}

/// Models uploaded together (`Renderer::upload_group`), a streamed zone's:
/// one vertex, index, instance and static-light buffer for all of them, the
/// materials shared with every other group's that are the same, and each
/// pass's commands recorded once into render bundles, validated then and
/// replayed every frame. What changes afterwards is buffer contents (the
/// props' instances, `set_group_instances`), which a bundle reads as they
/// are at the draw.
///
/// It is what wgpu's per-frame cost is counted in: a model of its own costs
/// a vertex, instance, static-light and palette buffer, an index buffer a
/// batch and a uniform buffer and bind group a layer, each tracked again at
/// every submit (Tunaria round Freeport: 1,134 models, ~14,000 resources).
///
/// The members are recorded in runs of `RUN` (in their order, so the order
/// they are drawn in is the order given) and a run wholly outside the view is
/// skipped (`Run::bounds`). In a page a zone's terrain, one member the zone's
/// size, is recorded in pieces of its own (`Part`), so that it too is drawn
/// only where it is in view.
pub struct GpuGroup {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    instances: wgpu::Buffer,
    statics: wgpu::Buffer,
    members: Vec<Member>,
    runs: Vec<Run>,
    /// Its casters for Sun Shadows (`sunshadow`), recorded while they are on.
    sun: Option<sunshadow::GroupSun>,
    /// Which group it is, and what its members can cover in the world: Light
    /// Shadows' maps keep what the groups within a light's reach cast while
    /// they are the same ones (`lightshadow`).
    id: u64,
    bounds: Option<(Vec3, Vec3)>,
    /// The pack's stand-ins its members are drawn with (`GpuModel::holds`).
    holds: Vec<packmem::Hold>,
    /// Those bound by parts (`detail`), and where each is used.
    part_holds: Vec<packmem::Hold>,
    uses: detail::Uses,
    /// Which of the sun's pipelines its runs' sun bundles and `sun` were
    /// made for (`Renderer::sun_gen`).
    sun_gen: u32,
}

/// Its buffers are its own (its materials are shared, and left): a zone let
/// go (`dropped`).
impl Drop for GpuGroup {
    fn drop(&mut self) {
        dropped::keep([&self.vertices, &self.indices, &self.instances, &self.statics]);
    }
}

/// The next group's id (`GpuGroup::id`).
static GROUP_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Members a run of a group. Fewer in a page and on a built-in card
/// (`Renderer::pieces`): a page's players' cards are often a laptop's own, whose time goes into the vertices of what is out of view, and
/// a smaller run leaves more of those out.
const RUN: usize = 32;
const RUN_SMALL: usize = 8;

/// Triangles a piece of a terrain (`parts_of`): whole chunks.
const PIECE_TRIS: usize = CHUNK_TRIS * 16;

/// What a run draws: consecutive members of the group, or a piece of one.
#[derive(Clone, Debug, PartialEq)]
struct Part {
    span: std::ops::Range<usize>,
    /// Of the one member `span` is, these batches alone.
    batches: Option<std::ops::Range<usize>>,
    /// Of the one batch those are, this layer alone, and these indices.
    slice: Option<(usize, std::ops::Range<u32>)>,
    bounds: Option<(Vec3, Vec3)>,
}

/// The runs `members` are recorded in: `run` at a time, and with `pieces` on
/// a terrain (a member cut into chunks) by itself in pieces, each with the box
/// its own triangles cover: a batch of up to `PIECE_TRIS` with its neighbours
/// up to as many, a larger one layer by layer, each layer in its triangles'
/// order. The draws are the same triangles in the same order either way, so a
/// piece out of view left out changes nothing. A water batch is whole and
/// keeps the member's box: its shader may move it.
fn parts_of(members: &[Member], pieces: bool, run: usize) -> Vec<Part> {
    let join = |a: Option<(Vec3, Vec3)>, b: Option<(Vec3, Vec3)>| match (a, b) {
        (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
        (a, b) => a.or(b),
    };
    let whole = |span: std::ops::Range<usize>| Part { bounds: members[span.clone()].iter().fold(None, |b, m| join(b, m.bounds)), span, batches: None, slice: None };
    if !pieces {
        return (0..members.len()).step_by(run).map(|at| whole(at..(at + run).min(members.len()))).collect();
    }
    let mut out = Vec::new();
    let mut from = 0;
    for (k, m) in members.iter().enumerate() {
        if m.chunks.is_empty() {
            if k + 1 - from == run {
                out.push(whole(from..k + 1));
                from = k + 1;
            }
            continue;
        }
        if from < k {
            out.push(whole(from..k));
        }
        from = k + 1;
        let cover = |chunks: &[Chunk]| chunks.iter().fold(None, |b, c| join(b, Some((c.lo, c.hi))));
        // the small batches gathered so far, and their triangles
        let (mut small, mut tris) = (0..0, 0);
        for (b, (range, passes)) in m.batches.iter().enumerate() {
            let n = range.len() / 3;
            let water = m.water.get(b).copied().unwrap_or(false);
            if !small.is_empty() && (water || tris + n > PIECE_TRIS) {
                out.push(Part { span: k..k + 1, bounds: small.clone().fold(None, |x, b| join(x, cover(&m.chunks[b]))), batches: Some(small.clone()), slice: None });
                small = 0..0;
            }
            if water {
                out.push(Part { span: k..k + 1, batches: Some(b..b + 1), slice: None, bounds: m.bounds });
            } else if n > PIECE_TRIS {
                for layer in 0..passes.len() {
                    for c in m.chunks[b].chunks(PIECE_TRIS / CHUNK_TRIS) {
                        out.push(Part { span: k..k + 1, batches: Some(b..b + 1), slice: Some((layer, c[0].range.start..c[c.len() - 1].range.end)), bounds: cover(c) });
                    }
                }
            } else {
                (small, tris) = if small.is_empty() { (b..b + 1, n) } else { (small.start..b + 1, tris + n) };
            }
        }
        if !small.is_empty() {
            out.push(Part { span: k..k + 1, bounds: small.clone().fold(None, |x, b| join(x, cover(&m.chunks[b]))), batches: Some(small), slice: None });
        }
    }
    if from < members.len() {
        out.push(whole(from..members.len()));
    }
    out
}

/// Consecutive members of a group, or a piece of one, recorded and drawn as
/// one.
struct Run {
    part: Part,
    /// What they can cover in the world: the static ones' transformed bounds,
    /// and round each moving one's instances a sphere of its size and
    /// `MOVING_SLACK` more.
    bounds: Option<(Vec3, Vec3)>,
    /// the first pass's commands and the deferred pass's, if it draws any
    bundles: [Option<wgpu::RenderBundle>; 2],
    /// its solid layers' depth alone (`depthfirst`), where that is drawn first
    first: Option<wgpu::RenderBundle>,
    /// models with anything in either pass, and each pass's draw calls
    drawn: (u32, [u32; 2]),
    /// The same through Dynamic Lighting's pipelines (`lit`), recorded while
    /// it is on (`Renderer::relight`); none until then.
    lit: Option<[Option<wgpu::RenderBundle>; 2]>,
    /// The same through Sun Shadows' pipelines (`sunshadow`), recorded while
    /// they are on; none until then.
    sun: Option<[Option<wgpu::RenderBundle>; 2]>,
    /// The same through Light Shadows' (`lightshadow`), alone and with the
    /// sun's map (while Sun Shadows are on too), recorded while they are on.
    points: Option<[Option<wgpu::RenderBundle>; 2]>,
    both: Option<[Option<wgpu::RenderBundle>; 2]>,
    /// Some member has a water batch (`Member::water`), and the
    /// `Renderer::water_gen` its bundles were recorded at: one whose is not
    /// the renderer's is recorded again (`Renderer::rewater`).
    wet: bool,
    water_gen: u64,
}

/// One model of a group: its first instance and their count, and each
/// batch's index range in the group's buffer with its layer passes.
struct Member {
    instance0: u32,
    instances: u32,
    batches: Vec<(std::ops::Range<u32>, Vec<Material>)>,
    /// Which of `batches` are water (`esf::Model::water_batches`): their
    /// first layer drawn through Improved Water's pipelines while it is on.
    /// Empty for none.
    water: Vec<bool>,
    /// `GroupPart::baked`
    baked: bool,
    /// What it can cover in the world (`part_bounds`), for Sun Shadows'
    /// casters, which draw the members near one another together.
    bounds: Option<(Vec3, Vec3)>,
    /// Its instances move after the upload (`GroupPart::moves`), and the box
    /// they cover as last set (`set_group_instances`); its model's own box;
    /// and, for one that does not move, each instance's box: Light Shadows'
    /// casters, culled instance by instance (`lightshadow`).
    moves: bool,
    posed: std::cell::Cell<Option<(Vec3, Vec3)>>,
    /// And, for one that moves, each instance's box as last set (its own
    /// model's box placed, and `CHUNK_PAD` more): an animated prop's
    /// instances are all its kind's in the zone, its `posed` box the zone's,
    /// and Light Shadows' faces take it instance by instance
    /// (`lightshadow`). Empty for one that does not move.
    posed_each: std::cell::RefCell<Vec<(Vec3, Vec3)>>,
    own: Option<(Vec3, Vec3)>,
    boxes: Vec<(Vec3, Vec3)>,
    /// On a device that traces rays: its instances as last set, and each
    /// batch's alpha test where its opaque layers are all tested (`rt`).
    mats: std::cell::RefCell<Vec<[[f32; 4]; 4]>>,
    cut: Vec<Option<rt::Cut>>,
    look: Vec<rt::Surface>,
    /// A member of one instance wider than [`CHUNK_SPAN`] that does not move
    /// (a zone's terrain, whose box is the zone's): each batch's triangles in
    /// [`CHUNK_TRIS`] runs, in their order, each with the box its vertices
    /// cover in the world (`chunks_of`), so a shadow map's face or cascade
    /// draws only the runs that can land in it (`Chunk::visible`). Empty
    /// for any other member; else one list a batch, as `batches`.
    chunks: Vec<Vec<Chunk>>,
}

impl Member {
    /// What puts the member into a shadow map: the index ranges of its solid
    /// layers, drawn as depth alone (a batch's once, however many of its
    /// layers are solid, as each writes the same depth; and neighbours in the
    /// index buffer in one range), then those whose alpha is tested, a layer
    /// each. The batches whose first layer is opaque, of a terrain the chunks
    /// that `keep` keeps.
    fn cast_runs(&self, keep: impl Fn(&Chunk) -> bool) -> (Vec<std::ops::Range<u32>>, Vec<(std::ops::Range<u32>, &Material)>) {
        let (mut solid, mut tested): (Vec<std::ops::Range<u32>>, Vec<_>) = Default::default();
        for (b, (indices, passes)) in self.batches.iter().enumerate().filter(|(_, (_, p))| p.first().is_some_and(|p| p.blend == 0)) {
            let ranges = match self.chunks.get(b) {
                Some(c) => Chunk::visible(c, &keep),
                None => vec![indices.clone()],
            };
            let opaque = || passes.iter().filter(|p| p.blend == 0);
            if opaque().any(|p| p.solid) {
                for r in &ranges {
                    match solid.last_mut() {
                        Some(last) if last.end == r.start => last.end = r.end,
                        _ => solid.push(r.clone()),
                    }
                }
            }
            tested.extend(opaque().filter(|p| !p.solid).flat_map(|p| ranges.iter().map(move |r| (r.clone(), p))));
        }
        (solid, tested)
    }
}

/// Triangles a terrain's chunk (`Member::chunks`).
const CHUNK_TRIS: usize = 128;

/// How wide a member of one instance must be to be cut into chunks.
const CHUNK_SPAN: f32 = 64.0;

/// How far a chunk's box reaches past its vertices: past what the GPU's
/// rounding of a position relative to the eye (2 mm at Freeport's 25,000)
/// could move one, so a chunk is never left out of a face or cascade one of
/// its triangles reaches.
const CHUNK_PAD: f32 = 0.05;

/// A run of a batch's triangles and the box they cover in the world.
pub(crate) struct Chunk {
    pub(crate) range: std::ops::Range<u32>,
    pub(crate) lo: Vec3,
    pub(crate) hi: Vec3,
}

impl Chunk {
    /// The index ranges of `chunks` that `keep` keeps, neighbours drawn as
    /// one: the same triangles in the same order as the whole batch, less
    /// those in runs `keep` refuses.
    pub(crate) fn visible(chunks: &[Chunk], keep: impl Fn(&Chunk) -> bool) -> Vec<std::ops::Range<u32>> {
        let mut out: Vec<std::ops::Range<u32>> = Vec::new();
        for c in chunks.iter().filter(|c| keep(c)) {
            match out.last_mut() {
                Some(r) if r.end == c.range.start => r.end = c.range.end,
                _ => out.push(c.range.clone()),
            }
        }
        out
    }
}

/// A batch's chunks (`Member::chunks`): its `indices` (into `verts`), which
/// start at `first` in the group's index buffer, in runs of [`CHUNK_TRIS`]
/// triangles, each with its vertices' box under the instance's matrix `m`.
fn chunks_of(indices: &[u32], verts: &[Vertex], first: u32, m: &[[f32; 4]; 4]) -> Vec<Chunk> {
    let m = Mat4::from_cols_array_2d(m);
    let pad = Vec3::splat(CHUNK_PAD);
    indices
        .chunks(CHUNK_TRIS * 3)
        .enumerate()
        .map(|(k, run)| {
            let (lo, hi) = run.iter().map(|&i| m.transform_point3(Vec3::from(verts[i as usize].pos))).fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(a, b), p| (a.min(p), b.max(p)));
            let start = first + (k * CHUNK_TRIS * 3) as u32;
            Chunk { range: start..start + run.len() as u32, lo: lo - pad, hi: hi + pad }
        })
        .collect()
}

/// A layer pass whose bind group (texture, sampler, uniform) every layer
/// with the same three shares.
#[derive(Clone)]
struct Material {
    layer: esf::Layer,
    blend: usize,
    bg: wgpu::BindGroup,
    /// No texel fails its alpha test (`solid`).
    solid: bool,
    /// `Renderer::material`'s
    decal: bool,
    /// Its colour's alpha (`solid`).
    tint: f32,
    /// The pack's texture for it, bound by parts (`detail`).
    part: Option<detail::Part>,
}

/// A model as `upload_group` takes it: the mesh, a matrix per instance
/// (column-major) and their static lights (fewer: (0, 0, 0, 1) for the rest).
pub struct GroupPart<'a> {
    pub model: &'a esf::Model,
    pub instances: &'a [[[f32; 4]; 4]],
    pub statics: &'a [[f32; 4]],
    /// Its instances move after the upload (`set_group_instances`: a zone's
    /// animated props), so its bounds are taken loosely.
    pub moves: bool,
    /// Its vertex colours are baked lighting (`GpuModel::baked`).
    pub baked: bool,
}

/// How far past its own size a moving part's bounds reach from where its
/// instances were at the upload (a prop's parts swing about their nodes).
const MOVING_SLACK: f32 = 50.0;

/// A model's own box, its vertices' least and most.
fn model_box(m: &esf::Model) -> Option<(Vec3, Vec3)> {
    let (first, rest) = m.pos.split_first()?;
    Some(rest.iter().fold((Vec3::from(*first), Vec3::from(*first)), |(lo, hi), q| (lo.min(Vec3::from(*q)), hi.max(Vec3::from(*q)))))
}

/// The world box the box `b` makes at each of `instances` (column-major).
fn instance_boxes(b: Option<(Vec3, Vec3)>, instances: &[[[f32; 4]; 4]]) -> Vec<(Vec3, Vec3)> {
    let Some(b) = b else { return Vec::new() };
    instances.iter().map(|m| sunshadow::world_box(b, false, std::slice::from_ref(m)).unwrap_or(b)).collect()
}

/// Each instance's box (`instance_boxes`), `CHUNK_PAD` more each way: past
/// what the GPU's rounding of a position could move a vertex out of it
/// (`Member::posed_each`). None for a model with no box.
fn instance_boxes_padded(b: Option<(Vec3, Vec3)>, instances: &[[[f32; 4]; 4]]) -> Vec<(Vec3, Vec3)> {
    let pad = Vec3::splat(CHUNK_PAD);
    instance_boxes(b, instances).into_iter().map(|(lo, hi)| (lo - pad, hi + pad)).collect()
}

/// The world-space box a part's instances cover (`GpuGroup::bounds`).
fn part_bounds(p: &GroupPart) -> Option<(Vec3, Vec3)> {
    let (first, rest) = p.model.pos.split_first()?;
    let (lo, hi) = rest.iter().fold((Vec3::from(*first), Vec3::from(*first)), |(lo, hi), q| (lo.min(Vec3::from(*q)), hi.max(Vec3::from(*q))));
    let mut out: Option<(Vec3, Vec3)> = None;
    for m in p.instances {
        let m = Mat4::from_cols_array_2d(m);
        let (a, b) = if p.moves {
            let scale = m.x_axis.truncate().length().max(m.y_axis.truncate().length()).max(m.z_axis.truncate().length());
            let r = scale * lo.abs().max(hi.abs()).length() + MOVING_SLACK;
            let c = m.w_axis.truncate();
            (c - Vec3::splat(r), c + Vec3::splat(r))
        } else {
            (0..8).map(|k| m.transform_point3(Vec3::new([lo.x, hi.x][k & 1], [lo.y, hi.y][k >> 1 & 1], [lo.z, hi.z][k >> 2]))).fold(
                (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
                |(a, b), w| (a.min(w), b.max(w)),
            )
        };
        out = Some(out.map_or((a, b), |(lo, hi)| (lo.min(a), hi.max(b))));
    }
    out
}

/// The planes a box must be inside (left, right, bottom, top, far) for any of
/// it to be drawn through `view_proj`, as (normal, distance) with the inside
/// positive; the near plane is left out (it would save little).
fn frustum(view_proj: Mat4) -> [glam::Vec4; 5] {
    let (r0, r1, r2, r3) = (view_proj.row(0), view_proj.row(1), view_proj.row(2), view_proj.row(3));
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r3 - r2]
}

/// Whether the box `(lo, hi)` may show through the planes: outside one of
/// them wholly, it cannot.
fn in_view(planes: &[glam::Vec4; 5], (lo, hi): (Vec3, Vec3)) -> bool {
    planes.iter().all(|p| {
        let far = Vec3::new(if p.x >= 0.0 { hi.x } else { lo.x }, if p.y >= 0.0 { hi.y } else { lo.y }, if p.z >= 0.0 { hi.z } else { lo.z });
        p.truncate().dot(far) + p.w >= 0.0
    })
}

/// What the world is drawn through (`Renderer::pipeline_of`): the PS2's
/// pipelines, Dynamic Lighting's (`lit`), Sun Shadows' (`sunshadow`), or
/// Light Shadows' (`lightshadow`; with the sun's map too when `true`).
#[derive(Clone, Copy)]
enum Shade<'a> {
    Ps2,
    Lit(&'a lit::Lit),
    Sun(&'a sunshadow::Sun),
    Points(&'a lightshadow::Receivers, bool),
}

impl<'a> Shade<'a> {
    /// The group 3 its pipelines take (the lights, and the maps), if any.
    fn group3(self) -> Option<&'a wgpu::BindGroup> {
        match self {
            Shade::Ps2 => None,
            Shade::Lit(l) => Some(&l.bg),
            Shade::Sun(s) => Some(&s.bg),
            Shade::Points(p, _) => Some(&p.bg),
        }
    }

    /// The group 0 its pipelines take in place of the renderer's frame
    /// group, if another: traced Sun Shadows' (the frame's uniform and the
    /// top level, `rt::frame_entries`).
    fn group0(self) -> Option<&'a wgpu::BindGroup> {
        match self {
            Shade::Sun(s) => s.frame.as_ref(),
            _ => None,
        }
    }

    /// The group 3 Improved Water's lit layer takes in place of `group3`,
    /// if another: traced Sun Shadows' with the top level in it
    /// (`Sun::water3`; the water's group 0 is its own).
    fn water3(self) -> Option<&'a wgpu::BindGroup> {
        match self {
            Shade::Sun(s) => s.water3.as_ref().map(|w| &w.1),
            _ => None,
        }
    }
}

/// What `draw` draws, in order.
pub enum Draw<'a> {
    Model(&'a GpuModel),
    Group(&'a GpuGroup),
    /// Some of a model's instances, in their order (a run of the radial
    /// flora's plants, drawn farthest first: `Renderer::upload_flora`).
    Instances(&'a GpuModel, std::ops::Range<u32>),
}

/// A texture source: the decoded image a DictID names, if any, and what the
/// renderer's cache keys it by.
pub trait TextureSource {
    fn image(&self, id: i32) -> Option<esf::Image>;
    /// The image's mip levels, the base first (`esf::Surface::decode_levels`:
    /// those the game keeps, which the GS samples); the base alone for a
    /// source that has no others.
    fn levels(&self, id: i32) -> Vec<esf::Image> {
        self.image(id).into_iter().collect()
    }
    /// What tells this source's image for `id` apart from another image a
    /// source names by the same id: equal keys are one texture. A plain
    /// function's is the id.
    fn key(&self, id: i32) -> u64 {
        id as u32 as u64
    }
    /// The size the game's own texture for `id` has (its surface's), which
    /// `levels` may hand out larger (a pack's: `level_shift`); `None` when
    /// the levels are always the source's own.
    fn native_size(&self, _id: i32) -> Option<(u32, u32)> {
        None
    }
    /// A pack's stand-in for `id` still being read (`Pack::request`, asked
    /// under the texture key `key`): its size and level count, which its
    /// texture is made at at once, the surface's own levels drawn into it
    /// (`standin::placeholder`) until it is read (`Renderer::take_stand_ins`).
    /// `None`: `levels` are the texture's now.
    /// Ready replacements larger than `upload_room` are pending too.
    fn pending(&self, _id: i32, _key: u64, _upload_room: u64) -> Option<(u32, u32, u32)> {
        None
    }
    /// The game's own levels for `id`, never a pack's: what is drawn in
    /// place of a stand-in past the pack's budget (`PackLimits`) or one the
    /// device had no memory for.
    fn own_levels(&self, id: i32) -> Vec<esf::Image> {
        self.levels(id)
    }
    fn own_key(&self, id: i32) -> u64 {
        self.key(id)
    }
    fn request_model(&self, _id: i32, _key: u64) -> bool {
        false
    }
    /// `Pack::part_size` of `id`'s stand-in.
    fn part_size(&self, _id: i32) -> Option<(u32, u32, u32)> {
        None
    }
    /// `Pack::request_part` of `id`'s stand-in.
    fn request_part(&self, _id: i32, _key: u64, _skip: u32) -> bool {
        false
    }
    /// Whether `id` is a texture made from another (a dye's, a tint's, a
    /// trim's: `recolor`), no surface of its own: none of a pack's ways in
    /// (`pending`, `packed`, `request_model`) knows it, so a model defers
    /// one made from a pack's stand-in (`Renderer::make_deferred`).
    fn derived(&self, _id: i32) -> bool {
        false
    }
    /// A pack's stand-in for `id` in a compressed form (`Pack::packed`),
    /// made a texture as it is where the device has BCn.
    fn packed(&self, _id: i32) -> Option<std::sync::Arc<packed::Packed>> {
        None
    }
}

impl<F: Fn(i32) -> Option<esf::Image>> TextureSource for F {
    fn image(&self, id: i32) -> Option<esf::Image> {
        self(id)
    }
}

/// What every upload takes its textures from.
pub type Textures<'a> = dyn TextureSource + 'a;

pub struct Renderer {
    /// Indexed by blend mode: 0 opaque, 1 add, 2 subtract, 3 alpha, 4 multiply.
    pipelines: Vec<wgpu::RenderPipeline>,
    /// The same with Z test and write off, for the sky.
    sky_pipelines: Vec<wgpu::RenderPipeline>,
    /// The zones' solid layers' depth before the frame's colours, where it
    /// pays (`depthfirst`).
    depth_first: Option<depthfirst::DepthFirst>,
    /// Whether it is wanted (`set_depth_first`).
    first_wanted: bool,
    frame_buf: wgpu::Buffer,
    frame_bg: wgpu::BindGroup,
    sky_frame_buf: wgpu::Buffer,
    sky_frame_bg: wgpu::BindGroup,
    /// Character Reflections (`set_character_reflections`): whether it is
    /// set; its frame, the view mirrored under the water's plane; and that
    /// plane's height (`None`: no water at the player).
    character_reflections: bool,
    mirror_frame_buf: wgpu::Buffer,
    mirror_frame_bg: wgpu::BindGroup,
    mirror_plane: std::cell::Cell<Option<f32>>,
    /// Improved Sky's pass over the dome (`skyglow`); `None` where a page's
    /// WebGL2 refused it (`guarded`).
    skyglow: Option<skyglow::SkyGlow>,
    material_layout: wgpu::BindGroupLayout,
    palette_layout: wgpu::BindGroupLayout,
    /// The frame uniform's layout, which Dynamic Lighting's pipelines share.
    frame_layout: wgpu::BindGroupLayout,
    /// Dynamic Lighting's pipelines and lights (`lit`), made when it is first
    /// turned on, and whether it is on.
    lit: Option<lit::Lit>,
    lit_on: bool,
    /// Sun Shadows (`sunshadow`): the map and its pipelines, made when they
    /// are first on with Dynamic Lighting, and whether they are on.
    sun: Option<sunshadow::Sun>,
    sun_on: bool,
    /// Ray Tracing (`rt`): whether the device traces rays (made so while it
    /// was wanted, `rt::ask`), whether it is on (Sun Shadows traced, not
    /// drawn into the map), and which of the two the sun's pipelines are
    /// (`sun_gen`, a group's bundles recorded for another made again,
    /// `relight`).
    rt_device: bool,
    /// whether it also gives a hit's vertices back (Traced Light, `rtgi`)
    rt_gi_device: bool,
    rt_on: bool,
    sun_gen: u32,
    /// The textures' alpha masks by key, kept only on a device that traces
    /// (`rt::note_mask`): a cutout's ray looks its texel up in one.
    rt_masks: std::collections::HashMap<u64, std::sync::Arc<Vec<u32>>>,
    /// The textures' mean colours by key (linear light), kept only on a
    /// device that traces (`rt::mean_of`): a bounce's colour in the look test.
    rt_means: std::collections::HashMap<u64, [f32; 3]>,
    /// Light Shadows (`lightshadow`): the maps and their pipelines, made when
    /// they are first on with Dynamic Lighting, and whether they are on.
    points: Option<lightshadow::Points>,
    points_on: bool,
    /// Which of Dynamic Lighting, Sun Shadows and Light Shadows a page's
    /// WebGL2 refused (`guarded`): not made again while the page lives.
    refused: Vec<&'static str>,
    /// What each refusal said, until the client takes it (`refusals`).
    refusals: Vec<String>,
    /// The options' Shadow Distance, times the game's (1 to 4,
    /// `set_shadow_distance`): the sun's cascades' far edge, and how many
    /// lights cast.
    shadow_scale: f32,
    /// repeat, clamp, mirror.
    samplers: [wgpu::Sampler; 3],
    white: wgpu::TextureView,
    /// A source's key for a DictID (`TextureSource::key`) -> uploaded texture
    /// and its level shift (`level_shift`; `None`: the id resolved to nothing).
    textures: std::collections::HashMap<u64, Option<(wgpu::TextureView, f32)>>,
    /// Each uploaded texture's least texel alpha over its levels, by the same
    /// key (`Pass::alpha_min`).
    texture_alpha: std::collections::HashMap<u64, u8>,
    /// The textures of stand-ins being read, by key, with the size and level
    /// count each was made at (`standin`) and how many levels smaller than
    /// the pack's it is (`packmem::step_down`), and the stand-ins read and
    /// not yet written into them, in order (`take_stand_ins`).
    stand_ins: std::collections::HashMap<u64, (wgpu::Texture, (u32, u32, u32), u32)>,
    stand_ins_ready: std::collections::VecDeque<(u64, std::sync::Arc<Vec<esf::Image>>)>,
    /// What draws a placeholder's levels, made with the first.
    blit: Option<standin::Blit>,
    /// The pack's stand-ins made, their bytes and when each was last drawn,
    /// kept within the budget by what is drawn (`packmem`, `PackLimits`).
    pack: packmem::Budget,
    /// While a model or group is uploaded, the stand-ins it is made with,
    /// for it to hold (`GpuModel::holds`).
    collecting: Option<std::collections::HashMap<u64, packmem::Hold>>,
    /// Whether `ran_out` has said so.
    said_out_of_memory: bool,
    /// When `ran_out` last halved the pack's budget.
    ran_out_at: Option<web_time::Instant>,
    /// Whether the device makes BCn textures (`packed::bc_supported`): a
    /// pack's compressed stand-ins made as they are.
    bc: bool,
    /// One frame's allowance shared by ready and deferred replacement copies.
    upload_budget: standin::UploadBudget,
    /// Whether the models' draws are kept as bundles (`bundles`), and the device
    /// they are recorded on.
    pub(crate) keeps: bool,
    /// Whether a group's terrain is recorded in pieces (`parts_of`).
    pieces: bool,
    /// Members a run of a group uploaded from now on (`RUN`).
    run: usize,
    kept_drawn: std::cell::Cell<u64>,
    device: wgpu::Device,
    /// The models' writes held to be sent together (`hold_writes`).
    held: std::cell::RefCell<held::Held>,
    model_textures: modeltex::Stream,
    /// The zones' textures bound by parts (`detail`).
    sweep: detail::Sweep,
    /// A layer of nothing, bound where a pipeline reads none.
    plain_bg: wgpu::BindGroup,
    model_pack_refresh: bool,
    /// Recolours made from a pack's stand-in (`TextureSource::derived`)
    /// that models were given at the game's own size, waiting to be made at
    /// the pack's within a frame's allowance (`make_deferred`): id and key.
    derived: std::collections::VecDeque<(i32, u64)>,
    /// `make_deferred` has run this frame: a model's recolour may wait for
    /// it (none runs in a viewer that never calls it: made at once there).
    derived_service: bool,
    /// The bytes of the last recolour `make_deferred` made: the room the
    /// next one needs (its own unknown until made), so a frame's stays
    /// within the allowance but for one larger than all of it.
    derived_last: u64,
    /// DictIDs a batch asked for that no loaded file holds.
    pub missing_textures: std::collections::BTreeSet<i32>,
    start: web_time::Instant,
    /// The time the layers' UVs scroll by, in seconds: the wall clock since
    /// the renderer was made, unless set (`shot` sets its script's time, so a
    /// shot is the same picture every run).
    pub scroll_time: Option<f32>,
    /// Which of how many views of one frame is drawn (`set_eye`), and the
    /// clock all of them scroll by.
    eye_pass: (u32, u32),
    eye_time: Option<f32>,
    /// What all of them see together, which the sun's shadow maps are fitted
    /// to, and whether the sun casts in this frame (`set_eye`).
    pub(crate) eyes_see: Option<Mat4>,
    eyes_sun: std::cell::Cell<bool>,
    /// Material Detail on opaque world surfaces under Dynamic Lighting.
    /// Read each frame, without rebuilding models or pipelines.
    pub material_detail: bool,
    /// Local rain film, from dry to saturated. Only world surfaces use it.
    pub wetness: f32,
    /// The storm's waves on Improved Water (`water`; `None`: calm).
    pub sea: Option<Sea>,
    /// The ripples of what moves in Improved Water (`water`).
    pub ripples: Ripples,
    /// The water the eye is in, while it is (`undersea`; Improved Water's),
    /// what draws it, and whether its surface is in this frame's depth.
    pub under: Option<undersea::Under>,
    undersea: Option<undersea::Undersea>,
    lidded: std::cell::Cell<bool>,
    /// The life in the water this frame (`sealife`), and what draws it once
    /// its art is given (`set_sealife`).
    pub life: sealife::Life,
    sealife: Option<sealife::Sealife>,
    format: wgpu::TextureFormat,
    /// Labels (name plates), once a font is set.
    pub text: Option<text::Text>,
    /// The 2D layer (the HUD), drawn over everything.
    pub ui: Option<ui::Ui>,
    /// The particles' pipelines, made at the first particle.
    billboards: Option<billboard::Billboards>,
    /// The immediate-mode fans' (`set_fans`), made at the first fan.
    fans: Option<fans::Fans>,
    /// Whether a fan run marked `ps2` is drawn as the PS2's 16-bit frame
    /// keeps it (`fog16`): only where the adapter can add up its sums
    /// (`set_ps2_sums`, `fog16::supported`); off until told.
    ps2_sums: bool,
    /// The PS2 runs drawn a fan at a time, the GS's arithmetic exactly
    /// (`set_ps2_sequential`): the reference the sums are measured against.
    ps2_sequential: bool,
    /// Whether the world's particles of blend mode 3 are blended as the
    /// PS2's 16-bit frame keeps them (`set_ps2_particles`, `billboard`), as
    /// the fans marked `ps2` are; off until told.
    ps2_particles: bool,
    /// The copy and the sums the PS2's blends are run over (`fog16`), the
    /// fans' and the particles' in turn: one set, made at the first.
    fog16: Option<fog16::Fog16>,
    /// The characters' blob shadows' (`set_shadows`), made at the first.
    shadows: Option<shadow::Shadows>,
    /// Extended's Footprints (`set_footprints`), while there are any.
    footprints: Option<shadow::Shadows>,
    /// What is drawn over the scene with Z off (`set_overlay`), made at the
    /// first.
    overlay: Option<overlay::Overlay>,
    /// Strips drawn after the particles and the shadows, in the order given:
    /// the spell effects' lightning (`VISpellEffectSystem::Process`), then the
    /// weapon trails (`VITrailFxRender`), as `VIScene::Render` draws them after
    /// `VIParticleSystem::Render` and `RenderShadows` and before the weather
    /// (`draw_billboards_and_shadows`, `draw_queued_strips`).
    pub strips: Vec<billboard::Strips>,
    /// This frame's decorations' strips (a server's lights' cords and its
    /// presents): solid, drawn with the world before the name plates
    /// (`draw_decor`).
    pub decor: Vec<billboard::Strips>,
    decor_globes: Vec<billboard::DecorBatch>,
    decor_worn_glass: Vec<billboard::Strips>,
    /// How many of the batches `draw_billboards_and_shadows` is handed are
    /// the particle system's: the shadows and the strips go after them, the
    /// rest (the weather's) after those. Set for each frame.
    pub particles_end: usize,
    /// The last `draw`'s models and draw calls (`EQOA_PERF`).
    pub drawn: std::cell::Cell<(u32, u32)>,
    /// Groups' materials by texture (its key), sampler and uniform bytes.
    materials: std::collections::HashMap<(u64, usize, [u32; 20]), wgpu::BindGroup>,
    /// The palette every group's models draw with: theirs is never set.
    identity_palette: wgpu::BindGroup,
    /// The options' Render Scale (`scale`): 1 until set.
    pub scale: scale::Scale,
    /// The options' Brightness over the scene (`curve`): none until set.
    pub curve: curve::Curve,
    /// The options' Ambient Occlusion (`ao`): off until set.
    pub ao: ao::Ao,
    /// the options' Advanced Weather (`tempest`)
    pub tempest: tempest::Tempest,
    /// The aura shells' pipeline (`shell`), made at the first shell.
    shell: Option<shell::Pipeline>,
    /// The trims' auras' pipelines (`trimglow`), made at the first trim.
    trim: Option<trimglow::Pipeline>,
    /// Improved Water (`water`): its pipelines and copy, made when it is
    /// first turned on; whether it is on; and a count that moves whenever
    /// what a group's bundles draw its water with changes (`rewater`).
    water: Option<water::Water>,
    water_on: bool,
    water_gen: u64,
    /// Whether the last whole frame had water in view: only then is the
    /// scene drawn where the copy can read it (`read_frame_through`).
    water_seen: std::cell::Cell<bool>,
    /// The eye of the last whole frame with water in it, for `water_lift`.
    water_eye: std::cell::Cell<Vec3>,
    /// Where the camera looks from this frame (`set_camera_focus`).
    camera_focus: std::cell::Cell<Option<Vec3>>,
    /// A storm's fog on the world as last drawn (`View::fog`,
    /// `View::storm_fog`: near, far, its share, its colour), which the
    /// particles drawn after it fade into (`billboard`).
    storm: std::cell::Cell<Option<(f32, f32, f32, Vec3)>>,
    /// The programs compiled ahead of their use (`ahead`; a page makes none).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    ahead: ahead::Ahead,
}

/// What to draw this frame. The lights are the VU1 strip programs' uniforms:
/// the direction the sun's light TRAVELS, its colour, and ambient.
pub struct View {
    pub view_proj: Mat4,
    /// The projection and the view apart, where `view_proj` is their
    /// product (`None`: there is none apart). At a world's coordinates the
    /// product cannot be held in single precision, and `from_eye` works from
    /// these.
    pub camera: Option<(Mat4, Mat4)>,
    /// Where the camera is, in the world: what the models are drawn relative
    /// to (`draw`). The origin is right for a view near it.
    pub eye: Vec3,
    pub sun_dir: Vec3,
    pub sun: Vec3,
    pub ambient: Vec3,
    /// `VIRaster::SetFog`: linear in view depth from `near` (none) to `far`
    /// (all fog colour), as the strip programs' per-vertex fog value and the
    /// GS's FOGCOL mix.
    pub fog: Option<(f32, f32, Vec3)>,
    /// The point light (`VIRaster::SetPointLight` 0, the personal light):
    /// position, range, colour.
    pub point: Option<(Vec3, f32, Vec3)>,
    /// What the frame clears to: the sky colour (under the dome, if drawn).
    pub clear: Vec3,
    /// The view with its translation zeroed, for `GpuModel::sky` models.
    pub sky_view_proj: Option<Mat4>,
    /// How much of the fog's colour the sky is drawn in, whatever its depth
    /// (0 to 1): a storm's (the client's regional weather, `weather_zones`).
    /// The sky's own view puts the dome a few units off, so the distance fog
    /// barely reaches it, and its horizon (hills, sea) showed through a
    /// sandstorm that had turned everything else sand (the owner,
    /// 2026-11-16). 0: the sky as the distance fog leaves it, the game's.
    pub sky_fog: f32,
    /// How much the fog is a storm's (the client's regional weather, 0 to 1,
    /// `weather_zones::Fog::look`): at 1 measured per fragment by the
    /// distance from the eye (the shaders' `storm_fog`), the same whichever
    /// way the camera faces. A storm's is a few tens of units, shorter than a
    /// ground triangle, and per vertex it came and went as the camera turned.
    /// 0: the game's, per vertex in view depth; between, the two mixed, so a
    /// storm's look comes in as its weight does. A flag (any storm all of
    /// it) put the whole storm look on a frame for a storm's faintest edge,
    /// and a player stepping across a square's edge saw it flip on and off
    /// (Heirloom petitions 4246 and 4247). It also sets how much of the sky
    /// low is fog (`storm_sky_share`).
    pub storm_fog: f32,
    /// Dynamic Lighting's point lights (`lit`): with them (and it on), the
    /// models drawn lit per fragment; `None`, the PS2's way.
    pub lights: Option<Lights>,
}

/// Where a storm's sky changes from all fog to its share (`storm_sky_share`):
/// the sine of the elevation, about 20° and 35°. The storm's fog pulls the
/// far plane in (eqoa's `fog::set_storm_far`), so a wall or a cliff past it
/// is not drawn, and the sky behind it showed through where it stood (the
/// owner, 2026-11-17: "i can see the stars through the sandstorm also where
/// the walls would be also"). Below the band the sky is the storm's whole.
pub const STORM_SKY_BAND: (f32, f32) = (0.34, 0.57);

/// How much of a storm's fog colour the sky takes at a direction of sine
/// `elevation` (its y over its length), for the storm's share `s` (0 to 1,
/// `View::sky_fog`) and `low`, how much the fog is the storm's
/// (`View::storm_fog`; at least `s`): `low` to the band's foot (all of it in
/// a storm), `s` above its top, a smoothstep between (shader.wgsl's
/// `storm_fog`, fog.w 2 plus `low`, computes the same).
pub fn storm_sky_share(low: f32, s: f32, elevation: f32) -> f32 {
    let (lo, hi) = STORM_SKY_BAND;
    let s = s.clamp(0.0, 1.0);
    let low = low.clamp(0.0, 1.0).max(s);
    let t = ((elevation - lo) / (hi - lo)).clamp(0.0, 1.0);
    let t = t * t * (3.0 - 2.0 * t);
    low + (s - low) * t
}

/// The sky's fog (near, far) for `View::sky_fog` share `s`: a linear fog over
/// a span so long that the shader's (far - depth) / (far - near) is 1 - s for
/// any depth the dome is drawn at.
pub fn sky_fog_span(s: f32) -> [f32; 4] {
    const SPAN: f32 = 1.0e6;
    let far = (1.0 - s.clamp(0.0, 1.0)) * SPAN;
    [far - SPAN, far, 0.0, 0.0]
}

/// `proj * view`, for positions taken from `eye`: what the passes that draw
/// the world's frame draw through. Worked in doubles, the view's translation
/// and the eye cancelling before anything is rounded. `proj * view` in single
/// precision has a translation of some 46,000 at Freeport, where a float
/// steps 4 mm, so the whole picture trembled and its depth moved by tens of
/// centimetres at 40 m from one step of the camera to the next: the
/// billboards, worked another way, landed that far off the models, and a
/// tree's ribbon, lights and balls fought its boughs (the owner, 2026-12-23).
pub fn from_eye(proj: Mat4, view: Mat4, eye: Vec3) -> Mat4 {
    (proj.as_dmat4() * view.as_dmat4() * glam::DMat4::from_translation(eye.as_dvec3())).as_mat4()
}

impl View {
    /// `from_eye` for this view; from `view_proj` where the two apart are
    /// not given, or `view_proj` is no longer their product.
    pub fn from_eye(&self) -> Mat4 {
        match self.camera {
            Some((proj, view)) if proj * view == self.view_proj => from_eye(proj, view, self.eye),
            _ => (self.view_proj.as_dmat4() * glam::DMat4::from_translation(self.eye.as_dvec3())).as_mat4(),
        }
    }

    /// World to clip, in doubles, as the models are drawn (`from_eye`): for
    /// what is projected on the CPU and tested against their depth.
    pub fn world_to_clip(&self) -> glam::DMat4 {
        self.from_eye().as_dmat4() * glam::DMat4::from_translation(-self.eye.as_dvec3())
    }

    /// Fixed daylight, no fog: for looking at models on their own.
    pub fn daylight(view_proj: Mat4) -> Self {
        View {
            view_proj,
            camera: None,
            eye: Vec3::ZERO,
            sun_dir: Vec3::new(0.35, -0.8, 0.45),
            sun: Vec3::splat(0.6),
            ambient: Vec3::splat(0.45),
            fog: None,
            point: None,
            clear: Vec3::new(0.18, 0.2, 0.24),
            sky_view_proj: None,
            sky_fog: 0.0,
            storm_fog: 0.0,
            lights: None,
        }
    }
}

/// The GS ALPHA register of each blend mode, as a wgpu blend:
/// 1 `Cs·As + Cd`, 2 `Cd − Cs·As`, 3 `(Cs − Cd)·As + Cd`, 4 `Cd·As`.
pub(crate) fn blend_state(mode: usize) -> Option<wgpu::BlendState> {
    use wgpu::{BlendComponent as C, BlendFactor as Fa, BlendOperation as Op};
    let color = match mode {
        1 => C { src_factor: Fa::SrcAlpha, dst_factor: Fa::One, operation: Op::Add },
        2 => C { src_factor: Fa::SrcAlpha, dst_factor: Fa::One, operation: Op::ReverseSubtract },
        3 => C { src_factor: Fa::SrcAlpha, dst_factor: Fa::OneMinusSrcAlpha, operation: Op::Add },
        4 => C { src_factor: Fa::Zero, dst_factor: Fa::SrcAlpha, operation: Op::Add },
        _ => return None,
    };
    Some(wgpu::BlendState { color, alpha: C { src_factor: Fa::Zero, dst_factor: Fa::One, operation: Op::Add } })
}

/// `blend_state` into a layer drawn apart from what will be behind it
/// (`ui::covering`; cleared to nothing): colours multiplied by their alpha,
/// alpha the share of what is behind that is hidden. Laid over it after, the
/// colour is what drawing straight over it gives, but for 2. The fragment
/// gives, for 0, alpha 1; for 4, `1 - As` as alpha; for 2, `Cs·As` and its
/// mean as alpha: what is behind cannot be subtracted from, so it is dimmed by
/// that share instead (exact over white, too little taken from what is darker).
fn cover_state(mode: usize) -> wgpu::BlendState {
    use wgpu::{BlendComponent as C, BlendFactor as Fa, BlendOperation as Op};
    let over = C { src_factor: Fa::One, dst_factor: Fa::OneMinusSrcAlpha, operation: Op::Add };
    let (color, alpha) = match mode {
        1 => (C { src_factor: Fa::SrcAlpha, dst_factor: Fa::One, operation: Op::Add }, C { src_factor: Fa::Zero, dst_factor: Fa::One, operation: Op::Add }),
        2 => (C { src_factor: Fa::One, dst_factor: Fa::One, operation: Op::ReverseSubtract }, over),
        3 => (C { src_factor: Fa::SrcAlpha, dst_factor: Fa::OneMinusSrcAlpha, operation: Op::Add }, over),
        4 => (C { src_factor: Fa::Zero, dst_factor: Fa::OneMinusSrcAlpha, operation: Op::Add }, over),
        _ => (C::REPLACE, C::REPLACE),
    };
    wgpu::BlendState { color, alpha }
}

/// The 2D pipelines' target: blend `mode` over the frame (colour alone, the
/// target's alpha kept), or into a layer of its own (`cover_state`).
pub(crate) fn flat_target(format: wgpu::TextureFormat, mode: usize, cover: bool) -> wgpu::ColorTargetState {
    match cover {
        false => wgpu::ColorTargetState { format, blend: blend_state(mode), write_mask: wgpu::ColorWrites::COLOR },
        true => wgpu::ColorTargetState { format, blend: Some(cover_state(mode)), write_mask: wgpu::ColorWrites::ALL },
    }
}

/// A model layer's pipeline for blend `mode` (`blend_state`; the sky's with
/// no depth test or write), through `module`'s entry points `entries`
/// (vertex, fragment): the PS2's (shader.wgsl's `vs_main`, `fs_main`) and
/// Dynamic Lighting's (`lit`) are made alike, over the same vertices.
pub(crate) fn model_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entries: (&str, &str),
    mode: usize,
    sky: bool,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    model_pipeline_tested(device, layout, module, entries, mode, sky.then_some(wgpu::CompareFunction::Always), format)
}

/// `model_pipeline`, the sky's with the depth test `sky` (`depthfirst`).
pub(crate) fn model_pipeline_tested(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    entries: (&str, &str),
    mode: usize,
    sky: Option<wgpu::CompareFunction>,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let blend = blend_state(mode);
    kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
        label: Some("layer"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(entries.0),
            compilation_options: Default::default(),
            buffers: &[
                Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x4, 8 => Uint8x4, 9 => Uint8x4],
                }),
                Some(wgpu::VertexBufferLayout {
                    array_stride: 64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4],
                }),
                // the instance's static light (VIRaster::SetStaticLighting)
                Some(wgpu::VertexBufferLayout {
                    array_stride: 16,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![10 => Float32x4],
                }),
            ],
        },
        // Strips are lists with the winding made consistent; the
        // strip programs cull back faces (ADC), so this does too.
        primitive: wgpu::PrimitiveState {
            front_face: FRONT_FACE,
            cull_mode: Some(wgpu::Face::Back),
            ..Default::default()
        },
        // Opaque: depth tested and written. Blended: TEST's
        // AFAIL = RGB_ONLY with a NEVER alpha test, i.e. colour
        // only, no depth write.
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(blend.is_none() && sky.is_none()),
            depth_compare: Some(sky.unwrap_or(wgpu::CompareFunction::LessEqual)),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entries.1),
            compilation_options: Default::default(),
            // Colour only, opaque or not: nothing reads the
            // target's alpha (no GS ALPHA setting the game uses
            // takes the destination's), and it must stay the
            // clear's 1. A page's WebGL2 canvas is composited
            // with it (wgpu makes the context with alpha), and
            // a picture of it came out with the colour
            // of every alpha-tested edge wrapped round: a cyan
            // fringe where red exceeded alpha.
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::COLOR })],
        }),
        multiview_mask: None,
        cache: crate::pipecache::of(device).as_ref(),
    })
}

/// `model_pipeline`'s opaque lit one as depth alone (`depthfirst`).
pub(crate) fn model_pipeline_depth(device: &wgpu::Device, layout: &wgpu::PipelineLayout, module: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
    kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
        label: Some("depth first"),
        layout: Some(layout),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_lit"), compilation_options: Default::default(), buffers: &sunshadow::vertex_buffers() },
        primitive: wgpu::PrimitiveState { front_face: FRONT_FACE, cull_mode: Some(wgpu::Face::Back), ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: None,
        multiview_mask: None,
        cache: crate::pipecache::of(device).as_ref(),
    })
}

impl Renderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        // the pipelines compiled in an earlier run, before any is made here
        pipecache::open(device);
        let (kind, memory) = (device_info(device).device_type, device_memory(device));
        set_pack_limits(PackLimits::for_adapter(kind, memory));
        set_pack_card(kind, memory);
        let bc = packed::bc_supported(device);
        packed::set_compressed_textures(bc);
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let material_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("layer"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                uniform_entry(2, wgpu::ShaderStages::VERTEX_FRAGMENT),
            ],
        });
        let palette_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("palette"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX)],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("model"),
            bind_group_layouts: &[Some(&frame_layout), Some(&material_layout), Some(&palette_layout)],
            immediate_size: 0,
        });
        let make = |mode: usize, sky: bool| model_pipeline(device, &layout, &shader, ("vs_main", "fs_main"), mode, sky, format);
        let pipelines = (0..5).map(|m| make(m, false)).collect();
        let sky_pipelines = (0..5).map(|m| make(m, true)).collect();
        let frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }],
        });
        let sky_frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sky_frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: sky_frame_buf.as_entire_binding() }],
        });
        let mirror_frame_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("mirror frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mirror_frame_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mirror frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: mirror_frame_buf.as_entire_binding() }],
        });
        // TEX1's filters (`VIEESurfCache::Set`): MMAG linear, MMIN 5
        // (LINEAR_MIPMAP_LINEAR), the level the shader's (`gs_lod_k`)
        let sampler = |mode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let samplers = [
            sampler(wgpu::AddressMode::Repeat),
            sampler(wgpu::AddressMode::ClampToEdge),
            sampler(wgpu::AddressMode::MirrorRepeat),
        ];
        let white = upload_rgba(device, queue, 1, 1, &[255; 4]);
        let identity = device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("identity palette"),
            contents: bytemuck::cast_slice(&[IDENTITY; MAX_BONES]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let identity_palette = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("identity palette"),
            layout: &palette_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: identity.as_entire_binding() }],
        });
        let nothing = device.create_buffer(&wgpu::BufferDescriptor { label: Some("no layer"), size: size_of::<LayerUniform>() as u64, usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false });
        let plain_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("no layer"),
            layout: &material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&white) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&samplers[0]) },
                wgpu::BindGroupEntry { binding: 2, resource: nothing.as_entire_binding() },
            ],
        });
        // left off where a page's WebGL2 refuses it, as a lighting feature
        // is (`guarded`): on an Adreno 619 its shader failed to link on a
        // context the browser had given back, and the client stopped there
        let (mut refused, mut refusals) = (Vec::new(), Vec::new());
        let skyglow = guarded(device, &Default::default(), &mut refused, &mut refusals, SKY, || Some(skyglow::SkyGlow::new(device, format, &material_layout)));
        let mut r = Renderer {
            pipelines,
            sky_pipelines,
            depth_first: None,
            first_wanted: false,
            frame_buf,
            frame_bg,
            sky_frame_buf,
            sky_frame_bg,
            mirror_frame_buf,
            mirror_frame_bg,
            character_reflections: false,
            mirror_plane: Default::default(),
            skyglow,
            material_layout,
            palette_layout,
            frame_layout,
            lit: None,
            lit_on: false,
            sun: None,
            sun_on: false,
            rt_device: rt::device_has(device),
            rt_gi_device: rt::gi_supported(device),
            rt_on: false,
            sun_gen: 0,
            rt_masks: Default::default(),
            rt_means: Default::default(),
            points: None,
            points_on: false,
            refused,
            refusals,
            shadow_scale: 1.0,
            samplers,
            white,
            textures: Default::default(),
            texture_alpha: Default::default(),
            stand_ins: Default::default(),
            stand_ins_ready: Default::default(),
            blit: None,
            pack: Default::default(),
            collecting: None,
            said_out_of_memory: false,
            ran_out_at: None,
            bc,
            upload_budget: Default::default(),
            sweep: Default::default(),
            plain_bg,
            pieces: cfg!(target_arch = "wasm32") || built_in(&device_info(device)),
            run: if cfg!(target_arch = "wasm32") || built_in(&device_info(device)) { RUN_SMALL } else { RUN },
            keeps: cfg!(target_arch = "wasm32") && device_info(device).backend == wgpu::Backend::BrowserWebGpu,
            kept_drawn: Default::default(),
            device: device.clone(),
            held: std::cell::RefCell::new(held::Held::of(device)),
            model_textures: Default::default(),
            model_pack_refresh: true,
            derived: Default::default(),
            derived_service: false,
            derived_last: 0,
            missing_textures: Default::default(),
            start: web_time::Instant::now(),
            scroll_time: None,
            eye_pass: (0, 1),
            eye_time: None,
            eyes_see: None,
            eyes_sun: Default::default(),
            material_detail: false,
            wetness: 0.0,
            sea: None,
            ripples: Default::default(),
            under: None,
            undersea: None,
            lidded: Default::default(),
            life: Default::default(),
            sealife: None,
            format,
            text: None,
            ui: None,
            billboards: None,
            fans: None,
            ps2_sums: false,
            ps2_sequential: false,
            ps2_particles: false,
            fog16: None,
            shadows: None,
            footprints: None,
            overlay: None,
            strips: Vec::new(),
            decor: Vec::new(),
            decor_globes: Vec::new(),
            decor_worn_glass: Vec::new(),
            particles_end: 0,
            drawn: Default::default(),
            materials: Default::default(),
            identity_palette,
            scale: scale::Scale::new(format),
            curve: curve::Curve::new(format),
            ao: ao::Ao::new(format),
            tempest: tempest::Tempest::new(format),
            shell: None,
            trim: None,
            water: None,
            water_on: false,
            water_gen: 0,
            water_seen: Default::default(),
            water_eye: Default::default(),
            camera_focus: Default::default(),
            storm: Default::default(),
            ahead: Default::default(),
        };
        r.set_depth_first(device, depthfirst::built_in(&device_info(device)));
        r
    }

    /// Whether the zones' solid layers' depth is drawn before the frame's
    /// colours (`depthfirst`) while Dynamic Lighting is on: where it pays,
    /// unless set. To be set before the lit programs are made; the groups
    /// uploaded before Dynamic Lighting is on are recorded for it in `relight`.
    pub fn set_depth_first(&mut self, device: &wgpu::Device, on: bool) {
        self.first_wanted = on;
        self.depth_first = None;
        if on {
            depthfirst::mark_from_now_on();
        }
        self.make_depth_first(device);
    }

    /// Its programs, made once the lit ones are drawn through: no other frame
    /// has a use for them.
    fn make_depth_first(&mut self, device: &wgpu::Device) {
        if self.first_wanted && self.lit_on && self.depth_first.is_none() {
            #[cfg_attr(target_arch = "wasm32", allow(clippy::let_unit_value))]
            let _lent = self.ahead.lend();
            self.depth_first = Some(depthfirst::DepthFirst::new(device, [&self.frame_layout, &self.material_layout, &self.palette_layout], self.skyglow.is_some(), self.format));
        }
    }

    /// The runs whose depth the last frame drew before its colours.
    pub fn depth_first_drawn(&self) -> u32 {
        self.depth_first.as_ref().map_or(0, |d| d.drawn.get())
    }

    fn texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, src: &Textures) -> Option<wgpu::TextureView> {
        self.texture_shifted(device, queue, id, src).map(|(v, _)| v)
    }

    fn model_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, src: &Textures) -> (Option<(wgpu::TextureView, f32)>, Option<u64>) {
        if id == 0 || !self.model_textures.active() {
            return (self.texture_shifted(device, queue, id, src), None);
        }
        let key = src.key(id);
        // the pack's bound by parts, as near as it is drawn (`detail`), the
        // game's own until one is in
        if self.derived_service && src.part_size(id).is_some() {
            return (self.own_texture(device, queue, id, src), Some(key));
        }
        // a recolour of a pack's stand-in (a dye, a tint, a trim): none of the
        // pack's ways in knows it, and made here it is recoloured at the
        // pack's size and written at once, past the frame's allowance (a
        // crowd's armour: 20 to 40 of 5.3 MiB in one frame, a second and
        // more, Heirloom 4391/4466/4521/4522). The game's own now, the
        // pack's once `make_deferred` reaches it within the allowance.
        if self.derived_service && !self.textures.contains_key(&key) && src.derived(id) && src.own_key(id) != key {
            if !self.model_textures.requested(key) && src.request_model(id, key) {
                return (self.own_texture(device, queue, id, src), Some(key));
            }
            if !self.model_textures.requested(key) && !self.derived.iter().any(|d| d.1 == key) {
                self.derived.push_back((id, key));
            }
            return (self.own_texture(device, queue, id, src), Some(key));
        }
        if self.textures.contains_key(&key) || !(self.model_textures.requested(key) || src.request_model(id, key)) {
            return (self.texture_shifted(device, queue, id, src), None);
        }
        (self.own_texture(device, queue, id, src), Some(key))
    }

    /// The game's own texture for `id`, under its own key: what a model
    /// draws while the pack's waits.
    fn own_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, src: &Textures) -> Option<(wgpu::TextureView, f32)> {
        let native_key = src.own_key(id);
        if let Some(texture) = self.textures.get(&native_key) {
            return texture.clone();
        }
        let levels = src.own_levels(id);
        let texture = if levels.is_empty() {
            None
        } else {
            made_safely(device, || upload_levels(device, queue, &levels)).map(|v| (v, 0.0))
        };
        if texture.is_some() {
            self.texture_alpha.insert(native_key, min_alpha(&levels));
            self.note_mask(native_key, &levels);
        }
        self.textures.insert(native_key, texture.clone());
        texture
    }

    /// The recolours models wait for (`model_texture`) made at the pack's
    /// size, each as `texture_shifted` makes one, while the frame's
    /// allowance has room (8 MiB and 2 ms, one at least, shared with the
    /// stand-ins and model replacements `take_stand_ins` writes), and
    /// handed to the layers waiting for them. `src` is the library the game
    /// draws from in one view: a recolour whose key it does not give (the
    /// other view's, another library's) waits for its own. Called each frame
    /// before models are made; from then on a model's recolour waits for it.
    pub fn make_deferred(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, src: &Textures) {
        self.derived_service = true;
        let mut kept = std::collections::VecDeque::new();
        while let Some((id, key)) = self.derived.pop_front() {
            if self.textures.contains_key(&key) {
                self.model_textures.finish(key);
                continue;
            }
            if !self.model_textures.live(key) {
                // nothing draws it any more
                self.model_textures.forget(key);
                continue;
            }
            if src.key(id) != key || self.upload_budget.remaining() < self.derived_last.max(1) {
                kept.push_back((id, key));
                continue;
            }
            let (bytes, started) = (self.upload_budget.bytes, web_time::Instant::now());
            self.texture_shifted(device, queue, id, src);
            if self.upload_budget.bytes == bytes {
                // the game's own after all (no room in the pack's budget):
                // its time counted still
                self.upload_budget.record(0, started);
            } else {
                self.derived_last = self.upload_budget.bytes - bytes;
            }
            self.model_textures.finish(key);
        }
        self.derived = kept;
        // and the layers bound by parts, by how near they were drawn
        let mut stream = std::mem::take(&mut self.model_textures);
        stream.look_over(self, device, queue, src);
        self.model_textures = stream;
    }

    fn model_alpha(&self, id: i32, src: &Textures, textured: bool, pending: bool) -> u8 {
        if pending {
            return self.texture_alpha.get(&src.own_key(id)).copied().unwrap_or(255);
        }
        if textured { self.alpha_min(id, src) } else { 255 }
    }

    fn layer_group(&self, device: &wgpu::Device, view: &wgpu::TextureView, uniform: &wgpu::Buffer, sampler: usize) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layer"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samplers[sampler]) },
                wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
            ],
        })
    }

    /// `texture`, with how many levels its base is past its surface's
    /// (`level_shift`: 0 but for a pack's larger texture).
    fn texture_shifted(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, src: &Textures) -> Option<(wgpu::TextureView, f32)> {
        if id == 0 {
            return None;
        }
        let key = src.key(id);
        // a stand-in made smaller, or as the game's own, for want of room,
        // that nothing holds now: made again, at its size if there is room
        // (not while the device has just refused one: by the budget's count
        // there is room, and every frame would ask for it again)
        if !self.short_lately() && self.pack.retry(key, pack_limits().budget) {
            self.let_go(key);
        }
        if let Some(t) = self.textures.get(&key) {
            let t = t.clone();
            self.collect(key);
            return t;
        }
        if self.blit.is_none() && pack().is_some() {
            self.blit = Some(standin::Blit::new(device));
        }
        let made = self.make_texture(device, queue, id, key, src);
        self.textures.insert(key, made.clone());
        self.collect(key);
        made
    }

    /// The stand-in under `key`, if it is one, stamped as asked for this
    /// frame and, while a model or group is uploaded, held by it.
    fn collect(&mut self, key: u64) {
        if let Some(h) = self.pack.touch(key)
            && let Some(c) = self.collecting.as_mut()
        {
            c.entry(key).or_insert(h);
        }
    }

    /// The stand-in `id` names, if it is one, held by `m` (a layer or trim
    /// bound to it after `m` was made).
    fn hold_in(&mut self, m: &mut GpuModel, id: i32, src: &Textures) {
        if let Some(h) = self.pack.touch(src.key(id))
            && !m.holds.iter().any(|x| std::sync::Arc::ptr_eq(x, &h))
        {
            m.holds.push(h);
        }
    }

    /// The stand-ins a model or group being uploaded is made with gathered
    /// from now (`end_holds`), any gathering already going on kept aside.
    fn begin_holds(&mut self) -> Option<std::collections::HashMap<u64, packmem::Hold>> {
        self.collecting.replace(Default::default())
    }

    /// The stand-ins gathered since `begin_holds`, the gathering before it
    /// (`outer`) going on with them too.
    fn end_holds(&mut self, outer: Option<std::collections::HashMap<u64, packmem::Hold>>) -> Vec<packmem::Hold> {
        let got = std::mem::replace(&mut self.collecting, outer).unwrap_or_default();
        if let Some(o) = self.collecting.as_mut() {
            for (k, h) in &got {
                o.entry(*k).or_insert_with(|| h.clone());
            }
        }
        got.into_values().collect()
    }

    /// The texture under `key` let go (a stand-in past the budget, nothing
    /// holding it: `packmem`): out of every cache that keeps it, so that its
    /// memory is the GPU's again once the work already recorded with it is
    /// done. Dropped, never destroyed: anything still bound to it keeps it
    /// valid. Asked for again, it is made again.
    fn let_go(&mut self, key: u64) {
        self.pack.remove(key);
        self.textures.remove(&key);
        self.texture_alpha.remove(&key);
        self.stand_ins.remove(&key);
        self.materials.retain(|k, _| k.0 != key);
        // a zone's alone (`detail`): no other cache is given its key
        if detail::is_part(key) {
            return;
        }
        if let Some(b) = self.billboards.as_mut() {
            b.forget_texture(key);
        }
        if let Some(f) = self.fans.as_mut() {
            f.forget_textures();
        }
        if let Some(s) = self.shadows.as_mut() {
            s.forget_texture(key);
        }
    }

    /// Room made in the pack's budget for the stand-in under `key`: the least
    /// recently drawn stand-ins nothing holds let go (`packmem::Budget::make_room`),
    /// then how many levels smaller each way the new one is made to fit
    /// (`bytes(k)` its bytes so), no more than `most`; `None`: the game's own.
    fn room_for(&mut self, key: u64, most: u32, bytes: impl Fn(u32) -> u64) -> Option<u32> {
        let budget = pack_limits().budget.saturating_sub(self.model_textures.reserved_bytes());
        for gone in self.pack.make_room(key, bytes(0), budget) {
            self.let_go(gone);
        }
        self.pack.choose_step(budget, most, bytes)
    }

    /// The texture `texture_shifted` keeps under `key`: a pack's stand-in
    /// within the pack's budget (`PackLimits`; made now at its size and
    /// written once read, `standin`), room made for it by letting go of the
    /// least recently drawn (`packmem`), made a level smaller each way at a
    /// time where what is held fills it, the surface's own only past its own
    /// size; nothing for an id of no levels. A texture the device has no
    /// memory for is the surface's own instead, or nothing (`made_safely`),
    /// never the panic wgpu raises by default.
    fn make_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, key: u64, src: &Textures) -> Option<(wgpu::TextureView, f32)> {
        // a pack's stand-in still being read: its texture made at its size
        // now, the surface's own drawn into it, written over once read
        // (`standin`); asked first, so that a stand-in read meanwhile is
        // still written in
        let pending = src.pending(id, key, self.upload_budget.remaining());
        // a compressed stand-in ready (`packed`): made as it is, its blocks
        // written as they are and charged at their compressed size
        if pending.is_none()
            && self.bc
            && let Some(p) = src.packed(id).filter(|p| p.format.compressed())
            && let Some(made) = self.make_packed(device, queue, key, &p, src.native_size(id))
        {
            return Some(made);
        }
        let started = web_time::Instant::now();
        let mut levels = if pending.is_some() { src.own_levels(id) } else { src.levels(id) };
        if levels.is_empty() {
            self.missing_textures.insert(id);
            return None;
        }
        let native = src.native_size(id);
        // how many levels a stand-in may be made smaller: to its surface's size
        let most = |base: (u32, u32)| level_shift(base, native).max(0.0).floor() as u32;
        // the game's own drawn for want of room: the stand-in's bytes
        let mut reduced = None;
        if let Some(size) = pending.filter(|_| self.blit.is_some()) {
            if let Some(k) = self.room_for(key, most((size.0, size.1)), |k| packmem::bytes(packmem::stepped(size, k))) {
                let made_at = packmem::stepped(size, k);
                let blit = self.blit.as_ref().expect("made above");
                let made = made_safely(device, || standin::placeholder(device, queue, blit, &levels, made_at));
                if let Some((tex, view)) = made {
                    self.pack.insert(key, packmem::bytes(made_at), packmem::bytes(size));
                    // its texels unknown until read: never drawn as one no
                    // texel of which fails its alpha test (Sun Shadows)
                    self.texture_alpha.insert(key, 0);
                    self.stand_ins.insert(key, (tex, made_at, k));
                    return Some((view, level_shift((made_at.0, made_at.1), native)));
                }
                self.ran_out("a texture pack's stand-in");
            }
            // past even its own size, or refused: the surface's own (the
            // stand-in, read, is let go: `take_stand_ins` finds no texture
            // for it), tried again once nothing holds it
            reduced = Some(packmem::bytes(size));
        } else if level_shift((levels[0].width, levels[0].height), native) > 0.0 {
            // a stand-in read already (larger than its surface)
            let size = (levels[0].width, levels[0].height, levels.len() as u32);
            match self.room_for(key, most((size.0, size.1)), |k| packmem::bytes(packmem::stepped(size, k))) {
                Some(k) => {
                    levels = packmem::step_down(levels, k);
                    let made = packmem::bytes((levels[0].width, levels[0].height, levels.len() as u32));
                    self.pack.insert(key, made, packmem::bytes(size));
                }
                None => {
                    levels = src.own_levels(id);
                    reduced = Some(packmem::bytes(size));
                }
            }
        }
        if let Some(want) = reduced {
            // counted as nothing, kept to be tried again (`packmem::Budget::retry`)
            self.pack.insert(key, 0, want);
        }
        if levels.is_empty() {
            self.missing_textures.insert(id);
            return None;
        }
        self.texture_alpha.insert(key, min_alpha(&levels));
        self.note_mask(key, &levels);
        let shift = level_shift((levels[0].width, levels[0].height), native);
        if let Some(view) = made_safely(device, || upload_levels(device, queue, &levels)) {
            if shift > 0.0 {
                self.upload_budget.record(packmem::bytes((levels[0].width, levels[0].height, levels.len() as u32)), started);
            }
            return Some((view, shift));
        }
        self.ran_out("a texture");
        // the surface's own, if that was a stand-in: a far smaller one
        if shift > 0.0 {
            let own = src.own_levels(id);
            if !own.is_empty()
                && let Some(view) = made_safely(device, || upload_levels(device, queue, &own))
            {
                let want = levels.iter().map(|l| u64::from(l.width) * u64::from(l.height) * 4).sum();
                self.pack.insert(key, 0, want);
                self.texture_alpha.insert(key, min_alpha(&own));
                return Some((view, 0.0));
            }
        }
        self.pack.remove(key);
        self.texture_alpha.remove(&key);
        None
    }

    /// A pack's stand-in in its compressed form (`packed`) made a texture of
    /// that form: room made for it as for any (`room_for`), made a level
    /// smaller each way at a time by dropping its first levels where what is
    /// held fills the budget, no smaller than its surface and no further than
    /// its blocks allow (`Packed::droppable`). `None` past that, or refused:
    /// `make_texture` goes on as for an RGBA one (decoded, then smaller still
    /// or the game's own).
    fn make_packed(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: u64, p: &packed::Packed, native: Option<(u32, u32)>) -> Option<(wgpu::TextureView, f32)> {
        let (w, h, _) = p.size();
        let most = (level_shift((w, h), native).max(0.0).floor() as u32).min(p.droppable());
        let k = self.room_for(key, most, |k| p.bytes_without(k))?;
        let q = p.without(k);
        let started = web_time::Instant::now();
        let Some(view) = made_safely(device, || packed::upload(device, queue, &q)) else {
            self.ran_out("a texture pack's compressed stand-in");
            return None;
        };
        self.pack.insert(key, q.bytes(), p.bytes());
        self.upload_budget.record(q.bytes(), started);
        self.texture_alpha.insert(key, p.alpha_min);
        let (qw, qh, _) = q.size();
        Some((view, level_shift((qw, qh), native)))
    }

    /// The device refused `what` for want of memory: the pack's budget
    /// halved (`out_of_memory`), said once a renderer. Once in `SHORT`: a
    /// shortage refuses whatever is asked for next too, and a halving each
    /// would leave the pack nothing for the rest of the run.
    fn ran_out(&mut self, what: &str) {
        if self.short_lately() {
            return;
        }
        self.ran_out_at = Some(web_time::Instant::now());
        let n = out_of_memory();
        // what this renderer has made counts against the smaller budget
        if !self.said_out_of_memory {
            self.said_out_of_memory = true;
            eprintln!("graphics: out of memory making {what} ({n} times this run): a texture pack's budget now {} MB, its textures past it drawn as the game's own", pack_limits().budget >> 20);
        }
    }

    /// Whether the device refused a texture in the last `SHORT`.
    fn short_lately(&self) -> bool {
        self.ran_out_at.is_some_and(|t| t.elapsed() < SHORT)
    }

    /// The stand-ins a pack has read since (`Pack::take_ready`) written over
    /// their textures' placeholders, within the same allowance as direct
    /// uploads. Called once before each frame. How many were written.
    pub fn take_stand_ins(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> usize {
        self.upload_budget = Default::default();
        self.derived_service = false;
        self.model_pack_refresh = true;
        let pack = pack();
        if let Some(p) = pack.as_ref() {
            self.stand_ins_ready.extend(p.take_ready());
            // an earlier pack's stand-ins nothing holds any more let go
            for key in self.pack.stale(p.generation()) {
                self.let_go(key);
            }
            // and the zones' parts no zone has been bound to for a while
            if self.pack.frame() % 64 == 0 {
                for key in self.pack.unused(detail::IDLE).into_iter().filter(|&k| detail::is_part(k)) {
                    self.let_go(key);
                }
            }
        } else {
            // the pack turned off: its memory the card's again (only a
            // pack's textures are counted in `pack`)
            for key in self.pack.stale(0) {
                self.let_go(key);
            }
        }
        let mut model_textures = std::mem::take(&mut self.model_textures);
        model_textures.advance(self, device, queue, pack.as_deref());
        model_textures.turn();
        self.model_textures = model_textures;
        let mut uploaded = 0;
        while let Some((key, _)) = self.stand_ins_ready.front() {
            let key = *key;
            let Some((_, size, _)) = self.stand_ins.get(&key) else {
                self.stand_ins_ready.pop_front();
                continue;
            };
            let bytes = packmem::bytes(*size);
            if bytes > self.upload_budget.remaining() {
                break;
            }
            let (_, levels) = self.stand_ins_ready.pop_front().expect("front checked");
            let (tex, size, k) = self.stand_ins.remove(&key).expect("placeholder checked");
            let started = web_time::Instant::now();
            // made smaller for want of room (`make_texture`): its levels so
            let smaller;
            let levels = match levels.get((k as usize)..).filter(|l| !l.is_empty()) {
                Some(levels) => levels,
                None => {
                    let Some(last) = levels.last() else { continue };
                    smaller = packmem::step_down(vec![last.clone()], k - (levels.len() - 1) as u32);
                    &smaller
                }
            };
            if standin::fits(levels, size) {
                standin::write(queue, &tex, levels);
                self.upload_budget.record(bytes, started);
                uploaded += 1;
            }
        }
        self.publish_pack_memory();
        uploaded
    }

    /// Stand-ins read and not yet written (`take_stand_ins`).
    pub fn stand_ins_waiting(&self) -> usize {
        self.stand_ins_ready.len()
    }

    pub fn stand_in_uploads(&self) -> (u64, web_time::Duration) {
        (self.upload_budget.bytes, self.upload_budget.elapsed)
    }

    /// One existing creature per frame can be rebuilt solely to change packs.
    pub fn take_model_pack_refresh(&mut self) -> bool {
        std::mem::replace(&mut self.model_pack_refresh, false)
    }

    /// The least texel alpha of the texture `id` names in `src` (255 for none
    /// or one not uploaded).
    fn alpha_min(&self, id: i32, src: &Textures) -> u8 {
        if id == 0 { 255 } else { self.texture_alpha.get(&src.key(id)).copied().unwrap_or(255) }
    }

    /// Uploads a model, drawn once per matrix in `instances` (column-major),
    /// with its textures out of `textures` (cached by DictID).
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        m: &esf::Model,
        instances: &[[[f32; 4]; 4]],
        textures: &Textures,
    ) -> GpuModel {
        self.upload_with(device, queue, m, instances, textures, 0.0)
    }

    /// Generated ground geometry is visual only. Never let it shadow the
    /// receiving ground or enter collision and ray acceleration structures.
    pub fn upload_ground(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &esf::Model, textures: &Textures, blades: bool) -> GpuModel {
        let mut gpu = self.upload_with(device, queue, m, &[IDENTITY], textures, if blades { -3.0 } else { -2.0 });
        (gpu.casts, gpu.ground) = (false, true);
        gpu
    }

    /// Uploads a radial flora plant (a flora sprite's model) with room for
    /// `capacity` instances, lit as `VIRStrip6` lights it: no normal and no
    /// vertex colour, the ambient plus the sun and the point light's falloff
    /// each times 0.15, the falloff's distance in the plant's own space; the
    /// vertex alpha is the plant's fade, an instance's static-light alpha
    /// (`set_static_lights`). Draw its instances with `Draw::Instances`.
    pub fn upload_flora(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &esf::Model, capacity: usize, textures: &Textures) -> GpuModel {
        self.upload_with(device, queue, m, &vec![IDENTITY; capacity.max(1)], textures, 1.0)
    }

    fn upload_with(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        m: &esf::Model,
        instances: &[[[f32; 4]; 4]],
        textures: &Textures,
        layer_kind: f32,
    ) -> GpuModel {
        let outer = self.begin_holds();
        let verts = vertices_of(m);
        // on a device that traces: read by its bottom level, and posed by
        // the skinning pass (`rt`)
        let traced = if self.rt_device { wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::STORAGE } else { wgpu::BufferUsages::empty() };
        let vertices = device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("vertices"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX | traced,
        });
        let identity = [IDENTITY; MAX_BONES];
        let palette = device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("palette"),
            contents: bytemuck::cast_slice(&identity),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let palette_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("palette"),
            layout: &self.palette_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: palette.as_entire_binding() }],
        });
        let mut batches = Vec::new();
        let mut cut = Vec::new();
        let mut look = Vec::new();
        for b in &m.batches {
            if b.indices.is_empty() {
                continue;
            }
            let mut passes = Vec::new();
            for l in layers_of(b) {
                let (texture, pending) = self.model_texture(device, queue, l.texture, textures);
                let (view, shift) = texture.unzip();
                let (blend, mut base, si) = layer_state(l, view.is_some() || pending.is_some());
                base.flags[2] += shift.unwrap_or(0.0);
                base.flags[3] = layer_kind;
                let uniform = device.buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("layer"),
                    contents: bytemuck::bytes_of(&base),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
                let bg = self.layer_group(device, view.as_ref().unwrap_or(&self.white), &uniform, si);
                let alpha_min = self.model_alpha(l.texture, textures, view.is_some(), pending.is_some());
                let upgrade = pending.map(|key| self.wait_for(device, queue, l.texture, key, &uniform, si, base.flags[2], blend == 0, textures));
                passes.push(Pass { blend, bg, uniform, base, texture: l.texture, sampler: si, made: (base.uv0, base.uv1, si), shift: shift.unwrap_or(0.0), alpha_min, upgrade });
            }
            if self.rt_device {
                let layers: Vec<(usize, bool, esf::Layer)> = passes.iter().zip(layers_of(b)).map(|(p, l)| (p.blend, p.solid(), l.clone())).collect();
                cut.push(self.rt_cut_of(&b.indices, &layers, &verts, textures));
                look.push(self.rt_look_of(&layers, textures));
            }
            let indices = device.buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("indices"),
                contents: bytemuck::cast_slice(&b.indices),
                usage: wgpu::BufferUsages::INDEX | (traced & wgpu::BufferUsages::BLAS_INPUT),
            });
            batches.push((indices, b.indices.len() as u32, passes, b.lod));
        }
        let joined = (batches.len() > 1 && layer_kind == 0.0).then(|| {
            let drawn: Vec<&esf::Batch> = m.batches.iter().filter(|b| !b.indices.is_empty()).collect();
            let mut order: Vec<usize> = (0..drawn.len()).collect();
            order.sort_by_key(|&i| drawn[i].lod);
            let mut all: Vec<u32> = Vec::with_capacity(drawn.iter().map(|b| b.indices.len()).sum());
            let mut at = vec![0..0; drawn.len()];
            for i in order {
                let start = all.len() as u32;
                all.extend_from_slice(&drawn[i].indices);
                at[i] = start..all.len() as u32;
            }
            let buf = device.buffer_init(&wgpu::util::BufferInitDescriptor { label: Some("joined indices"), contents: bytemuck::cast_slice(&all), usage: wgpu::BufferUsages::INDEX });
            (buf, at)
        });
        let lo = m.pos.iter().fold(Vec3::splat(f32::MAX), |a, p| a.min(Vec3::from(*p)));
        let hi = m.pos.iter().fold(Vec3::splat(f32::MIN), |a, p| a.max(Vec3::from(*p)));
        let instance_buf = device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instances"),
            contents: bytemuck::cast_slice(instances),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let statics = device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("static lights"),
            contents: bytemuck::cast_slice(&vec![[0.0f32, 0.0, 0.0, 1.0]; instances.len().max(1)]),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let holds = self.end_holds(outer);
        GpuModel {
            vertices,
            palette,
            palette_bg,
            skinned: m.skinned,
            instances: instance_buf,
            statics,
            instance_count: instances.len() as u32,
            batches,
            joined,
            bounds: (lo, hi),
            sky: false,
            visible: true,
            passes_used: usize::MAX,
            level: Some(0),
            lod_dists: m.lod_dists.clone(),
            baked: false,
            ground: false,
            casts: true,
            world: std::cell::Cell::new(sunshadow::world_box((lo, hi), m.skinned, instances)),
            core: std::cell::Cell::new(sunshadow::world_box((lo, hi), false, instances)),
            shell: None,
            trim: None,
            holds,
            mats: std::cell::RefCell::new(if self.rt_device { instances.to_vec() } else { Vec::new() }),
            rt: std::cell::RefCell::new(None),
            weighted: m.weights.iter().any(|w| w.iter().any(|&x| x > 0)),
            cut,
            look,
            gone: Default::default(),
            pose: m.skinned.then(|| std::cell::RefCell::new(Pose::of(&verts, instances))),
            kept: Default::default(),
        }
    }

    /// Lets go of every texture uploaded so far, and destroys them: for a
    /// renderer that draws one thing after another and keeps nothing from
    /// one to the next (the map's tiles), its models drawn with them already
    /// submitted and let go too (`GpuModel::destroy`). A destroyed texture's
    /// memory is the GPU's again once the work submitted with it is done; one
    /// only dropped waits for the page's garbage collector in a browser.
    pub fn forget_textures(&mut self) {
        for (view, _) in self.textures.values().flatten() {
            view.texture().destroy();
        }
        self.textures.clear();
        self.pack.clear();
        self.missing_textures.clear();
        self.materials.clear();
    }

    /// The textures this renderer keeps, as `(textures, bytes, of them a
    /// pack's larger than their surfaces: count, bytes)`: each at 4 bytes a
    /// texel over its levels (`TEXTURE_FORMAT`).
    pub fn texture_memory(&self) -> (usize, u64, usize, u64) {
        let (mut n, mut bytes, mut pn, mut pbytes) = (0, 0, 0, 0);
        for (view, shift) in self.textures.values().flatten() {
            let b = texture_bytes(view.texture());
            n += 1;
            bytes += b;
            if *shift > 0.0 {
                pn += 1;
                pbytes += b;
            }
        }
        (n, bytes, pn, pbytes)
    }

    /// What the pack's stand-ins take now against the budget (`packmem`).
    pub fn pack_memory(&self) -> packmem::PackMemory {
        self.pack.memory(pack_limits().budget)
    }

    /// `pack_memory` made what `render::pack_memory` says (for the Textures
    /// page): the game's renderer's, each frame (`take_stand_ins`).
    pub fn publish_pack_memory(&self) {
        *PACK_MEMORY.lock().unwrap_or_else(|e| e.into_inner()) = self.pack_memory();
    }

    /// The kept buffers of the particles' and strips' slots, in bytes
    /// (`billboard`).
    pub fn billboard_memory(&self) -> u64 {
        self.billboards.as_ref().map_or(0, |b| b.kept_bytes())
    }

    /// What a layer waiting for the pack's texture `id` (`key`) is bound
    /// through: by parts where it is so bound, one that is in at once.
    #[allow(clippy::too_many_arguments)]
    fn wait_for(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, key: u64, uniform: &wgpu::Buffer, si: usize, lod: f32, opaque: bool, src: &Textures) -> modeltex::Upgrade {
        let native = src.native_size(id);
        let Some((full, n)) = src.part_size(id).filter(|_| self.derived_service).zip(native) else {
            return self.model_textures.register(key, native, uniform, si, lod);
        };
        let most = detail::most_skipped(full, n);
        let layer = self.model_textures.register_parts(id, key, (most, lod + level_shift((full.0, full.1), native)), opaque, native, uniform, si, lod);
        let found = (0..=most).find_map(|s| Some((s, detail::part_key(key, s), self.textures.get(&detail::part_key(key, s))?.clone()?)));
        if let Some((s, at, (view, shift))) = found {
            let bg = self.layer_group(device, &view, uniform, si);
            let offset = std::mem::offset_of!(LayerUniform, flags) + 2 * size_of::<f32>();
            queue.write_buffer(uniform, offset as u64, bytemuck::bytes_of(&(lod + shift)));
            let alpha = self.texture_alpha.get(&at).copied().unwrap_or(0);
            let hold = self.pack.touch(at);
            self.model_textures.bind_now(&layer, modeltex::Binding { bg, shift, alpha, hold, skip: Some(s) });
        }
        layer
    }

    /// What the texture under `key` (`TextureSource::key`) was made as: None
    /// never asked for, `Some(false)` asked for and nothing, `Some(true)` a
    /// texture.
    pub fn texture_made(&self, key: u64) -> Option<bool> {
        self.textures.get(&key).map(Option::is_some)
    }

    /// Re-points one layer pass of one batch, as `VIAtmosphere` changes the
    /// sky's materials: its texture (rebound when it changes), blend mode and
    /// colour (0..1, alpha included).
    #[allow(clippy::too_many_arguments)]
    /// A layer pass as a material has it this frame: its texture, blend mode
    /// and colour (`rgba`), and its UV mapping, the one pass `uv` of the
    /// batch was made with (`VIMaterial::CopyLayer` carries a layer's
    /// transform, wrap and scroll with it), or with `None` a fresh layer's
    /// (`SetNumLayers`: identity, no scroll). The scroll's phase is the
    /// mapping's own, rate × time, as a copied offset keeps it.
    #[allow(clippy::too_many_arguments)]
    pub fn set_layer(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &mut GpuModel, batch: usize, pass: usize, texture: i32, blend: usize, rgba: [f32; 4], uv: Option<usize>, textures: &Textures) {
        let Some(ps) = m.batches.get(batch).map(|b| &b.2) else { return };
        let Some(p) = ps.get(pass) else { return };
        let (uv0, uv1, si) = uv.and_then(|u| ps.get(u)).map_or(FRESH_UV, |src| src.made);
        let rebind = p.texture != texture || p.sampler != si;
        let (binding, pending) = if rebind { self.model_texture(device, queue, texture, textures) } else { (None, None) };
        let (view, shift) = binding.unzip();
        let alpha_min = self.model_alpha(texture, textures, view.is_some(), pending.is_some());
        if rebind && view.is_some() {
            self.hold_in(m, texture, textures);
        }
        let Some(p) = m.batches.get_mut(batch).and_then(|b| b.2.get_mut(pass)) else { return };
        if rebind {
            let shift = shift.unwrap_or(0.0);
            p.base.flags[2] += shift - p.shift;
            p.shift = shift;
            p.bg = self.layer_group(device, view.as_ref().unwrap_or(&self.white), &p.uniform, si);
            let (uniform, lod) = (p.uniform.clone(), p.base.flags[2]);
            let upgrade = pending.map(|key| self.wait_for(device, queue, texture, key, &uniform, si, lod, blend == 0, textures));
            let Some(p) = m.batches.get_mut(batch).and_then(|b| b.2.get_mut(pass)) else { return };
            p.upgrade = upgrade;
            p.texture = texture;
            p.sampler = si;
            p.base.flags[0] = (view.is_some() || pending.is_some()) as i32 as f32;
            p.alpha_min = alpha_min;
        }
        let Some(p) = m.batches.get_mut(batch).and_then(|b| b.2.get_mut(pass)) else { return };
        p.blend = blend.min(4);
        p.base.flags[1] = blend_flag(p.blend);
        p.base.tint = rgba;
        (p.base.uv0, p.base.uv1) = (uv0, uv1);
        queue.write_buffer(&p.uniform, 0, bytemuck::bytes_of(&p.bound_uniform()));
    }

    /// Sets every layer's colour to `rgb` (0..1), keeping each layer's own
    /// alpha (`VIAtmosphere::SetSkyColor`).
/// Improved Sky's cloud layer (`skyglow::Clouds`, `None` none): its
    /// texture bound when it changes.
    pub fn set_sky_clouds(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, clouds: Option<skyglow::Clouds>, textures: &Textures) {
        let Some(sky) = self.skyglow.as_mut() else { return };
        let Some(c) = clouds else {
            sky.clouds = None;
            return;
        };
        if let Some((old, _)) = sky.clouds.as_mut().filter(|(o, _)| o.texture == c.texture) {
            *old = c;
            return;
        }
        let view = self.texture_shifted(device, queue, c.texture, textures);
        let group = self.skyglow.as_ref().zip(view).map(|(sky, (view, _))| (c, self.layer_group(device, &view, &sky.layer_buf, 0)));
        if let Some(sky) = self.skyglow.as_mut() {
            sky.clouds = group;
        }
    }

    pub fn set_layer_rgb(&self, queue: &wgpu::Queue, m: &GpuModel, rgb: Vec3) {
        for (_, _, passes, _) in &m.batches {
            for p in passes {
                let mut u = p.bound_uniform();
                u.tint = [rgb.x, rgb.y, rgb.z, p.base.tint[3]];
                queue.write_buffer(&p.uniform, 0, bytemuck::bytes_of(&u));
            }
        }
    }

    /// The font labels are drawn in.
    pub fn set_font(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, font: &esf::font::Font) {
        self.text = Some(text::Text::new(device, queue, self.format, DEPTH_FORMAT, font));
    }

    /// The name plates (`text.plates`), into the scene at their anchors'
    /// depths, depth-tested against what `draw` drew and not writing it, as
    /// the font's material draws them (`VIRFont`: Z test on, alpha blended,
    /// so its TEST keeps colour only). `VIScene::Render` draws them after
    /// the world and before the particles, the shadows, the spell lightning,
    /// the trails and the weather, which blend over them: call it after
    /// `draw_fans` and before `draw_billboards`.
    pub fn draw_plates(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32)) {
        let Some(t) = self.text.as_ref().filter(|t| !t.plates.is_empty() || !t.standing.is_empty()) else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("plates"),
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
        t.draw_plates(device, &mut pass, size);
    }

    /// The labels, over what `draw` drew (depth-tested against it, not
    /// writing it), then the overlay (`set_overlay`), then the 2D layer.
    /// `size` is the target's, in pixels.
    pub fn draw_text(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32)) {
        self.text_pass(device, encoder, target, depth, size, true, true);
    }

    /// `draw_text` in two passes with `between` drawn between them: the
    /// labels and the overlay, then `between`'s (a piece of the HUD another
    /// layer draws, the minimap: over the names, under the HUD and its
    /// windows), then the 2D layer's quads.
    pub fn draw_text_around(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), between: impl FnOnce(&mut wgpu::CommandEncoder)) {
        self.text_pass(device, encoder, target, depth, size, true, false);
        between(encoder);
        self.text_pass(device, encoder, target, depth, size, false, true);
    }

    /// The text pass: the labels and the overlay (`over`), the 2D layer's
    /// quads (`hud`).
    #[allow(clippy::too_many_arguments)]
    fn text_pass(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), over: bool, hud: bool) {
        let labels = self.text.as_ref().filter(|t| over && !t.labels.is_empty());
        // (the rings lie in the world: not in a layer apart from it)
        let overlay = self.overlay.as_ref().filter(|o| over && !ui::is_covering() && !o.is_empty());
        let quads = self.ui.as_ref().filter(|u| hud && !u.quads.is_empty());
        if labels.is_none() && overlay.is_none() && quads.is_none() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("text"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(t) = labels {
            t.draw(device, &mut pass, size);
        }
        if let Some(o) = overlay {
            o.draw(&mut pass);
        }
        if let Some(u) = quads {
            u.draw_unlifted(device, &mut pass, size);
        }
    }

    /// Gives `m` (uploaded from `model`) an aura shell in `color` over the
    /// whole of it (`shell`: its mesh again, pushed out along its normals,
    /// drawn additively as a rim after its blended layers), or with `None`
    /// takes its shell away.
    pub fn set_shell(&mut self, device: &wgpu::Device, m: &mut GpuModel, model: &esf::Model, color: Option<[u8; 3]>) {
        let parts: Vec<shell::PartOf> = color.map(|color| shell::PartOf { color, batches: None, dark: false }).into_iter().collect();
        self.set_shells(device, m, model, &parts);
    }

    /// Gives `m` (uploaded from `model`) an aura shell in `parts`, each over
    /// some of its batches in a colour of its own (a worn piece's), or with
    /// none takes its shell away. The pipeline is made at the first shell; a
    /// page whose WebGL2 refuses it draws none.
    pub fn set_shells(&mut self, device: &wgpu::Device, m: &mut GpuModel, model: &esf::Model, parts: &[shell::PartOf]) {
        if parts.is_empty() {
            m.shell = None;
            return;
        }
        if self.shell.is_none() && !self.refused.contains(&SHELL) {
            let (frame, palette, format) = (&self.frame_layout, &self.palette_layout, self.format);
            self.shell = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, SHELL, || Some(shell::Pipeline::new(device, frame, palette, format)));
        }
        m.shell = self.shell.as_ref().and_then(|p| p.shell(device, model, m.bounds, parts));
    }

    /// Gives `m` (uploaded from `model`) its armour trims' auras in `trims`
    /// (`trimglow`: each the trim of some of its batches lit in a colour, or
    /// darkened), their masks out of `textures`; with none (or none whose
    /// mask resolves) takes them away. The pipelines are made at the first
    /// trim; a page whose WebGL2 refuses them draws none.
    pub fn set_trims(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, m: &mut GpuModel, model: &esf::Model, trims: &[trimglow::TrimOf], textures: &Textures) {
        m.trim = None;
        if trims.iter().all(|t| t.batches.is_empty()) {
            return;
        }
        if self.trim.is_none() && !self.refused.contains(&TRIM) {
            let (frame, material, palette, format) = (&self.frame_layout, &self.material_layout, &self.palette_layout, self.format);
            self.trim = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, TRIM, || Some(trimglow::Pipeline::new(device, frame, material, palette, format)));
        }
        let Some(p) = self.trim.take() else { return };
        // a mask of a pack's stand-in, a recolour as a dye's is: the game's
        // own now and the pack's once `make_deferred` reaches it, as a
        // model's layers (`model_texture`)
        let mut waits = std::collections::HashMap::new();
        let mut views = std::collections::HashMap::new();
        for (_, id, _) in trimglow::by_mask(trims) {
            if views.contains_key(&id) {
                continue;
            }
            let key = textures.key(id);
            let view = if self.derived_service && !self.textures.contains_key(&key) && textures.derived(id) && textures.own_key(id) != key {
                if !self.model_textures.requested(key) && !textures.request_model(id, key) && !self.derived.iter().any(|d| d.1 == key) {
                    self.derived.push_back((id, key));
                }
                waits.insert(id, key);
                self.own_texture(device, queue, id, textures).map(|(v, _)| v)
            } else {
                self.hold_in(m, id, textures);
                self.texture(device, queue, id, textures)
            };
            views.insert(id, view);
        }
        m.trim = p.trim(device, &self.material_layout, &self.samplers[0], model, m.bounds, trims, |id| views.get(&id).cloned().flatten());
        if let Some(t) = m.trim.as_mut() {
            for part in &mut t.parts {
                if let Some(&key) = waits.get(&part.mask) {
                    part.upgrade = Some(self.model_textures.register_trim(key, &part.uniform));
                }
            }
        }
        self.trim = Some(p);
    }

    /// The skin palette for a skinned model: one matrix per skeleton node
    /// (`VIHSprite::SetBlendMatrices`), as column-major arrays.
    pub fn set_palette(&self, queue: &wgpu::Queue, m: &GpuModel, palette: &[[[f32; 4]; 4]]) {
        let n = palette.len().min(MAX_BONES);
        self.held.borrow_mut().write(queue, &m.palette, 0, bytemuck::cast_slice(&palette[..n]), Some(&m.gone));
        if let Some(p) = &m.pose {
            let mut p = p.borrow_mut();
            for (k, a) in palette[..n].iter().enumerate() {
                p.palette[k] = Mat4::from_cols_array_2d(a);
            }
            p.found = None;
        }
    }

    /// Sets a model's instances' static lights (as many as it has).
    pub fn set_static_lights(&self, queue: &wgpu::Queue, m: &GpuModel, lights: &[[f32; 4]]) {
        let n = lights.len().min(m.instance_count as usize);
        self.held.borrow_mut().write(queue, &m.statics, 0, bytemuck::cast_slice(&lights[..n]), Some(&m.gone));
    }

    /// `set_instances` and `set_static_lights` of a model `Draw::Instances`
    /// alone draws (the flora, thousands of plants a frame): without the
    /// bounds and the copy of the places that `set_instances` keeps, which
    /// only `Draw::Model`'s culling, its shadows and its tracing read.
    pub fn set_plants(&self, queue: &wgpu::Queue, m: &GpuModel, places: &[[[f32; 4]; 4]], fades: &[[f32; 4]]) {
        let n = places.len().min(fades.len()).min(m.instance_count as usize);
        let mut held = self.held.borrow_mut();
        held.write(queue, &m.instances, 0, bytemuck::cast_slice(&places[..n]), Some(&m.gone));
        held.write(queue, &m.statics, 0, bytemuck::cast_slice(&fades[..n]), Some(&m.gone));
    }

    /// From now until they are sent (`send_writes_in`, `send_writes`), the
    /// models' palettes, instances and static lights set (`set_palette`,
    /// `set_instances`, `set_static_lights`), and the groups' members'
    /// instances (`set_group_instances`), are held, then sent together:
    /// one staging buffer and a copy each, where `Queue::write_buffer` makes
    /// and frees a staging buffer for every write (`held`). Not on a page's
    /// WebGL2: there they are written at once, as ever. Until then work that
    /// draws them is submitted only after them (`send_writes_in`).
    pub fn hold_writes(&self) {
        self.held.borrow_mut().hold();
    }

    /// Sends the writes held since `hold_writes` as the first commands of
    /// `encoder` (the frame's own, or one submitted before it that draws the
    /// models written), before anything it draws: every one in place, in its
    /// order, as its work begins. Nothing may write the models' buffers
    /// another way until `encoder` is submitted. From then on writes are made
    /// at once again. Returns how many were sent.
    pub fn send_writes_in(&self, device: &wgpu::Device, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder) -> usize {
        self.held.borrow_mut().send_in(device, queue, encoder)
    }

    /// Sends the writes held since `hold_writes` in a submission of their own,
    /// now: every one in place, in its order, before any work submitted
    /// after (a frame that ends before it draws). From then on writes are
    /// made at once again. Returns how many were sent.
    pub fn send_writes(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> usize {
        self.held.borrow_mut().send(device, queue)
    }

    /// Moves a model's instances (as many as it was uploaded with).
    pub fn set_instances(&self, queue: &wgpu::Queue, m: &GpuModel, instances: &[[[f32; 4]; 4]]) {
        let n = instances.len().min(m.instance_count as usize);
        self.held.borrow_mut().write(queue, &m.instances, 0, bytemuck::cast_slice(&instances[..n]), Some(&m.gone));
        if self.rt_device {
            let mut mats = m.mats.borrow_mut();
            mats.clear();
            mats.extend_from_slice(&instances[..n]);
        }
        m.world.set(sunshadow::world_box(m.bounds, m.skinned, &instances[..n]));
        m.core.set(sunshadow::world_box(m.bounds, false, &instances[..n]));
        if let Some(p) = &m.pose {
            let mut p = p.borrow_mut();
            p.instances[..n].copy_from_slice(&instances[..n]);
            p.found = None;
        }
    }

    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        view: &View,
        items: &[Draw],
    ) {
        self.draw_in(queue, encoder, target, depth, view, items, None);
    }

    /// What is drawn from here on is view `k` of the `n` one frame is drawn
    /// in, an eye each; (0, 1) unless set. The first alone begins a frame (the
    /// pack's budget, the layers' clock), what is queued for a frame (`strips`,
    /// `set_decor`) is let go by the last, and none reads the frame back
    /// (`fog16`). Each writes the same uniforms: submit one before the next.
    /// The shadow maps are drawn with the first, for all: `sees` is the view
    /// and projection of what they see together (`View::eye` the same in each).
    pub fn set_eye(&mut self, k: u32, n: u32, sees: Option<Mat4>) {
        self.eyes_see = sees.filter(|_| n > 1);
        if n <= 1 {
            self.eye_time = None;
        } else if k == 0 {
            self.eye_time = Some(self.start.elapsed().as_secs_f32());
        }
        self.eye_pass = (k, n);
    }

    /// Whether no other view of this frame is drawn after this one.
    pub(crate) fn last_eye(&self) -> bool {
        self.eye_pass.0 + 1 >= self.eye_pass.1
    }

    /// The format of the targets drawn into.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// The layers' scroll clock, in seconds.
    fn time(&self) -> f32 {
        self.scroll_time.or(self.eye_time).unwrap_or_else(|| self.start.elapsed().as_secs_f32())
    }

    /// The same in doubles.
    fn clock(&self) -> f64 {
        self.scroll_time.or(self.eye_time).map_or_else(|| self.start.elapsed().as_secs_f64(), f64::from)
    }

    /// How far the waves carry the body `id` afloat in the water, its feet at
    /// `at`, up or down now (0 for one that is not, with no waves, or with
    /// Improved Water off).
    pub fn water_lift(&self, id: u32, at: glam::Vec3) -> f32 {
        let Some(&(_, much)) = self.ripples.afloat.iter().find(|a| a.0 == id) else { return 0.0 };
        self.sea.as_ref().filter(|_| self.water_on).map_or(0.0, |s| s.lift(at, self.water_eye.get(), self.clock()) * much)
    }

    /// `draw` into the rectangle `rect` of the target (x, y, width, height in
    /// its pixels), as `VIRaster::Viewport` puts a window's 3D into part of
    /// the screen: what the target holds is kept (no clear), depth is cleared,
    /// the view's projection fills the rectangle and nothing is drawn outside it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_viewport(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, view: &View, items: &[Draw], rect: [u32; 4]) {
        self.draw_in(queue, encoder, target, depth, view, items, Some(rect));
    }

    /// What lies flat before one eye's finished world: the overlay
    /// (`set_overlay`), then `quads` of the 2D layer's textures, as `draw_text`
    /// draws them over a whole frame.
    pub fn draw_before_eye(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), quads: &[ui::Quad]) {
        let overlay = self.overlay.as_ref().filter(|o| !o.is_empty());
        let ui = self.ui.as_ref().filter(|_| !quads.is_empty());
        if overlay.is_none() && ui.is_none() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("before an eye"),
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
        if let Some(o) = overlay {
            o.draw(&mut pass);
        }
        if let Some(u) = ui {
            u.draw_quads(device, &mut pass, size, quads);
        }
    }

    /// The 2D layer's quads in `range` alone, over what the target holds
    /// (a window's quads under its 3D, then over it: `ui::Ui::split`).
    pub fn draw_ui(&self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, size: (u32, u32), range: std::ops::Range<usize>) {
        let Some(u) = self.ui.as_ref().filter(|u| !u.quads.is_empty()) else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui part"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        u.draw_range(device, &mut pass, size, range);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_in(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, view: &View, items: &[Draw], rect: Option<[u32; 4]>) {
        // a new frame for the pack's budget, and every stand-in the models
        // and groups drawn hold stamped as drawn in it (`packmem`)
        if self.eye_pass.0 == 0 {
            self.pack.next_frame();
        }
        let frame = self.pack.frame();
        for item in items {
            let holds = match item {
                Draw::Model(m) | Draw::Instances(m, _) => &m.holds,
                Draw::Group(g) => &g.holds,
            };
            let parts: &[packmem::Hold] = if let Draw::Group(g) = item { &g.part_holds } else { &[] };
            for h in holds.iter().chain(parts) {
                h.store(frame, std::sync::atomic::Ordering::Relaxed);
            }
        }
        // (and what the models keep for passes that no longer draw them)
        if self.keeps {
            for item in items {
                if let Draw::Model(m) = item {
                    bundles::let_go(m, frame);
                }
            }
        }
        // where the world is seen from, for the zones' textures (`detail`),
        // and how near each layer of the models is drawn, for theirs
        let cos = view.camera.as_ref().and_then(|(proj, _)| detail::widest(proj));
        if let Some(cos) = cos.filter(|_| items.iter().any(|i| matches!(i, Draw::Group(_)))) {
            self.sweep.eye.set(Some((view.eye, cos)));
        }
        if self.model_textures.active() {
            for item in items {
                let (m, near) = match item {
                    Draw::Model(m) if m.visible => (m, m.world.get().zip(cos).filter(|_| !m.sky).map_or(0.0, |((lo, hi), cos)| view.eye.clamp(lo.min(hi), hi.max(lo)).distance(view.eye) * cos)),
                    Draw::Instances(m, _) => (m, 0.0),
                    _ => continue,
                };
                for slot in m.batches.iter().flat_map(|b| &b.2).filter_map(|p| p.upgrade.as_ref()) {
                    slot.seen(near);
                }
            }
        }
        // The view-projection for positions taken from the eye (shader.wgsl,
        // vs_main), as every pass that draws the world's frame has it
        // (`View::from_eye`).
        let rel = view.from_eye().as_dmat4();
        // Improved Sky (`skyglow`): the world's frame only, under a sky
        let sky_look = skyglow::look().filter(|_| self.skyglow.is_some() && view.sky_view_proj.is_some() && rect.is_none());
        if rect.is_none() {
            let storm = view.fog.filter(|_| view.storm_fog > 0.0).map(|(n, f, c)| (n, f.max(n + 1e-3), view.storm_fog.min(1.0), c));
            // (and in the water behind its haze: what of it there is at 45)
            let deep = self.under.filter(|_| self.draws_undersea()).map(|u| {
                let [_, deep, shallow] = undersea::haze(&u, view).map(|c| Vec3::new(c[0], c[1], c[2]));
                (0.0, 45.0, 0.85, deep.lerp(shallow, 0.3))
            });
            self.storm.set(storm.or(deep));
        }
        let time = self.time();
        let uniform = FrameUniform {
            view_proj: rel.as_mat4().to_cols_array_2d(),
            // w: the mip levels and Texture Filtering (`texel_mode`)
            eye: view.eye.extend(texel_mode()).to_array(),
            // w: 1 HDR Lighting (lit.wgsl's `lit_range`)
            sun_dir: view.sun_dir.normalize().extend(hdr() as i32 as f32).to_array(),
            sun: view.sun.extend(time).to_array(),
            // w: Improved Sky's strength and how clear (`skyglow::frame_word`)
            ambient: view.ambient.extend(skyglow::frame_word(sky_look)).to_array(),
            fog_color: match view.fog {
                Some((_, _, c)) => c.extend(1.0).to_array(),
                None => [0.0; 4],
            },
            fog: {
                // z: how far Advanced Weather's snow hides the zones' decals,
                // fog or none
                let under = if rect.is_none() { self.tempest.decals_under() } else { 0.0 };
                match view.fog {
                    Some((n, f, _)) => [n, f.max(n + 1e-3), under, view.storm_fog.clamp(0.0, 1.0)],
                    None => [0.0, 1.0, under, 0.0],
                }
            },
            point: match view.point {
                Some((p, r, _)) => p.extend(r).to_array(),
                None => [0.0; 4],
            },
            // w: integer part Material Detail, fractional part rain / 4.
            // No new bindings or shader layouts, including on WebGL.
            point_color: view.point.map_or(glam::Vec3::ZERO, |(_, _, c)| c)
                .extend(if rect.is_none() { self.material_detail as i32 as f32 + self.wetness.clamp(0.0, 1.0) * 0.25 } else { 0.0 }).to_array(),
        };
        pieces::write(queue, &self.frame_buf, 0, bytemuck::bytes_of(&uniform));
        if let Some(vp) = view.sky_view_proj {
            // the sky's view has no translation: its eye is the origin
            let mut sky = FrameUniform { view_proj: vp.to_cols_array_2d(), eye: [0.0, 0.0, 0.0, uniform.eye[3]], ..uniform };
            // the dome as the game draws it: Improved Sky's pass shades it after
            sky.ambient[3] = 0.0;
            if let (Some(l), Some(glow)) = (&sky_look, &self.skyglow) {
                glow.write(queue, vp, l, time);
            }
            // the dome is fogged by its share below, never by its distance
            sky.fog[3] = 0.0;
            // a storm's share of the fog's colour by elevation (fog.w 2,
            // `storm_sky_share`): low, where what the storm's far plane left
            // out stood, as much as the fog is the storm's (all of it in a
            // storm); its share overhead; without a storm, a share at every
            // depth (the linear fog over a span so long the dome's few units
            // are nothing in it)
            if let (Some((_, _, c)), s) = (view.fog, view.sky_fog.clamp(0.0, 1.0)) {
                let storm = view.storm_fog.clamp(0.0, 1.0);
                if storm > 0.0 {
                    sky.fog = [0.0, 1.0, s, 2.0 + storm.max(s)];
                    sky.fog_color = c.extend(1.0).to_array();
                } else if s > 0.0 {
                    sky.fog = sky_fog_span(s);
                    sky.fog_color = c.extend(1.0).to_array();
                }
            }
            pieces::write(queue, &self.sky_frame_buf, 0, bytemuck::bytes_of(&sky));
        }
        // Traced Light reads and writes its light for the world's frame only
        // (`rtgi`), not a window's 3D drawn into part of the target
        if let Some(g) = self.gi_gpu() {
            g.main.set(rect.is_none());
        }
        // Sun Shadows: the frame's casters into their map before the world,
        // and the world drawn through their pipelines while the sun casts
        // (`sunshadow`)
        let sun = match (view.lights.as_ref(), self.sun_drawn()) {
            // (drawn with the first eye, for all of them: `set_eye`)
            (Some(_), Some((_, s))) if self.eye_pass.0 > 0 => self.eyes_sun.get().then_some(s),
            (Some(_), Some((_, s))) if s.draw(self, queue, encoder, view, items) => Some(s),
            _ => None,
        };
        if self.eye_pass.0 == 0 {
            self.eyes_sun.set(sun.is_some());
        }
        // Light Shadows: the frame's lights' maps, and the world drawn
        // through their receivers (with the sun's map too while Sun Shadows
        // are on, whose sun term is the strip programs' alone in a frame the
        // sun casts nothing: by night)
        let points = match (view.lights.as_ref(), self.points_drawn()) {
            (Some(_), Some(p)) if self.eye_pass.0 > 0 => Some(p),
            (Some(_), Some(p)) => {
                p.draw(self, queue, encoder, view, items, self.time());
                if sun.is_none()
                    && let Some((_, s)) = self.sun_drawn()
                {
                    s.unshadowed(queue);
                }
                Some(p)
            }
            _ => None,
        };
        // the shadow maps' last, then each half of the models, are pieces of
        // their own (`pieces`)
        pieces::cut(encoder, 0);
        // Advanced Weather's ground after the opaque half (`tempest`), which is
        // then drawn into the storm's own texture and the frame from that
        let storm = rect.is_none() && self.tempest.take(depth);
        let staged = if storm { self.tempest.stage(rel) } else { None };
        let solid = staged.unwrap_or(target);
        let planes = frustum(view.view_proj);
        let shown = |r: &&Run| r.bounds.is_some_and(|b| in_view(&planes, b));
        let lit = self.lit.as_ref().filter(|_| self.lit_on && view.lights.is_some());
        let shade = match (lit, sun, points) {
            (None, _, _) => Shade::Ps2,
            (Some(_), _, Some(p)) => match (self.sun_drawn(), p.with_sun.as_ref()) {
                (Some(_), Some(w)) => Shade::Points(w, true),
                _ => Shade::Points(&p.receivers, false),
            },
            (Some(_), Some(s), None) => Shade::Sun(s),
            (Some(l), None, None) => Shade::Lit(l),
        };
        // the zones' solid layers' depth, where that is drawn first
        let first = self.depth_first.as_ref().filter(|d| rect.is_none() && d.draw(self, encoder, depth, shade, sun.is_some(), items, &planes));
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("models"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: solid,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: match rect {
                        Some(_) => wgpu::LoadOp::Load,
                        None => wgpu::LoadOp::Clear(wgpu::Color { r: view.clear.x as f64, g: view.clear.y as f64, b: view.clear.z as f64, a: 1.0 }),
                    },
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: if first.is_some() { wgpu::LoadOp::Load } else { wgpu::LoadOp::Clear(1.0) }, store: wgpu::StoreOp::Store }),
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
        // The sky: its own view, no depth, every layer in order.
        if view.sky_view_proj.is_some() {
            // only where no solid depth was drawn first: at the far end of the
            // depth's range, its own place in it unread
            let size = target.texture().size();
            if first.is_some() {
                pass.set_viewport(0.0, 0.0, size.width as f32, size.height as f32, 1.0, 1.0);
            }
            let pipelines = first.map_or(&self.sky_pipelines, |d| &d.sky);
            let glow_pipelines = first.and_then(|d| d.glow.as_ref());
            pass.set_bind_group(0, &self.sky_frame_bg, &[]);
            let sky = items.iter().filter_map(|i| match i {
                Draw::Model(m) => Some(*m),
                Draw::Group(_) | Draw::Instances(..) => None,
            });
            // Improved Sky's pass right after the dome, the first sky model
            // (`eqoa::sky::upload`'s order), so the sun, corona and moon drawn
            // after it are the game's
            let mut shaded = sky_look.is_none();
            for m in sky.filter(|m| m.sky && m.visible && m.instance_count > 0) {
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_vertex_buffer(1, m.instances.slice(..));
                pass.set_vertex_buffer(2, m.statics.slice(..));
                pass.set_bind_group(2, &m.palette_bg, &[]);
                for (indices, count, passes, _) in &m.batches {
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    for p in passes.iter().take(m.passes_used) {
                        pass.set_pipeline(&pipelines[p.blend]);
                        p.stamp_replacement(self.pack.frame());
                        pass.set_bind_group(1, &p.bind_group(), &[]);
                        pass.draw_indexed(0..*count, 0, 0..m.instance_count);
                    }
                }
                if !shaded && let Some(glow) = &self.skyglow {
                    glow.draw(&mut pass, glow_pipelines);
                    // the sky's frame back for the sun, corona and moon
                    pass.set_bind_group(0, &self.sky_frame_bg, &[]);
                    shaded = true;
                }
            }
            if !shaded && let Some(glow) = &self.skyglow {
                glow.draw(&mut pass, glow_pipelines);
            }
            if first.is_some() {
                pass.set_viewport(0.0, 0.0, size.width as f32, size.height as f32, 0.0, 1.0);
            }
        }
        // Dynamic Lighting: this view's lights, its models through the lit
        // pipelines and its groups' runs through their lit bundles (`lit`)
        if let (Some(l), Some(lit)) = (view.lights.as_ref(), lit) {
            pieces::write(queue, &lit.buf, 0, bytemuck::bytes_of(&lit::LightsUniform::new(view.point, l, view.eye, view.view_proj)));
        }
        // a model too, wholly outside the view (`seen`)
        let seen = |m: &GpuModel| Self::draws_anything(m) && Self::seen(&planes, m);
        // Improved Water: its uniform, and its opaque copy made only in a
        // frame some water is in view, of a whole frame `prepare_water`
        // readied (`water`)
        let wet_seen = self.water_on && items.iter().any(|i| matches!(i, Draw::Group(g) if g.runs.iter().filter(shown).any(|r| r.wet)));
        if rect.is_none() {
            self.water_seen.set(wet_seen);
            if wet_seen {
                self.water_eye.set(view.eye);
            }
        }
        // Character Reflections (`set_character_reflections`): the models
        // near the water's plane at the player, drawn mirrored under it after
        // the opaque copy (`draw_mirror`), in a frame the copy is made
        let look = self.character_reflections && rect.is_none();
        let plane = self.mirror_plane.get().filter(|_| look && wet_seen);
        let mirrored: Vec<&GpuModel> = match plane {
            Some(h) => items
                .iter()
                .filter_map(|i| match i {
                    Draw::Model(m) => Some(*m),
                    _ => None,
                })
                .filter(|m| Self::draws_anything(m) && m.casts && Self::near_plane(m, h, view.eye))
                .collect(),
            None => Vec::new(),
        };
        // the seconds in doubles, for Advanced Weather and the storm's waves:
        // hours in, a float's step is a drop's
        let clock = self.clock();
        // (the eye in the water: its haze goes by the copy's depth, `undersea`)
        let under = self.water_on && rect.is_none() && self.under.is_some();
        // and under its surface, which is then the haze's to draw
        let below = under && self.undersea.is_some() && self.under.is_some_and(|u| u.level > view.eye.y);
        if rect.is_none() {
            self.lidded.set(false);
        }
        let copy = match self.water.as_ref().filter(|_| wet_seen || under) {
            Some(w) => {
                let ready = if rect.is_none() { w.ready_for(target, depth) } else { None };
                let (frame, copy) = ready.unwrap_or(((1, 1), (1, 1)));
                let mirror = match plane {
                    Some(h) if ready.is_some() && !mirrored.is_empty() && w.mirror_target().is_some() => {
                        // the eye-relative points mirrored over the plane,
                        // then left for right (two mirrorings: the
                        // triangles keep their winding, so back faces stay
                        // culled; the water reads it turned back)
                        let hr = (h - view.eye.y) as f64;
                        let over = glam::DMat4::from_cols(glam::DVec4::X, -glam::DVec4::Y, glam::DVec4::Z, glam::DVec4::new(0.0, 2.0 * hr, 0.0, 1.0));
                        let turned = glam::DMat4::from_diagonal(glam::DVec4::new(-1.0, 1.0, 1.0, 1.0));
                        let m = FrameUniform { view_proj: (turned * rel * over).as_mat4().to_cols_array_2d(), ..uniform };
                        pieces::write(queue, &self.mirror_frame_buf, 0, bytemuck::bytes_of(&m));
                        // Dynamic Lighting's lights, their screen tiles the
                        // mirror's (the same in the world: `over` there)
                        if let (Some(l), Some(lights)) = (lit, view.lights.as_ref()) {
                            let world = glam::Mat4::from_cols(glam::Vec4::X, -glam::Vec4::Y, glam::Vec4::Z, glam::Vec4::new(0.0, 2.0 * h, 0.0, 1.0));
                            let vp = turned.as_mat4() * view.view_proj * world;
                            pieces::write(queue, &l.mirror_buf, 0, bytemuck::bytes_of(&lit::LightsUniform::new(view.point, lights, view.eye, vp)));
                        }
                        [1.0, 1.0, 0.0, hr as f32]
                    }
                    _ => [look as i32 as f32, 0.0, 0.0, 0.0],
                };
                let u = water::WaterUniform {
                    inverse_view_proj: rel.inverse().as_mat4().to_cols_array_2d(),
                    sky: view.clear.extend(ready.is_some() as i32 as f32).to_array(),
                    size: [frame.0 as f32, frame.1 as f32, copy.0 as f32, copy.1 as f32],
                    march: w.march,
                    mirror,
                    sea: self.sea.as_ref().filter(|s| s.strength > 0.0).map_or_else(bytemuck::Zeroable::zeroed, |s| s.uniform(clock, w.light)),
                    touched: [self.ripples.mid[0], self.ripples.mid[1], self.ripples.plane.unwrap_or(0.0) - view.eye.y, (self.ripples.any && self.ripples.plane.is_some()) as i32 as f32],
                    weather: [self.ripples.rain, self.ripples.sun, self.sea.as_ref().and_then(|s| s.level).map_or(-1e9, |h| h - view.eye.y), (below && ready.is_some()) as i32 as f32],
                    fine: water::layers(self.clock(), [view.eye.x, view.eye.z]),
                };
                pieces::write(queue, &w.uniform, 0, bytemuck::bytes_of(&u));
                w.touch(queue, &self.ripples);
                ready.is_some()
            }
            None => false,
        };
        let (mut drawn_models, mut draws) = (0u32, 0u32);
        for item in items {
            match item {
                Draw::Model(m) => drawn_models += seen(m) as u32,
                Draw::Instances(m, r) => drawn_models += (Self::draws_anything(m) && !r.is_empty()) as u32,
                Draw::Group(g) => drawn_models += g.runs.iter().filter(shown).map(|r| r.drawn.0).sum::<u32>(),
            }
        }
        // Two passes, as VIScene::Render's: a material whose layer 0 is
        // opaque (MaterialHasDepthSort) draws all its layers at once in the
        // first, one whose layer 0 blends is deferred whole to the second
        // (DrawPrimBuffer's flags; RenderDeferredList). The Ambient Occlusion
        // goes between them, over what the first wrote, in passes of its own
        // (`ao`: the frame `prepare` readied it for, never part of one).
        let ao = rect.is_none() && self.ao.take(depth);
        // Traced Light's passes go there too, over the same depth (`rtgi`):
        // drawn through Sun Shadows' traced receivers, which read them
        // the frame's time, for Traced Light's eye (its step by the seconds passed)
        let time = self.time();
        let gi = match (shade, lit, rt::gi()) {
            (Shade::Sun(s), Some(l), Some(g)) if rect.is_none() => s.rt.as_ref().and_then(|r| r.gi.as_ref().filter(|x| x.take()).map(|x| (r, x, l, g))),
            _ => None,
        };
        // the draws before this pass began
        let mut from = 0;
        let mut cmds = Vec::new();
        // what lives in the water, last of the opaque (`sealife`)
        // (what is seen through, after the haze)
        let hazed = under && copy && self.undersea.is_some();
        let alive = self.sealife.as_ref().filter(|_| rect.is_none() && self.life.any());
        if let Some(s) = alive {
            s.ready(queue, &self.life, view, clock, self.under.filter(|_| hazed).map(|u| undersea::haze(&u, view)));
        }
        // (with the eye in the water the second is two: what blends of the
        // ground itself under its haze, and the rest over it)
        for (deferred, over) in [(false, false), (true, false), (true, true)] {
            if over {
                let (Some(s), Some(w), Some(u)) = (self.undersea.as_ref().filter(|_| hazed), self.water.as_ref(), &self.under) else { break };
                drop(pass);
                pieces::cut(encoder, draws - from);
                // the water round the eye, over all that is solid (`undersea`)
                s.draw(queue, encoder, target, w, u, view, &self.ripples, clock);
                pass = Self::models_on(encoder, "models, blended in the water", target, depth);
                from = draws;
                if below {
                    s.lid(&mut pass);
                    self.lidded.set(true);
                }
                if let Some(s) = alive {
                    draws += s.draw(&mut pass, &[true]);
                }
            }
            if deferred && !over && let Some(s) = alive {
                draws += s.draw(&mut pass, if hazed { &[false] } else { &[false, true] });
            }
            if deferred && !over && (ao || copy || gi.is_some() || storm) {
                let mut marked = 0;
                if let Some(pipeline) = staged.and_then(|_| self.tempest.mask()) {
                    // the bodies marked, so the storm's ground is not taken for
                    // on a leg that turns up as it runs: by the alpha alone,
                    // which nothing before the ground's pass reads, so at the
                    // end of the pass that drew them
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, &self.frame_bg, &[]);
                    let reach = tempest::movers_reach(view);
                    for item in items {
                        let Draw::Model(m) = item else { continue };
                        let near = m.world.get().is_none_or(|(lo, hi)| view.eye.distance(view.eye.clamp(lo.min(hi), hi.max(lo))) < reach);
                        if near && seen(m) {
                            marked += self.encode_mask(&mut pass, m);
                        }
                    }
                }
                drop(pass);
                pieces::cut(encoder, draws - from + marked);
                // Traced Light's passes over the opaque half's depth (`rtgi`)
                if let Some((r, x, l, g)) = gi {
                    x.run(r, encoder, queue, depth, &l.buf, rel, view, &g, time, self.camera_focus.get());
                }
                if ao {
                    self.ao.run(queue, encoder, solid, rel, view.fog);
                }
                if storm {
                    self.tempest.ground(queue, encoder, target, rel, view, sun, clock);
                }
                // the water's copy of what the opaque layers drew (and the
                // occlusion darkened), which its blended layer reads
                if let Some(w) = self.water.as_ref().filter(|_| copy) {
                    w.copy(encoder);
                    // and the characters mirrored under the water's plane
                    if plane.is_some() && !mirrored.is_empty() {
                        self.draw_mirror(encoder, w, &mirrored, lit);
                    }
                }
                pass = Self::models_on(encoder, "models, blended", target, depth);
                from = draws;
            }
            // the pass's state, unset again by each bundle it executes
            let mut bound = false;
            let mut current = usize::MAX;
            // the bundles to execute next, given to the pass in one call
            let mut next: Vec<wgpu::RenderBundle> = Vec::new();
            for item in items {
                // (a long pass goes on in another, over what this one drew,
                // so that no piece of the frame is long: `pieces`)
                // the ground's, the plants' on it and the sky's, or who is there
                let under = !matches!(item, Draw::Model(m) if !m.ground && !m.sky);
                if hazed && deferred && under == over {
                    continue;
                }
                if draws - from >= pieces::LONG && rect.is_none() && pieces::splits() {
                    drop(pass);
                    pieces::cut(encoder, draws - from);
                    pass = Self::models_on(encoder, "models, on", if deferred { target } else { solid }, depth);
                    (from, bound, current) = (draws, false, usize::MAX);
                }
                match item {
                    Draw::Model(m) => {
                        if !seen(m) {
                            continue;
                        }
                        // its bundle, where its draws are the last frame's
                        // (one with a shell or trims is drawn as ever)
                        if self.keeps && m.shell.is_none() && m.trim.is_none() {
                            self.model_cmds(m, deferred, shade, &mut cmds);
                            if cmds.is_empty() {
                                continue;
                            }
                            let groups = [Some(shade.group0().unwrap_or(&self.frame_bg)), shade.group3()];
                            if let Some(b) = bundles::bundle(frame, &self.device, m, bundles::WORLD + deferred as u32, groups, &cmds, Some(self.format), DEPTH_FORMAT) {
                                next.push(b);
                                self.kept_drawn.set(self.kept_drawn.get() + 1);
                                draws += cmds.len() as u32;
                                continue;
                            }
                        }
                        if !next.is_empty() {
                            pass.execute_bundles(&next);
                            next.clear();
                            bound = false;
                        }
                        if !bound {
                            pass.set_bind_group(0, shade.group0().unwrap_or(&self.frame_bg), &[]);
                            if let Some(bg) = shade.group3() {
                                pass.set_bind_group(3, bg, &[]);
                            }
                            bound = true;
                            current = usize::MAX;
                        }
                        draws += self.encode_model(&mut pass, m, deferred, &mut current, 0..m.instance_count, shade);
                        // the shell's and trims' pipelines take the frame's
                        // own group 0: set for them, and the shade's again after
                        let own0 = deferred && shade.group0().is_some() && (m.shell.is_some() || m.trim.is_some());
                        if own0 {
                            pass.set_bind_group(0, &self.frame_bg, &[]);
                        }
                        // its aura shell after its blended layers (`shell`)
                        if deferred && let Some(n) = self.encode_shell(&mut pass, m) {
                            draws += n;
                            current = usize::MAX;
                            if let Some(bg) = shade.group3() {
                                pass.set_bind_group(3, bg, &[]);
                            }
                        }
                        // and its trims' auras (`trimglow`)
                        if deferred && let Some(n) = self.encode_trim(&mut pass, m) {
                            draws += n;
                            current = usize::MAX;
                            if let Some(bg) = shade.group3() {
                                pass.set_bind_group(3, bg, &[]);
                            }
                        }
                        if own0 && let Some(bg) = shade.group0() {
                            pass.set_bind_group(0, bg, &[]);
                            current = usize::MAX;
                        }
                    }
                    Draw::Instances(m, r) => {
                        if !Self::draws_anything(m) || r.is_empty() {
                            continue;
                        }
                        if !next.is_empty() {
                            pass.execute_bundles(&next);
                            next.clear();
                            bound = false;
                        }
                        if !bound {
                            pass.set_bind_group(0, shade.group0().unwrap_or(&self.frame_bg), &[]);
                            if let Some(bg) = shade.group3() {
                                pass.set_bind_group(3, bg, &[]);
                            }
                            bound = true;
                            current = usize::MAX;
                        }
                        draws += self.encode_model(&mut pass, m, deferred, &mut current, r.start..r.end.min(m.instance_count), shade);
                    }
                    Draw::Group(g) => {
                        for r in g.runs.iter().filter(shown) {
                            if draws - from >= pieces::LONG && rect.is_none() && pieces::splits() {
                                drop(pass);
                                pieces::cut(encoder, draws - from);
                                pass = Self::models_on(encoder, "models, on", if deferred { target } else { solid }, depth);
                                (from, bound) = (draws, false);
                            }
                            if let Some(b) = &self.lit_bundles(g, r, shade, sun.is_some()).unwrap_or(&r.bundles)[deferred as usize] {
                                if self.keeps {
                                    next.push(b.clone());
                                } else {
                                    pass.execute_bundles([b]);
                                    bound = false;
                                }
                            }
                            draws += r.drawn.1[deferred as usize];
                        }
                    }
                }
            }
            if !next.is_empty() {
                pass.execute_bundles(&next);
            }
        }
        self.drawn.set((drawn_models, draws));
    }

    /// The bundles a run of `g` is drawn by through `shade`'s lit programs, or
    /// those it was last recorded for (`relight`); `None` where it is
    /// recorded for none, or the shade is the PS2's.
    fn lit_bundles<'r>(&self, g: &GpuGroup, r: &'r Run, shade: Shade, sun: bool) -> Option<&'r [Option<wgpu::RenderBundle>; 2]> {
        // its sun bundles only where recorded for the sun's pipelines as they
        // are (map or traced, `sun_gen`)
        let current = g.sun_gen == self.sun_gen;
        let earlier = r.sun.as_ref().filter(|_| sun && current).or(r.lit.as_ref());
        match shade {
            Shade::Ps2 => None,
            // Light Shadows' where they are recorded
            Shade::Points(_, true) => r.both.as_ref().filter(|_| current).or(earlier),
            Shade::Points(_, false) => r.points.as_ref().or(earlier),
            _ => earlier,
        }
    }

    /// A pass that goes on drawing models over what `target` and `depth` hold.
    fn models_on<'e>(encoder: &'e mut wgpu::CommandEncoder, label: &str, target: &wgpu::TextureView, depth: &wgpu::TextureView) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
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
        })
    }

    /// A model's aura shell (`shell`), if it has one and a pipeline was
    /// made: its draw calls (one a part), or `None` when nothing was drawn.
    fn encode_shell<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, m: &'a GpuModel) -> Option<u32> {
        let (Some(s), Some(p)) = (m.shell.as_ref(), self.shell.as_ref()) else { return None };
        let mut draws = 0;
        for part in &s.parts {
            let Some((_, indices, count)) = part.run(m.level) else { continue };
            pass.set_pipeline(if part.dark { &p.dark } else { &p.pipeline });
            if draws == 0 {
                pass.set_bind_group(2, &m.palette_bg, &[]);
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_vertex_buffer(1, m.instances.slice(..));
                pass.set_vertex_buffer(2, s.normals.slice(..));
            }
            pass.set_bind_group(1, &part.bg, &[]);
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..m.instance_count);
            draws += 1;
        }
        (draws > 0).then_some(draws)
    }

    /// A model's trims' auras (`trimglow`), if it has any and the pipelines
    /// were made: its draw calls (one a part), or `None` when nothing was
    /// drawn.
    fn encode_trim<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, m: &'a GpuModel) -> Option<u32> {
        let (Some(t), Some(p)) = (m.trim.as_ref(), self.trim.as_ref()) else { return None };
        let mut draws = 0;
        for part in &t.parts {
            let Some((_, indices, count)) = part.run(m.level) else { continue };
            pass.set_pipeline(if part.dark { &p.dark } else { &p.glow });
            if draws == 0 {
                pass.set_bind_group(2, &m.palette_bg, &[]);
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_vertex_buffer(1, m.instances.slice(..));
                pass.set_vertex_buffer(2, t.normals.slice(..));
            }
            pass.set_bind_group(1, &part.bind_group(), &[]);
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..m.instance_count);
            draws += 1;
        }
        (draws > 0).then_some(draws)
    }

    /// Whether `draw` draws `m` at all (the sky draws apart).
    fn draws_anything(m: &GpuModel) -> bool {
        m.instance_count > 0 && !m.sky && m.visible
    }

    /// Whether a model may show through the view's `planes`: its instances'
    /// box (`GpuModel::world`, a skinned one's padded by its own size) not
    /// wholly outside one of them, where the rasterizer would clip every
    /// triangle it draws. Always: one with no box, one whose palette moves a
    /// body not flagged skinned (`weighted`, its box not padded), one with an
    /// aura shell or trims (drawn out past its box).
    fn seen(planes: &[glam::Vec4; 5], m: &GpuModel) -> bool {
        if m.shell.is_some() || m.trim.is_some() || (m.weighted && !m.skinned) {
            return true;
        }
        // a little wider than the box, as a chunk's (`CHUNK_PAD`): the test
        // is in world coordinates, the vertices placed about the eye
        let pad = Vec3::splat(CHUNK_PAD);
        // and a skinned model by the box its pose can reach too, a narrower
        // test than its own box's room to move (`GpuModel::posed_box`)
        m.world.get().is_none_or(|(lo, hi)| in_view(planes, (lo - pad, hi + pad))) && m.posed_box().is_none_or(|b| in_view(planes, b))
    }

    /// Where the camera looks from this frame: the character's head, the
    /// follow orbit's focus (`None`: a camera of its own, Freecam's). While
    /// something solid stands between it and the camera (a far camera gone
    /// through a ceiling the camera's sweep does not meet), Traced Light's
    /// eye keeps the place's exposure and light instead of taking those of
    /// what the camera sees on the other side (`rtgi.wgsl`'s `adapt`), so
    /// the room does not flash bright or dark when the camera comes back.
    pub fn set_camera_focus(&self, at: Option<Vec3>) {
        self.camera_focus.set(at);
    }

    /// Character Reflections (Options > Extended > Graphics > World, with
    /// Improved Water; off unless set, and never in a page): the water shaded
    /// as real-time water usually is (`water.wgsl`'s `water_surface`: one
    /// reflection, of the sky, the scene and the characters near the water,
    /// weighed by Fresnel alone and laid over the light through the water),
    /// the characters near the water at the player (`set_mirror_plane`) drawn
    /// mirrored under its plane for it (`draw_mirror`). Its mirror target is
    /// made with the water's copy at the next `prepare_water` (its runs then
    /// recorded again) and let go when it is turned off.
    pub fn set_character_reflections(&mut self, on: bool) {
        let on = on && !cfg!(target_arch = "wasm32");
        self.character_reflections = on;
        if let Some(w) = self.water.as_mut() {
            w.mirror_wanted = on;
        }
    }

    /// Whether Character Reflections draws: set, with Improved Water on.
    pub fn character_reflections(&self) -> bool {
        self.character_reflections && self.water_on
    }

    /// Character Reflections' plane: the height of the water at the player,
    /// or `None`.
    pub fn set_mirror_plane(&self, h: Option<f32>) {
        self.mirror_plane.set(h.filter(|h| h.is_finite()));
    }

    /// Whether `m` stands near enough the plane at `h`, and the eye at
    /// `eye`, for its mirror image to show in the water.
    fn near_plane(m: &GpuModel, h: f32, eye: Vec3) -> bool {
        m.world.get().is_some_and(|(lo, hi)| {
            let d = eye.max(lo).min(hi) - eye;
            lo.y < h + MIRROR_OVER && hi.y > h - MIRROR_UNDER && d.x.hypot(d.z) < MIRROR_REACH
        })
    }

    /// Character Reflections: `models` drawn into the water's
    /// mirror target, the view mirrored under the water's plane
    /// (`mirror_frame_buf`), opaque layers then blended: lit as the frame
    /// lights them (Dynamic Lighting's pipelines and lights, `lit`, the
    /// mirror's tiles; else the PS2's light).
    fn draw_mirror(&self, encoder: &mut wgpu::CommandEncoder, w: &water::Water, models: &[&GpuModel], lit: Option<&lit::Lit>) {
        let Some((colour, depth, size)) = w.mirror_target() else { return };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("character reflections"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: colour,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, size.0, size.1);
        pass.set_bind_group(0, &self.mirror_frame_bg, &[]);
        let shade = match lit {
            Some(l) => {
                pass.set_bind_group(3, &l.mirror_bg, &[]);
                Shade::Lit(l)
            }
            None => Shade::Ps2,
        };
        let mut current = usize::MAX;
        for deferred in [false, true] {
            for m in models {
                self.encode_model(&mut pass, m, deferred, &mut current, 0..m.instance_count, shade);
            }
        }
    }

    /// Whether the models' draws are kept as bundles from now on (`bundles`): so
    /// in a browser on WebGPU, unless set.
    pub fn set_keeps(&mut self, on: bool) {
        self.keeps = on;
    }

    /// Whether a group uploaded from now on has its terrain recorded in pieces
    /// (`parts_of`): so in a browser and on a built-in card, unless set; and
    /// so many members a run.
    pub fn set_pieces(&mut self, on: bool) {
        self.pieces = on;
        self.run = if on { RUN_SMALL } else { RUN };
    }

    /// How many kept bundles have been drawn so far.
    pub fn kept_drawn(&self) -> u64 {
        self.kept_drawn.get()
    }

    /// The draws `encode_model` gives a model in one of the two passes, all
    /// its instances', in their order (`bundles`).
    fn model_cmds<'a>(&'a self, m: &'a GpuModel, deferred: bool, shade: Shade<'a>, out: &mut Vec<bundles::Cmd<'a>>) {
        out.clear();
        for (i, (own, count, passes, lod)) in m.batches.iter().enumerate() {
            if !passes.first().is_some_and(|p| (p.blend != 0) == deferred) || !level_drawn(*lod, m.level) {
                continue;
            }
            let (indices, range) = match &m.joined {
                Some((all, at)) => (all, at[i].clone()),
                None => (own, 0..*count),
            };
            for p in passes.iter().take(m.passes_used) {
                p.stamp_replacement(self.pack.frame());
                out.push(bundles::Cmd { pipeline: self.pipeline_of(p.blend, m.baked, shade).1, layer: Some(p.bind_group()), indices, range: range.clone() });
            }
        }
    }

    /// One model's commands for one of the two passes, into a pass or a
    /// bundle; `current` is the pipeline set (`pipeline_of`'s key), through
    /// `shade`'s pipelines. Returns the draw calls.
    fn encode_model<'a, E: wgpu::util::RenderEncoder<'a> + modeltex::BindLayer>(&'a self, e: &mut E, m: &'a GpuModel, deferred: bool, current: &mut usize, range: std::ops::Range<u32>, shade: Shade<'a>) -> u32 {
        let in_pass = |passes: &[Pass], lod: Option<u8>| passes.first().is_some_and(|p| (p.blend != 0) == deferred) && level_drawn(lod, m.level);
        if !m.batches.iter().any(|(_, _, passes, lod)| in_pass(passes, *lod)) {
            return 0;
        }
        e.set_vertex_buffer(0, Some(m.vertices.slice(..)));
        e.set_vertex_buffer(1, Some(m.instances.slice(..)));
        e.set_vertex_buffer(2, Some(m.statics.slice(..)));
        e.set_bind_group(2, Some(&m.palette_bg), &[]);
        // every batch's indices in one buffer (`GpuModel::joined`), set once
        let joined = m.joined.as_ref();
        if let Some((all, _)) = joined {
            e.set_index_buffer(all.slice(..), wgpu::IndexFormat::Uint32);
        }
        let mut draws = 0;
        for (i, (indices, count, passes, lod)) in m.batches.iter().enumerate() {
            if !in_pass(passes, *lod) {
                continue;
            }
            let at = match joined {
                Some((_, at)) => at[i].clone(),
                None => {
                    e.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    0..*count
                }
            };
            for p in passes.iter().take(m.passes_used) {
                let (key, pipeline) = self.pipeline_of(p.blend, m.baked, shade);
                if key != *current {
                    e.set_pipeline(pipeline);
                    *current = key;
                }
                p.stamp_replacement(self.pack.frame());
                e.bind_layer(&p.bind_group());
                e.draw_indexed(at.clone(), 0, range.clone());
                draws += 1;
            }
        }
        draws
    }

    /// A model's opaque batches into Advanced Weather's mask (`tempest`), by
    /// every layer that covers what is behind it: a plate's skirt is on its
    /// second, where the skin under it has nothing (a first layer alone left
    /// it unmarked, and snow lay on it). Returns its draw calls.
    fn encode_mask<'a>(&'a self, pass: &mut wgpu::RenderPass<'a>, m: &'a GpuModel) -> u32 {
        let mut draws = 0;
        let opaque = |p: &[Pass], lod: Option<u8>| p.first().is_some_and(|p| p.blend == 0) && level_drawn(lod, m.level);
        if m.sky || !m.batches.iter().any(|(_, _, p, lod)| opaque(p, *lod)) {
            return draws;
        }
        pass.set_vertex_buffer(0, m.vertices.slice(..));
        pass.set_vertex_buffer(1, m.instances.slice(..));
        pass.set_vertex_buffer(2, m.statics.slice(..));
        pass.set_bind_group(2, &m.palette_bg, &[]);
        for (indices, count, passes, lod) in &m.batches {
            if opaque(passes, *lod) {
                pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                for p in passes.iter().take(m.passes_used).filter(|p| p.blend == 0) {
                    pass.set_bind_group(1, &p.bind_group(), &[]);
                    pass.draw_indexed(0..*count, 0, 0..m.instance_count);
                    draws += 1;
                }
            }
        }
        draws
    }

    /// The shared bind group of a layer (cached by texture, sampler and
    /// uniform), and its blend mode.
    fn material(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, l: &esf::Layer, textures: &Textures, decal: bool) -> Material {
        self.material_at(device, queue, l, textures, decal, None)
    }

    /// `material`, a pack's texture that is bound by parts bound to its part
    /// `want` (`detail::Worn`).
    fn material_at(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, l: &esf::Layer, textures: &Textures, decal: bool, want: Option<u32>) -> Material {
        let (view, shift, alpha, texture, part) = match self.worn(device, queue, l.texture, gs_lod_k(l.lod_bias), want, textures) {
            Some(w) => (w.view, w.shift, w.alpha, w.key, Some(w.part)),
            None => {
                let (view, shift) = self.texture_shifted(device, queue, l.texture, textures).unzip();
                let alpha = if view.is_some() { self.alpha_min(l.texture, textures) } else { 255 };
                (view, shift.unwrap_or(0.0), alpha, textures.key(l.texture), None)
            }
        };
        let (blend, mut base, si) = layer_state(l, view.is_some());
        // World groups only. Single models (including player gear) keep 0.
        // -1.25 for a flat decal over the ground, which lying snow hides
        // (`snowed`, shader.wgsl); alike else.
        base.flags[3] = if decal { -1.25 } else { -1.0 };
        base.flags[2] += shift;
        let tint = base.tint[3];
        let solid = solid(alpha, tint);
        let key = (texture, si, bytemuck::cast(base));
        if let Some(bg) = self.materials.get(&key) {
            return Material { layer: l.clone(), blend, bg: bg.clone(), solid, decal, tint, part };
        }
        let uniform = device.buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("material"),
            contents: bytemuck::bytes_of(&base),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(view.as_ref().unwrap_or(&self.white)) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samplers[si]) },
                wgpu::BindGroupEntry { binding: 2, resource: uniform.as_entire_binding() },
            ],
        });
        self.materials.insert(key, bg.clone());
        Material { layer: l.clone(), blend, bg, solid, decal, tint, part }
    }

    /// Uploads `parts` as one [`GpuGroup`], drawn as `draw` would draw them
    /// one by one as models, in this order.
    pub fn upload_group(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, parts: &[GroupPart], textures: &Textures) -> GpuGroup {
        let outer = self.begin_holds();
        // The buffers are sized first and each part written as it is built: a
        // whole zone's vertices at once (and the copies made of them on the
        // way to the GPU) would stay in a page's wasm heap, which never shrinks.
        let (mut nverts, mut nindices, mut ninstances) = (0, 0, 0);
        for p in parts {
            nverts += p.model.pos.len();
            nindices += p.model.batches.iter().filter(|b| group_drawn(b)).map(|b| b.indices.len()).sum::<usize>();
            ninstances += p.instances.len();
        }
        // a buffer of no bytes cannot be made; an empty group draws nothing
        let buffer = |label: &str, bytes: usize, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes.max(16) as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // on a device that traces, read by the members' bottom levels (`rt`)
        let traced = if self.rt_device { wgpu::BufferUsages::BLAS_INPUT } else { wgpu::BufferUsages::empty() };
        let vertices = buffer("group vertices", nverts * size_of::<Vertex>(), wgpu::BufferUsages::VERTEX | traced);
        let indices = buffer("group indices", nindices * 4, wgpu::BufferUsages::INDEX | traced);
        let instances = buffer("group instances", ninstances * 64, wgpu::BufferUsages::VERTEX);
        let statics = buffer("group static lights", ninstances * 16, wgpu::BufferUsages::VERTEX);
        let mut members = Vec::new();
        let (mut base, mut first_index, mut instance0) = (0u32, 0u32, 0u32);
        for p in parts {
            let verts = vertices_of(p.model);
            let mut part_indices: Vec<u32> = Vec::new();
            let mut batches = Vec::new();
            let mut water = Vec::new();
            let mut cut = Vec::new();
            let mut look = Vec::new();
            // a zone's terrain: one instance the zone's size, in chunks
            let chunked = !p.moves && p.instances.len() == 1 && model_box(p.model).is_some_and(|(lo, hi)| (hi - lo).max_element() > CHUNK_SPAN);
            let mut chunks = Vec::new();
            for (bi, b) in p.model.batches.iter().enumerate().filter(|(_, b)| !b.indices.is_empty() && group_drawn(b)) {
                let first = first_index + part_indices.len() as u32;
                if chunked {
                    chunks.push(chunks_of(&b.indices, &verts, first, &p.instances[0]));
                }
                // rebased here: WebGL2 has no base vertex
                part_indices.extend(b.indices.iter().map(|&i| i + base));
                // blended over the ground, still and unlit of itself: no water,
                // no glow; the terrain's own only, where the ground's snow is:
                // a rug or a floor's marks in a room stay
                let still = |l: &esf::Layer| l.blend == 3 && l.uv_rate == [0.0; 2] && l.emissive[..3].iter().all(|&e| e == 0);
                let decal = chunked && !p.model.water_batches.get(bi).copied().unwrap_or(false) && !p.moves && layers_of(b).iter().all(still);
                let passes: Vec<Material> = layers_of(b).iter().map(|l| self.material(device, queue, l, textures, decal)).collect();
                if self.rt_device {
                    cut.push(self.rt_cut(b, &passes, &verts, textures));
                    let layers: Vec<(usize, bool, esf::Layer)> = passes.iter().map(|p| (p.blend, p.solid, p.layer.clone())).collect();
                    look.push(self.rt_look_of(&layers, textures));
                }
                batches.push((first..first_index + part_indices.len() as u32, passes));
                water.push(p.model.water_batches.get(bi).copied().unwrap_or(false));
            }
            if !water.contains(&true) {
                water.clear();
            }
            let lights: Vec<[f32; 4]> = (0..p.instances.len()).map(|k| p.statics.get(k).copied().unwrap_or([0.0, 0.0, 0.0, 1.0])).collect();
            let write = |to: &wgpu::Buffer, at: u32, stride: usize, bytes: &[u8]| {
                if !bytes.is_empty() {
                    queue.write_buffer(to, at as u64 * stride as u64, bytes);
                }
            };
            write(&vertices, base, size_of::<Vertex>(), bytemuck::cast_slice(&verts));
            write(&indices, first_index, 4, bytemuck::cast_slice(&part_indices));
            write(&instances, instance0, 64, bytemuck::cast_slice(p.instances));
            write(&statics, instance0, 16, bytemuck::cast_slice(&lights));
            let own = model_box(p.model);
            members.push(Member {
                instance0,
                instances: p.instances.len() as u32,
                batches,
                water,
                baked: p.baked,
                bounds: part_bounds(p),
                moves: p.moves,
                posed: std::cell::Cell::new(if p.moves { own.and_then(|b| sunshadow::world_box(b, false, p.instances)) } else { None }),
                posed_each: std::cell::RefCell::new(if p.moves { instance_boxes_padded(own, p.instances) } else { Vec::new() }),
                own,
                boxes: if p.moves { Vec::new() } else { instance_boxes(own, p.instances) },
                mats: std::cell::RefCell::new(if self.rt_device { p.instances.to_vec() } else { Vec::new() }),
                cut,
                look,
                chunks,
            });
            base += verts.len() as u32;
            first_index += part_indices.len() as u32;
            instance0 += p.instances.len() as u32;
        }
        let bounds = members.iter().filter_map(|m| m.bounds).reduce(|(a, b), (c, d)| (a.min(c), b.max(d)));
        let id = GROUP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let holds = self.end_holds(outer);
        let runs = parts_of(&members, self.pieces, self.run);
        let uses = Self::uses_of(&members, runs.iter().map(|p| p.span.clone()));
        let mut g = GpuGroup { vertices, indices, instances, statics, members, runs: Vec::new(), sun: None, id, bounds, holds, part_holds: Vec::new(), uses, sun_gen: self.sun_gen };
        for part in runs {
            g.runs.push(self.record_group_run(device, &g, part));
        }
        // and its casters
        g.sun = self.sun_drawn().map(|(_, s)| s.casters(self, device, &g));
        g
    }

    /// Rebind a group's materials after a texture pack changes. Its meshes,
    /// instance data and animated prop poses are already on the device.
    pub fn retexture_group(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, group: &mut GpuGroup, textures: &Textures) {
        let outer = self.begin_holds();
        group.holds.clear();
        for member in &mut group.members {
            for (_, passes) in &mut member.batches {
                for pass in passes {
                    *pass = self.material(device, queue, &pass.layer, textures, pass.decal);
                }
            }
        }
        group.holds = self.end_holds(outer);
        group.part_holds.clear();
        group.uses = Self::uses_of(&group.members, group.runs.iter().map(|r| r.part.span.clone()));
        for k in 0..group.runs.len() {
            group.runs[k] = self.record_group_run(device, group, group.runs[k].part.clone());
        }
        // Cached light shadow maps depend on the group's alpha masks.
        group.id = GROUP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        group.sun = self.sun_drawn().map(|(_, sun)| sun.casters(self, device, group));
        group.sun_gen = self.sun_gen;
    }

    fn record_group_run(&self, device: &wgpu::Device, group: &GpuGroup, part: Part) -> Run {
        let members = &group.members[part.span.clone()];
        // a member in pieces is counted with its first
        let first = part.batches.as_ref().is_none_or(|b| b.start == 0) && part.slice.as_ref().is_none_or(|(l, r)| *l == 0 && r.start == members[0].batches[0].0.start);
        let drawn = members.iter().filter(|m| first && m.instances > 0 && !m.batches.is_empty()).count() as u32;
        let (bundles, n) = self.record(device, group, &part, Shade::Ps2);
        let lit = self.lit.as_ref().filter(|_| self.lit_on).map(|l| self.record(device, group, &part, Shade::Lit(l)).0);
        let sun = self.sun_drawn().map(|(_, s)| self.record(device, group, &part, Shade::Sun(s)).0);
        let [points, both] = self.points_shades().map(|sh| sh.map(|sh| self.record(device, group, &part, sh).0));
        let water = |m: &Member| match &part.batches {
            Some(b) => m.water.get(b.clone()).is_some_and(|w| w.contains(&true)),
            None => !m.water.is_empty(),
        };
        let wet = members.iter().any(|m| m.instances > 0 && water(m));
        let first = self.depth_first.as_ref().filter(|_| self.lit_on).and_then(|d| d.bundle(self, device, group, &part));
        Run { bounds: part.bounds, part, bundles, first, drawn: (drawn, n), lit, sun, points, both, wet, water_gen: self.water_gen }
    }

    /// The bundles of a group's members `span` for the two passes (none for
    /// a pass they draw nothing in), and each pass's draw calls, through
    /// `shade`'s pipelines.
    fn record(&self, device: &wgpu::Device, g: &GpuGroup, part: &Part, shade: Shade) -> ([Option<wgpu::RenderBundle>; 2], [u32; 2]) {
        let (mut bundles, mut drawn) = ([None, None], [0, 0]);
        for deferred in [false, true] {
            let mut e = device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
                label: Some("group"),
                color_formats: &[Some(self.format)],
                depth_stencil: Some(wgpu::RenderBundleDepthStencil { format: DEPTH_FORMAT, depth_read_only: false, stencil_read_only: true }),
                sample_count: 1,
                multiview: None,
            });
            let n = self.encode_run(&mut e, g, part, deferred, shade);
            if n > 0 {
                bundles[deferred as usize] = finish_bundle(device, e, "group");
            }
            drawn[deferred as usize] = n;
        }
        (bundles, drawn)
    }

    /// Turns Dynamic Lighting on or off (`lit`): on, its pipelines made the
    /// first time, a view's lights drawn, and a group uploaded from now on
    /// recorded for it as well; the groups uploaded before need `relight`.
    pub fn set_dynamic_lighting(&mut self, device: &wgpu::Device, on: bool) {
        if on && self.lit.is_none() && !self.refused.contains(&LIT) {
            self.lit = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, LIT, || Some(lit::Lit::new(device, [&self.frame_layout, &self.material_layout, &self.palette_layout], self.format)));
        }
        self.lit_on = on;
        self.make_sun(device);
        self.make_points(device);
        self.make_water(device);
        self.make_depth_first(device);
    }

    /// Turns Sun Shadows on or off (`sunshadow`): drawn only while Dynamic
    /// Lighting is on too, their map and pipelines made the first time both
    /// are, and a group uploaded from then on recorded for them; the groups
    /// uploaded before need `relight`.
    pub fn set_sun_shadows(&mut self, device: &wgpu::Device, on: bool) {
        self.sun_on = on;
        self.make_sun(device);
        self.make_points(device);
        self.make_water(device);
    }

    /// Turns Light Shadows on or off (`lightshadow`): drawn only while
    /// Dynamic Lighting is on too, their maps and pipelines made the first
    /// time both are, and a group uploaded from then on recorded for them;
    /// the groups uploaded before need `relight`.
    pub fn set_light_shadows(&mut self, device: &wgpu::Device, on: bool) {
        self.points_on = on;
        self.make_points(device);
        self.make_water(device);
    }

    /// The options' Shadow Distance, `scale` times the game's (1 to 4, as
    /// built at 1): Sun Shadows' far edge (`sunshadow::ends`) and how many
    /// lights Light Shadows shadow (`lightshadow::slots_at`), from the next
    /// frame.
    pub fn set_shadow_distance(&mut self, scale: f32) {
        self.shadow_scale = scale.clamp(1.0, 4.0);
    }

    /// Whether Light Shadows are on (`set_light_shadows`; drawn only with
    /// Dynamic Lighting on).
    pub fn light_shadows(&self) -> bool {
        self.points_on
    }

    /// What the last frame drew into Light Shadows' maps; `None` before they
    /// were first on.
    pub fn light_shadow_drawn(&self) -> Option<lightshadow::Drawn> {
        self.points.as_ref().map(|p| p.drawn.get())
    }

    /// What a page's WebGL2 refused of Dynamic Lighting, Sun Shadows and
    /// Light Shadows since the last call, each "<name>: <what it said>"
    /// (`guarded`): the client's to tell the player, the option left as
    /// they set it and the feature not drawn.
    pub fn refusals(&mut self) -> Vec<String> {
        std::mem::take(&mut self.refusals)
    }

    /// The comparisons Light Shadows' receivers take (`Filter::for_device`);
    /// `None` before they were first made.
    pub fn light_shadow_filter(&self) -> Option<lightshadow::Filter> {
        self.points.as_ref().map(lightshadow::Points::filter)
    }

    /// The maps and their pipelines, the first time Light Shadows and
    /// Dynamic Lighting are both on; and their receivers with the sun's map
    /// once Sun Shadows' are made.
    fn make_points(&mut self, device: &wgpu::Device) {
        // traced (`lamps_traced`): no map wanted, those made before let go
        if self.lamps_traced() {
            self.points = None;
            return;
        }
        let layouts = [&self.frame_layout, &self.material_layout, &self.palette_layout];
        if self.points_on
            && self.points.is_none()
            && !self.refused.contains(&POINTS)
            && let Some(l) = self.lit.as_ref().filter(|_| self.lit_on)
        {
            self.points = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, POINTS, || lightshadow::Points::new(device, layouts, l, self.sun.as_ref(), self.format));
        }
        if let (Some(p), Some(l), Some(s)) = (self.points.as_mut(), self.lit.as_ref(), self.sun.as_ref())
            && p.with_sun.is_none()
            && guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, POINTS, || {
                p.attach_sun(device, layouts, l, s, self.format);
                Some(())
            })
            .is_none()
        {
            // refused with the sun's map: none at all, not maps whose
            // receivers would leave the sun's shadow out
            self.points = None;
        }
    }

    /// Light Shadows' while they and Dynamic Lighting are on, and drawn
    /// into maps: not while traced (`lamps_traced`).
    fn points_drawn(&self) -> Option<&lightshadow::Points> {
        self.lit.as_ref().filter(|_| self.lit_on)?;
        self.points.as_ref().filter(|_| self.points_on && !self.lamps_traced())
    }

    /// Whether Light Shadows are traced: on, with Sun Shadows traced (Ray
    /// Tracing), whose receivers send a ray to each light in reach
    /// (`sunrt.wgsl`'s `rt_lamp`) and no map is drawn. With Sun Shadows
    /// off (or not traced) they are the maps.
    pub fn lamps_traced(&self) -> bool {
        self.points_on && self.sun_drawn().is_some_and(|(_, s)| s.traced())
    }

    /// The shades a group records for Light Shadows while they are on: alone
    /// while Sun Shadows are off, with the sun's map while they are on.
    fn points_shades(&self) -> [Option<Shade<'_>>; 2] {
        let Some(p) = self.points_drawn() else { return [None, None] };
        match (self.sun_drawn(), p.with_sun.as_ref()) {
            (Some(_), Some(w)) => [None, Some(Shade::Points(w, true))],
            _ => [Some(Shade::Points(&p.receivers, false)), None],
        }
    }

    /// Whether Sun Shadows are on (`set_sun_shadows`; drawn only with
    /// Dynamic Lighting on).
    pub fn sun_shadows(&self) -> bool {
        self.sun_on
    }

    /// What the last frame drew into Sun Shadows' cascades, all four: the
    /// casters' bundles executed and the draw calls; `None` before they were
    /// first on.
    pub fn sun_shadow_drawn(&self) -> Option<(u32, u32)> {
        self.sun.as_ref().map(|s| s.drawn.get())
    }

    /// The sun's map and pipelines, the first time Sun Shadows and Dynamic
    /// Lighting are both on.
    fn make_sun(&mut self, device: &wgpu::Device) {
        let (what, traced) = if self.rt_on { (RT, true) } else { (SUN, false) };
        if self.sun_on
            && self.sun.is_none()
            && !self.refused.contains(&what)
            && let Some(l) = self.lit.as_ref().filter(|_| self.lit_on)
        {
            self.sun = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, what, || sunshadow::Sun::new(device, [&self.frame_layout, &self.material_layout, &self.palette_layout], &self.frame_buf, l, self.format, traced));
            // traced refused (a driver's): the map's, as with Ray Tracing off
            if self.sun.is_none() && traced {
                self.rt_on = false;
                self.sun_gen += 1;
                self.make_sun(device);
            }
        }
    }

    /// Turns Ray Tracing on or off (`rt`; on only where the device traces,
    /// `ray_traceable`): Sun Shadows traced instead of drawn into the map,
    /// the sun's pipelines made again for the other way, and the groups'
    /// sun bundles with them at their `relight`.
    pub fn set_ray_tracing(&mut self, device: &wgpu::Device, on: bool) {
        let on = on && self.rt_device;
        if on == self.rt_on {
            return;
        }
        self.rt_on = on;
        self.remake_sun(device);
    }

    /// The sun's receivers made again (Ray Tracing or Traced Light
    /// changed), and what was made with them: Light Shadows' receivers with
    /// the sun's, and Improved Water's lit layer over either (its runs
    /// recorded again, `make_water`).
    fn remake_sun(&mut self, device: &wgpu::Device) {
        self.sun = None;
        if let Some(p) = self.points.as_mut() {
            p.with_sun = None;
        }
        if let Some(w) = self.water.as_mut() {
            w.sun = None;
            w.both = None;
        }
        self.sun_gen += 1;
        self.make_sun(device);
        self.make_points(device);
        self.make_water(device);
    }

    /// Traced Light's passes (`rtgi`), where Sun Shadows are traced with it.
    fn gi_gpu(&self) -> Option<&rtgi::GiGpu> {
        self.sun.as_ref()?.rt.as_ref()?.gi.as_ref()
    }

    /// The frame `f` about to be drawn (`scale::Scale::targets`), for
    /// Traced Light's passes (`rtgi`): their size follows it.
    pub fn note_frame(&self, f: &scale::Targets) {
        if let Some(g) = self.gi_gpu() {
            g.note(f.size, f.k);
        }
    }

    /// Whether Traced Light runs (`rt::gi`): set, and its passes made on a
    /// device that can (`rt::gi_supported`).
    pub fn traced_light(&self) -> bool {
        rt::gi().is_some() && self.gi_gpu().is_some_and(|g| g.runs())
    }

    /// Sets Traced Light (`rt::Gi`, `rtgi`; `None` off): with Ray Tracing
    /// on, Sun Shadows' receivers and their structure made again for it, and
    /// the groups' sun bundles with them at their `relight`. A device made
    /// without a hit's vertices (`traced_light_capable`) makes them, and no
    /// pass runs. Only its knobs changed (Dark Places, `rt::Gi::
    /// same_but_knobs`): taken from the next frame's uniforms, nothing made.
    pub fn set_traced_light(&mut self, device: &wgpu::Device, gi: Option<rt::Gi>) {
        let was = rt::gi();
        if gi == was {
            return;
        }
        rt::set_gi(gi);
        let knobs = matches!((gi, was), (Some(a), Some(b)) if a.same_but_knobs(&b));
        if !knobs && self.rt_on && self.sun.is_some() {
            self.remake_sun(device);
        }
    }

    /// Traced Light as set (`set_traced_light`, `rt::gi`).
    pub fn traced_light_set(&self) -> Option<rt::Gi> {
        rt::gi()
    }

    /// Sets Traced Reflections (`rt::reflect`, `waterrt.wgsl`): with Ray
    /// Tracing on, Sun Shadows' receivers and their structure (every
    /// geometry's colour in its table) made again, and Improved Water's
    /// traced layer with them, its reflections a ray through the structure.
    /// A device made without a hit's vertices (`traced_light_capable`)
    /// keeps the water's ray across the screen.
    pub fn set_traced_reflections(&mut self, device: &wgpu::Device, on: bool) {
        if on == rt::reflect() {
            return;
        }
        rt::set_reflect(on);
        if self.rt_on && self.sun.is_some() {
            self.remake_sun(device);
        }
    }

    /// Traced Reflections as set (`set_traced_reflections`, `rt::reflect`).
    pub fn traced_reflections_set(&self) -> bool {
        rt::reflect()
    }

    /// Whether Improved Water reflects by a ray: Traced Reflections set, on
    /// a device that can, with Improved Water on and Sun Shadows traced.
    pub fn traced_reflections(&self) -> bool {
        self.water_on && self.sun_drawn().is_some_and(|(_, s)| s.water_rf) && self.water.as_ref().is_some_and(|w| w.sun.is_some())
    }

    /// Whether the device can take Traced Light (`rt::gi_supported`).
    pub fn traced_light_capable(&self) -> bool {
        self.rt_gi_device
    }

    /// Whether Ray Tracing is on (`set_ray_tracing`; traced only with Sun
    /// Shadows and Dynamic Lighting on).
    pub fn ray_tracing(&self) -> bool {
        self.rt_on
    }

    /// Whether the device traces rays (`rt::device_has`).
    pub fn ray_traceable(&self) -> bool {
        self.rt_device
    }

    /// What the last frame traced through; `None` unless Sun Shadows were
    /// made traced.
    pub fn ray_traced(&self) -> Option<rt::Traced> {
        self.sun.as_ref()?.rt.as_ref().map(|r| r.traced.get())
    }

    /// Keeps a texture's alpha mask (by its key) on a device that traces,
    /// for the cutouts drawn with it (`rt::mask_of`).
    fn note_mask(&mut self, key: u64, levels: &[esf::Image]) {
        if self.rt_device
            && !self.rt_masks.contains_key(&key)
            && let Some(words) = levels.first().and_then(rt::mask_of)
        {
            self.rt_masks.insert(key, std::sync::Arc::new(words));
        }
        if self.rt_device
            && !self.rt_means.contains_key(&key)
            && let Some(mean) = levels.first().and_then(rt::mean_of)
        {
            self.rt_means.insert(key, mean);
        }
    }

    /// A batch's colour and glow for the look test's bounces (`rt::Surface`):
    /// its first opaque layer's (else its first) texture's mean times the
    /// layer's tint, in linear light, and the material's emissive.
    fn rt_look_of(&self, layers: &[(usize, bool, esf::Layer)], textures: &Textures) -> rt::Surface {
        let Some((_, _, l)) = layers.iter().find(|p| p.0 == 0).or(layers.first()) else { return rt::GREY };
        let (_, base, _) = layer_state(l, true);
        let mean = [textures.key(l.texture), textures.own_key(l.texture)].into_iter().find_map(|k| self.rt_means.get(&k).copied()).unwrap_or(rt::GREY.0);
        let lin = |c: f32| c.clamp(0.0, 1.0).powf(2.2);
        let albedo = [mean[0] * lin(base.tint[0]), mean[1] * lin(base.tint[1]), mean[2] * lin(base.tint[2])];
        let e = |k: usize| (base.emissive[k].clamp(0.0, 1.0) * 255.0).round() as u32;
        (albedo, e(0) | e(1) << 8 | e(2) << 16)
    }

    /// A group batch's alpha test for its bottom level (`rt::Cut`): where
    /// its first layer is opaque and none of its opaque layers solid, the
    /// first opaque layer's texture's mask, the alpha it cuts at and each
    /// triangle's UVs through the layer's transform (no scroll).
    fn rt_cut(&self, b: &esf::Batch, passes: &[Material], verts: &[Vertex], textures: &Textures) -> Option<rt::Cut> {
        let layers: Vec<(usize, bool, esf::Layer)> = passes.iter().map(|p| (p.blend, p.solid, p.layer.clone())).collect();
        self.rt_cut_of(&b.indices, &layers, verts, textures)
    }

    /// `rt_cut` of a batch's `indices` (into `verts`) and its layers as
    /// (blend, solid, layer).
    fn rt_cut_of(&self, indices: &[u32], layers: &[(usize, bool, esf::Layer)], verts: &[Vertex], textures: &Textures) -> Option<rt::Cut> {
        if layers.first().is_none_or(|p| p.0 != 0) || layers.iter().any(|p| p.0 == 0 && p.1) {
            return None;
        }
        let l = &layers.iter().find(|p| p.0 == 0)?.2;
        let key = [textures.key(l.texture), textures.own_key(l.texture)].into_iter().find(|k| self.rt_masks.contains_key(k))?;
        let (_, base, _) = layer_state(l, true);
        let tint = base.tint[3];
        let cut = if tint > 0.0 { 0.5 / tint } else { f32::INFINITY };
        let (m, t) = (base.uv0, base.uv1);
        let uvs = indices.iter().map(|&i| verts.get(i as usize).map_or([0.0; 2], |v| [v.uv[0] * m[0] + v.uv[1] * m[2] + t[0], v.uv[0] * m[1] + v.uv[1] * m[3] + t[1]])).collect();
        Some(rt::Cut { mask: key, cut, uvs })
    }

    /// Dynamic Lighting's and Sun Shadows' while both are on.
    fn sun_drawn(&self) -> Option<(&lit::Lit, &sunshadow::Sun)> {
        Some((self.lit.as_ref().filter(|_| self.lit_on)?, self.sun.as_ref().filter(|_| self.sun_on)?))
    }

    /// Readies Advanced Weather for this frame's scene (`tempest`), after
    /// `curve.scene_target`; nothing with none.
    pub fn prepare_tempest(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, f: &scale::Targets, scene: &wgpu::TextureView) {
        if self.tempest.wanted() {
            self.make_tempest(device, queue);
        }
        self.tempest.prepare(device, queue, f, scene);
        self.curve.finish.white = self.tempest.white();
    }

    /// Whether all a storm is drawn with is made, as the renderer is set now:
    /// one goes on while the programs of other options compile (`ahead`).
    pub fn tempest_made(&self) -> bool {
        !self.tempest.unmade(self.sun.as_ref().filter(|_| self.lit_on && self.sun_on))
    }

    /// Advanced Weather's pipelines, those not made yet, unless refused
    /// (`guarded`): then there is no storm.
    fn make_tempest(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let sun = self.sun.as_ref().filter(|_| self.lit_on && self.sun_on);
        if !self.refused.contains(&TEMPEST) && self.tempest.unmade(sun) {
            let (t, layouts) = (&mut self.tempest, [&self.frame_layout, &self.material_layout, &self.palette_layout]);
            guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, TEMPEST, || {
                t.make(device, queue, layouts, sun);
                Some(())
            });
        }
        if self.refused.contains(&TEMPEST) {
            self.tempest.refuse();
        }
    }

    /// What draws the life in the water, made of `art` or (`None`) let go.
    pub fn set_sealife(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, art: Option<&sealife::Art>) {
        self.sealife = match art {
            Some(a) if !self.refused.contains(&SEALIFE) => guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, SEALIFE, || Some(sealife::Sealife::new(device, queue, self.format, a))),
            _ => None,
        };
    }

    pub fn has_sealife(&self) -> bool {
        self.sealife.is_some()
    }

    /// Whether the device would not take it (`guarded`).
    pub fn sealife_refused(&self) -> bool {
        self.refused.contains(&SEALIFE)
    }

    /// The creatures and plants drawn in the last frame, and their triangles.
    pub fn sealife_drawn(&self) -> (u32, u32) {
        self.sealife.as_ref().map_or((0, 0), |s| s.drawn.get())
    }

    /// The depth put back as it was where the surface over the eye went in it
    /// (`undersea`): after all that blends, before the name plates.
    pub fn end_undersea(&self, encoder: &mut wgpu::CommandEncoder, depth: &wgpu::TextureView) {
        if let Some(s) = self.undersea.as_ref().filter(|_| self.lidded.take()) {
            s.unlid(encoder, depth);
        }
    }

    /// Whether the last `draw` was from under the surface of Improved Water,
    /// which then hides the sky's own sprites.
    pub fn submerged(&self) -> bool {
        self.lidded.get()
    }

    /// Whether the water is drawn from under it: Improved Water is on, and its
    /// pipelines for it are made.
    pub fn draws_undersea(&self) -> bool {
        self.water_on && self.undersea.is_some()
    }

    /// Its pipelines, where not made yet or refused: with Improved Water
    /// turned on, so that the first dive waits for none.
    fn make_undersea(&mut self, device: &wgpu::Device) {
        if self.undersea.is_none() && !self.refused.contains(&UNDERSEA) {
            self.undersea = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, UNDERSEA, || Some(undersea::Undersea::new(device, self.format)));
        }
    }

    /// Whether the device would not take Advanced Weather (`guarded`).
    pub fn tempest_refused(&self) -> bool {
        self.refused.contains(&TEMPEST)
    }

    /// Advanced Weather's passes made while the option is on, before there is
    /// a storm to draw.
    pub fn warm_tempest(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.make_tempest(device, queue);
    }

    /// What falls in Advanced Weather's air, after `curve.finish_scene`.
    pub fn draw_tempest_drops(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView) {
        self.tempest.drops(encoder, target, depth);
    }

    /// Advanced Weather's air (`tempest`), after the particles and before the
    /// name plates.
    pub fn draw_tempest(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView) {
        self.tempest.air(encoder, target, depth, self.sun_drawn().map(|(_, s)| s));
    }

    /// Whether Dynamic Lighting is on (`set_dynamic_lighting`).
    pub fn dynamic_lighting(&self) -> bool {
        self.lit_on
    }

    /// Records a group's lit bundles where it has none, while Dynamic
    /// Lighting is on (a group uploaded while it was off draws the PS2's way
    /// until then).
    pub fn relight(&self, device: &wgpu::Device, g: &mut GpuGroup) {
        let Some(l) = self.lit.as_ref().filter(|_| self.lit_on) else { return };
        // recorded for the sun's other pipelines (Ray Tracing turned on or
        // off since): made again
        if g.sun_gen != self.sun_gen {
            for r in &mut g.runs {
                r.sun = None;
                r.both = None;
            }
            g.sun = None;
            g.sun_gen = self.sun_gen;
        }
        let sun = self.sun.as_ref().filter(|_| self.sun_on);
        let [points, both] = self.points_shades();
        for k in 0..g.runs.len() {
            let part = g.runs[k].part.clone();
            if g.runs[k].lit.is_none() {
                let (bundles, _) = self.record(device, g, &part, Shade::Lit(l));
                g.runs[k].lit = Some(bundles);
                // and the depth drawn before them
                g.runs[k].first = self.depth_first.as_ref().and_then(|d| d.bundle(self, device, g, &part));
            }
            // and Sun Shadows' while they are on
            if let Some(s) = sun.filter(|_| g.runs[k].sun.is_none()) {
                g.runs[k].sun = Some(self.record(device, g, &part, Shade::Sun(s)).0);
            }
            // and Light Shadows' while they are on
            if let Some(sh) = points.filter(|_| g.runs[k].points.is_none()) {
                g.runs[k].points = Some(self.record(device, g, &part, sh).0);
            }
            if let Some(sh) = both.filter(|_| g.runs[k].both.is_none()) {
                g.runs[k].both = Some(self.record(device, g, &part, sh).0);
            }
        }
        if let Some(s) = sun.filter(|_| g.sun.is_none()) {
            g.sun = Some(s.casters(self, device, g));
        }
    }

    /// Turns Improved Water on or off (`water`): on, its pipelines made the
    /// first time (and Dynamic Lighting's and the shadows' as those are,
    /// `make_water`); either way the groups' runs with water in them are
    /// recorded again (`rewater`). Where a page's WebGL2 refuses its
    /// pipelines, it stays off (`refusals` says so).
    pub fn set_water(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, on: bool) {
        if on && self.water.is_none() && !self.refused.contains(&WATER) {
            let layouts = [&self.material_layout, &self.palette_layout];
            self.water = guarded(device, &self.ahead, &mut self.refused, &mut self.refusals, WATER, || Some(water::Water::new(device, queue, &self.frame_buf, layouts, self.format)));
            if let Some(w) = self.water.as_mut() {
                w.mirror_wanted = self.character_reflections;
            }
        }
        let on = on && self.water.is_some();
        if on != self.water_on {
            self.water_on = on;
            self.water_gen += 1;
            // off: the copy's textures let go (made again when it is on)
            if let Some(w) = self.water.as_mut().filter(|_| !on) {
                w.release(device);
            }
        }
        self.make_water(device);
        if on {
            self.make_undersea(device);
        } else if let Some(s) = &self.undersea {
            s.release();
        }
    }

    /// Whether Improved Water is on (`set_water`).
    pub fn water(&self) -> bool {
        self.water_on
    }

    /// Improved Water off, and its pipelines let go: another lighting's are not
    /// made with that lighting then, but when it is next turned on.
    pub fn forget_water(&mut self) {
        if self.water.take().is_some() {
            self.undersea = None;
            self.water_on = false;
            self.water_gen += 1;
        }
    }

    /// Improved Water's pipelines made and dropped, for a browser that builds
    /// them meanwhile (`eqoa::web::rehearsal`): the option is off after it, and
    /// nothing this raised counts.
    pub fn rehearse_water(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let said = self.refusals.len();
        self.set_water(device, queue, true);
        self.forget_water();
        self.refused.retain(|r| *r != WATER && *r != UNDERSEA);
        self.refusals.truncate(said);
    }

    /// Whether a page's WebGL2 refused Improved Water's pipelines: asked
    /// again, it stays off (`set_water`).
    pub fn water_refused(&self) -> bool {
        self.refused.contains(&WATER)
    }

    /// How many opaque copies Improved Water has made (one a frame some
    /// water was in view), and its textures' bytes.
    pub fn water_copies(&self) -> (u64, u64) {
        self.water.as_ref().map_or((0, 0), |w| (w.copies.get(), w.capture.as_ref().map_or(0, water::Capture::bytes)))
    }

    /// Improved Water's pipelines for Dynamic Lighting, Sun Shadows and
    /// Light Shadows (alone and with the sun's), for each of those made and
    /// not yet given them; a run recorded before is recorded again
    /// (`rewater`). One refused (a page's WebGL2) draws its water as the
    /// game's.
    fn make_water(&mut self, device: &wgpu::Device) {
        if !self.water_on || self.refused.contains(&WATER) {
            return;
        }
        let Some(w) = self.water.as_ref() else { return };
        let layouts = [&self.material_layout, &self.palette_layout];
        let mut made: [Option<[wgpu::RenderPipeline; 2]>; 4] = Default::default();
        let (refused, said) = (&mut self.refused, &mut self.refusals);
        let (lit, sun, points) = (self.lit.as_ref(), self.sun.as_ref(), self.points.as_ref());
        // each lighting there is, but those the water has (`over_lighting`'s
        // order)
        let wanted = [
            lit.is_some() && w.lit.is_none(),
            sun.is_some() && w.sun.is_none(),
            points.is_some() && w.points.is_none(),
            points.is_some_and(|p| p.with_sun.is_some()) && w.both.is_none(),
        ];
        for (k, _) in wanted.iter().enumerate().filter(|w| *w.1) {
            if !refused.contains(&WATER) {
                made[k] = guarded(device, &self.ahead, refused, said, WATER, || w.over_lighting(device, k, layouts, lit, sun, points));
            }
        }
        if made.iter().any(Option::is_some) {
            let [lit, sun, points, both] = made;
            let w = self.water.as_mut().expect("made above");
            w.lit = w.lit.take().or(lit);
            w.sun = w.sun.take().or(sun);
            w.points = w.points.take().or(points);
            w.both = w.both.take().or(both);
            self.water_gen += 1;
        }
    }

    /// Before a world is drawn into `target` over `depth` (a whole frame's):
    /// Improved Water's opaque copy readied for it while the option is on
    /// (`water::Water::prepare`). A target that cannot be read as a texture
    /// gets none (`read_frame_through` keeps the scene in one that can): its
    /// water has its ripples, glints and the sky's reflection, but neither
    /// the scene's reflection nor the shoreline.
    pub fn prepare_water(&mut self, device: &wgpu::Device, target: &wgpu::TextureView, depth: &wgpu::TextureView) {
        let on = self.water_on;
        let Some(w) = self.water.as_mut() else { return };
        if w.prepare(device, on.then_some((target, depth))) {
            self.water_gen += 1;
        }
    }

    /// Records again each run of `g` with water in it whose bundles are from
    /// before Improved Water last changed (turned on or off, its copy's
    /// textures made larger, a lighting's water pipelines made): a run or
    /// two a zone, the rest kept. Returns how many.
    pub fn rewater(&self, device: &wgpu::Device, g: &mut GpuGroup) -> usize {
        let mut n = 0;
        for k in 0..g.runs.len() {
            if g.runs[k].wet && g.runs[k].water_gen != self.water_gen {
                g.runs[k] = self.record_group_run(device, g, g.runs[k].part.clone());
                n += 1;
            }
        }
        n
    }

    /// The pipeline a water batch's first layer is drawn through while
    /// Improved Water is on (`water`), and its key for a run of passes:
    /// `None` while it is off, or for a lighting whose water pipelines a
    /// page's WebGL2 refused (that water then drawn as the game's).
    fn water_of<'a>(&'a self, baked: bool, shade: Shade<'a>) -> Option<(usize, &'a wgpu::RenderPipeline)> {
        let w = self.water.as_ref().filter(|_| self.water_on)?;
        let b = baked as usize;
        match shade {
            Shade::Ps2 => Some((200, &w.ps2)),
            Shade::Lit(_) => w.lit.as_ref().map(|p| (210 + b, &p[b])),
            Shade::Sun(_) => w.sun.as_ref().map(|p| (220 + b, &p[b])),
            Shade::Points(_, false) => w.points.as_ref().map(|p| (230 + b, &p[b])),
            Shade::Points(_, true) => w.both.as_ref().map(|p| (240 + b, &p[b])),
        }
    }

    /// The pipeline a layer pass of blend `blend` is drawn through, and its
    /// key for a run of passes (a pipeline set once while the key stays):
    /// the PS2's, or Dynamic Lighting's, a baked instance's own, Sun Shadows'
    /// or Light Shadows' (`shade`).
    fn pipeline_of<'a>(&'a self, blend: usize, baked: bool, shade: Shade<'a>) -> (usize, &'a wgpu::RenderPipeline) {
        match shade {
            Shade::Ps2 => (blend, &self.pipelines[blend]),
            Shade::Sun(s) => (32 + blend + 8 * baked as usize, &s.pipelines[baked as usize][blend]),
            Shade::Lit(l) => (8 + blend + 8 * baked as usize, &l.pipelines[baked as usize][blend]),
            Shade::Points(p, sun) => (64 + 32 * sun as usize + blend + 8 * baked as usize, &p.pipelines[baked as usize][blend]),
        }
    }

    /// The commands of some of a group's members for one of the two passes,
    /// as `encode_model` issues a model's, through `shade`'s pipelines.
    /// Returns the draw calls.
    fn encode_run<'a>(&'a self, e: &mut wgpu::RenderBundleEncoder<'a>, g: &'a GpuGroup, part: &Part, deferred: bool, shade: Shade<'a>) -> u32 {
        let in_pass = |passes: &[Material]| passes.first().is_some_and(|p| (p.blend != 0) == deferred);
        e.set_bind_group(0, shade.group0().unwrap_or(&self.frame_bg), &[]);
        e.set_bind_group(2, &self.identity_palette, &[]);
        if let Some(bg) = shade.group3() {
            e.set_bind_group(3, bg, &[]);
        }
        e.set_vertex_buffer(0, g.vertices.slice(..));
        // (every member's instances in the one buffer, each drawn from its
        // first: a buffer set again a member cost as much as its draws)
        e.set_vertex_buffer(1, g.instances.slice(..));
        e.set_vertex_buffer(2, g.statics.slice(..));
        e.set_index_buffer(g.indices.slice(..), wgpu::IndexFormat::Uint32);
        let batches = |m: &Member| part.batches.clone().unwrap_or(0..m.batches.len());
        let mut current = usize::MAX;
        let mut draws = 0;
        // group 0 is the water's own while a water layer is drawn (`water`)
        let mut wet = false;
        for m in g.members[part.span.clone()].iter().filter(|m| m.instances > 0) {
            if !m.batches[batches(m)].iter().any(|(_, passes)| in_pass(passes)) {
                continue;
            }
            for (bi, (range, passes)) in m.batches.iter().enumerate().take(batches(m).end).skip(batches(m).start) {
                if !in_pass(passes) {
                    continue;
                }
                let water = m.water.get(bi).copied().unwrap_or(false);
                for (li, p) in passes.iter().enumerate() {
                    let range = match &part.slice {
                        Some((layer, _)) if *layer != li => continue,
                        Some((_, some)) => some,
                        None => range,
                    };
                    let through = if water && li == 0 { self.water_of(m.baked, shade) } else { None };
                    if through.is_some() != wet {
                        wet = through.is_some();
                        let frame = match (wet, self.water.as_ref()) {
                            (true, Some(w)) => &w.bg,
                            _ => shade.group0().unwrap_or(&self.frame_bg),
                        };
                        e.set_bind_group(0, frame, &[]);
                        // traced, the water's group 3 holds the top level too
                        if let (Some(w3), Some(g3)) = (shade.water3(), shade.group3()) {
                            e.set_bind_group(3, if wet { w3 } else { g3 }, &[]);
                        }
                    }
                    let (key, pipeline) = through.unwrap_or_else(|| self.pipeline_of(p.blend, m.baked, shade));
                    if key != current {
                        e.set_pipeline(pipeline);
                        current = key;
                    }
                    e.set_bind_group(1, &p.bg, &[]);
                    e.draw_indexed(range.clone(), 0, m.instance0..m.instance0 + m.instances);
                    draws += 1;
                }
            }
        }
        draws
    }

    /// Moves the instances of a group's `member`-th model (as many as it was
    /// uploaded with); held as a model's are (`hold_writes`).
    pub fn set_group_instances(&self, queue: &wgpu::Queue, g: &GpuGroup, member: usize, instances: &[[[f32; 4]; 4]]) {
        let Some(m) = g.members.get(member) else { return };
        let n = instances.len().min(m.instances as usize);
        self.held.borrow_mut().write(queue, &g.instances, m.instance0 as u64 * 64, bytemuck::cast_slice(&instances[..n]), None);
        if self.rt_device {
            let mut mats = m.mats.borrow_mut();
            mats.clear();
            mats.extend_from_slice(&instances[..n]);
        }
        // where it is now, for Light Shadows' casters (an animated prop)
        if m.moves {
            m.posed.set(m.own.and_then(|b| sunshadow::world_box(b, false, &instances[..n])));
            let mut each = m.posed_each.borrow_mut();
            for (to, b) in each.iter_mut().zip(instance_boxes_padded(m.own, &instances[..n])) {
                *to = b;
            }
        }
    }
}

/// Whether a batch of LOD level `lod` (`esf::Batch::lod`) is drawn while its
/// model's level is `level` (`GpuModel::level`): a batch in no level always,
/// one in a level only while that level is the model's.
fn level_drawn(lod: Option<u8>, level: Option<u8>) -> bool {
    lod.is_none() || lod == level
}

/// Whether a group draws a batch: a group's members are never moved closer or
/// further, so of a skinned LOD body only the near level, 0.
fn group_drawn(b: &esf::Batch) -> bool {
    b.lod.is_none_or(|l| l == 0)
}

/// The vertices of a model as the shader takes them.
fn vertices_of(m: &esf::Model) -> Vec<Vertex> {
    (0..m.pos.len())
        .map(|i| Vertex {
            pos: m.pos[i],
            uv: m.uv[i],
            normal: m.normal[i],
            color: m.color[i],
            bones: m.bones.get(i).copied().unwrap_or([255; 4]),
            weights: m.weights.get(i).copied().unwrap_or([0; 4]),
        })
        .collect()
}

/// A material with no layer at all draws once, untextured.
const UNTEXTURED: [esf::Layer; 1] = [esf::Layer {
    flags: 1,
    texture: 0,
    wrap: 0,
    blend: 0,
    color: [255; 4],
    uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    lod_bias: 0.8,
    uv_rate: [0.0, 0.0],
    emissive: [0; 4],
}];

fn layers_of(b: &esf::Batch) -> &[esf::Layer] {
    if b.layers.is_empty() { &UNTEXTURED } else { &b.layers }
}

/// A layer's blend as the shaders read it (flags.y): 0 opaque and alpha
/// tested, 1 blended over what is behind, 2 added to it or taken from it, which
/// a storm's fog only fades (shader.wgsl's `fogged`).
fn blend_flag(blend: usize) -> f32 {
    match blend {
        0 => 0.0,
        1 | 2 => 2.0,
        _ => 1.0,
    }
}

/// A layer's blend mode, uniform and sampler (0 repeat, 1 clamp, 2 mirror),
/// `textured` if its texture resolved.
fn layer_state(l: &esf::Layer, textured: bool) -> (usize, LayerUniform, usize) {
    let blend = (l.blend.clamp(0, 4)) as usize;
    let k = l.uv_coeffs();
    // The layer colour reaches the GS as c/255 × 128 and modulates by /128:
    // a tint of c/255.
    let tint = l.color.map(|c| c as f32 / 255.0);
    let base = LayerUniform {
        tint,
        flags: [textured as i32 as f32, blend_flag(blend), gs_lod_k(l.lod_bias), 0.0],
        uv0: [k[0], k[1], k[2], k[3]],
        uv1: [k[4], k[5], l.uv_rate[0], l.uv_rate[1]],
        // as UploadPerMaterial converts it: c/255; w a White dye's flag
        emissive: {
            let e = l.emissive.map(|c| c as f32 / 255.0);
            [e[0], e[1], e[2], (l.color == WHITE_DYE) as i32 as f32]
        },
    };
    let si = match l.wrap {
        1 | 2 => 1,
        3 => 2,
        _ => 0,
    };
    (blend, base, si)
}

/// The lighting features' names, as `Renderer::refusals` says them.
const LIT: &str = "Dynamic Lighting";
const SKY: &str = "Improved Sky";
const SUN: &str = "Sun Shadows";
const RT: &str = "Ray Tracing";
const POINTS: &str = "Light Shadows";
const SHELL: &str = "Aura shells";
const TRIM: &str = "Trim auras";
const WATER: &str = "Improved Water";
const TEMPEST: &str = "Advanced Weather";
const SEALIFE: &str = "Underwater Life";
const UNDERSEA: &str = "Improved Water from under it";

/// What `make` makes (a lighting feature's maps, samplers and pipelines),
/// unless a page's WebGL2 refuses it. A browser's GL driver may refuse a
/// shader every other takes (its compiler's own limits and bugs), and a
/// refusal was an error nothing caught: a panic, the client stopped at every
/// world entry for as long as the option stayed on. On WebGL2 `make` runs
/// under error scopes (`caught`): refused, nothing is made, and `what` is
/// kept in `refused` and what it said in `said`. Elsewhere (natively, and a
/// page on WebGPU, whose scopes answer only later) `make` alone. What was
/// compiled ahead of it is found by `make` (`ahead`, `kept`).
fn guarded<T>(device: &wgpu::Device, ahead: &ahead::Ahead, refused: &mut Vec<&'static str>, said: &mut Vec<String>, what: &'static str, make: impl FnOnce() -> Option<T>) -> Option<T> {
    #[cfg_attr(target_arch = "wasm32", allow(clippy::let_unit_value))]
    let _lent = ahead.lend();
    if !(cfg!(target_arch = "wasm32") && device_info(device).backend == wgpu::Backend::Gl) {
        return make();
    }
    caught(device, refused, said, what, make)
}

/// `make` under error scopes (`guarded`): what it made, or `None` with
/// `what` kept in `refused` and its first error in `said` when it raised
/// any. wgpu's own backends (GL among them) answer a scope at once.
fn caught<T>(device: &wgpu::Device, refused: &mut Vec<&'static str>, said: &mut Vec<String>, what: &'static str, make: impl FnOnce() -> Option<T>) -> Option<T> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let made = make();
    // innermost first
    let errors = [ready(validation.pop()), ready(internal.pop()), ready(memory.pop())];
    let Some(e) = errors.into_iter().flatten().flatten().next() else { return made };
    let text: String = e.to_string().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect();
    refused.push(what);
    said.push(format!("{what}: {text}"));
    None
}

/// `make` (a texture) under an out-of-memory and a validation scope: what it
/// made, or `None` if the device refused it (Hoofbite's Iris Xe of
/// 2026-11-17, whose refusal reached wgpu's default handler, a panic). A
/// scope that does not answer at once (a page's WebGPU) takes it as made.
pub(crate) fn made_safely<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Option<T> {
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let made = make();
    let errors = [ready(validation.pop()), ready(memory.pop())];
    if let Some(e) = errors.into_iter().flatten().flatten().next() {
        let text: String = e.to_string().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
        eprintln!("graphics: a texture refused: {text}");
        return None;
    }
    Some(made)
}

/// A future's output if it has one now, without waiting.
fn ready<F: std::future::Future>(f: F) -> Option<F::Output> {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(v) => Some(v),
        std::task::Poll::Pending => None,
    }
}

/// A shader's text with its lines ended as this source's are (`\n`): a
/// Windows checkout (git's `core.autocrlf`, the default there and on
/// GitHub's Windows runners) ends `include_str!`'s lines `\r\n`, and the
/// receivers' modules are made by finding lit.wgsl's lines in it
/// (`sunshadow::shadowed_lit`, `lightshadow::receivers_wgsl`), which a `\r`
/// left unfound: Sun Shadows and Light Shadows were never made in the
/// Windows release (2026-11-12, a player's "the release shadows wasn't
/// working, built from source it worked").
pub(crate) fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

pub(crate) fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    }
}

/// A texture's bytes over its levels at 4 a texel.
pub fn texture_bytes(t: &wgpu::Texture) -> u64 {
    (0..t.mip_level_count()).map(|k| u64::from((t.width() >> k).max(1)) * u64::from((t.height() >> k).max(1)) * 4).sum()
}

/// A texture of `levels` (the base first, each half the one before), as
/// the surface cache puts a surface's levels in the GS's memory.
pub(crate) fn upload_levels(device: &wgpu::Device, queue: &wgpu::Queue, levels: &[esf::Image]) -> wgpu::TextureView {
    let base = &levels[0];
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("surface"),
        size: wgpu::Extent3d { width: base.width, height: base.height, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (k, l) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: k as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &l.rgba,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(l.width * 4), rows_per_image: Some(l.height) },
            wgpu::Extent3d { width: l.width, height: l.height, depth_or_array_layers: 1 },
        );
    }
    tex.create_view(&Default::default())
}

fn upload_rgba(device: &wgpu::Device, queue: &wgpu::Queue, w: u32, h: u32, rgba: &[u8]) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("surface"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TEXTURE_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        tex.as_image_copy(),
        rgba,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
        size,
    );
    tex.create_view(&Default::default())
}

/// A depth buffer the size of the target.
pub fn depth_view(device: &wgpu::Device, w: u32, h: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            // read by the Ambient Occlusion's passes (`ao`)
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

impl Renderer {
    /// Before `curve.scene_target`, for a frame drawn into `color`: where the
    /// fans set read the frame they are drawn over (`fans_read_frame`, the
    /// ground fog a PS2 frame keeps) and `color` cannot be copied (a page's
    /// canvas, a GL window), the scene goes through the curve's texture,
    /// which can (`curve::Curve::set_through`); otherwise as before.
    pub fn read_frame_through(&mut self, color: &wgpu::TextureView) {
        let usage = color.texture().usage();
        // and Improved Water's copy reads it as a texture (`water`), while
        // the last frame had water in view (the first frame of some has
        // no copy: its shoreline and the scene's reflection a frame late),
        // or while the eye is in it (`undersea`, whichever way it looks)
        let through = (self.fans_read_frame() && !usage.contains(wgpu::TextureUsages::COPY_SRC)) || (self.water_on && (self.water_seen.get() || self.under.is_some()) && !usage.contains(wgpu::TextureUsages::TEXTURE_BINDING));
        self.curve.set_through(through);
    }
}

/// Renders one frame offscreen and returns it as RGBA8 rows (for `--shot`),
/// with the particles' billboards (view, projection, batches) if any.
#[allow(clippy::too_many_arguments)]
pub fn capture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    w: u32,
    h: u32,
    view: &View,
    items: &[Draw],
    particles: Option<(Mat4, Mat4, &[billboard::Batch], &Textures)>,
) -> Vec<u8> {
    capture_with_sky(device, queue, renderer, w, h, view, items, particles, None)
}

/// `capture`, with the sky's billboards (the stars, the lightning patches)
/// drawn behind the world through the sky's view, and the fans `set_fans`
/// set after them.
#[allow(clippy::too_many_arguments)]
pub fn capture_with_sky(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    w: u32,
    h: u32,
    view: &View,
    items: &[Draw],
    particles: Option<(Mat4, Mat4, &[billboard::Batch], &Textures)>,
    sky: Option<(Mat4, Mat4, &[billboard::Batch], &Textures)>,
) -> Vec<u8> {
    capture_around(device, queue, renderer, w, h, view, items, particles, sky, |_, _, _, _| {})
}

/// `capture_with_sky` with `between` drawn between the labels and the 2D
/// layer, as `Renderer::draw_text_around` draws it (the minimap): given the
/// encoder, the target and its depth, and the target's size (the Render
/// Scale's, `w` x `h` times it).
#[allow(clippy::too_many_arguments)]
pub fn capture_around(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut Renderer,
    w: u32,
    h: u32,
    view: &View,
    items: &[Draw],
    particles: Option<(Mat4, Mat4, &[billboard::Batch], &Textures)>,
    sky: Option<(Mat4, Mat4, &[billboard::Batch], &Textures)>,
    between: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::TextureView, &wgpu::TextureView, (u32, u32)),
) -> Vec<u8> {
    let format = TARGET_FORMAT;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("capture"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let row = (w * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let depth = depth_view(device, w, h);
    let mut enc = device.create_command_encoder(&Default::default());
    let tv = target.create_view(&Default::default());
    // the frame at the Render Scale's size (the target's own at 1), the scene
    // into the Brightness curve's texture when one is set
    let f = renderer.scale.targets(device, &tv, &depth, (w, h));
    renderer.read_frame_through(&f.color);
    let scene = renderer.curve.scene_target(device, f.size);
    let st = scene.as_ref().unwrap_or(&f.color);
    // the Ambient Occlusion's passes over its opaque half, while set (`ao`)
    renderer.ao.prepare(device, &f);
    // and Improved Water's copy, while it is on (`water`)
    renderer.prepare_water(device, st, &f.depth);
    renderer.note_frame(&f);
    renderer.prepare_tempest(device, queue, &f, st);
    renderer.draw(queue, &mut enc, st, &f.depth, view, items);
    if let Some((v, p, batches, textures)) = sky.filter(|_| !renderer.submerged()) {
        renderer.draw_sky_billboards(device, queue, &mut enc, st, &f.depth, v, p, batches, textures);
    }
    if let Some((v, p, _, textures)) = particles {
        renderer.draw_decor(device, queue, &mut enc, st, &f.depth, v, p, textures);
    }
    renderer.draw_fans(device, queue, &mut enc, st, &f.depth, view);
    // with Edge Smoothing or Glow the plates after their passes (`finish`)
    let finishing = renderer.curve.finishing();
    // and with Advanced Weather after its air
    let late = finishing || renderer.tempest.over_plates() || renderer.under.is_some();
    if !late {
        renderer.draw_plates(device, &mut enc, st, &f.depth, f.size);
    }
    if let Some((v, p, batches, textures)) = particles {
        renderer.draw_billboards_and_shadows(device, queue, &mut enc, st, &f.depth, v, p, batches, textures, view);
    }
    renderer.end_undersea(&mut enc, &f.depth);
    renderer.draw_tempest(&mut enc, st, &f.depth);
    if late {
        renderer.curve.finish_scene(queue, &mut enc);
        let over = renderer.curve.scene_now();
        let st = over.as_ref().unwrap_or(st);
        renderer.draw_tempest_drops(&mut enc, st, &f.depth);
        renderer.draw_plates(device, &mut enc, st, &f.depth, f.size);
    }
    renderer.curve.apply(queue, &mut enc, &f.color);
    renderer.draw_text_around(device, &mut enc, &f.color, &f.depth, f.size, |enc| between(enc, &f.color, &f.depth, f.size));
    renderer.scale.resolve(&mut enc, &tv);
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([enc.finish()]);
    readback.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = readback.slice(..).get_mapped_range().expect("mapped readback");
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h as usize {
        out.extend_from_slice(&data[y * row as usize..y * row as usize + w as usize * 4]);
    }
    out
}

/// One instance, untransformed.
pub const IDENTITY: [[f32; 4]; 4] = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]];

/// Textures out of a library: the surface a DictID names in the library's
/// view, wherever it was registered, decoded; keyed by the id and the disc
/// its record came off (`esf::Library::texture_key`), so a 2002 texture and
/// its Frontiers namesake are two textures, and an unchanged one is one.
pub struct LibraryTextures<'a>(pub &'a esf::Library);

/// Textures a server's decorations use that no file of the library holds (a
/// tent's cloth of another world's zone as a present's paper, a tree's leaves
/// as tinsel: `decorlights`'s assets), by DictID: their levels, decoded once.
/// A texture the library has is the library's; one of these is drawn only
/// where nothing loaded names its id, and keyed apart from any that does.
static DECOR_TEXTURES: std::sync::Mutex<Vec<(i32, std::sync::Arc<Vec<esf::Image>>)>> = std::sync::Mutex::new(Vec::new());

/// Keeps `levels` as decoration texture `id` (`DECOR_TEXTURES`); a second for
/// the same id takes the first's place.
pub fn set_decor_texture(id: i32, levels: Vec<esf::Image>) {
    let mut g = DECOR_TEXTURES.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|(i, _)| *i != id);
    g.push((id, std::sync::Arc::new(levels)));
}

/// Decoration texture `id`'s levels, if one is kept.
pub fn decor_texture(id: i32) -> Option<std::sync::Arc<Vec<esf::Image>>> {
    DECOR_TEXTURES.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(i, _)| *i == id).map(|(_, l)| l.clone())
}

/// The bit a decoration texture's key carries (`DECOR_TEXTURES`): never a
/// library texture's key.
pub(crate) const DECOR_KEY: u64 = 1 << 62;

/// The tattoos' patterns read so far, by pattern (`tattoo::Woad::of`, off the
/// disc's own face: never a texture pack's).
static WOADS: std::sync::Mutex<Vec<(u8, std::sync::Arc<tattoo::Woad>)>> = std::sync::Mutex::new(Vec::new());

impl LibraryTextures<'_> {
    /// Tattoo pattern `pattern` read off its face in this library; none for a
    /// pattern of none or a library without the face.
    fn woad(&self, pattern: u8) -> Option<std::sync::Arc<tattoo::Woad>> {
        let face = tattoo::pattern_face(pattern)?;
        let mut g = WOADS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, w)) = g.iter().find(|(p, _)| *p == pattern) {
            return Some(w.clone());
        }
        let (c, s) = self.0.surface(face as i32)?;
        let im = s.decode(&c.data)?;
        let w = std::sync::Arc::new(tattoo::Woad::of(pattern, &im.rgba, im.width, im.height)?);
        g.push((pattern, w.clone()));
        Some(w)
    }

    /// The surface a DictID names in the library's view, its container, and
    /// the disc its record came off.
    fn surface(&self, id: i32) -> Option<(&esf::Container, esf::Surface, esf::Era)> {
        let r = self.0.lookup(id)?;
        let (c, s) = self.0.surface(id)?;
        Some((c, s, self.0.era_of(r.file)))
    }

    /// A texture's trim (`trimart`) as this library draws it: every trim
    /// on Frontiers' art, the plate's gold alone on the 2002 disc's (F9:
    /// its other sets' art is other art, which the rules were not read off).
    fn trim_of(&self, id: i32) -> Option<trimart::Trim> {
        let t = trimart::trim_of(id as u32)?;
        match self.surface(id).map(|(_, _, era)| era) {
            Some(esf::Era::Y2002) if t != trimart::Trim::Gold => None,
            _ => Some(t),
        }
    }
}

/// One recolour of a texture (`recolor`), with what it reads besides the
/// levels, so that it can be made on any thread.
enum Step {
    /// A barbarian's chest, its pattern's woad off or left.
    Chest(u8),
    /// The face's own woad off (where it is the face it was made from at the
    /// first), the pattern's on.
    Tattoo { own: Option<std::sync::Arc<tattoo::Woad>>, plain: bool, put: Option<std::sync::Arc<tattoo::Woad>> },
    /// A texture's trim as a mask (`trimglow`), each level its own.
    Mask(trimart::Trim),
    /// A pet's clothing or body dye: the clothing read off the texture it was
    /// made from at the first (`petart`); none for a texture of no clothing,
    /// which is all body.
    Cloth(u32, Option<petart::Cloth>),
    /// A piece's trim in a dye's colour: the trim read off the texture it was
    /// made from (a MUL before it changed the texels' colours, not which are
    /// trim).
    Trim(u32, Option<trimart::Trim>),
    /// Every texel; or, for clothes that paint some of the skin, a shade
    /// there alone.
    Colour(u32, Option<recolor::SkinRef>, Option<&'static [[f32; 4]]>),
}

impl Step {
    /// Whether it reads the levels of the texture recoloured at the first.
    fn reads_root(&self) -> bool {
        matches!(self, Step::Cloth(_, Some(_)) | Step::Trim(_, Some(_)))
    }

    /// `levels` recoloured; `root` those of the texture recoloured at the
    /// first, none where they are `levels`.
    fn apply(&self, mut levels: Vec<esf::Image>, root: Option<&[esf::Image]>) -> Vec<esf::Image> {
        let texels = |levels: &mut [esf::Image], make: &dyn Fn(&mut [Vec<u8>])| {
            let mut rgba: Vec<Vec<u8>> = levels.iter_mut().map(|l| std::mem::take(&mut l.rgba)).collect();
            make(&mut rgba);
            for (l, px) in levels.iter_mut().zip(rgba) {
                l.rgba = px;
            }
        };
        let base = |levels: &[esf::Image]| -> Vec<(Vec<u8>, u32)> { root.unwrap_or(levels).iter().map(|l| (l.rgba.clone(), l.width)).collect() };
        match self {
            Step::Chest(pattern) => {
                for l in &mut levels {
                    tattoo::chest(&mut l.rgba, l.width, l.height, *pattern);
                }
            }
            Step::Tattoo { own, plain, put } => {
                for l in &mut levels {
                    tattoo::lay(&mut l.rgba, l.width, l.height, own.as_deref(), *plain, put.as_deref());
                }
            }
            Step::Mask(trim) => {
                for l in &mut levels {
                    l.rgba = recolor::trim_mask_of(&l.rgba, l.width, l.height, *trim);
                }
            }
            Step::Cloth(r, Some(cloth)) => {
                let base = base(&levels);
                texels(&mut levels, &|rgba| recolor::cloth_levels(rgba, &base, *r, *cloth));
            }
            Step::Cloth(r, None) if r >> 24 == recolor::BARE => texels(&mut levels, &|rgba| recolor::recolor_levels(rgba, recolor::MUL << 24 | (r & 0xFF_FFFF))),
            Step::Trim(r, Some(trim)) => {
                let base = base(&levels);
                texels(&mut levels, &|rgba| recolor::trim_levels(rgba, &base, *r, *trim));
            }
            Step::Cloth(_, None) | Step::Trim(_, None) => {}
            Step::Colour(r, from, parts) => match (parts, from) {
                (Some(parts), Some(from)) => {
                    for l in &mut levels {
                        recolor::recolor_skin_in(&mut l.rgba, l.width, l.height, *r, from, parts);
                    }
                }
                _ => texels(&mut levels, &|rgba| recolor::recolor_levels_from(rgba, *r, *from)),
            },
        }
        levels
    }
}

impl LibraryTextures<'_> {
    /// Recoloured texture `id`'s step from `source` by `r`.
    fn step(&self, id: i32, source: i32, r: u32) -> Step {
        let root = recolor::root_of(source);
        match r >> 24 {
            recolor::TATTOO if root as u32 == tattoo::CHEST_ART => Step::Chest(tattoo::pattern_of(r)),
            recolor::TATTOO => Step::Tattoo { own: tattoo::own_pattern(root as u32).and_then(|p| self.woad(p)), plain: source == root, put: self.woad(tattoo::pattern_of(r)) },
            recolor::TRIM_MASK => Step::Mask(self.trim_of(source).unwrap_or(trimart::Trim::Parts(&[]))),
            recolor::CLOTH | recolor::BARE => Step::Cloth(r, petart::cloth_of(root as u32)),
            recolor::TRIM => Step::Trim(r, self.trim_of(root)),
            mode => {
                let from = recolor::shaded_from(id);
                Step::Colour(r, from, skinart::painted(root as u32).filter(|_| mode == recolor::SKIN && from.is_some()))
            }
        }
    }

    /// Recoloured texture `id`'s surface and every step from it, as `levels`
    /// goes down them; none where it is no surface's.
    fn recipe(&self, id: i32) -> Option<((&esf::Container, esf::Surface, esf::Era), detail::Recipe)> {
        let mut steps = Vec::new();
        let mut at = id;
        while self.surface(at).is_none() {
            let (source, r) = recolor::source_of(at)?;
            steps.push(self.step(at, source, r));
            at = source;
            if steps.len() > 16 {
                return None;
            }
        }
        steps.reverse();
        let make = move |levels: Vec<esf::Image>| {
            let root = steps.iter().skip(1).any(Step::reads_root).then(|| levels.clone());
            steps.iter().enumerate().fold(levels, |l, (k, s)| s.apply(l, root.as_deref().filter(|_| k > 0)))
        };
        Some((self.surface(at)?, std::sync::Arc::new(make)))
    }
}

/// With a pack set (`set_pack`), a surface it has a stand-in for is drawn
/// as the pack's levels, keyed apart (its generation in bits 40 and up);
/// every other texture, and every texture with none set, is the surface's
/// own under its own key.
///
/// A recoloured texture's id ([`recolor::recolored`]: a body's part a player
/// recoloured) is its source's levels, recoloured, under a key of its own; a
/// texture's own id resolves as it always did.
impl TextureSource for LibraryTextures<'_> {
    fn image(&self, id: i32) -> Option<esf::Image> {
        self.levels(id).into_iter().next()
    }
    fn levels(&self, id: i32) -> Vec<esf::Image> {
        let Some((c, s, era)) = self.surface(id) else {
            return match recolor::source_of(id) {
                Some((source, r)) => {
                    let (step, root) = (self.step(id, source, r), recolor::root_of(source));
                    let base = (step.reads_root() && root != source).then(|| self.levels(root));
                    step.apply(self.levels(source), base.as_deref())
                }
                // a decoration's texture no file holds (`DECOR_TEXTURES`)
                None => decor_texture(id).map(|l| l.as_ref().clone()).unwrap_or_default(),
            };
        };
        if !OWN_ONLY.with(|o| o.get())
            && let Some(l) = pack().and_then(|p| p.levels(c, &s, era)).filter(|l| !l.is_empty())
        {
            return l;
        }
        s.decode_levels(&c.data)
    }
    fn key(&self, id: i32) -> u64 {
        if self.surface(id).is_none()
            && let Some((source, r)) = recolor::source_of(id)
        {
            return recolor::key_for(id, self.key(source), r);
        }
        if self.surface(id).is_none() && decor_texture(id).is_some() {
            return id as u32 as u64 | DECOR_KEY;
        }
        let key = self.0.texture_key(id);
        let Some(p) = pack() else { return key };
        match self.surface(id) {
            Some((c, s, era)) if p.replaces(key, c, &s, era) => key | p.generation() << 40,
            _ => key,
        }
    }
    fn native_size(&self, id: i32) -> Option<(u32, u32)> {
        if let Some((_, s)) = self.0.surface(id) {
            return Some((s.width.max(0) as u32, s.height.max(0) as u32));
        }
        if let Some((source, _)) = recolor::source_of(id) {
            return self.native_size(source);
        }
        decor_texture(id).and_then(|l| l.first().map(|i| (i.width, i.height)))
    }
    fn pending(&self, id: i32, key: u64, upload_room: u64) -> Option<(u32, u32, u32)> {
        let (c, s, era) = self.surface(id)?;
        pack()?.request(key, c, &s, era, upload_room)
    }
    fn packed(&self, id: i32) -> Option<std::sync::Arc<packed::Packed>> {
        let (c, s, era) = self.surface(id)?;
        pack()?.packed(c, &s, era)
    }
    fn own_levels(&self, id: i32) -> Vec<esf::Image> {
        match self.surface(id) {
            Some((c, s, _)) => s.decode_levels(&c.data),
            // a recolour of the game's own levels, its source's pack's
            // stand-in left out all the way down (`OWN_ONLY`)
            None => {
                let was = OWN_ONLY.with(|o| o.replace(true));
                let levels = self.levels(id);
                OWN_ONLY.with(|o| o.set(was));
                levels
            }
        }
    }
    fn own_key(&self, id: i32) -> u64 {
        // a recolour's own: of its source's own (equal to `key` only where no
        // pack stands in anywhere down the chain)
        if self.surface(id).is_none()
            && let Some((source, r)) = recolor::source_of(id)
        {
            return recolor::key_for(id, self.own_key(source), r);
        }
        self.0.texture_key(id)
    }
    fn derived(&self, id: i32) -> bool {
        self.surface(id).is_none() && recolor::source_of(id).is_some()
    }
    fn request_model(&self, id: i32, key: u64) -> bool {
        let Some((c, s, era)) = self.surface(id) else {
            return self.recipe(id).zip(pack()).is_some_and(|(((c, s, era), recipe), p)| p.request_recoloured(key, c, &s, era, 0, recipe));
        };
        pack().is_some_and(|p| p.request_model(key, c, &s, era))
    }
    fn part_size(&self, id: i32) -> Option<(u32, u32, u32)> {
        // (a recolour's is its source's)
        let p = pack()?;
        let (c, s, era) = self.surface(id).or_else(|| self.surface(recolor::root_of(id)))?;
        p.part_size(c, &s, era)
    }
    fn request_part(&self, id: i32, key: u64, skip: u32) -> bool {
        let Some((c, s, era)) = self.surface(id) else {
            return self.recipe(id).zip(pack()).is_some_and(|(((c, s, era), recipe), p)| p.request_recoloured(key, c, &s, era, skip, recipe));
        };
        pack().is_some_and(|p| p.request_part(key, c, &s, era, skip))
    }
}

thread_local! {
    /// `LibraryTextures::own_levels` making a recolour: every surface down
    /// its chain read as the game's own, never a pack's stand-in.
    static OWN_ONLY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn library_textures(lib: &esf::Library) -> LibraryTextures<'_> {
    LibraryTextures(lib)
}

#[cfg(test)]
mod pose_tests {
    use super::*;

    /// A skinned model's posed box (`Pose`, `GpuModel::posed_box`) holds
    /// every vertex where `vs_main` skins it (each bone's matrix times the
    /// vertex, weighed by its share of the four weights, a bone past the
    /// palette left out; a vertex no bone weighs where it is) and its
    /// instance places it: bodies of 1,200 vertices on 40 bones, posed by
    /// turned, scaled and moved bones, some vertices weighing a bone past the
    /// palette, some none. The control: the box the bind pose makes misses
    /// vertices once they are posed.
    /// A click's ray meets a body where its bones place their shares of it
    /// (`Pose::ray_hit`), not where they sat at rest: an arm raised by its
    /// bone is met up where it is drawn and missed where it hung, and the
    /// torso is met in front of the arm's old place; past the body, none.
    #[test]
    fn a_click_meets_the_body_where_its_bones_place_it() {
        let v = |pos: [f32; 3], bone: u8| Vertex { pos, uv: [0.0; 2], normal: [0.0, 1.0, 0.0], color: [1.0; 4], bones: [bone, 255, 255, 255], weights: [255, 0, 0, 0] };
        // a torso (bone 0) 0.4 wide from 0 to 1.6 up, an arm (bone 1) hanging
        // at x 0.5..0.6 from 0.8 to 1.4
        let verts = vec![v([-0.2, 0.0, -0.1], 0), v([0.2, 1.6, 0.1], 0), v([0.5, 0.8, -0.05], 1), v([0.6, 1.4, 0.05], 1)];
        let at = Vec3::new(100.0, 10.0, 200.0);
        let mut pose = Pose::of(&verts, &[Mat4::from_translation(at).to_cols_array_2d()]);
        let ray = |x: f32, y: f32| (at + Vec3::new(x, y, -5.0), at + Vec3::new(x, y, 5.0));
        let hit = |p: &Pose, x: f32, y: f32| {
            let (a, b) = ray(x, y);
            p.ray_hit(a, b, 0.0)
        };
        assert!(hit(&pose, 0.0, 1.0).is_some(), "the torso");
        assert!(hit(&pose, 0.55, 1.0).is_some(), "the arm hanging");
        assert!(hit(&pose, 1.5, 1.0).is_none(), "beside the body");
        // the arm's bone lifts it 1.0 up and 0.5 out
        let mut palette = vec![Mat4::IDENTITY; 2];
        palette[1] = Mat4::from_translation(Vec3::new(0.5, 1.0, 0.0));
        pose.set_palette_for_test(&palette);
        assert!(hit(&pose, 0.55, 1.0).is_none(), "the arm's old place");
        assert!(hit(&pose, 1.05, 2.0).is_some(), "the arm raised");
        assert!(hit(&pose, 0.0, 1.0).is_some(), "the torso still");
        // a pad reaches a cursor just off its outline
        let (a, b) = ray(0.25, 1.0);
        assert!(pose.ray_hit(a, b, 0.0).is_none() && pose.ray_hit(a, b, 0.08).is_some(), "the pad");
        // the share of the way: the torso's front face at z -0.1 of -5..5
        let t = hit(&pose, 0.0, 1.0).unwrap();
        assert!((t - 0.49).abs() < 1e-4, "{t}");
    }

    #[test]
    fn a_posed_box_holds_every_vertex_as_skinned() {
        let mut seed = 3u64;
        let mut r = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut missed_bind = 0;
        for body in 0..40 {
            let verts: Vec<Vertex> = (0..1200)
                .map(|k| {
                    let (b, w) = match k % 50 {
                        0 => ([255; 4], [0; 4]),
                        1 => ([3, 80, 255, 255], [128, 127, 0, 0]),
                        _ => ([(r() * 40.0) as u8, (r() * 40.0) as u8, (r() * 40.0) as u8, 255], [(r() * 200.0) as u8 + 1, (r() * 60.0) as u8, (r() * 20.0) as u8, 0]),
                    };
                    Vertex { pos: [r() - 0.5, r() * 1.9, r() * 0.6 - 0.3], uv: [0.0; 2], normal: [0.0, 1.0, 0.0], color: [1.0; 4], bones: b, weights: w }
                })
                .collect();
            let at = Vec3::new(25_300.0 + 50.0 * r(), 40.0, 15_700.0 + 50.0 * r());
            let instance = Mat4::from_scale_rotation_translation(Vec3::splat(0.8 + 0.4 * r()), glam::Quat::from_rotation_y(6.28 * r()), at).to_cols_array_2d();
            let mut pose = Pose::of(&verts, &[instance]);
            let bind = pose.world().expect("a box");
            let palette: Vec<Mat4> = (0..MAX_BONES)
                .map(|_| Mat4::from_scale_rotation_translation(Vec3::splat(0.7 + 0.6 * r()), glam::Quat::from_euler(glam::EulerRot::YXZ, 6.28 * r(), 3.0 * r() - 1.5, r() - 0.5), Vec3::new(2.0 * r() - 1.0, 2.0 * r() - 1.0, 2.0 * r() - 1.0)))
                .collect();
            pose.palette.copy_from_slice(&palette);
            pose.found = None;
            let (lo, hi) = pose.world().expect("a box");
            let place = Mat4::from_cols_array_2d(&instance);
            for v in &verts {
                let p = glam::Vec4::new(v.pos[0], v.pos[1], v.pos[2], 1.0);
                let wsum: u32 = v.weights.iter().map(|&w| w as u32).sum();
                let own = if wsum > 0 {
                    let mut sp = glam::Vec4::ZERO;
                    for k in 0..4 {
                        if (v.bones[k] as usize) < MAX_BONES && v.weights[k] > 0 {
                            sp += palette[v.bones[k] as usize] * p * (v.weights[k] as f32 / wsum as f32);
                        }
                    }
                    sp.truncate()
                } else {
                    p.truncate()
                };
                let w = place.transform_point3(own);
                assert!(w.cmpge(lo).all() && w.cmple(hi).all(), "body {body}: {w} outside {lo}..{hi}");
                missed_bind += !(w.cmpge(bind.0).all() && w.cmple(bind.1).all()) as usize;
            }
        }
        assert!(missed_bind > 1000, "the control: the bind pose's box misses {missed_bind} posed vertices");
    }
}

#[cfg(test)]
mod tests {
    use super::level_drawn;

    /// A terrain's chunks (`Member::chunks`): its batch's triangles in runs
    /// of `CHUNK_TRIS`, in order, the last one short, each box round its own
    /// vertices under the instance's matrix (and `CHUNK_PAD` more); the runs
    /// kept drawn with their neighbours as one range, in order, the batch
    /// whole when every run is kept.
    #[test]
    fn a_terrain_is_cut_into_runs_and_drawn_by_the_runs_kept() {
        use super::{CHUNK_PAD, CHUNK_TRIS, Chunk, Vertex, chunks_of};
        use glam::{Mat4, Vec3};
        // a row of triangles along x, one a unit, at Freeport
        let tris = 3 * CHUNK_TRIS + 5;
        let verts: Vec<Vertex> = (0..=tris + 1).map(|k| Vertex { pos: [k as f32, (k % 2) as f32, 0.0], uv: [0.0; 2], normal: [0.0, 1.0, 0.0], color: [0.0; 4], bones: [255; 4], weights: [0; 4] }).collect();
        let indices: Vec<u32> = (0..tris as u32).flat_map(|t| [t, t + 1, t + 2]).collect();
        let m = Mat4::from_translation(Vec3::new(25_300.0, 60.0, 15_700.0)).to_cols_array_2d();
        let chunks = chunks_of(&indices, &verts, 1000, &m);
        assert_eq!(chunks.len(), 4);
        assert_eq!(chunks.iter().map(|c| c.range.clone()).collect::<Vec<_>>(), vec![1000..1384, 1384..1768, 1768..2152, 2152..2167]);
        let pad = CHUNK_PAD;
        assert!((chunks[1].lo - Vec3::new(25_300.0 + 128.0 - pad, 60.0 - pad, 15_700.0 - pad)).abs().max_element() < 1e-2, "{:?}", chunks[1].lo);
        assert!((chunks[1].hi - Vec3::new(25_300.0 + 257.0 + pad, 61.0 + pad, 15_700.0 + pad)).abs().max_element() < 1e-2, "{:?}", chunks[1].hi);
        assert_eq!(Chunk::visible(&chunks, |_| true), vec![1000..2167]);
        assert_eq!(Chunk::visible(&chunks, |c| c.range.start != 1384), vec![1000..1384, 1768..2167]);
        assert_eq!(Chunk::visible(&chunks, |_| false), Vec::<std::ops::Range<u32>>::new());
    }

    /// A texture the device refuses (here one past its largest side; on
    /// Hoofbite's Iris Xe, one it had no memory for) is `None` from
    /// `made_safely`, the device's uncaptured-error handler (wgpu's default
    /// panic) never reached; one it takes is made. Needs a graphics adapter
    /// (any backend); without one it says so and passes.
    #[test]
    fn a_refused_texture_is_none_not_a_panic() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let raised = Arc::new(AtomicUsize::new(0));
        let r = raised.clone();
        device.on_uncaptured_error(Arc::new(move |_: wgpu::Error| {
            r.fetch_add(1, Ordering::SeqCst);
        }));
        let side = device.limits().max_texture_dimension_2d;
        let image = |w: u32| esf::Image { width: w, height: 1, rgba: vec![0; w as usize * 4], alpha: false };
        let big = [image(side * 2)];
        assert!(super::made_safely(&device, || super::upload_levels(&device, &queue, &big)).is_none());
        let small = [image(4)];
        assert!(super::made_safely(&device, || super::upload_levels(&device, &queue, &small)).is_some());
        assert_eq!(raised.load(Ordering::SeqCst), 0, "caught, not raised");
    }

    fn a_renderer() -> Option<(wgpu::Device, wgpu::Queue, super::Renderer)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return None;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let r = super::Renderer::new(&device, &queue, super::TARGET_FORMAT);
        Some((device, queue, r))
    }

    /// Texture Packs turned off: the pack's textures go once nothing holds
    /// them, and the game's own stay.
    #[test]
    fn a_pack_turned_off_gives_its_memory_back() {
        let _globals = super::PACK_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let Some((device, queue, mut r)) = a_renderer() else { return };
        assert!(super::pack().is_none());
        let (held, free, own) = ((3u64 << 40) | 1, (3u64 << 40) | 2, 7u64);
        let hold = r.pack.insert(held, 1000, 1000);
        drop(r.pack.insert(free, 500, 500));
        for key in [held, free, own] {
            r.textures.insert(key, None);
        }
        r.pack.next_frame();
        r.take_stand_ins(&device, &queue);
        assert_eq!(r.pack.used(), 1000, "the one a model still holds");
        assert!(r.textures.contains_key(&held) && !r.textures.contains_key(&free) && r.textures.contains_key(&own));
        drop(hold);
        r.pack.next_frame();
        r.take_stand_ins(&device, &queue);
        assert_eq!(r.pack.used(), 0);
        assert!(!r.textures.contains_key(&held) && r.textures.contains_key(&own));
    }

    /// A shortage halves the pack's budget once, however many textures it
    /// refuses, and nothing is made again meanwhile; a later one halves it
    /// again.
    #[test]
    fn one_shortage_halves_the_budget_once() {
        use std::sync::atomic::Ordering::Relaxed;
        let _globals = super::PACK_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        let Some((_device, _queue, mut r)) = a_renderer() else { return };
        r.said_out_of_memory = true;
        let before = super::OUT_OF_MEMORY.load(Relaxed);
        assert!(!r.short_lately());
        for _ in 0..8 {
            r.ran_out("a test");
        }
        let (once, short) = (super::OUT_OF_MEMORY.load(Relaxed), r.short_lately());
        r.ran_out_at = r.ran_out_at.and_then(|t| t.checked_sub(super::SHORT));
        let over = !r.short_lately();
        r.ran_out("a test");
        let twice = super::OUT_OF_MEMORY.load(Relaxed);
        super::OUT_OF_MEMORY.store(before, Relaxed);
        assert!(short && over);
        assert_eq!((once, twice), (before + 1, before + 2));
    }

    /// A pack's stand-ins (larger than their surfaces) within the pack's
    /// budget (the owner's report of 2026-11-18, "some textures are not
    /// being loaded from texture packs": past the budget of 2026-11-17 every
    /// new one was the game's own for the rest of the run). Needs a graphics
    /// adapter (any backend); without one it says so and passes.
    ///
    /// - All in use (none drawn since: this frame's): what fits is the
    ///   pack's at its size, the next a level smaller each way (128), the
    ///   last, with no room left, the pack's at its surface's 64, the one
    ///   size made past the budget (`packmem`'s `SMALL`); the surfaces' own
    ///   textures count nothing. With room for all four, all four the pack's
    ///   at their size.
    /// - A frame on, nothing holding them: a new one lets the least recently
    ///   drawn go and is the pack's at its size. The one let go, asked for
    ///   again, pushes out none that is still drawn: it is at its surface's
    ///   64 while they are, and at its own size once one has not been drawn
    ///   for a while (`packmem::BACK`), which goes.
    /// - One a model or group holds (`begin_holds`) is never let go: the
    ///   other goes.
    #[test]
    fn a_pack_s_textures_are_kept_within_its_budget_by_what_is_drawn() {
        let _globals = super::PACK_GLOBALS.lock().unwrap_or_else(|e| e.into_inner());
        struct Src;
        impl super::TextureSource for Src {
            fn image(&self, id: i32) -> Option<esf::Image> {
                self.levels(id).into_iter().next()
            }
            fn levels(&self, id: i32) -> Vec<esf::Image> {
                // ids 1-4 a pack's 256 (its levels to 64), 5 a surface's own 64
                let top = if id <= 4 { 256 } else { 64 };
                (0..).map(|k| top >> k).take_while(|&w| w >= 64).map(|w| esf::Image { width: w, height: w, rgba: vec![9; (w * w * 4) as usize], alpha: false }).collect()
            }
            fn native_size(&self, _id: i32) -> Option<(u32, u32)> {
                Some((64, 64))
            }
            fn own_levels(&self, _id: i32) -> Vec<esf::Image> {
                vec![esf::Image { width: 64, height: 64, rgba: vec![3; 64 * 64 * 4], alpha: false }]
            }
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let one: u64 = (256 * 256 + 128 * 128 + 64 * 64) * 4;
        let half: u64 = (128 * 128 + 64 * 64) * 4;
        let own: u64 = 64 * 64 * 4;
        let side = |r: &super::Renderer, id: i32| r.textures.get(&(id as u64)).cloned().flatten().map(|(v, _)| v.texture().width());
        // all in use
        for (budget, sides, pbytes) in [(2 * one + half, [256, 256, 128, 64], 2 * one + half), (4 * one, [256; 4], 4 * one)] {
            let mut r = super::Renderer::new(&device, &queue, super::TARGET_FORMAT);
            super::set_pack_limits(super::PackLimits { budget, max_side: 4096 });
            for id in 1..=5 {
                assert!(r.texture(&device, &queue, id, &Src).is_some());
            }
            assert_eq!([1, 2, 3, 4].map(|id| side(&r, id).unwrap()), sides, "budget {budget}");
            let (n, bytes, _, pb) = r.texture_memory();
            assert_eq!((n, pb), (5, pbytes), "budget {budget}");
            let owns = sides.iter().filter(|&&s| s == 64).count() as u64;
            assert_eq!(bytes, pbytes + (1 + owns) * own, "the rest at their own 64");
            let m = r.pack_memory();
            assert_eq!((m.used, m.evicted, m.held()), (pbytes + owns * own, 0, budget != 4 * one), "the last counted, past the budget");
        }
        // a frame on, nothing holding them
        let mut r = super::Renderer::new(&device, &queue, super::TARGET_FORMAT);
        super::set_pack_limits(super::PackLimits { budget: 2 * one, max_side: 4096 });
        r.texture(&device, &queue, 1, &Src);
        r.texture(&device, &queue, 2, &Src);
        r.pack.next_frame();
        r.texture(&device, &queue, 2, &Src);
        r.pack.next_frame();
        r.texture(&device, &queue, 3, &Src);
        assert_eq!([1, 2, 3].map(|id| side(&r, id)), [None, Some(256), Some(256)], "1, drawn longest ago, let go for 3");
        let back = super::packmem::BACK;
        for k in 0..2 * back {
            r.pack.next_frame();
            for id in 1..=3 {
                r.texture(&device, &queue, id, &Src);
            }
            assert_eq!([1, 2, 3].map(|id| side(&r, id)), [Some(64), Some(256), Some(256)], "frame {k} of all three drawn: none goes for 1");
        }
        assert_eq!((r.pack_memory().used, r.pack_memory().evicted), (2 * one + own, 1));
        for k in 1..=back {
            r.pack.next_frame();
            for id in [1, 3] {
                r.texture(&device, &queue, id, &Src);
            }
            let want = if k < back { [Some(64), Some(256), Some(256)] } else { [Some(256), None, Some(256)] };
            assert_eq!([1, 2, 3].map(|id| side(&r, id)), want, "2 not drawn for {k} frames");
        }
        assert_eq!((r.pack_memory().used, r.pack_memory().evicted), (2 * one, 2));
        // held
        r.pack.next_frame();
        let outer = r.begin_holds();
        r.texture(&device, &queue, 3, &Src);
        let holds = r.end_holds(outer);
        let drawn = r.pack.frame();
        assert_eq!(holds.len(), 1);
        for _ in 0..3 {
            r.pack.next_frame();
            r.texture(&device, &queue, 1, &Src);
        }
        r.pack.next_frame();
        r.texture(&device, &queue, 4, &Src);
        assert_eq!([1, 3, 4].map(|id| side(&r, id)), [None, Some(256), Some(256)], "3 held though drawn before 1: 1 let go");
        // and with nothing to let go but what is held, smaller
        r.pack.next_frame();
        let outer = r.begin_holds();
        r.texture(&device, &queue, 4, &Src);
        let more = r.end_holds(outer);
        r.pack.next_frame();
        r.texture(&device, &queue, 2, &Src);
        assert_eq!((side(&r, 2), r.pack_memory().used), (Some(64), 2 * one + own), "no room: the pack's at its surface's size");
        drop((holds, more));
        while r.pack.frame() + 1 < drawn + back {
            r.pack.next_frame();
            r.texture(&device, &queue, 2, &Src);
            assert_eq!(side(&r, 2), Some(64), "3 and 4 drawn too lately to go for it");
        }
        r.pack.next_frame();
        r.texture(&device, &queue, 2, &Src);
        assert_eq!([2, 3, 4].map(|id| side(&r, id)), [Some(256), None, Some(256)], "made again at its size once there is room");
        // the options' Texture Pack Memory over the device's
        super::set_pack_memory(512);
        assert_eq!(super::pack_limits().budget, 512 << 20);
        super::set_pack_memory(0);
        assert_eq!(super::pack_limits().budget, 2 * one, "Auto: the device's");
    }

    /// Texture Pack Memory set by hand, held within the card's room
    /// (`pack_room`: its memory less a quarter, 2 GB at least, split between
    /// the windows, never under Auto's): its 8 GB held to 6 on an 8 GB card,
    /// whole on 12 GB; the controls: a card whose memory is not known, Auto,
    /// sizes within the room, and a small card's pick no lower than its Auto.
    #[test]
    fn a_set_budget_held_within_the_card() {
        let gb = 1u64 << 30;
        let at = |set_mb: u64, card: u64, windows: u64, oom: u32| {
            let l = super::PackLimits::for_adapter(wgpu::DeviceType::DiscreteGpu, Some(card.max(1)));
            super::limits(l, set_mb, card, windows, oom).budget
        };
        assert_eq!(at(8192, 8 * gb, 1, 0), 6 * gb, "an 8 GB card: 8 GB held to 6");
        assert_eq!(at(8192, 12 * gb, 1, 0), 8 * gb, "12 GB: 8 GB whole");
        assert_eq!(at(8192, 16 * gb, 1, 0), 8 * gb);
        assert_eq!(at(8192, 24 * gb, 3, 0), 6 * gb, "three windows on 24 GB: 6 each");
        assert_eq!(at(4096, 4 * gb, 1, 0), 2 * gb, "a 4 GB pick on a 4 GB card, held too");
        assert_eq!(at(4096, 2 * gb, 1, 0), gb, "a 2 GB card: held to its Auto, 1 GB");
        assert_eq!(at(8192, 8 * gb, 1, 1), 3 * gb, "out of memory once: halved after");
        // the controls
        assert_eq!(at(1024, 2 * gb, 1, 0), gb, "a 2 GB card's 1 GB pick: as set, never under Auto");
        assert_eq!(at(8192, 0, 1, 0), 8 * gb, "a card whose memory is not known: as set");
        assert_eq!(at(2048, 8 * gb, 1, 0), 2 * gb, "within the room: as set");
        assert_eq!(at(0, 8 * gb, 1, 0), 8 * gb / 3, "Auto: a third of the card");
        assert_eq!(at(0, 8 * gb, 2, 0), 8 * gb / 3 / 2, "Auto split between windows, as before");
    }

    /// The card's memory as its Vulkan driver says it (`device_memory`),
    /// and Auto's budget from it: said where there is a Vulkan adapter
    /// (this machine's RX 580: 7,936 MB, a budget of 2,645 MB), `None` on any other
    /// backend. Needs a graphics adapter; without one it says so and passes.
    #[test]
    fn device_memory_where_vulkan_says_it() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, _queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let info = adapter.get_info();
        let m = super::device_memory(&device);
        eprintln!("{} ({:?}, {:?}): device memory {:?} MB, Auto budget {} MB", info.name, info.backend, info.device_type, m.map(|m| m >> 20), super::PackLimits::for_adapter(info.device_type, m).budget >> 20);
        if info.backend == wgpu::Backend::Vulkan {
            assert!(m.is_some_and(|m| m > 0));
        } else {
            assert_eq!(m, None);
        }
    }

    /// The adapter kept for a page answers in place of the device, which is
    /// never asked then (on Edge 131 asking threw: crash report 3125); with
    /// none kept the device is.
    #[test]
    fn device_info_kept_or_asked() {
        let info = |name: &str, backend| wgpu::AdapterInfo {
            name: name.into(),
            vendor: 0,
            device: 0,
            device_type: wgpu::DeviceType::Other,
            device_pci_bus_id: String::new(),
            driver: String::new(),
            driver_info: String::new(),
            backend,
            subgroup_min_size: 0,
            subgroup_max_size: 0,
            transient_saves_memory: None,
            limit_bucket: None,
        };
        let kept = info("kept", wgpu::Backend::BrowserWebGpu);
        let got = super::kept_or(Some(kept), || panic!("the device was asked with an adapter kept"));
        assert_eq!((got.name.as_str(), got.backend), ("kept", wgpu::Backend::BrowserWebGpu));
        let asked = super::kept_or(None, || info("asked", wgpu::Backend::Gl));
        assert_eq!((asked.name.as_str(), asked.backend), ("asked", wgpu::Backend::Gl));
    }

    /// Auto's budget: a discrete card's a third of its memory where the
    /// driver says it, 1 GB to 4 GB; 1 GB where it does not; an integrated
    /// chip's 256 MB whatever it says.
    #[test]
    fn auto_pack_budget_by_the_card() {
        use wgpu::DeviceType::*;
        let gb = 1u64 << 30;
        if std::env::var_os("EQOA_PACK_BUDGET_MB").is_some() {
            return;
        }
        let b = |kind, m| super::PackLimits::for_adapter(kind, m).budget;
        assert_eq!(b(DiscreteGpu, None), gb);
        assert_eq!(b(DiscreteGpu, Some(2 * gb)), gb, "at least 1 GB");
        assert_eq!(b(DiscreteGpu, Some(8 * gb)), 8 * gb / 3);
        assert_eq!(b(DiscreteGpu, Some(24 * gb)), 4 * gb, "at most 4 GB");
        assert_eq!(b(IntegratedGpu, Some(16 * gb)), 256 << 20);
        assert_eq!(b(Cpu, None), 256 << 20);
    }

    /// One level of an LOD body at a time, none past the last; a batch in no
    /// level whatever the model's level. The control: drawing every batch
    /// (the old rule) draws the far level with the near one.
    #[test]
    fn one_level_at_a_time() {
        for level in [None, Some(0), Some(1)] {
            assert!(level_drawn(None, level));
        }
        assert!(level_drawn(Some(0), Some(0)) && !level_drawn(Some(1), Some(0)));
        assert!(level_drawn(Some(1), Some(1)) && !level_drawn(Some(0), Some(1)));
        assert!(!level_drawn(Some(0), None) && !level_drawn(Some(1), None));
        let every = |_: Option<u8>, _: Option<u8>| true;
        assert_ne!(every(Some(1), Some(0)), level_drawn(Some(1), Some(0)));
    }

    /// What a page's WebGL2 refuses of a lighting feature is caught
    /// (`super::caught`): nothing made, the feature's name kept and what was
    /// said, the device's uncaught-error handler (a panic, by default) never
    /// reached; what it takes is made with nothing kept. The control: the
    /// same refusal made without the scopes reaches the handler. Needs a
    /// graphics adapter (any backend); without one it says so and passes.
    #[test]
    fn a_refused_feature_is_caught_not_raised() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, _queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let raised = Arc::new(AtomicUsize::new(0));
        let r = raised.clone();
        device.on_uncaptured_error(Arc::new(move |_: wgpu::Error| {
            r.fetch_add(1, Ordering::SeqCst);
        }));
        // a buffer both mapped for reading and written to: refused without
        // the device feature that allows it
        let refused_buffer = || device.create_buffer(&wgpu::BufferDescriptor { label: Some("refused"), size: 16, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::MAP_WRITE, mapped_at_creation: false });
        let taken = || device.create_buffer(&wgpu::BufferDescriptor { label: Some("taken"), size: 16, usage: wgpu::BufferUsages::UNIFORM, mapped_at_creation: false });
        let (mut refused, mut said) = (Vec::new(), Vec::new());
        assert!(super::caught(&device, &mut refused, &mut said, super::POINTS, || Some(taken())).is_some(), "taken: made");
        assert!(refused.is_empty() && said.is_empty());
        assert!(super::caught(&device, &mut refused, &mut said, super::POINTS, || Some(refused_buffer())).is_none(), "refused: nothing made");
        assert_eq!(refused, [super::POINTS]);
        assert!(said.len() == 1 && said[0].starts_with("Light Shadows: ") && said[0].contains("MAP_WRITE"), "{said:?}");
        assert_eq!(raised.load(Ordering::SeqCst), 0, "caught, not raised");
        // natively `guarded` is `make` alone, its refusals as raised as ever
        let (mut r2, mut s2) = (Vec::new(), Vec::new());
        assert!(super::guarded(&device, &Default::default(), &mut r2, &mut s2, super::SUN, || Some(refused_buffer())).is_some() && r2.is_empty());
        assert_eq!(raised.load(Ordering::SeqCst), 1, "the control: without the scopes the refusal is raised");
    }
}

#[cfg(test)]
mod sky_fog_tests {
    /// The shader's fog factor (1 none, 0 all fog) is 1 - s at any depth the
    /// sky's dome is drawn at; the control: the world's fog of a storm (near
    /// 3, far 40) leaves a dome 5 off nearly unfogged.
    #[test]
    fn the_sky_takes_its_share_of_the_fog_at_any_depth() {
        let factor = |f: [f32; 4], w: f32| ((f[1] - w) / (f[1] - f[0])).clamp(0.0, 1.0);
        for s in [0.0, 0.25, 0.5, 1.0] {
            for w in [0.5, 5.0, 50.0, 500.0] {
                assert!((factor(super::sky_fog_span(s), w) - (1.0 - s)).abs() < 1e-3, "s {s} at {w}");
            }
        }
        assert!(factor([3.2, 40.0, 0.0, 0.0], 5.0) > 0.9, "the control");
    }

    /// A storm's sky: all fog at the horizon and low (where a wall the far
    /// plane left out stood) whatever the share, the share overhead, between
    /// them rising smoothly; at a heavy storm's share (1) all fog everywhere.
    #[test]
    fn a_storms_sky_is_all_fog_low_and_its_share_overhead() {
        let share = |s: f32, e: f32| super::storm_sky_share(1.0, s, e);
        for s in [0.0, 0.3, 1.0] {
            assert_eq!(share(s, -0.2), 1.0, "below the horizon at {s}");
            assert_eq!(share(s, 0.0), 1.0, "the horizon at {s}");
            assert_eq!(share(s, 0.3), 1.0, "a wall's height at {s}");
            assert!((share(s, 0.8) - s).abs() < 1e-6, "overhead at {s}");
            assert!((share(s, 1.0) - s).abs() < 1e-6, "the zenith at {s}");
        }
        let mut last = 1.0;
        for k in 0..=20 {
            let v = share(0.2, 0.3 + k as f32 * 0.015);
            assert!(v <= last + 1e-6, "rising smoothly: {v} after {last}");
            last = v;
        }
        assert!((0..=10).all(|k| share(1.0, k as f32 / 10.0) == 1.0), "a heavy storm: all fog");
    }

    /// A storm's faintest edge (Heirloom petitions 4246 and 4247): its sky
    /// low only as much fog as the storm's look, which comes in from 0 as the
    /// storm does, not all of it; overhead its share. The control: a full
    /// storm's look is the whole of it low, as above.
    #[test]
    fn a_faint_storms_sky_is_barely_fogged_low() {
        let share = super::storm_sky_share;
        for low in [0.0, 0.01, 0.2, 0.6] {
            assert!((share(low, 0.0, 0.0) - low).abs() < 1e-6, "the horizon at look {low}");
            assert!((share(low, 0.0, 0.3) - low).abs() < 1e-6, "a wall's height at look {low}");
            assert!(share(low, 0.0, 0.9).abs() < 1e-6, "overhead: the share, none");
        }
        assert!((share(0.0, 0.3, 0.0) - 0.3).abs() < 1e-6, "low never under the share overhead");
        assert_eq!(share(1.0, 0.0, 0.0), 1.0, "the control: a storm's whole look");
        let mut last = 0.0;
        for k in 0..=100 {
            let v = share(k as f32 / 100.0, 0.0, 0.1);
            assert!(v >= last && v - last <= 0.0101, "growing with the look, never in a step: {v} after {last}");
            last = v;
        }
    }
}
