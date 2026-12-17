// Improved Water's layer with Dynamic Lighting: appended to the lit module's
// text (lit.wgsl's, or Sun Shadows' or Light Shadows' receivers', whose
// `shade` takes their maps) and water.wgsl, then `water_sun_seen` for that
// module (`water.rs`). vs_lit is the vertex stage, unchanged; the light is
// `shade`'s over the rippled normal.

fn lit_water_fragment(i: LitOut, baked: bool) -> vec4<f32> {
    let dx = dpdx(i.rel);
    let dy = dpdy(i.rel);
    let face = cross(dx, dy);
    let ripples = water_ripples(i.uv, i.rel, dx.xz, dy.xz);
    let texel = water_texel(ripples.uv);
    let below = water_floor(i.clip.xy);
    let alpha = water_alpha(texel.a * layer.tint.a, i.rel, below);
    var j = i;
    if (i.rel.y <= 0.02) {
        j.nrm = water_normal(face, ripples.slope);
        j.base.w = mix(i.base.w, water_daylight(i.base.w), water_join(i.rel, face));
    }
    // the light full at most, and with HDR Lighting what is past full added
    // softly (lit.wgsl's `lit_fragment`)
    let t = tinted(texel.rgb);
    let light = shade(j, baked, flat_surface());
    var rgb = t * min(light, vec3<f32>(1.0));
    if (hdr_on()) {
        rgb = hdr_add(rgb, t * max(light - vec3<f32>(1.0), vec3<f32>(0.0)));
    }
    rgb = water_colour(rgb, i.rel, face, ripples.slope, water_sun_seen(j, normalize(j.nrm + vec3<f32>(0.0, 0.00001, 0.0))), below, i.misc.x);
    // Character Reflections: the reflection, glints and foam
    // over the water and what shows through it
    let lay = water_surface(rgb, alpha);
    rgb = lay.rgb;
    if (frame.fog_color.w > 0.5) {
        rgb = mix(fog_rgb(i.rel), rgb, storm_fog(i.misc.x, i.rel));
    }
    return vec4<f32>(rgb, lay.a);
}

@fragment
fn fs_lit_water(i: LitOut) -> @location(0) vec4<f32> {
    return lit_water_fragment(i, false);
}

@fragment
fn fs_lit_water_baked(i: LitOut) -> @location(0) vec4<f32> {
    return lit_water_fragment(i, true);
}
