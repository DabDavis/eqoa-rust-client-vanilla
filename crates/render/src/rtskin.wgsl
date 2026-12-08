// The skinned models posed for Ray Tracing (`rt.rs`): what shader.wgsl's
// vs_main does to a vertex's position, then each instance's transform less
// the instances' origin, written as three floats a vertex into the buffer
// every posed model shares: the one bottom level all of them make together
// (`rt::Movers`), built once a frame for all of them.

struct Palette {
    m: array<mat4x4<f32>, 72>,
};

// An instance's placement: its transform's rows (the translation less the
// origin) and where its vertices go in the shared buffer.
struct Place {
    r0: vec4<f32>,
    r1: vec4<f32>,
    r2: vec4<f32>,
    at: vec4<u32>,
};

// the model's vertices as `Vertex` lays them out: 14 words, the position
// first, the bones and their weights (four bytes each) last
@group(0) @binding(0) var<storage, read> verts: array<u32>;
@group(0) @binding(1) var<uniform> palette: Palette;
@group(1) @binding(0) var<storage, read_write> posed: array<f32>;
// the frame's placements, this model's from the offset it is bound at
@group(2) @binding(0) var<storage, read> places: array<Place>;

@compute @workgroup_size(64)
fn skin(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if (i * 14u + 13u >= arrayLength(&verts) || id.y >= arrayLength(&places)) {
        return;
    }
    let pl = places[id.y];
    let b = i * 14u;
    var pos = vec4<f32>(bitcast<f32>(verts[b]), bitcast<f32>(verts[b + 1u]), bitcast<f32>(verts[b + 2u]), 1.0);
    let bones = verts[b + 12u];
    let weights = verts[b + 13u];
    var wsum = 0u;
    for (var k = 0u; k < 4u; k++) {
        wsum += (weights >> (8u * k)) & 255u;
    }
    if (wsum > 0u) {
        var sp = vec4<f32>(0.0);
        for (var k = 0u; k < 4u; k++) {
            let bone = (bones >> (8u * k)) & 255u;
            let w = (weights >> (8u * k)) & 255u;
            if (bone < 72u && w > 0u) {
                sp += palette.m[bone] * pos * (f32(w) / f32(wsum));
            }
        }
        pos = vec4<f32>(sp.xyz, 1.0);
    }
    let o = (pl.at.x + i) * 3u;
    if (o + 2u >= arrayLength(&posed)) {
        return;
    }
    posed[o] = dot(pl.r0, pos);
    posed[o + 1u] = dot(pl.r1, pos);
    posed[o + 2u] = dot(pl.r2, pos);
}
