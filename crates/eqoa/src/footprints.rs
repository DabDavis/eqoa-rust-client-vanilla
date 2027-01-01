//! Footprints (Extended > Graphics > Characters, `footprints` in `client.opt`,
//! **off by default**, the owner's of 2026-12-16 on Heirloom ticket 4788): not
//! the game's. On, a character walking on sand or snow leaves prints: at each
//! footfall a small dark decal on the ground under the foot, turned as the body
//! faces, the left foot's and the right's mirrored, whole for `WHOLE_MS` and
//! faded out by `LIFE_MS`, `MOST` of them at the most (the oldest go first, the
//! last `GOING` of them fading by their place). Drawing only: nothing is sent,
//! and the walk and the collision are as they were. With the row off nothing
//! here runs.
//!
//! Who: the player, the other players and the creatures within `feet::NEAR` of
//! the eye, on two legs (`feet::legs_of`), on a floor, out of any liquid, alive,
//! drawn, their skins not hidden by invisibility; never a Wisp. Who may is said
//! where the body is posed (`Walker::treads`, `Puppet::treads`).
//!
//! When: the feet's lead on each other along the way the body moves goes up and
//! down once a stride, and turns as the foot in front comes down (`Gait::step`);
//! its print is where it was once it came down no further (`Coming`), for in a
//! bounding run (a dwarf's, a gnome's, a halfling's, a troll's, an ogre's) it is
//! still well over the ground as its lead turns. It needs no clip's timing, so it
//! holds for every body, gait and direction, and for Feet on Slopes on or off.
//!
//! Where: the terrain's own triangles (`Land`), as the zone draws them: the
//! decal is the foot's rectangle cut to the triangles under it, so it lies on
//! the ground over every crease. A floor over the terrain (a plaza, a dock, a
//! bridge) takes no print: the walk's floor query has to meet the terrain there.
//!
//! What is sand and what is snow. The terrain's base texture is a painting of
//! the land, a quarter of a zone (1,000 units) in 256 texels a side, so one
//! texture holds a beach, the grass behind it and the sea: its DictID alone does
//! not say what is under a foot. So it is two questions. Which paintings have
//! sand or snow (`SNOW`, `SAND`, `DUNES`) was decided by looking: the example
//! `ground_sheet` writes out every texture that is the base layer of walkable
//! terrain in the disc's six worlds (1,137 of them, by the ground they cover),
//! and each was looked at, with the doubtful ones seen in their zone; names and
//! colours alone were not gone by (pale rock, marble, ice and dirt roads are
//! near in colour, and are not in the lists). Then the painting's own colour at
//! the foot (`Kind::takes`), whose bounds were checked by drawing what they take
//! of every listed painting: a rock, a pool, a tuft of scrub or the ice in the
//! snow takes no print.
//!
//! The print's picture is made here (`picture`); nothing of a game's is in it.

use crate::feet::{Legs, legs_of};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, HashMap, VecDeque};
use render::wgpu;
use vi::csprite::CSprite;
use vi::fpu::Ee;
use vi::geom::Matrix44;
use vi::vect::Vect3;
use vi::world::World;

/// The most prints there are.
pub const MOST: usize = 320;
/// How many of the oldest fade by their place once there are nearly `MOST`.
pub const GOING: usize = 48;
/// How long a print is whole, and how long until it is gone (ms).
pub const WHOLE_MS: i64 = 14_000;
pub const LIFE_MS: i64 = 30_000;
/// A zone this near the player has its sand and snow found.
const REACH: f32 = 64.0;
/// Terrain patches read a frame while a zone's are being found.
const PATCHES_A_FRAME: usize = 4;
/// The side of a cell of the triangles' grid.
const CELL: f32 = 16.0;
/// How far over the ground a print lies.
const LIFT: f32 = 0.02;

/// The ground paintings with snow on them, sorted: the frozen north's whole zones,
/// the snow line down the mountains south of them, the peaks with a white cap,
/// the Plane of Sky's snowy isles, and three tiles of snow.
pub const SNOW: [u32; 80] = [
    0x037BDB00, 0x076E83D6, 0x07FF79FC, 0x0C89CCFB, 0x0F750214, 0x10F7B1AA, 0x110D6BF7, 0x198D304D, 0x1E12C50A, 0x1E17834C,
    0x228567FB, 0x229B2248, 0x2FA07B5B, 0x2FA5399D, 0x3428D899, 0x3B9E60B1, 0x3C2F56D7, 0x412E31AC, 0x4132EFEE, 0x45B68EEA,
    0x48F1CE90, 0x4A3C23A7, 0x4D2C1702, 0x4DBD0D28, 0x52BBE7FD, 0x57D73122, 0x5B535C61, 0x5BC9D9F8, 0x69602931, 0x6964E773,
    0x6D579049, 0x76658244, 0x7AEDDF82, 0x7AF29DC4, 0x7EE5469A, 0x877CBAFE, 0x87F33895, 0x8C7B95D3, 0x8C805415, 0x8FF9B6D3,
    0x95130A37, 0x958987CE, 0x990A714F, 0x9980EEE6, 0x9E094C24, 0xA6A0C088, 0xA7173E1F, 0xA78D67D2, 0xAA93695E, 0xAA9827A0,
    0xAB0EA537, 0xB41C9732, 0xB4370FC1, 0xB8A4F470, 0xB8BAAEBD, 0xC13C68D4, 0xC1B2E66B, 0xC5AA4D83, 0xC5C4C612, 0xCA32AAC1,
    0xCA48650E, 0xD2CA1F25, 0xD3409CBC, 0xD73803D4, 0xE0606E5E, 0xE457D576, 0xE4CE530D, 0xE4E40D5A, 0xEC599572, 0xED93D9FE,
    0xEDDC4508, 0xF19EDF09, 0xF1EE24AF, 0xF5E0CD85, 0xF5E58BC7, 0xF65C095E, 0xF671C3AB, 0xFDE74BC3, 0xFF21904F, 0xFF69FB59,
];

/// The ground paintings with sand on them, sorted: the deserts', and the coasts
/// whose only tan is their beach (a coast painted with a road of the same tan is
/// left out: a road takes no print).
pub const SAND: [u32; 123] = [
    0x00BFBDAF, 0x03F7102B, 0x0842F7ED, 0x0857448B, 0x08BE33C6, 0x09CDAFAA, 0x0A5BDFAE, 0x0BF41893, 0x1096EE60, 0x11012780,
    0x1584C67C, 0x19E9B91E, 0x1B5B65FB, 0x1D81CEE4, 0x1ED44755, 0x220EE3B6, 0x2224A4B1, 0x228EDDD1, 0x266F1816, 0x27127CCD,
    0x2B776F6F, 0x2CE91C4C, 0x30206EC8, 0x32262EE8, 0x339C9A07, 0x3417D5E0, 0x341C9422, 0x37FCCE67, 0x38A0331E, 0x3CEC1AE0,
    0x3D00677E, 0x43B3E539, 0x452A5058, 0x45A58C31, 0x48B77E50, 0x498A84B8, 0x4E384253, 0x4F447452, 0x533BDB6A, 0x55419B8A,
    0x56B806A9, 0x5B183B09, 0x5BE45287, 0x5E2DC40E, 0x60D22AA3, 0x61A9EF4D, 0x64C991BB, 0x66CF51DB, 0x6FBB7A5F, 0x7153AEF5,
    0x71BC7C3D, 0x725FE0F4, 0x7332E75C, 0x7337A59E, 0x7A5CE95C, 0x7A61A0F0, 0x7D73930F, 0x7EE9FE2E, 0x814930B0, 0x816AFA27,
    0x82E16546, 0x834A328E, 0x83ED9745, 0x84C09DAD, 0x84C55BEF, 0x8F014960, 0x9077B47F, 0x90E081C7, 0x92D6E701, 0x92F8B078,
    0x94D7E8DF, 0x999B6775, 0x9B699D23, 0x9E893F91, 0xA08EFFB1, 0xA26E3818, 0xA6659F30, 0xA99CF1AC, 0xAB135CCB, 0xABE3194E,
    0xACF75374, 0xAF0AC3E3, 0xB016F5E2, 0xB21CB602, 0xB3FBEE69, 0xB8A9AC04, 0xBCA1131C, 0xBCF593C6, 0xBD09E064, 0xBD70CF9F,
    0xBE01C5C5, 0xBE804B83, 0xBE8509C5, 0xC1F92CDD, 0xC589A4BA, 0xC8C0F736, 0xCA376255, 0xCC169ABC, 0xCCB85E4E, 0xCE9796B5,
    0xCEFE85F0, 0xCF8F7C16, 0xD00E01D4, 0xD012C016, 0xD7527C63, 0xDBC518A6, 0xDDA4510D, 0xDE46149F, 0xE0254D06, 0xE08C3C41,
    0xE11D3267, 0xE8CA71B9, 0xEBDC63D8, 0xED52CEF7, 0xED63D1B0, 0xF19EB6B9, 0xF1B30357, 0xF2AAE8B8, 0xF6CE4C7C, 0xF7307D75,
    0xF83FF959, 0xFD6A1A29, 0xFF73712F,
];

/// The orange sand of Odus' desert, sorted.
pub const DUNES: [u32; 13] = [
    0x2766FD77, 0x38F4B3C8, 0x4A826A19, 0x5C10206A, 0x72B4619E, 0x844217EF, 0xA259EB7A, 0xA75D8491, 0xB3E7A1CB, 0xB478ADD9,
    0xC606642A, 0xD7941A7B, 0xE921D0CC,
];

/// What the ground is, where it takes a print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Snow,
    Sand,
    Dune,
}

impl Kind {
    /// The painting's, by its DictID; `None` for every other texture.
    pub fn of(texture: i32) -> Option<Kind> {
        let t = texture as u32;
        let has = |l: &[u32]| l.binary_search(&t).is_ok();
        if has(&SNOW) {
            Some(Kind::Snow)
        } else if has(&SAND) {
            Some(Kind::Sand)
        } else if has(&DUNES) {
            Some(Kind::Dune)
        } else {
            None
        }
    }

    /// Whether the painting's colour at a place is its sand or snow.
    pub fn takes(self, [r, g, b]: [i32; 3]) -> bool {
        match self {
            // white, never warmer than it is blue: pale rock is
            Kind::Snow => r.min(g).min(b) >= 205 && b >= r,
            // tan: not green, not the brown of scrub and rock
            Kind::Sand => r >= 120 && g - b >= 22 && r - g >= 8 && g * 100 >= r * 74 && r - b <= 115,
            Kind::Dune => r >= 130 && g >= 92 && g - b >= 28 && r - g >= 20 && g * 100 >= r * 62 && r - b <= 125,
        }
    }

    /// How dark a fresh print is on it.
    fn alpha(self) -> f32 {
        match self {
            Kind::Snow => 0.36,
            Kind::Sand | Kind::Dune => 0.42,
        }
    }
}

/// One of the terrain's triangles whose painting has sand or snow.
#[derive(Clone, Copy, Debug)]
struct Tri {
    p: [Vec3; 3],
    /// its UVs, the layer's transform applied
    uv: [Vec2; 3],
    n: Vec3,
    texture: i32,
    wrap: i32,
    kind: Kind,
}

impl Tri {
    /// The place's height on the triangle and its weights, if it is over it.
    fn at(&self, at: Vec2) -> Option<(f32, [f32; 3])> {
        let [a, b, c] = self.p.map(|p| p.xz());
        let d = (b - a).perp_dot(c - a);
        if d.abs() < 1e-6 {
            return None;
        }
        let v = (at - a).perp_dot(c - a) / d;
        let w = (b - a).perp_dot(at - a) / d;
        let u = 1.0 - v - w;
        (u >= -1e-4 && v >= -1e-4 && w >= -1e-4).then(|| (u * self.p[0].y + v * self.p[1].y + w * self.p[2].y, [u, v, w]))
    }

    fn height(&self, at: Vec2) -> f32 {
        self.p[0].y - (self.n.x * (at.x - self.p[0].x) + self.n.z * (at.y - self.p[0].z)) / self.n.y
    }
}

fn cell(v: f32) -> i32 {
    (v / CELL).floor() as i32
}

/// A zone's sand and snow: those of its terrain's triangles, by the cells they
/// are over.
#[derive(Default)]
struct Land {
    tris: Vec<Tri>,
    cells: HashMap<(i32, i32), Vec<u32>>,
}

impl Land {
    /// The triangles of `m` (terrain) whose base is a painting listed.
    fn add(&mut self, m: &esf::Model) {
        for b in &m.batches {
            let Some(l) = b.layers.first().filter(|l| l.blend == 0) else { continue };
            let Some(kind) = Kind::of(l.texture) else { continue };
            for t in b.indices.chunks_exact(3) {
                let ids = [0, 1, 2].map(|k| t[k] as usize);
                self.push(ids.map(|i| Vec3::from(m.pos[i])), ids.map(|i| Vec2::from(l.apply_uv(m.uv[i]))), l.texture, l.wrap, kind);
            }
        }
    }

    fn push(&mut self, p: [Vec3; 3], uv: [Vec2; 3], texture: i32, wrap: i32, kind: Kind) {
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        // ground that is walked on, facing up
        if !n.is_finite() || n.y < 0.5 {
            return;
        }
        let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        let k = self.tris.len() as u32;
        self.tris.push(Tri { p, uv, n, texture, wrap, kind });
        for x in cell(lo.x)..=cell(hi.x) {
            for z in cell(lo.z)..=cell(hi.z) {
                self.cells.entry((x, z)).or_default().push(k);
            }
        }
    }

    /// The triangles over the cells a box across the ground touches, each once.
    fn near(&self, at: Vec2, r: f32) -> Vec<&Tri> {
        let mut ids: Vec<u32> = Vec::new();
        for x in cell(at.x - r)..=cell(at.x + r) {
            for z in cell(at.y - r)..=cell(at.y + r) {
                ids.extend(self.cells.get(&(x, z)).into_iter().flatten());
            }
        }
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|k| &self.tris[k as usize]).collect()
    }
}

/// A zone being read, `PATCHES_A_FRAME` patches at a time.
struct Zone {
    file: usize,
    /// the patches still to read, and the zone's pre-translations
    todo: Vec<esf::NodeId>,
    pre: Vec<[f32; 3]>,
    land: Land,
}

/// A painting's own colours.
struct Painting {
    w: i32,
    h: i32,
    rgba: Vec<u8>,
}

impl Painting {
    /// The colour at `uv`, between the four texels round it.
    fn at(&self, uv: Vec2, wrap: i32) -> [i32; 3] {
        let fold = |v: f32| match wrap {
            0 => v - v.floor(),
            3 => {
                let m = v.rem_euclid(2.0);
                if m > 1.0 { 2.0 - m } else { m }
            }
            _ => v.clamp(0.0, 1.0),
        };
        let (x, y) = (fold(uv.x) * self.w as f32 - 0.5, fold(uv.y) * self.h as f32 - 0.5);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let side = |v: i32, n: i32| if wrap == 0 { v.rem_euclid(n) } else { v.clamp(0, n - 1) };
        let texel = |dx: i32, dy: i32, c: usize| {
            let (tx, ty) = (side(x.floor() as i32 + dx, self.w), side(y.floor() as i32 + dy, self.h));
            self.rgba[(ty * self.w + tx) as usize * 4 + c] as f32
        };
        [0, 1, 2].map(|c| {
            let top = texel(0, 0, c) * (1.0 - fx) + texel(1, 0, c) * fx;
            let bottom = texel(0, 1, c) * (1.0 - fx) + texel(1, 1, c) * fx;
            (top * (1.0 - fy) + bottom * fy).round() as i32
        })
    }
}

/// How one body's feet pass each other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Gait {
    /// which foot's lead is growing (+1 the first's, -1 the second's, 0 not
    /// known yet), and the farthest it has come
    toward: f32,
    far: f32,
}

impl Gait {
    /// One frame: `lead` the first foot's lead on the second along the way the
    /// body moves. The foot that has just come down, if one has: its lead was
    /// the greatest, and has gone back by `back`. A lead under `least` is no
    /// stride.
    fn step(&mut self, lead: f32, back: f32, least: f32) -> Option<usize> {
        if self.toward == 0.0 {
            // the first frames: which way it goes, from where it was
            if self.far == 0.0 {
                self.far = lead;
            } else if (lead - self.far).abs() > back {
                self.toward = (lead - self.far).signum();
                self.far = lead;
            }
            return None;
        }
        if (lead - self.far) * self.toward > 0.0 {
            self.far = lead;
            return None;
        }
        if (self.far - lead) * self.toward < back {
            return None;
        }
        let (foot, reached) = (if self.toward > 0.0 { 0 } else { 1 }, self.far * self.toward);
        *self = Gait { toward: -self.toward, far: lead };
        (reached > least).then_some(foot)
    }
}

/// A foot where it is in one frame: its ankle and toe, the way the body faces,
/// and its side of it (+1 or -1).
#[derive(Clone, Copy, Debug)]
struct Tread {
    ankle: Vec3,
    toe: Vec3,
    face: Vec2,
    side: f32,
}

impl Tread {
    fn sole(&self) -> f32 {
        self.ankle.y.min(self.toe.y)
    }
}

/// A foot that has not come lower by its leg's `LOWER` for this long is down (ms).
const DOWN_MS: i64 = 40;
const LOWER: f32 = 0.01;
/// One this much of its leg over the lowest it was has been down.
const LIFTED: f32 = 0.03;

/// A foot coming down, its lead on the other having turned: how low it has come,
/// since when, and where it was then, by its height in the world and by its
/// height over the body's own place. Either tells that it is down: on a hill the
/// one goes on changing under a foot that is down, or the other does, by whether
/// the legs are fitted to the slope (`feet`) and by whether it is up or down it.
#[derive(Clone, Copy, Debug)]
struct Coming {
    foot: usize,
    low: [(f32, i64, Tread); 2],
}

impl Coming {
    fn new(foot: usize, tread: Tread, body: f32, now: i64) -> Self {
        Coming { foot, low: [tread.sole(), tread.sole() - body].map(|h| (h, now, tread)) }
    }

    /// A frame later the foot is at `tread`, the body's place `body` high: where
    /// it came down, once it has.
    fn step(&mut self, tread: Tread, body: f32, leg: f32, now: i64) -> Option<Tread> {
        let mut down = None;
        for (low, h) in self.low.iter_mut().zip([tread.sole(), tread.sole() - body]) {
            if h < low.0 - LOWER * leg {
                *low = (h, now, tread);
            } else if h > low.0 + LIFTED * leg || now - low.1 >= DOWN_MS {
                down = down.or(Some(low.2));
            }
        }
        down
    }
}

/// One body, from frame to frame.
#[derive(Default)]
struct Body {
    key: Option<(usize, usize)>,
    legs: Option<Legs>,
    gait: Gait,
    coming: Option<Coming>,
    last: Option<(Vec3, i64)>,
    /// its way across the ground (units a second), smoothed
    way: Vec2,
    /// where each foot's last print is
    trod: [Option<Vec3>; 2],
    seen: u64,
}

/// A body past this far in one frame was put there: no stride.
const JUMPED: f32 = 4.0;

/// A print on the ground.
struct Print {
    at: Vec3,
    born: i64,
    alpha: f32,
    /// its triangles' corners from `at`, with the picture's UVs
    verts: Vec<(Vec3, Vec2)>,
}

/// The prints, and what they need to be laid.
#[derive(Default)]
pub struct Footprints {
    /// the scene they are in (`World::serial`), and its file
    world: Option<(u64, usize)>,
    zones: BTreeMap<usize, Zone>,
    paintings: HashMap<i32, Option<Painting>>,
    bodies: HashMap<u32, Body>,
    prints: VecDeque<Print>,
    frame: u64,
    now: i64,
    verts: Vec<render::shadow::Vertex>,
    /// something is on the GPU to be cleared when there is nothing to draw
    drawn: bool,
}

fn v3(v: &Vect3<Ee>) -> Vec3 {
    Vec3::new(v.x.0, v.y.0, v.z.0)
}

impl Footprints {
    /// A frame begins at `now` (ms) with the player at `at`: the sand and snow
    /// of the zones round it found, a few patches a frame, and those left
    /// behind let go. False with the row off, and nothing done.
    pub fn begin(&mut self, lib: &esf::Library, world: &World<Ee>, file: usize, at: Vec3, now: i64) -> bool {
        if !crate::settings::client().footprints {
            return false;
        }
        if self.world != Some((world.serial, file)) {
            *self = Footprints { world: Some((world.serial, file)), drawn: self.drawn, ..Default::default() };
        }
        self.frame += 1;
        self.now = now;
        let eye = Vect3::of(at.x, at.y, at.z);
        let near = |z: usize| world.loaded.get(z) == Some(&true) && world.zone_bounds[z].distance_squared(&eye).0 < REACH * REACH;
        self.zones.retain(|&z, _| near(z));
        for z in (0..world.zone_bounds.len()).filter(|&z| near(z)) {
            let Some((zf, zn)) = lib.zone(file, z) else { continue };
            // the same zone off another file (the 2002 art): read again
            if self.zones.get(&z).is_some_and(|k| k.file == zf) {
                continue;
            }
            let c = lib.file(zf);
            self.zones.insert(z, Zone { file: zf, todo: c.terrain_patches(zn), pre: c.pre_translations(zn), land: Land::default() });
        }
        if let Some(z) = self.zones.values_mut().find(|z| !z.todo.is_empty()) {
            let some = z.todo.split_off(z.todo.len().saturating_sub(PATCHES_A_FRAME));
            if let Some(m) = lib.file(z.file).build_terrain(&some, &z.pre) {
                z.land.add(&m);
            }
        }
        true
    }

    /// The walker's own character, as it was last posed: the player's.
    pub fn walker(&mut self, w: &mut crate::walker::Walker, can: bool, lib: &esf::Library) {
        let actor = w.actor();
        let can = can && w.treads;
        let Some(cs) = w.sprite.as_mut() else { return };
        let m = cs.h.calc_trans_about_center(&actor, &w.anims);
        self.body(u32::MAX, cs, &m, v3(&actor.m[3].xyz()), can, lib, &mut w.scene);
    }

    /// One posed body: its feet under its model matrix `m`, standing at `at`,
    /// a print laid where one has come down. `can`: it treads the ground (the
    /// module's doc).
    pub fn body(&mut self, id: u32, cs: &CSprite<Ee>, m: &Matrix44<Ee>, at: Vec3, can: bool, lib: &esf::Library, world: &mut World<Ee>) {
        let (now, frame) = (self.now, self.frame);
        let b = self.bodies.entry(id).or_default();
        b.seen = frame;
        let key = (cs.h.nodes.as_ptr() as usize, cs.h.nodes.len());
        if b.key != Some(key) {
            *b = Body { key: Some(key), legs: legs_of(cs), seen: frame, ..Default::default() };
        }
        let Some(legs) = b.legs else { return };
        let Some((was, then)) = b.last.replace((at, now)) else { return };
        let dt = (now - then) as f32 / 1000.0;
        let moved = (at - was).xz();
        if !can || !(0.0..0.5).contains(&dt) || moved.length() > JUMPED {
            (b.gait, b.coming) = Default::default();
            b.way = Vec2::ZERO;
            return;
        }
        if dt == 0.0 {
            return;
        }
        b.way = b.way.lerp(moved / dt, (dt / 0.1).min(1.0));
        let up = Vec3::new(m.m[1].x.0, m.m[1].y.0, m.m[1].z.0).length();
        let leg = legs.hip_y * up;
        if b.way.length() < 0.6 * leg {
            (b.gait, b.coming) = Default::default();
            return;
        }
        let node = |i: usize| v3(&m.mul_point(&cs.h.nodes[i].world.m[3].xyz()));
        let feet = legs.chain.map(|c| (node(c[2]), node(c[3])));
        let way = b.way.normalize();
        let lead = ((feet[0].0 + feet[0].1 - feet[1].0 - feet[1].1) * 0.5).xz().dot(way);
        let face = Vec2::new(m.m[2].x.0, m.m[2].z.0).normalize_or(way);
        // the first chain's side of the body, so the print's inside is
        // towards the other foot
        let across = Vec2::new(face.y, -face.x);
        let tread = |foot: usize| {
            let (ankle, toe) = feet[foot];
            Tread { ankle, toe, face, side: if (ankle - feet[1 - foot].0).xz().dot(across) >= 0.0 { 1.0 } else { -1.0 } }
        };
        let turned = b.gait.step(lead, 0.06 * leg, 0.12 * leg);
        let mut down = b.coming.as_mut().and_then(|c| c.step(tread(c.foot), at.y, leg, now).map(|t| (c.foot, t)));
        if down.is_some() {
            b.coming = None;
        }
        if let Some(foot) = turned {
            // the other's turn already: the one before has been down
            down = down.or(b.coming.map(|c| (c.foot, c.low[0].2)));
            b.coming = Some(Coming::new(foot, tread(foot), at.y, now));
        }
        let Some((foot, Tread { ankle, toe, face, side })) = down else { return };
        if b.trod[foot].is_some_and(|p| p.distance(ankle) < 0.3 * leg) {
            return;
        }
        let long = ((toe - ankle).xz().length() * 2.1).clamp(0.3 * leg, 0.5 * leg);
        let middle = (ankle.xz() + toe.xz()) * 0.5;
        if let Some(p) = self.lay(middle, ankle.y.min(toe.y), leg, face, side, long, lib, world) {
            self.prints.push_back(p);
            if self.prints.len() > MOST {
                self.prints.pop_front();
            }
            if let Some(b) = self.bodies.get_mut(&id) {
                b.trod[foot] = Some(ankle);
            }
        }
    }

    /// The print of a foot at `at` whose lowest node is at `sole`, on a leg
    /// `leg` long, facing `face`, `side` +1 or -1 its side of the body, `long`
    /// from heel to toe; `None` where the ground takes none.
    #[allow(clippy::too_many_arguments)]
    fn lay(&mut self, at: Vec2, sole: f32, leg: f32, face: Vec2, side: f32, long: f32, lib: &esf::Library, world: &mut World<Ee>) -> Option<Print> {
        // turned a little out, as feet are
        let face = Vec2::from_angle(0.1 * side * -1.0).rotate(face);
        let half = Vec2::new(long * 0.22, long * 0.5);
        let near: Vec<&Tri> = self.zones.values().flat_map(|z| z.land.near(at, long)).collect();
        // the ground under its middle: the nearest the sole, within a step of it
        let (y, tri, w) = near
            .iter()
            .filter_map(|t| t.at(at).map(|(y, w)| (y, *t, w)))
            .filter(|(y, t, _)| {
                // down a hill the foot in front is still over the ground it
                // is coming down on, by its reach times the slope
                let slope = t.n.xz().length() / t.n.y * 0.6 * leg;
                (sole - y) > -0.35 * leg - slope && (sole - y) < 0.35 * leg + slope
            })
            .min_by(|a, b| (a.0 - sole).abs().total_cmp(&(b.0 - sole).abs()))?;
        let painting = self
            .paintings
            .entry(tri.texture)
            .or_insert_with(|| lib.surface(tri.texture).and_then(|(c, s)| s.decode(&c.data)).map(|i| Painting { w: i.width as i32, h: i.height as i32, rgba: i.rgba }))
            .as_ref()?;
        let uv = tri.uv[0] * w[0] + tri.uv[1] * w[1] + tri.uv[2] * w[2];
        if !tri.kind.takes(painting.at(uv, tri.wrap)) {
            return None;
        }
        // under water, or under a floor that is not the terrain's
        if crate::weather_zones::in_liquid(world.env_flags(&Vect3::of(at.x, y + 0.08, at.y))) {
            return None;
        }
        let (floor, _) = crate::feet::world_ground(world)(at.x, at.y, y + 0.9 * leg, y - 0.5)?;
        if (floor - y).abs() > 0.06 {
            return None;
        }
        let verts = decal(&near, at, y, face, side, half);
        (!verts.is_empty()).then(|| Print { at: Vec3::new(at.x, y, at.y), born: self.now, alpha: tri.kind.alpha(), verts })
    }

    /// The frame's prints relative to `eye`, the old ones let go, and the
    /// bodies not seen this frame forgotten.
    pub fn finish(&mut self, eye: Vec3) {
        let (now, frame) = (self.now, self.frame);
        self.bodies.retain(|_, b| b.seen == frame);
        self.prints.retain(|p| fade(now - p.born, 0) > 0.0);
        self.verts.clear();
        let n = self.prints.len();
        for (k, p) in self.prints.iter().enumerate() {
            let alpha = p.alpha * fade(now - p.born, n - 1 - k);
            let at = (p.at.as_dvec3() - eye.as_dvec3()).as_vec3();
            self.verts.extend(p.verts.iter().map(|(v, uv)| render::shadow::Vertex { at: (at + *v).to_array(), uv: uv.to_array(), alpha }));
        }
    }

    /// `finish`'s prints to the GPU, under `proj`, the view's eye `eye` and
    /// the game's camera at `game_eye` (the Z bias: `shadows`).
    pub fn upload(&mut self, renderer: &mut render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, proj: &glam::Mat4, eye: Vec3, game_eye: Vec3) {
        if self.verts.is_empty() && !self.drawn {
            return;
        }
        self.drawn = !self.verts.is_empty();
        let far = proj.w_axis.z / (proj.z_axis.z + 1.0);
        let k = render::shadow::z_bias_reciprocal(vi::shadow::Z_BIAS, crate::shadows::GAME_NEAR, far);
        let bias = render::shadow::Bias { clip_z: proj.w_axis.z, k, behind: eye.distance(game_eye) };
        renderer.set_footprints(device, queue, &picture, &self.verts, eye, bias);
    }

    /// Every print and all that was found let go (the row turned off). Nothing
    /// at all when there was nothing.
    pub fn clear(&mut self, renderer: &mut render::Renderer) {
        if self.world.is_some() {
            *self = Footprints::default();
            renderer.clear_footprints();
        }
    }

    pub fn describe(&self) -> String {
        format!(
            "footprints: {} prints, {} triangles; {} bodies; {} zones near, {} triangles of sand and snow, {} patches to read",
            self.prints.len(),
            self.verts.len() / 3,
            self.bodies.len(),
            self.zones.len(),
            self.zones.values().map(|z| z.land.tris.len()).sum::<usize>(),
            self.zones.values().map(|z| z.todo.len()).sum::<usize>()
        )
    }
}

/// How much of a print is left `age` ms after it was laid, with `newer` laid
/// since: whole, then fading to nothing at `LIFE_MS`; the oldest of nearly
/// `MOST` by their place.
pub fn fade(age: i64, newer: usize) -> f32 {
    let time = 1.0 - (age - WHOLE_MS) as f32 / (LIFE_MS - WHOLE_MS) as f32;
    let place = MOST.saturating_sub(newer) as f32 / GOING as f32;
    time.min(place).clamp(0.0, 1.0)
}

/// The print's rectangle (`half` its half width and length) about `at`, cut to
/// each of `near`'s triangles within a step of `y`, laid `LIFT` over them:
/// three corners a triangle, from (at, y), with the picture's UVs, its U the
/// other way round for the other side's foot. In the winding the shadows'
/// pipeline takes for its front.
fn decal(near: &[&Tri], at: Vec2, y: f32, face: Vec2, side: f32, half: Vec2) -> Vec<(Vec3, Vec2)> {
    let across = Vec2::new(face.y, -face.x);
    let origin = Vec3::new(at.x, y, at.y);
    let mut out = Vec::new();
    for t in near {
        let mut poly: Vec<Vec2> = t.p.iter().map(|p| Vec2::new((p.xz() - at).dot(across), (p.xz() - at).dot(face))).collect();
        for (axis, sign) in [(Vec2::X, 1.0), (Vec2::X, -1.0), (Vec2::Y, 1.0), (Vec2::Y, -1.0)] {
            let edge = half.dot(axis);
            let d = |p: Vec2| edge - sign * p.dot(axis);
            let mut cut = Vec::with_capacity(poly.len() + 1);
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                if d(a) >= 0.0 {
                    cut.push(a);
                }
                if (d(a) >= 0.0) != (d(b) >= 0.0) {
                    cut.push(a.lerp(b, d(a) / (d(a) - d(b))));
                }
            }
            poly = cut;
            if poly.len() < 3 {
                break;
            }
        }
        if poly.len() < 3 {
            continue;
        }
        let place = |p: Vec2| {
            let w = at + across * p.x + face * p.y;
            let uv = Vec2::new(0.5 + 0.5 * side * p.x / half.x, 0.5 - 0.5 * p.y / half.y);
            (Vec3::new(w.x, t.height(w), w.y) + t.n * LIFT - origin, uv)
        };
        let c: Vec<(Vec3, Vec2)> = poly.into_iter().map(place).collect();
        // another floor over or under this one
        if c.iter().any(|(p, _)| p.y.abs() > 1.5 * half.y + LIFT) {
            continue;
        }
        for i in 2..c.len() {
            out.extend([c[0], c[i], c[i - 1]]);
        }
    }
    out
}

/// The picture's sides: a print is about two and a half times as long as wide.
const WIDE: u32 = 64;
const LONG: u32 = 128;

/// A right boot's print from over it, its toe at the top, made here: a sole and
/// a heel with the arch between them, narrower on the inside, pressed deepest
/// at the rim, with a soft edge. Black, its alpha how deep: it darkens the
/// ground whatever the light on it. The base and every level under it.
pub fn picture() -> Vec<esf::Image> {
    // how far inside an ellipse a place is (1 at its middle, 0 on it)
    let inside = |p: Vec2, c: Vec2, r: Vec2| 1.0 - ((p - c) / r).length();
    let depth = |p: Vec2| {
        let sole = inside(p, Vec2::new(0.02, -0.40), Vec2::new(0.74, 0.50));
        let toe = inside(p, Vec2::new(-0.08, -0.60), Vec2::new(0.62, 0.36));
        let heel = inside(p, Vec2::new(0.06, 0.62), Vec2::new(0.54, 0.31));
        // the arch: the outside edge of the foot, joining the two
        let arch = inside(p, Vec2::new(0.18, 0.12), Vec2::new(0.46, 0.66));
        let d = sole.max(toe).max(heel).max(arch * 0.8);
        let edge = (d / 0.16).clamp(0.0, 1.0);
        let edge = edge * edge * (3.0 - 2.0 * edge);
        // shallower in the middle than under the rim
        edge * (1.0 - 0.28 * ((d - 0.2) / 0.5).clamp(0.0, 1.0))
    };
    let mut levels = Vec::new();
    let (mut w, mut h) = (WIDE, LONG);
    let mut a: Vec<f32> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| depth(Vec2::new((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, (y as f32 + 0.5) / h as f32 * 2.0 - 1.0))).collect();
    loop {
        levels.push(esf::Image { width: w, height: h, rgba: a.iter().flat_map(|&a| [0, 0, 0, (a * 255.0).round() as u8]).collect(), alpha: true });
        if w == 1 || h == 1 {
            return levels;
        }
        let (nw, nh) = (w / 2, h / 2);
        a = (0..nh).flat_map(|y| (0..nw).map(move |x| (x, y))).map(|(x, y)| [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| a[((y * 2 + dy) * w + x * 2 + dx) as usize]).sum::<f32>() / 4.0).collect();
        (w, h) = (nw, nh);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vi::character::{AnimCache, load_csprite};
    use vi::csprite::Rand;
    use vi::fpu::F;
    use vi::hsprite::AnimScene;

    /// The lists: sorted (they are searched so), no painting twice or in two.
    #[test]
    fn the_lists_are_sorted_and_apart() {
        let all: Vec<u32> = [&SNOW[..], &SAND, &DUNES].concat();
        for l in [&SNOW[..], &SAND, &DUNES] {
            assert!(l.windows(2).all(|w| w[0] < w[1]));
        }
        assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), all.len());
        assert_eq!(Kind::of(SNOW[3] as i32), Some(Kind::Snow));
        assert_eq!(Kind::of(SAND[3] as i32), Some(Kind::Sand));
        assert_eq!(Kind::of(DUNES[3] as i32), Some(Kind::Dune));
        assert_eq!(Kind::of(0x3397_E273), None, "the control: a painting of grass");
        assert_eq!(Kind::of(0), None);
    }

    /// The painting's colour under the foot: sand and snow taken, and what is
    /// painted among them not.
    #[test]
    fn the_colour_takes_sand_and_snow_alone() {
        assert!(Kind::Sand.takes([169, 154, 100]), "Ro's sand");
        assert!(Kind::Snow.takes([228, 244, 246]), "the north's snow");
        assert!(Kind::Dune.takes([141, 106, 70]), "Odus' desert");
        for (k, c, what) in [
            (Kind::Sand, [82, 101, 72], "grass"),
            (Kind::Sand, [120, 80, 45], "scrub"),
            (Kind::Sand, [150, 146, 140], "rock"),
            (Kind::Sand, [20, 50, 100], "the sea"),
            (Kind::Snow, [90, 130, 135], "ice"),
            (Kind::Snow, [215, 208, 200], "pale rock"),
            (Kind::Snow, [75, 65, 65], "rock"),
            (Kind::Dune, [109, 89, 62], "rock"),
        ] {
            assert!(!k.takes(c), "{k:?} takes {what}");
        }
    }

    /// A print is whole, then fades to nothing, and the oldest of too many by
    /// their place. The control: the newest of many is whole.
    #[test]
    fn a_print_fades_by_its_age_and_its_place() {
        assert_eq!(fade(0, 0), 1.0);
        assert_eq!(fade(WHOLE_MS, 0), 1.0);
        let half = fade((WHOLE_MS + LIFE_MS) / 2, 0);
        assert!((half - 0.5).abs() < 1e-3, "{half}");
        assert_eq!(fade(LIFE_MS, 0), 0.0);
        assert_eq!(fade(LIFE_MS * 9, 0), 0.0);
        assert_eq!(fade(0, MOST - GOING), 1.0);
        assert!((fade(0, MOST - GOING / 2) - 0.5).abs() < 1e-3);
        assert_eq!(fade(0, MOST), 0.0);
    }

    /// The feet's lead as a walk's: each foot's plant once a stride, in turn.
    /// The controls: a body that stands, and one that shuffles, plant none.
    #[test]
    fn a_stride_plants_each_foot_once() {
        let walk = |reach: f32| {
            let mut g = Gait::default();
            (0..400).filter_map(|k| g.step(reach * (k as f32 * 0.016 * std::f32::consts::TAU).sin(), 0.06, 0.12).map(|f| (k, f))).collect::<Vec<_>>()
        };
        let plants = walk(1.0);
        // 6.4 strides, two plants each, less the one still ahead
        assert!((12..=13).contains(&plants.len()), "{plants:?}");
        assert!(plants.windows(2).all(|w| w[0].1 != w[1].1), "in turn");
        // the first foot's just past its farthest forward, a quarter in
        let first = plants.iter().find(|p| p.1 == 0).unwrap().0 as f32 * 0.016;
        assert!((0.25..0.33).contains(&first.fract()), "{first}");
        assert_eq!(walk(0.0), []);
        assert_eq!(walk(0.1), [], "a shuffle");
    }

    fn land(tris: &[[[f32; 3]; 3]]) -> Land {
        let mut l = Land::default();
        for t in tris {
            l.push(t.map(Vec3::from), [Vec2::ZERO; 3], SAND[0] as i32, 0, Kind::Sand);
        }
        l
    }

    /// A print over a crease lies on both sides of it, whole; over an edge of
    /// the sand it is cut there; off the sand there is none.
    #[test]
    fn a_print_lies_on_the_ground_as_drawn() {
        // a ridge along z at x 0, falling 1 in 2 each way
        let ridge = land(&[
            [[0.0, 10.0, -50.0], [0.0, 10.0, 50.0], [50.0, -15.0, -50.0]],
            [[-50.0, -15.0, -50.0], [0.0, 10.0, 50.0], [0.0, 10.0, -50.0]],
        ]);
        assert_eq!(ridge.tris.len(), 2, "both face up");
        let half = Vec2::new(0.2, 0.5);
        let at = Vec2::ZERO;
        let of = |at: Vec2, side: f32| decal(&ridge.near(at, 1.0), at, 10.0, Vec2::Y, side, half);
        let area = |v: &[(Vec3, Vec2)]| v.chunks(3).map(|t| (t[1].0.xz() - t[0].0.xz()).perp_dot(t[2].0.xz() - t[0].0.xz()).abs() / 2.0).sum::<f32>();
        let d = of(at, 1.0);
        assert!((area(&d) - 0.4).abs() < 1e-4, "{}", area(&d));
        for (p, uv) in &d {
            let over = p.y + p.x.abs() * 0.5;
            assert!(over > 0.0 && over < LIFT * 1.5, "{p} is {over} over the ridge");
            assert!((-1e-4..=1.0001).contains(&uv.x) && (-1e-4..=1.0001).contains(&uv.y), "{uv}");
        }
        // the toe (towards +z, the way it faces) is the picture's top, and the
        // other foot's is the same the other way round
        let toe = d.iter().max_by(|a, b| a.0.z.total_cmp(&b.0.z)).unwrap();
        assert!(toe.1.y < 1e-3, "{toe:?}");
        for ((p, a), (q, b)) in d.iter().zip(&of(at, -1.0)) {
            assert!(p == q && (a.x + b.x - 1.0).abs() < 1e-5 && a.y == b.y);
        }
        // the sand's edge, half the print over it
        let edge = Vec2::new(-25.0, 0.0);
        let cut = decal(&ridge.near(edge, 1.0), edge, -2.5, Vec2::Y, 1.0, half);
        assert!((area(&cut) - 0.2).abs() < 0.02, "{}", area(&cut));
        assert!(decal(&ridge.near(Vec2::new(80.0, 0.0), 1.0), Vec2::new(80.0, 0.0), -15.0, Vec2::Y, 1.0, half).is_empty());
    }

    /// The picture: black, clear at its rim, a toe and a heel, its outside not
    /// its inside, and every level to the last.
    #[test]
    fn the_picture_is_a_boots_print() {
        let l = picture();
        assert_eq!((l[0].width, l[0].height, l.len()), (WIDE, LONG, 7));
        assert!(l.iter().all(|l| l.rgba.len() == (l.width * l.height * 4) as usize));
        let a = |x: u32, y: u32| l[0].rgba[((y * WIDE + x) * 4 + 3) as usize];
        assert!(l[0].rgba.chunks(4).all(|p| p[..3] == [0, 0, 0]));
        assert!((0..WIDE).all(|x| a(x, 0) == 0 && a(x, LONG - 1) == 0) && (0..LONG).all(|y| a(0, y) == 0 && a(WIDE - 1, y) == 0));
        assert!(a(32, 34) > 150 && a(33, 104) > 150, "sole and heel");
        let (inside, outside): (u32, u32) = ((0..32).map(|x| a(x, 74) as u32).sum(), (32..64).map(|x| a(x, 74) as u32).sum());
        assert!(outside > inside * 2, "the arch: {inside} {outside}");
    }

    /// The disc's world round (x, z), as the game streams it.
    fn world(x: f32, z: f32) -> Option<(esf::Library, World<Ee>, usize)> {
        let iso_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let Ok(mut disc) = iso::Iso::open(&iso_path) else {
            eprintln!("SKIP: no run/eqoa.iso");
            return None;
        };
        let mut lib = esf::Library::new();
        lib.add("CHAR.ESF", esf::Container::open(disc.read("CHAR.ESF").unwrap()).unwrap());
        let f = lib.add("TUNARIA.ESF", crate::stream::open_file(&iso_path, "TUNARIA.ESF").unwrap());
        let mut src = crate::stream::FileZones::open(&iso_path, "TUNARIA.ESF").unwrap();
        crate::stream::fill(&mut lib, f, x, z, &mut src);
        let w = World::load(&lib, f).unwrap();
        Some((lib, w, f))
    }

    /// `bodies` of `model` walking north side by side from (x, z) for `ms`,
    /// on the ground: the prints they leave, and the microseconds a frame took.
    fn walked(x: f32, z: f32, model: u32, bodies: u32, ms: i64, can: bool) -> Option<(Footprints, f64)> {
        let (lib, mut w, file) = world(x, z)?;
        let r = lib.lookup(model as i32).unwrap();
        let mut anims = AnimScene::<Ee>::default();
        let mut rand = Rand(1);
        let mut cs = load_csprite(&lib, r, &mut anims, &mut AnimCache::new(), &mut rand).unwrap();
        cs.set_locomotion(1, &anims, &mut rand);
        let mut f = Footprints::default();
        let at = Vec3::new(x, 0.0, z);
        // the zones' sand and snow found first
        w.zone_bounds.iter_mut().for_each(|b| (b.min.y, b.max.y) = (F::new(-1e4), F::new(1e4)));
        assert!(f.begin(&lib, &w, file, at, 0));
        let (t0, mut reads, mut slowest) = (std::time::Instant::now(), 0, 0.0f64);
        while f.zones.values().any(|z| !z.todo.is_empty()) {
            let t = std::time::Instant::now();
            f.begin(&lib, &w, file, at, 0);
            (reads, slowest) = (reads + 1, slowest.max(t.elapsed().as_secs_f64() * 1e6));
        }
        eprintln!("the ground found in {reads} frames, {:.0} us each, the slowest {slowest:.0}", t0.elapsed().as_secs_f64() * 1e6 / reads.max(1) as f64);
        let (mut spent, mut frames, mut worst) = (std::time::Duration::ZERO, 0, std::time::Duration::ZERO);
        for t in (0..ms).step_by(16) {
            anims.time = t;
            cs.h.process(0, &anims);
            let placed: Vec<_> = (0..bodies)
                .map(|k| {
                    let (x, z) = (x + k as f32 * 0.7, z + t as f32 * 0.003);
                    let y = crate::feet::world_ground(&mut w)(x, z, 400.0, -100.0).map_or(0.0, |g| g.0);
                    let actor = Matrix44::transform(&Vect3::of(0.0, 0.0, 0.0), F::ONE, &Vect3::of(x, y, z));
                    (Vec3::new(x, y, z), cs.h.calc_trans_about_center(&actor, &anims))
                })
                .collect();
            let t0 = std::time::Instant::now();
            f.begin(&lib, &w, file, at, t);
            for (k, (p, m)) in placed.iter().enumerate() {
                f.body(k as u32, &cs, m, *p, can, &lib, &mut w);
            }
            f.finish(at);
            spent += t0.elapsed();
            worst = worst.max(t0.elapsed());
            frames += 1;
        }
        eprintln!("the slowest frame of {bodies}: {worst:.0?}");
        Some((f, spent.as_secs_f64() * 1e6 / frames as f64))
    }

    fn set(on: bool) {
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { footprints: on, ..crate::settings::client() });
    }

    const HUMAN: u32 = 0x70D8_98C6;

    /// On the disc: a human's walk leaves prints in the desert and in the
    /// snow. The controls: none on grass, none by a body that does not tread
    /// the ground, and none by one without two legs.
    #[test]
    fn sand_and_snow_take_prints_and_grass_does_not() {
        set(true);
        let n = |x, z, model, can| walked(x, z, model, 1, 6000, can).map(|(f, _)| (f.prints.len(), f.verts.len()));
        let Some((sand, verts)) = n(22400.0, 20500.0, HUMAN, true) else { return };
        assert!((8..=16).contains(&sand) && verts >= sand * 6, "sand: {sand} prints, {verts} vertices");
        let (snow, _) = n(6887.0, 5826.0, HUMAN, true).unwrap();
        assert!((8..=16).contains(&snow), "snow: {snow} prints");
        assert_eq!(n(9118.0, 9964.0, HUMAN, true).unwrap(), (0, 0), "grass");
        assert_eq!(n(22400.0, 20500.0, HUMAN, false).unwrap(), (0, 0), "in the air, dead, in water, a Wisp, unseen");
        crate::settings::testing::reset(false);
    }

    /// When its step sounds play.
    struct Steps(i64, Vec<i64>);

    impl vi::csprite::SoundSink for Steps {
        fn play(&mut self, _: u32) -> i32 {
            self.1.push(self.0);
            -1
        }
        fn stop(&mut self, _: i32) {}
        fn is_playing(&mut self, _: i32) -> bool {
            false
        }
        fn set_volume(&mut self, _: i32, _: f32) {}
        fn set_pan(&mut self, _: i32, _: f32) {}
        fn set_pitch(&mut self, _: i32, _: i32) {}
        fn rand(&mut self) -> i32 {
            7
        }
    }

    /// On the disc: every race's man and woman leave a print a step, walking and
    /// running, at 240 and 30 frames a second, as many as their own clips' step
    /// sounds. A dwarf, a gnome, a halfling, a troll and an ogre left few of them
    /// running, the fewer the higher the frame rate (Live petition 8132).
    #[test]
    fn every_race_leaves_a_print_a_step_walking_and_running() {
        set(true);
        let Some((lib, mut w, file)) = world(22400.0, 20500.0) else { return };
        w.zone_bounds.iter_mut().for_each(|b| (b.min.y, b.max.y) = (F::new(-1e4), F::new(1e4)));
        let start = Vec3::new(22400.0, 0.0, 20500.0);
        let mut f = Footprints::default();
        f.begin(&lib, &w, file, start, 0);
        while f.zones.values().any(|z| !z.todo.is_empty()) {
            f.begin(&lib, &w, file, start, 0);
        }
        let races: [(&str, u32); 20] = [
            ("human", 0x70D8_98C6), ("human f", 0x0D53_7335), ("elf", 0xD8D5_6FF8), ("elf f", 0xE189_19F7), ("dark elf", 0x7ED8_9DAA),
            ("dark elf f", 0x8C9B_4B39), ("gnome", 0xA99C_6B15), ("gnome f", 0x4C40_84FC), ("dwarf", 0xAA5B_0447), ("dwarf f", 0x350B_FDBE),
            ("troll", 0x4C6F_A532), ("troll f", 0x4DE3_2701), ("barbarian", 0x61CA_3EDF), ("barbarian f", 0xC44A_D516), ("halfling", 0xA3DB_3FE2),
            ("halfling f", 0x8A27_A731), ("erudite", 0x320C_0B47), ("erudite f", 0x4F1A_3CBE), ("ogre", 0x8480_7490), ("ogre f", 0xACC0_0B4F),
        ];
        let mut wrong = Vec::new();
        for (name, id) in races {
            for (gait, speed) in [(1, 2.83f32), (3, 8.65)] {
                for every in [4usize, 33] {
                    let mut anims = AnimScene::<Ee>::default();
                    let mut rand = Rand(1);
                    let mut cs = load_csprite(&lib, lib.lookup(id as i32).unwrap(), &mut anims, &mut AnimCache::new(), &mut rand).unwrap();
                    cs.set_locomotion(gait, &anims, &mut rand);
                    (f.prints, f.bodies) = Default::default();
                    let mut steps = Steps(0, Vec::new());
                    for t in (0..2900i64).step_by(every) {
                        anims.time = t;
                        steps.0 = t;
                        let z = start.z + t as f32 * speed / 1000.0;
                        let y = crate::feet::world_ground(&mut w)(start.x, z, 400.0, -100.0).map_or(0.0, |g| g.0);
                        let at = Vect3::of(start.x, y, z);
                        cs.process_sounds(&at, &Vect3::of(0.0, 0.0, 1.0), &at, Some(&mut steps));
                        cs.h.process(0, &anims);
                        let m = cs.h.calc_trans_about_center(&Matrix44::transform(&Vect3::of(0.0, 0.0, 0.0), F::ONE, &at), &anims);
                        f.begin(&lib, &w, file, start, t);
                        f.body(0, &cs, &m, Vec3::new(start.x, y, z), true, &lib, &mut w);
                    }
                    // past the first stride, whose start is not seen
                    let (laid, heard) = (f.prints.iter().filter(|p| p.born > 700).count(), steps.1.iter().filter(|&&t| t > 700).count());
                    if laid.abs_diff(heard) > 1 {
                        wrong.push(format!("{name}, gait {gait}, a frame every {every} ms: {laid} prints of {heard} steps"));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        crate::settings::testing::reset(false);
    }

    /// The row off, by default: a frame begins nothing, and finds nothing. The
    /// control is the row on, which finds the zone's sand.
    #[test]
    fn off_does_nothing() {
        let Some((lib, w, file)) = world(22400.0, 20500.0) else { return };
        let at = Vec3::new(22400.0, 60.0, 20500.0);
        let mut f = Footprints::default();
        crate::settings::testing::reset(false);
        assert!(!crate::settings::client().footprints, "off by default");
        assert!(!f.begin(&lib, &w, file, at, 0));
        assert!(f.world.is_none() && f.zones.is_empty() && f.paintings.is_empty() && f.bodies.is_empty() && f.frame == 0);
        set(true);
        assert!(f.begin(&lib, &w, file, at, 0));
        assert!(f.world.is_some() && !f.zones.is_empty());
        crate::settings::testing::reset(false);
    }

    /// Never more than `MOST`, however many walk; and what a frame of them
    /// costs, said.
    #[test]
    fn a_crowds_prints_are_capped() {
        set(true);
        let Some((f, us)) = walked(22400.0, 20500.0, HUMAN, 100, 6000, true) else { return };
        eprintln!("100 walkers: {us:.0} us a frame; {}", f.describe());
        assert_eq!(f.prints.len(), MOST);
        let (one, us) = walked(22400.0, 20500.0, HUMAN, 1, 6000, true).unwrap();
        eprintln!("one: {us:.0} us a frame");
        assert!(one.prints.len() < MOST, "the control");
        crate::settings::testing::reset(false);
    }
}
