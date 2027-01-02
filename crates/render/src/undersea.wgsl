// Improved Water seen from under it (`undersea.rs`): over the world's solid
// half, before what blends, while the eye is in the water. Two draws over the
// whole frame, each from the opaque copy's depth (`water.rs`):
// - `fs_dim` multiplies what is there: dimmer and bluer the farther through
//   the water it is seen, with the sun's net of light on what stands in it;
// - `fs_haze` lays over it the light the water itself sends to the eye, the
//   shafts of sun, and where the eye looks up at the surface, the surface:
//   the sky through a round window overhead, a mirror of the deep past it.
// (Every rate is whole turns in 7200 s, and every place's in 512 units, where
// the two begin again.)
// Then `vs_speck`'s specks that drift in the water near the eye.

struct Under {
    // the frame's projection of points less the eye, and its inverse
    inverse_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    // xz the eye's place, modulo 512; y the surface's height less the eye's;
    // w the time in seconds
    eye: vec4<f32>,
    // xz the eye's place on the ripples' map, in maps; y 1 where there are
    // ripples on this surface
    touch: vec4<f32>,
    // toward the sun as its light goes in the water; w how much of it there is
    sun_dir: vec4<f32>,
    // the sun's colour
    sun: vec4<f32>,
    // the water's own light, looking down and looking up
    deep: vec4<f32>,
    shallow: vec4<f32>,
    // what a unit of water takes of red, green and blue; w how strong the
    // shafts are
    takes: vec4<f32>,
    // the sky's colour; w how strong the net on the bottom is
    sky: vec4<f32>,
    // the frame's size in pixels, and the copy's
    size: vec4<f32>,
    // x how rough the surface is, 0 to 1; y the water's depth under the eye's
    // place; z the specks' brightness
    sea: vec4<f32>,
    // two ways across the sun's light, for the shafts
    beam_x: vec4<f32>,
    beam_y: vec4<f32>,
};
@group(0) @binding(0) var<uniform> under: Under;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var depths: texture_2d<f32>;
@group(0) @binding(3) var linear_clamp: sampler;
@group(0) @binding(4) var touched: texture_2d<f32>;
@group(0) @binding(5) var grain: texture_2d_array<f32>;
@group(0) @binding(6) var wrap: sampler;

// What the projection's rounding has the eye off its place by: nothing far
// off, much at the near plane.
fn off_eye() -> vec3<f32> {
    return under.inverse_view_proj[2].xyz / under.inverse_view_proj[2].w;
}

struct Whole {
    @builtin(position) clip: vec4<f32>,
    // the way the pixel looks, its length the same share of its distance at
    // every depth (`ray_at`)
    @location(0) way: vec3<f32>,
};

@vertex
fn vs_whole(@builtin(vertex_index) i: u32) -> Whole {
    var o: Whole;
    o.clip = vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(i & 2u) * 2.0, 0.0, 1.0);
    o.way = (under.inverse_view_proj * vec4<f32>(o.clip.xy, 0.0, 1.0)).xyz - off_eye() * under.inverse_view_proj[3].w;
    return o;
}

fn depth_at(uv: vec2<f32>) -> f32 {
    let most = max(vec2<i32>(under.size.zw), vec2<i32>(1)) - 1;
    let b = vec4<u32>(round(textureLoad(depths, clamp(vec2<i32>(uv * under.size.zw), vec2<i32>(0), most), 0) * 255.0));
    return bitcast<f32>(b.x | (b.y << 8u) | (b.z << 16u) | (b.w << 24u));
}

fn point_at(uv: vec2<f32>, z: f32) -> vec3<f32> {
    let p = under.inverse_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
    return p.xyz / p.w;
}

fn scene_at(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(scene, linear_clamp, clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999)) * under.size.zw / vec2<f32>(textureDimensions(scene)), 0.0).rgb;
}

// What one pixel sees.
struct Ray {
    dir: vec3<f32>,
    // where it enters the water and where it leaves it or ends, units
    from_t: f32,
    to_t: f32,
    // it ends at the surface
    surface: bool,
    // 1 under the water, 0 over it: the line of the surface across the eye
    wet: f32,
};

fn ray_at(v: Whole) -> Ray {
    let uv = v.clip.xy / max(under.size.xy, vec2<f32>(1.0));
    let z = depth_at(uv);
    let nothing = !(z < 0.999999);
    // (the eye is where the points are measured from: how far along its way a
    // pixel's point is goes by its depth alone)
    let long = length(v.way);
    let near = under.inverse_view_proj[3].w;
    var r: Ray;
    r.dir = v.way / max(long, 1e-9);
    let far_t = select(long / (under.inverse_view_proj[2].w * z + near), 4000.0, nothing);
    // the surface laps a little, up and down, where it cuts the eye
    let start = v.way / near + off_eye();
    r.from_t = length(start);
    var above = start.y - under.eye.y;
    if (abs(above) < 0.04) {
        let q = start.xz + under.eye.xz;
        above -= 0.012 * sin(q.x * 8.995263 + under.eye.w * 2.099631) + 0.016 * sin(q.y * 6.994952 - q.x * 2.994330 - under.eye.w * 1.699951);
    }
    r.wet = 1.0 - smoothstep(-0.004, 0.004, above);
    let meets = under.eye.y / select(r.dir.y, 1e-5, abs(r.dir.y) < 1e-5);
    r.surface = under.eye.y > 0.0 && r.dir.y > 0.0 && meets < far_t;
    r.to_t = select(far_t, meets, r.surface);
    return r;
}

// The sun's net where its light reaches `p` (less the eye), `low` units under
// the surface: lines where two sheets of cells meet, drawn apart and softer
// the deeper they fall.
fn net(p: vec3<f32>, low: f32) -> f32 {
    let t = under.eye.w;
    let q = (p.xz + under.eye.xz) + under.sun_dir.xz / max(under.sun_dir.y, 0.35) * low;
    let bend = vec2<f32>(sin(q.y * 0.895845 + t * 0.899717), cos(q.x * 0.797670 - t * 0.800233)) * 0.22;
    let soft = clamp(low * 0.16, 0.0, 2.5);
    let a = textureSampleLevel(grain, wrap, (q + bend) * (1.0 / 32.0) + vec2<f32>(t * 0.0059722, t * 0.0043056), 0, soft).b;
    let b = textureSampleLevel(grain, wrap, (q.yx - bend) * (1.0 / 25.6) - vec2<f32>(t * 0.0051389, -t * 0.0056944), 0, soft).b;
    let c = min(a, b);
    return smoothstep(0.24, 0.72, c) * (0.6 + 1.6 * c);
}

// The shafts of sun seen along `dir`: beams side by side, which run to where
// the light comes from as rails do to where they meet. So they are told apart
// by the way round that point alone, and slide as the eye goes past them.
fn shafts(dir: vec3<f32>) -> f32 {
    let t = under.eye.w;
    let a = vec2<f32>(dot(dir, under.beam_x.xyz), dot(dir, under.beam_y.xyz));
    // (how far round it is, in turns, as `atan2` has it to a five thousandth)
    let size = abs(a);
    let q = min(size.x, size.y) / max(max(size.x, size.y), 1e-6);
    let q2 = q * q;
    var round = q * (0.15913 + q2 * (-0.05288 + q2 * (0.03063 + q2 * (-0.01545 + q2 * 0.00357))));
    round = select(round, 0.25 - round, size.y > size.x);
    round = select(round, 0.5 - round, a.x < 0.0);
    round = select(round, -round, a.y < 0.0);
    let past = (under.eye.x + under.eye.z) * (1.0 / 64.0);
    let wide = textureSampleLevel(grain, wrap, vec2<f32>(round, past + t * 0.0059722), 0, 2.0).b;
    let fine = textureSampleLevel(grain, wrap, vec2<f32>(round * 2.0 + 0.37, past * 2.0 - t * 0.0084722), 0, 1.5).b;
    let c = wide * fine * 2.6;
    // (right at that point all of them are one)
    return mix(0.35, min(c * c * c * 1.5, 2.2), smoothstep(0.03, 0.35, length(a)));
}

// How much of the shafts is seen along `dir`, `low` units under the surface:
// toward the sun only, none to the side of it or behind, and less the deeper,
// a third at 12 units and next to nothing at 40.
fn shaft_light(dir: vec3<f32>, low: f32) -> f32 {
    return smoothstep(0.25, 0.95, dot(dir, under.sun_dir.xyz)) * exp(-max(low, 0.0) * 0.09) * under.sun_dir.w;
}

@fragment
fn fs_dim(v: Whole) -> @location(0) vec4<f32> {
    let r = ray_at(v);
    let through = max(r.to_t - r.from_t, 0.0);
    var much = exp(-through * under.takes.rgb);
    // (the slopes of it asked of every pixel: a browser takes them no other way)
    let p = r.dir * r.to_t;
    let across = dpdx(p);
    let down = dpdy(p);
    if (!r.surface && r.to_t < 90.0) {
        let low = under.eye.y - p.y;
        // on what faces up most, and never on the underside of things
        let face = normalize(cross(down, across) + vec3<f32>(0.0, 1e-7, 0.0));
        let up = smoothstep(-0.2, 0.7, dot(face, under.sun_dir.xyz));
        let reach = under.sky.w * under.sun_dir.w * exp(-max(low, 0.0) * 0.032) * (1.0 - smoothstep(45.0, 90.0, r.to_t)) * smoothstep(0.0, 0.4, low);
        // deeper, less of the day's light, and the red of it first
        much *= exp(-max(low, 0.0) * under.takes.rgb * 0.24);
        much *= 1.0 - 0.18 * reach + 1.25 * reach * up * net(p, low);
    }
    return vec4<f32>(mix(vec3<f32>(1.0), much, r.wet) * 0.5, 1.0);
}

// The surface seen from under it, at `t` along `dir`.
fn surface_from_below(dir: vec3<f32>, t: f32) -> vec3<f32> {
    let hit = dir * t;
    let w = hit.xz + under.eye.xz;
    let time = under.eye.w;
    let rough = under.sea.x;
    // its slope: two sheets of ripples, a slow swell and what moves in it
    let calm = 1.0 / (1.0 + t * 0.05);
    let lod = clamp(log2(max(t, 1.0) * 0.14 / max(dir.y, 0.08)), 0.0, 6.0);
    let a = textureSampleLevel(grain, wrap, w * (1.0 / 12.8) + vec2<f32>(time * 0.0209722, time * 0.0090278), 1, lod).rg - 0.5;
    let b = textureSampleLevel(grain, wrap, w.yx * (1.0 / 32.0) + vec2<f32>(-time * 0.0080556, time * 0.0119444), 1, lod).rg - 0.5;
    var slope = (a * 0.55 + b.yx * 0.9) * (0.75 + 1.1 * rough);
    slope += vec2<f32>(cos(w.x * 0.196350 + w.y * 0.098175 + time * 0.899717), cos(w.y * 0.245437 - w.x * 0.122718 - time * 0.800233)) * (0.035 + 0.09 * rough);
    let m = under.touch.xz + hit.xz * (1.0 / 48.0);
    let edge = max(abs(hit.x), abs(hit.z));
    if (under.touch.y > 0.5 && edge < 23.0) {
        slope += textureSampleLevel(touched, wrap, m, 0.0).xy * 0.8 * (1.0 - smoothstep(18.0, 23.0, edge));
    }
    slope *= mix(1.0, calm, 0.5);
    let n = normalize(vec3<f32>(slope.x, -1.0, slope.y));
    let into = refract(dir, n, 1.333);
    let c = clamp(-dot(dir, n), 0.0, 1.0);
    // past the window the surface is a mirror of the water under it
    let back = reflect(dir, n);
    let low = max(under.sea.y, 1.0);
    let run = min(low / max(-back.y, 0.05), 60.0);
    var mirror = mix(under.deep.rgb, under.shallow.rgb, 0.35 + 0.35 * c);
    let seen = under.view_proj * vec4<f32>(hit + back * run, 1.0);
    if (seen.w > 0.01) {
        let uv = seen.xy / seen.w * vec2<f32>(0.5, -0.5) + 0.5;
        let inside = smoothstep(0.0, 0.1, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
        if (inside > 0.0) {
            let there = scene_at(uv) * exp(-(run * 0.8 + low * 0.45) * under.takes.rgb);
            mirror += there * inside * 0.7;
        }
    }
    // the sun on the ripples' backs
    let glance = pow(clamp(dot(back, -under.sun_dir.xyz) * 0.5 + 0.5, 0.0, 1.0), 6.0);
    mirror += under.sun.rgb * under.sun_dir.w * glance * (0.10 + 0.5 * max(-slope.x - slope.y, 0.0));
    if (dot(into, into) < 0.5) {
        return mirror;
    }
    // what leaves the water, by Fresnel (Schlick, from the dense side)
    let out_c = clamp(-dot(into, n), 0.0, 1.0);
    let f = 0.02 + 0.98 * pow(1.0 - out_c, 5.0);
    // (the surface takes a little of it, the red most)
    let clear = vec3<f32>(0.84, 0.99, 1.06);
    var sky = under.sky.rgb * (0.85 + 0.35 * into.y);
    let away = under.view_proj * vec4<f32>(hit + into * 260.0, 1.0);
    if (away.w > 0.01) {
        let uv = away.xy / away.w * vec2<f32>(0.5, -0.5) + 0.5;
        let inside = smoothstep(0.0, 0.16, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y)));
        // (past the frame's edge, its edge; and no fish in the sky: what is
        // there must stand over the water)
        let held = clamp(uv, vec2<f32>(0.001), vec2<f32>(0.999));
        let z = depth_at(held);
        if (z >= 0.999999 || point_at(held, z).y > under.eye.y) {
            sky = mix(sky, scene_at(held), 0.85 + 0.15 * inside);
        }
    }
    sky *= clear;
    let toward = dot(into, normalize(vec3<f32>(under.sun_dir.x * 1.5, under.sun_dir.y, under.sun_dir.z * 1.5)));
    sky += under.sun.rgb * under.sun_dir.w * (pow(max(toward, 0.0), 220.0) * 2.5 + pow(max(toward, 0.0), 14.0) * 0.28);
    return mix(sky, mirror, f);
}

@fragment
fn fs_haze(v: Whole) -> @location(0) vec4<f32> {
    let r = ray_at(v);
    if (r.wet <= 0.0) {
        return vec4<f32>(0.0);
    }
    let through = max(r.to_t - r.from_t, 0.0);
    let clear = exp(-through * under.takes.rgb);
    // the water's own light: from over the eye most, and less the deeper
    let up = smoothstep(-0.75, 0.9, r.dir.y);
    var glow = mix(under.deep.rgb, under.shallow.rgb, up * up);
    let toward = max(dot(r.dir, under.sun_dir.xyz), 0.0);
    glow += under.sun.rgb * under.shallow.rgb * under.sun_dir.w * (0.55 * pow(toward, 5.0));
    var light = glow * (1.0 - clear);
    // the shafts, over as much of the water as is looked through, fainter
    // down where less of them comes
    if (under.takes.w * under.sun_dir.w > 0.01) {
        let much = 1.0 - exp(-through * 0.055);
        let low = max(under.eye.y - r.dir.y * min(through, 14.0) * 0.6, 0.0);
        light += under.sun.rgb * mix(under.shallow.rgb, vec3<f32>(1.0), 0.45) * (shafts(r.dir) * much * shaft_light(r.dir, low) * 0.58 * under.takes.w);
    }
    var alpha = 0.0;
    if (r.surface) {
        light += surface_from_below(r.dir, r.to_t) * clear;
        alpha = 1.0;
    }
    // a bright hem where the surface cuts the eye
    light += under.shallow.rgb * 0.5 * r.wet * (1.0 - r.wet) * 4.0;
    return vec4<f32>(light * r.wet, alpha * r.wet);
}

// The surface as a sheet, far out every way round the eye: into the depth
// alone (`Undersea::lid`), and out of it again.
@vertex
fn vs_lid(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let at = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 6000.0 - 3000.0;
    return under.view_proj * vec4<f32>(at.x, under.eye.y, at.y, 1.0);
}

@fragment
fn fs_lid() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0);
}

@fragment
fn fs_unlid(@builtin(position) at: vec4<f32>) -> @builtin(frag_depth) f32 {
    return depth_at(at.xy / max(under.size.xy, vec2<f32>(1.0)));
}

// The specks: points that keep their places in the water, in a box round the
// eye that what leaves it on one side comes back into on the other.
struct Speck {
    @builtin(position) clip: vec4<f32>,
    @location(0) corner: vec2<f32>,
    @location(1) bright: f32,
    @location(2) rel: vec3<f32>,
};

fn chance(n: u32) -> vec4<f32> {
    var v = vec4<u32>(n, n ^ 0x9E3779B9u, n * 3u + 1u, n * 7u + 5u) * 1664525u + 1013904223u;
    v += v.yzwx * v.wxyz;
    v ^= v >> vec4<u32>(16u);
    v += v.yzwx * v.wxyz;
    return vec4<f32>(v & vec4<u32>(0xFFFFu)) / 65535.0;
}

@vertex
fn vs_speck(@builtin(vertex_index) i: u32, @builtin(instance_index) n: u32) -> Speck {
    let c = chance(n);
    let d = chance(n + 7919u);
    let box = vec3<f32>(16.0);
    let t = under.eye.w;
    // (512 is 32 boxes: whole where the eye's place wraps)
    let drift = vec3<f32>(sin(t * 0.210312 + c.w * 40.0), sin(t * 0.170170 + d.x * 40.0) * 0.7 - t * 0.0311111, cos(t * 0.190241 + d.y * 40.0)) * 0.5;
    let eye = vec3<f32>(under.eye.x, -under.eye.y, under.eye.z);
    let p = (fract((c.xyz * box + drift - eye) / box) - 0.5) * box;
    let far = length(p);
    let size = 0.008 + 0.016 * d.z * d.z;
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    var o: Speck;
    let at = under.view_proj * vec4<f32>(p, 1.0);
    // never less than a pixel and a half, and as much dimmer
    let unit = under.size.y * 0.9 * size / max(at.w, 0.01);
    let wide = max(unit, 1.5);
    o.clip = at + vec4<f32>(corner * wide * 2.0 / under.size.xy * at.w, 0.0, 0.0);
    o.corner = corner;
    o.rel = p;
    o.bright = (0.35 + 0.65 * d.w) * min(unit / wide, 1.0) * smoothstep(0.4, 1.6, far) * (1.0 - smoothstep(5.0, 8.0, far)) * step(p.y, under.eye.y - 0.1);
    if (o.bright <= 0.003) {
        o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    }
    return o;
}

@fragment
fn fs_speck(s: Speck) -> @location(0) vec4<f32> {
    let d = dot(s.corner, s.corner);
    let uv = s.clip.xy / max(under.size.xy, vec2<f32>(1.0));
    let soft = (1.0 - smoothstep(0.1, 1.0, d)) * s.bright * under.sea.z;
    if (soft < 0.004 || length(point_at(uv, depth_at(uv))) < length(s.rel)) {
        discard;
    }
    let dir = normalize(s.rel);
    let sunny = 0.55 + 1.6 * shafts(dir) * shaft_light(dir, under.eye.y - s.rel.y);
    return vec4<f32>((under.shallow.rgb * 0.8 + under.sun.rgb * 0.35) * soft * sunny, 0.0);
}
