//! Improved Water (eqoa's Options > Extended > Graphics > World, off by
//! default; the owner's of 2026-12-07: the water of the November liquids
//! pilot, which the owner passed, brought to this renderer, its lava, slime,
//! mud and disease left out). `water.wgsl` says what is drawn.
//!
//! Only the first layer of a batch the client tagged as water
//! (`esf::Model::water_batches`, `eqoa::water_surfaces`) is drawn through
//! the pipelines here; with the option off none is made, no tag is asked
//! for and nothing is drawn or copied differently. The pilot slowed the game
//! where it was on, and this keeps what it showed at a fraction of the cost:
//! - a zone's runs stay recorded in their bundles, the water drawn in them
//!   through its own pipelines (the pilot drew every run again each frame
//!   while any water option was on); a run with water in it is recorded
//!   again only when the option, the copy's textures or a lighting's
//!   pipelines change (`Renderer::rewater`, `GpuGroup`'s runs' `water_gen`);
//! - every other fragment runs the game's shaders, unchanged (the pilot's
//!   ran all five liquids' code in every fragment of the world);
//! - no extra vertices (the pilot cut each water triangle into up to 256 for
//!   its swells, kept on the GPU even with the options off);
//! - the opaque copy the reflections and the shoreline read is made only in
//!   a frame some water is in view, at the window's size or less (`Capture`),
//!   by one pass;
//! - the reflections' ray is cheaper and runs only where it would show
//!   (`water.wgsl`).

use bytemuck::{Pod, Zeroable};
use std::cell::Cell;

/// The PS2's light (Dynamic Lighting off): shader.wgsl, water.wgsl, then
/// water_ps2.wgsl's entry points.
pub(crate) const PS2_WGSL: &str = concat!(include_str!("shader.wgsl"), "\n", include_str!("water.wgsl"), "\n", include_str!("water_ps2.wgsl"));

/// The lit modules' part: water.wgsl, then water_lit.wgsl's entry points,
/// after the module's own text (`lit_source`).
const LIT_PART: &str = concat!(include_str!("water.wgsl"), "\n", include_str!("water_lit.wgsl"));

/// The sun's visibility the glints take: the vertices' (colour.a × static.a),
/// or with Sun Shadows the lesser of that and the map's.
const SEEN: &str = "fn water_sun_seen(i: LitOut, n: vec3<f32>) -> f32 {\n    return clamp(i.base.w, 0.0, 1.0);\n}\n";
const SEEN_SHADOWED: &str = "fn water_sun_seen(i: LitOut, n: vec3<f32>) -> f32 {\n    return min(clamp(i.base.w, 0.0, 1.0), sun_shadow(i, n));\n}\n";

/// A lit module's text with its `vs_lit` a plain function, which the water's
/// own vertex stage calls (`vs_lit_water`); and the sun's map, where it has
/// one, looked at once a fragment (`water_sun_once`), for the light and the
/// glints alike.
fn plain_vertex(source: &str) -> String {
    let text = source.replacen("@vertex\nfn vs_lit(", "fn vs_lit(", 1);
    const SUN: &str = "fn sun_shadow(i: LitOut, n: vec3<f32>) -> f32 {";
    if !text.contains(SUN) {
        return format!("{text}\nfn water_sun_once(i: LitOut, n: vec3<f32>) {{}}\n");
    }
    let once = "var<private> water_sun_kept: f32 = 1.0;\nfn water_sun_once(i: LitOut, n: vec3<f32>) {\n    water_sun_kept = sun_shadow_looked_up(i, n);\n}\nfn sun_shadow(i: LitOut, n: vec3<f32>) -> f32 {\n    return water_sun_kept;\n}\n";
    text.replacen(SUN, &format!("{once}fn sun_shadow_looked_up(i: LitOut, n: vec3<f32>) -> f32 {{"), 1)
}

/// A lit module's text `source` (lit.rs's, or a receivers' with the sun's
/// map when `sun`) with the water's entry points after it.
pub(crate) fn lit_source(source: &str, sun: bool) -> String {
    [plain_vertex(source).as_str(), LIT_PART, if sun { SEEN_SHADOWED } else { SEEN }].join("\n")
}

/// The screen-space ray's call in `water_colour`, which Traced Reflections
/// put their ray in place of (`traced_source`).
const SCREEN_RAY: &str = "water_scene_reflection(rel, n, reflected, length(rel))";
/// Where `water_colour` asks for the scene only where it would show.
const GATE: &str = "if (share > 0.06 && fog > 0.02) {";

/// A traced receivers' text `source` (`rt::receivers_wgsl_in(false)`, its
/// structure giving a hit's vertices back: `rt::vertex_return`) with the
/// water's entry points after it, its reflections traced
/// (`waterrt.wgsl`'s `water_traced_reflection` for the screen's ray). `None`
/// if the call or its gate is not there once.
pub(crate) fn traced_source(source: &str) -> Option<String> {
    (LIT_PART.matches(SCREEN_RAY).count() == 1 && LIT_PART.matches(GATE).count() == 1).then(|| {
        // the debug view's second way (`rt::reflect_debug` 2): every
        // fragment of the water sends its ray, past the gate
        let part = LIT_PART
            .replace(SCREEN_RAY, "water_traced_reflection(rel, n, reflected, length(rel))")
            .replace(GATE, "if ((share > 0.06 && fog > 0.02) || sun.lamps.z == 2u) {");
        [plain_vertex(source).as_str(), &part, SEEN_SHADOWED, include_str!("waterrt.wgsl")].join("\n")
    })
}

/// A light `c` as the water shows it: the game's violet night as moonlight, as
/// bright (water.wgsl's `water_moonlit`, for what is thrown up out of it).
pub fn moonlit(c: glam::Vec3) -> glam::Vec3 {
    let violet = ((c.x.min(c.z) - c.y) / c.z.max(0.0001) * 3.0).clamp(0.0, 1.0) * ((c.z - c.x) / c.z.max(0.0001) * 4.0).clamp(0.0, 1.0);
    c.lerp(glam::Vec3::new(0.765, 1.043, 1.391) * c.dot(glam::Vec3::new(0.299, 0.587, 0.114)), violet)
}

/// water.wgsl's `Water`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct WaterUniform {
    pub(crate) inverse_view_proj: [[f32; 4]; 4],
    pub(crate) sky: [f32; 4],
    pub(crate) size: [f32; 4],
    pub(crate) march: [u32; 4],
    /// Character Reflections (`Renderer::set_character_reflections`): x 1
    /// when on (`water.wgsl`'s `water_surface`), y 1 when this frame's
    /// mirrored characters were drawn, w the plane's height less the eye's.
    pub(crate) mirror: [f32; 4],
    /// The storm's waves (`Sea::uniform`).
    pub(crate) sea: SeaUniform,
    /// What moves in the water (`Ripples`): the middle of its map, the
    /// plane's height less the eye's, 1 when there is any.
    pub(crate) touched: [f32; 4],
    /// The rain on the water, and the sun on the bottom; w 1 while the eye is
    /// under it (`undersea` draws it then).
    pub(crate) weather: [f32; 4],
    /// The small ripples (`layers`).
    pub(crate) fine: [[f32; 4]; LAYERS.len()],
}

/// The small ripples' layers (`water.wgsl`'s `water_fine`): the units
/// `ripple_map` is laid over, how far off the wind (0.39, as `eqoa::waves`) it is turned (radians) and
/// its pace (units a second). No two in step.
const LAYERS: [(f64, f64, f64); 4] = [(29.0, 0.25, 1.9), (17.3, -0.55, 1.35), (7.9, 0.7, 0.95), (41.0, -1.0, 2.3)];

/// The layers at `clock` for an eye at `eye` (x, z): x and z over the tile,
/// and where on it the eye is.
pub(crate) fn layers(clock: f64, eye: [f32; 2]) -> [[f32; 4]; LAYERS.len()] {
    LAYERS.map(|(tile, turn, pace)| {
        let (s, c) = (0.39 + turn).sin_cos();
        let (x, z) = (eye[0] as f64, eye[1] as f64);
        let at = [(x * c + z * s - pace * clock) / tile, (z * c - x * s) / tile].map(|v| v.rem_euclid(1.0) as f32);
        [(c / tile) as f32, (s / tile) as f32, at[0], at[1]]
    })
}

/// The ripples' map: its cells each way (a power of two), and a cell's side.
pub const RIPPLE_CELLS: usize = 256;
pub const RIPPLE_CELL: f32 = 0.1875;

/// The ripples of what moves in the water near the player
/// (`Renderer::ripples`; Improved Water only), as the client works them out
/// (`eqoa::ripples`), and the water they are on.
#[derive(Default)]
pub struct Ripples {
    /// Slope x and z (of 0.8), where a body lies and foam a cell, signed bytes; a cell at
    /// its world place modulo `RIPPLE_CELLS`.
    pub texels: Vec<[i8; 4]>,
    /// Whether they changed since they were last drawn.
    pub new: Cell<bool>,
    /// There is something to draw.
    pub any: bool,
    /// The bodies afloat in it (not those that stand on its bed), and how far
    /// each has come to ride the waves (0 to 1).
    pub afloat: Vec<(u32, f32)>,
    /// The middle (x, z: the player's place), and the water's height.
    pub mid: [f32; 2],
    pub plane: Option<f32>,
    /// The rain on the water, and how much sun gets to its bottom (0 to 1).
    pub rain: f32,
    pub sun: f32,
}

/// `Sea::open`'s cells each way, and a cell's side in units.
pub const SEA_CELLS: usize = 32;
pub const SEA_CELL: f32 = 24.0;

/// The waves a storm raises on open water (`Renderer::sea`; Improved Water
/// only): drawn in `water.wgsl`'s `water_waves`, with no vertex more.
#[derive(Clone, Debug, PartialEq)]
pub struct Sea {
    /// 0 calm to 1 the heaviest storm's.
    pub strength: f32,
    /// The way the waves run (x, z), of length 1: kept while there are waves
    /// (another way is another set of waves, at once).
    pub toward: [f32; 2],
    /// The sea's height, where known: the waves are on the water there alone,
    /// and what floats in it rides them (`lift`).
    pub level: Option<f32>,
    /// How open the water is in each cell round the player (0 sheltered or no
    /// water, 255 open sea), a cell at its world place modulo `SEA_CELLS`.
    pub open: Box<[u8; SEA_CELLS * SEA_CELLS]>,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct SeaUniform {
    waves: [f32; 4],
    swell: [[f32; 4]; 4],
    chop: [[f32; 4]; 4],
    open: [u8; SEA_CELLS * SEA_CELLS],
}

/// A wave: its length, its height at the full storm, the strength's power it
/// grows by (a long wave needs the harder storm), and how far off the wind it
/// runs (radians).
type Wave = (f32, f32, f32, f32);
const SWELL: [Wave; 4] = [(43.0, 1.9, 1.5, -0.28), (26.0, 1.15, 1.25, 0.34), (15.5, 0.6, 1.0, -0.7), (9.5, 0.3, 0.8, 0.6)];
/// The waves too small to move the surface: they tilt it.
const CHOP: [Wave; 4] = [(6.3, 0.13, 0.7, -0.2), (4.1, 0.08, 0.7, 0.9), (2.6, 0.04, 0.6, -1.1), (1.7, 0.022, 0.6, 0.3)];
/// What a wave rises over the plane and sinks under it, of its height
/// (`water_shape` less its mean, 0.368).
const RISE: f32 = 0.632;
const SINK: f32 = 0.319;
/// The march's steps.
const STEPS: f32 = 12.0;
/// On a chip built into the processor.
const STEPS_LIGHT: f32 = 7.0;
/// The waves' tile in units: each has whole turns over it, so they stay whole
/// where the place is wrapped.
const TILE: f64 = 512.0;

impl Sea {
    /// How far the waves carry a body whose feet are at `at` up or down at
    /// `clock`, as the surface over it is drawn for the eye `eye`
    /// (`water_waves`); none on land, deep under the water or over it.
    pub(crate) fn lift(&self, at: glam::Vec3, eye: glam::Vec3, clock: f64) -> f32 {
        let Some(plane) = self.level else { return 0.0 };
        let under = plane - at.y;
        let ease = |v: f32| v.clamp(0.0, 1.0).powi(2) * (3.0 - 2.0 * v.clamp(0.0, 1.0));
        let held = ease((under - 0.6) / 0.8) * (1.0 - ease((under - 4.0) / 3.0));
        if held <= 0.0 || self.strength <= 0.0 {
            return 0.0;
        }
        let g = [at.x, at.z].map(|v| v / SEA_CELL - 0.5);
        let (c, f) = (g.map(f32::floor), g.map(|v| ease(v - v.floor())));
        let cell = |x: f32, z: f32| {
            let n = SEA_CELLS as i32;
            self.open[((c[1] + z) as i32).rem_euclid(n) as usize * SEA_CELLS + ((c[0] + x) as i32).rem_euclid(n) as usize] as f32 / 255.0
        };
        let open = (cell(0.0, 0.0) * (1.0 - f[0]) + cell(1.0, 0.0) * f[0]) * (1.0 - f[1]) + (cell(0.0, 1.0) * (1.0 - f[0]) + cell(1.0, 1.0) * f[0]) * f[1];
        if open < 0.01 {
            return 0.0;
        }
        let (x, z) = (at.x.rem_euclid(TILE as f32), at.z.rem_euclid(TILE as f32));
        let k = std::f32::consts::TAU / TILE as f32;
        let sets = 0.78 + 0.22 * ((4.0 * x + z) * k).sin() * ((5.0 * z - 2.0 * x) * k + 1.3).sin();
        let u = self.uniform(clock, false);
        let high: f32 = (0..4).map(|i| ((1.5 * ((u.swell[0][i] * x + u.swell[1][i] * z + u.swell[2][i]).sin() - 1.0)).exp() - 0.368) * u.swell[3][i]).sum();
        // (a little over it: a swimmer is never lost in a crest)
        let (height, flat, far) = (eye.y - plane, (at.x - eye.x).hypot(at.z - eye.z), (at - eye).length());
        let reach = (u.waves[1] + u.waves[2]) * flat / height.max(0.001);
        let drawn = ease((height - 0.4) / 2.1) * (1.0 - ease((far - 120.0) / 120.0)) * (40.0 / reach.max(0.001)).min(1.0);
        (high * sets + 0.35 * self.strength) * open * held * drawn
    }

    pub(crate) fn uniform(&self, clock: f64, light: bool) -> SeaUniform {
        // no open water round here (a storm inland): as in a calm
        if self.strength <= 0.0 || self.level.is_none() || self.open.iter().all(|&o| o == 0) {
            return SeaUniform::zeroed();
        }
        let s = self.strength.clamp(0.0, 1.0);
        let columns = |waves: &[Wave; 4]| {
            let mut m = [[0.0f32; 4]; 4];
            for (i, &(length, high, power, off)) in waves.iter().enumerate() {
                let (sin, cos) = off.sin_cos();
                let way = [self.toward[0] * cos - self.toward[1] * sin, self.toward[0] * sin + self.toward[1] * cos];
                let turns = way.map(|w| (w as f64 * TILE / length as f64).round());
                let k = turns.map(|n| n * std::f64::consts::TAU / TILE);
                // deep water's: the longer the faster (a little slowed)
                let speed = (9.8 * k[0].hypot(k[1])).sqrt() * 0.8;
                m[0][i] = k[0] as f32;
                m[1][i] = k[1] as f32;
                m[2][i] = (i as f64 * 1.7 - speed * clock).rem_euclid(std::f64::consts::TAU) as f32;
                m[3][i] = high * s.powf(power);
            }
            m
        };
        let (swell, chop) = (columns(&SWELL), columns(&CHOP));
        let high: f32 = swell[3].iter().sum();
        SeaUniform { waves: [s, high * RISE, high * SINK, if light { STEPS_LIGHT } else { STEPS }], swell, chop, open: *self.open }
    }
}

/// The reflections' ray: its steps and its halvings; the small ripples'
/// layers; the rain's grids (`water.wgsl`).
const MARCH: [u32; 4] = [12, 4, LAYERS.len() as u32, 2];
/// On a chip built into the processor: shorter of breath by far, so with one
/// layer less and a coarser ray.
const MARCH_LIGHT: [u32; 4] = [5, 4, 3, 2];

/// The grain's texels each way.
const GRAIN: usize = 256;

/// The water's grain (`water.wgsl`'s `water_grain`): chance in r, g and a, and
/// in b how far each place is from the nearest of 32 by 32 scattered points,
/// tiling. The same at every start.
fn grain() -> Vec<u8> {
    const POINTS: i32 = 32;
    let mut seed = 0x9E37_79B9u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed >> 24) as u8
    };
    let points: Vec<[f32; 2]> = (0..POINTS * POINTS).map(|_| [next() as f32 / 255.0, next() as f32 / 255.0]).collect();
    let mut out = Vec::with_capacity(GRAIN * GRAIN * 4);
    for y in 0..GRAIN {
        for x in 0..GRAIN {
            let at = [x, y].map(|v| (v as f32 + 0.5) * POINTS as f32 / GRAIN as f32);
            let c = at.map(|v| v.floor() as i32);
            let mut near = f32::MAX;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (i, j) = (c[0] + dx, c[1] + dy);
                    let p = points[(j.rem_euclid(POINTS) * POINTS + i.rem_euclid(POINTS)) as usize];
                    near = near.min((i as f32 + p[0] - at[0]).hypot(j as f32 + p[1] - at[1]));
                }
            }
            out.extend([next(), next(), (near * 255.0).min(255.0) as u8, next()]);
        }
    }
    out
}

/// The small ripples as a map, tiling: thousands of wavelets, each of a random
/// height and phase, most of them along x (the wind) and the fewer the more
/// they cross it; their crests drawn narrow, their troughs wide. The slope
/// along x and y (-1 to 1, as 0 to 1), and its square.
fn ripple_map() -> Vec<[f32; 3]> {
    let mut seed = 0x1234_5679u32;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32
    };
    let n = GRAIN;
    let mut waves = vec![[0.0f32; 2]; n * n];
    const MOST: i32 = 72;
    for y in -MOST..=MOST {
        for x in -MOST..=MOST {
            let long = (x as f32).hypot(y as f32);
            let (high, phase) = (next() + next(), next() * std::f32::consts::TAU);
            if !(2.5..MOST as f32).contains(&long) {
                continue;
            }
            // (the map goes the way of its x: none against it)
            let along = (x as f32 / long).max(0.0);
            let high = high * long.powf(-1.9) * (0.12 + along * along) * (1.0 - (long / MOST as f32).powi(4));
            waves[y.rem_euclid(n as i32) as usize * n + x.rem_euclid(n as i32) as usize] = [high * phase.cos(), high * phase.sin()];
        }
    }
    // their sum: along every row, then along every column
    let mut line = vec![[0.0f32; 2]; n];
    for (step, next_line) in [(1, n), (n, 1)] {
        for k in 0..n {
            (0..n).for_each(|i| line[i] = waves[k * next_line + i * step]);
            sum_of_waves(&mut line);
            (0..n).for_each(|i| waves[k * next_line + i * step] = line[i]);
        }
    }
    let high: Vec<f32> = waves.iter().map(|w| w[0]).collect();
    let even = |v: &[f32]| (v.iter().map(|h| h * h).sum::<f32>() / v.len() as f32).sqrt();
    let most = even(&high);
    let crest: Vec<f32> = high.iter().map(|h| (0.45 * h / most).exp()).collect();
    let slope = |x: usize, y: usize| [crest[y * n + (x + 1) % n] - crest[y * n + (x + n - 1) % n], crest[(y + 1) % n * n + x] - crest[(y + n - 1) % n * n + x]];
    let slopes: Vec<[f32; 2]> = (0..n * n).map(|i| slope(i % n, i / n)).collect();
    let scale = 0.17 / even(slopes.as_flattened());
    slopes.iter().map(|s| s.map(|v| (v * scale).clamp(-1.0, 1.0))).map(|[x, y]| [x, y, x * x + y * y]).collect()
}

/// The inverse Fourier sum of `v` (a power of two long), in place.
fn sum_of_waves(v: &mut [[f32; 2]]) {
    let n = v.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            v.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (s, c) = (std::f32::consts::PI * k as f32 / half as f32).sin_cos();
            for i in (k..n).step_by(half * 2) {
                let ([a, b], [x, y]) = (v[i], v[i + half]);
                let t = [x * c - y * s, x * s + y * c];
                v[i] = [a + t[0], b + t[1]];
                v[i + half] = [a - t[0], b - t[1]];
            }
        }
        half *= 2;
    }
}

/// The grain and the ripples' map as the two layers of a texture, with their
/// smaller levels (each the mean of four: the ripples' are what is left of
/// the slope, and of its square).
fn upload_grain(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let levels = GRAIN.trailing_zeros() + 1;
    let size = wgpu::Extent3d { width: GRAIN as u32, height: GRAIN as u32, depth_or_array_layers: 2 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("water grain"),
        size,
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let grain: Vec<[f32; 4]> = grain().chunks_exact(4).map(|t| [0, 1, 2, 3].map(|k| t[k] as f32 / 255.0)).collect();
    let ripples: Vec<[f32; 4]> = ripple_map().iter().map(|r| [r[0] * 0.5 + 0.5, r[1] * 0.5 + 0.5, r[2], 1.0]).collect();
    for (layer, mut texels) in [grain, ripples].into_iter().enumerate() {
        let mut side = GRAIN;
        for level in 0..levels {
            let bytes: Vec<u8> = texels.as_flattened().iter().map(|v| (v * 255.0).round() as u8).collect();
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: level, origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 }, aspect: wgpu::TextureAspect::All },
                &bytes,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side as u32 * 4), rows_per_image: None },
                wgpu::Extent3d { width: side as u32, height: side as u32, depth_or_array_layers: 1 },
            );
            side /= 2;
            let of = |x: usize, y: usize| texels[y * side * 2 + x];
            texels = (0..side * side).map(|i| (i % side * 2, i / side * 2)).map(|(x, y)| std::array::from_fn(|k| (of(x, y)[k] + of(x + 1, y)[k] + of(x, y + 1)[k] + of(x + 1, y + 1)[k]) / 4.0)).collect();
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() })
}

/// The largest copy each way before it is halved (`Capture::size_for`).
const COPY_MOST: (u32, u32) = (2560, 1600);

/// The copy's textures are made this much larger than asked each way, and
/// only ever grow, so a window dragged larger makes them again a few times,
/// not each frame (each time, the water's runs are recorded again).
const COPY_STEP: u32 = 256;

/// The opaque copy's textures: the scene's colour (the reflections') and its
/// depth in RGBA8 (the reflections' ray and the shoreline), at least `size`;
/// while Character Reflections is on, its mirror target too.
pub(crate) struct Capture {
    pub(crate) size: (u32, u32),
    scene: wgpu::TextureView,
    depth: wgpu::TextureView,
    /// Character Reflections' target: the characters near the water drawn
    /// mirrored under its plane (`Renderer::draw_mirror`), its colour and
    /// its depth (read as the copy pass reads the frame's: by a nearest
    /// sampler, as every backend can); `None` while it is off.
    mirror: Option<(wgpu::TextureView, wgpu::TextureView)>,
}

impl Capture {
    /// The copy's size for a frame of `frame` pixels: the frame's, halved
    /// each way while it is larger than `COPY_MOST` (Render Scale x2 or x4,
    /// a large display): the reflections and the shoreline at about the
    /// window's size, a quarter or a sixteenth of the memory and the copying.
    pub(crate) fn size_for(frame: (u32, u32)) -> (u32, u32) {
        let (mut w, mut h) = (frame.0.max(1), frame.1.max(1));
        while w > COPY_MOST.0 || h > COPY_MOST.1 {
            w = w.div_ceil(2);
            h = h.div_ceil(2);
        }
        (w, h)
    }

    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: (u32, u32), mirror: bool) -> Capture {
        let size = (size.0.max(1).next_multiple_of(COPY_STEP), size.1.max(1).next_multiple_of(COPY_STEP));
        let texture = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        Capture {
            size,
            scene: texture("water's opaque scene", format),
            depth: texture("water's opaque depth", wgpu::TextureFormat::Rgba8Unorm),
            mirror: mirror.then(|| (texture("character reflections", format), texture("character reflections' depth", crate::DEPTH_FORMAT))),
        }
    }

    /// Bytes on the GPU.
    pub(crate) fn bytes(&self) -> u64 {
        self.size.0 as u64 * self.size.1 as u64 * if self.mirror.is_some() { 16 } else { 8 }
    }
}

/// What `Renderer::prepare_water` readied for one frame's world: its target
/// and depth, their size, the copy's, and the copy pass's sources.
struct Armed {
    target: wgpu::TextureView,
    depth: wgpu::TextureView,
    frame: (u32, u32),
    copy: (u32, u32),
    sources: wgpu::BindGroup,
}

/// `Water::copied`.
pub(crate) struct Copied<'a> {
    pub(crate) scene: &'a wgpu::TextureView,
    pub(crate) depth: &'a wgpu::TextureView,
    pub(crate) linear: &'a wgpu::Sampler,
    pub(crate) touch: &'a wgpu::Texture,
    pub(crate) grain: &'a wgpu::TextureView,
    pub(crate) repeat: &'a wgpu::Sampler,
    pub(crate) frame: (u32, u32),
    pub(crate) copy: (u32, u32),
}

/// The water's pipelines, its group 0 and its copy.
pub(crate) struct Water {
    /// Group 0 of its pipelines: the frame's uniform (binding 0, as the
    /// game's), the water's, the copy's scene and depth, a linear sampler.
    pub(crate) layout: wgpu::BindGroupLayout,
    pub(crate) bg: wgpu::BindGroup,
    pub(crate) uniform: wgpu::Buffer,
    frame_buf: wgpu::Buffer,
    linear: wgpu::Sampler,
    nearest: wgpu::Sampler,
    /// The layer's pipeline with the PS2's light.
    pub(crate) ps2: wgpu::RenderPipeline,
    /// With Dynamic Lighting's, Sun Shadows', Light Shadows' and both
    /// shadows' (`[unbaked, baked]`), made once each is (`Renderer::make_water`).
    pub(crate) lit: Option<[wgpu::RenderPipeline; 2]>,
    pub(crate) sun: Option<[wgpu::RenderPipeline; 2]>,
    pub(crate) points: Option<[wgpu::RenderPipeline; 2]>,
    pub(crate) both: Option<[wgpu::RenderPipeline; 2]>,
    copy_layout: wgpu::BindGroupLayout,
    copy: wgpu::RenderPipeline,
    /// The ripples' map (`Ripples`), the grain (`grain`) and its sampler.
    touch: (wgpu::Texture, wgpu::TextureView, wgpu::Sampler),
    /// The loops' bounds, by the chip, and whether it is built into the processor.
    pub(crate) march: [u32; 4],
    pub(crate) light: bool,
    /// A texel, bound until the first copy and after `release`.
    blank: wgpu::TextureView,
    /// A depth texel, the mirrored characters' depth while there is none.
    blank_depth: wgpu::TextureView,
    /// Character Reflections: whether the copy is to carry the mirror target
    /// (`Renderer::set_character_reflections`; the next `prepare` makes it).
    pub(crate) mirror_wanted: bool,
    pub(crate) capture: Option<Capture>,
    armed: Option<Armed>,
    /// Whether this frame's copy was made (`take`), for `finish`'s count.
    pub(crate) copies: Cell<u64>,
    format: wgpu::TextureFormat,
}

impl Water {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, frame_buf: &wgpu::Buffer, layouts: [&wgpu::BindGroupLayout; 2], format: wgpu::TextureFormat) -> Water {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let texture = |binding, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fs,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("water frame"),
            entries: &[
                crate::uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                // (the vertices too: the sheet raised for the storm's crests)
                crate::uniform_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
                texture(2, true),
                texture(3, false),
                wgpu::BindGroupLayoutEntry { binding: 4, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                // Character Reflections: the mirrored characters' colour,
                // their depth, and the nearest sampler that reads it
                texture(5, true),
                texture(6, false),
                wgpu::BindGroupLayoutEntry { binding: 7, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering), count: None },
                // the ripples' map, and the grain with its sampler
                texture(8, true),
                wgpu::BindGroupLayoutEntry {
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    ..texture(9, true)
                },
                wgpu::BindGroupLayoutEntry { binding: 10, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let touch = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water ripples"),
            size: wgpu::Extent3d { width: RIPPLE_CELLS as u32, height: RIPPLE_CELLS as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Snorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let light = crate::device_info(device).device_type == wgpu::DeviceType::IntegratedGpu;
        let touch = (touch, upload_grain(device, queue), repeat);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("water"),
            size: size_of::<WaterUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water linear"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("water nearest"), ..Default::default() });
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("water"), source: wgpu::ShaderSource::Wgsl(PS2_WGSL.into()) });
        let pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(&layout), Some(layouts[0]), Some(layouts[1])],
            immediate_size: 0,
        });
        let ps2 = crate::model_pipeline(device, &pipeline_layout, &module, ("vs_water", "fs_water"), 3, false, format);
        let copy_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("water copy"),
            entries: &[
                texture(0, true),
                texture(1, false),
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                wgpu::BindGroupLayoutEntry { binding: 3, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering), count: None },
                crate::uniform_entry(4, fs),
            ],
        });
        let copy_module = crate::kept::shader_module(device, wgpu::include_wgsl!("water_copy.wgsl"));
        let copy_pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("water copy"), bind_group_layouts: &[Some(&copy_layout)], immediate_size: 0 });
        let target = |format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL });
        let copy = crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
            label: Some("water copy"),
            layout: Some(&copy_pipeline_layout),
            vertex: wgpu::VertexState { module: &copy_module, entry_point: Some("vs_copy"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &copy_module,
                entry_point: Some("fs_copy"),
                compilation_options: Default::default(),
                targets: &[target(format), target(wgpu::TextureFormat::Rgba8Unorm)],
            }),
            multiview_mask: None,
            cache: crate::pipecache::of(device).as_ref(),
        });
        // until the first copy: a texel each
        let blank = crate::upload_rgba(device, queue, 1, 1, &[0; 4]);
        let blank_depth = crate::depth_view(device, 1, 1);
        let bg = Self::group(device, &layout, frame_buf, &uniform, &touch, [&blank, &blank, &blank, &blank_depth], [&linear, &nearest]);
        Water {
            layout,
            bg,
            uniform,
            frame_buf: frame_buf.clone(),
            linear,
            nearest,
            ps2,
            lit: None,
            sun: None,
            points: None,
            both: None,
            copy_layout,
            copy,
            touch,
            march: if light { MARCH_LIGHT } else { MARCH },
            light,
            blank,
            blank_depth,
            mirror_wanted: false,
            capture: None,
            armed: None,
            copies: Cell::new(0),
            format,
        }
    }

    /// The ripples' map as they are now, where they changed.
    pub(crate) fn touch(&self, queue: &wgpu::Queue, r: &Ripples) {
        if r.texels.len() == RIPPLE_CELLS * RIPPLE_CELLS && r.new.replace(false) {
            queue.write_texture(
                self.touch.0.as_image_copy(),
                bytemuck::cast_slice(&r.texels),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(RIPPLE_CELLS as u32 * 4), rows_per_image: None },
                self.touch.0.size(),
            );
        }
    }

    /// `views`: the copy's scene and depth, the mirrored characters' colour
    /// and depth; `samplers`: linear, nearest.
    fn group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, frame: &wgpu::Buffer, uniform: &wgpu::Buffer, touch: &(wgpu::Texture, wgpu::TextureView, wgpu::Sampler), views: [&wgpu::TextureView; 4], samplers: [&wgpu::Sampler; 2]) -> wgpu::BindGroup {
        let [scene, depth, mirror, mirror_depth] = views;
        let [linear, nearest] = samplers;
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water frame"),
            layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(scene) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(depth) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(linear) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(mirror) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(mirror_depth) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::Sampler(nearest) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&touch.0.create_view(&Default::default())) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&touch.1) },
                wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::Sampler(&touch.2) },
            ],
        })
    }

    /// A lit module's two water pipelines (`[unbaked, baked]`) over its text
    /// `source` (with the sun's map when `sun`) and its group 3, `layout3`.
    pub(crate) fn lit_pipelines(&self, device: &wgpu::Device, source: &str, sun: bool, layouts: [&wgpu::BindGroupLayout; 2], layout3: &wgpu::BindGroupLayout) -> [wgpu::RenderPipeline; 2] {
        self.pipelines_over(device, &lit_source(source, sun), layouts, layout3)
    }

    /// The pipelines over the `k`th lighting, where there is one: 0 Dynamic
    /// Lighting alone, 1 with Sun Shadows, 2 with Light Shadows, 3 with both
    /// (`Renderer::make_water`, and `ahead`'s).
    pub(crate) fn over_lighting(&self, device: &wgpu::Device, k: usize, layouts: [&wgpu::BindGroupLayout; 2], lit: Option<&crate::lit::Lit>, sun: Option<&crate::sunshadow::Sun>, points: Option<&crate::lightshadow::Points>) -> Option<[wgpu::RenderPipeline; 2]> {
        use crate::{lit, rt, sunshadow};
        Some(match k {
            0 => self.lit_pipelines(device, lit::LIT_WGSL, false, layouts, &lit?.layout3),
            1 => {
                let s = sun?;
                match &s.water3 {
                    // traced: the top level in its own group 3 (`Sun::water3`),
                    // and with Traced Reflections the water's ray through it
                    Some((layout3, _)) if s.water_rf => self.pipelines_over(device, &traced_source(&rt::vertex_return(&rt::receivers_wgsl_in(false)?)?)?, layouts, layout3),
                    Some((layout3, _)) => self.lit_pipelines(device, &rt::receivers_wgsl_in(false)?, true, layouts, layout3),
                    None => self.lit_pipelines(device, &sunshadow::receivers_wgsl()?, true, layouts, &s.layout3),
                }
            }
            2 => {
                let r = &points?.receivers;
                self.lit_pipelines(device, &r.source, false, layouts, &r.layout3)
            }
            _ => {
                let r = points?.with_sun.as_ref()?;
                self.lit_pipelines(device, &r.source, true, layouts, &r.layout3)
            }
        })
    }

    /// `lit_pipelines` over a whole module's text `text` (the water's
    /// entry points in it already: `lit_source`, `traced_source`).
    pub(crate) fn pipelines_over(&self, device: &wgpu::Device, text: &str, layouts: [&wgpu::BindGroupLayout; 2], layout3: &wgpu::BindGroupLayout) -> [wgpu::RenderPipeline; 2] {
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("lit water"), source: wgpu::ShaderSource::Wgsl(text.into()) });
        let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("lit water"),
            bind_group_layouts: &[Some(&self.layout), Some(layouts[0]), Some(layouts[1]), Some(layout3)],
            immediate_size: 0,
        });
        ["fs_lit_water", "fs_lit_water_baked"].map(|fs| crate::model_pipeline(device, &layout, &module, ("vs_lit_water", fs), 3, false, self.format))
    }

    /// Readies the copy for a world drawn into `target` over `depth`: its
    /// textures made (larger) if they are too small, then `true` (its group
    /// 0 is new: what records it must be recorded again). A target the copy
    /// cannot read (a window's own surface) readies nothing; nor does
    /// `None`, which forgets the last.
    pub(crate) fn prepare(&mut self, device: &wgpu::Device, at: Option<(&wgpu::TextureView, &wgpu::TextureView)>) -> bool {
        let Some((target, depth)) = at.filter(|(t, _)| t.texture().usage().contains(wgpu::TextureUsages::TEXTURE_BINDING)) else {
            self.armed = None;
            return false;
        };
        let t = target.texture();
        let frame = (t.width(), t.height());
        let copy = Capture::size_for(frame);
        let mut remade = false;
        // made again larger, or with the mirror target come or gone
        if !self.capture.as_ref().is_some_and(|c| c.size.0 >= copy.0 && c.size.1 >= copy.1 && c.mirror.is_some() == self.mirror_wanted) {
            let grown = self.capture.as_ref().map_or(copy, |c| (c.size.0.max(copy.0), c.size.1.max(copy.1)));
            let c = Capture::new(device, self.format, grown, self.mirror_wanted);
            let (mirror, mirror_depth) = c.mirror.as_ref().map_or((&self.blank, &self.blank_depth), |(m, d)| (m, d));
            self.bg = Self::group(device, &self.layout, &self.frame_buf, &self.uniform, &self.touch, [&c.scene, &c.depth, mirror, mirror_depth], [&self.linear, &self.nearest]);
            self.capture = Some(c);
            self.armed = None;
            remade = true;
        }
        if !self.armed.as_ref().is_some_and(|a| a.target == *target && a.depth == *depth && a.frame == frame) {
            let sources = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water copy"),
                layout: &self.copy_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(target) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(depth) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.linear) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.nearest) },
                    wgpu::BindGroupEntry { binding: 4, resource: self.uniform.as_entire_binding() },
                ],
            });
            self.armed = Some(Armed { target: target.clone(), depth: depth.clone(), frame, copy, sources });
        }
        remade
    }

    /// The copy's textures let go (Improved Water turned off): the bind
    /// group 0 is new, so what records it is recorded again.
    pub(crate) fn release(&mut self, device: &wgpu::Device) {
        self.capture = None;
        self.armed = None;
        self.bg = Self::group(device, &self.layout, &self.frame_buf, &self.uniform, &self.touch, [&self.blank, &self.blank, &self.blank, &self.blank_depth], [&self.linear, &self.nearest]);
    }

    /// The frame's and the copy's sizes when a world drawn into `target`
    /// over `depth` can be copied this frame (`prepare` readied them).
    pub(crate) fn ready_for(&self, target: &wgpu::TextureView, depth: &wgpu::TextureView) -> Option<((u32, u32), (u32, u32))> {
        let a = self.armed.as_ref().filter(|a| a.target == *target && a.depth == *depth)?;
        self.capture.as_ref()?;
        Some((a.frame, a.copy))
    }

    /// Character Reflections' target: its colour and depth, and the part of
    /// them this frame draws (the copy's size), when readied with it.
    pub(crate) fn mirror_target(&self) -> Option<(&wgpu::TextureView, &wgpu::TextureView, (u32, u32))> {
        let (a, c) = (self.armed.as_ref()?, self.capture.as_ref()?);
        let (m, d) = c.mirror.as_ref()?;
        Some((m, d, a.copy))
    }

    /// The opaque copy as made for this frame, and what else is read with it
    /// (`undersea`).
    pub(crate) fn copied(&self) -> Option<Copied<'_>> {
        let (a, c) = (self.armed.as_ref()?, self.capture.as_ref()?);
        Some(Copied { scene: &c.scene, depth: &c.depth, linear: &self.linear, touch: &self.touch.0, grain: &self.touch.1, repeat: &self.touch.2, frame: a.frame, copy: a.copy })
    }

    /// The opaque copy, between the opaque layers and the blended ones.
    pub(crate) fn copy(&self, encoder: &mut wgpu::CommandEncoder) {
        let (Some(a), Some(c)) = (self.armed.as_ref(), self.capture.as_ref()) else { return };
        let attachment = |view| {
            Some(wgpu::RenderPassColorAttachment { view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store } })
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water's opaque copy"),
            color_attachments: &[attachment(&c.scene), attachment(&c.depth)],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_viewport(0.0, 0.0, a.copy.0 as f32, a.copy.1 as f32, 0.0, 1.0);
        pass.set_scissor_rect(0, 0, a.copy.0, a.copy.1);
        pass.set_pipeline(&self.copy);
        pass.set_bind_group(0, &a.sources, &[]);
        pass.draw(0..3, 0..1);
        self.copies.set(self.copies.get() + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A swimmer rides the waves, up and down and never in a jump; one on
    /// land, deep under or in sheltered water does not.
    #[test]
    fn a_swimmer_rides_the_waves() {
        let eye = glam::Vec3::new(25_215.0, 62.0, 16_590.0);
        let sea = |open: u8, level| Sea { strength: 1.0, toward: [0.8, 0.6], level, open: Box::new([open; SEA_CELLS * SEA_CELLS]) };
        let at = |under: f32| glam::Vec3::new(25_225.0, 50.0 - under, 16_600.0);
        let s = sea(255, Some(50.0));
        let ride: Vec<f32> = (0..600).map(|k| s.lift(at(1.5), eye, k as f64 / 30.0)).collect();
        let (low, high) = ride.iter().fold((9.0f32, -9.0f32), |(l, h), &v| (l.min(v), h.max(v)));
        assert!(low < -0.2 && high > 0.6 && high < 3.0, "from {low} to {high}");
        assert!(ride.windows(2).all(|w| (w[1] - w[0]).abs() < 0.15), "a jump");
        for (what, v) in [("on land", s.lift(at(-1.0), eye, 3.0)), ("deep", s.lift(at(9.0), eye, 3.0)), ("sheltered", sea(0, Some(50.0)).lift(at(1.5), eye, 3.0)), ("no water known", sea(255, None).lift(at(1.5), eye, 3.0)), ("the eye at the water", s.lift(at(1.5), glam::Vec3::new(25_215.0, 50.3, 16_590.0), 3.0))] {
            assert_eq!(v, 0.0, "{what}");
        }
    }

    #[test]
    fn the_copy_is_the_window_s_size_or_halved_past_it() {
        assert_eq!(Capture::size_for((1280, 720)), (1280, 720));
        assert_eq!(Capture::size_for((2560, 1440)), (2560, 1440));
        // Render Scale x2 and x4 of a 1080p window: the window's again
        assert_eq!(Capture::size_for((3840, 2160)), (1920, 1080));
        assert_eq!(Capture::size_for((7680, 4320)), (1920, 1080));
        assert_eq!(Capture::size_for((0, 0)), (1, 1));
        assert_eq!(Capture::size_for((2561, 10)), (1281, 5));
    }

    /// Traced Reflections' module (the traced receivers' text, its
    /// structure giving a hit's vertices back, the water's entry points
    /// with the traced ray in place of the screen's) as naga takes it with
    /// ray queries; and the plain traced one still calls the screen's ray.
    #[test]
    fn the_traced_reflections_module_validates() {
        use wgpu::naga::{self, valid::Capabilities};
        let receivers = crate::rt::receivers_wgsl_in(false).expect("the traced receivers");
        let text = traced_source(&crate::rt::vertex_return(&receivers).expect("one structure")).expect("one call");
        assert!(text.starts_with("enable wgpu_ray_query_vertex_return;"), "the directive first");
        assert!(text.contains("water_traced_reflection(rel, n, reflected, length(rel))") && !text.contains(SCREEN_RAY), "the traced ray in its place");
        assert!(text.contains("acceleration_structure<vertex_return>"));
        let plain = lit_source(&receivers, true);
        assert!(plain.contains(SCREEN_RAY) && !plain.contains("fn water_traced_reflection"));
        for (name, src) in [("traced", text), ("plain", plain)] {
            let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), Capabilities::RAY_QUERY | Capabilities::RAY_HIT_VERTEX_POSITION)
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
        }
        // the water's group 3: its top level gives the hit's vertices back
        // only while the reflections are traced
        let tlas = |rf| crate::rt::water_entries(rf).into_iter().find(|e| e.binding == 1).map(|e| e.ty);
        assert_eq!(tlas(true), Some(wgpu::BindingType::AccelerationStructure { vertex_return: true }));
        assert_eq!(tlas(false), Some(wgpu::BindingType::AccelerationStructure { vertex_return: false }));
    }

    /// Every water module as naga takes it, and as a page's WebGL2 is
    /// handed it (GLSL ES 3.00): the PS2's, and the lit ones' over lit.rs's,
    /// Sun Shadows' and Light Shadows' (alone and with the sun's) texts.
    #[test]
    fn the_water_modules_parse_and_validate() {
        use wgpu::naga::{self, back::glsl};
        use crate::lightshadow::Filter;
        let mut sources = vec![("ps2".to_string(), PS2_WGSL.to_string())];
        sources.push(("lit".into(), lit_source(crate::lit::LIT_WGSL, false)));
        sources.push(("sun".into(), lit_source(&crate::sunshadow::receivers_wgsl().unwrap(), true)));
        for filter in [Filter::Wide, Filter::Narrow, Filter::One] {
            sources.push((format!("points {filter:?}"), lit_source(&crate::lightshadow::receivers_wgsl(false, filter).unwrap(), false)));
            sources.push((format!("both {filter:?}"), lit_source(&crate::lightshadow::receivers_wgsl(true, filter).unwrap(), true)));
        }
        sources.push(("copy".into(), include_str!("water_copy.wgsl").into()));
        for (name, src) in sources {
            let module = naga::front::wgsl::parse_str(&src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(&src)));
            let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {e:?}"));
            let options = glsl::Options {
                version: glsl::Version::Embedded { version: 300, is_webgl: true },
                writer_flags: glsl::WriterFlags::ADJUST_COORDINATE_SPACE | glsl::WriterFlags::FORCE_POINT_SIZE,
                binding_map: Default::default(),
                zero_initialize_workgroup_memory: true,
            };
            assert!(!module.entry_points.is_empty(), "{name}: no entry points");
            for ep in &module.entry_points {
                let pipeline = glsl::PipelineOptions { shader_stage: ep.stage, entry_point: ep.name.clone(), multiview: None };
                let mut text = String::new();
                glsl::Writer::new(&mut text, &module, &info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default())
                    .and_then(|mut w| w.write().map(|_| ()))
                    .unwrap_or_else(|e| panic!("{name} {}: {e:?}", ep.name));
                assert!(text.starts_with("#version 300 es"), "{name} {}", ep.name);
            }
        }
    }
}
