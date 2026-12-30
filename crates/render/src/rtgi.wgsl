// Traced Light's passes (`rtgi.rs`), after the opaque half of a frame, at a
// half size (`size.zw`; each texel the frame's pixel at its middle):
//
//   trace     one ray from each texel's surface (its position and normal
//             out of the frame's depth): Sky Light, how much of the sky a
//             short ray sees (1 open, toward 0 where something stands near);
//             Bounce Light, the light that comes back along a cosine-weighted
//             direction (the sky's where nothing is met; else what is met's
//             colour times the sun, one point light and last frame's light
//             there where it was on screen, and its glow)
//   temporal  that added to the texel's history (last frame's, at where the
//             texel's surface was then, its depth and normal the same), so a
//             still view gathers up to `HISTORY` frames (the dark places'
//             sky up to `SHARES_HISTORY`)
//             (and its moments, the spread of what one frame's ray brings);
//             kept as next frame's history
//   atrous    three passes of an edge-stopping blur (steps 1, 2 and 4 texels:
//             the depth and the normal must agree, the light within its own
//             noise of the middle's), the last's what the receivers read, with
//             each texel's depth before this frame's camera in w (the dark
//             places' shares: the first's kept as their history).
//
// Bounce Light's ray also says three things of the dark places (`rt::Dark`):
// whether it ran `NEAR` clear (the painted fill's corners), whether it went
// up, and whether, up, it met nothing (the sky). The trace keeps them as
// bits in its light's w; temporal and the blurs gather and blur them beside
// the light, by its history and weights (the sky's over `SHARES_HISTORY`
// frames), as shares (r, g, b; w 1 where a surface is), into the receivers'
// second texture. Before the last blur
// `adapt` reads the shares at a grid of the frame's places and moves the
// eye a step toward how much of it sees no sky (`EYE_ROW`).
//
// `adapt` also keeps the frame's light round the eye by the way its surfaces
// face (`ROUND`): the light and the shares of the surfaces at a finer grid,
// each weighed toward the six ways a surface can face, and all alike. The
// next frame's receivers take it where they have nothing of their own to
// read: what a turn brings into view (`gi.wgsl`'s `gi_round`).

enable wgpu_ray_query;
enable wgpu_ray_query_vertex_return;

struct Gi {
    // the frame's clip to its position relative to the eye, and the frame's
    // view-projection relative to its eye; last frame's
    inverse: mat4x4<f32>,
    prev: mat4x4<f32>,
    // this eye less last frame's; w 1 where last frame's textures hold it
    moved: vec4<f32>,
    // the frame's size, the half size
    size: vec4<f32>,
    // x the mode (1 Sky Light, 2 Bounce Light), y the Sky Light's reach,
    // z the frame's number, w the shift (the frame's pixels a texel, 1 << w)
    params: vec4<f32>,
    // where the light goes (the frame's sun_dir), w the sun's strength (0 down)
    sun_dir: vec4<f32>,
    // the sun's colour (linear, times its strength), w the point lights'
    sun: vec4<f32>,
    // the sky's light overhead and at the horizon (linear, times the sky's
    // strength); w the point lights' reach (times theirs), the glow's
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    // the eye less the structure's origin; w the seconds since the last run
    // (`adapt`'s step)
    eye_off: vec4<f32>,
    // x 1 where the lamps' strength and reach (sun.w, zenith.w) are the
    // torches', theirs as far as the eye is indoors (`lamp_boost`); y the
    // exposure outdoors, z the most indoors, w the eye's key (`own_boost`)
    dark: vec4<f32>,
    // Light Shadows traced (`soft_lamps`): x 1 while they are, y the lights
    // inside a model's box (a bit each, `lights`' order: the zones alone stop
    // their rays, as `sunrt.wgsl`'s `rt_lamp`), z 1 where the last run made
    // them (their history is there to read)
    lamps: vec4<f32>,
    // where the camera looks from (the character's head) less the
    // structure's origin, w 1 where told (`cut_off`)
    focus: vec4<f32>,
};

struct RtGeo {
    uv: u32,
    mask: u32,
    cut: f32,
    emissive: u32,
    color: vec4<f32>,
};

struct Light {
    at: vec4<f32>,
    color: vec4<f32>,
};

struct Lights {
    // `lit.wgsl`'s: w the fixed ones' mask, bit 31 the first is the
    // personal light
    count: vec4<u32>,
    l: array<Light, 16>,
    tiles: array<vec4<u32>, 96>,
};

@group(0) @binding(0) var tlas: acceleration_structure<vertex_return>;
@group(0) @binding(1) var<uniform> u: Gi;
@group(0) @binding(2) var<storage, read> rt_geo: array<RtGeo>;
@group(0) @binding(3) var<storage, read> rt_uv: array<vec2<f32>>;
@group(0) @binding(4) var<storage, read> rt_mask: array<u32>;
@group(0) @binding(5) var<uniform> lights: Lights;

@group(1) @binding(0) var depth: texture_2d<f32>;
@group(1) @binding(1) var ta: texture_2d<f32>;
@group(1) @binding(2) var tb: texture_2d<f32>;
@group(1) @binding(3) var gnow: texture_2d<f32>;
@group(1) @binding(4) var gprev: texture_2d<f32>;
@group(1) @binding(5) var out0: texture_storage_2d<rgba16float, write>;
@group(1) @binding(6) var out1: texture_storage_2d<rgba16float, write>;
// the dark places' shares coming in (temporal: last frame's history; the
// blurs: the pass before's)
@group(1) @binding(7) var shares: texture_2d<f32>;
// the light's moments (x its key's mean over the frames gathered, y its
// square's): temporal reads last frame's and writes this frame's, the blurs
// read this frame's (`noise`). zw track the receiver and the last sample
// blocked by a nearby posed model (see `temporal`).
@group(1) @binding(8) var moments: texture_2d<f32>;
@group(1) @binding(9) var moments_out: texture_storage_2d<rgba16float, write>;

const PI: f32 = 3.14159265;
const RT_MASK: f32 = 64.0;
// the frames a texel's history holds at most
const HISTORY: f32 = 24.0;
// the frames its share of the sky seen overhead gathers at most (`temporal`;
// its history counts them in w, the light taking up to `HISTORY`)
const SHARES_HISTORY: f32 = 256.0;
// how far a ray runs clear for its spot to count as open to the painted
// fill (the look test's: `look.wgsl`)
const NEAR: f32 = 6.0;
// the row of the receivers' shares texture whose first texel is the eye's
// (`rtgi::EYE_ROW`)
const EYE_ROW: i32 = 1152;
// the eye's step toward the frame's darkness a sixtieth of a second (a frame
// at 60; `adapt` takes as many as the time since the last run, `u.eye_off.w`)
const ADAPT: f32 = 0.03;
// how far a bounce's ray looks for what it meets, in the world's units
const BOUNCE_REACH: f32 = 600.0;
// how many of its own noise's spreads (`noise`) a tap's light may be off the
// middle's for the blurs to take it: the noise blurred away, a change of
// light (a wall's foot, a lamp's pool) kept
const LUMA_STOP: f32 = 4.0;
// the eye's texels (`rtgi::EYE_TEXELS`), copied into the receivers' eye row:
// 0 the eye; from 1 the light round it by the way a surface faces (+x, −x,
// +y, −y, +z, −z, then all alike), from 1 + ROUND the shares the same way
const ROUND: i32 = 7;
const EYE_TEXELS: i32 = 15;
// A lamp's flame as the lamps' shadows take it (`soft_lamps`): a ball this
// wide across (its radius), not a point. A point's shadow has an edge as
// sharp as a knife: a lantern hung beside an opening or a wall's corner cast
// its edges across a room as straight lines, bright on one side, dark on the
// other, and fifteen of Guk's blue lanterns laid their shapes over one
// another in flat steps of blue (jibrish's video of 2026-12-09). A small
// flame, picked by jibrish in play against 0.5 and 0.25 (2026-12-09): the
// larger washed out the shadows of what stands a step from a lamp (its own
// frame and bracket, a spear or moss hung beside it); at 0.1 they stay,
// their edges soft.
const LAMP_SIZE: f32 = 0.1;
// how far short of the point of the flame its ray stops (`sunrt.wgsl`'s
// `RT_LAMP_NEAR`: a torch's stick, a lantern's glass), so a lamp's frame and
// bracket past it cast as they did
const LAMP_NEAR: f32 = 0.5;
// how near a hit may be and still not count alone (`sunrt.wgsl`'s
// `RT_NEAR`: a thin thing's underside does not shadow its own top)
const RT_NEAR: f32 = 0.5;
// the frames a texel's lamps' share gathers at most (`lamp_temporal`): fewer
// than the light's, so a body walking past a torch leaves little of its
// shadow behind it
const LAMP_HISTORY: f32 = 16.0;
// the grid of the frame's places `adapt` reads the light round the eye at
const ROUND_W: u32 = 32u;
const ROUND_H: u32 = 18u;

var<private> seed: u32;

fn pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn rand() -> f32 {
    seed = pcg(seed);
    return f32(seed >> 8u) * (1.0 / 16777216.0);
}

fn lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

fn basis(n: vec3<f32>) -> mat2x3<f32> {
    let t = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.9);
    let b1 = normalize(cross(n, t));
    return mat2x3<f32>(b1, cross(n, b1));
}

// Repeatable so temporal can check the last ray that met a posed body.
fn light_sample(h: vec2<i32>) -> vec2<f32> {
    seed = pcg((u32(h.x) * 1973u) ^ pcg((u32(h.y) * 9277u) ^ pcg(u32(u.params.z) * 26699u + 1u)));
    rand();
    rand();
    let u1 = rand();
    let u2 = rand();
    return vec2<f32>(u1, u2);
}

fn cosine(n: vec3<f32>, sample_uv: vec2<f32>) -> vec3<f32> {
    let u1 = sample_uv.x;
    let u2 = sample_uv.y;
    let r = sqrt(u1);
    let phi = 2.0 * PI * u2;
    let b = basis(n);
    return normalize(b[0] * (r * cos(phi)) + b[1] * (r * sin(phi)) + n * sqrt(max(0.0, 1.0 - u1)));
}

// as sunrt.wgsl's: a cutout's texel at the hit passes its layer's test
fn solid(c: RayIntersection) -> bool {
    if (c.instance_custom_data >= 0xFFFFFFu) {
        return true;
    }
    let g = rt_geo[c.instance_custom_data + c.geometry_index];
    if (g.mask == 0xFFFFFFFFu) {
        return true;
    }
    let t = (g.uv + c.primitive_index) * 3u;
    let b = c.barycentrics;
    let uv = rt_uv[t] * (1.0 - b.x - b.y) + rt_uv[t + 1u] * b.x + rt_uv[t + 2u] * b.y;
    let f = fract(uv);
    let x = min(u32(f.x * RT_MASK), 63u);
    let y = min(u32(f.y * RT_MASK), 63u);
    let k = y * 64u + x;
    let a = (rt_mask[g.mask + k / 8u] >> ((k % 8u) * 4u)) & 15u;
    return f32(a) * (1.0 / 15.0) >= g.cut;
}

// Whether anything stands between `tmin` and `tmax` along the ray.
fn blocked(o: vec3<f32>, d: vec3<f32>, tmin: f32, tmax: f32) -> bool {
    return blocked_in(o, d, tmin, tmax, 0xFFu);
}

const POSED: u32 = 128u; // rt::POSED

fn blocked_in(o: vec3<f32>, d: vec3<f32>, tmin: f32, tmax: f32, mask: u32) -> bool {
    var rq: ray_query<vertex_return>;
    rayQueryInitialize(&rq, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, mask, tmin, tmax, o, d));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    return rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE;
}

// A float that is a number and not infinite (its exponent not all ones).
fn finite3(v: vec3<f32>) -> bool {
    let e = bitcast<vec3<u32>>(v) & vec3<u32>(0x7F800000u);
    return all(e != vec3<u32>(0x7F800000u));
}

// A hit triangle's normal in the structure's space: its own (`local`, the
// cross of its vertices as the bottom level holds them) through its
// placement, as a unit, w 1; w 0 where it has none, a triangle that is a
// sliver once placed (or past a float's range), whose unit came back no
// number on an AMD Radeon (RDNA 2 and 3.5 on Vulkan; an NVIDIA card's did
// not). A bounce's light there was no number, and the history and the
// blurs carried it on, texel to texel, until the frame was black within a
// second of Bounce Light (Live petition 5951, an RX 6900 XT, 2026-12-08).
fn placed_normal(m: mat4x3<f32>, local: vec3<f32>) -> vec4<f32> {
    if (!(dot(local, local) > 1e-20)) {
        return vec4<f32>(0.0);
    }
    let w = m * vec4<f32>(local, 0.0);
    let len2 = dot(w, w);
    if (!(len2 > 1e-20 && len2 < 1e30)) {
        return vec4<f32>(0.0);
    }
    let n = w * inverseSqrt(len2);
    if (!finite3(n)) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(n, 1.0);
}

struct Hit {
    hit: bool,
    t: f32,
    n: vec3<f32>,
    albedo: vec3<f32>,
    glow: vec3<f32>,
    posed: bool,
};

// The nearest surface along the ray: its normal (from the hit's vertices,
// turned to face the ray), its colour and glow (the table's).
fn closest(o: vec3<f32>, d: vec3<f32>, tmax: f32) -> Hit {
    var h: Hit;
    h.hit = false;
    var rq: ray_query<vertex_return>;
    rayQueryInitialize(&rq, tlas, RayDesc(0u, 0xFFu, 0.0, tmax, o, d));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let c = rayQueryGetCommittedIntersection(&rq);
    if (c.kind == RAY_QUERY_INTERSECTION_NONE) {
        return h;
    }
    let p = getCommittedHitVertexPositions(&rq);
    let local = cross(p[1] - p[0], p[2] - p[0]);
    h.albedo = vec3<f32>(0.3);
    h.glow = vec3<f32>(0.0);
    if (c.instance_custom_data < 0xFFFFFFu) {
        let g = rt_geo[c.instance_custom_data + c.geometry_index];
        h.albedo = g.color.rgb;
        h.posed = g.color.w > 0.5;
        h.glow = lin(unpack4x8unorm(g.emissive).rgb);
    }
    var n = -d;
    let placed = placed_normal(c.object_to_world, local);
    if (placed.w > 0.0) {
        n = placed.xyz;
        if (dot(n, d) > 0.0) {
            n = -n;
        }
    }
    h.hit = true;
    h.t = c.t;
    h.n = n;
    return h;
}

fn posed_hit(c: RayIntersection) -> bool {
    return c.instance_custom_data < 0xFFFFFFu && rt_geo[c.instance_custom_data + c.geometry_index].color.w > 0.5;
}

// The surface the frame shows at distance `at` along the eye's ray: the
// nearest triangle in a small window round it, whatever its texel there (the
// raster drew something here; a cutout's mask, 64 texels a side at 4 bits,
// can call a texel clear that the raster kept: Freeport's sand rippled in
// the sand texture's pattern where the ray went through).
fn surface(o: vec3<f32>, d: vec3<f32>, at: f32) -> Hit {
    var h: Hit;
    h.hit = false;
    let slack = 0.02 * at + 0.2;
    var rq: ray_query<vertex_return>;
    rayQueryInitialize(&rq, tlas, RayDesc(0u, 0xFFu, max(at - slack, 0.0), at + slack, o, d));
    while (rayQueryProceed(&rq)) {
        rayQueryConfirmIntersection(&rq);
    }
    let c = rayQueryGetCommittedIntersection(&rq);
    if (c.kind == RAY_QUERY_INTERSECTION_NONE) {
        return h;
    }
    let p = getCommittedHitVertexPositions(&rq);
    let placed = placed_normal(c.object_to_world, cross(p[1] - p[0], p[2] - p[0]));
    if (placed.w <= 0.0) {
        return h;
    }
    var n = placed.xyz;
    if (dot(n, d) > 0.0) {
        n = -n;
    }
    h.hit = true;
    h.t = c.t;
    h.n = n;
    h.posed = posed_hit(c);
    return h;
}

// The sky's light from direction `d` (as look.wgsl's).
fn sky(d: vec3<f32>) -> vec3<f32> {
    if (d.y < 0.0) {
        return u.horizon.rgb * 0.5;
    }
    return mix(u.horizon.rgb, u.zenith.rgb, smoothstep(0.0, 0.6, d.y));
}

fn depth_at(p: vec2<i32>) -> f32 {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(u.size.xy) - vec2<i32>(1));
    return textureLoad(depth, q, 0).r;
}

// The frame's pixel `p` at depth `d` relative to the eye, and its view depth.
fn unproject(p: vec2<i32>, d: f32) -> vec4<f32> {
    let uv = (vec2<f32>(p) + 0.5) / u.size.xy;
    let h = u.inverse * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return vec4<f32>(h.xyz / h.w, 1.0 / h.w);
}

fn position(p: vec2<i32>) -> vec3<f32> {
    return unproject(p, depth_at(p)).xyz;
}

// The surface's normal at `c` facing the eye from its neighbours (as
// ao.wgsl's: on each axis the nearer, not across an edge).
fn normal_at(p: vec2<i32>, c: vec3<f32>) -> vec3<f32> {
    let one = vec2<i32>(1, 0);
    let dl = c - position(p - one);
    let dr = position(p + one) - c;
    let dt = c - position(p - one.yx);
    let db = position(p + one.yx) - c;
    let dx = select(dr, dl, dot(dl, dl) < dot(dr, dr));
    let dy = select(db, dt, dot(dt, dt) < dot(db, db));
    var n = cross(dx, dy);
    let len2 = dot(n, n);
    if (len2 < 1e-20) {
        return normalize(-c);
    }
    n = n * inverseSqrt(len2);
    return select(n, -n, dot(n, c) > 0.0);
}

// Where `uv` (the frame, 0 to 1) is among the texels, in texels: a texel
// stands for the frame's pixel at its middle (`pixel_of`), so its own pixel
// comes back to it whole (taken as a pixel's corner, a still view's history
// was read a quarter texel on toward +x and +y each frame, and drifted off
// what it had gathered: a box's foot lost four fifths of its shade).
fn texel_at(uv: vec2<f32>) -> vec2<f32> {
    let s = f32(1u << u32(u.params.w));
    return (uv * u.size.xy - 0.5 * s - 0.5) / s;
}

// The texel `h`'s pixel in the frame: its middle.
fn pixel_of(h: vec2<i32>) -> vec2<i32> {
    let s = u32(u.params.w);
    return min((h << vec2<u32>(s)) + vec2<i32>(i32((1u << s) >> 1u)), vec2<i32>(u.size.xy) - vec2<i32>(1));
}

// Last frame's light at a point (relative to this eye), where its texel is
// that point's own surface: rgb, w 1 found.
fn cached(rel: vec3<f32>, posed: bool) -> vec4<f32> {
    if (u.moved.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let q = u.prev * vec4<f32>(rel + u.moved.xyz, 1.0);
    if (q.w <= 1e-4) {
        return vec4<f32>(0.0);
    }
    let uv = (q.xy / q.w) * vec2<f32>(0.5, -0.5) + 0.5;
    if (any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) {
        return vec4<f32>(0.0);
    }
    let t = clamp(vec2<i32>(round(texel_at(uv))), vec2<i32>(0), vec2<i32>(u.size.zw) - vec2<i32>(1));
    let v = textureLoad(ta, t, 0);
    let depth_here = select(v.w, -v.w, posed);
    if (depth_here <= 0.0 || abs(depth_here - q.w) > 0.03 * q.w + 0.2) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(v.rgb, 1.0);
}

// A lamps' knob with the torches (`u.dark.x`): theirs as far as the eye is
// indoors (last frame's, `tb` the receivers' shares here), the game's (1)
// under the open sky (`gi.wgsl`'s `gi_boost`).
fn lamp_boost(v: f32) -> f32 {
    if (u.dark.x <= 0.0) {
        return v;
    }
    return mix(1.0, v, clamp(textureLoad(tb, vec2<i32>(0, EYE_ROW), 0).r, 0.0, 1.0));
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The personal light's strength and reach: the lamps' own where the
// torches boost none, the game's (1) where they do (`lit::PERSONAL_BIT`; by
// night indoors, boosted, it lit the whole room from the player outward),
// its strength less the torches' raised exposure (`gi.wgsl`'s
// `gi_exposure`, from the eye's texel as `lamp_boost` reads it), as
// `gi_own_exposure` takes it off its direct light.
fn own_boost() -> vec2<f32> {
    if (u.dark.x <= 0.0) {
        return vec2<f32>(u.sun.w, u.zenith.w);
    }
    let e = textureLoad(tb, vec2<i32>(0, EYE_ROW), 0);
    let base = u.dark.y;
    var inside = max(u.dark.z, base);
    if (e.b > 0.0) {
        inside = clamp(u.dark.w / e.b, base, inside);
    }
    let exposure = mix(base, inside, clamp(e.r, 0.0, 1.0));
    return vec2<f32>(base / max(exposure, 1e-4), 1.0);
}

// What point light `j` gives at `x` (the structure's space) facing `n`,
// nothing in its way: its colour by the game's falloff and cosine, its
// strength and reach `boost` (x, y: `lamp_boost`'s, read once a ray), the
// personal light's `own_boost`.
fn lamp_at(j: u32, x: vec3<f32>, n: vec3<f32>, lamps: vec2<f32>) -> vec3<f32> {
    let p = lights.l[j];
    var boost = lamps;
    if (j == 0u && (lights.count.w & 0x80000000u) != 0u) {
        boost = own_boost();
    }
    let l = (p.at.xyz + u.eye_off.xyz) - x;
    let d2 = dot(l, l);
    let range = p.at.w * max(boost.y, 0.01);
    if (d2 >= range * range || d2 <= 1e-6) {
        return vec3<f32>(0.0);
    }
    let d = sqrt(d2);
    let c = dot(l, n) / d;
    if (c <= 0.0) {
        return vec3<f32>(0.0);
    }
    return lin(p.color.rgb) * boost.x * ((1.0 - d / range) * c);
}

// One point light at `x` facing `n`, picked by how much each gives there
// (`lamp_at`), its ray traced, and divided by the chance it had: a lamp out
// of reach or behind the surface is never picked, and the one lamp that
// lights a spot is picked every time. Picked alike (one in the count, times
// the count), a torch among sixteen lights came back sixteen times over on
// one ray in sixteen and as nothing on the rest: by night the lit walls
// sparkled, pixel by pixel (Freeport, 2026-12-08).
fn one_point(x: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let k = min(lights.count.x, 16u);
    if (k == 0u || u.sun.w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let boost = vec2<f32>(lamp_boost(u.sun.w), lamp_boost(u.zenith.w));
    var share: array<f32, 16>;
    var total = 0.0;
    for (var j = 0u; j < k; j++) {
        share[j] = luma(lamp_at(j, x, n, boost));
        total += share[j];
    }
    if (total <= 0.0) {
        return vec3<f32>(0.0);
    }
    // the first whose share the draw falls in; the last that gives any
    // should rounding carry the draw past them all
    var left = rand() * total;
    var pick = 0u;
    for (var j = 0u; j < k; j++) {
        if (share[j] > 0.0) {
            pick = j;
            if (left < share[j]) {
                break;
            }
            left -= share[j];
        }
    }
    let l = (lights.l[pick].at.xyz + u.eye_off.xyz) - x;
    let d = length(l);
    if (blocked(x, l / d, 0.0, max(d - 0.05, 0.0))) {
        return vec3<f32>(0.0);
    }
    return lamp_at(pick, x, n, boost) * (total / share[pick]);
}

// The sun's light at `x` facing `n`.
fn sun_at(x: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    if (u.sun_dir.w <= 0.0) {
        return vec3<f32>(0.0);
    }
    let l = -u.sun_dir.xyz;
    let c = dot(n, l);
    if (c <= 0.0 || blocked(x, l, 0.0, 3000.0)) {
        return vec3<f32>(0.0);
    }
    return u.sun.rgb * c;
}

// A lamp ray only needs to know whether it is blocked. The old two-pass
// query retried a near hit from RT_NEAR, ignoring the near hit unless the
// ray itself ended within RT_NEAR. Start directly at that same threshold.
// This avoids a nested ray-query loop in the Vulkan Traced Light shader.
// 0 for clear, 1 for blocked, 2 for blocked by a posed model.
fn lamp_hit(o: vec3<f32>, d: vec3<f32>, tmax: f32, mask: u32) -> f32 {
    let start = select(0.01, RT_NEAR, tmax > RT_NEAR);
    var rq: ray_query<vertex_return>;
    rayQueryInitialize(&rq, tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, mask, start, tmax, o, d));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let c = rayQueryGetCommittedIntersection(&rq);
    if (c.kind == RAY_QUERY_INTERSECTION_NONE) {
        return 0.0;
    }
    return select(1.0, 2.0, posed_hit(c));
}

// The fixed lamps' shadows at `x` (the structure's space) facing `n`, two
// rays' worth (`trace`): of the light they give there unshadowed (each by
// the game's falloff, its strength and reach `lamp_boost`'s), the share of
// each colour that comes past what stands in the way. A ray goes to a point
// of one lamp's flame (a ball, `LAMP_SIZE`: the disc it shows `x`), the lamp
// picked by how much of each colour it gives there (its share of the red,
// the green and the blue the lamps give, summed): a torch that alone gives a
// spot its red is picked a third of the time at least among a room of blue
// lanterns, and what one ray brings is at most 3 for a colour (picked by its
// brightness alone, it was picked rarely and came back many times over,
// in red specks where a turn brought the floor into view). Gathered over
// frames and blurred (`lamp_temporal`, `lamp_blur`) it is each spot's share
// of the flames it sees, so a shadow's edge fades over the width a ball's
// flame gives it, wide where what casts it stands near the lamp, narrow at a
// body's foot. The receivers take their lamps' light whole at each fragment
// and times this (`gi.wgsl`'s `gi_points`): a pool's falloff as sharp as
// ever. The personal light and the lights of the moment (a spell's, a
// glowing weapon's: they move) keep their own ray at each fragment. rgb the
// shares (1 where no fixed lamp reaches), w 1 where one does, 2 if a
// posed body stopped either ray.
fn soft_lamps(x: vec3<f32>, n: vec3<f32>) -> vec4<f32> {
    let k = min(lights.count.x, 16u);
    if (u.lamps.x < 0.5 || k == 0u || u.sun.w <= 0.0) {
        return vec4<f32>(1.0, 1.0, 1.0, 0.0);
    }
    let boost = vec2<f32>(lamp_boost(u.sun.w), lamp_boost(u.zenith.w));
    let personal = (lights.count.w & 0x80000000u) != 0u;
    var light: array<vec3<f32>, 16>;
    var whole = vec3<f32>(0.0);
    for (var j = 0u; j < k; j++) {
        light[j] = vec3<f32>(0.0);
        // a fixed light's colour w is its range's inverse, negative
        // (`lit::LightsUniform`); the personal light is none
        if (lights.l[j].color.w < 0.0 && !(j == 0u && personal)) {
            light[j] = lamp_at(j, x, n, boost);
            whole += light[j];
        }
    }
    // the colours some lamp gives here; the rest take the rays' answer alone
    let some = whole > vec3<f32>(1e-5);
    let colours = dot(select(vec3<f32>(0.0), vec3<f32>(1.0), some), vec3<f32>(1.0));
    if (colours <= 0.0) {
        return vec4<f32>(1.0, 1.0, 1.0, 0.0);
    }
    var share: array<f32, 16>;
    var total = 0.0;
    for (var j = 0u; j < k; j++) {
        share[j] = dot(select(vec3<f32>(0.0), light[j] / max(whole, vec3<f32>(1e-6)), some), vec3<f32>(1.0));
        total += share[j];
    }
    var sum = vec3<f32>(0.0);
    var tag = 1.0;
    for (var ray = 0; ray < 2; ray++) {
        var left = rand() * total;
        var pick = 0u;
        for (var j = 0u; j < k; j++) {
            if (share[j] > 0.0) {
                pick = j;
                if (left < share[j]) {
                    break;
                }
                left -= share[j];
            }
        }
        let to = (lights.l[pick].at.xyz + u.eye_off.xyz) - x;
        let len = length(to);
        // a point of the flame's disc facing `x`, evenly over it
        let size = min(LAMP_SIZE, 0.5 * len);
        let b = basis(to / max(len, 1e-6));
        let r = size * sqrt(rand());
        let phi = 2.0 * PI * rand();
        let v = to + b[0] * (r * cos(phi)) + b[1] * (r * sin(phi));
        let dist = length(v);
        // (a fixed lamp in a model's box: all but such models, `rt::ROUND`)
        let mask = select(0xFFu, 0x0Fu, ((u32(u.lamps.y) >> pick) & 1u) != 0u);
        var seen = 1.0;
        let reach = dist - LAMP_NEAR;
        if (reach > 0.02) {
            let hit = lamp_hit(x, v / dist, reach, mask);
            tag = max(tag, hit);
            seen = select(1.0, 0.0, hit > 0.0);
        }
        // the picked lamp's share of each colour over its chance of the pick
        let c = light[pick] / max(whole, vec3<f32>(1e-6)) * (total / share[pick]);
        sum += select(vec3<f32>(seen), seen * c, some);
    }
    return vec4<f32>(sum * 0.5, tag);
}

@compute @workgroup_size(8, 8)
fn trace(@builtin(global_invocation_id) id: vec3<u32>) {
    let h = vec2<i32>(id.xy);
    if (any(vec2<f32>(id.xy) >= u.size.zw)) {
        return;
    }
    let p = pixel_of(h);
    let d = depth_at(p);
    if (d >= 1.0) {
        textureStore(out0, h, vec4<f32>(0.0));
        textureStore(out1, h, vec4<f32>(0.0));
        textureStore(moments_out, h, vec4<f32>(0.0));
        return;
    }
    let cw = unproject(p, d);
    var c = cw.xyz;
    let w = cw.w;
    // the surface exactly: a ray from the eye to it, its hit's point and
    // the triangle's own normal (the depth's steps far off, rebuilt into
    // normals, ripple flat ground into bands its own rays then hit); what
    // the structure does not hold (the radial flora) by the depth
    var n = normal_at(p, c);
    let reach = length(c);
    let eye_ray = c / max(reach, 1e-6);
    let first = surface(u.eye_off.xyz, eye_ray, reach);
    if (first.hit) {
        c = eye_ray * first.t;
        n = first.n;
    }
    // each texel its own sequence each frame; the first two numbers let go
    // (from this seeding they lean together: a frame's one ray a texel beside
    // a box met it 2% of the time for 20%, and 64 rays after them 20%)
    let x = c + u.eye_off.xyz + n * (0.02 + w * 0.0006);
    let dir = cosine(n, light_sample(h));
    var l = vec3<f32>(0.0);
    // the dark places' bits: 1 ran NEAR clear, 2 up and met nothing, 4 up
    // Bit 3: the light ray met a posed body. Bit 4: the eye saw one.
    var bits = select(0u, 16u, first.posed);
    let mode = u32(u.params.x) % 10u;
    if (u32(u.params.x) / 10u == 2u) {
        // debug view 2: r the eye's ray found the surface, g a ray toward
        // the sky met something within the reach, b how near
        let hit = closest(x, dir, u.params.y);
        l = vec3<f32>(select(0.0, 1.0, first.hit), select(0.0, 1.0, hit.hit), select(0.0, 1.0 - hit.t / u.params.y, hit.hit));
    } else if (mode == 1u) {
        // Sky Light: a ray toward the sky (up) open, or hidden the more the
        // nearer what stands there; one toward the ground says nothing (a
        // wall's lower half sees the street, not the sky, and an open wall
        // is not to darken for it). r the open share, g the rays that
        // counted: the receivers take r over g, so the gathering and the
        // blurs average both
        if (dir.y > 0.0) {
            let r = u.params.y;
            let hit = closest(x, dir, r);
            var open = 1.0;
            if (hit.hit) {
                open = hit.t / r;
                bits |= select(0u, 8u, hit.posed);
            }
            l = vec3<f32>(open, 1.0, 0.0);
        }
    } else {
        let hit = closest(x, dir, BOUNCE_REACH);
        // Distant bounces have little influence and are noisy to reset.
        bits |= select(0u, 8u, hit.posed && hit.t <= NEAR);
        if (!hit.hit || hit.t > NEAR) {
            bits |= 1u;
        }
        if (dir.y > 0.0) {
            bits |= select(4u, 6u, !hit.hit);
        }
        if (!hit.hit) {
            l = sky(dir);
        } else {
            let at = x + dir * hit.t;
            let hx = at + hit.n * (0.03 + (w + hit.t) * 0.0012);
            var bounce = sun_at(hx, hit.n) + one_point(hx, hit.n);
            // the light already gathered there, last frame, where it was in
            // view: the bounces after this one
            let k = cached(at - u.eye_off.xyz, hit.posed);
            if (k.w > 0.0) {
                bounce += k.rgb;
            }
            l = hit.albedo * (bounce + hit.glow * u.horizon.w);
        }
    }
    // a light that is no number never goes into the history: one texel's
    // spreads through the blurs and the frames after until all are black
    // (`placed_normal`)
    if (!finite3(l)) {
        l = vec3<f32>(0.0);
    }
    // w the bits, one more (a whole number half floats hold exactly)
    textureStore(out0, h, vec4<f32>(l, f32(bits + 1u)));
    textureStore(out1, h, vec4<f32>(n, w));
    // the lamps' shadows here (after the bounce's numbers: its rays as they
    // were), from a little off the surface as the receivers' rays leave it
    textureStore(moments_out, h, soft_lamps(c + u.eye_off.xyz + n * (0.03 + w * 0.0012), n));
}

// The trace's bits (its w) as shares: r ran NEAR clear, g up and met
// nothing, b up.
fn shares_of(w: f32) -> vec3<f32> {
    let b = u32(max(round(w), 1.0)) - 1u;
    return vec3<f32>(f32(b & 1u), f32((b >> 1u) & 1u), f32((b >> 2u) & 1u));
}

@compute @workgroup_size(8, 8)
fn temporal(@builtin(global_invocation_id) id: vec3<u32>) {
    let h = vec2<i32>(id.xy);
    if (any(vec2<f32>(id.xy) >= u.size.zw)) {
        return;
    }
    let g = textureLoad(gnow, h, 0);
    let now = textureLoad(ta, h, 0);
    let cur = now.rgb;
    if (g.w <= 0.0) {
        textureStore(out0, h, vec4<f32>(0.0));
        textureStore(out1, h, vec4<f32>(0.0));
        textureStore(moments_out, h, vec4<f32>(0.0));
        return;
    }
    var hist = vec3<f32>(0.0);
    var ohist = vec3<f32>(0.0);
    let bits = u32(now.w) - 1u;
    let posed = (bits & 16u) != 0u;
    // Spare channels of the moments: z negative for a posed receiver,
    // zero for scenery, positive for scenery with a ray to check. Store
    // its cosine sample (offset by one in z), never blend directions.
    var check = vec2<f32>(0.0);
    // Track the strongest contributing shadow even when the camera
    // moves half a texel. Ignore slivers to avoid spreading checks.
    var best = 0.125;
    var mhist = vec2<f32>(0.0);
    var len = 0.0;
    if (u.moved.w > 0.5) {
        let c = unproject(pixel_of(h), depth_at(pixel_of(h))).xyz;
        let q = u.prev * vec4<f32>(c + u.moved.xyz, 1.0);
        if (q.w > 1e-4) {
            let uv = (q.xy / q.w) * vec2<f32>(0.5, -0.5) + 0.5;
            let f = texel_at(uv);
            let b = floor(f);
            let t = f - b;
            let size = vec2<i32>(u.size.zw);
            var sum = vec4<f32>(0.0);
            var osum = vec3<f32>(0.0);
            var msum = vec2<f32>(0.0);
            var total = 0.0;
            for (var k = 0; k < 4; k++) {
                let o = vec2<i32>(k & 1, k >> 1u);
                let tap = vec2<i32>(b) + o;
                if (any(tap < vec2<i32>(0)) || any(tap >= size)) {
                    continue;
                }
                let gp = textureLoad(gprev, tap, 0);
                if (gp.w <= 0.0 || abs(gp.w - q.w) > 0.02 * q.w + 0.05 || dot(gp.xyz, g.xyz) < 0.8) {
                    continue;
                }
                let m = textureLoad(moments, tap, 0);
                if ((m.z < 0.0) != posed) {
                    continue;
                }
                let near = select(1.0 - t, t, o == vec2<i32>(1));
                let wt = near.x * near.y;
                sum += textureLoad(tb, tap, 0) * wt;
                osum += textureLoad(shares, tap, 0).rgb * wt;
                msum += m.xy * wt;
                if (m.z > 0.0 && wt > best) {
                    best = wt;
                    check = m.zw;
                }
                total += wt;
            }
            if (total > 1e-3) {
                hist = sum.rgb / total;
                ohist = osum / total;
                mhist = msum / total;
                len = sum.w / total;
            }
        }
    }
    // The floor's depth and normal still match after a character moves.
    // When this ray misses the body, check the last one that found it.
    // Discard stale shadow only when that direction has cleared too.
    if (posed) {
        check = vec2<f32>(-1.0, 0.0);
    } else if ((bits & 8u) != 0u) {
        check = light_sample(h) + vec2<f32>(1.0, 0.0);
    } else if (check.x > 0.0) {
        let x = position(pixel_of(h)) + u.eye_off.xyz + g.xyz * (0.02 + g.w * 0.0006);
        let d = cosine(g.xyz, check - vec2<f32>(1.0, 0.0));
        let reach = select(NEAR, u.params.y, u32(u.params.x) % 10u == 1u);
        if (!blocked_in(x, d, 0.0, reach, POSED)) {
            len = 0.0;
            check = vec2<f32>(0.0);
        }
    }
    len = min(len + 1.0, SHARES_HISTORY);
    // the history is this pass's own, the frames' light as gathered (not the
    // blur's: blurred again each frame, a wall's foot spread over the floor
    // frame after frame); with it the moments of its key, the spread of what
    // one frame's ray brings (`noise`)
    let a = 1.0 / min(len, HISTORY);
    let y = key_of(cur);
    textureStore(moments_out, h, vec4<f32>(mix(mhist, vec2<f32>(y, y * y), a), check));
    textureStore(out0, h, vec4<f32>(mix(hist, cur, a), len));
    // the dark places' shares gathered the same way; the sky seen overhead
    // (g over b) over more frames. A spot's share of the sky is the place's
    // and holds still, but a frame's one ray gives a texel a little of it:
    // gathered over the light's 24 frames it stayed grainy, texel by texel,
    // and the fill's darkness (`dark_of`: none to all over a share of 0.4)
    // steepened the grains. Under an awning by day, where a wall sees some
    // of the sky, Painted Fill's painted light came and went texel by texel
    // and boiled from frame to frame (Freeport's gate: the wall the PS2
    // painted blue by its violet braziers, sparkling blue, 2026-12-08); and
    // as the grains lifted it more than they lowered it, it stood brighter
    // there than the place's share gives. The ray run clear (r) keeps the
    // light's 24: a body passing near a spot changes it, and it is to follow.
    textureStore(out1, h, vec4<f32>(mix(ohist, shares_of(now.w), vec3<f32>(1.0 / min(len, HISTORY), 1.0 / len, 1.0 / len)), 1.0));
}

// What the blur compares a tap's light by: Sky Light's open share, Bounce
// Light's luminance.
fn key_of(v: vec3<f32>) -> f32 {
    if (u32(u.params.x) % 10u == 1u) {
        return v.r;
    }
    return dot(v, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The spread of the middle's light from its noise (one standard deviation):
// the moments' variance (3 × 3 of them, a steadier count) over the frames
// the texel gathered (its history's w as the history weighs them: 1/24 of a
// frame at most, some 47 frames' worth); with fewer than four frames, at
// least the spread of the light round it (one ray a texel, or a few). The
// later blurs, of what the first has blurred, take less of it.
fn noise(h: vec2<i32>, len: f32, step: i32) -> f32 {
    let size = vec2<i32>(u.size.zw);
    var v = 0.0;
    var m1 = 0.0;
    var m2 = 0.0;
    var n = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let q = h + vec2<i32>(x, y);
            if (any(q < vec2<i32>(0)) || any(q >= size) || textureLoad(gnow, q, 0).w <= 0.0) {
                continue;
            }
            let m = textureLoad(moments, q, 0).xy;
            v += max(m.y - m.x * m.x, 0.0);
            let l = key_of(textureLoad(ta, q, 0).rgb);
            m1 += l;
            m2 += l * l;
            n += 1.0;
        }
    }
    n = max(n, 1.0);
    var s2 = v / n / min(max(len, 1.0), 2.0 * HISTORY - 1.0);
    if (len < 4.0) {
        s2 = max(s2, max(m2 / n - (m1 / n) * (m1 / n), 0.0));
    }
    let later = select(select(0.45, 0.6, step == 2), 1.0, step == 1);
    return sqrt(s2) * later;
}

// The edge-stopping blur at `step` texels: a 5 × 5 B-spline, each tap
// weighed by how near its depth is to the middle's and how near its normal,
// and the light's by how near its light is, against `LUMA_STOP` spreads of
// the middle's own noise (`noise`): one frame's ray is noise to blur away;
// a texel that has gathered its frames (or whose rays all bring alike) is
// near its light, and what differs from it by more than its noise (a wall's
// foot, darker than the open floor a step off) is kept. Before, the stop
// tightened with the frames gathered and a settled texel kept 85% of its own,
// so its noise was never blurred: a rare bright hit (a sunlit patch, a lamp,
// a glow, many times the room) came back as 1/24 of itself, texel by texel,
// and blinked, the 2 × 2 pixel specks and the flicker of jibrish's pictures
// of 2026-12-09. The dark places' shares (`shares`) are blurred beside it as
// they were (weighed by the light's luminance the more strictly the more
// frames gathered, a settled texel keeping most of its own: their history is
// the first pass's, and a box's foot and the painted fill's narrow bands
// hold by it), and Sky Light's open share as it was (its rays down count
// nothing, so the spread of its key is not noise to blur by).
// `last`: w the middle's depth (what the receivers read), else its history.
// The last pass also copies this frame's eye (`tb`, `adapt`'s: the eye and
// the light round it) into its row.
fn atrous(id: vec3<u32>, step: i32, last: bool) {
    let h = vec2<i32>(id.xy);
    if (last && id.y == 0u && id.x < u32(EYE_TEXELS)) {
        textureStore(out1, vec2<i32>(i32(id.x), EYE_ROW), textureLoad(tb, vec2<i32>(i32(id.x), 0), 0));
    }
    if (any(vec2<f32>(id.xy) >= u.size.zw)) {
        return;
    }
    let g = textureLoad(gnow, h, 0);
    let mid = textureLoad(ta, h, 0);
    if (g.w <= 0.0) {
        textureStore(out0, h, vec4<f32>(0.0));
        textureStore(out1, h, vec4<f32>(0.0));
        return;
    }
    let omid = textureLoad(shares, h, 0).rgb;
    var osum = vec3<f32>(0.0);
    var ototal = 0.0;
    var k = array<f32, 3>(0.375, 0.25, 0.0625);
    let size = vec2<i32>(u.size.zw);
    let tolerance = (0.02 * g.w + 0.05) * f32(step);
    let lp = key_of(mid.rgb);
    let sharp = 3.0 * sqrt(clamp(mid.w, 1.0, HISTORY));
    let sky = u32(u.params.x) % 10u == 1u;
    var stop = 0.0;
    if (!sky) {
        stop = LUMA_STOP * noise(h, mid.w, step);
    }
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = h + vec2<i32>(x, y) * step;
            if (any(q < vec2<i32>(0)) || any(q >= size)) {
                continue;
            }
            let gq = textureLoad(gnow, q, 0);
            if (gq.w <= 0.0) {
                continue;
            }
            let wz = max(1.0 - abs(gq.w - g.w) / tolerance, 0.0);
            let wn = pow(max(dot(gq.xyz, g.xyz), 0.0), 16.0);
            let v = textureLoad(ta, q, 0).rgb;
            let lq = key_of(v);
            let base = k[abs(x)] * k[abs(y)] * wz * wn;
            // the shares by the light's luminance as before, a difference
            // within half the light's own noise band (`stop`, Bounce's) none:
            // with the light's history no longer blurred, its texels' noise
            // mottled the shares' weights, and Painted Fill with them (a box's
            // foot still its own: the whole band blurred it a little)
            let wo = base * exp(-max(abs(lq - lp) - 0.5 * stop, 0.0) / (max(lp, lq) + 0.05) * sharp);
            let wt = select(base * exp(-abs(lq - lp) / (stop + 0.01 * max(lp, lq) + 1e-4)), wo, sky);
            sum += v * wt;
            total += wt;
            osum += textureLoad(shares, q, 0).rgb * wo;
            ototal += wo;
        }
    }
    var c = select(mid.rgb, sum / total, total > 1e-6);
    var oc = select(omid, osum / ototal, ototal > 1e-6);
    // the shares (and Sky Light's open share): a texel that has gathered many
    // frames keeps most of its own
    let keep = 0.85 * clamp((mid.w - 4.0) / 12.0, 0.0, 1.0);
    oc = mix(oc, omid, keep);
    if (sky) {
        c = mix(c, mid.rgb, keep);
    }
    // the debug view 2: each texel's hits as gathered, not blurred
    let raw = u32(u.params.x) / 10u == 2u;
    if (raw) {
        oc = omid;
    }
    // Only the receivers' depth is signed. A moving silhouette must not
    // lend its light to the ground it covered last frame.
    var w = mid.w;
    if (last) {
        w = select(g.w, -g.w, textureLoad(moments, h, 0).z < 0.0);
    }
    textureStore(out0, h, vec4<f32>(select(c, mid.rgb, raw), w));
    textureStore(out1, h, vec4<f32>(oc, 1.0));
}

// How dark a texel's spot is (the shares: the sky seen overhead, g over b):
// 1 where no ray up met the sky (a roof, a cave's ceiling, a ceiling's
// underside that sends none up), 0 from 0.4 of them (an open street; a wall
// in the open, whose rays up all meet it). As `gi.wgsl`'s `gi_dark_of`.
fn dark_of(s: vec4<f32>) -> f32 {
    if (s.w <= 0.0) {
        return 0.0;
    }
    let seen = select(0.0, s.g / s.b, s.b > 0.02);
    return 1.0 - smoothstep(0.0, 0.4, seen);
}

var<workgroup> part: array<vec3<f32>, 64>;

// How far out of the camera's focus (the head) its ray to the camera starts,
// past the character's own body, and how far short of the camera it ends.
const FOCUS_CLEAR: f32 = 1.0;
const FOCUS_SHORT: f32 = 0.25;
// How long, in seconds, the eye holds while the camera stays cut off
// (`adapt`): a camera bobbing through a ceiling is back well within it; one
// that stays on the other side longer (a far camera over a low ceiling,
// still seeing the room through it) sees there what it will go on seeing,
// and the eye takes it as before.
const HOLD_MOST: f32 = 2.0;

// Whether something solid stands between the camera and where it looks from
// (`Renderer::set_camera_focus`): a far camera gone through a ceiling or a
// wall its sweep does not meet (Icetomb's ice over its altar room, jibrish's
// clips of 2026-12-09), which then sees another place: the water over that
// ceiling, the dark cave above, the sky. Its light is not the place's.
fn cut_off() -> bool {
    if (u.focus.w <= 0.0) {
        return false;
    }
    let v = u.eye_off.xyz - u.focus.xyz;
    let d = length(v);
    if (d <= FOCUS_CLEAR + FOCUS_SHORT) {
        return false;
    }
    return blocked(u.focus.xyz, v / d, FOCUS_CLEAR, d - FOCUS_SHORT);
}

// The eye, at a grid of 16 × 9 places of the frame: how dark it is (the sky
// itself, nothing drawn, counts as open), and how much light was gathered
// on its surfaces (the geometric mean of the light's luminance: a torch's
// pool counts no more than its share of the frame). Last frame's eye (`tb`'s
// eye row; `ta` the shares blurred twice, `gnow` here the light blurred
// twice) moved `ADAPT` of the way toward them; the first frame straight to
// them. r the eye's darkness, g this frame's, b the eye's light (kept where
// no surface was read).
// While the camera is cut off from where it looks from (`cut_off`) the eye
// and the light round it hold, `HOLD_MOST` at most (w: 1 and the seconds
// it has been cut off): what it sees is another place's, and the room it
// comes back to flashed bright or dark while the eye came back.
@compute @workgroup_size(8, 8)
fn adapt(@builtin(local_invocation_index) li: u32) {
    var sum = vec3<f32>(0.0);
    for (var c = li; c < 144u; c += 64u) {
        let cell = vec2<f32>(f32(c % 16u), f32(c / 16u));
        let t = vec2<i32>((cell + 0.5) / vec2<f32>(16.0, 9.0) * u.size.zw);
        let s = textureLoad(ta, t, 0);
        sum.x += dark_of(s);
        if (s.w > 0.0) {
            let l = textureLoad(gnow, t, 0).rgb;
            sum.y += log(max(dot(l, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4));
            sum.z += 1.0;
        }
    }
    part[li] = sum;
    workgroupBarrier();
    for (var s = 32u; s > 0u; s >>= 1u) {
        if (li < s) {
            part[li] += part[li + s];
        }
        workgroupBarrier();
    }
    var held = false;
    if (li == 0u) {
        let now = part[0].x / 144.0;
        let was = textureLoad(tb, vec2<i32>(0, EYE_ROW), 0);
        let first = was.w <= 0.0;
        var light = select(was.b, 0.0, first);
        if (part[0].z > 0.0) {
            light = exp(part[0].y / part[0].z);
        }
        let dark = select(was.r, now, first);
        let seen = select(was.b, light, first);
        // `ADAPT` a sixtieth of a second, as many as have passed: a step a
        // frame went four times as slow at 30 frames as at 120
        let step = clamp(u.eye_off.w, 0.0, 0.25);
        let cut = !first && cut_off();
        let cut_for = select(0.0, min(max(was.w - 1.0, 0.0) + step, HOLD_MOST + 1.0), cut);
        held = cut && cut_for <= HOLD_MOST;
        let k = select(1.0 - pow(1.0 - ADAPT, step * 60.0), 0.0, held);
        textureStore(out0, vec2<i32>(0), vec4<f32>(mix(dark, now, k), now, mix(seen, light, k), 1.0 + cut_for));
    }
    light_round(li, held);
}

var<workgroup> round_part: array<vec4<f32>, 64>;
var<workgroup> round_sum: array<vec4<f32>, 14>;

// How far a surface facing `n` faces the way `k` (0 +x, 1 −x, 2 +y, 3 −y,
// 4 +z, 5 −z; the six add up to 1), and 1 for all alike (6).
fn facing(n: vec3<f32>, k: u32) -> f32 {
    if (k >= 6u) {
        return 1.0;
    }
    let a = select(n[k / 2u], -n[k / 2u], (k & 1u) == 1u);
    return max(a, 0.0) * max(a, 0.0);
}

// The frame's light round the eye by the way its surfaces face, at a grid of
// ROUND_W × ROUND_H places (`gprev` here the surfaces' normals and depths,
// `gnow` the light blurred twice, `ta` the shares): each way's mean, the
// light from texel 1 and the shares from 1 + ROUND of `adapt`'s eye (w 1;
// 0 where no surface was read, the sky alone). A way few surfaces face (no
// ceiling in an open street) leans on all of them alike.
fn light_round(li: u32, held: bool) {
    var mine: array<vec4<f32>, 14>;
    for (var c = li; c < ROUND_W * ROUND_H; c += 64u) {
        let cell = vec2<f32>(f32(c % ROUND_W), f32(c / ROUND_W));
        let t = vec2<i32>((cell + 0.5) / vec2<f32>(f32(ROUND_W), f32(ROUND_H)) * u.size.zw);
        let g = textureLoad(gprev, t, 0);
        if (g.w <= 0.0) {
            continue;
        }
        let n = normalize(g.xyz);
        let l = textureLoad(gnow, t, 0).rgb;
        let s = textureLoad(ta, t, 0).rgb;
        for (var k = 0u; k < 7u; k++) {
            let wt = facing(n, k);
            mine[k] += vec4<f32>(l * wt, wt);
            mine[k + 7u] += vec4<f32>(s * wt, wt);
        }
    }
    for (var k = 0u; k < 14u; k++) {
        round_part[li] = mine[k];
        workgroupBarrier();
        for (var s = 32u; s > 0u; s >>= 1u) {
            if (li < s) {
                round_part[li] += round_part[li + s];
            }
            workgroupBarrier();
        }
        if (li == 0u) {
            round_sum[k] = round_part[0];
        }
        workgroupBarrier();
    }
    if (li != 0u) {
        return;
    }
    let all_l = round_sum[6];
    let all_s = round_sum[13];
    for (var k = 0u; k < 7u; k++) {
        var l = vec4<f32>(0.0);
        var s = vec4<f32>(0.0);
        if (all_l.w > 0.0) {
            let la = all_l.rgb / all_l.w;
            let sa = all_s.rgb / all_s.w;
            let own = round_sum[k];
            let own_s = round_sum[k + 7u];
            // a way four places' worth of surfaces face is its own
            let sure = clamp(own.w / 4.0, 0.0, 1.0);
            l = vec4<f32>(mix(la, own.rgb / max(own.w, 1e-6), sure), 1.0);
            s = vec4<f32>(mix(sa, own_s.rgb / max(own_s.w, 1e-6), sure), 1.0);
        }
        // held (`adapt`): last frame's, the place's
        if (held) {
            l = textureLoad(tb, vec2<i32>(1 + i32(k), EYE_ROW), 0);
            s = textureLoad(tb, vec2<i32>(1 + ROUND + i32(k), EYE_ROW), 0);
        }
        textureStore(out0, vec2<i32>(1 + i32(k), 0), l);
        textureStore(out0, vec2<i32>(1 + ROUND + i32(k), 0), s);
    }
}

@compute @workgroup_size(8, 8)
fn atrous1(@builtin(global_invocation_id) id: vec3<u32>) {
    atrous(id, 1, false);
}

@compute @workgroup_size(8, 8)
fn atrous2(@builtin(global_invocation_id) id: vec3<u32>) {
    atrous(id, 2, false);
}

@compute @workgroup_size(8, 8)
fn atrous4(@builtin(global_invocation_id) id: vec3<u32>) {
    atrous(id, 4, true);
}

// The lamps' shares (`soft_lamps`, the trace's, `ta`) added to the texel's
// history (`tb`, last frame's, at where its surface was then, its depth and
// normal the same: `temporal`'s way), up to `LAMP_HISTORY` frames; w the
// frames gathered.
@compute @workgroup_size(8, 8)
fn lamp_temporal(@builtin(global_invocation_id) id: vec3<u32>) {
    let h = vec2<i32>(id.xy);
    if (any(vec2<f32>(id.xy) >= u.size.zw)) {
        return;
    }
    let g = textureLoad(gnow, h, 0);
    if (g.w <= 0.0) {
        textureStore(out0, h, vec4<f32>(0.0));
        return;
    }
    let now = textureLoad(ta, h, 0);
    // no fixed lamp reaches it: nothing stands in a lamp's way
    let cur = select(vec3<f32>(1.0), now.rgb, now.w > 0.0);
    var hist = cur;
    var len = 0.0;
    if (u.moved.w > 0.5 && u.lamps.z > 0.5) {
        let c = unproject(pixel_of(h), depth_at(pixel_of(h))).xyz;
        let q = u.prev * vec4<f32>(c + u.moved.xyz, 1.0);
        if (q.w > 1e-4) {
            let uv = (q.xy / q.w) * vec2<f32>(0.5, -0.5) + 0.5;
            let f = texel_at(uv);
            let b = floor(f);
            let t = f - b;
            let size = vec2<i32>(u.size.zw);
            var sum = vec4<f32>(0.0);
            var total = 0.0;
            for (var k = 0; k < 4; k++) {
                let o = vec2<i32>(k & 1, k >> 1u);
                let tap = vec2<i32>(b) + o;
                if (any(tap < vec2<i32>(0)) || any(tap >= size)) {
                    continue;
                }
                let gp = textureLoad(gprev, tap, 0);
                if (gp.w <= 0.0 || abs(gp.w - q.w) > 0.02 * q.w + 0.05 || dot(gp.xyz, g.xyz) < 0.8) {
                    continue;
                }
                let near = select(1.0 - t, t, o == vec2<i32>(1));
                let wt = near.x * near.y;
                let old = textureLoad(tb, tap, 0);
                // A negative count marks a character's shadow. Start
                // fresh at either edge, but let a still shadow settle.
                if ((old.w < 0.0) != (now.w > 1.5)) {
                    continue;
                }
                sum += vec4<f32>(old.rgb, abs(old.w)) * wt;
                total += wt;
            }
            if (total > 1e-3) {
                hist = sum.rgb / total;
                len = sum.w / total;
            }
        }
    }
    let body = now.w > 1.5;
    len = min(len + 1.0, LAMP_HISTORY);
    textureStore(out0, h, vec4<f32>(mix(hist, cur, 1.0 / len), select(len, -len, body)));
}

// The lamps' shares blurred at `step` texels (twice that for a texel of
// fewer than four frames): a 5 x 5 B-spline, each tap
// weighed by how near its depth and its normal are to the middle's (as
// `atrous`, not across an edge). `last`: w the middle's depth, for the
// receivers (`gi.wgsl`'s `gi_lamps_at`); else the frames gathered.
fn lamp_blur(id: vec3<u32>, step: i32, last: bool) {
    let h = vec2<i32>(id.xy);
    if (any(vec2<f32>(id.xy) >= u.size.zw)) {
        return;
    }
    let g = textureLoad(gnow, h, 0);
    let mid = textureLoad(ta, h, 0);
    if (g.w <= 0.0) {
        textureStore(out0, h, vec4<f32>(0.0));
        return;
    }
    var k = array<f32, 3>(0.375, 0.25, 0.0625);
    let size = vec2<i32>(u.size.zw);
    // a texel that has gathered few frames (just come into view) is blurred
    // twice as wide: its rays are still few
    let wide = step * select(1, 2, abs(mid.w) < 4.0);
    let tolerance = (0.02 * g.w + 0.05) * f32(wide);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let q = h + vec2<i32>(x, y) * wide;
            if (any(q < vec2<i32>(0)) || any(q >= size)) {
                continue;
            }
            let gq = textureLoad(gnow, q, 0);
            if (gq.w <= 0.0) {
                continue;
            }
            let wz = max(1.0 - abs(gq.w - g.w) / tolerance, 0.0);
            let wn = pow(max(dot(gq.xyz, g.xyz), 0.0), 16.0);
            let wt = k[abs(x)] * k[abs(y)] * wz * wn;
            sum += textureLoad(ta, q, 0).rgb * wt;
            total += wt;
        }
    }
    let c = select(mid.rgb, sum / total, total > 1e-6);
    // for the receivers, w 0 where no fixed lamp reaches the texel's surface:
    // its 1 says nothing of what stands in a lamp's way (`soft_lamps`), and a
    // fragment at its edge that faces a lamp (a wall's foot beside a floor
    // the lamps are under) took it whole, a lamp's light through the rock in
    // a line along the edge (jibrish 2026-12-10, Icetomb's arena); there the
    // fragment's own ray (`gi.wgsl`'s `gi_lamps_at`)
    var w = mid.w;
    if (last) {
        w = select(0.0, g.w, lamps_reach(h, g));
    }
    textureStore(out0, h, vec4<f32>(c, w));
}

// Whether some fixed lamp gives light to texel `h`'s surface (`g`: its
// normal, w its depth), at the point `trace` takes the lamps' shadows from:
// as `soft_lamps` finds it, which answers 1 where none does.
fn lamps_reach(h: vec2<i32>, g: vec4<f32>) -> bool {
    let k = min(lights.count.x, 16u);
    if (u.lamps.x < 0.5 || k == 0u || u.sun.w <= 0.0) {
        return false;
    }
    let p = pixel_of(h);
    let x = unproject(p, depth_at(p)).xyz + u.eye_off.xyz + g.xyz * (0.03 + g.w * 0.0012);
    let boost = vec2<f32>(lamp_boost(u.sun.w), lamp_boost(u.zenith.w));
    let personal = (lights.count.w & 0x80000000u) != 0u;
    for (var j = 0u; j < k; j++) {
        if (lights.l[j].color.w < 0.0 && !(j == 0u && personal) && any(lamp_at(j, x, g.xyz, boost) > vec3<f32>(1e-5))) {
            return true;
        }
    }
    return false;
}

@compute @workgroup_size(8, 8)
fn lamp_blur1(@builtin(global_invocation_id) id: vec3<u32>) {
    lamp_blur(id, 1, false);
}

@compute @workgroup_size(8, 8)
fn lamp_blur2(@builtin(global_invocation_id) id: vec3<u32>) {
    lamp_blur(id, 2, true);
}
