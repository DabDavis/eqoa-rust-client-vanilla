// Traced Reflections (the options' Extended > Graphics > Lighting, with Ray
// Tracing and Improved Water: `rt::reflect`). Appended to Improved Water's
// lit layer over the traced receivers' text, whose structure gives a hit's
// vertices back (`water::traced_source`, `rt::vertex_return`); this file's
// `water_traced_reflection` stands in for water.wgsl's screen-space ray
// (`water_scene_reflection`), with the same gate, mix and sky.
//
// One ray goes along the mirrored view from a point a little over the
// water, through the world's acceleration structure (its instances relative
// to an origin near the eye: `sun.eye_off`), to what it meets first; a
// cutout's texel that fails its alpha test lets it through, as the sun's
// rays. What it meets is coloured two ways:
// - where this frame's opaque copy shows that very point (on the frame, in
//   front of whatever else is there), that pixel: the game's own texture and
//   light, fog and all, as the screen-space ray took it;
// - elsewhere (off the frame, behind the eye, hidden behind something), its
//   colour from the table (`rt::Geo`: its texture's mean times its tint,
//   in linear light) lit as the strip programs light a surface without its
//   bake: the zone's ambient and its glow, the sun over the normal its hit's
//   vertices make where the sun's own ray from there gets through, and the
//   scene's lights in reach (unshadowed); then the fog of its distance from
//   the eye, as the copy's pixel has.
// Near the frame's edge the two are blended. A ray that meets nothing before
// the fog has taken all gives none, and the sky stays.

// How far a reflection's ray looks without fog (with it, to the fog's end).
const WATER_RT_REACH: f32 = 400.0;

// A linear colour (the table's) as the game's colours are, near enough.
fn water_rt_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

// The fog the game gives a point at `rel` (less the eye): 1 none, 0 all.
fn water_rt_fog(rel: vec3<f32>) -> f32 {
    let w = (frame.view_proj * vec4<f32>(rel, 1.0)).w;
    let fog = clamp((frame.fog.y - w) / max(frame.fog.y - frame.fog.x, 0.001), 0.0, 1.0);
    return storm_fog(fog, rel);
}

// The table's colour of the hit at `rel` (less the eye) facing `n`, lit as
// the strip programs light a surface without its bake (`albedo` linear,
// `glow` the material's, added to the light as its emissive is).
fn water_rt_lit(rel: vec3<f32>, n: vec3<f32>, albedo: vec3<f32>, glow: vec3<f32>) -> vec3<f32> {
    var light = frame.ambient.rgb + glow;
    let l = -frame.sun_dir.xyz;
    let k = dot(n, l);
    if (k > 0.0 && dot(frame.sun.rgb, frame.sun.rgb) > 0.0) {
        var seen = 1.0;
        if (sun.params.x > 0.0) {
            let o = rel + sun.eye_off.xyz + n * 0.05;
            if (rt_trace(o, l, 0.01, sun.params.w) >= 0.0) {
                seen = 1.0 - sun.params.x;
            }
        }
        light += frame.sun.rgb * k * seen;
    }
    for (var j = 0u; j < min(lights.count.x, 16u); j++) {
        let p = lights.l[j];
        let v = p.at.xyz - rel;
        let d2 = dot(v, v);
        if (d2 >= p.at.w * p.at.w || d2 <= 0.0) {
            continue;
        }
        light += p.color.rgb * listed_term(v, d2, abs(p.color.w), n);
    }
    return water_rt_srgb(albedo) * clamp(light, vec3<f32>(0.0), vec3<f32>(1.0));
}

// The scene reflected from `rel` along `dir` (normal `n`), `d` the water's
// distance: rgb, and a its share (0: none found; the sky stays), as
// `water_scene_reflection`'s.
fn water_traced_reflection(rel: vec3<f32>, n: vec3<f32>, dir: vec3<f32>, d: f32) -> vec4<f32> {
    if (dir.y <= 0.01) {
        return vec4<f32>(0.0);
    }
    // past where the fog takes all, nothing to see but the fog's colour
    var reach = WATER_RT_REACH;
    if (frame.fog_color.w > 0.5 && frame.fog.w < 0.5) {
        reach = clamp(frame.fog.y - d, 1.0, WATER_RT_REACH);
    }
    let start = rel + n * (0.04 + d * 0.001);
    var rq: ray_query<vertex_return>;
    // with Character Reflections' mirror drawn, the characters are its (the
    // models' instances, all but `rt::STILL`, left out of the ray)
    let mask = select(0xFFu, 1u, water.mirror.y > 0.5);
    rayQueryInitialize(&rq, sun_tlas, RayDesc(0u, mask, 0.02, reach, start + sun.eye_off.xyz, dir));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let c = rayQueryGetCommittedIntersection(&rq);
    // the debug view (`rt::reflect_debug`, strong enough to show
    // through the Fresnel share): magenta nothing met, blue the frame's own
    // pixel, green the table's colour
    let debug = sun.lamps.z != 0u;
    if (c.kind == RAY_QUERY_INTERSECTION_NONE) {
        return select(vec4<f32>(0.0), vec4<f32>(8.0, 0.0, 8.0, 1.0), debug);
    }
    let hit = start + dir * c.t;
    water_scene_t = c.t;
    // the copy's pixel where it shows the hit: on the frame and the nearest
    // there (its point the hit, within a little that grows with distance)
    var sure = 0.0;
    var copied = vec3<f32>(0.0);
    if (water.sky.w > 0.5) {
        let q = water_project(frame.view_proj * vec4<f32>(hit, 1.0));
        if (q.w > 0.5 && all(q.xy > vec2<f32>(0.0)) && all(q.xy < vec2<f32>(1.0))) {
            let z = water_depth_at(q.xy);
            let seen = water_point(q.xy, z);
            if (z < 0.999999 && length(seen - hit) < 0.3 + length(hit) * 0.01) {
                let edge = min(min(q.x, 1.0 - q.x), min(q.y, 1.0 - q.y));
                sure = smoothstep(0.0, 0.04, edge);
                // the copy fills the top left of its texture (`water.rs`)
                let at = q.xy * water.size.zw / vec2<f32>(textureDimensions(water_scene));
                copied = textureSampleLevel(water_scene, water_sampler, at, 0.0).rgb;
            }
        }
    }
    if (debug) {
        return vec4<f32>(mix(vec3<f32>(0.0, 8.0, 0.0), vec3<f32>(0.0, 0.0, 8.0), sure), 1.0);
    }
    if (sure >= 1.0) {
        return vec4<f32>(copied, 1.0);
    }
    // the table's colour, lit: its normal from the hit's vertices (in the
    // bottom level's space, the baked placement's own transform applied
    // already: `look.wgsl`), turned to face the ray
    var albedo = vec3<f32>(0.3);
    var glow = vec3<f32>(0.0);
    if (c.instance_custom_data < 0xFFFFFFu) {
        let g = rt_geo[c.instance_custom_data + c.geometry_index];
        albedo = g.color.rgb;
        glow = unpack4x8unorm(g.emissive).rgb;
    }
    let p = getCommittedHitVertexPositions(&rq);
    let local = cross(p[1] - p[0], p[2] - p[0]);
    var hn = -dir;
    // its length checked once placed too: a sliver's unit is no number on
    // an AMD Radeon (`rtgi.wgsl`'s `placed_normal`)
    let placed = c.object_to_world * vec4<f32>(local, 0.0);
    let len2 = dot(placed, placed);
    if (dot(local, local) > 1e-20 && len2 > 1e-20 && len2 < 1e30) {
        hn = placed * inverseSqrt(len2);
        if (dot(hn, dir) > 0.0) {
            hn = -hn;
        }
    }
    var lit = water_rt_lit(hit + hn * 0.02, hn, albedo, glow);
    if (frame.fog_color.w > 0.5) {
        lit = mix(fog_rgb(hit), lit, water_rt_fog(hit));
    }
    return vec4<f32>(mix(lit, copied, sure), 1.0);
}
