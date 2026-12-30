// The options' Edge Smoothing and Glow (finish.rs): passes over the finished
// scene, before the name plates, the labels and the 2D layer. Every read is
// a `textureLoad` (no sampler, no filtering), so they run alike on WebGPU and
// WebGL2. Edge Smoothing is edge-directed anti-aliasing (FXAA's way, its
// quality form: an edge followed to its ends); Glow lets the scene's brightest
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

fn light(at: vec2<i32>) -> f32 {
    return luma(pixel(at));
}

// Edge Smoothing: a pixel beside an edge (its neighbours' brightness differs
// by enough) takes as much of the pixel over the edge as the edge would cover
// of it. How much: the edge is followed along its row or column both ways to
// where it steps to the next, and the nearer the step the more, up to half.
// Any other pixel is kept as it is, so the detail painted on a surface stays:
// a blend along every contrast (the first way, to 2026-12-29) smeared it, and
// read "blurry and washed out" (Live petition 8133).
@fragment
fn fs_fxaa(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let q = vec2<i32>(at.xy);
    let centre = textureLoad(source, q, 0);
    let m = luma(centre.rgb);
    let n = light(q + vec2<i32>(0, -1));
    let s = light(q + vec2<i32>(0, 1));
    let w = light(q + vec2<i32>(-1, 0));
    let e = light(q + vec2<i32>(1, 0));
    let high = max(m, max(max(n, s), max(w, e)));
    let range = high - min(m, min(min(n, s), min(w, e)));
    if (range < max(0.0625, high * 0.166)) {
        return centre;
    }
    let nw = light(q + vec2<i32>(-1, -1));
    let ne = light(q + vec2<i32>(1, -1));
    let sw = light(q + vec2<i32>(-1, 1));
    let se = light(q + vec2<i32>(1, 1));
    // the edge's way: along the row, or down the column
    let row = abs(nw + sw - 2.0 * w) + 2.0 * abs(n + s - 2.0 * m) + abs(ne + se - 2.0 * e);
    let column = abs(nw + ne - 2.0 * n) + 2.0 * abs(w + e - 2.0 * m) + abs(sw + se - 2.0 * s);
    let lies = row >= column;
    let along = select(vec2<i32>(0, 1), vec2<i32>(1, 0), lies);
    // the pixel over it: the neighbour across that differs the more
    let a = select(w, n, lies);
    let b = select(e, s, lies);
    let first = abs(a - m) >= abs(b - m);
    let across = select(vec2<i32>(1, 1) - along, along - vec2<i32>(1, 1), first);
    let mid = 0.5 * (m + select(b, a, first));
    let ends = 0.25 * max(abs(a - m), abs(b - m));
    // both ways to where the pair of rows no longer straddles it
    var back = 0.0;
    var on = 0.0;
    var off_back = 0.0;
    var off_on = 0.0;
    var at_back = false;
    var at_on = false;
    for (var i = 1; i <= 12; i++) {
        if (!at_back) {
            let p = q - along * i;
            off_back = 0.5 * (light(p) + light(p + across)) - mid;
            at_back = abs(off_back) >= ends;
            back = f32(i);
        }
        if (!at_on) {
            let p = q + along * i;
            off_on = 0.5 * (light(p) + light(p + across)) - mid;
            at_on = abs(off_on) >= ends;
            on = f32(i);
        }
        if (at_back && at_on) {
            break;
        }
    }
    // the step at the nearer end is on this pixel's side or the other's
    let end = select(off_on, off_back, back < on);
    let covered = select(0.0, 0.5 - min(back, on) / (back + on), (end < 0.0) != (m < mid));
    // and a pixel alone among its neighbours (a wire, a leaf's tip) goes some
    // way to them
    let around = (2.0 * (n + s + w + e) + nw + ne + sw + se) / 12.0;
    let k = smoothstep(0.0, 1.0, abs(around - m) / range);
    return vec4<f32>(mix(centre.rgb, pixel(q + across), max(covered, 0.5 * k * k)), centre.a);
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
