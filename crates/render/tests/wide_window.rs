//! A window wider than wgpu's default 8192 (a desktop spread over several
//! monitors: 8669 across on an RTX 5090, crash reports of 2026-12-23) has its
//! depth buffer: the game's device is asked for the adapter's own texture
//! sizes. Needs a graphics adapter; without one, or with one whose textures
//! stop short of 8669, it says so and passes.

#[test]
fn a_window_wider_than_the_defaults_has_its_depth_buffer() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let side = adapter.limits().max_texture_dimension_2d;
    let d = render::packed::device_descriptor(&adapter);
    assert_eq!(d.required_limits.max_texture_dimension_2d, side, "the adapter's own");
    if side < 8669 {
        eprintln!("SKIP: {}'s textures stop at {side}", adapter.get_info().name);
        return;
    }
    let (device, _queue) = pollster::block_on(adapter.request_device(&d)).unwrap();
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let _depth = render::depth_view(&device, 8669, 64);
    let refused = pollster::block_on(scope.pop());
    assert!(refused.is_none(), "a depth buffer 8669 across: {refused:?}");
}
