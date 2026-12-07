//! A render bundle that uses a buffer the device refused to make is `None`,
//! the device taken as lost and the game told, never wgpu's panic (Noro's
//! crash report 4178, 2026-12-07, an RTX 3070: "Error in
//! RenderBundleEncoder::finish ... In a set_vertex_buffer command Buffer with
//! 'group vertices' label is invalid"; Meowelle's 4086 of 12-05 the "group
//! indices"). A refusal on a device being recovered, or a recovery's, reaches
//! no handler that stops the frame, so the bundle is where it shows. The
//! controls: wgpu's own `finish` panics with those words, and a bundle of a
//! buffer the device made is made and tells nothing. Its own test binary: the
//! game's `LostCatch` is set once a process. Needs a GPU adapter (any
//! backend); without one it says so and passes.

static TOLD: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

fn gpu() -> Option<wgpu::Device> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    Some(pollster::block_on(adapter.request_device(&Default::default())).unwrap().0)
}

fn encoder(device: &wgpu::Device) -> wgpu::RenderBundleEncoder<'_> {
    device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor {
        label: Some("test"),
        color_formats: &[Some(wgpu::TextureFormat::Rgba8Unorm)],
        depth_stencil: None,
        sample_count: 1,
        multiview: None,
    })
}

/// A vertex buffer: `refused`, one past the device's largest (the device
/// refuses it, under a scope here, as `gpulost` lets a recovery's refusal
/// go), else one it makes.
fn vertices(device: &wgpu::Device, refused: bool) -> wgpu::Buffer {
    let size = if refused { device.limits().max_buffer_size.saturating_add(wgpu::COPY_BUFFER_ALIGNMENT) } else { 64 };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let b = device.create_buffer(&wgpu::BufferDescriptor { label: Some("group vertices"), size, usage: wgpu::BufferUsages::VERTEX, mapped_at_creation: false });
    let e = pollster::block_on(scope.pop());
    assert_eq!(e.is_some(), refused, "the device refused it: {e:?}");
    b
}

fn with(device: &wgpu::Device, buffer: &wgpu::Buffer) -> Option<wgpu::RenderBundle> {
    let mut e = encoder(device);
    e.set_vertex_buffer(0, buffer.slice(..));
    render::finish_bundle(device, e, "test")
}

#[test]
fn a_bundle_of_a_refused_buffer_is_none_and_the_device_taken_as_lost() {
    let Some(device) = gpu() else { return };
    // the control: wgpu's own finish panics with the crash's words
    let bad = vertices(&device, true);
    let raw = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut e = encoder(&device);
        e.set_vertex_buffer(0, bad.slice(..));
        e.finish(&wgpu::RenderBundleDescriptor { label: None });
    }));
    let text = raw.expect_err("wgpu's finish with an invalid buffer panics");
    let text = text.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(text.contains("'group vertices' label is invalid"), "the crash's words: {text}");
    assert!(render::is_refused_panic(&text) && !render::is_lost_panic(&text));

    render::set_lost_catch(render::LostCatch {
        caught: |f| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
        },
        lost: |why| *TOLD.lock().unwrap() = why.to_string(),
    });
    // the control: a buffer the device made
    let good = vertices(&device, false);
    assert!(with(&device, &good).is_some(), "the control: made");
    assert!(TOLD.lock().unwrap().is_empty(), "the control: nothing told");
    assert!(!render::device_lost(&device));

    assert!(with(&device, &bad).is_none(), "caught, no panic");
    let told = TOLD.lock().unwrap().clone();
    assert!(told.contains("refused") && told.contains("'group vertices' label is invalid"), "the game told why: {told}");
    assert!(render::device_lost(&device), "taken as lost from then: the recovery makes every object again");
    assert!(with(&device, &good).is_none(), "nothing more made on it");
    render::set_lost_device(0);
}
