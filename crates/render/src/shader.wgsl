// Shading after the VU1 strip programs (the VU1
// microcode's disassembly, verified against PCSX2), one pass per
// material layer, the light per vertex as VU1 computes it (the GS then
// interpolates the colour):
//
//   light = clamp(colour + ambient + emissive + sun · max(−N·S, 0) · colour.a · static.a
//                 + static.rgb + point · (1 − min(|L|/range, 1)) · max(L·N/|L|, 0), 0, 1)
//   pixel = texture × layer colour/255 × light
//
// where S is the direction the sun's light travels and, on packed geometry,
// the vertex alpha is a sun-visibility factor. The emissive is the
// material's (`VIRaster::UploadPerMaterial` uploads the ambient plus it as
// the programs' ambient), so an emissive material is lit by day and night
// alike: the epic weapons' blades, glowing crystals, creatures' eyes. An opaque layer is alpha
// tested at 128 of 255 (TEST 0x3080B); a blended layer's alpha is the
// texture's times the layer colour's, and the pipeline blends it. L runs from
// the vertex to the point light (the personal light; the raster has one).
// The static light is the instance's (VIActor::m_p70, set per actor by
// RasterActor; (0, 0, 0, 1) for terrain).
//
// Fog is the strip programs' clamp(w·scale + offset, 0, 255), with scale and
// offset from VIRaster::SetFog: linear in view depth w, none at the near
// distance and all fog colour at the far one, mixed after texturing.
//
// Positions are taken relative to the eye before they are projected (see
// vs_main): `view_proj` is the frame's with the camera at the origin.
//
// The radial flora's plants (a layer's flags.w) are `VIRStrip6`'s: no normal
// and no vertex colour, so
//
//   light = min(ambient + emissive + sun · 0.15 + point · (1 − min(|L|/range, 1)) · 0.15, 1)
//
// with |L| in the plant's own space (the light goes through the inverse model
// view: the world distance over the plant's scale), and the vertex alpha is
// the plant's fade (the instance's static-light alpha), which the GS
// multiplies into the texel's.
//
// A texel comes from the texture's mip levels as the GS takes it (TEX1:
// trilinear, LCM 0): at level log2(w) + K, w the depth before the camera
// (the strip programs' 1/Q, interpolated as the GS does: per pixel) and K
// the layer's (`gs_lod_k`), the base magnified at 0 or under; with the
// options' Mipmaps off (`eye.w` 0), the base always.

struct Frame {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,      // the camera, in the world; w: 1 mip levels on
    sun_dir: vec4<f32>,
    sun: vec4<f32>,      // w: time in seconds
    ambient: vec4<f32>,
    fog_color: vec4<f32>,  // w: on
    fog: vec4<f32>,        // near, far, 0, w: 1 a storm's (storm_fog)
    point: vec4<f32>,      // the point light: xyz, range (0: none)
    point_color: vec4<f32>, // w: Material Detail plus 1/4 of the rain film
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
    // the sky in a storm (fog.w 2 and how much the fog is the storm's, fog.z
    // the storm's share): by elevation, that much of it low (all of it in a
    // storm) and the share overhead (`render::storm_sky_share`), the stars
    // and the moon with it, and where the storm's far plane left a wall out,
    // fog, not sky
    if (frame.fog.w > 1.5) {
        let t = smoothstep(0.34, 0.57, normalize(rel).y);
        return 1.0 - mix(clamp(frame.fog.w - 2.0, 0.0, 1.0), frame.fog.z, t);
    }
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

struct Layer {
    tint: vec4<f32>,
    flags: vec4<f32>,    // x: textured, y: blended, z: the GS's K (levels), w: flora
    uv0: vec4<f32>,      // m0, m1, m3, m4
    uv1: vec4<f32>,      // m6, m7, scroll rate u, v
    emissive: vec4<f32>, // the material's, added to the ambient; w: 1 dyed White (`tinted`)
};
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(1) @binding(2) var<uniform> layer: Layer;

// A texel as the GS takes it (TEX1, above): at the level `lod` of the depth
// before the camera, the base always with the options' Mipmaps off
// (frame.eye.w 0). The GS's level goes by depth alone, so on a surface seen
// at a slant (a road, a floor far ahead) a pixel's footprint stretches along
// the slant over many of the level's texels, and one sample of them
// shimmers as the camera moves. With the options' Texture Filtering (eye.w
// past 1: at most that many samples, 2 to 16) the footprint is gathered: as
// many samples as it is the level's texels long, spread along it at the
// GS's level, and past that many a level up so they still cover it. The
// footprint is the GS's across the slant (`exp2(lod)` texels of the base)
// and that times the pixel's own stretch (its texture coordinates' change a
// pixel across and down, `dx`, `dy`) along it; a surface faced square, or
// within a texel, is the one sample as before. Explicit levels only, so the
// same on every GPU, WebGL2's included.
fn gs_texel(uv: vec2<f32>, depth: f32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    if (frame.eye.w < 0.5) {
        return textureSampleLevel(tex, samp, uv, -16.0);
    }
    let lod = log2(max(depth, 1e-6)) + layer.flags.z;
    if (frame.eye.w < 1.5) {
        return textureSampleLevel(tex, samp, uv, lod);
    }
    let size = vec2<f32>(textureDimensions(tex, 0));
    let gx = dx * size;
    let gy = dy * size;
    let lx = length(gx);
    let ly = length(gy);
    let major = max(lx, ly);
    let minor = max(min(lx, ly), 1e-6);
    // the footprint along the slant, in texels of the base and of the level
    // sampled (the base's when the GS magnifies it)
    let along = exp2(lod) * (major / minor);
    let span = along / exp2(max(lod, 0.0));
    if (span <= 1.0) {
        return textureSampleLevel(tex, samp, uv, lod);
    }
    let most = frame.eye.w;
    let n = min(ceil(span), most);
    let level = lod + log2(max(span / most, 1.0));
    // the footprint's length along the slant, in texture coordinates
    var axis = gy / max(ly, 1e-6);
    if (lx >= ly) {
        axis = gx / max(lx, 1e-6);
    }
    let reach = axis * along / size;
    var sum = vec4<f32>(0.0);
    for (var k = 0.0; k < n; k += 1.0) {
        sum += textureSampleLevel(tex, samp, uv + reach * ((k + 0.5) / n - 0.5), level);
    }
    return sum / n;
}

// HDR Lighting (frame.sun_dir.w 1, lit.wgsl's `lit_range`): Dynamic
// Lighting's scene lights (fires, placed lights, spells, glowing weapons; not
// the sun nor the personal light) may light a surface past full, to
// HDR_MOST, and what they
// add past full brightens its colour toward white (a channel's 1), softly,
// instead of being cut off; the colour as the PS2 lights it is kept as it is,
// so a surface no light takes past full is drawn exactly as without.
const HDR_MOST: f32 = 4.0;

fn hdr_on() -> bool {
    return frame.sun_dir.w > 0.5;
}

// `c`, the colour lit to full at most, with `extra` (the texel times the
// light past full) added: as much at first, then less and less, never past 1.
fn hdr_add(c: vec3<f32>, extra: vec3<f32>) -> vec3<f32> {
    let room = max(vec3<f32>(1.0) - c, vec3<f32>(1e-4));
    return c + room * (vec3<f32>(1.0) - exp(-extra / room));
}

// --- sky tint: Improved Sky's look, shared with its own pass (skyglow.rs) ---
// The sky in direction `d` (unit, y up) for a sky of the hour's colour `s`,
// as a multiplier and an addition (sky = s·mul + add; the dome, the game's
// texture in `s`, is multiplied as it is): overhead deeper and a little
// richer, by the horizon paler and lighter, the hour's own colour between;
// at sunrise and sunset the far side cooler, a warm band low on the sun's
// side and round it; by day a halo round the sun; by night a halo round the
// moon (opposite the sun). `to_sun` points at the sun, `sun` is its colour,
// `clear` (0 overcast to 1) takes the halos and bands, `k` the whole (0 the
// game's sky).
struct SkyTint {
    mul: vec3<f32>,
    add: vec3<f32>,
};

fn st_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.299, 0.587, 0.114));
}

fn st_sat(c: vec3<f32>, k: f32) -> vec3<f32> {
    let l = st_luma(c);
    return max(vec3<f32>(l) + (c - vec3<f32>(l)) * k, vec3<f32>(0.0));
}

fn sky_tint(d: vec3<f32>, s: vec3<f32>, to_sun: vec3<f32>, sun: vec3<f32>, clear: f32, k: f32) -> SkyTint {
    let e = to_sun.y;
    let day = smoothstep(-0.10, 0.20, e);
    let night = 1.0 - smoothstep(-0.22, 0.02, e);
    let twi = smoothstep(-0.30, -0.04, e) * (1.0 - smoothstep(0.10, 0.38, e));
    let y = clamp(d.y, 0.0, 1.0);
    let w = pow(smoothstep(0.0, 0.85, y), 0.7);
    let zen = st_sat(s, mix(1.45, 0.95, night)) * mix(0.74, 0.50, night);
    let hor = st_sat(s, mix(0.80, 0.72, night)) * mix(1.12, 1.22, night);
    var t = mix(hor, zen, w);
    // which side of the sky the sun is on: 1 its side, 0 the far side
    let fd = vec3<f32>(d.x, 0.0, d.z);
    let fs = vec3<f32>(to_sun.x, 0.0, to_sun.z);
    var az = 0.5;
    if (length(fd) > 1e-4 && length(fs) > 1e-4) {
        az = dot(normalize(fd), normalize(fs)) * 0.5 + 0.5;
    }
    // at sunrise and sunset: low on the sun's side the colour turns warmer
    // and deeper (not brighter: the game's sky there is bright already), the
    // far side a little darker
    let low = exp(-y * 5.0);
    t *= mix(vec3<f32>(1.0), vec3<f32>(1.0, 0.82, 0.58), low * az * az * twi * clear);
    t *= 1.0 - 0.12 * (1.0 - az) * twi * clear;
    var o: SkyTint;
    // round the sun the game's own colour, so its sun and corona look as
    // they do (they are drawn over it, and a brighter sky under them only
    // widens their white)
    let cs = max(dot(d, to_sun), 1e-6);
    let keep = smoothstep(0.82, 0.97, cs);
    t = mix(t, s, keep);
    let m = min(t / max(s, vec3<f32>(1e-3)), vec3<f32>(4.0));
    o.mul = mix(vec3<f32>(1.0), m, k);
    // what a channel the sky has none of cannot be multiplied into
    let rest = max(t - s * m, vec3<f32>(0.0));
    let hue = sun / max(max(sun.r, max(sun.g, sun.b)), 0.05);
    let warm = mix(hue, vec3<f32>(1.0, 0.52, 0.24), 0.55);
    var glow = warm * (0.05 * pow(cs, 6.0) + 0.02 * pow(cs, 2.0)) * twi;
    glow += hue * (0.04 * pow(cs, 16.0) + 0.02 * pow(cs, 4.0)) * day;
    glow *= 1.0 - keep;
    let cm = max(dot(d, -to_sun), 1e-6);
    glow += vec3<f32>(0.55, 0.62, 0.80) * (0.16 * pow(cm, 40.0) + 0.05 * pow(cm, 6.0)) * night;
    o.add = (rest + glow * clear) * k;
    return o;
}
// --- end sky tint ---

// `base` (the fog's colour, or the sky's) as Improved Sky shades it seen
// toward `rel` (less the eye), by the horizon below it: frame.ambient.w 1 or
// more while it is on (its whole part the strength in hundredths, its
// fraction how clear the sky is; `skyglow::frame_word`), else `base`.
fn sky_look(rel: vec3<f32>, base: vec3<f32>) -> vec3<f32> {
    let a = frame.ambient.w;
    if (a < 1.0) {
        return base;
    }
    let t = sky_tint(normalize(rel + vec3<f32>(0.0, 1e-5, 0.0)), base, -frame.sun_dir.xyz, frame.sun.rgb, fract(a), min(floor(a), 100.0) / 100.0);
    return base * t.mul + t.add;
}

// The fog's colour seen toward `rel`: the sky's by the horizon there, so the
// distance meets the sky without a seam (Improved Sky; else the game's one
// colour).
fn fog_rgb(rel: vec3<f32>) -> vec3<f32> {
    return sky_look(rel, frame.fog_color.rgb);
}

// A layer's colour in the fog. The game's own fog goes to every layer, as the
// GS mixes it before the blend. A storm's (fog.w) lies on what is behind a
// layer already, so one that adds its light to that, or takes it away
// (flags.y 2), only fades by it: with the fog's colour in it a glow or an
// armour's shine added the near white of a snowstorm once more, and stood out
// of the storm as white (Live petitions 8113 and 8114).
fn fogged(rgb: vec3<f32>, per_vertex: f32, rel: vec3<f32>) -> vec3<f32> {
    let c = fog_rgb(rel);
    let mixed = mix(c, rgb, storm_fog(per_vertex, rel));
    if (layer.flags.y < 1.5) {
        return mixed;
    }
    return max(mixed - c * storm_share(rel), vec3<f32>(0.0));
}

// How much of what is seen at `rel` from the eye is a storm's fog: 0 near or
// with no storm, up to how much the fog is the storm's (`storm_fog`'s mix).
// None on the sky (fog.w 2 and over).
fn storm_share(rel: vec3<f32>) -> f32 {
    if (frame.fog.w <= 0.0 || frame.fog.w > 1.5) {
        return 0.0;
    }
    return min(frame.fog.w, 1.0) * clamp((length(rel) - frame.fog.x) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
}

// The skin palette, `VIRStrip4`'s: four node matrices per vertex, weighted.
// Unskinned models carry identities and bone 255 (unused). Its size is
// `MAX_BONES` (lib.rs), which tests/skin_palette.rs holds this to.
struct Palette {
    m: array<mat4x4<f32>, 72>,
};
@group(2) @binding(0) var<uniform> palette: Palette;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) normal: vec3<f32>,
    @location(3) color: vec4<f32>,
    @location(4) m0: vec4<f32>,
    @location(5) m1: vec4<f32>,
    @location(6) m2: vec4<f32>,
    @location(7) m3: vec4<f32>,
    @location(8) bones: vec4<u32>,
    @location(9) weights: vec4<u32>,
    @location(10) static_light: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    // the vertex's light, as the strip programs compute it per vertex and
    // the GS interpolates it
    @location(1) light: vec3<f32>,
    // 1 none, 0 all fog.
    @location(3) fog: f32,
    // w: the depth before the camera, the level's (1/Q)
    @location(4) depth: f32,
    // the vertex alpha a flora plant's fade is (1 for the rest)
    @location(5) fade: f32,
    // the vertex less the eye, in the world (storm_fog)
    @location(6) rel: vec3<f32>,
};

// Layer kind (flags.w): 1 radial plant, 0 regular, -1 zone, -2 transition
// strip, -3 blade. The generated vertices are already in world coordinates.
fn ground_position(p: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if (layer.flags.w > -2.5) { return p; }
    let d = length(p.xz - frame.eye.xz);
    let fade = 1.0 - smoothstep(17.0, 30.0, d);
    let wind = sin(dot(p.xz, vec2<f32>(0.46, 0.27)) + frame.sun.w * 1.8)
        + 0.35 * sin(p.z * 1.3 - frame.sun.w * 2.5);
    let bend = wind * uv.y * uv.y * fade;
    return p + vec3<f32>(0.32 * bend, (fade - 1.0) * uv.y, 0.13 * bend);
}

fn ground_clip(p: vec4<f32>) -> vec4<f32> {
    // Bias depth alone to stop coplanar strips fighting the base. Shifting
    // x or y would sample the wrong ground texture at the shared edge.
    if (layer.flags.w != -2.0) { return p; }
    return vec4<f32>(p.xy, p.z - 0.000001 * p.w, p.w);
}

fn ground_colour(rgb: vec3<f32>, uv: vec2<f32>) -> vec3<f32> {
    if (layer.flags.w > -2.5) { return rgb; }
    // Individual blades carry their own hue and height above the root.
    let tip = mix(vec3<f32>(0.32, 0.43, 0.19), vec3<f32>(0.60, 0.59, 0.32), uv.x);
    return mix(vec3<f32>(0.16, 0.20, 0.075), tip, smoothstep(0.0, 0.34, uv.y));
}

fn ground_alpha(a: f32, rel: vec3<f32>) -> f32 {
    if (layer.flags.w == -2.0) {
        // Both triangles meet at equal weight. Vary the falloff without
        // moving the join, so the result stays continuous across the edge.
        let p = rel.xz + frame.eye.xz;
        let t = clamp(a, 0.0, 1.0);
        let noise = sin(p.x * 2.8 + p.y * 1.6) * sin(p.y * 4.2 - p.x);
        let f = smoothstep(0.0, 1.0, t + 0.65 * noise * t * (1.0 - t));
        return 0.5 * f * (1.0 - smoothstep(34.0, 58.0, length(rel.xz)));
    }
    if (layer.flags.w == -3.0 && dot(rel.xz, rel.xz) >= 900.0) { return 0.0; }
    return a;
}

// How much of a zone's flat decal, or a strip where two grounds meet, shows through Advanced Weather's snow
// (`tempest`: frame.fog.z, 0 without, below it for sand): one facing up is
// under it.
fn snowed(normal: vec3<f32>, rel: vec3<f32>) -> f32 {
    if (frame.fog.z == 0.0 || (layer.flags.w != -1.25 && layer.flags.w != -2.0)) {
        return 1.0;
    }
    let up = normal.y * inverseSqrt(max(dot(normal, normal), 1e-12));
    // as far as the snow is laid (`fs_ground`)
    let near = 1.0 - smoothstep(300.0, 400.0, length(rel));
    return 1.0 - abs(frame.fog.z) * smoothstep(0.6, 0.9, up) * near;
}

// A radial plant (or its pebbles) or a grown blade of grass under the same
// snow or sand: dusted with it, the shades of its own colour `own` showing
// through. The storm's ground pass is before the plants and takes a blade
// for a body, so it reaches neither.
fn dusted(rgb: vec3<f32>, own: vec3<f32>, light: vec3<f32>) -> vec3<f32> {
    if (frame.fog.z == 0.0 || (layer.flags.w < 0.5 && layer.flags.w != -3.0)) {
        return rgb;
    }
    let dust = select(vec3<f32>(0.72, 0.57, 0.36), vec3<f32>(0.90, 0.94, 1.0), frame.fog.z > 0.0);
    let shade = 0.65 + 0.7 * dot(own, vec3<f32>(0.299, 0.587, 0.114));
    return mix(rgb, dust * min(light * 1.4 * shade, vec3<f32>(1.0)), abs(frame.fog.z) * 0.72);
}

// Darkening of a rain-soaked diffuse surface plus the sky's broad
// reflection at grazing angles. Avoid adding light to unlit areas.
fn wet_ground(rgb: vec3<f32>, rel: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let rain = fract(frame.point_color.w) * 4.0;
    let kind = layer.flags.w;
    if (rain <= 0.0 || (kind != -1.0 && kind != -2.0) ||
        (kind == -1.0 && layer.flags.y > 0.5) || layer.flags.x < 0.5 ||
        any(layer.emissive.rgb > vec3<f32>(0.0)) || any(layer.uv1.zw != vec2<f32>(0.0))) {
        return rgb;
    }
    let n = normal * inverseSqrt(max(dot(normal, normal), 1e-12));
    let up = smoothstep(0.25, 0.93, n.y);
    let v = -rel * inverseSqrt(max(dot(rel, rel), 1e-10));
    let p = rel.xz + frame.eye.xz;
    let film = (0.82 + 0.18 * sin(p.x * 1.23 + sin(p.y * 0.8)) * sin(p.y * 1.9 + p.x * 0.38)) * rain * up;
    let rim = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    let sky = (frame.ambient.rgb + frame.sun.rgb * 0.45) * vec3<f32>(0.68, 0.81, 1.0);
    let light = smoothstep(0.0, 0.14, dot(rgb, vec3<f32>(0.25, 0.625, 0.125)));
    let cloud = select(sky, max(sky, frame.fog_color.rgb * 0.68), frame.fog_color.w > 0.5);
    let reflection = cloud * light * (0.022 + 0.72 * rim * rim * rim);
    return rgb * (1.0 - 0.32 * film) + reflection * film;
}

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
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
    // Relative to the eye first: the instance's translation less the eye,
    // then the rest of the transform added. A world position would be tens of
    // thousands (Freeport is at x 25,300, where a float steps 2 mm) and
    // projecting it would cancel nearly all of that, so two surfaces a few
    // centimetres apart could trade depths. `view_proj * model * pos` kept
    // the world out of it only while the compiler multiplied the matrices
    // first: Mesa's GLSL (GL, and WebGL2 in Firefox on Linux) multiplies
    // `model * pos` first, and the obelisks' glow came through their stone.
    pos = vec4<f32>(ground_position(pos.xyz, v.uv), pos.w);
    let rel = v.m0.xyz * pos.x + v.m1.xyz * pos.y + v.m2.xyz * pos.z + (v.m3.xyz - frame.eye.xyz);
    o.clip = ground_clip(frame.view_proj * vec4<f32>(rel, 1.0));
    o.fog = clamp((frame.fog.y - o.clip.w) / (frame.fog.y - frame.fog.x), 0.0, 1.0);
    o.depth = o.clip.w;
    o.rel = rel;
    // The layer's UV transform, and its scroll (VIMaterial::Process: the
    // offset grows at the rate and drops its whole part past ±1).
    let s = layer.uv1.zw * frame.sun.w;
    let scroll = s - trunc(s);
    o.uv = vec2<f32>(
        v.uv.x * layer.uv0.x + v.uv.y * layer.uv0.z + layer.uv1.x + scroll.x,
        v.uv.x * layer.uv0.y + v.uv.y * layer.uv0.w + layer.uv1.y + scroll.y,
    );
    // Placements scale uniformly, so the upper 3×3 is fine for normals.
    let n = normalize((model * nrm).xyz);
    let sun = frame.sun.rgb * max(-dot(n, frame.sun_dir.xyz), 0.0) * v.color.a * v.static_light.a;
    var point = vec3<f32>(0.0);
    if (frame.point.w > 0.0) {
        let l = (frame.point.xyz - frame.eye.xyz) - rel;
        let d = length(l);
        if (d > 0.0) {
            point = frame.point_color.rgb * (1.0 - min(d / frame.point.w, 1.0)) * max(dot(l, n) / d, 0.0);
        }
    }
    let ambient = frame.ambient.rgb + layer.emissive.rgb;
    o.light = clamp(v.color.rgb + ambient + sun + v.static_light.rgb + point, vec3<f32>(0.0), vec3<f32>(1.0));
    o.fade = select(1.0, f32(v.bones.x) / 255.0, layer.flags.w == -2.0);
    if (layer.flags.w > 0.5) {
        let k = 0.15;
        var pt = vec3<f32>(0.0);
        if (frame.point.w > 0.0) {
            let d = length((frame.point.xyz - frame.eye.xyz) - rel) / length(v.m0.xyz);
            pt = frame.point_color.rgb * ((1.0 - min(d / frame.point.w, 1.0)) * k);
        }
        o.light = min(ambient + frame.sun.rgb * k + pt, vec3<f32>(1.0));
        o.fade = v.static_light.a;
    }
    return o;
}

// A layer's colour on its texel: the GS's modulate (texel × tint), but for a
// layer dyed White (emissive.w, lib.rs's `WHITE_DYE`) the texel bleached: its
// own colour taken out (its luminance) and its darkness kept at half, so the
// armour's detail shows through a white (the user, 2026-11-08, of a third,
// half and two thirds: "Medium"; a third flattened it to plain cloth, two
// thirds read as the dyers' Silver).
fn tinted(t: vec3<f32>) -> vec3<f32> {
    if (layer.emissive.w > 0.5) {
        let l = dot(t, vec3<f32>(0.299, 0.587, 0.114));
        return vec3<f32>(1.0 - (1.0 - l) * 0.5);
    }
    return t * layer.tint.rgb;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    let face = cross(dpdy(i.rel), dpdx(i.rel));
    var texel = vec4<f32>(1.0);
    if (layer.flags.x > 0.5) {
        texel = gs_texel(i.uv, i.depth, dx, dy);
    }
    let alpha = texel.a * layer.tint.a * ground_alpha(i.fade, i.rel);
    if (layer.flags.y < 0.5 && alpha < 0.5) {
        discard;
    }
    let own = ground_colour(tinted(texel.rgb), i.uv);
    var rgb = own * i.light;
    rgb = wet_ground(rgb, i.rel, select(face, -face, dot(face, i.rel) > 0.0));
    rgb = dusted(rgb, own, i.light);
    if (frame.fog_color.w > 0.5) {
        rgb = fogged(rgb, i.fog, i.rel);
    }
    return vec4<f32>(rgb, alpha * snowed(select(face, -face, dot(face, i.rel) > 0.0), i.rel));
}
