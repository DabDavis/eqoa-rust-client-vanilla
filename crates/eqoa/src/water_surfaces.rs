//! Which of a zone's surfaces are water, for Improved Water (Options >
//! Extended > Graphics > World; `render::water` draws them). Found from the
//! game's own liquid volumes (`World::env_flags`), never guessed from a
//! texture's name or colour; the vertices, the collision and the swimming
//! are untouched. The November liquids pilot's rules for water, as the owner
//! passed them (its lava, slime, mud and disease left out):
//!
//! Only static, near-horizontal triangles whose first layer is alpha blended
//! can be water. At seven points inside each, check for pure water below and
//! dry air above at 0.04 and 0.12 game units. On a gently rising river the
//! near check below can reach a little farther on part of the triangle.
//! Every placement of a model must pass: a texture used again elsewhere
//! never tags another model.
//!
//! A batch partly water (a shore's: its triangles over the land fail the
//! probes) is split in two, its water and then the rest, each in its order,
//! only where it has one layer and one placement: split otherwise, its layers
//! and instances would be drawn in another order. The pilot cut such a batch
//! at every change between water and not, and round Freeport that doubled the
//! zones' draw calls (1,654 to 3,297) for the same picture: within one batch
//! every triangle has the one material and a flat sheet's triangles do not
//! lie over one another, so the order between the two halves shows nothing.
//!
//! Run only while the option is on (`stream`): with it off, a zone is built
//! exactly as before.

use crate::scene;
use esf::{Batch, Model};
use glam::{Mat4, Vec3};
use vi::fpu::Ee;
use vi::vect::Vect3;
use vi::world::World;

/// How far below and above a point it is probed.
const PROBES: [f32; 2] = [0.04, 0.12];
/// How near to up a water triangle's normal is (its cosine).
const MIN_UP: f32 = 0.995;
/// The grade allowed to rise more than the nearest probe distance. Broad
/// river triangles can span several height steps while staying nearly level.
const MAX_RIVER_GRADE: f32 = 0.01;
/// At Mayfly Glade the river mesh rises two height steps across a triangle
/// and can sit almost that far above the water volume near its high edge.
const RIVER_GAP: f32 = 2.0 / 32.0;
/// The points inside a triangle probed, as weights of its corners.
const SAMPLES: [[f32; 3]; 7] = [
    [1.0 / 3.0; 3],
    [0.8, 0.1, 0.1],
    [0.1, 0.8, 0.1],
    [0.1, 0.1, 0.8],
    [0.45, 0.45, 0.1],
    [0.45, 0.1, 0.45],
    [0.1, 0.45, 0.45],
];

/// A volume's flag of water (`World::env_flags`), and of none.
const WATER: u32 = 1;
const DRY: u32 = 0;

/// Tags the water of a zone's static scene before it is uploaded
/// (`esf::Model::water_batches`). Returns the triangles tagged (each of a
/// mesh once, however many placements it has). The animated props stay out
/// of `scene.parts` (`scene::zones(..., true)`) and are not looked at.
pub fn annotate_scene(scene: &mut scene::Scene, world: &World<Ee>) -> usize {
    annotate_with(scene, |p| world.env_flags(&Vect3::of(p.x, p.y, p.z)))
}

/// Whether a model can carry water: not skinned, no levels, no weights.
fn eligible(model: &Model) -> bool {
    !model.skinned && model.lod_dists.is_empty() && model.weights.iter().flatten().all(|&w| w == 0)
}

/// Whether the world triangle `p` is a water surface by the volumes `env`.
fn water_triangle(p: [Vec3; 3], env: &mut impl FnMut(Vec3) -> u32) -> bool {
    if !p.iter().all(|p| p.is_finite()) {
        return false;
    }
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let area2 = n.length_squared();
    let low = p.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
    let high = p.iter().map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let up2 = n.y * n.y;
    let shallow = n.x * n.x + n.z * n.z <= up2 * MAX_RIVER_GRADE * MAX_RIVER_GRADE;
    if !area2.is_finite() || area2 <= 1e-12 || up2 < area2 * MIN_UP * MIN_UP || (high - low > PROBES[0] && !shallow) {
        return false;
    }
    // Allow a dry gap only on a river that rises at least that much. At
    // least one sample must still touch water at the normal near distance,
    // so a separate sheet floating above the river cannot qualify.
    let river = shallow && high - low >= RIVER_GAP;
    let [near, far] = PROBES;
    let mut touches_water = false;
    for w in SAMPLES {
        let at = p[0] * w[0] + p[1] * w[1] + p[2] * w[2];
        match env(at - Vec3::Y * near) {
            WATER => touches_water = true,
            DRY if river && env(at - Vec3::Y * RIVER_GAP) == WATER => {}
            _ => return false,
        }
        if env(at + Vec3::Y * near) != DRY || env(at - Vec3::Y * far) != WATER || env(at + Vec3::Y * far) != DRY {
            return false;
        }
    }
    touches_water
}

/// The height of the water's top under or round `at` (Character Reflections'
/// plane): from 3 over `at` down to 8 under it, the first step
/// from dry above to water below, then halved to about a hundredth. `None`
/// where there is none (dry land, or the eye deep under the water).
pub fn surface_near(world: &World<Ee>, at: Vec3) -> Option<f32> {
    surface_with(at, |p| world.env_flags(&Vect3::of(p.x, p.y, p.z)))
}

fn surface_with(at: Vec3, mut env: impl FnMut(Vec3) -> u32) -> Option<f32> {
    const STEP: f32 = 0.25;
    let mut above = at.y + 3.0;
    let mut dry = env(Vec3::new(at.x, above, at.z)) == DRY;
    while above > at.y - 8.0 {
        let below = above - STEP;
        let here = env(Vec3::new(at.x, below, at.z));
        if dry && here == WATER {
            let (mut hi, mut lo) = (above, below);
            for _ in 0..5 {
                let mid = (hi + lo) * 0.5;
                if env(Vec3::new(at.x, mid, at.z)) == WATER {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return Some((hi + lo) * 0.5);
        }
        dry = here == DRY;
        above = below;
    }
    None
}

fn annotate_with(scene: &mut scene::Scene, mut env: impl FnMut(Vec3) -> u32) -> usize {
    scene.parts.iter_mut().map(|(model, mats)| annotate_model(model, mats, &mut env)).sum()
}

fn annotate_model(model: &mut Model, mats: &[scene::Mat], env: &mut impl FnMut(Vec3) -> u32) -> usize {
    model.water_batches.clear();
    if !eligible(model) || mats.is_empty() {
        return 0;
    }
    // finite affine placements only: a malformed one is never turned into a
    // plausible lookup in the volumes
    if mats.iter().any(|m| !m.iter().flatten().all(|v| v.is_finite()) || m[0][3] != 0.0 || m[1][3] != 0.0 || m[2][3] != 0.0 || m[3][3] != 1.0) {
        return 0;
    }
    let transforms: Vec<_> = mats.iter().map(Mat4::from_cols_array_2d).collect();
    let mut tags = Vec::with_capacity(model.batches.len());
    let mut batches = Vec::with_capacity(model.batches.len());
    let mut count = 0;
    for b in std::mem::take(&mut model.batches) {
        let candidate = b.layers.first().is_some_and(|l| l.blend == 3);
        if !candidate || b.indices.is_empty() || b.indices.len() % 3 != 0 {
            batches.push(b);
            tags.push(false);
            continue;
        }
        let wet: Vec<bool> = b
            .indices
            .chunks_exact(3)
            .map(|t| {
                let corner = |k: usize| model.pos.get(t[k] as usize).map(|p| Vec3::from(*p));
                let (Some(a), Some(c), Some(d)) = (corner(0), corner(1), corner(2)) else { return false };
                transforms.iter().all(|m| water_triangle([a, c, d].map(|p| m.transform_point3(p)), env))
            })
            .collect();
        let all = wet.iter().all(|&w| w);
        if all || !wet.contains(&true) || b.layers.len() > 1 || mats.len() > 1 {
            if all {
                count += wet.len();
            }
            tags.push(all);
            batches.push(b);
            continue;
        }
        // in two: the half its first triangle is in, then the other
        for kind in [wet[0], !wet[0]] {
            let indices: Vec<u32> = b.indices.chunks_exact(3).zip(&wet).filter(|&(_, &w)| w == kind).flat_map(|(t, _)| t.iter().copied()).collect();
            if kind {
                count += indices.len() / 3;
            }
            batches.push(Batch { material: b.material, layers: b.layers.clone(), indices, lod: b.lod });
            tags.push(kind);
        }
    }
    model.batches = batches;
    if tags.contains(&true) {
        model.water_batches = tags;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(blend: i32) -> esf::Layer {
        esf::Layer { flags: 1, texture: 42, wrap: 0, blend, color: [255; 4], uv_transform: [0.0; 9], lod_bias: 0.8, uv_rate: [0.01, -0.02], emissive: [0; 4] }
    }

    /// `n` flat triangles 3 units apart along x, one batch, an alpha layer.
    fn mesh(n: usize) -> Model {
        let pos: Vec<_> = (0..n)
            .flat_map(|k| {
                let x = k as f32 * 3.0;
                [[x, 0.0, 0.0], [x + 1.0, 0.0, 0.0], [x, 0.0, 1.0]]
            })
            .collect();
        let indices = (0..pos.len() as u32).collect();
        Model {
            uv: vec![[0.2, 0.7]; pos.len()],
            normal: vec![[0.0, 1.0, 0.0]; pos.len()],
            color: vec![[0.1, 0.2, 0.3, 1.0]; pos.len()],
            bones: vec![[255; 4]; pos.len()],
            weights: vec![[0; 4]; pos.len()],
            pos,
            batches: vec![Batch { material: 7, layers: vec![layer(3)], indices, lod: Some(2) }],
            triangles: n as u32,
            parts: 1,
            ..Default::default()
        }
    }

    /// Water under y 0, air over it.
    fn water(p: Vec3) -> u32 {
        if p.y < 0.0 { WATER } else { DRY }
    }

    fn triangle() -> [Vec3; 3] {
        [Vec3::ZERO, Vec3::X, Vec3::Z]
    }

    fn annotate(m: &mut Model, env: impl FnMut(Vec3) -> u32) -> usize {
        annotate_model(m, &[render::IDENTITY], &mut { env })
    }

    #[test]
    fn the_water_s_top_is_found_over_or_under_the_point() {
        let at = |y| surface_with(Vec3::new(3.0, y, 4.0), water);
        // on a dock 2.7 over the water, wading in it, and dry land far over it
        assert!(at(2.7).is_some_and(|h| h.abs() < 0.01), "{:?}", at(2.7));
        assert!(at(-1.0).is_some_and(|h| h.abs() < 0.01), "{:?}", at(-1.0));
        assert_eq!(at(20.0), None);
        // deep under it, and land with no water at all
        assert_eq!(at(-6.0), None);
        assert_eq!(surface_with(Vec3::ZERO, |_| DRY), None);
    }

    #[test]
    fn a_pure_water_surface_either_winding_and_moved() {
        assert!(water_triangle(triangle(), &mut water));
        let [a, b, c] = triangle();
        assert!(water_triangle([a, c, b], &mut water), "the winding never matters");
        let mut m = mesh(1);
        let mats = [render::IDENTITY, Mat4::from_translation(Vec3::new(5.0, 0.0, 7.0)).to_cols_array_2d()];
        assert_eq!(annotate_model(&mut m, &mats, &mut water), 1, "a mesh's triangle counted once");
        assert_eq!(m.water_batches, [true]);
        let lift = [Mat4::from_translation(Vec3::new(1.0, 3.0, 0.0)).to_cols_array_2d()];
        assert_eq!(annotate_model(&mut m, &lift, &mut |p| if p.y < 3.0 { WATER } else { DRY }), 1);
    }

    #[test]
    fn a_shallow_rise_in_a_river_mesh_keeps_the_water_shader() {
        let mut m = mesh(2);
        m.pos = vec![[0.0, 0.0, 0.0], [125.0, 0.0, 0.0], [125.0, -0.15625, -119.0], [0.0, 0.0, 0.0], [0.0, 0.0, 89.0], [125.0, 0.0, 0.0]];
        let env = |p: Vec3| if p.y < p.z.min(0.0) * (0.15625 / 119.0) { WATER } else { DRY };
        assert_eq!(annotate(&mut m, env), 2);
        assert_eq!(m.water_batches, [true], "both triangles draw with the same water shader");
        assert_eq!(m.batches[0].indices, [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn mayfly_glade_river_mesh_rises_above_the_collision_surface() {
        // The visible sheet rises two height steps across the river. Near
        // its high edge the first probe is still in air, even at midstream.
        let river = [Vec3::ZERO, Vec3::new(125.0, 0.0625, 0.0), Vec3::new(0.0, 0.0625, 58.0)];
        let volume = |p: Vec3| if p.y < 0.01 - p.x * 0.0001 { WATER } else { DRY };
        assert!(water_triangle(river, &mut { volume }));
        assert!(water_triangle([river[0], river[2], river[1]], &mut { volume }));

        // A separate sheet hovering over the whole surface, a larger gap,
        // a bank and a different liquid just beneath the mesh must all fail.
        let depth = |p: Vec3| (p.x / 125.0 + p.z / 58.0) * 0.0625 - p.y;
        assert!(!water_triangle(river, &mut |p| if depth(p) > 0.05 { WATER } else { DRY }));
        assert!(!water_triangle(river, &mut |p| volume(p + Vec3::Y * 0.02)));
        assert!(!water_triangle(river, &mut |p| if p.x > 90.0 { DRY } else { volume(p) }));
        assert!(!water_triangle(river, &mut |p| if p.x > 90.0 && depth(p) < 0.05 && depth(p) > 0.0 { 4 } else { volume(p) }));
    }

    #[test]
    fn dry_other_liquids_and_unknown_are_not_water() {
        // slime 2, lava 4, mud 8, their mixtures, and a point in no leaf
        for below in [0, 2, 4, 8, 3, 5, 9, u32::MAX] {
            assert!(!water_triangle(triangle(), &mut |p| if p.y < 0.0 { below } else { DRY }), "below={below}");
        }
        for above in [1, 2, 4, 8, u32::MAX] {
            assert!(!water_triangle(triangle(), &mut |p| if p.y < 0.0 { WATER } else { above }), "above={above}");
        }
        assert!(!water_triangle(triangle(), &mut |p| if p.y < -0.1 { 4 } else { water(p) }), "both depths below must be water");
        assert!(!water_triangle(triangle(), &mut |p| if p.y > 0.1 { u32::MAX } else { water(p) }), "both heights above must be dry");
    }

    #[test]
    fn other_surfaces_bad_geometry_and_a_volume_s_border_are_not() {
        for dy in [-0.08, 0.08] {
            assert!(!water_triangle(triangle().map(|p| p + Vec3::Y * dy), &mut water));
        }
        assert!(!water_triangle([Vec3::ZERO, Vec3::X, Vec3::Y], &mut water), "upright");
        assert!(!water_triangle([Vec3::ZERO, Vec3::X, Vec3::new(0.0, 0.2, 1.0)], &mut water), "sloped");
        assert!(!water_triangle([Vec3::ZERO, Vec3::X * 100.0, Vec3::new(0.0, 0.05, 100.0)], &mut water), "partly above the water");
        assert!(!water_triangle([Vec3::ZERO, Vec3::X * 100.0, Vec3::new(0.0, 2.0, 100.0)], &mut |p| if p.y < p.z * 0.02 { WATER } else { DRY }), "too steep across a large height change");
        assert!(!water_triangle([Vec3::ZERO; 3], &mut water));
        assert!(!water_triangle([Vec3::splat(f32::NAN), Vec3::X, Vec3::Z], &mut water));
        assert!(!water_triangle([Vec3::ZERO, Vec3::X * 4.0, Vec3::Z * 4.0], &mut |p| if p.x > 2.0 { DRY } else { water(p) }), "the centre alone would miss the border");
    }

    #[test]
    fn a_part_water_batch_becomes_two_keeping_every_index_layer_vertex_and_level() {
        let mut m = mesh(5);
        let old = m.clone();
        let env = |p: Vec3| if [0, 1, 3].contains(&((p.x / 3.0).floor() as i32)) { water(p) } else { DRY };
        assert_eq!(annotate(&mut m, env), 3);
        // water, dry, water, dry: two batches, not four
        assert_eq!(m.water_batches, [true, false]);
        assert_eq!(m.batches.iter().map(|b| b.indices.len()).collect::<Vec<_>>(), [9, 6]);
        let tri = |k: u32| [3 * k, 3 * k + 1, 3 * k + 2];
        assert_eq!(m.batches[0].indices, [tri(0), tri(1), tri(3)].concat(), "the water in its order");
        assert_eq!(m.batches[1].indices, [tri(2), tri(4)].concat(), "the rest in its order");
        // starting dry: the dry half first
        let mut d = mesh(3);
        assert_eq!(annotate(&mut d, |p: Vec3| if p.x > 2.0 { water(p) } else { DRY }), 2);
        assert_eq!(d.water_batches, [false, true]);
        assert_eq!(d.batches[0].indices, tri(0));
        for b in &m.batches {
            assert_eq!((b.material, b.lod), (old.batches[0].material, old.batches[0].lod));
            assert_eq!(b.layers, old.batches[0].layers);
        }
        assert_eq!((&m.pos, &m.uv, &m.normal, &m.color, &m.bones, &m.weights), (&old.pos, &old.uv, &old.normal, &old.color, &old.bones, &old.weights));
        assert_eq!((m.parts, m.triangles, m.skinned, m.missing), (old.parts, old.triangles, old.skinned, old.missing));
        let once: Vec<_> = m.batches.iter().map(|b| b.indices.clone()).collect();
        assert_eq!(annotate(&mut m, env), 3, "tagged twice, the same");
        assert_eq!(m.batches.iter().map(|b| b.indices.clone()).collect::<Vec<_>>(), once);
    }

    #[test]
    fn opaque_skinned_weighted_levelled_and_malformed_stay_as_they_are() {
        let mut cases = Vec::new();
        for blend in [0, 1, 2, 4] {
            let mut m = mesh(1);
            m.batches[0].layers[0].blend = blend;
            cases.push(m);
        }
        let mut m = mesh(1);
        m.skinned = true;
        cases.push(m);
        let mut m = mesh(1);
        m.weights[0][0] = 127;
        cases.push(m);
        let mut m = mesh(1);
        m.lod_dists = vec![10.0];
        cases.push(m);
        let mut m = mesh(1);
        m.batches[0].indices.push(0);
        cases.push(m);
        let mut m = mesh(1);
        m.batches[0].indices[0] = 999;
        cases.push(m);
        let mut m = mesh(1);
        m.batches[0].layers.clear();
        cases.push(m);
        for mut m in cases {
            let before: Vec<_> = m.batches.iter().map(|b| b.indices.clone()).collect();
            assert_eq!(annotate(&mut m, water), 0);
            assert!(m.water_batches.is_empty(), "no tags at all");
            assert_eq!(m.batches.iter().map(|b| b.indices.clone()).collect::<Vec<_>>(), before);
        }
        let mut m = mesh(1);
        let mut bad = render::IDENTITY;
        bad[3][0] = f32::INFINITY;
        assert_eq!(annotate_model(&mut m, &[bad], &mut water), 0);
        assert_eq!(annotate_model(&mut m, &[], &mut water), 0);
    }

    #[test]
    fn placements_and_layers_are_never_reordered() {
        let mixed = |p: Vec3| if p.x < 2.0 { water(p) } else { DRY };
        let mats = [render::IDENTITY, Mat4::from_translation(Vec3::X * 10.0).to_cols_array_2d()];
        let mut m = mesh(1);
        assert_eq!(annotate_model(&mut m, &mats, &mut { mixed }), 0, "one placement on dry ground: none");
        assert!(m.water_batches.is_empty());
        let mut m = mesh(2);
        let old = m.batches[0].indices.clone();
        m.batches[0].layers.push(layer(1));
        assert_eq!(annotate(&mut m, mixed), 0, "a part-water batch of two layers stays whole");
        assert_eq!(m.batches.len(), 1);
        assert_eq!(m.batches[0].indices, old);
        assert_eq!(m.batches[0].layers, [layer(3), layer(1)]);
        assert_eq!(annotate(&mut m, water), 2, "all water: no split needed");
        let mut m = mesh(2);
        assert_eq!(annotate_model(&mut m, &[render::IDENTITY; 2], &mut { mixed }), 0, "a part-water batch of two placements stays whole");
        assert_eq!(m.batches.len(), 1);
        assert_eq!(m.batches[0].indices, old);
    }

    #[test]
    fn the_scene_s_matrices_lights_and_bounds_are_untouched() {
        let mats = vec![render::IDENTITY, Mat4::from_translation(Vec3::X).to_cols_array_2d()];
        let mut scene = scene::Scene {
            parts: vec![(mesh(1), mats.clone())],
            statics: vec![vec![[0.2, 0.4, 0.6, 1.0]; 2]],
            baked: vec![true],
            hsprites: Vec::new(),
            bounds: (Vec3::ZERO, Vec3::ONE),
            summary: "original".into(),
        };
        let statics = scene.statics.clone();
        assert_eq!(annotate_with(&mut scene, water), 1);
        assert_eq!(scene.parts[0].1, mats);
        assert_eq!(scene.statics, statics);
        assert_eq!(scene.baked, vec![true]);
        assert_eq!(scene.bounds, (Vec3::ZERO, Vec3::ONE));
        assert_eq!(scene.summary, "original");
    }

    /// On the player's own disc only (`EQOA_WATER_TEST_ISO` names it): the
    /// zones round Freeport tag water, and how long it takes. Only counts and
    /// times are printed.
    #[test]
    #[ignore = "needs EQOA_WATER_TEST_ISO: the Frontiers disc"]
    fn freeport_s_water_on_the_disc() {
        use crate::stream::ZoneSource;
        let path = std::path::PathBuf::from(std::env::var_os("EQOA_WATER_TEST_ISO").expect("EQOA_WATER_TEST_ISO"));
        let mut lib = esf::Library::new();
        let file = lib.add("TUNARIA.ESF", crate::stream::open_file(&path, "TUNARIA.ESF").unwrap());
        let world = World::<Ee>::load(&lib, file).expect("Tunaria's collision");
        let centre = |b: &vi::geom::BBox<Ee>| Vec3::new((b.min.x.0 + b.max.x.0) * 0.5, (b.min.y.0 + b.max.y.0) * 0.5, (b.min.z.0 + b.max.z.0) * 0.5);
        let at = centre(world.zone_bounds.get(84).expect("Freeport's zone 84"));
        let mut zones: Vec<_> = world.zone_bounds.iter().enumerate().map(|(k, b)| (centre(b).distance_squared(at), k)).collect();
        zones.sort_by(|a, b| a.0.total_cmp(&b.0));
        let zones: Vec<_> = zones.into_iter().take(9).map(|(_, k)| k).collect();
        let mut src = crate::stream::FileZones::open(&path, "TUNARIA.ESF").unwrap();
        for &zi in &zones {
            if lib.zone(file, zi).is_none() {
                let (off, len) = lib.zone_range(file, zi).expect("zone range");
                src.request(zi, off, len);
                let (got, bytes) = src.poll().expect("the zone read");
                assert_eq!(got, zi);
                crate::stream::install(&mut lib, file, zi, bytes.unwrap()).unwrap();
            }
        }
        let world = World::<Ee>::load(&lib, file).unwrap();
        let mut total = 0;
        for zi in zones {
            let (zf, zn) = lib.zone(file, zi).expect("installed");
            let mut scene = scene::zones(&lib, zf, &[zn], &format!("zone {zi}"), true);
            let batches = |s: &scene::Scene| s.parts.iter().map(|(m, _)| m.batches.len()).sum::<usize>();
            let before = batches(&scene);
            let t = std::time::Instant::now();
            let tagged = annotate_scene(&mut scene, &world);
            println!("WATER zone={zi} tagged={tagged} took={:?} batches {before} -> {}", t.elapsed(), batches(&scene));
            total += tagged;
        }
        println!("WATER total={total}");
        assert!(total > 0, "Freeport's harbour is water");
    }
}
