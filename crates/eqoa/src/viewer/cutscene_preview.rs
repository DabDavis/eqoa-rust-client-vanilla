//! An authored tour captured offscreen with the game's world, lighting and HUD renderer.
use super::{Error, Library, Renderer, Source, wgpu};
use crate::{darkzones, particles::Particles, presets::Preset, settings, stream, walker::Spawn};
use std::io::{BufWriter, Read};
use std::time::{Duration, Instant};

const SIZE: (u32, u32) = (1280, 720);
const FPS: i64 = 30;
const SETTLE_FRAMES: usize = 64;

pub fn render(
    lib: &mut Library,
    source: &mut Source,
    out: &str,
    ultra: bool,
    placement: Option<&std::path::Path>,
) -> Result<(), Error> {
    let mut data = Vec::new();
    std::io::stdin().lock().take(1025).read_to_end(&mut data)?;
    let (mut player, duration) =
        crate::cutscene::Player::for_preview(&data).ok_or("invalid cutscene on stdin")?;
    let first = player.frame(0).0.ok_or("missing initial camera")?.position;
    let Source::Walk { file, spawn, .. } = source else {
        return Err("a cutscene needs a world".into());
    };
    *spawn = Some(Spawn::ground(first.x.0, first.z.0, 0.0));
    let arena_file = lib.file_name(*file).to_owned();
    let world = darkzones::world_of_file(&arena_file);

    let (device, queue, mut renderer) = world_renderer(ultra)?;
    let mut actors = placement
        .map(|path| {
            crate::play::preview_actor::Actor::cast(
                path,
                lib,
                &mut crate::play::Gpu {
                    renderer: &mut renderer,
                    device: &device,
                    queue: &queue,
                },
                &arena_file,
            )
        })
        .transpose()?.unwrap_or_default();
    let c = settings::client();
    let gi = render::rt::gi();

    let scene = source.scene(lib);
    let (mut walker, _, mut streamer) = source
        .walker(lib, &scene)
        .ok_or("could not load the world's collision and scene data")?;
    let mut weather = crate::weather::Weather::new(lib, 0);
    let mut particles = Particles::new(&walker.scene, 0);
    let mut effects = (c.environment > 0 && crate::fx::enabled()).then(crate::fx::Fx::new);
    let mut flora = (c.flora > 0).then(crate::flora::Flora::new);
    let mut sky = Vec::new();
    let sky_start = crate::sky::upload(&mut renderer, &device, &queue, lib, &mut sky);
    let (ui, assets) = crate::play::ui_layer(&device, &queue, render::TARGET_FORMAT, lib);
    if assets.font.is_none() {
        return Err("missing the game's ArialUI font".into());
    }
    renderer.ui = Some(ui);
    let (w, h) = SIZE;
    let count = (duration * FPS + 999) / 1000;
    let mut encoder = png::Encoder::new(BufWriter::new(std::fs::File::create(out)?), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.set_animated(count as u32, 0)?;
    let mut writer = encoder.write_header()?;
    let hour = super::game_hour(None, super::Instant::now());
    let mut previous = -1;
    let mut simulation_frame = 0_i64;
    let mut peak_lights = 0;
    for index in 0..count {
        let ms = index * 1000 / FPS;
        let new_shot = index == 0 || player.cut_between(previous, ms);
        previous = ms;
        walker.eye = player.frame(ms).0.ok_or("scene ended early")?;
        let at = walker.eye_position();
        // A cut may land several zones away. Finish installing the visible world before recording it.
        let loading_since = Instant::now();
        loop {
            if let Some(first) = streamer.install(lib, &mut walker.scene) {
                particles.add_from(&walker.scene, first);
            }
            streamer.update(
                at,
                &mut walker.scene,
                lib,
                stream::Gpu {
                    renderer: &mut renderer,
                    device: &device,
                    queue: &queue,
                },
                Some(usize::MAX),
            );
            if streamer.settled(at, &walker.scene, lib) {
                break;
            }
            if loading_since.elapsed() > Duration::from_secs(30) {
                return Err(format!("arena geometry did not finish streaming at {ms} ms").into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        if let (Some(g), Some(world)) = (gi, world) {
            renderer.set_traced_light(&device, Some(darkzones::at_place(g, world, at.x, at.z)));
        }
        if renderer.character_reflections() {
            renderer.set_mirror_plane(crate::water_surfaces::surface_near(&walker.scene, at));
        }
        let (proj, view) = walker.view(w as f32 / h as f32);
        let vp = proj * view;
        let settle = if new_shot { SETTLE_FRAMES } else { 0 };
        // Warm the emitters, lamp selection, shadows and temporal GI at the new eye.
        // This clock also drives texture animation; the authored title and camera keep their own time.
        for pass in 0..=settle {
            let now = simulation_frame * 1000 / FPS;
            simulation_frame += 1;
            walker.scene.time = now;
            streamer.animate(&mut walker.scene, &renderer, &queue);
            renderer.scroll_time = Some(now as f32 / 1000.0);
            weather.frame(
                &mut walker.scene,
                None,
                &walker.eye,
                &walker.eye.position,
                now,
                hour,
            );
            let (mut frame, sky_frame) = super::lit(
                proj,
                view,
                hour,
                Some((at, &walker.scene)),
                Some(&mut weather),
            );
            let mut batches = particles.frame(&walker.scene, lib, at, vp, now);
            let world_particles = batches.len();
            for actor in &mut actors {
                batches.extend(actor.frame(lib, &renderer, &queue, &walker.eye.position, now));
            }
            if renderer.dynamic_lighting() {
                let reach = crate::lights::lamp_reach(render::rt::gi());
                let mut lamps = Vec::new();
                particles
                    .fixed
                    .keyed(&walker.scene, lib, at, now, reach, &mut lamps);
                frame.lights = Some(particles.lighting.frame(
                    lamps,
                    &batches[world_particles..],
                    &[],
                    &[],
                    at,
                    vp,
                    reach,
                    now,
                ));
                peak_lights = peak_lights.max(frame.lights.map_or(0, |l| l.len()));
            }
            if let Some(fx) = effects.as_mut() {
                fx.stream(at, &walker.scene, lib);
                fx.lod_eye = Some(walker.eye.position);
                // Fans are relative to the exact eye of their draw pass. Recovering that eye
                // from the view matrix can round differently from the authored camera position.
                fx.frame(
                    &walker.scene,
                    lib,
                    &crate::fx::camera(walker.eye.position, walker.eye.direction),
                    frame.view_proj,
                    frame.eye,
                    now,
                    hour,
                );
                fx.upload(&mut renderer, &device, &queue, lib);
            }
            if let Some(fl) = flora.as_mut() {
                let drawn = fl.frame(&mut walker.scene, &walker.eye.position, vp, &[]);
                fl.upload(&mut renderer, &device, &queue, lib, &walker.scene, &drawn);
            }
            let (sky_bb, world_bb) = weather.render(&walker.eye);
            renderer.particles_end = batches.len();
            batches.extend(world_bb);
            let textures = render::library_textures(lib);
            if let (Some(start), Some(f)) = (sky_start, &sky_frame) {
                crate::sky::update(
                    &mut renderer,
                    &device,
                    &queue,
                    &mut sky,
                    start,
                    f,
                    &textures,
                );
            }
            let draws: Vec<_> = sky
                .iter()
                .map(render::Draw::Model)
                .chain(streamer.draws())
                .chain(
                    actors
                        .iter()
                        .flat_map(|actor| actor.models())
                        .map(render::Draw::Model),
                )
                .chain(flora.iter().flat_map(|f| f.draws()))
                .chain(
                    effects
                        .iter()
                        .flat_map(|fx| fx.models())
                        .map(render::Draw::Model),
                )
                .collect();
            let ui = renderer.ui.as_mut().unwrap();
            ui.begin((w, h));
            player.draw(&mut assets.raster(ui), ms, false);
            ui.end();
            let mut rotation = view;
            rotation.w_axis = glam::Vec4::W;
            let pixels = render::capture_with_sky(
                &device,
                &queue,
                &mut renderer,
                w,
                h,
                &frame,
                &draws,
                Some((view, proj, &batches, &textures)),
                Some((rotation, proj, &sky_bb, &textures)),
            );
            if pass == settle {
                if new_shot {
                    eprintln!(
                        "cutscene at {ms} ms: {} fixed sources, {} visible lights, traced geometry {:?}",
                        particles.fixed.len(),
                        frame.lights.map_or(0, |l| l.len()),
                        renderer.ray_traced()
                    );
                }
                let next = ((index + 1) * 1000 / FPS).min(duration);
                writer.set_frame_delay((next - ms) as u16, 1000)?;
                writer.write_image_data(&pixels)?;
            }
        }
    }
    writer.finish()?;
    eprintln!("cutscene: {count} frames at {w}x{h}, peak {peak_lights} visible lights");
    Ok(())
}

/// Set the capture's graphics options before asking the GPU for its optional features.
fn world_renderer(ultra: bool) -> Result<(wgpu::Device, wgpu::Queue, Renderer), Error> {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
    // The game's Windows ray tracing path uses Vulkan. An explicit backend is respected.
    if ultra && cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none() {
        desc.backends = wgpu::Backends::VULKAN;
    }
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference:
            wgpu::PowerPreference::from_env().unwrap_or(wgpu::PowerPreference::HighPerformance),
        ..Default::default()
    }))?;
    render::rt::note_adapter(&adapter);
    if ultra {
        if !render::rt::gi_adapter(&adapter) {
            return Err(format!("Ultra requires ray tracing and traced light. {} ({:?}) cannot provide them. Select a capable GPU or explicitly use -preset current.", adapter.get_info().name, adapter.get_info().backend).into());
        }
        settings::set_client(Preset::Ultra.apply(settings::client()));
    }
    let c = settings::client();
    let gi = super::traced_gi();
    render::rt::set_wanted(c.ray_tracing);
    render::rt::set_gi(gi);
    render::rt::set_reflect(super::traced_reflect());
    let (device, queue) =
        pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter)))?;
    let mut renderer = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    super::configure_world_renderer(&mut renderer, &device, &adapter);
    renderer.set_water(&device, &queue, c.improved_water);
    renderer.set_character_reflections(c.character_reflections);
    super::image_finish(&mut renderer, true);
    renderer.curve.set(settings::curve(c.brightness));
    renderer.ao.set(super::ambient_occlusion());
    render::set_mipmaps(c.mipmaps);
    render::ui::set_text_filter(c.text);
    render::ui::set_hud_filter(c.hud);
    crate::texpack::sync_now();
    if ultra
        && !(renderer.dynamic_lighting()
            && renderer.sun_shadows()
            && renderer.light_shadows()
            && renderer.ray_tracing()
            && renderer.traced_light()
            && renderer.traced_reflections())
    {
        return Err(format!(
            "Ultra lighting could not initialize on {}: {:?}",
            adapter.get_info().name,
            renderer.refusals()
        )
        .into());
    }
    eprintln!(
        "cutscene: {} on {} ({:?}), dynamic lights {}, sun shadows {}, light shadows {}, traced light {:?}, reflections {}, HDR {}, AO {}, glow {:?}, edge smoothing {}, filtering {}x",
        if ultra { "Ultra" } else { "Current" },
        adapter.get_info().name,
        adapter.get_info().backend,
        renderer.dynamic_lighting(),
        renderer.sun_shadows(),
        renderer.light_shadows(),
        renderer.traced_light_set().map(|g| (g.mode, g.dark)),
        renderer.traced_reflections(),
        c.hdr_lighting,
        c.ambient_occlusion,
        c.glow,
        c.edge_smoothing,
        c.texture_filtering
    );
    Ok((device, queue, renderer))
}
