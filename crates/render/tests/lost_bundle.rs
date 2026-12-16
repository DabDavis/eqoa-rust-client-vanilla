//! A render bundle on a lost device is `None`, never wgpu's panic
//! (Yevkassim's crash report 3042, 2026-11-25: "Error in
//! RenderBundleEncoder::finish ... Parent device is lost", a Radeon's driver
//! reset). wgpu raises that one as a panic of its own, not through the
//! device's error handler, so `finish_bundle` must not call it once the
//! device is taken as lost. A destroyed device refuses as a lost one does.
//! The control: wgpu's own `finish` on it panics, and the guard on another
//! device (a recovery's) finishes. Needs a GPU adapter (any backend);
//! without one it says so and passes.

/// Two devices of one instance, as a recovery makes its new device on the
/// instance the lost one was made on (`viewer`'s `remake`).
fn gpus() -> Option<(wgpu::Device, wgpu::Device)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return None;
    };
    let one = pollster::block_on(adapter.request_device(&Default::default())).unwrap().0;
    let two = pollster::block_on(adapter.request_device(&Default::default())).unwrap().0;
    Some((one, two))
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

#[test]
fn a_lost_devices_bundle_is_none_not_a_panic() {
    let Some((lost, fresh)) = gpus() else { return };
    assert_ne!(render::device_key(&lost), render::device_key(&fresh));
    assert!(render::finish_bundle(&lost, encoder(&lost), "test").is_some(), "the control: a live device's bundle is made");
    lost.destroy();
    // the control: wgpu's own finish panics on it (the crash)
    let raw = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        encoder(&lost).finish(&wgpu::RenderBundleDescriptor { label: None });
    }));
    let text = raw.expect_err("wgpu's finish on a lost device panics");
    let text = text.downcast_ref::<String>().cloned().unwrap_or_default();
    assert!(text.contains("Parent device is lost"), "the crash's words: {text}");
    render::set_lost_device(render::device_key(&lost));
    assert!(render::device_lost(&lost));
    assert!(render::finish_bundle(&lost, encoder(&lost), "test").is_none(), "skipped, no panic");
    // a recovery's device is not the lost one
    assert!(!render::device_lost(&fresh));
    assert!(render::finish_bundle(&fresh, encoder(&fresh), "test").is_some());
    render::set_lost_device(0);
    assert!(!render::device_lost(&lost));
}

static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A loss the game has not heard of yet (Kraaven's Live crash report 5868,
/// 2026-12-06: the same Radeon, the driver resetting before wgpu's lost
/// callback ran, so `device_lost` still said no): with the game's
/// `LostCatch` set, wgpu's panic is caught, the device taken as lost and the
/// game told, and the bundle is `None`. The control: a live device's bundle
/// through the catch is made and tells nothing.
#[test]
fn an_unheard_loss_is_caught_and_told() {
    let Some((lost, fresh)) = gpus() else { return };
    render::set_lost_catch(render::LostCatch {
        caught: |f| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())
        },
        lost: |_| TOLD.store(true, std::sync::atomic::Ordering::SeqCst),
    });
    assert!(render::finish_bundle(&fresh, encoder(&fresh), "test").is_some(), "the control");
    assert!(!TOLD.load(std::sync::atomic::Ordering::SeqCst));
    lost.destroy();
    assert!(!render::device_lost(&lost), "not heard of yet");
    assert!(render::finish_bundle(&lost, encoder(&lost), "test").is_none(), "caught, no panic");
    assert!(TOLD.load(std::sync::atomic::Ordering::SeqCst), "the game told");
    assert!(render::device_lost(&lost), "taken as lost from then");
    render::set_lost_device(0);
}
