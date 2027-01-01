//! `vi::field` (the flora denser or farther than the game's) against
//! `flora::System::render`, which draws the game's: the same plants, each as
//! far faded and grown in, the farthest ring first and the near ones farthest
//! first; and what the field adds: a model's plants in a ring one run, a share
//! of the plants, the leans, and its following the grid as it moves. Over flora_density.rs's scene.

use ee::libm::{cosf, sinf};
use std::collections::BTreeMap;
use vi::field::{Field, LEAN_MOST, Mover, SORTED, bent, ease, key, lean, ring};
use vi::flora::{Dist, FloraModel, FloraScene, Frustum, QueryTriList, Set, System, ZoneFlora};
use vi::fpu::{Ee, F};
use vi::geom::{BBox, Plane, Sphere};
use vi::vect::Vect3;
use vi::world::Grid;

type M = Ee;

struct Fake {
    grid: Grid<M>,
    zone: ZoneFlora<M>,
    soup: Vec<(i32, [Vect3<M>; 3])>,
}

impl FloraScene<M> for Fake {
    fn grid_rows(&self) -> i32 {
        self.grid.rows
    }
    fn grid_cols(&self) -> i32 {
        self.grid.cols
    }
    fn grid_center(&self, a: i32, b: i32) -> Vect3<M> {
        self.grid.center(a, b)
    }
    fn grid_offset(&self, v: &Vect3<M>) -> (i32, i32, Vect3<M>) {
        self.grid.offset(v)
    }
    fn world_bbox(&self) -> BBox<M> {
        self.grid.bbox
    }
    fn find_zone(&self, _: &Vect3<M>) -> i32 {
        0
    }
    fn flora(&self, zone: i32) -> Option<&ZoneFlora<M>> {
        (zone == 0).then_some(&self.zone)
    }
    fn query(&mut self, _: &BBox<M>, l: &mut QueryTriList<M>) {
        for (idx, v) in &self.soup {
            l.intersect(*idx, &v[0], &v[1], &v[2]);
        }
    }
    fn time(&self) -> i64 {
        1234
    }
}

/// Four plants over a height field round `AT`, 7.3 to a side, wide enough for
/// the grid at 3x and a run past it.
fn scene() -> Fake {
    scene_of(16)
}

/// `scene` with plants on that many sixteenths of its ground: at 5 fewer than
/// a system draws at the most, at any distance and density.
fn scene_of(green: u32) -> Fake {
    let origin = Vect3::of(1000.0, 0.0, 1000.0);
    let bbox = BBox { min: Vect3::of(0.0, -150.0, 0.0), max: Vect3::of(4000.0, 420.0, 4000.0) };
    let grid = Grid { bbox, rows: 2, cols: 2, subdiv: 4, cell_size: F::new(2000.0), origin, regions: Vec::new() };
    let mut zone = ZoneFlora::<M>::default();
    for m in 0..4 {
        zone.models.push(FloraModel { sprite: m, ..Default::default() });
    }
    for (id, model, weight, scale, jitter) in [(0u32, 0, 0.05f32, 1.0f32, 0.2f32), (1, 1, 0.02, 1.0, 0.2), (0, 2, 0.04, 1.0, 0.2), (1, 3, 0.1, 0.7, 0.0), (3, 0, 0.3, 1.5, 0.5)] {
        zone.dists.push(Dist { id, model, weight: F::new(weight), scale: F::new(scale), jitter: F::new(jitter), ..Default::default() });
    }
    zone.sets.push(Set { first: 0, count: 3, ..Default::default() });
    zone.sets.push(Set { first: 3, count: 2, ..Default::default() });
    zone.precalc(|s| Some((100 + s, 200 + s, Sphere { c: Vect3::of(0.0, 0.4, 0.0), r: F::new(0.5) })));
    let h = |x: f32, z: f32| 30.0 + 6.0 * sinf(x * 0.05) * cosf(z * 0.07) + 1.2 * sinf(x * 0.31 + z * 0.17);
    let p = |x: f32, z: f32| Vect3::of(x, h(x, z), z);
    let (s, x0, z0) = (7.3f32, 1720.37f32, 830.21f32);
    let mut soup = Vec::new();
    let mut k = 0u32;
    for i in 0..56 {
        for j in 0..50 {
            let (xa, xb) = (x0 + i as f32 * s, x0 + (i + 1) as f32 * s);
            let (za, zb) = (z0 + j as f32 * s, z0 + (j + 1) as f32 * s);
            for tri in [[p(xa, za), p(xb, za), p(xa, zb)], [p(xb, za), p(xb, zb), p(xa, zb)]] {
                k += 1;
                let set = match k.wrapping_mul(2_654_435_761) >> 29 {
                    _ if k.wrapping_mul(0x85EB_CA77) >> 28 >= green => -1,
                    0 => -1,
                    1..=4 => 0,
                    _ => 1,
                };
                soup.push((set, tri));
            }
        }
    }
    Fake { grid, zone, soup }
}

const AT: [f32; 3] = [1905.0, 34.0, 1012.0];

fn eye(at: [f32; 3]) -> Vect3<M> {
    Vect3::of(at[0], at[1], at[2])
}

/// A view's six planes, normals inward: a box of 1000 round `at`, and with
/// `wedge` its two sides turned in to a view about 60 degrees wide along +x.
fn planes(at: [f32; 3], wedge: bool) -> [[f32; 4]; 6] {
    let mut out = [[0.0; 4]; 6];
    for (k, p) in out.iter_mut().enumerate() {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        p[k / 2] = s;
        p[3] = 1000.0 - s * at[k / 2];
    }
    if wedge {
        let (c, s) = (0.5f32, 0.866_025_4f32);
        out[0] = [c, 0.0, s, -(c * at[0] + s * at[2])];
        out[1] = [c, 0.0, -s, -(c * at[0] - s * at[2])];
    }
    out
}

/// `planes` as `render` takes them (`cull_sphere`'s, normals outward).
fn frustum(planes: &[[f32; 4]; 6]) -> Frustum<M> {
    let mut f = Frustum::<M>::default();
    for (p, q) in planes.iter().zip(f.planes.iter_mut()) {
        *q = Plane { n: Vect3::of(-p[0], -p[1], -p[2]), d: F::new(-p[3]) };
    }
    f
}

fn system(distance: u16, density: u8, sc: &mut Fake, at: [f32; 3]) -> System<M> {
    let mut sys = System::<M> { distance, density, ..Default::default() };
    sys.update(sc, &eye(at));
    sys
}

/// A plant as drawn: its matrix and its fade.
type Seen = ([[f32; 4]; 4], f32);

fn root(m: &[[f32; 4]; 4]) -> [u32; 3] {
    [m[3][0].to_bits(), m[3][1].to_bits(), m[3][2].to_bits()]
}

/// The field's plants, by model and root.
fn stood(f: &Field) -> BTreeMap<(i32, [u32; 3]), Seen> {
    f.stands().flat_map(|(prim, s)| s.places.iter().zip(&s.fades).map(move |(m, a)| ((prim, root(m)), (*m, a[3])))).collect()
}

/// `render`'s, the same way.
fn rendered(sys: &mut System<M>, view: &[[f32; 4]; 6], at: [f32; 3]) -> BTreeMap<(i32, [u32; 3]), Seen> {
    sys.render(&frustum(view), &eye(at)).iter().map(|d| (d.world.to_cols(), d.prim, d.alpha.0)).map(|(m, prim, a)| ((prim, root(&m)), (m, a))).collect()
}

/// Alike to a ten-thousandth: the EE's arithmetic chops where the host's
/// rounds.
fn alike(a: &Seen, b: &Seen) -> bool {
    (a.1 - b.1).abs() < 1e-4 && a.0.iter().flatten().zip(b.0.iter().flatten()).all(|(x, y)| (x - y).abs() <= 1e-4 * x.abs().max(1.0))
}

/// The plants the field draws are `render`'s, model for model, root for root,
/// as far faded and grown in, at every distance and density the options
/// have; a plant on an edge (the radius, a side of the view) may fall either
/// way, no more than one in a thousand. The control: a plant moved is not
/// found.
#[test]
fn the_same_plants_as_the_games_own_way() {
    let mut sc = scene_of(5);
    for (distance, density) in [(100u16, 2u8), (100, 3), (150, 1), (200, 1), (300, 1), (300, 3)] {
        let mut sys = system(distance, density, &mut sc, AT);
        for wedge in [false, true] {
            let view = planes(AT, wedge);
            let mut f = Field::default();
            f.frame(&sys, &view, AT, None, None, 0.0);
            let (ours, theirs) = (stood(&f), rendered(&mut sys, &view, AT));
            assert!((100..sys.drawn_most()).contains(&theirs.len()), "{distance}% {density}x: {} plants", theirs.len());
            let only = ours.keys().filter(|k| !theirs.contains_key(*k)).count() + theirs.keys().filter(|k| !ours.contains_key(*k)).count();
            assert!(only * 1000 <= theirs.len(), "{distance}% {density}x, wedge {wedge}: {only} of {} on one side alone", theirs.len());
            let unlike = ours.iter().filter_map(|(k, a)| theirs.get(k).map(|b| (k, a, b))).find(|(_, a, b)| !alike(a, b));
            assert!(unlike.is_none(), "{distance}% {density}x, wedge {wedge}: {unlike:?}");
            let (k, was) = ours.iter().next().unwrap();
            assert!(!theirs.contains_key(&(k.0, [k.1[0] ^ 1, k.1[1], k.1[2]])) && !alike(was, &(was.0, was.1 + 0.01)), "the control");
        }
    }
}

/// The runs go from the farthest ring in, each one model's, and the plants
/// nearer than `SORTED` after all the others, farthest first to the bit (they
/// blend with no depth: out of order they flickered as the camera went round);
/// every plant is in one run, and there are few of them farther out where
/// `render`'s sorted list has one for nearly every plant. The control: that
/// list's runs.
#[test]
fn few_runs_farthest_first() {
    let mut sc = scene();
    let mut sys = system(300, 3, &mut sc, AT);
    let view = planes(AT, false);
    let mut f = Field::default();
    f.frame(&sys, &view, AT, None, None, 0.0);
    let stands: Vec<_> = f.stands().map(|(p, s)| (p, s.places.clone())).collect();
    let far = |m: &[[f32; 4]; 4]| ((m[3][0] - AT[0]).powi(2) + (m[3][1] - AT[1]).powi(2) + (m[3][2] - AT[2]).powi(2)).sqrt();
    let (mut last, mut n) = (u32::MAX, 0);
    let (mut last_near, mut near, mut far_runs) = (f32::MAX, 0, 0);
    let mut next = vec![0u32; stands.len()];
    for (model, r) in f.runs() {
        assert!(!r.is_empty() && r.start == next[*model], "a model's runs follow on");
        next[*model] = r.end;
        // (the field reads its rings off a table a quarter of a unit fine)
        let rings: Vec<u32> = stands[*model].1[r.start as usize..r.end as usize].iter().map(|m| ring((far(m) * 4.0).floor() / 4.0)).collect();
        assert!(rings[0] <= last && rings.windows(2).all(|w| w[1] <= w[0]), "the farthest first");
        last = *rings.last().unwrap();
        n += r.len();
        let dists: Vec<f32> = stands[*model].1[r.start as usize..r.end as usize].iter().map(far).collect();
        for &d in &dists {
            if d < SORTED {
                assert!(d <= last_near, "the near ones farthest first: {d} after {last_near}");
                (last_near, near) = (d, near + 1);
            } else {
                assert!(near == 0, "a plant {d} off drawn over the near ones");
            }
        }
        far_runs += dists.iter().any(|&d| d >= SORTED) as usize;
    }
    assert_eq!(next, stands.iter().map(|(_, s)| s.len() as u32).collect::<Vec<_>>(), "every plant in a run");
    assert_eq!(n, f.drawn().0);
    let list = sys.render(&frustum(&view), &eye(AT));
    let theirs = 1 + list.windows(2).filter(|w| w[0].prim != w[1].prim).count();
    eprintln!("{n} plants in {} runs ({near} nearer than {SORTED}, {far_runs} runs farther); {theirs} down the sorted list", f.runs().len());
    assert!(near > 100 && far_runs < 400 && theirs > n / 4 && f.runs().len() < theirs / 2, "the control: {theirs}");
}

/// The rings: each deeper than the one inside it past the near ones, none
/// deeper than a twentieth of its distance and a little.
#[test]
fn the_rings_widen() {
    let mut was = (0u32, 0.0f32);
    for k in 0..=12_000 {
        let d = k as f32 * 0.01;
        let r = ring(d);
        assert!(r == was.0 || r == was.0 + 1, "{d}: ring {r} after {}", was.0);
        if r != was.0 {
            assert!(d - was.1 <= (d * 0.05).max(0.5) + 0.03, "ring {} is {} deep at {d}", was.0, d - was.1);
            was = (r, d);
        }
    }
    assert!((60..90).contains(&was.0), "{} rings to 120", was.0);
}

/// At most `drawn_most`, the nearest swatches' plants kept, and `keep` takes
/// plants out by where they stand, the same ones from any eye.
#[test]
fn no_more_than_the_most_and_only_what_is_kept() {
    let mut sc = scene();
    let view = planes(AT, false);
    let mut f = Field::default();
    let mut full = system(300, 3, &mut sc, AT);
    f.frame(&full, &view, AT, None, None, 0.0);
    assert_eq!((f.drawn().0, rendered(&mut full, &view, AT).len()), (full.drawn_most(), full.drawn_most()), "more grow there than either draws");
    let sys = system(200, 1, &mut scene_of(5), AT);
    f = Field::default();
    f.frame(&sys, &view, AT, None, None, 0.0);
    let all = stood(&f);
    assert!(all.len() < sys.drawn_most(), "{} of {}", all.len(), sys.drawn_most());
    let half = |k: u64| k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 63 == 0;
    f.frame(&sys, &view, AT, Some(&half), None, 0.0);
    let kept = stood(&f);
    let share = kept.len() as f32 / all.len() as f32;
    assert!((0.4..0.6).contains(&share), "about half: {share}");
    assert!(kept.keys().all(|(_, r)| half(key(r.map(f32::from_bits)))), "each by its key");
    f.frame(&sys, &view, AT, Some(&|_| false), None, 0.0);
    assert!(stood(&f).is_empty() && f.runs().is_empty(), "none kept, none drawn");
}

/// Ground with no plants, a swatch of it or all of it, is nothing to draw.
#[test]
fn bare_ground_draws_nothing() {
    let view = planes(AT, false);
    let sys = system(200, 1, &mut scene_of(0), AT);
    assert!(sys.swatches.iter().flatten().count() == 25 && sys.swatches.iter().flatten().all(|s| s.insts.is_empty()));
    let body = [Mover { at: AT, reach: 1.5 }];
    let mut f = Field::default();
    f.frame(&sys, &view, AT, None, Some(&body), 0.1);
    assert_eq!((f.drawn(), f.runs().len(), f.stands().count()), ((0, 0), 0, 0));
    // the control: one of its swatches with plants is drawn alone
    let mut one = system(200, 1, &mut scene_of(0), AT);
    let green = system(200, 1, &mut scene(), AT);
    one.swatches[12] = green.swatches[12].clone();
    f = Field::default();
    f.frame(&one, &view, AT, None, None, 0.1);
    assert!(f.drawn().0 > 50 && f.drawn().0 <= green.swatches[12].as_ref().unwrap().insts.len(), "{:?}", f.drawn());
}

/// As the grid moves the field drops the swatches gone and takes up the new
/// ones: at every step what it draws is what a field new to the grid draws. A
/// swatch grown again in its slot is taken up again too.
#[test]
fn it_follows_the_grid() {
    let mut sc = scene_of(5);
    let mut sys = System::<M> { distance: 200, ..Default::default() };
    let mut f = Field::default();
    let mut seen = Vec::new();
    for k in 0..6 {
        let at = [AT[0] + k as f32 * 23.0, AT[1], AT[2] + k as f32 * 9.0];
        sys.update(&mut sc, &eye(at));
        let view = planes(at, false);
        f.frame(&sys, &view, at, None, None, 0.0);
        let mut new = Field::default();
        new.frame(&sys, &view, at, None, None, 0.0);
        assert!(stood(&f) == stood(&new), "step {k}");
        seen.push(f.drawn().0);
        // the middle swatch let go and grown again (a zone come in)
        let mid = sys.swatches.len() / 2;
        sys.swatches[mid] = None;
        f.frame(&sys, &view, at, None, None, 0.0);
        assert!(f.drawn().0 < *seen.last().unwrap(), "step {k}: its plants gone with it");
        sys.update(&mut sc, &eye(at));
        f.frame(&sys, &view, at, None, None, 0.0);
        assert!(stood(&f) == stood(&new), "step {k}: and back");
    }
    assert!(seen.iter().all(|&n| n > 300), "{seen:?}");
    // the grid grown anew elsewhere: every swatch is a new one to the field
    let (at, view) = ([1950.0, 34.0, 950.0], planes([1950.0, 34.0, 950.0], false));
    sys.reset();
    sys.update(&mut sc, &eye(at));
    f.frame(&sys, &view, at, None, None, 0.0);
    let mut new = Field::default();
    new.frame(&sys, &view, at, None, None, 0.0);
    assert!(stood(&f) == stood(&new) && f.drawn().0 > 300, "grown anew");
    f.clear();
    assert!(f.drawn().0 > 0 && f.runs().is_empty(), "cleared: nothing to draw");
}

/// With `at_once` the nine swatches round the viewer are grown at once as
/// ever, the others that many an update, the nearest first; once all are in,
/// the grid is the one grown whole. The control: unset, all at the first.
#[test]
fn the_far_swatches_come_a_few_at_a_time() {
    let mut sc = scene();
    let whole = system(300, 1, &mut sc, AT);
    let grown = |s: &System<M>| s.swatches.iter().map(|s| s.as_ref().map(|s| s.insts.iter().map(|i| i.world.to_cols().map(|c| c.map(f32::to_bits))).collect::<Vec<_>>())).collect::<Vec<_>>();
    assert!(grown(&whole).iter().all(|s| s.is_some()), "the control: all 49 at once");
    let mut sys = System::<M> { distance: 300, at_once: 1, ..Default::default() };
    let mut last_ring = 1;
    for k in 0..=40 {
        sys.update(&mut sc, &eye(AT));
        let g = grown(&sys);
        let n = g.iter().flatten().count();
        assert_eq!(n, 9 + 1 + k.min(39), "update {k}");
        let ring = |i: usize| (i as i32 / 7 - 3).abs().max((i as i32 % 7 - 3).abs());
        let missing = (0..49).filter(|&i| g[i].is_none()).map(ring).min();
        let most = (0..49).filter(|&i| g[i].is_some()).map(ring).max().unwrap();
        assert!(missing.is_none_or(|m| m >= most.max(last_ring) || m == most), "the nearest first");
        last_ring = most;
    }
    assert!(grown(&sys) == grown(&whole), "the same plants in the end");
}

/// The leans (Foliage Reacts): away from a body, by `lean`, a plant first
/// drawn standing at its lean, then easing in and back as `ease` does; its
/// root never moves, and far from anybody every plant is as it was. A body
/// overhead moves none, and with it off all stand upright at once.
#[test]
fn plants_lean_from_a_body_and_ease_back() {
    let mut sc = scene();
    let sys = system(200, 2, &mut sc, AT);
    let view = planes(AT, false);
    let mut f = Field::default();
    f.frame(&sys, &view, AT, None, None, 0.0);
    let upright = stood(&f);
    assert_eq!(f.drawn().1, 0);
    // a body among the plants, a few units from the eye
    let near = upright.keys().map(|k| k.1.map(f32::from_bits)).min_by(|a, b| (a[0] - AT[0] - 6.0).abs().total_cmp(&(b[0] - AT[0] - 6.0).abs())).unwrap();
    let body = [Mover { at: [near[0] + 0.4, near[1], near[2]], reach: 1.5 }];
    let leans = |f: &Field| stood(f).iter().filter(|(k, m)| m.0 != upright[k].0).map(|(k, m)| (*k, m.0)).collect::<BTreeMap<_, _>>();
    // first drawn with the body there: at their leans
    let mut new = Field::default();
    new.frame(&sys, &view, AT, None, Some(&body), 0.0);
    let there = leans(&new);
    assert!(!there.is_empty() && there.len() < upright.len() / 4, "{} lean of {}", there.len(), upright.len());
    for (k, m) in &upright {
        let at = k.1.map(f32::from_bits);
        let want = bent(m.0, lean(at, &body));
        let got = stood(&new)[k].0;
        assert!(got.iter().flatten().zip(want.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-5), "{at:?}");
        assert_eq!(got[3], m.0[3], "the root stays");
        assert!(there.contains_key(k) == (lean(at, &body) != [0.0, 0.0]));
    }
    // a body that walks up: on the way there, then there
    f.frame(&sys, &view, AT, None, Some(&[]), 1.0 / 60.0);
    assert!(leans(&f).is_empty(), "nobody round");
    f.frame(&sys, &view, AT, None, Some(&body), 1.0 / 60.0);
    let first = leans(&f);
    let (k, _) = there.iter().max_by(|a, b| (a.1[1][0] - upright[a.0].0[1][0]).abs().total_cmp(&(b.1[1][0] - upright[b.0].0[1][0]).abs())).unwrap();
    let by = |m: &BTreeMap<_, [[f32; 4]; 4]>| m.get(k).map_or(0.0, |m| (m[1][0] - upright[k].0[1][0]).abs());
    assert!(by(&first) > 0.0 && by(&first) < by(&there), "easing in: {} of {}", by(&first), by(&there));
    for _ in 0..90 {
        f.frame(&sys, &view, AT, None, Some(&body), 1.0 / 60.0);
    }
    assert!((by(&leans(&f)) - by(&there)).abs() < 1e-3, "there");
    // gone: easing back, slower, then upright to the bit
    f.frame(&sys, &view, AT, None, Some(&[]), 1.0 / 60.0);
    let back = by(&leans(&f));
    assert!(back < by(&there) && by(&there) - back < by(&first), "slower back: {back}");
    for _ in 0..600 {
        f.frame(&sys, &view, AT, None, Some(&[]), 1.0 / 60.0);
    }
    assert!(leans(&f).is_empty() && f.drawn().1 == 0, "upright again");
    // overhead: none; and off, all upright at once
    let over = [Mover { at: [body[0].at[0], body[0].at[1] + 9.0, body[0].at[2]], reach: 1.5 }];
    f.frame(&sys, &view, AT, None, Some(&over), 1.0);
    assert!(leans(&f).is_empty(), "a body overhead");
    f.frame(&sys, &view, AT, None, Some(&body), 1.0);
    assert!(!leans(&f).is_empty());
    f.frame(&sys, &view, AT, None, None, 1.0 / 60.0);
    assert!(leans(&f).is_empty(), "off");
}

/// `lean`: none out of reach, above or below; away from the body, most at its
/// feet; held to `LEAN_MOST` with several; two on either side cancel. The
/// control: the body's side decides the way.
#[test]
fn a_lean_is_away_from_the_body() {
    let m = |x: f32, z: f32| Mover { at: [x, 10.0, z], reach: 1.5 };
    let at = [0.0, 10.0, 0.0];
    assert_eq!(lean(at, &[m(5.0, 0.0)]), [0.0, 0.0], "out of reach");
    assert_eq!(lean(at, &[Mover { at: [1.0, 20.0, 0.0], reach: 1.5 }]), [0.0, 0.0], "a body overhead");
    let l = lean(at, &[m(1.0, 0.0)]);
    assert!(l[0] < 0.0 && l[1] == 0.0, "away, to -x: {l:?}");
    assert!(lean(at, &[m(-1.0, 0.0)])[0] > 0.0, "the control: the other side, to +x");
    assert!(lean(at, &[m(0.3, 0.0)])[0].abs() > l[0].abs(), "nearer, further over");
    assert!((lean(at, &[m(0.0, 0.0)])[0] - LEAN_MOST).abs() < 1e-6, "at its feet, all of it");
    let many = lean(at, &[m(0.2, 0.0), m(0.0, 0.2), m(0.2, 0.2)]);
    assert!((many[0] * many[0] + many[1] * many[1]).sqrt() <= LEAN_MOST + 1e-6, "held: {many:?}");
    assert!(lean(at, &[m(1.0, 0.0), m(-1.0, 0.0)])[0].abs() < 1e-6, "either side");
}

/// `bent`: no lean leaves the matrix to the bit; a lean moves a vertex at
/// height h by h times it, the root not at all, and keeps the up column's
/// length.
#[test]
fn the_bend_shears_from_the_root() {
    let s = 1.7f32;
    let cols = [[s, 0.0, 0.0, 0.0], [0.0, s, 0.0, 0.0], [0.0, 0.0, s, 0.0], [100.0, 5.0, -40.0, 1.0]];
    assert_eq!(bent(cols, [0.0, 0.0]), cols, "no lean: as it was");
    let b = bent(cols, [0.5, -0.25]);
    let at = |c: &[[f32; 4]; 4], p: [f32; 3]| [0, 1, 2].map(|k| c[0][k] * p[0] + c[1][k] * p[1] + c[2][k] * p[2] + c[3][k]);
    assert_eq!(at(&b, [0.0; 3]), at(&cols, [0.0; 3]), "the root stays");
    let (top, was) = (at(&b, [0.0, 1.0, 0.0]), at(&cols, [0.0, 1.0, 0.0]));
    let k = 1.0 / (1.0f32 + 0.25 + 0.0625).sqrt();
    assert!((top[0] - (100.0 + 0.5 * s * k)).abs() < 1e-4 && (top[2] - (-40.0 - 0.25 * s * k)).abs() < 1e-4, "{top:?}");
    assert!(top[1] < was[1], "it bows");
    let len = |c: [f32; 4]| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    assert!((len(b[1]) - s).abs() < 1e-4, "its height along the stem kept");
    assert_eq!((b[0], b[2]), (cols[0], cols[2]), "its width as it was");
    // and the ease never passes where it goes
    let to = [-0.5, 0.2];
    let (mut l, mut back) = ([0.0, 0.0], to);
    for _ in 0..240 {
        l = ease(l, to, 1.0 / 60.0);
        back = ease(back, [0.0, 0.0], 1.0 / 60.0);
        assert!(l[0] >= to[0] && l[1] <= to[1] && back[0] <= 0.0 && back[1] >= 0.0);
    }
    assert!((l[0] - to[0]).abs() < 1e-3, "there");
    for _ in 0..240 {
        back = ease(back, [0.0, 0.0], 1.0 / 60.0);
    }
    assert_eq!(back, [0.0, 0.0], "and back, to the bit");
}
