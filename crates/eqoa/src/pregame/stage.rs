//! The character screens' 3D: CLIENT's pregame scene as `VIClient::LoadWorld`
//! ("PreGame Load") makes it. ARENA.CSF is a world of its own, one zone of
//! twelve small sets, a race's home each (the lava of Neriak, Erudin's blue
//! marble, a halfling's burrow...): `VIWndCharacterSelect::ShowCharacter` and
//! the creation pages stand the character in its race's set (`VIRaceDef`'s
//! select place) and aim the walk camera at it (`VIWalkCamera::Init`,
//! `SetCameraMode(1)`, the race camera's review framing, `OrbitRight`), the
//! scene lit at 8:00 (`SetTimeOfDay(8.0)`), and render it into the window's
//! viewport (`Viewport(358, 48, 620, 396)`) through `m_camera`: 55 degrees,
//! the viewport's own shape (0.75287354), 0.1 to 900.
//!
//! Here: the arena's zone uploaded once (terrain and the 239 placed actors
//! with their baked lighting, as `scene::zone` builds a zone, but room by
//! room), its collision world for the camera (`VIScene::Collide`), the sky
//! `SetSky` gives the scene
//! (SKY.CSF's dome, sun, corona and moon, as the atmosphere sets them at
//! 8:00 under a clear sky: made once, as nothing in it moves at a fixed
//! hour), and the view a window draws its figure and the arena through
//! (`pregame::Scene`).
//!
//! What of the arena is drawn is `VIScene::Render`'s: `VIWorld::RenderByPortals`
//! finds the camera's room, and a room closed to the sky (flag bit 0 clear) is
//! drawn alone, with what its portals show (`VIZone::RenderRoom`): first its own
//! sprite (`m_p28`, resolved into `m_p1C`), which is one of the zone's terrain
//! patches (drawn through the view's rotation alone because a patch is placed
//! by the pre-translations, relative to the camera), then its actors; a room
//! open to the sky draws the whole world by the frustum. Each race's set is a
//! closed room of its own with no portals, its floor and walls its patch (seven
//! open rooms lie between the sets, with nothing in them), so the camera in a
//! set shows that set. Drawn whole, the other eleven sets showed past the
//! character, all 239 actors and twelve patches a frame (the user, 2026-10-27:
//! "the draw distance is too far in the background of the preview of
//! character, shows the whole arena.esf also FPS really suffers here").

use crate::play::Gpu;
use esf::Library;
use render::GpuModel;
use vi::camera::{Eye, WalkCamera};
use vi::fpu::{Ee, F};
use vi::vect::Vect3;
use vi::world::World;

/// `m_camera` in the character scenes: `LoadWorld`'s second `Init`.
pub const FOV: f32 = 55.0;
pub const ASPECT: f32 = 0.752_873_54;
pub const NEAR: f32 = 0.1;
pub const FAR: f32 = 900.0;
/// `SetTimeOfDay(8.0)`.
pub const HOUR: f32 = 8.0;
/// The viewport the select and creation pages render into.
pub const VIEWPORT: [i32; 4] = [358, 48, 620, 396];

/// The pixels of a `size` target that the viewport `v` (inclusive frame
/// pixels) takes, as `[x, y, w, h]`: exactly those a 2D quad laid over the
/// same frame rectangle covers (its edges `render::ui::SAMPLE_BIAS` up and
/// left, as `render::ui` draws every quad; a pixel covered when its centre
/// is inside), so a piece of the 2D layer drawn over the viewport hides all
/// of the 3D under it. Truncating the edges instead gave the 3D a column (and
/// a row) the 2D did not cover in a window scaled by a fraction: character
/// select's plate over the view showed a line of the arena at its left side
/// (1062x780, F3 20261023-142644): the frame is drawn 4:3 at any window
/// shape, so its pixels are almost never whole window pixels.
pub fn viewport_pixels(size: (u32, u32), v: [i32; 4]) -> [u32; 4] {
    let b = render::ui::SAMPLE_BIAS;
    let lo = render::ui::window_from_frame(size, [v[0] as f32 - b, v[1] as f32 - b]);
    let hi = render::ui::window_from_frame(size, [(v[2] + 1) as f32 - b, (v[3] + 1) as f32 - b]);
    let px = |e: f32, n: u32| (e - 0.5).ceil().clamp(0.0, n as f32) as u32;
    let (x, y) = (px(lo[0], size.0), px(lo[1], size.1));
    [x, y, px(hi[0], size.0).saturating_sub(x), px(hi[1], size.1).saturating_sub(y)]
}

pub struct Stage {
    /// the arena's collision (the camera's) and its clock
    pub world: World<Ee>,
    /// `m_walkCam`
    pub cam: WalkCamera<Ee>,
    /// the eye the frame is drawn from (`Turn`)
    pub eye: Eye<Ee>,
    turn: Turn,
    /// the arena's zone on the GPU (`Arena`)
    arena: Arena,
    /// the sky's models, drawn through the view's rotation alone
    sky: Vec<GpuModel>,
    /// the arena's particles (its braziers' flames), made at the first frame
    particles: Option<crate::particles::Particles>,
    /// their billboards this frame (`particles_frame`)
    pub fx: Vec<render::billboard::Batch>,
}

/// The camera's turn round its subject, kept on the console's frames as the
/// walk is (`walker::Kept`), whatever the display's rate: each console frame
/// steps the camera by the game clock's step (`console_step`), with the push
/// the page last gave it, and each frame drawn shows it as far on its way to
/// the next as the clock is. Stepped once a frame of the game's (30 a second,
/// each on whichever of the display's frames was due) and drawn from there
/// until the next, the view turned 30 times a second at any rate (Live
/// petition 8106: "The character select screen is capped at 30 fps").
#[derive(Default)]
struct Turn {
    /// `OrbitRight`'s push asked for since the last `process`, and the one
    /// the console's frames take until the next
    asked: f32,
    push: f32,
    /// the console frames' first time (ms; None: to begin at the next frame),
    /// and the frames stepped from it
    origin: Option<i64>,
    frames: i64,
    /// the eye of the last console frame, and of the next
    from: Eye<Ee>,
    to: Eye<Ee>,
}

/// The arena on the GPU, room by room, and the terrain patches no room owns.
#[derive(Default)]
struct Arena {
    rooms: Vec<RoomModels>,
    unowned: Vec<GpuModel>,
}

/// A room's own sprite, its terrain patch, when its DictID names one
/// (`VIScene::ReplaceProxyRooms`), and its actors.
#[derive(Default)]
struct RoomModels {
    own: Vec<GpuModel>,
    actors: Vec<GpuModel>,
}

impl Stage {
    /// The arena out of the pregame's library (ARENA.CSF, read with
    /// CLIENT's files). None when it is not there.
    pub fn new(lib: &Library, g: &mut Gpu) -> Option<Stage> {
        let f = lib.file_named("ARENA.CSF")?;
        let mut world = World::<Ee>::load(lib, f)?;
        let arena = arena(lib, f, &world, g)?;
        let mut cam = WalkCamera::<Ee>::default();
        let eye = cam.init(Vect3::of(0.0, 0.0, 0.0), Vect3::of(0.0, 0.0, 0.0), &mut world);
        let sky = sky(lib, &mut world, &eye, g).unwrap_or_default();
        Some(Stage { world, cam, eye, turn: Turn::default(), arena, sky, particles: None, fx: Vec::new() })
    }

    /// The arena and the sky uploaded again in the art drawn now (F9: the
    /// 2002 disc's sky), the camera and the collision kept where they are.
    pub fn remake(&mut self, lib: &Library, g: &mut Gpu) {
        if let Some(arena) = lib.file_named("ARENA.CSF").and_then(|f| arena(lib, f, &self.world, g)) {
            self.arena = arena;
        }
        let eye = self.eye;
        self.sky = sky(lib, &mut self.world, &eye, g).unwrap_or_default();
    }

    /// `m_walkCam->Init(at, hpr, camera, scene)` and `SetCameraMode(1)`:
    /// the camera's subject at `at`, facing `hpr`.
    pub fn aim(&mut self, at: [f32; 3], hpr: [f32; 3]) {
        self.eye = self.cam.init(Vect3::of(at[0], at[1], at[2]), Vect3::of(hpr[0], hpr[1], hpr[2]), &mut self.world);
        self.cam.set_camera_mode(1);
        self.turn = Turn::default();
    }

    /// `OrbitRight(t)`: the camera's turn round its subject, the push of the
    /// frame `process` takes next.
    pub fn orbit(&mut self, t: f32) {
        self.turn.asked = t;
    }

    /// `VIWalkCamera::Process`, after whatever the window set (the race
    /// camera's framing, `OrbitRight`): the eye this frame.
    pub fn process(&mut self, now: i64) {
        self.turn.push = std::mem::take(&mut self.turn.asked);
        self.turn_to(now, true);
    }

    /// A frame of the display's between two of the game's (`frames.rs`), at
    /// `now`: the camera on its way (`Turn`).
    pub fn between(&mut self, now: i64) {
        self.turn_to(now, false);
    }

    /// The camera at `now` (`Turn`): the console frames come since stepped,
    /// and the eye put on its way to the next. `set`: the window may have set
    /// the camera since (its framing, its angle), which shows at once. After
    /// a stall, or the page not drawn for a while, the frames begin again
    /// from now: no burst to catch up.
    fn turn_to(&mut self, now: i64, set: bool) {
        use crate::walker::{CONSOLE_FRAME_MS, console_step};
        let come = |origin: i64| ((now - origin) as f64 / CONSOLE_FRAME_MS).floor() as i64;
        let mut set = set;
        if !self.turn.origin.is_some_and(|o| (0..=8).contains(&(come(o) - self.turn.frames))) {
            (self.turn.origin, self.turn.frames) = (Some(now), 0);
            set = true;
        }
        let origin = self.turn.origin.unwrap_or(now);
        let due = come(origin);
        if set && due == self.turn.frames {
            // on no time gone by: the camera placed as it was set
            self.turn.from = self.cam.process(&mut self.world);
        }
        let push = F::<Ee>::new(self.turn.push);
        while self.turn.frames < due {
            self.turn.frames += 1;
            self.cam.orbit_right(push);
            self.world.time += console_step(self.turn.frames);
            self.turn.from = self.cam.process(&mut self.world);
            set = true;
        }
        if set {
            // the next console frame, on a copy
            let (mut next, at) = (self.cam, self.world.time);
            next.orbit_right(push);
            self.world.time = at + console_step(due + 1);
            self.turn.to = next.process(&mut self.world);
            self.world.time = at;
        }
        let t = ((now - origin) as f64 / CONSOLE_FRAME_MS - due as f64).clamp(0.0, 1.0);
        let (from, to) = (self.turn.from, self.turn.to);
        let on = |a: Vect3<Ee>, b: Vect3<Ee>| {
            let (a, b) = (a.to_array(), b.to_array());
            let c = [0, 1, 2].map(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t) as f32);
            Vect3::of(c[0], c[1], c[2])
        };
        self.eye = Eye { position: on(from.position, to.position), direction: on(from.direction, to.direction) };
    }

    /// The view the window's viewport shows: `m_camera` (55 degrees, the
    /// viewport's shape) at the walk camera's eye, the 8:00 lights.
    pub fn view(&self) -> render::View {
        let eye = glam::Vec3::from(self.eye.position.to_array());
        let sky_proj = glam::camera::rh::proj::directx::perspective(FOV.to_radians(), ASPECT, NEAR, FAR);
        let (view, proj) = self.camera();
        let tod = vi::tod::TimeOfDay::<Ee>::new();
        let hour = F::new(HOUR);
        let (amb, sun, dir) = tod.lights(hour, F::ZERO);
        let rgb = |c: [F<Ee>; 3]| glam::Vec3::new(c[0].0, c[1].0, c[2].0);
        let mut v = render::View {
            view_proj: proj * view,
            camera: Some((proj, view)),
            eye,
            sun_dir: glam::Vec3::from(dir.to_array()),
            sun: rgb(sun),
            ambient: rgb(amb),
            fog: None,
            point: None,
            clear: glam::Vec3::ZERO,
            sky_view_proj: None,
            sky_fog: 0.0,
            storm_fog: 0.0,
            lights: None,
        };
        // the fog and the sky's colour as the terrain profiles under the eye
        // blend them, where the arena has a profile grid
        if let Some(grid) = self.world.grid.as_ref() {
            let b = grid.profile_blend(&self.eye.position);
            let fog = tod.fog(hour, F::ZERO, &b, self.world.env_flags(&self.eye.position), &sun);
            v.fog = Some((fog.near.0, fog.far.0, glam::Vec3::new(fog.color[0].0, fog.color[1].0, fog.color[2].0)));
            let c = tod.sky(hour, F::ZERO, &b);
            v.clear = glam::Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) / 255.0;
        }
        if !self.sky.is_empty() {
            let mut rot = view;
            rot.w_axis = glam::Vec4::W;
            v.sky_view_proj = Some(sky_proj * rot);
        }
        // the character select's sky is the game's, whatever the world's was
        render::skyglow::set_look(None);
        v
    }

    /// The view and the projection `view` composes (the billboards take
    /// them apart): `m_camera` at the walk camera's eye, its far plane the
    /// terrain profiles' at the eye (`SetFarPlane`) where the arena has a
    /// profile grid.
    pub fn camera(&self) -> (glam::Mat4, glam::Mat4) {
        let eye = glam::Vec3::from(self.eye.position.to_array());
        let dir = glam::Vec3::from(self.eye.direction.to_array());
        let sky_proj = glam::camera::rh::proj::directx::perspective(FOV.to_radians(), ASPECT, NEAR, FAR);
        let far = self.world.grid.as_ref().map_or(FAR, |g| g.far_plane(&self.eye.position).0);
        let proj = crate::fog::with_far(sky_proj, far);
        let view = glam::camera::rh::view::look_to_mat4(eye, dir.normalize_or(glam::Vec3::Z), glam::Vec3::Y);
        (view, proj)
    }

    /// The arena's particles one frame at `now` (`VIParticleSprite::Raster`
    /// for each placed in an actor drawn, then `VIParticleSystem::Render`):
    /// the flames on its sets' braziers. Those of the room drawn alone
    /// (`room_alone`) when there is one, as `RenderByPortals` rasters its
    /// actors alone; with the camera in an open room, all of them.
    pub fn particles_frame(&mut self, lib: &Library, now: i64) {
        let (view, proj) = self.camera();
        let eye = glam::Vec3::from(self.eye.position.to_array());
        let room = self.room_alone().and_then(|r| self.world.zones.first()?.rooms.get(r)).map(|r| r.actors.clone());
        let ps = self.particles.get_or_insert_with(|| crate::particles::Particles::new(&self.world, now));
        self.fx = ps.frame_where(&self.world, lib, eye, proj * view, now, |a| room.as_ref().is_none_or(|r| r.contains(&a)));
    }

    /// `room_alone` at the camera's eye.
    pub fn room_alone(&self) -> Option<usize> {
        room_alone(&self.world, &self.eye.position)
    }

    /// What is drawn of the stage this frame: the sky, then the camera's
    /// room, its patch and its actors, when it is drawn alone (`room_alone`),
    /// else every room's and the patches no room owns.
    pub fn models(&self) -> std::vec::IntoIter<&GpuModel> {
        let mut out: Vec<&GpuModel> = self.sky.iter().collect();
        match self.room_alone().and_then(|r| self.arena.rooms.get(r)) {
            Some(r) => out.extend(r.own.iter().chain(&r.actors)),
            None => {
                out.extend(&self.arena.unowned);
                out.extend(self.arena.rooms.iter().flat_map(|r| r.own.iter().chain(&r.actors)));
            }
        }
        out.into_iter()
    }
}

/// The room `VIWorld::RenderByPortals` draws alone with the camera at `at`:
/// its room, when it is closed to the sky and has no portals to draw through
/// (the arena's sets have none); None, the whole arena by the frustum.
fn room_alone(world: &World<Ee>, at: &Vect3<Ee>) -> Option<usize> {
    let (z, leaf) = world.find_leaf(at)?;
    let zone = world.zones.get(z)?;
    let room = usize::try_from(zone.leaves.get(leaf)?.0).ok()?;
    let r = zone.rooms.get(room)?;
    (r.flags & 1 == 0 && r.portals == 0).then_some(room)
}

/// The arena's zone (file `f`) on the GPU, with its baked lighting: each of
/// `world`'s rooms (the zone's, in order) with its own patch and its actors,
/// and the patches no room owns.
fn arena(lib: &Library, f: usize, world: &World<Ee>, g: &mut Gpu) -> Option<Arena> {
    let zone = *lib.file(f).zones().first()?;
    let textures = render::library_textures(lib);
    let mut upload = |s: &crate::scene::Scene| -> Vec<GpuModel> {
        s.parts
            .iter()
            .zip(&s.statics)
            .map(|((m, mats), st)| {
                let gm = g.renderer.upload(g.device, g.queue, m, mats, &textures);
                g.renderer.set_static_lights(g.queue, &gm, st);
                gm
            })
            .collect()
    };
    let rooms = world.zones.first().map(|z| z.rooms.as_slice()).unwrap_or_default();
    let owned: Vec<i32> = rooms.iter().map(|r| r.sprite_id as i32).filter(|&id| id != 0).collect();
    let rooms = rooms
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let id = r.sprite_id as i32;
            let own = if id != 0 { upload(&crate::scene::patches(lib, f, zone, &|p| p == id)) } else { Vec::new() };
            RoomModels { own, actors: upload(&crate::scene::room(lib, f, zone, k as i32)) }
        })
        .collect();
    let unowned = upload(&crate::scene::patches(lib, f, zone, &|p| !owned.contains(&p)));
    Some(Arena { rooms, unowned })
}

/// The scene's sky at 8:00 (`VIScene::SetSky`, the atmosphere's `SetSky`,
/// `Update` and `SetupTimeOfDaySky` once): SKY.CSF's sprites on the GPU with
/// their palettes and placements as `sky::update` sets them in play. SKY.CSF
/// and FX.CSF are CLIENT's pregame files; their bytes are parsed again into
/// a library of the sky's own (the atmosphere takes one to own).
fn sky(lib: &Library, world: &mut World<Ee>, eye: &Eye<Ee>, g: &mut Gpu) -> Option<Vec<GpuModel>> {
    // in the art drawn: the 2002 disc's copies where they stand in
    let parse = |name: &str| lib.file_named(name).and_then(|f| esf::Container::parse(lib.file(f).data.clone()).ok());
    let mut l = Library::new();
    l.add(crate::sky::FILE, parse("SKY.CSF")?);
    if let Some(fx) = parse("FX.CSF") {
        l.add("DATA2/FX.CSF", fx);
    }
    let mut wx = crate::weather::Weather::new(&mut l, 0);
    wx.frame(world, None, eye, &eye.position, 0, HOUR); // no regional weather here: no roof probed
    if let Some(grid) = world.grid.as_ref() {
        let b = grid.profile_blend(&eye.position);
        let c = vi::tod::TimeOfDay::<Ee>::new().sky(F::new(HOUR), F::ZERO, &b);
        wx.sky_colour(c, vi::tod::lavastorm_weight(&b));
    }
    let a = &wx.atm;
    let frame = crate::sky::SkyFrame {
        plane: a.p618,
        lights: a.p618 == 0 && a.overcast != 0,
        storm: 0.0,
        rot: vi::atmosphere::SkyRotations { sun: a.sky_rot, corona: a.corona_rot, moon: a.moon_rot },
        pals: (0..5).map(|k| a.pals.get(&k).cloned().unwrap_or_default()).collect(),
    };
    let mut models = Vec::new();
    let at = crate::sky::upload(g.renderer, g.device, g.queue, &l, &mut models)?;
    let textures = render::library_textures(&l);
    crate::sky::update(g.renderer, g.device, g.queue, &mut models, at, &frame, &textures);
    Some(models)
}

#[cfg(test)]
mod viewport_tests {
    use super::*;

    /// The viewport takes the pixels a 2D quad over the same frame rectangle
    /// covers, no more and no fewer, at whole and fractional scales alike:
    /// each pixel's centre against the quad's edges as `render::ui` places
    /// them (`(p - SAMPLE_BIAS) * scale` past the frame's corner). The
    /// control: the truncated edges the client had leave the 3D a column the
    /// quad does not cover at 1062x780 (Bird's window).
    #[test]
    fn the_viewport_is_what_a_quad_over_it_covers() {
        let span = |size: (u32, u32), axis: usize| {
            let b = render::ui::SAMPLE_BIAS;
            let lo = render::ui::window_from_frame(size, [VIEWPORT[0] as f32 - b, VIEWPORT[1] as f32 - b])[axis];
            let hi = render::ui::window_from_frame(size, [(VIEWPORT[2] + 1) as f32 - b, (VIEWPORT[3] + 1) as f32 - b])[axis];
            (lo, hi)
        };
        let agrees = |size: (u32, u32), vp: [u32; 4]| {
            (0..2).all(|axis| {
                let (lo, hi) = span(size, axis);
                let n = if axis == 0 { size.0 } else { size.1 };
                (0..n).all(|c| {
                    let quad = (c as f32 + 0.5) >= lo && (c as f32 + 0.5) < hi;
                    let view = c >= vp[axis] && c < vp[axis] + vp[axis + 2];
                    quad == view
                })
            })
        };
        for size in [(640, 448), (1280, 896), (1062, 780), (1280, 720), (960, 720), (1737, 1010), (2560, 1417), (1918, 1078)] {
            assert!(agrees(size, viewport_pixels(size, VIEWPORT)), "{size:?}");
        }
        // the control: the edges truncated, unbiased
        let truncated = |size: (u32, u32)| {
            let a = render::ui::window_from_frame(size, [VIEWPORT[0] as f32, VIEWPORT[1] as f32]);
            let b = render::ui::window_from_frame(size, [(VIEWPORT[2] + 1) as f32, (VIEWPORT[3] + 1) as f32]);
            let (x, y) = (a[0] as u32, a[1] as u32);
            [x, y, b[0] as u32 - x, b[1] as u32 - y]
        };
        assert!(!agrees((1062, 780), truncated((1062, 780))), "truncation leaves the 3D a line the quad misses");
    }
}

#[cfg(test)]
mod room_tests {
    use super::*;

    /// ARENA.CSF off the disc, and its world; None without `run/eqoa.iso`.
    fn arena() -> Option<(Library, usize, World<Ee>)> {
        let iso = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        if !iso.exists() {
            eprintln!("SKIP: no run/eqoa.iso");
            return None;
        }
        let mut lib = Library::new();
        let f = lib.add("ARENA.CSF", esf::Container::open(iso::Iso::open(&iso).ok()?.read("DATA2/ARENA.CSF").ok()?).ok()?);
        let w = World::<Ee>::load(&lib, f)?;
        Some((lib, f, w))
    }

    /// The arena's rooms as `ParseZoneRoom` reads them: a closed room with no
    /// portals for each of the twelve sets, its own sprite a terrain patch of
    /// the zone and its floor; seven open rooms between them with nothing in
    /// them.
    #[test]
    fn the_arena_is_twelve_closed_sets() {
        let Some((lib, f, w)) = arena() else { return };
        let rooms = &w.zones[0].rooms;
        assert_eq!(rooms.len(), 19);
        let closed: Vec<usize> = (0..19).filter(|&k| rooms[k].flags & 1 == 0).collect();
        assert_eq!(closed, [0, 2, 3, 5, 6, 9, 10, 12, 13, 14, 15, 17]);
        assert!(rooms.iter().all(|r| r.portals == 0));
        let zone = *lib.file(f).zones().first().unwrap();
        for (k, r) in rooms.iter().enumerate() {
            let own = crate::scene::patches(&lib, f, zone, &|p| p == r.sprite_id as i32);
            assert_eq!(own.parts.len(), closed.contains(&k) as usize, "room {k}: its own patch");
            let open = !closed.contains(&k);
            assert_eq!(crate::scene::room(&lib, f, zone, k as i32).parts.is_empty(), open || k == 10 || k == 12 || k == 17, "room {k}: its actors");
        }
        // every patch is a set's: none is left for the frustum alone
        let owned: Vec<i32> = rooms.iter().map(|r| r.sprite_id as i32).filter(|&i| i != 0).collect();
        assert!(crate::scene::patches(&lib, f, zone, &|p| !owned.contains(&p)).parts.is_empty());
        assert_eq!(crate::scene::patches(&lib, f, zone, &|_| true).parts.len(), 1, "the control: all twelve, one model");
    }

    /// The camera in a set (the dark elf's, where character select puts it)
    /// draws that room alone; in an open room between the sets, or off the
    /// arena, everything (the control: the old stage drew everything always).
    #[test]
    fn the_camera_in_a_set_draws_that_set_alone() {
        let Some((_, _, w)) = arena() else { return };
        assert_eq!(room_alone(&w, &Vect3::of(-14.0, 1.63, 1.8)), Some(9), "Neriak's set");
        // room 1 is open (bit 0): its box spans x 0..19, z 6..19 with room 0's
        // closed one inside it, x 7..19
        let open = (0..20).map(|i| Vect3::of(0.5 + i as f32 * 0.3, 1.0, 12.0)).find(|v| w.find_leaf(v).is_some_and(|(z, l)| w.zones[z].rooms[w.zones[z].leaves[l].0 as usize].flags & 1 == 1));
        let open = open.expect("a spot in an open room");
        assert_eq!(room_alone(&w, &open), None);
        assert_eq!(room_alone(&w, &Vect3::of(5000.0, 1.0, 5000.0)), None, "off the arena");
    }

    /// Character select's camera turns round the character at the display's
    /// rate: drawn at 165 frames a second for two seconds, the eye moves on
    /// every frame, as far as the clock did (`Turn`; Live petition 8106: "The
    /// character select screen is capped at 30 fps"), and the game's own
    /// frames are to the bit what they are with nothing drawn between them.
    /// The control: with nothing between, four frames in five stand still.
    #[test]
    fn the_select_camera_turns_on_every_frame_drawn() {
        let Some((_, _, world)) = arena() else { return };
        let stage = |world: World<Ee>| {
            let mut st = Stage { world, cam: WalkCamera::default(), eye: Eye::default(), turn: Turn::default(), arena: Arena::default(), sky: Vec::new(), particles: None, fx: Vec::new() };
            // the dark elf's set
            st.aim([-14.0, 0.0, 1.8], [0.0; 3]);
            st.cam.min_orbit_distance = F::new(0.5);
            st.cam.max_orbit_distance = F::new(25.0);
            st.cam.min_collision_dist = F::new(3.5);
            st
        };
        // the eye of each frame drawn, with its time and whether it is the game's
        let run = |mut st: Stage, between: bool| {
            let mut clock = crate::frames::Frames::default();
            let mut out = Vec::new();
            for i in 0..330 {
                let ms = i as f64 * 1000.0 / 165.0;
                let game = clock.due(ms);
                if game {
                    super::super::client::create::frame_camera(&mut st, [1.1, 1.7, 0.2, 3.0]);
                    st.orbit(0.3);
                    st.process(ms as i64);
                } else if between {
                    st.between(ms as i64);
                }
                out.push((ms as i64, game, st.eye.position.to_array(), st.eye.direction.to_array()));
            }
            out
        };
        // how far round the character each frame turned it, and in how long,
        // past the first half second, the turn up to its speed (by the angle:
        // the set's wall takes the eye nearer on the way)
        let moves = |f: &[(i64, bool, [f32; 3], [f32; 3])]| -> Vec<(f32, f32)> {
            let round = |e: [f32; 3]| (e[0] + 14.0).atan2(e[2] - 1.8);
            f.windows(2).skip(82).map(|w| (round(w[1].2) - round(w[0].2), (w[1].0 - w[0].0) as f32)).collect()
        };
        let Some((_, _, again)) = arena() else { return };
        let (old, new) = (run(stage(again), false), run(stage(world), true));
        let game = |f: &[(i64, bool, [f32; 3], [f32; 3])]| f.iter().filter(|f| f.1).map(|f| (f.2.map(f32::to_bits), f.3.map(f32::to_bits))).collect::<Vec<_>>();
        assert_eq!(game(&old), game(&new), "the game's frames are as they were");
        let still = moves(&old).iter().filter(|m| m.0 == 0.0).count();
        assert!(still > 190, "the control: {still} of 247 frames stand still");
        let m = moves(&new);
        let pace = m.iter().map(|m| m.0).sum::<f32>() / m.iter().map(|m| m.1).sum::<f32>();
        assert!(pace > 0.0003, "it turns: {pace} a ms");
        for (i, (d, ms)) in m.iter().enumerate() {
            assert!((d / ms - pace).abs() < pace * 0.2, "frame {i}: {d} in {ms} ms, against {pace} a ms");
        }
    }
}

#[cfg(test)]
mod particle_tests {
    use super::*;
    use vi::world::SpriteKind;

    /// The arena's particles are those of the room drawn: a set's braziers
    /// (a particle sprite placed in an actor of its room, alone or a group's
    /// member) burn when its room is the one drawn alone, as
    /// `RenderByPortals` rasters a closed room's actors and no other's; a
    /// room drawn with none of them shows none. The control: every actor
    /// drawn shows them too. Needs `run/eqoa.iso` (ARENA.CSF).
    #[test]
    fn the_arenas_braziers_burn_in_the_room_drawn() {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Ok(mut iso) = iso::Iso::open(&path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let mut lib = Library::new();
        lib.add("ARENA.CSF", esf::Container::open(iso.read("DATA2/ARENA.CSF").unwrap()).unwrap());
        let world = World::<Ee>::load(&lib, 0).expect("the arena");
        let burns = |k: usize| match &world.actors[k].sprite.map(|s| &world.sprites[s].kind) {
            Some(SpriteKind::Particle { def: Some(_), .. }) => true,
            Some(SpriteKind::Group(m)) => m.iter().any(|&(ms, ..)| matches!(world.sprites[ms].kind, SpriteKind::Particle { def: Some(_), .. })),
            _ => false,
        };
        let rooms = &world.zones[0].rooms;
        let lit = rooms.iter().position(|r| r.actors.iter().any(|&a| burns(a))).expect("a set with a brazier");
        let dark = rooms.iter().position(|r| !r.actors.iter().any(|&a| burns(a))).expect("a room without one");
        let brazier = *rooms[lit].actors.iter().find(|&&a| burns(a)).unwrap();
        // the camera at the brazier, seeing everything
        let at = world.actors[brazier].location;
        let eye = glam::Vec3::new(at.x.0, at.y.0, at.z.0);
        // a box of 1e5 a side: x and y to [-1, 1], z to [0, 1]
        let all = glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.0, 0.5)) * glam::Mat4::from_scale(glam::Vec3::new(1e-5, 1e-5, 0.5e-5));
        let quads = |room: Option<usize>| {
            let mut p = crate::particles::Particles::new(&world, 0);
            let mut out = 0;
            for t in (33..1500).step_by(33) {
                out = p.frame_where(&world, &lib, eye, all, t, |a| room.is_none_or(|r| rooms[r].actors.contains(&a))).iter().map(|b| b.quads.len()).sum::<usize>();
            }
            out
        };
        assert!(quads(Some(lit)) > 0, "the set's braziers burn");
        assert_eq!(quads(Some(dark)), 0, "a room without one");
        assert!(quads(None) > 0, "the control: everything drawn");
    }
}
