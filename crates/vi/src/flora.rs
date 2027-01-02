//! The radial flora: the plants on the ground round the camera, as
//! `VIRadialFloraSystem` grows and draws them (decomp
//! `viradialflorasystem.cpp`, every function exact, phase 61), with what it
//! reads of the scene: each zone's flora tables (`VIZoneRadialFlora`, which
//! `ParseZoneFlora` reads and `Precalc` readies), the triangle list it plants
//! on (`VIQueryTriList`, `viquerytrilist.cpp`, clipped by `VIClipper`,
//! `viclipper.cpp`) and the frustum's two culls (`VIFrustum`, `vifrustum.cpp`).
//!
//! A 3 x 3 grid of swatches, each a 40-unit sub-cell of the world grid's
//! cells (50 to a cell side, clamped to [-25, 24]), follows the camera
//! (`update`). A new swatch asks the scene for the up-facing ground in its box
//! (`QueryIntersection` with a filter that takes no actor, so the rooms' own
//! geometry: the terrain), each triangle cut to the box. A triangle whose
//! flora set is not -1 grows the set's weight times its area in plants (at
//! most 500 a swatch), each one's model drawn by a binary search over the
//! set's cumulative weights, a random point, heading and scale, tilted to the
//! ground when its distribution's id has bit 0. The random numbers are
//! newlib's `rand()`, seeded off the sub-cell (`srand(sub.x * 100 + sub.y)`), so
//! a swatch always grows the same plants. `render` keeps the plants within 40
//! units that the frustum keeps (700 at most), sorted by distance and drawn
//! farthest first, each faded from 1 at 10 units to 0 at 40 (the vertex
//! alpha `VIRStrip6` draws them with).
//!
//! Where the game indexes past an array (a flora set the triangle's byte names
//! that the zone does not have), this skips the triangle: the PS2 reads
//! whatever lies there.

use crate::csprite::Rand;
use crate::fpu::{F, Model, vimax};
use crate::geom::{BBox, Matrix44, Plane, Sphere};
use crate::vect::Vect3;

/// `VIRadialFloraModel`: a flora sprite (`m_a`, the scene's sprite), its prim
/// buffer and material palette (`m_b`, `m_c`, which `Precalc` copies out of
/// the sprite) and its bounding sphere.
#[derive(Clone, Copy, Debug, Default)]
pub struct FloraModel<M: Model> {
    pub sprite: i32,
    pub prim: i32,
    pub pal: i32,
    pub sphere: Sphere<M>,
}

/// `VIRadialFloraDist`: one model of a set. The id's bit 0 tilts a plant to
/// the ground; `model` is the model's index (`m_set`); the weight, the scale
/// and its jitter are the file's (`m_p10`, `m_p14`, `m_p18`); `start` and
/// `end` are the normalised cumulative weight round it (`Precalc`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Dist<M: Model> {
    pub id: u32,
    pub start: F<M>,
    pub end: F<M>,
    pub model: i32,
    pub weight: F<M>,
    pub scale: F<M>,
    pub jitter: F<M>,
}

/// `VIRadialFloraSet`: its first distribution (`m_model`), how many
/// (`m_dist`), and their total weight (`m_c`, `Precalc`'s).
#[derive(Clone, Copy, Debug, Default)]
pub struct Set<M: Model> {
    pub first: i32,
    pub count: i32,
    pub weight: F<M>,
}

/// `VIZoneRadialFlora`: a zone's flora tables.
#[derive(Clone, Debug, Default)]
pub struct ZoneFlora<M: Model> {
    pub models: Vec<FloraModel<M>>,
    pub dists: Vec<Dist<M>>,
    pub sets: Vec<Set<M>>,
}

impl<M: Model> ZoneFlora<M> {
    /// `Precalc`: each model's prim buffer, palette and sphere, out of its
    /// sprite (`sprite(i)` answers them; none without a raster), then each
    /// set's total weight and each distribution's normalised [start, end).
    pub fn precalc(&mut self, sprite: impl Fn(i32) -> Option<(i32, i32, Sphere<M>)>) {
        for m in &mut self.models {
            if let Some((prim, pal, sphere)) = sprite(m.sprite) {
                m.prim = prim;
                m.pal = pal;
                m.sphere = sphere;
            }
        }
        for i in 0..self.sets.len() {
            let mut c = F::ZERO;
            for j in self.sets[i].first..self.sets[i].first + self.sets[i].count {
                if let Some(d) = self.dist(j) {
                    c += d.weight;
                }
            }
            self.sets[i].weight = c;
        }
        for i in 0..self.sets.len() {
            let inv = F::ONE / self.sets[i].weight;
            let mut acc = F::ZERO;
            for j in self.sets[i].first..self.sets[i].first + self.sets[i].count {
                let Some(d) = usize::try_from(j).ok().and_then(|j| self.dists.get_mut(j)) else { continue };
                d.start = acc * inv;
                acc += d.weight;
                d.end = acc * inv;
            }
        }
    }

    fn dist(&self, j: i32) -> Option<&Dist<M>> {
        usize::try_from(j).ok().and_then(|j| self.dists.get(j))
    }
}

/// `VIFrustum`'s six planes, normals outward.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frustum<M: Model> {
    pub planes: [Plane<M>; 6],
}

impl<M: Model> Frustum<M> {
    /// `Cull(const VISphere &)`: outside a plane by more than the radius.
    pub fn cull_sphere(&self, s: &Sphere<M>) -> bool {
        self.planes.iter().any(|pl| {
            let d = s.c.x * pl.n.x + s.c.y * pl.n.y + s.c.z * pl.n.z + pl.d;
            s.r < d
        })
    }

    /// `Cull(const VIBBox &, const VIMatrix44 &)`: every corner, transformed,
    /// on the outside of one plane.
    pub fn cull_bbox(&self, b: &BBox<M>, m: &Matrix44<M>) -> bool {
        let v = b.corners(m);
        self.planes.iter().any(|pl| v.iter().all(|p| !(p.x * pl.n.x + p.y * pl.n.y + p.z * pl.n.z + pl.d < F::ZERO)))
    }
}

/// A native look at a plant before `DrawSwatch`'s own tests, as the collision
/// walk has them (`collide::surely_culled`): most of a wide field is behind
/// the camera or past the radius, and saying so costs the guest's arithmetic
/// far more than the host's. Each answer keeps clear of the exact test's by
/// more than either's rounding, and what is between is left to that test, so
/// the plants drawn are the same.
struct Look {
    planes: [[f64; 4]; 6],
    eye: [f64; 3],
    r: f64,
}

impl Look {
    fn new<M: Model>(f: &Frustum<M>, eye: &Vect3<M>, r2: F<M>) -> Self {
        Look { planes: f.planes.map(|p| [p.n.x, p.n.y, p.n.z, p.d].map(|v| v.0 as f64)), eye: [eye.x, eye.y, eye.z].map(|v| v.0 as f64), r: (r2.0 as f64).sqrt() }
    }

    /// Farther from the eye than the radius, for certain.
    fn past(&self, p: &Vect3<impl Model>) -> bool {
        let p = [p.x.0 as f64, p.y.0 as f64, p.z.0 as f64];
        let (mut d, mut far) = (0.0, 0.0f64);
        for k in 0..3 {
            d += (p[k] - self.eye[k]) * (p[k] - self.eye[k]);
            far = far.max(p[k].abs()).max(self.eye[k].abs());
        }
        let r = self.r + 0.01 + far * 2e-5;
        d > r * r
    }

    /// Whether `Frustum::cull_sphere` culls the sphere, where it is certain.
    fn culls(&self, s: &Sphere<impl Model>) -> Option<bool> {
        let (c, r) = ([s.c.x.0 as f64, s.c.y.0 as f64, s.c.z.0 as f64], s.r.0 as f64);
        let mut within = true;
        for [x, y, z, d] in self.planes {
            let t = [c[0] * x, c[1] * y, c[2] * z, d];
            let over = t[0] + t[1] + t[2] + t[3] - r;
            let slack = (t[0].abs() + t[1].abs() + t[2].abs() + t[3].abs() + r.abs()) * 4e-6 + 1e-3;
            if over > slack {
                return Some(true);
            }
            within &= over < -slack;
        }
        within.then_some(false)
    }
}

/// `VIQueryTri`: a triangle the query kept, and the index it came with (the
/// flora set, for the terrain).
#[derive(Clone, Copy, Debug, Default)]
pub struct QueryTri<M: Model> {
    pub actor: i32,
    pub v0: Vect3<M>,
    pub v1: Vect3<M>,
    pub v2: Vect3<M>,
}

/// `VIQueryTriList`: at most `max` triangles, each facing within the angle of
/// `dir` and cut to the box's six outward planes.
#[derive(Clone, Debug)]
pub struct QueryTriList<M: Model> {
    pub tris: Vec<QueryTri<M>>,
    pub max: usize,
    pub dir: Vect3<M>,
    pub cos_angle: F<M>,
    pub planes: [Plane<M>; 6],
}

impl<M: Model> QueryTriList<M> {
    /// `Init(n, b, dir, angle)`: the box's planes (`StoreOutward`), the
    /// direction and the cosine of the angle in degrees.
    pub fn new(n: usize, b: &BBox<M>, dir: Vect3<M>, angle: F<M>) -> Self {
        QueryTriList { tris: Vec::with_capacity(n), max: n, dir, cos_angle: (angle * F::new(0.017453292)).cosf(), planes: store_outward(b) }
    }

    /// `Intersect(actor, a, b, c)`: the triangle, if its plane faces the
    /// direction closely enough, clipped to the box and fanned out.
    pub fn intersect(&mut self, actor: i32, a: &Vect3<M>, b: &Vect3<M>, c: &Vect3<M>) {
        if self.tris.len() == self.max {
            return;
        }
        let mut pl = Plane::default();
        pl.from_tri(a, b, c);
        if pl.n.dot(&self.dir) < self.cos_angle {
            return;
        }
        let Some(out) = clip(&[*a, *b, *c], &self.planes) else { return };
        for i in 2..out.len() {
            if self.tris.len() >= self.max {
                break;
            }
            self.tris.push(QueryTri { actor, v0: out[0], v1: out[i - 1], v2: out[i] });
        }
    }
}

/// `VIBBox::StoreOutward`: the six planes, normals out of the box.
pub fn store_outward<M: Model>(b: &BBox<M>) -> [Plane<M>; 6] {
    let (o, z) = (F::ONE, F::ZERO);
    let pl = |x: F<M>, y: F<M>, zz: F<M>, d: F<M>| Plane { n: Vect3::new(x, y, zz), d };
    [
        pl(-o, z, z, b.min.x),
        pl(o, z, z, -b.max.x),
        pl(z, -o, z, b.min.y),
        pl(z, o, z, -b.max.y),
        pl(z, z, -o, b.min.z),
        pl(z, z, o, -b.max.z),
    ]
}

/// `VIClipper::Clip`: Sutherland-Hodgman against each plane in turn, a
/// negative distance inside and a point on a plane kept; None when nothing
/// is left.
pub fn clip<M: Model>(v: &[Vect3<M>], planes: &[Plane<M>]) -> Option<Vec<Vect3<M>>> {
    let mut cur: Vec<Vect3<M>> = v.to_vec();
    for p in planes {
        let mut out = Vec::with_capacity(cur.len() + 1);
        let mut prev = *cur.last()?;
        let mut d_prev = p.distance(&prev);
        for &c in &cur {
            let d_cur = p.distance(&c);
            let cross = |out: &mut Vec<Vect3<M>>| {
                let t = d_prev / (d_prev - d_cur);
                let mut x = c;
                x -= prev;
                x *= t;
                x += prev;
                out.push(x);
            };
            if d_cur < F::ZERO {
                if F::ZERO < d_prev {
                    cross(&mut out);
                }
                out.push(c);
            } else if F::ZERO < d_cur {
                if d_prev < F::ZERO {
                    cross(&mut out);
                }
            } else {
                out.push(c);
            }
            prev = c;
            d_prev = d_cur;
        }
        if out.is_empty() {
            return None;
        }
        cur = out;
    }
    Some(cur)
}

/// `VIRadialFloraLoc`: a world-grid cell (row, column), a 40-unit sub-cell
/// of it (row, column, each in [-25, 24]), and the zone the cell's centre is
/// in (-1 off the grid).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loc {
    pub zone: i32,
    pub cell: [i32; 2],
    pub sub: [i32; 2],
}

impl Default for Loc {
    fn default() -> Self {
        Loc { zone: -1, cell: [0; 2], sub: [0; 2] }
    }
}

/// `VIRadialFloraInst`: one plant, its world transform, its bounding sphere
/// and its model's prim buffer and palette.
#[derive(Clone, Copy, Debug, Default)]
pub struct Inst<M: Model> {
    pub world: Matrix44<M>,
    pub sphere: Sphere<M>,
    pub prim: i32,
    pub pal: i32,
}

/// `VIRadialFloraSwatch`.
#[derive(Clone, Debug, Default)]
pub struct Swatch<M: Model> {
    pub bbox: BBox<M>,
    pub loc: Loc,
    pub insts: Vec<Inst<M>>,
    /// Which one it is of all the system has grown (the client's: `field`).
    pub made: u32,
}

/// `VIRadialFloraSort`: a plant to draw, its distance, swatch and index.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sort<M: Model> {
    pub dist: F<M>,
    pub swatch: i32,
    pub inst: i32,
}

/// What the flora reads of the scene.
pub trait FloraScene<M: Model> {
    fn grid_rows(&self) -> i32;
    fn grid_cols(&self) -> i32;
    /// `GetWorldGridCenter(a, b)`: column a, row b.
    fn grid_center(&self, a: i32, b: i32) -> Vect3<M>;
    /// `CalcWorldGridOffset(v)`: the column, the row and the offset in it.
    fn grid_offset(&self, v: &Vect3<M>) -> (i32, i32, Vect3<M>);
    fn world_bbox(&self) -> BBox<M>;
    /// `m_world.FindLeaf(v)`'s zone.
    fn find_zone(&self, v: &Vect3<M>) -> i32;
    fn flora(&self, zone: i32) -> Option<&ZoneFlora<M>>;
    /// `QueryIntersection(box, VIRadialFloraFilter, list)`: the rooms' own
    /// geometry in the box (the filter takes no actor).
    fn query(&mut self, b: &BBox<M>, l: &mut QueryTriList<M>);
    /// `GetTime`, ms.
    fn time(&self) -> i64;
}

/// One plant `render` draws: its model view's world half (the caller
/// multiplies by the view), prim buffer, palette and the fade.
#[derive(Clone, Copy, Debug)]
pub struct Drawn<M: Model> {
    pub world: Matrix44<M>,
    pub prim: i32,
    pub pal: i32,
    pub alpha: F<M>,
}

/// `VIRadialFloraSystem`.
#[derive(Clone, Debug)]
pub struct System<M: Model> {
    pub loc: Loc,
    /// The grid's swatches, row by row: the game's 3 x 3 at Foliage
    /// Distance's Retail, 5 x 5 or 7 x 7 farther (`side`).
    pub swatches: Vec<Option<Swatch<M>>>,
    pub sorted: Vec<Sort<M>>,
    pub rebuild: bool,
    /// newlib's `rand()` (`srand`'s state), as the flora seeds and draws it.
    pub rand: Rand,
    /// The client's Foliage Density (not the game's): 1, the game's, every
    /// swatch grown and drawn exactly as `CreateFloraInsts` and `Render` do;
    /// 2 or 3, after the game's plants, more grown by the same rule (each
    /// triangle's set weight times its area, a pass a time, `grow`) off
    /// seeds of their own, and that many times the 500 a swatch and the 700
    /// drawn. The game's plants and `rand()`'s state after are the same at
    /// any density: the extra passes come between the game's and its
    /// `srand(GetTime())`.
    pub density: u8,
    /// The client's Foliage Distance (not the game's), in percent of the
    /// game's 40 units: 100, the game's, every swatch, the 3 x 3 grid, the
    /// 40 and the fade from 10 exactly as `Update` and `Render` have them;
    /// farther (150, 200, 300), the radius that many times 40, the grid as
    /// many swatches out as cover it (`reach`), the drawn most that many
    /// times squared, the game's fade stretched to the radius and the plants
    /// in the outer quarter grown in from nothing (`grow_in`), so the field
    /// fills in as one runs instead of ending at a ring.
    pub distance: u16,
    /// The most swatches past the middle nine that one `update` grows, the
    /// nearest first, the rest at the next ones (the client's, with Foliage
    /// Distance farther: seven at once were up to 10 ms on one frame as one
    /// ran, for plants not yet grown in). All of them unless set.
    pub at_once: usize,
    /// How many swatches it has grown.
    pub made: u32,
}

impl<M: Model> Default for System<M> {
    fn default() -> Self {
        System { loc: Loc::default(), swatches: empty(9), sorted: Vec::new(), rebuild: true, rand: Rand(1), density: 1, distance: DISTANCE_RETAIL, at_once: usize::MAX, made: 0 }
    }
}

/// The most plants `CreateFloraInsts` grows a swatch (at the game's density).
pub const SWATCH_MOST: usize = 500;
/// The most plants `Render` draws (`m_sorted`, at the game's density).
pub const DRAWN_MOST: usize = 700;
/// Foliage Density's highest (3x).
pub const DENSITY_MOST: u8 = 3;
/// Foliage Distance's: the game's (its 40 units), and the farthest (3x).
pub const DISTANCE_RETAIL: u16 = 100;
pub const DISTANCE_MOST: u16 = 300;

/// `n` empty swatch slots.
fn empty<M: Model>(n: usize) -> Vec<Option<Swatch<M>>> {
    (0..n).map(|_| None).collect()
}

/// Foliage Distance's grow-in: a plant `dist` from the eye with the radius
/// `r`, its scale: 1 inside the outer quarter, then down to 0 at the edge by
/// smoothstep (never rising outward).
pub fn grow_in<M: Model>(dist: F<M>, r: F<M>) -> F<M> {
    let band = r * F::new(0.25);
    let from = r - band;
    if !(from < dist) {
        return F::ONE;
    }
    if !(dist < r) {
        return F::ZERO;
    }
    let t = (r - dist) / band;
    t * t * (F::new(3.0) - F::new(2.0) * t)
}

/// The seed of a swatch's extra pass `pass` (Foliage Density), off the
/// game's seed: its own for each pass and each sub-cell, the same at every
/// visit.
pub fn extra_seed(seed: i32, pass: u8) -> i32 {
    (seed as u32).wrapping_mul(0x9E37_79B1).wrapping_add((pass as u32).wrapping_mul(0x85EB_CA6B)) as i32 ^ 0x5F0E_F10A
}

/// `VIRAND`: ten bits of `rand()`, a fraction in [0, 1].
fn virand<M: Model>(r: &mut Rand) -> F<M> {
    F::from_int(r.rand() & 0x3FF) * F::new(1.0 / 1023.0)
}


impl<M: Model> System<M> {
    /// `Reset`: every swatch let go and the grid built again at the next
    /// update.
    pub fn reset(&mut self) {
        self.swatches = empty(self.side() as usize * self.side() as usize);
        self.sorted.clear();
        self.rebuild = true;
    }

    /// `srand(seed)`: newlib's state is the seed.
    fn srand(&mut self, seed: i32) {
        self.rand = Rand(seed as u32 as u64);
    }

    /// `Update(at)`: the 3 x 3 grid round the viewer's sub-cell. When the
    /// location moved the swatches still inside slide to their new slot and
    /// the rest go; every empty slot whose cell is on the world grid gets a
    /// new swatch. The sub-cell walk wraps at +/-25 into the next cell
    /// unless the world is one row or one column.
    pub fn update(&mut self, sc: &mut impl FloraScene<M>, v: &Vect3<M>) {
        let single = !(sc.grid_rows() != 1 && sc.grid_cols() != 1);
        let loc = self.calc_radial_loc(sc, *v);
        // the grid's side (3, the game's) and how far out from the middle
        let (side, n) = (self.side(), self.reach());
        if self.swatches.len() != (side * side) as usize {
            self.swatches = empty((side * side) as usize);
            self.rebuild = true;
        }
        if self.rebuild || loc.zone != self.loc.zone || loc.sub != self.loc.sub || loc.cell != self.loc.cell {
            self.rebuild = false;
            let mut grid = empty((side * side) as usize);
            let d0 = (self.loc.sub[0] - loc.sub[0]) + (self.loc.cell[0] - loc.cell[0]) * 50;
            let d1 = (self.loc.sub[1] - loc.sub[1]) + (self.loc.cell[1] - loc.cell[1]) * 50;
            let k = d0 * side + d1;
            let mut i = 0i32;
            for r in 0..side {
                for c in 0..side {
                    if let Some(s) = self.swatches[i as usize].take()
                        && r + d0 >= 0
                        && r + d0 < side
                        && c + d1 >= 0
                        && c + d1 < side
                    {
                        grid[(k + i) as usize] = Some(s);
                    }
                    i += 1;
                }
            }
            self.swatches = grid;
        }
        let mut i = 0usize;
        let mut later = Vec::new();
        let mut l = Loc { zone: -1, cell: [loc.cell[0], 0], sub: [loc.sub[0] - n, 0] };
        if !single && l.sub[0] < -25 {
            l.cell[0] -= 1;
            l.sub[0] += 50;
        }
        for row in 0..side {
            l.sub[1] = loc.sub[1] - n;
            l.cell[1] = loc.cell[1];
            if !single && l.sub[1] < -25 {
                l.cell[1] -= 1;
                l.sub[1] += 50;
            }
            for col in 0..side {
                if self.swatches[i].is_none() && l.cell[0] >= 0 && l.cell[0] < sc.grid_rows() && l.cell[1] >= 0 && l.cell[1] < sc.grid_cols() {
                    self.calc_zone_index(sc, &mut l);
                    let out = (row - n).abs().max((col - n).abs());
                    if out <= 1 || self.at_once == usize::MAX {
                        self.create_swatch(sc, i, l);
                    } else {
                        later.push((out, i, l));
                    }
                }
                l.sub[1] += 1;
                if !single && l.sub[1] >= 25 {
                    l.sub[1] = -25;
                    l.cell[1] += 1;
                }
                i += 1;
            }
            l.sub[0] += 1;
            if !single && l.sub[0] >= 25 {
                l.sub[0] = -25;
                l.cell[0] += 1;
            }
        }
        later.sort_by_key(|&(out, ..)| out);
        for (_, i, l) in later.into_iter().take(self.at_once) {
            self.create_swatch(sc, i, l);
        }
        self.loc = loc;
    }

    /// `Render(cam)` (with `DrawSwatch`): every swatch the frustum keeps
    /// queues its plants within 40 units that the frustum keeps (700 at
    /// most), sorted by distance (`QSortCompare`); they are drawn from the
    /// last, the farthest, faded out past 10 units.
    pub fn render(&mut self, frustum: &Frustum<M>, eye: &Vect3<M>) -> Vec<Drawn<M>> {
        self.sorted.clear();
        let id = Matrix44::identity();
        let most = self.drawn_most();
        let retail = self.distance() == DISTANCE_RETAIL;
        let r = self.radius();
        // the game's order at Retail; farther, the middle swatches first, so
        // a full list leaves out the farthest plants, not near ones
        let side = self.side();
        let mut order: Vec<usize> = (0..self.swatches.len()).collect();
        if !retail {
            let ring = |i: usize| {
                let (row, col) = (i as i32 / side - side / 2, i as i32 % side - side / 2);
                row.abs().max(col.abs())
            };
            order.sort_by_key(|&i| ring(i));
        }
        let r2 = if retail { F::new(1600.0) } else { r * r };
        let look = Look::new(frustum, eye, r2);
        for i in order {
            if let Some(s) = &self.swatches[i]
                && !frustum.cull_bbox(&s.bbox, &id)
            {
                Self::draw_swatch(&mut self.sorted, i as i32, s, frustum, &look, eye, most, r2);
            }
        }
        // qsort with QSortCompare: below, equal, above (not stable; distances
        // that tie are as rare as two equal floats); a distance is a root of
        // no less than 0, and such floats are in the order of their bits
        self.sorted.sort_by_key(|s| s.dist.bits());
        let mut out = Vec::with_capacity(self.sorted.len());
        for s in self.sorted.iter().rev() {
            let Some(inst) = self.swatches[s.swatch as usize].as_ref().and_then(|w| w.insts.get(s.inst as usize)) else { continue };
            let mut a = F::ONE;
            if retail {
                if F::new(10.0) < s.dist {
                    a = F::ONE - (s.dist - F::new(10.0)) * F::new(1.0 / 30.0);
                }
                out.push(Drawn { world: inst.world, prim: inst.prim, pal: inst.pal, alpha: a });
                continue;
            }
            // Foliage Distance farther: the game's fade stretched (whole to
            // a quarter of the radius, gone at it) and the outer quarter
            // grown in, each plant scaled at its root
            let q = r * F::new(0.25);
            if q < s.dist {
                a = vimax(F::ZERO, F::ONE - (s.dist - q) / (r - q));
            }
            let g = grow_in(s.dist, r);
            let mut world = inst.world;
            if g < F::ONE {
                for row in 0..3 {
                    world.m[row].x = world.m[row].x * g;
                    world.m[row].y = world.m[row].y * g;
                    world.m[row].z = world.m[row].z * g;
                }
            }
            out.push(Drawn { world, prim: inst.prim, pal: inst.pal, alpha: a });
        }
        out
    }

    /// `DrawSwatch(i, cam)`; `look` is the native look at the same view.
    #[allow(clippy::too_many_arguments)]
    fn draw_swatch(sorted: &mut Vec<Sort<M>>, i: i32, s: &Swatch<M>, frustum: &Frustum<M>, look: &Look, eye: &Vect3<M>, most: usize, r2: F<M>) {
        for (j, inst) in s.insts.iter().enumerate() {
            if sorted.len() >= most {
                break;
            }
            let p = inst.world.m[3].xyz();
            let culled = look.culls(&inst.sphere);
            if culled == Some(true) || look.past(&p) {
                continue;
            }
            let (cx, cy, cz) = (eye.x, eye.y, eye.z);
            let d = (cx - p.x) * (cx - p.x) + (cy - p.y) * (cy - p.y) + (cz - p.z) * (cz - p.z);
            if d < r2 && !culled.unwrap_or_else(|| frustum.cull_sphere(&inst.sphere)) {
                sorted.push(Sort { dist: d.sqrt(), swatch: i, inst: j as i32 });
            }
        }
    }

    /// `CreateSwatch(i, loc)`: its box spans the world's height over its
    /// 40-unit sub-cell; then its plants.
    fn create_swatch(&mut self, sc: &mut impl FloraScene<M>, i: usize, loc: Loc) {
        let wb = sc.world_bbox();
        let c = sc.grid_center(loc.cell[1], loc.cell[0]);
        let forty = F::new(40.0);
        let mut b = BBox::default();
        b.min.x = c.x + F::from_int(loc.sub[1]) * forty;
        b.min.y = wb.min.y;
        b.min.z = c.z + F::from_int(loc.sub[0]) * forty;
        b.max = b.min;
        b.max.y = wb.max.y;
        b.max.x += forty;
        b.max.z += forty;
        self.made = self.made.wrapping_add(1);
        self.swatches[i] = Some(Swatch { bbox: b, loc, insts: Vec::new(), made: self.made });
        self.create_flora_insts(sc, i);
    }

    /// `CreateFloraInsts(i)`; at a Foliage Density past 1, the extra passes
    /// after the game's (`density`).
    fn create_flora_insts(&mut self, sc: &mut impl FloraScene<M>, i: usize) {
        let (loc, bbox) = {
            let s = self.swatches[i].as_ref().unwrap();
            (s.loc, s.bbox)
        };
        let seed = loc.sub[0] * 100 + loc.sub[1];
        self.srand(seed);
        if sc.flora(loc.zone).is_none_or(|f| f.sets.is_empty()) {
            return;
        }
        let mut q = QueryTriList::new(100, &bbox, Vect3::new(F::ZERO, F::ONE, F::ZERO), F::new(30.0));
        sc.query(&bbox, &mut q);
        let flora = sc.flora(loc.zone).unwrap().clone();
        let density = self.density();
        let mut insts: Vec<Inst<M>> = Vec::with_capacity(SWATCH_MOST * density as usize);
        self.grow(&flora, &q.tris, &mut insts, 0, SWATCH_MOST);
        for pass in 1..density {
            self.srand(extra_seed(seed, pass));
            self.grow(&flora, &q.tris, &mut insts, pass, SWATCH_MOST * (pass as usize + 1));
        }
        self.swatches[i].as_mut().unwrap().insts = insts;
        self.srand(sc.time() as i32);
    }

    /// The density, 1 to 3 (`density`, out of range read as the nearest).
    pub fn density(&self) -> u8 {
        self.density.clamp(1, DENSITY_MOST)
    }

    /// Foliage Distance, 100 to 300 percent (`distance`, out of range read
    /// as the nearest).
    pub fn distance(&self) -> u16 {
        self.distance.clamp(DISTANCE_RETAIL, DISTANCE_MOST)
    }

    /// The radius plants are drawn within: the game's 40 at Retail.
    pub fn radius(&self) -> F<M> {
        F::new(0.4 * self.distance() as f32)
    }

    /// How many swatches out from the middle one the grid reaches: enough
    /// that the radius from anywhere in the middle swatch stays on the grid
    /// (1, the game's, at Retail; 2 to 2x; 3 at 3x).
    pub fn reach(&self) -> i32 {
        (self.distance() as i32 + 99) / 100
    }

    /// The grid's side, in swatches (3, the game's).
    pub fn side(&self) -> i32 {
        2 * self.reach() + 1
    }

    /// The most plants `render` draws: the game's 700, times the density,
    /// times the distance squared (the radius's area).
    pub fn drawn_most(&self) -> usize {
        let d = self.distance() as usize;
        (DRAWN_MOST * self.density() as usize * d * d).div_ceil(DISTANCE_RETAIL as usize * DISTANCE_RETAIL as usize)
    }

    /// `CreateFloraInsts`'s loop over the triangles: pass 0 is the game's,
    /// each triangle `(int)(area * weight)` plants, the swatch's plants
    /// `most` at most. Pass k > 0 (Foliage Density) grows on each triangle
    /// the plants that take it from k to k + 1 times the game's share
    /// (`(int)(area * weight * (k + 1)) - (int)(area * weight * k)`), so a
    /// triangle too small for one plant at the game's density gets its own
    /// at a higher one, by the same rule.
    fn grow(&mut self, flora: &ZoneFlora<M>, tris: &[QueryTri<M>], insts: &mut Vec<Inst<M>>, pass: u8, most: usize) {
        let mut mid = 0i32;
        for t in tris {
            if insts.len() >= most {
                break;
            }
            let set = t.actor;
            if set == -1 {
                continue;
            }
            let Some(fs) = usize::try_from(set).ok().and_then(|s| flora.sets.get(s)).copied() else { continue };
            let mut e1 = t.v1;
            e1 -= t.v0;
            let mut e2 = t.v2;
            e2 -= t.v0;
            let c = Vect3::cross(&e2, &e1);
            let mut n = c;
            n.normalize();
            let share = c.dot(&n) * F::new(0.5) * fs.weight;
            let num = if pass == 0 { share.to_int() } else { (share * F::from_int(pass as i32 + 1)).to_int() - (share * F::from_int(pass as i32)).to_int() };
            for _ in 0..num.max(0) {
                if insts.len() >= most {
                    break;
                }
                let r = virand::<M>(&mut self.rand);
                let mut lo = fs.first;
                let mut hi = lo + fs.count - 1;
                while lo <= hi {
                    mid = (lo + hi) >> 1;
                    let Some(d) = flora.dist(mid) else { break };
                    if r >= d.start && r < d.end {
                        break;
                    }
                    if r >= d.end {
                        lo = mid + 1;
                    } else {
                        hi = mid - 1;
                    }
                }
                let Some(d) = flora.dist(mid).copied() else { continue };
                let Some(model) = usize::try_from(d.model).ok().and_then(|m| flora.models.get(m)).copied() else { continue };
                // VIRAND without its parentheses: p18 times the raw ten bits
                // first, the scale after, then the 2
                let raw = F::from_int(self.rand.rand() & 0x3FF);
                let jitter = d.jitter + F::ONE - d.jitter * raw * F::new(1.0 / 1023.0) * F::new(2.0);
                let mut scale = d.scale * jitter;
                scale = vimax(F::ZERO, scale);
                let raw = F::from_int(self.rand.rand() & 0x3FF);
                let mut hpr = Vect3::new(F::new(6.2831855) * raw * F::new(1.0 / 1023.0), F::ZERO, F::ZERO);
                if d.id & 1 != 0 {
                    let mut e1 = Vect3::default();
                    e1.hpr(hpr.x, F::ZERO, F::ZERO);
                    let mut e2 = Vect3::cross(&n, &e1);
                    e2.normalize();
                    let e1 = Vect3::cross(&e2, &n);
                    hpr.y = -e1.y.atan2f((F::ONE - e1.y * e1.y).sqrt());
                    hpr.z = e2.y.atan2f((F::ONE - e2.y * e2.y).sqrt());
                }
                let mut u = virand::<M>(&mut self.rand);
                let mut v = virand::<M>(&mut self.rand);
                if u + v > F::ONE {
                    u = F::ONE - u;
                    v = F::ONE - v;
                }
                let w = F::ONE - u - v;
                let mut pos = Vect3::new(t.v0.x * w, t.v0.y * w, t.v0.z * w);
                pos.add_scaled(&t.v1, u);
                pos.add_scaled(&t.v2, v);
                let world = Matrix44::transform(&hpr, scale, &pos);
                let sphere = Sphere { c: world.mul_point(&model.sphere.c), r: scale * model.sphere.r };
                insts.push(Inst { world, sphere, prim: model.prim, pal: model.pal });
            }
        }
    }

    /// `CalcRadialLoc(p, loc)`: the cell the point is in and its 40-unit
    /// sub-cell: the offset over 40 truncated, less one where the offset is
    /// negative (so a negative whole multiple of 40 lands a sub-cell below its
    /// floor), clamped to [-25, 24] unless the world is one row or column; no
    /// zone off the grid.
    pub fn calc_radial_loc(&self, sc: &impl FloraScene<M>, p: Vect3<M>) -> Loc {
        let (col, row, off) = sc.grid_offset(&p);
        let mut loc = Loc { zone: -1, cell: [row, col], sub: [0; 2] };
        let forty = F::new(40.0);
        loc.sub[0] = (off.z / forty).to_int();
        if off.z < F::ZERO {
            loc.sub[0] -= 1;
        }
        loc.sub[1] = (off.x / forty).to_int();
        if off.x < F::ZERO {
            loc.sub[1] -= 1;
        }
        if sc.grid_rows() != 1 && sc.grid_cols() != 1 {
            loc.sub[0] = loc.sub[0].clamp(-25, 24);
            loc.sub[1] = loc.sub[1].clamp(-25, 24);
        }
        if col >= 0 && col < sc.grid_cols() && row >= 0 && row < sc.grid_rows() {
            self.calc_zone_index(sc, &mut loc);
        } else {
            loc.zone = -1;
        }
        loc
    }

    /// `CalcZoneIndex(loc)`: the zone the cell's centre is in.
    fn calc_zone_index(&self, sc: &impl FloraScene<M>, loc: &mut Loc) {
        let v = sc.grid_center(loc.cell[1], loc.cell[0]);
        loc.zone = sc.find_zone(&v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fpu::Ee;

    /// What the native look is certain of is the model's own answer, at
    /// Freeport's distances from the origin: spheres that touch a plane to
    /// within a few of a float's last places, about the look's own margin,
    /// and anywhere; and plants about the radius. The controls: it is certain
    /// of many, both ways, leaves some to the model, and doubles with no
    /// margin answer some otherwise.
    #[test]
    fn a_look_is_certain_only_where_the_model_agrees() {
        let mut x = 0x0F1E_2D3C_4B5A_6978u64;
        let mut random = move || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1u64 << 53) as f64
        };
        let (mut culled, mut kept, mut left, mut otherwise) = (0, 0, 0, 0);
        let n = 200_000;
        for k in 0..n {
            let (a, b) = (random() * std::f64::consts::TAU, random() * 3.0 - 1.5);
            let p = Plane { n: Vect3::<Ee>::of((a.cos() * b.cos()) as f32, b.sin() as f32, (a.sin() * b.cos()) as f32), d: F::new(((random() - 0.5) * 60000.0) as f32) };
            let c = Vect3::<Ee>::of((random() * 30000.0) as f32, (random() * 400.0) as f32, (random() * 30000.0) as f32);
            let d = c.x * p.n.x + c.y * p.n.y + c.z * p.n.z + p.d;
            let r = match k % 4 {
                0 => F::new(f32::from_bits(d.0.to_bits().wrapping_add((random() * 9.0) as u32).wrapping_sub(4))),
                1 => F::new(d.0 + ((random() - 0.5) * 0.4) as f32),
                2 => F::new(d.0 + ((random() - 0.5) * 4.0) as f32),
                _ => F::new((random() * 40.0) as f32),
            };
            let f = Frustum::<Ee> { planes: [p; 6] };
            let s = Sphere { c, r };
            let want = f.cull_sphere(&s);
            match Look::new(&f, &c, F::ONE).culls(&s) {
                Some(got) => {
                    assert_eq!(got, want, "{s:?} {p:?}");
                    culled += got as u32;
                    kept += !got as u32;
                }
                None => left += 1,
            }
            let plain = c.x.0 as f64 * p.n.x.0 as f64 + c.y.0 as f64 * p.n.y.0 as f64 + c.z.0 as f64 * p.n.z.0 as f64 + p.d.0 as f64;
            otherwise += ((plain > r.0 as f64) != want) as u32;
        }
        assert!(culled > n / 10 && kept > n / 10 && left > n / 10, "culled {culled}, kept {kept}, left {left} of {n}");
        assert!(otherwise > 100, "the control: {otherwise} of {n} otherwise by doubles alone");
        let (mut past, mut asked) = (0, 0);
        for _ in 0..n {
            let eye = Vect3::<Ee>::of((random() * 30000.0) as f32, (random() * 400.0) as f32, (random() * 30000.0) as f32);
            let (a, r) = (random() * std::f64::consts::TAU, F::<Ee>::new(120.0));
            let out = r.0 as f64 + (random() - 0.5) * 4.0;
            let p = Vect3::<Ee>::of((eye.x.0 as f64 + a.cos() * out) as f32, eye.y.0, (eye.z.0 as f64 + a.sin() * out) as f32);
            let d = (eye.x - p.x) * (eye.x - p.x) + (eye.y - p.y) * (eye.y - p.y) + (eye.z - p.z) * (eye.z - p.z);
            if Look::new(&Frustum::<Ee>::default(), &eye, r * r).past(&p) {
                assert!(!(d < r * r), "{p:?} from {eye:?}");
                past += 1;
            } else {
                asked += 1;
            }
        }
        assert!(past > n / 10 && asked > n / 10, "past {past}, asked {asked}");
    }
}
