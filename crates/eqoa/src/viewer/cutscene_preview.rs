//! Render an authored tour offscreen with the same sampler, game font and
//! letterbox as live playback. The operator supplies the zone and local disc.
use super::{Error, Library, Renderer, Source, Vec3, lit, upload, wgpu};
use std::io::{BufWriter, Read};

pub fn render(lib: &Library, source: &Source, out: &str) -> Result<(), Error> {
    let mut data = Vec::new();
    std::io::stdin().lock().take(1025).read_to_end(&mut data)?;
    let (mut player, duration) = crate::cutscene::Player::for_preview(&data).ok_or("invalid cutscene on stdin")?;
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
        ..Default::default()
    }))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter)))?;
    let mut renderer = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    let world = source.scene(lib);
    let models = upload(&mut renderer, &device, &queue, lib, &world);
    let draws: Vec<_> = models.iter().map(render::Draw::Model).collect();
    let (ui, assets) = crate::play::ui_layer(&device, &queue, render::TARGET_FORMAT, lib);
    if assets.font.is_none() {
        return Err("missing the game's ArialUI font".into());
    }
    renderer.ui = Some(ui);

    const WIDTH: u32 = 576;
    const HEIGHT: u32 = 324;
    const FPS: i64 = 15;
    let count = (duration * FPS + 999) / 1000;
    let mut encoder = png::Encoder::new(BufWriter::new(std::fs::File::create(out)?), WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_animated(count as u32, 0)?;
    let mut writer = encoder.write_header()?;
    let mut last = Vec::new();
    for index in 0..count {
        let ms = index * 1000 / FPS;
        let (eye, _) = player.frame(ms);
        let eye = eye.ok_or("scene ended before the final frame")?;
        let at = Vec3::from(eye.position.to_array());
        let direction = Vec3::from(eye.direction.to_array());
        let view = glam::camera::rh::view::look_to_mat4(at, direction, Vec3::Y);
        let projection = crate::walker::projection_at(WIDTH as f32 / HEIGHT as f32, 6000.0, 55.0);
        let (view, _) = lit(projection, view, 10.0, None, None);
        renderer.scroll_time = Some(ms as f32 / 1000.0);
        let ui = renderer.ui.as_mut().unwrap();
        ui.begin((WIDTH, HEIGHT));
        player.draw(&mut assets.raster(ui), ms, false);
        ui.end();
        let pixels = render::capture(&device, &queue, &mut renderer, WIDTH, HEIGHT, &view, &draws, None);
        let next = ((index + 1) * 1000 / FPS).min(duration);
        writer.set_frame_delay((next - ms) as u16, 1000)?;
        if last == pixels {
            writer.set_frame_dimension(1, 1)?;
            writer.write_image_data(&pixels[..4])?;
            writer.reset_frame_dimension()?;
        } else {
            writer.write_image_data(&pixels)?;
            last = pixels;
        }
    }
    writer.finish()?;
    Ok(())
}
