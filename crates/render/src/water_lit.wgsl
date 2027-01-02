// Improved Water's layer with Dynamic Lighting: appended to the lit module's
// text (lit.wgsl's, or Sun Shadows' or Light Shadows' receivers', whose
// `shade` takes their maps) and water.wgsl, then `water_sun_seen` for that
// module (`water.rs`). vs_lit is the vertex stage, unchanged; the light is
// `shade`'s over the rippled normal.

fn lit_water_fragment(i: LitOut, baked: bool) -> vec4<f32> {
    // the sheet's change a pixel (the art's UV goes by it), and the plane's
    // (the size of what is seen there)
    let sheet_x = dpdx(i.rel);
    let sheet_y = dpdy(i.rel);
    let face = cross(sheet_x, sheet_y);
    let du = dpdx(i.uv);
    let dv = dpdy(i.uv);
    let plane = water_flat(i.rel);
    let dx = dpdx(plane);
    let dy = dpdy(plane);
    let sea = water_waves(plane, dx.xz, dy.xz);
    let below = water_floor(i.clip.xy);
    // the raised sheet where the ground or a body stands before the water:
    // nothing of it shows, and nothing more is worked out
    if (below.w > 0.5 && sea.rel.y <= 0.02 && sea.rel.y < below.y) {
        discard;
    }
    let fog = water_fog(sea.rel, i.misc.x);
    let moved = water_moved_uv(sea.rel.xz - i.rel.xz, sheet_x.xz, sheet_y.xz, du, dv);
    var ripples = water_ripples(i.uv + moved, sea.rel);
    let touch = water_touched(sea.rel, sea.rel.y - plane.y);
    let small = touch.xy + water_rain(sea.rel, dx.xz, dy.xz);
    ripples.slope += sea.slope + small;
    // (none where the fog has the water)
    if (fog > 0.02) {
        ripples.slope += water_fine(sea.rel, dx.xz, dy.xz, touch.xy);
    }
    ripples.uv += (touch.xy + water_fine_slope * 0.5) * 0.02;
    let texel = water_texel(ripples.uv, sea.on, du, dv);
    water_foamed(sea.rel, below, touch.z, max(length(dx.xz), length(dy.xz)));
    let alpha = water_alpha(texel.a * layer.tint.a, sea.rel, below);
    var j = i;
    j.rel = sea.rel;
    if (i.rel.y <= 0.02) {
        j.nrm = water_normal(face, ripples.slope);
        j.base.w = mix(i.base.w, water_daylight(i.base.w), water_join(plane, face));
    }
    // the light full at most, and with HDR Lighting what is past full added
    // softly (lit.wgsl's `lit_fragment`)
    let t = tinted(texel.rgb);
    let facing = normalize(j.nrm + vec3<f32>(0.0, 0.00001, 0.0));
    water_sun_once(j, facing);
    let light = shade(j, baked, flat_surface());
    var rgb = t * min(light, vec3<f32>(1.0));
    if (hdr_on()) {
        rgb = hdr_add(rgb, t * max(light - vec3<f32>(1.0), vec3<f32>(0.0)));
    }
    water_lit = light;
    let sun_left = water_sun_seen(j, facing);
    rgb = water_glance(rgb, ripples.slope + small * 1.8, sun_left);
    rgb = water_colour(rgb, sea.rel, face, ripples.slope, sun_left, below, fog);
    // Character Reflections: the reflection, glints and foam
    // over the water and what shows through it
    let lay = water_surface(rgb, alpha);
    rgb = lay.rgb;
    if (frame.fog_color.w > 0.5) {
        let left = storm_fog(fog, sea.rel);
        rgb = mix(water_air(sea.rel, left), rgb, left);
    }
    return water_bottom(vec4<f32>(rgb, lay.a), sea.rel, water_normal(face, ripples.slope), i.clip.xy, below, sun_left, fog);
}

// vs_lit with the sheet raised for a storm's crests (`water_raise`).
@vertex
fn vs_lit_water(v: VsIn) -> LitOut {
    var o = vs_lit(v);
    let up = water_raise(-o.rel.y);
    if (up > 0.0) {
        o.rel.y += up;
        o.clip = frame.view_proj * vec4<f32>(o.rel, 1.0);
        o.ndc = o.clip.xyw;
    }
    // (from under it the surface is `undersea`'s to draw)
    if (water.weather.w > 0.5) {
        o.clip = vec4<f32>(0.0, 0.0, 2.0, 1.0);
    }
    return o;
}

@fragment
fn fs_lit_water(i: LitOut) -> @location(0) vec4<f32> {
    return lit_water_fragment(i, false);
}

@fragment
fn fs_lit_water_baked(i: LitOut) -> @location(0) vec4<f32> {
    return lit_water_fragment(i, true);
}
