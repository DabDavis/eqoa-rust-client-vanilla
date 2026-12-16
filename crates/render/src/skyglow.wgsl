// Improved Sky (`skyglow`): one triangle over the whole target, drawn after
// the dome's layers and before the world, in two passes: the first multiplies
// the dome by the look's `mul` (the hour's colour deeper overhead, paler by
// the horizon, cooler away from a setting sun), the second adds its glow (the
// sun's halo, the band of a sunrise or sunset, the moon's halo, a faint band
// of far stars). The dome's own textures and colours stay under it: what is
// drawn is the game's sky, shaded. `sky_tint` is shader.wgsl's, so the world's
// distance fog takes the same colour by the horizon (its `fog_rgb`).

struct Sky {
    // the sky's view-projection (no translation), inverted
    inv: mat4x4<f32>,
    // the sky's colour; w: the strength (0 to 1)
    sky: vec4<f32>,
    // toward the sun; w: how clear the sky is (0 overcast, 1 clear)
    to_sun: vec4<f32>,
    // the sun's colour; w: the time in seconds
    sun: vec4<f32>,
    // x: the band of far stars' strength (0 none); y: the cloud layer's
    // (0 none); z, w: where its texture's palest channel turns to cloud
    night: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Sky;
// the cloud layer's texture (the dome's own), in a material's group
@group(1) @binding(0) var cloud_tex: texture_2d<f32>;
@group(1) @binding(1) var cloud_samp: sampler;

struct Out {
    @builtin(position) clip: vec4<f32>,
    // a point on the pixel's ray, homogeneous: linear across the screen, so
    // interpolated as it is and normalized per pixel it is the ray exactly
    @location(0) ray: vec3<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> Out {
    let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
    let y = 1.0 - f32(i & 2u) * 2.0;
    var o: Out;
    o.clip = vec4<f32>(x, y, 0.0, 1.0);
    let h = u.inv * vec4<f32>(x, y, 0.5, 1.0);
    o.ray = h.xyz * sign(h.w);
    return o;
}

// --- sky tint goes here ---

fn st_hash(p: vec3<f32>) -> f32 {
    return fract(sin(dot(p, vec3<f32>(127.1, 311.7, 74.7))) * 43758.5453);
}

// value noise, smooth between whole points
fn st_noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(st_hash(i), st_hash(i + vec3<f32>(1.0, 0.0, 0.0)), s.x), mix(st_hash(i + vec3<f32>(0.0, 1.0, 0.0)), st_hash(i + vec3<f32>(1.0, 1.0, 0.0)), s.x), s.y);
    let b = mix(mix(st_hash(i + vec3<f32>(0.0, 0.0, 1.0)), st_hash(i + vec3<f32>(1.0, 0.0, 1.0)), s.x), mix(st_hash(i + vec3<f32>(0.0, 1.0, 1.0)), st_hash(i + vec3<f32>(1.0, 1.0, 1.0)), s.x), s.y);
    return mix(a, b, s.z);
}

fn tint_here(i: Out) -> SkyTint {
    let d = normalize(i.ray + vec3<f32>(0.0, 1e-6, 0.0));
    return sky_tint(d, u.sky.rgb, u.to_sun.xyz, u.sun.rgb, u.to_sun.w, u.sky.w);
}

@fragment
fn fs_mul(i: Out) -> @location(0) vec4<f32> {
    return vec4<f32>(tint_here(i).mul, 1.0);
}

fn t_pale(t: vec4<f32>) -> f32 {
    return min(t.r, min(t.g, t.b));
}

// A layer of cloud nearer than the dome, its own texture's clouds on a
// ceiling (flat overhead, thinning to the horizon), drifting slower than the
// dome's, in two scales: the sky's depth. Its colour is the sky's, paler,
// lit a little from the sun's side, and it covers the dome as much as the
// texel is cloud.
@fragment
fn fs_cloud(i: Out) -> @location(0) vec4<f32> {
    let d = normalize(i.ray + vec3<f32>(0.0, 1e-6, 0.0));
    let p = d.xz / (max(d.y, 0.0) + 0.15);
    let drift = vec2<f32>(0.0035, 0.0012) * u.sun.w;
    let a = textureSampleLevel(cloud_tex, cloud_samp, p * 0.21 + drift, 0.0);
    let b = textureSampleLevel(cloud_tex, cloud_samp, p * 0.47 - drift * 1.6 + vec2<f32>(0.37, 0.61), 0.0);
    let den = smoothstep(u.night.z, u.night.w, t_pale(a)) * 0.75 + smoothstep(u.night.z, u.night.w, t_pale(b)) * 0.45;
    let fade = smoothstep(0.03, 0.30, d.y);
    // fewer by night, when they would only be blotches of the night's colour
    let night = 1.0 - smoothstep(-0.22, 0.02, u.to_sun.y);
    let alpha = clamp(den, 0.0, 1.0) * fade * u.night.y * (1.0 - 0.65 * night);
    let cs = max(dot(d, u.to_sun.xyz), 0.0);
    let day = smoothstep(-0.10, 0.20, u.to_sun.y);
    let lit = mix(0.92, 1.05, cs * day * u.to_sun.w);
    // the texel's own shading (its brightest channel to 1) on the sky's colour
    // paled, as cloud is paler than the sky round it
    let t = mix(a.rgb, b.rgb, 0.35);
    let shade = t / max(max(t.r, max(t.g, t.b)), 0.05);
    let rgb = min(shade * st_sat(u.sky.rgb, 0.55) * 1.18 * lit, vec3<f32>(0.97));
    return vec4<f32>(rgb, alpha);
}

@fragment
fn fs_add(i: Out) -> @location(0) vec4<f32> {
    let d = normalize(i.ray + vec3<f32>(0.0, 1e-6, 0.0));
    var add = tint_here(i).add;
    // a faint band of far stars across the night, in the sky's own colour,
    // clumped, gone by the horizon
    if (u.night.x > 0.0) {
        let night = 1.0 - smoothstep(-0.22, 0.02, u.to_sun.y);
        let n = normalize(vec3<f32>(0.42, 0.55, -0.72));
        let off = dot(d, n);
        let band = exp(-off * off / 0.025);
        let grain = 0.75 + 0.25 * st_noise(d * 90.0);
        add += st_sat(u.sky.rgb, 0.4) * (0.22 * band * grain * smoothstep(0.0, 0.3, d.y) * night * u.night.x);
    }
    return vec4<f32>(add, 1.0);
}
