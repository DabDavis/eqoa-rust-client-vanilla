// The life in the water (`sealife.rs`): fish, plants and what creeps on the
// bottom, each shape one mesh drawn for all of its kind, moved here by its
// own few numbers. Drawn with the world's opaque things, so Improved Water
// bends and dims it from over the surface and `undersea.wgsl` from under it.

struct Sea {
    view_proj: mat4x4<f32>,
    // the eye's place, x and z modulo 512; w the time in seconds
    eye: vec4<f32>,
    // toward the sun; w the light that comes off the bottom
    sun_dir: vec4<f32>,
    sun: vec4<f32>,
    ambient: vec4<f32>,
    // the distance fog's colour (a 1 where there is any), and where it begins
    // and is whole
    fog_color: vec4<f32>,
    fog: vec4<f32>,
    // a swimmer the plants lean away from: its place less the eye, its reach
    swimmer: vec4<f32>,
    // where what is seen through is drawn over the water's haze: what a unit
    // of water takes (w 1), and its own light looking down and looking up
    takes: vec4<f32>,
    deep: vec4<f32>,
    shallow: vec4<f32>,
};
@group(0) @binding(0) var<uniform> sea: Sea;
@group(0) @binding(1) var skins: texture_2d_array<f32>;
@group(0) @binding(2) var skin: sampler;

struct In {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // x how far along it (a fish's nose 0 to its tail 1, a plant's root to its
    // top, which leg of a crab's); y how loose it hangs
    @location(3) part: vec2<f32>,
    // its place less the eye, its size
    @location(4) at: vec4<f32>,
    // the way it heads; w how tall it is stretched
    @location(5) ahead: vec4<f32>,
    @location(6) tint: vec4<f32>,
    // its stroke (radians), how hard it swims or sways, how it turns, and how
    // it moves: 0 a fish, 1 a plant, 2 on legs, 3 a jellyfish, 4 a ray
    @location(7) motion: vec4<f32>,
    // x which skin; y how much it shines of itself
    @location(8) look: vec4<f32>,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) rel: vec3<f32>,
    @location(3) tint: vec4<f32>,
    @location(4) @interpolate(flat) look: vec2<f32>,
    @location(5) part: vec2<f32>,
};

@vertex
fn vs_life(v: In) -> Out {
    var p = v.pos;
    var n = v.normal;
    let kind = i32(v.motion.w + 0.5);
    let stroke = v.motion.x;
    if (kind == 0) {
        // the wave runs down the body and grows to the tail; it bends into a turn
        let a = v.part.x;
        let much = v.motion.y * (0.05 + a * a);
        let bend = v.motion.z * (a - 0.35) * abs(a - 0.35);
        p.x += much * sin(stroke - a * 3.6) + bend;
        n.z += much * cos(stroke - a * 3.6) * 3.6 * n.x + 2.0 * abs(a - 0.35) * v.motion.z * n.x;
        // the fins at its sides beat
        p.y += v.part.y * sin(stroke * 0.7 + 1.0) * 0.5;
    } else if (kind == 3) {
        let pulse = sin(stroke);
        let skirt = v.part.x;
        let wide = 1.0 + (0.20 * pulse) * smoothstep(0.1, 1.0, skirt);
        p = vec3<f32>(p.x * wide, p.y * (1.0 - 0.12 * pulse), p.z * wide);
        let trail = v.part.y;
        p.x += sin(stroke * 0.5 - trail * 4.0 + v.look.z) * 0.16 * trail;
        p.z += cos(stroke * 0.43 - trail * 3.3 + v.look.z) * 0.16 * trail;
    } else if (kind == 4) {
        let wing = v.part.y;
        p.y += sin(stroke - wing * 1.3) * wing * sqrt(wing) * 0.34 * v.motion.y;
        p.x += v.motion.z * v.part.x * v.part.x * 0.3;
    } else if (kind == 2) {
        // a leg steps, lifted as it goes forward
        let leg = v.part.x * 6.2832;
        p.z += sin(stroke + leg) * 0.10 * v.part.y * v.motion.y;
        p.y += max(cos(stroke + leg), 0.0) * 0.09 * v.part.y * v.motion.y;
    }
    p.y *= v.ahead.w;
    let f = v.ahead.xyz;
    let r = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), f) + vec3<f32>(1e-6, 0.0, 0.0));
    let u = cross(f, r);
    var rel = v.at.xyz + (r * p.x + u * p.y + f * p.z) * v.at.w;
    if (kind == 1) {
        // (whole turns in 7200 s and 512 units, where these begin again)
        // the surge rocks all of them the one way and back, each plant's top
        // after its root and a little by itself
        let w = v.at.xz + sea.eye.xz;
        let h = v.part.x;
        let t = sea.eye.w;
        let tall = v.at.w * v.ahead.w;
        let surge = sin(t * 0.749619 + w.x * 0.061359 + w.y * 0.036816 - h * 1.1);
        let own = vec2<f32>(sin(t * 0.430224 + stroke - h * 2.3), cos(t * 0.509636 + stroke * 1.7 - h * 2.0));
        var lean = (vec2<f32>(0.86, 0.51) * surge * 0.62 + own * 0.40) * v.motion.y * h * h;
        // what hangs loose of it flutters
        lean += vec2<f32>(sin(t * 1.899791 + stroke + h * 17.0), cos(t * 1.599594 + h * 13.0)) * v.part.y * 0.05;
        // and it gives way to a swimmer
        let away = v.at.xz - sea.swimmer.xz;
        let over = rel.y - sea.swimmer.y;
        let near = 1.0 - smoothstep(0.2, 1.0, length(vec3<f32>(away.x, over * 0.5, away.y)) / max(sea.swimmer.w, 0.01));
        lean += away / max(length(away), 0.3) * near * 0.34 * min(h * 2.0, 1.0);
        let out_by = lean * tall;
        rel += vec3<f32>(out_by.x, -dot(out_by, out_by) / max(tall, 0.1) * 0.35, out_by.y);
    }
    var o: Out;
    o.clip = sea.view_proj * vec4<f32>(rel, 1.0);
    o.rel = rel;
    o.normal = r * n.x + u * n.y / max(v.ahead.w, 0.2) + f * n.z;
    o.uv = v.uv;
    o.tint = v.tint;
    o.look = v.look.xy;
    o.part = v.part;
    return o;
}

fn lit(o: Out, front: bool, skin_rgb: vec3<f32>, through: f32) -> vec3<f32> {
    var n = normalize(o.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let to_eye = normalize(-o.rel);
    // (both sides of a fin and a leaf are drawn: each lit as the side seen)
    if (dot(n, to_eye) < 0.0 && !front) {
        n = -n;
    }
    let sun = dot(n, sea.sun_dir.xyz);
    let day = sea.sun.rgb * (max(sun, 0.0) * 0.75 + max(sun * 0.5 + 0.5, 0.0) * 0.25 + through * max(-sun, 0.0) * 0.6);
    let round = sea.ambient.rgb * (0.78 + 0.30 * n.y) + sea.sun.rgb * sea.sun_dir.w * (0.5 - 0.5 * n.y);
    // the silver of a flank: a glint as it turns
    let half_way = normalize(to_eye + sea.sun_dir.xyz);
    let glint = pow(max(dot(n, half_way), 0.0), 24.0) * o.look.y;
    return skin_rgb * o.tint.rgb * (day + round) + sea.sun.rgb * glint;
}

fn fogged(rgb: vec3<f32>, clip_w: f32) -> vec3<f32> {
    let much = clamp((clip_w - sea.fog.x) / max(sea.fog.y - sea.fog.x, 0.001), 0.0, 1.0) * sea.fog_color.a;
    return mix(rgb, sea.fog_color.rgb, much);
}

@fragment
fn fs_life(o: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let s = textureSample(skins, skin, o.uv, i32(o.look.x + 0.5));
    // (thin right before the eye, so that no leaf fills the view)
    let hash = fract(52.9829189 * fract(dot(o.clip.xy, vec2<f32>(0.06711056, 0.00583715))));
    if (s.a < 0.42 || length(o.rel) < 0.7 + hash * 1.5) {
        discard;
    }
    return vec4<f32>(fogged(lit(o, front, s.rgb, 0.5), length(o.rel)), 1.0);
}

// A jellyfish: what is behind it shows, least at its rim.
@fragment
fn fs_clear(o: Out, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    // (its bell once: the near side of it)
    if (!front && o.part.y < 0.0001) {
        discard;
    }
    let s = textureSample(skins, skin, o.uv, i32(o.look.x + 0.5));
    let n = normalize(o.normal + vec3<f32>(0.0, 1e-6, 0.0));
    let rim = 1.0 - abs(dot(n, normalize(-o.rel)));
    // (gone before it is right at the eye: one drifts through the view and
    // never fills it)
    let a = clamp(s.a * (0.40 + 0.60 * rim * rim), 0.0, 1.0) * o.tint.a * smoothstep(1.2, 5.0, length(o.rel));
    // (it shines a little of itself, as is seen in the dark)
    let dark = 1.0 - clamp(dot(sea.sun.rgb + sea.ambient.rgb, vec3<f32>(0.5)), 0.0, 1.0);
    let rgb = lit(o, front, s.rgb, 1.0) + o.tint.rgb * o.look.y * (0.35 + 1.1 * dark);
    if (a < 0.01) {
        discard;
    }
    let far = length(o.rel);
    if (sea.takes.w > 0.5) {
        let clear = exp(-far * sea.takes.rgb);
        let up = smoothstep(-0.75, 0.9, o.rel.y / max(far, 1e-4));
        return vec4<f32>(rgb * clear + mix(sea.deep.rgb, sea.shallow.rgb, up * up) * (1.0 - clear), a);
    }
    return vec4<f32>(fogged(rgb, far), a);
}
