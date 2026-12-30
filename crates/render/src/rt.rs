//! Ray Tracing (the options' Extended > Lighting; off unless chosen, and only
//! on a device with hardware ray queries: a desktop card of the last few
//! years on Vulkan or Metal, never a page, whose WebGPU has none): Sun
//! Shadows traced instead of drawn. With the map (`sunshadow`) every frame
//! draws the scene four times more, once into each cascade, thousands of
//! draw calls in a town; traced, a frame draws nothing more at all. The
//! receivers (Dynamic Lighting's pipelines with the sun term changed, as the
//! map's are) send one ray from each fragment toward the sun through an
//! acceleration structure of what stands in the world (`sunrt.wgsl`), and a
//! fragment facing away from the sun, whose sun term is nothing whatever
//! stands in the way, sends none. The shadows are exact at every distance,
//! with no cascade, texel or bias to see, and reach as far as the fog.
//!
//! The acceleration structure is one top level ([`Rt::tlas`], at most
//! [`INSTANCES`]) over bottom levels made once each:
//!
//! - a zone's group: one bottom level a member (`GroupRt`), its batches
//!   whose first layer is opaque each a geometry, made when the group is
//!   first drawn and kept while it lives. A batch with a solid layer
//!   (`Material::solid`) is opaque to the hardware, which then runs no
//!   shader for it; one whose opaque layers are all alpha tested (leaves,
//!   fences, grates) asks `sunrt.wgsl`, which looks its texel up in a
//!   64 × 64 mask of the texture's alpha (`mask_of`) at the hit's UV, as
//!   the cascades drew it alpha tested;
//! - a model (characters, what they hold, the boids): one bottom level
//!   (`ModelRt`), a skinned one's vertices posed every frame by a compute
//!   pass (`rtskin.wgsl`, `vs_main`'s skinning) and its bottom level updated
//!   from them.
//!
//! The instances are written relative to an origin near the eye (snapped to
//! [`SNAP`]: Freeport is at x 25,300, where a float steps 2 mm), the zones'
//! again only when the origin moves on or the zones change; the models' every
//! frame. What casts is what the map's cascades drew: not the sky, the
//! radial flora, a blended layer, nor a model cleared of casting
//! (`GpuModel::casts`).
//!
//! Off, nothing here is made, and the device is asked for nothing more: a
//! device traces only when the option was on as it was made
//! (`device_descriptor`, `ask`), so every other player's is the one it was.

use crate::{Draw, GpuGroup, GpuModel, Material, Renderer, View, Vertex};
use bytemuck::{Pod, Zeroable};
use glam::DVec3;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The top level's instances at most: the zones' groups' (their still
/// members baked, `Baked`) and moving members', and the models'. wgpu goes
/// over every slot of the top level at each build, used or not (1.8 ms a
/// frame at 65,536 with 45 in use), so it is no larger than it needs.
pub const INSTANCES: u32 = 4096;
/// The cutout geometries' table (16 bytes an entry).
const GEOMETRIES: u32 = 1 << 20;
/// The table's entries without the look test (the cutouts' alone): the
/// same 16 MB as before the entries grew to 32 bytes.
const GEOMETRIES_SHADOWS: u32 = 1 << 19;

/// The table's entries: every geometry's in the look test, else the cutouts'.
fn geometries() -> u32 {
    if colored() { GEOMETRIES } else { GEOMETRIES_SHADOWS }
}
/// The cutout triangles whose UVs are kept (24 bytes each).
const UV_TRIANGLES: u32 = 1 << 20;
/// A mask's side: 64 × 64 texels of 4 bits.
pub const MASK: usize = 64;
const MASK_WORDS: u32 = (MASK * MASK / 8) as u32;
/// The masks kept at once.
const MASKS: u32 = 4096;
/// An instance with no cutout table: every hit on it stops the ray.
pub const NONE: u32 = 0xFF_FFFF;
/// Where the instances' origin is snapped to.
pub const SNAP: f64 = 64.0;
/// How far a shadow ray looks for what stands before the sun.
pub const REACH: f32 = 3000.0;
/// How far the shadows reach before the camera with no fog to end them.
pub const RANGE: f32 = 2400.0;

static WANTED: AtomicBool = AtomicBool::new(false);

/// The look test (the shot tool's `EQOA_LOOK`, never a player's): the
/// world's light path traced in place of the strip programs' (`look.wgsl`):
/// the baked vertex light dropped, the sun, the sky, the point lights and
/// the materials' glow bounced through the acceleration structure. Each
/// fragment sends `paths` paths of `bounces` bounces a frame; the shot tool
/// averages many frames. Set before the device is made (it asks for the
/// hit's vertices, `EXPERIMENTAL_RAY_HIT_VERTEX_RETURN`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub paths: u32,
    pub bounces: u32,
    /// the radiance's scale before the tone curve
    pub exposure: f32,
    /// the sky's, the sun's, the point lights' and the glow's strength
    pub sky: f32,
    pub sun: f32,
    pub points: f32,
    pub emissive: f32,
    /// the point lights' reach, times theirs
    pub reach: f32,
    /// the painted light kept as a fill (0: none): the PS2's vertex light
    /// (its bake, ambient and static light) times this, shaded by how open
    /// the fragment is to a short ray (an art direction for zones the bake
    /// alone lit, a dungeon's)
    pub fill: f32,
    /// how far the camera's white balance goes toward the daylight's colour
    /// (the sun's and the sky's), 0 none to 1 all; none with the sun down
    pub balance: f32,
    /// 0 the picture; 1 the hit normals checked against the raster's, 2 the
    /// table's albedo along the normal, 3 the sky alone
    pub debug: u32,
}

static LOOK: Mutex<Option<Look>> = Mutex::new(None);
/// Each traced frame's seed in the look test (`Rt::uniform`).
static LOOK_SEED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Traced Light (the options' Extended > Lighting, `rtgi`; off unless
/// chosen, and only with Ray Tracing): the light that fills a scene traced
/// too, not only the sun's shadows. Each frame a compute pass after the
/// opaque half of the frame sends a ray from each pixel of a half-size copy
/// of it, gathers what came back over the last frames and the neighbouring
/// pixels, and the next frame's receivers read it at where each fragment
/// was (`gi.wgsl`). Set before the device is made: it asks for the hit's
/// vertices (a bounce's normal).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gi {
    pub mode: GiMode,
    /// Sky Light: how much of the painted light a spot the sky cannot see
    /// loses (0 none, 1 all), and how far its rays look for what hides it
    pub strength: f32,
    pub radius: f32,
    /// Bounce Light: the light's strengths, exposure and white balance, as
    /// the look test's (`Look`; its paths, bounces and debug unused; its
    /// `fill` Dark Places' painted fill)
    pub light: Look,
    /// Bounce Light's dark places (`Dark`, the options' Dark Places): `None`
    /// neither, as Bounce Light was first built (the shot tool's unless
    /// `EQOA_GI_DARK`)
    pub dark: Option<Dark>,
    /// the most the exposure rises where the frame sees no sky (`gi.wgsl`'s
    /// `gi_exposure`, from `light.exposure` outdoors); 0 none
    pub indoor: f32,
    /// the eye's key indoors: the exposure there is this over the light the
    /// eye has gathered (`rtgi.wgsl`'s `adapt`), from `light.exposure` to
    /// `indoor`
    pub key: f32,
    /// 0 the picture; 1 the traced term alone; 3 the dark places' shares
    /// (red the ray ran clear a few steps, green the sky seen overhead, blue
    /// how far the eye is indoors); 4 the eye's values (fragments nearer
    /// than 30 its exposure over 10)
    pub debug: u32,
}

/// How Bounce Light draws the places the sky does not light (caves,
/// dungeons, a city under its roof, a house's rooms), which the PS2 lit by
/// light painted into their walls (the user's 2026-12-07, shown both after
/// the look test: "Can we add a toggle for both in game? Let the players
/// choose").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dark {
    /// the painted light kept as a fill where no sky is seen overhead,
    /// dimmed where the spot is boxed in within a few steps, the lamps
    /// traced over it at the game's strength (the look test's B)
    Fill,
    /// only the lamps light them, up to three times as strong and reaching
    /// two and a half times as far, and the exposure rises, both as far as
    /// the eye is indoors (the look test's A, which boosted them in its dark
    /// scenes alone): under the open sky the lamps are the game's
    Torches,
}

/// The torches' eye key (`Gi::key`), chosen by eye beside the look test's
/// pictures.
const TORCH_KEY: f32 = 0.05;

/// Torches Only's knobs (`Dark::Torches`): the lamps' strength and reach
/// (times theirs), the most the exposure rises indoors (`Gi::indoor`) and
/// the eye's key there (`Gi::key`). A place may have its own (the eqoa
/// crate's `darkzones`: Klick'Anon's pale stone, which these blew to
/// yellow, and Guk's halls under its blue lanterns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torches {
    pub points: f32,
    pub reach: f32,
    pub indoor: f32,
    pub key: f32,
}

/// Torches Only's knobs everywhere a place has none of its own: the lamps
/// at 3 and 2.5 their reach, the exposure up to 4 (the look test's A).
pub const TORCHES: Torches = Torches { points: 3.0, reach: 2.5, indoor: 4.0, key: TORCH_KEY };

impl Torches {
    /// `t` of the way from these knobs to `to` (0 these, 1 `to`), each
    /// knob alike.
    pub fn toward(self, to: Torches, t: f32) -> Torches {
        let t = t.clamp(0.0, 1.0);
        let m = |a: f32, b: f32| if t >= 1.0 { b } else { a + (b - a) * t };
        Torches { points: m(self.points, to.points), reach: m(self.reach, to.reach), indoor: m(self.indoor, to.indoor), key: m(self.key, to.key) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GiMode {
    /// the PS2's light kept, its painted part (the bake, the ambient, the
    /// static light) darkened where the sky is hidden from the spot
    Sky = 1,
    /// the light traced in place of the PS2's: the sun (its shadow traced),
    /// the sky, one bounce of both off what the rays meet, the lamps
    Bounce = 2,
}

impl Gi {
    /// Chosen by eye beside the look test's pictures (`Look`'s defaults).
    pub fn with(mode: GiMode) -> Gi {
        Gi {
            mode,
            strength: 0.8,
            radius: 8.0,
            light: Look { paths: 1, bounces: 1, exposure: 1.4, sky: 2.5, sun: 1.0, points: 1.0, emissive: 1.0, reach: 1.0, fill: 0.0, balance: 0.7, debug: 0 },
            dark: None,
            indoor: 0.0,
            key: 0.0,
            debug: 0,
        }
    }

    /// These settings with dark places drawn as `d` (the look test's
    /// knobs for its pictures A and B: the fill at 1; or the lamps at 3
    /// and 2.5 their reach and the exposure up to 4, the lodge's, where the
    /// room is as dim as it was, as low as 1.4 where the lantern lights it,
    /// the cave's: the receivers take the lamps' and the exposure as far as
    /// the eye is indoors, `gi.wgsl`'s `gi_boost` and `gi_exposure`).
    pub fn dark(self, d: Dark) -> Gi {
        let (fill, points, reach, indoor, key) = match d {
            Dark::Fill => (1.0, 1.0, 1.0, 0.0, 0.0),
            Dark::Torches => (0.0, TORCHES.points, TORCHES.reach, TORCHES.indoor, TORCHES.key),
        };
        Gi { light: Look { fill, points, reach, ..self.light }, dark: Some(d), indoor, key, ..self }
    }

    /// These settings with Torches Only's knobs `t` (a place's own,
    /// `Torches`); unchanged unless the dark places are Torches Only.
    pub fn torches(self, t: Torches) -> Gi {
        if self.dark != Some(Dark::Torches) {
            return self;
        }
        Gi { light: Look { points: t.points, reach: t.reach, ..self.light }, indoor: t.indoor, key: t.key, ..self }
    }

    /// Torches Only's knobs as these settings have them; `None` unless the
    /// dark places are Torches Only.
    pub fn torches_knobs(&self) -> Option<Torches> {
        (self.dark == Some(Dark::Torches)).then_some(Torches { points: self.light.points, reach: self.light.reach, indoor: self.indoor, key: self.key })
    }

    /// Whether `other` is these settings but for Bounce Light's knobs (its
    /// light's strengths, Dark Places): the receivers and their structure
    /// stay as they are, the knobs being their uniform's.
    pub fn same_but_knobs(&self, other: &Gi) -> bool {
        self.mode == other.mode && self.debug == other.debug
    }
}

static GI: Mutex<Option<Gi>> = Mutex::new(None);

/// Sets Traced Light (`Gi`): before the device is made for it to be asked
/// for, and before Sun Shadows' receivers are made for them to take it.
pub fn set_gi(g: Option<Gi>) {
    if let Ok(mut k) = GI.lock() {
        *k = g;
    }
}

/// Traced Light, if set (on the thread that makes programs ahead, as it
/// makes them: `ahead::asked`).
pub fn gi() -> Option<Gi> {
    if let Some(w) = crate::ahead::asked() {
        return w.gi;
    }
    GI.lock().ok().and_then(|g| *g)
}

/// Traced Reflections (the options' Extended > Lighting, with Ray Tracing
/// and Improved Water; off unless chosen): the water's reflection a ray
/// through the acceleration structure in place of Improved Water's short
/// one across the screen (`waterrt.wgsl`). Set before the device is made:
/// it asks for the hit's vertices (the normal where the ray lands).
static REFLECT: AtomicBool = AtomicBool::new(false);

/// Sets Traced Reflections: before the device is made for it to be asked
/// for, and before Sun Shadows' receivers are made for the water to take it.
pub fn set_reflect(on: bool) {
    REFLECT.store(on, Ordering::Relaxed);
}

/// Traced Reflections, as set (`gi`'s way on the thread that makes programs
/// ahead).
pub fn reflect() -> bool {
    if let Some(w) = crate::ahead::asked() {
        return w.reflect;
    }
    REFLECT.load(Ordering::Relaxed)
}

/// Traced Reflections' debug view (`EQOA_RF_DEBUG`, read once; never a
/// player's): 0 the picture; 1 what each reflecting fragment's ray found,
/// magenta nothing, blue the frame's own pixel, green the table's colour; 2
/// the same for every fragment of the water, past the gate that keeps the
/// ray where the reflection would show.
pub(crate) fn reflect_debug() -> u32 {
    static ENV: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *ENV.get_or_init(|| if cfg!(target_arch = "wasm32") { 0 } else { std::env::var("EQOA_RF_DEBUG").ok().and_then(|v| v.parse().ok()).unwrap_or(0) })
}

/// Whether Improved Water's traced layer reflects by a ray on `device`:
/// set, and the device gives a hit's vertices back.
pub(crate) fn reflect_on(device: &wgpu::Device) -> bool {
    reflect() && gi_supported(device)
}

/// Whether every geometry keeps a table entry with its colour (a bounce's,
/// the look test's, Traced Light's or a traced reflection's) and its hit's
/// vertices.
fn colored() -> bool {
    look().is_some() || gi().is_some() || reflect()
}

/// Sets the look test (`Look`), before the device is made.
pub fn set_look(l: Option<Look>) {
    if let Ok(mut k) = LOOK.lock() {
        *k = l;
    }
}

/// The look test, if set.
pub fn look() -> Option<Look> {
    LOOK.lock().ok().and_then(|l| *l)
}

/// A bottom or top level's flags, with the hit's vertices kept where a
/// bounce, the look test or a traced reflection takes a hit's normal from
/// them and `device` gives them back. On a device that traces but does not
/// (a card or driver without them: Traced Light and Traced Reflections are
/// then not offered, though the options may still hold them, as Ultra sets
/// them), the flag is refused, and the top level with it, and the game
/// stopped as it went into the world.
fn as_flags(device: &wgpu::Device, f: wgpu::AccelerationStructureFlags) -> wgpu::AccelerationStructureFlags {
    if colored() && device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN) { f | wgpu::AccelerationStructureFlags::ALLOW_RAY_HIT_VERTEX_RETURN } else { f }
}

/// A texture's mean colour in linear light (the sRGB curve taken off each
/// texel first), over its texels that pass an alpha test: what a bounce
/// takes for the surface's colour in the look test.
pub fn mean_of(img: &esf::Image) -> Option<[f32; 3]> {
    let n = (img.width * img.height) as usize;
    if n == 0 || img.rgba.len() < n * 4 {
        return None;
    }
    // the curve a byte at a time, looked up: three powf a texel made the
    // means a good part of a zone's upload on a device that traces
    static LIN: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    let table = LIN.get_or_init(|| std::array::from_fn(|c| (c as f32 / 255.0).powf(2.2)));
    let lin = |c: u8| table[c as usize];
    let (mut s, mut k) = ([0.0f64; 3], 0u32);
    for p in img.rgba.chunks_exact(4).filter(|p| p[3] >= 128) {
        for c in 0..3 {
            s[c] += lin(p[c]) as f64;
        }
        k += 1;
    }
    (k > 0).then(|| [(s[0] / k as f64) as f32, (s[1] / k as f64) as f32, (s[2] / k as f64) as f32])
}

/// A batch's colour for the look test's bounces (`Geo::color`, `emissive`):
/// its opaque layer's texture's mean times its tint, in linear light, and
/// its material's glow (RGB8).
pub(crate) type Surface = ([f32; 3], u32);
pub(crate) const GREY: Surface = ([0.3, 0.3, 0.3], 0);
/// The last frame's `Traced`, for the client's perf line (`last`).
static LAST: Mutex<Option<Traced>> = Mutex::new(None);

/// What the last traced frame traced through, if any frame was.
pub fn last() -> Option<Traced> {
    LAST.lock().ok().and_then(|l| *l)
}
static ADAPTER: AtomicBool = AtomicBool::new(false);
static ADAPTER_GI: AtomicBool = AtomicBool::new(false);
static ADAPTER_API: Mutex<Option<wgpu::Backend>> = Mutex::new(None);

/// Notes whether the game window's adapter traces rays (`supported`), and
/// its graphics API, for the options to say (`adapter_has`, `adapter_api`)
/// and the client to make a device that does when Ray Tracing is turned on
/// (on Vulkan where this API cannot: the client's `gpustart::Retry`).
pub fn note_adapter(adapter: &wgpu::Adapter) {
    ADAPTER.store(supported(adapter), Ordering::Relaxed);
    ADAPTER_GI.store(gi_adapter(adapter), Ordering::Relaxed);
    if let Ok(mut a) = ADAPTER_API.lock() {
        *a = Some(adapter.get_info().backend);
    }
}

/// The graphics API of the game window's adapter, as last noted (none
/// before one is).
pub fn adapter_api() -> Option<wgpu::Backend> {
    ADAPTER_API.lock().ok().and_then(|a| *a)
}

/// Whether `adapter` can take Traced Light: it traces, and gives a hit's
/// vertices back.
pub fn gi_adapter(adapter: &wgpu::Adapter) -> bool {
    supported(adapter) && gives_vertices(adapter)
}

/// Whether `adapter` gives a hit's vertices back. `EQOA_RT_NO_VERTICES`
/// (natively) takes it as not, as a card or driver without them is: Ray
/// Tracing alone, Traced Light and Traced Reflections not offered.
fn gives_vertices(adapter: &wgpu::Adapter) -> bool {
    adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN) && (cfg!(target_arch = "wasm32") || std::env::var_os("EQOA_RT_NO_VERTICES").is_none())
}

/// Whether the game window's adapter can take Traced Light (it traces, and
/// gives a hit's vertices back), as last noted.
pub fn adapter_has_gi() -> bool {
    ADAPTER_GI.load(Ordering::Relaxed)
}

/// Whether the game window's adapter traces rays, as last noted.
pub fn adapter_has() -> bool {
    ADAPTER.load(Ordering::Relaxed)
}

/// The client's option, read when a device is asked for (`ask`): on, a
/// device of an adapter that traces rays is made able to.
pub fn set_wanted(on: bool) {
    WANTED.store(on, Ordering::Relaxed);
}

pub fn wanted() -> bool {
    WANTED.load(Ordering::Relaxed)
}

/// Whether `adapter` traces rays in hardware (ray queries): never in a page.
pub fn supported(adapter: &wgpu::Adapter) -> bool {
    cfg!(not(target_arch = "wasm32")) && adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
}

/// Whether `device` was made tracing rays.
pub fn device_has(device: &wgpu::Device) -> bool {
    cfg!(not(target_arch = "wasm32")) && device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
}

/// What a game window's device descriptor adds while Ray Tracing is wanted
/// and the adapter has it: the feature, the adapter's own limits for the
/// acceleration structures, and wgpu's experimental features let in (ray
/// queries are one).
pub(crate) fn ask(adapter: &wgpu::Adapter, d: &mut wgpu::DeviceDescriptor<'static>) {
    if !wanted() || !supported(adapter) {
        return;
    }
    d.required_features |= wgpu::Features::EXPERIMENTAL_RAY_QUERY;
    if colored() && gives_vertices(adapter) {
        d.required_features |= wgpu::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN;
    }
    d.required_limits = d.required_limits.clone().using_acceleration_structure_values(adapter.limits());
    // SAFETY: wgpu's ray queries are marked experimental (their API may
    // change, and it says bugs may remain); they are asked for only by a
    // player who chose Ray Tracing, on an adapter that reports them.
    d.experimental_features = unsafe { wgpu::ExperimentalFeatures::enabled() };
}

/// The receivers' module: shader.wgsl, lit.wgsl with its sun term taking
/// the traced visibility (`sunshadow::shadowed_lit`) and its point terms
/// too while Light Shadows are on (`lightshadow::traced_points`, the
/// uniform's `lamps`), then `sunrt.wgsl`, ray queries enabled before all of
/// it.
pub(crate) fn receivers_wgsl() -> Option<String> {
    receivers_wgsl_in(true)
}

/// `receivers_wgsl` with the top level in group 0 (`frame_entries`), or
/// left in group 3 (`layout_entries`: Improved Water's lit layer, whose group
/// 0 is its own, `Sun::water3`).
pub(crate) fn receivers_wgsl_in(group0: bool) -> Option<String> {
    let lit = crate::lightshadow::traced_points(&crate::sunshadow::shadowed_lit(include_str!("lit.wgsl"))?)?;
    let text = enabled(&traced_lit(&[include_str!("shader.wgsl"), &lit, include_str!("sunrt.wgsl")].join("\n"))?);
    // the top level in group 0 (`frame_entries`)
    const TLAS: &str = "@group(3) @binding(1) var sun_tlas";
    if text.matches(TLAS).count() != 1 {
        return None;
    }
    let text = if group0 { text.replace(TLAS, "@group(0) @binding(1) var sun_tlas") } else { text };
    match (look(), gi()) {
        (Some(_), _) => look_wgsl(&text),
        (None, Some(_)) => crate::rtgi::receivers_wgsl(&text),
        _ => Some(text),
    }
}

/// Whether a device can take Traced Light: it traces, and gives a hit's
/// vertices back.
pub fn gi_supported(device: &wgpu::Device) -> bool {
    device_has(device) && device.features().contains(wgpu::Features::EXPERIMENTAL_RAY_HIT_VERTEX_RETURN)
}

/// lit.wgsl's `lit_fragment` lines that make its colour from the tinted
/// texel `t` and `shade`'s light (full at most, HDR Lighting's past it
/// added softly): Traced Light and the look test put theirs in their place.
pub(crate) const COLOUR: &str = "    let light = shade(i, baked, surface);
    var rgb = t * min(light, vec3<f32>(1.0));
    if (hdr_on()) {
        rgb = hdr_add(rgb, t * max(light - vec3<f32>(1.0), vec3<f32>(0.0)));
    }
";

/// The receivers' module for the look test (`Look`): the fragment's light
/// `look.wgsl`'s path-traced `look_shade` in place of `shade`, the hit's
/// vertices enabled on the structure. `None` if the line is not there once.
pub(crate) fn look_wgsl(text: &str) -> Option<String> {
    const LINE: &str = COLOUR;
    const AS: &str = "var sun_tlas: acceleration_structure;";
    if text.matches(LINE).count() != 1 || text.matches(AS).count() != 1 {
        return None;
    }
    // the triangle's own normal from the position's derivatives, taken at
    // the fragment's top (before its discard: derivatives want uniform flow)
    const TOP: &str = "fn lit_fragment(i: LitOut, baked: bool) -> vec4<f32> {";
    if text.matches(TOP).count() != 1 {
        return None;
    }
    let t = text
        .replace(LINE, "    var rgb = look_shade(i, t, baked, lk_gn);\n")
        .replace(AS, "var sun_tlas: acceleration_structure<vertex_return>;")
        .replace(TOP, &format!("{TOP}\n    let lk_gn = cross(dpdx(i.rel), dpdy(i.rel));"));
    Some(format!("enable wgpu_ray_query_vertex_return;\n{t}\n{}", crate::lf(include_str!("look.wgsl"))))
}

/// The shadowed sun line as `sunrt.wgsl` takes it (`rt_sun_min`): no ray
/// where the strip programs' visibility is already none (a bake that gave
/// the surface no sun: most of Freeport's walls), which the lesser of the
/// two would keep whatever the ray found. A plant's sun (no bake) still
/// takes the ray alone. `None` if the line is not there once.
pub(crate) fn traced_lit(text: &str) -> Option<String> {
    const LINE: &str = "min(i.base.w, sun_shadow(i, n))";
    (text.matches(LINE).count() == 1).then(|| text.replace(LINE, "rt_sun_min(i, n)"))
}

/// A module's text with ray queries enabled: the directive goes before any
/// declaration.
pub(crate) fn enabled(text: &str) -> String {
    format!("enable wgpu_ray_query;\n{text}")
}

/// The receivers' group 3 entries for the sun, beside the lights' (0): the
/// top level (1), the uniform (3), and the cutouts' table, UVs and masks
/// (7, 8, 9), numbered round Light Shadows' maps (4 to 6).
pub(crate) fn layout_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut out = vec![tlas_entry()];
    out.extend(group3_entries());
    out
}

/// `layout_entries` for Improved Water's traced layer (`Sun::water3`): its
/// top level gives a hit's vertices back while its reflections are traced
/// (`reflect_on`, `vertex_return`).
pub(crate) fn water_entries(reflect: bool) -> Vec<wgpu::BindGroupLayoutEntry> {
    let mut out = layout_entries();
    if reflect {
        out[0].ty = wgpu::BindingType::AccelerationStructure { vertex_return: true };
    }
    out
}

/// A traced module's text with the hit's vertices enabled on its structure
/// (Traced Reflections' water: `waterrt.wgsl` takes the normal where its
/// ray lands), as the look test's are already. `None` if the declaration is
/// not there once.
pub(crate) fn vertex_return(text: &str) -> Option<String> {
    const AS: &str = "var sun_tlas: acceleration_structure;";
    const RETURNS: &str = "var sun_tlas: acceleration_structure<vertex_return>;";
    if text.matches(RETURNS).count() == 1 {
        return Some(text.to_string());
    }
    (text.matches(AS).count() == 1).then(|| format!("enable wgpu_ray_query_vertex_return;\n{}", text.replace(AS, RETURNS)))
}

/// The top level's entry (binding 1, the fragment's).
fn tlas_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::AccelerationStructure { vertex_return: look().is_some() }, count: None }
}

/// Sun Shadows' traced receivers' group 0 (`Sun::frame`): the frame's
/// uniform (0, as the renderer's frame layout has it) and the top level
/// (1). There it is bound once a pass: in group 3 every draw that set its
/// layer's group bound it again (wgpu binds every group from the one set
/// on), and each such use was checked against every bottom level the top
/// level holds when the frame was submitted, ~800 uses a frame by 65 in
/// play on Freeport's docks (`receivers_wgsl` declares it there).
pub(crate) fn frame_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    vec![crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT), tlas_entry()]
}

/// `layout_entries` but the top level (group 0's then, `frame_entries`).
pub(crate) fn group3_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    let fs = wgpu::ShaderStages::FRAGMENT;
    let storage = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: fs,
        ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
        count: None,
    };
    let mut out = vec![crate::uniform_entry(3, fs), storage(7), storage(8), storage(9)];
    // Traced Light's: last frame's light, its dark places' shares and the
    // fixed lamps' shadows (`rtgi`)
    if gi().is_some() && look().is_none() {
        for binding in [10, 11, 12] {
            out.push(wgpu::BindGroupLayoutEntry {
                binding,
                visibility: fs,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            });
        }
    }
    out
}

/// `sunrt.wgsl`'s `SunShadow`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Uniform {
    /// strength (0: no shadow), where the shadows start to fade and where
    /// they end (in depth before the camera), and how far a ray reaches
    pub params: [f32; 4],
    /// the eye less the instances' origin; w the look test's frame seed
    pub eye_off: [f32; 4],
    /// the look test (`Look`, `look.wgsl`): paths, bounces, exposure, sky;
    /// the sun's, the point lights' and the glow's strengths and the debug
    /// view; the sky's colour overhead and at the horizon (linear light)
    pub look: [f32; 4],
    pub scales: [f32; 4],
    pub zenith: [f32; 4],
    pub horizon: [f32; 4],
    /// the look test's white balance: what the radiance is multiplied by; w
    /// Traced Light's exposure indoors (`Gi::indoor`, 0 none)
    pub balance: [f32; 4],
    /// Traced Light (`Gi`, `gi.wgsl`): x its mode (0 none), y the Sky
    /// Light's strength, z the debug view, w 1 where last frame's light is
    /// there to read
    pub gi: [f32; 4],
    /// the frame's size (its texture's in use is that over z, rounded up:
    /// `rtgi`), the frame's pixels a texel; w the row of the dark places'
    /// texture that holds how far the eye is indoors (`rtgi::EYE_ROW`, 0
    /// none)
    pub gi_size: [f32; 4],
    /// last frame's view-projection relative to its eye, and this frame's
    /// eye less that one (where a fragment was last frame)
    pub prev: [[f32; 4]; 4],
    pub moved: [f32; 4],
    /// Light Shadows traced (`sunrt.wgsl`'s `rt_lamp`, `Sun::draw` sets
    /// it): x 1 while they are, y the lights (a bit each, in the order the
    /// receivers take them: `lit::listed`) inside a model's box, whose rays
    /// only the zones' groups stop ([`STILL`]; a fixed light's, all but the
    /// models [`ROUND`] one), and bit 16 [`near_personal`];
    /// z Traced Reflections' debug
    /// view; w 1 where Traced Light made the fixed lamps' shadows last frame
    /// (`rtgi`, `gi.wgsl`'s `gi_lamps_at`)
    pub lamps: [u32; 4],
    /// The player's own body under the personal light (`own`)
    pub own: [f32; 4],
    pub own_box: [f32; 4],
}

/// The instances' masks: the zones' groups (still and moving members), and
/// the models (posed or not). A light's ray may leave the models out
/// (`sunrt.wgsl`'s `rt_lamp`).
pub(crate) const STILL: u8 = 1;
pub(crate) const MODELS: u8 = 2;
/// A model's instead of [`MODELS`]: the body under the personal light
/// (`lightshadow::under_personal`), and any other model whose own box holds
/// that light, which casts nothing for it. Every other ray meets them all.
pub(crate) const OWN: u8 = 4;
pub(crate) const HOLDS: u8 = 8;
/// Any of the three moved up by this many bits: a model whose own box holds
/// a fixed light too, left out of such a light's rays.
pub(crate) const ROUND: u8 = 3;

/// In `Uniform::lamps`' y, over the lights' bits (`lit::MAX_LIGHTS`) and
/// [`near_personal`]'s: no ray may ask for a near face turned to the light.
pub(crate) const NO_FACES: u32 = 1 << 17;

/// Whether rays on `backend` heed `RAY_FLAG_CULL_FRONT_FACING`. naga 30 writes
/// no culling of faces for Metal: there a thin thing's own underside would
/// answer that ray and shadow its top, so none is sent and a near hit counts
/// for nothing alone.
fn culls_faces(backend: wgpu::Backend) -> bool {
    backend != wgpu::Backend::Metal
}

/// The personal light where the frame has one (`lit::listed`'s first).
fn personal(view: &View) -> Option<glam::Vec3> {
    view.point.filter(|p| p.1 > 0.0).map(|p| p.0)
}

/// `m`'s instances' mask, the personal light at `at`, the frame's fixed
/// lights at `fixed`.
fn model_mask(m: &GpuModel, at: Option<glam::Vec3>, fixed: &[glam::Vec3]) -> u8 {
    let mask = match at {
        Some(at) if crate::lightshadow::under_personal(m, at) => OWN,
        Some(at) if m.holds(at) => HOLDS,
        _ => MODELS,
    };
    if fixed.iter().any(|&f| m.holds(f)) { mask << ROUND } else { mask }
}

/// Whether a model that casts for the personal light comes within 0.5 of it
/// (`sunrt.wgsl`'s `RT_LAMP_NEAR`, where every other ray to a light ends).
pub(crate) fn near_personal(view: &View, items: &[Draw]) -> bool {
    let Some(at) = personal(view) else { return false };
    items.iter().any(|i| {
        let Draw::Model(m) = i else { return false };
        // (a body's box as its pose has it, else the widest it may take)
        m.casts && m.visible && m.posed_box().or(m.world.get()).is_none_or(|(lo, hi)| (at.clamp(lo, hi) - at).length() < 0.55) && model_mask(m, Some(at), &[]) == MODELS
    })
}

/// How the player's own body casts for the personal light (`sunrt.wgsl`'s
/// `rt_own`): x 0 no body under it, 1 as it stands, 2 as one standing round
/// it (`lightshadow::own_cast`: its feet less the eye, the height it casts
/// from, its own); and its footprint less the eye, as its pose has it.
pub(crate) fn own(view: &View, items: &[Draw]) -> ([f32; 4], [f32; 4]) {
    let Some(at) = personal(view) else { return Default::default() };
    let bodies: Vec<&GpuModel> = items.iter().filter_map(|i| if let Draw::Model(m) = i { Some(*m) } else { None }).filter(|m| m.casts && m.visible && crate::lightshadow::under_personal(m, at)).collect();
    let Some((lo, hi)) = bodies.iter().filter_map(|m| m.posed_box().or(m.core.get())).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))) else { return Default::default() };
    let cast = crate::lightshadow::own_cast(at, bodies.iter().filter_map(|m| m.core.get()));
    let (lo, hi) = (lo - view.eye, hi - view.eye);
    (cast.map_or([1.0, 0.0, 0.0, 0.0], |(feet, over, height)| [2.0, feet - view.eye.y, over, height]), [lo.x, lo.z, hi.x, hi.z])
}
/// Beside a mover's own of the above: Traced Light rechecks a shadow against
/// just the models posed by their bones (`rtgi.wgsl`'s `POSED`). No other
/// ray asks for this bit alone.
const POSED: u8 = 128;

/// An entry of the cutouts' table (`sunrt.wgsl`'s `RtGeo`): in the look
/// test every geometry has one, for its colour at a bounce.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Pod, Zeroable)]
struct Geo {
    /// the first of its triangles' UVs (three a triangle), or !0: opaque
    uv: u32,
    /// its mask's first word, or !0: opaque
    mask: u32,
    /// the alpha a texel needs to stop the ray (0.5 over the layer's alpha)
    cut: f32,
    /// the look test's glow (RGB8, `Surface`)
    emissive: u32,
    /// linear colour, w = 1 for geometry posed by bones (Traced Light)
    color: [f32; 4],
}

const OPAQUE_GEO: Geo = Geo {
    uv: !0,
    mask: !0,
    cut: 0.0,
    emissive: 0,
    color: [GREY.0[0], GREY.0[1], GREY.0[2], 0.0],
};

impl Geo {
    fn with(mut self, s: Surface) -> Geo {
        self.color = [s.0[0], s.0[1], s.0[2], 0.0];
        self.emissive = s.1;
        self
    }
}

/// A batch's alpha test as `upload_group` keeps it for a device that traces
/// (`Member::cut`): its opaque layer's texture's mask (by the texture's
/// key), the alpha it cuts at, and each triangle's three UVs through the
/// layer's transform.
pub(crate) struct Cut {
    pub mask: u64,
    pub cut: f32,
    pub uvs: Vec<[f32; 2]>,
}

/// A texture's 64 × 64 alpha, 4 bits a texel, eight a word, nearest from
/// its base level: what a cutout's ray looks up. `None` for one no texel of
/// which is under full alpha.
pub fn mask_of(img: &esf::Image) -> Option<Vec<u32>> {
    if img.width == 0 || img.height == 0 || img.rgba.len() < (img.width * img.height * 4) as usize {
        return None;
    }
    if img.rgba.chunks_exact(4).all(|p| p[3] == 255) {
        return None;
    }
    let mut words = vec![0u32; MASK_WORDS as usize];
    for y in 0..MASK {
        for x in 0..MASK {
            // the texels the mask's texel covers, their mean alpha (the one
            // texel nearest where the texture is smaller)
            let (w, h) = (img.width as usize, img.height as usize);
            let (x0, y0) = (x * w / MASK, y * h / MASK);
            let (x1, y1) = (((x + 1) * w / MASK).max(x0 + 1), ((y + 1) * h / MASK).max(y0 + 1));
            let mut a = 0u32;
            let mut n = 0u32;
            for sy in y0..y1.min(h) {
                for sx in x0..x1.min(w) {
                    a += img.rgba[(sy * w + sx) * 4 + 3] as u32;
                    n += 1;
                }
            }
            let a = if n == 0 { 255 } else { a / n };
            let q = (a * 15 + 127) / 255;
            let k = y * MASK + x;
            words[k / 8] |= q << ((k % 8) * 4);
        }
    }
    Some(words)
}

/// Spans of a pool, taken and given back (first fit).
struct Spans {
    free: Vec<(u32, u32)>,
    end: u32,
    cap: u32,
}

impl Spans {
    fn new(cap: u32) -> Spans {
        Spans { free: Vec::new(), end: 0, cap }
    }

    fn take(&mut self, n: u32) -> Option<u32> {
        if n == 0 {
            return Some(0);
        }
        if let Some(k) = self.free.iter().position(|&(_, len)| len >= n) {
            let (at, len) = self.free[k];
            if len == n {
                self.free.remove(k);
            } else {
                self.free[k] = (at + n, len - n);
            }
            return Some(at);
        }
        (self.end + n <= self.cap).then(|| {
            self.end += n;
            self.end - n
        })
    }

    fn give(&mut self, at: u32, n: u32) {
        if n == 0 {
            return;
        }
        self.free.push((at, n));
        self.free.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(self.free.len());
        for (a, l) in self.free.drain(..) {
            match merged.last_mut() {
                Some((b, m)) if *b + *m == a => *m += l,
                _ => merged.push((a, l)),
            }
        }
        if let Some(&(a, l)) = merged.last()
            && a + l == self.end
        {
            self.end = a;
            merged.pop();
        }
        self.free = merged;
    }
}

/// What the cutouts' pools hold, shared with the groups that hold parts of
/// them (given back as each goes, `GroupRt`'s drop).
struct Pools {
    geo: Spans,
    uv: Spans,
    masks: Spans,
    /// each mask in the pool, by texture key: its slot and how many groups
    /// hold it
    held: std::collections::HashMap<u64, (u32, u32)>,
    /// writes waiting for the next frame's queue (`Rt::update`): (pool, byte
    /// offset, bytes), pool 0 the table, 1 the UVs, 2 the masks
    writes: Vec<(u8, u64, Vec<u8>)>,
    said_full: bool,
}

/// One member's bottom level.
struct MemberBlas {
    member: usize,
    blas: wgpu::Blas,
    sizes: Vec<wgpu::BlasTriangleGeometrySizeDescriptor>,
    ranges: Vec<std::ops::Range<u32>>,
    /// its first entry in the cutouts' table (one a geometry), or `NONE`
    custom: u32,
}

/// A group's still members baked into one bottom level: each placement of
/// each member a geometry a batch, put in place by its own transform
/// (`transforms`, relative to `origin`), so the top level holds the group
/// once, not each placement. wgpu goes over every instance of the top level
/// at every build (about a microsecond each): Freeport's 2,261 placements
/// cost 2 ms a frame as instances, its groups' dozen nothing.
struct Baked {
    blas: wgpu::Blas,
    sizes: Vec<wgpu::BlasTriangleGeometrySizeDescriptor>,
    /// each geometry's index range and its transform's place
    geos: Vec<(std::ops::Range<u32>, u32)>,
    transforms: wgpu::Buffer,
    origin: DVec3,
    /// its first entry in the cutouts' table (one a geometry), or `NONE`
    custom: u32,
}

/// A group's bottom levels (`Sun::casters` while Ray Tracing is on), built
/// at its first frame (`Rt::update`), and the pools' parts it holds: its
/// still members baked into one (`Baked`), each moving one (a zone's
/// animated prop) its own, placed in the top level every frame.
pub(crate) struct GroupRt {
    baked: Option<Baked>,
    members: Vec<MemberBlas>,
    built: Cell<bool>,
    held: Held,
}

/// The parts of the cutouts' pools a group or a model holds (its table
/// entries, its triangles' UVs, the masks it uses), given back as it goes.
struct Held {
    pools: Arc<Mutex<Pools>>,
    geo: Vec<(u32, u32)>,
    uv: Vec<(u32, u32)>,
    masks: Vec<u64>,
}

impl Held {
    fn new(pools: Arc<Mutex<Pools>>) -> Held {
        Held { pools, geo: Vec::new(), uv: Vec::new(), masks: Vec::new() }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let Ok(mut p) = self.pools.lock() else { return };
        for &(at, n) in &self.geo {
            p.geo.give(at, n);
        }
        for &(at, n) in &self.uv {
            p.uv.give(at, n);
        }
        for key in &self.masks {
            if let Some((slot, refs)) = p.held.get_mut(key) {
                *refs -= 1;
                if *refs == 0 {
                    let slot = *slot;
                    p.held.remove(key);
                    p.masks.give(slot, 1);
                }
            }
        }
    }
}

/// A model's part in the tracing (`GpuModel::rt`): its batches drawn at
/// `level` whose first layer is opaque; an unskinned one's own bottom level
/// (built once, placed every frame), or a skinned one's posing (`Posing`)
/// into the movers' (`Movers`).
pub(crate) struct ModelRt {
    blas: Option<wgpu::Blas>,
    sizes: Vec<wgpu::BlasTriangleGeometrySizeDescriptor>,
    batches: Vec<usize>,
    level: Option<u8>,
    posed: Option<Posing>,
    built: bool,
    /// each of `batches`' table entry (`OPAQUE_GEO` but an alpha-tested
    /// one's: a character's hair, a fringe), its own bottom level's first
    /// entry in the table (or `NONE`), and the pools' parts it holds
    geos: Vec<Geo>,
    custom: u32,
    _held: Held,
}

/// A skinned model's posing: the skinning pass's bind group (its vertices
/// and its palette) and its vertex count; its instances' placements go in
/// the frame's one buffer of them (`Movers::places`).
struct Posing {
    bg: wgpu::BindGroup,
    vertices: u32,
}

/// A model's placements' window in `Movers::places` (`rtskin.wgsl`'s
/// `places`, bound at an offset): the instances posed at most.
const PLACES_MOST: u64 = 64;
const PLACES_WINDOW: u64 = PLACES_MOST * size_of::<Place>() as u64;

/// `rtskin.wgsl`'s `Place`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Place {
    rows: [[f32; 4]; 3],
    at: [u32; 4],
}

/// Every skinned model posed this frame in one buffer (each instance's
/// vertices placed in the world relative to the origin, `rtskin.wgsl`) and
/// one bottom level over them all, built again every frame. One each: wgpu
/// spends about 75 µs of the frame's submission on every bottom level built
/// (47 posed bodies round Freeport's docks, a bottom level each, cost 3.5 ms a
/// frame), whatever its size.
#[derive(Default)]
struct Movers {
    /// the buffer, its bind group (the pass's group 1) and the vertices it
    /// has room for
    buf: Option<(wgpu::Buffer, wgpu::BindGroup, u32)>,
    /// the bottom levels, one a mask (`MASKED`), and their geometries'
    /// (vertices, indices), made again when they change
    blas: [Option<(wgpu::Blas, Vec<(u32, u32, bool)>)>; 6],
    /// the cutouts' table entries of its geometries, and where they are
    entries: Vec<Geo>,
    table: Option<(u32, u32)>,
    /// every posed model's placements, one write a frame (wgpu makes a
    /// staging buffer at every write: one a model cost a millisecond a frame
    /// round the docks), each model's at an offset; its bind group (the
    /// pass's group 2) and its size
    places: Option<(wgpu::Buffer, wgpu::BindGroup, u64)>,
}

/// The posed models' masks, in the order their geometries lie: a mask is an
/// instance's, so each has its own bottom level.
const MASKED: [u8; 6] = [MODELS, OWN, HOLDS, MODELS << ROUND, OWN << ROUND, HOLDS << ROUND];

/// What the last frame traced through: the top level's instances, the
/// bottom levels built (or updated) and the models posed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traced {
    pub instances: u32,
    pub built: u32,
    pub posed: u32,
    /// the CPU time `update` took, in microseconds, and the part of it the
    /// builds took to record
    pub update_us: u32,
    pub tlas_us: u32,
    /// the instances that are the groups' (still and moving) and the models'
    pub group_instances: u32,
    pub model_instances: u32,
}

/// What `update` keeps between frames.
#[derive(Default)]
struct Kept {
    origin: Option<DVec3>,
    /// the groups whose members are the instances from 0, by id, and how many
    groups: Vec<u64>,
    statics: u32,
    /// the instances written last frame
    used: u32,
    said_full: bool,
    /// the top level built at least once (`ensure_built`)
    ever: bool,
}

/// The top level, the cutouts' pools and the skinning pass (`Sun`'s while
/// Ray Tracing is on).
pub(crate) struct Rt {
    device: wgpu::Device,
    /// whether a ray can leave out the faces turned to the light
    /// ([`culls_faces`]); else `Uniform::lamps`' y has [`NO_FACES`]
    pub(crate) faces: bool,
    pub(crate) tlas: RefCell<wgpu::Tlas>,
    pub(crate) geo: wgpu::Buffer,
    pub(crate) uv: wgpu::Buffer,
    pub(crate) mask: wgpu::Buffer,
    pools: Arc<Mutex<Pools>>,
    skin: wgpu::ComputePipeline,
    skin_layout: wgpu::BindGroupLayout,
    posed_layout: wgpu::BindGroupLayout,
    places_layout: wgpu::BindGroupLayout,
    /// where a model's placements may start in `Movers::places`
    places_align: u64,
    movers: RefCell<Movers>,
    kept: RefCell<Kept>,
    pub(crate) traced: Cell<Traced>,
    /// Traced Light's passes and textures (`rtgi`), while set
    pub(crate) gi: Option<crate::rtgi::GiGpu>,
    /// Light Shadows this frame (`Sun::draw`): whether traced, and the
    /// lights inside a model's box (`Uniform::lamps`' y), for Traced Light's
    /// lamps' shadows (`rtgi`)
    pub(crate) lamps: Cell<(bool, u32)>,
    /// how often `update` ran
    #[cfg(test)]
    updates: Cell<u32>,
}

impl Rt {
    pub(crate) fn new(device: &wgpu::Device) -> Option<Rt> {
        if !device_has(device) {
            return None;
        }
        let tlas = device.create_tlas(&wgpu::CreateTlasDescriptor {
            label: Some("ray tracing"),
            max_instances: INSTANCES,
            flags: as_flags(device, wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE),
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        });
        let pool = |label, bytes: u64| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        // (made to be thrown away, `ahead`: a few entries do)
        let few = |n: u32| if crate::ahead::dry() { 64 } else { n };
        let geo = pool("ray tracing cutouts", few(geometries()) as u64 * size_of::<Geo>() as u64);
        let uv = pool("ray tracing cutout uvs", few(UV_TRIANGLES) as u64 * 24);
        let mask = pool("ray tracing masks", few(MASKS) as u64 * MASK_WORDS as u64 * 4);
        let skin_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("ray tracing skin"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                crate::uniform_entry(1, wgpu::ShaderStages::COMPUTE),
            ],
        });
        let places_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("ray tracing places"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(PLACES_WINDOW) },
                count: None,
            }],
        });
        let posed_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("ray tracing posed"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("ray tracing skin"), source: wgpu::ShaderSource::Wgsl(include_str!("rtskin.wgsl").into()) });
        let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("ray tracing skin"), bind_group_layouts: &[Some(&skin_layout), Some(&posed_layout), Some(&places_layout)], immediate_size: 0 });
        let skin = crate::kept::compute_pipeline(device, &wgpu::ComputePipelineDescriptor {
            label: Some("ray tracing skin"),
            layout: Some(&layout),
            module: &module,
            entry_point: Some("skin"),
            compilation_options: Default::default(),
            cache: crate::pipecache::of(device).as_ref(),
        });
        let pools = Pools { geo: Spans::new(geometries()), uv: Spans::new(UV_TRIANGLES), masks: Spans::new(MASKS), held: Default::default(), writes: Vec::new(), said_full: false };
        Some(Rt {
            device: device.clone(),
            faces: culls_faces(crate::device_info(device).backend),
            tlas: RefCell::new(tlas),
            geo,
            uv,
            mask,
            pools: Arc::new(Mutex::new(pools)),
            skin,
            skin_layout,
            posed_layout,
            places_layout,
            places_align: device.limits().min_storage_buffer_offset_alignment as u64,
            movers: Default::default(),
            kept: Default::default(),
            traced: Default::default(),
            gi: (gi().is_some() && look().is_none()).then(|| crate::rtgi::GiGpu::new(device)),
            lamps: Default::default(),
            #[cfg(test)]
            updates: Default::default(),
        })
    }

    /// The receivers' group 3 entries for the sun (`layout_entries`), on
    /// the uniform `buf`.
    pub(crate) fn bind_entries<'a>(&'a self, tlas: &'a wgpu::Tlas, buf: &'a wgpu::Buffer) -> Vec<wgpu::BindGroupEntry<'a>> {
        let mut out = vec![wgpu::BindGroupEntry { binding: 1, resource: tlas.as_binding() }];
        out.extend(self.group3_bind_entries(buf));
        out
    }

    /// `bind_entries` but the top level (`group3_entries`' layout).
    pub(crate) fn group3_bind_entries<'a>(&'a self, buf: &'a wgpu::Buffer) -> Vec<wgpu::BindGroupEntry<'a>> {
        let mut out = vec![
            wgpu::BindGroupEntry { binding: 3, resource: buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 7, resource: self.geo.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 8, resource: self.uv.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 9, resource: self.mask.as_entire_binding() },
        ];
        // the layout has it (`layout_entries`), on any device (one without
        // the hit's vertices runs no pass, and its texture says nothing is
        // there)
        if let Some(g) = &self.gi {
            out.push(wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(&g.irr_view) });
            out.push(wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&g.open_view) });
            out.push(wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(&g.lamps_view) });
        }
        out
    }

    /// A group's bottom levels, made (built at its first frame, `update`):
    /// a member's batches whose first layer is opaque, each a geometry, an
    /// alpha-tested one's UVs and mask put in the pools (`masks`: the
    /// renderer's, by texture key); the still members' baked into one
    /// (`Baked`), a moving member's its own.
    pub(crate) fn group(&self, r: &Renderer, g: &GpuGroup) -> GroupRt {
        let vertices = (g.vertices.size() / size_of::<Vertex>() as u64) as u32;
        let mut out = GroupRt { baked: None, members: Vec::new(), built: Cell::new(false), held: Held::new(self.pools.clone()) };
        let mut pools = self.pools.lock().expect("ray tracing pools");
        let opaque = |p: &[Material]| p.first().is_some_and(|p| p.blend == 0);
        let origin = g.bounds.map_or(DVec3::ZERO, |(lo, hi)| (((lo + hi) * 0.5).as_dvec3() / SNAP).round() * SNAP);
        // the baked one's geometries, their table entries and transforms
        let (mut sizes, mut geos, mut table, mut mats) = (Vec::new(), Vec::new(), Vec::<Geo>::new(), Vec::<[f32; 12]>::new());
        let mut cutouts = false;
        for (k, m) in g.members.iter().enumerate() {
            if m.instances == 0 {
                continue;
            }
            // its batches: each one's size, index range and table entry
            let mut batches = Vec::new();
            for (b, (range, passes)) in m.batches.iter().enumerate() {
                if !opaque(passes) || range.is_empty() {
                    continue;
                }
                let solid = passes.iter().any(|p| p.blend == 0 && p.solid);
                let cut = if solid { None } else { m.cut.get(b).and_then(|c| c.as_ref()) };
                let mut geo = OPAQUE_GEO;
                if let Some(c) = cut {
                    if c.cut > 1.0 {
                        // no texel passes the layer's test: it casts nothing
                        continue;
                    }
                    if let Some(at) = self.cutout(&mut pools, &mut out.held, c, &r.rt_masks) {
                        geo = at;
                    }
                }
                let geo = geo.with(m.look.get(b).copied().unwrap_or(GREY));
                let size = wgpu::BlasTriangleGeometrySizeDescriptor {
                    vertex_format: wgpu::VertexFormat::Float32x3,
                    vertex_count: vertices,
                    index_format: Some(wgpu::IndexFormat::Uint32),
                    index_count: Some(range.len() as u32),
                    flags: if geo.mask == !0 { wgpu::AccelerationStructureGeometryFlags::OPAQUE } else { wgpu::AccelerationStructureGeometryFlags::NO_DUPLICATE_ANY_HIT_INVOCATION },
                };
                batches.push((size, range.clone(), geo));
            }
            if batches.is_empty() {
                continue;
            }
            // the look test's bounces read every geometry's colour
            let cut_here = batches.iter().any(|(_, _, geo)| geo.mask != !0) || colored();
            if m.moves {
                // its own, placed every frame
                let entries: Vec<Geo> = batches.iter().map(|b| b.2).collect();
                let custom = if cut_here { Self::table(&mut pools, &mut out.held, &entries) } else { NONE };
                let sizes: Vec<_> = batches.iter().map(|b| b.0.clone()).collect();
                let blas = r.rt_device_blas(&self.device, &sizes, false);
                out.members.push(MemberBlas { member: k, blas, sizes, ranges: batches.into_iter().map(|b| b.1).collect(), custom });
                continue;
            }
            cutouts |= cut_here;
            for m in m.mats.borrow().iter() {
                let t = mats.len() as u32;
                let at = |i: usize| (m[3][i] as f64 - origin[i]) as f32;
                mats.push([m[0][0], m[1][0], m[2][0], at(0), m[0][1], m[1][1], m[2][1], at(1), m[0][2], m[1][2], m[2][2], at(2)]);
                for (size, range, geo) in &batches {
                    sizes.push(size.clone());
                    geos.push((range.clone(), t));
                    table.push(*geo);
                }
            }
        }
        if !sizes.is_empty() {
            let custom = if cutouts { Self::table(&mut pools, &mut out.held, &table) } else { NONE };
            // as every upload's (`BufferInit`): on a device the driver has
            // just lost, wgpu's own panicked as the zone's group came in
            // (Live crash report 5952, an RX 6900 XT on Vulkan, a second
            // after entering the world), where the game is to make a new
            // device (eqoa's `gpulost`)
            let transforms = crate::BufferInit::buffer_init(&self.device, &wgpu::util::BufferInitDescriptor { label: Some("ray tracing placements"), contents: bytemuck::cast_slice(&mats), usage: wgpu::BufferUsages::BLAS_INPUT });
            let blas = self.device.create_blas(
                &wgpu::CreateBlasDescriptor {
                    label: Some("ray tracing group"),
                    flags: as_flags(&self.device, wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE | wgpu::AccelerationStructureFlags::USE_TRANSFORM),
                    update_mode: wgpu::AccelerationStructureUpdateMode::Build,
                },
                wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: sizes.clone() },
            );
            out.baked = Some(Baked { blas, sizes, geos, transforms, origin, custom });
        }
        out
    }

    /// Table entries into the pool (one a geometry): the first, or `NONE`
    /// (every hit stops the ray) where the pool is full.
    fn table(pools: &mut Pools, out: &mut Held, entries: &[Geo]) -> u32 {
        let n = entries.len() as u32;
        match pools.geo.take(n) {
            Some(at) if at + n < NONE => {
                out.geo.push((at, n));
                pools.writes.push((0, at as u64 * size_of::<Geo>() as u64, bytemuck::cast_slice(entries).to_vec()));
                at
            }
            taken => {
                if let Some(at) = taken {
                    pools.geo.give(at, n);
                }
                say_full(pools, "cutout table");
                NONE
            }
        }
    }

    /// A cutout's UVs and mask into the pools: its table entry, or `None`
    /// (opaque) where it has no mask or the pools are full.
    fn cutout(&self, pools: &mut Pools, out: &mut Held, c: &Cut, masks: &std::collections::HashMap<u64, Arc<Vec<u32>>>) -> Option<Geo> {
        let masks = masks.get(&c.mask)?;
        let tris = (c.uvs.len() / 3) as u32;
        let slot = if let Some((slot, refs)) = pools.held.get_mut(&c.mask) {
            *refs += 1;
            *slot
        } else {
            let Some(slot) = pools.masks.take(1) else {
                say_full(pools, "masks");
                return None;
            };
            pools.held.insert(c.mask, (slot, 1));
            pools.writes.push((2, slot as u64 * MASK_WORDS as u64 * 4, bytemuck::cast_slice(masks.as_slice()).to_vec()));
            slot
        };
        out.masks.push(c.mask);
        let Some(at) = pools.uv.take(tris) else {
            say_full(pools, "cutout uvs");
            return None;
        };
        out.uv.push((at, tris));
        pools.writes.push((1, at as u64 * 24, bytemuck::cast_slice(&c.uvs).to_vec()));
        Some(Geo { uv: at, mask: slot * MASK_WORDS, cut: c.cut, ..OPAQUE_GEO })
    }

    /// The top level built, empty, if it never was: a group that binds it
    /// (Light Shadows' receivers by night) needs it built.
    pub(crate) fn ensure_built(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut kept = self.kept.borrow_mut();
        if kept.ever {
            return;
        }
        kept.ever = true;
        let tlas = self.tlas.borrow();
        encoder.build_acceleration_structures(std::iter::empty(), std::iter::once(&*tlas));
    }

    /// A frame's tracing for `view`: the pools' waiting writes, the new
    /// groups' bottom levels built, the models' made, posed and built, and
    /// the top level written and built. Returns the eye less the instances'
    /// origin, for the receivers' uniform.
    pub(crate) fn update(&self, r: &Renderer, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &View, items: &[Draw]) -> [f32; 3] {
        let start = web_time::Instant::now();
        #[cfg(test)]
        self.updates.set(self.updates.get() + 1);
        if let Ok(mut p) = self.pools.lock() {
            for (pool, at, bytes) in p.writes.drain(..) {
                queue.write_buffer([&self.geo, &self.uv, &self.mask][pool as usize], at, &bytes);
            }
        }
        let eye = view.eye.as_dvec3();
        let mut kept = self.kept.borrow_mut();
        kept.ever = true;
        let snapped = (eye / SNAP).round() * SNAP;
        let moved = kept.origin.is_none_or(|o| (o - eye).abs().max_element() > SNAP);
        if moved {
            kept.origin = Some(snapped);
        }
        let origin = kept.origin.unwrap_or(snapped);
        let place = |m: &[[f32; 4]; 4]| -> [f32; 12] {
            let t = |k: usize| (m[3][k] as f64 - origin[k]) as f32;
            [m[0][0], m[1][0], m[2][0], t(0), m[0][1], m[1][1], m[2][1], t(1), m[0][2], m[1][2], m[2][2], t(2)]
        };
        let mut traced = Traced::default();
        // the groups this frame: those with bottom levels, in order
        let groups: Vec<&GpuGroup> = items.iter().filter_map(|i| if let Draw::Group(g) = i { Some(*g) } else { None }).filter(|g| g.sun.as_ref().is_some_and(|s| s.rt.is_some())).collect();
        let ids: Vec<u64> = groups.iter().map(|g| g.id).collect();
        let fresh: Vec<&GpuGroup> = groups.iter().copied().filter(|g| g.sun.as_ref().and_then(|s| s.rt.as_ref()).is_some_and(|rt| !rt.built.get())).collect();
        let restatic = moved || ids != kept.groups || !fresh.is_empty();
        // the models casting this frame
        let models: Vec<&GpuModel> = items
            .iter()
            .filter_map(|i| if let Draw::Model(m) = i { Some(*m) } else { None })
            .filter(|m| m.casts && !m.sky && m.visible && m.instance_count > 0 && Renderer::draws_anything(m))
            .collect();
        for m in &models {
            self.make_model(r, m);
        }
        // and what the new models put in the pools, before this frame reads them
        if let Ok(mut p) = self.pools.lock() {
            for (pool, at, bytes) in p.writes.drain(..) {
                queue.write_buffer([&self.geo, &self.uv, &self.mask][pool as usize], at, &bytes);
            }
        }
        // the skinned ones posed, every instance placed, into the movers'
        // buffer: each one's first vertex there, and its instances
        // (those of a mask together, `MASKED`)
        let lamp = personal(view);
        let fixed: Vec<glam::Vec3> = view.lights.iter().flat_map(|l| l.as_slice()).filter(|l| l.fixed).map(|l| l.at).collect();
        let mut posing: Vec<(usize, &GpuModel)> = models.iter().copied().filter(|m| m.rt.borrow().as_ref().is_some_and(|x| x.posed.is_some())).map(|m| (MASKED.iter().position(|&k| k == model_mask(m, lamp, &fixed)).unwrap_or(0), m)).collect();
        posing.sort_by_key(|&(k, _)| k);
        let (parts, posing): (Vec<usize>, Vec<&GpuModel>) = posing.into_iter().unzip();
        let mut firsts: Vec<(u32, u32)> = Vec::with_capacity(posing.len());
        let mut total = 0u32;
        for m in &posing {
            let rt = m.rt.borrow();
            let p = rt.as_ref().and_then(|x| x.posed.as_ref()).expect("filtered");
            let n = (m.mats.borrow().len() as u32).min(m.instance_count).min(PLACES_MOST as u32);
            firsts.push((total, n));
            total += p.vertices * n;
        }
        let mut movers = self.movers.borrow_mut();
        if total > 0 && movers.buf.as_ref().is_none_or(|b| b.2 < total) {
            let room = (total + total / 2).max(1 << 16);
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("ray tracing posed"),
                size: room as u64 * 12,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::BLAS_INPUT,
                mapped_at_creation: false,
            });
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ray tracing posed"), layout: &self.posed_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }] });
            movers.buf = Some((buf, bg, room));
        }
        if total > 0 {
            // every model's placements at its offset, written at once
            let mut bytes: Vec<u8> = Vec::new();
            let mut offsets: Vec<u32> = Vec::with_capacity(posing.len());
            for (m, &(first, n)) in posing.iter().zip(&firsts) {
                let rt = m.rt.borrow();
                let p = rt.as_ref().and_then(|x| x.posed.as_ref()).expect("filtered");
                let at = (bytes.len() as u64).next_multiple_of(self.places_align);
                bytes.resize(at as usize, 0);
                offsets.push(at as u32);
                for (k, mat) in m.mats.borrow().iter().take(n.min(PLACES_MOST as u32) as usize).enumerate() {
                    let t = place(mat);
                    let pl = Place { rows: [[t[0], t[1], t[2], t[3]], [t[4], t[5], t[6], t[7]], [t[8], t[9], t[10], t[11]]], at: [first + k as u32 * p.vertices, 0, 0, 0] };
                    bytes.extend_from_slice(bytemuck::bytes_of(&pl));
                }
            }
            // room for the last one's whole window past its offset
            let need = (bytes.len() as u64).next_multiple_of(self.places_align) + PLACES_WINDOW;
            if movers.places.as_ref().is_none_or(|p| p.2 < need) {
                let size = (need * 3 / 2).next_multiple_of(self.places_align).max(PLACES_WINDOW * 4);
                let buf = self.device.create_buffer(&wgpu::BufferDescriptor { label: Some("ray tracing places"), size, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ray tracing places"),
                    layout: &self.places_layout,
                    entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &buf, offset: 0, size: wgpu::BufferSize::new(PLACES_WINDOW) }) }],
                });
                movers.places = Some((buf, bg, size));
            }
            let (places_buf, places_bg, _) = movers.places.as_ref().expect("made above");
            crate::pieces::write(queue, places_buf, 0, &bytes);
            let (_, out, _) = movers.buf.as_ref().expect("made above");
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("ray tracing skin"), timestamp_writes: None });
            pass.set_pipeline(&self.skin);
            pass.set_bind_group(1, out, &[]);
            for ((m, &(_, n)), &offset) in posing.iter().zip(&firsts).zip(&offsets) {
                let rt = m.rt.borrow();
                let p = rt.as_ref().and_then(|x| x.posed.as_ref()).expect("filtered");
                if n == 0 {
                    continue;
                }
                pass.set_bind_group(0, &p.bg, &[]);
                pass.set_bind_group(2, places_bg, &[offset]);
                pass.dispatch_workgroups(p.vertices.div_ceil(64), n.min(PLACES_MOST as u32), 1);
                traced.posed += 1;
            }
        }
        // the movers' bottom levels: a geometry an instance and batch, made
        // again where they are not the last frame's
        let mut shapes: [Vec<(u32, u32, bool)>; 6] = Default::default();
        let mut entries: Vec<Geo> = Vec::new();
        for ((m, &(_, n)), &part) in posing.iter().zip(&firsts).zip(&parts) {
            let rt = m.rt.borrow();
            let x = rt.as_ref().expect("filtered");
            let p = x.posed.as_ref().expect("filtered");
            for _ in 0..n {
                shapes[part].extend(x.batches.iter().zip(&x.geos).map(|(&b, g)| (p.vertices, m.batches[b].1, g.mask == !0)));
                entries.extend_from_slice(&x.geos);
            }
        }
        // their table entries (one a geometry), written again when they change
        if entries.iter().all(|g| g.mask == !0) && !colored() {
            entries.clear();
        }
        if entries != movers.entries {
            let mut pools = self.pools.lock().expect("ray tracing pools");
            if let Some((at, n)) = movers.table.take() {
                pools.geo.give(at, n);
            }
            if !entries.is_empty() {
                match pools.geo.take(entries.len() as u32) {
                    Some(at) if at + (entries.len() as u32) < NONE => {
                        queue.write_buffer(&self.geo, at as u64 * size_of::<Geo>() as u64, bytemuck::cast_slice(&entries));
                        movers.table = Some((at, entries.len() as u32));
                    }
                    taken => {
                        if let Some(at) = taken {
                            pools.geo.give(at, entries.len() as u32);
                        }
                        say_full(&mut pools, "cutout table");
                    }
                }
            }
            movers.entries = entries;
        }
        let mover_sizes = shapes.each_ref().map(|s| s.iter().map(|&(v, i, o)| size_of_shape(v, i, o)).collect::<Vec<_>>());
        // where each one's table entries start
        let mut starts = [0u32; 6];
        for k in 1..6 {
            starts[k] = starts[k - 1] + shapes[k - 1].len() as u32;
        }
        for ((blas, shapes), sizes) in movers.blas.iter_mut().zip(shapes).zip(&mover_sizes) {
            if shapes.is_empty() {
                *blas = None;
            } else if blas.as_ref().is_none_or(|(_, s)| *s != shapes) {
                *blas = Some((r.rt_device_blas(&self.device, sizes, true), shapes));
            }
        }
        // the bottom levels to build: the new groups' members, the models
        // not yet built and every posed one
        {
            let model_rts: Vec<std::cell::Ref<'_, Option<ModelRt>>> = models.iter().map(|m| m.rt.borrow()).collect();
            let posed_rts: Vec<std::cell::Ref<'_, Option<ModelRt>>> = posing.iter().map(|m| m.rt.borrow()).collect();
            let mut entries: Vec<wgpu::BlasBuildEntry<'_>> = Vec::new();
            for g in &fresh {
                let rt = g.sun.as_ref().and_then(|s| s.rt.as_ref()).expect("filtered");
                if let Some(b) = &rt.baked {
                    let geometry = b
                        .sizes
                        .iter()
                        .zip(&b.geos)
                        .map(|(size, (range, t))| wgpu::BlasTriangleGeometry {
                            size,
                            vertex_buffer: &g.vertices,
                            first_vertex: 0,
                            vertex_stride: size_of::<Vertex>() as u64,
                            index_buffer: Some(&g.indices),
                            first_index: Some(range.start),
                            transform_buffer: Some(&b.transforms),
                            transform_buffer_offset: Some(*t as u64 * 48),
                        })
                        .collect();
                    entries.push(wgpu::BlasBuildEntry { blas: &b.blas, geometry: wgpu::BlasGeometries::TriangleGeometries(geometry) });
                }
                for mb in &rt.members {
                    let geometry = mb
                        .sizes
                        .iter()
                        .zip(&mb.ranges)
                        .map(|(size, range)| wgpu::BlasTriangleGeometry {
                            size,
                            vertex_buffer: &g.vertices,
                            first_vertex: 0,
                            vertex_stride: size_of::<Vertex>() as u64,
                            index_buffer: Some(&g.indices),
                            first_index: Some(range.start),
                            transform_buffer: None,
                            transform_buffer_offset: None,
                        })
                        .collect();
                    entries.push(wgpu::BlasBuildEntry { blas: &mb.blas, geometry: wgpu::BlasGeometries::TriangleGeometries(geometry) });
                }
            }
            for (m, rt) in models.iter().zip(&model_rts) {
                let Some(x) = rt.as_ref() else { continue };
                let Some(blas) = x.blas.as_ref().filter(|_| !x.built) else { continue };
                let geometry = x
                    .sizes
                    .iter()
                    .zip(&x.batches)
                    .map(|(size, &b)| wgpu::BlasTriangleGeometry {
                        size,
                        vertex_buffer: &m.vertices,
                        first_vertex: 0,
                        vertex_stride: size_of::<Vertex>() as u64,
                        index_buffer: Some(&m.batches[b].0),
                        first_index: Some(0),
                        transform_buffer: None,
                        transform_buffer_offset: None,
                    })
                    .collect();
                entries.push(wgpu::BlasBuildEntry { blas, geometry: wgpu::BlasGeometries::TriangleGeometries(geometry) });
            }
            // the movers', every frame
            for (part, blas) in movers.blas.iter().enumerate() {
                let (Some((blas, _)), Some((buf, _, _))) = (blas, movers.buf.as_ref()) else { continue };
                let mut geometry = Vec::with_capacity(mover_sizes[part].len());
                let mut sizes = mover_sizes[part].iter();
                for (((m, &(first, n)), rt), _) in posing.iter().zip(&firsts).zip(&posed_rts).zip(&parts).filter(|(_, k)| **k == part) {
                    let x = rt.as_ref().expect("filtered");
                    let vertices = x.posed.as_ref().expect("filtered").vertices;
                    for k in 0..n {
                        for &b in &x.batches {
                            geometry.push(wgpu::BlasTriangleGeometry {
                                size: sizes.next().expect("a size a geometry"),
                                vertex_buffer: buf,
                                first_vertex: first + k * vertices,
                                vertex_stride: 12,
                                index_buffer: Some(&m.batches[b].0),
                                first_index: Some(0),
                                transform_buffer: None,
                                transform_buffer_offset: None,
                            });
                        }
                    }
                }
                entries.push(wgpu::BlasBuildEntry { blas, geometry: wgpu::BlasGeometries::TriangleGeometries(geometry) });
            }
            traced.built = entries.len() as u32;
            // the instances: the groups' still members from 0 (written again
            // only when the origin or the groups change), then the moving
            // members' and the models'
            let mut tlas = self.tlas.borrow_mut();
            let mut n = 0u32;
            let mut full = false;
            let mut put = |tlas: &mut wgpu::Tlas, n: &mut u32, blas: &wgpu::Blas, at: [f32; 12], custom: u32, mask: u8| {
                if *n >= INSTANCES {
                    full = true;
                    return;
                }
                tlas[*n as usize] = Some(wgpu::TlasInstance::new(blas, at, custom, mask));
                *n += 1;
            };
            if restatic {
                // each group's baked placements, at its origin
                for g in &groups {
                    let rt = g.sun.as_ref().and_then(|s| s.rt.as_ref()).expect("filtered");
                    if let Some(b) = &rt.baked {
                        let t = b.origin - origin;
                        put(&mut *tlas, &mut n, &b.blas, [1.0, 0.0, 0.0, t.x as f32, 0.0, 1.0, 0.0, t.y as f32, 0.0, 0.0, 1.0, t.z as f32], b.custom, STILL);
                    }
                }
                kept.statics = n;
                kept.groups = ids;
            } else {
                n = kept.statics;
            }
            for g in &groups {
                let rt = g.sun.as_ref().and_then(|s| s.rt.as_ref()).expect("filtered");
                for mb in &rt.members {
                    for m in g.members[mb.member].mats.borrow().iter() {
                        put(&mut *tlas, &mut n, &mb.blas, place(m), mb.custom, STILL);
                    }
                }
            }
            traced.group_instances = n;
            for (m, rt) in models.iter().zip(&model_rts) {
                let Some(blas) = rt.as_ref().and_then(|x| x.blas.as_ref()) else { continue };
                let custom = rt.as_ref().map_or(NONE, |x| x.custom);
                let mask = model_mask(m, lamp, &fixed);
                for mat in m.mats.borrow().iter().take(m.instance_count as usize) {
                    put(&mut *tlas, &mut n, blas, place(mat), custom, mask);
                }
            }
            // the movers, placed already
            for ((blas, start), mask) in movers.blas.iter().zip(starts).zip(MASKED) {
                if let Some((blas, _)) = blas {
                    put(&mut *tlas, &mut n, blas, [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0], movers.table.map_or(NONE, |t| t.0 + start), mask | POSED);
                }
            }
            for k in n..kept.used {
                tlas[k as usize] = None;
            }
            kept.used = n;
            if full && !kept.said_full {
                kept.said_full = true;
                eprintln!("{}", format!("ray tracing: more than {INSTANCES} instances; the rest cast no shadow"));
            }
            traced.instances = n;
            traced.model_instances = n - traced.group_instances;
            drop(tlas);
            let tlas = self.tlas.borrow();
            let t = web_time::Instant::now();
            encoder.build_acceleration_structures(entries.iter(), std::iter::once(&*tlas));
            traced.tlas_us = t.elapsed().as_micros() as u32;
        }
        for g in &fresh {
            if let Some(rt) = g.sun.as_ref().and_then(|s| s.rt.as_ref()) {
                rt.built.set(true);
            }
        }
        for m in &models {
            if let Some(x) = m.rt.borrow_mut().as_mut() {
                x.built = true;
            }
        }
        traced.update_us = start.elapsed().as_micros() as u32;
        self.traced.set(traced);
        if let Ok(mut l) = LAST.lock() {
            *l = Some(traced);
        }
        let off = eye - origin;
        [off.x as f32, off.y as f32, off.z as f32]
    }

    /// A model's bottom level, made where it has none or its level changed:
    /// its batches drawn at its level whose first layer is opaque, a skinned
    /// one's posed vertices and the compute pass's bind group with it.
    fn make_model(&self, r: &Renderer, m: &GpuModel) {
        let mut rt = m.rt.borrow_mut();
        // made again for another level, and for another structure (Ray
        // Tracing or Traced Light turned off and on again: its table entries
        // are in this one's pools, and its bottom level flagged as this one
        // traces)
        if rt.as_ref().is_some_and(|x| x.level == m.level && Arc::ptr_eq(&x._held.pools, &self.pools)) {
            return;
        }
        let batches: Vec<usize> = m
            .batches
            .iter()
            .enumerate()
            .filter(|(_, (_, count, passes, lod))| *count > 0 && passes.first().is_some_and(|p| p.blend == 0) && crate::level_drawn(*lod, m.level))
            .map(|(k, _)| k)
            .collect();
        // an alpha-tested batch looked up in its texture's mask, as the
        // map's cascades drew it alpha tested; one no texel of which passes
        // casts nothing
        let mut held = Held::new(self.pools.clone());
        let mut kept = Vec::with_capacity(batches.len());
        let mut geos = Vec::with_capacity(batches.len());
        {
            let mut pools = self.pools.lock().expect("ray tracing pools");
            for &b in &batches {
                let mut geo = OPAQUE_GEO;
                if let Some(c) = m.cut.get(b).and_then(|c| c.as_ref()) {
                    if c.cut > 1.0 {
                        continue;
                    }
                    if let Some(at) = self.cutout(&mut pools, &mut held, c, &r.rt_masks) {
                        geo = at;
                    }
                }
                kept.push(b);
                geo = geo.with(m.look.get(b).copied().unwrap_or(GREY));
                if m.skinned || m.weighted {
                    geo.color[3] = 1.0;
                }
                geos.push(geo);
            }
        }
        let batches = kept;
        if batches.is_empty() {
            *rt = None;
            return;
        }
        let vertices = (m.vertices.size() / size_of::<Vertex>() as u64) as u32;
        let sizes: Vec<wgpu::BlasTriangleGeometrySizeDescriptor> = batches.iter().zip(&geos).map(|(&b, g)| size_of_shape(vertices, m.batches[b].1, g.mask == !0)).collect();
        let posed = (m.skinned || m.weighted).then(|| {
            let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("ray tracing skin"),
                layout: &self.skin_layout,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: m.vertices.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: m.palette.as_entire_binding() }],
            });
            Posing { bg, vertices }
        });
        let blas = posed.is_none().then(|| r.rt_device_blas(&self.device, &sizes, false));
        let custom = if posed.is_none() && (geos.iter().any(|g| g.mask != !0) || colored()) {
            let mut pools = self.pools.lock().expect("ray tracing pools");
            Self::table(&mut pools, &mut held, &geos)
        } else {
            NONE
        };
        *rt = Some(ModelRt { blas, sizes, batches, level: m.level, posed, built: false, geos, custom, _held: held });
    }

    /// The receivers' uniform for this frame: the shadows' strength `k`,
    /// their reach (the fog's far end, else `RANGE`), the origin's offset.
    pub(crate) fn uniform(&self, view: &View, k: f32, eye_off: [f32; 3]) -> Uniform {
        let range = view.fog.map_or(RANGE, |(_, f, _)| f.clamp(50.0, RANGE));
        let mut u = Uniform { params: [k, range * 0.85, range, REACH], eye_off: [eye_off[0], eye_off[1], eye_off[2], 0.0], ..Uniform::zeroed() };
        let light = look().or_else(|| gi().filter(|g| g.mode == GiMode::Bounce).map(|g| g.light));
        if let Some(g) = gi().filter(|_| look().is_none()) {
            u.gi = [g.mode as u32 as f32, g.strength.clamp(0.0, 1.0), g.debug as f32, 0.0];
            if let Some(x) = &self.gi {
                x.receivers_uniform(&mut u, view);
            }
        }
        if let Some(l) = light {
            // a new seed every frame; the sky's light as strong as the
            // zone's ambient (the light the game gives every surface), in
            // the hue of its clear colour overhead and of its fog at the
            // horizon, at half their saturation (Freeport's sky is a sandy
            // haze: at full strength and hue it turned the town yellow)
            let seed = LOOK_SEED.fetch_add(1, Ordering::Relaxed);
            u.eye_off[3] = f32::from_bits(seed & 0x007F_FFFF | 0x3F80_0000);
            u.look = [l.paths.max(1) as f32, l.bounces as f32, l.exposure, l.sky];
            u.scales = [l.sun, l.points, l.emissive, l.debug as f32];
            let (zenith, horizon, wb) = daylight(view, &l);
            u.zenith = [zenith.x, zenith.y, zenith.z, l.reach];
            u.horizon = [horizon.x, horizon.y, horizon.z, l.fill];
            u.balance = [wb.x, wb.y, wb.z, 0.0];
            // Dark Places' torches: the exposure indoors at most and the
            // eye's key (`gi_exposure`; the look test's debug in scales.w
            // is not Traced Light's)
            if let Some(g) = gi().filter(|g| g.mode == GiMode::Bounce && look().is_none()) {
                u.balance[3] = g.indoor.max(0.0);
                u.scales[3] = g.key.max(0.0);
            }
        }
        u
    }
}

/// The sky's light overhead and at the horizon (linear) and the white
/// balance for the look test's and Traced Light's knobs `l`: the sky as
/// strong as the zone's ambient (the light the game gives every surface), in
/// the hue of its clear colour overhead and of its fog at the horizon, at
/// half their saturation (Freeport's sky is a sandy haze: at full strength
/// and hue it turned the town yellow); the white balance toward the
/// daylight's hue (the sun's and the sky's light on an open surface), by
/// `balance` as the sun is up (a cave by its torches keeps their warmth).
///
/// As the sun goes down (`sun_up`: 1 from 15 degrees over the horizon, 0
/// at it and under it) the sky's light takes the ambient's own hue, not the
/// clear colour's or the fog's: Freeport's dusk haze is red-pink and its
/// ambient a cool blue, and their product lit every surface magenta where
/// the game keeps its ground in the cool ambient (its walls toward the low
/// sun pink).
/// A sun under the horizon lights nothing, so it no longer counts in the
/// white balance either (at 18:30 its colour is still pink and strong).
pub(crate) fn daylight(view: &View, l: &Look) -> (glam::Vec3, glam::Vec3, glam::Vec3) {
    let lin = |c: glam::Vec3| glam::Vec3::new(c.x.max(0.0).powf(2.2), c.y.max(0.0).powf(2.2), c.z.max(0.0).powf(2.2));
    let ambient = lin(view.ambient);
    let up = sun_up(view.sun_dir);
    let hue = |c: glam::Vec3, saturation: f32| {
        let c = lin(c);
        let y = c.dot(glam::Vec3::new(0.2126, 0.7152, 0.0722));
        if y <= 1e-4 { glam::Vec3::ONE } else { glam::Vec3::ONE.lerp(c / y, saturation) }
    };
    let zenith = ambient * hue(view.clear, 0.5 * up);
    let horizon = ambient * hue(view.fog.map_or(view.clear, |(_, _, c)| c), 0.5 * up);
    let lum = glam::Vec3::new(0.2126, 0.7152, 0.0722);
    let sun = lin(view.sun) * l.sun * up;
    let day = sun + zenith * l.sky;
    let mut wb = glam::Vec3::ONE;
    let y = day.dot(lum);
    if y > 1e-4 {
        let k = l.balance.clamp(0.0, 1.0) * ((sun.dot(lum) - 0.1) / 0.4).clamp(0.0, 1.0);
        wb = glam::Vec3::ONE / glam::Vec3::ONE.lerp(day / y, k).max(glam::Vec3::splat(1e-3));
        wb /= wb.dot(lum);
    }
    (zenith, horizon, wb)
}

/// How far the sun is up for the traced light's sky and white balance
/// (`daylight`): 1 from 15 degrees over the horizon, 0 at it and under it
/// (`sun_dir` is the way its light travels: down by day).
fn sun_up(sun_dir: glam::Vec3) -> f32 {
    let d = sun_dir.normalize_or_zero();
    (-d.y / 0.26).clamp(0.0, 1.0)
}

/// An opaque geometry's size: `vertices` read through `indices` indices.
fn size_of_shape(vertices: u32, indices: u32, opaque: bool) -> wgpu::BlasTriangleGeometrySizeDescriptor {
    wgpu::BlasTriangleGeometrySizeDescriptor {
        vertex_format: wgpu::VertexFormat::Float32x3,
        vertex_count: vertices,
        index_format: Some(wgpu::IndexFormat::Uint32),
        index_count: Some(indices),
        flags: if opaque { wgpu::AccelerationStructureGeometryFlags::OPAQUE } else { wgpu::AccelerationStructureGeometryFlags::NO_DUPLICATE_ANY_HIT_INVOCATION },
    }
}

fn say_full(p: &mut Pools, what: &str) {
    if !p.said_full {
        p.said_full = true;
        eprintln!("{}", format!("ray tracing: the {what} pool is full; further cutouts cast as solid"));
    }
}

impl Renderer {
    /// A bottom level for `sizes`: one built again every frame (a posed
    /// model's) built fast, the rest traced fast. Never `PreferUpdate`: wgpu
    /// 30 rebuilds all the same, and says so in the log at every build.
    fn rt_device_blas(&self, device: &wgpu::Device, sizes: &[wgpu::BlasTriangleGeometrySizeDescriptor], posed: bool) -> wgpu::Blas {
        let flags = as_flags(device, if posed { wgpu::AccelerationStructureFlags::PREFER_FAST_BUILD } else { wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE });
        device.create_blas(&wgpu::CreateBlasDescriptor { label: Some("ray tracing"), flags, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: sizes.to_vec() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ray that asks for a face turned to the light goes only where the
    /// shader's culling of faces is written, and its bit is no light's.
    #[test]
    fn metal_sends_no_ray_for_near_faces() {
        use wgpu::Backend::*;
        assert!(!culls_faces(Metal) && culls_faces(Vulkan) && culls_faces(Dx12));
        assert!(NO_FACES >= 1 << (crate::lit::MAX_LIGHTS + 1), "over the lights' bits and near_personal's");
        assert!(include_str!("sunrt.wgsl").contains(&format!("RT_NO_FACES: u32 = {NO_FACES:#x}u")));
    }

    /// Two eyes of one frame (`Renderer::set_eye`): the structure is brought
    /// up to it once, with the first, and each eye, its camera to one side,
    /// sees the sun's and a lamp's traced shadows where they fall, over a
    /// model and a group, by day and by night. The controls: the same two
    /// views as frames of their own take two updates and give the same
    /// pictures; the open floor is lit. Needs an adapter that traces rays;
    /// without one it says so and passes.
    #[test]
    fn the_structure_is_updated_once_for_two_eyes() {
        const SIZE: u32 = 128;
        const HALF: f32 = 20.0;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        if !supported(&adapter) {
            eprintln!("SKIP: {} does not trace rays", adapter.get_info().name);
            return;
        }
        set_wanted(true);
        let (device, queue) = pollster::block_on(adapter.request_device(&crate::packed::device_descriptor(&adapter))).unwrap();
        let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        r.set_dynamic_lighting(&device, true);
        r.set_sun_shadows(&device, true);
        r.set_ray_tracing(&device, true);
        r.set_light_shadows(&device, true);
        assert!(r.ray_tracing() && r.lamps_traced());
        // a level square facing up
        let square = |[x, y, z]: [f32; 3], h: f32| esf::Model {
            pos: vec![[x - h, y, z - h], [x - h, y, z + h], [x + h, y, z + h], [x + h, y, z - h]],
            uv: vec![[0.0; 2]; 4],
            normal: vec![[0.0, 1.0, 0.0]; 4],
            color: vec![[0.0, 0.0, 0.0, 1.0]; 4],
            batches: vec![esf::Batch {
                material: 0,
                layers: vec![esf::Layer { flags: 0, texture: 0, wrap: 1, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] }],
                indices: vec![0, 1, 2, 0, 2, 3],
                lod: None,
            }],
            ..Default::default()
        };
        let none = |_: i32| None;
        let floor = r.upload(&device, &queue, &square([0.0; 3], HALF), &[crate::IDENTITY], &none);
        let under_sun = r.upload(&device, &queue, &square([0.0, 3.0, 0.0], 1.0), &[crate::IDENTITY], &none);
        let under_lamp = square([-10.0, 2.0, -10.0], 0.9);
        let group = r.upload_group(&device, &queue, &[crate::GroupPart { model: &under_lamp, instances: &[crate::IDENTITY], statics: &[], moves: false, baked: false }], &none);
        let items = [Draw::Model(&floor), Draw::Model(&under_sun), Draw::Group(&group)];
        let lamp = crate::PointLight { at: glam::Vec3::new(-10.0, 4.0, -10.0), range: 16.0, color: glam::Vec3::Y, fixed: false, over_bake: false, key: 7 };
        let eye = glam::Vec3::new(0.0, HALF, 0.0);
        let proj = glam::camera::rh::proj::directx::perspective(90f32.to_radians(), 1.0, 0.3, 800.0);
        // the frame's view through a camera `side` to the right of its eye
        let view = |side: f32, sun_dir: glam::Vec3| {
            let at = eye + glam::Vec3::X * side;
            let v = glam::camera::rh::view::look_at_mat4(at, at - glam::Vec3::Y, glam::Vec3::NEG_Z);
            View { eye, camera: Some((proj, v)), sun: glam::Vec3::X, sun_dir: sun_dir.normalize(), ambient: glam::Vec3::splat(0.1), clear: glam::Vec3::ZERO, lights: Some(crate::Lights::new(&[lamp])), ..View::daylight(proj * v) }
        };
        let updates = |r: &Renderer| r.sun.as_ref().unwrap().rt.as_ref().unwrap().updates.get();
        const SIDES: [f32; 2] = [-2.0, 2.0];
        for (day, sun_dir) in [(true, glam::Vec3::new(1.0, -1.0, 0.0)), (false, glam::Vec3::new(1.0, 1.0, 0.0))] {
            let mut two = |eyes: [(u32, u32); 2]| {
                let before = updates(&r);
                let px = [0, 1].map(|k| {
                    r.set_eye(eyes[k].0, eyes[k].1, None);
                    crate::capture(&device, &queue, &mut r, SIZE, SIZE, &view(SIDES[k], sun_dir), &items, None)
                });
                r.set_eye(0, 1, None);
                (px, updates(&r) - before)
            };
            let (eyes, once) = two([(0, 2), (1, 2)]);
            let (frames, twice) = two([(0, 1), (0, 1)]);
            assert_eq!((once, twice), (1, 2), "one update for both eyes; the control, one a frame");
            assert!(eyes == frames, "each eye as a frame of its own (day {day})");
            for (px, side) in eyes.iter().zip(SIDES) {
                let at = |x: f32, z: f32, c: usize| {
                    let p = |v: f32| ((v / HALF * 0.5 + 0.5) * SIZE as f32) as usize;
                    px[(p(z) * SIZE as usize + p(x - side)) * 4 + c] as f32 / 255.0
                };
                // by brightness: a shadow keeps the lit floor's hue (`SUN_TAKEN`), here a red sun's
                let shade = 0.299 * at(3.0, 0.0, 0) + 0.587 * at(3.0, 0.0, 1) + 0.114 * at(3.0, 0.0, 2);
                assert!((shade - 0.1).abs() < 0.01, "the sun's shadow from {side}: {shade}");
                assert_eq!(at(8.0, 8.0, 0) > 0.7, day, "the open floor from {side}: {}", at(8.0, 8.0, 0));
                assert!((at(-9.0, -9.0, 1) - 0.1).abs() < 0.01, "the lamp's shadow from {side}: {}", at(-9.0, -9.0, 1));
                assert!(at(-10.0, -6.0, 1) > 0.3, "the floor by the lamp from {side}: {}", at(-10.0, -6.0, 1));
            }
        }
    }

    /// A place's own Torches Only knobs (`Gi::torches`) change Torches Only's
    /// lamps, exposure ceiling and key and nothing else, the knobs alone
    /// (`same_but_knobs`: nothing remade); Painted Fill and the shot tool's
    /// neither are left as they are. `Torches::toward` goes all the way at 1
    /// and holds the ends.
    #[test]
    fn a_places_own_torches_change_only_torches_onlys_knobs() {
        let own = Torches { points: 2.0, reach: 2.0, indoor: 3.0, key: 0.035 };
        let t = Gi::with(GiMode::Bounce).dark(Dark::Torches);
        assert_eq!(t.torches_knobs(), Some(TORCHES), "Torches Only's own everywhere");
        let k = t.torches(own);
        assert_eq!(k.torches_knobs(), Some(own));
        assert_eq!((k.light.fill, k.light.sky, k.light.sun, k.light.exposure, k.mode, k.dark), (t.light.fill, t.light.sky, t.light.sun, t.light.exposure, t.mode, t.dark));
        assert!(k.same_but_knobs(&t) && k != t, "knobs only");
        let f = Gi::with(GiMode::Bounce).dark(Dark::Fill);
        assert_eq!(f.torches(own), f, "Painted Fill untouched");
        assert_eq!(f.torches_knobs(), None);
        let none = Gi::with(GiMode::Bounce);
        assert_eq!(none.torches(own), none, "neither untouched");
        assert_eq!(TORCHES.toward(own, 0.0), TORCHES);
        assert_eq!(TORCHES.toward(own, 1.0), own);
        assert_eq!(TORCHES.toward(own, 7.0), own, "held at the end");
        let half = TORCHES.toward(own, 0.5);
        assert!((half.points - 2.5).abs() < 1e-6 && (half.reach - 2.25).abs() < 1e-6 && (half.indoor - 3.5).abs() < 1e-6 && (half.key - 0.0425).abs() < 1e-6, "{half:?}");
    }

    /// Spans given back are taken again, merged with their neighbours, and
    /// the pool's end comes back when its last span goes.
    #[test]
    fn spans_are_given_back() {
        let mut s = Spans::new(100);
        let (a, b, c) = (s.take(10).unwrap(), s.take(20).unwrap(), s.take(30).unwrap());
        assert_eq!((a, b, c), (0, 10, 30));
        assert_eq!(s.take(41), None, "the control: past the pool's end");
        s.give(b, 20);
        assert_eq!(s.take(15), Some(10), "first fit, in the hole");
        s.give(10, 15);
        s.give(a, 10);
        assert_eq!(s.free, vec![(0, 30)], "merged");
        s.give(c, 30);
        assert_eq!((s.end, s.free.len()), (0, 0), "all back");
    }

    /// A texture's mask keeps its alpha at 4 bits, by 64 × 64; one no texel
    /// of which is under full alpha has none.
    #[test]
    fn a_mask_keeps_the_alpha() {
        let (w, h) = (128u32, 128u32);
        let mut rgba = vec![255u8; (w * h * 4) as usize];
        // the left half clear
        for y in 0..h {
            for x in 0..w / 2 {
                rgba[((y * w + x) * 4 + 3) as usize] = 0;
            }
        }
        let img = esf::Image { width: w, height: h, rgba: rgba.clone(), alpha: true };
        let m = mask_of(&img).expect("a mask");
        let at = |x: usize, y: usize| {
            let k = y * MASK + x;
            m[k / 8] >> ((k % 8) * 4) & 15
        };
        assert_eq!((at(0, 0), at(31, 40), at(32, 40), at(63, 63)), (0, 0, 15, 15));
        let solid = esf::Image { width: w, height: h, rgba: vec![255u8; (w * h * 4) as usize], alpha: false };
        assert!(mask_of(&solid).is_none(), "no mask for a solid texture");
    }

    /// Freeport at 18:30 (the frame's own values: the sun under the
    /// horizon and still pink, a red-pink haze, a cool ambient): the sky's
    /// light overhead and at the horizon in the ambient's hue, not magenta,
    /// and a white balance of none, the set sun counting for nothing. At
    /// 15:00 (the sun 45 degrees up) all are as before.
    #[test]
    fn a_dusk_sky_is_the_ambients_and_a_set_sun_balances_nothing() {
        use glam::Vec3;
        let look = Gi::with(GiMode::Bounce).light;
        let lin = |c: Vec3| Vec3::new(c.x.powf(2.2), c.y.powf(2.2), c.z.powf(2.2));
        let mut v = View::daylight(glam::Mat4::IDENTITY);
        v.ambient = Vec3::new(0.294, 0.294, 0.392);
        v.sun = Vec3::new(0.833, 0.451, 0.578);
        v.sun_dir = Vec3::new(0.991, 0.131, 0.0);
        v.clear = Vec3::new(0.769, 0.392, 0.396);
        v.fog = Some((250.0, 800.0, v.clear));
        let (zenith, horizon, wb) = daylight(&v, &look);
        let a = lin(v.ambient);
        assert!((zenith / zenith.length() - a / a.length()).length() < 1e-4, "overhead the ambient's hue: {zenith} vs {a}");
        assert!((horizon / horizon.length() - a / a.length()).length() < 1e-4, "at the horizon too: {horizon} vs {a}");
        assert!((wb - Vec3::ONE).length() < 1e-4, "no white balance from a set sun: {wb}");
        // by day, the same as the half-saturated clear colour and the sun's
        // balance it was
        v.ambient = Vec3::splat(0.39);
        v.sun = Vec3::new(1.0, 0.98, 0.78);
        v.sun_dir = Vec3::new(0.707, -0.707, 0.0);
        v.clear = Vec3::new(0.92, 0.85, 0.54);
        v.fog = Some((250.0, 800.0, v.clear));
        let (zenith, _, wb) = daylight(&v, &look);
        let lum = Vec3::new(0.2126, 0.7152, 0.0722);
        let c = lin(v.clear);
        let want = lin(v.ambient) * Vec3::ONE.lerp(c / c.dot(lum), 0.5);
        assert!((zenith - want).length() < 1e-5, "15:00 overhead as before: {zenith} vs {want}");
        let day = lin(v.sun) + want * look.sky;
        let k = look.balance * ((lin(v.sun).dot(lum) - 0.1) / 0.4).clamp(0.0, 1.0);
        let mut old = Vec3::ONE / Vec3::ONE.lerp(day / day.dot(lum), k);
        old /= old.dot(lum);
        assert!((wb - old).length() < 1e-5, "15:00 balance as before: {wb} vs {old}");
    }

    /// The receivers' module holds the traced sun term and enables ray
    /// queries first.
    #[test]
    fn the_receivers_trace_the_sun() {
        let s = receivers_wgsl().expect("lit.wgsl's sun line");
        assert!(s.starts_with("enable wgpu_ray_query;"));
        assert!(s.contains("rt_sun_min(i, n)") && s.contains("fn rt_sun_min") && s.contains("rayQueryInitialize"));
        assert!(!s.contains("min(i.base.w, sun_shadow(i, n))"), "the plain line gone");
        assert!(!s.contains("textureSampleCompareLevel(sun_map"), "no map");
    }

    /// And its point terms take a lamp's ray (Light Shadows traced, as the
    /// uniform says), the plant's too; no light's map is read; and the top
    /// level is group 0's (`frame_entries`), not group 3's.
    #[test]
    fn the_receivers_trace_the_lamps_through_group_0() {
        let s = receivers_wgsl().expect("lit.wgsl's lines");
        assert_eq!(s.matches("rt_lamp(j, i, n)").count(), 1, "the point term");
        assert_eq!(s.matches("rt_lamp(j, i, vec3<f32>(0.0, 1.0, 0.0))").count(), 1, "the plant's");
        assert!(!s.contains("light_shadow(j,"), "no map's term");
        assert!(s.contains("@group(0) @binding(1) var sun_tlas") && !s.contains("@group(3) @binding(1)"));
        let g3: Vec<u32> = group3_entries().iter().map(|e| e.binding).collect();
        assert!(!g3.contains(&1), "group 3 without the top level: {g3:?}");
        assert_eq!(frame_entries().iter().map(|e| e.binding).collect::<Vec<_>>(), [0, 1]);
    }
}
