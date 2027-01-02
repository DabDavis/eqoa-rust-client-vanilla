//! `VIVect4`, `VIMatrix44`, `VIPlane`, `VIBBox`, `VISphere`: the parts the
//! collision walk uses. The matrices are ROW-major with ROW vectors
//! (`p' = p * M`), as the engine's are. Where the guest uses VU0, this follows
//! the decomp's native build's C spelling of it (`vimatrix44.cpp` under `VI_PORT`,
//! `platform/vu0.c`), operation for operation, so the `Ieee` model can be held
//! to the oracle; under `Ee` the same order runs on the console's FPU rules.

use crate::fpu::{F, Model, f};
use crate::vect::Vect3;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Vect4<M: Model> {
    pub x: F<M>,
    pub y: F<M>,
    pub z: F<M>,
    pub w: F<M>,
}

impl<M: Model> Vect4<M> {
    pub fn new(x: F<M>, y: F<M>, z: F<M>, w: F<M>) -> Self {
        Vect4 { x, y, z, w }
    }

    fn lanes(&self) -> [f32; 4] {
        [self.x.0, self.y.0, self.z.0, self.w.0]
    }

    fn of_lanes(v: [f32; 4]) -> Self {
        Vect4 { x: F::new(v[0]), y: F::new(v[1]), z: F::new(v[2]), w: F::new(v[3]) }
    }

    pub fn xyz(&self) -> Vect3<M> {
        Vect3::new(self.x, self.y, self.z)
    }

    pub fn normalize(&mut self) -> i32 {
        let d = ((self.x * self.x + self.y * self.y) + self.z * self.z) + self.w * self.w;
        if d != F::ZERO {
            let r = F::ONE / d.sqrt();
            self.x = self.x * r;
            self.y = self.y * r;
            self.z = self.z * r;
            self.w = self.w * r;
            return 1;
        }
        0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Matrix44<M: Model> {
    pub m: [Vect4<M>; 4],
}

impl<M: Model> Matrix44<M> {
    pub fn identity() -> Self {
        let (o, z) = (F::ONE, F::ZERO);
        Matrix44 {
            m: [Vect4::new(o, z, z, z), Vect4::new(z, o, z, z), Vect4::new(z, z, o, z), Vect4::new(z, z, z, o)],
        }
    }

    /// Its rows as `Model::mul_rows` takes them: the same sixteen floats.
    fn rows(&self) -> [[f32; 4]; 4] {
        self.m.map(|r| r.lanes())
    }

    /// `sceVu0ApplyMatrix`: `out = v * M`, row vectors. Each lane is
    /// ((r0·x + r1·y) + r2·z) + r3·w, the four computed side by side
    /// (`Model::mul_rows`), as `mul` computes a row.
    #[inline]
    pub fn apply(&self, v: &Vect4<M>) -> Vect4<M> {
        let [r] = M::mul_rows(&[v.lanes()], &self.rows());
        Vect4::of_lanes(r)
    }

    /// `Mul(const VIVect3 &, VIVect3 &)`: a point (w = 1).
    pub fn mul_point(&self, p: &Vect3<M>) -> Vect3<M> {
        self.apply(&Vect4::new(p.x, p.y, p.z, F::ONE)).xyz()
    }

    /// `this = a * b`: each element ((b0·x + b1·y) + b2·z) + b3·w of its
    /// column of b's rows and a's row (`Model::mul_rows`).
    pub fn mul(a: &Self, b: &Self) -> Self {
        Matrix44 { m: M::mul_rows(&a.rows(), &b.rows()).map(Vect4::of_lanes) }
    }

    /// One row of `mul(a, b)`, `r` a's row, without the other three: the
    /// same operations in the same order, so the same bits.
    pub fn mul_row(r: &Vect4<M>, b: &Self) -> Vect4<M> {
        b.apply(r)
    }

    /// `Transform(const VIVect3 &hpr, float scale, const VIVect3 &t)`: the
    /// rotation from (heading, pitch, roll) = (v.x, v.y, v.z), scaled, then
    /// the translation row.
    pub fn transform(v: &Vect3<M>, scale: F<M>, t: &Vect3<M>) -> Self {
        let (si, ci) = (v.x.sinf(), v.x.cosf());
        let (sj, cj) = (v.y.sinf(), v.y.cosf());
        let (sh, ch) = (v.z.sinf(), v.z.cosf());
        let z = F::ZERO;
        Matrix44 {
            m: [
                Vect4::new((ch * ci + sh * sj * si) * scale, (sh * cj) * scale, (-ch * si + sh * sj * ci) * scale, z),
                Vect4::new((-sh * ci + ch * sj * si) * scale, (ch * cj) * scale, (sh * si + ch * sj * ci) * scale, z),
                Vect4::new((cj * si) * scale, (-sj) * scale, (cj * ci) * scale, z),
                Vect4::new(t.x, t.y, t.z, F::ONE),
            ],
        }
    }

    /// The affine inverse: cofactor rows, the determinant, the 3×3
    /// transposed and scaled, then the translation.
    pub fn invert_affine(a: &Self) -> Self {
        let (r0, r1, r2, t) = (a.m[0], a.m[1], a.m[2], a.m[3]);
        let c0x = r1.y * r2.z - r2.y * r1.z;
        let c0y = r1.z * r2.x - r2.z * r1.x;
        let c0z = r1.x * r2.y - r2.x * r1.y;
        let c1x = r0.y * r2.z - r2.y * r0.z;
        let c1y = r0.z * r2.x - r2.z * r0.x;
        let c1z = r0.x * r2.y - r2.x * r0.y;
        let c2x = r0.y * r1.z - r1.y * r0.z;
        let c2y = r0.z * r1.x - r1.z * r0.x;
        let c2z = r0.x * r1.y - r1.x * r0.y;
        let det = (r0.x * c0x + r0.y * c0y) + r0.z * c0z;
        let q = F::ONE / det;
        let z = F::ZERO;
        let o0 = Vect4::new((z + c0x) * q, (z - c1x) * q, (z + c2x) * q, z);
        let o1 = Vect4::new((z + c0y) * q, (z - c1y) * q, (z + c2y) * q, z);
        let o2 = Vect4::new((z + c0z) * q, (z - c1z) * q, (z + c2z) * q, z);
        let o3 = Vect4::new(
            ((z - o0.x * t.x) - o1.x * t.y) - o2.x * t.z,
            ((z - o0.y * t.x) - o1.y * t.y) - o2.y * t.z,
            ((z - o0.z * t.x) - o1.z * t.y) - o2.z * t.z,
            F::ONE,
        );
        Matrix44 { m: [o0, o1, o2, o3] }
    }

    /// Column-major `f32`s, for a renderer.
    pub fn to_cols(&self) -> [[f32; 4]; 4] {
        let r = &self.m;
        [
            [r[0].x.0, r[0].y.0, r[0].z.0, r[0].w.0],
            [r[1].x.0, r[1].y.0, r[1].z.0, r[1].w.0],
            [r[2].x.0, r[2].y.0, r[2].z.0, r[2].w.0],
            [r[3].x.0, r[3].y.0, r[3].z.0, r[3].w.0],
        ]
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Plane<M: Model> {
    pub n: Vect3<M>,
    pub d: F<M>,
}

impl<M: Model> Plane<M> {
    /// `v.x*n.x + v.y*n.y + v.z*n.z + d`, the point first.
    pub fn distance(&self, v: &Vect3<M>) -> F<M> {
        v.x * self.n.x + v.y * self.n.y + v.z * self.n.z + self.d
    }

    /// Whether `distance(v)` is past `r` or short of it, where the host's sum
    /// says so for certain: clear of `r` by more than both sums' rounding
    /// (each of the model's seven steps is within 2^-22 of what goes through
    /// it). None for anything nearer, or of a size that saturates or flushes.
    #[inline]
    fn clear_of(&self, v: &Vect3<M>, r: F<M>) -> Option<bool> {
        let [x, y, z, nx, ny, nz, d, r] = [v.x, v.y, v.z, self.n.x, self.n.y, self.n.z, self.d, r].map(|f| f.0 as f64);
        let (px, py, pz) = (x * nx, y * ny, z * nz);
        let over = px + py + pz + d - r;
        let slack = (px.abs() + py.abs() + pz.abs() + d.abs() + r.abs()) * 4e-6 + 1e-12;
        let size = x.abs() + y.abs() + z.abs() + nx.abs() + ny.abs() + nz.abs() + d.abs() + r.abs();
        (over.abs() > slack && size < 1e12).then_some(over > 0.0)
    }

    /// `r < distance(v)`, mostly without the model's sum (`clear_of`).
    #[inline]
    pub fn farther(&self, v: &Vect3<M>, r: F<M>) -> bool {
        self.clear_of(v, r).unwrap_or_else(|| r < self.distance(v))
    }

    /// `distance(v) < r`, the same way.
    #[inline]
    pub fn nearer(&self, v: &Vect3<M>, r: F<M>) -> bool {
        self.clear_of(v, r).map_or_else(|| self.distance(v) < r, |past| !past)
    }

    /// `operator()(a, b, c)`: the plane through a triangle; 0 when degenerate.
    pub fn from_tri(&mut self, a: &Vect3<M>, b: &Vect3<M>, c: &Vect3<M>) -> i32 {
        let u = Vect3::new(b.x - a.x, b.y - a.y, b.z - a.z);
        let v = Vect3::new(c.x - b.x, c.y - b.y, c.z - b.z);
        self.n = Vect3::new(v.y * u.z - v.z * u.y, -v.x * u.z + v.z * u.x, v.x * u.y - v.y * u.x);
        if self.n.normalize() != 0 {
            self.d = -((self.n.x * a.x + self.n.y * a.y) + self.n.z * a.z);
            return 1;
        }
        self.d = F::ZERO;
        0
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BBox<M: Model> {
    pub min: Vect3<M>,
    pub max: Vect3<M>,
}

fn bb_min<M: Model>(a: F<M>, b: F<M>) -> F<M> {
    if a > b { b } else { a }
}

impl<M: Model> BBox<M> {
    /// `VIBBox::DistanceSquared`: from `v` to the nearest point of the box.
    pub fn distance_squared(&self, v: &Vect3<M>) -> F<M> {
        let mut d = Vect3::<M>::default();
        if d.x < self.min.x - v.x {
            d.x = self.min.x - v.x;
        }
        if d.y < self.min.y - v.y {
            d.y = self.min.y - v.y;
        }
        if d.z < self.min.z - v.z {
            d.z = self.min.z - v.z;
        }
        if d.x < v.x - self.max.x {
            d.x = v.x - self.max.x;
        }
        if d.y < v.y - self.max.y {
            d.y = v.y - self.max.y;
        }
        if d.z < v.z - self.max.z {
            d.z = v.z - self.max.z;
        }
        d.x * d.x + d.y * d.y + d.z * d.z
    }

    pub fn bound(&mut self, first: bool, v: &Vect3<M>) {
        if !first {
            self.min.x = bb_min(self.min.x, v.x);
            self.min.y = bb_min(self.min.y, v.y);
            self.min.z = bb_min(self.min.z, v.z);
            let mx = &mut self.max;
            mx.x = if v.x < mx.x { mx.x } else { v.x };
            mx.y = if v.y < mx.y { mx.y } else { v.y };
            mx.z = if v.z < mx.z { mx.z } else { v.z };
        } else {
            self.min = *v;
            self.max = *v;
        }
    }

    /// `Union(a, b)`.
    pub fn union(a: &Self, b: &Self) -> Self {
        let pick_min = |bv: F<M>, av: F<M>| if bv < av { bv } else { av };
        let pick_max = |bv: F<M>, av: F<M>| if bv < av { av } else { bv };
        BBox {
            min: Vect3::new(pick_min(b.min.x, a.min.x), pick_min(b.min.y, a.min.y), pick_min(b.min.z, a.min.z)),
            max: Vect3::new(pick_max(b.max.x, a.max.x), pick_max(b.max.y, a.max.y), pick_max(b.max.z, a.max.z)),
        }
    }

    /// `Transform(m, VIVect3 *p)`: the eight corners, transformed.
    pub fn corners(&self, m: &Matrix44<M>) -> [Vect3<M>; 8] {
        let p = self.store().map(|p| [p.x.0, p.y.0, p.z.0, 1.0]);
        M::mul_rows(&p, &m.rows()).map(|r| Vect4::of_lanes(r).xyz())
    }

    /// `Store(VIVect3 *p)`: the eight corners, in `corners`' order.
    pub fn store(&self) -> [Vect3<M>; 8] {
        let (a, b) = (self.min, self.max);
        [
            Vect3::new(a.x, a.y, a.z),
            Vect3::new(b.x, a.y, a.z),
            Vect3::new(b.x, a.y, b.z),
            Vect3::new(a.x, a.y, b.z),
            Vect3::new(a.x, b.y, a.z),
            Vect3::new(b.x, b.y, a.z),
            Vect3::new(b.x, b.y, b.z),
            Vect3::new(a.x, b.y, b.z),
        ]
    }

    /// `Transform(m, VIBBox &)`: the box round the eight corners through `m`.
    pub fn transform(&self, m: &Matrix44<M>) -> BBox<M> {
        let mut b = BBox::default();
        for (k, p) in self.corners(m).iter().enumerate() {
            b.bound(k == 0, p);
        }
        b
    }

    /// `Intersects(const VIBBox &)`: no gap between the two on any axis.
    pub fn intersects(&self, b: &BBox<M>) -> bool {
        !(self.min.x > b.max.x || self.max.x < b.min.x || self.min.y > b.max.y || self.max.y < b.min.y || self.min.z > b.max.z || self.max.z < b.min.z)
    }

    /// `CullIntersect(const VISphere &)`: the sphere clear of the box past
    /// one of its six faces (the faces in the decomp's order).
    pub fn cull_intersect(&self, s: &Sphere<M>) -> bool {
        s.r < self.min.x - s.c.x || s.r < self.min.y - s.c.y || s.r < self.min.z - s.c.z || s.r < s.c.x - self.max.x || s.r < s.c.y - self.max.y || s.r < s.c.z - self.max.z
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sphere<M: Model> {
    pub c: Vect3<M>,
    pub r: F<M>,
}

impl<M: Model> Sphere<M> {
    /// `Init(const VIBBox &)`: the box's centre and half-diagonal.
    pub fn from_bbox(b: &BBox<M>) -> Self {
        let mut c = b.min;
        c += b.max;
        c *= f(0.5);
        let mut d = b.max;
        d -= c;
        Sphere { c, r: d.magnitude() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fpu::{Ee, Ieee};

    /// `apply` lane by lane, one scalar operation at a time in the order the
    /// guest computes it: what `apply` was before it went four lanes wide.
    fn scalar<M: Model>(m: &Matrix44<M>, v: &Vect4<M>) -> [f32; 4] {
        let r = &m.m;
        let c = |k: fn(&Vect4<M>) -> F<M>| ((k(&r[0]) * v.x + k(&r[1]) * v.y) + k(&r[2]) * v.z) + k(&r[3]) * v.w;
        [c(|q| q.x).0, c(|q| q.y).0, c(|q| q.z).0, c(|q| q.w).0]
    }

    /// Floats of every kind: zeros, denormals, the world's tens of
    /// thousands, saturating ones, exponent-255 patterns.
    fn floats(seed: &mut u64) -> f32 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let b = (*seed >> 32) as u32;
        match b % 8 {
            0 => 0.0,
            1 => f32::from_bits(b & 0x807F_FFFF),
            2 => f32::from_bits(b | 0x7F80_0000),
            3 => (b % 60000) as f32 - 30000.0 + (b >> 16) as f32 / 65536.0,
            _ => f32::from_bits((b & 0x80FF_FFFF) | (((b >> 24) % 80 + 88) << 23)),
        }
    }

    fn check<M: Model>(n: usize) -> usize {
        let mut seed = 7u64;
        let mut differ = 0;
        for _ in 0..n {
            let mut m = Matrix44::<M>::identity();
            for r in m.m.iter_mut() {
                *r = Vect4::new(F::new(floats(&mut seed)), F::new(floats(&mut seed)), F::new(floats(&mut seed)), F::new(floats(&mut seed)));
            }
            let v = Vect4::new(F::new(floats(&mut seed)), F::new(floats(&mut seed)), F::new(floats(&mut seed)), F::new(floats(&mut seed)));
            let a = m.apply(&v);
            let want = scalar(&m, &v);
            for (k, got) in [a.x.0, a.y.0, a.z.0, a.w.0].into_iter().enumerate() {
                assert!(got.to_bits() == want[k].to_bits() || (got.is_nan() && want[k].is_nan()), "lane {k}: {got:e} [{:08X}], want {:e} [{:08X}]", got.to_bits(), want[k], want[k].to_bits());
                // the control: the sum taken the other way round
                let r = &m.m;
                let g = |q: &Vect4<M>| [q.x, q.y, q.z, q.w][k];
                let other = g(&r[0]) * v.x + (g(&r[1]) * v.y + (g(&r[2]) * v.z + g(&r[3]) * v.w));
                differ += (other.0.to_bits() != want[k].to_bits()) as usize;
            }
        }
        differ
    }

    /// `farther` is `r < distance(v)`, and `nearer` the other way, on both arithmetics: a walk's places and
    /// planes, points put within a few rounding steps of the plane and the
    /// distance, and floats of every kind. The control: the host's sum alone
    /// is not.
    #[test]
    fn farther_and_nearer_are_the_models_answers() {
        fn run<M: Model>() -> (u32, u32) {
            let mut seed = 23u64;
            let (mut yes, mut alone) = (0, 0);
            for i in 0..600_000u32 {
                let mut q = [0.0f32; 8].map(|_| floats(&mut seed));
                if i % 4 != 0 {
                    // a unit normal, a place in the world, and d for a distance near r
                    let u = |f: f32| (f.to_bits() >> 3) as f32 / (1u64 << 29) as f32 - 0.5;
                    let n = glam_free_unit([u(q[3]), u(q[4]), u(q[5])]);
                    q = [u(q[0]) * 60_000.0, u(q[1]) * 500.0, u(q[2]) * 60_000.0, n[0], n[1], n[2], 0.0, if i % 3 == 0 { 0.0 } else { u(q[7]).abs() * 50.0 }];
                    let sum = q[0] as f64 * n[0] as f64 + q[1] as f64 * n[1] as f64 + q[2] as f64 * n[2] as f64;
                    let off = [0.0, 1e-3, 0.02, 0.3, 20.0][(i % 5) as usize] * u(q[6] + i as f32) as f64;
                    q[6] = (q[7] as f64 - sum + off) as f32;
                }
                let [x, y, z, a, b, c, d, r] = q.map(F::<M>::new);
                let (p, v) = (Plane { n: Vect3::new(a, b, c), d }, Vect3::new(x, y, z));
                let want = r < p.distance(&v);
                assert_eq!(p.farther(&v, r), want, "{q:?}");
                assert_eq!(p.nearer(&v, r), p.distance(&v) < r, "{q:?}");
                yes += want as u32;
                let host = (q[0] as f64 * q[3] as f64 + q[1] as f64 * q[4] as f64 + q[2] as f64 * q[5] as f64 + q[6] as f64) > q[7] as f64;
                alone += (host != want) as u32;
            }
            (yes, alone)
        }
        fn glam_free_unit(v: [f32; 3]) -> [f32; 3] {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
            v.map(|x| x / l)
        }
        for (yes, alone) in [run::<Ee>(), run::<Ieee>()] {
            assert!((30_000..500_000).contains(&yes) && alone > 500, "{yes} past, the host alone wrong on {alone}");
        }
    }

    /// Four lanes at once are the scalar operations bit for bit, on the
    /// console's arithmetic and on IEEE's; the control (the same sum in
    /// another order) differs on many of the same inputs.
    /// `mul_row` is `mul`'s row bit for bit, every row, on both arithmetics
    /// and floats of every kind (Round Shadows read a slot's place by it).
    #[test]
    fn mul_row_is_muls_row() {
        fn rows<M: Model>(n: usize) {
            let mut seed = 11u64;
            let mut mat = |seed: &mut u64| {
                let mut m = Matrix44::<M>::identity();
                for r in m.m.iter_mut() {
                    *r = Vect4::new(F::new(floats(seed)), F::new(floats(seed)), F::new(floats(seed)), F::new(floats(seed)));
                }
                m
            };
            for _ in 0..n {
                let (a, b) = (mat(&mut seed), mat(&mut seed));
                let whole = Matrix44::mul(&a, &b);
                for k in 0..4 {
                    let (got, want) = (Matrix44::mul_row(&a.m[k], &b), whole.m[k]);
                    for (g, w) in [(got.x, want.x), (got.y, want.y), (got.z, want.z), (got.w, want.w)] {
                        assert!(g.0.to_bits() == w.0.to_bits() || (g.0.is_nan() && w.0.is_nan()), "row {k}: {:e} against {:e}", g.0, w.0);
                    }
                }
            }
        }
        rows::<Ee>(50_000);
        rows::<Ieee>(50_000);
    }

    #[test]
    fn apply_is_the_scalar_sum_lane_by_lane() {
        let n = 200_000;
        let (ee, ieee) = (check::<Ee>(n), check::<Ieee>(n));
        eprintln!("the other order differs on {ee} (Ee) and {ieee} (Ieee) of {} lanes", 4 * n);
        assert!(ee > 1000 && ieee > 1000);
    }
}
