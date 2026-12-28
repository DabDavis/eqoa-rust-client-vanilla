// Advanced Weather with no shadows to read, after tempest.wgsl.
fn sun_seen(rel: vec3<f32>, far: f32) -> f32 {
    return 1.0;
}

fn lamp_seen(at: vec3<f32>, dir: vec3<f32>, far: f32, k: u32) -> f32 {
    return 1.0;
}

fn mirror(at: vec3<f32>, dir: vec3<f32>, start: f32) -> vec4<f32> {
    return mirror_on_frame(at, dir, start);
}
