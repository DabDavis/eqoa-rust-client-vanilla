// Advanced Weather (tempest.rs): what a storm does to the world, from the
// frame's own depth. Three parts, each a pass or two:
//
//   fs_ground   over the opaque half, before the water and the blended
//               layers: rain-soaked ground, puddles with the drops' rings,
//               the lamps' and the sun's glints on them and the scene
//               mirrored in them; snow or sand lying on what faces up
//   fs_air      at a small size: the storm's fog marched through as a volume
//               (its banks blown by the wind, the sun's shafts cut by its
//               shadows, a glow round each lamp, the lightning's light) and
//               the clouds over it; fs_lay puts it over the frame
//   vs_spout    a waterspout over open water, on a strip that faces the eye
//   vs_drop     the rain, snow and sand in the air, no vertex buffer: each
//               drop's place from its number, kept in a box round the eye
//
// What stands under a roof is dry: `shelter` holds the height of the highest
// thing over each cell of ground round the player (`eqoa::shelter`).
//
// `sun_seen` and `mirror` come from the text put after this one
// (`tempest::source`): none, the shadow maps' (tempestmap.wgsl) or the
// rays' (tempestrt.wgsl).
//
// Positions are relative to the eye. World places are taken modulo 1,024
// (`u.eye`), and every noise repeats at that, so nothing loses its precision
// at Freeport's x of 25,300 and nothing jumps as the modulus turns over.

struct Tempest {
    inverse: mat4x4<f32>,    // clip -> relative to the eye
    view_proj: mat4x4<f32>,  // relative to the eye -> clip
    size: vec4<f32>,         // the frame's size, the small size
    eye: vec4<f32>,          // the eye, x and z modulo 1,024; w: seconds
    air_eye: vec4<f32>,      // the eye, x and z modulo 32,768; the view depth from the depth
    fog: vec4<f32>,          // the game's fog: near, far, 1 when on; w: the ground's height
    fog_color: vec4<f32>,    // w: how much of the storm's look
    weather: vec4<f32>,      // rain, snow, sand, whiteout
    ground: vec4<f32>,       // wet, puddles, snow lying, sand lying
    wind: vec4<f32>,         // the noise's drift (x, z); mist; the clouds' cover
    sun_dir: vec4<f32>,      // where the light goes; w: its shadows' strength
    sun: vec4<f32>,          // w: 1 Ultra
    ambient: vec4<f32>,      // w: the lamps in use
    clear: vec4<f32>,        // the sky's colour; w: a roof over the player
    shelter: vec4<f32>,      // the eye's place in the map in cells, a cell's size, cells a side
    middle: vec4<f32>,       // the map's middle less the eye (x, z); the sea's height; the rainbow
    past: vec4<f32>,         // x: how open the sky is past the map; y: the rings' texels a side
                             // z: how many of the lamps last (the rest a spell's, gone in a moment);
                             // w: how bright all of those together get on snow
    bolt_at: vec4<f32>,      // the lightning less the eye; w: its light now
    box: vec4<f32>,          // the drops' box; w: seconds a streak is long
    vel: array<vec4<f32>, 3>,    // rain's, snow's, sand's speed; w: how many of the most
    drift: array<vec4<f32>, 12>, // each kind's four paces: how far they have gone, in the box
    lamps: array<vec4<f32>, 32>, // a lamp's place less the eye and reach; its colour, and how open its sky
    bolt: array<vec4<f32>, 40>,  // the bolt's pieces on the frame, in pixels, one end to the other
    bolt_wide: array<vec4<f32>, 10>, // their widths, four a row; the first 0 or less: none
    spouts: array<vec4<f32>, 9>, // a waterspout's foot less the eye, how far down it is; its top's lean (x, z),
                                 // how much of it is seen, its age; its size
};
@group(0) @binding(0) var depth: texture_2d<f32>;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var<uniform> u: Tempest;
@group(0) @binding(3) var nearest: sampler;
@group(0) @binding(4) var smooth_s: sampler;
@group(0) @binding(5) var shelter: texture_2d<f32>;
@group(0) @binding(6) var air: texture_2d<f32>;
@group(0) @binding(7) var grain: texture_2d<f32>;
@group(0) @binding(8) var again: sampler;
@group(0) @binding(9) var ripples: texture_2d<f32>;
@group(0) @binding(10) var even: texture_2d<f32>;

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

// --- noise -----------------------------------------------------------------

fn stir(n: u32) -> u32 {
    var h = (n ^ (n >> 16u)) * 0x2C1B3C6Du;
    h = (h ^ (h >> 12u)) * 0x297A2D39u;
    return h ^ (h >> 15u);
}

fn rand4(n: u32) -> vec4<f32> {
    let a = stir(n * 2u + 1u);
    let b = stir(a ^ 0x8DA6B343u);
    return vec4<f32>(vec4<u32>(a & 0xFFFFu, a >> 16u, b & 0xFFFFu, b >> 16u)) / 65536.0;
}

// Value noise, `scale` cells a unit (a power of two), out of a texture of 256
// cells a side (`tempest::grain`), one read; the same again every 32,768 units
// from `u.air_eye`, and from a quarter of a cell a unit up every 1,024 too,
// from `u.eye`. In y the next seed's, out of the same read.
fn grains(p: vec2<f32>, scale: f32, seed: i32) -> vec2<f32> {
    let q = p * scale;
    let i = floor(q);
    let f = q - i;
    let e = f * f * (3.0 - 2.0 * f);
    return textureSampleLevel(grain, again, (i + e + f32(seed) * vec2<f32>(37.0, 91.0) + 0.5) / 256.0, 0.0).rg;
}

fn soft2(p: vec2<f32>, scale: f32, seed: i32) -> f32 {
    return grains(p, scale, seed).x;
}

// How much of a noise's cells, `scale` a unit, can be seen where a pixel is
// `wide` units of the ground: none once a pixel spans one. Without it each
// pixel far off took one of many cells by chance, and the drifts' and the
// pools' edges danced in dark patches with every step of the eye (Live
// petition 8269).
fn cells_seen(scale: f32, wide: f32) -> f32 {
    return 1.0 - smoothstep(0.3, 1.0, scale * wide);
}

// `soft2` less its middle, as much as can be seen of it.
fn seen2(p: vec2<f32>, scale: f32, seed: i32, wide: f32) -> f32 {
    let k = cells_seen(scale, wide);
    if (k <= 0.0) {
        return 0.0;
    }
    return (soft2(p, scale, seed) - 0.5) * k;
}

fn soft3(p: vec3<f32>, scale: f32, seed: i32) -> f32 {
    let y = p.y * scale;
    let k = floor(y);
    let f = y - k;
    let g = grains(p.xz, scale, seed + i32(k));
    return mix(g.x, g.y, f * f * (3.0 - 2.0 * f));
}

// Three numbers at random for a cell, in floats: a whole number's multiply is
// slow on many a GPU.
fn toss(c: vec2<f32>) -> vec3<f32> {
    var p = fract(c.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    p += dot(p, p.yxz + 33.33);
    return fract((p.xxy + p.yzz) * p.zyx);
}

fn dither(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// --- the frame's depth -----------------------------------------------------

fn depth_at(p: vec2<i32>) -> f32 {
    let q = clamp(p, vec2<i32>(0), vec2<i32>(u.size.xy) - 1);
    return textureSampleLevel(depth, nearest, (vec2<f32>(q) + 0.5) / u.size.xy, 0.0).r;
}

// The way through a pixel, and the place on it at depth `d`: `u.inverse` on
// the pixel and the depth, taken apart so that a pixel's neighbours are an
// addition off (its w is the depth's alone).
fn ray(at: vec2<f32>) -> vec3<f32> {
    let uv = at / u.size.xy;
    return u.inverse[0].xyz * (uv.x * 2.0 - 1.0) + u.inverse[1].xyz * (1.0 - uv.y * 2.0) + u.inverse[3].xyz;
}

fn place(way: vec3<f32>, d: f32) -> vec3<f32> {
    return (way + u.inverse[2].xyz * d) * before_camera(d);
}

// How far before the camera a depth is.
fn before_camera(d: f32) -> f32 {
    return 1.0 / (d * u.air_eye.y + u.air_eye.w);
}

fn view_depth(uv: vec2<f32>) -> f32 {
    return before_camera(textureSampleLevel(depth, nearest, uv, 0.0).r);
}

// A place's pixel (0 to 1) and its depth before the camera (0 behind it).
fn project(rel: vec3<f32>) -> vec3<f32> {
    return on_frame(u.view_proj * vec4<f32>(rel, 1.0));
}

fn on_frame(c: vec4<f32>) -> vec3<f32> {
    if (c.w <= 0.05) {
        return vec3<f32>(-1.0, -1.0, 0.0);
    }
    return vec3<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5, c.w);
}

// The surface's facing, from the nearer of each pair of neighbours; `at` the
// place, `way` through it, `d` its depth.
fn facing(p: vec2<i32>, at: vec3<f32>, way: vec3<f32>, d: f32) -> vec3<f32> {
    let l = depth_at(p - vec2<i32>(1, 0));
    let r = depth_at(p + vec2<i32>(1, 0));
    let t = depth_at(p - vec2<i32>(0, 1));
    let b = depth_at(p + vec2<i32>(0, 1));
    let across = u.inverse[0].xyz * (2.0 / u.size.x);
    let down = u.inverse[1].xyz * (-2.0 / u.size.y);
    // (over a plane the depth goes evenly, so the nearer in depth is the one
    // that is on it)
    let dx = select(place(way + across, r) - at, at - place(way - across, l), abs(l - d) < abs(r - d));
    let dy = select(place(way + down, b) - at, at - place(way - down, t), abs(t - d) < abs(b - d));
    let n = cross(dy, dx);
    let len = dot(n, n);
    if (!(len > 1e-16)) {
        return vec3<f32>(0.0, 1.0, 0.0);
    }
    let q = n * inverseSqrt(len);
    return select(q, -q, dot(q, at) > 0.0);
}

// The facing over a stride round the place, not the one triangle's: how far
// over or under the surface's own plane the frame has it `STRIDE` off each
// way. What goes by the slope went in steps from triangle to triangle: the
// pools stopped short at their edges, and a tree's foot was a grey skirt
// (Live petitions 8084, 8384).
const STRIDE: f32 = 3.0;

fn broadly(at: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let across = length(n.xy);
    let a = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(n.y, -n.x, 0.0) / max(across, 1e-3), across > 1e-3);
    let b = cross(n, a);
    let here = u.view_proj * vec4<f32>(at, 1.0);
    let by_a = u.view_proj * vec4<f32>(a * STRIDE, 0.0);
    let by_b = u.view_proj * vec4<f32>(b * STRIDE, 0.0);
    let flat_to = dot(at, n);
    let rise_a = over_plane(here + by_a, n, flat_to) - over_plane(here - by_a, n, flat_to);
    let rise_b = over_plane(here + by_b, n, flat_to) - over_plane(here - by_b, n, flat_to);
    return normalize(n - (a * rise_a + b * rise_b) / (2.0 * STRIDE));
}

// How far over a plane (`dot(p, n) == flat_to`) the frame's surface is at a
// place in clip space; 0 where it is another thing's, or off the frame.
fn over_plane(c: vec4<f32>, n: vec3<f32>, flat_to: f32) -> f32 {
    let q = on_frame(c);
    if (q.z <= 0.0 || any(q.xy <= vec2<f32>(0.0)) || any(q.xy >= vec2<f32>(1.0))) {
        return 0.0;
    }
    let p = vec2<i32>(q.xy * u.size.xy);
    let h = dot(place(ray(vec2<f32>(p) + 0.5), depth_at(p)), n) - flat_to;
    return h * (1.0 - smoothstep(0.4 * STRIDE, 0.9 * STRIDE, abs(h)));
}

// How much of the game's fog there is not, at `rel`: by the view's depth, a
// storm's by the distance, as the world's own is mixed (`storm_fog`,
// shader.wgsl).
fn fog_left(rel: vec3<f32>) -> f32 {
    if (u.fog.z < 0.5) {
        return 1.0;
    }
    return fog_left_at((u.view_proj * vec4<f32>(rel, 1.0)).w, length(rel));
}

fn fog_left_at(depth_to: f32, far: f32) -> f32 {
    if (u.fog.z < 0.5) {
        return 1.0;
    }
    let to = mix(depth_to, far, clamp(u.fog_color.w, 0.0, 1.0));
    return clamp((u.fog.y - to) / max(u.fog.y - u.fog.x, 0.01), 0.0, 1.0);
}

// --- shelter ---------------------------------------------------------------

// The heights over cell `c` (whole numbers) and the next along x, along z and
// along both. No whole division, the slowest thing a GPU does: it was more
// than half of the air's march.
fn cover_cells(c: vec2<f32>) -> vec4<f32> {
    let q = c - floor((c + 0.5) / u.shelter.w) * u.shelter.w;
    return textureLoad(shelter, vec2<i32>(q + 0.5), 0);
}

// Whether the sky's weather reaches `rel` (1) or something stands over it
// (0), and in y how far over the ground known there it is.
fn open_sky(rel: vec3<f32>) -> vec2<f32> {
    let from_middle = abs(rel.xz - u.middle.xy);
    let half = (u.shelter.w * 0.5 - 2.0) * u.shelter.z;
    if (max(from_middle.x, from_middle.y) > half) {
        // past the map: open, but for what lies under the sea
        // and a roofed city's floors
        return vec2<f32>(step(u.middle.z - 0.05, rel.y + u.eye.y) * u.past.x, 0.0);
    }
    let g = u.shelter.xy + rel.xz / u.shelter.z - 0.5;
    let i = floor(g);
    let f = g - i;
    let y = rel.y + u.eye.y;
    let h = cover_cells(i);
    let w = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
    let up = y - h;
    let none = vec4<f32>(0.0);
    // over the highest thing there, or a liquid's surface
    // (`eqoa::tempest::LIQUID`): nothing under it; or not known yet
    var open = select(smoothstep(vec4<f32>(-2.2), vec4<f32>(-1.2), up), step(h - 10000.05, vec4<f32>(y)), h > vec4<f32>(5000.0));
    open = select(open, vec4<f32>(1.0 - u.clear.w), h < vec4<f32>(-1e8));
    // (nothing found there, or far down: no head over it)
    let over = select(up, none, (up > vec4<f32>(60.0)) | (h > vec4<f32>(5000.0)));
    return vec2<f32>(dot(open, w), dot(over, w));
}

// The same for the air, where a step of the march needs no better: one cell,
// `aside` (in cells) from the place, so a cell's edge is spread by the
// march's own dither.
fn open_air(rel: vec3<f32>, aside: vec2<f32>) -> f32 {
    let from_middle = abs(rel.xz - u.middle.xy);
    if (max(from_middle.x, from_middle.y) > (u.shelter.w * 0.5 - 2.0) * u.shelter.z) {
        return u.past.x;
    }
    let h = cover_cells(floor(u.shelter.xy + rel.xz / u.shelter.z + aside)).x;
    let y = rel.y + u.eye.y;
    if (h < -1e8) {
        return 1.0 - u.clear.w;
    }
    return select(smoothstep(-2.2, -1.2, y - h), step(h - 10000.05, y), h > 5000.0);
}

// --- light -----------------------------------------------------------------

fn lamps_at(rel: vec3<f32>, n: vec3<f32>, snowy: f32) -> vec3<f32> {
    var lamps = vec3<f32>(0.0);
    var moments = vec3<f32>(0.0);
    for (var k = 0u; k < u32(u.ambient.w); k++) {
        let at = u.lamps[k * 2u];
        let v = at.xyz - rel;
        let d = length(v);
        if (d < at.w && d > 1e-3) {
            let l = u.lamps[k * 2u + 1u].rgb * (1.0 - d / at.w) * max(dot(v, n) / d, 0.0);
            if (f32(k) < u.past.z) {
                lamps += l;
            } else {
                moments += l;
            }
        }
    }
    // the lights of the moment on snow: a faint one all but whole, all of them
    // together never past `u.past.w` of full (`tempest::SPELL_ON_SNOW`)
    let most = max(moments.r, max(moments.g, moments.b));
    return lamps + moments * mix(1.0, u.past.w / (most + u.past.w), snowy);
}

fn sky_toward(dir: vec3<f32>) -> vec3<f32> {
    let low = select(u.clear.rgb, u.fog_color.rgb, u.fog.z > 0.5);
    let base = mix(low, mix(u.clear.rgb, u.fog_color.rgb, u.wind.w * 0.6), smoothstep(0.0, 0.5, dir.y));
    return base + vec3<f32>(0.6, 0.68, 0.85) * u.bolt_at.w * 0.6;
}

// --- the ground ------------------------------------------------------------

// The rings of the drops landing: a slope to lean the surface by, once a frame
// for this many cells a side (`tempest::RINGS` texels), which the ground reads
// over and over, at two sizes so that it does not show.
const RING_CELLS: f32 = 16.0;

fn rings(p: vec2<f32>, t: f32) -> vec2<f32> {
    let i = floor(p);
    var lean = vec2<f32>(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = i + vec2<f32>(f32(x), f32(y));
            let m = c - floor(c / RING_CELLS) * RING_CELLS + 21.0;
            let life = t * 1.3 + toss(m).x * 17.0;
            let turn = floor(life);
            let age = life - turn;
            let again = turn - floor(turn / 1024.0) * 1024.0;
            let d = p - (c + toss(m + again * vec2<f32>(3.0, 7.0) + 11.0).yz);
            let r = length(d);
            let wave = (r - age * 1.1) * 13.0;
            if (abs(wave) < 3.14159 && r > 1e-3) {
                lean += d / r * sin(wave) * (1.0 + cos(wave)) * 0.5 * (1.0 - age) * (1.0 - age);
            }
        }
    }
    return lean;
}

@fragment
fn fs_rings(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let lean = rings(pos.xy / u.past.y * RING_CELLS, u.eye.w);
    return vec4<f32>(clamp(lean / 1.5, vec2<f32>(-1.0), vec2<f32>(1.0)) * (127.0 / 255.0) + 128.0 / 255.0, 0.0, 1.0);
}

fn ringed(p: vec2<f32>) -> vec2<f32> {
    return (textureSampleLevel(ripples, again, p / RING_CELLS, 0.0).rg - 128.0 / 255.0) * (1.5 * 255.0 / 127.0);
}

// The scene along `dir` from `at`, found on the frame: rgb, a its share.
fn mirror_on_frame(at: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
    let steps = select(22, 40, u.sun.w > 0.5);
    let grow = select(1.24, 1.13, u.sun.w > 0.5);
    // (far off, a pixel is wider than the first of them were)
    var step = 0.22 + 0.012 * length(at);
    // (every pixel sets out alike: with a start of its own for each, the edge of
    // what a pool shows was ragged as a comb)
    var t = step * 0.8;
    var before = 0.0;
    // its way over the frame, a straight line in clip space
    let begun = u.view_proj * vec4<f32>(at, 1.0);
    let go = u.view_proj * vec4<f32>(dir, 0.0);
    for (var k = 0; k < steps; k++) {
        let q = on_frame(begun + go * t);
        if (q.z <= 0.0 || any(q.xy <= vec2<f32>(0.0)) || any(q.xy >= vec2<f32>(1.0))) {
            return vec4<f32>(0.0);
        }
        let behind = q.z - view_depth(q.xy);
        if (behind > 0.02 && behind < 0.35 + step * 1.4) {
            var a = before;
            var b = t;
            for (var j = 0; j < 5; j++) {
                let m = (a + b) * 0.5;
                let s = on_frame(begun + go * m);
                if (s.z - view_depth(s.xy) > 0.0) {
                    b = m;
                } else {
                    a = m;
                }
            }
            let hit = on_frame(begun + go * b);
            let edge = min(min(hit.x, 1.0 - hit.x), min(hit.y, 1.0 - hit.y));
            return vec4<f32>(textureSampleLevel(scene, smooth_s, hit.xy, 0.0).rgb, smoothstep(0.0, 0.08, edge));
        }
        before = t;
        step *= grow;
        t += step;
    }
    return vec4<f32>(0.0);
}

@fragment
fn fs_ground(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    // the opaque half of the frame; a body's alpha is 0 (`Tempest::mask`)
    let scene_there = textureLoad(scene, p, 0);
    let was = scene_there.rgb;
    let as_it_was = vec4<f32>(was, 1.0);
    let d = depth_at(p);
    if (d >= 1.0) {
        return as_it_was;
    }
    let z = before_camera(d);
    let way = ray(vec2<f32>(p) + 0.5);
    let at = place(way, d);
    let far = length(at);
    let clear_of_fog = fog_left_at(z, far);
    if (clear_of_fog <= 0.0 || far > 400.0) {
        return as_it_was;
    }
    // a body, or a thing of its own (`Tempest::mask`): it gets wet, and is no
    // ground for a pool or for snow to lie on
    let mover = scene_there.a < 0.5;
    var n = facing(p, at, way, d);
    if (n.y <= 0.0) {
        return as_it_was;
    }
    if (!mover) {
        n = broadly(at, n);
    }
    let up = smoothstep(0.35, 0.85, n.y);
    if (up <= 0.0) {
        return as_it_was;
    }
    let v = -at / far;
    // the ground a pixel covers, along the way looked
    let wide = z * length(u.inverse[0].xyz) * 2.0 / u.size.x / max(dot(n, v), 0.05);
    // the map's cells are as wide as a stride: their edges broken up, and a
    // wall's foot not bare for a cell's width
    let w = at.xz + u.eye.xz;
    let rag = (grains(w, 1.0, 61) - 0.5) * cells_seen(1.0, wide);
    let sky = open_sky(at + vec3<f32>(rag.x, 0.05, rag.y));
    let open = smoothstep(0.05, 0.6, sky.x) * (1.0 - smoothstep(300.0, 400.0, far));
    if (open <= 0.01) {
        return as_it_was;
    }
    // what stands over the ground there (a head, a branch) takes less
    let lying = 1.0 - 0.75 * smoothstep(0.7, 1.3, sky.y);
    var rgb = was;

    // the rain: the ground darkened, the hollows filled
    // (a body by the slope more softly: it is small triangles, and a sheen
    // that turned with each would show their edges)
    let wet = u.ground.x * open * select(up * lying, smoothstep(0.1, 0.75, n.y) * 0.45, mover);
    if (wet > 0.004) {
        let broad = 0.5 + seen2(at.xz + u.air_eye.xz, 0.125, 5, wide) * 0.6 + seen2(w, 0.5, 6, wide) * 0.28 + seen2(w, 2.0, 7, wide) * 0.12;
        let level = 1.0 - u.ground.y * 0.55;
        let pool = smoothstep(level, level + 0.07, broad) * smoothstep(0.93, 0.985, n.y) * open * lying * min(u.ground.x * 2.0, 1.0) * select(1.0, 0.0, mover);
        rgb = mix(rgb, rgb * rgb * 0.5 + rgb * 0.5, wet * 0.7 * clear_of_fog);
        rgb = mix(rgb, rgb * 0.72, pool * clear_of_fog);
        var lean = vec2<f32>(0.0);
        let near = 1.0 - smoothstep(14.0, 38.0, far);
        if (near > 0.0 && u.weather.x > 0.0 && !mover) {
            lean = ringed(w * 2.0);
            if (far < 22.0) {
                // the small ones, gone before they are a pixel's
                lean += ringed(w.yx * 4.0 + 5.5).yx * 0.6 * (1.0 - smoothstep(12.0, 22.0, far));
            }
            lean *= near * min(u.weather.x * 1.5, 1.0);
        }
        // the wind on the pools, and the ground's own grain off them
        lean += (grains(w + u.wind.xy * 2.0, 4.0, 31) - 0.5) * (0.03 + 0.1 * (1.0 - pool)) * cells_seen(4.0, wide);
        // (level ground shines as one, a steep thing by its own facing: with
        // the ground's the pines were as grey as under snow)
        let level_as = select(max(pool, 0.85 * smoothstep(0.8, 0.97, n.y)), 0.85, mover);
        let m = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), level_as) + vec3<f32>(lean.x, 0.0, lean.y) * mix(0.35, 0.17, pool));
        let c = clamp(dot(m, v), 0.0, 1.0);
        let k = (1.0 - c) * (1.0 - c);
        let share = mix(0.05, 0.13, pool) + 0.85 * k * mix(k, 1.0 - c, pool);
        var dir = reflect(-v, m);
        dir.y = abs(dir.y) + 0.005;
        dir = normalize(dir);
        var seen = sky_toward(dir);
        if (pool > 0.02 && share * pool > 0.02) {
            let r = mirror(at + n * (0.03 + far * 0.002), dir);
            seen = mix(seen, r.rgb, r.a);
        }
        // (a steep bank seen along its face is no mirror: it drew a white
        // ribbon where the ground falls into the sea)
        let edge_on = mix(smoothstep(0.02, 0.35, dot(n, v)), 1.0, smoothstep(0.86, 0.97, n.y));
        let shine = mix(share * 0.8 * wet, share, pool) * edge_on;
        rgb = mix(rgb, seen, shine * clear_of_fog);
        // the lamps' and the sun's glints
        var glint = vec3<f32>(0.0);
        let tight = mix(22.0, 260.0, pool);
        let strong = mix(0.22 * wet, 1.3, pool);
        let upon = dot(m, v);
        // (0.01 by the power `tight`)
        let least = exp2(-6.6438562 / tight);
        for (var j = 0u; j < u32(u.ambient.w); j++) {
            let lamp = u.lamps[j * 2u];
            let l = lamp.xyz - at;
            // a glint carries farther than the light falls on the ground
            // (`tempest::GLINT`)
            let reach = lamp.w * 1.8;
            let l2 = dot(l, l);
            if (l2 < reach * reach && l2 > 1e-6) {
                // how near the slope is to half way between the lamp and the
                // eye, by the angles alone; farther off it is nothing by
                // that power
                let near = inverseSqrt(l2);
                let turned = (dot(m, l) * near + upon) * inverseSqrt(max(2.0 + 2.0 * dot(l, v) * near, 1e-6));
                if (turned < least) {
                    continue;
                }
                let ld = l2 * near;
                let s = pow(turned, tight);
                if (s > 0.01) {
                    glint += u.lamps[j * 2u + 1u].rgb * s * strong * (1.0 - ld / reach) * lamp_seen(at + n * 0.05, l / ld, ld, j);
                }
            }
        }
        let h = normalize(v - u.sun_dir.xyz);
        let s = pow(max(dot(m, h), 0.0), tight * 2.0) * strong;
        if (s > 0.01) {
            glint += u.sun.rgb * s * 1.5 * sun_seen(at + n * 0.05, far);
        }
        rgb += (vec3<f32>(1.0) - rgb) * (1.0 - exp(-glint)) * clear_of_fog;
    }

    // snow and sand lying
    let lie = select(max(u.ground.z, u.ground.w), 0.0, mover);
    if (lie > 0.0) {
        let snowy = u.ground.z / (u.ground.z + u.ground.w);
        // sand gathers in drifts with bare ground between
        var ragged = 0.5;
        var drifts = 0.0;
        if (snowy < 1.0) {
            ragged += seen2(w, 0.25, 41, wide) * 0.45 + seen2(w, 1.0, 42, wide) * 0.35 + seen2(w, 4.0, 43, wide) * 0.2;
            drifts = smoothstep(1.02 - lie, 1.38 - lie, ragged + up * 0.35);
        }
        // Snow falls on all of it alike: a thin even cover that thickens, a
        // little more here than there and by wide soft swells alone. Cut out of
        // the noise as the sand is, a light or a moderate snow lay in hard
        // white blots. A light one hides a little over half the ground, a
        // moderate one four fifths, a heavy one all of it
        // (`eqoa::tempest::Lying`)
        let even = pow(lie, 0.71);
        let broad = at.xz + u.air_eye.xz;
        var swell = 0.0;
        if (snowy > 0.0 && even < 1.0) {
            swell = (seen2(broad, 0.125, 45, wide) * 0.6 + seen2(w, 0.5, 46, wide) * 0.4) * (1.0 - even);
        }
        let cover = clamp(even + swell * 2.0 * even, 0.0, 1.0);
        ragged = mix(ragged, 0.5 + swell, snowy);
        // snow country's ground is painted with a blue shade that the sun
        // makes white: with no sun it stood out between the drifts as violet
        // patches, so the snow lies there first
        let blue = clamp((was.b - max(was.r, was.g)) / max(was.b, 0.02) * 2.0, 0.0, 1.0);
        let deep = max(mix(drifts, cover, snowy), blue * snowy * smoothstep(0.0, 0.3, lie)) * up * open * lying;
        if (deep > 0.0) {
            // small drifts lean its light
            let e = 0.35;
            let hx = seen2(w + vec2<f32>(e, 0.0), 0.5, 44, wide) - seen2(w - vec2<f32>(e, 0.0), 0.5, 44, wide);
            let hz = seen2(w + vec2<f32>(0.0, e), 0.5, 44, wide) - seen2(w - vec2<f32>(0.0, e), 0.5, 44, wide);
            let m = normalize(n + vec3<f32>(-hx, 0.0, -hz) * 0.7);
            var light = u.ambient.rgb * 1.15 + lamps_at(at, m, snowy);
            let k = max(-dot(m, u.sun_dir.xyz), 0.0);
            if (k > 0.0) {
                light += u.sun.rgb * k * sun_seen(at + n * 0.05, far);
            }
            // past full it keeps half its hue: with each colour stopped by
            // itself a flame's light on snow was lime in its middle, and with
            // all of it kept the snow by day was pink
            light *= 1.3;
            light = 0.5 * (min(light, vec3<f32>(1.0)) + light / max(max(light.r, max(light.g, light.b)), 1.0));
            // a white field lights itself: never far under the air over it
            light = clamp(light, u.fog_color.rgb * 0.92 * u.fog.z, vec3<f32>(1.0));
            let snow = vec3<f32>(0.90, 0.94, 1.0);
            let sand = vec3<f32>(0.72, 0.57, 0.36);
            var laid = mix(sand, snow, snowy) * light * (0.9 + 0.1 * ragged);
            // a heavy snow is deep: wide drifts, one side of each the darker
            // under the clouds too, where no sun shows them
            let heaped = smoothstep(0.75, 1.0, lie) * snowy;
            if (heaped > 0.0) {
                let a = vec2<f32>(1.2, 0.8);
                let rise = seen2(broad + a, 0.125, 47, wide) - seen2(broad - a, 0.125, 47, wide);
                laid *= 1.0 + heaped * clamp(rise * 0.6, -0.14, 0.1);
            }
            // the odd crystal turned to the light
            if (snowy > 0.5 && far < 26.0) {
                let f = toss(floor(w * 24.0) - floor(w * 24.0 / 8192.0) * 8192.0).x;
                let turn = fract(f * 91.7 + dot(v, vec3<f32>(3.1, 5.3, 2.7)));
                laid += light * step(0.985, f) * smoothstep(0.8, 1.0, turn) * (1.0 - far / 26.0) * 0.6;
            }
            // what is left of the ground's own light and dark
            let own = dot(was, vec3<f32>(0.3, 0.59, 0.11));
            laid *= 0.86 + 0.28 * min(own * 1.6, 1.0);
            // into the fog as the ground went: thick, its colour is the scene's
            // (Improved Sky's goes by the way looked)
            let thick_fog = (1.0 - clear_of_fog) * (1.0 - clear_of_fog);
            let fogged = mix(mix(u.fog_color.rgb, was, thick_fog), laid, clear_of_fog);
            rgb = mix(rgb, fogged, deep * mix(0.62, 0.93, snowy));
        }
    }
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}

// --- the air ---------------------------------------------------------------

// How thick the storm is at `rel` (what of the light is lost in a unit).
// `long`: the march's step there. One longer than the banks' own cells (32
// units) takes them for even: a point of it in one bank or the next showed the
// march's dither as a weave, on the sea most.
fn thick(rel: vec3<f32>, fine: bool, long: f32) -> f32 {
    let w = vec3<f32>(rel.x + u.air_eye.x + u.wind.x, rel.y + u.eye.y, rel.z + u.air_eye.z + u.wind.y);
    let h = max(rel.y + u.eye.y - u.fog.w, 0.0);
    var bank = soft3(w, 0.03125, 100);
    if (fine) {
        bank = bank * 0.68 + soft3(w, 0.125, 130) * 0.32;
    }
    bank = mix(bank, 0.5, smoothstep(8.0, 32.0, long));
    var s = (u.weather.x * 0.0042 + u.weather.y * 0.0085) * (0.35 + 1.3 * bank);
    if (u.weather.z + u.weather.w > 0.0) {
        let wall = smoothstep(0.32, 0.78, bank);
        s += u.weather.z * (0.006 + 0.036 * wall) * exp(-h * 0.018);
        s += u.weather.w * (0.016 + 0.03 * wall);
    }
    // the mist low over the ground
    if (u.wind.z > 0.0 && h < 16.0) {
        s += u.wind.z * 0.03 * exp(-h * 0.42) * smoothstep(0.25, 0.8, bank);
    }
    return s;
}

fn phase(c: f32) -> f32 {
    let g = 0.62;
    return (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5) * 0.5 + 0.25;
}

// The sun's light in air of the colour `air`, looked at along `c` from it: as
// `phase` has it up to where the two are nearly full light, then ever less
// more. Straight at a low sun `phase` is near six times the light, over air
// already bright: a storm's whole sky was white, and with each step of the
// march so far past white, its dither showed as a weave on the sea.
fn sun_in_air(air: vec3<f32>, c: f32) -> vec3<f32> {
    let lit = u.sun.rgb * phase(c);
    let most = max(lit.r, max(lit.g, lit.b));
    let room = max(0.86 - max(air.r, max(air.g, air.b)), 0.12);
    let knee = room * 0.6;
    if (most <= knee) {
        return lit;
    }
    let rest = room - knee;
    return lit * ((knee + rest * (1.0 - exp((knee - most) / rest))) / most);
}

// The clouds along `dir`: their colour, and how much of the sky they hide.
fn clouds(dir: vec3<f32>) -> vec4<f32> {
    if (dir.y < 0.015 || u.wind.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    let t = 190.0 / (dir.y + 0.06);
    let w = u.air_eye.xz + dir.xz * t + u.wind.xy * 1.5;
    var c = soft2(w, 0.0078125, 200) * 0.5 + soft2(w + u.wind.xy, 0.015625, 201) * 0.27;
    c += soft2(w + u.wind.xy * 2.0, 0.03125, 202) * 0.15 + soft2(w + u.wind.xy * 3.0, 0.0625, 203) * 0.08;
    // thinner toward the light: the edges lit
    let l = normalize(vec2<f32>(-u.sun_dir.x, -u.sun_dir.z) + 1e-4) * 24.0;
    let c2 = soft2(w + l, 0.0078125, 200) * 0.6 + soft2(w + l + u.wind.xy, 0.015625, 201) * 0.4;
    let lit = clamp(0.5 + (c - c2) * 2.2, 0.0, 1.0);
    let cover = smoothstep(0.62 - u.wind.w * 0.5, 0.86 - u.wind.w * 0.42, c);
    let base = select(u.clear.rgb, u.fog_color.rgb, u.fog.z > 0.5);
    var rgb = base * mix(0.42, 1.12, lit) * (1.12 - 0.35 * c);
    let toward = max(-dot(dir, u.sun_dir.xyz), 0.0);
    rgb += u.sun.rgb * (0.25 * lit * toward + 0.5 * pow(toward, 12.0) * (1.0 - cover));
    if (u.bolt_at.w > 0.0) {
        let b = normalize(vec3<f32>(u.bolt_at.x, max(u.bolt_at.y, 0.0) + 160.0, u.bolt_at.z));
        rgb += vec3<f32>(0.72, 0.78, 1.0) * u.bolt_at.w * (0.18 + 1.3 * pow(max(dot(b, dir), 0.0), 9.0)) * (0.35 + c);
    }
    return vec4<f32>(rgb, cover * min(u.wind.w * 1.4, 1.0) * smoothstep(0.015, 0.12, dir.y));
}

fn air_at(pos: vec4<f32>) -> vec4<f32> {
    let at_full = pos.xy * u.size.xy / u.size.zw;
    let p = vec2<i32>(at_full);
    let d = depth_at(p);
    let is_sky = d >= 1.0;
    let there = place(ray(vec2<f32>(p) + 0.5), min(d, 0.9999));
    let dir = normalize(there);
    var whole = select(length(there), 700.0, is_sky);
    // over the sea the air ends at its surface, which the depth does not hold:
    // by the bed's the haze had an edge where the bed falls away
    let over_sea = u.eye.y - u.middle.z;
    if (u.middle.z > -1e8 && over_sea > 0.0 && dir.y < -0.0001) {
        // (where the map knows that place, only if there is water there: a
        // valley lower than a pond is not under it; water is marked as in
        // `open_sky`)
        let on = over_sea / -dir.y;
        let from_middle = abs(dir.xz * on - u.middle.xy);
        let known = max(from_middle.x, from_middle.y) < (u.shelter.w * 0.5 - 2.0) * u.shelter.z;
        if (!known || cover_cells(floor(u.shelter.xy + dir.xz * on / u.shelter.z)).x > 5000.0) {
            whole = min(whole, on);
        }
    }
    let reach = min(whole, 230.0);
    let steps = select(8, 10, u.sun.w > 0.5);
    let start = dither(pos.xy);
    let aside = vec2<f32>(start, dither(pos.yx + 5.0)) - 0.5;
    var left = 1.0;
    var sum = vec3<f32>(0.0);
    let air_rgb = u.fog_color.rgb;
    let toward = -dot(dir, u.sun_dir.xyz);
    let sun_rgb = sun_in_air(air_rgb, toward);
    let sunny = dot(u.sun.rgb, vec3<f32>(1.0)) > 0.03;
    var before = 0.0;
    var seen = 1.0;
    var mean = 0.0;
    let ask = select(0.02, 0.008, u.sun.w > 0.5);
    var owed = ask;
    for (var k = 0; k < steps; k++) {
        let f = (f32(k) + 1.0) / f32(steps);
        let end = reach * f * (0.22 + 0.78 * f);
        let t = mix(before, end, start);
        let rel = dir * t;
        var s = thick(rel, t < 55.0, end - before);
        if (t < 66.0) {
            // a room keeps the storm out
            s *= mix(0.06, 1.0, open_air(rel, aside));
        }
        mean += s * (end - before);
        let kept = exp(-s * (end - before));
        // its shadow asked for only where this much of the storm would show it
        owed += left * (1.0 - kept);
        if (sunny && owed > ask) {
            seen = sun_seen(rel, t);
            owed = 0.0;
        }
        sum += (air_rgb + sun_rgb * seen) * left * (1.0 - kept);
        left *= kept;
        before = end;
        if (left < 0.015) {
            break;
        }
    }
    mean = mean / max(before, 1.0);
    // past the march, as thick as it was on the whole
    if (whole > before + 0.01) {
        let kept = exp(-mean * (whole - before) * 0.7);
        sum += (air_rgb + sun_rgb * 0.6) * left * (1.0 - kept);
        left *= kept;
    }
    // each lamp's glow in the wet air: the light met along the ray in
    // closed form, so no step of the march shows
    for (var j = 0u; j < u32(u.ambient.w); j++) {
        let lamp = u.lamps[j * 2u];
        let b = dot(lamp.xyz, dir);
        let h2 = max(dot(lamp.xyz, lamp.xyz) - b * b, 0.0);
        let r = lamp.w * 0.9;
        if (h2 >= r * r) {
            continue;
        }
        let e = sqrt(h2 + 0.22);
        let along = (atan((min(whole, b + r) - b) / e) - atan(-min(b, r) / e)) / e;
        let edge = 1.0 - sqrt(h2) / r;
        // none in a room the storm is kept out of
        let open = u.lamps[j * 2u + 1u].w;
        if (open <= 0.0) {
            continue;
        }
        let s = (max(thick(lamp.xyz, false, 0.0), 0.0015) + (u.weather.x + u.weather.y) * 0.012) * open;
        let glow = max(along, 0.0) * s * edge * edge * 11.0 * exp(-mean * max(b, 0.0));
        sum += u.lamps[j * 2u + 1u].rgb * glow;
    }
    if (u.bolt_at.w > 0.0) {
        let b = normalize(u.bolt_at.xyz);
        let lobe = 0.16 + 0.85 * pow(max(dot(b, dir), 0.0), 6.0);
        sum += vec3<f32>(0.66, 0.74, 1.0) * u.bolt_at.w * lobe * (1.0 - left);
    }
    if (is_sky) {
        let c = clouds(dir);
        // the clouds stand behind the storm's nearer air only
        let through = mix(left, 1.0, 0.45 * smoothstep(0.0, 0.5, dir.y));
        // and none show through what hides the sky itself
        let a = c.a * (1.0 - clamp(u.weather.y * 0.85 + u.weather.z + u.weather.w * 2.0, 0.0, 1.0));
        sum += c.rgb * a * through;
        left *= 1.0 - a;
    }
    return vec4<f32>(sum, left);
}

// The air alone, where a device draws into no half floats (WebGL2).
@fragment
fn fs_air(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return air_at(pos);
}

// One over how far before the camera the small size's pixel `p` looks: over a
// plane it goes evenly from pixel to pixel.
fn nearness(p: vec2<f32>) -> f32 {
    let at = clamp(p, vec2<f32>(0.0), u.size.zw - 1.0);
    let d = textureSampleLevel(depth, nearest, (at + 0.5) / u.size.zw, 0.0).r;
    return min(d, 0.9999) * u.air_eye.y + u.air_eye.w;
}

// How far the two pixels `way` from `p` are from even with it.
fn off(p: vec2<f32>, way: vec2<f32>, c: f32) -> f32 {
    return abs(nearness(p + way) + nearness(p - way) - 2.0 * c);
}

struct Air {
    @location(0) air: vec4<f32>,
    // `nearness`, and 1 where the pixels round it are not one even surface
    @location(1) even: vec2<f32>,
};

@fragment
fn fs_air_even(@builtin(position) pos: vec4<f32>) -> Air {
    let p = floor(pos.xy);
    let c = nearness(p);
    var bend = 0.0;
    bend = max(bend, off(p, vec2<f32>(1.0, 0.0), c));
    bend = max(bend, off(p, vec2<f32>(0.0, 1.0), c));
    bend = max(bend, off(p, vec2<f32>(1.0, 1.0), c));
    bend = max(bend, off(p, vec2<f32>(1.0, -1.0), c));
    return Air(air_at(pos), vec2<f32>(c, select(0.0, 1.0, bend > c * 0.04)));
}

// How bright the bolt makes the pixel at `at`.
fn bolt_light(at: vec2<f32>) -> f32 {
    var most = 0.0;
    for (var k = 0; k < 40; k++) {
        let wide = u.bolt_wide[k >> 2u][k & 3];
        if (wide <= 0.0) {
            break;
        }
        let e = u.bolt[k];
        let pa = at - e.xy;
        let ba = e.zw - e.xy;
        let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-4), 0.0, 1.0);
        let r = length(pa - ba * h) / u.size.y * 1080.0;
        most = max(most, max(1.0 - smoothstep(wide * 0.6, wide * 1.6, r), exp(-r / (wide * 7.0)) * 0.42));
    }
    return most;
}

// The air over the frame: from nine of the small size's pixels, near in place
// and in depth, as the march's start is spread over just such a square (four
// leave a weave on what stands in the haze).
fn air_near(pos: vec4<f32>, mine: f32) -> vec4<f32> {
    let g = pos.xy * u.size.zw / u.size.xy - 0.5;
    let i = round(g);
    let most = u.size.zw - 1.0;
    let one = 1.0 / u.size.zw;
    let strict = 30.0 / max(mine, 0.1);
    let from_x = vec3<f32>(-1.0, 0.0, 1.0) + i.x - g.x;
    let from_y = vec3<f32>(-1.0, 0.0, 1.0) + i.y - g.y;
    let share_x = exp(from_x * from_x * -0.55);
    let share_y = exp(from_y * from_y * -0.55);
    var sum = vec4<f32>(0.0);
    var weight = 0.0;
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let at = clamp(i + vec2<f32>(f32(x - 1), f32(y - 1)), vec2<f32>(0.0), most);
            let far = before_camera(min(textureSampleLevel(depth, nearest, (at + 0.5) * one, 0.0).r, 0.9999));
            // hardly any of one that is not as far off as this
            let apart = (far - mine) * strict;
            let w = share_x[x] * share_y[y] * (1.0 / (1.0 + apart * apart) + 1e-4);
            sum += textureLoad(air, vec2<i32>(at), 0) * w;
            weight += w;
        }
    }
    return sum / weight;
}

@fragment
fn fs_lay(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let d = depth_at(vec2<i32>(pos.xy));
    let mine = before_camera(min(d, 0.9999));
    return laid(pos, d, mine, air_near(pos, mine));
}

// The same where most of a frame is even surfaces and sky (`fs_air_even`):
// there the nine are as far off as the pixel, and four reads between them
// give their sum.
@fragment
fn fs_lay_even(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let d = depth_at(vec2<i32>(pos.xy));
    let mine = before_camera(min(d, 0.9999));
    let g = pos.xy * u.size.zw / u.size.xy;
    let one = 1.0 / u.size.zw;
    let here = textureSampleLevel(even, smooth_s, g * one, 0.0).xy;
    // (and the pixel on that surface: no pole or leaf before it)
    if (here.y > 0.0 || abs(here.x * mine - 1.0) > 0.04) {
        return laid(pos, d, mine, air_near(pos, mine));
    }
    let i = floor(g) + 0.5;
    let f = g - i;
    let before = exp((f + 1.0) * (f + 1.0) * -0.55);
    let at = exp(f * f * -0.55);
    let after = exp((f - 1.0) * (f - 1.0) * -0.55);
    let two = before + at;
    let a = (i - before / two) * one;
    let b = (i + 1.0) * one;
    let sum = (textureSampleLevel(air, smooth_s, a, 0.0) * two.x + textureSampleLevel(air, smooth_s, vec2<f32>(b.x, a.y), 0.0) * after.x) * two.y
        + (textureSampleLevel(air, smooth_s, vec2<f32>(a.x, b.y), 0.0) * two.x + textureSampleLevel(air, smooth_s, b, 0.0) * after.x) * after.y;
    return laid(pos, d, mine, sum / ((two.x + after.x) * (two.y + after.y)));
}

// `air` with what stands in it: the bolt and the rainbow.
fn laid(pos: vec4<f32>, d: f32, mine: f32, there: vec4<f32>) -> vec4<f32> {
    var a = there;
    if (u.bolt_at.w > 0.0) {
        let far = length(u.bolt_at.xyz);
        if (d >= 1.0 || mine > far) {
            a = vec4<f32>(a.rgb + vec3<f32>(0.86, 0.9, 1.0) * bolt_light(pos.xy) * min(u.bolt_at.w * 1.8, 1.0) * (0.35 + 0.65 * a.a), a.a);
        }
    }
    // the rainbow, opposite the sun while the rain thins
    if (u.middle.w > 0.0) {
        let dir = normalize(ray(pos.xy) + u.inverse[2].xyz);
        let c = acos(clamp(dot(dir, u.sun_dir.xyz), -1.0, 1.0)) * 57.29578;
        let t = (c - 40.2) / 2.4;
        if (t > -0.2 && t < 1.2) {
            let band = clamp(vec3<f32>(1.0) - abs(vec3<f32>(t) - vec3<f32>(0.85, 0.5, 0.15)) * vec3<f32>(2.7), vec3<f32>(0.0), vec3<f32>(1.0));
            let far = select(smoothstep(40.0, 260.0, mine), 1.0, d >= 1.0);
            a = vec4<f32>(a.rgb + band * u.middle.w * 0.2 * far, a.a);
        }
    }
    let grain = (dither(pos.xy + 17.0) - 0.5) / 255.0;
    // full light comes up to white softly
    let top = max(a.r, max(a.g, a.b));
    let soft = a.rgb * select(1.0, (0.9 + 0.1 * (1.0 - exp(-(top - 0.9) * 10.0))) / max(top, 0.01), top > 0.9);
    return vec4<f32>(soft + grain, clamp(a.a + grain, 0.0, 1.0));
}

// --- the waterspouts -------------------------------------------------------

struct Spout {
    @builtin(position) clip: vec4<f32>,
    // how far aside of the funnel's middle, how far over the water, and how
    // far before the camera
    @location(0) at: vec3<f32>,
    @location(1) rel: vec3<f32>,
    @location(2) @interpolate(flat) which: u32,
};

// How high the clouds are that it hangs from (`eqoa::tempest`'s CLOUDS).
const SPOUT_HIGH: f32 = 170.0;

// How wide the funnel is at `k` of its height, to its middle.
fn spout_wide(k: f32, size: f32) -> f32 {
    let k2 = k * k;
    return size * (2.0 + 4.5 * k + 34.0 * k2 * k2 * k);
}

@vertex
fn vs_spout(@builtin(vertex_index) corner: u32, @builtin(instance_index) which: u32) -> Spout {
    let foot = u.spouts[which * 3u];
    let more = u.spouts[which * 3u + 1u];
    let size = u.spouts[which * 3u + 2u].x;
    // (its first piece lies before the foot, for the foam on the water)
    let k = max(f32(corner >> 1u) - 1.0, 0.0) / 23.0;
    let high = select(k * SPOUT_HIGH, -5.0, corner < 2u);
    // it leans with the wind, and sways the more the higher
    let sway = vec2<f32>(sin(k * 5.0 - more.w * 0.55), cos(k * 4.1 - more.w * 0.43)) * 5.0 * k * (1.0 - k * 0.5);
    let aside = more.xy * k * k + sway;
    let axis = foot.xyz + vec3<f32>(aside.x, high, aside.y);
    let flat = foot.xz * inverseSqrt(max(dot(foot.xz, foot.xz), 1e-4));
    // the spray round its foot is wider than it is
    let wide = max(spout_wide(k, size) * 1.7, 26.0 * size * (1.0 - smoothstep(0.0, 0.17, k)));
    let x = select(-wide, wide, (corner & 1u) == 1u);
    let rel = axis + vec3<f32>(-flat.y, 0.0, flat.x) * x;
    var o: Spout;
    o.clip = u.view_proj * vec4<f32>(rel, 1.0);
    o.at = vec3<f32>(x, high, o.clip.w);
    // it stands farther off than the last of the ground is drawn: `fs_spout`
    // asks what hides it
    o.clip.z = o.clip.w * 0.5;
    o.rel = rel;
    o.which = which;
    return o;
}

@fragment
fn fs_spout(i: Spout) -> @location(0) vec4<f32> {
    let foot = u.spouts[i.which * 3u];
    let more = u.spouts[i.which * 3u + 1u];
    let size = u.spouts[i.which * 3u + 2u].x;
    let age = more.w;
    let high = i.at.y;
    let k = max(high, 0.0) / SPOUT_HIGH;
    // hidden by what stands before it, softly where it meets it
    // (the water before its foot is under the foam)
    let d = depth_at(vec2<i32>(i.clip.xy));
    let there = select(before_camera(d), 1e6, d >= 1.0);
    let clear = clamp((there - i.at.z) / 2.0 + mix(12.0, 1.0, smoothstep(-1.0, 4.0, high)), 0.0, 1.0) * smoothstep(5.0, 16.0, i.at.z);
    if (clear <= 0.0) {
        return vec4<f32>(0.0);
    }
    // its tip comes down out of the clouds to a point
    let tip = SPOUT_HIGH * (1.0 - foot.w);
    let come = select(smoothstep(tip, tip + 34.0, high), 1.0, foot.w >= 1.0);
    let ragged = soft2(vec2<f32>(i.at.x * 0.35 - age * 3.0, high * 0.5 - age * 4.0), 0.25, 210) * 0.6
        + soft2(vec2<f32>(i.at.x * 0.9 + age * 5.0, high * 0.8 - age * 6.0), 0.5, 215) * 0.4 - 0.5;
    let wide = max(spout_wide(k, size) * come * (1.12 + 0.6 * ragged), 0.01);
    let q = i.at.x / wide;
    let inside = sqrt(max(1.0 - q * q, 0.0));
    // streaks winding up round it, as they turn past the side that is seen
    let turn = asin(clamp(q, -1.0, 1.0)) + age * 2.6;
    let bands = soft2(vec2<f32>(turn * 6.0 + high * 0.22, high * 0.16 - age * 1.8), 0.5, 211) * 0.65
        + soft2(vec2<f32>(turn * 14.0 + high * 0.5, high * 0.4 - age * 4.5), 0.5, 212) * 0.35;
    // a hollow thing: its sides are looked along, so they are the thicker
    let wall = inside * (0.75 + 0.55 * smoothstep(0.35, 0.9, abs(q)));
    var a = (1.0 - exp(-wall * (1.5 + 2.2 * bands))) * smoothstep(0.0, 0.62, inside) * step(0.001, come) * step(0.0, high) * (1.0 - smoothstep(0.7, 0.98, k));
    // the sea thrown up round its foot, once it is there
    let bent = soft2(vec2<f32>(i.at.x * 0.7 - age * 5.0, high - age * 4.0), 0.5, 216) * 3.0;
    let blown = soft2(vec2<f32>(i.at.x + age * 9.0 + bent, high * 1.3 - age * 6.0), 0.25, 213) * 0.4
        + soft2(vec2<f32>(i.at.x - age * 12.0 + bent, high * 1.6 - age * 9.0), 0.5, 214) * 0.3
        + soft2(vec2<f32>(i.at.x + age * 7.0 - bent, high * 1.7 - age * 13.0), 1.0, 217) * 0.18
        + soft2(vec2<f32>(i.at.x - age * 5.0 + bent, high * 1.7 - age * 15.0), 2.0, 218) * 0.12;
    let out = i.at.x / (11.0 * size);
    // up from the water, and a flat ring of foam round it
    let rise = select(high / (6.0 * size), high * high * 0.16, high < 0.0);
    let spray = clamp((1.5 * exp(-out * out - rise) - 0.1) * (0.25 + 1.5 * smoothstep(0.25, 0.75, blown)), 0.0, 0.9) * smoothstep(0.88, 1.0, foot.w);
    // lit as the air round it is
    let side = normalize(vec2<f32>(-foot.z, foot.x) + 1e-5);
    let sunward = dot(side, -u.sun_dir.xz) * q * 0.5 + 0.5;
    let base = select(u.clear.rgb, u.fog_color.rgb, u.fog.z > 0.5);
    let light = u.sun.rgb * (0.12 + 0.22 * sunward) + vec3<f32>(0.6, 0.68, 0.9) * u.bolt_at.w * 0.55;
    let body = base * (0.36 + 0.5 * bands) + light * (0.35 + bands);
    let foam = base * (0.95 + 0.4 * blown) + light;
    let all = a + spray * (1.0 - a);
    let rgb = mix(body, foam, spray / max(all, 1e-3));
    // and lost in the storm with the distance
    let far = length(i.rel);
    // (less than the ground is: a shape in the haze where the sea has gone)
    let left = mix(1.0, exp(-far * 0.0032), clamp(u.fog_color.w, 0.0, 1.0));
    return vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(all * clear * more.z * left, 0.0, 1.0));
}

// --- the drops -------------------------------------------------------------

struct Drop {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) kind: u32,
};

fn gone() -> Drop {
    var o: Drop;
    o.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    return o;
}

fn drop_light(rel: vec3<f32>) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < u32(u.ambient.w); k++) {
        let at = u.lamps[k * 2u];
        let d = length(at.xyz - rel);
        if (d < at.w) {
            let f = 1.0 - d / at.w;
            sum += u.lamps[k * 2u + 1u].rgb * f * f;
        }
    }
    return sum;
}

// `kind` in the instance's high bits (0 rain, 1 snow, 2 sand), its number in
// the low twenty.
// Paces (radians a second) that come round to where they were as the clock
// does (`tempest::CLOCK`, 5120 / 1.3 s; `rings` too, by its 1,024 turns).
fn whole_turns(pace: vec3<f32>) -> vec3<f32> {
    let one = 6.28318531 * 1.3 / 5120.0;
    return round(pace / one) * one;
}

@vertex
fn vs_drop(@builtin(vertex_index) corner: u32, @builtin(instance_index) which: u32) -> Drop {
    let kind = which >> 20u;
    let n = which & 0xFFFFFu;
    let r = rand4(n + kind * 77777u);
    let pace = n & 3u;
    let gone_by = u.drift[kind * 4u + pace].xyz;
    let size = u.box.xyz;
    var rel = (fract(r.xyz + gone_by) - 0.5) * size;
    var vel = u.vel[kind].xyz * (0.85 + 0.1 * f32(pace));
    let t = u.eye.w;
    if (kind == 1u) {
        // a flake wanders as it falls
        let pace_of = whole_turns(vec3<f32>(0.9 + r.w, 1.7, 0.7 + r.w));
        rel += vec3<f32>(sin(t * pace_of.x + r.x * 40.0), 0.35 * sin(t * pace_of.y + r.y * 40.0), cos(t * pace_of.z + r.z * 40.0)) * (0.25 + 0.5 * r.w);
    }
    let d = length(rel);
    let most = size.x * 0.5;
    var a = smoothstep(0.6, 3.0, d) * (1.0 - smoothstep(most * 0.75, most, d));
    if (a <= 0.0) {
        return gone();
    }
    if (open_sky(rel).x < 0.5) {
        return gone();
    }
    let v = -rel / max(d, 1e-3);
    // a pixel's width there, and never narrower than most of one
    let clip = u.view_proj * vec4<f32>(rel, 1.0);
    let row = vec3<f32>(u.view_proj[0].y, u.view_proj[1].y, u.view_proj[2].y);
    let pixel = clip.w / (length(row) * u.size.y * 0.5);
    let c = vec2<f32>(f32(corner & 1u), f32(corner >> 1u)) * 2.0 - 1.0;
    let light = u.ambient.rgb + u.sun.rgb * 0.45 + drop_light(rel) * 1.6 + vec3<f32>(0.7, 0.78, 1.0) * u.bolt_at.w;
    var o: Drop;
    o.uv = c;
    o.kind = kind;
    var place = rel;
    if (kind == 1u) {
        let half = (0.012 + 0.018 * r.w * r.w) * (1.0 + 0.4 * u.weather.w);
        let wide = max(half, pixel * 0.7);
        a *= min(half / wide, 1.0);
        let side = normalize(cross(v, vec3<f32>(0.0, 1.0, 0.0)) + 1e-5);
        let upward = cross(side, v);
        // a little drawn out along the wind
        place += (side * c.x + upward * c.y) * wide + vel * 0.004 * c.y;
        o.color = vec4<f32>(clamp(mix(u.fog_color.rgb, vec3<f32>(1.0), 0.5) * (0.35 + light), u.fog_color.rgb * 1.12, vec3<f32>(1.0)), a * 0.92);
    } else {
        let long = u.box.w * (0.45 + 0.4 * r.w) * select(1.0, 0.55, kind == 2u);
        let half = select(0.0042 + 0.0035 * r.w, 0.006, kind == 2u);
        let wide = max(half, pixel * 0.55);
        a *= min(half / wide * 1.15, 1.0);
        let along = vel * long * 0.5;
        let side = cross(v, normalize(vel));
        let s = side * inverseSqrt(max(dot(side, side), 1e-6));
        place += along * c.y + s * wide * c.x;
        if (kind == 2u) {
            o.color = vec4<f32>(min(vec3<f32>(0.86, 0.68, 0.44) * (0.3 + light), vec3<f32>(1.0)), a * 0.55);
        } else {
            // a drop shows the sky behind it bent: lightest against the dark
            let glow = max(0.0, -dot(v, -u.sun_dir.xyz));
            o.color = vec4<f32>(min(u.fog_color.rgb * 0.75 + light * 0.45 + u.sun.rgb * glow * 0.7, vec3<f32>(1.0)), a * 0.42);
        }
    }
    o.clip = u.view_proj * vec4<f32>(place, 1.0);
    return o;
}

@fragment
fn fs_drop(i: Drop) -> @location(0) vec4<f32> {
    if (i.kind == 1u) {
        let r = dot(i.uv, i.uv);
        return vec4<f32>(i.color.rgb, i.color.a * (1.0 - smoothstep(0.25, 1.0, r)));
    }
    let across = 1.0 - i.uv.x * i.uv.x;
    let along = 1.0 - i.uv.y * i.uv.y;
    return vec4<f32>(i.color.rgb, i.color.a * across * sqrt(max(along, 0.0)));
}
