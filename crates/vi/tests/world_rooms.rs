//! The rooms' portals and `VIScene::Render`'s walk as far as `RasterActor`
//! (`World::raster_actors`), on the disc's TUNARIA. The portals: every room's
//! list as long as its record's count, every portal's corners on its plane
//! (Newell's, `CalcPortalPlane`), every portal into a room of its zone; the
//! control, a portal's corners against another portal's plane, are not. The
//! walk (the decomp's line by line; `VIClipStack` is held to the oracle in
//! `oracle_clip`): from inside closed rooms (Freeport's building by the docks,
//! zone 84 room 27, and the house of rooms in zone 83) looking every way, each
//! actor rastered is in view, within the view distance, and in a closed room
//! the portals reach, or outdoors once a portal to the outside is reached
//! (`RenderByFrustum`'s whole world); and the control, the frustum alone (what
//! chose the shadows' casters before), takes actors behind the walls the walk
//! leaves out. From outdoors on the docks, every actor of the camera's own
//! room in view and within the distance is rastered. Twice over, the same
//! list (the stamps let go). And from every closed room with a doorway, the
//! walk against the console's own (`Console`, into every room by every way):
//! the same actors in view, where a camera in a doorway's plane can have the
//! console's go through millions of rooms.

use vi::clipstack::{Camera, ClipStack, Frustum};
use vi::fpu::{F, Ieee};
use vi::geom::Sphere;
use vi::vect::Vect3;
use vi::world::World;

type M = Ieee;

fn world() -> Option<World<M>> {
    let iso_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
    if !iso_path.exists() {
        eprintln!("SKIP: no disc");
        return None;
    }
    let mut iso = iso::Iso::open(iso_path).unwrap();
    let mut lib = esf::Library::new();
    let f = lib.add("TUNARIA.ESF", esf::Container::open(iso.read("TUNARIA.ESF").unwrap()).unwrap());
    World::<M>::load(&lib, f)
}

/// A camera like the game's at `eye` looking along (yaw, pitch): the view 55
/// degrees high at 4:3, near 0.3, far `far`, its corners in `CalcFrustum`'s
/// order as the game's world is drawn (looking along +z, +x on the left).
fn camera(eye: [f32; 3], yaw: f32, pitch: f32, far: f32) -> Camera<M> {
    let f = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
    let l = (f[2] * f[2] + f[0] * f[0]).sqrt().max(1e-6);
    let r = [-f[2] / l, 0.0, f[0] / l];
    let u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
    let th = (55.0f32.to_radians() * 0.5).tan();
    let mut c = [Vect3::default(); 8];
    for (k, &(sx, sy, d)) in [(-1.0, 1.0, 0.3), (1.0, 1.0, 0.3), (1.0, -1.0, 0.3), (-1.0, -1.0, 0.3), (-1.0, 1.0, far), (1.0, 1.0, far), (1.0, -1.0, far), (-1.0, -1.0, far)].iter().enumerate() {
        let (hw, hh) = (d * th * 4.0 / 3.0, d * th);
        let p = [0, 1, 2].map(|i| eye[i] + f[i] * d + r[i] * (sx * hw) + u[i] * (sy * hh));
        c[k] = Vect3::of(p[0], p[1], p[2]);
    }
    Camera { frustum: Frustum::of_corners(c), position: Vect3::of(eye[0], eye[1], eye[2]), dir: Vect3::of(f[0], f[1], f[2]), far: F::new(far) }
}

/// Inside the pushed frustum (planes 1..5, the near one dropped) by
/// `CullByTop`'s sphere test.
fn in_view(cam: &Camera<M>, b: &Sphere<M>) -> bool {
    !cam.frustum.planes[1..].iter().any(|p| b.r < p.distance(&b.c))
}

/// The rooms each actor of zone `z` occupies.
fn rooms_of(w: &World<M>, z: usize) -> std::collections::HashMap<usize, Vec<usize>> {
    let mut m: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
    for (r, room) in w.zones[z].rooms.iter().enumerate() {
        for &a in room.actors.iter().chain(room.moving.iter()) {
            m.entry(a).or_default().push(r);
        }
    }
    m
}

#[test]
fn every_portal_as_its_record_has_it() {
    let Some(w) = world() else { return };
    let mut portals = 0;
    for (z, zone) in w.zones.iter().enumerate() {
        for (r, room) in zone.rooms.iter().enumerate() {
            assert_eq!(room.portal_list.len() as i32, room.portals, "zone {z} room {r}: the count");
            for (i, p) in room.portal_list.iter().enumerate() {
                portals += 1;
                assert!((p.dest as usize) < zone.rooms.len(), "zone {z} room {r} portal {i}: into room {}", p.dest);
                assert!(p.verts.len() >= 3, "zone {z} room {r} portal {i}: {} corners", p.verts.len());
                let n = p.plane.n;
                assert!(((n.x * n.x + n.y * n.y + n.z * n.z).0 - 1.0).abs() < 1e-4, "zone {z} room {r} portal {i}: a unit normal");
                for v in &p.verts {
                    assert!(p.plane.distance(v).0.abs() < 0.01, "zone {z} room {r} portal {i}: a corner off its plane");
                }
            }
        }
    }
    assert_eq!(portals, 2662, "Tunaria's portals");
    // the control: the building's west door's corners against its floor
    // opening's plane are not on it
    let room = &w.zones[84].rooms[27];
    let (door, floor) = (&room.portal_list[0], &room.portal_list[3]);
    assert!(door.verts.iter().any(|v| floor.plane.distance(v).0.abs() > 1.0));
}

#[test]
fn the_walk_from_inside_closed_rooms() {
    let Some(mut w) = world() else { return };
    let all = |_: usize| Some(F::<M>::new(500.0));
    let mut behind_walls = 0;
    let mut closed_only = 0;
    // (zone, room, eye): Freeport's building by the docks, and zone 83's house
    for (z, room, eye) in [(84usize, 27usize, [25488.0f32, 62.0, 15629.0]), (83, 99, [23189.0, 75.0, 15699.0]), (83, 74, [23190.0, 50.0, 15900.0])] {
        assert_eq!(w.find_leaf(&Vect3::of(eye[0], eye[1], eye[2])).map(|(zz, l)| (zz, w.zones[zz].leaves[l].0 as usize)), Some((z, room)), "the eye in zone {z} room {room}");
        let occupied = rooms_of(&w, z);
        // the closed rooms the portals reach from it, and whether one of them
        // opens on the outside
        let mut reach = vec![room];
        let mut k = 0;
        let mut outside = false;
        while k < reach.len() {
            for p in &w.zones[z].rooms[reach[k]].portal_list {
                let d = p.dest as usize;
                if w.zones[z].rooms[d].flags & 1 != 0 {
                    outside = true;
                } else if !reach.contains(&d) {
                    reach.push(d);
                }
            }
            k += 1;
        }
        for step in 0..48 {
            let yaw = step as f32 * std::f32::consts::TAU / 16.0;
            let pitch = [-0.7f32, 0.0, 0.6][step / 16];
            let cam = camera(eye, yaw, pitch, 300.0);
            let got = w.raster_actors(&cam, &cam.position, &all);
            let again = w.raster_actors(&cam, &cam.position, &all);
            assert_eq!(got, again, "zone {z} room {room} step {step}: the same twice");
            let mut seen = std::collections::HashSet::new();
            let mut reached_outside = false;
            for &a in &got {
                assert!(seen.insert(a), "rastered twice");
                let ac = &w.actors[a];
                assert!(in_view(&cam, &ac.bound), "zone {z} room {room} step {step}: actor {a} out of view");
                let d = ac.location.distance(&cam.position).0;
                assert!(d < 500.0, "zone {z} room {room} step {step}: actor {a} at {d}");
                let in_reach = occupied.get(&a).is_some_and(|rs| rs.iter().any(|r| reach.contains(r)));
                if !in_reach {
                    reached_outside = true;
                    assert!(outside, "zone {z} room {room} step {step}: actor {a} beyond the reach of the portals, with no way out");
                }
            }
            if !reached_outside {
                closed_only += 1;
                // the control: the frustum alone takes actors of rooms the
                // portals do not reach (behind the walls)
                let frustum_only = w.actors.iter().enumerate().filter(|(i, ac)| ac.flags & 5 == 0 && ac.sprite.is_some() && in_view(&cam, &ac.bound) && ac.location.distance(&cam.position).0 < 300.0 && !got.contains(i)).count();
                if frustum_only > 0 {
                    behind_walls += 1;
                }
            }
        }
    }
    eprintln!("{closed_only} of 144 views stayed inside; in {behind_walls} the frustum alone took actors behind the walls");
    assert!(closed_only >= 20, "views that stayed inside: {closed_only}");
    assert!(behind_walls >= 20, "views where the walls hid what the frustum alone takes: {behind_walls}");
}

#[test]
fn the_walk_from_outdoors() {
    let Some(mut w) = world() else { return };
    let all = |_: usize| Some(F::<M>::new(500.0));
    let eye = [25330.0f32, 56.0, 15721.0];
    let (z, leaf) = w.find_leaf(&Vect3::of(eye[0], eye[1], eye[2])).unwrap();
    let room = w.zones[z].leaves[leaf].0 as usize;
    assert_ne!(w.zones[z].rooms[room].flags & 1, 0, "the docks are outdoors");
    let own: Vec<usize> = w.zones[z].rooms[room].actors.clone();
    let mut checked = 0;
    for step in 0..16 {
        let cam = camera(eye, step as f32 * std::f32::consts::TAU / 16.0, -0.1, 400.0);
        let got = w.raster_actors(&cam, &cam.position, &all);
        for &a in &got {
            assert!(in_view(&cam, &w.actors[a].bound), "step {step}: actor {a} out of view");
        }
        for &a in &own {
            let ac = &w.actors[a];
            if ac.flags & 5 == 0 && ac.sprite.is_some() && in_view(&cam, &ac.bound) && ac.location.distance(&cam.position).0 < 400.0 {
                assert!(got.contains(&a), "step {step}: the camera's own room's actor {a} in view, not rastered");
                checked += 1;
            }
        }
    }
    eprintln!("{checked} of the camera's own room's actors in view, every one rastered");
    assert!(checked > 100, "own-room actors checked: {checked}");
}

/// `VIZone::RenderRoom` and `RenderThroughPortals` as the decomp has them, in
/// closed rooms: into a room again by every way there is, but through no portal
/// that is open. What it rasters, and how many rooms it went through.
struct Console<'a> {
    w: &'a World<M>,
    cam: &'a Camera<M>,
    clip: ClipStack<M>,
    open: std::collections::HashSet<(usize, usize)>,
    got: std::collections::BTreeSet<usize>,
    rooms: usize,
    /// a portal to the outside reached, whose world this does not walk
    outside: bool,
}

impl Console<'_> {
    /// Give up past this many rooms.
    const MOST: usize = 3_000;

    /// The walk from the camera's room; None from no closed room, through the
    /// outside, or given up (its rooms then `MOST`).
    fn walk(w: &World<M>, cam: &Camera<M>) -> (Option<std::collections::BTreeSet<usize>>, usize) {
        let Some((z, leaf)) = w.find_leaf(&cam.position) else { return (None, 0) };
        let Some(r) = usize::try_from(w.zones[z].leaves[leaf].0).ok().filter(|&r| w.zones[z].rooms[r].flags & 1 == 0) else { return (None, 0) };
        let mut c = Console { w, cam, clip: ClipStack::new(), open: Default::default(), got: Default::default(), rooms: 0, outside: false };
        c.clip.push_frustum(cam);
        c.room(z, r);
        ((!c.outside && c.rooms < Self::MOST).then_some(c.got), c.rooms)
    }

    fn room(&mut self, z: usize, r: usize) {
        let room = &self.w.zones[z].rooms[r];
        if self.rooms >= Self::MOST || self.clip.cull_bbox(&room.bbox) {
            return;
        }
        self.rooms += 1;
        for (i, p) in room.portal_list.iter().enumerate() {
            let d = p.plane.distance(&self.cam.position).0;
            if self.open.contains(&(r, i)) || d < 0.0 {
                continue;
            }
            let inside = d < 0.02;
            let clipped = if inside { None } else { self.clip.clip_by_top(&p.verts) };
            if !inside && clipped.is_none() {
                continue;
            }
            if self.w.zones[z].rooms[p.dest as usize].flags & 1 != 0 {
                self.outside = true;
                continue;
            }
            if let Some(out) = &clipped {
                self.clip.push_portal(self.cam, out);
            }
            self.open.insert((r, i));
            self.room(z, p.dest as usize);
            self.open.remove(&(r, i));
            if clipped.is_some() {
                self.clip.pop();
            }
        }
        for &a in room.actors.iter().chain(room.moving.iter()) {
            let ac = &self.w.actors[a];
            if ac.flags & 5 == 0 && ac.location.distance(&self.cam.position).0 < 500.0 && !self.clip.cull_sphere(&ac.bound) {
                self.got.insert(a);
            }
        }
    }
}

#[test]
fn the_walk_takes_what_the_consoles_does() {
    let Some(mut w) = world() else { return };
    let all = |_: usize| Some(F::<M>::new(500.0));
    // (the first pass rasters nothing: an actor's stamp begins as its)
    w.raster_actors(&camera([0.0; 3], 0.0, 0.0, 300.0), &Vect3::default(), &all);
    let (mut same, mut out_of_view, mut given_up, mut taken) = (0, 0, 0, 0);
    let mut check = |w: &mut World<M>, eye: [f32; 3], yaw: f32, pitch: f32| {
        let cam = camera(eye, yaw, pitch, 1000.0);
        let (console, rooms) = Console::walk(w, &cam);
        given_up += (rooms >= Console::MOST) as usize;
        let Some(console) = console else { return };
        let got: std::collections::BTreeSet<usize> = w.raster_actors(&cam, &cam.position, &all).into_iter().collect();
        assert!(got.is_subset(&console), "at {eye:?}, {yaw} {pitch}: actors the console's walk has not");
        for &a in console.difference(&got) {
            assert!(!in_view(&cam, &w.actors[a].bound), "at {eye:?}, {yaw} {pitch}: actor {a} in view, left out");
            out_of_view += 1;
        }
        same += 1;
        taken += got.len();
    };
    let closed: Vec<(usize, usize)> = w.zones.iter().enumerate().flat_map(|(z, zone)| zone.rooms.iter().enumerate().filter(|(_, r)| r.flags & 1 == 0 && !r.portal_list.is_empty()).map(move |(r, _)| (z, r))).collect();
    assert_eq!(closed.len(), 595, "closed rooms with a doorway");
    for (n, &(z, r)) in closed.iter().enumerate() {
        // its middle, and in its doorways' planes: in the doorway and beside it
        let room = &w.zones[z].rooms[r];
        let mid = |a: F<M>, b: F<M>| (a.0 + b.0) / 2.0;
        let middle = [mid(room.bbox.min.x, room.bbox.max.x), mid(room.bbox.min.y, room.bbox.max.y), mid(room.bbox.min.z, room.bbox.max.z)];
        let mut eyes = vec![middle];
        for p in room.portal_list.iter().take(4) {
            let k = p.verts.len() as f32;
            let door = p.verts.iter().fold([0.0f32; 3], |a, v| [a[0] + v.x.0 / k, a[1] + v.y.0 / k, a[2] + v.z.0 / k]);
            for (from, off) in [(door, 0.0), (door, 0.01), (middle, 0.01)] {
                let d = p.plane.distance(&Vect3::of(from[0], from[1], from[2])).0 - off;
                eyes.push([from[0] - p.plane.n.x.0 * d, from[1] - p.plane.n.y.0 * d, from[2] - p.plane.n.z.0 * d]);
            }
        }
        for (k, eye) in eyes.into_iter().enumerate() {
            let yaw = (n + k) as f32 * 0.7;
            check(&mut w, eye, yaw, -0.1);
            check(&mut w, eye, yaw + 1.6, 0.2);
        }
    }
    eprintln!("{same} views the same ({taken} actors; {out_of_view} out of view left out); the console's walk given up in {given_up}");
    assert!(same > 3000 && taken > 10_000, "views compared: {same}, actors {taken}");
    assert!(given_up > 0, "the control: a walk of the console's past {} rooms", Console::MOST);
}

/// Slagbreath 7694 and 7603: a camera in the plane of one of Neriak's
/// doorways, looking along it. The control: the console's walk has not ended
/// there after `MOST` rooms (nor after three million).
#[test]
fn a_camera_in_a_doorways_plane_ends_its_walk() {
    let Some(mut w) = world() else { return };
    // the actors looked at, a measure of the rooms walked
    let looked = std::cell::Cell::new(0usize);
    let each = |_: usize| {
        looked.set(looked.get() + 1);
        None
    };
    let mut endless = 0;
    for (eye, yaw, pitch) in [([25012.123f32, 11.432701, 8887.0], 5.0324736f32, -0.6219573f32), ([25008.07, 9.426989, 8886.999], 4.800569, 0.25658423), ([25384.998, 16.10491, 8769.874], 4.6800547, 0.36771244)] {
        let cam = camera(eye, yaw, pitch, 1000.0);
        endless += (Console::walk(&w, &cam).1 >= Console::MOST) as usize;
        for _ in 0..10 {
            w.raster_actors(&cam, &cam.position, &each);
        }
    }
    assert!(looked.get() < 200_000, "actors looked at in 30 walks: {}", looked.get());
    assert!(endless > 0, "the control");
    eprintln!("{} actors looked at in 30 walks; the console's does not end in {endless} of 3", looked.get());
}
