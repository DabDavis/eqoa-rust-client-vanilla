//! Nagafen and Icetomb warnings. The server sends the targets before
//! impact and the final position and radius of each pool when it lands.
use net::stream::Reader;
use render::billboard::Strips;
use vi::coll::{CollRay, EnvRay};
use vi::fpu::Ee;
use vi::scene::{Filter, FilterKind};
use vi::vect::Vect3;
use vi::world::World;
use web_time::{Duration, Instant};

pub const OPCODE: u16 = 0x7EC4;
const SEGMENTS: usize = 96;
const DARK: [f32; 4] = [0.012, 0.023, 0.055, 1.0];
const BRIGHT: [f32; 4] = [1.0, 0.18, 0.18, 1.0];
const ICE: [f32; 4] = [0.48, 0.87, 1.0, 1.0];
pub const RIME_MARKER: u8 = 0xFF;

#[derive(Default)]
pub struct Rime {
    shapes: Vec<RimeShape>,
    marks: Option<Marks>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind { Rime, Cinder }

struct Marks {
    kind: MarkKind,
    world: u8,
    instance: u32,
    until: Instant,
    objects: Vec<u32>,
}

struct RimeShape {
    world: u8,
    instance: u32,
    kind: u8,
    id: u32,
    center: [f32; 3],
    extent: f32,
    beam: [f32; 3], // direction X, direction Z, half-width (kind 2)
    until: Instant,
    mesh: Option<Strips>,
}

impl Rime {
    pub fn receive(&mut self, data: &[u8], now: Instant) {
        let mut r = Reader::new(data);
        let (marker, world, instance, kind) = (r.u8(), r.u8(), r.u32(), r.u8());
        if r.error || marker != RIME_MARKER || instance == 0 {
            return;
        }
        // Kinds 3 and 4 replace the visible targets for one cast.
        // Zero identifies this player. Other IDs are local to our view.
        if matches!(kind, 3 | 4) {
            let (kind, limit) = if kind == 3 { (MarkKind::Rime, 4) } else { (MarkKind::Cinder, 1) };
            let (left, n) = (r.u32(), r.u8() as usize);
            if r.error || n > limit || left > 15000 || (left == 0) != (n == 0) || r.pos + 4 * n != data.len() {
                return;
            }
            if n == 0 {
                if self.marks.as_ref().is_some_and(|m| (m.world, m.instance, m.kind) == (world, instance, kind)) {
                    self.marks = None;
                }
                return;
            }
            let mut objects = Vec::with_capacity(n);
            for _ in 0..n {
                let id = r.u32();
                if objects.contains(&id) { return; }
                objects.push(id);
            }
            self.marks = Some(Marks { kind, world, instance, until: now + Duration::from_millis(left.into()), objects });
            return;
        }
        let (id, left) = (r.u32(), r.u32());
        if r.error || id == 0 || !matches!(kind, 1 | 2) || left > 15000 {
            return;
        }
        if left == 0 {
            if r.pos == data.len() {
                self.shapes.retain(|p| (p.world, p.instance, p.kind, p.id) != (world, instance, kind, id));
            }
            return;
        }
        let center = [r.f32(), r.f32(), r.f32()];
        let extent = r.f32();
        let beam = if kind == 2 { [r.f32(), r.f32(), r.f32()] } else { [0.0; 3] };
        if r.error || r.pos != data.len() || !center.iter().chain(beam.iter()).all(|v| v.is_finite())
            || !(0.0..=64.0).contains(&extent) || extent == 0.0
            || kind == 2 && (!(0.99..=1.01).contains(&beam[0].hypot(beam[1])) || !(0.5..=30.0).contains(&beam[2]))
        {
            return;
        }
        self.shapes.retain(|p| p.until > now && (p.world, p.instance) == (world, instance) && (p.kind, p.id) != (kind, id));
        if self.shapes.len() < 16 {
            self.shapes.push(RimeShape { world, instance, kind, id, center, extent, beam,
                until: now + Duration::from_millis(left.into()), mesh: None });
        }
    }

    pub fn clear(&mut self) {
        self.shapes.clear();
        self.marks = None;
    }

    pub fn marks(&self, world: i64, now: Instant) -> Option<(&[u32], Duration, MarkKind)> {
        let m = self.marks.as_ref()?;
        (i64::from(m.world) == world && now < m.until).then(|| (m.objects.as_slice(), m.until - now, m.kind))
    }

    pub fn active(&self) -> bool {
        !self.shapes.is_empty()
    }

    pub fn draw(&mut self, scene: &mut World<Ee>, world: i64, strips: &mut Vec<Strips>) {
        let now = Instant::now();
        self.shapes.retain(|p| now < p.until && i64::from(p.world) == world);
        for shape in &mut self.shapes {
            let [x, y, z] = shape.center;
            if shape.mesh.is_none() && scene.find_leaf(&Vect3::of(x, y, z)).is_none() {
                continue;
            }
            let height = |x, z| surface_on(scene, x, y, z, 1);
            let mesh = shape.mesh.get_or_insert_with(|| {
                if shape.kind == 2 {
                    beam_boundary(shape.center, shape.extent, shape.beam, height)
                } else {
                    circle(shape.center, shape.extent, ICE, height)
                }
            });
            strips.push(mesh.clone());
        }
    }
}


pub struct Pool {
    world: u8,
    instance: u32,
    center: [f32; 3],
    radius: f32,
    until: Instant,
    mesh: Option<Strips>,
}

impl Pool {
    pub fn receive(current: &mut Option<Self>, data: &[u8], now: Instant) {
        let mut r = Reader::new(data);
        let (world, instance, left) = (r.u8(), r.u32(), r.u32());
        if r.error || instance == 0 {
            return;
        }
        if left == 0 {
            if r.pos == data.len() && current.as_ref().is_some_and(|p| (p.world, p.instance) == (world, instance)) {
                *current = None;
            }
            return;
        }
        let center = [r.f32(), r.f32(), r.f32()];
        let radius = r.f32();
        if r.error || r.pos != data.len() || !center.iter().all(|v| v.is_finite()) || !radius.is_finite() || radius <= 0.0 {
            return;
        }
        *current = Some(Self { world, instance, center, radius, until: now + Duration::from_millis(left.into()), mesh: None });
    }

    fn visible(current: &mut Option<Self>, world: i64, now: Instant) -> Option<&mut Self> {
        if current.as_ref().is_some_and(|p| now >= p.until) {
            *current = None;
        }
        current.as_mut().filter(|p| i64::from(p.world) == world)
    }

    pub fn draw(current: &mut Option<Self>, scene: &mut World<Ee>, world: i64, strips: &mut Vec<Strips>) {
        let Some(pool) = Self::visible(current, world, Instant::now()) else { return };
        let [x, y, z] = pool.center;
        if pool.mesh.is_none() && scene.find_leaf(&Vect3::of(x, y, z)).is_none() {
            return; // the island's collision has not streamed in yet
        }
        let mesh = pool.mesh.get_or_insert_with(|| boundary(pool.center, pool.radius, |x, z| surface(scene, x, pool.center[1], z)));
        strips.push(mesh.clone());
    }
}

// Near the pool's elevation, use the higher of solid ground and the lava skin.
// WalkFloor ignores characters. A rock ledge overhead must not pull the ring to the roof.
fn surface(scene: &mut World<Ee>, x: f32, y: f32, z: f32) -> f32 {
    surface_on(scene, x, y, z, 4)
}

fn surface_on(scene: &mut World<Ee>, x: f32, y: f32, z: f32, liquid_kind: u32) -> f32 {
    let from = Vect3::of(x, y + 4.0, z);
    let to = Vect3::of(x, y - 4.0, z);
    let mut solid = CollRay::default();
    solid.init(from, to);
    let mut filter = Filter::new(FilterKind::WalkFloor, -1);
    let floor = scene.collide_ray(&mut solid, &mut filter).then(|| solid.hit_point().y.0);
    let mut lava = EnvRay::default();
    lava.init(from, to, liquid_kind);
    let liquid = scene.collide_env(&mut lava).then(|| lava.hit_point().y.0);
    match (floor, liquid) {
        (Some(a), Some(b)) => a.max(b),
        (Some(h), None) | (None, Some(h)) => h,
        _ => y,
    }
}

// All three bands are on the dangerous side. The outer vertices sit on the
// server's circle. Lift them slightly to avoid z-fighting on shallow slopes.
fn boundary(center: [f32; 3], radius: f32, height: impl FnMut(f32, f32) -> f32) -> Strips {
    circle(center, radius, BRIGHT, height)
}

fn circle(center: [f32; 3], radius: f32, bright: [f32; 4], mut height: impl FnMut(f32, f32) -> f32) -> Strips {
    let width = 0.85_f32.min(radius * 0.25);
    let mut bands = vec![Vec::with_capacity((SEGMENTS + 1) * 2); 3];
    for step in 0..=SEGMENTS {
        let angle = std::f32::consts::TAU * (step % SEGMENTS) as f32 / SEGMENTS as f32;
        let (s, c) = angle.sin_cos();
        let mut points = [[0.0; 3]; 4];
        for (p, inset) in points.iter_mut().zip([1.0, 0.76, 0.24, 0.0]) {
            let r = radius - inset * width;
            let (x, z) = (center[0] + r * c, center[2] + r * s);
            *p = [x, height(x, z) + 0.12, z];
        }
        for (band, pair) in bands.iter_mut().zip(points.windows(2)) {
            band.extend([([0.0; 2], pair[0]), ([0.0; 2], pair[1])]);
        }
    }
    let colors = [DARK, bright, DARK].into_iter().map(|color| vec![color; (SEGMENTS + 1) * 2]).collect();
    Strips { texture: 0, blend: 0, ztest: true, zwrite: false, color: [1.0; 4], strips: bands, colors }
}

// Give the breath the same red rim as Cinder Brand. The outer edge follows
// the server's forward and perpendicular limits.
fn beam_boundary(center: [f32; 3], reach: f32, beam: [f32; 3], mut height: impl FnMut(f32, f32) -> f32) -> Strips {
    let [dx, dz, width] = beam;
    let rim = 0.85_f32.min(width * 0.5).min(reach * 0.25);
    let corners = [0.0, 0.24, 0.76, 1.0].map(|fraction| {
        let inset = fraction * rim;
        let half = width - inset;
        [(inset, -half), (reach - inset, -half), (reach - inset, half), (inset, half)]
    });
    let mut bands = Vec::with_capacity(12);
    let mut colors = Vec::with_capacity(12);
    for i in 0..4 {
        let j = (i + 1) % 4;
        for (pair, color) in corners.windows(2).zip([DARK, BRIGHT, DARK]) {
            let mut side = Vec::with_capacity(50);
            for step in 0..=24 {
                let t = step as f32 / 24.0;
                for points in pair {
                    let (f, s) = (points[i].0 * (1.0 - t) + points[j].0 * t, points[i].1 * (1.0 - t) + points[j].1 * t);
                    let (x, z) = (center[0] + dx * f + dz * s, center[2] + dz * f - dx * s);
                    side.push(([0.0; 2], [x, height(x, z) + 0.14, z]));
                }
            }
            colors.push(vec![color; side.len()]);
            bands.push(side);
        }
    }
    Strips { texture: 0, blend: 0, ztest: true, zwrite: false, color: [1.0; 4], strips: bands, colors }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(instance: u32, left: u32) -> Vec<u8> {
        let mut data = vec![18];
        data.extend(instance.to_le_bytes());
        data.extend(left.to_le_bytes());
        if left > 0 {
            for value in [4816.0_f32, -28.64, 4370.0, 10.0] {
                data.extend(value.to_le_bytes());
            }
        }
        data
    }

    #[test]
    fn boundary_lifetime_and_instance() {
        let now = Instant::now();
        let mut pool = None;
        Pool::receive(&mut pool, &message(7, 7000), now);
        let marker = pool.as_ref().unwrap();
        assert_eq!((marker.world, marker.instance), (18, 7));
        assert_eq!((marker.center, marker.radius), ([4816.0, -28.64, 4370.0], 10.0));
        assert_eq!(marker.until, now + Duration::from_secs(7));
        Pool::receive(&mut pool, &message(6, 0), now); // an old instance finishing
        assert!(Pool::visible(&mut pool, 0, now).is_none());
        assert!(Pool::visible(&mut pool, 18, now + Duration::from_millis(6999)).is_some());
        Pool::receive(&mut pool, &message(7, 0), now);
        assert!(pool.is_none());
        Pool::receive(&mut pool, &message(7, 1000), now - Duration::from_secs(2));
        assert!(Pool::visible(&mut pool, 18, now).is_none());
        assert!(pool.is_none());
        let mut invalid = message(7, 12000);
        invalid[21..25].copy_from_slice(&f32::NAN.to_le_bytes());
        Pool::receive(&mut pool, &invalid, now);
        Pool::receive(&mut pool, &invalid[..17], now);
        assert!(pool.is_none());
    }


    #[test]
    fn rime_tracks_multiple_keys_and_its_frozen_breath_coordinates() {
        let now = Instant::now();
        let packet = |id: u32, lifetime: u32, beam: bool| {
            let mut out = vec![RIME_MARKER, 20];
            out.extend(3u32.to_le_bytes());
            out.push(if beam { 2 } else { 1 });
            out.extend(id.to_le_bytes());
            out.extend(lifetime.to_le_bytes());
            if lifetime != 0 {
                for v in [8916.0_f32, 54.0, 4030.0, if beam { 39.0 } else { 10.0 }] {
                    out.extend(v.to_le_bytes());
                }
                if beam {
                    for v in [0.0_f32, 1.0, 7.0] { out.extend(v.to_le_bytes()); }
                }
            }
            out
        };
        let mut warnings = Rime::default();
        for id in 1..=4 { warnings.receive(&packet(id, 13000, false), now); }
        warnings.receive(&packet(1, 4000, true), now);
        assert_eq!(warnings.shapes.len(), 5);
        warnings.receive(&packet(2, 0, false), now);
        assert_eq!(warnings.shapes.len(), 4);
        let beam = warnings.shapes.iter().find(|shape| shape.kind == 2).unwrap();
        let mesh = beam_boundary(beam.center, beam.extent, beam.beam, |_, _| beam.center[1]);
        assert_eq!(mesh.colors.iter().map(|band| band[0]).collect::<Vec<_>>(), [DARK, BRIGHT, DARK].repeat(4));
        let pts: Vec<_> = mesh.strips.iter().flatten().map(|v| v.1).collect();
        assert!(pts.iter().all(|p| (8909.0..=8923.0).contains(&p[0]) && (4030.0..=4069.0).contains(&p[2])));
        assert!(pts.iter().any(|p| p[0] == 8923.0 && p[2] == 4069.0));
        warnings.clear();
        assert!(!warnings.active());
    }

    #[test]
    fn cinder_rim_matches_the_advertised_circle_and_follows_the_floor() {
        for r in [5.0, 10.0, 12.5] {
            let mesh = boundary([4816.0, -28.64, 4370.0], r, |x, z| -28.64 + 0.1*(x-4816.0) + 0.2*(z-4370.0));
            assert!(mesh.ztest && !mesh.zwrite);
            assert_eq!([mesh.colors[0][0], mesh.colors[1][0], mesh.colors[2][0]], [DARK, BRIGHT, DARK]);
            for band in &mesh.strips {
                assert_eq!(band[..2], band[band.len()-2..]);
                for (_, [x, y, z]) in band {
                    assert!((x-4816.0).hypot(z-4370.0) <= r+0.001);
                    assert!((y - (-28.52 + 0.1*(x-4816.0) + 0.2*(z-4370.0))).abs() < 0.001);
                }
            }
            for (_, [x, _, z]) in mesh.strips[2].iter().skip(1).step_by(2) {
                assert!(((x-4816.0).hypot(z-4370.0) - r).abs() < 0.001);
            }
        }
    }
}
