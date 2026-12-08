// Sun Shadows traced (`rt.rs`, the options' Ray Tracing): appended after
// lit.wgsl's text in place of sunshadow.wgsl, whose `sun_shadow` this one
// stands in for, so the sun term is the lesser of the strip programs'
// visibility (colour.a × static.a) and the ray's, as with the map.
//
// A fragment sends one ray toward the sun through the world's acceleration
// structure (its instances relative to an origin near the eye: the
// fragment's position less the eye, plus `eye_off`), from a point a little
// off its surface along its normal, more the farther it is (the position a
// fragment has is the triangle's interpolated in floats). Whatever is hit
// first stops it, but for a cutout's triangle (leaves, a grate), whose
// texel at the hit is looked up in its texture's alpha mask first: a texel
// that fails the layer's alpha test lets the ray through, as the map's
// cascades drew it alpha tested. A fragment turned from the sun sends no
// ray: its sun term is nothing whatever stands in the way.

struct SunShadow {
    // x: the shadows' strength (0 none: the sun down), y and z: where they
    // fade out and end, in depth before the camera; w: how far a ray looks
    params: vec4<f32>,
    // xyz: the eye less the instances' origin; w: the look test's seed
    eye_off: vec4<f32>,
    // the look test's (`rt::Look`, `look.wgsl`): paths, bounces, exposure,
    // sky; the sun's, the points', the glow's strength, the debug view; the
    // sky's colour overhead and at the horizon
    look: vec4<f32>,
    scales: vec4<f32>,
    zenith: vec4<f32>,
    horizon: vec4<f32>,
    balance: vec4<f32>,
    // Traced Light's (`rt::Gi`, `gi.wgsl`): its mode, the Sky Light's
    // strength, the debug view, whether last frame's light is there; its
    // texture's size in use and the frame's pixels a texel; last frame's
    // view-projection relative to its eye, and this eye less that one
    gi: vec4<f32>,
    gi_size: vec4<f32>,
    prev: mat4x4<f32>,
    moved: vec4<f32>,
    // Light Shadows traced (`rt::Uniform::lamps`): x 1 while they are, y
    // the lights (a bit each, `lights`' order) inside a model's box, whose
    // rays the zones alone stop
    lamps: vec4<u32>,
};
@group(3) @binding(1) var sun_tlas: acceleration_structure;
@group(3) @binding(3) var<uniform> sun: SunShadow;

// A cutout geometry's entry (`rt::Geo`): its triangles' UVs (three a
// triangle), its mask's first word, the alpha its layer's test needs.
struct RtGeo {
    uv: u32,
    mask: u32,
    cut: f32,
    // the look test's glow (RGB8) and colour (linear)
    emissive: u32,
    color: vec4<f32>,
};
@group(3) @binding(7) var<storage, read> rt_geo: array<RtGeo>;
@group(3) @binding(8) var<storage, read> rt_uv: array<vec2<f32>>;
@group(3) @binding(9) var<storage, read> rt_mask: array<u32>;

// The mask's side (`rt::MASK`): 4 bits a texel, eight a word.
const RT_MASK: f32 = 64.0;

// Whether a candidate hit (a non-opaque triangle's) stops the ray: its
// texel at the hit passes the layer's alpha test.
fn rt_solid(c: RayIntersection) -> bool {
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

// What a ray from `o` toward the sun between `tmin` and `tmax` hits first
// found (not the nearest: any stops it), its distance; −1 for nothing.
fn rt_trace(o: vec3<f32>, l: vec3<f32>, tmin: f32, tmax: f32) -> f32 {
    return rt_trace_in(o, l, tmin, tmax, 0xFFu);
}

// The instances' masks (`rt::STILL`, `rt::MODELS`): the zones' groups, and
// the models (characters, what they hold, props).
const RT_STILL: u32 = 1u;

// `rt_trace` through the instances in `mask` alone.
fn rt_trace_in(o: vec3<f32>, l: vec3<f32>, tmin: f32, tmax: f32, mask: u32) -> f32 {
    var rq: ray_query;
    rayQueryInitialize(&rq, sun_tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, mask, tmin, tmax, o, l));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let hit = rayQueryGetCommittedIntersection(&rq);
    if (hit.kind == RAY_QUERY_INTERSECTION_NONE) {
        return -1.0;
    }
    return hit.t;
}

// How near a hit may be and still not count alone (`sunshadow::BACK_PUSH`
// for the map): the underside of a thin thing (an awning's patches, a
// roof's planks a little over its top) does not shadow its own top. A
// nearer hit counts only if something past this stops the ray too, which a
// second ray asks, sent only then.
const RT_NEAR: f32 = 0.5;

// The sun line's visibility (`rt::traced_lit`): the lesser of the strip
// programs' (colour.a x static.a, what a bake keeps) and the ray's, with no
// ray where the first is already none (a surface the bake gave no sun).
fn rt_sun_min(i: LitOut, n: vec3<f32>) -> f32 {
    if (i.base.w <= 0.0) {
        return i.base.w;
    }
    return min(sun_shadow(i, n), i.base.w);
}

// The sun's visibility at the fragment, 0 (in shadow) to 1, for a surface
// facing `n` (a unit, or the plant's up).
fn sun_shadow(i: LitOut, n: vec3<f32>) -> f32 {
    let d = i.misc.y;
    if (sun.params.x <= 0.0 || d >= sun.params.z) {
        return 1.0;
    }
    let l = -frame.sun_dir.xyz;
    if (dot(n, l) <= 0.0) {
        return 1.0;
    }
    let o = i.rel + sun.eye_off.xyz + n * (0.03 + d * 0.0012);
    var t = rt_trace(o, l, 0.01, sun.params.w);
    if (t >= 0.0 && t < RT_NEAR) {
        t = rt_trace(o, l, RT_NEAR, sun.params.w);
    }
    if (t < 0.0) {
        return 1.0;
    }
    let fade = smoothstep(sun.params.y, sun.params.z, d);
    return 1.0 - sun.params.x * (1.0 - fade);
}

// How far short of a light its ray stops (`lightshadow::NEAR`, the maps'
// near plane): a torch's own stick, a lamp's housing round its flame cast
// nothing for it.
const RT_LAMP_NEAR: f32 = 0.5;

// Light Shadows traced (Ray Tracing with them on: `sun.lamps.x`): point
// light `j`'s visibility at the fragment, 0 or 1, for a surface facing `n`
// (a unit, or the plant's up), one ray toward the light. A light inside a
// model's box (a spell's light in its target, a big body's lantern) is
// stopped by the zones alone, as the maps leave out a body that holds its
// light. 1 while they are off (the lights through everything, as Dynamic
// Lighting's), or past where Sun Shadows end.
fn rt_lamp(j: u32, i: LitOut, n: vec3<f32>) -> f32 {
    if (sun.lamps.x == 0u) {
        return 1.0;
    }
    let d = i.misc.y;
    if (d >= sun.params.z) {
        return 1.0;
    }
    let o = i.rel + sun.eye_off.xyz + n * (0.03 + d * 0.0012);
    let v = (lights.l[j].at.xyz + sun.eye_off.xyz) - o;
    let len = length(v);
    let reach = len - RT_LAMP_NEAR;
    if (reach <= 0.02) {
        return 1.0;
    }
    let mask = select(0xFFu, RT_STILL, ((sun.lamps.y >> j) & 1u) != 0u);
    let l = v / len;
    var t = rt_trace_in(o, l, 0.01, reach, mask);
    // as the sun's: a thin thing's underside alone does not shadow its top
    if (t >= 0.0 && t < RT_NEAR && reach > RT_NEAR) {
        t = rt_trace_in(o, l, RT_NEAR, reach, mask);
    }
    return select(1.0, 0.0, t >= 0.0);
}
