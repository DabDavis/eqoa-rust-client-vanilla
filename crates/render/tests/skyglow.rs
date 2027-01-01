//! Improved Sky's band of far stars (`skyglow.wgsl`) over the night's own
//! colour: it is faint, and it has no hard edges (Live petition 8366: "hard
//! edges and also very strong"). A target keeps 256 steps a channel, so a
//! glow this faint showed as flat blotches, each with an outline. Needs a GPU
//! adapter; without one it says so and passes.

use glam::{Mat4, Vec3};
use render::skyglow::{SkyLook, set_look};
use render::{Renderer, View};

const SIZE: (u32, u32) = (480, 360);
/// The night's colour in the game, clear.
const NIGHT: Vec3 = Vec3::new(18.0 / 255.0, 0.0, 50.0 / 255.0);

#[test]
fn the_band_of_far_stars_is_faint_and_has_no_edges() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    // toward the band where it stands highest
    let pole = Vec3::new(0.42, 0.55, -0.72).normalize();
    let top = (Vec3::Y - pole * pole.y).normalize();
    let sky = glam::camera::rh::proj::directx::perspective(50f32.to_radians(), SIZE.0 as f32 / SIZE.1 as f32, 0.1, 100.0) * glam::camera::rh::view::look_at_mat4(Vec3::ZERO, top, pole.cross(top));
    let view = View { clear: NIGHT, sky_view_proj: Some(sky), sun: Vec3::ZERO, ambient: Vec3::splat(0.1), fog: None, ..View::daylight(Mat4::IDENTITY) };
    let mut shot = |band: f32, clear: f32| {
        set_look(Some(SkyLook { sky: NIGHT, to_sun: Vec3::new(0.3, -0.9, 0.1).normalize(), sun: Vec3::ZERO, strength: 1.0, clear, band }));
        let px = render::capture(&device, &queue, &mut r, SIZE.0, SIZE.1, &view, &[], None);
        set_look(None);
        px
    };
    let (with, none) = (shot(1.0, 1.0), shot(0.0, 1.0));
    let blue = |px: &[u8], x: usize, y: usize| px[(y * SIZE.0 as usize + x) * 4 + 2] as f32;
    // what the band adds to a square of 8 pixels
    let more = |bx: usize, by: usize| (0..64).map(|k| blue(&with, bx * 8 + k % 8, by * 8 + k / 8) - blue(&none, bx * 8 + k % 8, by * 8 + k / 8)).sum::<f32>() / 64.0;
    let (w, h) = (SIZE.0 as usize / 8, SIZE.1 as usize / 8);
    let all: Vec<f32> = (0..w * h).map(|k| more(k % w, k / w)).collect();
    let most = all.iter().copied().fold(0.0, f32::max);
    // of the squares of 4 the band is in, those of one colour: a dithered one is
    // that only near a whole step
    let mut squares = (0, 0);
    for k in 0..w * h {
        if all[k] < 1.0 {
            continue;
        }
        for q in 0..4 {
            let (x, y) = (k % w * 8 + q % 2 * 4, k / w * 8 + q / 2 * 4);
            let first = blue(&with, x, y);
            squares.0 += 1;
            squares.1 += (0..16).all(|p| blue(&with, x + p % 4, y + p / 4) == first) as usize;
        }
    }
    let flat = squares.1 as f32 / squares.0 as f32;
    println!("at most +{most:.1} of 255; {:.0}% of its {} squares of one colour", flat * 100.0, squares.0);
    assert!(squares.0 > 800, "the control: the band is there: {}", squares.0);
    assert!(most > 2.0 && most < 5.0, "it is faint: {most}");
    assert!(flat < 0.25, "flat blotches with edges: {flat}");
}
