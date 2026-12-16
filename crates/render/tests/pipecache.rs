//! The pipeline cache kept on the disk (`render::pipecache`): written by one
//! device's renderer, read by the next; a damaged file, or another card's,
//! never stops a renderer being made. Its own binary: the cache is
//! process-wide. Vulkan only (`WGPU_BACKEND=vulkan`): elsewhere it skips.

use render::{pipecache, Renderer};

/// A device of `adapter` as the game asks for one, and its renderer.
fn renderer(adapter: &wgpu::Adapter) -> (wgpu::Device, wgpu::Queue, Renderer) {
    let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(adapter))).unwrap();
    let r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    (device, queue, r)
}

#[test]
fn a_cache_is_written_read_back_and_a_bad_file_only_starts_it_empty() {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })) else {
        eprintln!("SKIP: no graphics adapter");
        return;
    };
    let dir = std::env::temp_dir().join(format!("eqoa-pipecache-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);

    // no folder named: nothing asked for, nothing opened (as before)
    pipecache::set_folder(None);
    let d = render::packed::device_descriptor(&adapter);
    assert!(!d.required_features.contains(wgpu::Features::PIPELINE_CACHE));
    let (device, _q, _r) = renderer(&adapter);
    assert!(pipecache::how().is_none() && pipecache::of(&device).is_none());
    drop((device, _q, _r));

    pipecache::set_folder(Some(dir.clone()));
    if !adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        eprintln!("SKIP: {} ({:?}) has no pipeline cache", adapter.get_info().name, adapter.get_info().backend);
        return;
    }

    // the first run: none on the disk, written when the game closes
    let (device, _q, r) = renderer(&adapter);
    assert!(device.features().contains(wgpu::Features::PIPELINE_CACHE));
    let (how, file) = pipecache::how().expect("opened");
    assert_eq!(how, "new");
    assert!(!file.exists());
    pipecache::flush();
    let first = std::fs::read(&file).expect("written");
    assert!(first.len() > 64, "{} bytes", first.len());
    drop((device, _q, r));

    // the next device reads it
    let (device, _q, r) = renderer(&adapter);
    assert_eq!(pipecache::how().unwrap().0, "read");
    drop((device, _q, r));

    // damaged (wgpu's own fallback) or cut short: an empty cache, the
    // renderer made all the same, the file written whole again
    for bad in [vec![7u8; 100], first[..first.len() / 2].to_vec()] {
        std::fs::write(&file, &bad).unwrap();
        let (device, _q, r) = renderer(&adapter);
        assert!(pipecache::how().is_some());
        pipecache::flush();
        let again = std::fs::read(&file).unwrap();
        assert!(again != bad && again.len() > 64);
        drop((device, _q, r));
    }

    // another card's (its vendor changed in the header: wgpu refuses it
    // outright, not a fallback): caught, an empty one made in its place
    let mut other = std::fs::read(&file).unwrap();
    other[20] ^= 0xff;
    std::fs::write(&file, &other).unwrap();
    let (device, _q, r) = renderer(&adapter);
    assert_eq!(pipecache::how().unwrap().0, "refused, made empty");
    assert!(pipecache::of(&device).is_some());
    pipecache::flush();
    drop((device, _q, r));

    // over the most kept: started over, written small again
    let mut big = std::fs::read(&file).unwrap();
    big.resize(pipecache::MOST + 1, 0);
    std::fs::write(&file, &big).unwrap();
    let (device, _q, r) = renderer(&adapter);
    assert_eq!(pipecache::how().unwrap().0, "too large, started over");
    pipecache::flush();
    assert!(std::fs::metadata(&file).unwrap().len() < 1 << 20);
    drop((device, _q, r));

    pipecache::set_folder(None);
    let _ = std::fs::remove_dir_all(&dir);
}
