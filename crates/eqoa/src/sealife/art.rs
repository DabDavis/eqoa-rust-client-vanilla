//! The shapes and the skins of the life in the water, all made here at the
//! start: nothing of them is off the disc. A body is a few rings along z (its
//! nose at +0.5, its tail at -0.5), a plant stands from 0 to 1 up y.

use glam::{Vec2, Vec3};
use render::sealife::{Art, SKIN, Vertex};
use std::f32::consts::{PI, TAU};

/// The shapes, in `Art::shapes`' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Shape {
    Slim,
    Deep,
    Disc,
    Heavy,
    Long,
    Ray,
    Crab,
    Lobster,
    Star,
    Urchin,
    Shell,
    Kelp,
    Grass,
    Fan,
    Anemone,
    Weed,
    KelpFar,
    Jelly,
}
pub const SHAPES: usize = Shape::Jelly as usize + 1;

/// The skins, in `Art::skins`' order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Skin {
    Sardine,
    Tang,
    Banded,
    Butterfly,
    Grouper,
    Barracuda,
    Perch,
    Minnow,
    Trout,
    Ray,
    Shell,
    Star,
    Spines,
    Leaf,
    Grass,
    Fan,
    Flesh,
    Jelly,
}
pub const SKINS: usize = Skin::Jelly as usize + 1;

fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let v = ((v - a) / (b - a)).clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// A chance of the whole place (x, y), 0 to 1.
fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ h >> 15).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ h >> 12).wrapping_mul(0x297A_2D39);
    (h ^ h >> 15) as f32 / u32::MAX as f32
}

/// Smooth chance over the plane, 0 to 1.
pub fn noise(p: Vec2, seed: u32) -> f32 {
    let (c, f) = (p.floor(), p - p.floor());
    let f = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let at = |x: i32, y: i32| chance(c.x as i32 + x, c.y as i32 + y, seed);
    let (a, b) = (at(0, 0) + (at(1, 0) - at(0, 0)) * f.x, at(0, 1) + (at(1, 1) - at(0, 1)) * f.x);
    a + (b - a) * f.y
}

fn rough(p: Vec2, seed: u32) -> f32 {
    noise(p, seed) * 0.5 + noise(p * 2.1, seed + 1) * 0.3 + noise(p * 4.3, seed + 2) * 0.2
}

#[derive(Default)]
struct Mesh {
    v: Vec<Vertex>,
    i: Vec<u16>,
}

impl Mesh {
    fn at(&mut self, pos: Vec3, normal: Vec3, uv: [f32; 2], part: [f32; 2]) -> u16 {
        self.v.push(Vertex { pos: pos.to_array(), normal: normal.normalize_or(Vec3::Y).to_array(), uv, part });
        (self.v.len() - 1) as u16
    }

    fn quad(&mut self, a: u16, b: u16, c: u16, d: u16) {
        self.i.extend([a, b, c, b, d, c]);
    }

    /// A tube through rings (the middle, half its width and its height, the
    /// part of its skin and of its length it is at), `sides` round.
    fn tube(&mut self, rings: &[(Vec3, f32, f32, f32, f32)], sides: usize, v_of: impl Fn(f32) -> f32) {
        let first = self.v.len() as u16;
        for (k, &(mid, wide, high, u, along)) in rings.iter().enumerate() {
            let (before, after) = (rings[k.saturating_sub(1)], rings[(k + 1).min(rings.len() - 1)]);
            let run = (before.0 - after.0).length().max(1e-4);
            let slope = (after.2.max(after.1) - before.2.max(before.1)) / run;
            for s in 0..=sides {
                let a = s as f32 / sides as f32 * TAU;
                let (sin, cos) = a.sin_cos();
                let n = Vec3::new(sin / wide.max(0.01), cos / high.max(0.01), 0.0).normalize_or(Vec3::Y) + Vec3::Z * slope;
                self.at(mid + Vec3::new(sin * wide, cos * high, 0.0), n, [u, v_of(a)], [along, 0.0]);
            }
        }
        let row = sides as u16 + 1;
        for k in 0..rings.len() as u16 - 1 {
            for s in 0..sides as u16 {
                let a = first + k * row + s;
                self.quad(a, a + 1, a + row, a + row + 1);
            }
        }
    }

    /// A flat fin or leaf through its points, each with its place on the skin:
    /// a fan from the first.
    fn fin(&mut self, normal: Vec3, points: &[(Vec3, [f32; 2], [f32; 2])]) {
        let first: Vec<u16> = points.iter().map(|&(p, uv, part)| self.at(p, normal, uv, part)).collect();
        for k in 1..first.len() - 1 {
            self.i.extend([first[0], first[k], first[k + 1]]);
        }
    }

    /// A ribbon through its middle points, each with half its width, its
    /// place on the skin and its parts; `across` the way it is wide.
    fn ribbon(&mut self, across: Vec3, points: &[(Vec3, f32, f32, [f32; 2])], u: [f32; 2]) {
        let first = self.v.len() as u16;
        for (k, &(p, half, v, part)) in points.iter().enumerate() {
            let way = points[(k + 1).min(points.len() - 1)].0 - points[k.saturating_sub(1)].0;
            let n = way.cross(across);
            self.at(p - across * half, n - across * 0.5, [u[0], v], part);
            self.at(p + across * half, n + across * 0.5, [u[1], v], part);
        }
        for k in 0..points.len() as u16 - 1 {
            let a = first + k * 2;
            self.quad(a, a + 1, a + 2, a + 3);
        }
    }

    /// A ball squashed to `size`, `rows` by `sides`.
    fn ball(&mut self, mid: Vec3, size: Vec3, rows: usize, sides: usize, part: [f32; 2], uv: impl Fn(Vec3) -> [f32; 2]) {
        let first = self.v.len() as u16;
        for r in 0..=rows {
            let (y, wide) = (r as f32 / rows as f32 * PI).sin_cos();
            for s in 0..=sides {
                let (sin, cos) = (s as f32 / sides as f32 * TAU).sin_cos();
                let n = Vec3::new(sin * y, wide, cos * y);
                self.at(mid + n * size, n / size, uv(n), part);
            }
        }
        let row = sides as u16 + 1;
        for r in 0..rows as u16 {
            for s in 0..sides as u16 {
                let a = first + r * row + s;
                self.quad(a, a + row, a + 1, a + row + 1);
            }
        }
    }
}

/// A fish: how high and how thick it is at places down its length (0 nose to
/// 1 the root of its tail), and its fins.
struct Fish {
    high: [f32; 9],
    thick: f32,
    /// its tail's spread and how deep it is forked, its back fin's height and
    /// where it runs from and to, the fin under it, the side fins' length
    tail: [f32; 2],
    back: [f32; 3],
    under: [f32; 3],
    side: f32,
}

/// How much of a skin is the body's (the rest the fins').
const BODY: f32 = 0.75;
/// Where the body ends and the tail fin begins, of the whole length.
const ROOT: f32 = 0.82;

fn fish(f: &Fish) -> Mesh {
    let mut m = Mesh::default();
    let z = |a: f32| 0.5 - a * ROOT;
    let high = |a: f32| {
        let p = a.clamp(0.0, 1.0) * 8.0;
        let k = (p as usize).min(7);
        f.high[k] + (f.high[k + 1] - f.high[k]) * (p - k as f32)
    };
    let places = [0.0, 0.045, 0.11, 0.2, 0.32, 0.46, 0.62, 0.8, 1.0];
    let rings: Vec<_> = places
        .iter()
        .map(|&a| {
            let h = if a == 0.0 { 0.006 } else { high(a) };
            // thickest behind the head, thin at the tail
            let w = h * f.thick * (1.0 - 0.72 * smooth(0.35, 1.0, a));
            (Vec3::new(0.0, 0.0, z(a)), w.max(0.004), h, a * BODY, a * ROOT)
        })
        .collect();
    // (v: 0 along the back to 1 along the belly, both sides alike)
    m.tube(&rings, 8, |a| 1.0 - (a / PI - 1.0).abs());
    let fin_uv = |a: f32, b: f32| [BODY + 0.03 + a * 0.19, 0.04 + b * 0.92];
    // the tail: two lobes
    let h = high(1.0);
    for s in [1.0, -1.0] {
        let p = |y: f32, a: f32, u: f32, v: f32| (Vec3::new(0.0, y * s, 0.5 - a), fin_uv(u, v), [a, 0.0]);
        m.fin(Vec3::X, &[p(0.0, ROOT - 0.01, 0.0, 0.5), p(h, ROOT - 0.01, 0.0, 0.35), p(f.tail[0] * 0.75, ROOT + 0.10, 0.6, 0.1), p(f.tail[0], 1.0, 1.0, 0.0), p(f.tail[0] * 0.42, 1.0 - f.tail[1] * 0.6, 0.75, 0.3), p(0.0, 1.0 - f.tail[1], 0.7, 0.5)]);
    }
    // along the back and the belly
    for (s, [tall, from, to]) in [(1.0, f.back), (-1.0, f.under)] {
        if tall <= 0.0 {
            continue;
        }
        let first = m.v.len() as u16;
        for k in 0..=4 {
            let q = k as f32 / 4.0;
            let a = from + (to - from) * q;
            let lift = tall * (smooth(0.0, 0.3, q) * (1.0 - 0.75 * q) + 0.04);
            for (up, v) in [(0.0, 1.0), (lift, 0.0)] {
                m.at(Vec3::new(0.0, (high(a) * 0.93 + up) * s, z(a) - up * 0.45), Vec3::X, fin_uv(q * 0.9, v), [a * ROOT, 0.0]);
            }
        }
        for k in 0..4 {
            let a = first + k * 2;
            m.quad(a, a + 1, a + 2, a + 3);
        }
    }
    // at its sides
    for s in [1.0, -1.0] {
        let (a, w) = (0.27, high(0.27) * f.thick * 0.9);
        let root = Vec3::new(w * s, -high(a) * 0.25, z(a));
        let p = |x: f32, y: f32, back: f32, u: f32, v: f32, loose: f32| (root + Vec3::new(x * s, y, -back) * f.side, fin_uv(u, v), [a * ROOT, loose * f.side]);
        m.fin(Vec3::new(0.3 * s, 1.0, 0.0), &[p(0.0, 0.0, 0.0, 0.0, 0.5, 0.0), p(0.45, 0.02, 0.28, 0.5, 0.1, 0.5), p(0.62, -0.22, 0.85, 1.0, 0.3, 1.0), p(0.3, -0.30, 0.8, 0.9, 0.7, 0.6), p(0.02, -0.14, 0.3, 0.2, 0.9, 0.0)]);
    }
    m
}

/// A flat ray: wings out to its sides, a thin tail.
fn ray() -> Mesh {
    let mut m = Mesh::default();
    // the body's front and back edge at places out along a wing
    let edge = |q: f32| (0.30 - 0.34 * q.powf(1.35), -0.16 - 0.06 * (q * PI).sin() + 0.02 * q);
    for (s, top) in [(1.0, true), (-1.0, true), (1.0, false), (-1.0, false)] {
        let first = m.v.len() as u16;
        for k in 0..=6 {
            let q = k as f32 / 6.0;
            let (front, back) = edge(q);
            for j in 0..=4 {
                let t = j as f32 / 4.0;
                let thick = 0.062 * (1.0 - q).powf(0.8) * (t * PI).sin().max(0.0).powf(0.6);
                let y = if top { thick } else { -thick * 0.45 };
                let n = Vec3::new(q * 0.5 * s, if top { 1.0 } else { -1.0 }, (0.5 - t) * 0.5);
                let (zz, x) = (front + (back - front) * t, q * 0.62 * s);
                m.at(Vec3::new(x, y, zz), n, [if top { 0.02 + 0.46 * t } else { 0.52 + 0.46 * t }, 0.02 + 0.96 * q], [t, q]);
            }
        }
        for k in 0..6 {
            for j in 0..4 {
                let a = first + k * 5 + j;
                m.quad(a, a + 1, a + 5, a + 6);
            }
        }
    }
    let tail: Vec<_> = (0..=5).map(|k| k as f32 / 5.0).map(|q| (Vec3::new(0.0, 0.01, -0.15 - q * 0.62), 0.016 * (1.0 - q * 0.85), 0.05 + 0.4 * q, [0.6 + q * 0.9, 0.0])).collect();
    m.ribbon(Vec3::X, &tail, [0.2, 0.26]);
    m.ribbon(Vec3::Y, &tail, [0.2, 0.26]);
    m
}

fn leg(m: &mut Mesh, points: &[Vec3], thick: f32, which: f32, skin: [f32; 2]) {
    let n = points.len() - 1;
    for across in [Vec3::Y, Vec3::Z] {
        let line: Vec<_> = points.iter().enumerate().map(|(k, &p)| (p, thick * (1.0 - 0.7 * k as f32 / n as f32), skin[1] + 0.2 * k as f32 / n as f32, [which, k as f32 / n as f32])).collect();
        m.ribbon(across, &line, [skin[0], skin[0] + 0.1]);
    }
}

/// A claw from the body out to `tip`.
fn claw(m: &mut Mesh, root: Vec3, elbow: Vec3, tip: Vec3, big: f32) {
    leg(m, &[root, elbow, tip], 0.05 * big + 0.012, 0.0, [0.1, 0.5]);
    for p in &mut m.v[..] {
        p.part[1] = if p.part[0] == 0.0 && p.part[1] > 0.0 { p.part[1].min(0.25) } else { p.part[1] };
    }
    let way = (tip - elbow).normalize_or(Vec3::Z);
    let side = way.cross(Vec3::Y).normalize_or(Vec3::X);
    // the hand, and its two fingers, the one it moves the thinner
    let wide = |t: Vec3, w: f32, u: f32| [t - side * w * big, t + Vec3::Y * w * 0.7 * big, t + side * w * big, t - Vec3::Y * w * 0.7 * big].map(|p| (p, p - t, [0.3 + u, 0.3]));
    let limb = |m: &mut Mesh, rings: &[(Vec3, f32)]| {
        let first = m.v.len() as u16;
        for (k, &(t, w)) in rings.iter().enumerate() {
            let r = wide(t, w, 0.06 * k as f32);
            for j in 0..5 {
                let (p, n, uv) = r[j % 4];
                m.at(p, n + Vec3::Y * 1e-4, [uv[0], uv[1] + 0.05 * j as f32], [0.0; 2]);
            }
        }
        for k in 0..rings.len() as u16 - 1 {
            for j in 0..4 {
                let a = first + k * 5 + j;
                m.quad(a, a + 1, a + 5, a + 6);
            }
        }
    };
    limb(m, &[(tip - way * 0.04 * big, 0.022), (tip + way * 0.04 * big, 0.062), (tip + way * 0.12 * big, 0.060), (tip + way * 0.16 * big, 0.020)]);
    limb(m, &[(tip + way * 0.13 * big + side * 0.026 * big, 0.030), (tip + way * 0.21 * big + side * 0.038 * big, 0.020), (tip + way * 0.28 * big + side * 0.012 * big, 0.004)]);
    limb(m, &[(tip + way * 0.13 * big - side * 0.030 * big, 0.022), (tip + way * 0.20 * big - side * 0.040 * big, 0.014), (tip + way * 0.26 * big - side * 0.016 * big, 0.003)]);
}

fn crab() -> Mesh {
    let mut m = Mesh::default();
    m.ball(Vec3::new(0.0, 0.17, 0.0), Vec3::new(0.34, 0.12, 0.25), 6, 10, [0.0; 2], |n| [0.5 + n.x * 0.45, 0.5 + n.z * 0.45]);
    for s in [1.0, -1.0] {
        for k in 0..4 {
            let q = k as f32 / 3.0;
            let (z, out) = (0.14 - q * 0.30, 1.0 - 0.12 * (q - 0.4).abs());
            let root = Vec3::new(0.28 * s, 0.15, z);
            leg(&mut m, &[root, Vec3::new(0.50 * s * out, 0.25, z * 1.5), Vec3::new(0.66 * s * out, 0.0, z * 2.1)], 0.034, if (k % 2 == 0) == (s > 0.0) { 0.02 } else { 0.5 }, [0.1, 0.7]);
        }
        claw(&mut m, Vec3::new(0.24 * s, 0.16, 0.18), Vec3::new(0.44 * s, 0.20, 0.34), Vec3::new(0.27 * s, 0.14, 0.48), if s > 0.0 { 1.25 } else { 1.0 });
        m.ball(Vec3::new(0.08 * s, 0.29, 0.22), Vec3::splat(0.026), 3, 5, [0.0; 2], |_| [0.97, 0.97]);
        leg(&mut m, &[Vec3::new(0.08 * s, 0.22, 0.20), Vec3::new(0.08 * s, 0.29, 0.22)], 0.012, 0.0, [0.1, 0.7]);
    }
    m
}

fn lobster() -> Mesh {
    let mut m = Mesh::default();
    let ring = |z: f32, w: f32, h: f32, u: f32| (Vec3::new(0.0, 0.11 + h * 0.3, z), w, h, u, 0.0);
    let mut rings = vec![ring(0.30, 0.01, 0.01, 0.05), ring(0.22, 0.06, 0.06, 0.12), ring(0.08, 0.085, 0.085, 0.3), ring(-0.04, 0.08, 0.08, 0.42)];
    // the tail's plates, each a little under the one before
    for k in 0..5 {
        let q = k as f32 / 5.0;
        let w = 0.072 * (1.0 - q * 0.45);
        rings.push(ring(-0.05 - q * 0.32, w, w * 0.9, 0.45 + q * 0.4));
        rings.push(ring(-0.10 - q * 0.32, w * 0.86, w * 0.74, 0.5 + q * 0.4));
    }
    rings.push(ring(-0.40, 0.03, 0.012, 0.95));
    m.tube(&rings, 8, |a| 0.1 + 0.8 * (1.0 - (a / PI - 1.0).abs()));
    for k in -2..=2 {
        let a = k as f32 * 0.42;
        let way = Vec3::new(a.sin(), -0.05, -a.cos());
        let side = way.cross(Vec3::Y).normalize();
        let root = Vec3::new(0.0, 0.10, -0.39);
        m.fin(Vec3::Y, &[(root, [0.5, 0.5], [0.0; 2]), (root + way * 0.09 + side * 0.026, [0.6, 0.5], [0.0; 2]), (root + way * 0.13, [0.6, 0.6], [0.0; 2]), (root + way * 0.09 - side * 0.026, [0.5, 0.6], [0.0; 2])]);
    }
    for s in [1.0, -1.0] {
        for k in 0..4 {
            let z = 0.12 - k as f32 * 0.055;
            leg(&mut m, &[Vec3::new(0.06 * s, 0.09, z), Vec3::new(0.17 * s, 0.13, z * 1.4), Vec3::new(0.23 * s, 0.0, z * 1.9 - 0.02)], 0.014, if (k % 2 == 0) == (s > 0.0) { 0.02 } else { 0.5 }, [0.1, 0.7]);
        }
        claw(&mut m, Vec3::new(0.06 * s, 0.12, 0.2), Vec3::new(0.17 * s, 0.14, 0.30), Vec3::new(0.12 * s, 0.10, 0.44), if s > 0.0 { 0.85 } else { 0.7 });
        // its long feelers
        let f: Vec<_> = (0..=5).map(|k| k as f32 / 5.0).map(|q| (Vec3::new((0.03 + 0.25 * q) * s, 0.17 + 0.16 * (q * 2.2).sin(), 0.27 + 0.34 * q - 0.42 * q * q), 0.005 * (1.0 - q * 0.6), 0.5, [0.0, q * 0.3])).collect();
        m.ribbon(Vec3::Y, &f, [0.1, 0.2]);
        m.ball(Vec3::new(0.035 * s, 0.185, 0.26), Vec3::splat(0.014), 3, 5, [0.0; 2], |_| [0.97, 0.97]);
    }
    m
}

fn star() -> Mesh {
    let mut m = Mesh::default();
    let top = m.at(Vec3::new(0.0, 0.14, 0.0), Vec3::Y, [0.5, 0.5], [0.0; 2]);
    let ring: Vec<u16> = (0..20)
        .map(|k| {
            let a = k as f32 / 20.0 * TAU;
            let r = [0.5, 0.33, 0.17, 0.33][k % 4];
            let (sin, cos) = (a + [0.0, 0.10, 0.0, -0.10][k % 4]).sin_cos();
            m.at(Vec3::new(sin * r, 0.015, cos * r), Vec3::new(sin * 0.7, 1.0, cos * 0.7), [0.5 + sin * r * 0.95, 0.5 + cos * r * 0.95], [0.0; 2])
        })
        .collect();
    // a ridge down each arm
    for k in 0..5 {
        let a = (k * 4) as f32 / 20.0 * TAU;
        let (sin, cos) = a.sin_cos();
        let mid = m.at(Vec3::new(sin * 0.26, 0.10, cos * 0.26), Vec3::Y, [0.5 + sin * 0.25, 0.5 + cos * 0.25], [0.0; 2]);
        let at = |d: usize| ring[(k * 4 + 20 + d - 2) % 20];
        for d in 0..4 {
            m.i.extend([mid, at(d), at(d + 1)]);
        }
        m.i.extend([mid, top, at(0), mid, at(4), top]);
    }
    m
}

fn urchin() -> Mesh {
    let mut m = Mesh::default();
    m.ball(Vec3::new(0.0, 0.16, 0.0), Vec3::new(0.24, 0.18, 0.24), 5, 9, [0.0; 2], |n| [0.25 + n.x * 0.2, 0.25 + n.z * 0.2]);
    for k in 0..64 {
        // evenly over the ball, its lowest left out
        let y = 1.0 - (k as f32 + 0.5) / 64.0 * 1.45;
        let a = k as f32 * 2.399_963;
        let w = (1.0 - y * y).max(0.0).sqrt();
        let n = Vec3::new(a.sin() * w, y, a.cos() * w);
        let side = n.cross(if n.y.abs() > 0.9 { Vec3::X } else { Vec3::Y }).normalize();
        let root = Vec3::new(0.0, 0.16, 0.0) + n * Vec3::new(0.22, 0.16, 0.22);
        let long = 0.20 + 0.10 * chance(k, 3, 5);
        for s in [side, side.cross(n)] {
            m.fin(s.cross(n), &[(root - s * 0.014, [0.6, 0.9], [0.0; 2]), (root + s * 0.014, [0.7, 0.9], [0.0; 2]), (root + n * long, [0.65, 0.6], [0.0; 2])]);
        }
    }
    m
}

/// A snail's shell: a cone wound on itself, lying on its side.
fn shell() -> Mesh {
    let mut m = Mesh::default();
    const TURNS: usize = 30;
    let first = m.v.len() as u16;
    for k in 0..=TURNS {
        let q = k as f32 / TURNS as f32;
        let a = q * TAU * 3.2;
        let big = 0.20 * (1.0 - q).powf(1.15) + 0.012;
        let mid = Vec3::new(a.sin() * big * 0.75, big * 0.15 + 0.17 * (1.0 - q * 0.6), a.cos() * big * 0.75) + Vec3::new(0.0, 0.0, -0.1) + Vec3::new(0.1, 0.05, 0.62) * (q * 0.9);
        let out = Vec3::new(a.sin(), 0.0, a.cos());
        let along = Vec3::new(0.1, 0.05, 0.6).normalize();
        for s in 0..=5 {
            let (sin, cos) = (s as f32 / 5.0 * TAU).sin_cos();
            let n = out * cos + along * sin;
            m.at(mid + n * big * 0.8, n, [0.5 + 0.4 * cos, (q * 4.0).fract() * 0.9 + 0.05], [0.0; 2]);
        }
    }
    for k in 0..TURNS as u16 {
        for s in 0..5 {
            let a = first + k * 6 + s;
            m.quad(a, a + 6, a + 1, a + 7);
        }
    }
    m
}

/// A stalk of kelp: a stem with long frilled leaves all up it, each on a
/// float, held up by it and bent over at its end; `leaves` of them, `wide` as
/// wide, each of `parts` pieces (fewer and wider, far off).
fn kelp(leaves: i32, wide: f32, parts: usize) -> Mesh {
    let mut m = Mesh::default();
    let sway = |h: f32| Vec3::new(0.05 * (h * 8.0).sin(), h, 0.05 * (h * 6.0).cos() - 0.05);
    let bits = parts * 3;
    let stem: Vec<_> = (0..=bits).map(|k| k as f32 / bits as f32).map(|h| (sway(h), 0.032 * (1.0 - h * 0.5), 0.1 + 0.8 * h, [h, 0.0])).collect();
    m.ribbon(Vec3::X, &stem, [0.02, 0.10]);
    if parts > 2 {
        m.ribbon(Vec3::Z, &stem, [0.02, 0.10]);
    }
    for k in 0..leaves {
        let q = k as f32 / (leaves - 1) as f32;
        let h = 0.04 + 0.95 * q.powf(0.85);
        // (round the stem, but the most of them down the water's way, +z)
        let a = k as f32 * 2.3 + chance(k, 1, 9) * 1.2;
        let out = Vec3::new(a.sin() * 0.85, 0.0, a.cos() * 0.85 + 0.75).normalize();
        // (turned a little to lie along the water rather than edge up)
        let side = (Vec3::new(out.z, 0.0, -out.x) + Vec3::Y * 0.03 * (chance(k, 5, 9) - 0.5)).normalize();
        let long = (0.85 + 0.60 * chance(k, 2, 9)) * (1.0 - 0.30 * h) * (0.55 + 0.45 * smooth(0.0, 0.25, h));
        let up = 0.55 + 0.75 * chance(k, 3, 9);
        let root = sway(h);
        let line: Vec<_> = (0..=parts)
            .map(|j| j as f32 / parts as f32)
            .map(|t| {
                // (its rise is a part of the whole plant's height, which is
                // stretched: a little of it is much)
                let rise = 0.080 * up * t * (1.5 - t * 0.75);
                let w = 0.100 * wide * (0.18 + 0.82 * smooth(0.0, 0.22, t)) * (1.0 - smooth(0.55, 1.0, t) * 0.88);
                (root + out * long * t * (1.0 - 0.12 * t) + Vec3::Y * rise, w, 0.03 + 0.94 * t, [(h + rise * 0.6).min(1.0), t])
            })
            .collect();
        m.ribbon(side, &line, [0.16, 0.98]);
        if parts > 2 && k % 4 == 0 {
            // the float
            m.ball(root + out * 0.05 + Vec3::Y * 0.004, Vec3::new(0.034, 0.006, 0.034), 3, 4, [h, 0.0], |_| [0.57, 0.5]);
        }
    }
    m
}

/// A tuft of `n` blades, `wide` of them, spread over `over`.
fn tuft(n: i32, wide: f32, over: f32, droop: f32, seed: u32) -> Mesh {
    let mut m = Mesh::default();
    for k in 0..n {
        let (a, r) = (chance(k, 0, seed) * TAU, chance(k, 1, seed).sqrt() * over);
        let root = Vec3::new(a.sin() * r, -0.02, a.cos() * r);
        let b = chance(k, 2, seed) * TAU;
        let (side, out) = (Vec3::new(b.sin(), 0.0, b.cos()), Vec3::new(a.sin(), 0.0, a.cos()));
        let high = 0.55 + 0.45 * chance(k, 3, seed);
        let lean = droop * (0.5 + chance(k, 4, seed));
        let line: Vec<_> = [0.0f32, 0.3, 0.65, 1.0].iter().map(|&q| (root + Vec3::Y * high * q + out * lean * q * q, wide * [0.8, 1.0, 0.8, 0.1][(q * 3.01) as usize], 0.98 - 0.96 * q, [q * high, q * 0.35])).collect();
        // (one of the four blades of the grass's skin; a wide one, all of a leaf's)
        let u = (chance(k, 5, seed) * 3.99).floor() * 0.25;
        m.ribbon(side, &line, if wide > 0.05 { [0.16, 0.98] } else { [u + 0.02, u + 0.23] });
    }
    m
}

/// A sea fan: two curved sheets its branches are painted on.
fn fan() -> Mesh {
    let mut m = Mesh::default();
    for (turn, size) in [(0.0f32, 1.0), (1.25, 0.72)] {
        let (sin, cos) = turn.sin_cos();
        let first = m.v.len() as u16;
        for j in 0..=3 {
            for i in 0..=4 {
                let (x, y) = (i as f32 / 4.0 - 0.5, j as f32 / 3.0);
                let z = 0.22 * x * x * 4.0 * y + 0.06 * y;
                m.at(Vec3::new(x * cos + z * sin, y * size - 0.02, z * cos - x * sin) * Vec3::new(size, 1.0, size), Vec3::new(sin - x * cos, 0.1, cos + x * sin), [0.02 + 0.96 * (x + 0.5), 0.98 - 0.96 * y], [y * 0.5, 0.0]);
            }
        }
        for j in 0..3 {
            for i in 0..4 {
                let a = first + j * 5 + i;
                m.quad(a, a + 1, a + 5, a + 6);
            }
        }
    }
    m
}

fn anemone() -> Mesh {
    let mut m = Mesh::default();
    m.ball(Vec3::new(0.0, 0.12, 0.0), Vec3::new(0.26, 0.22, 0.26), 4, 9, [0.0; 2], |n| [0.5 + n.x * 0.3, 0.8 + n.y * 0.15]);
    for k in 0..34 {
        let q = (k as f32 + 0.5) / 34.0;
        let (a, r) = (k as f32 * 2.399_963, q.sqrt());
        let out = Vec3::new(a.sin(), 0.0, a.cos());
        let root = out * r * 0.22 + Vec3::Y * (0.30 - 0.10 * r);
        let tip = root + out * (0.10 + 0.34 * r) + Vec3::Y * (0.46 - 0.30 * r);
        let side = Vec3::new(out.z, 0.0, -out.x);
        let line: Vec<_> = [0.0f32, 0.5, 1.0].iter().map(|&t| (root.lerp(tip, t) + Vec3::Y * 0.06 * (t * PI).sin(), 0.030 - 0.006 * t, 0.7 - 0.66 * t, [0.25 + 0.65 * t, t * 1.6])).collect();
        m.ribbon(side, &line, [0.3, 0.5]);
    }
    m
}

/// A jellyfish: its bell, the frills under it and the threads that trail.
fn jelly() -> Mesh {
    let mut m = Mesh::default();
    let first = m.v.len() as u16;
    const SIDES: usize = 16;
    for r in 0..=7 {
        let q = r as f32 / 7.0;
        let a = q * 1.75;
        let (wide, high) = (a.sin() * 0.5, a.cos() * 0.42);
        for s in 0..=SIDES {
            let (sin, cos) = (s as f32 / SIDES as f32 * TAU).sin_cos();
            m.at(Vec3::new(sin * wide, high, cos * wide), Vec3::new(sin * a.sin(), a.cos() + 0.1, cos * a.sin()), [s as f32 / SIDES as f32, 0.02 + 0.5 * q], [q, 0.0]);
        }
    }
    let row = SIDES as u16 + 1;
    for r in 0..7 {
        for s in 0..SIDES as u16 {
            let a = first + r * row + s;
            m.quad(a, a + row, a + 1, a + row + 1);
        }
    }
    for k in 0..4 {
        let a = k as f32 / 4.0 * TAU + 0.4;
        let (out, side) = (Vec3::new(a.sin(), 0.0, a.cos()), Vec3::new(a.cos(), 0.0, -a.sin()));
        let line: Vec<_> = (0..=6).map(|j| j as f32 / 6.0).map(|q| (out * 0.10 * (1.0 - q * 0.4) + side * 0.05 * (q * 11.0 + a).sin() + Vec3::Y * (0.12 - 1.0 * q), 0.075 * (1.0 - q * 0.7), 0.56 + 0.2 * q, [0.2, q])).collect();
        m.ribbon(side, &line, [0.0, 0.5]);
    }
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let (out, side) = (Vec3::new(a.sin(), 0.0, a.cos()), Vec3::new(a.cos(), 0.0, -a.sin()));
        let long = 1.1 + 0.5 * chance(k, 1, 4);
        let line: Vec<_> = (0..=6).map(|j| j as f32 / 6.0).map(|q| (out * (0.48 - 0.1 * q) + Vec3::Y * (-0.07 - long * q), 0.010 * (1.0 - q * 0.6), 0.8 + 0.18 * q, [1.0 - q, q])).collect();
        m.ribbon(side, &line, [0.6, 0.7]);
    }
    m
}

// ---- the skins

type Rgb = Vec3;
const fn rgb(r: f32, g: f32, b: f32) -> Rgb {
    Vec3::new(r, g, b)
}

fn paint(f: impl Fn(Vec2) -> (Rgb, f32)) -> Vec<u8> {
    (0..SKIN * SKIN)
        .flat_map(|i| {
            let (c, a) = f(Vec2::new((i % SKIN) as f32 + 0.5, (i / SKIN) as f32 + 0.5) / SKIN as f32);
            [c.x, c.y, c.z, a].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        })
        .collect()
}

/// A fish's skin: `body` its colour at (along it 0 nose to 1 tail, 0 back to
/// 1 belly), its fins' colour and edge, how round it is, its eye's size.
fn fish_skin(seed: u32, deep: f32, eye: f32, fin: [Rgb; 2], body: impl Fn(Vec2) -> Rgb) -> Vec<u8> {
    paint(|p| {
        if p.x > BODY + 0.015 {
            // a fin: its rays, darker at its root, torn a little at its edge
            let q = Vec2::new((p.x - BODY - 0.03) / 0.19, p.y);
            let rays = 0.78 + 0.22 * (q.y * 75.0 + q.x * 6.0).sin();
            let c = fin[0].lerp(fin[1], smooth(0.45, 1.0, q.x)) * rays * (0.72 + 0.35 * q.x);
            let torn = q.x + 0.10 * (q.y * 75.0).sin() * smooth(0.7, 1.0, q.x);
            return (c, if torn < 1.02 { 1.0 } else { 0.0 });
        }
        let q = Vec2::new((p.x / BODY).min(1.0), p.y);
        let mut c = body(q);
        // the scales, in rows set off from one another
        let s = Vec2::new(q.x * 46.0, q.y * 46.0 * deep);
        let row = s.y.floor();
        let cell = Vec2::new((s.x + 0.5 * (row % 2.0)).fract() - 0.5, s.y.fract() - 0.5);
        let scale = smooth(0.25, 0.62, (cell * Vec2::new(1.0, 0.9) + Vec2::new(0.12, 0.0)).length());
        let on_body = smooth(0.19, 0.25, q.x) * (1.0 - smooth(0.75, 1.0, q.y) * 0.6);
        c *= 1.0 - 0.26 * scale * on_body;
        c *= 0.90 + 0.2 * rough(Vec2::new(q.x * 14.0, q.y * 9.0), seed);
        // the gill's edge, and the mouth
        let gill = (q.x - 0.205 + 0.20 * (q.y - 0.5).powi(2)).abs();
        c *= 1.0 - 0.45 * (1.0 - smooth(0.004, 0.018, gill)) * smooth(0.18, 0.3, q.y) * (1.0 - smooth(0.8, 0.95, q.y));
        if q.x < 0.055 {
            c *= 1.0 - 0.6 * (1.0 - smooth(0.010, 0.035, (q.y - 0.60).abs()));
        }
        // the eye
        let e = Vec2::new(q.x - 0.098, (q.y - 0.37) * deep).length() / eye;
        if e < 1.0 {
            c = if e < 0.55 { rgb(0.02, 0.02, 0.03) } else { rgb(0.88, 0.80, 0.52) * (1.15 - 0.5 * smooth(0.75, 1.0, e)) };
            if Vec2::new(q.x - 0.098 + eye * 0.18, (q.y - 0.37) * deep + eye * 0.22).length() < eye * 0.17 {
                c = Vec3::ONE;
            }
        }
        (c, 1.0)
    })
}

/// Dark over the back to pale under the belly.
fn shaded(back: Rgb, side: Rgb, belly: Rgb, v: f32) -> Rgb {
    back.lerp(side, smooth(0.12, 0.42, v)).lerp(belly, smooth(0.58, 0.9, v))
}

/// A band across at `at`, 1 in it to 0.
fn band(x: f32, at: f32, half: f32) -> f32 {
    1.0 - smooth(half * 0.7, half, (x - at).abs())
}

/// All the skins, made side by side where there are threads for it.
fn skins() -> Vec<Vec<u8>> {
    let all: [fn() -> Vec<u8>; SKINS] = [
        // the sardine: blue back, silver flank, dark spots in a row
        || fish_skin(1, 0.33, 0.026, [rgb(0.55, 0.62, 0.62), rgb(0.35, 0.42, 0.45)], |q| {
            let spots = (0..7).map(|k| 1.0 - smooth(0.4, 1.0, Vec2::new((q.x - 0.28 - k as f32 * 0.085) / 0.014, (q.y - 0.40) / 0.045).length())).fold(0.0, f32::max);
            shaded(rgb(0.10, 0.25, 0.34), rgb(0.74, 0.83, 0.86), rgb(0.95, 0.96, 0.94), q.y).lerp(rgb(0.10, 0.16, 0.22), spots * 0.7)
        }),
        // the tang: deep blue, a yellow tail
        || fish_skin(2, 0.62, 0.030, [rgb(0.95, 0.78, 0.12), rgb(0.98, 0.86, 0.25)], |q| {
            let blue = shaded(rgb(0.04, 0.10, 0.42), rgb(0.08, 0.26, 0.78), rgb(0.15, 0.40, 0.82), q.y);
            let dark = smooth(0.0, 1.0, band(q.y, 0.34 + 0.16 * (q.x * 3.4).sin(), 0.12)) * smooth(0.2, 0.3, q.x) * (1.0 - smooth(0.74, 0.84, q.x));
            blue.lerp(rgb(0.02, 0.03, 0.14), dark * 0.85).lerp(rgb(0.96, 0.78, 0.12), smooth(0.84, 0.92, q.x))
        }),
        // orange with white bands edged in black
        || fish_skin(3, 0.52, 0.032, [rgb(0.95, 0.46, 0.08), rgb(0.10, 0.06, 0.05)], |q| {
            let base = shaded(rgb(0.80, 0.27, 0.03), rgb(0.97, 0.45, 0.06), rgb(0.99, 0.62, 0.20), q.y);
            let bend = 0.03 * (q.y * PI).sin();
            let b = |half: f32| [0.27, 0.56, 0.90].iter().map(|&a| band(q.x, a + bend, half)).fold(0.0, f32::max);
            base.lerp(rgb(0.05, 0.03, 0.03), b(0.075)).lerp(rgb(0.96, 0.96, 0.94), b(0.052))
        }),
        // the butterfly fish: yellow, a dark bar through the eye, fine lines
        || fish_skin(4, 0.95, 0.030, [rgb(0.97, 0.80, 0.14), rgb(0.99, 0.90, 0.45)], |q| {
            let base = shaded(rgb(0.93, 0.70, 0.08), rgb(0.97, 0.90, 0.62), rgb(0.98, 0.95, 0.84), q.y).lerp(rgb(0.97, 0.78, 0.10), smooth(0.55, 0.85, q.x));
            let lines = 0.5 + 0.5 * ((q.x * 1.0 + q.y * 0.55) * 62.0).sin();
            base.lerp(rgb(0.55, 0.42, 0.20), smooth(0.72, 1.0, lines) * 0.45 * smooth(0.2, 0.3, q.x) * (1.0 - smooth(0.6, 0.75, q.x))).lerp(rgb(0.05, 0.05, 0.07), band(q.x, 0.10, 0.045).max(band(q.x, 0.95, 0.03)))
        }),
        // the grouper: brown, blotched and spotted
        || fish_skin(5, 0.50, 0.024, [rgb(0.42, 0.30, 0.20), rgb(0.25, 0.17, 0.12)], |q| {
            let blotch = smooth(0.45, 0.62, rough(Vec2::new(q.x * 9.0, q.y * 5.0), 51));
            let c = shaded(rgb(0.30, 0.20, 0.13), rgb(0.52, 0.38, 0.25), rgb(0.74, 0.62, 0.48), q.y);
            let s = Vec2::new(q.x * 22.0, q.y * 11.0);
            let spot = 1.0 - smooth(0.16, 0.30, (s - s.floor() - Vec2::new(0.5, 0.5) + (Vec2::new(chance(s.x as i32, s.y as i32, 5), chance(s.x as i32, s.y as i32, 6)) - 0.5) * 0.4).length());
            c.lerp(rgb(0.22, 0.14, 0.09), blotch * 0.6).lerp(rgb(0.82, 0.55, 0.30), spot * 0.55)
        }),
        // the barracuda: steel, dark bars down from its back
        || fish_skin(6, 0.24, 0.020, [rgb(0.30, 0.36, 0.38), rgb(0.12, 0.15, 0.17)], |q| {
            let bars = smooth(0.35, 0.8, (q.x * 95.0 + 3.0 * q.y).sin()) * (1.0 - smooth(0.30, 0.52, q.y)) * smooth(0.2, 0.3, q.x);
            shaded(rgb(0.16, 0.24, 0.28), rgb(0.62, 0.70, 0.72), rgb(0.92, 0.94, 0.92), q.y).lerp(rgb(0.07, 0.10, 0.12), bars * 0.6)
        }),
        // the perch: green with dark bars, red fins
        || fish_skin(7, 0.44, 0.028, [rgb(0.86, 0.33, 0.12), rgb(0.72, 0.22, 0.08)], |q| {
            let bars = (0..6).map(|k| band(q.x, 0.27 + k as f32 * 0.125, 0.032)).fold(0.0, f32::max) * (1.0 - smooth(0.55, 0.8, q.y));
            shaded(rgb(0.16, 0.24, 0.08), rgb(0.52, 0.56, 0.18), rgb(0.93, 0.88, 0.66), q.y).lerp(rgb(0.08, 0.13, 0.05), bars * 0.75)
        }),
        // the minnow: olive, a dark line along it
        || fish_skin(8, 0.34, 0.036, [rgb(0.62, 0.62, 0.48), rgb(0.50, 0.50, 0.38)], |q| {
            shaded(rgb(0.30, 0.32, 0.16), rgb(0.72, 0.73, 0.58), rgb(0.95, 0.94, 0.86), q.y).lerp(rgb(0.14, 0.14, 0.10), band(q.y, 0.43, 0.07) * smooth(0.1, 0.2, q.x) * 0.75)
        }),
        // the trout: speckled, a rose stripe
        || fish_skin(9, 0.36, 0.024, [rgb(0.60, 0.45, 0.30), rgb(0.45, 0.33, 0.22)], |q| {
            let s = Vec2::new(q.x * 30.0, q.y * 13.0);
            let off = Vec2::new(chance(s.x as i32, s.y as i32, 91), chance(s.x as i32, s.y as i32, 92)) * 0.5 - 0.25;
            let spot = (1.0 - smooth(0.14, 0.26, (s - s.floor() - 0.5 + off).length())) * (1.0 - smooth(0.5, 0.7, q.y));
            shaded(rgb(0.26, 0.28, 0.14), rgb(0.66, 0.62, 0.44), rgb(0.95, 0.92, 0.84), q.y).lerp(rgb(0.83, 0.36, 0.34), band(q.y, 0.45, 0.14) * 0.6 * smooth(0.15, 0.3, q.x)).lerp(rgb(0.08, 0.08, 0.06), spot * 0.85)
        }),
        // the ray: brown with pale spots over, white under
        || paint(|p| {
            if p.x > 0.5 {
                return (rgb(0.90, 0.90, 0.87) * (0.9 + 0.1 * rough(p * 12.0, 3)), 1.0);
            }
            let s = Vec2::new(p.x * 26.0, p.y * 15.0);
            let off = Vec2::new(chance(s.x as i32, s.y as i32, 31), chance(s.x as i32, s.y as i32, 32)) * 0.4 - 0.2;
            let spot = 1.0 - smooth(0.16, 0.28, (s - s.floor() - 0.5 + off).length());
            (rgb(0.17, 0.16, 0.20).lerp(rgb(0.28, 0.25, 0.27), rough(p * 9.0, 4)).lerp(rgb(0.83, 0.84, 0.80), spot * 0.8), 1.0)
        }),
        // a crab's shell: warm, pitted and blotched, paler at its rim
        || paint(|p| {
            if p.x > 0.94 && p.y > 0.94 {
                return (rgb(0.02, 0.02, 0.02), 1.0);
            }
            let r = (p - 0.5).length() * 2.0;
            let pits = smooth(0.62, 0.8, noise(p * 42.0, 7));
            let c = rgb(0.80, 0.74, 0.70).lerp(rgb(0.48, 0.40, 0.38), smooth(0.35, 0.65, rough(p * 8.0, 8)));
            (c.lerp(rgb(0.95, 0.90, 0.82), smooth(0.72, 1.0, r) * 0.6) * (1.0 - 0.3 * pits), 1.0)
        }),
        // a starfish: knobbed, paler down its arms
        || paint(|p| {
            let d = p - 0.5;
            let a = d.x.atan2(d.y);
            let arm = (a * 2.5).cos().abs();
            let knobs = smooth(0.55, 0.85, noise(p * 46.0, 12));
            (Vec3::splat(0.70).lerp(Vec3::splat(0.95), knobs * 0.9) * (0.75 + 0.3 * arm), 1.0)
        }),
        // spines: dark at the root
        || paint(|p| (Vec3::splat(0.35 + 0.65 * smooth(0.95, 0.6, p.y)) * (0.85 + 0.15 * (p.x * 90.0).sin()), 1.0)),
        // a leaf of kelp: veined, its edges frilled
        || paint(|p| {
            if p.x < 0.13 {
                return (rgb(0.34, 0.28, 0.10) * (0.8 + 0.3 * noise(Vec2::new(p.x * 60.0, p.y * 30.0), 20)), 1.0);
            }
            let q = ((p.x - 0.57) / 0.41).abs();
            let edge = 0.86 + 0.12 * (p.y * 46.0).sin() * (0.6 + 0.4 * noise(Vec2::new(p.y * 9.0, 1.0), 22));
            let vein = 1.0 - smooth(0.02, 0.10, q);
            let ribs = 0.5 + 0.5 * (p.y * 62.0 - q * 9.0).sin();
            let c = rgb(0.34, 0.40, 0.11).lerp(rgb(0.58, 0.52, 0.17), rough(p * Vec2::new(5.0, 9.0), 21)) * (0.86 + 0.18 * ribs);
            (c.lerp(rgb(0.70, 0.60, 0.24), vein * 0.6), if q < edge { 1.0 } else { 0.0 })
        }),
        // grass: four blades side by side, pale and brown at their tips
        || paint(|p| {
            let k = (p.x * 4.0).floor();
            let q = (p.x * 4.0).fract();
            let c = [rgb(0.20, 0.44, 0.12), rgb(0.28, 0.50, 0.16), rgb(0.16, 0.38, 0.14), rgb(0.36, 0.50, 0.18)][k as usize % 4];
            let line = 0.82 + 0.18 * (q * 26.0).sin();
            let old = (1.0 - smooth(0.02, 0.28, p.y)) * (0.3 + 0.7 * noise(Vec2::new(k * 7.0, p.y * 20.0), 31));
            (c.lerp(rgb(0.62, 0.52, 0.26), old * 0.8) * line * (1.15 - 0.55 * p.y), 1.0)
        }),
        fan_skin,
        // flesh: an anemone's, pale at the tips
        || paint(|p| (Vec3::splat(1.0).lerp(Vec3::splat(0.55), smooth(0.05, 0.75, p.y)) * (0.9 + 0.1 * rough(p * 20.0, 41)), 1.0)),
        // a jellyfish: a faint lace, brighter at its rim and its lines
        || paint(|p| {
            if p.y < 0.53 {
                let lines = smooth(0.80, 1.0, (p.x * TAU * 8.0).cos());
                let rim = smooth(0.42, 0.52, p.y);
                let hub = (1.0 - smooth(0.10, 0.22, p.y)) * (0.5 + 0.5 * (p.x * TAU * 4.0).cos());
                return (Vec3::splat(0.8 + 0.2 * rim), 0.45 + 0.35 * lines + 0.4 * rim + 0.3 * hub);
            }
            (Vec3::ONE, 0.55 + 0.35 * noise(Vec2::new(p.x * 16.0, p.y * 40.0), 51))
        }),
    ];
    if cfg!(target_arch = "wasm32") {
        return all.iter().map(|make| make()).collect();
    }
    std::thread::scope(|s| {
        let parts: Vec<_> = all.chunks(5).map(|part| s.spawn(move || part.iter().map(|make| make()).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().expect("a skin is made")).collect()
    })
}

/// A sea fan's branches, grown from its foot: each parts into two, thinner.
fn fan_skin() -> Vec<u8> {
    let mut lines: Vec<(Vec2, Vec2, f32)> = Vec::new();
    let mut ends = vec![(Vec2::new(0.5, 1.0), -PI / 2.0, 0.016f32, 0.17f32, 0u32)];
    while let Some((at, way, thick, long, depth)) = ends.pop() {
        let to = at + Vec2::new(way.cos(), way.sin()) * long;
        lines.push((at, to, thick));
        if depth < 8 && lines.len() < 900 {
            let c = |k| chance(lines.len() as i32, k, 61);
            for s in [-1.0, 1.0] {
                if depth < 2 || c(4 + s as i32) > 0.06 {
                    ends.push((to, way + s * (0.22 + 0.30 * c(1)) + 0.10 * (c(2) - 0.5), (thick * 0.80).max(0.0055), long * (0.76 + 0.14 * c(3)), depth + 1));
                }
            }
        }
    }
    let mut near = vec![f32::MAX; SKIN * SKIN];
    for (a, b, thick) in lines {
        let (lo, hi) = (a.min(b) - 0.03, a.max(b) + 0.03);
        let px = |v: f32| (v * SKIN as f32).clamp(0.0, SKIN as f32 - 1.0) as usize;
        for y in px(lo.y)..=px(hi.y) {
            for x in px(lo.x)..=px(hi.x) {
                let p = (Vec2::new(x as f32, y as f32) + 0.5) / SKIN as f32;
                let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
                let d = (p - a.lerp(b, t)).length() / thick;
                near[y * SKIN + x] = near[y * SKIN + x].min(d);
            }
        }
    }
    near.iter().flat_map(|&d| {
        let v = ((1.0 - 0.45 * d.min(1.5)) * 255.0).clamp(0.0, 255.0) as u8;
        [v, v, v, ((1.0 - smooth(0.7, 1.3, d)) * 255.0) as u8]
    }).collect()
}

/// All of it.
pub fn art() -> Art {
    let fishes = [
        // slim: a sardine, a minnow, a trout
        Fish { high: [0.02, 0.070, 0.095, 0.105, 0.100, 0.085, 0.062, 0.042, 0.026], thick: 0.62, tail: [0.13, 0.11], back: [0.065, 0.42, 0.62], under: [0.045, 0.66, 0.84], side: 0.13 },
        // deep: a tang, a perch, a banded reef fish
        Fish { high: [0.03, 0.125, 0.185, 0.215, 0.215, 0.190, 0.140, 0.080, 0.040], thick: 0.42, tail: [0.18, 0.07], back: [0.090, 0.26, 0.90], under: [0.075, 0.48, 0.90], side: 0.19 },
        // a disc: a butterfly fish
        Fish { high: [0.02, 0.085, 0.215, 0.320, 0.365, 0.350, 0.250, 0.110, 0.045], thick: 0.24, tail: [0.13, 0.02], back: [0.130, 0.28, 0.95], under: [0.120, 0.45, 0.95], side: 0.17 },
        // heavy: a grouper
        Fish { high: [0.05, 0.135, 0.185, 0.200, 0.195, 0.170, 0.130, 0.090, 0.062], thick: 0.66, tail: [0.14, 0.0], back: [0.085, 0.24, 0.88], under: [0.070, 0.60, 0.86], side: 0.22 },
        // long: a barracuda
        Fish { high: [0.012, 0.034, 0.050, 0.060, 0.062, 0.060, 0.052, 0.038, 0.022], thick: 0.75, tail: [0.115, 0.09], back: [0.050, 0.66, 0.80], under: [0.050, 0.66, 0.80], side: 0.09 },
    ];
    let mut meshes: Vec<Mesh> = fishes.iter().map(fish).collect();
    meshes.extend([ray(), crab(), lobster(), star(), urchin(), shell(), kelp(40, 1.0, 5), tuft(11, 0.022, 0.22, 0.16, 71), fan(), anemone(), tuft(9, 0.085, 0.12, 0.42, 72), kelp(18, 1.7, 2), jelly()]);
    let mut art = Art { skins: skins(), ..Default::default() };
    for (k, m) in meshes.into_iter().enumerate() {
        let (from, first) = (art.indices.len() as u32, art.vertices.len() as u16);
        art.vertices.extend(m.v);
        art.indices.extend(m.i.iter().map(|i| i + first));
        art.shapes.push((from..art.indices.len() as u32, k == Shape::Jelly as usize));
    }
    art
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shape and skin is there, whole: indices that name vertices,
    /// finite places about a unit large, few triangles.
    #[test]
    fn the_shapes_and_skins_are_whole() {
        let a = art();
        assert_eq!((a.shapes.len(), a.skins.len()), (SHAPES, SKINS));
        assert!(a.vertices.len() < 65_536 && a.indices.iter().all(|&i| (i as usize) < a.vertices.len()));
        assert!(a.skins.iter().all(|s| s.len() == SKIN * SKIN * 4 && s.chunks(4).any(|t| t[3] > 200)));
        for (k, (r, _)) in a.shapes.iter().enumerate() {
            let n = r.len() / 3;
            assert!(r.len() % 3 == 0 && (20..760).contains(&n), "shape {k}: {n} triangles");
            for &i in &a.indices[r.start as usize..r.end as usize] {
                let v = &a.vertices[i as usize];
                assert!(Vec3::from(v.pos).length() < 2.5 && Vec3::from(v.normal).is_normalized(), "shape {k}: {v:?}");
                assert!(v.uv.iter().all(|u| (-0.01..=1.01).contains(u)), "shape {k}: {v:?}");
            }
        }
    }
}
