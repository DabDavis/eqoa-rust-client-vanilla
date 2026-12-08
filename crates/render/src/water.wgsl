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
// Four parts, each as the pilot drew them:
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
    // to make and to run
    march: vec4<u32>,
};
@group(0) @binding(1) var<uniform> water: Water;
@group(0) @binding(2) var water_scene: texture_2d<f32>;
@group(0) @binding(3) var water_depth: texture_2d<f32>;
@group(0) @binding(4) var water_sampler: sampler;

const WATER_TAU: f32 = 6.28318530718;

struct WaterSurface {
    uv: vec2<f32>,
    slope: vec2<f32>,
};

// The ripples at `rel` (the point less the eye), `dx` and `dy` its xz's
// change a pixel across and down: the art's UV moved, and the surface's
// slope (x, z). Integer frequencies over a 256-unit tile (the swells' 128)
// keep the waves whole where the world position is wrapped. Seen from
// beneath (the eye under the surface) the water is the game's.
fn water_ripples(uv: vec2<f32>, rel: vec3<f32>, dx: vec2<f32>, dy: vec2<f32>) -> WaterSurface {
    let above = select(1.0, 0.0, rel.y > 0.02);
    let world = rel.xz + frame.eye.xz;
    let d = length(rel);
    let p = world - floor(world / 256.0) * 256.0;
    let kx = vec4<f32>(11.0, -19.0, 47.0, -61.0) * (WATER_TAU / 256.0);
    let kz = vec4<f32>(7.0, 31.0, 23.0, 103.0) * (WATER_TAU / 256.0);
    let phase = kx * p.x + kz * p.y + vec4<f32>(-0.42, 0.67, -1.04, 1.37) * frame.sun.w + vec4<f32>(0.4, 2.1, 4.3, 1.2);
    // how far a band's phase turns in a pixel, and the distance
    let footprint = max(abs(kx * dx.x + kz * dx.y), abs(kx * dy.x + kz * dy.y));
    let weight = (vec4<f32>(1.0) - smoothstep(vec4<f32>(0.65), vec4<f32>(2.4), footprint))
        * (vec4<f32>(1.0) - smoothstep(vec4<f32>(80.0, 50.0, 32.0, 18.0), vec4<f32>(220.0, 140.0, 85.0, 50.0), vec4<f32>(d)))
        * above;
    let inv = inverseSqrt(kx * kx + kz * kz);
    let along_x = kx * inv;
    let along_z = kz * inv;
    let warp = sin(phase) * weight * vec4<f32>(0.0032, 0.0022, 0.0014, 0.0008);
    let tilt = cos(phase) * weight * vec4<f32>(0.032, 0.026, 0.018, 0.011);
    var s: WaterSurface;
    s.uv = uv + vec2<f32>(dot(warp, along_x), dot(warp, along_z));
    s.slope = vec2<f32>(dot(tilt, along_x), dot(tilt, along_z));
    // the swells: the pilot lifted the vertices by them (0.18 at most); their
    // slope alone is what shows, on the same mesh as the game's
    let q = world - floor(world / 128.0) * 128.0;
    let sx = vec3<f32>(3.0, -5.0, 9.0) * (WATER_TAU / 128.0);
    let sz = vec3<f32>(2.0, 7.0, 4.0) * (WATER_TAU / 128.0);
    let swell = vec3<f32>(-0.48, 0.73, -0.92) * frame.sun.w + vec3<f32>(0.8, 2.4, 4.1);
    let lift = cos(sx * q.x + sz * q.y + swell) * vec3<f32>(0.10, 0.055, 0.025) * ((1.0 - smoothstep(140.0, 240.0, d)) * above);
    s.slope += vec2<f32>(dot(lift, sx), dot(lift, sz));
    return s;
}

// The surface's normal: the mesh's, up, tilted by the slope.
fn water_normal(original: vec3<f32>, slope: vec2<f32>) -> vec3<f32> {
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if (dot(original, original) > 0.00001) {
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
fn water_texel(uv: vec2<f32>) -> vec4<f32> {
    let du = dpdx(uv);
    let dv = dpdy(uv);
    if (layer.flags.x < 0.5) {
        return vec4<f32>(1.0);
    }
    if (frame.eye.w < 0.5) {
        return textureSampleLevel(tex, samp, uv, -16.0);
    }
    return textureSampleGrad(tex, samp, uv, du, dv);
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
    let stretch = f32(most) / f32(max(steps, 1u));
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
                return vec4<f32>(textureSampleLevel(water_scene, water_sampler, at, 0.0).rgb, sure);
            }
        }
        behind = now;
        before = t;
    }
    return vec4<f32>(0.0);
}

// The layer's alpha at the shore: faded out over the first 0.4 units of
// water above the ground under it (from beneath, the game's).
fn water_alpha(alpha: f32, rel: vec3<f32>, below: vec4<f32>) -> f32 {
    if (rel.y > 0.02 || below.w < 0.5) {
        return alpha;
    }
    return alpha * smoothstep(0.015, 0.4, max(rel.y - below.y, 0.0));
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
    let reflected = reflect(-view, n);
    // (with Improved Sky, both as it shades the sky the ray leaves toward)
    let horizon = select(sky_look(reflected, water.sky.rgb), fog_rgb(reflected), frame.fog_color.w > 0.5);
    var mirror = mix(horizon, sky_look(reflected, water.sky.rgb), clamp(reflected.y, 0.0, 1.0));
    let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 5.0);
    let share = min(fresnel * 0.65, 0.65);
    // the scene only where enough of it would show: past 6% of the colour
    if (share > 0.06 && fog > 0.02) {
        let scene = water_scene_reflection(rel, n, reflected, length(rel));
        mirror = mix(mirror, scene.rgb, scene.a);
    }
    var colour = mix(base, mirror, share);
    if (dot(frame.sun_dir.xyz, frame.sun_dir.xyz) > 0.00001) {
        let toward_sun = -normalize(frame.sun_dir.xyz);
        let halfway = toward_sun + view;
        if (dot(halfway, halfway) > 0.00001) {
            let glint = pow(max(dot(n, normalize(halfway)), 0.0), 160.0);
            colour += frame.sun.rgb * glint * max(dot(n, toward_sun), 0.0) * sun_seen * 0.65;
        }
    }
    let gap = rel.y - below.y;
    if (below.w > 0.5 && gap >= 0.0 && gap < 0.8) {
        let world = rel.xz + frame.eye.xz;
        let p = world - floor(world / 128.0) * 128.0;
        let breakup = 0.55 + 0.25 * sin(dot(p, vec2<f32>(11.0, 7.0)) * (WATER_TAU / 128.0) + frame.sun.w * 0.6)
            + 0.20 * sin(dot(p, vec2<f32>(-23.0, 37.0)) * (WATER_TAU / 128.0) - frame.sun.w * 0.9);
        let band = smoothstep(0.015, 0.07, gap) * (1.0 - smoothstep(0.18, 0.65, gap));
        let foam = band * smoothstep(0.25, 0.8, breakup) * 0.42;
        let foam_colour = clamp(frame.ambient.rgb + frame.sun.rgb * sun_seen * 0.25, vec3<f32>(0.12), vec3<f32>(0.8));
        colour = mix(colour, foam_colour, foam);
    }
    return colour;
}
