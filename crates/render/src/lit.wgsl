// Dynamic Lighting (the options' Extended > Lighting): the strip programs'
// light evaluated per fragment instead of per vertex, and more point lights
// than the PS2's one. This file is appended to shader.wgsl's text (the
// module `lit.rs` makes), so its structs and bindings are this one's; the
// PS2's pipelines are made of shader.wgsl alone, which this does not touch.
//
// The same light as the console's, each term where it is evaluated:
//
//   per vertex:   base = colour + ambient + emissive + static.rgb
//                 sunvis = colour.a · static.a  (the sun visibility a bake keeps)
//   per fragment: light = clamp(base + sun · max(−N·S, 0) · sunvis
//                         + Σ point · (1 − min(|L|/range, 1)) · max(L·N/|L|, 0), 0, 1)
//
// with N the interpolated normal made a unit again, and the points the
// `lights` list: the personal light first (the frame's `point`, put there by
// `lit::LightsUniform`), then the rest. A light marked
// fixed (a fire's, a placed light's) is left out on a baked instance
// (`fs_lit_baked`), whose colour buffers were baked with the scene's fixed
// lights: lit by them again it would be lit twice. The rest (the personal
// light, a spell's, a glowing weapon's) light everything, as the console's
// one point light lights baked geometry too.
//
// A radial flora plant (a layer's flags.w) is `VIRStrip6`'s still: no normal
// and no vertex colour, so its point lights are their falloff times 0.15 at
// the distance in the plant's own space, as vs_main lights it.

// One point light: where it is, relative to the eye, and its range; its
// colour, and w its range's inverse, negative for a fixed light.
struct Light {
    at: vec4<f32>,
    color: vec4<f32>,
};

struct Lights {
    // x: how many of `l` are in use; y, z: the screen's tiles across and
    // down; w: the mask of the fixed ones (the low 16 bits), and bit 31
    // where the first is the personal light (`lit::PERSONAL_BIT`)
    count: vec4<u32>,
    l: array<Light, 16>,
    // each tile's mask of the lights that reach it (`lit::tile_masks`),
    // four tiles a row, from the bottom left: a fragment evaluates its own
    tiles: array<vec4<u32>, 96>,
};
@group(3) @binding(0) var<uniform> lights: Lights;

struct LitOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // rgb: the light that does not depend on a direction (colour + ambient +
    // emissive + static.rgb, a plant's ambient + emissive + sun × 0.15);
    // w: the sun's visibility (colour.a × static.a)
    @location(1) base: vec4<f32>,
    // x: 1 none, 0 all fog; y: the depth before the camera, the level's
    // (1/Q); z: the vertex alpha a flora plant's fade is (1 for the rest);
    // w: a plant's 1/scale (its own space's distances); for the rest 1, or
    // 0 where its bones pose it (a character's body: `gi.wgsl`'s `gi_posed`)
    @location(2) misc: vec4<f32>,
    // the position relative to the eye, and the normal in the world
    @location(3) rel: vec3<f32>,
    @location(4) nrm: vec3<f32>,
    // the clip position again, whose x and y over w are the fragment's NDC
    // (interpolated for perspective, the quotient is exact): its tile
    @location(5) ndc: vec3<f32>,
};

@vertex
fn vs_lit(v: VsIn) -> LitOut {
    var o: LitOut;
    let model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var pos = vec4<f32>(v.pos, 1.0);
    var nrm = vec4<f32>(v.normal, 0.0);
    let wsum = f32(v.weights.x + v.weights.y + v.weights.z + v.weights.w);
    if (wsum > 0.0) {
        var sp = vec4<f32>(0.0);
        var sn = vec4<f32>(0.0);
        for (var k = 0u; k < 4u; k++) {
            let b = v.bones[k];
            if (b < 72u && v.weights[k] > 0u) {
                let w = f32(v.weights[k]) / wsum;
                sp += palette.m[b] * pos * w;
                sn += palette.m[b] * nrm * w;
            }
        }
        pos = vec4<f32>(sp.xyz, 1.0);
        nrm = vec4<f32>(sn.xyz, 0.0);
    }
    // relative to the eye first, as vs_main
    pos = vec4<f32>(ground_position(pos.xyz, v.uv), pos.w);
    let rel = v.m0.xyz * pos.x + v.m1.xyz * pos.y + v.m2.xyz * pos.z + (v.m3.xyz - frame.eye.xyz);
    o.clip = ground_clip(frame.view_proj * vec4<f32>(rel, 1.0));
    o.ndc = o.clip.xyw;
    let fog = clamp((frame.fog.y - o.clip.w) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
    let s = layer.uv1.zw * frame.sun.w;
    let scroll = s - trunc(s);
    o.uv = vec2<f32>(
        v.uv.x * layer.uv0.x + v.uv.y * layer.uv0.z + layer.uv1.x + scroll.x,
        v.uv.x * layer.uv0.y + v.uv.y * layer.uv0.w + layer.uv1.y + scroll.y,
    );
    o.rel = rel;
    o.nrm = (model * nrm).xyz;
    let ambient = frame.ambient.rgb + layer.emissive.rgb;
    o.base = vec4<f32>(v.color.rgb + ambient + v.static_light.rgb, v.color.a * v.static_light.a);
    o.misc = vec4<f32>(fog, o.clip.w, 1.0, select(1.0, 0.0, wsum > 0.0));
    if (layer.flags.w == -2.0) { o.misc.z = f32(v.bones.x) / 255.0; }
    if (layer.flags.w > 0.5) {
        o.base = vec4<f32>(ambient + frame.sun.rgb * 0.15, 0.0);
        o.misc.z = v.static_light.a;
        o.misc.w = 1.0 / length(v.m0.xyz);
    }
    return o;
}

// The point term of the strip programs at `l` (the light less the point):
// the falloff times the cosine, (1 − |L|/range) · max(L·N/|L|, 0), out of
// the squared distance (taken for the reach test) and the range's inverse:
// one inverse square root, no division.
fn listed_term(l: vec3<f32>, d2: f32, inv_range: f32, n: vec3<f32>) -> f32 {
    let inv = inverseSqrt(d2);
    return (1.0 - d2 * inv * inv_range) * max(dot(l, n) * inv, 0.0);
}

// The mask of the lights that can reach the fragment: its tile's.
fn tile_mask(i: LitOut) -> u32 {
    if (lights.count.x == 0u) {
        return 0u;
    }
    let n = vec2<f32>(f32(lights.count.y), f32(lights.count.z));
    let t = clamp(vec2<i32>((i.ndc.xy / i.ndc.z * 0.5 + 0.5) * n), vec2<i32>(0), vec2<i32>(n) - 1);
    let k = u32(t.y) * lights.count.y + u32(t.x);
    return lights.tiles[k / 4u][k % 4u];
}

// Material Detail. Recover a small, signed height gradient from the player's
// current texture, including its UV transform, addressing mode and mip bias.
// No extra map, vertex attributes, asset IDs or GPU bindings. Keep the mesh
// normal for shadow bias, rays and visibility; perturb only direct lighting.
struct SurfaceDetail {
    slope: vec3<f32>,
    eye: vec3<f32>,
    gloss: f32,
    polish: f32,
    relief: f32,
};

fn flat_surface() -> SurfaceDetail {
    return SurfaceDetail(vec3<f32>(0.0), vec3<f32>(0.0), 0.0, 0.0, 1.0);
}

fn detail_height(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.25, 0.625, 0.125));
}

fn surface_detail(i: LitOut, center: vec4<f32>, dx: vec2<f32>, dy: vec2<f32>,
                  px: vec3<f32>, py: vec3<f32>) -> SurfaceDetail {
    // Only opaque, stationary, textured surfaces. Skip emissive layers,
    // radial plants, faded edges, invalid normals and degenerate UVs.
    if (frame.point_color.w < 0.5 || layer.flags.x < 0.5 || layer.flags.y > 0.5 ||
        layer.flags.w > 0.5 || center.a * layer.tint.a < 0.99 ||
        any(layer.emissive.rgb > vec3<f32>(0.0)) || any(layer.uv1.zw != vec2<f32>(0.0)) ||
        dot(i.nrm, i.nrm) < 1e-8 || abs(dx.x * dy.y - dy.x * dx.y) < 1e-13) {
        return flat_surface();
    }
    let size = vec2<f32>(textureDimensions(tex, 0));
    let footprint = max(length(dx * size), length(dy * size));
    let view = -i.rel * inverseSqrt(max(dot(i.rel, i.rel), 1e-10));
    let n = normalize(i.nrm);
    // Fade before undersampling or grazing angles could turn relief into
    // noise. Distance also bounds the cost on low-resolution textures.
    let fade = (1.0 - smoothstep(40.0, 120.0, i.misc.y)) *
        (1.0 - smoothstep(0.85, 2.6, footprint)) * smoothstep(0.06, 0.35, dot(n, view));
    if (fade <= 0.0) {
        return flat_surface();
    }
    // The reciprocal tangent frame maps texel slopes into world space.
    // A common scale preserves aspect, the determinant sign handles mirrors.
    let a = cross(py, n);
    let b = cross(n, px);
    let u = (a * dx.x + b * dy.x) * size.x;
    let v = (a * dx.y + b * dy.y) * size.y;
    let scale2 = max(dot(u, u), dot(v, v));
    if (scale2 < 1e-20) {
        return flat_surface();
    }
    let bias = select(0.0, log2(max(i.misc.y, 1e-6)) + layer.flags.z, frame.eye.w >= 0.5);
    let level = max(max(0.0, bias), log2(max(footprint, 1.0)));
    let step_uv = exp2(level) / size;
    let du = vec2<f32>(step_uv.x, 0.0);
    let dv = vec2<f32>(0.0, step_uv.y);
    let west = textureSampleLevel(tex, samp, i.uv - du, level);
    let east = textureSampleLevel(tex, samp, i.uv + du, level);
    let north = textureSampleLevel(tex, samp, i.uv - dv, level);
    let south = textureSampleLevel(tex, samp, i.uv + dv, level);
    let weight = fade * smoothstep(0.92, 0.999, min(min(west.a, east.a), min(north.a, south.a)));
    let grad = vec2<f32>(detail_height(east.rgb - west.rgb), detail_height(south.rgb - north.rgb));
    let raw = (u * grad.x + v * grad.y) * (sign(dot(px, a)) * inverseSqrt(scale2));
    // Soft limit the normal tilt, especially across painted outlines.
    let slope = -raw * (weight * 2.25 * inverseSqrt(1.0 + 17.0 * dot(raw, raw)));
    // These layers have no roughness channel. Bright neutral, smooth areas take a small,
    // tight highlight. Colourful or coarse surfaces stay predominantly matte.
    // Use the local mean to avoid switching finishes on single painted pixels.
    let mean = (west.rgb + east.rgb + north.rgb + south.rgb) * 0.25;
    let c = mean * layer.tint.rgb;
    let chroma = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
    let smoothness = 1.0 - smoothstep(0.004, 0.14, dot(grad, grad));
    let polish = (1.0 - smoothstep(0.035, 0.22, chroma)) * smoothstep(0.32, 0.8, detail_height(c)) * smoothness;
    let gloss = weight * mix(0.036, 0.23, polish);
    // Painted light has no direction to re-evaluate. Use signed local
    // curvature to retain creases and ridges here, without adding a light
    // or letting a sharp colour change emboss the whole painted outline.
    let relief = 1.0 + weight * clamp(detail_height(center.rgb - mean) * 1.2, -0.16, 0.12);
    return SurfaceDetail(slope, view, gloss, polish, relief);
}

// A broad satin lobe through to a narrower polished one. Modulate the
// direct term, so visibility, attenuation, tint and HDR still apply once.
fn surface_light(s: SurfaceDetail, n: vec3<f32>, l: vec3<f32>, original: f32) -> f32 {
    if (s.gloss <= 0.0 || original <= 0.0) {
        return original;
    }
    let mapped = normalize(n + s.slope);
    let h = l + s.eye;
    let nh = clamp(dot(mapped, h) * inverseSqrt(max(dot(h, h), 1e-8)), 0.0, 1.0);
    let nh4 = nh * nh * nh * nh;
    let broad = nh4 * nh4 * nh4;
    let sharp = broad * broad * broad * broad;
    let highlight = s.gloss * mix(broad, sharp, s.polish);
    let diffuse = max(dot(mapped, l), 0.0);
    return mix(original, diffuse * (1.0 + highlight), smoothstep(0.0, 0.12, original));
}

fn surface_point(s: SurfaceDetail, l: vec3<f32>, d2: f32, inv_range: f32, n: vec3<f32>) -> f32 {
    if (s.gloss <= 0.0) {
        return listed_term(l, d2, inv_range, n);
    }
    let inv = inverseSqrt(d2);
    let cosine = max(dot(l, n) * inv, 0.0);
    return (1.0 - d2 * inv * inv_range) * surface_light(s, n, l * inv, cosine);
}


fn shade(i: LitOut, baked: bool, surface: SurfaceDetail) -> vec3<f32> {
    var light = i.base.rgb;
    // a baked instance's colour buffers carry the fixed lights: the others
    var mask = tile_mask(i);
    if (baked) {
        mask = mask & ~(lights.count.w & 0xFFFFu);
    }
    if (layer.flags.w > 0.5) {
        // VIRStrip6: the falloff alone, times 0.15, in the plant's space
        let k = 0.15;
        for (var j = 0u; j < min(lights.count.x, 16u) && mask != 0u; j++) {
            if ((mask & (1u << j)) == 0u) {
                continue;
            }
            let p = lights.l[j];
            let d = length(p.at.xyz - i.rel) * i.misc.w;
            light += p.color.rgb * ((1.0 - min(d * abs(p.color.w), 1.0)) * k);
        }
        return min(light, vec3<f32>(1.0));
    }
    let len = length(i.nrm);
    var n = vec3<f32>(0.0);
    if (len > 0.0) {
        n = i.nrm / len;
    }
    let sunlight = surface_light(surface, n, -frame.sun_dir.xyz, max(-dot(n, frame.sun_dir.xyz), 0.0));
    light += frame.sun.rgb * sunlight * i.base.w;
    // HDR Lighting: the light that stays (the vertex's, the sun's) full at
    // most, as ever, and the scene's lights' over it past full (`lit_range`)
    if (hdr_on()) {
        light = min(light, vec3<f32>(1.0));
    }
    for (var j = 0u; j < min(lights.count.x, 16u) && mask != 0u; j++) {
        if ((mask & (1u << j)) == 0u) {
            continue;
        }
        let p = lights.l[j];
        let l = p.at.xyz - i.rel;
        // out of reach: nothing (most fragments, most lights)
        let d2 = dot(l, l);
        if (d2 >= p.at.w * p.at.w || d2 <= 0.0) {
            continue;
        }
        light += p.color.rgb * surface_point(surface, l, d2, abs(p.color.w), n);
        // HDR Lighting: the personal light (the list's first while the
        // frame has one, `lit::listed`) full at most with the rest that
        // stays, as ever; the scene's lights and spells' past it
        if (j == 0u && frame.point.w > 0.0 && hdr_on()) {
            light = min(light, vec3<f32>(1.0));
        }
    }
    return lit_range(light);
}

// The light's range: the strip programs' 0 to 1, or with HDR Lighting
// (shader.wgsl's `hdr_on`) up to HDR_MOST, what is past full added to the
// colour softly (`lit_fragment`, shader.wgsl's `hdr_add`).
fn lit_range(light: vec3<f32>) -> vec3<f32> {
    if (hdr_on()) {
        return clamp(light, vec3<f32>(0.0), vec3<f32>(HDR_MOST));
    }
    return clamp(light, vec3<f32>(0.0), vec3<f32>(1.0));
}

// fs_main's texel, alpha test and fog, over the light `shade` makes.
fn lit_fragment(i: LitOut, baked: bool) -> vec4<f32> {
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    // Derivatives must be taken before the alpha discard.
    let px = dpdx(i.rel);
    let py = dpdy(i.rel);
    var texel = vec4<f32>(1.0);
    if (layer.flags.x > 0.5) {
        texel = gs_texel(i.uv, i.misc.y, dx, dy);
    }
    let alpha = texel.a * layer.tint.a * ground_alpha(i.misc.z, i.rel);
    if (layer.flags.y < 0.5 && alpha < 0.5) {
        discard;
    }
    let surface = surface_detail(i, texel, dx, dy, px, py);
    let t = ground_colour(tinted(texel.rgb), i.uv) * surface.relief;
    let light = shade(i, baked, surface);
    var rgb = t * min(light, vec3<f32>(1.0));
    if (hdr_on()) {
        rgb = hdr_add(rgb, t * max(light - vec3<f32>(1.0), vec3<f32>(0.0)));
    }
    rgb = wet_ground(rgb, i.rel, i.nrm);
    // the light off the colour it made: Traced Light has no `light` here
    rgb = dusted(rgb, t, vec3<f32>(max(rgb.r, max(rgb.g, rgb.b)) / max(max(t.r, max(t.g, t.b)), 0.02)));
    if (frame.fog_color.w > 0.5) {
        rgb = mix(fog_rgb(i.rel), rgb, storm_fog(i.misc.x, i.rel));
    }
    return vec4<f32>(rgb, alpha * snowed(i.nrm, i.rel));
}

@fragment
fn fs_lit(i: LitOut) -> @location(0) vec4<f32> {
    return lit_fragment(i, false);
}

@fragment
fn fs_lit_baked(i: LitOut) -> @location(0) vec4<f32> {
    return lit_fragment(i, true);
}
