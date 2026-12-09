// The look test (`rt::Look`, the shot tool's EQOA_LOOK; never a player's):
// the world's light path traced in place of the strip programs'. Appended
// after sunrt.wgsl in the traced receivers (`rt::look_wgsl`), whose
// `lit_fragment` takes its light from `look_shade` here.
//
// The PS2's light is dropped whole: the baked vertex colours (a zone's
// lighting, painted into its vertices), the ambient and the instances'
// static light. What a fragment shows instead is its colour (the texel times
// the layer's tint, the sRGB curve taken off) times the light that reaches it:
//
//   - the sun, a ray toward it (a little jittered over its disc: soft edges);
//   - the point lights (the fires, the lamps, the personal light: the
//     Dynamic Lighting list), each with a ray toward it, at the game's
//     falloff (1 − d/range) and the cosine;
//   - the sky and everything the light bounced off: `paths` cosine-weighted
//     paths of up to `bounces` bounces through the acceleration structure.
//     At each surface a path hits it takes that surface's mean colour
//     (`rt::Surface`, the table's), its glow, and the sun and one point
//     light again; a path that leaves the world takes the sky's colour (the
//     frame's clear colour overhead, the fog's at the horizon);
//   - the material's glow (emissive), its own light.
//
// The sum is scaled by the exposure, put through a filmic curve (ACES, the
// Narkowicz fit) and the sRGB curve back on, and the game's fog mixed over
// it as before. One frame is noisy; the shot tool averages many.

const LK_PI: f32 = 3.14159265;

var<private> lk_state: u32;

fn lk_pcg(v: u32) -> u32 {
    let s = v * 747796405u + 2891336453u;
    let w = ((s >> ((s >> 28u) + 4u)) ^ s) * 277803737u;
    return (w >> 22u) ^ w;
}

fn lk_rand() -> f32 {
    lk_state = lk_pcg(lk_state);
    return f32(lk_state >> 8u) * (1.0 / 16777216.0);
}

fn lk_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

// Two directions square to `n` and to each other.
fn lk_basis(n: vec3<f32>) -> mat2x3<f32> {
    let t = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.9);
    let b1 = normalize(cross(n, t));
    return mat2x3<f32>(b1, cross(n, b1));
}

// A direction about `n`, cosine weighted.
fn lk_cosine(n: vec3<f32>) -> vec3<f32> {
    let u1 = lk_rand();
    let u2 = lk_rand();
    let r = sqrt(u1);
    let phi = 2.0 * LK_PI * u2;
    let b = lk_basis(n);
    return normalize(b[0] * (r * cos(phi)) + b[1] * (r * sin(phi)) + n * sqrt(max(0.0, 1.0 - u1)));
}

// The sky's light from direction `d`: the clear colour overhead, the fog's
// at the horizon, and below it half the horizon's (the far ground).
fn lk_sky(d: vec3<f32>) -> vec3<f32> {
    let up = d.y;
    var c = mix(sun.horizon.rgb, sun.zenith.rgb, smoothstep(0.0, 0.6, up));
    if (up < 0.0) {
        c = sun.horizon.rgb * 0.5;
    }
    return c * sun.look.w;
}

// The glow a table entry keeps (RGB8), in linear light.
fn lk_glow(e: u32) -> vec3<f32> {
    return lk_lin(unpack4x8unorm(e).rgb);
}

struct LookHit {
    hit: bool,
    t: f32,
    // the triangle's own normal, turned to face the ray
    n: vec3<f32>,
    albedo: vec3<f32>,
    glow: vec3<f32>,
};

// The nearest surface a ray from `o` along `d` meets (a cutout's texel
// passing its alpha test, `rt_solid`), with its normal from the hit's
// vertices and its colour and glow from the table.
fn lk_closest(o: vec3<f32>, d: vec3<f32>, tmax: f32) -> LookHit {
    var h: LookHit;
    h.hit = false;
    var rq: ray_query<vertex_return>;
    rayQueryInitialize(&rq, sun_tlas, RayDesc(0u, 0xFFu, 0.0, tmax, o, d));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let c = rayQueryGetCommittedIntersection(&rq);
    if (c.kind == RAY_QUERY_INTERSECTION_NONE) {
        return h;
    }
    // the vertices come back in the bottom level's space (a baked
    // placement's own transform already applied: checked, debug view 1),
    // the instance's still to apply
    let p = getCommittedHitVertexPositions(&rq);
    let local = cross(p[1] - p[0], p[2] - p[0]);
    h.albedo = vec3<f32>(0.3);
    h.glow = vec3<f32>(0.0);
    if (c.instance_custom_data < 0xFFFFFFu) {
        let g = rt_geo[c.instance_custom_data + c.geometry_index];
        h.albedo = g.color.rgb;
        h.glow = lk_glow(g.emissive);
    }
    var n = -d;
    // its length checked once placed too: a sliver's unit is no number on
    // an AMD Radeon (`rtgi.wgsl`'s `placed_normal`)
    let placed = c.object_to_world * vec4<f32>(local, 0.0);
    let len2 = dot(placed, placed);
    if (dot(local, local) > 1e-20 && len2 > 1e-20 && len2 < 1e30) {
        n = placed * inverseSqrt(len2);
        if (dot(n, d) > 0.0) {
            n = -n;
        }
    }
    h.hit = true;
    h.t = c.t;
    h.n = n;
    return h;
}

// The sun's light on a surface at `x` facing `n` (a ray toward a point of
// its disc, about half a degree across).
fn lk_sun(x: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let col = lk_lin(frame.sun.rgb) * sun.scales.x;
    if (max(col.r, max(col.g, col.b)) <= 0.0) {
        return vec3<f32>(0.0);
    }
    let s = -normalize(frame.sun_dir.xyz);
    let b = lk_basis(s);
    let a = 2.0 * LK_PI * lk_rand();
    let r = 0.0047 * sqrt(lk_rand());
    let l = normalize(s + b[0] * (r * cos(a)) + b[1] * (r * sin(a)));
    let c = dot(n, l);
    if (c <= 0.0) {
        return vec3<f32>(0.0);
    }
    if (rt_trace(x, l, 0.0, sun.params.w) >= 0.0) {
        return vec3<f32>(0.0);
    }
    return col * c;
}

// Point light `j`'s light on a surface at `x` facing `n` (`x` in the
// structure's space, the light's relative to the eye), a ray toward it.
fn lk_point(j: u32, x: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let p = lights.l[j];
    let l = (p.at.xyz + sun.eye_off.xyz) - x;
    let d2 = dot(l, l);
    let range = p.at.w * max(sun.zenith.w, 0.01);
    if (d2 >= range * range || d2 <= 1e-6) {
        return vec3<f32>(0.0);
    }
    let d = sqrt(d2);
    let c = dot(l, n) / d;
    if (c <= 0.0) {
        return vec3<f32>(0.0);
    }
    if (rt_trace(x, l / d, 0.0, max(d - 0.05, 0.0)) >= 0.0) {
        return vec3<f32>(0.0);
    }
    return lk_lin(p.color.rgb) * sun.scales.y * ((1.0 - d / range) * c);
}

// Every point light at the fragment.
fn lk_points(x: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    var s = vec3<f32>(0.0);
    for (var j = 0u; j < min(lights.count.x, 16u); j++) {
        s += lk_point(j, x, n);
    }
    return s;
}

// One point light picked at random, for the count (a bounce's).
fn lk_one_point(x: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let k = min(lights.count.x, 16u);
    if (k == 0u) {
        return vec3<f32>(0.0);
    }
    let j = min(u32(lk_rand() * f32(k)), k - 1u);
    return lk_point(j, x, n) * f32(k);
}

// Narkowicz's fit of the ACES curve, then the sRGB curve back on.
fn lk_tone(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    let t = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(t, vec3<f32>(1.0 / 2.2));
}

// The fragment's light and colour together: what `lit_fragment` takes in
// place of `tinted(texel) * shade(i, baked)` (before its fog).
fn look_shade(i: LitOut, texel: vec3<f32>, baked: bool, gn_raw: vec3<f32>) -> vec3<f32> {
    let px = vec2<u32>(i.clip.xy);
    let seed = bitcast<u32>(sun.eye_off.w) & 0x7FFFFFu;
    lk_state = lk_pcg((px.x * 1973u) ^ lk_pcg((px.y * 9277u) ^ lk_pcg(seed * 26699u + 1u)));
    let albedo = lk_lin(texel);
    // the fragment's normal, toward the eye (a leaf seen from behind); a
    // plant's (no normal) up wherever the eye is (`gi.wgsl`'s: turned toward
    // the eye it was down above the eye's height)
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
    // the triangle's own normal (the screen's derivatives of the position),
    // toward the eye: where the vertex normal is far from it (a baked part's,
    // which the PS2 never lit by its normals), the triangle's is taken
    var gn = n;
    if (dot(gn_raw, gn_raw) > 1e-20) {
        gn = normalize(gn_raw);
        if (dot(gn, v) < 0.0) {
            gn = -gn;
        }
    }
    let vn = n;
    if (layer.flags.w < 0.5 && dot(n, gn) < 0.5) {
        n = gn;
    }
    let dist = i.misc.y;
    let x = i.rel + sun.eye_off.xyz + n * (0.03 + dist * 0.0012);
    let debug = u32(sun.scales.w);
    if (debug == 1u) {
        // the hit's normal (from its vertices) against the triangle's own: a
        // ray back into the fragment's own surface from a little above it
        let h = lk_closest(x + gn * 0.5, -gn, 2.0);
        if (!h.hit) {
            return vec3<f32>(0.0, 0.0, 1.0);
        }
        let a = abs(dot(h.n, gn));
        return select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), a > 0.9);
    }
    if (debug == 4u) {
        // the vertex normal against the triangle's: green near, red far
        return select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), dot(vn, gn) > 0.5);
    }
    if (debug == 2u) {
        let h = lk_closest(x + n * 0.5, -n, 2.0);
        return pow(select(vec3<f32>(1.0, 0.0, 1.0), h.albedo, h.hit), vec3<f32>(1.0 / 2.2));
    }
    let glow = lk_lin(layer.emissive.rgb) * sun.scales.z;
    let paths = max(u32(sun.look.x), 1u);
    let bounces = u32(sun.look.y);
    // the point lights once (no noise in them), the rest per path
    var direct = vec3<f32>(0.0);
    if (debug != 3u) {
        direct = lk_points(x, n);
    }
    var sum = vec3<f32>(0.0);
    // the fill (`rt::Look::fill`): the painted light, by the share of the
    // first bounces that run 6 units clear
    var open = 0.0;
    for (var k = 0u; k < paths; k++) {
        var l = vec3<f32>(0.0);
        if (debug != 3u) {
            l = lk_sun(x, n);
        }
        var through = vec3<f32>(1.0);
        var o = x;
        var nn = n;
        for (var b = 0u; b < bounces; b++) {
            let d = lk_cosine(nn);
            let h = lk_closest(o, d, sun.params.w);
            if (b == 0u && (!h.hit || h.t > 6.0)) {
                open += 1.0;
            }
            if (!h.hit) {
                l += through * lk_sky(d);
                break;
            }
            if (debug == 3u) {
                break;
            }
            // what it shows: its glow, and the light it sends on
            l += through * h.albedo * h.glow * sun.scales.z;
            through *= h.albedo;
            let at = o + d * h.t;
            let hx = at + h.n * (0.03 + (dist + h.t) * 0.0012);
            l += through * (lk_sun(hx, h.n) + lk_one_point(hx, h.n));
            o = hx;
            nn = h.n;
        }
        sum += l;
    }
    var fill = vec3<f32>(0.0);
    if (sun.horizon.w > 0.0) {
        fill = lk_lin(max(i.base.rgb - layer.emissive.rgb, vec3<f32>(0.0))) * sun.horizon.w * (open / f32(paths));
    }
    let radiance = albedo * (direct + sum / f32(paths) + fill) + albedo * glow;
    return lk_tone(radiance * sun.balance.rgb * sun.look.z);
}
