use super::*;

/// A made-up sea or pond: `depth` at a place (0 or less: land), its surface at 50.
fn lake(depth: impl Fn(f32, f32) -> f32 + Copy, salt: bool) -> Bed {
    let mut b = Bed::default();
    for _ in 0..400 {
        b.look(Vec3::new(0.0, 48.0, 0.0), 0.02, salt.then_some(50.0), None, ASKS, |x, z| Some((depth(x, z) > 0.0).then(|| (50.0, 50.0 - depth(x, z)))));
    }
    assert!(b.settled, "all of it looked at");
    b.measure();
    b
}

/// A sea with a shore at x 30 and a bottom that rises to it.
fn shore(x: f32, z: f32) -> f32 {
    ((30.0 - x) * 0.35).min(14.0 + 3.0 * (z * 0.11).sin())
}

fn school(kind: usize, b: &Bed, at: Vec2) -> School {
    gather(b, kind, at, &b.spot(at.x, at.y).expect("water there"), 46.0, 1.0, true, &Rand(Cell::new(77)))
}

fn run(s: &mut School, b: &Bed, seconds: f32, mut near: impl FnMut(f32) -> Vec<Near>, mut each: impl FnMut(f32, &School)) {
    let r = Rand(Cell::new(991));
    for k in 0..(seconds / STEP) as usize {
        let t = k as f32 * STEP;
        school_step(s, &Water { bed: b, trough: 0.0, near: &near(t), eye: Vec3::new(0.0, 200.0, 0.0), looks: Vec3::ZERO }, &r);
        each(t, s);
    }
}

fn middle(s: &School) -> Vec3 {
    s.fish.iter().map(|f| f.at).sum::<Vec3>() / s.fish.len() as f32
}

/// Whatever chases them, no fish of any kind leaves the water, goes into the
/// bottom or comes ashore.
#[test]
fn no_fish_leaves_the_water() {
    for (salt, depth) in [(true, shore as fn(f32, f32) -> f32), (false, |x: f32, z: f32| 3.4 - 0.10 * x.hypot(z))] {
        let b = lake(depth, salt);
        for (kind, k) in KINDS.iter().enumerate().filter(|(_, k)| k.salt == salt) {
            let mut s = school(kind, &b, Vec2::ZERO);
            let mut swum = 0.0f32;
            run(&mut s, &b, 40.0, |t| vec![Near { at: Vec3::new(-10.0 + (t * 3.0) % 34.0, 47.0, 4.0 * (t * 0.7).sin()), fast: 3.0 }], |t, s| {
                for f in &s.fish {
                    let (floor, spot) = b.floor(f.at.x, f.at.z).unwrap_or_else(|| panic!("{:?} on land at {:?}, {t} s", k.skin, f.at));
                    assert!(f.at.y > floor && f.at.y < spot.level, "{:?} at {:?} of {floor} to {}, {t} s", k.skin, f.at, spot.level);
                    assert!(f.at.is_finite() && f.way.is_finite());
                    swum += f.at.distance(f.was);
                }
            });
            assert!(swum / s.fish.len() as f32 > 2.0, "{:?} swims", k.skin);
        }
    }
}

/// Places that answer nothing (the void round a dungeon's rooms) hold up
/// neither what is past them nor the rest, and one that answers in the end is
/// taken; a bottom found other than it was is told of.
#[test]
fn nothing_there_is_an_answer() {
    let mut b = Bed::default();
    let mut look = |b: &mut Bed, n: usize, void: f32, deep: f32| {
        for _ in 0..n {
            b.look(Vec3::new(0.0, 48.0, 0.0), 0.02, Some(50.0), None, ASKS, |x, z| if x.abs() > void { None } else { Some((z < 30.0).then_some((50.0, 50.0 - deep))) });
        }
        b.measure();
    };
    look(&mut b, 200, 20.0, 10.0);
    assert!(b.settled, "done with");
    let few = b.swimmable.len();
    assert!(few > 100, "{few} cells to swim in");
    assert!(b.later.len() <= (N * N) as usize && b.other.is_empty());
    look(&mut b, 900, 1e9, 10.0);
    assert!(b.swimmable.len() > few * 3, "the rest came in: {}", b.swimmable.len());
    look(&mut b, 4000, 1e9, 14.0);
    assert!(!b.other.is_empty(), "deeper than it was");
}

/// A pier's piles and a bank hold no fish fast, and none goes up a fall.
#[test]
fn no_fish_is_stuck_or_leaps() {
    // (dry under the pier: x 2 to 10; a fall of 6 at x -16)
    let mut b = lake(|x, z| if (2.0..10.0).contains(&x) && z.abs() < 20.0 { 0.0 } else { 9.0 }, false);
    for k in b.known.iter_mut().flatten() {
        if let ([x, _], Some(s)) = k
            && *x < -4
        {
            (s.level, s.floor) = (s.level - 6.0, s.floor - 6.0);
        }
    }
    for (kind, k) in KINDS.iter().enumerate().filter(|(_, k)| !k.salt) {
        let mut s = school(kind, &b, Vec2::new(-2.0, 0.0));
        // one put under the pier all the same
        (s.fish[0].at, s.fish[0].was) = (Vec3::new(6.0, 46.0, 2.0), Vec3::new(6.0, 46.0, 2.0));
        run(&mut s, &b, 30.0, |_| vec![], |t, s| {
            for f in &s.fish {
                assert!((f.at.y - f.was.y).abs() < 0.45, "{:?} leaps {} at {t} s", k.skin, f.at.y - f.was.y);
            }
        });
        for f in &s.fish {
            assert!(b.spot(f.at.x, f.at.z).is_some(), "{:?} still under the pier at {:?}", k.skin, f.at);
        }
    }
}

/// One who swims into a school sends it off; left alone it gathers again and
/// goes at its ease.
#[test]
fn a_school_flees_and_settles() {
    let b = lake(|_, _| 14.0, true);
    for kind in [0, 1, 2, 4] {
        let mut s = school(kind, &b, Vec2::new(-4.0, 0.0));
        run(&mut s, &b, 6.0, |_| vec![], |_, _| ());
        let (at, calm) = (middle(&s), s.fish.iter().map(|f| f.way.length()).fold(0.0, f32::max));
        let wide = |s: &School| s.fish.iter().map(|f| f.at.distance(middle(s))).fold(0.0, f32::max);
        let was = wide(&s);
        let nearest = |s: &School| s.fish.iter().map(|f| f.at.distance(at + Vec3::Y * 0.8)).fold(f32::MAX, f32::min);
        let mut fastest = 0.0f32;
        run(&mut s, &b, 2.5, |_| vec![Near { at, fast: 2.0 }], |_, s| fastest = fastest.max(s.fish.iter().map(|f| f.way.length()).fold(0.0, f32::max)));
        assert!(nearest(&s) > 3.2, "kind {kind}: {} from who came", nearest(&s));
        assert!(fastest > calm * 1.5, "kind {kind}: {fastest} in a fright, {calm} before");
        run(&mut s, &b, 14.0, |_| vec![], |_, _| ());
        assert!(s.fish.iter().all(|f| f.fright == 0.0 && f.way.length() < KINDS[kind].pace * 1.75), "kind {kind}: at ease again");
        assert!(wide(&s) < was * 1.8 + 2.0, "kind {kind}: together again, {} across, {was} before", wide(&s));
    }
}

/// They keep a little apart, and do not stand still or spin on the spot.
#[test]
fn a_school_keeps_its_room() {
    let b = lake(|_, _| 14.0, true);
    let mut s = school(0, &b, Vec2::ZERO);
    run(&mut s, &b, 12.0, |_| vec![], |_, _| ());
    let apart = s.fish.iter().enumerate().map(|(i, f)| s.fish.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, g)| g.at.distance(f.at)).fold(f32::MAX, f32::min)).sum::<f32>() / s.fish.len() as f32;
    assert!(apart > 0.45 * s.fish[0].size, "{apart} apart, {} long", s.fish[0].size);
    let one_way = s.fish.iter().map(|f| f.way.normalize()).sum::<Vec3>().length() / s.fish.len() as f32;
    assert!(one_way > 0.6, "{one_way}: they go one way");
}

/// A fountain and a puddle have no life; a pond and the sea have.
#[test]
fn only_in_water_large_enough() {
    for (what, r, has) in [("a fountain", 6.0f32, false), ("a pond", 20.0, true), ("the sea", 1e9, true)] {
        let b = lake(move |x, z| if x.hypot(z) < r { 3.0 } else { 0.0 }, false);
        assert_eq!(!b.swimmable.is_empty(), has, "{what} to swim in");
        let grown: usize = b.order.iter().filter_map(|&c| b.cell(c).map(|s| growth(c, &s).len())).sum();
        assert_eq!(grown > 0, has, "{what}: {grown} plants");
    }
    let mut dry = Bed::default();
    dry.look(Vec3::ZERO, 0.1, None, None, 2000, |_, _| Some(None));
    dry.measure();
    assert!(dry.swimmable.is_empty());
}

/// A swamp's water has none; the sea has, there too, and so has water
/// anywhere else.
#[test]
fn none_in_a_swamp() {
    assert!(swamp(Some(0), 25216.7, 30357.8) && !swamp(Some(1), 25216.7, 30357.8) && !swamp(Some(0), 25225.0, 16600.0));
    for (sea, has) in [(None, false), (Some(50.0), true)] {
        let mut b = Bed::default();
        for _ in 0..400 {
            b.look(Vec3::new(25216.0, 48.0, 30357.0), 0.02, sea, Some(0), ASKS, |_, _| Some(Some((50.0, 44.0))));
        }
        b.measure();
        assert_eq!(!b.swimmable.is_empty(), has, "the sea at {sea:?}");
    }
}

/// The same place grows the same things, the sea's in the sea alone.
#[test]
fn a_place_grows_the_same_every_time() {
    let s = Spot { level: 50.0, floor: 40.0, salt: true, foul: false, roomy: true };
    let all = |s: &Spot| (0..900).flat_map(|k| growth([k % 30 + 6000, k / 30 + 4000], s)).map(|t| (t.shape as usize, t.body)).collect::<Vec<_>>();
    assert_eq!(all(&s), all(&s));
    let fresh = all(&Spot { salt: false, floor: 47.0, ..s });
    assert!(!fresh.is_empty() && !all(&s).is_empty());
    for of_the_sea in [Shape::Kelp, Shape::Fan, Shape::Anemone, Shape::Star, Shape::Urchin] {
        assert!(all(&s).iter().any(|t| t.0 == of_the_sea as usize), "{of_the_sea:?} in the sea");
        assert!(fresh.iter().all(|t| t.0 != of_the_sea as usize), "no {of_the_sea:?} in a river");
    }
    assert!(all(&s).iter().filter(|t| t.0 == Shape::Kelp as usize).all(|t| t.1.size * t.1.tall < 10.0), "kelp under the surface");
}

/// Crabs walk and rest on the bottom, go from who comes, and never into deep
/// drops or ashore.
#[test]
fn crabs_keep_to_the_bottom() {
    let b = lake(shore, true);
    let r = Rand(Cell::new(5));
    let mut c = Crawler { lobster: false, at: Vec3::new(8.0, 43.0, 0.0), was: Vec3::ZERO, way: Vec2::X, faces: Vec2::Y, pace: 0.0, left: 0.0, stroke: 0.0, size: 0.5, tint: Vec3::ONE, here: 1.0, leaves: false, asked: None };
    let (mut rests, mut walks) = (0, 0);
    for _ in 0..3000 {
        crawl(&mut c, &Water { bed: &b, trough: 0.0, near: &[], eye: Vec3::ZERO, looks: Vec3::ZERO }, &r);
        if c.pace > 0.0 { walks += 1 } else { rests += 1 }
        assert!(b.floor(c.at.x, c.at.z).is_some_and(|(f, s)| s.level - f > WET * 0.5), "ashore at {:?}", c.at);
    }
    assert!(rests > 300 && walks > 300, "{rests} at rest, {walks} walking");
    let from = c.at - Vec3::X * 1.5;
    let was = c.at.distance(from);
    for _ in 0..45 {
        crawl(&mut c, &Water { bed: &b, trough: 0.0, near: &[Near { at: from, fast: 2.0 }], eye: Vec3::ZERO, looks: Vec3::ZERO }, &r);
    }
    assert!(c.at.distance(from) > was + 1.0, "it ran");
}

/// The same at any display's rate: as many steps in the same time, and where
/// a fish is drawn between two of them goes smoothly.
#[test]
fn the_same_at_any_frame_rate() {
    let Some(mut world) = crate::walker::tests::tunaria_round(25225.0, 16600.0) else { return };
    let eye = Vec3::new(25225.0, 46.0, 16600.0);
    let after = |world: &mut World<Ee>, fps: i64| {
        let (mut life, mut out) = (SeaLife::default(), Life::default());
        let mut most = 0.0f32;
        let mut last: Vec<Body> = Vec::new();
        for k in 0..fps * 8 {
            life.frame(world, eye, &[], Some(51.3), Some(0), &[], FULL, k * 1000 / fps, &mut out);
            let fish = out.bodies[Shape::Slim as usize].clone();
            if k > fps * 6 && fish.len() == last.len() {
                for (a, b) in fish.iter().zip(&last) {
                    most = most.max(Vec3::from(a.at).distance(Vec3::from(b.at)) * fps as f32);
                }
            }
            last = fish;
        }
        (life.schools.iter().map(|s| s.fish.len()).sum::<usize>(), out.bodies.iter().map(Vec::len).collect::<Vec<_>>(), most, life.describe())
    };
    let (a, b) = (after(&mut world, 30), after(&mut world, 144));
    eprintln!("{} | {}", a.3, b.3);
    assert!(a.0 > 20, "fish by Freeport: {}", a.3);
    assert_eq!(a.1[Shape::Kelp as usize], b.1[Shape::Kelp as usize], "the same plants");
    for (fps, most) in [(30, a.2), (144, b.2)] {
        assert!(most < 9.0, "{most} units a second at {fps} fps: a jump");
    }
}

/// By Freeport, with the disc: every body drawn is in the water.
#[test]
fn all_of_it_is_in_freeports_sea() {
    let Some(mut world) = crate::walker::tests::tunaria_round(25225.0, 16600.0) else { return };
    let eye = Vec3::new(25225.0, 46.0, 16600.0);
    let (mut life, mut out) = (SeaLife::default(), Life::default());
    let mut some = 0;
    for k in 0..900i64 {
        let me = eye + Vec3::new((k as f32 * 0.02).sin() * 14.0, -2.0, (k as f32 * 0.013).cos() * 14.0);
        life.frame(&mut world, eye, &[(u32::MAX, me)], Some(51.3), Some(0), &[], FULL, k * 33, &mut out);
        if k % 30 == 29 {
            for b in out.bodies.iter().flatten() {
                let f = world.env_flags(&Vect3::of(b.at[0], b.at[1] + 0.06, b.at[2]));
                assert_eq!(f, WATER, "{b:?} at step {k}");
                some += 1;
            }
        }
    }
    assert!(some > 2000, "{some}: {}", life.describe());
}

/// One who swims on and on along Freeport's sea has fish in view all the way.
#[test]
fn there_is_life_all_the_way() {
    let Some(mut world) = crate::walker::tests::tunaria_round(25225.0, 16600.0) else { return };
    // near the bottom by the shore, and high over the deep, slow and fast
    for (from, way, pace) in [(Vec3::new(25215.0, 44.0, 16640.0), Vec3::new(0.35, 0.0, -0.94), 4.0), (Vec3::new(25204.0, 46.0, 16608.0), Vec3::new(0.81, -0.09, 0.54), 2.8), (Vec3::new(25204.0, 46.0, 16608.0), Vec3::new(0.9, 0.0, 0.2), 6.0)] {
        let (mut life, mut out) = (SeaLife::default(), Life::default());
        let way = way.normalize();
        let mut seen = Vec::new();
        for k in 0..900i64 {
            // (still for the first ten seconds)
            let eye = from + way * ((k - 300).max(0) as f32 * 0.033 * pace);
            let v = glam::camera::rh::proj::directx::perspective(1.0, 1.7, 0.1, 800.0) * glam::camera::rh::view::look_to_mat4(eye, way, Vec3::Y);
            let planes = crate::particles::frustum(v);
            life.frame(&mut world, eye, &[(u32::MAX, eye + way * 4.6 - Vec3::Y * 1.2)], Some(51.3), Some(0), &planes, FULL, k * 33, &mut out);
            if k > 300 && k % 60 == 59 {
                let fish = [Shape::Slim, Shape::Deep, Shape::Disc, Shape::Heavy, Shape::Long, Shape::Ray, Shape::Jelly].iter().flat_map(|&s| &out.bodies[s as usize]);
                seen.push(fish.filter(|b| Vec3::from(b.at).distance(eye) < 28.0).count());
            }
        }
        eprintln!("in view and near, each two seconds: {seen:?}; {}", life.describe());
        assert!(seen.iter().filter(|&&n| n == 0).count() <= 1, "{way} at {pace}: {seen:?}");
    }
}
