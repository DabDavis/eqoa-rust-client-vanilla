// Improved Water's layer with the PS2's light (Dynamic Lighting off):
// appended to shader.wgsl and water.wgsl (`water.rs`). The light is
// vs_main's, per vertex; the water's own parts are per fragment.

struct WaterOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // vs_main's light
    @location(1) light: vec3<f32>,
    // the point less the eye, and the light without the baked sun
    @location(2) rel: vec3<f32>,
    @location(3) indirect: vec3<f32>,
    // x: 1 no fog, 0 all; y: the sun's visibility (colour.a × static.a)
    @location(4) misc: vec2<f32>,
};

// vs_main for an unskinned model (no water is found on a skinned one, nor on
// a flora plant).
@vertex
fn vs_water(v: VsIn) -> WaterOut {
    var o: WaterOut;
    let model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    let rel = v.m0.xyz * v.pos.x + v.m1.xyz * v.pos.y + v.m2.xyz * v.pos.z + (v.m3.xyz - frame.eye.xyz);
    o.clip = frame.view_proj * vec4<f32>(rel, 1.0);
    o.rel = rel;
    let s = layer.uv1.zw * frame.sun.w;
    let scroll = s - trunc(s);
    o.uv = vec2<f32>(
        v.uv.x * layer.uv0.x + v.uv.y * layer.uv0.z + layer.uv1.x + scroll.x,
        v.uv.x * layer.uv0.y + v.uv.y * layer.uv0.w + layer.uv1.y + scroll.y,
    );
    let n = normalize((model * vec4<f32>(v.normal, 0.0)).xyz);
    let seen = v.color.a * v.static_light.a;
    let sun = frame.sun.rgb * max(-dot(n, frame.sun_dir.xyz), 0.0) * seen;
    var point = vec3<f32>(0.0);
    if (frame.point.w > 0.0) {
        let l = (frame.point.xyz - frame.eye.xyz) - rel;
        let d = length(l);
        if (d > 0.0) {
            point = frame.point_color.rgb * (1.0 - min(d / frame.point.w, 1.0)) * max(dot(l, n) / d, 0.0);
        }
    }
    let ambient = frame.ambient.rgb + layer.emissive.rgb;
    o.indirect = v.color.rgb + ambient + v.static_light.rgb + point;
    o.light = clamp(v.color.rgb + ambient + sun + v.static_light.rgb + point, vec3<f32>(0.0), vec3<f32>(1.0));
    o.misc = vec2<f32>(clamp((frame.fog.y - o.clip.w) / (frame.fog.y - frame.fog.x), 0.0, 1.0), seen);
    return o;
}

@fragment
fn fs_water(i: WaterOut) -> @location(0) vec4<f32> {
    let dx = dpdx(i.rel);
    let dy = dpdy(i.rel);
    let ripples = water_ripples(i.uv, i.rel, dx.xz, dy.xz);
    let texel = water_texel(ripples.uv);
    let below = water_floor(i.clip.xy);
    let alpha = water_alpha(texel.a * layer.tint.a, i.rel, below);
    let face = cross(dx, dy);
    var light = i.light;
    var seen = clamp(i.misc.y, 0.0, 1.0);
    if (i.rel.y <= 0.02) {
        let join = water_join(i.rel, face);
        let daylight = water_daylight(seen);
        let sun = frame.sun.rgb * max(-dot(water_normal(face, vec2<f32>(0.0)), frame.sun_dir.xyz), 0.0) * daylight;
        light = mix(light, clamp(i.indirect + sun, vec3<f32>(0.0), vec3<f32>(1.0)), join);
        seen = mix(seen, daylight, join);
    }
    var rgb = tinted(texel.rgb) * light;
    rgb = water_colour(rgb, i.rel, face, ripples.slope, seen, below, i.misc.x);
    // Character Reflections: the reflection, glints and foam
    // over the water and what shows through it
    let lay = water_surface(rgb, alpha);
    rgb = lay.rgb;
    if (frame.fog_color.w > 0.5) {
        rgb = mix(fog_rgb(i.rel), rgb, storm_fog(i.misc.x, i.rel));
    }
    return vec4<f32>(rgb, lay.a);
}
