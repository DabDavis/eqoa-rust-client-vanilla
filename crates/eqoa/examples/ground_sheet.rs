// What a world's ground is drawn with: every texture that is the base layer
// of its terrain's walkable triangles, with how much ground it covers and
// where, and each one's picture written out to be looked at. How
// `footprints`' list of sand and snow was made.
//
//   ground_sheet <iso> <out folder> <WORLD.ESF>...
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

#[derive(Default)]
struct Use {
    area: f64,
    /// by (world, zone): the area there and a place on it
    zones: BTreeMap<(String, usize), (f64, [f32; 3], f64)>,
    blends: BTreeSet<(usize, i32)>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (iso_path, out) = (&args[0], std::path::Path::new(&args[1]));
    let mut disc = iso::Iso::open(iso_path).unwrap();
    let mut all: BTreeMap<i32, Use> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for world in &args[2..] {
        let mut lib = esf::Library::new();
        let f = lib.add(world, esf::Container::open(disc.read(world).unwrap()).unwrap());
        for zi in 0..lib.zone_count(f) {
            let Some((zf, zn)) = lib.zone(f, zi) else { continue };
            let Some(m) = lib.build_terrain(zf, zn) else { continue };
            for b in &m.batches {
                for (k, l) in b.layers.iter().enumerate().filter(|(_, l)| l.texture != 0) {
                    if seen.insert(l.texture)
                        && let Some(im) = lib.surface(l.texture).and_then(|(c, s)| s.decode(&c.data))
                    {
                        let file = std::fs::File::create(out.join(format!("{:08X}.png", l.texture))).unwrap();
                        let mut e = png::Encoder::new(file, im.width, im.height);
                        e.set_color(png::ColorType::Rgba);
                        e.write_header().unwrap().write_image_data(&im.rgba).unwrap();
                    }
                    let u = all.entry(l.texture).or_default();
                    u.blends.insert((k, l.blend));
                    if k > 0 {
                        continue;
                    }
                    for t in b.indices.chunks_exact(3) {
                        let p = [0, 1, 2].map(|i| glam::Vec3::from(m.pos[t[i] as usize]));
                        let n = (p[1] - p[0]).cross(p[2] - p[0]);
                        let a = n.length() as f64 / 2.0;
                        if a <= 0.0 || (n.y / n.length()) < 0.6 {
                            continue;
                        }
                        u.area += a;
                        let z = u.zones.entry((world.clone(), zi)).or_default();
                        z.0 += a;
                        if a > z.2 {
                            z.1 = ((p[0] + p[1] + p[2]) / 3.0).into();
                            z.2 = a;
                        }
                    }
                }
            }
        }
    }
    let mut tsv = std::fs::File::create(out.join("ground.tsv")).unwrap();
    let mut rows: Vec<_> = all.into_iter().collect();
    rows.sort_by(|a, b| b.1.area.total_cmp(&a.1.area));
    for (id, u) in rows {
        let mut z: Vec<_> = u.zones.iter().collect();
        z.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        let z: Vec<String> = z.iter().take(6).map(|((w, i), (a, p, _))| format!("{w}:{i}:{a:.0}@{:.0},{:.0},{:.0}", p[0], p[1], p[2])).collect();
        writeln!(tsv, "{id:08X}\t{:.0}\t{:?}\t{}", u.area, u.blends, z.join(" ")).unwrap();
    }
}
