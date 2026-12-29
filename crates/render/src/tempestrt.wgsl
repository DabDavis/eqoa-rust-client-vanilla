// Advanced Weather traced (`rt.rs`), after tempest.wgsl: the sun's shafts
// through the storm, the lamps' glints and the puddles' reflections by rays
// through the world's acceleration structure (its instances less an origin
// near the eye: `sun.eye_off`), as `sunrt.wgsl` and `waterrt.wgsl` trace it.
struct SunRays {
    params: vec4<f32>,
    eye_off: vec4<f32>,
};
@group(1) @binding(1) var sun_tlas: acceleration_structure;
@group(1) @binding(3) var<uniform> sun: SunRays;

struct RtGeo {
    uv: u32,
    mask: u32,
    cut: f32,
    emissive: u32,
    color: vec4<f32>,
};
@group(1) @binding(7) var<storage, read> rt_geo: array<RtGeo>;
@group(1) @binding(8) var<storage, read> rt_uv: array<vec2<f32>>;
@group(1) @binding(9) var<storage, read> rt_mask: array<u32>;

// `sunrt.wgsl`'s: whether a cutout's texel at the hit stops the ray.
fn rt_solid(c: RayIntersection) -> bool {
    if (c.instance_custom_data >= 0xFFFFFFu) {
        return true;
    }
    let g = rt_geo[c.instance_custom_data + c.geometry_index];
    if (g.mask == 0xFFFFFFFFu) {
        return true;
    }
    let t = (g.uv + c.primitive_index) * 3u;
    let b = c.barycentrics;
    let uv = rt_uv[t] * (1.0 - b.x - b.y) + rt_uv[t + 1u] * b.x + rt_uv[t + 2u] * b.y;
    let f = fract(uv);
    let x = min(u32(f.x * 64.0), 63u);
    let y = min(u32(f.y * 64.0), 63u);
    let k = y * 64u + x;
    let a = (rt_mask[g.mask + k / 8u] >> ((k % 8u) * 4u)) & 15u;
    return f32(a) * (1.0 / 15.0) >= g.cut;
}

fn rt_blocked(rel: vec3<f32>, dir: vec3<f32>, far: f32, mask: u32) -> bool {
    var rq: ray_query;
    rayQueryInitialize(&rq, sun_tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, mask, 0.02, far, rel + sun.eye_off.xyz, dir));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    return rayQueryGetCommittedIntersection(&rq).kind != RAY_QUERY_INTERSECTION_NONE;
}

fn sun_seen(rel: vec3<f32>, far: f32) -> f32 {
    if (sun.params.x <= 0.0 || u.sun_dir.w <= 0.0) {
        return 1.0;
    }
    return select(1.0, 1.0 - sun.params.x, rt_blocked(rel, -u.sun_dir.xyz, sun.params.w, 0xFFu));
}

// A lamp's glint, stopped by what stands between (not by the lamp's own
// model: the ray ends short of it).
fn lamp_seen(at: vec3<f32>, dir: vec3<f32>, far: f32, k: u32) -> f32 {
    if (far < 1.2) {
        return 1.0;
    }
    return select(1.0, 0.0, rt_blocked(at, dir, far - 1.0, 1u));
}

fn mirror(at: vec3<f32>, dir: vec3<f32>, start: f32) -> vec4<f32> {
    var rq: ray_query;
    rayQueryInitialize(&rq, sun_tlas, RayDesc(0u, 0xFFu, 0.02, 260.0, at + sun.eye_off.xyz, dir));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_solid(c)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let c = rayQueryGetCommittedIntersection(&rq);
    if (c.kind == RAY_QUERY_INTERSECTION_NONE) {
        return vec4<f32>(0.0);
    }
    let hit = at + dir * c.t;
    // the frame's own pixel where it shows that very place
    var sure = 0.0;
    var own = vec3<f32>(0.0);
    let q = project(hit);
    if (q.z > 0.0 && all(q.xy > vec2<f32>(0.0)) && all(q.xy < vec2<f32>(1.0))) {
        if (abs(view_depth(q.xy) - q.z) < 0.3 + q.z * 0.012) {
            sure = smoothstep(0.0, 0.05, min(min(q.x, 1.0 - q.x), min(q.y, 1.0 - q.y)));
            own = textureSampleLevel(scene, smooth_s, q.xy, 0.0).rgb;
        }
    }
    if (sure >= 1.0) {
        return vec4<f32>(own, 1.0);
    }
    // else its texture's mean colour, lit by the zone, the sun and the lamps
    var albedo = vec3<f32>(0.3);
    var glow = vec3<f32>(0.0);
    if (c.instance_custom_data < 0xFFFFFFu) {
        let g = rt_geo[c.instance_custom_data + c.geometry_index];
        if (dot(g.color.rgb, vec3<f32>(1.0)) > 0.0) {
            albedo = pow(clamp(g.color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
        }
        glow = unpack4x8unorm(g.emissive).rgb;
    }
    // no vertices asked for: a face looked at from below, near enough upright
    let n = normalize(vec3<f32>(-dir.x, 0.15, -dir.z) + 1e-5);
    let back = hit - dir * 0.05;
    var light = u.ambient.rgb + glow + lamps_at(back, n, 0.0); // in its own colour: no snow is drawn on it here
    let k = max(-dot(n, u.sun_dir.xyz), 0.0);
    if (k > 0.0 && dot(u.sun.rgb, vec3<f32>(1.0)) > 0.03) {
        light += u.sun.rgb * k * sun_seen(back, c.t);
    }
    var rgb = albedo * clamp(light, vec3<f32>(0.0), vec3<f32>(1.0));
    rgb = mix(u.fog_color.rgb, rgb, fog_left(hit));
    return vec4<f32>(mix(rgb, own, sure), 1.0);
}
