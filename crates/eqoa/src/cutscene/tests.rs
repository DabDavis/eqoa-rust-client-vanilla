use super::*;

#[test]
fn sacrifice_stacks_follow_the_king_across_retargets_and_clear_on_exit() {
    let mut p = Player::default();
    assert_eq!(SACRIFICE_CAP, &[0xC5, 0x7E, 10, 1]);
    // The same little-endian snapshot as the server's first viewer.
    let first = [11, 1, 0, 0, 0, 0xA1, 0x86, 1, 0, 20, 1];
    p.message(&first, 0);
    assert_eq!(p.sacrifice_stacks(20, 100001), 1);
    assert_eq!(p.sacrifice_stacks(20, 100002), 0);
    assert_eq!(p.sacrifice_stacks(19, 100001), 0);
    p.message(&packet(11, [1, 100001], &[20, 15]), 100);
    p.message(&first[..10], 110);
    p.message(&packet(11, [1, 100001], &[20, 16]), 120);
    p.message(&packet(11, [0, 100001], &[20, 0]), 130);
    assert_eq!(p.sacrifice_stacks(20, 100001), 15);
    p.message(&packet(11, [1, 100001], &[20, 0]), 200);
    assert_eq!(p.sacrifice_stacks(20, 100001), 0);
    p.message(&first, 300);
    p.clear_dungeon_hud();
    assert_eq!(p.sacrifice_stacks(20, 100001), 0);
}

fn packet(kind: u8, ticket: Ticket, rest: &[u8]) -> Vec<u8> {
    let mut b = reply(kind, ticket)[2..].to_vec();
    b.extend_from_slice(rest);
    b
}

/// The arena's music (kind 6): a start names the world and track, a stop
/// (length 0) ends it, and a malformed one changes nothing; it is no viewer's.
#[test]
fn the_arena_music_starts_and_stops() {
    let mut p = Player::default();
    assert_eq!(p.message(&packet(6, [7, 1], &[20, 8, b'x', b'm', b'a', b's', b'b', b'o', b's', b's']), 0), None);
    assert_eq!((p.music(20), p.music(0), p.active()), (Some("xmasboss"), None, false));
    p.message(&packet(6, [7, 2], &[20, 9, b'x']), 0);
    p.message(&packet(6, [7, 3], &[20, 1, b'X']), 0);
    p.message(&packet(6, [0, 4], &[20, 0]), 0);
    assert_eq!(p.music(20), Some("xmasboss"));
    p.message(&packet(6, [7, 5], &[20, 0]), 0);
    assert_eq!(p.music(20), None);
}

fn scene_packet() -> Vec<u8> {
    let mut b = vec![0xf4, 1, 4, b'T', b'e', b's', b't', 3];
    for (time, x, cut) in [(0u16, 0.0f32, 0u8), (1000, 10.0, 0), (2000, 15.0, 1)] {
        b.extend_from_slice(&time.to_le_bytes());
        b.push(cut);
        for v in [x, 2.0, 0.0, x, 2.0, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    b
}

#[test]
fn arena_music_preloads_and_plays_from_the_first_shot_through_the_end() {
    let ticket = [7, 1];
    let track = b"\x14\x08xmasboss";
    for skip in [false, true] {
        let mut p = Player::default();
        p.message(&packet(ARENA_MUSIC_PRELOAD, ticket, track), 0);
        assert_eq!(p.intro_music_to_preload(0), None);
        p.message(&packet(1, [7, 2], &[20]), 0);
        assert_eq!(p.intro_music_to_preload(0), None);
        p.message(&packet(1, ticket, &[20]), 0);
        assert_eq!(p.intro_music_to_preload(0), Some("xmasboss"));
        assert_eq!(p.intro_music_to_preload(MUSIC_PRELOAD_WAIT_MS), None);
        assert_eq!(p.music(20), None);

        assert_eq!(p.ready(20, true), Some(reply(2, ticket)));
        p.message(&packet(6, [7, 3], track), 10);
        assert_eq!(p.music(20), None);
        p.message(&packet(3, ticket, &scene_packet()), 10);
        assert!(p.frame(10).0.is_some());
        assert_eq!(p.music(20), Some("xmasboss"));
        let done = if skip { p.finish() } else { p.frame(2010).1 };
        assert_eq!(done, Some(reply(4, ticket)));
        assert_eq!(p.music(20), Some("xmasboss"));
        p.message(&packet(6, [7, 4], &[20, 0]), 2020);
        assert_eq!(p.music(20), None);
    }
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
#[test]
fn an_off_grid_cut_warms_the_new_shot_once() {
    let (player, _) = Player::for_preview(&scene_packet()).unwrap();
    assert!(!player.cut_between(950, 1033));
    assert!(player.cut_between(1980, 2013));
    assert!(!player.cut_between(2000, 2033));
}

#[test]
fn independent_loading_and_playback_restore() {
    let ticket = [8, 24];
    let mut p = Player::default();
    assert_eq!(p.message(&[0, 1], 0), Some(vec![0xc5, 0x7e, 0, 1]));
    let arm = packet(1, ticket, &[20]);
    let play = packet(3, ticket, &scene_packet());
    assert_eq!(p.message(&arm, 0), None);
    assert_eq!(p.ready(14, true), None);
    assert_eq!(p.ready(20, false), None);
    p.message(&play, 15);
    assert!(!p.active());
    assert_eq!(p.ready(20, true), Some(reply(2, ticket)));
    assert_eq!(p.ready(20, true), None);
    p.message(&packet(3, [8, 25], &scene_packet()), 20);
    assert!(!p.active());
    p.message(&play, 7000);
    p.message(&arm, 7100);
    p.message(&play, 7200);
    assert_eq!(p.frame(7500).0.unwrap().position.to_array(), [5.0, 2.0, 0.0]);
    assert_eq!(p.frame(8700).0.unwrap().position.to_array(), [10.0, 2.0, 0.0]);
    assert_eq!(p.frame(9000).1, Some(reply(4, ticket)));
    assert!(!p.active());
    assert!(p.frame(9001).0.is_none());
    p.message(&play, 9100);
    assert!(!p.active());
}

#[test]
fn skips_cancels_and_bad_packets_release_the_right_viewer() {
    let mut p = Player::default();
    let ticket = [30, 1];
    for invalid in [vec![], vec![255; 20], scene_packet()[..25].to_vec()] {
        p.message(&packet(1, ticket, &[20]), 0);
        p.ready(20, true);
        assert_eq!(p.message(&packet(3, ticket, &invalid), 1), Some(reply(4, ticket)));
        assert!(!p.active());
    }
    p.message(&packet(1, ticket, &[20]), 0);
    p.ready(20, true);
    p.message(&packet(3, ticket, &scene_packet()), 1);
    p.message(&packet(5, [30, 9], &[]), 10);
    assert!(p.active());
    assert_eq!(p.finish(), Some(reply(4, ticket)));
    assert_eq!(p.finish(), None);
    p.message(&packet(1, [30, 2], &[20]), 0);
    p.ready(20, true);
    p.message(&packet(5, [30, 2], &[]), 3);
    p.message(&packet(3, [30, 2], &scene_packet()), 4);
    assert!(!p.active());
}

#[test]
fn the_look_is_finite_through_a_reversal_and_marks_do_not_overshoot() {
    let scene = Scene {
        title: "Turn".into(),
        title_at: 0,
        marks: vec![
            Mark { at: 0, cut: false, eye: Vec3::ZERO, look: Vec3::Z },
            Mark { at: 1000, cut: false, eye: Vec3::X, look: Vec3::X - Vec3::Z },
        ],
    };
    for ms in 0..=1000 {
        let eye = scene.sample(ms);
        let dir = Vec3::from(eye.direction.to_array());
        assert!(dir.is_normalized() && dir.cross(Vec3::Y).length() > 0.0);
        assert!((0.0..=1.0).contains(&eye.position.x.0));
    }
}

#[test]
fn announcement_expires_and_never_starts_or_locks_the_camera() {
    let mut p = Player::default();
    let mut line = vec![ANNOUNCEMENT_LINE, 20, 42, 0, 0, 0];
    line.extend_from_slice(&3000u16.to_le_bytes());
    line.extend_from_slice(b"The Red Queen needs healing!");
    p.message(&line, 1000);
    assert_eq!(p.announcement(20, 1000), Some("The Red Queen needs healing!"));
    assert_eq!(p.announcement(20, 3999), Some("The Red Queen needs healing!"));
    assert_eq!(p.announcement(20, 4000), None);
    assert_eq!(p.announcement(18, 1200), None);
    assert!(!p.active() && !p.loading());
    p.message(&line[..8], 5000);
    assert_eq!(p.announcement(20, 5000), None);
    p.message(&line, 7000);
    p.clear_dungeon_hud();
    assert_eq!(p.announcement(20, 7001), None);
}
