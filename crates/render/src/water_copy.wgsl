// Improved Water's opaque copy (`water.rs`): between the opaque layers and
// the blended ones, the frame's colour and depth as they stand, into the
// copy at its size (the frame's, or a half or a quarter of it each way past
// about 2560 by 1600: a larger Render Scale or display). The depth's 32 bits
// go into the four bytes of an RGBA8 texel, which every backend can draw and
// read back exactly (WebGL2's GLSL reads no depth texture by texel).

struct Water {
    inverse_view_proj: mat4x4<f32>,
    sky: vec4<f32>,
    size: vec4<f32>,
    march: vec4<u32>,
    mirror: vec4<f32>,
};
@group(0) @binding(0) var copy_colour: texture_2d<f32>;
@group(0) @binding(1) var copy_depth: texture_2d<f32>;
@group(0) @binding(2) var copy_linear: sampler;
@group(0) @binding(3) var copy_nearest: sampler;
@group(0) @binding(4) var<uniform> water: Water;

@vertex
fn vs_copy(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, 1.0 - f32(i & 2u) * 2.0, 0.0, 1.0);
}

struct CopyOut {
    @location(0) colour: vec4<f32>,
    @location(1) depth: vec4<f32>,
};

@fragment
fn fs_copy(@builtin(position) at: vec4<f32>) -> CopyOut {
    let uv = at.xy / max(water.size.zw, vec2<f32>(1.0));
    let bits = bitcast<u32>(textureSampleLevel(copy_depth, copy_nearest, uv, 0.0).r);
    var o: CopyOut;
    o.colour = vec4<f32>(textureSampleLevel(copy_colour, copy_linear, uv, 0.0).rgb, 1.0);
    o.depth = vec4<f32>(f32(bits & 255u), f32((bits >> 8u) & 255u), f32((bits >> 16u) & 255u), f32(bits >> 24u)) / 255.0;
    return o;
}
