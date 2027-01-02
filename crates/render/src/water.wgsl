// Improved Water (the options' Extended > Graphics > World; the owner's of
// 2026-12-07: the water of the November liquids pilot, its other liquids
// left out). This file is appended to shader.wgsl's text, and for Dynamic
// Lighting to the lit module's (`water.rs`), so its structs and bindings are
// theirs. Only the first layer of a batch the client found to be water
// (`eqoa::water_surfaces`: flat, blended, water under it and air over it at
// every probe) is drawn through these entry points; every other layer and
// batch keeps the game's pipelines, and with the option off none of this is
// made or run. It draws only: the swimming plane, the collision and the
// art are the game's.
//
// Four parts, each as the pilot drew them, and a fifth, the waves a storm
// raises on open water (`water_waves`, 2026-12-31):
// - ripples: the art's UVs moved a little and the surface tilted by small
//   waves anchored in the world, over longer swells; each band fades before
//   it would turn half a cycle in a pixel, and with distance, so the water
//   never shimmers;
// - the sun's glints on them;
// - reflections: the sky, and what stands near the water in this frame's
//   opaque copy (a short ray across the screen), by Fresnel, so strongest
//   where the eye looks along the water;
// - the shoreline: the water fading where the ground under it is shallow,
//   with a broken band of foam.
// The pilot's cost is cut where it does not show. The reflections' ray (all
// but a little of the water's GPU time) runs only where the reflection is
// over 6% of the colour and the fog leaves anything of it; it takes 12 steps
// instead of 28 (4 on far water), stepped in clip space, and compares
// depths without unprojecting each step; its loops' bounds are the
// uniform's, so no compiler unrolls them. The swells' slope is the
// fragment's, not more vertices'.

struct Water {
    // `frame.view_proj`'s inverse (positions relative to the eye)
    inverse_view_proj: mat4x4<f32>,
    // rgb: the frame's clear colour (the sky's); w: 1 when this frame's
    // opaque copy was made (the reflections' scene and the shoreline)
    sky: vec4<f32>,
    // xy: the frame's size in pixels; zw: the copy's
    size: vec4<f32>,
    // x: the reflections' ray's steps (12), y: its halvings (4): from the
    // uniform, so no compiler unrolls the loops into a larger shader, slower
    // to make and to run (WebGL2 through Direct3D: half a minute); z: the
    // small ripples' layers (4), w: the rain's grids (2)
    march: vec4<u32>,
    // Character Reflections (look test): x 1 when on (`water_surface`'s
    // water), y 1 when this frame's mirrored characters were drawn, w the
    // plane's height less the eye's
    mirror: vec4<f32>,
    // The storm's waves (`water.rs`'s `Sea`). x: the storm's strength, 0 to 1
    // (0: none, and nothing below is read); y, z: the most the waves rise over
    // the water's plane and sink under it; w: the steps of the march to them
    waves: vec4<f32>,
    // four waves by column: x and z radians a unit (whole turns over 512
    // units), phase, height; `swell` moves the surface, `chop` tilts it only
    swell: mat4x4<f32>,
    chop: mat4x4<f32>,
    // how open the water is, a byte a cell of 24 units, 32 by 32 of them
    // round the player, each at its place in the world (wrapped)
    open: array<vec4<u32>, 64>,
    // the ripples made by what moves in the water (`Ripples`): xy the middle
    // of their map in the world, z the height of the water they are on less
    // the eye's, w 1 when there are any
    touched: vec4<f32>,
    // x: the rain on the water, 0 to 1; y: the light the bottom gets through
    // the ripples (the sun's, 0 under a storm's cloud); z: the sea's height
    // less the eye's: waves are on the water at that height alone
    weather: vec4<f32>,
    // the small ripples' layers (`water_fine`, `water.rs`'s `layers`): xy the
    // way one runs over its tile's length, zw where the eye is on the tile now
    fine: array<vec4<f32>, 4>,
};
@group(0) @binding(1) var<uniform> water: Water;
@group(0) @binding(2) var water_scene: texture_2d<f32>;
@group(0) @binding(3) var water_depth: texture_2d<f32>;
@group(0) @binding(4) var water_sampler: sampler;
@group(0) @binding(5) var water_mirror: texture_2d<f32>;
@group(0) @binding(6) var water_mirror_depth: texture_2d<f32>;
@group(0) @binding(7) var water_nearest: sampler;
// a texel 3/16 of a unit, each at its place in the world (wrapped over 256):
// the ripples' slope (x, z), where a body lies, and the foam stirred up
@group(0) @binding(8) var water_touch: texture_2d<f32>;
@group(0) @binding(9) var water_grain: texture_2d_array<f32>;
@group(0) @binding(10) var water_repeat: sampler;

const WATER_TAU: f32 = 6.28318530718;

struct WaterSurface {
    uv: vec2<f32>,
    slope: vec2<f32>,
};

// The storm's waves: the water's plane moved up and down where the water is
// open, with no vertex more. The eye's ray is marched from the most a wave
// rises over the plane to the most one sinks under it, and the fragment is
// drawn where it meets the wave: crests hide the troughs behind them, and
// where the ray meets the ground or a hull before the wave there is no water
// (`water_alpha`), so the sea runs up a shore and back.
struct WaterSea {
    // the point on the wave, less the eye (the plane's own where it is calm)
    rel: vec3<f32>,
    slope: vec2<f32>,
    // 1 where there are waves
    on: f32,
};
// how far the wave lifts this fragment, its height (0 trough to 1 crest) by
// how open the water is, and the white of its crest
var<private> water_lift: f32 = 0.0;
var<private> water_crest: f32 = 0.0;
var<private> water_cap: f32 = 0.0;
var<private> water_rough: f32 = 0.0;

fn water_open_cell(c: vec2<i32>) -> f32 {
    let k = u32((c.y & 31) * 32 + (c.x & 31));
    let four = water.open[k >> 4u][(k >> 2u) & 3u];
    return f32((four >> ((k & 3u) * 8u)) & 255u) / 255.0;
}

fn water_open(world: vec2<f32>) -> f32 {
    let g = world / 24.0 - vec2<f32>(0.5);
    let c = vec2<i32>(floor(g));
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), g - floor(g));
    return mix(
        mix(water_open_cell(c), water_open_cell(c + vec2<i32>(1, 0)), f.x),
        mix(water_open_cell(c + vec2<i32>(0, 1)), water_open_cell(c + vec2<i32>(1, 1)), f.x),
        f.y,
    );
}

// A wave's shape: narrow crests over wide troughs, 0.632 of its height over
// the plane and 0.318 under it at most (`water.rs`'s RISE and SINK).
fn water_shape(turn: vec4<f32>) -> vec4<f32> {
    return exp(1.5 * (sin(turn) - vec4<f32>(1.0)));
}

fn water_height(p: vec2<f32>) -> f32 {
    let turn = water.swell[0] * p.x + water.swell[1] * p.y + water.swell[2];
    return dot(water_shape(turn) - vec4<f32>(0.368), water.swell[3]);
}

// Chance and foam, worked out once into a texture (`water.rs`'s `grain`; as
// arithmetic in each pixel they were most of what WebGL2's compiler had to
// chew on): r, g two rough grounds, b how far a place is from the nearest of a
// scatter of points, 32 of them across (0 at one, 1 between), a more chance.
// It tiles every 256 texels. Its second layer is the small ripples' map
// (`water_fine`).
fn water_rand(c: vec2<i32>) -> vec4<f32> {
    return textureLoad(water_grain, c & vec2<i32>(255), 0, 0);
}

// Two smooth noises at `p`, a cell a unit.
fn water_noise2(p: vec2<f32>) -> vec2<f32> {
    let c = floor(p);
    let f = p - c;
    return textureSampleLevel(water_grain, water_repeat, (c + f * f * (vec2<f32>(3.0) - 2.0 * f) + vec2<f32>(0.5)) / 256.0, 0, 0.0).rg;
}

fn water_noise(p: vec2<f32>) -> f32 {
    return water_noise2(p).x;
}

// The place of `rel` in the world, wrapped to 4,096 units: whole tiles of the
// grain at every size it is used.
fn water_ground(rel: vec3<f32>) -> vec2<f32> {
    return frame.eye.xz - floor(frame.eye.xz / 4096.0) * 4096.0 + rel.xz;
}

// How far the sheet is drawn over the water's plane, the eye `height` over
// it, for a crest to stand before what is behind it: as high as a wave rises.
// The fragment then finds the water under the sheet, and where the ray meets
// the ground or a body first there is none (`water_alpha`), so only where the
// opaque copy says what stands there.
fn water_raise(height: f32) -> f32 {
    if (water.waves.x <= 0.0 || water.sky.w < 0.5 || abs(height + water.weather.z) > 0.25) {
        return 0.0;
    }
    return clamp((height - 0.4) * 0.5, 0.0, water.waves.y);
}

// The point of the plane the eye sees through the sheet's point `top`.
fn water_flat(top: vec3<f32>) -> vec3<f32> {
    if (water.waves.x <= 0.0 || water.sky.w < 0.5 || top.y >= -0.4) {
        return top;
    }
    // `water_raise` turned back
    let whole = -top.y + water.waves.y;
    let height = select(-2.0 * top.y - 0.4, whole, (whole - 0.4) * 0.5 >= water.waves.y);
    // (a fountain's or a pond's sheet, at another height, was not raised)
    if (abs(height + water.weather.z) > 0.26) {
        return top;
    }
    return top * (height / -top.y);
}

// The wind's own small ripples, from some 12 units long down to a tenth of
// one: a map of some thousands of random wavelets (`water.rs`'s `ripple_map`),
// laid over the water a few times, each time another size, turned another way
// and going its own pace, and the smaller riding on the larger. (A few trains
// of plain waves, however they cross, draw a grid.) Each layer comes and goes
// over the water in gusts, so it is ruffled here and smooth there. Their
// slope; what is too small for a pixel goes into `water_gloss` instead.
var<private> water_fine_slope: vec2<f32> = vec2<f32>(0.0);
var<private> water_gloss: f32 = 0.0;
fn water_fine(rel: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>, small: vec2<f32>) -> vec2<f32> {
    if (rel.y > 0.02) {
        return vec2<f32>(0.0);
    }
    let ground = water_ground(rel);
    let gusts = vec4<f32>(
        water_noise2(ground * 0.03125 + vec2<f32>(frame.sun.w * 0.03, 7.0)),
        water_noise2(ground * 0.0859375 + vec2<f32>(19.0, frame.sun.w * 0.04)),
    );
    let blows = vec4<f32>(0.35) + 1.1 * smoothstep(vec4<f32>(0.2), vec4<f32>(0.8), gusts.xzyw * 0.65 + gusts.zxwy * 0.35);
    var s = vec2<f32>(0.0);
    var lost = 0.0;
    for (var k = 0; k < i32(water.march.z); k++) {
        let l = water.fine[k];
        let across = vec2<f32>(-l.y, l.x);
        let p = rel.xz + s * 0.5;
        let t = textureSampleGrad(water_grain, water_repeat, vec2<f32>(dot(p, l.xy), dot(p, across)) + l.zw, 1,
            vec2<f32>(dot(dx, l.xy), dot(dx, across)), vec2<f32>(dot(dy, l.xy), dot(dy, across)));
        let v = t.xy * 2.0 - vec2<f32>(1.0);
        let much = blows[k] * 0.68;
        // (the map's third is its slope squared: what the smaller levels lost)
        lost += max(t.z - dot(v, v), 0.0) * much * much;
        s += (l.xy * v.x + across * v.y) * inverseSqrt(dot(l.xy, l.xy)) * much;
    }
    water_gloss = sqrt(lost) * 2.0;
    // (a wake smooths them out, and shows by it)
    water_fine_slope = s * (0.85 + 0.45 * water_rough) * (1.0 - 0.65 * smoothstep(0.03, 0.22, length(small)));
    return water_fine_slope;
}

// How white the water is where `amount` (0 to 1) of foam lies at the wrapped
// place `p`: a lace of bubbles where it is thin, closing up as it thickens.
fn water_lace(p: vec2<f32>, amount: f32, pixel: f32) -> f32 {
    if (amount <= 0.01) {
        return 0.0;
    }
    let warp = water_noise2(p) * 1.6;
    // (the walls between the cells are where it lies: large ones, and small
    // ones in them)
    let large = textureSampleLevel(water_grain, water_repeat, (p + warp * 0.6) / 32.0, 0, 0.0).b;
    let small = textureSampleLevel(water_grain, water_repeat, (p * 4.0 + warp) / 32.0, 0, 0.0).b;
    let wall = large * 0.62 + mix(small, 0.5, smoothstep(0.08, 0.25, pixel)) * 0.38;
    let least = 1.02 - amount * 1.12;
    return smoothstep(least, least + 0.32, wall) * (0.55 + 0.45 * amount);
}

// What the fog leaves of the water at `rel`: the vertices', but where the sheet
// was raised it is the water's own distance, not the sheet's.
fn water_fog(rel: vec3<f32>, of_sheet: f32) -> f32 {
    // (all of it where the zone or the options have no fog)
    if (frame.fog_color.w < 0.5) {
        return 1.0;
    }
    if (water.waves.x <= 0.0) {
        return of_sheet;
    }
    let w = (frame.view_proj * vec4<f32>(rel, 1.0)).w;
    return clamp((frame.fog.y - w) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
}

fn water_waves(flat_rel: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> WaterSea {
    var s: WaterSea;
    s.rel = flat_rel;
    s.slope = vec2<f32>(0.0);
    s.on = 0.0;
    let height = -flat_rel.y;
    let far = length(flat_rel);
    if (water.waves.x <= 0.0 || height <= 0.0 || far > 380.0 || abs(height + water.weather.z) > 0.26) {
        return s;
    }
    let eye = frame.eye.xz - floor(frame.eye.xz / 512.0) * 512.0;
    let q = eye + flat_rel.xz;
    // larger waves here, smaller there
    let sets = 0.78 + 0.22 * sin(dot(q, vec2<f32>(4.0, 1.0)) * (WATER_TAU / 512.0))
        * sin(dot(q, vec2<f32>(-2.0, 5.0)) * (WATER_TAU / 512.0) + 1.3);
    let open = water_open(flat_rel.xz + frame.eye.xz) * sets * (1.0 - smoothstep(260.0, 380.0, far));
    if (open < 0.01) {
        return s;
    }
    s.on = 1.0;
    // the surface moved: not where the eye is at the water itself, nor so far
    // that a step would pass over a whole wave
    let reach = (water.waves.y + water.waves.z) * length(flat_rel.xz) / height;
    let moved = open * smoothstep(0.4, 2.5, height) * (1.0 - smoothstep(120.0, 240.0, far)) * min(1.0, 40.0 / max(reach, 0.001));
    if (moved > 0.01) {
        let first = max(1.0 - water.waves.y * moved / height, 0.05);
        let last = 1.0 + water.waves.z * moved / height;
        // (looking down the ray crosses little of a wave: fewer steps)
        let steps = clamp(ceil(reach * moved * 0.25) + 2.0, 3.0, water.waves.w);
        // (and where it crosses no more than a small part of one, the height
        // right there says how far on the water is: two looks, or three, each
        // from where the last put it)
        let easy = reach * moved < 3.0;
        // Steps down the ray to the first point under the water, then two more
        // looks between it and the one before, where the line between them
        // crosses. The height is worked out in one place, whatever the look is
        // for: each more is all of it again for a compiler that puts every
        // call in line (WebGL2's took half a minute).
        var t0 = first;
        var over0 = 0.0;
        var t1 = last;
        var over1 = 0.0;
        var t = select(first, 1.0, easy);
        var found = 0;
        for (var k = 0.0; k <= steps + 2.0; k += 1.0) {
            let over = height * (1.0 - t) - moved * water_height(eye + flat_rel.xz * t);
            if (easy) {
                t = clamp(t + over / height, first, last);
                if (k > 1.5 || (k > 0.5 && reach * moved < 1.2)) {
                    break;
                }
                continue;
            }
            if (over <= 0.0) {
                t1 = t;
                over1 = over;
                if (k == 0.0) {
                    break;
                }
                found += 1;
            } else {
                t0 = t;
                over0 = over;
                found += min(found, 1);
            }
            if (found > 0) {
                t = mix(t0, t1, over0 / max(over0 - over1, 0.00001));
                if (found > 2) {
                    break;
                }
            } else {
                if (k >= steps) {
                    t = last;
                    break;
                }
                t = mix(first, last, (k + 1.0) / steps);
            }
        }
        s.rel = flat_rel * t;
        water_lift = s.rel.y - flat_rel.y;
    }
    let p = eye + s.rel.xz;
    let turn = water.swell[0] * p.x + water.swell[1] * p.y + water.swell[2];
    let shape = water_shape(turn);
    // each wave's slope fades before it would turn half a cycle in a pixel
    let wide = max(abs(water.swell[0] * dx.x + water.swell[1] * dx.y), abs(water.swell[0] * dy.x + water.swell[1] * dy.y));
    let rise = 1.5 * cos(turn) * shape * water.swell[3] * (vec4<f32>(1.0) - smoothstep(vec4<f32>(0.65), vec4<f32>(2.4), wide));
    let turn2 = water.chop[0] * p.x + water.chop[1] * p.y + water.chop[2];
    let wide2 = max(abs(water.chop[0] * dx.x + water.chop[1] * dx.y), abs(water.chop[0] * dy.x + water.chop[1] * dy.y));
    let rise2 = cos(turn2) * water.chop[3] * (vec4<f32>(1.0) - smoothstep(vec4<f32>(0.65), vec4<f32>(2.4), wide2));
    s.slope = open * vec2<f32>(dot(rise, water.swell[0]) + dot(rise2, water.chop[0]), dot(rise, water.swell[1]) + dot(rise2, water.chop[1]));
    let lifted = dot(shape - vec4<f32>(0.368), water.swell[3]);
    water_rough = open * water.waves.x;
    water_crest = clamp((lifted + water.waves.z) / max(water.waves.y + water.waves.z, 0.001), 0.0, 1.0);
    // the wind breaks the higher crests white: torn along the crest, and a
    // lace of foam left behind it
    let blown = smoothstep(0.25, 0.85, water_rough);
    if (blown > 0.0 && water_crest > 0.14) {
        let g = water_ground(s.rel);
        let large = water_noise(g * 0.25);
        let peak = water_crest + (large - 0.5) * 0.22;
        if (peak < 0.25) {
            return s;
        }
        let pixel = max(length(dx), length(dy));
        let small = mix(water_noise(g), 0.5, smoothstep(0.4, 1.2, pixel));
        let fine = mix(water_noise(g * 4.0 + vec2<f32>(small * 3.0)), 0.5, smoothstep(0.1, 0.35, pixel));
        let cap = smoothstep(0.25, 0.38, peak) * smoothstep(0.46, 0.8, peak + (small - 0.5) * 0.3 + (fine - 0.5) * 0.6);
        let lace = (1.0 - smoothstep(0.0, 0.2, abs(fine - 0.5))) * smoothstep(0.35, 0.75, small) * smoothstep(0.25, 0.55, peak);
        // (how much: its lace is drawn once, for all the foam there is: `water_foamed`)
        water_cap = blown * clamp(cap * 1.05 + lace * 0.4, 0.0, 1.0);
    }
    return s;
}

// The ripples of what moves in the water at the plane's point `rel`: xy
// their slope, z the foam; and how much of a body lies there (`water_body`).
var<private> water_body: f32 = 0.0;
var<private> water_near_body: f32 = 0.0;
// how churned the water is: clouded with air, before it is white
var<private> water_milk: f32 = 0.0;
fn water_touched(rel: vec3<f32>, lifted: f32) -> vec3<f32> {
    if (water.touched.w < 0.5 || abs(rel.y - lifted - water.touched.z) > 0.4) {
        return vec3<f32>(0.0);
    }
    let world = rel.xz + frame.eye.xz;
    let from_mid = abs(world - water.touched.xy);
    let edge = max(from_mid.x, from_mid.y);
    if (edge > 21.0) {
        return vec3<f32>(0.0);
    }
    // (torn a little: what stirs it is not as even as its map)
    let torn = (water_noise2(water_ground(rel) * 2.5) - vec2<f32>(0.5)) * 0.3;
    let at = world + torn;
    let t = textureSampleLevel(water_touch, water_repeat, (at - floor(at / 48.0) * 48.0) / 48.0, 0.0);
    let k = 1.0 - smoothstep(15.0, 21.0, edge);
    // (the map's third: to a quarter how near one is, over that how much of
    // it is under the water)
    water_body = clamp((t.z - 0.25) / 0.75, 0.0, 1.0) * k;
    water_near_body = clamp(t.z * 4.0, 0.0, 1.0) * k;
    let stirred = max(t.w, 0.0) * k;
    water_milk = smoothstep(0.01, 0.55, stirred);
    // (a steep one is not all one glare)
    var slope = t.xy * 0.8;
    // and a wake is feathered: small ripples run along it, here more, there less
    let rough = length(slope);
    if (rough > 0.01) {
        let grain = water_noise2(water_ground(rel) * 1.3);
        let feather = water_noise2(water_ground(rel) * 4.3 + vec2<f32>(frame.sun.w * 0.9, -frame.sun.w * 0.7)) - vec2<f32>(0.5);
        slope = slope * (0.35 + 1.1 * grain.x) + feather * min(rough * 2.2, 0.5);
    }
    return vec3<f32>(slope / (1.0 + 1.6 * length(slope)), stirred) * vec3<f32>(k, k, 1.0);
}

// The rings rain makes: in each cell of two grids a drop now and then, its
// ring going out and fading. The slope they give the surface.
fn water_rain(rel: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec2<f32> {
    let amount = water.weather.x;
    let near = (1.0 - smoothstep(22.0, 55.0, length(rel))) * (1.0 - smoothstep(0.05, 0.16, max(length(dx), length(dy))));
    if (amount <= 0.0 || near <= 0.0 || rel.y > 0.02) {
        return vec2<f32>(0.0);
    }
    let eye = frame.eye.xz - floor(frame.eye.xz / 512.0) * 512.0;
    var slope = vec2<f32>(0.0);
    for (var k = 0; k < i32(water.march.w); k++) {
        // small drops, and fewer large ones
        let p = (eye + rel.xz) * select(1.0, 0.5, k == 1);
        let c = vec2<i32>(floor(p));
        let drop = water_rand(c + vec2<i32>(83 * k, 0));
        let turn = frame.sun.w * (1.1 + 0.6 * drop.x) + 9.0 * drop.w;
        let n = i32(floor(turn)) & 255;
        let age = fract(turn);
        let where_to = water_rand(c + vec2<i32>(n * 7, n * 13));
        if (where_to.w > 0.25 + 0.75 * amount) {
            continue;
        }
        let at = vec2<f32>(0.35) + 0.3 * where_to.xy;
        let away = fract(p) - at;
        let d = length(away);
        let off = d - age * 0.36;
        let ring = sin(off * 48.0) * exp(-off * off * 320.0) * (1.0 - age) * (1.0 - age);
        slope += away / max(d, 0.02) * ring;
    }
    return slope * near * (0.4 + 0.2 * amount) * (1.0 - 0.75 * water_cap);
}

// The water's `rgb` with a small ripple of `slope` on it: bright toward the
// light and dark away from it, as a little wave shows seen from above, where
// the mirror of the sky is faint.
// The light on the water's fragment (its shade, its lamps, the sun left to
// it), for what is white of itself: foam, and the sky in a ripple's side,
// which neither glow in the dark nor ignore a torch.
var<private> water_lit: vec3<f32> = vec3<f32>(1.0);

// `c`, a light or a sky, as the water shows it. From 19:00 to 5:00 the game's
// clear sun and sky are violet (`vi::tod`), and the mirror and the foam took
// that violet whole: a purple sea. As far as `c` is violet (its green under
// both the others, and bluer than it is red: a sunset's rose stays) it is
// moonlight on the water instead, as bright; every other colour stays. `water::moonlit` is the same for the drops.
fn water_moonlit(c: vec3<f32>) -> vec3<f32> {
    let violet = clamp((min(c.r, c.b) - c.g) / max(c.b, 0.0001) * 3.0, 0.0, 1.0) * clamp((c.b - c.r) / max(c.b, 0.0001) * 4.0, 0.0, 1.0);
    return mix(c, vec3<f32>(0.765, 1.043, 1.391) * dot(c, vec3<f32>(0.299, 0.587, 0.114)), violet);
}

// The fog's colour on the water at `rel`, with `left` of the water seen
// through it: the sky's own only where the fog has nearly all of it, so the
// sea still meets the sky without a seam.
fn water_air(rel: vec3<f32>, left: f32) -> vec3<f32> {
    let air = fog_rgb(rel);
    return mix(air, water_moonlit(air), smoothstep(0.0, 0.5, left));
}

// Foam in that light: white, so the light's brightness with the sky's colour.
fn water_white() -> vec3<f32> {
    return vec3<f32>(dot(water_lit, vec3<f32>(0.3, 0.55, 0.15))) * 0.95 + water_lit * 0.1 + water_moonlit(water.sky.rgb) * 0.3;
}

fn water_glance(rgb: vec3<f32>, slope: vec2<f32>, sun_seen: f32) -> vec3<f32> {
    let day = clamp(dot(water_lit, vec3<f32>(0.5)), 0.0, 1.0);
    let flat_sun = -frame.sun_dir.xz;
    let toward = (flat_sun + vec2<f32>(0.25, 0.4)) / max(length(flat_sun + vec2<f32>(0.25, 0.4)), 0.1);
    // (the smallest less: they shine more than they shade)
    let lit = -dot(slope - water_fine_slope * 0.3, toward) * 3.2;
    let g = lit / (1.0 + abs(lit) * 0.9);
    // a thin bright line where a ripple's crest faces the light
    let crest = smoothstep(0.42, 0.85, g);
    let sky = water_moonlit(water.sky.rgb) * day;
    let sun = water_moonlit(frame.sun.rgb) * sun_seen;
    return rgb * max(1.0 + g * 0.95, 0.12) + (sky * 0.3 + sun * 0.12) * crest * crest + (sky * 0.16 + sun * 0.05) * max(g, 0.0);
}

// What the sun draws on the bottom at `p` through the ripples: a net of
// bright lines, moving; 0 to about 1.
fn water_caustics(p: vec2<f32>) -> f32 {
    let t = frame.sun.w;
    let q = p + vec2<f32>(sin(p.y * 0.7 + t * 0.8), cos(p.x * 0.6 - t * 0.7)) * 0.35;
    let a = 1.0 - abs(2.0 * water_noise(q + vec2<f32>(sin(t * 0.31), cos(t * 0.27)) * 1.5) - 1.0);
    let b = 1.0 - abs(2.0 * water_noise(q * 2.0 - vec2<f32>(cos(t * 0.23), sin(t * 0.29)) * 2.0) - 1.0);
    let net = a * 0.6 + b * 0.4;
    return smoothstep(0.62, 0.98, net) * net;
}

// The water's colour as blended (`lay`: rgb, alpha) with the bottom seen
// through it bent by the ripples (`n` the surface's normal), darker the
// deeper, with the sun's net of light on it. What is blended under the water
// later than the opaque copy still shows by a part.
fn water_bottom(water_lay: vec4<f32>, rel: vec3<f32>, n: vec3<f32>, at: vec2<f32>, below: vec4<f32>, sun_seen: f32, fog: f32) -> vec4<f32> {
    let gap = rel.y - below.y;
    let far = length(rel);
    var lay = water_lay;
    // Character Reflections' water lays its reflection and foam over whatever
    // is there: on a storm's raised sheet, not over what stands out of it
    if (water.waves.x > 0.0 && water.mirror.x > 0.5 && below.w > 0.5 && rel.y <= 0.02) {
        lay.a *= smoothstep(0.0, 0.15, gap);
    }
    // far off deep water is its own colour, as dark as its bottom made it, and
    // hides what is under it: the ground there ends before the water does,
    // and the sky behind it drew a wide ring on the sea
    if (rel.y <= 0.02 && water.sky.w > 0.5) {
        let hides = select(max(smoothstep(40.0, 110.0, far) * smoothstep(1.0, 5.0, gap), smoothstep(7.0, 12.0, gap)), smoothstep(15.0, 30.0, far), below.w < 0.5);
        lay = vec4<f32>(lay.rgb * mix(1.0, 1.0 - 0.65 * (1.0 - lay.a), hides * fog), mix(lay.a, 1.0, hides));
    }
    if (below.w < 0.5 || rel.y > 0.02 || gap < 0.02 || far > 140.0 || lay.a > 0.985 || fog < 0.02) {
        return lay;
    }
    let near = 1.0 - smoothstep(90.0, 140.0, far);
    let uv = at / max(water.size.xy, vec2<f32>(1.0));
    let to_texture = water.size.zw / vec2<f32>(textureDimensions(water_scene));
    let here = textureSampleLevel(water_scene, water_sampler, uv * to_texture, 0.0).rgb;
    // the point of the bottom moved by the surface's tilt, by its depth
    // (less and less further off and deeper, where it does not show: there the
    // one look above is all)
    let bend = (1.0 - smoothstep(35.0, 55.0, far)) * (1.0 - smoothstep(5.0, 9.0, gap));
    var through = here;
    var floor_at = below.xyz;
    var bent = vec4<f32>(0.0);
    if (bend > 0.0) {
        bent = water_project(frame.view_proj * vec4<f32>(below.xyz - vec3<f32>(n.x, 0.0, n.z) * min(gap, 3.0) * 0.55 * bend, 1.0));
    }
    if (bent.w > 0.5 && all(bent.xy > vec2<f32>(0.002)) && all(bent.xy < vec2<f32>(0.998))) {
        let z = water_depth_at(bent.xy);
        if (z < 0.999999) {
            let found = water_point(bent.xy, z);
            // not what stands out of the water before it
            if (found.y < rel.y - 0.02) {
                through = textureSampleLevel(water_scene, water_sampler, bent.xy * to_texture, 0.0).rgb;
                floor_at = found;
            }
        }
    }
    let deep = max(rel.y - floor_at.y, 0.0);
    // (the copy has its fog in it already: only what is left of the bottom is
    // dimmed and lit)
    through *= mix(vec3<f32>(1.0), exp(-min(deep, 12.0) * vec3<f32>(0.10, 0.035, 0.025)), fog);
    let light = fog * water.weather.y * clamp(dot(frame.sun.rgb, vec3<f32>(0.6)), 0.0, 1.0) * sun_seen * smoothstep(0.05, 0.5, deep) * exp(-deep * 0.28) * (1.0 - smoothstep(35.0, 70.0, far));
    if (light > 0.01) {
        through *= 1.0 + light * (1.5 * water_caustics(water_ground(floor_at)) - 0.12);
    }
    let a = mix(lay.a, max(lay.a, 0.8), smoothstep(0.02, 0.3, gap) * near);
    let wanted = lay.rgb * lay.a + through * (1.0 - lay.a) - here * (1.0 - a);
    return vec4<f32>(mix(lay.rgb, clamp(wanted / max(a, 0.001), vec3<f32>(0.0), vec3<f32>(1.0)), near), mix(lay.a, a, near));
}

// All the foam at `rel`: a breaker's (`water_cap`, as how much of it there
// is), what moves in the water stirred up (`stirred`), the hem at the water's
// edge that comes and goes with the swell, and a storm's surf in lines that
// run up the shore. Its lace is drawn here, once.
fn water_foamed(rel: vec3<f32>, below: vec4<f32>, stirred: f32, pixel: f32) {
    if (rel.y > 0.02) {
        return;
    }
    let p = water_ground(rel);
    // (the churned is white only where it is thickest, in small bubbles)
    let churned = water_lace(p * 2.7, smoothstep(0.04, 0.6, stirred) * 0.86, pixel * 2.7) * 0.9;
    var amount = water_cap;
    let gap = rel.y - below.y;
    if (below.w > 0.5 && gap >= 0.0 && gap < 2.2) {
        let torn = water_noise(p * 0.25);
        let wash = 0.5 + 0.5 * sin(frame.sun.w * 0.8 + 6.0 * torn);
        amount = max(amount, (1.0 - smoothstep(0.05, 0.35 + 0.45 * wash, gap)) * smoothstep(0.0, 0.05, gap) * (0.4 + 0.3 * wash));
        let run = fract(gap * 0.8 + frame.sun.w * 0.22 + torn * 0.7);
        let line = smoothstep(0.0, 0.12, run) * (1.0 - smoothstep(0.12, 0.6, run)) * (1.0 - smoothstep(0.8, 2.2, gap));
        amount = max(amount, line * (0.4 + 0.4 * torn) * min(water_rough * 1.8 - 0.3, 1.0) * smoothstep(0.015, 0.1, gap));
    }
    water_cap = max(water_lace(p, amount, pixel), churned);
}

// How far the art's UV moves with the point from the plane to the wave, by
// the plane's change of both a pixel (`du`, `dv`: the UV's, `dx`, `dy`: xz's).
fn water_moved_uv(moved: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, du: vec2<f32>, dv: vec2<f32>) -> vec2<f32> {
    let det = dx.x * dy.y - dx.y * dy.x;
    if (abs(det) < 1e-12) {
        return vec2<f32>(0.0);
    }
    return (du * (moved.x * dy.y - moved.y * dy.x) + dv * (dx.x * moved.y - dx.y * moved.x)) / det;
}

// The long swells of water that is not the sea (a river, a pond) at `rel`
// (the point less the eye): the surface's slope (x, z), and the art's `uv`.
// Integer frequencies over a 128-unit tile keep them whole where the world
// position is wrapped. Seen from beneath (the eye under the surface) the
// water is the game's.
fn water_ripples(uv: vec2<f32>, rel: vec3<f32>) -> WaterSurface {
    let above = select(1.0, 0.0, rel.y > 0.02);
    let world = rel.xz + frame.eye.xz;
    let d = length(rel);
    var s: WaterSurface;
    s.uv = uv;
    s.slope = vec2<f32>(0.0);
    // the swells: the pilot lifted the vertices by them (0.18 at most); their
    // slope alone is what shows, on the same mesh as the game's
    // (the sea has its own, `water_waves`)
    if (water_rough > 0.0) {
        return s;
    }
    let q = world - floor(world / 128.0) * 128.0;
    let sx = vec3<f32>(3.0, -5.0, 9.0) * (WATER_TAU / 128.0);
    let sz = vec3<f32>(2.0, 7.0, 4.0) * (WATER_TAU / 128.0);
    let swell = vec3<f32>(-0.48, 0.73, -0.92) * frame.sun.w + vec3<f32>(0.8, 2.4, 4.1);
    let lift = cos(sx * q.x + sz * q.y + swell) * vec3<f32>(0.10, 0.055, 0.025) * ((1.0 - smoothstep(140.0, 240.0, d)) * above);
    s.slope += vec2<f32>(dot(lift, sx), dot(lift, sz));
    return s;
}

// Two zones can bake different amounts of sun into the same river edge.
// Ease the correction in over the last 24 units of a 2000-unit zone.
// A level pool keeps its bake. Reach full weight at a rise of one mesh
// step per terrain patch (1/32 over 125).
fn water_join(rel: vec3<f32>, face: vec3<f32>) -> f32 {
    let world = rel.xz + frame.eye.xz;
    let edge = abs(world - round(world / 2000.0) * 2000.0);
    let grade = length(face.xz) / max(abs(face.y), 1e-10);
    return smoothstep(0.0, 0.00025, grade) * (1.0 - smoothstep(0.0, 24.0, min(edge.x, edge.y)));
}

// At the join use the bake as a soft daylight mask. Fully shaded water
// stays dark and the real-time shadows still apply.
fn water_daylight(seen: f32) -> f32 {
    return smoothstep(0.0, 0.25, seen);
}

// Surface vertices can share a bank or a vertical side of the water
// volume. Use the face's own normal, turned up and tilted by the waves.
fn water_normal(original: vec3<f32>, slope: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if (dot(original, original) > 1e-20) {
        n = normalize(original);
    }
    if (n.y < 0.0) {
        n = -n;
    }
    return normalize(n - vec3<f32>(slope.x, 0.0, slope.y));
}

// The layer's texel at the rippled `uv`: filtered by its own footprint (the
// ripples move it), or the base level alone while the options' Mipmaps are
// off, as every other texture is then.
// On the storm's waves (`waves` 1) the footprint is the plane's, `flat_du` and
// `flat_dv`: the UV jumps at a crest's edge.
fn water_texel(uv: vec2<f32>, waves: f32, flat_du: vec2<f32>, flat_dv: vec2<f32>) -> vec4<f32> {
    var du = select(dpdx(uv), flat_du, waves > 0.5);
    var dv = select(dpdy(uv), flat_dv, waves > 0.5);
    if (layer.flags.x < 0.5) {
        return vec4<f32>(1.0);
    }
    if (frame.eye.w < 0.5) {
        return textureSampleLevel(tex, samp, uv, -16.0);
    }
    // the painting is stretched wide: near the eye it is a smear, so it gives
    // the water its colour there and the ripples give it its surface
    let sharp = textureSampleGrad(tex, samp, uv, du, dv);
    let size = vec2<f32>(textureDimensions(tex));
    let wide = max(length(du * size), length(dv * size));
    let soft = textureSampleLevel(tex, samp, uv, max(log2(max(wide, 0.0001)), 0.0) + 4.0);
    return vec4<f32>(mix(soft.rgb, sharp.rgb, 0.3 + 0.5 * smoothstep(0.3, 1.5, wide)), sharp.a);
}

// This frame's opaque depth under `uv` (0 to 1 across the frame) as the
// depth buffer held it before the blended layers: 1 where nothing was.
fn water_depth_at(uv: vec2<f32>) -> f32 {
    let size = max(vec2<i32>(water.size.zw), vec2<i32>(1));
    let texel = clamp(vec2<i32>(uv * water.size.zw), vec2<i32>(0), size - 1);
    let b = vec4<u32>(round(textureLoad(water_depth, texel, 0) * 255.0));
    return bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
}

// The point (less the eye) that depth `z` at `uv` is.
fn water_point(uv: vec2<f32>, z: f32) -> vec3<f32> {
    let p = water.inverse_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
    return p.xyz / p.w;
}

// Where the clip position `c` falls: xy its uv, z its depth, w 1 (0:
// behind the eye).
fn water_project(c: vec4<f32>) -> vec4<f32> {
    if (c.w <= 0.001) {
        return vec4<f32>(0.0);
    }
    let n = c.xyz / c.w;
    return vec4<f32>(n.x * 0.5 + 0.5, 0.5 - n.y * 0.5, n.z, 1.0);
}

// What stands under the water's fragment at `at` (its pixel) in the opaque
// copy: xyz the point less the eye, w 1 (0: no copy, or nothing drawn).
fn water_floor(at: vec2<f32>) -> vec4<f32> {
    if (water.sky.w < 0.5) {
        return vec4<f32>(0.0);
    }
    let uv = at / max(water.size.xy, vec2<f32>(1.0));
    let z = water_depth_at(uv);
    if (!(z >= 0.0 && z < 0.999999)) {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(water_point(uv, z), 1.0);
}

// The scene reflected from `rel` along `dir` (normal `n`), `d` the water's
// distance: rgb, and a its share (0: none found; the sky stays). A ray of 12
// growing steps to about 40 units out, over the opaque copy; where it passes
// behind what was drawn, halved four times to the surface, which must stand
// above the water and near the ray. Off the frame, behind the eye or past
// it, nothing. The ray is stepped in clip space (the projection is linear
// before its divide: a step is four multiply-adds, not a matrix), and water
// past 24 units, whose reflection covers fewer pixels, takes fewer steps
// over the same length (4 from 72 units). Each step waits on the last's
// read, so the steps are the cost.
fn water_scene_reflection(rel: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, d: f32) -> vec4<f32> {
    if (water.sky.w < 0.5 || dir.y <= 0.01) {
        return vec4<f32>(0.0);
    }
    let origin = frame.view_proj * vec4<f32>(rel + n * 0.04, 1.0);
    let along = frame.view_proj * vec4<f32>(dir, 0.0);
    let most = water.march.x;
    let steps = clamp(u32(f32(most) * 24.0 / max(d, 24.0)), min(4u, most), most);
    // (as far however many they are)
    let stretch = 12.0 / f32(max(steps, 1u));
    var before = 0.12;
    var behind = false;
    for (var k = 1u; k <= steps; k++) {
        // 0.98 to 38.6 units out over 12 steps
        let s = f32(k) * stretch;
        let t = 0.2 + 0.6 * s + 0.2 * s * s;
        let q = water_project(origin + along * t);
        if (q.w < 0.5 || any(q.xy <= vec2<f32>(0.002)) || any(q.xy >= vec2<f32>(0.998))) {
            return vec4<f32>(0.0);
        }
        let z = water_depth_at(q.xy);
        let now = z < 0.999999 && q.z >= z;
        if (now && !behind) {
            var lo = before;
            var hi = t;
            var hit_uv = q.xy;
            var hit_z = z;
            for (var r = 0u; r < water.march.y; r++) {
                let mid = (lo + hi) * 0.5;
                let m = water_project(origin + along * mid);
                let mz = water_depth_at(m.xy);
                if (m.w > 0.5 && mz < 0.999999 && m.z >= mz) {
                    hi = mid;
                    hit_uv = m.xy;
                    hit_z = mz;
                } else {
                    lo = mid;
                }
            }
            let hit = water_point(hit_uv, hit_z);
            if (hit.y > rel.y + 0.02 && length(hit - (rel + n * 0.04 + dir * hi)) < 0.25 + hi * 0.04) {
                let edge = min(min(hit_uv.x, 1.0 - hit_uv.x), min(hit_uv.y, 1.0 - hit_uv.y));
                let sure = smoothstep(0.0, 0.07, edge) * (1.0 - smoothstep(25.0, 42.0, hi));
                // the copy fills the top left of its texture (`water.rs`:
                // made larger than asked, and only ever grown)
                let at = hit_uv * water.size.zw / vec2<f32>(textureDimensions(water_scene));
                water_scene_t = hi;
                return vec4<f32>(textureSampleLevel(water_scene, water_sampler, at, 0.0).rgb, sure);
            }
        }
        behind = now;
        before = t;
    }
    return vec4<f32>(0.0);
}

// Character Reflections (`Renderer::set_character_reflections`): the water as the
// usual real-time water model has it, the same for everything it reflects:
// - one reflection: the sky, the scene the ray finds (`water_scene_reflection`
//   or the traced one), and the characters near the water, drawn mirrored
//   under its plane this frame (`Renderer::draw_mirror`, a planar reflection
//   turned left for right so its triangles keep their winding), the nearest
//   of these along the reflected ray seen;
// - weighed by Fresnel alone (Schlick, water's 0.02 head on, over the
//   rippled normal): faint where the eye looks down at the water, a mirror
//   where it looks along it;
// - laid over the light that comes up through the water (its own colour and
//   what shows through it), not into the water's colour: a reflection sits on
//   the surface however clear the water under it is;
// - distorted by the ripples alone: the tilted surface turns the reflected
//   ray, so the image moves by that turn times how far the reflected thing
//   is from the water (a foot at the waterline holds still, a head sways).
// The sun's glints then go on top, and the shore's foam over all.
var<private> water_refl: vec4<f32> = vec4<f32>(0.0);
var<private> water_glint: vec3<f32> = vec3<f32>(0.0);
var<private> water_foam: vec4<f32> = vec4<f32>(0.0);
// how far along the reflected ray the scene's ray met something (units)
var<private> water_scene_t: f32 = 1.0e9;

// The water's `rgb` and `alpha` (its own colour and how much of what is under
// it it hides) with the reflection, glints and foam of `water_colour` laid
// over them, as blended (premultiplied P over what is drawn, then P / A).
fn water_surface(rgb: vec3<f32>, alpha: f32) -> vec4<f32> {
    if (water.mirror.x < 0.5) {
        return vec4<f32>(rgb, alpha);
    }
    let f = water_refl.a;
    var p = (1.0 - f) * alpha * rgb + f * water_refl.rgb + water_glint;
    var a = 1.0 - (1.0 - f) * (1.0 - alpha);
    let q = water_foam.a;
    p = (1.0 - q) * p + q * water_foam.rgb;
    a = 1.0 - (1.0 - q) * (1.0 - a);
    return vec4<f32>(p / max(a, 0.0001), a);
}

// The mirror target's depth under `uv` (0 to 1 across the frame): its texel
// by a nearest sampler, as the copy pass reads the frame's (WebGL2's GLSL
// reads no depth texture by texel).
fn water_mirror_depth_at(uv: vec2<f32>) -> f32 {
    let size = max(water.size.zw, vec2<f32>(1.0));
    let texel = clamp(floor(uv * size), vec2<f32>(0.0), size - 1.0);
    let at = (texel + 0.5) / vec2<f32>(textureDimensions(water_mirror_depth));
    return textureSampleLevel(water_mirror_depth, water_nearest, at, 0.0).r;
}

// Where the point `rel` (less the eye) falls in the mirror target: xy its
// uv (left for right, as it was drawn), z its depth, w 1 (0: behind the eye).
fn water_mirror_uv(rel: vec3<f32>) -> vec4<f32> {
    let q = water_project(frame.view_proj * vec4<f32>(rel, 1.0));
    return vec4<f32>(1.0 - q.x, q.y, q.z, q.w);
}

// The mirrored point (less the eye) the mirror target holds at `uv`, depth `z`.
fn water_mirror_point(uv: vec2<f32>, z: f32) -> vec3<f32> {
    return water_point(vec2<f32>(1.0 - uv.x, uv.y), z);
}

// `refl` with the mirrored characters over it where one is what the
// reflected ray from the water at `rel` (normal `n`, `view` toward the eye)
// meets first.
fn water_characters(refl: vec3<f32>, rel: vec3<f32>, n: vec3<f32>, view: vec3<f32>) -> vec3<f32> {
    if (water.mirror.y < 0.5 || abs(rel.y - water_lift - water.mirror.w) > 0.3) {
        return refl;
    }
    let here = water_mirror_uv(rel);
    if (here.w < 0.5) {
        return refl;
    }
    // how far past the water the mirrored body lies along the view (flat)
    var d = 1.5;
    let z0 = water_mirror_depth_at(here.xy);
    if (z0 < 0.999999 && z0 > here.z) {
        d = clamp(length(water_mirror_point(here.xy, z0)) - length(rel), 0.0, 12.0);
    }
    // the rippled surface's reflected ray, mirrored under the plane: from the
    // water it goes on as the view would, turned by the ripple
    let r = reflect(-view, n);
    let at = water_mirror_uv(rel + vec3<f32>(r.x, -r.y, r.z) * d);
    if (at.w < 0.5 || any(at.xy <= vec2<f32>(0.0)) || any(at.xy >= vec2<f32>(1.0))) {
        return refl;
    }
    // how much of a body is there: four depths a texel apart, each past the
    // water, and nearer than what the scene's ray met
    let px = 1.0 / max(water.size.zw, vec2<f32>(1.0));
    var seen = 0.0;
    for (var j = 0u; j < 4u; j++) {
        let o = (vec2<f32>(f32(j & 1u), f32(j >> 1u)) - vec2<f32>(0.5)) * px;
        let z = water_mirror_depth_at(at.xy + o);
        if (z < 0.999999 && z > here.z) {
            let t = length(water_mirror_point(at.xy + o, z) - rel);
            seen += select(0.0, 0.25, t < water_scene_t + 0.3 + 0.02 * t);
        }
    }
    if (seen <= 0.0) {
        return refl;
    }
    let tex = at.xy * water.size.zw / vec2<f32>(textureDimensions(water_mirror));
    return mix(refl, textureSampleLevel(water_mirror, water_sampler, tex, 0.0).rgb, seen);
}

// The layer's alpha at the shore: faded out over the first 0.4 units of
// water above the ground under it (from beneath, the game's).
fn water_alpha(alpha: f32, rel: vec3<f32>, below: vec4<f32>) -> f32 {
    if (rel.y > 0.02 || below.w < 0.5) {
        return alpha;
    }
    let gap = max(rel.y - below.y, 0.0);
    // a body in the water is under it from its very surface: not a shore
    if (water_body > 0.0) {
        let over = mix(smoothstep(0.015, 0.25, gap), smoothstep(0.0, 0.07, gap), water_body);
        let hides = max(alpha * mix(0.42, 1.0, smoothstep(0.2, 4.0, gap)), (0.34 + 0.4 * smoothstep(0.0, 0.7, gap)) * water_body);
        return mix(hides, 1.0, max(water_cap * mix(0.45, 1.0, smoothstep(0.05, 0.8, gap)), water_milk * 0.45)) * over;
    }
    // (foam is thin over what is just under it: a swimmer is seen through it)
    let thick = water_cap * mix(0.3, 1.0, smoothstep(0.1, 1.6, gap));
    // clear where it is shallow, its own colour where it is deep
    let own = alpha * mix(mix(1.0, 0.42, water.weather.y), 1.0, smoothstep(0.2, 4.0, gap));
    return mix(own, 1.0, thick) * smoothstep(0.015, 0.25, gap);
}

// The lit texel `base` of the water at `rel`: the reflections, the sun's
// glints (by `sun_seen`, the sun's visibility there) and the foam. `fog` is
// what the distance fog leaves (1 none, 0 all).
fn water_colour(base: vec3<f32>, rel: vec3<f32>, normal: vec3<f32>, slope: vec2<f32>, sun_seen: f32, below: vec4<f32>, fog: f32) -> vec3<f32> {
    if (rel.y > 0.02) {
        return base;
    }
    let n = water_normal(normal, slope);
    let view = normalize(-rel + vec3<f32>(0.0, 0.00001, 0.0));
    // (what is reflected is broken by the small ripples less than they shine)
    let calmer = water_normal(normal, slope - water_fine_slope * (0.6 + 0.4 * smoothstep(15.0, 70.0, length(rel))));
    var reflected = reflect(-view, calmer);
    reflected.y = abs(reflected.y);
    // (with Improved Sky, both as it shades the sky the ray leaves toward)
    let horizon = select(sky_look(reflected, water.sky.rgb), fog_rgb(reflected), frame.fog_color.w > 0.5);
    var mirror = water_moonlit(mix(horizon, sky_look(reflected, water.sky.rgb), clamp(reflected.y, 0.0, 1.0)));
    let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 5.0);
    // Character Reflections' water (`water_surface`): Fresnel alone, over the
    // light through the water; else the pilot's share, in the water's colour
    let physical = water.mirror.x > 0.5;
    let share = select(min(0.03 + fresnel * 0.8, 0.75), min(fresnel + 0.02, 1.0), physical);
    // the sky overhead is deeper than the sky low down: what tells one side of
    // a ripple from the other
    mirror *= mix(1.18, 0.62, smoothstep(0.05, 0.9, reflect(-view, n).y));
    // (what stands over the water by the larger waves: in the smallest it is
    // but dark specks)
    reflected = reflect(-view, water_normal(normal, slope - water_fine_slope * 0.95));
    reflected.y = abs(reflected.y);
    // the scene only where enough of it would show: past 6% of the colour
    if (share > 0.06 && fog > 0.02) {
        let scene = water_scene_reflection(rel, n, reflected, length(rel));
        // (its own ripples break a body's reflection at its very edge into dark
        // scraps)
        mirror = mix(mirror, scene.rgb, scene.a * (1.0 - water_near_body));
    }
    var colour = base;
    // the light through a wave's crest, and the storm's darker troughs
    if (water_rough > 0.0) {
        colour *= mix(vec3<f32>(1.0), mix(vec3<f32>(0.62, 0.68, 0.74), vec3<f32>(1.25, 1.6, 1.5), smoothstep(0.05, 0.8, water_crest)), min(water_rough * 1.4, 1.0));
    }
    // churned water: the air in it, pale under the surface
    colour = mix(colour, water_white() * vec3<f32>(0.40, 0.74, 0.74), water_milk * 0.5);
    if (physical) {
        water_refl = vec4<f32>(water_characters(mirror, rel, n, view), share);
    } else {
        colour = mix(colour, mirror, share);
    }
    if (dot(frame.sun_dir.xyz, frame.sun_dir.xyz) > 0.00001) {
        let toward_sun = -normalize(frame.sun_dir.xyz);
        let halfway = toward_sun + view;
        if (dot(halfway, halfway) > 0.00001) {
            // the sun in each ripple: sharp near, spread where the ripples are
            // too small to see
            let nh = max(dot(n, normalize(halfway)), 0.0);
            let spread = clamp(water_gloss * 1.6, 0.0, 1.0);
            let glint = mix(pow(nh, 420.0) * 2.6 + pow(nh, 60.0) * 0.16, pow(nh, 36.0) * 0.42, spread);
            let clear = 1.0 - 0.85 * smoothstep(0.1, 0.5, water_rough);
            let g = water_moonlit(frame.sun.rgb) * glint * sqrt(max(dot(n, toward_sun), 0.0)) * sun_seen * clear;
            if (physical) {
                water_glint = g;
            } else {
                colour += g;
            }
        }
    }
    let gap = rel.y - below.y;
    // (a storm's surf is wider)
    let surf = 1.0 + 2.0 * water_rough;
    if (below.w > 0.5 && gap >= 0.0 && gap < 0.8 * surf) {
        let world = rel.xz + frame.eye.xz;
        let p = world - floor(world / 128.0) * 128.0;
        let breakup = 0.55 + 0.25 * sin(dot(p, vec2<f32>(11.0, 7.0)) * (WATER_TAU / 128.0) + frame.sun.w * 0.6)
            + 0.20 * sin(dot(p, vec2<f32>(-23.0, 37.0)) * (WATER_TAU / 128.0) - frame.sun.w * 0.9);
        let band = smoothstep(0.015, 0.07, gap) * (1.0 - smoothstep(0.18, 0.65 * surf, gap));
        let foam = band * smoothstep(0.25, 0.8, breakup) * 0.42;
        let foam_colour = clamp(water_white(), vec3<f32>(0.03), vec3<f32>(0.92)) * (1.0 - 0.8 * clamp(dot(slope, vec2<f32>(0.5, 0.6)), -0.25, 0.6));
        if (physical) {
            water_foam = vec4<f32>(foam_colour, foam);
        } else {
            colour = mix(colour, foam_colour, foam);
        }
    }
    if (water_cap > 0.0) {
        let white = clamp(water_white() * 1.08, vec3<f32>(0.03), vec3<f32>(0.95)) * (1.0 - 0.9 * clamp(dot(slope, vec2<f32>(0.5, 0.6)), -0.3, 0.6));
        if (physical) {
            water_foam = vec4<f32>((water_foam.rgb * water_foam.a + white * water_cap) / (water_foam.a + water_cap), max(water_foam.a, water_cap));
        } else {
            colour = mix(colour, white, water_cap);
        }
    }
    return colour;
}
