//! The Music Player (the owner, 2026-12-19: "a mp3 player that plays the
//! discs songs", as the retired Go client's Music tab did): every music track
//! on the player's own disc, played by name in the zone music's place.
//!
//! The tracks are the disc's music BGMs: `\BGM\*.BGM` (the title, the cities,
//! the battle music; not its `VO1`/`VO2` voice folders) and
//! `\MUSIC\MUSIC0`, `\MUSIC\MUSIC1` (Frontiers' zones and fights), headerless
//! stereo SPU-ADPCM at 44.1 kHz (claude-notes/bgm-audio-files.md). Nothing is
//! taken from anywhere but the disc, and nothing is committed.
//!
//! Extended > Music Player has the rows (`options`): Music Player On or Off,
//! the Track by name (left and right step round the list; while one plays the
//! new one starts), Shuffle, and Repeat (All, One, Off). While it is on the
//! track plays on BGM slot 0, the battle music's (`Sound::battle_music`),
//! which out-ranks the region's on slot 1: the zone's music and the battle
//! music wait, and come back when it is turned off. It is music, so Music
//! Volume (and Master Volume) set it. The driver plays a BGM to its end and
//! starts it again, so a track's end is its length (the file's size: 28
//! samples a 16-byte block a channel) after it was first heard; then the next
//! track starts, a random one with Shuffle, the same one with Repeat One, and
//! with Repeat Off the player stops once every track has played.

use std::sync::Mutex;

/// A track of the disc's: its name in the list, the BGM path it plays under
/// (as CDSTREAM names it, `bgm\theme.bgm`), and how long it lasts.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub name: String,
    pub path: String,
    pub ms: i64,
}

/// Repeat's settings, as `settings::ClientOptions::music_repeat` keeps them.
pub const REPEAT_ALL: u8 = 0;
pub const REPEAT_ONE: u8 = 1;
pub const REPEAT_OFF: u8 = 2;

/// Repeat's name for a setting.
pub fn repeat_name(r: u8) -> &'static str {
    match r {
        REPEAT_ONE => "One",
        REPEAT_OFF => "Off",
        _ => "All",
    }
}

/// Repeat's next setting, round All, One, Off.
pub fn repeat_step(r: u8, d: i32) -> u8 {
    ((r.min(2) as i32 + if d < 0 { 2 } else { 1 }) % 3) as u8
}

#[derive(Default)]
struct State {
    tracks: Vec<Track>,
    on: bool,
    track: usize,
    /// when the track playing was first heard (the game's milliseconds)
    heard: Option<i64>,
    /// the tracks played since the player was turned on (Repeat Off's end)
    played: Vec<bool>,
    seed: u32,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut s = STATE.lock().unwrap();
    f(s.get_or_insert_with(|| State { seed: 0x1234_5678, ..Default::default() }))
}

/// The music tracks among a disc's files, in the list's order: the title's
/// first, the cities, Frontiers' zones, then the fights (the original's, then
/// Frontiers').
pub fn tracks_of(entries: &[iso::Entry]) -> Vec<Track> {
    let mut out: Vec<(u8, Track)> = Vec::new();
    for e in entries {
        let p = e.path.to_ascii_uppercase();
        let parts: Vec<&str> = p.split('/').collect();
        let (dir, file) = match parts.as_slice() {
            ["BGM", f] => ("BGM", *f),
            ["MUSIC", "MUSIC0", f] => ("MUSIC0", *f),
            ["MUSIC", "MUSIC1", f] => ("MUSIC1", *f),
            _ => continue,
        };
        let Some(stem) = file.split(';').next().and_then(|f| f.strip_suffix(".BGM")) else { continue };
        let fight = stem.starts_with("BATTLE") || stem.starts_with("COMBAT") || stem.starts_with("BUILD");
        let group = match (dir, fight) {
            _ if stem == "THEME" => 0,
            ("BGM", false) => 1,
            ("MUSIC0", false) => 2,
            ("BGM", true) | ("MUSIC0", true) => 3,
            _ => 4,
        };
        // 16 bytes hold 28 samples of a channel; two channels at 44.1 kHz
        let ms = e.size as i64 / 32 * 28 * 1000 / 44100;
        out.push((group, Track { name: display_name(stem), path: p.split(';').next().unwrap_or("").replace('/', "\\").to_ascii_lowercase(), ms }));
    }
    out.sort_by(|a, b| (a.0, &a.1.path).cmp(&(b.0, &b.1.path)));
    out.into_iter().map(|(_, t)| t).collect()
}

/// A track's name in the list, from its file's.
fn display_name(stem: &str) -> String {
    let known = match stem {
        "THEME" => "Theme",
        "BARBARIA" => "Barbarians",
        "DARKELVE" => "Dark Elves",
        "DWARVES" => "Dwarves",
        "ELVES" => "Elves",
        "ERUDITES" => "Erudites",
        "GNOMES" => "Gnomes",
        "HALFLING" => "Halflings",
        "OGRE" => "Ogres",
        "TROLLS" => "Trolls",
        "FREEPORT" => "Freeport",
        "QEYNOS" => "Qeynos",
        "INNOVATE" => "Innovation",
        "KNOWL" => "Knowledge",
        "TRANQ" => "Tranquility",
        "NIGHTM" => "Nightmare",
        "SOL_RO" => "Solusek Ro",
        _ => "",
    };
    if !known.is_empty() {
        return known.to_string();
    }
    let num = |s: &str| s.trim_matches(|c: char| !c.is_ascii_digit()).trim_start_matches('0').to_string();
    if let Some(r) = stem.strip_prefix("BATTLE") {
        return if r.contains('K') { format!("Battle {} (Frontiers)", num(r)) } else { format!("Battle {}", num(r)) };
    }
    if let Some(r) = stem.strip_prefix("COMBAT") {
        return format!("Combat {}", num(r));
    }
    if let Some(r) = stem.strip_prefix("BUILD") {
        return format!("Build {} (Frontiers)", num(r));
    }
    let mut s = String::new();
    for (k, w) in stem.split('_').filter(|w| !w.is_empty()).enumerate() {
        if k > 0 {
            s.push(' ');
        }
        let mut c = w.chars();
        if let Some(f) = c.next() {
            s.push(f);
            s.extend(c.flat_map(|c| c.to_lowercase()));
        }
    }
    s
}

/// The disc's tracks, once its files are known (`Sound::new`, a page's
/// boot); the track last chosen (`music_track`) is the one the list starts on.
pub fn set_disc(entries: &[iso::Entry]) {
    let tracks = tracks_of(entries);
    let at = crate::settings::client().music_track as usize;
    with(|s| {
        s.track = if at < tracks.len() { at } else { 0 };
        s.tracks = tracks;
    });
}

/// How many tracks the disc has (none before it is known).
pub fn count() -> usize {
    with(|s| s.tracks.len())
}

/// The name of the track chosen, for its row ("None" with no disc).
pub fn track_name() -> String {
    with(|s| s.tracks.get(s.track).map_or_else(|| "None".to_string(), |t| t.name.clone()))
}

/// The track chosen's place in the list.
#[cfg(test)]
pub fn track() -> usize {
    with(|s| s.track)
}

/// Whether the player is on.
pub fn playing() -> bool {
    with(|s| s.on)
}

/// Turn the player on (the track chosen, from its start) or off (the zone's
/// music back). Nothing happens with no tracks.
pub fn set_playing(on: bool) {
    with(|s| {
        let on = on && !s.tracks.is_empty();
        if on && !s.on {
            s.played = vec![false; s.tracks.len()];
        }
        s.on = on;
        s.heard = None;
    });
}

/// Step the chosen track round the list (the Track row's left and right);
/// while the player is on the new one starts. The place chosen.
pub fn step(d: i32) -> usize {
    with(|s| {
        let n = s.tracks.len();
        if n == 0 {
            return 0;
        }
        s.track = (s.track as i64 + if d < 0 { -1 } else { 1 }).rem_euclid(n as i64) as usize;
        s.heard = None;
        s.track
    })
}

/// A frame of the game's (`now` its milliseconds), with the BGM the device
/// streams: the BGM path the player wants on slot 0, None while it is off. A
/// track heard for its length gives way to the next as Shuffle and Repeat
/// say (`shuffle`, `repeat`).
pub fn frame(now: i64, streaming: &str, shuffle: bool, repeat: u8) -> Option<String> {
    with(|s| {
        if !s.on {
            return None;
        }
        let Some(t) = s.tracks.get(s.track) else {
            s.on = false;
            return None;
        };
        if streaming == t.path {
            match s.heard {
                None => s.heard = Some(now),
                Some(at) if now - at >= t.ms.max(1000) => {
                    if let Some(p) = s.played.get_mut(s.track) {
                        *p = true;
                    }
                    if !advance(s, shuffle, repeat) {
                        s.on = false;
                        s.heard = None;
                        return None;
                    }
                    s.heard = if repeat == REPEAT_ONE { Some(now) } else { None };
                }
                Some(_) => {}
            }
        }
        s.tracks.get(s.track).map(|t| t.path.clone())
    })
}

/// The track after the one that ended: the same with Repeat One, a random
/// other with Shuffle (one not played yet with Repeat Off), else the next;
/// false when Repeat Off has played them all.
fn advance(s: &mut State, shuffle: bool, repeat: u8) -> bool {
    let n = s.tracks.len();
    if repeat == REPEAT_ONE {
        return true;
    }
    if repeat == REPEAT_OFF && s.played.iter().all(|&p| p) {
        return false;
    }
    if shuffle && n > 1 {
        let left: Vec<usize> = (0..n).filter(|&k| k != s.track && (repeat != REPEAT_OFF || !s.played.get(k).copied().unwrap_or(false))).collect();
        if left.is_empty() {
            return false;
        }
        s.seed = s.seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        s.track = left[(s.seed >> 8) as usize % left.len()];
        return true;
    }
    if repeat == REPEAT_OFF && s.track + 1 >= n {
        return false;
    }
    s.track = (s.track + 1) % n;
    true
}

/// Tests' own list, the player off.
#[cfg(test)]
pub fn set_tracks_for_test(tracks: Vec<Track>) {
    with(|s| *s = State { tracks, seed: 0x1234_5678, ..Default::default() });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The player is one for the program: its tests take turns.
    static TURN: Mutex<()> = Mutex::new(());
    fn turn() -> std::sync::MutexGuard<'static, ()> {
        TURN.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn e(path: &str, size: u32) -> iso::Entry {
        iso::Entry { path: path.to_string(), lba: 0, size }
    }

    fn list(n: usize) -> Vec<Track> {
        (0..n).map(|k| Track { name: format!("T{k}"), path: format!("bgm\\t{k}.bgm"), ms: 10_000 }).collect()
    }

    /// Play the player's frames until `n` track changes, `step` ms apart,
    /// the device streaming what it asks at once: the places played.
    fn run(changes: usize, shuffle: bool, repeat: u8) -> Vec<usize> {
        let mut seen = Vec::new();
        let mut now = 0;
        let mut streaming = String::new();
        while seen.len() <= changes {
            let Some(p) = frame(now, &streaming, shuffle, repeat) else { break };
            if p != streaming {
                streaming = p;
                seen.push(track());
            }
            now += 500;
            if now > 10_000_000 {
                break;
            }
        }
        seen
    }

    #[test]
    fn the_disc_music_is_listed_by_name_and_its_voices_are_not() {
        let _t = turn();
        let entries = [
            e("BGM/FREEPORT.BGM", 32 * 44100 / 28 * 60),
            e("BGM/THEME.BGM", 3200),
            e("BGM/VO1/CS_1.BGM", 3200),
            e("BGM/BATTLE01.BGM", 3200),
            e("MUSIC/MUSIC0/SOL_RO.BGM", 3200),
            e("MUSIC/MUSIC0/COMBAT_1.BGM", 3200),
            e("MUSIC/MUSIC1/BATTLE7K.BGM", 3200),
            e("MUSIC/MUSIC1/BUILD_2K.BGM", 3200),
            e("DATA/AMBTRACK.ESF", 3200),
        ];
        let t = tracks_of(&entries);
        let names: Vec<&str> = t.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["Theme", "Freeport", "Solusek Ro", "Battle 1", "Combat 1", "Battle 7 (Frontiers)", "Build 2 (Frontiers)"]);
        assert_eq!(t[1].path, "bgm\\freeport.bgm", "the path CDSTREAM is asked for");
        assert_eq!(t[2].path, "music\\music0\\sol_ro.bgm");
        assert!((59_900..=60_000).contains(&t[1].ms), "a minute's file lasts a minute: {}", t[1].ms);
        assert!(!names.iter().any(|n| n.contains("Cs")), "no voice track");
    }

    #[test]
    fn off_it_asks_for_nothing_and_on_it_holds_the_slot_until_turned_off() {
        let _t = turn();
        set_tracks_for_test(list(3));
        assert_eq!(frame(0, "", false, REPEAT_ALL), None, "off: the zone's music");
        set_playing(true);
        assert_eq!(frame(0, "", false, REPEAT_ALL).as_deref(), Some("bgm\\t0.bgm"));
        assert_eq!(frame(5_000, "bgm\\t0.bgm", false, REPEAT_ALL).as_deref(), Some("bgm\\t0.bgm"), "held while it plays");
        set_playing(false);
        assert_eq!(frame(6_000, "bgm\\t0.bgm", false, REPEAT_ALL), None, "released: the zone's music comes back");
        set_tracks_for_test(Vec::new());
        set_playing(true);
        assert!(!playing(), "no disc tracks: it does not turn on");
    }

    #[test]
    fn a_track_is_timed_from_when_it_is_first_heard() {
        let _t = turn();
        set_tracks_for_test(list(3));
        set_playing(true);
        // the file is read before it streams: the time waiting is not its own
        for now in (0..30_000).step_by(500) {
            assert_eq!(frame(now, "", false, REPEAT_ALL).as_deref(), Some("bgm\\t0.bgm"));
        }
        frame(30_000, "bgm\\t0.bgm", false, REPEAT_ALL);
        assert_eq!(frame(39_500, "bgm\\t0.bgm", false, REPEAT_ALL).as_deref(), Some("bgm\\t0.bgm"));
        assert_eq!(frame(40_000, "bgm\\t0.bgm", false, REPEAT_ALL).as_deref(), Some("bgm\\t1.bgm"), "its length after it was heard");
    }

    #[test]
    fn repeat_all_goes_round_and_off_stops_at_the_end() {
        let _t = turn();
        set_tracks_for_test(list(3));
        set_playing(true);
        assert_eq!(run(4, false, REPEAT_ALL), [0, 1, 2, 0, 1]);
        set_tracks_for_test(list(3));
        set_playing(true);
        assert_eq!(run(5, false, REPEAT_OFF), [0, 1, 2]);
        assert!(!playing(), "Repeat Off: off once the last has played");
    }

    #[test]
    fn repeat_one_keeps_the_track() {
        let _t = turn();
        set_tracks_for_test(list(3));
        set_playing(true);
        let mut now = 0;
        frame(now, "", false, REPEAT_ONE);
        for _ in 0..5 {
            now += 10_000;
            assert_eq!(frame(now, "bgm\\t0.bgm", false, REPEAT_ONE).as_deref(), Some("bgm\\t0.bgm"));
        }
        assert_eq!(track(), 0);
    }

    #[test]
    fn shuffle_never_plays_one_twice_running_and_with_repeat_off_plays_each_once() {
        let _t = turn();
        set_tracks_for_test(list(6));
        set_playing(true);
        let seen = run(40, true, REPEAT_ALL);
        assert!(seen.windows(2).all(|w| w[0] != w[1]), "{seen:?}");
        assert!(seen != (0..seen.len()).map(|k| k % 6).collect::<Vec<_>>(), "not the list's order");
        set_tracks_for_test(list(6));
        set_playing(true);
        let mut seen = run(20, true, REPEAT_OFF);
        assert!(!playing(), "off once all six have played");
        seen.sort();
        assert_eq!(seen, [0, 1, 2, 3, 4, 5], "each once");
    }

    #[test]
    fn the_track_row_steps_round_and_starts_the_new_one() {
        let _t = turn();
        set_tracks_for_test(list(3));
        assert_eq!(step(-1), 2, "left of the first: the last");
        assert_eq!(step(1), 0);
        set_playing(true);
        frame(0, "", false, REPEAT_ALL);
        frame(1_000, "bgm\\t0.bgm", false, REPEAT_ALL);
        step(1);
        assert_eq!(frame(2_000, "bgm\\t0.bgm", false, REPEAT_ALL).as_deref(), Some("bgm\\t1.bgm"));
        assert_eq!(frame(3_000, "bgm\\t1.bgm", false, REPEAT_ALL).as_deref(), Some("bgm\\t1.bgm"), "timed afresh");
        assert_eq!(repeat_step(REPEAT_ALL, 1), REPEAT_ONE);
        assert_eq!(repeat_step(REPEAT_ALL, -1), REPEAT_OFF);
        assert_eq!(repeat_name(REPEAT_OFF), "Off");
    }
}
