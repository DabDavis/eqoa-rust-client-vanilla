//! A dungeon's own music: the track go-eqoa-server names when an arena intro
//! starts (OpcodeCutscene kind 6, `cutscene::Player::music`),
//! played on the battle music's slot in place of the battle music, in or out of
//! a fight (`Sound::battle_music`), under the options' Music Volume as the
//! battle music is (the owner, 2026-12-10: "make sure it overrides combat music
//! when in there, but respects volume rules if a player mutes it"). Battle
//! Music None leaves it off too.
//!
//! A track is no file of the disc's and none of this repository's: it is
//! fetched from the game's site (`BASE`) the first time an arena names it,
//! held to the size and SHA-256 written here (a name not here is never
//! fetched), kept natively in the settings' folder (`music/`), and served to
//! the driver as a BGM of its own (`ArenaDisc`): headerless stereo SPU-ADPCM at
//! 44.1 kHz, one 16-byte block a channel in turn (psxavenc's `spui`), played as
//! one endless file that loops the whole track. Until it is in, the game's own
//! battle music plays as before.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

/// Where the tracks are fetched from: `<BASE><name>.bgm` (natively
/// `EQOA_MUSIC_URL` in its place, for a test).
pub const BASE: &str = "https://eqoaclassic.com/eqoa/music/";

/// A track the client knows: its name, the server's (`world.dungeons.music`),
/// and the size and SHA-256 of its file.
struct Known {
    name: &'static str,
    size: usize,
    sha256: &'static str,
}

/// The Icetomb arena's "Carol of the Bells (The Black Crown)": Leontovych's
/// carol arranged for the encounter (VSCO 2 CE's CC0 orchestra and synthesized
/// bells), 109.227 s, looped whole.
const KNOWN: &[Known] = &[Known { name: "xmasboss", size: 5_505_024, sha256: "d523f0725674651b9c70232947924f12080fa35e909e11d283250febd5f4e1bb" },
    // New Year's midnight (`newyear::music`): "Auld Lang Syne", the traditional
    // tune arranged for the disc's own sound (VSCO 2 CE's CC0 orchestra and
    // synthesized lute, choir and bell), 135.233 s.
    Known { name: crate::newyear::SONG, size: 6_815_744, sha256: "6171c0fb17d0d7832287ebbec9091506956bbb40853df34bcff7cde79baf3f7f" },
    // The victory film shares the pinned fetch/cache, never the looping disc.
    Known { name: crate::finale::NAME, size: 68_062_024, sha256: "5a7cd1ad22b8394506f6862c0aaada9cb41b5b62b826b3b52730aea1afea8b7a" },
];

/// The BGM path a track plays under (`play_bgm`'s, the device's request).
pub fn bgm_path(name: &str) -> String {
    format!("{BGM_PREFIX}{name}.bgm")
}

/// No track at all: asked for, the music playing fades out and nothing starts
/// (the disc never has it ready), so what is asked for next begins at once.
pub const HUSH: &str = "bgm\\arena_hush.bgm";

/// The start of every arena track's BGM path.
pub const BGM_PREFIX: &str = "bgm\\arena_";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Load {
    Fetching,
    Ready,
    Failed,
}

static LOADS: Mutex<Option<HashMap<&'static str, Load>>> = Mutex::new(None);

/// The tracks fetched, by their CDSTREAM name (`ArenaDisc` serves them).
static TRACKS: Mutex<Option<HashMap<String, Arc<LoopTrack>>>> = Mutex::new(None);

/// The BGM path of track `name` once it is in; its fetch begun the first time
/// it is asked for (None meanwhile, and for a name the client does not know or
/// whose fetch failed: the battle music plays).
pub fn want(name: &str) -> Option<String> {
    if name == crate::finale::NAME { return None; }
    (load(name) == Some(Load::Ready)).then(|| bgm_path(name))
}

/// Start preparing a known track and report whether it is still being fetched.
pub fn loading(name: &str) -> bool {
    load(name) == Some(Load::Fetching)
}

fn load(name: &str) -> Option<Load> {
    let k = KNOWN.iter().find(|k| k.name == name)?;
    {
        let mut loads = LOADS.lock().unwrap();
        let loads = loads.get_or_insert_with(HashMap::new);
        if let Some(state) = loads.get(k.name) {
            return Some(*state);
        }
        loads.insert(k.name, Load::Fetching);
    }
    fetch(k);
    Some(Load::Fetching)
}

fn done(k: &'static Known, got: Result<Vec<u8>, String>) {
    let r = got.and_then(|b| {
        if b.len() != k.size {
            return Err(format!("{} bytes, not {}", b.len(), k.size));
        }
        if hex(&Sha256::digest(&b)) != k.sha256 {
            return Err("not the track this client knows (its SHA-256 differs)".into());
        }
        if k.name == crate::finale::NAME {
            return crate::finale::install(b).map(|_| None);
        }
        LoopTrack::from_spui(&b).map(Some).map_err(str::to_string)
    });
    let state = match r {
        Ok(None) => Load::Ready,
        Ok(Some(t)) => {
            TRACKS.lock().unwrap().get_or_insert_with(HashMap::new).insert(snd::driver::cd_name(&bgm_path(k.name)), Arc::new(t));
            crate::say(&format!("arena music: {} in", k.name));
            Load::Ready
        }
        Err(e) => {
            crate::say(&format!("arena music: {}: {e}; the battle music plays", k.name));
            Load::Failed
        }
    };
    LOADS.lock().unwrap().get_or_insert_with(HashMap::new).insert(k.name, state);
}

/// A test's track handed in as a fetch would (`done`): held to the same checks.
#[cfg(test)]
pub(crate) fn load_for_test(name: &str, bytes: Vec<u8>) -> Option<String> {
    let k = KNOWN.iter().find(|k| k.name == name)?;
    LOADS.lock().unwrap().get_or_insert_with(HashMap::new).insert(k.name, Load::Fetching);
    done(k, Ok(bytes));
    want(name)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Natively: the player's copy (`music/<name>.bgm` in the settings' folder) if
/// it is the track, else fetched over HTTPS on a thread of its own and kept.
#[cfg(not(target_arch = "wasm32"))]
fn fetch(k: &'static Known) {
    let spawned = std::thread::Builder::new().name("arena music".into()).spawn(move || {
        let kept = crate::settings::config_dir().or_else(crate::settings::user_dir).map(|d| d.join("music").join(format!("{}.bgm", k.name)));
        if let Some(b) = kept.as_ref().and_then(|p| std::fs::read(p).ok())
            && b.len() == k.size
            && hex(&Sha256::digest(&b)) == k.sha256
        {
            return done(k, Ok(b));
        }
        let base = std::env::var("EQOA_MUSIC_URL").unwrap_or_else(|_| BASE.into());
        let url = format!("{base}{}.bgm", k.name);
        let got = (|| -> Result<Vec<u8>, String> {
            use std::io::Read;
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_connect(Some(std::time::Duration::from_secs(10)))
                .timeout_global(Some(std::time::Duration::from_secs(300)))
                .build()
                .into();
            let mut resp = agent.get(&url).call().map_err(|e| format!("{url}: {e}"))?;
            let mut b = Vec::with_capacity(k.size);
            resp.body_mut().with_config().limit(k.size as u64 + 1).reader().read_to_end(&mut b).map_err(|e| format!("{url}: {e}"))?;
            Ok(b)
        })();
        if let (Ok(b), Some(p)) = (&got, &kept)
            && b.len() == k.size
            && hex(&Sha256::digest(b)) == k.sha256
        {
            let _ = std::fs::create_dir_all(p.parent().unwrap_or(p));
            let tmp = p.with_extension("part");
            if std::fs::write(&tmp, b).is_ok() && std::fs::rename(&tmp, p).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
        done(k, got);
    });
    if let Err(e) = spawned {
        done(k, Err(format!("no thread to fetch it on ({e})")));
    }
}

/// In a page: fetched (the browser's cache keeps it between visits).
#[cfg(target_arch = "wasm32")]
fn fetch(k: &'static Known) {
    use wasm_bindgen::JsCast;
    let url = format!("{BASE}{}.bgm", k.name);
    wasm_bindgen_futures::spawn_local(async move {
        let got = async {
            let w = web_sys::window().ok_or("no window")?;
            let r = wasm_bindgen_futures::JsFuture::from(w.fetch_with_str(&url)).await.map_err(|e| format!("{url}: {e:?}"))?;
            let r: web_sys::Response = r.dyn_into().map_err(|_| format!("{url}: not a response"))?;
            if !r.ok() {
                return Err(format!("{url}: {}", r.status()));
            }
            let body = r.array_buffer().map_err(|e| format!("{url}: {e:?}"))?;
            let body = wasm_bindgen_futures::JsFuture::from(body).await.map_err(|e| format!("{url}: {e:?}"))?;
            Ok(js_sys::Uint8Array::new(&body).to_vec())
        }
        .await;
        done(k, got);
    });
}

const ADPCM_BLOCK: usize = 16;
const SECTOR: usize = 2048;
/// The driver's read: two 64 KiB halves, one a channel (`driver.rs`'s
/// `BGM_HALF`), a refill at a time.
const CHANNEL_CHUNK: usize = 65_536;
const STEREO_CHUNK: usize = 2 * CHANNEL_CHUNK;
/// The tracks' sectors, past any a DVD has; each track a span of its own. The
/// driver reads two stereo chunks ahead, so a track is a long file that the
/// loop fills, never ending while it plays (about 6.6 hours at 44.1 kHz).
const FIRST_SECTOR: u32 = 0x4000_0000;
const STREAM_BYTES: u32 = 0xfffe_0000;
const SPAN_SECTORS: u32 = STREAM_BYTES / SECTOR as u32 + 16;

/// A track as the driver reads it: each channel's ADPCM on its own, looped.
pub struct LoopTrack {
    channels: [Vec<u8>; 2],
}

impl LoopTrack {
    /// Headerless stereo SPU-ADPCM, one 16-byte block a channel in turn. The
    /// encoder's loop flags are cleared: SNDDRV sets its own on its two
    /// playback buffers, and one from the file would send a voice elsewhere.
    pub fn from_spui(bytes: &[u8]) -> Result<Self, &'static str> {
        if bytes.is_empty() || bytes.len() % (2 * ADPCM_BLOCK) != 0 {
            return Err("not whole left/right SPU-ADPCM block pairs");
        }
        let mut channels = [Vec::with_capacity(bytes.len() / 2), Vec::with_capacity(bytes.len() / 2)];
        for pair in bytes.chunks_exact(2 * ADPCM_BLOCK) {
            for (channel, block) in channels.iter_mut().zip(pair.chunks_exact(ADPCM_BLOCK)) {
                if block[0] >> 4 > 4 || block[0] & 0x0f > 12 {
                    return Err("an SPU-ADPCM block with no such filter or shift");
                }
                channel.push(block[0]);
                channel.push(0);
                channel.extend_from_slice(&block[2..]);
            }
        }
        Ok(Self { channels })
    }

    /// `dest` from byte `pos` of the endless file: the driver's layout, each
    /// 128 KiB a channel's 64 KiB then the other's, every channel looping.
    fn read(&self, mut pos: u64, mut dest: &mut [u8]) {
        while !dest.is_empty() {
            let in_pair = (pos % STEREO_CHUNK as u64) as usize;
            let channel = &self.channels[in_pair / CHANNEL_CHUNK];
            let in_channel = in_pair % CHANNEL_CHUNK;
            let channel_pos = pos / STEREO_CHUNK as u64 * CHANNEL_CHUNK as u64 + in_channel as u64;
            let start = (channel_pos % channel.len() as u64) as usize;
            let n = dest.len().min(CHANNEL_CHUNK - in_channel).min(channel.len() - start);
            dest[..n].copy_from_slice(&channel[start..start + n]);
            dest = &mut dest[n..];
            pos += n as u64;
        }
    }
}

/// The music's disc with the arena tracks fetched beside the disc's files
/// (`audio::Audio`'s constructors put every disc in one).
pub struct ArenaDisc {
    original: Box<dyn snd::Disc>,
    /// the tracks this disc has said it holds (`search`), by their first sector
    held: Vec<(u32, Arc<LoopTrack>)>,
}

impl ArenaDisc {
    pub fn wrap(original: Box<dyn snd::Disc>) -> Box<dyn snd::Disc> {
        Box::new(ArenaDisc { original, held: Vec::new() })
    }

    fn track(name: &str) -> Option<Arc<LoopTrack>> {
        TRACKS.lock().unwrap().as_ref()?.get(name).cloned()
    }
}

impl snd::Disc for ArenaDisc {
    fn search(&mut self, name: &str) -> Option<(u32, u32)> {
        let Some(t) = Self::track(name) else { return self.original.search(name) };
        let at = match self.held.iter().position(|h| Arc::ptr_eq(&h.1, &t)) {
            Some(i) => self.held[i].0,
            None => {
                let at = FIRST_SECTOR + self.held.len() as u32 * SPAN_SECTORS;
                self.held.push((at, t));
                at
            }
        };
        Some((at, STREAM_BYTES))
    }

    fn ready(&mut self, name: &str) -> bool {
        name != snd::driver::cd_name(HUSH) && (Self::track(name).is_some() || self.original.ready(name))
    }

    fn read(&mut self, lsn: u32, sectors: u32, buf: &mut [u8]) -> bool {
        let Some((at, t)) = self.held.iter().find(|h| lsn >= h.0 && lsn - h.0 < SPAN_SECTORS) else {
            return self.original.read(lsn, sectors, buf);
        };
        let size = sectors as usize * SECTOR;
        if lsn - at + sectors > STREAM_BYTES / SECTOR as u32 || size > buf.len() {
            return false;
        }
        t.read(u64::from(lsn - at) * SECTOR as u64, &mut buf[..size]);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A two-block-pair track: each channel's blocks in order, their flags
    /// cleared, looping across the driver's 64 KiB halves.
    #[test]
    fn a_track_loops_each_channel_in_the_drivers_layout() {
        let mut spui = Vec::new();
        for pair in 0..2u8 {
            for ch in 0..2u8 {
                let mut block = [0x10 * ch + pair; ADPCM_BLOCK];
                block[0] = 0x12; // filter 1, shift 2
                block[1] = 0x03; // the encoder's loop flags
                spui.extend_from_slice(&block);
            }
        }
        let t = LoopTrack::from_spui(&spui).unwrap();
        assert_eq!(t.channels[0].len(), 32);
        assert!(t.channels.iter().all(|c| c[1] == 0 && c[17] == 0));
        let mut half = vec![0u8; CHANNEL_CHUNK];
        t.read(0, &mut half);
        assert_eq!(&half[..32], &t.channels[0][..]);
        assert_eq!(&half[32..64], &t.channels[0][..], "the left channel loops within its half");
        t.read(CHANNEL_CHUNK as u64, &mut half);
        assert_eq!(&half[..32], &t.channels[1][..], "the second half is the right channel");
        assert!(LoopTrack::from_spui(&spui[..16]).is_err());
        let mut bad = spui.clone();
        bad[0] = 0x5D;
        assert!(LoopTrack::from_spui(&bad).is_err());
    }

    /// The disc serves a fetched track under its own sectors and passes the
    /// rest to the disc beneath; a name never fetched is the disc's.
    #[test]
    fn the_disc_serves_a_fetched_track_beside_the_discs_files() {
        struct Under;
        impl snd::Disc for Under {
            fn search(&mut self, name: &str) -> Option<(u32, u32)> {
                (name == "\\BGM\\BATTLE01.BGM;1").then_some((100, 4096))
            }
            fn read(&mut self, lsn: u32, _: u32, buf: &mut [u8]) -> bool {
                buf.fill(lsn as u8);
                true
            }
        }
        let name = snd::driver::cd_name(&bgm_path("testtrack"));
        let mut d = ArenaDisc::wrap(Box::new(Under));
        assert_eq!(d.search(&name), None);
        let spui: Vec<u8> = (0..64).map(|i| if i % 16 == 0 { 0x01 } else { i as u8 }).collect();
        TRACKS.lock().unwrap().get_or_insert_with(HashMap::new).insert(name.clone(), Arc::new(LoopTrack::from_spui(&spui).unwrap()));
        assert_eq!(d.search("\\BGM\\BATTLE01.BGM;1"), Some((100, 4096)));
        let (at, size) = d.search(&name).unwrap();
        assert!(at >= FIRST_SECTOR && size == STREAM_BYTES && d.ready(&name));
        let mut buf = vec![0u8; SECTOR];
        assert!(d.read(at, 1, &mut buf));
        assert_eq!(&buf[..4], &[0x01, 0, 2, 3]);
        assert!(d.read(100, 1, &mut buf) && buf[0] == 100);
        assert!(!d.ready(&snd::driver::cd_name(HUSH)), "the hush never starts");
        assert_eq!(want("no-such-track"), None);
        TRACKS.lock().unwrap().as_mut().unwrap().remove(&name);
    }

    /// The kit's track itself (`EQOA_ARENA_TRACK`: its file), when there is one
    /// to hand: the size and SHA-256 written here, and a track that parses.
    #[test]
    fn the_known_track_is_the_file() {
        let Some(p) = std::env::var_os("EQOA_ARENA_TRACK") else {
            eprintln!("SKIP: no EQOA_ARENA_TRACK");
            return;
        };
        let b = std::fs::read(p).unwrap();
        let k = &KNOWN[0];
        assert_eq!((b.len(), hex(&Sha256::digest(&b)).as_str()), (k.size, k.sha256));
        assert!(LoopTrack::from_spui(&b).is_ok());
    }
}
