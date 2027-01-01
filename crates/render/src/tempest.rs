//! Advanced Weather (the options' Extended > Graphics > Effects; the client's
//! own, off by default): a storm drawn on the world it falls on and in the
//! air between, in place of the flat fog and the sprites. From the frame's
//! own depth (tempest.wgsl):
//!
//! - the ground (`Tempest::ground`, over the opaque half of a frame, before
//!   the water and the blended layers): rain-soaked, with puddles that ring
//!   under the drops, take the lamps' and the sun's glints and mirror the
//!   scene; or snow or sand lying on what faces the sky;
//! - the air (`Tempest::air`, after the particles): the storm's fog marched
//!   through as a volume at a small size, lit by the sun through its
//!   shadows, by the lamps and by the lightning, the clouds over it, and
//!   then the drops, flakes and grains themselves, made in the vertex
//!   program from their numbers.
//!
//! Its light follows the options' own: with Sun Shadows on, the shafts are
//! cut by its maps (tempestmap.wgsl); with Ray Tracing on, by rays, which
//! the puddles' reflections and the lamps' glints take too (tempestrt.wgsl);
//! with neither, plain (tempestplain.wgsl), which every GPU draws (WebGL2's
//! too).
//!
//! Nothing falls or lies under a roof: `set_shelter` gives the height of the
//! highest thing over each cell of ground round the player.
//!
//! Off, or with no weather, there is no pass at all and the frame is the
//! same to the byte.

use crate::{View, lit, sunshadow};
use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3, Vec3};
use std::cell::{Cell, RefCell};

/// The shelter map's cells a side, and a cell's size in the world's units.
pub const SHELTER_CELLS: usize = 96;
pub const SHELTER_CELL: f32 = 1.5;
/// A cell not looked at yet.
pub const SHELTER_UNKNOWN: f32 = -1e9;

/// The most joints a bolt has.
pub const BOLT_JOINTS: usize = 40;

/// The noise repeats at this many units (tempest.wgsl's); its drift at twice
/// that, which every share of the drift the shader takes keeps whole.
const REPEAT: f64 = 1024.0;
/// The clock's seconds before it comes round, whole turns of all that go by
/// it: the rings' (1.3 a second, and 1.2 times that, repeating every 1,024)
/// and the flakes' (`whole_turns`).
const CLOCK: f64 = 5120.0 / 1.3;
/// The air's noise, out of a texture (`grain`): at this many.
const AIR_REPEAT: f64 = 32768.0;
/// That texture's cells a side.
const GRAIN: usize = 256;
/// The rings' texture's texels a side (tempest.wgsl's `RING_CELLS` cells).
const RINGS: u32 = 256;
/// A shelter cell that is a liquid's surface: its height and this.
pub const LIQUID: f32 = 10_000.0;
/// Bodies past this are drawn too small to be told from the ground
/// (`Tempest::mask`).
const MOVERS_REACH: f32 = 160.0;
/// How far past the storm's fog they are marked still: their boxes are not
/// kept to the last of a moving limb.
const MOVERS_SPARE: f32 = 8.0;

/// How much of a lamp's glow in a storm's air a light of the moment has (a
/// spell's, `PointLight::fixed` false). As a lamp's, a ball of white 10 across
/// stood round every cast, over the spell's own glow, and hid the caster (Live
/// petition 8113).
const SPELL_HALO: f32 = 0.08;
/// How bright the lights of the moment get on lying snow, all together (of
/// full; tempest.wgsl's `lamps_at`): a faint one's light is all but whole and
/// one right over the ground is held to under half of itself. Snow gives back
/// three times the light the ground under it does, so with all of it a fight's
/// casts made the field round them one flat white (Live petition 8131).
const SPELL_ON_SNOW: f32 = 0.6;
/// Frames the passes' textures are kept with no storm (a camera dipping
/// under the sea and out).
const KEEP: u32 = 240;

/// How many times as far as its light a lamp's glint on wet ground carries
/// (tempest.wgsl's `reach`).
const GLINT: f32 = 1.8;

/// The box round the eye the drops are kept in.
const BOX: [f32; 3] = [44.0, 26.0, 44.0];

/// The format of `Targets::even`.
const EVEN: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// The most drops, flakes and grains, and Ultra's.
const DROPS: [[u32; 3]; 2] = [[14_000, 9_000, 7_000], [34_000, 22_000, 15_000]];

/// The most waterspouts drawn at once, and the corners of each one's strip.
pub const SPOUTS: usize = 3;
const SPOUT_CORNERS: u32 = 2 * (24 + 1);

/// A waterspout: a funnel out of the clouds, down to open water.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spout {
    /// its foot, on the water
    pub at: Vec3,
    /// how far down it has come, 0 to 1
    pub down: f32,
    /// how much of it there is to see, 0 to 1
    pub thick: f32,
    /// how far aside its top stands, x and z
    pub lean: [f32; 2],
    /// its age in seconds, which it turns by
    pub age: f32,
    /// how wide it is, about 1
    pub size: f32,
}

impl Spout {
    fn drawn(&self) -> bool {
        self.at.is_finite() && [self.down, self.thick, self.lean[0], self.lean[1], self.age, self.size].iter().all(|v| v.is_finite()) && self.down > 0.0 && self.thick > 0.0
    }
}

/// A frame's storm, as the game has it.
#[derive(Clone, Debug, PartialEq)]
pub struct Storm {
    /// how hard it falls, 0 to 1 each
    pub rain: f32,
    pub snow: f32,
    pub sand: f32,
    pub whiteout: f32,
    /// the ground: how wet, how full its hollows, how much snow and sand lies
    pub wet: f32,
    pub pools: f32,
    pub snow_lying: f32,
    pub sand_lying: f32,
    /// the mist low over wet ground
    pub mist: f32,
    /// how much of the sky the clouds take
    pub clouds: f32,
    /// units a second, x and z, its gusts in it
    pub wind: [f32; 2],
    /// the player's place, round which the shelter map is made, and whether a
    /// roof is over it (0 to 1)
    pub at: Vec3,
    pub roof: f32,
    pub rainbow: f32,
    /// the sea's height, past the shelter map (far under all with none)
    pub sea: f32,
    /// how open the sky is past the shelter map, 0 in a roofed city
    pub beyond: f32,
    /// the lightning now (0 none), where it struck, and its joints in the
    /// world, each with its width in pixels of a 1,080-line frame (negative
    /// where a branch starts)
    pub flash: f32,
    pub bolt_at: Vec3,
    pub bolt: Vec<(Vec3, f32)>,
    /// the waterspouts, farthest first
    pub spouts: Vec<Spout>,
    /// more steps, more drops, longer rays
    pub ultra: bool,
}

impl Default for Storm {
    fn default() -> Self {
        Storm {
            rain: 0.0,
            snow: 0.0,
            sand: 0.0,
            whiteout: 0.0,
            wet: 0.0,
            pools: 0.0,
            snow_lying: 0.0,
            sand_lying: 0.0,
            mist: 0.0,
            clouds: 0.0,
            wind: [0.0; 2],
            at: Vec3::ZERO,
            roof: 0.0,
            rainbow: 0.0,
            sea: -1e9,
            beyond: 1.0,
            flash: 0.0,
            bolt_at: Vec3::ZERO,
            bolt: Vec::new(),
            spouts: Vec::new(),
            ultra: false,
        }
    }
}

impl Storm {
    /// Whether anything of it is drawn.
    pub fn any(&self) -> bool {
        self.on_ground() || self.falling() || self.mist > 0.0 || self.clouds > 0.0 || self.rainbow > 0.0 || self.flash > 0.0
    }

    fn on_ground(&self) -> bool {
        self.wet > 0.0 || self.snow_lying > 0.0 || self.sand_lying > 0.0
    }

    fn falling(&self) -> bool {
        self.rain > 0.0 || self.snow > 0.0 || self.sand > 0.0 || self.whiteout > 0.0
    }

    /// Every number finite and in its bounds.
    fn bounded(mut self) -> Self {
        let unit = |v: &mut f32| *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        for v in [
            &mut self.rain, &mut self.snow, &mut self.sand, &mut self.whiteout, &mut self.wet, &mut self.pools, &mut self.snow_lying, &mut self.sand_lying, &mut self.mist, &mut self.clouds, &mut self.roof,
            &mut self.rainbow, &mut self.flash,
        ] {
            unit(v);
        }
        for w in &mut self.wind {
            *w = if w.is_finite() { w.clamp(-60.0, 60.0) } else { 0.0 };
        }
        self.bolt.truncate(BOLT_JOINTS);
        self.spouts.retain(Spout::drawn);
        self.spouts.truncate(SPOUTS);
        self
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    inverse: [[f32; 4]; 4],
    view_proj: [[f32; 4]; 4],
    size: [f32; 4],
    eye: [f32; 4],
    air_eye: [f32; 4],
    fog: [f32; 4],
    fog_color: [f32; 4],
    weather: [f32; 4],
    ground: [f32; 4],
    wind: [f32; 4],
    sun_dir: [f32; 4],
    sun: [f32; 4],
    ambient: [f32; 4],
    clear: [f32; 4],
    shelter: [f32; 4],
    middle: [f32; 4],
    past: [f32; 4],
    bolt_at: [f32; 4],
    box_: [f32; 4],
    vel: [[f32; 4]; 3],
    drift: [[f32; 4]; 12],
    lamps: [[f32; 4]; lit::MAX_LIGHTS * 2],
    bolt: [[f32; 4]; BOLT_JOINTS],
    bolt_wide: [[f32; 4]; BOLT_JOINTS / 4],
    spouts: [[f32; 4]; SPOUTS * 3],
}

/// Which light the storm's is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Light {
    Plain,
    Maps,
    Rays,
}

/// The module's text for `light`.
fn source(light: Light) -> String {
    let base = crate::lf(include_str!("tempest.wgsl"));
    match light {
        Light::Plain => format!("{base}\n{}", crate::lf(include_str!("tempestplain.wgsl"))),
        Light::Maps => format!("{base}\n{}", crate::lf(include_str!("tempestmap.wgsl"))),
        Light::Rays => crate::rt::enabled(&format!("{base}\n{}", crate::lf(include_str!("tempestrt.wgsl")))),
    }
}

/// How far the drops and the noise have gone: kept from frame to frame, so a
/// turn of the wind bends their way and moves none of them.
#[derive(Clone, Copy, Debug, Default)]
struct Gone {
    last: Option<f64>,
    drops: [DVec3; 12],
    noise: [f64; 2],
}

/// A kind's velocity (`k` 0 rain, 1 snow, 2 sand) in `wind`.
fn velocity(k: usize, wind: [f32; 2]) -> Vec3 {
    match k {
        0 => Vec3::new(wind[0] * 0.9, -21.0, wind[1] * 0.9),
        1 => Vec3::new(wind[0] * 0.75, -1.7, wind[1] * 0.75),
        _ => Vec3::new(wind[0] * 2.4, -0.8, wind[1] * 2.4),
    }
}

impl Gone {
    fn step(&mut self, now: f64, wind: [f32; 2]) {
        // the first frame as if the storm had blown since the clock began
        let dt = self.last.map_or(now, |t| now - t);
        self.last = Some(now);
        // a clock gone back, or away for a while: nothing to catch up on
        let dt = if self.noise == [0.0; 2] { dt.clamp(0.0, 600.0) } else { dt.clamp(0.0, 0.25) };
        for (i, d) in self.drops.iter_mut().enumerate() {
            let pace = 0.85 + 0.1 * (i % 4) as f64;
            *d += velocity(i / 4, wind).as_dvec3() * (dt * pace);
            let b = DVec3::new(BOX[0] as f64, BOX[1] as f64, BOX[2] as f64);
            *d = DVec3::new(d.x.rem_euclid(b.x), d.y.rem_euclid(b.y), d.z.rem_euclid(b.z));
        }
        for (n, w) in self.noise.iter_mut().zip(wind) {
            *n = (*n - w as f64 * 0.8 * dt).rem_euclid(AIR_REPEAT * 2.0);
        }
    }
}

/// The settings, and the GPU's half once there is a storm to draw.
pub struct Tempest {
    format: wgpu::TextureFormat,
    /// what it is drawn with is there to be made in a moment
    /// (`Renderer::programs_ready`)
    pub programs: bool,
    storm: Option<Storm>,
    shelter: Vec<f32>,
    /// the cells that differ from the GPU's: from and to, x and z
    shelter_new: Cell<Option<[usize; 4]>>,
    /// a map was given since this was made (a new device's begins with none)
    sheltered: bool,
    /// frames since the last storm
    idle: u32,
    gone: RefCell<Gone>,
    gpu: Option<Gpu>,
    mask: Option<wgpu::RenderPipeline>,
    /// `prepare` readied this frame; and what `ground` left for `air`
    armed: Cell<bool>,
    frame: Cell<Option<Light>>,
}

struct Passes {
    ground: wgpu::RenderPipeline,
    air: wgpu::RenderPipeline,
}

struct Gpu {
    device: wgpu::Device,
    /// the drops' rings on the ground, drawn once a frame it rains
    rings: wgpu::RenderPipeline,
    rings_view: wgpu::TextureView,
    layout: wgpu::BindGroupLayout,
    /// with no sun drawn: made with the rest, as the sun goes down in the
    /// middle of a storm
    plain: Passes,
    maps: Option<(wgpu::BindGroupLayout, Passes)>,
    rays: Option<(wgpu::BindGroupLayout, Passes)>,
    lay: wgpu::RenderPipeline,
    spout: wgpu::RenderPipeline,
    drops: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    drops_bg: wgpu::BindGroup,
    shelter: wgpu::Texture,
    shelter_view: wgpu::TextureView,
    nearest: wgpu::Sampler,
    smooth: wgpu::Sampler,
    again: wgpu::Sampler,
    grain: wgpu::TextureView,
    air_format: wgpu::TextureFormat,
    targets: Option<Targets>,
}

struct Targets {
    size: (u32, u32),
    small: (u32, u32),
    depth: wgpu::TextureView,
    /// the opaque half of the frame, drawn here in place of the frame
    /// itself (`Tempest::stage`), which `ground` then draws from it; its alpha
    /// 1, and 0 where a body is (`Tempest::mask`)
    scene: wgpu::TextureView,
    air: wgpu::TextureView,
    /// where what the air stands before is even (fs_air_even), but on GL
    even: Option<wgpu::TextureView>,
    /// reading the scene, and a texel in place of the air it draws
    reads: wgpu::BindGroup,
    /// reading the air
    reads_air: wgpu::BindGroup,
}

impl Tempest {
    pub(crate) fn new(format: wgpu::TextureFormat) -> Self {
        Tempest { format, programs: false, storm: None, shelter: vec![SHELTER_UNKNOWN; SHELTER_CELLS * SHELTER_CELLS], shelter_new: Cell::new(Some(ALL_CELLS)), sheltered: false, idle: 0, gone: Default::default(), gpu: None, mask: None, armed: Cell::new(false), frame: Cell::new(None) }
    }

    /// The storm from this frame on; `None` (the option off, or no weather)
    /// lets the passes' textures go.
    pub fn set(&mut self, storm: Option<Storm>) {
        self.storm = storm.map(Storm::bounded).filter(Storm::any);
        if self.storm.is_none() {
            self.armed.set(false);
            self.frame.set(None);
            self.idle = self.idle.saturating_add(1);
            if self.idle >= KEEP
                && let Some(g) = &mut self.gpu
            {
                g.targets = None;
            }
        } else {
            self.idle = 0;
        }
    }

    /// Whether there is a storm to draw.
    pub(crate) fn wanted(&self) -> bool {
        self.storm.is_some()
    }

    /// Whether a pipeline it needs, under this sun, is still to make.
    pub(crate) fn unmade(&self, sun: Option<&sunshadow::Sun>) -> bool {
        let Some(g) = &self.gpu else { return true };
        self.mask.is_none() || sun.is_some_and(|s| if s.rt.is_some() { g.rays.is_none() } else { g.maps.is_none() })
    }

    /// The device refused one of its shaders: nothing made, nothing drawn.
    pub(crate) fn refuse(&mut self) {
        (self.gpu, self.mask, self.storm) = (None, None, None);
        self.armed.set(false);
        self.frame.set(None);
    }

    /// Whether it has had no shelter map yet: give it all of it.
    pub fn unsheltered(&self) -> bool {
        !self.sheltered
    }

    pub fn storm(&self) -> Option<&Storm> {
        self.storm.as_ref()
    }

    /// The shelter map: `SHELTER_CELLS` a side, cell (x, z) of the world (its
    /// place over `SHELTER_CELL`, rounded down) at (x, z) modulo that, each
    /// the height of the highest thing there.
    pub fn set_shelter(&mut self, cells: &[f32]) {
        if cells.len() == self.shelter.len() {
            let new = [changed(&self.shelter, cells), self.shelter_new.get()].into_iter().flatten();
            self.shelter_new.set(new.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].max(b[3])]));
            self.shelter.copy_from_slice(cells);
            self.sheltered = true;
        }
    }

    /// How much of a lamp's glow the storm's air shows: as open as the sky is
    /// over it, little of a spell's (`SPELL_HALO`) and none of the personal
    /// light's. That one has no lamp in the
    /// world: the game hangs it over the player's head by night and in heavy
    /// rain, so that the ground there is seen, and glowing in the air it stood
    /// an orange ball in the middle of the view, whichever way that turned. The
    /// ground and the drops take its light as they do a lamp's.
    fn halo(&self, l: &lit::PointLight, at: Vec3) -> f32 {
        let share = match l.key {
            lit::PERSONAL_KEY => return 0.0,
            _ if l.fixed => 1.0,
            _ => SPELL_HALO,
        };
        share * self.open_over(l.at, at)
    }

    /// How open the sky is over a place, by its cell (1 where not known, or
    /// past the map round `at`).
    fn open_over(&self, p: Vec3, at: Vec3) -> f32 {
        let reach = (SHELTER_CELLS as f32 * 0.5 - 2.0) * SHELTER_CELL;
        if (p.x - at.x).abs().max((p.z - at.z).abs()) > reach {
            return self.storm.as_ref().map_or(1.0, |s| s.beyond);
        }
        let n = SHELTER_CELLS as i64;
        let cell = |v: f32| ((v / SHELTER_CELL).floor() as i64).rem_euclid(n) as usize;
        let h = self.shelter[cell(p.z) * SHELTER_CELLS + cell(p.x)];
        if h == SHELTER_UNKNOWN || h > LIQUID * 0.5 { 1.0 } else { ((p.y - h + 3.0) / 1.5).clamp(0.0, 1.0) }
    }

    /// How much of the zones' flat decals the snow or sand lying hides, and of
    /// the plants it dusts; below 0 where it is more sand than snow.
    pub(crate) fn decals_under(&self) -> f32 {
        self.storm.as_ref().filter(|_| self.armed.get()).map_or(0.0, |s| s.snow_lying.max(s.sand_lying * 0.7).powf(0.5) * (1.0 - s.roof) * if s.sand_lying > s.snow_lying { -1.0 } else { 1.0 })
    }

    /// How much of the ground about is white with snow, 0 to 1: what Glow's
    /// Full goes over to Halo by (`finish::Finish::white`). The shader's
    /// `fs_ground` begins to cover level ground at 0.17 lying and has covered it
    /// by about a half; the air of a whiteout is as white. Under a roof too:
    /// from an eave or a doorway the field is all there is to see.
    pub(crate) fn white(&self) -> f32 {
        self.storm.as_ref().filter(|_| self.armed.get()).map_or(0.0, |s| {
            let t = ((s.snow_lying - 0.1) / 0.4).clamp(0.0, 1.0);
            (t * t * (3.0 - 2.0 * t)).max(s.whiteout).clamp(0.0, 1.0)
        })
    }

    /// Whether the storm lies on the ground and mirrors it, so the traced
    /// world is wanted with no sun up too (`sunshadow::Sun::draw`).
    pub(crate) fn wants_rays(&self) -> bool {
        self.storm.as_ref().is_some_and(|s| s.wet > 0.0)
    }

    /// Whether the air is drawn after the particles this frame, so the name
    /// plates wait for it as they wait for Edge Smoothing's passes.
    pub fn over_plates(&self) -> bool {
        self.frame.get().is_some()
    }

    /// Readies the passes for the next `draw`, into the frame `f` whose scene
    /// is drawn into `scene`.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, f: &crate::scale::Targets, scene: &wgpu::TextureView) {
        self.armed.set(false);
        self.frame.set(None);
        if self.storm.is_none() {
            return;
        }
        let size = (f.size.0.max(1), f.size.1.max(1));
        let texture = scene.texture();
        if (texture.width(), texture.height()) != size {
            return;
        }
        let format = self.format;
        let g = self.gpu.get_or_insert_with(|| {
            self.shelter_new.set(Some(ALL_CELLS));
            Gpu::new(device, queue, format)
        });
        let small = small(size, self.storm.as_ref().is_some_and(|s| s.ultra));
        if !g.targets.as_ref().is_some_and(|t| t.size == size && t.small == small && t.depth == f.depth) {
            g.targets = None;
            g.targets = Some(Targets::new(device, g, format, &f.depth, size, small));
        }
        self.armed.set(true);
    }

    /// Makes the passes ahead of a storm (the option on, none here yet), so
    /// its first frame does not wait for them.
    fn warm(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let format = self.format;
        if self.gpu.is_none() {
            self.gpu = Some(Gpu::new(device, queue, format));
            self.shelter_new.set(Some(ALL_CELLS));
        }
    }

    /// Makes what a storm lit by `sun` is drawn with, where it is new.
    fn make_light(&mut self, device: &wgpu::Device, sun: Option<&sunshadow::Sun>) {
        let format = self.format;
        let (Some(g), Some(s)) = (self.gpu.as_mut(), sun) else { return };
        if s.rt.is_some() {
            if g.rays.is_none() {
                g.rays = Some(g.lit_passes(device, format, Light::Rays));
            }
        } else if g.maps.is_none() {
            g.maps = Some(g.lit_passes(device, format, Light::Maps));
        }
    }

    /// All it is drawn with under `sun`, what of it is still to make.
    pub(crate) fn make(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, layouts: [&wgpu::BindGroupLayout; 3], sun: Option<&sunshadow::Sun>) {
        self.warm(device, queue);
        self.make_mask(device, layouts);
        self.make_light(device, sun);
    }

    /// Makes the pipeline that draws the bodies' mask, over a model's `layouts`
    /// (the frame's, a layer's, the palette's).
    fn make_mask(&mut self, device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 3]) {
        if self.mask.is_none() && self.gpu.is_some() {
            self.mask = Some(mask_pipeline(device, layouts, self.format));
        }
    }

    /// Where the opaque half of a frame seen through `rel` is drawn, once `take`
    /// was true: the storm's own texture, which `ground` draws the frame from,
    /// so there is no copy to make. `None` with nothing on the ground: the
    /// frame itself.
    pub(crate) fn stage(&self, rel: DMat4) -> Option<&wgpu::TextureView> {
        self.storm.as_ref().filter(|s| s.on_ground() && rel.inverse().is_finite())?;
        Some(&self.gpu.as_ref()?.targets.as_ref()?.scene)
    }

    /// What marks the bodies (`Renderer::draw` draws them by it on the `stage`,
    /// where there is one): what the ground's pass takes for no ground.
    pub(crate) fn mask(&self) -> Option<&wgpu::RenderPipeline> {
        self.mask.as_ref()
    }

    /// Whether this `draw` runs the ground's pass over `depth`; takes the
    /// readiness, as `ao::Ao::take`.
    pub(crate) fn take(&self, depth: &wgpu::TextureView) -> bool {
        self.armed.replace(false) && self.gpu.as_ref().and_then(|g| g.targets.as_ref()).is_some_and(|t| t.depth == *depth)
    }

    /// The ground's pass, after the opaque half of the frame; and the frame's
    /// uniform, which `air` reads too. `sun` is what casts this frame.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn ground(&self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, rel: DMat4, view: &View, sun: Option<&sunshadow::Sun>, time: f64) {
        let (Some(g), Some(s)) = (&self.gpu, &self.storm) else { return };
        let Some(t) = &g.targets else { return };
        let inverse = rel.inverse();
        if !inverse.is_finite() {
            return;
        }
        let light = match sun {
            Some(x) if x.rt.is_some() && g.rays.is_some() => Light::Rays,
            Some(x) if x.rt.is_none() && g.maps.is_some() => Light::Maps,
            _ => Light::Plain,
        };
        if let Some(new) = self.shelter_new.take() {
            let [x, x_end, z, z_end] = texels_of(new);
            let (wide, high) = ((x_end - x + 1) as u32, (z_end - z + 1) as u32);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { origin: wgpu::Origin3d { x: x as u32, y: z as u32, z: 0 }, ..g.shelter.as_image_copy() },
                bytemuck::cast_slice(&fours(&self.shelter, [x, x_end, z, z_end])),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(wide * 16), rows_per_image: Some(high) },
                wgpu::Extent3d { width: wide, height: high, depth_or_array_layers: 1 },
            );
        }
        self.gone.borrow_mut().step(time, s.wind);
        let u = self.uniforms(s, t, rel, inverse, view, time, light == Light::Rays);
        queue.write_buffer(&g.uniforms, 0, bytemuck::bytes_of(&u));
        self.frame.set(Some(light));
        if !s.on_ground() {
            return;
        }
        if s.wet > 0.0 && s.rain > 0.0 {
            let mut pass = color_pass(encoder, &g.rings_view, wgpu::LoadOp::Clear(wgpu::Color::BLACK), None);
            pass.set_pipeline(&g.rings);
            pass.set_bind_group(0, &g.drops_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        // (every pixel of it is drawn)
        g.lit_pass(encoder, &[(target, wgpu::LoadOp::Clear(wgpu::Color::BLACK))], light, sun, &t.reads, true);
    }

    /// The air's passes, over the frame `ground` was
    /// called for; nothing if it was not.
    pub(crate) fn air(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView, sun: Option<&sunshadow::Sun>) {
        let Some(light) = self.frame.get() else { return };
        let (Some(g), Some(s)) = (&self.gpu, &self.storm) else { return };
        let Some(t) = g.targets.as_ref().filter(|t| t.depth == *depth) else { return };
        // (every pixel of both is drawn)
        let clear = wgpu::LoadOp::Clear(wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
        let targets: Vec<_> = std::iter::once(&t.air).chain(&t.even).map(|v| (v, clear)).collect();
        g.lit_pass(encoder, &targets, light, sun, &t.reads, false);
        {
            let mut pass = color_pass(encoder, target, wgpu::LoadOp::Load, None);
            pass.set_pipeline(&g.lay);
            pass.set_bind_group(0, &t.reads_air, &[]);
            pass.draw(0..3, 0..1);
            if !s.spouts.is_empty() {
                pass.set_pipeline(&g.spout);
                pass.draw(0..SPOUT_CORNERS, 0..s.spouts.len() as u32);
            }
        }
    }

    /// What falls, after `air` and Edge Smoothing's pass (which takes a flake
    /// a pixel or two wide for a jagged edge, and makes a cross of it).
    pub(crate) fn drops(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, depth: &wgpu::TextureView) {
        let (Some(_), Some(g), Some(s)) = (self.frame.get(), &self.gpu, &self.storm) else { return };
        if g.targets.as_ref().is_none_or(|t| t.depth != *depth) {
            return;
        }
        if s.falling() {
            let mut pass = color_pass(encoder, target, wgpu::LoadOp::Load, Some(depth));
            pass.set_pipeline(&g.drops);
            pass.set_bind_group(0, &g.drops_bg, &[]);
            for (k, share) in [s.rain, s.snow.max(s.whiteout), s.sand].into_iter().enumerate() {
                let n = (DROPS[s.ultra as usize][k] as f32 * share.sqrt() * share.sqrt().max(0.25)) as u32;
                if share > 0.0 && n > 0 {
                    let first = (k as u32) << 20;
                    pass.draw(0..4, first..first + n);
                }
            }
        }
    }

    fn uniforms(&self, s: &Storm, t: &Targets, rel: DMat4, inverse: DMat4, view: &View, time: f64, all: bool) -> Uniforms {
        let gone = self.gone.borrow();
        let eye = view.eye.as_dvec3();
        let fog = match view.fog {
            Some((near, far, _)) => [near, far.max(near + 1e-3), 1.0, s.at.y],
            None => [0.0, 1.0, 0.0, s.at.y],
        };
        let fog_color = view.fog.map_or(view.clear, |f| f.2);
        let cell = SHELTER_CELL as f64;
        let n = SHELTER_CELLS as f64;
        let mut u = Uniforms {
            inverse: inverse.as_mat4().to_cols_array_2d(),
            view_proj: rel.as_mat4().to_cols_array_2d(),
            size: [t.size.0 as f32, t.size.1 as f32, t.small.0 as f32, t.small.1 as f32],
            eye: [eye.x.rem_euclid(REPEAT) as f32, view.eye.y, eye.z.rem_euclid(REPEAT) as f32, time.rem_euclid(CLOCK) as f32],
            air_eye: [eye.x.rem_euclid(AIR_REPEAT) as f32, inverse.z_axis.w as f32, eye.z.rem_euclid(AIR_REPEAT) as f32, inverse.w_axis.w as f32],
            fog,
            fog_color: fog_color.extend(view.storm_fog).to_array(),
            weather: [s.rain, s.snow, s.sand, s.whiteout],
            ground: [s.wet, s.pools, s.snow_lying, s.sand_lying],
            wind: [gone.noise[0] as f32, gone.noise[1] as f32, s.mist, s.clouds],
            sun_dir: view.sun_dir.normalize_or(Vec3::NEG_Y).extend(sunshadow::strength(view.sun_dir.normalize_or(Vec3::NEG_Y))).to_array(),
            sun: view.sun.extend(s.ultra as i32 as f32).to_array(),
            ambient: view.ambient.extend(0.0).to_array(),
            clear: view.clear.extend(s.roof).to_array(),
            shelter: [(eye.x / cell).rem_euclid(n) as f32, (eye.z / cell).rem_euclid(n) as f32, SHELTER_CELL, SHELTER_CELLS as f32],
            middle: [(s.at.x as f64 - eye.x) as f32, (s.at.z as f64 - eye.z) as f32, s.sea, s.rainbow],
            past: [s.beyond, RINGS as f32, 0.0, SPELL_ON_SNOW],
            bolt_at: (s.bolt_at.as_dvec3() - eye).as_vec3().extend(s.flash).to_array(),
            box_: [BOX[0], BOX[1], BOX[2], 0.034],
            vel: std::array::from_fn(|k| velocity(k, s.wind).extend(0.0).to_array()),
            drift: std::array::from_fn(|i| {
                let b = DVec3::new(BOX[0] as f64, BOX[1] as f64, BOX[2] as f64);
                // in shares of the box: gone by, less the eye's own place
                let p = (gone.drops[i] - eye) / b;
                [p.x.rem_euclid(1.0) as f32, p.y.rem_euclid(1.0) as f32, p.z.rem_euclid(1.0) as f32, 0.0]
            }),
            lamps: [[0.0; 4]; lit::MAX_LIGHTS * 2],
            bolt: [[0.0; 4]; BOLT_JOINTS],
            bolt_wide: [[0.0; 4]; BOLT_JOINTS / 4],
            spouts: [[0.0; 4]; SPOUTS * 3],
        };
        for (k, p) in s.spouts.iter().take(SPOUTS).enumerate() {
            u.spouts[k * 3] = (p.at.as_dvec3() - eye).as_vec3().extend(p.down).to_array();
            u.spouts[k * 3 + 1] = [p.lean[0], p.lean[1], p.thick, p.age];
            u.spouts[k * 3 + 2] = [p.size, 0.0, 0.0, 0.0];
        }
        let lamps = lit::listed(view.point, &view.lights.unwrap_or_default());
        // only those that reach what the frame shows, so no pixel asks after
        // the rest (traced, a puddle shows what is behind the eye too)
        let sides = sides(rel);
        let seen = lamps.as_slice().iter().filter(|l| all || reaches(&sides, l.at.as_dvec3() - eye, (l.range * GLINT) as f64));
        u.ambient[3] = seen.clone().count() as f32;
        // the lamps first, then the lights of the moment (a spell's), of which
        // snow takes less (`SPELL_ON_SNOW`)
        let lasts = |l: &&lit::PointLight| l.fixed || l.key == lit::PERSONAL_KEY;
        u.past[2] = seen.clone().filter(lasts).count() as f32;
        for (k, l) in seen.clone().filter(lasts).chain(seen.filter(|l| !lasts(l))).enumerate() {
            u.lamps[k * 2] = (l.at - view.eye).extend(l.range).to_array();
            u.lamps[k * 2 + 1] = l.color.extend(self.halo(l, s.at)).to_array();
        }
        if s.flash > 0.0 {
            let at = |p: Vec3| {
                let c = rel * (p.as_dvec3() - eye).extend(1.0);
                (c.w > 0.05).then(|| [((c.x / c.w * 0.5 + 0.5) * t.size.0 as f64) as f32, ((0.5 - c.y / c.w * 0.5) * t.size.1 as f64) as f32])
            };
            let pieces = s.bolt.windows(2).filter(|b| b[1].1 > 0.0).filter_map(|b| Some((at(b[0].0)?, at(b[1].0)?, b[1].1)));
            for (k, (a, b, w)) in pieces.take(BOLT_JOINTS).enumerate() {
                u.bolt[k] = [a[0], a[1], b[0], b[1]];
                u.bolt_wide[k / 4][k % 4] = w;
            }
        }
        u
    }
}

/// How far off a body is marked in `view`: no farther than a storm's fog ends,
/// where `fs_ground` leaves the frame as it is before it asks for the mark.
pub(crate) fn movers_reach(view: &View) -> f32 {
    match view.fog {
        // (a fog all the storm's goes by the distance: `fog_left_at`)
        Some((near, far, _)) if view.storm_fog >= 1.0 => MOVERS_REACH.min(far.max(near) + MOVERS_SPARE),
        _ => MOVERS_REACH,
    }
}

/// The frame's four sides, each the way in from it and how far in the eye is.
fn sides(rel: DMat4) -> [glam::DVec4; 4] {
    let [x, y, w] = [0, 1, 3].map(|r| rel.row(r));
    [w + x, w - x, w + y, w - y].map(|p| p / p.truncate().length().max(1e-9))
}

/// Whether a ball round `at` (less the eye) comes into the frame.
fn reaches(sides: &[glam::DVec4; 4], at: DVec3, ball: f64) -> bool {
    sides.iter().all(|p| p.dot(at.extend(1.0)) > -ball)
}

/// A pass into `target`, over `depth` read only where given.
fn color_pass<'a>(encoder: &'a mut wgpu::CommandEncoder, target: &wgpu::TextureView, load: wgpu::LoadOp<wgpu::Color>, depth: Option<&wgpu::TextureView>) -> wgpu::RenderPass<'a> {
    colors_pass(encoder, &[(target, load)], depth)
}

/// The same into more than one.
fn colors_pass<'a>(encoder: &'a mut wgpu::CommandEncoder, targets: &[(&wgpu::TextureView, wgpu::LoadOp<wgpu::Color>)], depth: Option<&wgpu::TextureView>) -> wgpu::RenderPass<'a> {
    let colors: Vec<_> = targets.iter().map(|&(view, load)| Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })).collect();
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("advanced weather"),
        color_attachments: &colors,
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// The small size: a quarter of the frame's for Ultra and a fifth for On, and
/// a sixth and an eighth past 1,440 lines. (A half and a third looked no
/// better: what is in the air is soft, and `fs_lay` keeps it to the edges of
/// what stands in it.)
fn small(size: (u32, u32), ultra: bool) -> (u32, u32) {
    let k = match (ultra, size.1 > 1440) {
        (true, false) => 4,
        (false, false) => 5,
        (true, true) => 6,
        (false, true) => 8,
    };
    (size.0.div_ceil(k), size.1.div_ceil(k))
}

impl Targets {
    fn new(device: &wgpu::Device, g: &Gpu, format: wgpu::TextureFormat, depth: &wgpu::TextureView, size: (u32, u32), small: (u32, u32)) -> Self {
        let texture = |label, (width, height): (u32, u32), format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let air = texture("advanced weather's air", small, g.air_format, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let scene = texture("advanced weather's scene", size, format, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        let even = (g.air_format != wgpu::TextureFormat::Rgba8Unorm).then(|| texture("advanced weather's even ground", small, EVEN, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
        let reads = |air: &wgpu::TextureView, even: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("advanced weather"),
                layout: &g.layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&scene) },
                    wgpu::BindGroupEntry { binding: 2, resource: g.uniforms.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&g.nearest) },
                    wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&g.smooth) },
                    wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&g.shelter_view) },
                    wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(air) },
                    wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&g.grain) },
                    wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::Sampler(&g.again) },
                    wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&g.rings_view) },
                    wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(even) },
                ],
            })
        };
        // the air's own pass draws into them: others in their place
        let (a, b) = (reads(&g.grain, &g.grain), reads(&air, even.as_ref().unwrap_or(&g.grain)));
        Targets { size, small, depth: depth.clone(), scene, air, even, reads: a, reads_air: b }
    }
}

fn texture_entry(binding: u32, visibility: wgpu::ShaderStages, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
        count: None,
    }
}

/// Group 1 with rays: the top level (1), the sun's uniform (3) and the
/// cutouts' tables (7 to 9), as `rt::layout_entries` numbers them, without
/// Traced Light's textures.
fn ray_entries() -> Vec<wgpu::BindGroupLayoutEntry> {
    crate::rt::layout_entries().into_iter().filter(|e| e.binding < 10).collect()
}

impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let (vf, fs) = (wgpu::ShaderStages::VERTEX_FRAGMENT, wgpu::ShaderStages::FRAGMENT);
        let sampler = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: fs, ty: wgpu::BindingType::Sampler(ty), count: None };
        let layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("advanced weather"),
            entries: &[
                texture_entry(0, fs, false),
                texture_entry(1, fs, true),
                crate::uniform_entry(2, vf),
                sampler(3, wgpu::SamplerBindingType::NonFiltering),
                sampler(4, wgpu::SamplerBindingType::Filtering),
                texture_entry(5, vf, false),
                texture_entry(6, fs, true),
                texture_entry(7, fs, true),
                sampler(8, wgpu::SamplerBindingType::Filtering),
                texture_entry(9, fs, true),
                texture_entry(10, fs, true),
            ],
        });
        // the drops read no depth: it is their pass's own
        let drops_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor { label: Some("advanced weather's drops"), entries: &[crate::uniform_entry(2, vf), texture_entry(5, vf, false)] });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("advanced weather"),
            size: size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shelter = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("advanced weather's shelter"),
            size: wgpu::Extent3d { width: SHELTER_CELLS as u32, height: SHELTER_CELLS as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let shelter_view = shelter.create_view(&Default::default());
        let drops_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("advanced weather's drops"),
            layout: &drops_layout,
            entries: &[wgpu::BindGroupEntry { binding: 2, resource: uniforms.as_entire_binding() }, wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(&shelter_view) }],
        });
        let filter = |f, edge| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("advanced weather"),
                address_mode_u: edge,
                address_mode_v: edge,
                mag_filter: f,
                min_filter: f,
                ..Default::default()
            })
        };
        let side = GRAIN as u32;
        let grain_size = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
        let grain = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("advanced weather's grain"),
            size: grain_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        queue.write_texture(grain.as_image_copy(), &self::grain(), wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 2), rows_per_image: Some(side) }, grain_size);
        let grain = grain.create_view(&Default::default());
        let rings_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("advanced weather's rings"),
                size: wgpu::Extent3d { width: RINGS, height: RINGS, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        // a half float where every device can draw into one: not on GL
        let air_format = if crate::device_info(device).backend == wgpu::Backend::Gl { wgpu::TextureFormat::Rgba8Unorm } else { wgpu::TextureFormat::Rgba16Float };
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("advanced weather"), source: wgpu::ShaderSource::Wgsl(source(Light::Plain).into()) });
        // the air laid over the frame: its light, and what it lets through of
        // what is there; the frame's alpha left alone
        let over = |src| wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: src, dst_factor: if src == wgpu::BlendFactor::One { wgpu::BlendFactor::SrcAlpha } else { wgpu::BlendFactor::OneMinusSrcAlpha }, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
        };
        let lay = pipeline(device, &module, &[&layout], ("vs_main", if air_format == wgpu::TextureFormat::Rgba8Unorm { "fs_lay" } else { "fs_lay_even" }), format, Some(over(wgpu::BlendFactor::One)), false);
        let drops = pipeline(device, &module, &[&drops_layout], ("vs_drop", "fs_drop"), format, Some(over(wgpu::BlendFactor::SrcAlpha)), true);
        let spout = pipeline(device, &module, &[&layout], ("vs_spout", "fs_spout"), format, Some(over(wgpu::BlendFactor::SrcAlpha)), false);
        let plain = passes(device, &module, &[&layout], format, air_format);
        let rings = pipeline(device, &module, &[&drops_layout], ("vs_main", "fs_rings"), wgpu::TextureFormat::Rg8Unorm, None, false);
        Gpu {
            device: device.clone(),
            rings,
            rings_view,
            layout,
            plain,
            maps: None,
            rays: None,
            lay,
            spout,
            drops,
            uniforms,
            drops_bg,
            shelter,
            shelter_view,
            nearest: filter(wgpu::FilterMode::Nearest, wgpu::AddressMode::ClampToEdge),
            smooth: filter(wgpu::FilterMode::Linear, wgpu::AddressMode::ClampToEdge),
            again: filter(wgpu::FilterMode::Linear, wgpu::AddressMode::Repeat),
            grain,
            air_format,
            targets: None,
        }
    }

    fn lit_passes(&self, device: &wgpu::Device, format: wgpu::TextureFormat, light: Light) -> (wgpu::BindGroupLayout, Passes) {
        let entries = if light == Light::Rays { ray_entries() } else { sunshadow::Sun::entries_for(false) };
        let layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor { label: Some("advanced weather's light"), entries: &entries });
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("advanced weather, lit"), source: wgpu::ShaderSource::Wgsl(source(light).into()) });
        let p = passes(device, &module, &[&self.layout, &layout], format, self.air_format);
        (layout, p)
    }

    /// The ground's pass or the air's, through `light`'s pipelines.
    #[allow(clippy::too_many_arguments)]
    fn lit_pass(&self, encoder: &mut wgpu::CommandEncoder, targets: &[(&wgpu::TextureView, wgpu::LoadOp<wgpu::Color>)], light: Light, sun: Option<&sunshadow::Sun>, reads: &wgpu::BindGroup, ground: bool) {
        let made = match light {
            Light::Plain => None,
            Light::Maps => self.maps.as_ref(),
            Light::Rays => self.rays.as_ref(),
        };
        let (passes, group) = match (made, sun) {
            (Some((layout, p)), Some(s)) => {
                let tlas = s.rt.as_ref().map(|r| r.tlas.borrow());
                let entries: Vec<_> = s.sun_bind_group_entries(tlas.as_deref()).into_iter().filter(|e| e.binding < 10).collect();
                (p, Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("advanced weather's light"), layout, entries: &entries })))
            }
            _ => (&self.plain, None),
        };
        let mut pass = colors_pass(encoder, targets, None);
        pass.set_pipeline(if ground { &passes.ground } else { &passes.air });
        pass.set_bind_group(0, reads, &[]);
        if let Some(bg) = &group {
            pass.set_bind_group(1, bg, &[]);
        }
        pass.draw(0..3, 0..1);
    }
}

fn passes(device: &wgpu::Device, module: &wgpu::ShaderModule, layouts: &[&wgpu::BindGroupLayout], format: wgpu::TextureFormat, air: wgpu::TextureFormat) -> Passes {
    Passes { ground: pipeline(device, module, layouts, ("vs_main", "fs_ground"), format, None, false), air: pipeline(device, module, layouts, ("vs_main", if air == wgpu::TextureFormat::Rgba8Unorm { "fs_air" } else { "fs_air_even" }), air, None, false) }
}

fn pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layouts: &[&wgpu::BindGroupLayout], (vs, fs): (&str, &str), format: wgpu::TextureFormat, blend: Option<wgpu::BlendState>, depth: bool) -> wgpu::RenderPipeline {
    let groups: Vec<_> = layouts.iter().map(|l| Some(*l)).collect();
    let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("advanced weather"), bind_group_layouts: &groups, immediate_size: 0 });
    // the frame's alpha stays its clear's 1; the air's is what it lets through
    let write_mask = if fs.starts_with("fs_air") { wgpu::ColorWrites::ALL } else { wgpu::ColorWrites::COLOR };
    let mut targets = vec![Some(wgpu::ColorTargetState { format, blend, write_mask })];
    if fs == "fs_air_even" {
        targets.push(Some(EVEN.into()));
    }
    crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
        label: Some(fs),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
        // (a drop's four corners, a waterspout's strip)
        primitive: wgpu::PrimitiveState { cull_mode: None, topology: if vs != "vs_main" { wgpu::PrimitiveTopology::TriangleStrip } else { Default::default() }, ..Default::default() },
        depth_stencil: depth.then(|| wgpu::DepthStencilState { format: crate::DEPTH_FORMAT, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::LessEqual), stencil: Default::default(), bias: Default::default() }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module, entry_point: Some(fs), compilation_options: Default::default(), targets: &targets }),
        multiview_mask: None,
        cache: crate::pipecache::of(device).as_ref(),
    })
}

/// The mask's fragment, after shader.wgsl: 0 where the body's opaque layer is,
/// its cutouts cut.
const MASK_WGSL: &str = "
@fragment
fn fs_mover(i: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    var a = layer.tint.a;
    if (layer.flags.x > 0.5) {
        a *= gs_texel(i.uv, i.depth, dx, dy).a;
    }
    if (a < 0.5) {
        discard;
    }
    return vec4<f32>(0.0);
}
";

fn mask_pipeline(device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 3], format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let text = format!("{}\n{MASK_WGSL}", include_str!("shader.wgsl"));
    let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("advanced weather's bodies"), source: wgpu::ShaderSource::Wgsl(text.into()) });
    let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("advanced weather's bodies"), bind_group_layouts: &layouts.map(Some), immediate_size: 0 });
    crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
        label: Some("advanced weather's bodies"),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &sunshadow::vertex_buffers() },
        primitive: wgpu::PrimitiveState { front_face: crate::FRONT_FACE, cull_mode: Some(wgpu::Face::Back), ..Default::default() },
        // the frame's own depth, by another program: a hair toward the eye, or
        // the two's rounding speckles the mask
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::DEPTH_FORMAT,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: Default::default(),
            bias: wgpu::DepthBiasState { constant: -16, slope_scale: -1.0, clamp: 0.0 },
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_mover"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALPHA })] }),
        multiview_mask: None,
        cache: crate::pipecache::of(device).as_ref(),
    })
}

/// The air's noise: a byte a cell, at random, the same every time; beside it
/// the byte 37 cells along and 91 down, which is the next seed's
/// (tempest.wgsl's `grains`), so one read gives both.
fn grain() -> Vec<u8> {
    let mut x = 0x9E37_79B9u32;
    let one: Vec<u8> = (0..GRAIN * GRAIN)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 16) as u8
        })
        .collect();
    (0..GRAIN * GRAIN).flat_map(|i| [one[i], one[(i / GRAIN + 91) % GRAIN * GRAIN + (i + 37) % GRAIN]]).collect()
}

/// The shelter map as the shader reads it: each cell's height with those of
/// the next along x, along z and along both, so one read gives the four.
fn fours(cells: &[f32], [x0, x1, z0, z1]: [usize; 4]) -> Vec<[f32; 4]> {
    let at = |x: usize, z: usize| cells[z % SHELTER_CELLS * SHELTER_CELLS + x % SHELTER_CELLS];
    (z0..=z1).flat_map(|z| (x0..=x1).map(move |x| [at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)])).collect()
}

/// All of the map, as `Tempest::shelter_new` has it.
const ALL_CELLS: [usize; 4] = [0, SHELTER_CELLS - 1, 0, SHELTER_CELLS - 1];

/// The cells of `new` that are others than in `old`: from and to, x and z.
fn changed(old: &[f32], new: &[f32]) -> Option<[usize; 4]> {
    let mut all: Option<[usize; 4]> = None;
    for (z, (a, b)) in old.chunks_exact(SHELTER_CELLS).zip(new.chunks_exact(SHELTER_CELLS)).enumerate() {
        let differs = |x: &usize| a[*x].to_bits() != b[*x].to_bits();
        let Some(first) = (0..SHELTER_CELLS).find(differs) else { continue };
        let last = (0..SHELTER_CELLS).rfind(differs).unwrap_or(first);
        let [x0, x1, z0, _] = all.unwrap_or([first, last, z, z]);
        all = Some([x0.min(first), x1.max(last), z0, z]);
    }
    all
}

/// The texels those cells are in (`fours`): theirs, and the ones before, which
/// for the first is the last.
fn texels_of([x0, x1, z0, z1]: [usize; 4]) -> [usize; 4] {
    let back = |from: usize, to: usize| if from == 0 { (0, SHELTER_CELLS - 1) } else { (from - 1, to) };
    let ((x0, x1), (z0, z1)) = (back(x0, x1), back(z0, z1));
    [x0, x1, z0, z1]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chrome's WGSL (WebGPU, a page's first choice) refuses `*`, `+` or a
    /// comparison beside `^`, `&` or `|` with no brackets, and naga takes it:
    /// the option stopped the client there (2026-12-27).
    #[test]
    fn no_operators_mixed_that_chrome_refuses() {
        // a statement with what is in brackets taken out, the innermost first
        fn bare(mut line: String) -> String {
            line = line.split("//").next().unwrap_or("").to_string();
            while let Some(end) = line.find([')', ']']) {
                let Some(start) = line[..end].rfind(['(', '[']) else { break };
                line.replace_range(start..=end, "_");
            }
            line
        }
        let mixed = |line: &str| {
            // each side of an `=`, `,` or `;` is an expression of its own
            bare(line.to_string()).replace("&&", ";").replace("||", ";").split(['=', ',', ';', '{', '(']).any(|e| {
                let has = |ops: &[&str]| ops.iter().any(|o| e.contains(o));
                has(&[" ^ ", " & ", " | "]) && has(&[" * ", " + ", " - ", " / ", " % ", " << ", " >> "])
            })
        };
        assert!(mixed("    var h = u32(p.x) * 3u ^ u32(p.y) * 5u;"), "the control: as it was");
        assert!(!mixed("    var h = (u32(p.x) * 3u) ^ (u32(p.y) * 5u);"));
        for text in [include_str!("tempest.wgsl"), include_str!("tempestmap.wgsl"), include_str!("tempestplain.wgsl"), include_str!("tempestrt.wgsl"), MASK_WGSL] {
            for line in text.lines() {
                assert!(!mixed(line), "{line}");
            }
        }
    }

    /// The three modules parse and validate (naga, no device needed), and the
    /// uniform is the shader's size.
    #[test]
    fn the_shaders_validate() {
        use wgpu::naga;
        for light in [Light::Plain, Light::Maps, Light::Rays] {
            let src = source(light);
            let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{light:?}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).unwrap_or_else(|e| panic!("{light:?}: {}", e.emit_to_string(&src)));
            let (_, ty) = module.types.iter().find(|(_, t)| t.name.as_deref() == Some("Tempest")).expect("the uniform");
            let naga::TypeInner::Struct { span, .. } = &ty.inner else { panic!("a struct") };
            assert_eq!(*span as usize, size_of::<Uniforms>(), "{light:?}: the uniform's size");
        }
    }

    /// The sun's structs begin as the ones they are read from do.
    #[test]
    fn the_suns_uniforms_are_the_shadows() {
        assert!(include_str!("sunshadow.wgsl").contains("    m: array<mat4x4<f32>, 4>,"));
        assert!(include_str!("sunrt.wgsl").contains("RT_MASK: f32 = 64.0"), "tempestrt.wgsl's rt_solid has the mask's side as a number");
        assert!(ray_entries().iter().map(|e| e.binding).eq([1, 3, 7, 8, 9]));
    }

    #[test]
    fn a_storm_is_bounded_and_none_draws_nothing() {
        assert!(!Storm::default().any(), "the control: no weather, no pass");
        let s = Storm { rain: f32::NAN, snow: 7.0, wind: [f32::INFINITY, -900.0], bolt: vec![(Vec3::ZERO, 1.0); 99], ..Default::default() }.bounded();
        assert_eq!((s.rain, s.snow, s.wind, s.bolt.len()), (0.0, 1.0, [0.0, -60.0], BOLT_JOINTS));
        assert!(s.any());
        let good = Spout { at: Vec3::ONE, down: 1.0, thick: 1.0, size: 1.0, ..Default::default() };
        let s = Storm { rain: 1.0, spouts: vec![Spout { age: f32::NAN, ..good }, Spout { thick: 0.0, ..good }, good, good, good, good], ..Default::default() }.bounded();
        assert_eq!(s.spouts, [good; SPOUTS], "no bad one, none unseen, no more than there is room for");
    }

    /// The drops go as far in a second at 30 frames as at 165, and a turn of
    /// the wind, a clock gone back or a long stall moves none of them far.
    #[test]
    fn the_drops_go_by_the_clock() {
        let run = |fps: u32| {
            let mut g = Gone::default();
            g.step(0.5, [4.0, 1.0]);
            for k in 1..=fps {
                g.step(0.5 + k as f64 / fps as f64, [4.0, 1.0]);
            }
            g
        };
        let (a, b) = (run(30), run(165));
        for (p, q) in a.drops.iter().zip(&b.drops) {
            assert!((*p - *q).length() < 0.02, "{p} {q}");
        }
        let mut g = a;
        let before = g.noise;
        g.step(1.5, [-9.0, 9.0]);
        assert_eq!(g.noise, before, "no time, no move");
        g.step(0.1, [4.0, 1.0]);
        assert_eq!(g.noise, before, "a clock gone back");
        g.step(500.0, [4.0, 1.0]);
        assert!((g.noise[0] - before[0]).abs() <= 1.0, "a stall");
    }

    /// One read of the noise or of the shelter map gives what several did.
    #[test]
    fn a_read_gives_the_neighbours_too() {
        let g = grain();
        assert_eq!(g.len(), GRAIN * GRAIN * 2);
        for (x, z) in [(0, 0), (3, 200), (255, 255), (219, 165)] {
            assert_eq!(g[(z * GRAIN + x) * 2 + 1], g[((z + 91) % GRAIN * GRAIN + (x + 37) % GRAIN) * 2], "the next seed's at {x} {z}");
        }
        let cells: Vec<f32> = (0..SHELTER_CELLS * SHELTER_CELLS).map(|i| i as f32).collect();
        let four = fours(&cells, ALL_CELLS);
        let n = SHELTER_CELLS as f32;
        assert_eq!(four[0], [0.0, 1.0, n, n + 1.0]);
        assert_eq!(four[SHELTER_CELLS - 1], [n - 1.0, 0.0, 2.0 * n - 1.0, n], "round the edge");
        assert_eq!(four[SHELTER_CELLS * SHELTER_CELLS - 1], [n * n - 1.0, n * (n - 1.0), n - 1.0, 0.0], "and the corner");
    }

    /// What of the shelter map is sent leaves the GPU's as all of it would,
    /// whichever cells are new, the edges' and several maps' at once too; and
    /// one cell is not all of it. The control: the same map, nothing to send.
    #[test]
    fn only_the_new_of_the_shelter_is_sent() {
        let n = SHELTER_CELLS;
        let mut t = Tempest::new(crate::TARGET_FORMAT);
        let mut cells = t.shelter.clone();
        let mut gpu = vec![[0.0f32; 4]; n * n];
        let mut send = |t: &Tempest| {
            let Some(new) = t.shelter_new.take() else { return 0 };
            let [x0, x1, z0, z1] = texels_of(new);
            let sent = fours(&t.shelter, [x0, x1, z0, z1]);
            assert_eq!(sent.len(), (x1 - x0 + 1) * (z1 - z0 + 1));
            for (i, s) in sent.iter().enumerate() {
                gpu[(z0 + i / (x1 - x0 + 1)) * n + x0 + i % (x1 - x0 + 1)] = *s;
            }
            assert_eq!(gpu, fours(&t.shelter, ALL_CELLS));
            sent.len()
        };
        assert_eq!(send(&t), n * n, "the first, all of it");
        t.set_shelter(&cells);
        assert_eq!(send(&t), 0, "the control: nothing new");
        cells[40 * n + 30] = 5.0;
        t.set_shelter(&cells);
        assert_eq!(send(&t), 4, "one cell is in four texels");
        let mut v = 1.0;
        for at in [vec![0], vec![n - 1], vec![n * n - 1], vec![n * (n - 1)], vec![7, 9 * n + 50], vec![20 * n, 21 * n - 1]] {
            for k in at {
                v += 1.0;
                cells[k] = v;
                // (given twice before it is sent)
                t.set_shelter(&cells);
            }
            assert!(send(&t) > 0);
        }
    }

    /// A lamp is left out only where none of its light comes into the frame.
    #[test]
    fn only_the_lamps_that_reach_the_frame() {
        // looking along -z, 90 degrees each way
        let s = sides(glam::camera::rh::proj::directx::perspective(std::f32::consts::FRAC_PI_2, 1.0, 0.3, 800.0).as_dmat4());
        let at = |x, y, z| DVec3::new(x, y, z);
        for (p, ball, want) in [
            (at(0.0, 0.0, -50.0), 1.0, true),
            (at(49.0, -49.0, -50.0), 0.1, true),
            (at(60.0, 0.0, -50.0), 1.0, false),
            (at(60.0, 0.0, -50.0), 8.0, true),
            (at(0.0, 0.0, 10.0), 5.0, false),
            (at(0.0, 0.0, 10.0), 15.0, true),
        ] {
            assert_eq!(reaches(&s, p, ball), want, "{p} {ball}");
        }
    }

    /// A body is marked as far as it can be told from the ground, and in a
    /// storm no farther than its fog lets anything be seen.
    #[test]
    fn bodies_are_marked_as_far_as_they_are_seen() {
        let v = |fog, storm_fog| View { fog, storm_fog, ..View::daylight(glam::Mat4::IDENTITY) };
        assert_eq!(movers_reach(&v(None, 1.0)), MOVERS_REACH);
        assert_eq!(movers_reach(&v(Some((5.0, 36.0, Vec3::ONE)), 1.0)), 36.0 + MOVERS_SPARE);
        assert_eq!(movers_reach(&v(Some((5.0, 400.0, Vec3::ONE)), 1.0)), MOVERS_REACH);
        assert_eq!(movers_reach(&v(Some((5.0, 36.0, Vec3::ONE)), 0.9)), MOVERS_REACH, "a fog by the view's depth ends farther off at the sides");
    }

    #[test]
    fn the_small_size() {
        assert_eq!((small((1920, 1080), true), small((2560, 1440), true), small((3840, 2160), true)), ((480, 270), (640, 360), (640, 360)));
        assert_eq!((small((1920, 1080), false), small((1280, 720), false), small((3840, 2160), false)), ((384, 216), (256, 144), (480, 270)));
    }

    /// The personal light has no halo in the storm's air, though it is in the
    /// frame's list for the ground and the drops, and a spell's light has
    /// little of one. The control: a lamp of the world's at the same place, as
    /// bright, has all of it.
    #[test]
    fn the_personal_light_has_no_halo() {
        let t = Tempest::new(crate::TARGET_FORMAT);
        let at = Vec3::new(25_300.0, 60.0, 15_730.0);
        let (range, color) = (20.0, Vec3::new(1.0, 0.69, 0.36));
        let list = lit::listed(Some((at, range, color)), &lit::Lights::new(&[true, false].map(|fixed| lit::PointLight { at, range, color, fixed, key: 7, ..Default::default() })));
        let halos: Vec<f32> = list.as_slice().iter().map(|l| t.halo(l, at)).collect();
        assert_eq!(halos, [0.0, 1.0, SPELL_HALO], "the personal light's, first in the list, the lamp's and the spell's");
    }

    /// A lamp past the shelter map keeps its halo: the map, which repeats,
    /// says nothing of there. The controls: one in it under a roof has none,
    /// one over that roof has its own.
    #[test]
    fn a_lamp_past_the_map_is_open() {
        let mut t = Tempest::new(crate::TARGET_FORMAT);
        let at = Vec3::new(25_300.0, 60.0, 15_730.0);
        assert_eq!(t.open_over(at, at), 1.0, "not looked at yet");
        t.set_shelter(&vec![at.y + 8.0; SHELTER_CELLS * SHELTER_CELLS]);
        for d in [Vec3::ZERO, Vec3::X * 60.0, Vec3::Z * -60.0] {
            assert_eq!(t.open_over(at + d, at), 0.0, "the control: under it at {d}");
            assert_eq!(t.open_over(at + d + Vec3::Y * 9.0, at), 1.0, "over it");
        }
        for d in [75.0f32, 100.0, 144.0, 500.0] {
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                assert_eq!(t.open_over(at + way * d, at), 1.0, "{d} off");
            }
        }
        // a ray that met nothing (`eqoa::tempest`), from far over the ground
        t.set_shelter(&vec![-50_000.0; SHELTER_CELLS * SHELTER_CELLS]);
        assert_eq!(t.open_over(at - Vec3::Y * 300.0, at), 1.0);
    }
}
