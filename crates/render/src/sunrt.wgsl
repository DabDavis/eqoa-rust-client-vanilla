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
    // rays the zones alone stop (a fixed light's: all but the models that
    // hold one), and bit 16 where a model is within
    // RT_LAMP_NEAR of the personal light
    lamps: vec4<u32>,
    // The player's own body under the personal light (`rt::own`): x 0 none,
    // 1 casting as it stands, 2 standing round the light; then its feet's
    // height less the eye's, the height over them it casts from and its own
    // (`lightshadow::own_cast`)
    own: vec4<f32>,
    // its footprint less the eye: the least x and z, the greatest
    own_box: vec4<f32>,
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
    return rt_trace_with(o, l, tmin, tmax, 0xFFu, RAY_FLAG_TERMINATE_ON_FIRST_HIT);
}

// The instances' masks (`rt::STILL`, `rt::MODELS`, `rt::OWN`): the zones'
// groups, the models (characters, what they hold, props), and those of them
// that are the body under the personal light; the last two with those whose
// box holds a fixed light (`rt::ROUND`), and what is not round one.
const RT_STILL: u32 = 1u;
const RT_MODELS: u32 = 0x12u;
const RT_OWN: u32 = 0x24u;
const RT_NOT_ROUND: u32 = 0x0Fu;

// `rt_trace` through the instances in `mask` alone, with the ray's `flags`.
fn rt_trace_with(o: vec3<f32>, l: vec3<f32>, tmin: f32, tmax: f32, mask: u32, flags: u32) -> f32 {
    var rq: ray_query;
    rayQueryInitialize(&rq, sun_tlas, RayDesc(flags, mask, tmin, tmax, o, l));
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
// second ray asks, sent only then, or if it is a face turned to the light,
// which a third asks (as the maps put back only the faces turned from it).
const RT_NEAR: f32 = 0.5;
// In `sun.lamps.y`: that third ray is not sent (`rt::NO_FACES`, Metal).
const RT_NO_FACES: u32 = 0x20000u;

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
    if (!rt_sun_stopped(i, o, l)) {
        return 1.0;
    }
    let fade = smoothstep(sun.params.y, sun.params.z, d);
    return 1.0 - sun.params.x * (1.0 - fade);
}

// Whether anything stops the sun at the fragment, from `o` toward it along
// `l`: `rt_lamp`'s first three rays, by one call as there.
fn rt_sun_stopped(i: LitOut, o: vec3<f32>, l: vec3<f32>) -> bool {
    var tmin = 0.01;
    var tmax = sun.params.w;
    var flags = RAY_FLAG_TERMINATE_ON_FIRST_HIT;
    for (var step = 0u; step < 3u; ) {
        let t = rt_trace_with(o, l, tmin, tmax, 0xFFu, flags);
        if (t >= 0.0) {
            if (step != 0u || t >= RT_NEAR) {
                return true;
            }
            step = 1u;
            tmin = RT_NEAR;
            continue;
        }
        if (step != 1u || i.misc.w == 0.0 || (sun.lamps.y & RT_NO_FACES) != 0u) {
            return false;
        }
        // (a wall's coping, over the wall under it)
        step = 2u;
        tmin = 0.01;
        tmax = RT_NEAR;
        flags = RAY_FLAG_TERMINATE_ON_FIRST_HIT | RAY_FLAG_CULL_FRONT_FACING;
    }
    return false;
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
// light; a fixed light in one by all but the models that hold one. The
// personal light (the list's first where the frame has one) rides
// over the player: every other body, and what anyone holds, stops it, and
// the player's own body as `rt_own` has it. 1 while they are off (the lights
// through everything, as Dynamic Lighting's), or past where Sun Shadows end.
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
    let personal = j == 0u && (lights.count.w & 0x80000000u) != 0u;
    var mask = 0xFFu;
    if (((sun.lamps.y >> j) & 1u) != 0u) {
        mask = select(RT_STILL, RT_NOT_ROUND, lights.l[j].color.w < 0.0);
    }
    if (personal) {
        mask = RT_STILL | RT_MODELS;
    }
    // The rays one after another, each sent only where those before left the
    // light through, by one call: every ray loop written out in the shader
    // costs each of its fragments, sent or not (four of them took three
    // times the GPU's time of one).
    //   0 to the light, short of its housing
    //   1 as the sun's: a thing within RT_NEAR stops it only with more past
    //     it (a thin thing's underside does not shadow its top)
    //   2 but a face turned to the light does (a low bench's top over the
    //     floor beside it), as the maps put back only the faces turned from
    //     it: for the personal light and the fixed ones, and not on a body
    //     its bones pose, whose thin limbs' far sides it would blotch
    //   3 the personal light's, the last of the way through the models, not
    //     cut near it (the maps hold them on the near plane: a helm floating
    //     up to the lantern)
    //   4 the player's own body (`rt_own`)
    var r = RtRay(o, v / len, 0.01, reach);
    var flags = RAY_FLAG_TERMINATE_ON_FIRST_HIT;
    for (var step = 0u; step < 5u; ) {
        let t = rt_trace_with(r.o, r.l, r.tmin, r.tmax, mask, flags);
        if (t >= 0.0) {
            if (step != 0u || t >= RT_NEAR || reach <= RT_NEAR) {
                return 0.0;
            }
            step = 1u;
            r.tmin = RT_NEAR;
            continue;
        }
        if (step == 1u && i.misc.w != 0.0 && (sun.lamps.y & RT_NO_FACES) == 0u && (personal || lights.l[j].color.w < 0.0)) {
            step = 2u;
            r.tmin = 0.01;
            r.tmax = RT_NEAR;
            flags = RAY_FLAG_TERMINATE_ON_FIRST_HIT | RAY_FLAG_CULL_FRONT_FACING;
            continue;
        }
        if (!personal || step == 4u) {
            return 1.0;
        }
        flags = RAY_FLAG_TERMINATE_ON_FIRST_HIT;
        if (step < 3u && (sun.lamps.y & 0x10000u) != 0u) {
            step = 3u;
            mask = RT_MODELS;
            r.tmin = max(reach, 0.01);
            r.tmax = len - 0.02;
            continue;
        }
        step = 4u;
        mask = RT_OWN;
        r = rt_own(i, o, v, len);
        if (r.tmax <= r.tmin) {
            return 1.0;
        }
    }
    return 1.0;
}

struct RtRay {
    o: vec3<f32>,
    l: vec3<f32>,
    tmin: f32,
    tmax: f32,
};

// How far under the personal light the player's own body casts from
// (`lightcast.wgsl`'s OWN_CLEAR), and its hair.
const RT_OWN_CLEAR: f32 = 0.75;
const RT_OWN_HAIR: f32 = 0.01;

// The ray that finds whether the player's own body stops the personal light
// at the fragment (from `o`, `v` to the light, `len` long), its tmax 0 for
// none, as the maps draw it (lightcast.wgsl's `vs_light_cast_own`): only
// looking down from the light (the maps' face), only what of it is
// RT_OWN_CLEAR under it, and nothing on the body itself. One standing round
// its light casts the shadow it would from own.z over its feet onto the
// ground at them (`own_place`), on the light's own rays: the fragment's ray
// followed to the feet's level, and from there one toward that height, past
// what of the body `own_place` puts under the fragment.
fn rt_own(i: LitOut, o: vec3<f32>, v: vec3<f32>, len: f32) -> RtRay {
    let none = RtRay(o, v / len, 0.0, 0.0);
    if (sun.own.x < 0.5 || v.y <= max(abs(v.x), abs(v.z))) {
        return none;
    }
    if (i.misc.w == 0.0 && all(i.rel.xz >= sun.own_box.xy) && all(i.rel.xz <= sun.own_box.zw)) {
        return none;
    }
    if (sun.own.x < 1.5) {
        // (none where its way there misses the body's footprint)
        let most = 1.0 - RT_OWN_CLEAR / v.y;
        let a = i.rel.xz;
        let b = a + v.xz * most;
        if (any(max(a, b) < sun.own_box.xy) || any(min(a, b) > sun.own_box.zw)) {
            return none;
        }
        return RtRay(o, v / len, 0.01, most * len);
    }
    let light = o + v;
    let feet = sun.own.y + sun.eye_off.y;
    let over = sun.own.z;
    let height = sun.own.w;
    let lantern = light.y - feet;
    let up = max((o.y - feet) * height / (lantern - RT_OWN_CLEAR - RT_OWN_HAIR), 0.0);
    if (up >= height) {
        return none;
    }
    let ground = light - v * (lantern / v.y);
    let d = vec3<f32>(light.x, feet + over, light.z) - ground;
    let far = length(d);
    return RtRay(ground, d / far, max(up / over * far, 0.01), height / over * far + 0.02);
}
