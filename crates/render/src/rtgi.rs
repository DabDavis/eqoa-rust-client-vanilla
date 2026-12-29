//! Traced Light (`rt::Gi`, the options' Extended > Lighting; off unless
//! chosen, only with Ray Tracing, and only on a device that gives a hit's
//! vertices back): the light that fills a scene traced, not only the sun's
//! shadows.
//!
//! The receivers draw the frame forward as before. After its opaque half
//! (where the Ambient Occlusion runs) a compute pass reads the frame's depth
//! at a half size and sends one ray from each texel's surface (`rtgi.wgsl`):
//! Sky Light asks how much of the sky a short ray sees, Bounce Light the
//! light that comes back along it (the sky's, or what it met lit by the sun,
//! a lamp and the light already gathered there). That is added to each
//! texel's history (last frame's, at where its surface was then), up to 24
//! frames of a still view, and blurred three times without crossing an edge
//! of depth or normal. The next frame's receivers read the last of these at
//! where each fragment was (`gi.wgsl`): a frame late, which a light that is
//! itself a running average of frames does not show.
//!
//! The receivers' texture is made once at the largest half size
//! ([`MAX`]): their bind group names it, and a group's bundles hold the
//! bind group, so a new size changes only the part of it in use. The rest is
//! made at the frame's half size, again at a new one.
//!
//! Bounce Light's dark places (`rt::Dark`, the options' Dark Places) ride
//! along the same ray: whether it ran a few steps clear, went up, and met
//! nothing there (the sky). Those shares are gathered and blurred beside the
//! light, with its history and weights, into a second receivers' texture
//! (`open_view`): the painted fill takes them for each spot. Once a frame a
//! small pass (`adapt`) reads how much of the frame sees no sky and moves the
//! eye a step toward it, kept in that texture's last row ([`EYE_ROW`]): the
//! torches' exposure indoors takes it for the whole frame. The same pass
//! keeps the frame's light by the way its surfaces face, in that row too:
//! what a turn brings into view, outside the frame before, has no light of
//! its own to read, and takes that (the strip at the view's edge blended
//! into it from the light there).
//!
//! Off, nothing here is made, and the receivers are the ones they were.

use crate::View;
use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3};
use std::cell::{Cell, RefCell};

/// The receivers' texture's size: the largest half size the passes run at
/// (a frame whose half is larger runs at a quarter).
pub(crate) const MAX: (u32, u32) = (2048, 1152);

/// The dark places' texture's row past `MAX` whose first texel holds how far
/// the eye is indoors (`rtgi.wgsl`'s `EYE_ROW`): no half size reaches it.
pub(crate) const EYE_ROW: u32 = MAX.1;

/// The eye's texels in that row (`rtgi.wgsl`'s `EYE_TEXELS`): the eye, then
/// the frame's light round it by the way a surface faces (six ways and all
/// alike) and the dark places' shares the same way, for what a turn brings
/// into view (`gi.wgsl`'s `gi_round`).
pub(crate) const EYE_TEXELS: u32 = 15;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// `rtgi.wgsl`'s `Gi`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    inverse: [[f32; 4]; 4],
    prev: [[f32; 4]; 4],
    moved: [f32; 4],
    size: [f32; 4],
    params: [f32; 4],
    sun_dir: [f32; 4],
    sun: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    eye_off: [f32; 4],
    dark: [f32; 4],
    lamps: [f32; 4],
    focus: [f32; 4],
}

/// The eye's pass among `Passes::pipelines` (one group a frame).
const ADAPT: usize = 4;

/// The passes among `Passes::pipelines` from which on the lamps' shadows'
/// own (`lamp_temporal`, `lamp_blur1`, `lamp_blur2`): run only while Light
/// Shadows are traced.
const LAMPS: usize = 6;

/// The receivers' module for Traced Light: `gi.wgsl`'s `gi_colour` in
/// place of the fragment's colour line, Sky Light's `gi_base` for the
/// painted light in `shade`, and the triangle's own normal taken at the
/// fragment's top (before its discard: derivatives want uniform flow).
/// `None` if a line is not there once.
pub(crate) fn receivers_wgsl(text: &str) -> Option<String> {
    const LINE: &str = crate::rt::COLOUR;
    const BASE: &str = "var light = i.base.rgb;";
    const TOP: &str = "fn lit_fragment(i: LitOut, baked: bool) -> vec4<f32> {";
    if [LINE, BASE, TOP].iter().any(|l| text.matches(l).count() != 1) {
        return None;
    }
    let t = text
        .replace(LINE, "    var rgb = gi_colour(i, t, baked, gi_gn, surface);\n")
        .replace(BASE, "var light = gi_base(i);")
        .replace(TOP, &format!("{TOP}\n    let gi_gn = cross(dpdx(i.rel), dpdy(i.rel));"));
    Some(format!("{t}\n{}", crate::lf(include_str!("gi.wgsl"))))
}

/// The passes' textures at one half size, and their bind groups.
struct Targets {
    size: (u32, u32),
    shift: u32,
    depth: wgpu::TextureView,
    _textures: Vec<wgpu::Texture>,
    /// by the frame's parity: trace, temporal, the first two blurs, the
    /// eye, the last blur, the lamps' three; Bounce Light's (its history
    /// temporal's own)
    groups: [[wgpu::BindGroup; 9]; 2],
    /// the same for Sky Light, its history the first blur's as it was (its
    /// open share blurred as before, so Sky Light is as it was)
    sky_groups: [[wgpu::BindGroup; 9]; 2],
}

/// Traced Light's passes and textures (`rt::Rt::gi`).
pub(crate) struct GiGpu {
    device: wgpu::Device,
    /// what the receivers read (`gi.wgsl`'s `gi_irr`): `MAX` large, the
    /// part in use the half size
    _irr: wgpu::Texture,
    pub(crate) irr_view: wgpu::TextureView,
    /// the dark places' shares the receivers read beside it (`gi.wgsl`'s
    /// `gi_dark`): the same size, and a row more for the eye (`EYE_ROW`)
    _open: wgpu::Texture,
    pub(crate) open_view: wgpu::TextureView,
    /// the fixed lamps' shadows the receivers read (`gi.wgsl`'s `gi_lamps`):
    /// of their light at each spot, the share that comes past what stands in
    /// the way, each colour's, gathered and blurred (`rtgi.wgsl`'s
    /// `soft_lamps`); `MAX` large, w each texel's depth
    _lamps: wgpu::Texture,
    pub(crate) lamps_view: wgpu::TextureView,
    /// whether the last run made them (Light Shadows traced then)
    lamps_made: Cell<bool>,
    /// how far the eye is indoors and the light round it, this frame's
    /// (`EYE_TEXELS`), copied into `open`'s eye row by the last blur
    _eye: wgpu::Texture,
    eye_view: wgpu::TextureView,
    /// `None` on a device that gives no hit's vertices back: no pass runs
    passes: Option<Passes>,
    uniform: wgpu::Buffer,
    none: wgpu::TextureView,
    sink: wgpu::TextureView,
    /// a second (the moments' write where a pass writes none, beside `sink`)
    sink2: wgpu::TextureView,
    targets: RefCell<Option<Targets>>,
    /// the frame's size and Render Scale (`note`), for the next run
    frame: Cell<Option<(u32, u32, u32)>>,
    /// whether the frame being drawn is the world's (not a window's 3D)
    pub(crate) main: Cell<bool>,
    /// `note` called for the next draw (`take`): not the loading screen's
    armed: Cell<bool>,
    /// the eye less the structure's origin and the sun's strength, as the
    /// receivers' uniform has them this frame
    eye_off: Cell<[f32; 4]>,
    /// the last run's view-projection relative to its eye, its eye, its
    /// half size and shift
    last: Cell<Option<(DMat4, DVec3, (u32, u32), u32)>>,
    /// the last run's time (the renderer's, seconds), for the eye's step
    last_time: Cell<Option<f32>>,
    runs: Cell<u32>,
}

struct Passes {
    layout0: wgpu::BindGroupLayout,
    layout1: wgpu::BindGroupLayout,
    /// trace, temporal, atrous1, atrous2, adapt (one group), atrous4; the
    /// lamps' shadows' (`LAMPS` on): lamp_temporal, lamp_blur1, lamp_blur2
    pipelines: [wgpu::ComputePipeline; 9],
    /// group 0, made at the first run (the lights' buffer is the Dynamic
    /// Lighting's, named then)
    group0: RefCell<Option<(wgpu::Buffer, wgpu::BindGroup)>>,
}

fn texture(device: &wgpu::Device, label: &str, (width, height): (u32, u32), storage: bool) -> wgpu::Texture {
    let mut usage = wgpu::TextureUsages::TEXTURE_BINDING;
    if storage {
        usage |= wgpu::TextureUsages::STORAGE_BINDING;
    }
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage,
        view_formats: &[],
    })
}

/// The half size's shift for a frame `height` lines tall drawn at Render
/// Scale `k` (as the Ambient Occlusion's: a half of the window's, a quarter
/// past 1,440 lines), more until it fits `MAX`.
fn shift(size: (u32, u32), k: u32) -> u32 {
    let k = k.max(1);
    let mut s = if size.1 / k > 1440 { 2 } else { 1 } + k.ilog2();
    while size.0.div_ceil(1 << s) > MAX.0 || size.1.div_ceil(1 << s) > MAX.1 {
        s += 1;
    }
    s
}

impl GiGpu {
    pub(crate) fn new(device: &wgpu::Device) -> GiGpu {
        let irr = texture(device, "traced light", MAX, true);
        let irr_view = irr.create_view(&Default::default());
        let open = texture(device, "traced light dark places", (MAX.0, EYE_ROW + 1), true);
        let open_view = open.create_view(&Default::default());
        let lamps = texture(device, "traced light lamps", MAX, true);
        let lamps_view = lamps.create_view(&Default::default());
        let eye = texture(device, "traced light eye", (EYE_TEXELS, 1), true);
        let eye_view = eye.create_view(&Default::default());
        let none = texture(device, "traced light none", (1, 1), false).create_view(&Default::default());
        let sink = texture(device, "traced light sink", (1, 1), true).create_view(&Default::default());
        let sink2 = texture(device, "traced light sink 2", (1, 1), true).create_view(&Default::default());
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("traced light"),
            size: size_of::<Uniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let passes = crate::rt::gi_supported(device).then(|| Passes::new(device));
        GiGpu {
            device: device.clone(),
            _irr: irr,
            irr_view,
            _open: open,
            open_view,
            _lamps: lamps,
            lamps_view,
            lamps_made: Default::default(),
            _eye: eye,
            eye_view,
            passes,
            uniform,
            none,
            sink,
            sink2,
            targets: Default::default(),
            frame: Default::default(),
            main: Cell::new(true),
            armed: Default::default(),
            eye_off: Default::default(),
            last: Default::default(),
            last_time: Default::default(),
            runs: Default::default(),
        }
    }

    /// The frame about to be drawn (`Renderer::note_frame`): its size and
    /// Render Scale.
    pub(crate) fn note(&self, size: (u32, u32), k: u32) {
        self.frame.set(Some((size.0.max(1), size.1.max(1), k.max(1))));
        self.armed.set(true);
    }

    /// The receivers' part of their uniform (`rt::Rt::uniform`): last
    /// frame's light there to read where this frame is the world's and the
    /// last run was at its half size; where it was, and its size.
    pub(crate) fn receivers_uniform(&self, u: &mut crate::rt::Uniform, view: &View) {
        self.eye_off.set([u.eye_off[0], u.eye_off[1], u.eye_off[2], u.params[0]]);
        let Some((vp, eye, small, s)) = self.last.get() else { return };
        // the eye's place, there since the first run (whatever the size,
        // whichever frame: a window's figure sees as the world's eye does)
        if self.passes.is_some() {
            u.gi_size[3] = EYE_ROW as f32;
        }
        let fits =self.frame.get().is_some_and(|(w, h, k)| {
            let now = shift((w, h), k);
            now == s && (w.div_ceil(1 << now), h.div_ceil(1 << now)) == small
        });
        if !self.main.get() || !fits || self.passes.is_none() {
            return;
        }
        u.gi[3] = 1.0;
        let (w, h, _) = self.frame.get().unwrap_or_default();
        u.gi_size = [w as f32, h as f32, (1u32 << s) as f32, EYE_ROW as f32];
        u.prev = vp.as_mat4().to_cols_array_2d();
        let moved = (view.eye.as_dvec3() - eye).as_vec3();
        u.moved = [moved.x, moved.y, moved.z, 0.0];
    }

    /// Whether the receivers' lamps' shadows were made by the last run
    /// (`sunrt.wgsl`'s `lamps.w`, with `gi.w`: there to read).
    pub(crate) fn lamps_made(&self) -> bool {
        self.lamps_made.get()
    }

    /// Whether the device runs the passes (it gives the hit's vertices).
    pub(crate) fn runs(&self) -> bool {
        self.passes.is_some()
    }

    /// Whether this draw runs the passes: the device can, the frame is the
    /// world's and `note` was called for it since the last draw. Takes the
    /// note: the next draw needs one of its own.
    pub(crate) fn take(&self) -> bool {
        self.armed.replace(false) && self.passes.is_some() && self.frame.get().is_some() && self.main.get()
    }

    /// The passes over the frame's opaque half (`depth`): `rel` is the
    /// frame's view-projection relative to the eye, `lights` the Dynamic
    /// Lighting's buffer, `gi` the settings, `time` the renderer's (seconds:
    /// the eye moves by the time passed, a sixtieth where none is told, as a
    /// shot's frames all at one time). With Light Shadows traced (`rt`'s
    /// `lamps`, Sun Shadows' this frame) the fixed lamps' shadows are made
    /// too.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn run(&self, rt: &crate::rt::Rt, encoder: &mut wgpu::CommandEncoder, queue: &wgpu::Queue, depth: &wgpu::TextureView, lights: &wgpu::Buffer, rel: DMat4, view: &View, gi: &crate::rt::Gi, time: f32, focus: Option<glam::Vec3>) {
        let Some(p) = &self.passes else { return };
        let lamps = rt.lamps.get();
        let Some((w, h, k)) = self.frame.get() else { return };
        let inverse = rel.inverse();
        if !inverse.is_finite() {
            return;
        }
        let s = shift((w, h), k);
        let small = (w.div_ceil(1 << s), h.div_ceil(1 << s));
        {
            let mut t = self.targets.borrow_mut();
            if !t.as_ref().is_some_and(|t| t.size == (w, h) && t.shift == s && t.depth == *depth) {
                // a new size starts the history again (its textures are new);
                // a new depth texture alone (a shot's, each frame) does not
                let keep = t.take().filter(|t| t.size == (w, h) && t.shift == s).map(|t| t._textures);
                *t = Some(Targets::new(&self.device, p, self, depth, (w, h), s, small, keep));
            }
        }
        {
            let mut g0 = p.group0.borrow_mut();
            if !g0.as_ref().is_some_and(|(b, _)| b == lights) {
                let tlas = rt.tlas.borrow();
                let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("traced light"),
                    layout: &p.layout0,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: tlas.as_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: self.uniform.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 2, resource: rt.geo.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 3, resource: rt.uv.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 4, resource: rt.mask.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 5, resource: lights.as_entire_binding() },
                    ],
                });
                *g0 = Some((lights.clone(), bg));
            }
        }
        let last = self.last.get().filter(|l| l.2 == small && l.3 == s);
        let (prev, moved) = match last {
            Some((vp, eye, _, _)) => (vp.as_mat4().to_cols_array_2d(), {
                let m = (view.eye.as_dvec3() - eye).as_vec3();
                [m.x, m.y, m.z, 1.0]
            }),
            None => (glam::Mat4::IDENTITY.to_cols_array_2d(), [0.0; 4]),
        };
        let off = self.eye_off.get();
        let l = gi.light;
        let (zenith, horizon, _) = crate::rt::daylight(view, &l);
        let lin = |c: glam::Vec3| glam::Vec3::new(c.x.max(0.0).powf(2.2), c.y.max(0.0).powf(2.2), c.z.max(0.0).powf(2.2));
        let sun = lin(view.sun) * l.sun;
        let dir = view.sun_dir.normalize_or(glam::Vec3::NEG_Y);
        let runs = self.runs.get();
        let dt = self.last_time.replace(Some(time)).map(|t| time - t).filter(|d| *d > 0.0 && *d <= 1.0).unwrap_or(1.0 / 60.0);
        let u = Uniform {
            inverse: inverse.as_mat4().to_cols_array_2d(),
            prev,
            moved,
            size: [w as f32, h as f32, small.0 as f32, small.1 as f32],
            // the mode, and the debug view in tens
            params: [(gi.mode as u32 + 10 * gi.debug.min(9)) as f32, gi.radius.clamp(0.5, 64.0), (runs % 65_536) as f32, s as f32],
            sun_dir: [dir.x, dir.y, dir.z, off[3]],
            sun: [sun.x, sun.y, sun.z, l.points],
            zenith: [zenith.x * l.sky, zenith.y * l.sky, zenith.z * l.sky, l.reach],
            horizon: [horizon.x * l.sky, horizon.y * l.sky, horizon.z * l.sky, l.emissive],
            eye_off: [off[0], off[1], off[2], dt],
            // the torches' lamps follow the eye (`lamp_boost`); the exposure
            // outdoors, at most indoors and the eye's key, as `gi.wgsl`'s
            // `gi_exposure` (the personal light's taken off: `own_boost`)
            dark: [if gi.mode == crate::rt::GiMode::Bounce && gi.indoor > 0.0 { 1.0 } else { 0.0 }, l.exposure, gi.indoor.max(0.0), gi.key.max(0.0)],
            // Light Shadows traced: the lamps' shadows made here (`soft_lamps`),
            // the lights inside a model's box (a bit each, whole in a float),
            // and whether the last run made them (their history there)
            lamps: [if lamps.0 { 1.0 } else { 0.0 }, (lamps.1 & 0xFFFF) as f32, if self.lamps_made.get() { 1.0 } else { 0.0 }, 0.0],
            // where the camera looks from (`Renderer::set_camera_focus`), in
            // the structure's space as the eye is: `adapt` holds the eye
            // while something solid stands between them
            focus: focus.map_or([0.0; 4], |f| {
                let o = f - view.eye;
                [off[0] + o.x, off[1] + o.y, off[2] + o.z, 1.0]
            }),
        };
        crate::pieces::write(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
        let t = self.targets.borrow();
        let Some(t) = t.as_ref() else { return };
        let g0 = p.group0.borrow();
        let Some((_, g0)) = g0.as_ref() else { return };
        let parity = (runs & 1) as usize;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("traced light"), timestamp_writes: None });
        pass.set_bind_group(0, g0, &[]);
        let groups = (small.0.div_ceil(8), small.1.div_ceil(8), 1);
        let set = if gi.mode == crate::rt::GiMode::Sky { &t.sky_groups } else { &t.groups };
        for (k, (pipeline, group)) in p.pipelines.iter().zip(&set[parity]).enumerate() {
            if k >= LAMPS && !lamps.0 {
                break;
            }
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, group, &[]);
            // the eye's pass (`adapt`) one group, reading the frame at a few
            // places; the rest a texel each
            let (x, y, z) = if k == ADAPT { (1, 1, 1) } else { groups };
            pass.dispatch_workgroups(x, y, z);
        }
        drop(pass);
        self.lamps_made.set(lamps.0);
        self.last.set(Some((rel, view.eye.as_dvec3(), small, s)));
        self.runs.set(runs.wrapping_add(1));
    }
}

impl Passes {
    fn new(device: &wgpu::Device) -> Passes {
        let cs = wgpu::ShaderStages::COMPUTE;
        let storage = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let layout0 = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("traced light"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: cs, ty: wgpu::BindingType::AccelerationStructure { vertex_return: true }, count: None },
                crate::uniform_entry(1, cs),
                storage(2),
                storage(3),
                storage(4),
                crate::uniform_entry(5, cs),
            ],
        });
        let read = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
            count: None,
        };
        let write = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: FORMAT, view_dimension: wgpu::TextureViewDimension::D2 },
            count: None,
        };
        // 7: the dark places' shares coming in (the second written at 6); 8
        // and 9 the light's moments coming in and going out
        let layout1 = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("traced light textures"),
            entries: &[read(0), read(1), read(2), read(3), read(4), write(5), write(6), read(7), read(8), write(9)],
        });
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("traced light"), source: wgpu::ShaderSource::Wgsl(include_str!("rtgi.wgsl").into()) });
        let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor { label: Some("traced light"), bind_group_layouts: &[Some(&layout0), Some(&layout1)], immediate_size: 0 });
        let pipeline = |entry: &str| {
            crate::kept::compute_pipeline(device, &wgpu::ComputePipelineDescriptor {
                label: Some("traced light"),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        Passes {
            pipelines: [
                pipeline("trace"),
                pipeline("temporal"),
                pipeline("atrous1"),
                pipeline("atrous2"),
                pipeline("adapt"),
                pipeline("atrous4"),
                pipeline("lamp_temporal"),
                pipeline("lamp_blur1"),
                pipeline("lamp_blur2"),
            ],
            layout0,
            layout1,
            group0: Default::default(),
        }
    }
}

impl Targets {
    /// `keep`: the textures of the last targets at this size (a new depth
    /// texture alone), kept with the history in them.
    #[allow(clippy::too_many_arguments)]
    fn new(device: &wgpu::Device, p: &Passes, g: &GiGpu, depth: &wgpu::TextureView, size: (u32, u32), shift: u32, small: (u32, u32), keep: Option<Vec<wgpu::Texture>>) -> Targets {
        // noisy, blurred once, blurred twice, history ×2, depth and normal
        // ×2; the dark places' shares accumulated, blurred, history ×2; the
        // light's moments ×2; the lamps' shadows noisy, history ×2, blurred
        // once
        let textures = keep.filter(|k| k.len() == 17).unwrap_or_else(|| {
            [
                "traced light noisy",
                "traced light gathered",
                "traced light blurred",
                "traced light history a",
                "traced light history b",
                "traced light surface a",
                "traced light surface b",
                "traced light shares gathered",
                "traced light shares blurred",
                "traced light shares history a",
                "traced light shares history b",
                "traced light moments a",
                "traced light moments b",
                "traced light lamps noisy",
                "traced light lamps history a",
                "traced light lamps history b",
                "traced light lamps blurred",
            ]
            .iter()
            .map(|l| texture(device, l, small, true))
            .collect()
        });
        let v: Vec<wgpu::TextureView> = textures.iter().map(|t| t.create_view(&Default::default())).collect();
        let (noisy, acc, tmp) = (&v[0], &v[1], &v[2]);
        let (hist, gbuf) = ([&v[3], &v[4]], [&v[5], &v[6]]);
        let (oacc, otmp, ohist) = (&v[7], &v[8], [&v[9], &v[10]]);
        let mom = [&v[11], &v[12]];
        let (lnoisy, lhist, ltmp) = (&v[13], [&v[14], &v[15]], &v[16]);
        // `reads` 1 to 4, the shares coming in (7), the two written (5, 6),
        // the moments coming in (8) and going out (9)
        let group = |reads: [&wgpu::TextureView; 4], shares: &wgpu::TextureView, out0: &wgpu::TextureView, out1: &wgpu::TextureView, moments: (&wgpu::TextureView, &wgpu::TextureView)| {
            let tv = |binding, view| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("traced light textures"),
                layout: &p.layout1,
                entries: &[tv(0, depth), tv(1, reads[0]), tv(2, reads[1]), tv(3, reads[2]), tv(4, reads[3]), tv(5, out0), tv(6, out1), tv(7, shares), tv(8, moments.0), tv(9, moments.1)],
            })
        };
        let none = &g.none;
        let no_moments = (none, &g.sink2);
        let groups = [0usize, 1].map(|c| {
            let q = 1 - c;
            let read_moments = (mom[c], &g.sink2);
            [
                // the trace: the noisy light, its shares in its w; the eye
                // (the torches' lamps follow it)
                group([&g.irr_view, &g.open_view, none, none], none, noisy, gbuf[c], (none, lnoisy)),
                // the light gathered into its history (the frames' own, not
                // blurred), with its moments
                group([noisy, hist[q], gbuf[c], gbuf[q]], ohist[q], hist[c], oacc, (mom[q], mom[c])),
                // the first blur: the shares' history (theirs blurred once)
                group([hist[c], none, gbuf[c], none], oacc, acc, ohist[c], read_moments),
                group([acc, none, gbuf[c], none], ohist[c], tmp, otmp, read_moments),
                // the eye: the shares and the light blurred twice, last
                // frame's eye, the surfaces (the light round the eye by the
                // way they face)
                group([otmp, &g.open_view, tmp, gbuf[c]], none, &g.eye_view, &g.sink, no_moments),
                // the last blur, and this frame's eye into its row
                group([tmp, &g.eye_view, gbuf[c], none], otmp, &g.irr_view, &g.open_view, read_moments),
                // the lamps' shadows: gathered into their history, blurred
                // twice into the receivers'
                group([lnoisy, lhist[q], gbuf[c], gbuf[q]], none, lhist[c], &g.sink, no_moments),
                group([lhist[c], none, gbuf[c], none], none, ltmp, &g.sink, no_moments),
                group([ltmp, none, gbuf[c], none], none, &g.lamps_view, &g.sink, no_moments),
            ]
        });
        // Sky Light: temporal into `acc`, the first blur's the history
        let sky_groups = [0usize, 1].map(|c| {
            let q = 1 - c;
            let read_moments = (mom[c], &g.sink2);
            [
                group([&g.irr_view, &g.open_view, none, none], none, noisy, gbuf[c], (none, lnoisy)),
                group([noisy, hist[q], gbuf[c], gbuf[q]], ohist[q], acc, oacc, (mom[q], mom[c])),
                group([acc, none, gbuf[c], none], oacc, hist[c], ohist[c], read_moments),
                group([hist[c], none, gbuf[c], none], ohist[c], tmp, otmp, read_moments),
                group([otmp, &g.open_view, tmp, gbuf[c]], none, &g.eye_view, &g.sink, no_moments),
                group([tmp, &g.eye_view, gbuf[c], none], otmp, &g.irr_view, &g.open_view, read_moments),
                // the lamps' shadows: gathered into their history, blurred
                // twice into the receivers'
                group([lnoisy, lhist[q], gbuf[c], gbuf[q]], none, lhist[c], &g.sink, no_moments),
                group([lhist[c], none, gbuf[c], none], none, ltmp, &g.sink, no_moments),
                group([ltmp, none, gbuf[c], none], none, &g.lamps_view, &g.sink, no_moments),
            ]
        });
        Targets { size, shift, depth: depth.clone(), _textures: textures, groups, sky_groups }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The uniform as rtgi.wgsl declares it: two matrices and eleven vectors.
    #[test]
    fn the_uniform_is_the_shaders() {
        assert_eq!(size_of::<Uniform>(), 2 * 64 + 11 * 16);
        assert!(include_str!("rtgi.wgsl").contains("    dark: vec4<f32>,\n    // Light Shadows traced") && include_str!("rtgi.wgsl").contains("    lamps: vec4<f32>,\n    // where the camera looks from"));
        assert!(include_str!("rtgi.wgsl").contains("    focus: vec4<f32>,\n};"));
    }

    /// The eye's row is the shader's, past every half size the passes run
    /// at (`shift` keeps them within `MAX`).
    #[test]
    fn the_eye_row_is_past_the_frame() {
        assert!(include_str!("rtgi.wgsl").contains(&format!("const EYE_ROW: i32 = {EYE_ROW};")));
        assert!(include_str!("rtgi.wgsl").contains(&format!("const EYE_TEXELS: i32 = {EYE_TEXELS};")));
        for size in [(1920, 1080), (2560, 1440), (3840, 2160), (5120, 1440), (7680, 4320)] {
            let s = shift(size, 1);
            assert!(size.1.div_ceil(1 << s) <= EYE_ROW, "{size:?}");
        }
    }

    /// A half of the window, a quarter past 1,440 lines, a Render Scale's
    /// frame as much smaller again, and never past `MAX`.
    #[test]
    fn the_half_size() {
        assert_eq!((shift((1920, 1080), 1), shift((2560, 1440), 1), shift((3840, 2160), 1)), (1, 1, 2));
        assert_eq!(shift((3840, 2160), 2), 2);
        assert_eq!(shift((5120, 1440), 1), 2, "a half 2,560 wide is past MAX");
    }

    /// The passes' module and the receivers with Traced Light parse and
    /// validate (naga, every capability: the ray queries), no device needed.
    #[test]
    fn the_shaders_validate() {
        use wgpu::naga;
        let check = |name: &str, src: &str| {
            let module = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
        };
        check("rtgi.wgsl", include_str!("rtgi.wgsl"));
        let text = crate::rt::enabled(&crate::rt::traced_lit(&[include_str!("shader.wgsl"), &crate::sunshadow::shadowed_lit(include_str!("lit.wgsl")).unwrap(), include_str!("sunrt.wgsl")].join("\n")).unwrap());
        check("the receivers", &receivers_wgsl(&text).expect("the lines are there"));
    }

    /// No traced shader takes a unit of a hit's placed normal unchecked: a
    /// sliver of a triangle has none once placed, and its unit is no number
    /// on an AMD Radeon, which blacked out Bounce Light (`rtgi.wgsl`'s
    /// `placed_normal`, Live petition 5951). The trace keeps a light that is
    /// no number out of the history.
    #[test]
    fn a_hits_normal_is_checked_once_placed() {
        for (name, src) in [("rtgi.wgsl", include_str!("rtgi.wgsl")), ("look.wgsl", include_str!("look.wgsl")), ("waterrt.wgsl", include_str!("waterrt.wgsl"))] {
            assert!(src.contains("object_to_world"), "{name}");
            assert!(!src.contains("normalize(c.object_to_world"), "{name}: a placed normal's unit unchecked");
        }
        let rtgi = include_str!("rtgi.wgsl");
        assert_eq!(rtgi.matches("placed_normal(c.object_to_world").count(), 2, "closest and surface");
        assert!(rtgi.contains("    if (!finite3(l)) {\n        l = vec3<f32>(0.0);\n    }\n    // w the bits"));
    }

    /// The receivers' lines are there to change, once each.
    #[test]
    fn the_receivers_take_traced_light() {
        let text = crate::rt::enabled(&crate::rt::traced_lit(&[include_str!("shader.wgsl"), &crate::sunshadow::shadowed_lit(include_str!("lit.wgsl")).unwrap(), include_str!("sunrt.wgsl")].join("\n")).unwrap());
        let t = receivers_wgsl(&text).expect("the lines are there");
        assert!(t.contains("var rgb = gi_colour(i, t, baked, gi_gn, surface);") && t.contains("var light = gi_base(i);") && t.contains("fn gi_fetch"));
    }
}
