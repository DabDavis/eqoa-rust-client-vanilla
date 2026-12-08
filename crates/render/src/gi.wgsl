// Traced Light (`rt::Gi`, the options' Extended > Lighting): what the
// receivers take of it. Appended after sunrt.wgsl in the traced receivers
// (`rtgi::receivers_wgsl`), whose `lit_fragment` takes its colour from
// `gi_colour` here.
//
// The light was traced after last frame's opaque half (`rtgi.wgsl`), at a
// half size, gathered over the frames before and the pixels round each, and
// kept with each texel's depth before that frame's camera. A fragment looks
// for itself there: its position, moved by how far the eye moved, through
// last frame's view-projection, and the four nearest texels weighed by how
// near their depth is to its own (a texel of another surface, the ground
// behind a pillar, counts for nothing). Where none is its own (just come
// into view) the four count alike; where there is none at all (the first
// frame, the frame's edge) a guess stands in.
//
// Sky Light (mode 1): the PS2's light as it was, its painted part (the
// bake, the ambient, the static light) times the share of the sky the spot
// sees (`gi_open`), by the strength; the sun's term, the lamps and the glow as
// they were.
//
// Bounce Light (mode 2): the PS2's light dropped whole, as the look test's
// (`look.wgsl`): the fragment's colour (the texel times the layer's tint,
// the sRGB curve taken off) times the sun (its ray traced here, at the
// fragment's own normal), the point lights (the game's falloff) and what the
// trace gathered (the sky and one bounce of the sun, the sky and a lamp off
// whatever the rays met), and the glow; scaled by the exposure and put
// through the same filmic curve.
//
// Bounce Light's dark places (`rt::Dark`, the options' Dark Places), from
// the shares the trace gathered beside the light (`gi_dark`: r its ray ran a
// few steps clear, g up and met nothing, b went up): Painted Fill keeps the
// PS2's painted light (as Sky Light's, less the glow) as a fill where the
// spot sees no sky overhead, by the share of its rays that ran clear (the
// look test's B: `look.wgsl`'s fill); Torches Only boosts the lamps
// (`rt::Gi::dark`, their strength and reach in the uniform: `gi_boost`) and
// raises the exposure (`gi_exposure`) as far as the eye is indoors, the
// look test's A (which boosted them in its dark scenes alone).

@group(3) @binding(10) var gi_irr: texture_2d<f32>;
@group(3) @binding(11) var gi_dark: texture_2d<f32>;

fn gi_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

// Last frame's traced light at the fragment, and its dark places' shares.
struct GiTaps {
    light: vec4<f32>,
    shares: vec4<f32>,
};

// Last frame's traced light at the fragment: rgb, and w 1 where it was found
// (0: none to read).
fn gi_fetch(i: LitOut) -> vec4<f32> {
    return gi_taps(i, false).light;
}

// `gi_fetch`, and with `both` the dark places' shares by the same taps
// (w 1 where found).
fn gi_taps(i: LitOut, both: bool) -> GiTaps {
    var out: GiTaps;
    out.light = vec4<f32>(0.0);
    out.shares = vec4<f32>(0.0);
    if (sun.gi.w < 0.5) {
        return out;
    }
    let q = sun.prev * vec4<f32>(i.rel + sun.moved.xyz, 1.0);
    if (q.w <= 1e-4) {
        return out;
    }
    let uv = (q.xy / q.w) * vec2<f32>(0.5, -0.5) + 0.5;
    if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) {
        return out;
    }
    // a texel stands for the frame's pixel at its middle (`rtgi.wgsl`'s
    // `texel_at`): the frame's size, the pixels a texel
    let s = sun.gi_size.z;
    let size = ceil(sun.gi_size.xy / s);
    let f = (uv * sun.gi_size.xy - 0.5 * s - 0.5) / s;
    let b = floor(f);
    let t = f - b;
    let last = vec2<i32>(size) - vec2<i32>(1);
    let tolerance = 0.03 * q.w + 0.1;
    var own = vec3<f32>(0.0);
    var own_s = vec3<f32>(0.0);
    var own_w = 0.0;
    var any_ = vec3<f32>(0.0);
    var any_s = vec3<f32>(0.0);
    var any_w = 0.0;
    for (var k = 0; k < 4; k++) {
        let o = vec2<i32>(k & 1, k >> 1u);
        let at = clamp(vec2<i32>(b) + o, vec2<i32>(0), last);
        let v = textureLoad(gi_irr, at, 0);
        if (v.w <= 0.0) {
            continue;
        }
        var s = vec3<f32>(0.0);
        if (both) {
            s = textureLoad(gi_dark, at, 0).rgb;
        }
        let near = select(1.0 - t, t, o == vec2<i32>(1));
        let wb = near.x * near.y + 1e-4;
        any_ += v.rgb * wb;
        any_s += s * wb;
        any_w += wb;
        let e = abs(v.w - q.w) / tolerance;
        let wd = wb * max(1.0 - e, 0.0);
        own += v.rgb * wd;
        own_s += s * wd;
        own_w += wd;
    }
    if (own_w > 1e-5) {
        out.light = vec4<f32>(own / own_w, 1.0);
        out.shares = vec4<f32>(own_s / own_w, select(0.0, 1.0, both));
    } else if (any_w > 0.0) {
        out.light = vec4<f32>(any_ / any_w, 1.0);
        out.shares = vec4<f32>(any_s / any_w, select(0.0, 1.0, both));
    }
    return out;
}

// The eye (`rtgi.wgsl`'s `adapt`, kept in the shares texture's eye row): r
// how far it is indoors, g the frame's darkness now, b the light it has come
// to; nothing yet, none.
fn gi_eye_texel() -> vec4<f32> {
    if (sun.gi_size.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    return textureLoad(gi_dark, vec2<i32>(0, i32(sun.gi_size.w)), 0);
}

// How far the eye is indoors: 0 outdoors or nothing yet.
fn gi_eye() -> f32 {
    return clamp(gi_eye_texel().r, 0.0, 1.0);
}

// How dark the spot is from its shares (`rtgi.wgsl`'s `dark_of`): 1 where
// no ray up met the sky, 0 from 0.4 of them; nothing read, the eye's.
fn gi_dark_of(s: vec4<f32>) -> f32 {
    if (s.w <= 0.0) {
        return gi_eye();
    }
    let seen = select(0.0, s.g / s.b, s.b > 0.02);
    return 1.0 - smoothstep(0.0, 0.4, seen);
}

// Bounce Light's exposure: the knob's (`Look::exposure`); with the torches
// (`Gi::indoor`, the uniform's balance.w, the most) the eye's own indoors,
// its key over the light it has come to (`Gi::key`, scales.w: a room its
// lantern lights stays near the knob's, one a far torch lights goes to the
// most), as far as the eye is indoors.
fn gi_exposure() -> f32 {
    if (sun.balance.w <= 0.0) {
        return sun.look.z;
    }
    let e = gi_eye_texel();
    var inside = sun.balance.w;
    if (e.b > 0.0) {
        inside = clamp(sun.scales.w / e.b, sun.look.z, sun.balance.w);
    }
    return mix(sun.look.z, inside, clamp(e.r, 0.0, 1.0));
}

// Sky Light's share of the sky the spot sees (`rtgi.wgsl`: r the open
// share of the rays toward the sky, g how many there were), 1 where none
// went toward it (a ceiling's underside) or nothing was found.
fn gi_open(g: vec4<f32>) -> f32 {
    if (g.w <= 0.0 || g.g < 0.02) {
        return 1.0;
    }
    return clamp(g.r / g.g, 0.0, 1.0);
}

// Sky Light: the painted light (the vertex's light less the layer's glow)
// times the sky's share, by the strength.
fn gi_base(i: LitOut) -> vec3<f32> {
    // Bounce's texture holds light, not the sky's share: a layer that still
    // takes `shade` there (Improved Water's) keeps its painted light
    if (sun.gi.x > 1.5) {
        return i.base.rgb;
    }
    let g = gi_fetch(i);
    if (g.w <= 0.0) {
        return i.base.rgb;
    }
    let v = mix(1.0, gi_open(g), sun.gi.y);
    let e = layer.emissive.rgb;
    return max(i.base.rgb - e, vec3<f32>(0.0)) * v + e;
}

// The sun's visibility at `x` (the structure's space) for a surface facing
// `n` (its ray, toward the sun's middle): none while the sun is down; past
// where Sun Shadows end (the fog), unshadowed as theirs.
fn gi_sun(i: LitOut, x: vec3<f32>, n: vec3<f32>) -> f32 {
    if (sun.params.x <= 0.0) {
        return 0.0;
    }
    let l = -frame.sun_dir.xyz;
    if (dot(n, l) <= 0.0) {
        return 0.0;
    }
    let d = i.misc.y;
    if (d >= sun.params.z) {
        return 1.0;
    }
    var t = rt_trace(x, l, 0.01, sun.params.w);
    if (t >= 0.0 && t < RT_NEAR) {
        t = rt_trace(x, l, RT_NEAR, sun.params.w);
    }
    if (t < 0.0) {
        return 1.0;
    }
    return smoothstep(sun.params.y, sun.params.z, d);
}

// The point lights at the fragment (the game's falloff and cosine, every
// light: the bake that held the fixed ones is dropped), in linear light;
// each stopped by what stands before it while Light Shadows are on
// (`rt_lamp`, a ray to it).
fn gi_points(i: LitOut, n: vec3<f32>) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    let reach = max(gi_boost(sun.zenith.w), 0.01);
    // the screen's tiles hold the lights by their own reach: past it, all
    var mask = tile_mask(i);
    if (reach > 1.0 && lights.count.x > 0u) {
        mask = 0xFFFFFFFFu;
    }
    for (var j = 0u; j < min(lights.count.x, 16u) && mask != 0u; j++) {
        if ((mask & (1u << j)) == 0u) {
            continue;
        }
        let p = lights.l[j];
        let l = p.at.xyz - i.rel;
        let d2 = dot(l, l);
        let range = p.at.w * reach;
        if (d2 >= range * range || d2 <= 1e-6) {
            continue;
        }
        let d = sqrt(d2);
        var c = max(dot(l, n) / d, 0.0);
        if (layer.flags.w > 0.5) {
            c = 0.15;
        }
        if (c <= 0.0) {
            continue;
        }
        s += gi_lin(p.color.rgb) * ((1.0 - d / range) * c * rt_lamp(j, i, n));
    }
    return s * gi_boost(sun.scales.y);
}

// A lamps' knob (their strength or reach) with the torches (`Gi::indoor`,
// balance.w): theirs as far as the eye is indoors, the game's (1) under the
// open sky, as the look test boosted them in its dark scenes alone.
fn gi_boost(v: f32) -> f32 {
    if (sun.balance.w <= 0.0) {
        return v;
    }
    return mix(1.0, v, gi_eye());
}

// Narkowicz's fit of the ACES curve, then the sRGB curve back on.
fn gi_tone(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    let t = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(t, vec3<f32>(1.0 / 2.2));
}

// What `lit_fragment` takes in place of `tinted(texel) * shade(i, baked)`
// (before its fog). `gn_raw`: the triangle's own normal, from the
// position's derivatives.
fn gi_colour(i: LitOut, texel: vec3<f32>, baked: bool, gn_raw: vec3<f32>) -> vec3<f32> {
    let debug = u32(sun.gi.z);
    if (debug == 2u) {
        // the trace's raw hits (`rtgi.wgsl`'s debug view 2)
        let g = gi_fetch(i);
        return select(vec3<f32>(1.0, 0.0, 1.0), clamp(g.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), g.w > 0.0);
    }
    if (sun.gi.x < 1.5) {
        if (debug == 1u) {
            let g = gi_fetch(i);
            return select(vec3<f32>(1.0, 0.0, 1.0), vec3<f32>(gi_open(g)), g.w > 0.0);
        }
        // lit.wgsl's own (`rt::COLOUR`): full at most, HDR's past it softly
        let light = shade(i, baked);
        var rgb = texel * min(light, vec3<f32>(1.0));
        if (hdr_on()) {
            rgb = hdr_add(rgb, texel * max(light - vec3<f32>(1.0), vec3<f32>(0.0)));
        }
        return rgb;
    }
    let albedo = gi_lin(texel);
    // the fragment's normal toward the eye (a leaf seen from behind); the
    // triangle's own where the vertex's is far from it (a baked part's,
    // which the PS2 never lit by its normals). A plant's (no normal) is up
    // wherever the eye is, as `VIRStrip6` lit it alike from every side:
    // turned toward the eye, it was down above the eye's height, and every
    // plant lost the sun above a line across the screen at the horizon
    let plant = layer.flags.w > 0.5;
    var n = vec3<f32>(0.0, 1.0, 0.0);
    let len = length(i.nrm);
    if (!plant && len > 0.0) {
        n = i.nrm / len;
    }
    let v = -normalize(i.rel);
    if (!plant && dot(n, v) < 0.0) {
        n = -n;
    }
    var gn = n;
    if (dot(gn_raw, gn_raw) > 1e-20) {
        gn = normalize(gn_raw);
        if (dot(gn, v) < 0.0) {
            gn = -gn;
        }
    }
    if (layer.flags.w < 0.5 && dot(n, gn) < 0.5) {
        n = gn;
    }
    let dist = i.misc.y;
    let x = i.rel + sun.eye_off.xyz + n * (0.03 + dist * 0.0012);
    var direct = vec3<f32>(0.0);
    let l = -frame.sun_dir.xyz;
    let c = max(dot(n, l), 0.0);
    if (c > 0.0) {
        direct = gi_lin(frame.sun.rgb) * sun.scales.x * (c * gi_sun(i, x, n));
    }
    direct += gi_points(i, n);
    let fill_on = sun.horizon.w > 0.0;
    let taps = gi_taps(i, fill_on || debug == 3u);
    let g = taps.light;
    // nothing to read (just come into view at the frame's edge): the sky's
    // light from overhead, dimmed
    var indirect = select(sun.zenith.rgb * sun.look.w * 0.3, g.rgb, g.w > 0.0);
    let exposure = gi_exposure();
    if (debug == 1u) {
        return gi_tone(indirect * sun.balance.rgb * exposure);
    }
    if (debug == 3u) {
        // the dark places: red the share of rays that ran clear, green the
        // sky seen overhead, blue how far the eye is indoors
        let s = taps.shares;
        return select(vec3<f32>(1.0, 0.0, 1.0), vec3<f32>(s.r, select(0.0, s.g / s.b, s.b > 0.02), gi_eye()), s.w > 0.0);
    }
    if (debug == 4u) {
        // the eye's texel as it is (red indoors, green the frame's darkness
        // now, blue the light it has come to), and its exposure over 10
        let e = gi_eye_texel();
        return select(vec3<f32>(e.r, e.g, e.b), vec3<f32>(exposure / 10.0), i.misc.y < 30.0);
    }
    // Painted Fill: the painted light where the sky is not seen, by how
    // open the spot is (nothing read: open, as dark as the eye's)
    var fill = vec3<f32>(0.0);
    if (fill_on) {
        let s = taps.shares;
        let open = select(1.0, s.r, s.w > 0.0);
        fill = gi_lin(max(i.base.rgb - layer.emissive.rgb, vec3<f32>(0.0))) * (sun.horizon.w * open * gi_dark_of(s));
    }
    let glow = gi_lin(layer.emissive.rgb) * sun.scales.z;
    let radiance = albedo * (direct + indirect + glow + fill);
    return gi_tone(radiance * sun.balance.rgb * exposure);
}
