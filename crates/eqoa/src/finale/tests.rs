use super::*;

#[test]
fn no_media_no_lock() {
    let mut screen = Screen::default();
    assert!(!screen.preload(20));
    screen.offer();
    assert!(!screen.preload(14));
    screen.start(&[13, 1, 0, 0, 0, 20, 224, 171, 0, 0], 20, 100, 1.);
    assert!(!screen.active());
    assert!(Film::read(b"ICEEND01".to_vec()).is_none());
    assert!(Film::read(vec![0; 8]).is_none());
}

// Exercise the real pinned film, not a synthetic stand-in. Run alone so
// other audio tests never share the mix under test.
#[test]
#[ignore = "requires EQOA_FINALE_FILE and a GPU"]
fn packaged_film() {
    let path = std::env::var_os("EQOA_FINALE_FILE").unwrap();
    let mut bytes = std::fs::read(path).unwrap();
    bytes[501] ^= 1;
    crate::arenamusic::load_for_test(NAME, bytes.clone());
    assert!(FILM.get().is_none());
    bytes[501] ^= 1;
    crate::arenamusic::load_for_test(NAME, bytes);
    let film = FILM.get().unwrap();
    assert_eq!(film.offsets.len(), 1056);
    assert_eq!(film.frame(1055).unwrap().len(), (W * H * 4) as usize);
    assert!(film.frame(1056).is_none());

    let mut p = crate::cutscene::Player::default();
    p.finale.offer();
    assert!(p.finale.preload(20));
    assert!(!p.finale.preload(20));
    let mut b = vec![13, 7, 0, 0, 0, 20];
    b.extend_from_slice(&44_000u32.to_le_bytes());
    p.finale.start(&b, 14, 0, 1.);
    p.finale.start(&b[..9], 20, 0, 1.);
    assert!(!p.active());
    p.finale.start(&b, 20, 0, 1.);
    assert!(p.active());
    let mut pcm = vec![0; 96000];
    soundtrack(&mut pcm);
    assert!(pcm.iter().any(|v| v.unsigned_abs() > 2000));
    assert_eq!(SAMPLE.load(Ordering::Relaxed), 96000);

    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) =
        pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter)))
            .unwrap();
    let mut ui = Ui::new(
        &device,
        render::TARGET_FORMAT,
        wgpu::TextureFormat::Depth32Float,
    );
    let assets = crate::ui::UiAssets::default();
    let original = ui.texture_count();
    for (time, size) in [
        (0, (1920, 1080)),
        (16500, (1280, 960)),
        (22100, (2560, 1080)),
        (36900, (1080, 1920)),
        (43999, (1920, 1080)),
    ] {
        p.frame(time);
        p.finale.upload(&mut ui, &device, &queue, time);
        ui.begin(size);
        p.draw(&mut assets.raster(&mut ui), time, true);
        ui.end();
        assert_eq!(ui.texture_count(), original + 1);
        assert_eq!(ui.quads.len(), 2);
        let q = ui.quads[1];
        let aspect = (q.pos[1][0] - q.pos[0][0]) / (q.pos[2][1] - q.pos[0][1]) * (448. / 480.);
        assert!((aspect - 16. / 9.).abs() < 0.001);
        queue.submit([]);
        assert!(p.active());
    }
    p.frame(44000);
    assert!(!p.active());
    assert_eq!(SAMPLE.load(Ordering::Acquire), STOP);
    p.finale.start(&b, 20, 44001, 1.);
    assert!(!p.active(), "duplicate");
    b[1] = 8;
    p.finale.start(&b, 20, 44002, 0.);
    assert!(p.active());
    soundtrack(&mut pcm);
    assert!(pcm.iter().all(|&s| s == 0));
    assert!(
        p.finish().is_none(),
        "a local skip has no server acknowledgement"
    );
    assert!(!p.active());
    pcm.fill(1234);
    soundtrack(&mut pcm);
    assert!(pcm.iter().all(|&s| s == 1234));
    b[1] = 9;
    p.finale.start(&b, 20, 44003, 1.);
    p.clear_dungeon_hud();
    assert!(!p.active());
}
