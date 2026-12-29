//! The New Year's ball drop as this client draws it (go-eqoa-server's own;
//! jibrish, 2026-12-27: "a NYT style ball drop in freeport ... needs to sync up
//! to real time ... as [near] times square as possible"; `net::party` has the
//! message, the server's `handlers/newyear.go` the schedule).
//!
//! The server says its clock and the midnights each side of it; everything here
//! is a function of that clock alone ([`Stage::clock`]), nothing is kept from
//! frame to frame, so every player sees the same ball, second and burst:
//!
//! - **the ball** ([`ball`]): crystal faces and lamps at the top of its rod,
//!   down it over the last [`FALL`], lit at the bottom for [`PARTY`], then up;
//! - **the signs** ([`sign`]): lamps in a 5 by 7 letter, the place and the time
//!   left, the last ten seconds alone, then the year;
//! - **the fireworks** ([`volleys`]) from the show's spots for [`FINALE`], and a
//!   rocket for each one a player near sets off;
//! - **the dragons' breaths** ([`Roar`]) roaring up under them: the disc's own
//!   flame from Nagafen's mouth, many times its size, in fire, frost and venom
//!   (jibrish, 2026-12-27: "things like nagafens breath ... an ice breath, or a
//!   poison breath. They need to be cool and big");
//! - **confetti** round the eye while they last;
//! - **the song** ([`music`]): "Auld Lang Syne" from the stroke of midnight, once
//!   (jibrish, 2026-12-27: "it needs to be distinct as this will fire off at
//!   midnight on NYE");
//! - **night** ([`hour`]) over the show from [`DUSK`] before a drop, on this
//!   client's sky alone: the game's day is an hour long, and midnight must be dark.
//!
//! The rod, the lettering and the lights round the square are the server's
//! decorations (`decorlights`), so a client from before this draws those.
//!
//! The champagne ([`woozy`]) is the picture's last pass (`render::finish`).

use crate::decorlights::{BULB, REACH, STAR, lifted};
use glam::Vec3;
use net::party::{Party, Show, Sign};
use render::billboard::{Batch, Quad, Strips};
use render::finish::Woozy;
use std::cell::RefCell;
use web_time::Instant;

/// How long the ball takes down its rod, ms: the last minute.
const FALL: i64 = 60_000;
/// How long it stays lit at the bottom, and the year on the signs.
const PARTY: i64 = 600_000;
/// How long it takes back up.
const RISE: i64 = 30_000;
/// How long the fireworks go on.
const FINALE: i64 = 180_000;
/// How long before a drop the sky is dark, and how long it takes to be.
const DUSK: i64 = 600_000;
const DUSK_FADE: i64 = 45_000;
/// The ball's radius.
const BALL: f32 = 3.4;
/// A rocket's climb and its burst's life, seconds.
const CLIMB: f32 = 1.1;
const BURST: f32 = 2.9;
/// The most rockets of players' kept.
const MOST_ROCKETS: usize = 48;
/// The most of them drawn whole.
const FULL_ROCKETS: usize = 10;
/// The dragon's flame (SPELLFX.CSF), made for his mouth as he lunges.
const FLAME: u32 = 0xED1D_7C83;
/// How many times its own size a breath is drawn. A spell effect is a man's
/// size whoever casts it, so this is the drawing's, not the effect's.
const BREATH_SCALE: f32 = 5.0;
/// How long a breath is counted as under way, seconds, and the most of an element's at once:
/// a crowd's rockets past them still burst, without one.
const BREATH_LASTS: f32 = 4.0;
/// When each of a breath's flames leaves, ms: one is over in half a second.
const FLAMES: [i64; 4] = [0, 420, 840, 1260];
/// How bright one of its sprites is: hundreds lie over each other, white at the disc's.
const BREATH_BRIGHT: f32 = 0.23;
const MOST_BREATHS: usize = 6;
/// The song's track (`arenamusic`), and how long it plays, ms: once, to where it would come round again.
/// How long a Party Popper's confetti lasts, seconds, how many pieces of it,
/// and the most poppers drawn at once.
const POP: f32 = 6.4;
const PIECES: u32 = 230;
/// The arm's throw, before the paper leaves it: the disc's burst lands as the paper does.
const THROW: f32 = 0.85;
/// A streamer's beads.
const BEADS: u32 = 44;
const MOST_POPPERS: usize = 16;
pub const SONG: &str = "auldlangsyne";
const SONG_LASTS: u128 = 135_100;
/// How long before midnight the zone's music fades out, ms: under the last ten
/// seconds' count, and so that the song starts on the stroke.
const HUSH: i64 = 10_000;
/// The most confetti.
const CONFETTI: u32 = 320;

#[derive(Default)]
struct Stage {
    /// the show and when it came
    show: Option<(Show, Instant)>,
    /// kind, world, from, seed, when it came, and its breath begun
    rockets: Vec<(u8, u8, Vec3, u32, Instant, bool)>,
    /// Party Poppers gone off: world, from, to, seed, when it came
    poppers: Vec<(u8, Vec3, Vec3, u32, Instant)>,
    /// the midnight whose volleys' breaths have begun, up to which of them
    breathed: (i64, usize),
    /// sober at, the glasses, and when the first of them was drunk
    drunk: Option<(Instant, u8, Instant)>,
    /// the midnight whose song was begun here, and when
    song: Option<(i64, Instant)>,
    /// where the eye was last frame, and its world
    eye: Option<(i64, Vec3)>,
}

thread_local! {
    static STAGE: RefCell<Stage> = RefCell::default();
    static ROAR: RefCell<Roar> = RefCell::default();
}

/// The breaths: a spell effect player of its own for each element, run in a
/// small space and drawn [`BREATH_SCALE`] times as large about `about`.
#[derive(Default)]
struct Roar {
    of: [Option<Box<Element>>; 3],
}

struct Element {
    spells: crate::spells::Spells,
    about: Vec3,
    /// the actors breathing: where from, the way, and when it began
    live: Vec<Option<(Vec3, Vec3, Instant)>>,
    /// how many of its flames have left
    left: [usize; MOST_BREATHS],
}

/// A breath to begin: its element (0 fire, 1 frost, 2 venom), where from and to.
type Breath = (u8, Vec3, Vec3);

/// The breaths' turn: those due begun, the ones under way run on, at scene time
/// `ms`. An element's effects are read off the disc at its first breath, and
/// ahead of it, one a frame, once a show is near.
pub fn breathe(lib: &esf::Library, world: i64, eye: &vi::camera::Eye<vi::fpu::Ee>, ms: i64) {
    let at = Instant::now();
    let (due, near) = STAGE.with_borrow_mut(|s| {
        let from = Vec3::from(eye.position.to_array());
        (s.due(world, from, at), s.here(world, from, at).is_some())
    });
    ROAR.with_borrow_mut(|r| {
        if near && let Some(e) = r.of.iter_mut().find(|e| e.is_none()) {
            *e = Some(Box::new(Element::new(lib, ms)));
        }
        for b in due {
            r.of[(b.0 as usize).min(2)].get_or_insert_with(|| Box::new(Element::new(lib, ms))).begin(b, at);
        }
        for e in r.of.iter_mut().flatten() {
            e.run(lib, eye, ms, at);
        }
    });
}

impl Element {
    fn new(lib: &esf::Library, ms: i64) -> Element {
        Element { spells: crate::spells::Spells::load(lib, ms), about: Vec3::ZERO, live: vec![None; MOST_BREATHS], left: [0; MOST_BREATHS] }
    }

    fn begin(&mut self, (_, from, to): Breath, at: Instant) {
        if self.live.iter().all(|l| l.is_none()) && self.spells.quiet() {
            self.about = from;
        }
        if let Some(i) = self.live.iter().position(|l| l.is_none()) {
            (self.live[i], self.left[i]) = (Some((from, to, at)), 0);
        }
    }

    fn run(&mut self, lib: &esf::Library, eye: &vi::camera::Eye<vi::fpu::Ee>, ms: i64, at: Instant) {
        use crate::spells::{Body, Cast};
        use vi::fpu::F;
        use vi::geom::Matrix44;
        use vi::vect::Vect3;
        if self.live.iter().all(|l| l.is_none()) && self.spells.quiet() {
            self.spells.batches.clear();
            self.spells.strips.clear();
            return;
        }
        let small = |v: Vec3| (v - self.about) / BREATH_SCALE;
        let (mut bodies, mut casts) = (Vec::new(), Vec::new());
        for (i, l) in self.live.iter_mut().enumerate() {
            let Some((from, to, began)) = *l else { continue };
            let way = (to - from).normalize_or(Vec3::Y);
            // the actor's own ahead (+z) turned the breath's way
            let hpr = Vect3::<vi::fpu::Ee>::of(way.x.atan2(way.z), -way.y.clamp(-1.0, 1.0).asin(), 0.0);
            let (me, it) = (2 * i as i32, 2 * i as i32 + 1);
            for (actor, p) in [(me, small(from)), (it, small(to))] {
                let m = Matrix44::transform(&hpr, F::ONE, &Vect3::of(p.x, p.y, p.z));
                bodies.push(Body { actor, sprite: None, transform: m, centre: m, attack: [11, 11], projectile: [None; 2], wisp: None });
            }
            let old = at.saturating_duration_since(began);
            if self.left[i] < FLAMES.len() && old.as_millis() as i64 >= FLAMES[self.left[i]] {
                self.left[i] += 1;
                casts.push((Cast { effect: FLAME, time: 0, caster: me as u32, target: it as u32, targets: Vec::new() }, me, it, Vec::new()));
            }
            if old.as_secs_f32() > BREATH_LASTS {
                *l = None;
            }
        }
        self.spells.frame(&mut bodies, &casts, -1, None, ms, eye, lib, None);
        self.spells.rumbles.clear(); // the show shakes no pad
    }

    /// This frame's flame in the world, in the element's colours.
    fn draw(&self, kind: usize, out: &mut Vec<Batch>) {
        for b in &self.spells.batches {
            let mut b = b.clone();
            for q in &mut b.quads {
                q.center = (self.about + Vec3::from(q.center) * BREATH_SCALE).to_array();
                q.half = q.half.map(|h| h * BREATH_SCALE);
                q.color = element(kind, q.color);
            }
            out.extend(unsky(kind != 1, &b));
            out.push(b);
        }
    }
}

/// The fire's colour as an element's: frost pale blue and white at its heart,
/// venom green where the fire is red. Its second colour is held under its first,
/// so that a hundred sprites over each other still go from yellow to red.
fn element(kind: usize, [r, g, b, a]: [f32; 4]) -> [f32; 4] {
    const K: f32 = BREATH_BRIGHT;
    match kind {
        1 => [(b * 0.5 + g * 0.35) * K, g * 0.95 * K, r * 1.2 * K, a],
        2 => [g * 0.45 * K, r * K, b * 0.3 * K, a],
        _ => [r * K, g * 0.5 * K, b * 0.5 * K, a],
    }
}

/// The violet of the night taken out from behind a warm or green light, drawn
/// just before it: added to that sky, orange comes out pink and green teal.
fn unsky(warm: bool, b: &Batch) -> Option<Batch> {
    warm.then(|| {
        let mut b = Batch { blend: 2, ..b.clone() };
        for q in &mut b.quads {
            let k = q.color[0].max(q.color[1]);
            q.color = [0.1 * k, 0.0, 0.9 * k, q.color[3]];
        }
        b
    })
}

/// What the server said.
pub fn take(p: Party) {
    STAGE.with_borrow_mut(|s| s.take(p, Instant::now()));
}

/// The song's BGM path while it plays for this player (the hush's before it): from midnight, for one
/// at the show, or from when they come while the fireworks last. It is fetched
/// as they near the show, whatever the hour, so that midnight does not wait for it.
pub fn music(world: i64) -> Option<String> {
    STAGE.with_borrow_mut(|s| {
        let at = Instant::now();
        let (w, eye) = s.eye?;
        if w != world || s.here(world, eye, at).is_none() {
            s.song = None;
            return None;
        }
        let path = crate::arenamusic::want(SONG)?;
        s.sings(world, eye, at).map(|on| if on { path } else { crate::arenamusic::HUSH.into() })
    })
}

/// This frame's lights: the ball's lamps, the fireworks and the confetti.
pub fn batches(world: i64, eye: [f32; 3]) -> Vec<Batch> {
    STAGE.with_borrow_mut(|s| {
        s.eye = Some((world, Vec3::from(eye)));
        let mut out = s.batches(world, Vec3::from(eye), Instant::now());
        ROAR.with_borrow(|r| {
            for (kind, e) in r.of.iter().enumerate() {
                if let Some(e) = e {
                    e.draw(kind, &mut out);
                }
            }
        });
        out
    })
}

/// This frame's own-lit faces: the ball's crystals and the signs.
pub fn panels(world: i64, eye: [f32; 3]) -> Vec<Strips> {
    STAGE.with_borrow(|s| {
        let Some((show, now)) = s.here(world, Vec3::from(eye), Instant::now()) else { return Vec::new() };
        let mut out = Strips { texture: 0, blend: 0, ztest: true, zwrite: true, color: [1.0; 4], strips: Vec::new(), colors: Vec::new() };
        crystals(show, now, Vec3::from(eye), &mut out);
        for g in &show.signs {
            sign(show, now, g, Vec3::from(eye), &mut out);
        }
        if out.strips.is_empty() { Vec::new() } else { vec![out] }
    })
}

/// The hour the sky is drawn at: `h`, and night round a drop for one near it.
/// A picture asked for at an hour (`EQOA_HOUR`) keeps it.
pub fn hour(play: Option<&crate::play::Play>, h: f32) -> f32 {
    if play.is_none() || std::env::var_os("EQOA_HOUR").is_some() {
        return h;
    }
    STAGE.with_borrow(|s| {
        let Some((world, eye)) = s.eye else { return h };
        let Some((show, now)) = s.here(world, eye, Instant::now()) else { return h };
        let (dx, dz) = (eye.x - show.foot[0], eye.z - show.foot[2]);
        // whole at the show, and gone by where its fireworks are out of sight
        let near = 1.0 - ((dx.hypot(dz) - show.radius) / REACH).clamp(0.0, 1.0);
        darkened(h, dark(show, now) * near)
    })
}

/// The champagne's pass this frame, none sober; `sway` as Screen Shake says.
pub fn woozy(sway: bool) -> Option<Woozy> {
    STAGE.with_borrow(|s| s.woozy(sway, Instant::now()))
}

impl Stage {
    fn take(&mut self, p: Party, at: Instant) {
        match p {
            Party::Show(s) => {
                if s.is_none() {
                    self.rockets.clear();
                }
                self.show = s.map(|s| (s, at));
            }
            Party::Rocket { kind, world, at: from, seed } => {
                self.rockets.retain(|r| at.saturating_duration_since(r.4).as_secs_f32() < CLIMB + BURST);
                if self.rockets.len() < MOST_ROCKETS {
                    self.rockets.push((kind, world, Vec3::from(from), seed, at, false));
                }
            }
            Party::Popper { world, from, to, seed } => {
                self.poppers.retain(|p| at.saturating_duration_since(p.4).as_secs_f32() < POP);
                if self.poppers.len() < MOST_POPPERS {
                    self.poppers.push((world, Vec3::from(from), Vec3::from(to), seed, at));
                }
            }
            Party::Drunk { ms: 0, .. } => self.drunk = None,
            Party::Drunk { ms, glasses } => {
                let since = self.drunk.filter(|d| d.0 > at).map_or(at, |d| d.2);
                self.drunk = Some((at + std::time::Duration::from_millis(ms.min(600_000) as u64), glasses, since));
            }
        }
    }

    /// Whether the song plays now, begun if it is due (false: the hush before it): once a midnight, though
    /// one who leaves and comes back while the fireworks last hears it anew.
    fn sings(&mut self, world: i64, eye: Vec3, at: Instant) -> Option<bool> {
        let Some((show, now)) = self.here(world, eye, at) else {
            self.song = None;
            return None;
        };
        // its own clock, not the server's next word, says midnight has come
        let next = show.next.at;
        let last = if next != 0 && now >= next { next } else { show.last.at };
        let within = (eye.x - show.foot[0]).hypot(eye.z - show.foot[2]) <= show.radius;
        let hush = within && next != 0 && (0..HUSH).contains(&(next - now - 1));
        let due = last != 0 && (0..FINALE).contains(&(now - last)) && within;
        match self.song {
            Some((m, began)) if m == last && at.saturating_duration_since(began).as_millis() < SONG_LASTS => Some(true),
            Some((m, _)) if m == last => hush.then_some(false),
            _ if due => {
                self.song = Some((last, at));
                Some(true)
            }
            _ => hush.then_some(false),
        }
    }

    /// The show and the server's clock now, if it is in this world and near
    /// enough to be drawn.
    fn here(&self, world: i64, eye: Vec3, at: Instant) -> Option<(&Show, i64)> {
        let (s, came) = self.show.as_ref()?;
        let foot = Vec3::from(s.foot);
        (s.world as i64 == world && (eye - foot).length() < s.radius + REACH).then(|| (s, s.now + at.saturating_duration_since(*came).as_millis() as i64))
    }

    fn batches(&mut self, world: i64, eye: Vec3, at: Instant) -> Vec<Batch> {
        let mut out = Vec::new();
        if let Some((show, now)) = self.here(world, eye, at) {
            lamps(show, now, eye, &mut out);
            let since = now - show.last.at;
            if show.last.at != 0 && (0..FINALE + 5000).contains(&since) {
                let t = since as f32 / 1000.0;
                for (i, begun) in volleys().enumerate() {
                    let age = t - begun;
                    if show.spots.is_empty() || !(0.0..CLIMB + BURST).contains(&age) {
                        continue;
                    }
                    let (seed, kind, foot) = volley(show, i);
                    firework(kind, foot, 62.0 + 42.0 * dice(seed, 5), 30.0 + 18.0 * dice(seed, 6), 112, age, seed, eye, &mut out);
                }
                confetti(t, eye, Vec3::from(show.foot), show.radius, &mut out);
            }
        }
        self.rockets.retain(|r| at.saturating_duration_since(r.4).as_secs_f32() < CLIMB + BURST);
        // a crowd's are thinner, that a sky full of them costs what a few do
        let sparks = if self.rockets.len() > FULL_ROCKETS { 45 } else { 130 };
        for &(kind, w, from, seed, came, _) in &self.rockets {
            if w as i64 == world {
                firework(kind.min(2), from + Vec3::Y * 2.0, 64.0 + 14.0 * dice(seed, 5), 34.0, sparks, at.saturating_duration_since(came).as_secs_f32(), seed, eye, &mut out);
            }
        }
        self.poppers.retain(|p| at.saturating_duration_since(p.4).as_secs_f32() < POP);
        for &(w, from, to, seed, came) in &self.poppers {
            if w as i64 == world {
                popper(from, to, at.saturating_duration_since(came).as_secs_f32(), seed, eye, &mut out);
            }
        }
        out
    }

    /// The breaths to begin now: one under each player's rocket, and under the
    /// show's own of the three elements, half of them while they storm. Each
    /// once, and none for a volley already over (one who comes late).
    fn due(&mut self, world: i64, eye: Vec3, at: Instant) -> Vec<Breath> {
        let mut out = Vec::new();
        for r in &mut self.rockets {
            if !std::mem::replace(&mut r.5, true) && r.1 as i64 == world && (r.2 - eye).length() < REACH + 60.0 {
                out.push(breath(r.0.min(2), r.2 + Vec3::Y * 10.0, 46.0, r.3));
            }
        }
        let Some((show, now)) = self.here(world, eye, at) else { return out };
        let (last, t) = (show.last.at, (now - show.last.at) as f32 / 1000.0);
        if last == 0 || show.spots.is_empty() || !(0.0..FINALE as f32 / 1000.0 + 5.0).contains(&t) {
            return out;
        }
        let begun = if self.breathed.0 == last { self.breathed.1 } else { 0 };
        let mut upto = begun;
        for (i, from) in volleys().enumerate().skip(begun) {
            // the storm at the end is told after the run, each in its time
            if from > t {
                break;
            }
            upto = i + 1;
            let (seed, kind, foot) = volley(show, i);
            let steady = (20.0..FINALE as f32 / 1000.0 - 15.0).contains(&from);
            if kind < 3 && t - from < 0.5 && (steady || i % 2 == 0) {
                out.push(breath(kind, foot + Vec3::Y * 6.0, 58.0, seed));
            }
        }
        self.breathed = (last, upto);
        out
    }

    fn woozy(&self, sway: bool, at: Instant) -> Option<Woozy> {
        let (sober, glasses, since) = self.drunk?;
        let left = sober.saturating_duration_since(at).as_secs_f32();
        if left <= 0.0 {
            return None;
        }
        let time = at.saturating_duration_since(since).as_secs_f32();
        let deep = (0.45 + 0.11 * glasses as f32).min(1.0);
        Some(Woozy { amount: deep * (time / 0.8).min(1.0) * (left / 2.0).min(1.0), time, sway })
    }
}

/// A number of 0 to 1 for the `n`th question of `seed`: the same for everyone.
fn dice(seed: u32, n: u32) -> f32 {
    let mut x = seed ^ n.wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
    x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
    ((x ^ (x >> 15)) >> 8) as f32 / (1u32 << 24) as f32
}

/// The show's `i`th rocket: its seed, its kind and where it leaves from.
fn volley(show: &Show, i: usize) -> (u32, u8, Vec3) {
    let seed = (show.last.at / 60_000) as u32 ^ (i as u32).wrapping_mul(0x9E37_79B9);
    let foot = Vec3::from(show.spots[(dice(seed, 1) * show.spots.len() as f32) as usize % show.spots.len()]);
    (seed, (dice(seed, 4) * 6.0) as u8, foot + Vec3::new(dice(seed, 2) - 0.5, 0.0, dice(seed, 3) - 0.5) * 8.0)
}

/// A breath of `kind` from `from`, `long`, up and a little to a side.
fn breath(kind: u8, from: Vec3, long: f32, seed: u32) -> Breath {
    let (round, lean) = (dice(seed, 41) * std::f32::consts::TAU, 0.12 + 0.3 * dice(seed, 42));
    (kind, from, from + Vec3::new(round.cos() * lean, 1.0, round.sin() * lean).normalize() * long)
}

/// A colour of full strength at `h` turns round the wheel.
fn hue(h: f32) -> Vec3 {
    let k = |o: f32| (((h + o).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
    Vec3::new(k(0.0), k(2.0 / 3.0), k(1.0 / 3.0))
}

/// How far over the foot the ball's middle is.
fn ball_at(s: &Show, now: i64) -> f32 {
    let (left, since) = (s.next.at - now, now - s.last.at);
    let up = if s.next.at != 0 && left <= FALL {
        (left.max(0) as f32 / FALL as f32).min(1.0)
    } else if s.last.at != 0 && since < PARTY + RISE {
        ((since - PARTY).max(0) as f32 / RISE as f32).min(1.0)
    } else {
        1.0
    };
    s.low + (s.high - s.low) * up
}

/// The show is at its height: midnight has struck, or (a clock the server has
/// not yet turned) the next has.
fn struck(s: &Show, now: i64) -> bool {
    (s.last.at != 0 && (0..PARTY).contains(&(now - s.last.at)) && s.next.at - now > FALL) || (s.next.at != 0 && now >= s.next.at)
}

/// The ball's faces: an icosahedron's, each cut in four, twice.
fn faces() -> &'static [[Vec3; 3]] {
    static FACES: std::sync::OnceLock<Vec<[Vec3; 3]>> = std::sync::OnceLock::new();
    FACES.get_or_init(|| {
        let g = (1.0 + 5f32.sqrt()) / 2.0;
        let v: Vec<Vec3> = [(-1.0, g, 0.0), (1.0, g, 0.0), (-1.0, -g, 0.0), (1.0, -g, 0.0), (0.0, -1.0, g), (0.0, 1.0, g), (0.0, -1.0, -g), (0.0, 1.0, -g), (g, 0.0, -1.0), (g, 0.0, 1.0), (-g, 0.0, -1.0), (-g, 0.0, 1.0)]
            .map(|(x, y, z)| Vec3::new(x, y, z).normalize())
            .to_vec();
        const T: [[usize; 3]; 20] = [[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
        let mut f: Vec<[Vec3; 3]> = T.iter().map(|t| t.map(|i| v[i])).collect();
        for _ in 0..2 {
            f = f
                .iter()
                .flat_map(|&[a, b, c]| {
                    let (ab, bc, ca) = ((a + b).normalize(), (b + c).normalize(), (c + a).normalize());
                    [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
                })
                .collect();
        }
        f
    })
}

/// A crystal's colour now: slow bands of colour round the ball, every one a
/// flash of white now and then, and after midnight all of them quicker.
fn crystal(n: Vec3, i: usize, t: f32, wild: bool) -> Vec3 {
    let speed = if wild { 0.45 } else { 0.08 };
    let band = hue(n.y * 0.35 + n.x.atan2(n.z) / std::f32::consts::TAU + t * speed);
    let flash = ((t * (1.0 + 1.4 * dice(i as u32, 7)) + dice(i as u32, 8) * 7.0).sin() * 0.5 + 0.5).powi(8);
    let shade = 0.55 + 0.45 * dice(i as u32, 9);
    (band * 0.75 + Vec3::splat(0.25)) * shade * if wild { 1.0 } else { 0.85 } + Vec3::splat(flash * 0.7)
}

/// The clock of the lights' own movement, seconds, small enough for an f32.
fn lights_at(now: i64) -> f32 {
    now.rem_euclid(3_600_000) as f32 / 1000.0
}

fn crystals(s: &Show, now: i64, eye: Vec3, out: &mut Strips) {
    let (mid, t, wild) = (Vec3::from(s.foot) + Vec3::Y * ball_at(s, now), lights_at(now), struck(s, now));
    let spin = t * 0.25;
    let (sin, cos) = spin.sin_cos();
    let turned = |v: Vec3| Vec3::new(v.x * cos + v.z * sin, v.y, v.z * cos - v.x * sin);
    for (i, f) in faces().iter().enumerate() {
        let n = turned((f[0] + f[1] + f[2]).normalize());
        if n.dot(eye - (mid + n * BALL)) <= 0.0 {
            continue;
        }
        let c = crystal(n, i, t, wild).min(Vec3::ONE);
        // each crystal's own point toward its middle, so it reads as cut glass
        let edge = [(c * 0.7).extend(1.0).to_array(), c.extend(1.0).to_array(), (c * 0.85).extend(1.0).to_array()];
        out.strips.push(f.map(|v| ([0.0, 0.0], (mid + turned(v) * BALL).to_array())).to_vec());
        out.colors.push(edge.to_vec());
    }
}

fn glow(texture: i32) -> Batch {
    Batch { texture, blend: 1, ztest: true, zwrite: false, quads: Vec::new() }
}

/// The ball's lamps and the light round it.
fn lamps(s: &Show, now: i64, eye: Vec3, out: &mut Vec<Batch>) {
    let (mid, t, wild) = (Vec3::from(s.foot) + Vec3::Y * ball_at(s, now), lights_at(now), struck(s, now));
    let mut stars = glow(STAR);
    for (i, f) in faces().iter().enumerate().step_by(5) {
        let n = (f[0] + f[1] + f[2]).normalize();
        let k = ((t * 2.3 + dice(i as u32, 11) * std::f32::consts::TAU).sin() * 0.5 + 0.5).powi(4);
        let at = mid + n * (BALL + 0.15);
        if k < 0.05 || n.dot(eye - at) <= 0.0 {
            continue;
        }
        stars.quads.push(Quad { center: at.to_array(), half: [0.9 * k; 2], frame: 0, color: [k, k, k * 0.95, 1.0] });
    }
    let (at, across) = lifted(mid, eye, 2.0 * BALL, f32::INFINITY);
    let beat = if wild { 0.75 + 0.25 * (t * 6.0).sin() } else { 0.4 };
    let c = (hue(t * if wild { 0.3 } else { 0.05 }) * 0.5 + Vec3::splat(0.5)) * beat;
    let mut halo = glow(BULB);
    halo.quads.push(Quad { center: at.to_array(), half: [across * if wild { 2.6 } else { 1.7 }; 2], frame: 0, color: c.extend(1.0).to_array() });
    out.extend([stars, halo].into_iter().filter(|b| !b.quads.is_empty()));
}

/// When each of the show's rockets leaves, seconds after midnight: a storm of
/// them at first, a steady run, and a last storm.
fn volleys() -> impl Iterator<Item = f32> {
    let end = FINALE as f32 / 1000.0;
    let first = (0..60).map(|i| i as f32 * 0.33);
    let run = (0..).map(|i| 20.0 + i as f32 * 0.8).take_while(move |t| *t < end - 15.0);
    first.chain(run).chain((0..50).map(move |i| end - 15.0 + i as f32 * 0.3))
}

/// One firework `age` seconds after it left `foot`: up `height`, then a ball of
/// sparks `wide` across its radius. 0 fire, 1 frost, 2 venom (the vendors'
/// three, in their breaths' colours), 3 green, 4 rose, 5 every colour.
#[allow(clippy::too_many_arguments)]
fn firework(kind: u8, foot: Vec3, height: f32, wide: f32, sparks: u32, age: f32, seed: u32, eye: Vec3, out: &mut Vec<Batch>) {
    if (foot - eye).length() > REACH + 60.0 {
        return;
    }
    let lean = Vec3::new(dice(seed, 21) - 0.5, 0.0, dice(seed, 22) - 0.5) * height * 0.12;
    let climb = |a: f32| {
        let k = (a / CLIMB).clamp(0.0, 1.0);
        foot + (lean + Vec3::Y * height) * (1.0 - (1.0 - k) * (1.0 - k))
    };
    let mut b = glow(BULB);
    if age < CLIMB {
        for i in 0..12 {
            let a = age - i as f32 * 0.025;
            if a < 0.0 {
                break;
            }
            let k = 1.0 - i as f32 / 12.0;
            b.quads.push(Quad { center: climb(a).to_array(), half: [0.5 + 1.3 * k; 2], frame: 0, color: [k, k * 0.75, k * 0.4, 1.0] });
        }
        out.push(b);
        return;
    }
    let (a, top) = (age - CLIMB, climb(CLIMB));
    if a >= BURST {
        return;
    }
    // the flash as it opens
    if a < 0.18 {
        let k = 1.0 - a / 0.18;
        b.quads.push(Quad { center: top.to_array(), half: [wide * 0.5 * k; 2], frame: 0, color: [k, k, k * 0.9, 1.0] });
    }
    let (mut stars, mut heads) = (glow(STAR), glow(BULB));
    for i in 0..sparks {
        // evenly over a sphere, each a little off its place
        let y = 1.0 - 2.0 * (i as f32 + 0.5) / sparks as f32;
        let round = i as f32 * 2.399_963 + dice(seed, 23) * 6.0;
        let r = (1.0 - y * y).max(0.0).sqrt();
        let far = wide * (0.8 + 0.2 * dice(seed ^ i, 24));
        // venom throws a ring wide of its ball, as its breath does along the ground
        let way = if kind == 2 && i % 3 == 0 { Vec3::new(round.cos() * 1.35, 0.0, round.sin() * 1.35) } else { Vec3::new(r * round.cos(), y, r * round.sin()) };
        let c = match kind {
            0 => Vec3::new(1.0, 0.25 + 0.5 * dice(seed ^ i, 25), 0.05),
            1 => Vec3::new(0.35 + 0.5 * dice(seed ^ i, 25), 0.7, 1.0),
            2 => Vec3::new(0.1 + 0.6 * dice(seed ^ i, 25), 1.0, 0.0),
            3 => Vec3::new(0.2, 1.0, 0.35),
            4 => Vec3::new(1.0, 0.25, 0.6),
            _ => hue(i as f32 / sparks as f32),
        };
        // the spark and, behind it, where it was: a streak
        for (n, late) in [0.0, 0.07, 0.15].into_iter().enumerate() {
            let w = a - late;
            if w <= 0.0 {
                break;
            }
            let at = top + way * far * (1.0 - (-2.3 * w).exp()) - Vec3::Y * 1.5 * w * w;
            let mut k = (1.0 - a / BURST).powf(0.9) * [1.0, 0.5, 0.25][n];
            if kind == 1 {
                // frost glitters
                k *= 0.45 + 0.9 * dice(seed ^ i, 30 + (a * 14.0) as u32);
            }
            let q = Quad { center: at.to_array(), half: [(0.7 + wide * 0.062 - 0.4 * a) * [1.0, 0.75, 0.55][n]; 2], frame: 0, color: (c * k).extend(1.0).to_array() };
            if n == 0 && kind != 1 {
                heads.quads.push(q);
            }
            if n == 0 && kind == 1 { stars.quads.push(q) } else { b.quads.push(q) }
        }
    }
    out.extend(unsky(kind != 1, &heads));
    out.extend([b, stars].into_iter().filter(|b| !b.quads.is_empty()));
}

/// The colours of paper: gold, silver, red, blue and violet.
const PAPER: [Vec3; 5] = [Vec3::new(1.0, 0.82, 0.3), Vec3::new(0.9, 0.9, 0.95), Vec3::new(0.95, 0.2, 0.3), Vec3::new(0.25, 0.55, 1.0), Vec3::new(0.8, 0.35, 0.95)];

/// A Party Popper `age` seconds after it was used: a flash at the popper's
/// hands, a cone of paper and five curling streamers thrown over the one it is
/// for (jibrish, 2026-12-28: "show me the popper"), down round them to the ground.
fn popper(from: Vec3, to: Vec3, age: f32, seed: u32, eye: Vec3, out: &mut Vec<Batch>) {
    let (left, age) = (POP - age, age - THROW);
    if age < 0.0 || left <= 0.0 || (to - eye).length() > REACH {
        return;
    }
    let flat = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
    let ahead = if flat.length() > 0.1 { flat.normalize() } else { Vec3::X };
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let hand = from + Vec3::Y * 2.2 + ahead * 0.8;
    let throw = to + Vec3::Y * 4.6 - hand;
    let floor = from.y.min(to.y) + 0.06;
    let fade = (left / 1.2).clamp(0.0, 1.0);
    // out fast and soon spent on the air, then down as paper falls
    let place = |spread: Vec3, far: f32, fall: f32, a: f32| {
        let mut p = hand + (throw * far + spread) * (1.0 - (-4.2 * a).exp()) - Vec3::Y * fall * (a - 0.35).max(0.0);
        p.y = p.y.max(floor);
        p
    };
    if age < 0.2 {
        let k = 1.0 - age / 0.2;
        let mut b = glow(STAR);
        b.quads.push(Quad { center: hand.to_array(), half: [1.3 * k; 2], frame: 0, color: [k, k * 0.9, k * 0.6, 1.0] });
        out.push(b);
    }
    let mut paper = Batch { texture: 0, blend: 3, ztest: true, zwrite: false, quads: Vec::new() };
    for i in 0..PIECES {
        let d = |n: u32| dice(seed ^ (i * 7919), n) - 0.5;
        let spread = (side * d(51) + Vec3::Y * d(52) * 0.7 + ahead * d(53)) * 6.0;
        let fall = 1.3 + 1.4 * (d(54) + 0.5);
        let mut p = place(spread, 0.75 + 0.5 * (d(55) + 0.5), fall, age);
        let turn = (age * (5.0 + 6.0 * (d(56) + 0.5)) + i as f32).sin();
        if p.y > floor {
            p += side * (age * 2.3 + i as f32).sin() * 0.25;
        }
        let c = PAPER[i as usize % PAPER.len()] * (0.65 + 0.35 * turn.abs());
        paper.quads.push(Quad { center: p.to_array(), half: [0.08 * turn.abs().max(0.2), 0.055], frame: 0, color: c.extend(fade).to_array() });
    }
    for k in 0..5u32 {
        let d = |n: u32| dice(seed ^ (k * 104_729 + 13), n) - 0.5;
        let spread = side * d(61) * 5.0 + Vec3::Y * (0.8 + d(62) * 1.6) + ahead * d(63) * 2.5;
        let head = place(spread, 1.0, 1.1, age);
        // flung out behind its head at first, hanging from its tail as it falls
        let (out_of, hung) = (-(throw + spread).normalize(), (age * 0.9).clamp(0.0, 1.0));
        let way = (out_of * (1.0 - hung) + (Vec3::Y + side * d(64) * 0.8) * hung).normalize_or(Vec3::Y);
        let long = (age * 4.0).min(1.0);
        for j in 0..BEADS {
            let (l, w) = (j as f32 * 0.075 * long, j as f32 * 0.42 + age * 4.0);
            let mut p = head + way * l + (side * w.cos() + ahead * w.sin()) * 0.17 + side * (l * 1.3 + age * 1.7).sin() * 0.2;
            p.y = p.y.max(floor);
            paper.quads.push(Quad { center: p.to_array(), half: [0.05; 2], frame: 0, color: PAPER[k as usize].extend(fade).to_array() });
        }
    }
    out.push(paper);
}

/// Confetti falling round the eye while it is at the show, `t` seconds after
/// midnight: a box of it that goes along with the eye, each piece at a place of
/// the world's own, so walking goes through it.
fn confetti(t: f32, eye: Vec3, foot: Vec3, radius: f32, out: &mut Vec<Batch>) {
    if (eye - foot).length() > radius {
        return;
    }
    const BOX: Vec3 = Vec3::new(44.0, 26.0, 44.0);
    // thicker at first, thinning to none at the end
    let k = (t / 2.0).min(1.0) * ((FINALE as f32 / 1000.0 - t) / 30.0).clamp(0.0, 1.0);
    let mut b = Batch { texture: 0, blend: 3, ztest: true, zwrite: false, quads: Vec::new() };
    for i in 0..(CONFETTI as f32 * k) as u32 {
        let fall = 1.3 + 1.1 * dice(i, 41);
        let sway = (t * (0.8 + dice(i, 42)) + i as f32).sin() * 0.7;
        let p = Vec3::new(dice(i, 43) * BOX.x + sway, dice(i, 44) * BOX.y - t * fall, dice(i, 45) * BOX.z + t * 0.4);
        let low = eye - BOX * 0.5;
        let at = low + Vec3::new((p.x - low.x).rem_euclid(BOX.x), (p.y - low.y).rem_euclid(BOX.y), (p.z - low.z).rem_euclid(BOX.z));
        if (at - eye).length() < 3.0 {
            continue;
        }
        let c = PAPER[i as usize % PAPER.len()];
        let turn = (t * (3.0 + 4.0 * dice(i, 46)) + i as f32).sin();
        b.quads.push(Quad { center: at.to_array(), half: [0.09 * turn.abs().max(0.15), 0.06], frame: 0, color: (c * (0.7 + 0.3 * turn.abs())).extend(1.0).to_array() });
    }
    if !b.quads.is_empty() {
        out.push(b);
    }
}

/// How dark the show has made the sky, 0 to 1.
fn dark(s: &Show, now: i64) -> f32 {
    let ramp = |from: i64, to: i64| ((now - from).min(to - now) as f32 / DUSK_FADE as f32).clamp(0.0, 1.0);
    let next = if s.next.at != 0 { ramp(s.next.at - DUSK, s.next.at + PARTY) } else { 0.0 };
    let last = if s.last.at != 0 { ramp(s.last.at - DUSK, s.last.at + PARTY) } else { 0.0 };
    next.max(last)
}

/// Hour `h` moved `k` of the way to midnight, the shorter way round.
fn darkened(h: f32, k: f32) -> f32 {
    let to = if h > 12.0 { 24.0 } else { 0.0 };
    (h + (to - h) * k).rem_euclid(24.0)
}

/// A letter's five columns, the low bit its top row.
fn letter(c: char) -> [u8; 5] {
    const DIGITS: [[u8; 5]; 10] = [[0x3E, 0x51, 0x49, 0x45, 0x3E], [0, 0x42, 0x7F, 0x40, 0], [0x42, 0x61, 0x51, 0x49, 0x46], [0x21, 0x41, 0x45, 0x4B, 0x31], [0x18, 0x14, 0x12, 0x7F, 0x10], [0x27, 0x45, 0x45, 0x45, 0x39], [0x3C, 0x4A, 0x49, 0x49, 0x30], [0x01, 0x71, 0x09, 0x05, 0x03], [0x36, 0x49, 0x49, 0x49, 0x36], [0x06, 0x49, 0x49, 0x29, 0x1E]];
    const LETTERS: [[u8; 5]; 26] = [[0x7E, 0x11, 0x11, 0x11, 0x7E], [0x7F, 0x49, 0x49, 0x49, 0x36], [0x3E, 0x41, 0x41, 0x41, 0x22], [0x7F, 0x41, 0x41, 0x22, 0x1C], [0x7F, 0x49, 0x49, 0x49, 0x41], [0x7F, 0x09, 0x09, 0x09, 0x01], [0x3E, 0x41, 0x49, 0x49, 0x7A], [0x7F, 0x08, 0x08, 0x08, 0x7F], [0, 0x41, 0x7F, 0x41, 0], [0x20, 0x40, 0x41, 0x3F, 0x01], [0x7F, 0x08, 0x14, 0x22, 0x41], [0x7F, 0x40, 0x40, 0x40, 0x40], [0x7F, 0x02, 0x0C, 0x02, 0x7F], [0x7F, 0x04, 0x08, 0x10, 0x7F], [0x3E, 0x41, 0x41, 0x41, 0x3E], [0x7F, 0x09, 0x09, 0x09, 0x06], [0x3E, 0x41, 0x51, 0x21, 0x5E], [0x7F, 0x09, 0x19, 0x29, 0x46], [0x46, 0x49, 0x49, 0x49, 0x31], [0x01, 0x01, 0x7F, 0x01, 0x01], [0x3F, 0x40, 0x40, 0x40, 0x3F], [0x1F, 0x20, 0x40, 0x20, 0x1F], [0x3F, 0x40, 0x38, 0x40, 0x3F], [0x63, 0x14, 0x08, 0x14, 0x63], [0x07, 0x08, 0x70, 0x08, 0x07], [0x61, 0x51, 0x49, 0x45, 0x43]];
    match c.to_ascii_uppercase() {
        c @ '0'..='9' => DIGITS[c as usize - '0' as usize],
        c @ 'A'..='Z' => LETTERS[c as usize - 'A' as usize],
        ':' => [0, 0x36, 0x36, 0, 0],
        '!' => [0, 0, 0x5F, 0, 0],
        '.' => [0, 0x60, 0x60, 0, 0],
        '\'' => [0, 0x05, 0x03, 0, 0],
        _ => [0; 5],
    }
}

/// What a sign says: each line's words, its size in lamps a dot, and its colour.
fn words(s: &Show, now: i64) -> Vec<(String, i32, Vec3)> {
    const GOLD: Vec3 = Vec3::new(1.0, 0.8, 0.25);
    let t = lights_at(now);
    // no lamp a pure blue, too dark to read against the board
    let bright = |h: f32| hue(h) * 0.7 + Vec3::splat(0.3);
    if struck(s, now) {
        return if (t / 4.0) as i32 % 2 == 0 {
            vec![(s.year.to_string(), 2, bright(t * 0.25))]
        } else {
            vec![("HAPPY NEW YEAR".into(), 1, bright(t * 0.25)), (if now >= s.next.at && s.next.at != 0 { &s.next } else { &s.last }.place.clone(), 1, GOLD)]
        };
    }
    // up, so it says 1 for the whole of the last second
    let left = (s.next.at - now + 999) / 1000;
    let (h, m, sec) = (left / 3600, left / 60 % 60, left % 60);
    match left {
        ..=10 => vec![(left.to_string(), 2, Vec3::new(1.0, 0.25, 0.2))],
        ..=3599 => vec![(s.next.place.clone(), 1, GOLD), (format!("{m}:{sec:02}"), 1, Vec3::ONE)],
        ..=86_399 => vec![(s.next.place.clone(), 1, GOLD), (format!("{h}:{m:02}:{sec:02}"), 1, Vec3::ONE)],
        _ => vec![(s.year.to_string(), 1, GOLD), (format!("{} DAYS", left.div_euclid(86_400)), 1, Vec3::ONE)],
    }
}

/// A sign's lamps down it: two lines of letters and the dark between and round.
const ROWS: i32 = 18;

/// A sign: its dark board and the lamps lit on both its faces, a run of them
/// in a row one strip. A line wider than the sign goes along it.
fn sign(s: &Show, now: i64, g: &Sign, eye: Vec3, out: &mut Strips) {
    let (mid, [w, h]) = (Vec3::from(g.at), g.size);
    if (mid - eye).length() > REACH || !(w > 0.0 && h > 0.0) {
        return;
    }
    let lamp = h / ROWS as f32;
    let columns = (w / lamp) as i32;
    let lines = words(s, now);
    for back in [false, true] {
        let yaw = g.yaw + if back { std::f32::consts::PI } else { 0.0 };
        let front = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        // the way a reader's right hand is
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let face = mid + front * 0.3;
        if front.dot(eye - face) <= 0.0 {
            continue;
        }
        // lamps stand off the board by more the farther they are seen from
        let off = 0.06 + 0.004 * (eye - face).length();
        let mut quad = |x0: f32, x1: f32, y0: f32, y1: f32, z: f32, c: Vec3| {
            let at = |x: f32, y: f32| ([0.0, 0.0], (face + right * x + Vec3::Y * y + front * z).to_array());
            out.strips.push(vec![at(x0, y0), at(x0, y1), at(x1, y0), at(x1, y1)]);
            out.colors.push(vec![c.extend(1.0).to_array(); 4]);
        };
        quad(-w / 2.0 - 0.3, w / 2.0 + 0.3, -h / 2.0 - 0.3, h / 2.0 + 0.3, 0.0, Vec3::new(0.45, 0.33, 0.1));
        quad(-w / 2.0, w / 2.0, -h / 2.0, h / 2.0, off * 0.5, Vec3::splat(0.015));
        let tall: i32 = lines.iter().map(|l| 7 * l.1).sum::<i32>() + 2 * (lines.len() as i32 - 1);
        let mut top = (ROWS - tall) / 2;
        for (text, size, c) in &lines {
            let wide = text.chars().count() as i32 * 6 * size - size;
            let start = if wide <= columns {
                (columns - wide) / 2
            } else {
                columns - (lights_at(now) * 14.0) as i32 % (wide + columns)
            };
            for row in 0..7 {
                // the row's lit dots, a run at a time
                let lit = |x: i32| x >= 0 && text.chars().nth((x / 6) as usize).is_some_and(|ch| x % 6 < 5 && letter(ch)[(x % 6) as usize] >> row & 1 == 1);
                let mut x = 0;
                while x < wide / size + 1 {
                    if !lit(x) {
                        x += 1;
                        continue;
                    }
                    let from = x;
                    while lit(x) {
                        x += 1;
                    }
                    let (a, b) = ((start + from * size).max(0), (start + x * size).min(columns));
                    if a < b {
                        let (left, high) = (-w / 2.0, h / 2.0);
                        quad(left + (a as f32 + 0.1) * lamp, left + (b as f32 - 0.1) * lamp, high - ((top + (row + 1) * size) as f32 - 0.12) * lamp, high - (top + row * size) as f32 * lamp, off, *c);
                    }
                }
            }
            top += 7 * size + 2;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::party::Drop;
    use std::time::Duration;

    fn show(now: i64) -> Show {
        Show {
            world: 0,
            foot: [100.0, 56.0, 200.0],
            low: 34.0,
            high: 70.0,
            radius: 150.0,
            now,
            year: 2027,
            last: Drop::default(),
            next: Drop { at: 10_000_000, place: "New York".into() },
            spots: vec![[140.0, 54.0, 200.0], [60.0, 54.0, 200.0]],
            signs: vec![Sign { at: [100.0, 86.0, 220.0], yaw: 0.0, size: [26.0, 7.0] }],
        }
    }

    /// The song begins at midnight for one at the show and plays once; one who
    /// comes later hears it while the fireworks last, and none far off.
    #[test]
    fn the_song_plays_once_from_midnight() {
        let t0 = Instant::now();
        let (near, far) = (Vec3::new(120.0, 56.0, 200.0), Vec3::new(900.0, 56.0, 200.0));
        let s = |ms: u64| t0 + Duration::from_millis(ms);
        let mut before = show(0);
        before.now = before.next.at - 15_000;
        let mut st = Stage::default();
        st.take(Party::Show(Some(before.clone())), t0);
        assert_eq!(st.sings(0, near, s(4_900)), None);
        assert_eq!((st.sings(0, near, s(5_100)), st.sings(0, near, s(14_990))), (Some(false), Some(false)), "hushed for the count");
        assert_eq!(st.sings(0, far, s(14_990)), None);
        assert_eq!(st.sings(0, near, s(15_000)), Some(true), "on the stroke, the server's word or not");
        // the server's next show has it as the last: the same song goes on
        let mut after = before.clone();
        (after.last, after.now) = (before.next.clone(), before.next.at + 200);
        after.next.at += 3_600_000;
        st.take(Party::Show(Some(after.clone())), s(15_200));
        assert_eq!(st.sings(0, near, s(150_000)), Some(true));
        assert_eq!(st.sings(0, near, s(150_200)), None, "once, though the fireworks go on");
        assert_eq!((st.sings(0, near, s(160_000)), st.sings(0, far, s(160_000)), st.sings(1, near, s(160_000))), (None, None, None));
        assert_eq!(st.sings(0, near, s(161_000)), Some(true), "come back before the fireworks end");
        let mut late = Stage::default();
        late.take(Party::Show(Some(after)), s(15_200));
        assert_eq!(late.sings(0, near, s(15_200 + FINALE as u64)), None, "too late");
        // called off while it plays
        st.take(Party::Show(None), s(162_000));
        assert_eq!(st.sings(0, near, s(162_010)), None);
    }

    /// Down the rod in the last minute, at the bottom as midnight strikes and
    /// for ten minutes, then back up.
    #[test]
    fn the_ball_is_down_at_midnight() {
        let mut s = show(0);
        let at = s.next.at;
        assert_eq!(ball_at(&s, at - 60_001), 70.0);
        assert_eq!(ball_at(&s, at - 30_000), 52.0);
        assert_eq!(ball_at(&s, at), 34.0);
        assert!(struck(&s, at) && !struck(&s, at - 1), "before the server has turned its clock");
        (s.last, s.next.at) = (s.next.clone(), at + 3_600_000);
        assert_eq!((ball_at(&s, at + 1), ball_at(&s, at + PARTY), ball_at(&s, at + PARTY + RISE)), (34.0, 34.0, 70.0));
        assert!(struck(&s, at + PARTY - 1) && !struck(&s, at + PARTY));
    }

    /// The signs say 10 to 1 each for its whole second, then the year.
    #[test]
    fn the_signs_count_to_the_year() {
        let s = show(0);
        let said = |left: i64| words(&s, s.next.at - left).iter().map(|l| l.0.clone()).collect::<Vec<_>>();
        assert_eq!(said(3_600_000 + 61_000), ["New York", "1:01:01"]);
        assert_eq!(said(60_000), ["New York", "1:00"]);
        assert_eq!((said(10_000), said(9_001), said(9_000), said(1)), (vec!["10".into()], vec!["10".into()], vec!["9".into()], vec!["1".to_string()]));
        assert!(said(0) == ["2027"] || said(0) == ["HAPPY NEW YEAR", "New York"]);
        assert_eq!(said(3 * 86_400_000), ["2027", "3 DAYS"]);
    }

    /// Whatever this computer's clock says, the drop is where the server's puts it.
    #[test]
    fn the_clock_is_the_servers() {
        let (mut st, t) = (Stage::default(), Instant::now());
        st.take(Party::Show(Some(show(9_990_000))), t);
        let (_, now) = st.here(0, Vec3::new(100.0, 60.0, 200.0), t + Duration::from_secs(10)).unwrap();
        assert_eq!(now, 10_000_000);
        assert!(st.here(1, Vec3::new(100.0, 60.0, 200.0), t).is_none(), "another world");
        assert!(st.here(0, Vec3::new(9000.0, 60.0, 200.0), t).is_none(), "far off");
    }

    /// The fireworks begin at midnight, never before, and what is drawn stays
    /// bounded at its thickest.
    #[test]
    fn the_fireworks_keep_their_bounds() {
        let mut s = show(0);
        (s.last, s.next.at) = (s.next.clone(), s.next.at + 3_600_000);
        let (at, eye, mut most) = (s.last.at, Vec3::new(100.0, 60.0, 260.0), 0);
        for ms in (0..FINALE + 8000).step_by(400) {
            let mut st = Stage::default();
            let t = Instant::now();
            st.take(Party::Show(Some(Show { now: at + ms, ..s.clone() })), t);
            let b = st.batches(0, eye, t);
            assert!(b.iter().flat_map(|b| &b.quads).all(|q| q.center.iter().chain(&q.half).chain(&q.color).all(|v| v.is_finite()) && q.half[0] >= 0.0));
            most = most.max(b.iter().map(|b| b.quads.len()).sum::<usize>());
        }
        eprintln!("{most} quads at most");
        assert!((1000..5000).contains(&most), "{most}");
        // and players' own at their most
        let (mut st, t) = (Stage::default(), Instant::now());
        for seed in 0..100 {
            st.take(Party::Rocket { kind: (seed % 3) as u8, world: 0, at: [100.0, 50.0, 200.0], seed }, t);
        }
        let b = st.batches(0, eye, t + Duration::from_millis(1600));
        let n = b.iter().map(|b| b.quads.len()).sum::<usize>();
        assert!((5000..10_000).contains(&n), "{n} for a crowd's rockets");
    }

    /// A popper's paper lands round the one it was for, never under the ground,
    /// is gone in its time, and a crowd's are bounded.
    #[test]
    fn a_popper_showers_the_other() {
        let (from, to, eye) = ([100.0f32, 50.0, 200.0], [108.0f32, 50.0, 200.0], Vec3::new(104.0, 56.0, 215.0));
        let (mut st, t) = (Stage::default(), Instant::now());
        for seed in 0..40 {
            st.take(Party::Popper { world: 0, from, to, seed }, t);
        }
        for ms in [900u64, 1200, 2300, 4800] {
            let q: Vec<_> = st.batches(0, eye, t + Duration::from_millis(ms)).into_iter().flat_map(|b| b.quads).collect();
            assert!(q.len() <= MOST_POPPERS * (PIECES as usize + 5 * BEADS as usize + 1) && q.len() > 2000, "{} at {ms}", q.len());
            assert!(q.iter().all(|q| q.center.iter().all(|v| v.is_finite()) && q.center[1] >= 50.0));
            if ms == 2300 {
                let mid = q.iter().map(|q| q.center[0]).sum::<f32>() / q.len() as f32;
                assert!((mid - 108.0).abs() < 2.5, "{mid}");
            }
        }
        assert!(st.batches(1, eye, t + Duration::from_millis(1200)).is_empty());
        assert!(st.batches(0, eye, t + Duration::from_millis(6500)).is_empty());
    }

    /// Every glass to its time and no longer; a later one never starts the
    /// sway over, and Screen Shake off keeps the picture still.
    #[test]
    fn the_champagne_wears_off() {
        let (mut st, t) = (Stage::default(), Instant::now());
        assert_eq!(st.woozy(true, t), None);
        st.take(Party::Drunk { ms: 10_000, glasses: 1 }, t);
        let at = |st: &Stage, ms: u64| st.woozy(true, t + Duration::from_millis(ms));
        let one = at(&st, 5000).unwrap();
        assert!((one.amount - 0.56).abs() < 1e-3 && one.sway);
        assert_eq!(at(&st, 10_000), None);
        st.take(Party::Drunk { ms: 15_000, glasses: 2 }, t + Duration::from_millis(5000));
        let two = at(&st, 5000).unwrap();
        assert!(two.amount > one.amount && two.time == one.time);
        assert!(at(&st, 19_000).is_some() && at(&st, 20_000).is_none());
        assert!(!st.woozy(false, t).unwrap().sway);
    }

    /// Night for the drop, the day as it was an hour from it.
    #[test]
    fn it_is_dark_at_midnight() {
        let s = show(0);
        assert_eq!((dark(&s, s.next.at - 3_600_000), dark(&s, s.next.at), dark(&s, s.next.at + PARTY)), (0.0, 1.0, 0.0));
        assert_eq!((darkened(15.0, 1.0), darkened(9.0, 1.0), darkened(18.0, 0.5), darkened(13.0, 0.0)), (0.0, 0.0, 21.0, 13.0));
    }

    /// Each of the show's breaths begins once, only the three elements' and only
    /// in its time; a player's rocket has one; the way it goes is up.
    #[test]
    fn a_breath_begins_once() {
        let mut st = Stage::default();
        let t0 = Instant::now();
        let mut s = show(0);
        (s.last, s.next.at) = (s.next.clone(), s.next.at + 3_600_000);
        s.now = s.last.at;
        s.spots = vec![[120.0, 50.0, 220.0], [80.0, 50.0, 180.0]];
        let eye = Vec3::from(s.foot);
        st.take(Party::Show(Some(s)), t0);
        let mut all = Vec::new();
        for i in 0..2000u64 {
            all.extend(st.due(0, eye, t0 + std::time::Duration::from_millis(i * 100)));
        }
        let mut froms: Vec<_> = all.iter().map(|b| b.1.to_array().map(f32::to_bits)).collect();
        froms.sort();
        froms.dedup();
        assert_eq!(froms.len(), all.len(), "one begun twice");
        assert!((40..160).contains(&all.len()), "{} breaths", all.len());
        assert!((0..3).all(|k| all.iter().any(|b| b.0 == k)) && all.iter().all(|b| b.0 < 3 && b.2.y > b.1.y + 40.0));
        // one who comes a minute late sees none of those gone by
        let mut late = Stage { show: st.show.clone(), ..Stage::default() };
        assert!(late.due(0, eye, t0 + std::time::Duration::from_secs(60)).len() <= 1);
        let at = t0 + std::time::Duration::from_secs(400);
        st.take(Party::Rocket { kind: 2, world: 0, at: eye.to_array(), seed: 9 }, at);
        assert_eq!((st.due(0, eye, at).len(), st.due(0, eye, at).len()), (1, 0));
    }

    /// Frost is blue and venom green where the fire is red, and none washes out.
    #[test]
    fn the_elements_colours() {
        let fire = [1.0, 0.8, 0.2, 1.0];
        let (f, i, v) = (element(0, fire), element(1, fire), element(2, fire));
        assert!(f[0] > 2.0 * f[1] && i[2] > i[0] && v[1] > 2.0 * v[0] && v[1] > 2.0 * v[2]);
    }
}
