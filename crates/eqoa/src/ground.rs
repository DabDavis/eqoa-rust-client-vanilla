//! Local landscape detail for the streamed world. Only terrain triangles
//! participate. The world, its collision mesh and the game's RNG never change.
use std::collections::{BTreeMap, BTreeSet};
use esf::{Batch, Layer, Library, Model};
use glam::{Vec2, Vec3, Vec3Swizzles};
use vi::{fpu::Ee, vect::Vect3, world::World};

#[derive(Default)]
pub struct Ground {
    at: Option<Vec3>,
    mode: (bool, bool, u64),
    near: BTreeMap<usize, Option<Model>>,
    green: BTreeMap<i32, bool>,
    detail: BTreeMap<i32, u8>,
    strips: Option<render::GpuModel>,
    blades: Option<render::GpuModel>,
}

impl Ground {
    pub fn needs_update(&mut self, at: Vec3, changed: bool, blend: bool, grass: bool, generation: u64) -> bool {
        let mode = (blend, grass, generation);
        if !changed && mode == self.mode && self.at.is_some_and(|p| p.distance_squared(at) < 100.0) {
            return false;
        }
        self.at = Some(at);
        self.mode = mode;
        true
    }

    pub fn rebuild(&mut self, lib: &Library, file: usize, near: impl Iterator<Item = usize>, world: &World<Ee>, g: &mut crate::stream::Gpu<'_>) {
        let Some(at) = self.at else { return };
        // Keep only terrain from zones touching the local detail radius.
        // The renderer may hold many more zones at high World Distance.
        let near: BTreeSet<_> = near.collect();
        self.near.retain(|z, _| near.contains(z));
        for z in near {
            self.near.entry(z).or_insert_with(|| {
                let (f, n) = lib.zone(file, z)?;
                let mut m = lib.build_terrain(f, n)?;
                m.bones = Vec::new();
                m.weights = Vec::new();
                Some(m)
            });
        }
        let (blend, grass, _) = self.mode;
        let mut mesh = Landscape::default();
        for m in self.near.values().flatten() {
            for b in &m.batches {
                // Terrain commonly carries a second multiplicative detail
                // pass and uses mirror-repeat on its base. Leave that pass
                // with the ground, and blend the two base colours only.
                let Some(l) = b.layers.first() else { continue };
                if l.texture == 0 || l.blend != 0 || !matches!(l.wrap, 0 | 3) || l.uv_rate != [0.0; 2] ||
                    l.color[3] < 250 || l.emissive[..3] != [0; 3] { continue; }
                let plant = grass && *self.green.entry(l.texture).or_insert_with(|| {
                    lib.surface(l.texture).and_then(|(c, s)| s.decode(&c.data)).is_some_and(|im| grassy(&im.rgba))
                });
                if !blend && !plant { continue; }
                // A multiply pass darkens the original ground by its alpha.
                // Approximate that pass on the crossing texture with its
                // mean opacity, or a bright band appears along the join.
                let mut shade = 255;
                if blend {
                    for pass in b.layers.iter().skip(1).filter(|p| p.blend == 4) {
                        let a = *self.detail.entry(pass.texture).or_insert_with(|| {
                            lib.surface(pass.texture).and_then(|(c, s)| s.decode(&c.data))
                                .map_or(255, |im| mean_alpha(&im.rgba))
                        });
                        shade = scale(scale(shade, a), pass.color[3]);
                    }
                }
                for ix in b.indices.chunks_exact(3) {
                    let ids = [ix[0] as usize, ix[1] as usize, ix[2] as usize];
                    let p = ids.map(|k| Vec3::from(m.pos[k]));
                    let lo = p[0].min(p[1]).min(p[2]);
                    let hi = p[0].max(p[1]).max(p[2]);
                    if !lo.is_finite() || !hi.is_finite() { continue; }
                    let dist2 = at.distance_squared(at.clamp(lo, hi));
                    if dist2 > 80.0 * 80.0 { continue; }
                    let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
                    if n.y < 0.63 { continue; }
                    let t = ids.map(|k| Corner { pos: m.pos[k].into(), uv: m.uv[k].into(), normal: m.normal[k].into(), light: m.color[k] });
                    if blend {
                        mesh.join(t, l, shade);
                    }
                    if plant && n.y > 0.82 && dist2 < 42.0 * 42.0 {
                        mesh.sow(t, at.xz(), |q| {
                            !crate::weather_zones::in_liquid(world.env_flags(&Vect3::of(q.x, q.y + 0.08, q.z)))
                        });
                    }
                }
            }
        }
        mesh.fill_corners();
        let tex = render::library_textures(lib);
        self.strips = (!mesh.seams.pos.is_empty()).then(|| g.renderer.upload_ground(g.device, g.queue, &mesh.seams, &tex, false));
        self.blades = (!mesh.grass.pos.is_empty()).then(|| g.renderer.upload_ground(g.device, g.queue, &mesh.grass, &tex, true));
        #[cfg(not(target_arch="wasm32"))]
        if std::env::var_os("EQOA_GROUND_TRACE").is_some() {
            eprintln!("ground: {} shared edges, {} clumps, {} nearby zones", mesh.joins, mesh.cells.len(), self.near.len());
        }
    }

    pub fn draws(&self) -> impl Iterator<Item = render::Draw<'_>> {
        self.strips.iter().chain(self.blades.iter()).map(render::Draw::Model)
    }
}

fn mean_alpha(rgba: &[u8]) -> u8 {
    let n = (rgba.len()/4) as u64;
    if n == 0 { return 255; }
    let sum: u64 = rgba.chunks_exact(4).map(|p| p[3] as u64).sum();
    ((sum + n/2) / n) as u8
}

fn scale(value: u8, alpha: u8) -> u8 {
    ((value as u16 * alpha as u16 + 127) / 255) as u8
}

// Estimate a grass-bearing surface once from the local base colour. Avoid
// snow, water, sand, dark stone and the near-neutral colours of paths.
fn grassy(rgba: &[u8]) -> bool {
    let mut sum = [0u64; 3];
    let mut n = 0u64;
    for p in rgba.chunks_exact(4).step_by((rgba.len() / 4096).max(1)) {
        if p[3] < 128 { continue; }
        for i in 0..3 { sum[i] += p[i] as u64; }
        n += 1;
    }
    if n == 0 { return false; }
    let [r, g, b] = sum.map(|x| x / n);
    (46..195).contains(&g) && g >= r + 5 && g >= b + 14 && r > b
}

#[derive(Clone, Copy)]
struct Corner {
    pos: Vec3,
    uv: Vec2,
    normal: Vec3,
    light: [f32; 4],
}

type Edge = [[i32; 3]; 2];

impl Corner {
    fn key(self) -> [i32; 3] { (self.pos * 64.0).round().as_ivec3().to_array() }
}

#[derive(Clone, Copy)]
struct Face<'a> {
    points: [Corner; 3],
    layer: &'a Layer,
    shade: u8,
    joined: bool,
}

#[derive(Default)]
struct Landscape<'a> {
    edges: BTreeMap<Edge, (usize, usize)>,
    faces: Vec<Face<'a>>,
    neighbours: BTreeMap<([i32; 3], i32), usize>,
    falloff: BTreeMap<Edge, f32>,
    joins: usize,
    seams: Model,
    grass: Model,
    cells: BTreeSet<(i32, i32)>,
}

fn batch(l: Layer) -> Batch {
    Batch { material: -1, layers: vec![l], indices: vec![], lod: None }
}

impl<'a> Landscape<'a> {
    // Adjacent batches have separate vertices and UVs. Pair by world
    // position in three dimensions, even across a streamed zone boundary.
    fn join(&mut self, points: [Corner; 3], layer: &'a Layer, shade: u8) {
        let here = self.faces.len();
        self.faces.push(Face { points, layer, shade, joined: false });
        let keys = points.map(Corner::key);
        for side in 0..3 {
            let ab = [keys[side], keys[(side+1)%3]];
            if ab[0] == ab[1] { continue; }
            if let Some((other, opposite)) = self.edges.remove(&[ab[1], ab[0]]) {
                if self.faces[other].layer.texture != layer.texture {
                    self.joins += 1;
                    self.strip(here, side, other);
                    self.strip(other, opposite, here);
                }
            } else {
                self.edges.insert(ab, (here, side));
            }
        }
    }

    fn strip(&mut self, here: usize, side: usize, other: usize) {
        let mut t = self.faces[here].points;
        t.rotate_left(side);
        let [a,b,c] = t;
        let e = (b.pos - a.pos).xz();
        let altitude = e.perp_dot((c.pos - a.pos).xz()).abs() / e.length().max(0.001);
        if altitude < 0.04 { return; }
        let k = (2.2 / altitude).min(0.48);
        self.faces[here].joined = true;
        for p in [a,b] {
            self.neighbours.insert((p.key(), self.faces[here].layer.texture), other);
            self.falloff.insert([p.key(), c.key()], k);
        }
        self.overlay(other, &[(a,c,0.0),(b,c,0.0),(a,c,k),(b,c,k)]);
    }

    // At a bend, a fan of triangles can touch the boundary only at one
    // vertex. Continue the edge strips' falloff through that fan.
    fn fill_corners(&mut self) {
        if self.neighbours.is_empty() { return; }
        for i in 0..self.faces.len() {
            let face = self.faces[i];
            if face.joined { continue; }
            let [a,b,c] = face.points;
            for [p,q,r] in [[a,b,c],[b,c,a],[c,a,b]] {
                let Some(&other) = self.neighbours.get(&(p.key(), face.layer.texture)) else { continue };
                let end = |t: Corner| self.falloff.get(&[p.key(),t.key()]).copied()
                    .unwrap_or_else(|| (2.2 / p.pos.xz().distance(t.pos.xz()).max(0.001)).min(0.48));
                self.overlay(other, &[(p,q,0.0),(p,q,end(q)),(p,r,end(r))]);
            }
        }
    }

    // Project the neighbouring triangle's UVs onto the receiving face,
    // which supplies height, light and normals. Inactive bone index x
    // carries the blend weight on these unskinned synthetic vertices.
    fn overlay(&mut self, other: usize, vertices: &[(Corner, Corner, f32)]) {
        let Face { points: [u,v,w], layer: l, shade, .. } = self.faces[other];
        let e = (v.pos - u.pos).xz();
        let den = e.perp_dot((w.pos - u.pos).xz());
        if den.abs() < 0.001 { return; }
        let m = &mut self.seams;
        let mut layer = l.clone();
        layer.blend = 3;
        for c in &mut layer.color[..3] { *c = scale(*c, shade); }
        let bi = m.batches.iter().position(|b| b.layers[0] == layer).unwrap_or_else(|| {
            m.batches.push(batch(layer));
            m.batches.len()-1
        });
        let i = m.pos.len() as u32;
        for &(q,c,f) in vertices {
            let p = q.pos.lerp(c.pos,f);
            let x = (p-u.pos).xz();
            let uv = u.uv + (v.uv-u.uv)*(x.perp_dot((w.pos-u.pos).xz())/den) + (w.uv-u.uv)*(e.perp_dot(x)/den);
            // Keep both sides on the exact projected edge. A world-space
            // offset would shift the join by a pixel at close range.
            m.pos.push(p.to_array());
            m.normal.push(q.normal.lerp(c.normal,f).normalize_or_zero().to_array());
            m.uv.push(uv.to_array());
            m.color.push(std::array::from_fn(|j| q.light[j] + f*(c.light[j]-q.light[j])));
            m.bones.push([if f == 0.0 { 255 } else { 0 }, 255, 255, 255]);
        }
        m.batches[bi].indices.extend([i,i+1,i+2]);
        if vertices.len() == 4 { m.batches[bi].indices.extend([i+2,i+1,i+3]); }
    }

    fn sow(&mut self, t: [Corner; 3], center: Vec2, allowed: impl Fn(Vec3) -> bool) {
        let [a,b,c] = t.map(|p| p.pos.xz());
        let det = (b-a).perp_dot(c-a);
        if det.abs() < 0.0001 { return; }
        let lo = a.min(b).min(c).max(center - Vec2::splat(42.0)).floor().as_ivec2();
        let hi = a.max(b).max(c).min(center + Vec2::splat(42.0)).ceil().as_ivec2();
        for z in lo.y..hi.y {
            for x in lo.x..hi.x {
                let seed = hash((x as u32).wrapping_mul(0x984931ab) ^ (z as u32).wrapping_mul(0x87da4157));
                let p = Vec2::new(x as f32 + rnd(seed), z as f32 + rnd(seed ^ 7));
                if p.distance_squared(center) >= 42.0 * 42.0 { continue; }
                let u = (p-a).perp_dot(c-a)/det;
                let v = (b-a).perp_dot(p-a)/det;
                if u < 0.0 || v < 0.0 || u+v > 1.0 { continue; }
                let weights = [1.0-u-v, u, v];
                let interp = |values: [f32; 3]| Vec3::from(values).dot(weights.into());
                let root = Vec3::new(p.x, interp(t.map(|q| q.pos.y)), p.y);
                // World-anchored patches break up the regular cell spacing.
                let cover = (0.76*p.x + 0.42*p.y).sin() * (0.59*p.y - 0.31*p.x).sin();
                if rnd(seed ^ 13) < 0.14 - 0.34*cover { continue; }
                if !self.cells.contains(&(x,z)) && allowed(root) {
                    self.cells.insert((x,z));
                    let light = std::array::from_fn(|k| interp(t.map(|q| q.light[k])));
                    self.tuft(root, light, seed, cover);
                }
            }
        }
    }

    // Curved, tapered ribbons, lit on both sides. UV x is a pigment
    // variation and y the physical height used by the wind shader.
    fn tuft(&mut self, root: Vec3, light: [f32; 4], seed: u32, cover: f32) {
        let m = &mut self.grass;
        if m.batches.is_empty() {
            m.batches.push(batch(Layer { texture: 0, flags: 0, blend: 0, wrap: 0, color: [255;4], uv_rate: [0.0;2],
                uv_transform: [1.,0.,0.,0.,1.,0.,0.,0.,1.], lod_bias: 0.8, emissive: [0;4] }));
        }
        let size = (0.20 + 0.29 * rnd(seed ^ 81)) * (1.0 + 0.36 * cover);
        for j in 0..5 {
            let h = hash(seed ^ (j+123));
            let angle = (j as f32 * 2.4) + rnd(seed ^ 15) * 6.28;
            let (s,c) = angle.sin_cos();
            let forward = Vec3::new(c,0.0,s);
            let side = Vec3::new(-s,0.0,c);
            let height = size * (0.62 + rnd(h)*0.5);
            let origin = root + forward * rnd(h ^ 2)*0.21 - Vec3::Y * 0.045;
            let hue = 0.62*rnd(seed ^ 99) + 0.38*rnd(h ^ 5);
            let i = m.pos.len() as u32;
            for (t,w) in [(0.0,-1.0),(0.0,1.0),(0.56,-0.66),(0.56,0.66),(1.0,0.0)] {
                let p = origin + Vec3::Y * (t*height) + forward * (t*t*height*0.46) + side * (w*0.036);
                m.pos.push(p.to_array());
                m.normal.push((Vec3::Y + forward*0.43).normalize().to_array());
                m.uv.push([hue,t*height]);
                m.color.push(light);
            }
            for [a,b,c] in [[i,i+1,i+2],[i+2,i+1,i+3],[i+2,i+3,i+4]] {
                m.batches[0].indices.extend([a,b,c,c,b,a]);
            }
        }
    }
}

fn hash(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

fn rnd(x: u32) -> f32 { (hash(x) >> 8) as f32 / 16777216.0 }

#[cfg(test)]
mod tests {
    use super::*;
    fn point(x: f32, z: f32) -> Corner {
        Corner { pos: Vec3::new(x, 2.0, z), normal: Vec3::Y, light: [0.1, 0.2, 0.3, 0.8], uv: Vec2::new(x,z)/10.0 }
    }
    fn surface(texture: i32) -> Layer {
        Layer { texture, flags: 1, blend: 0, wrap: 0, color: [255;4], uv_rate: [0.;2],
            uv_transform: [1.,0.,0.,0.,1.,0.,0.,0.,1.], lod_bias: 0.8, emissive: [0;4] }
    }

    #[test]
    fn two_real_textures_cross_the_same_edge_with_finite_uvs() {
        let (left, right) = (surface(31), surface(72));
        let [a,b,c,d] = [point(0.,0.),point(0.,10.),point(10.,0.),point(10.,10.)];
        let mut land = Landscape::default();
        let alpha = mean_alpha(&[12,34,56,145, 0,0,0,205]);
        land.join([a,b,c],&left,alpha);
        assert!(land.seams.pos.is_empty());
        land.join([c,b,d],&right,255);
        let m = &land.seams;
        assert_eq!((m.pos.len(), m.batches.len()), (8,2));
        assert_eq!((m.batches[0].texture(),m.batches[1].texture()),(31,72));
        assert_eq!(m.batches[0].layers[0].color, [175,175,175,255]);
        assert_eq!(m.batches[1].layers[0].color, [255;4]);
        assert_eq!(m.bones.iter().map(|b|b[0]).collect::<Vec<_>>(),[255,255,0,0,255,255,0,0]);
        for (p,uv) in m.pos.iter().zip(&m.uv) {
            assert!((uv[0]-p[0]/10.).abs()<1e-5 && (uv[1]-p[2]/10.).abs()<1e-5);
        }
        land.join([b,a,point(-10.,10.)], &left, alpha);
        land.fill_corners();
        assert_eq!(land.seams.pos.len(), 11, "one corner-only triangle");
        assert_eq!(land.seams.pos[8], b.pos.to_array());
        assert_eq!(land.seams.pos[9], land.seams.pos[6], "same falloff on the common side");
        let mut uniform = Landscape::default();
        uniform.join([a,b,c],&left,255);
        uniform.join([c,b,d],&left,255);
        assert!(uniform.seams.pos.is_empty());
        let mut stacked = Landscape::default();
        stacked.join([a,b,c],&left,255);
        stacked.join([c,b,d].map(|q|Corner{pos:q.pos+Vec3::Y,..q}),&right,255);
        assert!(stacked.seams.pos.is_empty());
    }

    #[test]
    fn grass_stays_planted_across_camera_cells_and_skips_water() {
        assert!(grassy(&[95,120,71,255]));
        for rgb in [[155,140,94,255],[25,46,70,255],[222,238,236,255],[95,120,71,0]] {
            assert!(!grassy(&rgb));
        }
        let t = [point(0.,0.),point(0.,10.),point(10.,0.)];
        let mut a = Landscape::default();
        a.sow(t,Vec2::ZERO, |_|false);
        assert!(a.grass.pos.is_empty());
        a.sow(t,Vec2::ZERO, |_|true);
        let mut b = Landscape::default();
        b.sow(t,Vec2::new(11.,0.), |_|true);
        b.sow(t,Vec2::new(11.,0.), |_|true);
        assert!(!a.cells.is_empty());
        assert_eq!(a.grass.pos,b.grass.pos);
        assert_eq!(a.grass.pos.len(),25*a.cells.len());
        assert!(a.grass.pos.iter().zip(&a.grass.uv).all(|(p,uv)| (p[1]-uv[1]-1.955).abs()<1e-5));
    }

    #[test]
    fn camera_motion_and_switches_invalidate_only_when_needed() {
        let mut g = Ground::default();
        assert!(g.needs_update(Vec3::ZERO,false,true,false,0));
        assert!(!g.needs_update(Vec3::X,false,true,false,0));
        assert!(g.needs_update(Vec3::X,false,true,true,0));
        assert!(g.needs_update(Vec3::X,false,true,true,1));
        assert!(g.needs_update(Vec3::X*15.,false,true,true,1));
        assert!(g.needs_update(Vec3::X*15.,true,true,true,1));
    }
}
