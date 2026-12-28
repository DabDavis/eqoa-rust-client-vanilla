// Advanced Weather's light through Sun Shadows' maps (`sunshadow.wgsl`'s
// cascades), after tempest.wgsl: one bilinear comparison a place, in the
// cascade for its distance.
struct SunMaps {
    m: array<mat4x4<f32>, 4>,
    ends: vec4<f32>,
    texel: vec4<f32>,
    inv_depth: vec4<f32>,
    params: vec4<f32>,
};
@group(1) @binding(1) var sun_map: texture_depth_2d_array;
@group(1) @binding(2) var sun_cmp: sampler_comparison;
@group(1) @binding(3) var<uniform> maps: SunMaps;

fn sun_seen(rel: vec3<f32>, far: f32) -> f32 {
    let d = (u.view_proj * vec4<f32>(rel, 1.0)).w;
    if (maps.params.x <= 0.0 || u.sun_dir.w <= 0.0 || d >= maps.params.z) {
        return 1.0;
    }
    var c = 3;
    if (d < maps.ends.z) { c = 2; }
    if (d < maps.ends.y) { c = 1; }
    if (d < maps.ends.x) { c = 0; }
    let p = maps.m[c] * vec4<f32>(rel, 1.0);
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    let z = p.z - maps.texel[c] * 1.5 * maps.inv_depth[c];
    let v = textureSampleCompareLevel(sun_map, sun_cmp, uv, c, z);
    return mix(1.0, v, maps.params.x * (1.0 - smoothstep(maps.params.y, maps.params.z, d)));
}

fn lamp_seen(at: vec3<f32>, dir: vec3<f32>, far: f32, k: u32) -> f32 {
    return 1.0;
}

fn mirror(at: vec3<f32>, dir: vec3<f32>, start: f32) -> vec4<f32> {
    return mirror_on_frame(at, dir, start);
}
