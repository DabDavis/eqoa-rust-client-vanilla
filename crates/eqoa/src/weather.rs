//! The weather and the sky in the client: `vi::atmosphere` driven as the
//! game drives it each frame (`VIClient::Process`: `SetSky`, then
//! `VIScene::Render`: the atmosphere's `Update`, the lights' `GetLightning`,
//! `SetSkyColor`, `SetLavastormIntensity`, `RenderSky`, `RenderWeather`),
//! its sky materials onto the sky's models (`sky.rs`), its billboards into
//! `render::billboard` (the stars and lightning patches as the sky's, the
//! rain, snow, splashes and the Lavastorm's fireballs in the world), and the
//! rain and thunder on the sound device. The server sets the weather
//! (0x00C5 fades, 0x00C7 is instant); `EQOA_WEATHER=t[,fade]` sets it at
//! the start (0 clear, 1-3 rain light to heavy, 4-6 snow light to heavy; see
//! `vi::atmosphere::WX_CLEAR`), instant unless `fade`. The Lavastorm comes
//! with the terrain (its profiles' weight), not with the weather.
//!
//! What differs from the game: the Lavastorm's fireballs ride a particle
//! system of their own rather than the scene's.
//!
//! Not the game's: a server's regional weather (`weather_zones`, board entry
//! #1550), sampled at the camera each frame into `regional` (Options' Weather
//! applied): the sand's blowing dust (`sanddust`, drawn as strips),
//! the roof over the eye and a wall upwind (probed every 100 ms), and the
//! wind's bed on the sound. Its fog is `viewer::lit`'s.
//! `EQOA_WEATHER_PREVIEW=kind[,strength]` (as `/weatherpreview`'s words, a
//! comma for the space) previews one with no server, for shots.

use crate::sky::Sprites;
use esf::Library;
use render::billboard::{Batch, Quad};
use vi::atmosphere::{self, Atmosphere, Camera, Material, Raster};
use vi::coll::{CollRay, EnvRay};
use vi::csprite::Rand;
use vi::fpu::{Ee, F};
use vi::geom::{Matrix44, Plane};
use vi::hsprite::hash_ref_id;
use vi::particle::{Billboard, Definition, System};
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;

/// The materials `Init` makes, in its order: rain, snow, splash, star,
/// lightning patch; their texture, blend mode and Z test (none writes Z).
const MATERIALS: [(&str, usize, bool); 5] = [("rain.tga", 3, true), ("snow.tga", 3, true), ("splash.tga", 1, true), ("star.tga", 1, false), ("lightning_patch.tga", 1, false)];

/// FX.CSF's Lavastorm: the fireball's head and its impact.
const HEAD: &str = "P:\\studio\\eqps2\\team\\brandon\\head.esf";
const IMPACT: &str = "P:\\studio\\eqps2\\team\\brandon\\impact.esf";

/// The scene, as the weather asks it: everything collides
/// (`WeatherFilter` filters nothing).
struct Rays<'a>(&'a mut World<Ee>);

impl atmosphere::Scene<Ee> for Rays<'_> {
    fn collide_ray(&mut self, r: &mut CollRay<Ee>) -> bool {
        let mut f = Filter::new(FilterKind::Scene, -1);
        self.0.collide_ray(r, &mut f)
    }
    fn collide_env(&mut self, r: &mut EnvRay<Ee>) -> bool {
        self.0.collide_env(r)
    }
}

/// The sound device, as the atmosphere calls it; with none, handles that
/// play nothing (so the atmosphere's state runs as it would).
struct Voices<'a>(Option<&'a mut crate::sound::Sound>, &'a mut i32);

impl atmosphere::Sound for Voices<'_> {
    fn play(&mut self, sound: i32) -> i32 {
        match &mut self.0 {
            Some(s) => s.dev.play(sound, 127, 0),
            None => {
                *self.1 += 1;
                *self.1
            }
        }
    }
    fn stop(&mut self, h: i32) {
        if let Some(s) = &mut self.0 {
            s.dev.stop(h);
        }
    }
    fn set_volume(&mut self, h: i32, v: f32) {
        if let Some(s) = &mut self.0 {
            s.dev.set_volume(h, v);
        }
    }
    fn set_pan(&mut self, h: i32, p: f32) {
        if let Some(s) = &mut self.0 {
            s.dev.set_pan(h, p);
        }
    }
    fn set_pitch(&mut self, h: i32, p: i32) {
        if let Some(s) = &mut self.0 {
            s.dev.set_pitch(h, p);
        }
    }
}

pub struct Weather {
    pub atm: Atmosphere<Ee>,
    rand: Rand,
    /// the fireballs' emitters
    sys: System<Ee>,
    tex: [i32; 5],
    /// `SetSky`'s first call fades (instantly), as entering a world does
    first: bool,
    sounds_attached: bool,
    silent_handles: i32,
    /// this frame's lightning flash, when there is one
    pub flash: Option<F<Ee>>,
    /// the scene clock: the caller's, kept from running backwards when the
    /// caller's restarts (a world change), as the game's never does
    last: i64,
    offset: i64,
    /// `CalcOutdoorsIntensity`'s probe
    pub outdoors: vi::world::Outdoors<Ee>,
    /// The server's regional weather at the camera this frame, through
    /// Options' Weather (`weather_zones`; `set_regional`)
    pub regional: crate::weather_zones::Sample,
    /// `EQOA_WEATHER_PREVIEW`'s, standing in when no server's is given
    preview: Option<crate::weather_zones::Preview>,
    /// a roof within 120 over the eye, and a wall within 8 upwind of it,
    /// probed every 100 ms while there is regional weather
    pub roof: bool,
    pub upwind_wall: bool,
    /// how much the roof holds the storm's fog off (0 to 1), eased toward
    /// `roof` (`weather_zones::roofed`), and the scene time it was last eased
    pub roof_share: f32,
    damp: Option<(i64, f32)>,
    roof_eased: Option<i64>,
    /// the regional weather drawn, before Options' Weather: held from frame to
    /// frame (`weather_zones::hold`), and the caller's time it was (None: the
    /// next sample is taken as it is, after a server's move)
    drawn: crate::weather_zones::Sample,
    drawn_at: Option<i64>,
    /// the sandstorm's blowing dust (`sanddust`)
    pub dust: crate::sanddust::Dust,
    probed: Option<i64>,
    /// Advanced Weather's: what of the storm lies and stands (`tempest`)
    pub tempest: crate::tempest::Tempest,
    /// the storm's waves on Improved Water (`waves`)
    pub waves: crate::waves::Waves,
    /// what moves in the water, and the rain and the sun on it (`ripples`)
    pub ripples: crate::ripples::Water,
    /// the water the eye is in (`undersea`)
    undersea: crate::undersea::Undersea,
    /// the life in the water (`sealife`)
    pub life: crate::sealife::SeaLife,
    /// the last `frame`'s eye, and where it looks
    eye: glam::Vec3,
    looks: glam::Vec3,
}

impl Weather {
    /// The atmosphere at scene time `time`, its resources out of SKY.CSF (in
    /// `lib`) and FX.CSF (added to `lib` for the fireballs' textures).
    pub fn new(lib: &mut Library, time: i64) -> Weather {
        let mut rand = Rand(1);
        let mut atm = Atmosphere::<Ee>::new(time, &mut rand);
        let mut sys = System::new(time, 2000);
        let id = |s: &str| hash_ref_id(s);
        if lib.lookup(id(HEAD)).is_none()
            && let Ok(c) = crate::disc(None).and_then(|mut d| Ok(esf::Container::open(d.read("DATA2/FX.CSF")?)?))
        {
            lib.add("DATA2/FX.CSF", c);
        }
        let def = |lib: &Library, name: &str| {
            let r = lib.lookup(id(name))?;
            let c = lib.file(r.file);
            let d = c.child(r.node, 0xC020)?;
            Definition::<Ee>::parse(c.body(d), c.node(d).version as i32)
        };
        let lava = match (def(lib, HEAD), def(lib, IMPACT)) {
            (Some(mut h), Some(i)) => {
                Atmosphere::tune_fireball_head(&mut h);
                (sys.add_definition(h) as i32, sys.add_definition(i) as i32)
            }
            _ => (-1, -1),
        };
        // the sky's sprites: their palettes, a material per batch
        let models = crate::sky::models(lib);
        let has360 = lib.lookup(id("EQOA_Skydome_360")).is_some();
        if let Some(ms) = &models {
            for (k, m) in ms.iter().enumerate() {
                // each layer its own UV mapping (`Layer::uv`) as made
                let pal = m
                    .batches
                    .iter()
                    .map(|b| Material::new(&b.layers.iter().enumerate().map(|(j, l)| atmosphere::Layer { texture: l.texture, blend: l.blend, color: l.color, uv: j as i32 }).collect::<Vec<_>>()))
                    .collect();
                atm.pals.insert(k as i32, pal);
            }
        }
        // SetResources: skyTex[1] is the dome's own first layer
        let own = models.as_ref().and_then(|ms| ms[Sprites::Sky as usize].batches.first()).and_then(|b| b.layers.first()).map_or(-1, |l| l.texture);
        atm.set_resources(
            Sprites::Sun as i32,
            Sprites::Corona as i32,
            Sprites::Moon as i32,
            [Sprites::Sky as i32, if has360 { Sprites::Sky360 as i32 } else { -1 }],
            [id("PS2EQSky_Sunny.tga"), own, id("PS2EQSky_DarkClouds.tga")],
            -1,
            -1,
            lava,
        );
        if models.is_none() {
            atm.initialised = false;
        }
        let preview = std::env::var("EQOA_WEATHER_PREVIEW").ok().and_then(|v| crate::weather_zones::Preview::parse(&v.replace(',', " "))).flatten();
        let mut w = Weather {
            atm,
            rand,
            sys,
            tex: MATERIALS.map(|m| id(m.0)),
            first: true,
            sounds_attached: false,
            silent_handles: 0,
            flash: None,
            last: time,
            offset: 0,
            outdoors: Default::default(),
            regional: Default::default(),
            preview,
            roof: false,
            upwind_wall: false,
            roof_share: 0.0,
            damp: None,
            roof_eased: None,
            drawn: Default::default(),
            drawn_at: None,
            dust: Default::default(),
            probed: None,
            tempest: Default::default(),
            waves: Default::default(),
            ripples: Default::default(),
            undersea: Default::default(),
            life: Default::default(),
            eye: glam::Vec3::ZERO,
            looks: glam::Vec3::Z,
        };
        if let Some(b) = preview.and_then(|p| p.retail_byte()) {
            w.atm.set_weather(atmosphere::weather_from_wire(b), true);
        }
        if let Ok(v) = std::env::var("EQOA_WEATHER") {
            let mut it = v.split(',');
            let t = it.next().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
            let fade = it.next().is_some_and(|f| f.trim() == "fade");
            w.atm.set_weather(t, !fade);
        }
        w
    }

    /// This frame's regional weather: the server's sample where the character
    /// stands (`Play::weather_sample`), else `EQOA_WEATHER_PREVIEW`'s, else
    /// none; held from the frame before (`weather_zones::hold`: a storm thins
    /// over seconds, never in a frame), then through Options' Weather.
    pub fn set_regional(&mut self, server: Option<crate::weather_zones::Sample>, now_ms: i64) {
        let s = server.or_else(|| self.preview.map(|p| p.sample(now_ms))).unwrap_or_default();
        self.drawn = match self.drawn_at {
            // (Advanced Weather's sky clears more slowly than the game's, as
            // what its storm left on the ground goes slowly: `tempest`)
            Some(t) => crate::weather_zones::hold(&self.drawn, &s, ((now_ms - t).max(0) as f32 / 1000.0).min(1.0) * if crate::tempest::on() { crate::tempest::clearing(self.drawn.intensity()) } else { 1.0 }),
            None => s,
        };
        self.drawn_at = Some(now_ms);
        self.regional = self.drawn.scaled(crate::settings::client().weather);
    }

    /// The squares it rains on round (x, z), for Advanced Weather's
    /// waterspouts: the server's, else `EQOA_WEATHER_PREVIEW`'s.
    pub fn set_squares(&mut self, server: Option<Vec<crate::weather_zones::Square>>, x: f32, z: f32, now_ms: i64) {
        self.tempest.squares = server.or_else(|| self.preview.map(|p| p.squares(x, z, crate::tempest::SPOUT_REACH, now_ms))).unwrap_or_default();
    }

    pub fn wetness(&self) -> f32 {
        self.damp.map_or(0.0, |(_, w)| w) * (1.0 - self.roof_share.clamp(0.0, 1.0))
            * self.outdoors.intensity.0.clamp(0.0, 1.0)
    }

    /// A weather byte off the wire (`VIClient::SetWeather`).
    pub fn set_weather(&mut self, w: u8, instant: bool) {
        self.atm.set_weather(atmosphere::weather_from_wire(w), instant);
    }

    /// `VIScene::SetSky(cam, 1)`: the sky of the profiles where `eye` stands,
    /// at once, as `Respawn` and `Msg000D` set it.
    pub fn sky_now(&mut self, world: &World<Ee>, eye: &vi::camera::Eye<Ee>) {
        // the regional weather of the new place at once, not the old one's
        // held, nor its roof
        self.drawn_at = None;
        self.roof_eased = None;
        self.damp = None;
        self.tempest.forget();
        self.waves.forget();
        self.ripples.forget();
        self.life.forget();
        if let Some(g) = &world.grid {
            self.atm.set_sky(&g.profile_blend(&eye.position), true);
            self.first = false;
        }
    }

    /// The atmosphere's orders as the messages gave them (`Play::weather`),
    /// taken in their order: each weather byte, and each sky set at once
    /// where the player now stands. While another world is still to be
    /// entered (`pending`) a sky's order waits, and every order after it, for
    /// that world, as the console sets it only once `EnterWorld` has read it.
    pub fn take(&mut self, ops: &mut Vec<crate::play::Atmos>, world: &World<Ee>, eye: &vi::camera::Eye<Ee>, pending: bool) {
        use crate::play::Atmos;
        let mut done = 0;
        for &op in ops.iter() {
            match op {
                Atmos::Weather(w, instant) => self.set_weather(w, instant),
                Atmos::SkyNow if pending => break,
                Atmos::SkyNow => self.sky_now(world, eye),
            }
            done += 1;
        }
        ops.drain(..done);
    }

    /// The water the eye at `eye` is in, if it is in any (`undersea`), at
    /// scene time `now` (ms), in world `land`.
    pub fn under(&mut self, world: &mut World<Ee>, eye: glam::Vec3, land: Option<i32>, now: i64) -> Option<render::undersea::Under> {
        let sea = self.waves.sea();
        let rough = sea.as_ref().map_or(0.0, |s| s.strength);
        let level = crate::undersea::sea_level(land, sea.and_then(|s| s.level)).map(|l| (l, rough));
        let clouds = self.atm.overcast_interp().0.clamp(0.0, 1.0);
        let sunny = (1.0 - 0.75 * clouds) * (1.0 - 1.2 * (rough - 0.2).max(0.0)).max(0.05) * self.outdoors.intensity.0.clamp(0.0, 1.0);
        self.undersea.frame(world, eye, level, sunny, now)
    }

    pub fn describe(&self) -> String {
        let a = &self.atm;
        format!(
            "weather {} -> {} ({:.2}), intensity {:.2}, mix {:.2}, sky {} -> {}, overcast {:.2}, lavastorm {:.2}, {} splashes, {} fireballs, ground under {} of {} drops, thunder in {:.1} s, flash {:.2}",
            a.p5fc,
            a.p600,
            a.p608.0,
            a.intensity.0,
            a.effect_mix.0,
            a.p60c,
            a.p610,
            a.overcast_interp().0,
            a.lavastorm.0,
            a.num_splashes(),
            a.fireballs().count(),
            a.particles.iter().filter(|p| p.ground != F::ZERO).count(),
            a.particles.len(),
            a.p1198.0,
            a.pf48.0
        ) + &format!(", dome {:?}", a.pals.get(&a.sky_sprite).and_then(|p| p.first()).map(|m| m.used().iter().map(|l| (l.texture, l.blend, l.color)).collect::<Vec<_>>()))
            + &format!("; {}", self.tempest.describe())
            + &format!("; {}; {}", self.waves.describe(), self.ripples.describe())
            + &format!(", dust {} grains {} wisps, ground {:?}", self.dust.grain_count, self.dust.wisp_count, self.dust.ground)
    }

    /// One frame, before the lights: `SetSky` for the camera's terrain
    /// profiles, then `Update` (the clock, the sky's rotations, the weather
    /// field, the transitions and the rain's and thunder's voices). Leaves
    /// the weather's intensity on `sound` for its track (`SetSoundTrack`).
    /// `at` is the character's place (its feet): the sky's profiles, how
    /// much it is outdoors, the roof, the upwind wall and the dust's ground
    /// are all judged from its head, not the camera's place, which a turn
    /// swings under a tree or an awning; the drops still fall round the eye.
    pub fn frame(&mut self, world: &mut World<Ee>, sound: Option<&mut crate::sound::Sound>, eye: &vi::camera::Eye<Ee>, at: &Vect3<Ee>, time: i64, hour: f32) {
        if time + self.offset < self.last {
            self.offset = self.last - time;
        }
        let time = time + self.offset;
        self.last = time;
        // the character's head: where the weather is judged from, not the
        // camera (the owner, 2026-11-17: "the weather effects are using the
        // camera position instead of the player model position"): a camera
        // swung under an awning, through a wall or across a profile's edge
        // changed the sky, the rain's strength and the wind for a player who
        // had not moved
        let head = Vect3::new(at.x, at.y + F::new(JUDGED_AT), at.z);
        if let Some(g) = &world.grid {
            let b = g.profile_blend(&head);
            self.atm.set_sky(&b, self.first);
            self.first = false;
        }
        // CalcOutdoorsIntensity, ahead of the atmosphere's Update
        let o = self.outdoors.update(world, &head, time);
        let mut sound = sound;
        if !self.sounds_attached
            && let Some(s) = sound.as_deref()
        {
            self.atm.p1188 = s.sound_named("rain_lt");
            self.atm.p118c = s.sound_named("lightning_far02");
            self.sounds_attached = true;
        }
        // the regional weather's roof and wall, every 100 ms while there is any
        let r = self.regional;
        if r.intensity() <= 0.0 {
            (self.roof, self.upwind_wall, self.probed, self.dust.ground) = (false, false, None, None);
        } else if self.probed.is_none_or(|t| time - t >= 100 || time < t) {
            self.probed = Some(time);
            // the roof over the character, from a little over its feet: probed
            // over the camera, a third-person camera swung under a palm, an
            // awning or an arch as it turned and the storm's fog went out to
            // four times its distance (heavy snow 100 to 400: clear), and came
            // back as it swung out (the owner, 2026-11-16: "when players rotate
            // camera the fog will not be seen so looks clear")
            let mut up = CollRay::default();
            let head = Vect3::new(at.x, at.y + F::new(1.0), at.z);
            up.init(head, Vect3::new(at.x, at.y + F::new(121.0), at.z));
            self.roof = atmosphere::Scene::collide_ray(&mut Rays(world), &mut up);
            let p = head;
            // the ground under the character, which the dust skims
            let mut down = CollRay::default();
            down.init(p, Vect3::new(p.x, p.y - F::new(200.0), p.z));
            self.dust.ground = atmosphere::Scene::collide_ray(&mut Rays(world), &mut down).then(|| down.hit_point().y.0);
            let len = r.wind[0].hypot(r.wind[1]);
            self.upwind_wall = len > 0.01 && {
                let mut side = CollRay::default();
                side.init(p, Vect3::new(p.x - F::new(r.wind[0] / len * 8.0), p.y, p.z - F::new(r.wind[1] / len * 8.0)));
                atmosphere::Scene::collide_ray(&mut Rays(world), &mut side)
            };
        }
        // the roof's hold eased toward the probe's word (`weather_zones::roofed`)
        let target = if self.roof { 1.0 } else { 0.0 };
        self.roof_share = match self.roof_eased {
            Some(t) if time >= t => {
                let step = crate::weather_zones::ROOF_PER_S * ((time - t) as f32 / 1000.0);
                self.roof_share + (target - self.roof_share).clamp(-step, step)
            }
            _ => target,
        };
        self.roof_eased = Some(time);
        if let Some(s) = sound.as_deref_mut() {
            s.weather = self.atm.intensity;
            s.outdoors = o;
            // the wind bed is ambience: by the Music Volume (`sound::AMBIENCE_CLASS`)
            let volume = s.dev.sound_class_volume(crate::sound::AMBIENCE_CLASS);
            s.set_wind(crate::weather_zones::wind_target(&r, volume, self.roof || self.upwind_wall));
        }
        (self.eye, self.looks) = (glam::Vec3::from(eye.position.to_array()), glam::Vec3::from(eye.direction.to_array()));
        let cam = camera(eye);
        let mut voices = Voices(sound, &mut self.silent_handles);
        self.atm.update(&mut Rays(world), &mut voices, &mut self.sys, &cam, time, F::new(hour), o, &mut self.rand);
        // The weather sample follows the player. Do not carry a wet
        // surface into a new world or leave a wet sheen under cover.
        let a = &self.atm;
        let rain = |kind| match kind { 1 => 0.15, 2 => 0.5, 3 => 1.0, _ => 0.0 };
        let legacy = rain(a.p5fc) + (rain(a.p600) - rain(a.p5fc)) * a.p608.0.clamp(0.0, 1.0);
        let amount = crate::settings::client().weather as f32 / crate::settings::SHARE_FULL as f32;
        let target = r.rain.max(legacy * amount).clamp(0.0, 1.0);
        self.damp = Some((time, surface_water(self.damp, time, target)));
        // Advanced Weather (`tempest`): the retail bytes' snow with the
        // regions'; the snow a whiteout sends as its byte is the whiteout's
        let flakes = |kind| match kind { 4 => 0.15, 5 => 0.5, 6 => 1.0, _ => 0.0 };
        let byte = (flakes(a.p5fc) + (flakes(a.p600) - flakes(a.p5fc)) * a.p608.0.clamp(0.0, 1.0)) * amount;
        let falling = crate::tempest::Falling {
            rain: target,
            snow: r.snow.max(byte * (1.0 - r.whiteout.clamp(0.0, 1.0))).clamp(0.0, 1.0),
            sand: r.sand.clamp(0.0, 1.0),
            whiteout: r.whiteout.clamp(0.0, 1.0),
            wet: self.damp.map_or(0.0, |d| d.1),
            wind: r.wind.map(|w| w * crate::weather_zones::gust(r.seed, r.time_s)),
            roof: self.roof_share,
            outdoors: self.outdoors.intensity.0,
        };
        let feet = glam::Vec3::new(at.x.0, at.y.0, at.z.0);
        self.waves.frame(world, feet, &falling, self.tempest.loading, time);
        self.ripples.weather(&falling);
        self.tempest.frame(world, feet, falling, time);
        // the sand's drops on the sampled sand and wind (none at 0)
        let (e, d) = (eye.position, eye.direction);
        // (Advanced Weather draws its own in their place, `dust_strips`: their
        // four thousand grains wait where they are)
        if !crate::tempest::on() {
            self.dust.update([e.x.0, e.y.0, e.z.0], [d.x.0, d.y.0, d.z.0], r.sand, r.wind, time);
        }
    }

    /// The world let go with the sound device kept (`viewer`'s
    /// `back_to_pregame`): the rain's loops stopped and the wind bed brought
    /// to nothing, since `frame`, which would have, no longer runs (Heirloom
    /// petition 4116: a storm's rain looped on at character select).
    pub fn silence(&mut self, sound: Option<&mut crate::sound::Sound>) {
        if let Some(s) = sound.as_deref() {
            s.set_wind(0.0);
        }
        let mut voices = Voices(sound, &mut self.silent_handles);
        self.atm.stop_rain(&mut voices);
    }

    /// The lights' half (`SetupTimeOfDayLights`' `GetLightning`): the flash,
    /// kept for the frame.
    pub fn lightning(&mut self) -> Option<F<Ee>> {
        self.flash = self.atm.get_lightning(&mut self.rand);
        self.tempest.flash(self.flash, self.atm.p11a8, self.eye, self.looks);
        self.flash
    }

    /// The sky's half of the frame (`SetupTimeOfDaySky`): its colour and the
    /// Lavastorm's intensity from the profiles.
    pub fn sky_colour(&mut self, rgb: [u8; 3], lavastorm: F<Ee>) {
        self.atm.set_sky_color(rgb);
        self.atm.set_lavastorm_intensity(lavastorm, &mut self.sys);
    }

    /// `RenderSky` and `RenderWeather`, and the fireballs' particles (at the
    /// last `frame`'s time): (the sky's billboards, drawn behind the world
    /// through the sky's view; the world's).
    pub fn render(&mut self, eye: &vi::camera::Eye<Ee>) -> (Vec<Batch>, Vec<Batch>) {
        let time = self.last;
        let cam = camera(eye);
        let mut sky = Raster::default();
        self.atm.render_sky(&cam, &mut sky, &mut self.rand);
        let mut world = Raster::default();
        self.atm.render_weather(&cam, &mut world);
        let mut out = self.batches(&world, crate::settings::client().weather);
        for (id, bbs) in self.sys.render(time) {
            let def = self.sys.emitter(id).def;
            let Some(d) = self.sys.defs[def].as_ref() else { continue };
            out.push(Batch { texture: d.texture as i32, blend: d.blend.clamp(0, 4) as usize, ztest: d.ztest, zwrite: d.zwrite, quads: quads(&bbs) });
        }
        let mut sky = self.batches(&sky, crate::settings::SHARE_FULL);
        if crate::sky::improved().is_some() {
            improve_stars(&mut sky, self.tex[3], self.atm.p61c.0, time as f32 / 1000.0);
        }
        storm_stars(&mut sky, self.tex[3], &self.regional);
        (sky, out)
    }

    /// The sandstorm's dust as strips seen from `eye`, in `color` (the
    /// storm's fog colour): for the renderer's strips, after the frame's own.
    pub fn dust_strips(&self, eye: glam::Vec3, color: [f32; 3]) -> Vec<render::billboard::Strips> {
        // Advanced Weather's own sand in its place
        if crate::tempest::on() {
            return Vec::new();
        }
        self.dust.strips(eye.to_array(), color, self.tex[1])
    }

    /// The raster's runs as batches, through the options' Weather at `share`
    /// (`weathered`).
    fn batches(&self, r: &Raster<Ee>, share: u8) -> Vec<Batch> {
        r.runs
            .iter()
            .filter(|(_, b)| !b.is_empty())
            // Advanced Weather's own drops, flakes and splashes in their place
            .filter(|(m, _)| *m > 2 || !crate::tempest::on())
            .map(|(m, bbs)| {
                let k = (*m).clamp(0, MATERIALS.len() as i32 - 1) as usize;
                Batch { texture: self.tex[k], blend: MATERIALS[k].1, ztest: MATERIALS[k].2, zwrite: false, quads: weathered(quads(bbs), k, share) }
            })
            .filter(|b| !b.quads.is_empty())
            .collect()
    }
}

/// A run of material `k`'s billboards (`MATERIALS`) as the options' Weather
/// draws it at `share`: of the rain's and the snow's drops (0, 1) that share,
/// each by its place in the run, which is its particle's (`RenderWeather`
/// draws every particle, in order, at every frame); the splashes (2) that much
/// as bright (an added blend); the stars and the lightning (3, 4), and every
/// run at all of it, as they are: the game's.
fn weathered(mut q: Vec<Quad>, k: usize, share: u8) -> Vec<Quad> {
    if share >= crate::settings::SHARE_FULL {
        return q;
    }
    match k {
        0 | 1 => {
            let mut at = 0u64;
            q.retain(|_| {
                at += 1;
                crate::settings::share_keeps(at, share)
            });
        }
        2 => q.iter_mut().for_each(|b| b.color[3] *= share as f32 / crate::settings::SHARE_FULL as f32),
        _ => {}
    }
    q
}

/// The stars (`star`, material 3) through a storm: each faded by the share
/// of the storm's colour the sky takes where it stands (`render::
/// storm_sky_share`: low its look, all of it in a storm, the storm's share
/// overhead), so none show
/// through a heavy one (the owner, 2026-11-17: "i can see the stars through
/// the sandstorm"); the atmosphere draws them under a sandstorm as on a clear
/// night (its retail byte is 0). They are placed round the eye.
fn storm_stars(sky: &mut Vec<Batch>, star: i32, regional: &crate::weather_zones::Sample) {
    if regional.intensity() <= 0.0 {
        return;
    }
    let s = crate::weather_zones::sky_share(regional);
    let look = crate::weather_zones::look(regional.intensity());
    for b in sky.iter_mut().filter(|b| b.texture == star) {
        b.quads.retain_mut(|q| {
            let [x, y, z] = q.center;
            let len = (x * x + y * y + z * z).sqrt();
            let keep = 1.0 - render::storm_sky_share(look, s, if len > 0.0 { y / len } else { 1.0 });
            q.color = q.color.map(|c| c * keep);
            keep > 0.0
        });
    }
    sky.retain(|b| !b.quads.is_empty());
}

/// How many fainter stars Improved Sky adds to the game's 128.
const MORE_STARS: u32 = 360;

/// Improved Sky's stars (`sky::improved`): the game's thinned toward the
/// horizon, and `MORE_STARS` fainter ones at fixed places over the sky, each
/// its own size, warmth and twinkle, as bright as the night lets the game's
/// be (`night`, the atmosphere's star brightness, 0 by day). Only while the
/// game draws its stars (a star run in `sky`).
fn improve_stars(sky: &mut [Batch], star: i32, night: f32, secs: f32) {
    let Some(b) = sky.iter_mut().find(|b| b.texture == star) else { return };
    let rise = |y: f32| {
        let t = (y / 0.25).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    for q in &mut b.quads {
        let [x, y, z] = q.center;
        let len = (x * x + y * y + z * z).sqrt().max(1e-3);
        let f = rise(y / len);
        for c in &mut q.color[..3] {
            *c *= f;
        }
    }
    let hash = |n: u32| {
        let mut h = n.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
        h ^= h >> 15;
        h = h.wrapping_mul(0x2C1B_3C6D);
        h ^= h >> 12;
        h = h.wrapping_mul(0x297A_2D39);
        h ^= h >> 15;
        (h & 0xFF_FFFF) as f32 / 16_777_216.0
    };
    let night = night.clamp(0.0, 1.0);
    for i in 0..MORE_STARS {
        let h = |k: u32| hash(i * 5 + k + 1);
        let y = 0.04 + 0.96 * h(0);
        let a = h(1) * std::f32::consts::TAU;
        let c = (1.0 - y * y).max(0.0).sqrt();
        let r = 150.0;
        let size = 0.2 + 0.3 * h(2) * h(2);
        let twinkle = 0.7 + 0.3 * (secs * (1.2 + 2.4 * h(3)) + h(4) * std::f32::consts::TAU).sin();
        let b_ = night * (0.3 + 0.6 * h(3) * h(3)) * twinkle * rise(y);
        let warm = h(4) - 0.5;
        b.quads.push(Quad {
            center: [c * a.cos() * r, y * r, c * a.sin() * r],
            half: [size, size],
            frame: 0,
            color: [b_ * (1.0 + 0.12 * warm), b_, b_ * (1.0 - 0.12 * warm), 1.0],
        });
    }
}

fn quads(bbs: &[Billboard<Ee>]) -> Vec<Quad> {
    bbs.iter()
        .map(|b| Quad { center: [b.location.x.0, b.location.y.0, b.location.z.0], half: [b.width.0, b.height.0], frame: b.frame, color: [b.color.r.0, b.color.g.0, b.color.b.0, b.color.a.0] })
        .collect()
}

/// The camera the atmosphere sees: where the eye is and looks, and the
/// frustum's near plane (normal out of the frustum, 0.3 ahead of the eye,
/// as the client's projection has it). The view matrix only places the sky
/// sprites, which `sky.rs` places itself.
/// How far over a character's feet the weather is judged from (its head).
const JUDGED_AT: f32 = 1.5;

fn camera(eye: &vi::camera::Eye<Ee>) -> Camera<Ee> {
    let mut d = eye.direction;
    d.normalize();
    let n = Vect3::new(-d.x, -d.y, -d.z);
    let p = eye.position;
    let at = (p.x * d.x + p.y * d.y + p.z * d.z) + F::new(0.3);
    Camera { position: p, dir: d, view: Matrix44::identity(), near: Plane { n, d: at } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Atmos;
    use vi::camera::Eye;

    /// The library with the sky (and FX.CSF, so `new` reads nothing off a
    /// disc of its own) and Tunaria round Freeport's shore, and that world;
    /// None without `run/eqoa.iso`.
    fn sky_and_world() -> Option<(Library, World<Ee>)> {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return None;
        }
        let mut lib = Library::new();
        let w = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso, "TUNARIA.ESF").unwrap());
        let mut disc = iso::Iso::open(&iso).unwrap();
        for f in ["DATA2/SKY.CSF", "DATA2/FX.CSF"] {
            lib.add(f, esf::Container::open(disc.read(f).unwrap()).unwrap());
        }
        let mut src = crate::stream::FileZones::open(&iso, "TUNARIA.ESF").unwrap();
        crate::stream::fill(&mut lib, w, 25275.0, 15766.0, &mut src);
        let world = World::load(&lib, w)?;
        Some((lib, world))
    }

    /// The stars through a storm (`storm_stars`): none low (where the storm's
    /// far plane left a wall out) whatever the storm, overhead faded by its
    /// share, none at heavy; the control: no storm, every star as it was, and
    /// another texture's billboards (the lightning) untouched.
    #[test]
    fn a_storm_hides_its_stars() {
        let star = |x: f32, y: f32| Quad { center: [x, y, 0.0], half: [0.5, 0.5], frame: 0, color: [1.0; 4] };
        let sky = || vec![
            Batch { texture: 7, blend: 1, ztest: false, zwrite: false, quads: vec![star(100.0, 5.0), star(10.0, 100.0)] },
            Batch { texture: 9, blend: 1, ztest: false, zwrite: false, quads: vec![star(100.0, 5.0)] },
        ];
        let run = |r: crate::weather_zones::Sample| {
            let mut b = sky();
            storm_stars(&mut b, 7, &r);
            b
        };
        let clear = run(Default::default());
        assert_eq!((clear[0].quads.len(), clear[0].quads[1].color), (2, [1.0; 4]), "the control: no storm");
        let moderate = run(crate::weather_zones::Sample { sand: 0.5, ..Default::default() });
        assert_eq!(moderate[0].quads.len(), 1, "the low star gone");
        assert!((moderate[0].quads[0].color[3] - 0.5).abs() < 1e-3, "overhead at half: {:?}", moderate[0].quads[0].color);
        assert_eq!(moderate[1].quads.len(), 1, "the lightning's left be");
        let heavy = run(crate::weather_zones::Sample { sand: 1.0, ..Default::default() });
        assert_eq!((heavy.len(), heavy[0].texture), (1, 9), "a heavy storm: no stars");
    }

    /// Weather at all of it is every billboard as the raster gave it; below,
    /// fewer drops of rain and of snow (the same ones at each frame: by their
    /// place) and fainter splashes; the stars and the lightning kept whole.
    /// The control: a drop list at half is not the whole list.
    #[test]
    fn weather_keeps_its_share_of_the_drops() {
        let drops: Vec<Quad> = (0..1000).map(|k| Quad { center: [k as f32, 0.0, 0.0], half: [0.1, 0.4], frame: 0, color: [1.0, 1.0, 1.0, 0.5] }).collect();
        let xs = |v: &[Quad]| v.iter().map(|q| q.center[0].to_bits()).collect::<Vec<_>>();
        for k in 0..5 {
            let w = weathered(drops.clone(), k, 100);
            assert_eq!((xs(&w), w.iter().map(|q| q.color[3]).collect::<Vec<_>>()), (xs(&drops), vec![0.5; 1000]), "material {k} at all of it");
        }
        for k in [0, 1] {
            let half = weathered(drops.clone(), k, 50);
            assert!(half.len() > 400 && half.len() < 600, "the control: {}", half.len());
            assert_eq!(xs(&half), xs(&weathered(drops.clone(), k, 50)), "the same drops each frame");
            assert!(weathered(drops.clone(), k, 0).is_empty(), "none at 0");
        }
        let splash = weathered(drops.clone(), 2, 30);
        assert_eq!((splash.len(), splash[0].color[3]), (1000, 0.5 * 0.3), "the splashes fainter");
        for k in [3, 4] {
            assert_eq!(xs(&weathered(drops.clone(), k, 0)), xs(&drops), "the sky's own, kept");
        }
    }

    fn eye() -> Eye<Ee> {
        Eye { position: Vect3::of(25275.0, 60.0, 15766.0), direction: Vect3::of(0.0, 0.0, 1.0) }
    }

    /// A port's sky (`Respawn`'s `SetSky(m_camera, 1)`) changes at once:
    /// the change under way is done at the next step, so the weather the
    /// server sends next fades in from there. The control: the sky the frame
    /// sets (fade 0), which is all a port had: a change faded over 30 s,
    /// behind which that weather waits.
    #[test]
    fn a_ports_sky_is_set_at_once_and_the_weather_after_it_is_not_held() {
        let Some((mut lib, world)) = sky_and_world() else { return };
        let mut now = Weather::new(&mut lib, 0);
        let mut faded = Weather::new(&mut lib, 0);
        assert!(now.atm.initialised, "the sky's sprites are in");
        // a sky none of the profiles here has, shown and last seen, as after
        // a port from afar
        for w in [&mut now, &mut faded] {
            w.atm.p60c = 9;
            w.atm.seen_sky = 9;
        }
        now.take(&mut vec![Atmos::SkyNow, Atmos::Weather(2, false)], &world, &eye(), false);
        assert_eq!(now.atm.p608, F::ONE, "the sky at once");
        assert_eq!(now.atm.p604, 2, "the weather after it is the next change");
        let b = world.grid.as_ref().unwrap().profile_blend(&eye().position);
        faded.atm.set_sky(&b, false);
        faded.set_weather(2, false);
        assert!(faded.atm.p608 > F::ZERO && faded.atm.p608 < F::ONE, "the control: the sky fades");
        assert_eq!((faded.atm.p604, faded.atm.p600), (2, 0), "the control: the weather waits behind it");
    }

    /// The orders go in the messages' order; while another world is still
    /// to be entered a sky's order, and every order after it, waits for it.
    /// The control: with no world to wait for, all of them are taken.
    #[test]
    fn the_orders_after_a_ports_sky_wait_for_its_world() {
        let Some((mut lib, world)) = sky_and_world() else { return };
        let mut w = Weather::new(&mut lib, 0);
        let mut ops = vec![Atmos::Weather(1, true), Atmos::SkyNow, Atmos::Weather(0, false)];
        w.take(&mut ops, &world, &eye(), true);
        assert_eq!(ops, [Atmos::SkyNow, Atmos::Weather(0, false)], "the sky and what follows it wait");
        assert_eq!((w.atm.p600, w.atm.p608), (1, F::ONE), "the weather before it is taken, at once");
        w.take(&mut ops, &world, &eye(), false);
        assert!(ops.is_empty(), "the control: the world entered, all are taken");
        assert_eq!(w.atm.p604, 0, "the last weather is the next change");
    }

    /// A storm run on a made world with no disc: `frame` at `fps` for `secs`
    /// more, `rain` and `sand` sampled, `now` the clock (ms).
    fn blow(w: &mut Weather, world: &mut World<Ee>, now: &mut i64, fps: i64, secs: i64, rain: f32, sand: f32, mut each: impl FnMut(&Weather, f32)) {
        let from = *now;
        for k in 1..=fps * secs {
            *now = from + k * 1000 / fps;
            w.set_regional(Some(crate::weather_zones::Sample { rain, sand, wind: [4.0, 1.0], ..Default::default() }), *now);
            w.frame(world, None, &eye(), &Vect3::of(25275.0, 58.0, 15766.0), *now, 12.0);
            each(w, k as f32 / fps as f32);
        }
    }

    /// With Advanced Weather on, the sand is its own and the dust's strips
    /// are none, nor the game's drops; the control, off: every strip the dust
    /// gives, to the last number, and every drop.
    #[test]
    fn the_sand_is_drawn_once() {
        let _off = crate::tempest::tests::Options::set(0, 100);
        let mut world = crate::tempest::tests::world(Some(40.0));
        let mut w = Weather::new(&mut Library::new(), 0);
        blow(&mut w, &mut world, &mut 0, 30, 3, 0.0, 1.0, |_, _| ());
        let (at, color) = (glam::Vec3::new(25275.0, 60.0, 15766.0), [0.6, 0.5, 0.3]);
        let strips = |w: &Weather| format!("{:?}", w.dust_strips(at, color).iter().map(|s| (s.texture, s.blend, &s.strips, &s.colors)).collect::<Vec<_>>());
        let was = format!("{:?}", w.dust.strips(at.to_array(), color, w.tex[1]).iter().map(|s| (s.texture, s.blend, &s.strips, &s.colors)).collect::<Vec<_>>());
        assert!(was.len() > 1000 && strips(&w) == was, "the control: off, as it was");
        let mut r = Raster::<Ee>::default();
        let b = Billboard { location: Vect3::of(0.0, 0.0, 0.0), frame: 0, width: F::ONE, height: F::ONE, color: vi::particle::Color { r: F::ONE, g: F::ONE, b: F::ONE, a: F::ONE } };
        r.runs = (0..5).map(|k| (k, vec![b; 3])).collect();
        assert_eq!(w.batches(&r, 100).len(), 5);
        for advanced in [1, 2] {
            let _on = crate::tempest::tests::Options::set(advanced, 100);
            assert!(w.dust_strips(at, color).is_empty(), "none at {advanced}");
            // nor are they moved meanwhile, and off again they go on
            let still = format!("{:?}", w.dust.strips(at.to_array(), color, w.tex[1]).iter().map(|s| s.strips.clone()).collect::<Vec<_>>());
            blow(&mut w, &mut world, &mut (3000 * advanced as i64), 30, 1, 0.0, 1.0, |_, _| ());
            assert_eq!(format!("{:?}", w.dust.strips(at.to_array(), color, w.tex[1]).iter().map(|s| s.strips.clone()).collect::<Vec<_>>()), still);
            assert_eq!(w.batches(&r, 100).iter().map(|b| b.texture).collect::<Vec<_>>(), [w.tex[3], w.tex[4]], "the stars and the lightning's patches only");
        }
        assert_eq!(strips(&w), was, "off again");
    }

    /// After the rain the puddles drain over some 75 seconds, the ground damp
    /// under them all that while, and no mist outlasts them, after a long
    /// storm, a light one and a short one alike.
    #[test]
    fn the_puddles_drain_and_the_mist_goes_with_them() {
        let _o = crate::tempest::tests::Options::set(1, 100);
        for (what, rain, secs, least, most) in [("a storm", 1.0, 40, 74.0, 78.0), ("a light rain", 0.15, 60, 30.0, 34.0), ("a short storm", 1.0, 10, 45.0, 49.0), ("a shower", 1.0, 5, 35.0, 40.0)] {
            for fps in [30, 165] {
                let mut world = crate::tempest::tests::world(Some(40.0));
                let mut w = Weather::new(&mut Library::new(), 0);
                let mut now = 0;
                // dry first, so the rain fills the hollows itself
                blow(&mut w, &mut world, &mut now, fps, 1, 0.0, 0.0, |_, _| ());
                blow(&mut w, &mut world, &mut now, fps, secs, rain, 0.0, |_, _| ());
                let (mut pools, mut mist) = (0.0f32, 0.0f32);
                blow(&mut w, &mut world, &mut now, fps, 100, 0.0, 0.0, |w, t| {
                    let Some(s) = w.tempest.storm(&render::View::daylight(glam::Mat4::IDENTITY)) else { return };
                    if s.pools > 0.0 {
                        pools = t;
                        assert!(s.wet > 0.0, "{what}: a puddle on dry ground at {t}");
                    }
                    if s.mist > 0.0 {
                        mist = t;
                    }
                });
                eprintln!("{what} at {fps}: puddles {pools:.1} s, mist {mist:.1} s");
                assert!((least..most).contains(&pools), "{what} at {fps}: puddles {pools} s");
                assert!(mist <= pools + 0.1, "{what} at {fps}: mist {mist} s, puddles {pools} s");
            }
        }
    }

    /// A heavy storm a server ends at once is still a storm for 8 seconds, the
    /// slower the thinner, and what it left on the ground is there after.
    /// The control, the option off: the game's own 2 seconds.
    #[test]
    fn a_storm_that_ends_clears_slowly() {
        for (level, secs) in [(1, 8.0f32), (0, 2.0)] {
            let _o = crate::tempest::tests::Options::set(level, 100);
            for fps in [30, 165] {
                let mut world = crate::tempest::tests::world(Some(40.0));
                let mut w = Weather::new(&mut Library::new(), 0);
                let mut now = 0;
                blow(&mut w, &mut world, &mut now, fps, 30, 1.0, 0.0, |_, _| ());
                let (mut last, mut over) = (1.0f32, 0.0f32);
                blow(&mut w, &mut world, &mut now, fps, 12, 0.0, 0.0, |w, t| {
                    let rain = w.regional.rain;
                    // (heavy, a quarter of it a second at the most; the last of it a twentieth)
                    let most = if level > 0 { 0.2 * (0.25 + last) } else { 0.5 };
                    assert!(last - rain <= (1.0 / fps as f32 + 0.0011) * most + 1e-4, "{fps}: {last} to {rain} in a frame");
                    if rain > 0.0 {
                        over = t;
                    }
                    last = rain;
                });
                assert!((over - secs).abs() < 0.25, "level {level} at {fps}: the rain over after {over} s");
                if level > 0 {
                    let s = w.tempest.storm(&render::View::daylight(glam::Mat4::IDENTITY)).expect("the ground still wet");
                    assert!(s.pools > 0.5 && s.wet > 0.3 && s.rain == 0.0, "{s:?}");
                }
            }
        }
    }

    /// The camera under Freeport's water says so to the storm (`viewer::lit`),
    /// and over it again the storm is back. Needs the disc.
    #[test]
    fn a_camera_under_water_has_no_storm() {
        let _o = crate::tempest::tests::Options::set(1, 100);
        let Some(mut world) = crate::walker::tests::tunaria_round(25275.0, 15766.0) else { return };
        // a place in the water, and the first height over it out of it
        let wet = |world: &World<Ee>, p: glam::Vec3| crate::weather_zones::in_liquid(world.env_flags(&Vect3::of(p.x, p.y, p.z)));
        let under = (0..4000)
            .map(|k| glam::Vec3::new(25_075.0 + (k % 20) as f32 * 20.0, 40.0 + (k / 400) as f32 * 2.0, 15_566.0 + (k / 20 % 20) as f32 * 20.0))
            .find(|&p| wet(&world, p))
            .expect("the sea by Freeport");
        let over = (1..100).map(|k| under + glam::Vec3::Y * k as f32).find(|&p| !wet(&world, p)).unwrap() + glam::Vec3::Y * 3.0;
        let mut w = Weather::new(&mut Library::new(), 0);
        blow(&mut w, &mut world, &mut 0, 30, 2, 1.0, 0.0, |_, _| ());
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 1.5, 0.3, 800.0);
        for (what, at, drawn) in [("over", over, true), ("under", under, false), ("over again", over, true)] {
            let view = glam::camera::rh::view::look_at_mat4(at, at + glam::Vec3::X, glam::Vec3::Y);
            let (v, _) = crate::viewer::lit(proj, view, 12.0, Some((at, &world)), Some(&mut w));
            assert_eq!(w.tempest.storm(&v).is_some(), drawn, "{what} at {at}");
        }
    }
}


// Wet quickly, dry gradually, independent of frame rate. A zone already
// raining on arrival starts wet.
fn surface_water(last: Option<(i64, f32)>, now: i64, rain: f32) -> f32 {
    let Some((then, value)) = last.filter(|&(t, _)| t <= now) else { return rain };
    let seconds = if rain > value { 2.5 } else { 25.0 };
    let step = (now - then) as f32 / (seconds * 1000.0);
    value + (rain - value).clamp(-step, step)
}

#[test]
fn wet_ground_drains_slowly_and_resets_across_time_jumps() {
    assert_eq!(surface_water(None, 0, 1.0), 1.0);
    assert_eq!(surface_water(Some((0, 0.0)), 1250, 1.0), 0.5);
    assert_eq!(surface_water(Some((0, 1.0)), 12500, 0.0), 0.5);
    assert_eq!(surface_water(Some((0, 1.0)), 30000, 0.0), 0.0);
    assert_eq!(surface_water(Some((10, 1.0)), 0, 0.0), 0.0);
}
