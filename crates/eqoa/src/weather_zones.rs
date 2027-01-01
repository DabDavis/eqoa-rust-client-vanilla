//! The regional weather a server sends (go-eqoa-server's 0x7E94,
//! `net::weather`; board entry #1550): each 2000x2000 zone's timelines kept as
//! they last came, sampled at the camera as `Grid::profile_blend` blends the
//! terrain's profiles (the four 500x500 squares' centres round it, bilinear),
//! and what the client draws of it on its own paths: the storms' fog
//! (`fog`, `viewer::lit`), the sand's drops (`vi::atmosphere::Sand`), the name
//! plates' fade (`Play::plates`' labels) and the wind's bed (`WindBed`, after
//! the sound driver). Rain and snow still come as the retail bytes (0x00C5/
//! 0x00C7) to the game's atmosphere; a sandstorm is byte 0 there and a
//! whiteout byte 6 (heavy snow), which this draws the rest of.
//!
//! Options' Weather scales every weight (`Sample::scaled`): at 0 nothing is
//! drawn and the server is told to send nothing (`Session::agree_weather`).
//! `/weatherpreview` (`Preview`) is the client's own, never sent: it stands in
//! for the sample until turned off or the world changes.

use net::weather::{self as wx, Timeline, Zone};
use std::collections::HashMap;

/// A zone's side, and a square's.
pub const ZONE: f32 = 2000.0;
pub const SQUARE: f32 = 500.0;

/// The weather at a place: each kind's weight (0 to 1), the wind (units a
/// second, x and z), and the heaviest square's seed and time (seconds since
/// its timeline began), which the wind's gusts take.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sample {
    pub rain: f32,
    pub snow: f32,
    pub sand: f32,
    pub whiteout: f32,
    pub wind: [f32; 2],
    pub seed: u32,
    pub time_s: f32,
}

impl Sample {
    /// How much weather there is: the weights' sum, at most 1.
    pub fn intensity(&self) -> f32 {
        (self.rain + self.snow + self.sand + self.whiteout).min(1.0)
    }

    /// Every weight through Options' Weather at `share` of `SHARE_FULL`.
    pub fn scaled(mut self, share: u8) -> Sample {
        let k = share.min(crate::settings::SHARE_FULL) as f32 / crate::settings::SHARE_FULL as f32;
        self.rain *= k;
        self.snow *= k;
        self.sand *= k;
        self.whiteout *= k;
        self
    }

    fn add(&mut self, kind: u8, w: f32) {
        match kind {
            wx::RAIN => self.rain += w,
            wx::SNOW => self.snow += w,
            wx::SAND => self.sand += w,
            wx::WHITEOUT => self.whiteout += w,
            _ => {}
        }
    }
}

/// A square's rain, for the waterspouts (`tempest`): what every player near it
/// is sent the same of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Square {
    pub sx: i32,
    pub sz: i32,
    pub rain: f32,
    pub wind: [f32; 2],
    pub seed: u32,
    /// seconds since its timeline began
    pub time_s: f64,
    /// a preview's: as many waterspouts as there is room for
    pub preview: bool,
}

/// The squares within `reach` of (x, z), along each axis.
fn squares_near(x: f32, z: f32, reach: f32) -> impl Iterator<Item = (i32, i32)> {
    let of = |v: f32| (v / SQUARE).floor() as i32;
    let (from, to) = (of(x - reach), of(x + reach));
    (of(z - reach)..=of(z + reach)).flat_map(move |sz| (from..=to).map(move |sx| (sx, sz)))
}

/// `/weatherpreview`'s: a kind at a strength, the wind (4, 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub kind: u8,
    pub strength: f32,
}

impl Preview {
    /// `/weatherpreview rain|snow|sand|whiteout|clear [light|moderate|heavy]`:
    /// Some(Some(..)) a preview, Some(None) `off`, None not understood.
    pub fn parse(arg: &str) -> Option<Option<Preview>> {
        let mut w = arg.split_whitespace().map(|s| s.to_ascii_lowercase());
        let kind = match w.next()?.as_str() {
            "off" => return Some(None),
            "clear" => wx::CLEAR,
            "rain" => wx::RAIN,
            "snow" => wx::SNOW,
            "sand" | "sandstorm" => wx::SAND,
            "whiteout" => wx::WHITEOUT,
            _ => return None,
        };
        let strength = match w.next().as_deref() {
            None | Some("heavy") => 1.0,
            Some("moderate") | Some("medium") => 0.5,
            Some("light") => 0.15,
            Some(_) => return None,
        };
        Some(Some(Preview { kind, strength }))
    }

    /// The retail byte a rain, snow or whiteout preview sets the game's atmosphere to
    /// (1-3 rain, 4-6 snow; a whiteout's snow is heavy); None for the rest.
    pub fn retail_byte(&self) -> Option<u8> {
        let step = if self.strength >= 0.75 {
            3
        } else if self.strength >= 0.325 {
            2
        } else {
            1
        };
        match self.kind {
            wx::RAIN => Some(step),
            wx::SNOW => Some(3 + step),
            // as the server sends it: a whiteout's snow at its heaviest
            wx::WHITEOUT => Some(6),
            _ => None,
        }
    }

    /// The squares it rains on within `reach` of (x, z): all of them, or none.
    pub fn squares(&self, x: f32, z: f32, reach: f32, now_ms: i64) -> Vec<Square> {
        if self.kind != wx::RAIN {
            return Vec::new();
        }
        squares_near(x, z, reach).map(|(sx, sz)| Square { sx, sz, rain: self.strength, wind: [4.0, 1.0], seed: 0, time_s: now_ms as f64 / 1000.0, preview: true }).collect()
    }

    pub fn sample(&self, now_ms: i64) -> Sample {
        let mut s = Sample { wind: [4.0, 1.0], seed: 0, time_s: now_ms as f32 / 1000.0, ..Default::default() };
        s.add(self.kind, self.strength);
        s
    }
}

/// A timeline's weights at `t` ms after its message came: between two phases
/// a and b the weather eases (smoothstep) from a's kind at a's strength to
/// b's at b's; outside the first and last phase, nothing. Clear weighs
/// nothing.
pub fn timeline_weights(tl: &Timeline, t: i64) -> Sample {
    let mut s = Sample::default();
    let ph = &tl.phases;
    let (Some(first), Some(last)) = (ph.first(), ph.last()) else { return s };
    if t < first.at_ms as i64 || t > last.at_ms as i64 {
        return s;
    }
    for w in ph.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t < a.at_ms as i64 || t > b.at_ms as i64 {
            continue;
        }
        let mut k = (t - a.at_ms as i64) as f32 / (b.at_ms as i64 - a.at_ms as i64) as f32;
        k = k * k * (3.0 - 2.0 * k);
        s.add(a.kind, a.strength as f32 / 255.0 * (1.0 - k));
        s.add(b.kind, b.strength as f32 / 255.0 * k);
        break;
    }
    s
}

/// The zones the server last sent, each with when it came (ms on the
/// caller's clock), for one world at a time, and the preview.
#[derive(Default)]
pub struct Zones {
    world: Option<i32>,
    zones: HashMap<(u8, u16, u16), (i64, Zone)>,
    pub preview: Option<Preview>,
}

impl Zones {
    /// The player's world is `world`: another clears what was kept and ends a
    /// preview (true when one ended).
    pub fn set_world(&mut self, world: i32) -> bool {
        if self.world == Some(world) {
            return false;
        }
        self.world = Some(world);
        self.zones.clear();
        self.preview.take().is_some()
    }

    /// A message's zones, come at `now_ms`: each replaces what was kept of
    /// it. A zone of another world than the player's is not kept.
    pub fn take(&mut self, zones: Vec<Zone>, now_ms: i64) {
        for z in zones {
            if self.world.is_some_and(|w| w != z.world as i32) {
                continue;
            }
            self.zones.insert((z.world, z.col, z.row), (now_ms, z));
        }
    }

    pub fn len(&self) -> usize {
        self.zones.len()
    }

    /// Square (sx, sz)'s weights at `now_ms` and its weight for the seed's
    /// pick, and its timeline (none: clear).
    fn square(&self, world: u8, sx: i32, sz: i32, now_ms: i64) -> Option<(Sample, &Timeline, i64)> {
        let (col, row) = (sx.div_euclid(4), sz.div_euclid(4));
        if !(0..=u16::MAX as i32).contains(&col) || !(0..=u16::MAX as i32).contains(&row) {
            return None;
        }
        let (at, z) = self.zones.get(&(world, col as u16, row as u16))?;
        let bit = wx::square_bit(sx, sz);
        let tl = z.timelines.iter().find(|t| t.squares & bit != 0)?;
        let t = now_ms - at;
        Some((timeline_weights(tl, t), tl, t))
    }

    /// The squares it rains on within `reach` of (x, z) in `world` at `now_ms`
    /// (the preview's, when there is one).
    pub fn squares(&self, world: i32, x: f32, z: f32, reach: f32, now_ms: i64) -> Vec<Square> {
        if let Some(p) = self.preview {
            return p.squares(x, z, reach, now_ms);
        }
        let Ok(world) = u8::try_from(world) else { return Vec::new() };
        squares_near(x, z, reach)
            .filter_map(|(sx, sz)| {
                let (q, tl, t) = self.square(world, sx, sz, now_ms)?;
                let from = tl.phases.first()?.at_ms as i64;
                (q.rain > 0.0).then_some(Square { sx, sz, rain: q.rain, wind: tl.wind, seed: tl.seed, time_s: (t - from) as f64 / 1000.0, preview: false })
            })
            .collect()
    }

    /// The weather at (x, z) in `world` at `now_ms`: the four squares'
    /// centres round it (500*i + 250), bilinear, a square of a zone not kept
    /// clear; the wind likewise; the seed and time of the heaviest. The
    /// preview, when there is one, in its place. Not yet scaled by Options'
    /// Weather.
    pub fn sample(&self, world: i32, x: f32, z: f32, now_ms: i64) -> Sample {
        if let Some(p) = self.preview {
            return p.sample(now_ms);
        }
        let mut s = Sample::default();
        if !(0..=255).contains(&world) {
            return s;
        }
        let (u, v) = ((x - SQUARE * 0.5) / SQUARE, (z - SQUARE * 0.5) / SQUARE);
        let (i0, j0) = (u.floor(), v.floor());
        let (fx, fz) = (u - i0, v - j0);
        let mut best = 0.0f32;
        for (di, dj, w) in [(0, 0, (1.0 - fx) * (1.0 - fz)), (1, 0, fx * (1.0 - fz)), (0, 1, (1.0 - fx) * fz), (1, 1, fx * fz)] {
            if w <= 0.0 {
                continue;
            }
            let Some((q, tl, t)) = self.square(world as u8, i0 as i32 + di, j0 as i32 + dj, now_ms) else { continue };
            s.rain += q.rain * w;
            s.snow += q.snow * w;
            s.sand += q.sand * w;
            s.whiteout += q.whiteout * w;
            s.wind[0] += tl.wind[0] * w;
            s.wind[1] += tl.wind[1] * w;
            let heavy = q.intensity() * w;
            if heavy > best {
                best = heavy;
                s.seed = tl.seed;
                s.time_s = (t - tl.phases.first().map_or(0, |p| p.at_ms as i64)) as f32 / 1000.0;
            }
        }
        s
    }
}

/// How fast a storm drawn may thin: its weights fall at most this much a
/// second (heavy to clear in 2 s; the server's quickest fade is 1 s). The
/// game never changes its weather within a frame either: its own fades run
/// over 30 s (`ProcessTransitions`, `p608` a 30th a second).
pub const FALL_PER_S: f32 = 0.5;

/// The weather drawn this frame from the one drawn `dt_s` seconds before
/// (`drawn`) and the sample now (`now`): each weight rises to the sample's at
/// once and falls toward it no faster than `FALL_PER_S`, so a sample that
/// reads clear for a frame (the owner, 2026-11-23: "sometimes in a heavy sand
/// storm when you rotate the camera you can see clear for a frame") thins
/// the storm by a hundredth, not to nothing. The wind, seed and time are the
/// sample's while it has weather, else the last drawn's.
pub fn hold(drawn: &Sample, now: &Sample, dt_s: f32) -> Sample {
    let fall = FALL_PER_S * dt_s.max(0.0);
    let held = |d: f32, n: f32| n.max(d - fall).max(0.0);
    let mut s = if now.intensity() > 0.0 { *now } else { Sample { wind: drawn.wind, seed: drawn.seed, time_s: drawn.time_s, ..Default::default() } };
    s.rain = held(drawn.rain, now.rain);
    s.snow = held(drawn.snow, now.snow);
    s.sand = held(drawn.sand, now.sand);
    s.whiteout = held(drawn.whiteout, now.whiteout);
    s
}

/// Whether env flags off the camera's leaf (`GetEnvFlags`) put it in a
/// liquid, where a storm's fog gives way to the game's own: water, slime,
/// lava or mud (1, 2, 4, 8). A place in no leaf (`!0`, the game's answer
/// there) is no liquid to a storm: the camera passing such a place for a
/// frame does not lift it.
pub fn in_liquid(flags: u32) -> bool {
    flags != !0 && flags & 0xF != 0
}

/// How fast the roof's hold on a storm comes and goes (`roofed`): all of it
/// in a second.
pub const ROOF_PER_S: f32 = 1.0;

/// A storm's fog (near, far) under `roof` (0 to 1: how much a roof over the
/// character holds it off, eased by `ROOF_PER_S`): at all of it the near
/// kept off to 6 and the far four times, between in proportion. A roof the
/// probe (every 100 ms) finds for one probe moves it a tenth, not to four
/// times at once.
pub fn roofed(near: f32, far: f32, roof: f32) -> (f32, f32) {
    let k = roof.clamp(0.0, 1.0);
    (near + (near.max(6.0) - near) * k, far * (1.0 + 3.0 * k))
}

/// The storms' fog: its distances, its colour, how much weather there is,
/// and how far the sky moves toward the colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    pub near: f32,
    pub far: f32,
    pub color: [f32; 3],
    pub intensity: f32,
    /// the sky's move toward `color` overhead (`sky_share`: sand, whiteout
    /// and snow, at most 1); low it is `look` of `color`
    /// (`render::storm_sky_share`)
    pub sky: f32,
    /// How much of the storm's look is drawn (`look` of `intensity`, 0 to 1):
    /// the fog brought in from the game's, the sky low and the fog's way of
    /// measuring (`render::View::storm_fog`) all come in by it.
    pub look: f32,
}

/// A storm's strength (its sample's intensity) from which its whole look is
/// drawn (`look`): a light storm's, the server's lightest (0.15).
pub const LOOK_FULL: f32 = 0.15;

/// How much of a storm's look a sample of `intensity` is drawn with (0 to
/// 1): none at 0, all of it from `LOOK_FULL`, a smoothstep between. A storm's
/// look is a fog far nearer than the game's (its near 0.08 of a far capped at
/// 800, against the game's 250), the sky low all its colour and the fog
/// measured from the eye. When any storm at all drew all of it, a storm
/// square's faintest edge (the bilinear blend gives it a hundredth a few
/// units from the next square's centre line, and none past it) put the whole
/// look on a frame: a player standing on that line saw the sky, the low sun
/// and the far hills flip between two looks as they stepped a few units
/// (Heirloom petitions 4246 and 4247: a desert square's sandstorm beside
/// Freeport's shore at dusk). Every storm's start did the same at its fade's
/// first frame.
pub fn look(intensity: f32) -> f32 {
    let t = (intensity / LOOK_FULL).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Each kind's fog colour by day.
const COLORS: [(u8, [f32; 3]); 4] = [(wx::RAIN, [0.42, 0.47, 0.50]), (wx::SNOW, [0.72, 0.77, 0.81]), (wx::SAND, [0.65, 0.49, 0.29]), (wx::WHITEOUT, [0.87, 0.90, 0.92])];

/// The night's dimming of the storms' colour: 1 at midnight, 0 from 6:00 to
/// 18:00, straight between.
pub fn night(hour: f32) -> f32 {
    if hour < 6.0 {
        1.0 - hour / 6.0
    } else if hour > 18.0 {
        (hour - 18.0) / 6.0
    } else {
        0.0
    }
}

/// The fog a sample makes at `hour` (none when there is no weather): far =
/// min(800, 1 / (rain²/200 + snow²/100 + sand²/40 + whiteout²/20)), near
/// 0.08 of it, the kinds' colours by weight, dimmed by night.
pub fn fog(s: &Sample, hour: f32) -> Option<Fog> {
    let intensity = s.intensity();
    if intensity <= 0.0 {
        return None;
    }
    let k = s.rain * s.rain / 200.0 + s.snow * s.snow / 100.0 + s.sand * s.sand / 40.0 + s.whiteout * s.whiteout / 20.0;
    let mut far = (1.0 / k.max(1e-5)).min(800.0);
    let sum = s.rain + s.snow + s.sand + s.whiteout;
    // Advanced Weather draws the storm's own banks (`tempest`): the flat fog
    // stands farther off behind them
    let mut near = 0.08;
    if crate::tempest::on() {
        let to = |rain: f32| (far * (s.rain * rain + s.snow * 2.6 + s.sand * 2.4 + s.whiteout * 1.8) / sum).min(800.0);
        // rain's not so far as the snow's: the farthest that is drawn is much
        // of a frame's time and little to be seen through the rain (Jibrish,
        // 2026-12-28). As much as that brings it in it begins farther off, so
        // the middle distance stays as clear
        let (off, by) = (to(2.6), to(2.0));
        near += 0.17 * (1.0 - by / off) / (1.0 - 2.0 / 2.6);
        far = by;
    }
    let mut color = [0.0f32; 3];
    for (kind, c) in COLORS {
        let w = match kind {
            wx::RAIN => s.rain,
            wx::SNOW => s.snow,
            wx::SAND => s.sand,
            _ => s.whiteout,
        } / sum;
        for i in 0..3 {
            color[i] += c[i] * w;
        }
    }
    let dim = 1.0 - 0.78 * night(hour);
    Some(Fog { near: near * far, far, color: color.map(|c| c * dim), intensity, sky: sky_share(s), look: look(intensity) })
}

/// `c`, a colour of the game's clear night, as a storm's air shows it. From
/// 19:00 to 5:00 the clear sun, sky and fog are violet (`vi::tod`), and only
/// rain and snow have the game's grey overcast ones (their retail byte): a
/// sandstorm brought that violet fog up close and everything went lilac (Live
/// petition 8252). So as far as `c` is violet (its blue over its green) and
/// the storm's look is drawn it becomes the storm's own colour, as bright as
/// `c`; a day's or an overcast's colour stays as it is.
pub fn veiled(c: [f32; 3], storm: [f32; 3], look: f32) -> [f32; 3] {
    let bright = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let violet = if c[2] > 0.0 { ((c[2] - c[1]) / c[2] * 1.3).clamp(0.0, 1.0) } else { 0.0 };
    let (k, by) = (violet * look.clamp(0.0, 1.0), bright(c) / bright(storm).max(1e-4));
    [0, 1, 2].map(|i| c[i] + (storm[i] * by - c[i]) * k)
}

/// How much of a storm's fog colour its sky takes overhead (`Fog::sky`,
/// `render::storm_sky_share`): sand, whiteout and snow by their strengths, all
/// of it at heavy (no stars, sun or moon through it); rain none (its retail
/// byte gives the game's overcast sky).
pub fn sky_share(s: &Sample) -> f32 {
    (s.sand + s.whiteout + s.snow).clamp(0.0, 1.0)
}

/// A name plate's alpha at `distance` in the storms' fog (near, far and the
/// storm's `look`): fading out across it, none past it, as much as the
/// storm's look (a storm's faint edge barely fades a plate).
pub fn plate_alpha(fog: Option<(f32, f32, f32)>, distance: f32) -> f32 {
    match fog {
        Some((near, far, look)) if far > near => 1.0 - look.clamp(0.0, 1.0) * ((distance - near) / (far - near)).clamp(0.0, 1.0),
        _ => 1.0,
    }
}

/// The wind's gusts at `t` seconds of the zone's time.
pub fn gust(seed: u32, t: f32) -> f32 {
    0.75 + 0.15 * (0.7 * t + (seed & 255) as f32).sin() + 0.1 * (1.31 * t).sin()
}

/// The wind bed's loudness: the snow, sand and whiteout's weight in gusts,
/// by the ambience's volume (the Music Volume, `sound::AMBIENCE_CLASS`), half
/// in the open and 0.07 under a roof or by a wall upwind, at most 0.7. No disc
/// wind sound exists.
pub fn wind_target(s: &Sample, volume: f32, sheltered: bool) -> f32 {
    let open = if sheltered { 0.07 } else { 0.5 };
    ((s.snow + s.sand + s.whiteout) * gust(s.seed, s.time_s) * volume * open).clamp(0.0, 0.7)
}

/// A synthesised wind: per channel, white noise (xorshift32) low-passed, added
/// to the driver's mix at a gain eased toward its target 0.0003 a frame.
#[derive(Clone, Debug)]
pub struct WindBed {
    rng: u32,
    low: [f32; 2],
    gain: f32,
    pub target: f32,
}

impl Default for WindBed {
    fn default() -> Self {
        WindBed { rng: 0x9E37_79B9, low: [0.0; 2], gain: 0.0, target: 0.0 }
    }
}

impl WindBed {
    fn noise(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// The bed added to interleaved stereo frames.
    pub fn mix(&mut self, pcm: &mut [i16]) {
        if self.gain == 0.0 && self.target == 0.0 {
            return;
        }
        for f in pcm.chunks_mut(2) {
            if self.gain < self.target {
                self.gain = (self.gain + 0.0003).min(self.target);
            } else if self.gain > self.target {
                self.gain = (self.gain - 0.0003).max(self.target);
            }
            for (c, v) in f.iter_mut().enumerate() {
                let n = self.noise();
                self.low[c] = self.low[c] * 0.994 + n * 0.006;
                *v = (*v as f32 + self.low[c] * self.gain * 20000.0).clamp(-32768.0, 32767.0) as i16;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::weather::Phase;

    fn tl(squares: u16, kind: u8) -> Timeline {
        Timeline {
            squares,
            revision: 1,
            seed: 7,
            wind: [3.0, 0.0],
            phases: vec![
                Phase { at_ms: 0, kind: wx::CLEAR, strength: 0 },
                Phase { at_ms: 1000, kind, strength: 255 },
                Phase { at_ms: 9000, kind, strength: 255 },
                Phase { at_ms: 10_000, kind: wx::CLEAR, strength: 0 },
            ],
        }
    }

    /// A storm's air takes none of the clear night's violet: at midnight it is
    /// the sand's colour and as bright; a storm hardly begun leaves it, and a
    /// day's colour is left as it is whatever the storm (Live petition 8252).
    #[test]
    fn a_storm_is_never_violet() {
        let sand = fog(&Sample { sand: 0.15, ..Default::default() }, 0.0).unwrap();
        let bright = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        for violet in [[70.0, 0.0, 190.0], [90.0, 0.0, 255.0], [120.0, 55.0, 240.0], [170.0, 55.0, 240.0]] {
            let v = violet.map(|c: f32| c / 255.0);
            let c = veiled(v, sand.color, sand.look);
            assert!(c[0] >= c[1] && c[1] >= c[2], "the sand's: {c:?} of {v:?}");
            assert!((bright(c) - bright(v)).abs() < 0.01, "as bright: {c:?} of {v:?}");
            assert_eq!(veiled(v, sand.color, 0.0), v, "no storm, no change");
        }
        for day in [[1.0, 0.98, 0.94], [1.0, 0.686, 0.216], [0.2, 0.2, 0.2]] {
            assert_eq!(veiled(day, sand.color, 1.0), day);
        }
    }

    /// Across a phase the weight eases (smoothstep): half way it is half; at
    /// the peak whole; before the first phase and after the last, none.
    #[test]
    fn a_timeline_eases_across_a_phase() {
        let t = tl(1, wx::SAND);
        assert_eq!(timeline_weights(&t, -1).sand, 0.0);
        assert_eq!(timeline_weights(&t, 0).sand, 0.0);
        assert!((timeline_weights(&t, 500).sand - 0.5).abs() < 1e-6);
        assert!(timeline_weights(&t, 250).sand < 0.25, "eased in: {}", timeline_weights(&t, 250).sand);
        assert_eq!(timeline_weights(&t, 5000).sand, 1.0);
        assert_eq!(timeline_weights(&t, 10_000).sand, 0.0);
        assert_eq!(timeline_weights(&t, 10_001), Sample::default(), "after the last, nothing");
        assert_eq!(timeline_weights(&t, 5000).rain, 0.0, "the control: no other kind");
    }

    /// The sample is the squares' centres' bilinear blend: on the edge
    /// between a sand square and a clear one, half; at the sand square's
    /// centre, whole; a zone not kept is clear. Its time counts from the
    /// message's receipt.
    #[test]
    fn the_sample_blends_across_a_square_edge() {
        let mut z = Zones::default();
        z.set_world(0);
        // zone (1, 0): x 2000..4000; its square sx 4 (bit 0) sand
        z.take(vec![Zone { world: 0, col: 1, row: 0, timelines: vec![tl(1, wx::SAND)] }], 100_000);
        let at = 100_000 + 5000;
        assert_eq!(z.sample(0, 2250.0, 250.0, at).sand, 1.0, "the square's centre");
        let edge = z.sample(0, 2500.0, 250.0, at);
        assert!((edge.sand - 0.5).abs() < 1e-6, "half on the edge: {edge:?}");
        assert!((edge.wind[0] - 1.5).abs() < 1e-6, "the wind likewise");
        assert_eq!(edge.seed, 7);
        assert!((edge.time_s - 5.0).abs() < 1e-6);
        let west = z.sample(0, 2000.0, 250.0, at);
        assert!((west.sand - 0.5).abs() < 1e-6, "half from a zone not kept (clear): {west:?}");
        assert_eq!(z.sample(0, 2250.0, 250.0, 100_000 + 20_000).sand, 0.0, "after its end");
        assert_eq!(z.sample(1, 2250.0, 250.0, at).sand, 0.0, "another world's");
        // another world clears it
        z.set_world(1);
        assert_eq!(z.len(), 0);
    }

    /// The fog: heavy whiteout 20 far, heavy sand 40, rain 200 at most 800;
    /// none when clear; near 0.08 of far; at night darker.
    #[test]
    fn the_storms_fog() {
        let f = |s: Sample| fog(&s, 12.0);
        assert_eq!(f(Sample { whiteout: 1.0, ..Default::default() }).unwrap().far, 20.0);
        assert_eq!(f(Sample { sand: 1.0, ..Default::default() }).unwrap().far, 40.0);
        let r = f(Sample { rain: 1.0, ..Default::default() }).unwrap();
        assert_eq!((r.far, r.near), (200.0, 16.0));
        assert_eq!(f(Sample { rain: 0.01, ..Default::default() }).unwrap().far, 800.0);
        assert_eq!(f(Sample::default()), None, "clear: no fog");
        let sand = f(Sample { sand: 1.0, ..Default::default() }).unwrap();
        assert_eq!((sand.color, sand.sky), ([0.65, 0.49, 0.29], 1.0));
        // the sky's share overhead: heavy sand, whiteout and snow all of it (no
        // stars through them), moderate in proportion, rain none (the control)
        assert_eq!(f(Sample { snow: 1.0, ..Default::default() }).unwrap().sky, 1.0);
        assert_eq!(f(Sample { whiteout: 1.0, ..Default::default() }).unwrap().sky, 1.0);
        assert_eq!(f(Sample { sand: 0.5, ..Default::default() }).unwrap().sky, 0.5);
        assert_eq!(f(Sample { rain: 1.0, ..Default::default() }).unwrap().sky, 0.0);
        let night = fog(&Sample { sand: 1.0, ..Default::default() }, 0.0).unwrap();
        assert!((night.color[0] - 0.65 * 0.22).abs() < 1e-6);
    }

    /// Options' Weather at 0: nothing; at 50, half.
    #[test]
    fn the_slider_scales_every_weight() {
        let s = Sample { rain: 0.4, snow: 0.2, sand: 1.0, whiteout: 0.6, wind: [3.0, 1.0], ..Default::default() };
        let off = s.scaled(0);
        assert_eq!((off.intensity(), fog(&off, 12.0)), (0.0, None));
        assert_eq!(off.wind, s.wind);
        assert_eq!(s.scaled(50).sand, 0.5);
        assert_eq!(s.scaled(100), s);
    }

    /// A preview stands in for the sample until off; a world change ends it.
    #[test]
    fn the_preview_ends_on_a_world_change() {
        let mut z = Zones::default();
        z.set_world(0);
        z.preview = Preview::parse("sand").unwrap();
        assert_eq!(z.sample(0, 0.0, 0.0, 0).sand, 1.0);
        assert_eq!(z.preview.unwrap().retail_byte(), None);
        assert_eq!(Preview::parse("snow moderate").unwrap().unwrap().retail_byte(), Some(5));
        assert_eq!(Preview::parse("rain light").unwrap().unwrap().retail_byte(), Some(1));
        assert_eq!(Preview::parse("whiteout light").unwrap().unwrap().retail_byte(), Some(6));
        assert_eq!(Preview::parse("off"), Some(None));
        assert_eq!(Preview::parse("hail"), None);
        assert!(!z.set_world(0), "the same world: kept");
        assert!(z.preview.is_some());
        assert!(z.set_world(2), "another world ends it");
        assert_eq!(z.sample(2, 0.0, 0.0, 0), Sample::default());
    }

    /// A heavy sandstorm whose sample reads clear for one frame at 165 Hz (or
    /// at 30) is drawn as thick as before but a hair, then as heavy again:
    /// its fog's far moves by under 1%, never to none. Held, it thins at
    /// `FALL_PER_S` (clear in 2 s) when the storm really ends; it thickens at
    /// once. The control: the sample alone, which had no fog that frame.
    #[test]
    fn a_storm_never_drops_for_a_frame() {
        let heavy = Sample { sand: 1.0, wind: [4.0, 1.0], seed: 7, time_s: 3.0, ..Default::default() };
        let clear = Sample::default();
        assert_eq!(fog(&clear, 12.0), None, "the control: the sample alone has no fog that frame");
        for hz in [30.0f32, 165.0] {
            let dt = 1.0 / hz;
            let drawn = hold(&heavy, &heavy, dt);
            assert_eq!(drawn, heavy, "steady: the sample");
            let blink = hold(&drawn, &clear, dt);
            let f = fog(&blink, 12.0).expect("a storm still drawn");
            let far = fog(&heavy, 12.0).unwrap().far;
            assert!(f.far >= far && f.far < far * 1.04, "{hz} Hz: far {} against {far}", f.far);
            assert_eq!((blink.wind, blink.seed), (heavy.wind, heavy.seed), "its wind kept");
            assert_eq!(hold(&blink, &heavy, dt), heavy, "{hz} Hz: back at once");
        }
        // a storm that ends thins over 2 s, whatever the frame rate
        for hz in [30.0f32, 165.0] {
            let mut d = heavy;
            let mut t = 0.0;
            while d.intensity() > 0.0 {
                d = hold(&d, &clear, 1.0 / hz);
                t += 1.0 / hz;
            }
            assert!((t - 1.0 / FALL_PER_S).abs() < 0.05, "{hz} Hz: clear after {t} s");
        }
        // a lighter sample is followed down at the rate, a heavier up at once
        let half = Sample { sand: 0.5, ..heavy };
        assert!((hold(&heavy, &half, 0.1).sand - 0.95).abs() < 1e-6);
        assert_eq!(hold(&half, &heavy, 0.1).sand, 1.0);
    }

    /// Advanced Weather's rain has its flat fog at twice the game's distance,
    /// begun farther off; a light rain's, at the 800 none goes past, and the
    /// other storms' are where they were. The control, the option off: the
    /// game's own.
    #[test]
    fn advanced_weathers_rain_is_nearer_than_its_snow() {
        let at = |s: Sample| fog(&s, 12.0).map(|f| (f.near, f.far)).expect("a storm");
        let close = |a: (f32, f32), b: (f32, f32)| assert!((a.0 - b.0).abs() < 0.1 && (a.1 - b.1).abs() < 0.1, "{a:?} for {b:?}");
        let rain = |rain: f32| Sample { rain, ..Default::default() };
        {
            let _o = crate::tempest::tests::Options::set(0, 100);
            close(at(rain(1.0)), (16.0, 200.0));
        }
        let _o = crate::tempest::tests::Options::set(1, 100);
        close(at(rain(1.0)), (100.0, 400.0));
        close(at(rain(0.5)), (64.0, 800.0));
        close(at(Sample { snow: 1.0, ..Default::default() }), (20.8, 260.0));
        close(at(Sample { sand: 1.0, ..Default::default() }), (7.68, 96.0));
        // and no step on the way from the one to the other
        let mut last = at(rain(0.5));
        for k in 501..=1000 {
            let now = at(rain(k as f32 / 1000.0));
            assert!((now.0 - last.0).abs() < 2.0 && (now.1 - last.1).abs() < 3.5, "{last:?} to {now:?} at {k}");
            last = now;
        }
    }

    /// A liquid at the camera gives the storm's fog way to the game's; a
    /// place in no leaf (`!0`) is none. The control: every liquid bit.
    #[test]
    fn a_leaf_missed_is_no_liquid() {
        assert!(!in_liquid(!0), "no leaf: the storm stays");
        assert!(!in_liquid(0));
        for b in [1, 2, 4, 8] {
            assert!(in_liquid(b), "the control: liquid {b}");
        }
    }

    /// A roof found for one probe (100 ms) holds a heavy sand's fog (3.2 to
    /// 40) off by a tenth: the far 52, not 160. The control: a roof held a
    /// second, the old figures (near 6, far four times).
    #[test]
    fn a_roof_for_one_probe_barely_moves_the_fog() {
        assert_eq!(roofed(3.2, 40.0, 0.0), (3.2, 40.0));
        let (n, f) = roofed(3.2, 40.0, 0.1 * ROOF_PER_S);
        assert!((f - 52.0).abs() < 1e-4 && n < 3.5, "{n} {f}");
        assert_eq!(roofed(3.2, 40.0, 1.0), (6.0, 160.0), "the control: a roof held");
        assert_eq!(roofed(10.0, 100.0, 1.0), (10.0, 400.0), "a near past 6 kept");
    }

    /// A plate fades across the fog and is gone past it; in a storm's faint
    /// edge only as much as its look.
    #[test]
    fn plates_fade_in_the_fog() {
        assert_eq!(plate_alpha(None, 1000.0), 1.0);
        assert_eq!(plate_alpha(Some((2.0, 20.0, 1.0)), 1.0), 1.0);
        assert_eq!(plate_alpha(Some((2.0, 20.0, 1.0)), 11.0), 0.5);
        assert_eq!(plate_alpha(Some((2.0, 20.0, 1.0)), 25.0), 0.0);
        assert!((plate_alpha(Some((2.0, 20.0, 0.1)), 25.0) - 0.9).abs() < 1e-6, "a faint storm's");
    }

    /// A storm's look comes in with its strength: none at 0, all of it from a
    /// light storm's, never in a step. The control: a light storm and up are
    /// drawn as before.
    #[test]
    fn a_storms_look_comes_in_with_its_strength() {
        assert_eq!(look(0.0), 0.0);
        assert!(look(0.0015) < 0.001, "a hundredth of a light storm: {}", look(0.0015));
        assert_eq!(look(LOOK_FULL), 1.0, "the control: a light storm, all of it");
        assert_eq!(look(1.0), 1.0, "the control: a heavy one");
        let mut last = 0.0;
        for k in 1..=300 {
            let v = look(k as f32 * 0.001);
            assert!(v >= last && v - last < 0.0151, "rising smoothly at {k}: {v} after {last}");
            last = v;
        }
        assert_eq!(fog(&Sample { sand: 1.0, ..Default::default() }, 12.0).unwrap().look, 1.0);
        assert_eq!(fog(&Sample { rain: 0.15, ..Default::default() }, 12.0).unwrap().look, 1.0);
    }

    /// Heirloom petitions 4246 and 4247: a player a few units from the line
    /// where a storm square's share ends (the next square's centre) had the
    /// storm's whole look on one side and none on the other, and saw the sky
    /// flip as they stepped. Its look there is now a hair. The control: the
    /// sample does change across the line, a storm one side and none the
    /// other.
    #[test]
    fn a_step_across_a_storms_faintest_edge_changes_nothing_at_once() {
        let mut z = Zones::default();
        z.set_world(0);
        // zone (1, 0): x 2000..4000; its square sx 4 (x 2000..2500) a heavy sandstorm
        z.take(vec![Zone { world: 0, col: 1, row: 0, timelines: vec![tl(1, wx::SAND)] }], 100_000);
        let at = 100_000 + 5000;
        // the sand square's share ends on the next square's centre line, x 2750
        let (inside, outside) = (z.sample(0, 2747.0, 250.0, at), z.sample(0, 2753.0, 250.0, at));
        assert!(inside.sand > 0.0 && outside.sand == 0.0, "the control: {inside:?} against {outside:?}");
        assert!(fog(&outside, 18.0).is_none(), "the control: no storm past the line");
        let f = fog(&inside, 18.0).expect("the storm's edge");
        assert!(f.look < 0.01, "its look a hair: {}", f.look);
        assert!(plate_alpha(Some((f.near, f.far, f.look)), 300.0) > 0.99, "a plate there barely fades");
    }

    /// The wind bed is silent with no target, rises toward one, and keeps
    /// within the target's bound.
    #[test]
    fn the_wind_bed() {
        let mut b = WindBed::default();
        let mut pcm = vec![0i16; 9600];
        b.mix(&mut pcm);
        assert!(pcm.iter().all(|&v| v == 0), "no wind, nothing");
        b.target = 0.7;
        b.mix(&mut pcm);
        assert!(pcm.iter().any(|&v| v != 0));
        assert!(pcm.iter().all(|&v| (v as i32).abs() < 20000));
        assert_eq!(wind_target(&Sample { rain: 1.0, ..Default::default() }, 1.0, false), 0.0, "rain has no wind bed");
        assert!(wind_target(&Sample { sand: 1.0, ..Default::default() }, 1.0, false) > wind_target(&Sample { sand: 1.0, ..Default::default() }, 1.0, true));
    }
}
