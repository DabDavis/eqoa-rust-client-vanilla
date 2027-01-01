// Immediate-mode fans as the VU1 program VIRFan draws them (decomp/vu:
// VIRStrip's loop with the hub pinned): each vertex lit as VIRStrip lights it,
//
//   light = min(colour + ambient + sun · max(−N·S, 0)
//               + point · (1 − min(|L|/range, 1)) · max(L·N/|L|, 0), 1)
//
// with the vertex alpha the colour's own; fogged by view depth as the strip
// programs fog; textured by the material's one layer (MODULATE: texel ×
// light, texel alpha × vertex alpha) and blended as its GS state says.
//
// A fan is drawn as its front face, two triangles over its first four
// vertices: the effect volumes' fans are both faces of a quad (v0 v1 v2 v3
// v2 v1), and VIRFan's fixed winding parity culls exactly one of them.

struct Frame {
    // the frame's view-projection with the camera at the origin: corners
    // come relative to the eye
    view_proj: mat4x4<f32>,
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
    fog_color: vec4<f32>,  // w: on
    fog: vec4<f32>,        // near, far, the GS's K (levels: `effects_lod_k`), w: 1 a storm's
    point: vec4<f32>,      // the point light relative to the eye, range (0: none)
    point_color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;

// A storm's fog (`View::storm_fog`, fog.w 1): by the distance from the eye,
// per fragment. A storm fogs everything within a few tens of units (heavy
// whiteout 20, sand 40), so a ground triangle reaches from behind the camera
// to past the fog: per vertex, its corner behind the camera was clear (w < 0)
// and its far corner all fog, and the clamped values between them made the
// ground near the eye clear or fogged by which corners the view had behind
// it, so the storm came and went as the camera turned (the owner, 2026-11-16:
// "when players rotate camera the fog will not be seen so looks clear"). The
// distance from the eye, unlike the depth, is the same whichever way the
// camera faces. The game's own fog (fog.w 0) stays the strip programs' value.
fn storm_fog(per_vertex: f32, rel: vec3<f32>) -> f32 {
    // mixed with the game's per-vertex value by how much the fog is the
    // storm's (fog.w, 0 to 1), so a storm's faint edge is barely any
    // different from none (Heirloom petitions 4246 and 4247)
    let w = clamp(frame.fog.w, 0.0, 1.0);
    if (w <= 0.0) {
        return per_vertex;
    }
    let d = clamp((frame.fog.y - length(rel)) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
    return mix(per_vertex, d, w);
}

// How much of what is seen at `rel` is a storm's fog (shader.wgsl's).
fn storm_share(rel: vec3<f32>) -> f32 {
    return clamp(frame.fog.w, 0.0, 1.0) * clamp((length(rel) - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
}
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct Quad {
    @location(0) c0: vec3<f32>,
    @location(1) c1: vec3<f32>,
    @location(2) c2: vec3<f32>,
    @location(3) c3: vec3<f32>,
    @location(4) uv01: vec4<f32>,
    @location(5) uv23: vec4<f32>,
    @location(6) color: vec4<f32>,
    @location(7) normal: vec3<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) fog: f32,
    // the depth before the camera, the texel's level (1/Q: shader.wgsl's)
    @location(3) depth: f32,
    // the corner less the eye (storm_fog)
    @location(4) rel: vec3<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, q: Quad) -> VsOut {
    // the fan's triangles (0, 1, 2) and (0, 2, 3)
    var k = vi;
    if (vi == 3u) {
        k = 0u;
    } else if (vi == 4u) {
        k = 2u;
    } else if (vi == 5u) {
        k = 3u;
    }
    var p = q.c0;
    var uv = q.uv01.xy;
    if (k == 1u) {
        p = q.c1;
        uv = q.uv01.zw;
    } else if (k == 2u) {
        p = q.c2;
        uv = q.uv23.xy;
    } else if (k == 3u) {
        p = q.c3;
        uv = q.uv23.zw;
    }
    var o: VsOut;
    o.clip = frame.view_proj * vec4<f32>(p, 1.0);
    o.fog = clamp((frame.fog.y - o.clip.w) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
    o.depth = o.clip.w;
    o.rel = p;
    o.uv = uv;
    let n = q.normal;
    let sun = frame.sun.rgb * max(-dot(n, frame.sun_dir.xyz), 0.0);
    var point = vec3<f32>(0.0);
    if (frame.point.w > 0.0) {
        let l = frame.point.xyz - p;
        let d = length(l);
        if (d > 0.0) {
            point = frame.point_color.rgb * (1.0 - min(d / frame.point.w, 1.0)) * max(dot(l, n) / d, 0.0);
        }
    }
    o.color = vec4<f32>(clamp(q.color.rgb + frame.ambient.rgb + sun + point, vec3<f32>(0.0), vec3<f32>(1.0)), q.color.a);
    return o;
}

// The fan's colour and alpha at a pixel, as the GS takes them to its blend.
fn shade(i: VsOut) -> vec4<f32> {
    let t = textureSampleLevel(tex, samp, i.uv, log2(max(i.depth, 1e-6)) + frame.fog.z);
    var rgb = t.rgb * i.color.rgb;
    if (frame.fog_color.w > 0.5) {
        rgb = mix(frame.fog_color.rgb, rgb, storm_fog(i.fog, i.rel));
    }
    return vec4<f32>(rgb, t.a * i.color.a);
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    return shade(i);
}

// A fan added to what is behind it, or taken from it: a storm's fog only
// fades it (shader.wgsl's `fogged`).
@fragment
fn fs_added(i: VsOut) -> @location(0) vec4<f32> {
    let c = shade(i);
    return vec4<f32>(max(c.rgb - frame.fog_color.rgb * storm_share(i.rel), vec3<f32>(0.0)), c.a);
}

// The fans a PS2 frame keeps (`fog16.wgsl`): each adds its alpha a, a times
// its colour, a squared and one (itself); then, over those sums, a times its
// colour's distance from their mean squared (`fs_spread`), which
// `fog16.wgsl` makes into the fans it blends as the GS does.
struct Sums {
    @location(0) sums: vec4<f32>,
    @location(1) squares: vec4<f32>,
};

@fragment
fn fs_sums(i: VsOut) -> Sums {
    let c = shade(i);
    // a fan whose As is 0 changes nothing on a PS2: not counted
    if (c.a * 128.0 < 1.0) {
        discard;
    }
    var o: Sums;
    o.sums = vec4<f32>(c.rgb * c.a, c.a);
    o.squares = vec4<f32>(c.a * c.a, 1.0, 0.0, 0.0);
    return o;
}

// The sums `fs_sums` made: the mean colour each fan's spread is taken from
// (a sum of squares less the square of the sum would lose it to the float
// targets' eleven bits).
@group(2) @binding(0) var sums_made: texture_2d<f32>;

@fragment
fn fs_spread(i: VsOut) -> @location(0) vec4<f32> {
    let c = shade(i);
    if (c.a * 128.0 < 1.0) {
        discard;
    }
    let w = textureLoad(sums_made, vec2<i32>(i.clip.xy), 0);
    let off = c.rgb - w.rgb / max(w.a, 1e-6);
    return vec4<f32>(off * off * c.a, 0.0);
}
