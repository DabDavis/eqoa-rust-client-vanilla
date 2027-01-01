//! Light Shadows (the options' Extended > Lighting, which work only with
//! Dynamic Lighting on; off unless chosen): the point lights' light stopped
//! by what stands between a surface and the light, as Sun Shadows stop the
//! sun's (`sunshadow`). Dynamic Lighting's lights (`lit`: the fires, the
//! personal light over the player, the spells' and the glowing weapons')
//! light through everything, walls and bodies alike, as the strip programs'
//! one point light does on a PS2; with these, a character standing by a
//! brazier casts a shadow away from it.
//!
//! A light's shadow map is a cube round it (six faces, each a 90° view along
//! a world axis widened by [`GUARD`] texels each side, so the filter's taps
//! never leave the face they are looked up in), [`map_size`] a side, layers
//! of a 2D depth array (a cube array is not a WebGL2 texture). The frame
//! shadows the [`slots`] most important of its lights: by brightness times
//! reach over distance from the eye, as `eqoa`'s `lights::choose` ranks them
//! (by reach over distance) times how bright each is; a light holding a
//! map keeps it until another's rank passes its by [`HOLD`], and when a map
//! changes hands the leaving light's shadow fades out over [`FADE`] before
//! the coming one's fades in (the budget is never passed), so a shadow never
//! comes or goes in a frame. A light new to the frame's lights brings its
//! shadow with it.
//!
//! The maps are drawn from what the frame draws, as Sun Shadows' are: every
//! opaque layer of a material whose first layer is opaque, both faces, a
//! vertex turned from the light put back [`BACK_PUSH`] along its ray; not the
//! radial flora, the sky, nor any blended layer, particle, billboard, fan,
//! plate or the HUD, nor a model cleared of casting (`GpuModel::casts`: a
//! Wisp's). What does not move (the zones' groups, but their
//! animated props) is drawn once into a cache of each map ([`Points`]'s
//! `cache` array) once its light has stood still a moment ([`SETTLE`]), and
//! again only when a zone within its reach comes or goes; each frame a face
//! that holds a mover (a character, what it holds, a prop) is copied from the
//! cache (natively by the GPU's copy; on GL and in a page by a pass that
//! writes the cache's depth: wgpu's GL backend copies a texture through a
//! colour attachment, which a depth texture cannot be) and the movers drawn
//! over it. A light that moves (the personal light as the player walks, a
//! spell's) is drawn whole every frame. A zone's members are culled by each
//! instance's box against the light's sphere and each face; its terrain (one
//! instance the zone's size) by its chunks' boxes against each face
//! (`Member::chunks`), and an animated prop (one member a kind of prop, its
//! instances all over the zone) instance by instance (`Member::posed_each`),
//! so a face holds a prop only where one of them is and draws only those. A
//! face leaves out only what would draw nothing in it: the maps are the same
//! texel for texel.
//!
//! What does not move and is nearer a light than [`NEAR`] casts nothing for
//! it (a torch's own stick, a lamp's housing round its flame); a mover is
//! never cut there (held on the near plane: petition 1591's helm floating up
//! to the lantern lost a square from its shadow's middle), nor does a body whose own box
//! holds the light (a spell's light inside its target). For the personal
//! light the body under it (the player's) casts into the face looking down
//! alone, what of it is `OWN_CLEAR` (lightcast.wgsl) under the light: its
//! shadow on the ground under it, a hovering body's too (a gargoyle's wings
//! round its lantern), and nothing beside or over the light.
//!
//! The receivers are Dynamic Lighting's pipelines with the point term
//! taking the light's visibility (`lightshadow.wgsl`), with the sun's map too
//! while Sun Shadows are on (one module for every frame: by night the sun's
//! strength is 0 there). The visibility is a tent of the map's texels round
//! the point ([`REACH`]), wide enough that a shadow's edge is soft and glides
//! as its light or its caster moves rather than stepping a texel at a time;
//! and a light of the moment's map stays where it was drawn while the light
//! sways about it ([`MOMENT_HOLD`]). Off (or with Dynamic Lighting off)
//! nothing here is made or run, and every frame is the build's before it,
//! byte for byte.

use crate::{Draw, GpuGroup, GpuModel, Material, Member, Renderer, View, lit, sunshadow};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

/// The most lights a frame shadows (the receivers' uniform holds this many):
/// every light Dynamic Lighting draws (`lit::MAX_LIGHTS`).
pub const MAX_SLOTS: usize = lit::MAX_LIGHTS;

/// How many lights a frame shadows at the options' Shadow Distance's game
/// value: natively 8 (the personal light and seven more), half that in a page
/// and on Android, where a phone's GPU pays for every comparison at every
/// fragment a light reaches.
pub fn slots() -> usize {
    if cfg!(any(target_arch = "wasm32", target_os = "android")) { 4 } else { 8 }
}

/// The most it shadows when the Shadow Distance is raised all the way: every
/// light Dynamic Lighting draws (natively 16, in a page and on Android 8).
pub fn most_slots() -> usize {
    if cfg!(any(target_arch = "wasm32", target_os = "android")) { MAX_SLOTS / 2 } else { MAX_SLOTS }
}

/// How many lights a frame shadows at `scale` times the game's Shadow
/// Distance (1 to 4): `slots()` at 1, `most_slots()` at 4, evenly between;
/// the more cast, the farther from the eye a light still casts.
pub fn slots_at(scale: f32) -> usize {
    let (lo, hi) = (slots(), most_slots());
    (lo + (((hi - lo) as f32) * ((scale - 1.0) / 3.0).clamp(0.0, 1.0)).round() as usize).min(hi)
}

/// A side of each face's map: 512 natively, a texel of 2 cm at 5 from the
/// light; 256 in a page and on Android.
pub fn map_size(device: &wgpu::Device) -> u32 {
    let want = if cfg!(any(target_arch = "wasm32", target_os = "android")) { 256 } else { 512 };
    want.min(device.limits().max_texture_dimension_2d)
}

/// The maps' format: 16 bits are enough over a light's reach (a depth step
/// of 1.2 cm at 20 from the light, under its texel there), and half the
/// memory of the frame's 32.
pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

/// Each face's near plane: what does not move and is nearer the light than
/// this along the face's axis casts nothing (a torch's stick, a lamp's
/// housing); a mover's vertex nearer than it is held on it (`lightcast.wgsl`'s
/// `vs_light_cast_mover`), so a mover's shadow is never cut.
pub const NEAR: f32 = 0.5;

/// The receivers' filter (`lightshadow.wgsl`): a tent of the map's texels
/// this many texels each way round the point, every texel within it by its
/// weight, two texels a bilinear comparison (natively 3: nine comparisons; in
/// a page and on Android 2: four), looked up from a point moved this many
/// texels off the surface along its normal (times the sine of the angle to
/// the light), so no texel of the tent finds the surface itself in front of
/// it. The shadow's edge is soft over about the reach, and moves as smoothly
/// as a light or a caster does: through the four comparisons half a texel
/// apart before it (a reach of 1.5) each texel that flipped as a light moved
/// by a hair moved the shadow a quarter of its depth at once, a row of them
/// along the map's grid half (a page's one comparison, all of it), so every
/// edge crawled a texel at a time under a moving light and showed the
/// texels' steps up close (the owner's "blocky and also jittery"); through
/// the tent a texel is at most a ninth, a row a third.
pub const REACH: f32 = if cfg!(any(target_arch = "wasm32", target_os = "android")) { 2.0 } else { 3.0 };

/// The texels each side of a face past its 90°: the filter's texels
/// ([`REACH`] round the point, half a texel more to their edges) stay
/// inside the face the point is looked up in.
pub const GUARD: f32 = REACH + 1.0;

/// Which filter the receivers take (`lightshadow.wgsl`, [`receivers_wgsl`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// The tent of radius 3, nine bilinear comparisons ([`WIDE`]): natively.
    Wide,
    /// The tent of radius 2, four ([`NARROW`]): a page on WebGPU, Android.
    Narrow,
    /// One bilinear comparison at the point ([`ONE`]), looked up from 1.5
    /// texels off the surface: a page on WebGL2, as every page drew them
    /// until the tent came (2026-11-10). WebGL2 is a browser with no WebGPU
    /// (Firefox off Windows, older Safari, a phone's Firefox), the slowest
    /// path the game has and often the weakest graphics; the morning the
    /// tent came its players' games stopped (the owner's "players say
    /// firefox webgl2 is crashing them"), and WebGL2 is given back the
    /// shader it ran before while the tent stays on WebGPU and natively.
    One,
}

impl Filter {
    /// The filter for a renderer on `device`: natively the wide tent, in a
    /// page and on Android the narrow one, and in a page on WebGL2 one
    /// comparison.
    pub fn for_device(device: &wgpu::Device) -> Filter {
        Self::of(cfg!(target_arch = "wasm32"), REACH < 3.0, crate::device_info(device).backend)
    }

    /// The filter in a page (`page`) or not, where the platform's tent is
    /// narrow (`narrow`: a page, Android), on `backend`.
    pub fn of(page: bool, narrow: bool, backend: wgpu::Backend) -> Filter {
        match (page && backend == wgpu::Backend::Gl, narrow) {
            (true, _) => Filter::One,
            (false, true) => Filter::Narrow,
            (false, false) => Filter::Wide,
        }
    }

    /// How many of the map's texels off the surface along its normal (times
    /// the sine of the angle to the light) a fragment looks its map up: the
    /// tent's reach ([`REACH`]), one comparison's 1.5.
    pub fn reach(self) -> f32 {
        match self {
            Filter::Wide => 3.0,
            Filter::Narrow => 2.0,
            Filter::One => 1.5,
        }
    }
}

/// How far a caster's vertex whose normal is turned from the light is put
/// back along its ray (as Sun Shadows' `BACK_PUSH`): the underside of a thin
/// thing does not shadow its own top, and a closed body still casts.
pub const BACK_PUSH: f32 = 0.5;

/// The most a placed thing whose own box holds a light may measure across
/// and still be that light's fixture, which casts nothing for it (`near`): a
/// street lamp's light sits at its halo's middle, inside its housing, whose
/// solid bottom plate filled the downward face's whole view and darkened the
/// ground under the lamp in that face's square (the owner's "the shadow
/// around the light shadows is square"). A building or a courtyard's walls
/// round their torches are larger, and cast.
pub const FIXTURE: f32 = 6.0;

/// How long, in seconds, a shadow takes to come or go when a map changes
/// hands (`eqoa`'s `lights::BUDGET_FADE`).
pub const FADE: f32 = 0.25;

/// How much a light holding a map is ranked over the rest: another takes
/// its place only past this many times its rank.
pub const HOLD: f32 = 1.5;

/// How far a light may move between frames and keep its map (its origin
/// stays where the map was drawn).
pub const STILL: f32 = 1e-3;

/// How far a light of the moment (`eqoa`'s `lights::Moment`: a held item's
/// glow, a spell's particles, at its particles' middle eased from frame to
/// frame) may wander from where its map was drawn before the map follows it,
/// on a leash this long: a glowing weapon swaying in an idle stance moved
/// its map by a few millimetres a frame, every edge it cast crawling a texel
/// at a time (a sway of 3 cm at 0.7 a second: 2,107 pixels of a 960x540
/// frame going back and forth three times or more in two seconds); held,
/// none. Its light is drawn where it is; its shadow is cast from no more
/// than this far off, and its particles' middle lags 0.2 s behind them as it
/// is.
pub const MOMENT_HOLD: f32 = 0.15;

/// The personal light's leash (`MOMENT_HOLD`'s): it rides the walk's place
/// 3 over the feet, which is still while the player stands; walking, its map
/// follows a centimetre behind.
pub const PERSONAL_HOLD: f32 = 0.01;

/// A light of the moment (its reach eased from frame to frame as its
/// particles spread and gather) has its map drawn this much past its reach,
/// and drawn again only when its reach passes the map's or falls under it by
/// this twice: not every frame its reach moves.
pub const ROOM: f32 = 1.1;

/// Where a map stays drawn from as its light moves: where it was while the
/// light is within `hold` of it, else `hold` behind the light on the way it
/// went.
fn leash(map: Vec3, light: Vec3, hold: f32) -> Vec3 {
    let off = light - map;
    let d = off.length();
    if d <= hold { map } else { light - off * (hold / d) }
}

/// The personal light's full reach (`vi::tod::PersonalLight`'s most, 20):
/// its map is drawn at least this far.
pub const PERSONAL_MAP: f32 = 20.0;

/// How far `l`'s map is drawn: a light of the moment's, the map's own `kept`
/// while it covers the light's reach ([`ROOM`]); a fixed light's exactly its
/// reach; the personal light's its full reach ([`PERSONAL_MAP`]) or the
/// map's own past it. Its reach grows 2 a second as night comes, indoors, in
/// the rain (and shrinks as they go): drawn at its reach, its map was drawn
/// again every frame of the ten seconds, each at another depth's scale, and
/// the shadows round the player crawled while the player stood still.
fn map_range(l: &lit::PointLight, kept: Option<f32>) -> f32 {
    match kept {
        _ if l.key == lit::PERSONAL_KEY => kept.map_or(l.range, |r| r.max(l.range)).max(PERSONAL_MAP),
        _ if l.fixed => l.range,
        Some(r) if l.range <= r && l.range * ROOM * ROOM >= r => r,
        _ => l.range * ROOM,
    }
}

/// How far `l`'s map may stay from it (`leash`).
fn hold(l: &lit::PointLight) -> f32 {
    match l.key {
        _ if l.fixed => 0.0,
        lit::PERSONAL_KEY => PERSONAL_HOLD,
        _ => MOMENT_HOLD,
    }
}

/// How long, in seconds, a light stands still before what does not move is
/// drawn into its cache: the personal light moves on the game's frames (30 a
/// second), every other frame drawn at 60.
pub const SETTLE: f32 = 0.1;

/// The faces, each its view's forward and up axes (right is forward × up):
/// The face looking down (−y, [`face_of`]'s order): the only one the
/// player's own body casts into for the personal light (`under_personal`).
const DOWN: usize = 3;

/// Whether `m` is the body under the personal light at `at`: a skinned
/// model (and what its palette carries: a cape) whose own box's footprint
/// holds the light. A held sword's box straddles the lantern's line in an
/// idle stance and is not a body: weapons cast every way (petition 1389).
pub(crate) fn under_personal(m: &GpuModel, at: Vec3) -> bool {
    m.skinned && m.core.get().is_some_and(|(lo, hi)| lo.x <= at.x && at.x <= hi.x && lo.z <= at.z && at.z <= hi.z)
}

impl GpuModel {
    /// Whether its own box (not the room a skinned one has to move) holds a
    /// light at `at`, for which it then casts nothing.
    pub(crate) fn holds(&self, at: Vec3) -> bool {
        self.core.get().is_some_and(|(lo, hi)| lo.cmple(at).all() && at.cmple(hi).all())
    }
}

/// How far under the personal light the player's own body casts from
/// (`lightcast.wgsl`'s `OWN_CLEAR`): what of it is nearer the light's height
/// is cut.
pub const OWN_CLEAR: f32 = 0.75;

/// How high over its feet, in its own heights, the player's own body casts
/// its shadow from at the least (`own_cast`): a human's lantern rides 3 over
/// the feet of a body 1.78 tall, 1.69 of it, so of the game's own races only
/// the barbarian's (2.20), the troll's (2.65) and the ogre's (2.66) bodies
/// stand within 1.65 of their heights of it.
pub const OWN_OVER: f32 = 1.65;

/// How the player's own body under the personal light at `at` casts (the
/// face's `own`, `lightcast.wgsl`'s `own_place`): as the light casts it,
/// all 0, unless the body stands round the light, under [`OWN_OVER`] times
/// its height over its feet. The lantern rides 3 over the feet whatever the
/// body: a hill giant (4.81 tall) stands round it, and what of him was
/// [`OWN_CLEAR`] under it, his hips and belly, cast across the whole of the
/// face looking down, a square of shadow at his feet with nothing of his form
/// in it (the owner: "his shadow not matching his form"); a troll's or an
/// ogre's head (2.65 up, 0.35 under the light) was cut off its shadow. Such
/// a body casts the shadow it would from `OWN_OVER` times its height over its
/// feet, as a human's lantern is over a human, onto the ground at its feet:
/// each vertex put on the lantern's ray to where that shadow of it falls, as
/// far under the light as its height squeezed under the cut. The light's map
/// stays where the light is: a roof or a cave's ceiling over a hill giant
/// shadows nothing more than before. `bodies`: the skinned models' boxes
/// (`under_personal`'s, the body's own bounds where it stands); the tallest
/// whose footprint holds the light.
pub(crate) fn own_cast(at: Vec3, bodies: impl IntoIterator<Item = (Vec3, Vec3)>) -> Option<(f32, f32, f32)> {
    let (lo, hi) = bodies.into_iter().filter(|(lo, hi)| lo.x <= at.x && at.x <= hi.x && lo.z <= at.z && at.z <= hi.z).max_by(|a, b| (a.1.y - a.0.y).total_cmp(&(b.1.y - b.0.y)))?;
    let (height, over) = (hi.y - lo.y, at.y - lo.y);
    // (a lantern within a little of OWN_CLEAR over the feet leaves no room
    // to squeeze a body under the cut: a body hovering round it casts as it is)
    (height > 0.0 && over > OWN_CLEAR + 0.1 && over < height * OWN_OVER).then_some((lo.y, height * OWN_OVER, height))
}

/// +x, −x, +y, −y, +z, −z, as `lightshadow.wgsl`'s `light_face` picks them.
pub const FACES: [(Vec3, Vec3); 6] = [(Vec3::X, Vec3::Y), (Vec3::NEG_X, Vec3::Y), (Vec3::Y, Vec3::Z), (Vec3::NEG_Y, Vec3::NEG_Z), (Vec3::Z, Vec3::Y), (Vec3::NEG_Z, Vec3::Y)];

/// The face a point `v` (less the light) is looked up in: its largest
/// axis's, the earlier axis on a tie (`light_face`).
pub fn face_of(v: Vec3) -> usize {
    let a = v.abs();
    if a.x >= a.y && a.x >= a.z {
        if v.x >= 0.0 { 0 } else { 1 }
    } else if a.y >= a.z {
        if v.y >= 0.0 { 2 } else { 3 }
    } else if v.z >= 0.0 {
        4
    } else {
        5
    }
}

/// The faces' half width, a little over a 90° view's 1: [`GUARD`] texels
/// more each side at `size`.
pub fn widen(size: u32) -> f32 {
    1.0 / (1.0 - 2.0 * GUARD / size.max(16) as f32)
}

/// The depth a face stores for a point `m` along its axis, `a − b / m`
/// (0 at [`NEAR`], 1 at `far`): (a, b).
pub fn depth_map(far: f32) -> (f32, f32) {
    let far = far.max(2.0 * NEAR);
    (far / (far - NEAR), far * NEAR / (far - NEAR))
}

/// Face `k`'s matrix: a point less the light to the face's clip space, out
/// to `far`, the faces widened to `g` (`widen`).
pub fn face_matrix(k: usize, far: f32, g: f32) -> Mat4 {
    let (f, u) = FACES[k];
    let r = f.cross(u);
    let (a, b) = depth_map(far);
    Mat4::from_cols(Vec4::new(r.x / g, u.x / g, a * f.x, f.x), Vec4::new(r.y / g, u.y / g, a * f.y, f.y), Vec4::new(r.z / g, u.z / g, a * f.z, f.z), Vec4::new(0.0, 0.0, -b, 0.0))
}

/// Whether any of the box `(lo, hi)` (less the light) is inside face `k`'s
/// view out to `far`, widened to `g`.
pub fn in_face(k: usize, b: (Vec3, Vec3), far: f32, g: f32) -> bool {
    in_face_from(k, b, NEAR, far, g)
}

/// `in_face` from `near` along the face's axis (a mover's: 0, as its part
/// nearer than [`NEAR`] is held on the plane, not cut).
pub fn in_face_from(k: usize, (lo, hi): (Vec3, Vec3), near: f32, far: f32, g: f32) -> bool {
    let (f, u) = FACES[k];
    let r = f.cross(u);
    let planes = [(f, -near), (-f, far), (f * g - r, 0.0), (f * g + r, 0.0), (f * g - u, 0.0), (f * g + u, 0.0)];
    planes.iter().all(|&(n, d)| {
        let c = Vec3::new(if n.x >= 0.0 { hi.x } else { lo.x }, if n.y >= 0.0 { hi.y } else { lo.y }, if n.z >= 0.0 { hi.z } else { lo.z });
        n.dot(c) + d >= 0.0
    })
}

/// The view's planes, relative to its eye (inside: over 0; unit normals), for
/// [`face_seen`]: its four sides, its far end and the plane of the eye.
pub fn view_planes(m: Mat4) -> [Vec4; 6] {
    let (x, y, z, w) = (m.row(0), m.row(1), m.row(2), m.row(3));
    [w + x, w - x, w + y, w - y, w - z, w].map(|p| p / p.truncate().length().max(1e-12))
}

/// Whether a fragment in the view (`view_planes`) may read face `k` of the
/// map of a light at `at` (less the eye) reaching `range`: any of the face's
/// pyramid, a tenth wider than the 90 degrees it is looked up in (a point is
/// looked up a few texels off its surface) and a little more, in the view.
/// Never false for a face that is read; it may be true for one that is not.
pub fn face_seen(planes: &[Vec4; 6], k: usize, at: Vec3, range: f32) -> bool {
    let (f, u) = FACES[k];
    let (r, u) = (f.cross(u) * 1.1, u * 1.1);
    let margin = 0.1 + 0.02 * range;
    let far = [r + u, r - u, u - r, -r - u].map(|c| at + (f + c) * range);
    planes.iter().all(|p| p.truncate().dot(at) + p.w >= -margin || far.iter().any(|c| p.truncate().dot(*c) + p.w >= -margin))
}

/// Whether the box `b` meets the sphere at `c` of radius `r`.
pub fn meets(b: (Vec3, Vec3), c: Vec3, r: f32) -> bool {
    let q = c.clamp(b.0, b.1);
    (q - c).length_squared() <= r * r
}

/// How important a light's shadow is: how bright it is times its reach over
/// its distance from the eye (`lights::choose`'s key, times brightness).
pub fn rank(l: &lit::PointLight, eye: Vec3) -> f32 {
    l.color.max_element() * l.range / (l.at - eye).length().max(1.0)
}

/// `x` moved toward `to` by at most `by`.
fn approach(x: f32, to: f32, by: f32) -> f32 {
    if x < to { (x + by).min(to) } else { (x - by).max(to) }
}

/// One map as the frame has it.
#[derive(Clone, Debug)]
struct Slot {
    key: u64,
    /// The map's origin and reach: the light's where its map was drawn.
    at: Vec3,
    range: f32,
    /// How much of its shadow is drawn (0 to 1), and whether the budget
    /// wants it (else it fades out, and the place is freed at 0).
    strength: f32,
    wanted: bool,
    /// How long its light has stood still, in seconds.
    still: f32,
    /// The groups within its reach (by id) its cache holds; `None` while it
    /// has none.
    cache: Option<Vec<u64>>,
    /// The live faces drawn other than as the cache holds them (movers over
    /// it, or the whole of them): copied from it before they are used again.
    dirty: [bool; 6],
    /// Its light's place in the frame's list.
    j: usize,
}

#[derive(Default)]
struct State {
    slots: [Option<Slot>; MAX_SLOTS],
    /// The last frame's time, and the keys of its lights.
    last: Option<f32>,
    seen: Vec<u64>,
}

/// What a frame drew into the maps (`Renderer::light_shadow_drawn`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Drawn {
    /// Maps in use, and how many of their faces were drawn: whole (from
    /// the lights' casters), into the cache, copied from it.
    pub maps: u32,
    pub whole: u32,
    pub cached: u32,
    pub copied: u32,
    /// And how many were left as they were, nothing in the view reading them
    /// (`face_seen`).
    pub unseen: u32,
    /// Draw calls in all.
    pub draws: u32,
}

/// `lightshadow.wgsl`'s `LightShadows`.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ShadowUniform {
    /// Each light of the list (`lit::listed`) its map's place + 1, 0 none.
    slot: [[u32; 4]; lit::MAX_LIGHTS / 4],
    /// Each map's origin less the eye, and its strength.
    origin: [[f32; 4]; MAX_SLOTS],
    /// Each map's depth mapping (a, b: `depth_map`).
    depth: [[f32; 4]; MAX_SLOTS],
    /// The faces' width (`widen`), 1 / the size, a texel's world size per
    /// unit of distance along a face's axis, the filter's reach ([`REACH`]).
    params: [f32; 4],
}

/// `lightcast.wgsl`'s `Face`: one face of one map.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FaceUniform {
    m: [[f32; 4]; 4],
    /// the light less the eye; w: how far a face turned from it is put back
    origin: [f32; 4],
    /// x: the face's layer (the cache's, which the copy reads)
    layer: [u32; 4],
    /// The player's own body under the personal light, when it stands round
    /// it (`own_cast`): x its feet's height less the eye's, y the height
    /// over them it casts from, z its height, w 1; else all 0.
    own: [f32; 4],
}

/// lit.wgsl's point terms, as the receivers change them (`receivers_wgsl`).
const POINT_LINE: &str = "        light += p.color.rgb * surface_point(surface, l, d2, abs(p.color.w), n);\n";
const POINT_LINE_SHADOWED: &str = "        let term = surface_point(surface, l, d2, abs(p.color.w), n);\n        if (term > 0.0) {\n            light += p.color.rgb * (term * light_shadow(j, i, n));\n        }\n";
const PLANT_LINE: &str = "            light += p.color.rgb * ((1.0 - min(d * abs(p.color.w), 1.0)) * k);\n";
const PLANT_LINE_SHADOWED: &str =
    "            let fall = 1.0 - min(d * abs(p.color.w), 1.0);\n            if (fall > 0.0) {\n                light += p.color.rgb * (fall * k * light_shadow(j, i, vec3<f32>(0.0, 1.0, 0.0)));\n            }\n";

/// lightshadow.wgsl's filter: the tent of radius 3 ([`REACH`]), nine
/// bilinear comparisons; in a page and on Android the tent of radius 2
/// ([`NARROW`]), four: at a page's 256 a side a little wider in the world
/// than the nine at 512 (four of 512's texels each way to their three), and
/// under half their texture reads at every fragment a shadowed light
/// reaches.
const WIDE: &str = "    // the tent of radius 3: texels −2 to 3 from b weigh (1 − |k − fr| / 3) / 3,
    // paired (−2, −1) (0, 1) (2, 3): weights (3 − 2fr, 5, 1 + 2fr) / 9
    let w0 = 3.0 - 2.0 * fr;
    let w2 = 1.0 + 2.0 * fr;
    let a0 = (b - 1.5 + (2.0 - fr) / w0) * e;
    let a1 = (b + 0.5 + (2.0 + fr) / 5.0) * e;
    let a2 = (b + 2.5 + fr / w2) * e;
    var row = w0.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a0.x, a0.y), layer, z);
    row += 5.0 * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a1.x, a0.y), layer, z);
    row += w2.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a2.x, a0.y), layer, z);
    var vis = w0.y * row;
    row = w0.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a0.x, a1.y), layer, z);
    row += 5.0 * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a1.x, a1.y), layer, z);
    row += w2.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a2.x, a1.y), layer, z);
    vis += 5.0 * row;
    row = w0.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a0.x, a2.y), layer, z);
    row += 5.0 * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a1.x, a2.y), layer, z);
    row += w2.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a2.x, a2.y), layer, z);
    vis += w2.y * row;
    return mix(1.0, vis / 81.0, o.w);
";
const NARROW: &str = "    // the tent of radius 2: texels −1 to 2 from b weigh (1 − |k − fr| / 2) / 2,
    // paired (−1, 0) (1, 2): weights (3 − 2fr, 1 + 2fr) / 4
    let w0 = 3.0 - 2.0 * fr;
    let w1 = 1.0 + 2.0 * fr;
    let a0 = (b - 0.5 + (2.0 - fr) / w0) * e;
    let a1 = (b + 1.5 + fr / w1) * e;
    var vis = w0.y * (w0.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a0.x, a0.y), layer, z) + w1.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a1.x, a0.y), layer, z));
    vis += w1.y * (w0.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a0.x, a1.y), layer, z) + w1.x * textureSampleCompareLevel(light_maps, light_cmp, vec2<f32>(a1.x, a1.y), layer, z));
    return mix(1.0, vis / 16.0, o.w);
";
/// A page on WebGL2's ([`Filter::One`]): one bilinear comparison at the
/// point, as a page drew them before the tent (138a5a8).
const ONE: &str = "    let vis = textureSampleCompareLevel(light_maps, light_cmp, uv, layer, z);
    return mix(1.0, vis, o.w);
";
/// lightshadow.wgsl's tent before its weights: what one comparison has no
/// use for.
const TENT: &str = "    // the texels round the point, their centres at whole numbers: the
    // tent's weights for each, paired, each pair one bilinear comparison
    // placed between its two texels at their weights' ratio
    let e = light_shadows.params.y;
    let p = uv / e - 0.5;
    let b = floor(p);
    let fr = p - b;
";

/// lit.wgsl's text `lit` (its lines `crate::lf`'s) with its point terms
/// taking the traced visibility in place of a map's (`sunrt.wgsl`'s
/// `rt_lamp`: Ray Tracing with Light Shadows on, a ray to each light in
/// reach, no map drawn). `None` if the lines are not there once.
pub(crate) fn traced_points(lit: &str) -> Option<String> {
    if lit.matches(POINT_LINE).count() != 1 || lit.matches(PLANT_LINE).count() != 1 {
        return None;
    }
    let traced = |s: &str| s.replace("light_shadow(", "rt_lamp(");
    Some(lit.replace(POINT_LINE, &traced(POINT_LINE_SHADOWED)).replace(PLANT_LINE, &traced(PLANT_LINE_SHADOWED)))
}

/// The receivers' module: shader.wgsl, lit.wgsl with its point terms taking
/// the maps' visibility (with `sun`, its sun line taking the sun's map's
/// too, `sunshadow::shadowed_lit`), then `sunshadow.wgsl` with the sun and
/// `lightshadow.wgsl` with `filter`'s comparisons.
/// `None` if lit.wgsl's lines are not there to change
/// (tests::the_receivers_take_the_point_lines holds them to it).
pub(crate) fn receivers_wgsl(sun: bool, filter: Filter) -> Option<String> {
    receivers_from(include_str!("lit.wgsl"), include_str!("lightshadow.wgsl"), sun, filter)
}

/// `receivers_wgsl` with the sun's term traced (`rt`, `sunrt.wgsl`) where
/// `traced`, ray queries enabled first.
pub(crate) fn receivers_wgsl_traced(sun: bool, traced: bool, filter: Filter) -> Option<String> {
    let text = receivers_wgsl(sun, filter)?;
    if !(sun && traced) {
        return Some(text);
    }
    let map = crate::lf(include_str!("sunshadow.wgsl"));
    if text.matches(map.as_str()).count() != 1 {
        return None;
    }
    Some(crate::rt::enabled(&crate::rt::traced_lit(&text.replace(map.as_str(), &crate::lf(include_str!("sunrt.wgsl"))))?))
}

/// `receivers_wgsl` from lit.wgsl's text `lit` and lightshadow.wgsl's
/// `shadow`, their lines found whatever the checkout ended them with
/// (`crate::lf`).
fn receivers_from(lit: &str, shadow: &str, sun: bool, filter: Filter) -> Option<String> {
    let mut lit = crate::lf(lit);
    if sun {
        lit = sunshadow::shadowed_lit(&lit)?;
    }
    if lit.matches(POINT_LINE).count() != 1 || lit.matches(PLANT_LINE).count() != 1 {
        return None;
    }
    let lit = lit.replace(POINT_LINE, POINT_LINE_SHADOWED).replace(PLANT_LINE, PLANT_LINE_SHADOWED);
    let shadow = crate::lf(shadow);
    let tent = format!("{TENT}{WIDE}");
    if shadow.matches(&tent).count() != 1 {
        return None;
    }
    let shadow = match filter {
        Filter::Wide => shadow,
        Filter::Narrow => shadow.replace(WIDE, NARROW),
        Filter::One => shadow.replace(&tent, ONE),
    };
    let mut parts = vec![include_str!("shader.wgsl"), &lit];
    if sun {
        parts.push(include_str!("sunshadow.wgsl"));
    }
    parts.push(&shadow);
    Some(parts.join("\n"))
}

/// The casters' module: shader.wgsl's structs and bindings, then
/// `lightcast.wgsl`.
const CAST_WGSL: &str = concat!(include_str!("shader.wgsl"), "\n", include_str!("lightcast.wgsl"));

/// The models' vertex buffers as `model_pipeline` lays them out.
const VERTEX: [wgpu::VertexAttribute; 6] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Float32x3, 3 => Float32x4, 8 => Uint8x4, 9 => Uint8x4];
const INSTANCE: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4];
const STATIC: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![10 => Float32x4];

fn vertex_buffers() -> [Option<wgpu::VertexBufferLayout<'static>>; 3] {
    let layout = |stride: usize, step_mode, attributes| Some(wgpu::VertexBufferLayout { array_stride: stride as u64, step_mode, attributes });
    [
        layout(size_of::<crate::Vertex>(), wgpu::VertexStepMode::Vertex, &VERTEX[..]),
        layout(64, wgpu::VertexStepMode::Instance, &INSTANCE[..]),
        layout(16, wgpu::VertexStepMode::Instance, &STATIC[..]),
    ]
}

/// A mover this frame: a model, or a group's animated prop.
enum Mover<'a> {
    Model(&'a GpuModel),
    Prop(&'a GpuGroup, &'a Member),
}

/// The receivers of one kind: their pipelines by baked and blend mode
/// (`lit::Lit`'s), and their group 3.
pub(crate) struct Receivers {
    pub(crate) pipelines: [Vec<wgpu::RenderPipeline>; 2],
    pub(crate) bg: wgpu::BindGroup,
    /// `bg`'s layout and the module's text, which Improved Water's
    /// pipelines take too (`water`).
    pub(crate) layout3: wgpu::BindGroupLayout,
    pub(crate) source: String,
}

/// The maps, their pipelines and uniforms, made the first time Light
/// Shadows are drawn with Dynamic Lighting on (`Renderer::set_light_shadows`)
/// and kept: the bundles a group records name them.
pub(crate) struct Points {
    /// Dynamic Lighting's with the maps.
    pub(crate) receivers: Receivers,
    /// And with the sun's map too, made once Sun Shadows are (`attach_sun`).
    pub(crate) with_sun: Option<Receivers>,
    buf: wgpu::Buffer,
    live_view: wgpu::TextureView,
    cmp: wgpu::Sampler,
    /// Each layer of the live maps and of the caches, as an attachment.
    live: Vec<wgpu::TextureView>,
    cache: Vec<wgpu::TextureView>,
    /// Where the backend copies a depth texture (not GL: `copy`), the maps
    /// and their caches whole, a cache's face copied into its live one by
    /// the GPU's copy rather than by a pass writing each texel's depth.
    blit: Option<(wgpu::Texture, wgpu::Texture)>,
    /// Drawn by that pass all the same: a built-in card turns a depth texture
    /// into plain texels and back for each copy, which cost it a tenth of a
    /// town's frame; drawn, a face's 16 bits are the same
    /// (`a_face_drawn_over_is_the_face_copied`).
    by_pass: std::cell::Cell<bool>,
    /// The casters: alpha tested, and a solid layer's, depth alone.
    caster: wgpu::RenderPipeline,
    solid: wgpu::RenderPipeline,
    /// The same for a mover, held on the near plane rather than cut by it.
    mover: wgpu::RenderPipeline,
    mover_solid: wgpu::RenderPipeline,
    /// The player's own body under the personal light (lightcast.wgsl's
    /// `vs_light_cast_own`: the face looking down alone, what is
    /// `OWN_CLEAR` under the light).
    own: wgpu::RenderPipeline,
    /// The copy from a cache's face to its live one.
    copy: wgpu::RenderPipeline,
    copy_bg: wgpu::BindGroup,
    /// Each face of each map's uniform, at `stride`, and a bind group each
    /// (the casters' group 3, the copy's group 0).
    faces: wgpu::Buffer,
    face_bgs: Vec<wgpu::BindGroup>,
    stride: u64,
    size: u32,
    slots: usize,
    /// The receivers' comparisons (`Filter::for_device`).
    filter: Filter,
    state: std::cell::RefCell<State>,
    pub(crate) drawn: std::cell::Cell<Drawn>,
    /// Every face drawn, those no fragment of the view reads too (`face_seen`),
    /// for a test's comparison: the frame is the same.
    pub(crate) all_faces: std::cell::Cell<bool>,
}

impl Points {
    pub(crate) fn new(device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 3], lit: &lit::Lit, sun: Option<&sunshadow::Sun>, format: wgpu::TextureFormat) -> Option<Points> {
        let size = if crate::ahead::dry() { 1 } else { map_size(device) };
        let slots = most_slots();
        let filter = Filter::for_device(device);
        // a layer more than the maps use: wgpu's GL backend makes a square 2D
        // texture of a multiple of six layers a cube map array (its "cube
        // compatible" guess), which then samples as nothing through a 2D
        // array's comparison (every light wholly in shadow, on GL and in a
        // page's WebGL2)
        let layers = (6 * slots + 1) as u32;
        // copied by the GPU's copy natively (not on GL, which copies through
        // a colour attachment; a page keeps the pass)
        let blit = cfg!(not(target_arch = "wasm32")) && crate::device_info(device).backend != wgpu::Backend::Gl;
        let copies = if blit { wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST } else { wgpu::TextureUsages::empty() };
        let array = |label: &str| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | copies,
                view_formats: &[],
            })
        };
        let (live_map, cache_map) = (array("light shadows"), array("light shadow caches"));
        let layer_views = |t: &wgpu::Texture| {
            (0..layers)
                .map(|l| t.create_view(&wgpu::TextureViewDescriptor { label: Some("light shadow face"), dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: l, array_layer_count: Some(1), ..Default::default() }))
                .collect::<Vec<_>>()
        };
        let (live, cache) = (layer_views(&live_map), layer_views(&cache_map));
        let whole = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor { label: Some("light shadows"), dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let (live_view, cache_view) = (whole(&live_map), whole(&cache_map));
        // compared, bilinear (four texels a tap), clamped
        let cmp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("light shadows"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light shadows"),
            size: size_of::<ShadowUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let receivers = Self::receivers(device, layouts, lit, None, &live_view, &cmp, &buf, format, filter)?;
        // the faces' uniforms, at the device's uniform alignment
        let stride = (size_of::<FaceUniform>() as u64).next_multiple_of(device.limits().min_uniform_buffer_offset_alignment as u64);
        let faces = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("light shadow faces"),
            size: stride * layers as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let face_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("light shadow face"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: wgpu::BufferSize::new(size_of::<FaceUniform>() as u64) },
                count: None,
            }],
        });
        let face_bgs = (0..layers as u64)
            .map(|l| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("light shadow face"),
                    layout: &face_layout,
                    entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &faces, offset: l * stride, size: wgpu::BufferSize::new(size_of::<FaceUniform>() as u64) }) }],
                })
            })
            .collect();
        let cast_module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("light shadow casters"), source: wgpu::ShaderSource::Wgsl(CAST_WGSL.into()) });
        let cast_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("light shadow casters"),
            bind_group_layouts: &[Some(layouts[0]), Some(layouts[1]), Some(layouts[2]), Some(&face_layout)],
            immediate_size: 0,
        });
        let depth_state = |compare| {
            Some(wgpu::DepthStencilState { format: FORMAT, depth_write_enabled: Some(true), depth_compare: Some(compare), stencil: Default::default(), bias: Default::default() })
        };
        let cast_pipeline = |vs: &str, fs: Option<&str>| {
            crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
                label: Some("light shadow casters"),
                layout: Some(&cast_layout),
                vertex: wgpu::VertexState { module: &cast_module, entry_point: Some(vs), compilation_options: Default::default(), buffers: &vertex_buffers() },
                // both faces, a vertex turned from the light put back
                // (`BACK_PUSH`), as Sun Shadows' casters
                primitive: wgpu::PrimitiveState { front_face: crate::FRONT_FACE, cull_mode: None, ..Default::default() },
                depth_stencil: depth_state(wgpu::CompareFunction::LessEqual),
                multisample: Default::default(),
                fragment: fs.map(|fs| wgpu::FragmentState { module: &cast_module, entry_point: Some(fs), compilation_options: Default::default(), targets: &[] }),
                multiview_mask: None,
                cache: crate::pipecache::of(device).as_ref(),
            })
        };
        let (caster, solid) = (cast_pipeline("vs_light_cast", Some("fs_light_cast")), cast_pipeline("vs_light_cast_solid", None));
        let (mover, mover_solid) = (cast_pipeline("vs_light_cast_mover", Some("fs_light_cast")), cast_pipeline("vs_light_cast_solid_mover", None));
        let own = cast_pipeline("vs_light_cast_own", Some("fs_light_cast_own"));
        // the copy: the cache's depth through a nearest sampler (a depth
        // texture binds as an unfilterable float; wgpu's GL backend leaves a
        // depth texture's own filters linear, which GLES 3.0 counts as
        // incomplete for a texelFetch, as ao.wgsl found)
        let copy_layout = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor {
            label: Some("light shadow copy"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering), count: None },
            ],
        });
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("light shadow copy"), ..Default::default() });
        let copy_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("light shadow copy"),
            layout: &copy_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&cache_view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&nearest) }],
        });
        let copy_module = crate::kept::shader_module(device, wgpu::include_wgsl!("lightcopy.wgsl"));
        let copy_pipeline_layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("light shadow copy"),
            bind_group_layouts: &[Some(&face_layout), Some(&copy_layout)],
            immediate_size: 0,
        });
        let copy = crate::kept::render_pipeline(device, &wgpu::RenderPipelineDescriptor {
            label: Some("light shadow copy"),
            layout: Some(&copy_pipeline_layout),
            vertex: wgpu::VertexState { module: &copy_module, entry_point: Some("vs_copy"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: depth_state(wgpu::CompareFunction::Always),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &copy_module, entry_point: Some("fs_copy"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: crate::pipecache::of(device).as_ref(),
        });
        let mut p = Points {
            receivers,
            with_sun: None,
            buf,
            live_view,
            cmp,
            live,
            cache,
            blit: blit.then_some((live_map, cache_map)),
            by_pass: std::cell::Cell::new(crate::built_in(&crate::device_info(device))),
            caster,
            solid,
            mover,
            mover_solid,
            own,
            copy,
            copy_bg,
            faces,
            face_bgs,
            stride,
            size,
            slots,
            filter,
            state: Default::default(),
            drawn: Default::default(),
            all_faces: Default::default(),
        };
        if let Some(s) = sun {
            p.attach_sun(device, layouts, lit, s, format);
        }
        Some(p)
    }

    /// The receivers' pipelines and group 3: the lights (Dynamic Lighting's
    /// buffer), with `sun` its map, sampler and uniform, then the maps, their
    /// comparison sampler and uniform.
    #[allow(clippy::too_many_arguments)]
    fn receivers(device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 3], lit: &lit::Lit, sun: Option<&sunshadow::Sun>, maps: &wgpu::TextureView, cmp: &wgpu::Sampler, buf: &wgpu::Buffer, format: wgpu::TextureFormat, filter: Filter) -> Option<Receivers> {
        let fs = wgpu::ShaderStages::FRAGMENT;
        let depth = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: fs,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2Array, multisampled: false },
            count: None,
        };
        let comparison = |binding| wgpu::BindGroupLayoutEntry { binding, visibility: fs, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison), count: None };
        let mut entries = vec![crate::uniform_entry(0, fs)];
        if let Some(s) = sun {
            entries.extend(s.sun_layout());
        }
        entries.extend([depth(4), comparison(5), crate::uniform_entry(6, fs)]);
        let layout3 = crate::kept::bind_group_layout(device, &wgpu::BindGroupLayoutDescriptor { label: Some("lights and light shadows"), entries: &entries });
        let mut bound = vec![wgpu::BindGroupEntry { binding: 0, resource: lit.buf.as_entire_binding() }];
        let tlas = sun.and_then(|s| s.rt.as_ref()).map(|rt| rt.tlas.borrow());
        if let Some(s) = sun {
            bound.extend(s.sun_bind_group_entries(tlas.as_deref()));
        }
        bound.extend([
            wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(maps) },
            wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(cmp) },
            wgpu::BindGroupEntry { binding: 6, resource: buf.as_entire_binding() },
        ]);
        let bg = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("lights and light shadows"), layout: &layout3, entries: &bound });
        drop(bound);
        drop(tlas);
        let source = receivers_wgsl_traced(sun.is_some(), sun.is_some_and(|s| s.traced()), filter)?;
        let module = crate::kept::shader_module(device, wgpu::ShaderModuleDescriptor { label: Some("light shadows"), source: wgpu::ShaderSource::Wgsl(crate::depthfirst::placed(&source).into()) });
        let layout = crate::kept::pipeline_layout(device, &wgpu::PipelineLayoutDescriptor {
            label: Some("light shadowed model"),
            bind_group_layouts: &[Some(layouts[0]), Some(layouts[1]), Some(layouts[2]), Some(&layout3)],
            immediate_size: 0,
        });
        let make = |fs: &str| (0..5).map(|m| crate::model_pipeline(device, &layout, &module, ("vs_lit", fs), m, false, format)).collect();
        Some(Receivers { pipelines: [make("fs_lit"), make("fs_lit_baked")], bg, layout3, source })
    }

    /// The receivers' comparisons.
    pub(crate) fn filter(&self) -> Filter {
        self.filter
    }

    /// The receivers with the sun's map too, once Sun Shadows are made.
    pub(crate) fn attach_sun(&mut self, device: &wgpu::Device, layouts: [&wgpu::BindGroupLayout; 3], lit: &lit::Lit, sun: &sunshadow::Sun, format: wgpu::TextureFormat) {
        if self.with_sun.is_none() {
            self.with_sun = Self::receivers(device, layouts, lit, Some(sun), &self.live_view, &self.cmp, &self.buf, format, self.filter);
        }
    }

    /// The frame's maps for `view` (its lights, `lit::listed`'s order) at
    /// the time `now` (seconds): the budget's choice held from frame to
    /// frame, each map in use drawn as much as it needs (`Points`), and the
    /// receivers' uniform set.
    pub(crate) fn draw(&self, r: &Renderer, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, view: &View, items: &[Draw], now: f32) {
        let list = lit::listed(view.point, view.lights.as_ref().unwrap_or(&lit::Lights::default()));
        let lights = list.as_slice();
        let mut st = self.state.borrow_mut();
        let dt = st.last.map_or(0.0, |t| (now - t).clamp(0.0, 0.25));
        st.last = Some(now);
        let step = dt / FADE;
        self.choose(&mut st, lights, view.eye, step, slots_at(r.shadow_scale).min(self.slots));
        let mut drawn = Drawn::default();
        let g = widen(self.size);
        let mut u = ShadowUniform::zeroed();
        // every face's uniform, written at once (the maps in use)
        let mut faces = vec![0u8; self.slots * 6 * self.stride as usize];
        u.params = [g, 1.0 / self.size as f32, 2.0 * g / self.size as f32, self.filter.reach()];
        // what moves this frame: the models (not one cleared of casting,
        // `GpuModel::casts`: a Wisp's), and the groups' animated props
        let mut movers = Vec::new();
        let mut groups = Vec::new();
        for item in items {
            match item {
                Draw::Model(m) if Renderer::draws_anything(m) && m.casts => movers.push(Mover::Model(m)),
                Draw::Group(g) => {
                    groups.push(*g);
                    movers.extend(g.members.iter().filter(|m| m.moves && m.instances > 0).map(|m| Mover::Prop(g, m)));
                }
                _ => {}
            }
        }
        // what the frame sees: two eyes', together (`Renderer::set_eye`; all
        // of it where that is not given)
        let planes = match (r.eyes_see, r.eye_pass.1 > 1) {
            _ if self.all_faces.get() => None,
            (Some(m), true) => Some(view_planes((m.as_dmat4() * glam::DMat4::from_translation(view.eye.as_dvec3())).as_mat4())),
            (None, true) => None,
            _ => Some(view_planes(view.from_eye())),
        };
        let mut before = 0;
        for (k, slot) in st.slots.iter_mut().enumerate() {
            crate::pieces::cut(encoder, drawn.draws - before);
            before = drawn.draws;
            let Some(s) = slot else { continue };
            let l = lights[s.j];
            // drawn again from where the light is (on its leash) and as far
            // as it reaches, when either has moved
            let (at, range) = (leash(s.at, l.at, hold(&l)), map_range(&l, Some(s.range)));
            if (at - s.at).length() > STILL || (range - s.range).abs() > STILL {
                (s.at, s.range, s.still, s.cache) = (at, range, 0.0, None);
            } else {
                s.still += dt;
            }
            drawn.maps += 1;
            u.slot[s.j / 4][s.j % 4] = k as u32 + 1;
            u.origin[k] = (s.at - view.eye).extend(s.strength).to_array();
            let (a, b) = depth_map(s.range);
            u.depth[k] = [a, b, 0.0, 0.0];
            // the player's own body under the personal light, standing round it
            let own = if s.key == lit::PERSONAL_KEY { own_cast(s.at, movers.iter().filter_map(|m| match m { Mover::Model(m) if m.skinned => m.core.get(), _ => None })) } else { None };
            let own = own.map_or([0.0; 4], |(feet, over, height)| [feet - view.eye.y, over, height, 1.0]);
            for face in 0..6 {
                let f = FaceUniform { m: face_matrix(face, s.range, g).to_cols_array_2d(), origin: (s.at - view.eye).extend(BACK_PUSH).to_array(), layer: [(k * 6 + face) as u32, 0, 0, 0], own };
                let at = (k * 6 + face) * self.stride as usize;
                faces[at..at + size_of::<FaceUniform>()].copy_from_slice(bytemuck::bytes_of(&f));
            }
            let (at, range) = (s.at, s.range);
            // (what the light reaches from where it is, its map from where it
            // was drawn)
            let lit_to = range.max(l.range + (l.at - at).length());
            let seen: [bool; 6] = std::array::from_fn(|face| planes.as_ref().is_none_or(|p| face_seen(p, face, at - view.eye, lit_to)));
            drawn.unseen += seen.iter().filter(|s| !**s).count() as u32;
            let reached: Vec<&GpuGroup> = groups.iter().copied().filter(|g| g.bounds.is_some_and(|b| meets(b, at, range))).collect();
            let ids: Vec<u64> = reached.iter().map(|g| g.id).collect();
            let personal = s.key == lit::PERSONAL_KEY;
            // a light of the moment (a held item's glow, a spell's particles)
            // rides the very body or weapon that would shadow it, following
            // its particles 0.2 s behind: in and out of its carrier's box and
            // within 0.5 of it by turns, it flipped that carrier's shadow on
            // and off from frame to frame (Bam's two glowing swords). It casts
            // what does not move alone; a fire and the personal light cast the
            // movers too
            let casting: Vec<&Mover> = if l.fixed || personal { movers.iter().filter(|m| self.casts(m, at, range, personal)).collect() } else { Vec::new() };
            let mover_box = |m: &Mover| match m {
                Mover::Model(m) => m.world.get(),
                Mover::Prop(_, p) => p.posed.get(),
            };
            // a mover in a face by any part of it before the light along
            // the face's axis (its part nearer than NEAR held on the plane)
            let in_face = |face: usize, b: Option<(Vec3, Vec3)>| b.is_none_or(|(lo, hi)| in_face_from(face, (lo - at, hi - at), 0.0, range, g));
            // the player's own body under the personal light casts into the
            // face looking down alone: its shadow on the ground under it,
            // as a light over its head casts it, and nothing of it beside or
            // over the light (a hovering body round its lantern) darkening
            // the world about it
            let in_face = |face: usize, m: &Mover| {
                let seen = match m {
                    // an animated prop by any of its instances (`posed_each`)
                    Mover::Prop(_, p) if !p.posed_each.borrow().is_empty() => p.posed_each.borrow().iter().any(|&b| in_face(face, Some(b))),
                    // a body by its box as it stands too (`GpuModel::posed_box`)
                    Mover::Model(body) => in_face(face, mover_box(m)) && in_face(face, body.posed_box()),
                    _ => in_face(face, mover_box(m)),
                };
                seen && (face == DOWN || !(personal && matches!(m, Mover::Model(m) if under_personal(m, at))))
            };
            // an instance's box in a face (the movers' own: a prop's)
            let inside = |face: usize| move |b: (Vec3, Vec3)| in_face_from(face, (b.0 - at, b.1 - at), 0.0, range, g);
            if s.still < SETTLE {
                // still moving: drawn whole, every face
                let near = near(&reached, at, range);
                for face in (0..6).filter(|&f| seen[f]) {
                    let here: Vec<&&Mover> = casting.iter().filter(|m| in_face(face, m)).collect();
                    let mut pass = self.pass(encoder, &self.live[k * 6 + face]);
                    let mut current = None;
                    drawn.draws += self.statics(r, &mut pass, &near, at, range, face, g, k * 6 + face, &mut current);
                    drawn.draws += self.movers(r, &mut pass, &here, k * 6 + face, &mut current, personal.then_some(at), &inside(face));
                    drawn.whole += 1;
                }
                s.dirty = [true; 6];
                continue;
            }
            if s.cache.as_ref() != Some(&ids) {
                let near = near(&reached, at, range);
                for face in 0..6 {
                    let mut pass = self.pass(encoder, &self.cache[k * 6 + face]);
                    let mut current = None;
                    drawn.draws += self.statics(r, &mut pass, &near, at, range, face, g, k * 6 + face, &mut current);
                    drawn.cached += 1;
                }
                s.cache = Some(ids);
                s.dirty = [true; 6];
            }
            for face in 0..6 {
                // not read: left as it is, and as `dirty` as it was
                if !seen[face] {
                    continue;
                }
                let here: Vec<&&Mover> = casting.iter().filter(|m| in_face(face, m)).collect();
                if here.is_empty() && !s.dirty[face] {
                    continue;
                }
                let layer = (k * 6 + face) as u32;
                drawn.copied += 1;
                if let Some((live, cache)) = self.blit.as_ref().filter(|_| !self.by_pass.get()) {
                    // the cache's face as it is, then the movers over it
                    let layer_of = |texture| wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, aspect: wgpu::TextureAspect::All };
                    encoder.copy_texture_to_texture(layer_of(cache), layer_of(live), wgpu::Extent3d { width: self.size, height: self.size, depth_or_array_layers: 1 });
                    if !here.is_empty() {
                        let mut pass = self.pass_over(encoder, &self.live[k * 6 + face]);
                        let mut current = None;
                        drawn.draws += self.movers(r, &mut pass, &here, k * 6 + face, &mut current, personal.then_some(at), &inside(face));
                    }
                } else {
                    let mut pass = self.pass(encoder, &self.live[k * 6 + face]);
                    pass.set_pipeline(&self.copy);
                    pass.set_bind_group(0, &self.face_bgs[k * 6 + face], &[]);
                    pass.set_bind_group(1, &self.copy_bg, &[]);
                    pass.draw(0..3, 0..1);
                    drawn.draws += 1;
                    let mut current = None;
                    drawn.draws += self.movers(r, &mut pass, &here, k * 6 + face, &mut current, personal.then_some(at), &inside(face));
                }
                s.dirty[face] = !here.is_empty();
            }
        }
        crate::pieces::cut(encoder, drawn.draws - before);
        if drawn.maps > 0 {
            crate::pieces::write(queue, &self.faces, 0, &faces);
        }
        crate::pieces::write(queue, &self.buf, 0, bytemuck::bytes_of(&u));
        self.drawn.set(drawn);
    }

    /// The budget's choice for the frame's `lights`: the `slots()` most by
    /// `rank` (a light holding a map at `HOLD` times its own) want a map;
    /// one that holds a map and is not wanted fades out by `step`, its place
    /// freed at nothing; one wanted takes a free place, at once if it is new
    /// to the frame's lights (or has no key), else fading in by `step`.
    fn choose(&self, st: &mut State, lights: &[lit::PointLight], eye: Vec3, step: f32, budget: usize) {
        // each map's light this frame, by its key; a map whose light is gone
        // (or had no key to be found by) goes with it
        for slot in st.slots.iter_mut() {
            let found = slot.as_ref().filter(|s| s.key != 0).and_then(|s| lights.iter().position(|l| l.key == s.key));
            match (slot.as_mut(), found) {
                (Some(s), Some(j)) => s.j = j,
                _ => *slot = None,
            }
        }
        let held = |st: &State, j: usize| st.slots.iter().flatten().any(|s| s.j == j && s.wanted);
        let mut ranked: Vec<(f32, usize)> = lights
            .iter()
            .enumerate()
            .filter(|(_, l)| l.range > 2.0 * NEAR && l.color.max_element() > 0.0)
            .map(|(j, l)| (rank(l, eye) * if held(st, j) { HOLD } else { 1.0 }, j))
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let wanted: Vec<usize> = ranked.iter().take(budget).map(|&(_, j)| j).collect();
        for slot in st.slots.iter_mut() {
            let Some(s) = slot else { continue };
            s.wanted = wanted.contains(&s.j);
            s.strength = approach(s.strength, if s.wanted { 1.0 } else { 0.0 }, step);
            if !s.wanted && s.strength <= 0.0 {
                *slot = None;
            }
        }
        for &j in &wanted {
            if st.slots.iter().flatten().any(|s| s.j == j) {
                continue;
            }
            let Some(free) = st.slots[..budget].iter().position(Option::is_none) else { break };
            let l = lights[j];
            let new = l.key == 0 || !st.seen.contains(&l.key);
            st.slots[free] = Some(Slot { key: l.key, at: l.at, range: map_range(&l, None), strength: if new { 1.0 } else { approach(0.0, 1.0, step) }, wanted: true, still: 0.0, cache: None, dirty: [true; 6], j });
        }
        st.seen = lights.iter().map(|l| l.key).filter(|&k| k != 0).collect();
    }

    /// Whether a mover casts for the light at `at` reaching `range`: in its
    /// reach, and not round it (a body whose own box holds the light; for the
    /// personal light, the body under it).
    fn casts(&self, m: &Mover, at: Vec3, range: f32, personal: bool) -> bool {
        match m {
            Mover::Model(m) => {
                if !m.batches.iter().any(|(_, _, passes, lod)| passes.first().is_some_and(|p| p.blend == 0) && crate::level_drawn(*lod, m.level)) {
                    return false;
                }
                if m.world.get().is_some_and(|b| !meets(b, at, range)) {
                    return false;
                }
                // the personal light's own body casts, but only down
                // (`under_personal`: the owner, 2026-11-12, "it shows it for
                // other chars but not the player themselves")
                (personal && under_personal(m, at)) || !m.holds(at)
            }
            Mover::Prop(_, p) => p.posed.get().is_some_and(|b| meets(b, at, range)) && p.batches.iter().any(|(_, ps)| opaque(ps)),
        }
    }

    /// A render pass into one face, cleared.
    fn pass<'e>(&self, encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'e> {
        Self::face_pass(encoder, view, wgpu::LoadOp::Clear(1.0))
    }

    /// A render pass into one face as it is (its cache's copy, `blit`).
    fn pass_over<'e>(&self, encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView) -> wgpu::RenderPass<'e> {
        Self::face_pass(encoder, view, wgpu::LoadOp::Load)
    }

    fn face_pass<'e>(encoder: &'e mut wgpu::CommandEncoder, view: &wgpu::TextureView, load: wgpu::LoadOp<f32>) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("light shadow face"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// The instances near a light (`near`) that are in face `face` of its
    /// map (its uniform `layer`), in runs of neighbouring instances of a
    /// member. Returns the draw calls.
    #[allow(clippy::too_many_arguments)]
    fn statics(&self, r: &Renderer, pass: &mut wgpu::RenderPass<'_>, near: &[(&GpuGroup, &Member, usize)], at: Vec3, range: f32, face: usize, g: f32, layer: usize, current: &mut Option<bool>) -> u32 {
        let here = |&(_, m, i): &(&GpuGroup, &Member, usize)| {
            let b = m.boxes[i];
            in_face(face, (b.0 - at, b.1 - at), range, g)
        };
        let mut draws = 0;
        let mut bound: Option<*const GpuGroup> = None;
        let mut layer_bound = false;
        let mut k = 0;
        while k < near.len() {
            if !here(&near[k]) {
                k += 1;
                continue;
            }
            // a run: the same member, instance after instance
            let (gr, m, first) = near[k];
            let mut n = 1;
            while k + n < near.len() && std::ptr::eq(near[k + n].1, m) && near[k + n].2 == first + n && here(&near[k + n]) {
                n += 1;
            }
            k += n;
            if bound.is_none() {
                pass.set_bind_group(0, &r.frame_bg, &[]);
                pass.set_bind_group(2, &r.identity_palette, &[]);
                pass.set_bind_group(3, &self.face_bgs[layer], &[]);
            }
            if bound != Some(gr as *const GpuGroup) {
                pass.set_vertex_buffer(0, gr.vertices.slice(..));
                pass.set_vertex_buffer(1, gr.instances.slice(..));
                pass.set_vertex_buffer(2, gr.statics.slice(..));
                pass.set_index_buffer(gr.indices.slice(..), wgpu::IndexFormat::Uint32);
                bound = Some(gr as *const GpuGroup);
            }
            // a terrain's chunks (`Member::chunks`): those in the face
            // alone, from the light (0) rather than NEAR along its axis,
            // as a vertex turned from the light is put back up to
            // BACK_PUSH along its ray (`light_cast_clip`) and its
            // triangle may then reach past NEAR; nothing past the far
            // plane or a side is ever drawn, so the face is the same
            let (solid, tested) = m.cast_runs(|c| in_face_from(face, (c.lo - at, c.hi - at), 0.0, range, g));
            // a solid layer's vertex reads no layer: any bound will do
            let any = m.batches.iter().flat_map(|(_, p)| p).next();
            let i0 = m.instance0 + first as u32;
            for (r, p) in solid.into_iter().map(|r| (r, None)).chain(tested.into_iter().map(|(r, p)| (r, Some(p)))) {
                if *current != Some(p.is_none()) {
                    pass.set_pipeline(if p.is_none() { &self.solid } else { &self.caster });
                    *current = Some(p.is_none());
                }
                if let Some(p) = p.or(any.filter(|_| !layer_bound)) {
                    pass.set_bind_group(1, &p.bg, &[]);
                    layer_bound = true;
                }
                pass.draw_indexed(r, 0, i0..i0 + n as u32);
                draws += 1;
            }
        }
        draws
    }

    /// The draws `movers` gives a body but the light's own, in their order
    /// (`bundles`).
    fn model_cmds<'a>(&'a self, r: &Renderer, m: &'a GpuModel, out: &mut Vec<crate::bundles::Cmd<'a>>) {
        out.clear();
        for (indices, range, p, solid) in m.cast_draws(false) {
            // (a solid one's reads no layer: not one of the model's, whose
            // texture it would keep)
            let layer = if !solid { Some(p.bind_group()) } else { out.is_empty().then(|| r.plain_bg.clone()) };
            out.push(crate::bundles::Cmd { pipeline: if solid { &self.mover_solid } else { &self.mover }, layer, indices, range });
        }
    }

    /// The movers `here` into a face (its uniform `layer`): a model's opaque
    /// layers of the level it draws, a prop's instances whose boxes `inside`
    /// the face takes (`Member::posed_each`; the rest would draw nothing in
    /// it), neighbours drawn as one. Returns the draw calls.
    #[allow(clippy::too_many_arguments)]
    fn movers(&self, r: &Renderer, pass: &mut wgpu::RenderPass<'_>, here: &[&&Mover], layer: usize, current: &mut Option<bool>, own: Option<Vec3>, inside: &dyn Fn((Vec3, Vec3)) -> bool) -> u32 {
        if here.is_empty() {
            return 0;
        }
        // the movers' own pipelines (held on the near plane): what the
        // statics set is not theirs, and theirs is not the statics'; and the
        // player's own body under the personal light (`own`) its own
        let mut mine = None;
        let mut set_pipeline = |pass: &mut wgpu::RenderPass<'_>, solid: bool, own: bool| {
            if mine != Some((solid, own)) {
                pass.set_pipeline(match (solid, own) {
                    (_, true) => &self.own,
                    (true, false) => &self.mover_solid,
                    (false, false) => &self.mover,
                });
                mine = Some((solid, own));
            }
        };
        *current = None;
        let mut draws = 0;
        let mut layer_bound = false;
        // the bodies whose draws are the last frame's first, each its bundle
        // (`bundles`), all in one call; then the rest. (Depth alone, the nearest
        // kept: their order does not show)
        let mut kept = vec![false; if r.keeps { here.len() } else { 0 }];
        if r.keeps {
            let (mut next, mut cmds) = (Vec::new(), Vec::new());
            for (m, kept) in here.iter().zip(&mut kept) {
                let Mover::Model(m) = **m else { continue };
                if own.is_some_and(|at| under_personal(m, at)) {
                    continue;
                }
                self.model_cmds(r, m, &mut cmds);
                if let Some(b) = crate::bundles::bundle(r.pack.frame(), &r.device, m, crate::bundles::LAMPS + layer as u32, [Some(&r.frame_bg), Some(&self.face_bgs[layer])], &cmds, None, FORMAT) {
                    next.push(b);
                    draws += cmds.len() as u32;
                    *kept = true;
                }
            }
            if !next.is_empty() {
                pass.execute_bundles(&next);
            }
        }
        pass.set_bind_group(0, &r.frame_bg, &[]);
        pass.set_bind_group(3, &self.face_bgs[layer], &[]);
        for (k, m) in here.iter().enumerate() {
            if kept.get(k) == Some(&true) {
                continue;
            }
            match **m {
                Mover::Model(m) => {
                    let mine = own.is_some_and(|at| under_personal(m, at));
                    pass.set_vertex_buffer(0, m.vertices.slice(..));
                    pass.set_vertex_buffer(1, m.instances.slice(..));
                    pass.set_vertex_buffer(2, m.statics.slice(..));
                    pass.set_bind_group(2, &m.palette_bg, &[]);
                    // the own body's fragments are cut: every layer bound
                    for (indices, range, p, solid) in m.cast_draws(mine) {
                        pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                        set_pipeline(pass, solid, mine);
                        if !solid || !layer_bound {
                            pass.set_bind_group(1, &p.bind_group(), &[]);
                            layer_bound = true;
                        }
                        pass.draw_indexed(range, 0, 0..m.instance_count);
                        draws += 1;
                    }
                }
                Mover::Prop(gr, p) => {
                    pass.set_vertex_buffer(0, gr.vertices.slice(..));
                    pass.set_index_buffer(gr.indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.set_bind_group(2, &r.identity_palette, &[]);
                    let (i0, n) = (p.instance0 as u64, p.instances as u64);
                    pass.set_vertex_buffer(1, gr.instances.slice(i0 * 64..(i0 + n) * 64));
                    pass.set_vertex_buffer(2, gr.statics.slice(i0 * 16..(i0 + n) * 16));
                    // its instances in the face, in runs (all, with no boxes)
                    let each = p.posed_each.borrow();
                    let mut runs: Vec<std::ops::Range<u32>> = Vec::new();
                    if each.is_empty() {
                        runs.push(0..p.instances);
                    } else {
                        for (i, &b) in each.iter().enumerate().take(p.instances as usize) {
                            if !inside(b) {
                                continue;
                            }
                            match runs.last_mut() {
                                Some(run) if run.end == i as u32 => run.end += 1,
                                _ => runs.push(i as u32..i as u32 + 1),
                            }
                        }
                    }
                    for (indices, passes) in p.batches.iter().filter(|(_, ps)| opaque(ps)) {
                        for q in passes.iter().filter(|q| q.blend == 0) {
                            set_pipeline(pass, q.solid, false);
                            if !q.solid || !layer_bound {
                                pass.set_bind_group(1, &q.bg, &[]);
                                layer_bound = true;
                            }
                            for run in &runs {
                                pass.draw_indexed(indices.clone(), 0, run.clone());
                                draws += 1;
                            }
                        }
                    }
                }
            }
        }
        draws
    }
}

/// The instances of the groups' members that do not move whose boxes meet
/// the light's sphere at `at` reaching `range` (a member's whole box tested
/// first), member by member, instance by instance, but the light's own
/// fixture: one whose box holds the light and is no more than [`FIXTURE`]
/// across.
fn near<'g>(groups: &[&'g GpuGroup], at: Vec3, range: f32) -> Vec<(&'g GpuGroup, &'g Member, usize)> {
    let fixture = |b: &(Vec3, Vec3)| b.0.cmple(at).all() && at.cmple(b.1).all() && (b.1 - b.0).max_element() <= FIXTURE;
    let mut out = Vec::new();
    for gr in groups {
        for m in &gr.members {
            if m.moves || m.instances == 0 || m.bounds.is_some_and(|b| !meets(b, at, range)) || !m.batches.iter().any(|(_, p)| opaque(p)) {
                continue;
            }
            out.extend(m.boxes.iter().enumerate().filter(|(_, b)| meets(**b, at, range) && !fixture(b)).map(|(i, _)| (*gr, m, i)));
        }
    }
    out
}

/// A group's batch casts when its first layer is opaque.
fn opaque(passes: &[Material]) -> bool {
    passes.first().is_some_and(|p| p.blend == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pass that draws a kept face into its live one (`Points::by_pass`)
    /// writes every one of the format's 65,536 depths as it is.
    #[test]
    fn a_face_drawn_over_is_the_face_copied() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(), ..Default::default() })) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
        r.set_dynamic_lighting(&device, true);
        r.set_light_shadows(&device, true);
        let p = r.points.as_ref().unwrap();
        let Some((live, cache)) = &p.blit else {
            eprintln!("SKIP: no copies of depth here");
            return;
        };
        let n = p.size;
        let extent = wgpu::Extent3d { width: n, height: n, depth_or_array_layers: 1 };
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(n * 2), rows_per_image: None };
        let depths: Vec<u16> = (0..n * n).map(|k| (k % 65_536) as u16).collect();
        queue.write_texture(cache.as_image_copy(), bytemuck::cast_slice(&depths), layout, extent);
        let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (n * n * 2) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut enc = device.create_command_encoder(&Default::default());
        {
            // (the faces' uniform as made, all nothing: the first layer)
            let mut pass = p.pass(&mut enc, &p.live[0]);
            pass.set_pipeline(&p.copy);
            pass.set_bind_group(0, &p.face_bgs[0], &[]);
            pass.set_bind_group(1, &p.copy_bg, &[]);
            pass.draw(0..3, 0..1);
        }
        enc.copy_texture_to_buffer(live.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout }, extent);
        queue.submit([enc.finish()]);
        back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let out: Vec<u16> = bytemuck::cast_slice(&back.slice(..).get_mapped_range().unwrap()).to_vec();
        assert!(n * n >= 65_536, "every depth is in the face");
        assert_eq!(out.iter().zip(&depths).filter(|(a, b)| a != b).count(), 0);
    }

    /// A solid box from `lo` to `hi`.
    fn block(lo: Vec3, hi: Vec3) -> esf::Model {
        let mut m = esf::Model::default();
        let (c, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
        let mut indices = Vec::new();
        for (f, u) in FACES {
            let r = f.cross(u);
            let base = m.pos.len() as u32;
            for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                m.pos.push((c + (f + r * a + u * b) * h).to_array());
                m.uv.push([0.0; 2]);
                m.normal.push(f.to_array());
                m.color.push([0.0, 0.0, 0.0, 1.0]);
            }
            indices.extend([0, 2, 1, 0, 3, 2, 0, 1, 2, 0, 2, 3].map(|i| base + i));
        }
        let layer = esf::Layer { flags: 0, texture: 0, wrap: 1, blend: 0, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
        m.batches = vec![esf::Batch { material: 0, layers: vec![layer], indices, lod: None }];
        m
    }

    /// Faces left out (`face_seen`) with a light that moves on its leash (`leash`) and off it while
    /// its faces are out of view and come into it, and with another view drawn
    /// into part of the screen after each frame (`draw_viewport`), which looks
    /// the other way and reads faces the frame left out: every picture is the
    /// one with every face drawn. The controls: faces are left out by both
    /// views, the light's map moves in some frames and stays in more, and the
    /// shadows are seen.
    #[test]
    fn a_face_left_out_is_right_when_next_seen() {
        // (a row of it copied is a multiple of 256 bytes)
        const SIZE: u32 = 192;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let none = |_: i32| None;
        let origin = Vec3::new(25_300.0, 60.0, 15_700.0);
        let at = |v: Vec3| Mat4::from_translation(origin + v).to_cols_array_2d();
        let run = |all: bool, maps: bool, parts: bool| {
            let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
            r.set_dynamic_lighting(&device, true);
            r.set_light_shadows(&device, maps);
            if let Some(p) = r.points.as_ref() {
                p.all_faces.set(all);
            }
            let (floor, post) = (block(Vec3::new(-30.0, -1.0, -30.0), Vec3::new(30.0, 0.0, 30.0)), block(Vec3::new(-0.4, 0.0, -0.4), Vec3::new(0.4, 3.0, 0.4)));
            let posts: Vec<_> = [(-6.0, -4.0), (5.0, -6.0), (7.0, 5.0), (-4.0, 7.0), (0.0, -9.0), (-10.0, 1.0)].iter().map(|&(x, z)| at(Vec3::new(x, 0.0, z))).collect();
            let part = |model, instances| crate::GroupPart { model, instances, statics: &[], moves: false, baked: false };
            let here = [at(Vec3::ZERO)];
            let group = r.upload_group(&device, &queue, &[part(&floor, &here[..]), part(&post, &posts[..])], &none);
            let walker = r.upload(&device, &queue, &post, &here, &none);
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: crate::TARGET_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let (tv, depth) = (t.create_view(&Default::default()), crate::depth_view(&device, SIZE, SIZE));
            let (mut frames, mut unseen, mut whole) = (Vec::new(), Vec::new(), Vec::new());
            for k in 0..96 {
                let t_s = k as f32 / 15.0;
                r.scroll_time = Some(t_s);
                r.set_instances(&queue, &walker, &[at(Vec3::new(3.0 * (t_s * 2.0).cos(), 0.0, 5.0 * (t_s * 1.3).sin()))]);
                // a light of the moment swaying within its leash, and a step
                // off it every 24 frames (its map then follows, at the end of
                // the leash, through most of a sway); and a fire
                let step = (k / 24) as f32;
                let sway = Vec3::new((t_s * 9.0).sin(), 0.0, (t_s * 7.0).cos()) * (MOMENT_HOLD * 0.3);
                let moment = lit::PointLight { at: origin + Vec3::new(-3.0 + step * 0.9, 2.0, 3.0 - step * 0.7) + sway, range: 14.0, color: Vec3::new(0.3, 0.5, 0.9), fixed: false, over_bake: false, key: (1 << 40) | 3 };
                let fire = lit::PointLight { at: origin + Vec3::new(6.0, 2.5, -2.0), range: 14.0, color: Vec3::new(0.9, 0.5, 0.3), fixed: true, over_bake: false, key: 2 };
                let lights = lit::Lights::new(&[moment, fire]);
                let view = |turn: f32, eye: Vec3| {
                    let eye = origin + eye;
                    let camera = (glam::camera::rh::proj::directx::perspective(50f32.to_radians(), 1.0, 0.1, 800.0), glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::new(turn.sin(), -0.25, turn.cos()), Vec3::Y));
                    View { eye, camera: Some(camera), sun: Vec3::ZERO, ambient: Vec3::splat(0.05), clear: Vec3::ZERO, lights: Some(lights), ..View::daylight(camera.0 * camera.1) }
                };
                let turn = k as f32 * std::f32::consts::TAU / 40.0;
                let items = [Draw::Group(&group), Draw::Model(&walker)];
                for p in 0..1 + parts as usize {
                    let mut enc = device.create_command_encoder(&Default::default());
                    if p == 0 {
                        r.draw(&queue, &mut enc, &tv, &depth, &view(turn, Vec3::new(1.0, 2.0, 0.5)), &items);
                    } else {
                        r.draw_viewport(&queue, &mut enc, &tv, &depth, &view(turn + std::f32::consts::PI, Vec3::new(-2.0, 2.0, 1.0)), &items, [50, 30, 90, 90]);
                    }
                    let back = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (SIZE * SIZE * 4) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
                    enc.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &back, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE * 4), rows_per_image: None } }, t.size());
                    queue.submit([enc.finish()]);
                    back.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
                    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                    frames.push(back.slice(..).get_mapped_range().unwrap().to_vec());
                    if let Some(d) = r.light_shadow_drawn() {
                        unseen.push(d.unseen);
                        whole.push(d.whole);
                    }
                }
            }
            (frames, unseen, whole)
        };
        for parts in [false, true] {
            let (every, ..) = run(true, true, parts);
            let (seen, unseen, whole) = run(false, true, parts);
            for (k, (a, b)) in every.iter().zip(&seen).enumerate() {
                let off = a.iter().zip(b).filter(|(a, b)| a != b).count();
                assert_eq!(off, 0, "picture {k} (into part of the screen too: {parts}): bytes that differ");
            }
            let step = 1 + parts as usize;
            for p in 0..step {
                let out = unseen.iter().skip(p).step_by(step).filter(|n| **n > 0).count();
                assert!(out > 48, "the control: faces left out in {out} of 96 by view {p}");
            }
            let moved = whole.iter().filter(|n| **n > 0).count();
            assert!(moved >= 6 && moved < whole.len() / 2, "the control: a map drawn whole in {moved} of {}", whole.len());
            let (bare, ..) = run(true, false, parts);
            let differ = every.iter().zip(&bare).filter(|(a, b)| a != b).count();
            assert!(differ > every.len() / 2, "the control: shadows seen in {differ} of {}", every.len());
        }
    }

    /// A light's faces nothing in the view reads are not drawn (`face_seen`)
    /// and no pixel shows it: a camera turning all the way round among three
    /// lights (one that never stands still, so drawn whole; two from their
    /// caches), a mover walking about them and a fourth light passing, every
    /// frame the one with every face drawn, for one view and for two eyes.
    /// The controls: faces are left out in most frames, none with every face
    /// asked for; and the shadows are there to be wrong (the maps off, the
    /// frames differ).
    #[test]
    fn faces_out_of_view_are_left_out_of_the_same_picture() {
        const SIZE: u32 = 160;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let none = |_: i32| None;
        let origin = Vec3::new(25_300.0, 60.0, 15_700.0);
        let at = |v: Vec3| Mat4::from_translation(origin + v).to_cols_array_2d();
        let run = |all: bool, maps: bool, eyes: bool| {
            let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
            r.set_dynamic_lighting(&device, true);
            r.set_light_shadows(&device, maps);
            if let Some(p) = r.points.as_ref() {
                p.all_faces.set(all);
            }
            let (floor, post) = (block(Vec3::new(-30.0, -1.0, -30.0), Vec3::new(30.0, 0.0, 30.0)), block(Vec3::new(-0.4, 0.0, -0.4), Vec3::new(0.4, 3.0, 0.4)));
            let posts: Vec<_> = [(-6.0, -4.0), (5.0, -6.0), (7.0, 5.0), (-4.0, 7.0), (0.0, -9.0), (-10.0, 1.0)].iter().map(|&(x, z)| at(Vec3::new(x, 0.0, z))).collect();
            let part = |model, instances| crate::GroupPart { model, instances, statics: &[], moves: false, baked: false };
            let here = [at(Vec3::ZERO)];
            let group = r.upload_group(&device, &queue, &[part(&floor, &here[..]), part(&post, &posts[..])], &none);
            let walker = r.upload(&device, &queue, &post, &here, &none);
            let (mut frames, mut unseen, mut whole, mut copied) = (Vec::new(), Vec::new(), 0, 0);
            for k in 0..48 {
                let t = k as f32 / 15.0;
                r.scroll_time = Some(t);
                let turn = k as f32 * std::f32::consts::TAU / 32.0;
                r.set_instances(&queue, &walker, &[at(Vec3::new(3.0 * (t * 2.0).cos(), 0.0, 5.0 * (t * 1.3).sin()))]);
                let fire = |v: Vec3, key| lit::PointLight { at: origin + v, range: 14.0, color: Vec3::new(0.9, 0.5, 0.3), fixed: true, over_bake: false, key };
                let lights = lit::Lights::new(&[fire(Vec3::new(-8.0, 2.0, -6.0), 1), fire(Vec3::new(8.0, 2.5, 2.0), 2), fire(Vec3::new((t * 3.0).sin() * 4.0, 2.2, 8.0), 3), fire(Vec3::new(t * 6.0 - 9.0, 1.8, -2.0), 4)]);
                let eye = origin + Vec3::new(1.0, 2.0, 0.5);
                let look = Vec3::new(turn.sin(), -0.25, turn.cos());
                let proj = |fov: f32| glam::camera::rh::proj::directx::perspective(fov.to_radians(), 1.0, 0.1, 800.0);
                let side = look.cross(Vec3::Y).normalize() * 0.05;
                let from = |a: Vec3| glam::camera::rh::view::look_at_mat4(a, a + look, Vec3::Y);
                let view = |a: Vec3| View { eye, camera: Some((proj(60.0), from(a))), sun: Vec3::ZERO, ambient: Vec3::splat(0.05), clear: Vec3::ZERO, lights: Some(lights), ..View::daylight(proj(60.0) * from(a)) };
                let items = [Draw::Group(&group), Draw::Model(&walker)];
                let both = proj(64.0) * from(eye - look.normalize() * 0.2);
                let n = if eyes { 2 } else { 1 };
                for e in 0..n {
                    r.set_eye(e, n, eyes.then_some(both));
                    let a = if eyes { eye + side * (e as f32 * 2.0 - 1.0) } else { eye };
                    frames.push(crate::capture(&device, &queue, &mut r, SIZE, SIZE, &view(a), &items, None));
                }
                r.set_eye(0, 1, None);
                if let Some(d) = r.light_shadow_drawn() {
                    unseen.push(d.unseen);
                    (whole, copied) = (whole + d.whole, copied + d.copied);
                }
            }
            (frames, unseen, whole, copied)
        };
        for eyes in [false, true] {
            let (every, none_out, whole, copied) = run(true, true, eyes);
            let (seen, out, whole_seen, copied_seen) = run(false, true, eyes);
            for (k, (a, b)) in every.iter().zip(&seen).enumerate() {
                let worst = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
                assert_eq!(worst, Some(0), "picture {k} (two eyes: {eyes})");
            }
            assert!(none_out.iter().all(|n| *n == 0) && out.iter().filter(|n| **n >= 4).count() > out.len() / 2, "faces left out: {none_out:?}, {out:?}");
            assert!(whole_seen < whole && copied_seen <= copied, "whole {whole_seen} of {whole}, copied {copied_seen} of {copied}");
            let (bare, ..) = run(true, false, eyes);
            let differ = every.iter().zip(&bare).filter(|(a, b)| a != b).count();
            assert!(differ > every.len() / 2, "the control: shadows seen in {differ} of {}", every.len());
        }
    }

    /// A body cast with its solid batches joined (`GpuModel::cast_draws`) is
    /// the picture of it with every batch cast apart, by the sun and by a
    /// fire, at each level of detail: batches in no level and in two, one of
    /// two layers, one cut by its texture's alpha, one blended (casting
    /// nothing), one of no layer drawn (`passes_used`). The controls: fewer
    /// draws; the levels differ; with no shadows the picture does.
    #[test]
    fn a_body_cast_joined_is_the_same_as_apart() {
        const SIZE: u32 = 192;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        // the texture 7: clear on its left half
        let leaf = |id: i32| (id == 7).then(|| esf::Image { width: 8, height: 8, rgba: (0..64).flat_map(|k| [255, 255, 255, if k % 8 < 4 { 0 } else { 255 }]).collect(), alpha: true });
        let layer = |texture, blend| esf::Layer { flags: 0, texture, wrap: 1, blend, color: [255; 4], uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] };
        // upright squares side by side, a part each, seen from both sides
        let mut body = esf::Model::default();
        for (k, (lod, layers)) in [
            (Some(1), vec![layer(0, 0)]),
            (None, vec![layer(0, 0)]),
            (Some(0), vec![layer(0, 0), layer(0, 0)]),
            (None, vec![layer(7, 0)]),
            (Some(0), vec![layer(0, 0)]),
            (None, vec![layer(0, 1)]),
            (None, vec![layer(7, 0), layer(0, 0)]),
            (Some(1), vec![layer(0, 0)]),
            (None, vec![layer(0, 0)]),
        ]
        .into_iter()
        .enumerate()
        {
            let x = k as f32 - 4.5;
            let base = body.pos.len() as u32;
            for (a, b) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                body.pos.push([x + a * 0.8, 0.3 + b * (1.0 + 0.2 * k as f32), 0.0]);
                body.uv.push([a, b]);
                body.normal.push([0.0, 0.0, 1.0]);
                body.color.push([0.0, 0.0, 0.0, 1.0]);
            }
            body.batches.push(esf::Batch { material: k as _, layers, indices: [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2].map(|i| base + i).to_vec(), lod });
        }
        let none = |_: i32| None;
        let mut flat = esf::Model { pos: vec![[-12.0, 0.0, -12.0], [-12.0, 0.0, 12.0], [12.0, 0.0, 12.0], [12.0, 0.0, -12.0]], uv: vec![[0.0; 2]; 4], normal: vec![[0.0, 1.0, 0.0]; 4], color: vec![[0.0, 0.0, 0.0, 1.0]; 4], ..Default::default() };
        flat.batches = vec![esf::Batch { material: 0, layers: vec![layer(0, 0)], indices: vec![0, 1, 2, 0, 2, 3], lod: None }];
        let eye = Vec3::new(0.0, 14.0, 6.0);
        let vp = glam::camera::rh::proj::directx::perspective(80f32.to_radians(), 1.0, 0.3, 800.0) * glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y);
        let fire = lit::PointLight { at: Vec3::new(0.5, 4.0, 5.0), range: 25.0, color: Vec3::new(0.7, 0.3, 0.2), fixed: true, over_bake: false, key: 5 };
        let shot = |apart: bool, shadows: bool, level: u8, used: usize| {
            let mut r = Renderer::new(&device, &queue, crate::TARGET_FORMAT);
            r.set_dynamic_lighting(&device, true);
            r.set_sun_shadows(&device, shadows);
            r.set_light_shadows(&device, shadows);
            let ground = r.upload(&device, &queue, &flat, &[crate::IDENTITY], &none);
            let mut b = r.upload(&device, &queue, &body, &[crate::IDENTITY], &leaf);
            (b.level, b.passes_used) = (Some(level), used);
            if apart {
                b.joined = None;
            }
            let view = View { eye, sun: Vec3::splat(0.35), sun_dir: Vec3::new(0.2, -1.0, -0.9).normalize(), ambient: Vec3::splat(0.05), clear: Vec3::ZERO, lights: Some(lit::Lights::new(&[fire])), ..View::daylight(vp) };
            let px = crate::capture(&device, &queue, &mut r, SIZE, SIZE, &view, &[Draw::Model(&ground), Draw::Model(&b)], None);
            (px, b.cast_draws(false).len(), b.cast_draws(true).len())
        };
        let mut levels = Vec::new();
        for level in [0, 1] {
            for used in [usize::MAX, 1] {
                let (apart, each, tested) = shot(true, true, level, used);
                let (joined, few, tested_too) = shot(false, true, level, used);
                assert!(apart == joined, "level {level}, {used} layers");
                assert!(few < each && few >= 2, "{few} draws for {each}");
                assert_eq!(tested, tested_too, "cut fragments: every layer apart still");
                assert!(shot(false, false, level, used).0 != joined, "the control: shadows seen");
                levels.push(joined);
            }
        }
        assert!(levels[0] != levels[2], "the control: the levels are two shapes");
    }

    /// A terrain's chunk is left out of a face (`statics`, `Member::chunks`)
    /// only where none of it lands in the face's map: points all round a
    /// light, each as it is and put back as a vertex turned from the light
    /// is (`light_cast_clip`, BACK_PUSH along its ray); any that the face's
    /// matrix takes inside its clip volume is in the face by the chunks'
    /// test, from 0 along the face's axis. Some land in each face, some not.
    #[test]
    fn a_chunk_left_out_of_a_face_draws_nothing_in_it() {
        let (far, g) = (20.0, widen(512));
        let mut seed = 0x9E37_79B9u32;
        let mut rand = move || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32
        };
        let mut landed = [0u32; 6];
        let mut out = [0u32; 6];
        for _ in 0..40_000 {
            // (nearer the light more often: what the near plane decides)
            let p = (Vec3::new(rand(), rand(), rand()) * 2.0 - 1.0) * 30.0 * rand() * rand();
            for q in [p, p * (1.0 + BACK_PUSH / p.length().max(1e-6))] {
                for face in 0..6 {
                    let c = face_matrix(face, far, g) * q.extend(1.0);
                    // inside by a hair (CHUNK_PAD keeps a vertex's rounding in)
                    let w = c.w * (1.0 - 1e-5);
                    if c.w > 0.0 && c.x.abs() <= w && c.y.abs() <= w && c.z >= 1e-6 && c.z <= w {
                        landed[face] += 1;
                        assert!(in_face_from(face, (p, p), 0.0, far, g), "face {face}: {p} (as drawn {q}) lands in it: {c}");
                    } else {
                        out[face] += 1;
                    }
                }
            }
        }
        assert!(landed.iter().all(|&n| n > 500) && out.iter().all(|&n| n > 500), "landed {landed:?}, out {out:?}");
    }

    /// Every filter, alone and with the sun.
    const FILTERS: [(bool, Filter); 6] =
        [(false, Filter::Wide), (true, Filter::Wide), (false, Filter::Narrow), (true, Filter::Narrow), (false, Filter::One), (true, Filter::One)];

    /// lit.wgsl's point lines are there to change, once each, alone and
    /// after the sun's change: a change to either (another branch's) fails
    /// here, not as shadows that never come.
    /// lit.wgsl and lightshadow.wgsl as a Windows checkout ends their lines
    /// (`\r\n`, git's `core.autocrlf`, as the Windows release was built
    /// until 2026-11-12, when it never made Light Shadows): every filter's
    /// module, alone and with the sun, the one a `\n` checkout makes. The
    /// control: the point line itself is not in the text as it stands.
    #[test]
    fn the_receivers_are_made_from_a_windows_checkout() {
        let crlf = |s: &str| crate::lf(s).replace('\n', "\r\n");
        let (lit, shadow) = (crlf(include_str!("lit.wgsl")), crlf(include_str!("lightshadow.wgsl")));
        assert!(!lit.contains(POINT_LINE) && !shadow.contains(&format!("{TENT}{WIDE}")), "the control: unfound as the text stands");
        for (sun, filter) in FILTERS {
            let made = receivers_from(&lit, &shadow, sun, filter);
            assert!(made.is_some(), "sun {sun} {filter:?}: made");
            assert_eq!(made, receivers_wgsl(sun, filter), "sun {sun} {filter:?}: as a \\n checkout's");
        }
    }

    #[test]
    fn the_receivers_take_the_point_lines() {
        for (sun, filter) in FILTERS {
            let s = receivers_wgsl(sun, filter).expect("lit.wgsl's point lines");
            let tent = s.contains(TENT);
            assert_eq!((s.contains(WIDE), s.contains(NARROW), s.contains(ONE)), (filter == Filter::Wide, filter == Filter::Narrow, filter == Filter::One), "{filter:?}'s comparisons alone");
            assert_eq!(tent, filter != Filter::One, "the tent's texels only for a tent");
            assert!(s.contains("light_shadow(j, i, n)") && s.contains("light_shadow(j, i, vec3<f32>(0.0, 1.0, 0.0))"));
            assert!(!s.contains(POINT_LINE) && !s.contains(PLANT_LINE), "the unshadowed lines gone");
            assert!(s.contains("fn light_shadow") && s.contains("fn fs_lit_baked"));
            assert_eq!(s.contains("fn sun_shadow"), sun, "the sun's with it alone");
            assert_eq!(s.contains("min(i.base.w, sun_shadow(i, n))"), sun);
        }
        assert!(CAST_WGSL.contains("fn vs_light_cast") && CAST_WGSL.contains("fn vs_light_cast_solid"));
        assert!(CAST_WGSL.contains("fn vs_light_cast_mover") && CAST_WGSL.contains("fn vs_light_cast_solid_mover"));
    }

    /// Natively the wide tent, in a page and on Android the narrow one, and
    /// in a page on WebGL2 one comparison looked up 1.5 texels off the
    /// surface, as a page drew them before the tent; the control: a native
    /// renderer on GL (Linux's fallback, the tests' second backend) keeps the
    /// tent, and so does a page on WebGPU.
    #[test]
    fn webgl2_takes_one_comparison() {
        use wgpu::Backend;
        assert_eq!(Filter::of(true, true, Backend::Gl), Filter::One, "a page on WebGL2");
        assert_eq!(Filter::of(true, true, Backend::BrowserWebGpu), Filter::Narrow, "a page on WebGPU");
        assert_eq!(Filter::of(false, true, Backend::Vulkan), Filter::Narrow, "Android");
        assert_eq!(Filter::of(false, true, Backend::Gl), Filter::Narrow, "Android on GL");
        assert_eq!(Filter::of(false, false, Backend::Gl), Filter::Wide, "natively on GL");
        assert_eq!(Filter::of(false, false, Backend::Vulkan), Filter::Wide);
        assert_eq!((Filter::Wide.reach(), Filter::Narrow.reach(), Filter::One.reach()), (3.0, 2.0, 1.5));
        assert_eq!(Filter::of(false, REACH < 3.0, Backend::Vulkan).reach(), REACH, "the platform's tent reaches REACH");
        assert!(GUARD >= Filter::One.reach() + 0.5, "one comparison's texels stay inside its face");
    }

    /// Every receivers' module (with the sun's map or not, each filter), the
    /// casters' and the copy's parse and validate, the narrow and the one
    /// comparison's modules too, which only a page and Android make.
    #[test]
    fn every_module_validates() {
        use wgpu::naga;
        let check = |name: &str, src: &str| {
            let module = naga::front::wgsl::parse_str(src).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(src)));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        };
        for (sun, filter) in FILTERS {
            check(&format!("receivers sun {sun} {filter:?}"), &receivers_wgsl(sun, filter).unwrap());
        }
        check("casters", CAST_WGSL);
        check("copy", include_str!("lightcopy.wgsl"));
    }

    /// `src`'s entry points as a page's WebGL2 is handed them: GLSL ES 3.00
    /// out of naga as wgpu's GL backend writes it in a browser (no
    /// `GL_EXT_texture_shadow_lod`, so a shadow array's level-0 comparison
    /// is a `textureGrad`), each (name, text); or what refused.
    fn webgl2_glsl(src: &str) -> Result<Vec<(String, String)>, String> {
        use wgpu::naga::{self, back::glsl};
        let module = naga::front::wgsl::parse_str(src).map_err(|e| e.emit_to_string(src))?;
        let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty()).validate(&module).map_err(|e| format!("{e:?}"))?;
        let options = glsl::Options {
            version: glsl::Version::Embedded { version: 300, is_webgl: true },
            writer_flags: glsl::WriterFlags::ADJUST_COORDINATE_SPACE | glsl::WriterFlags::FORCE_POINT_SIZE,
            binding_map: Default::default(),
            zero_initialize_workgroup_memory: true,
        };
        let mut out = Vec::new();
        for ep in &module.entry_points {
            let pipeline = glsl::PipelineOptions { shader_stage: ep.stage, entry_point: ep.name.clone(), multiview: None };
            let mut text = String::new();
            glsl::Writer::new(&mut text, &module, &info, &options, &pipeline, naga::proc::BoundsCheckPolicies::default())
                .and_then(|mut w| w.write().map(|_| ()))
                .map_err(|e| format!("{}: {e:?}", ep.name))?;
            out.push((ep.name.clone(), text));
        }
        Ok(out)
    }

    /// Every module a page's WebGL2 compiles comes out as GLSL ES 3.00
    /// (checked by glslang too where `glslangValidator` is installed), and
    /// a page on WebGL2 samples each shadowed light's map once where the
    /// narrow tent samples it four times; the control: a compute shader,
    /// which GLSL ES 3.00 has no stage for, is refused.
    #[test]
    fn webgl2_compiles_every_module() {
        let glslang = std::process::Command::new("glslangValidator").arg("--version").output().is_ok_and(|o| o.status.success());
        let dir = std::env::temp_dir().join(format!("lightshadow-glsl-{}", std::process::id()));
        if glslang {
            std::fs::create_dir_all(&dir).unwrap();
        }
        let mut sources: Vec<(String, String)> = FILTERS.iter().map(|&(sun, f)| (format!("receivers-sun{}-{f:?}", sun as u8), receivers_wgsl(sun, f).unwrap())).collect();
        sources.push(("casters".into(), CAST_WGSL.into()));
        sources.push(("copy".into(), include_str!("lightcopy.wgsl").into()));
        for (name, src) in &sources {
            let glsl = webgl2_glsl(src).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(!glsl.is_empty(), "{name}: no entry points");
            for (entry, text) in &glsl {
                assert!(text.starts_with("#version 300 es"), "{name} {entry}: GLSL ES 3.00");
                if glslang {
                    let stage = if text.contains("gl_Position") { "vert" } else { "frag" };
                    let file = dir.join(format!("{name}.{entry}.{stage}"));
                    std::fs::write(&file, text).unwrap();
                    let o = std::process::Command::new("glslangValidator").arg(&file).output().unwrap();
                    assert!(o.status.success(), "{name} {entry}: glslang refused it:\n{}", String::from_utf8_lossy(&o.stdout));
                }
            }
            if let Some(receiver) = name.strip_prefix("receivers-") {
                let (_, fs) = glsl.iter().find(|(e, _)| e == "fs_lit").expect("fs_lit");
                let at = fs.find("float light_shadow(").expect("light_shadow");
                let body = &fs[at..at + fs[at..].find("\n}\n").unwrap()];
                let taps = body.matches("textureGrad(").count();
                let want = if receiver.ends_with("One") { 1 } else if receiver.ends_with("Narrow") { 4 } else { 9 };
                assert_eq!(taps, want, "{name}: the light maps sampled {taps} times a light");
            }
        }
        if glslang {
            let _ = std::fs::remove_dir_all(&dir);
        }
        let refused = webgl2_glsl("@compute @workgroup_size(1) fn main() {}");
        assert!(refused.is_err(), "the control: a compute shader is no WebGL2 stage: {refused:?}");
    }

    /// Every direction falls in the face its largest axis names, and the
    /// face's matrix puts it inside the face's middle 90° (the guard band
    /// round it), at the depth `depth_map` gives its distance along the
    /// face's axis; the control, the face opposite, puts it behind.
    #[test]
    fn a_point_lands_in_its_face_at_its_depth() {
        let g = widen(512);
        assert!(g > 1.0 && g < 1.02, "{g}");
        let far = 19.2;
        let (a, b) = depth_map(far);
        let mut n = 0;
        for i in 0..2000 {
            let t = i as f32 * 0.618034;
            let v = Vec3::new((t * 7.1).sin(), (t * 3.3).cos(), (t * 5.7).sin() * (t * 1.9).cos()) * (1.0 + (i % 17) as f32);
            if v.length() < 1.0 {
                continue;
            }
            let k = face_of(v);
            let c = face_matrix(k, far, g) * v.extend(1.0);
            assert!(c.w > 0.0, "{v} in face {k}: w {}", c.w);
            let (x, y, z) = (c.x / c.w, c.y / c.w, c.z / c.w);
            assert!(x.abs() <= 1.0 / g + 1e-5 && y.abs() <= 1.0 / g + 1e-5, "{v} in face {k}: ({x}, {y}) past its 90°");
            let m = v.dot(FACES[k].0);
            assert!((z - (a - b / m)).abs() < 1e-5, "{v}: depth {z} against {}", a - b / m);
            let back = face_matrix(k ^ 1, far, g) * v.extend(1.0);
            assert!(back.w < 0.0, "the control: {v} behind the opposite face");
            n += 1;
        }
        assert!(n > 1500);
        assert!(depth_map(far).0 - depth_map(far).1 / NEAR == 0.0 && (a - b / far - 1.0).abs() < 1e-6, "0 at the near plane, 1 at the light's reach");
    }

    /// A map stays where it was drawn while its light is within its hold
    /// and follows that far behind it past it; a light of the moment's
    /// reach is drawn with room and drawn again only past it either way,
    /// a fire's and the personal light's exactly theirs.
    #[test]
    fn a_map_holds_its_place_and_reach() {
        let map = Vec3::new(1.0, 2.0, 3.0);
        assert_eq!(leash(map, map + Vec3::new(0.1, 0.0, 0.05), MOMENT_HOLD), map, "within the hold: where it was");
        let light = map + Vec3::new(0.0, 0.0, 1.0);
        let held = leash(map, light, MOMENT_HOLD);
        assert!((held - Vec3::new(1.0, 2.0, 3.0 + 1.0 - MOMENT_HOLD)).length() < 1e-6, "past it: the hold behind the light, {held}");
        assert_eq!(leash(map, light, 0.0), light, "no hold: where the light is");
        let moment = |range: f32| lit::PointLight { at: map, range, color: Vec3::ONE, fixed: false, over_bake: false, key: (1 << 40) | 3 };
        let drawn = map_range(&moment(10.0), None);
        assert_eq!(drawn, 10.0 * ROOM, "drawn with room");
        assert_eq!(map_range(&moment(10.5), Some(drawn)), drawn, "a reach eased a little: the map's");
        assert_eq!(map_range(&moment(9.5), Some(drawn)), drawn, "and a little down");
        assert_eq!(map_range(&moment(11.5), Some(drawn)), 11.5 * ROOM, "past the map's: drawn again");
        assert_eq!(map_range(&moment(8.0), Some(drawn)), 8.0 * ROOM, "well under it: drawn again");
        let fire = lit::PointLight { fixed: true, ..moment(10.0) };
        let personal = lit::PointLight { key: lit::PERSONAL_KEY, ..moment(10.0) };
        assert_eq!(map_range(&fire, Some(11.0)), 10.0, "a fire's exactly");
        assert_eq!(map_range(&personal, None), PERSONAL_MAP, "the lantern's at its full reach");
        // its reach ramping up and down: the map as drawn
        for r in [0.5, 6.0, 12.5, 19.9, 20.0, 3.0] {
            assert_eq!(map_range(&lit::PointLight { range: r, ..personal }, Some(PERSONAL_MAP)), PERSONAL_MAP, "the lantern's reach at {r}");
        }
        assert_eq!((hold(&fire), hold(&personal), hold(&moment(10.0))), (0.0, PERSONAL_HOLD, MOMENT_HOLD));
    }

    /// The player's own body casts as its lantern casts it while the
    /// lantern is over it by `OWN_OVER` of its height (a human's 1.78 under
    /// it at 3), and from that high when it stands round it (a hill giant's
    /// 4.81, a troll's 2.65); a body hovering up round it (its feet within
    /// `OWN_CLEAR` and a little of it) or not under it at all, as it is; and
    /// `OWN_CLEAR` is the casters' module's.
    #[test]
    fn a_body_round_its_lantern_casts_from_over_it() {
        let lamp = Vec3::new(10.0, 3.0, 20.0);
        let body = |feet: f32, height: f32, x: f32| (Vec3::new(x - 0.4, feet, 19.8), Vec3::new(x + 0.4, feet + height, 20.2));
        assert_eq!(own_cast(lamp, [body(0.0, 1.78, 10.0)]), None, "a human under its lantern");
        assert_eq!(own_cast(lamp, [body(0.0, 4.81, 10.0)]), Some((0.0, 4.81 * OWN_OVER, 4.81)), "a hill giant");
        assert_eq!(own_cast(lamp, [body(0.0, 2.65, 10.0)]), Some((0.0, 2.65 * OWN_OVER, 2.65)), "a troll");
        assert_eq!(own_cast(lamp, [body(2.4, 2.1, 10.0)]), None, "a body hovering round it");
        assert_eq!(own_cast(lamp, [body(0.0, 4.81, 12.0)]), None, "a giant beside it");
        assert_eq!(own_cast(lamp, [body(0.0, 1.78, 10.0), body(0.0, 4.81, 10.0)]).map(|o| o.2), Some(4.81), "the tallest under it");
        assert!(1.78 * OWN_OVER < 3.0 && 2.2 * OWN_OVER > 3.0);
        assert!(CAST_WGSL.contains(&format!("const OWN_CLEAR: f32 = {OWN_CLEAR:?};")));
    }

    /// A box is in a face where any of it is in the face's view: a box
    /// straight down the face's axis, one off to its side past the guard
    /// band out of it, one behind the near plane out of it, one past the
    /// light's reach out of it; and one across the seam with the next face
    /// in both.
    #[test]
    fn a_box_is_in_the_faces_it_meets() {
        let g = widen(512);
        let b = |c: Vec3, h: f32| (c - Vec3::splat(h), c + Vec3::splat(h));
        assert!(in_face(0, b(Vec3::new(5.0, 0.0, 0.0), 0.5), 19.0, g));
        assert!(!in_face(0, b(Vec3::new(5.0, 7.0, 0.0), 0.5), 19.0, g), "off to its side");
        assert!(!in_face(0, b(Vec3::new(0.2, 0.0, 0.0), 0.1), 19.0, g), "behind the near plane");
        assert!(!in_face(0, b(Vec3::new(25.0, 0.0, 0.0), 0.5), 19.0, g), "past its reach");
        let seam = b(Vec3::new(5.0, 5.0, 0.0), 0.3);
        assert!(in_face(0, seam, 19.0, g) && in_face(2, seam, 19.0, g), "across the seam: in both");
        assert!(meets(b(Vec3::new(10.0, 0.0, 0.0), 1.0), Vec3::ZERO, 9.5) && !meets(b(Vec3::new(10.0, 0.0, 0.0), 1.0), Vec3::ZERO, 8.5));
    }
}
