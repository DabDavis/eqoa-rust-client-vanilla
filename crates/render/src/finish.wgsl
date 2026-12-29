// The options' Edge Smoothing and Glow (finish.rs): passes over the finished
// scene, before the name plates, the labels and the 2D layer. Every read is
// a `textureLoad` (no sampler, no filtering), so they run alike on WebGPU and
// WebGL2. Edge Smoothing is edge-directed anti-aliasing (FXAA's way, from the
// October 2026 visual enhancements); Glow lets the scene's brightest
// pixels spread a soft light round them, at a half and a quarter of the
// scene's size, added back round them (Halo) or over them too (Full) as the
// scene goes through the Brightness table.

struct Params {
    // x: how much of the glow is added; y: where a pixel's brightness
    // starts to glow; z: 1 Halo (round bright things only), 0 Full (over
    // them too), between them Full as snow comes to lie (`Finish::white`);
    // w: unused
    glow: vec4<f32>,
    // the champagne's: x its strength (0 to 1), y its clock in seconds,
    // z 1 to sway, 0 to keep still
    woozy: vec4<f32>,
};
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var half_glow: texture_2d<f32>;
@group(0) @binding(2) var quarter_glow: texture_2d<f32>;
@group(0) @binding(3) var table: texture_2d<f32>;
@group(0) @binding(4) var<uniform> p: Params;

// one triangle over the whole target
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn pixel(at: vec2<i32>) -> vec3<f32> {
    return textureLoad(source, clamp(at, vec2<i32>(0), vec2<i32>(textureDimensions(source)) - 1), 0).rgb;
}

// `source` between its pixels' centres (`at` in pixels, a centre at .0)
fn linear_pixel(at: vec2<f32>) -> vec3<f32> {
    let lo = vec2<i32>(floor(at));
    let f = fract(at);
    return mix(mix(pixel(lo), pixel(lo + vec2<i32>(1, 0)), f.x), mix(pixel(lo + vec2<i32>(0, 1)), pixel(lo + 1), f.x), f.y);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

// Edge Smoothing: a pixel on an edge (its corners' brightness differs by
// enough) blended along the edge's direction; any other kept as it is.
@fragment
fn fs_fxaa(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(at.xy);
    let centre = textureLoad(source, q, 0);
    let nw = luma(pixel(q + vec2<i32>(-1, -1)));
    let ne = luma(pixel(q + vec2<i32>(1, -1)));
    let sw = luma(pixel(q + vec2<i32>(-1, 1)));
    let se = luma(pixel(q + vec2<i32>(1, 1)));
    let m = luma(centre.rgb);
    let low = min(m, min(min(nw, ne), min(sw, se)));
    let high = max(m, max(max(nw, ne), max(sw, se)));
    if (high - low < max(0.0312, high * 0.125)) {
        return centre;
    }
    var dir = vec2<f32>(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    let reduce = max((nw + ne + sw + se) * (0.25 / 8.0), 1.0 / 128.0);
    dir = clamp(dir / (min(abs(dir.x), abs(dir.y)) + reduce), vec2<f32>(-8.0), vec2<f32>(8.0));
    let c = vec2<f32>(q);
    let a = 0.5 * (linear_pixel(c + dir * (-1.0 / 6.0)) + linear_pixel(c + dir * (1.0 / 6.0)));
    let b = a * 0.5 + 0.25 * (linear_pixel(c - dir * 0.5) + linear_pixel(c + dir * 0.5));
    let l = luma(b);
    return vec4<f32>(select(b, a, l < low || l > high), centre.a);
}

// The champagne's: each pixel read from a little off its place, the scene
// swaying round its middle in slow waves of unlike lengths, seen twice over a
// drifting way apart, and softer toward the edges. Within the picture always
// (`pixel` clamps), and drawn in a little so an edge never shows.
@fragment
fn fs_woozy(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(source));
    let k = p.woozy.x;
    let t = p.woozy.y;
    let moves = p.woozy.z;
    let uv = at.xy / size - 0.5;
    let turn = moves * k * 0.035 * sin(t * 0.9);
    let turned = vec2<f32>(uv.x * cos(turn) - uv.y * sin(turn), uv.x * sin(turn) + uv.y * cos(turn));
    let swim = moves * k * vec2<f32>(
        0.012 * sin(t * 1.3 + uv.y * 7.0) + 0.006 * sin(t * 2.1 + uv.y * 15.0),
        0.010 * sin(t * 1.1 + uv.x * 6.0) + 0.005 * cos(t * 1.7 + uv.x * 13.0));
    let q = (turned * (1.0 - 0.05 * k * moves) + swim + 0.5) * size - 0.5;
    let apart = k * size.y * vec2<f32>(0.010 + 0.006 * moves * sin(t * 0.8), 0.003 * moves * cos(t * 0.7));
    let far = k * dot(uv, uv) * 0.016 * size.y;
    var c = (linear_pixel(q - apart) + linear_pixel(q + apart)) * 0.34 + linear_pixel(q) * 0.32;
    let soft = (linear_pixel(q + vec2<f32>(far, far)) + linear_pixel(q + vec2<f32>(-far, far))
        + linear_pixel(q + vec2<f32>(far, -far)) + linear_pixel(q - vec2<f32>(far, far))) * 0.25;
    c = mix(c, soft, clamp(k * dot(uv, uv) * 2.4, 0.0, 0.8));
    // a glass's golden cast
    c = c * mix(vec3<f32>(1.0), vec3<f32>(1.06, 1.0, 0.88), k);
    return vec4<f32>(c, textureLoad(source, vec2<i32>(at.xy), 0).a);
}

// Glow's first pass, at half the scene's size: each 2x2 of the scene's
// pixels, each by how far its brightest channel is past the threshold (none
// below it, all of it at full), averaged.
@fragment
fn fs_extract(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(at.xy) * 2;
    let t = p.glow.y;
    var sum = vec3<f32>(0.0);
    for (var y = 0; y < 2; y++) {
        for (var x = 0; x < 2; x++) {
            let c = pixel(q + vec2<i32>(x, y));
            let peak = max(c.r, max(c.g, c.b));
            let k = clamp((peak - t) / max(1.0 - t, 1e-3), 0.0, 1.0);
            sum += c * (k * k);
        }
    }
    return vec4<f32>(sum * 0.25, 1.0);
}

// Each 2x2 of `source`, averaged: the quarter size from the half.
@fragment
fn fs_down(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(at.xy) * 2;
    let c = pixel(q) + pixel(q + vec2<i32>(1, 0)) + pixel(q + vec2<i32>(0, 1)) + pixel(q + vec2<i32>(1, 1));
    return vec4<f32>(c * 0.25, 1.0);
}

// A nine-tap Gaussian along `direction`.
fn blur(at: vec2<i32>, direction: vec2<i32>) -> vec4<f32> {
    var c = pixel(at) * 0.227027;
    c += (pixel(at - direction) + pixel(at + direction)) * 0.1945946;
    c += (pixel(at - direction * 2) + pixel(at + direction * 2)) * 0.1216216;
    c += (pixel(at - direction * 3) + pixel(at + direction * 3)) * 0.054054;
    c += (pixel(at - direction * 4) + pixel(at + direction * 4)) * 0.016216;
    return vec4<f32>(c, 1.0);
}

@fragment
fn fs_blur_h(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return blur(vec2<i32>(at.xy), vec2<i32>(1, 0));
}

@fragment
fn fs_blur_v(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return blur(vec2<i32>(at.xy), vec2<i32>(0, 1));
}

// The half-size glow at a scene pixel's centre `at`, between its own.
fn half_at(at: vec2<f32>) -> vec3<f32> {
    let g = at * 0.5 - 0.5;
    let lo = vec2<i32>(floor(g));
    let f = fract(g);
    let top = vec2<i32>(textureDimensions(half_glow)) - 1;
    let a = textureLoad(half_glow, clamp(lo, vec2<i32>(0), top), 0).rgb;
    let b = textureLoad(half_glow, clamp(lo + vec2<i32>(1, 0), vec2<i32>(0), top), 0).rgb;
    let c = textureLoad(half_glow, clamp(lo + vec2<i32>(0, 1), vec2<i32>(0), top), 0).rgb;
    let d = textureLoad(half_glow, clamp(lo + 1, vec2<i32>(0), top), 0).rgb;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// And the quarter-size glow's.
fn quarter_at(at: vec2<f32>) -> vec3<f32> {
    let g = at * 0.25 - 0.5;
    let lo = vec2<i32>(floor(g));
    let f = fract(g);
    let top = vec2<i32>(textureDimensions(quarter_glow)) - 1;
    let a = textureLoad(quarter_glow, clamp(lo, vec2<i32>(0), top), 0).rgb;
    let b = textureLoad(quarter_glow, clamp(lo + vec2<i32>(1, 0), vec2<i32>(0), top), 0).rgb;
    let c = textureLoad(quarter_glow, clamp(lo + vec2<i32>(0, 1), vec2<i32>(0), top), 0).rgb;
    let d = textureLoad(quarter_glow, clamp(lo + 1, vec2<i32>(0), top), 0).rgb;
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}

// The Brightness table's level of a channel (curve.wgsl's).
fn level(c: f32) -> f32 {
    let i = i32(round(clamp(c, 0.0, 1.0) * 255.0));
    return textureLoad(table, vec2<i32>(i, 0), 0).r;
}

// Saturation, as curve.wgsl's: the table's second row's first texel.
fn saturated(c: vec3<f32>) -> vec3<f32> {
    let s = round(textureLoad(table, vec2<i32>(0, 1), 0).r * 255.0);
    if (s == 100.0) {
        return c;
    }
    let grey = vec3<f32>(dot(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.2126, 0.7152, 0.0722)));
    return clamp(mix(grey, c, s / 100.0), vec3<f32>(0.0), vec3<f32>(1.0));
}

// The scene with its glow added, through the Brightness table. Halo: a pixel
// takes the glow times what its brightest channel lacks of full, the dark
// round a bright thing all of it, the bright thing itself next to none, so it
// keeps its own detail (the moon's craters, a bulb's colour) instead of being
// washed to white. Full: every pixel all of it; with snow lying it goes over to
// Halo, for a white field is bright all over: it glowed by itself, and a spell
// on it took the screen to white (Live petition 8131).
@fragment
fn fs_composite(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let s = textureLoad(source, vec2<i32>(at.xy), 0);
    let peak = max(s.r, max(s.g, s.b));
    let keep = mix(1.0, 1.0 - clamp(peak, 0.0, 1.0), p.glow.z);
    let g = (half_at(at.xy) + quarter_at(at.xy)) * p.glow.x * keep;
    let c = saturated(s.rgb + g);
    return vec4<f32>(level(c.r), level(c.g), level(c.b), s.a);
}
