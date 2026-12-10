// The options' Brightness: the finished scene's colour levels through a
// table of 256 (curve.rs). Each texel is read where it lies and each channel's
// level (a byte, as the target stores it) looked up, so the result is the
// table's byte exactly on every GPU. Alpha is kept. The table's second row
// holds Saturation (its first texel, the percent as a byte): before the
// lookup each pixel is moved from its grey by it; at 100 it is left alone.

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var table: texture_2d<f32>;

// one triangle over the whole target
@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}

fn level(c: f32) -> f32 {
    let i = i32(round(clamp(c, 0.0, 1.0) * 255.0));
    return textureLoad(table, vec2<i32>(i, 0), 0).r;
}

// Saturation: the colour from its grey (Rec. 709's weights) times the
// percent over 100; at 100 the colour as it is, to the byte.
fn saturated(c: vec3<f32>) -> vec3<f32> {
    let s = round(textureLoad(table, vec2<i32>(0, 1), 0).r * 255.0);
    if (s == 100.0) {
        return c;
    }
    let grey = vec3<f32>(dot(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(0.2126, 0.7152, 0.0722)));
    return clamp(mix(grey, c, s / 100.0), vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let s = textureLoad(scene, vec2<i32>(p.xy), 0);
    let c = saturated(s.rgb);
    return vec4<f32>(level(c.r), level(c.g), level(c.b), s.a);
}
