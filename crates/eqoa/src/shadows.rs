//! The characters' blob shadows, as `VIScene` draws them: `vi::shadow`
//! (`RenderShadow`, held to the decomp by its oracle, `oracle_shadow`) over
//! the walker's world (`World::query_intersection_actors`: the ground and the
//! placed props under each, as the default `VIActorFilter` takes them), drawn
//! by `render::shadow` under `SetSky`'s material.
//!
//! The queue is `RasterActor`'s: every character the game rasters this frame
//! (a creature drawn, the player while its own actor is shown: not in first
//! person, `Play::self_shown`) within 50 of the eye (`d2 < m_farPlane`), at
//! most 128, in the order `VIScene::Render`'s walk rasters their actors
//! (`World::raster_actors`: from the camera's room, outdoors the world by the
//! frustum, indoors the room and what its portals show, each actor's bound
//! inside the clip volume it is reached under, `CullByTop`). A character
//! behind a wall, in a room no portal in view reaches, casts none. A
//! skin-hidden (invisible) character keeps its shadow: the game hides its
//! skins, not its actor. The rooms and the portals go by the drawn view (its
//! eye and frustum, the window's shape); the distances by the eye every other
//! `RasterActor` distance goes by here (`lod::eye`: drawn in to the game's
//! camera ceiling), so zoomed out past the game's camera the player's own
//! shadow stays. A caster with no actor (the viewer's own body, out of play)
//! goes by the frustum alone, after them. No shadow.tga in the library (FX.CSF's), no material
//! (`m_p1880` -1), no shadows. A Wisp (`wisp`, a server's race) takes its place in
//! the queue, its actor rastered, and casts none: its shadow is the human's under its
//! armour (`Caster::casts`).
//!
//! Drawn after the particle system's billboards and before the weather's, as
//! `VIScene::Render` draws `RenderShadows` after `VIParticleSystem::Render`
//! (`viewer`, `render::billboard`'s late slot). The options' Shadows off
//! draws none.

use esf::Library;
use glam::{Mat4, Vec3, Vec4};
use render::wgpu;
use vi::clipstack::{Camera, Frustum};
use vi::csprite::CSprite;
use vi::flora::QueryTriList;
use vi::fpu::{Ee, F};
use vi::geom::{BBox, Matrix44, Sphere};
use vi::shadow::{MAX_SHADOWS, ShadowScene, TEXTURE, render_shadow, within};
use vi::vect::Vect3;
use vi::world::World;

/// A character `RasterActor` rasters this frame, as `RenderShadow` reads it:
/// its actor's transform (`GetActorTransform`) and place, each slot's world
/// transform (`CalcSlotWorldTransform`: the slot's node under the centre
/// transform; None where the sprite lacks the slot, which is the actor's own
/// transform) and its actor's bound (for `CullByTop`; None: not culled).
#[derive(Clone, Debug)]
pub struct Caster {
    pub transform: Matrix44<Ee>,
    pub location: Vect3<Ee>,
    /// Each slot's node's world transform (None where the sprite lacks the
    /// slot), and the centre transform the slot's world transform is taken
    /// under (`slot`).
    pub nodes: [Option<Matrix44<Ee>>; 9],
    pub centre: Matrix44<Ee>,
    pub bound: Option<Sphere<Ee>>,
    /// Its actor in the walker's world (`raster_actors` finds it in the
    /// rooms), and its sprite's off distance (`lod::off_dist`).
    pub actor: Option<usize>,
    pub off: f32,
    /// Whether its shadow is drawn: not a Wisp's (`wisp::is`), which keeps
    /// its place in the queue all the same, so every other's is as it was.
    pub casts: bool,
}

impl Caster {
    /// A posed CSprite's caster: `transform` its actor's, `centre` the
    /// centre transform it was drawn with (`CalcTransAboutCenter`).
    pub fn of(transform: Matrix44<Ee>, cs: &CSprite<Ee>, centre: &Matrix44<Ee>, bound: Option<Sphere<Ee>>) -> Self {
        let mut nodes = [None; 9];
        for (k, s) in nodes.iter_mut().enumerate() {
            *s = usize::try_from(cs.node_ids[k]).ok().and_then(|n| cs.h.nodes.get(n)).map(|n| n.world);
        }
        Caster { transform, location: transform.m[3].xyz(), nodes, centre: *centre, bound, actor: None, off: crate::lod::OFF_DIST, casts: true }
    }

    /// The caster as its actor `actor` in the walker's world, its body's off
    /// distance `off`.
    pub fn on(mut self, actor: Option<usize>, off: f32) -> Self {
        self.actor = actor;
        self.off = off;
        self
    }

    /// The caster casting its shadow or, `casts` false (a Wisp's), queued
    /// with none drawn.
    pub fn casting(mut self, casts: bool) -> Self {
        self.casts = casts;
        self
    }

    /// `CalcSlotWorldTransform(slot)`: the slot's world transform (its
    /// node's under the centre transform), or the actor's own where the
    /// sprite lacks the slot.
    pub fn slot(&self, slot: i32) -> Matrix44<Ee> {
        match self.nodes.get(slot as usize).copied().flatten() {
            Some(n) => Matrix44::mul(&n, &self.centre),
            None => self.transform,
        }
    }

    /// The translation of `slot`'s world transform, its last row alone
    /// (`Matrix44::mul_row`: the same row as `slot`'s).
    pub fn slot_location(&self, slot: i32) -> Vect3<Ee> {
        match self.nodes.get(slot as usize).copied().flatten() {
            Some(n) => Matrix44::mul_row(&n.m[3], &self.centre).xyz(),
            None => self.transform.m[3].xyz(),
        }
    }
}

/// The walker's own body as a caster (the player's actor: its heading, at
/// its drawn place, `Walker::pose`'s centre transform), its bound off
/// `model`'s sprite in the walker's world when given; None without a
/// CSprite. The pose is the frame's when the walker has been posed.
pub fn walker_caster(walker: &mut crate::walker::Walker, lib: &Library, model: Option<u32>) -> Option<Caster> {
    let actor = walker.actor();
    let bound = model.and_then(|m| lib.with_view(lib.view_for(m as i32), || lib.lookup(m as i32))).and_then(|r| walker.scene.find_sprite(lib, r)).map(|s| {
        let b = walker.scene.sprites[s].bsphere;
        Sphere { c: actor.mul_point(&b.c), r: b.r }
    });
    let cs = walker.sprite.as_mut()?;
    let centre = cs.h.calc_trans_about_center(&actor, &walker.anims);
    Some(Caster::of(actor, cs, &centre, bound))
}

/// `RenderShadow`'s scene: the casters and the walker's world.
struct Scene<'a> {
    world: &'a mut World<Ee>,
    casters: &'a [Caster],
}

impl ShadowScene<Ee> for Scene<'_> {
    fn has_sprite(&self, _: i32) -> bool {
        true
    }
    fn actor_transform(&self, actor: i32) -> Matrix44<Ee> {
        self.casters[actor as usize].transform
    }
    fn actor_location(&self, actor: i32) -> Vect3<Ee> {
        self.casters[actor as usize].location
    }
    fn slot_world_transform(&self, actor: i32, slot: i32) -> Matrix44<Ee> {
        self.casters[actor as usize].slot(slot)
    }
    fn slot_world_location(&self, actor: i32, slot: i32) -> Vect3<Ee> {
        self.casters[actor as usize].slot_location(slot)
    }
    fn query(&mut self, b: &BBox<Ee>, l: &mut QueryTriList<Ee>) {
        self.world.query_intersection_actors(b, l);
    }
}

/// `RasterActor`'s queue over `casters`: those with an actor in the order
/// `raster_actors` rasters them under `cam` (its rooms, portals and clip
/// volumes; each one's off distance from `eye`), then those without one in
/// view of `planes` (`particles::frustum`'s), each within 50 of `eye`, at most
/// 128.
pub fn queue(world: &mut World<Ee>, casters: &[Caster], cam: &Camera<Ee>, eye: &Vect3<Ee>, planes: &[Vec4; 6]) -> Vec<usize> {
    let by_actor = actors_of(casters);
    let off = |a: usize| by_actor.get(a).copied().flatten().map(|k| F::new(casters[k].off));
    let order = world.raster_actors(cam, eye, &off);
    queue_of(casters, &by_actor, &order, eye, planes)
}

/// Each actor (by its index) to its caster, if it has one: the last caster
/// on it, as a map from actor to caster made in the casters' order keeps.
fn actors_of(casters: &[Caster]) -> Vec<Option<usize>> {
    let mut by_actor = vec![None; casters.iter().filter_map(|c| c.actor).max().map_or(0, |a| a + 1)];
    for (k, c) in casters.iter().enumerate() {
        if let Some(a) = c.actor {
            by_actor[a] = Some(k);
        }
    }
    by_actor
}

/// The queue from the actors the walk rastered (`order`, in its order), each
/// actor's caster by `by_actor` (`actors_of`).
fn queue_of(casters: &[Caster], by_actor: &[Option<usize>], order: &[usize], eye: &Vect3<Ee>, planes: &[Vec4; 6]) -> Vec<usize> {
    let mut q: Vec<usize> = order.iter().filter_map(|&a| by_actor.get(a).copied().flatten()).filter(|&k| within(&casters[k].location, eye)).collect();
    let in_view = |b: &Option<Sphere<Ee>>| {
        b.as_ref().is_none_or(|b| {
            let c = Vec3::new(b.c.x.0, b.c.y.0, b.c.z.0);
            planes.iter().all(|p| p.dot(c.extend(1.0)) >= -b.r.0)
        })
    };
    q.extend(casters.iter().enumerate().filter(|(_, c)| c.actor.is_none() && in_view(&c.bound) && within(&c.location, eye)).map(|(k, _)| k));
    q.truncate(MAX_SHADOWS);
    q
}

/// The drawn view as `VICamera` keeps it for the walk: the frustum's eight
/// corners in `CalcFrustum`'s order (the near plane's top-left, top-right,
/// bottom-right, bottom-left, then the far plane's) unprojected from
/// `view_proj` (the window's own view, its depth 0 at the near plane and 1
/// at the far), its planes made of them (`CalcPlanes`), the eye `at`, the
/// view's direction and its far distance along it.
pub fn game_camera(view_proj: Mat4, at: Vec3) -> Camera<Ee> {
    let inv = view_proj.as_dmat4().inverse();
    let corner = |x: f64, y: f64, z: f64| {
        let p = inv * glam::DVec4::new(x, y, z, 1.0);
        (p / p.w).truncate()
    };
    let c = [(-1.0, 1.0, 0.0), (1.0, 1.0, 0.0), (1.0, -1.0, 0.0), (-1.0, -1.0, 0.0), (-1.0, 1.0, 1.0), (1.0, 1.0, 1.0), (1.0, -1.0, 1.0), (-1.0, -1.0, 1.0)].map(|(x, y, z)| corner(x, y, z));
    let near = (c[0] + c[1] + c[2] + c[3]) / 4.0;
    let far = (c[4] + c[5] + c[6] + c[7]) / 4.0;
    let dir = (far - near).normalize_or(glam::DVec3::Z);
    let v = |p: glam::DVec3| Vect3::of(p.x as f32, p.y as f32, p.z as f32);
    Camera { frustum: Frustum::of_corners(c.map(v)), position: Vect3::of(at.x, at.y, at.z), dir: v(dir), far: F::new((far - at.as_dvec3()).dot(dir) as f32) }
}

/// The shadows of a frame.
#[derive(Default)]
pub struct Shadows {
    /// shadow.tga's DictID, while the library has it
    texture: Option<i32>,
    /// this frame's vertices, three a triangle, relative to `eye`
    verts: Vec<render::shadow::Vertex>,
    eye: Vec3,
    /// where the queue measured from (`lod::eye`: the game's camera)
    game_eye: Vec3,
    /// how many were queued and drawn, and their triangles (`describe`)
    queued: usize,
    drawn: usize,
    tris: usize,
}

impl Shadows {
    pub fn new() -> Self {
        Self::default()
    }

    /// `RenderShadows` over this frame's `casters`: the queue (`queue`, from
    /// the eye `eye`, in `view_proj`'s view), each shadow made over `world`
    /// (but a caster's that casts none, `Caster::casts`), its vertices
    /// relative to `rel` (the view's eye, as the frame draws them). Nothing
    /// when the library has no shadow.tga.
    pub fn frame(&mut self, world: &mut World<Ee>, lib: &Library, casters: &[Caster], eye: &Vect3<Ee>, view_proj: Mat4, rel: Vec3) {
        self.verts.clear();
        self.eye = rel;
        self.game_eye = Vec3::new(eye.x.0, eye.y.0, eye.z.0);
        let id = vi::hash::hash_resource_id(TEXTURE) as i32;
        self.texture = lib.surface(id).is_some().then_some(id);
        let cam = game_camera(view_proj, rel);
        let q = queue(world, casters, &cam, eye, &crate::particles::frustum(view_proj));
        self.queued = q.len();
        self.drawn = 0;
        self.tris = 0;
        if self.texture.is_none() {
            return;
        }
        let mut sc = Scene { world, casters };
        let r = rel.as_dvec3();
        for k in q.into_iter().filter(|&k| casters[k].casts) {
            let Some(s) = render_shadow(&mut sc, 0, k as i32) else { continue };
            self.drawn += 1;
            self.tris += s.tris.len();
            for t in &s.tris {
                for v in t {
                    let at = glam::DVec3::new(v.at.x.0 as f64, v.at.y.0 as f64, v.at.z.0 as f64) - r;
                    self.verts.push(render::shadow::Vertex { at: at.as_vec3().to_array(), uv: [v.uv.x.0, v.uv.y.0], alpha: v.color.a.0 });
                }
            }
        }
    }

    /// The frame's shadows to the GPU, nearer the camera by `SetZBias(15)`
    /// under `proj` as the game's camera pulls them (from the queue's eye,
    /// which the view's is that far behind); none: nothing is drawn.
    pub fn upload(&self, renderer: &mut render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, lib: &Library, proj: &Mat4) {
        let far = proj.w_axis.z / (proj.z_axis.z + 1.0);
        let k = render::shadow::z_bias_reciprocal(vi::shadow::Z_BIAS, GAME_NEAR, far);
        let bias = render::shadow::Bias { clip_z: proj.w_axis.z, k, behind: self.eye.distance(self.game_eye) };
        let texture = self.texture.unwrap_or(0);
        renderer.set_shadows(device, queue, texture, &self.verts, self.eye, bias, &render::library_textures(lib));
    }

    /// Lets go of what was drawn (Shadows turned off).
    pub fn clear(&mut self, renderer: &mut render::Renderer, device: &wgpu::Device, queue: &wgpu::Queue, lib: &Library) {
        self.verts.clear();
        self.queued = 0;
        self.drawn = 0;
        self.tris = 0;
        renderer.set_shadows(device, queue, 0, &[], self.eye, render::shadow::Bias::default(), &render::library_textures(lib));
    }

    pub fn describe(&self) -> String {
        format!("shadows: {} queued, {} drawn, {} triangles{}", self.queued, self.drawn, self.tris, if self.texture.is_none() { " (no shadow.tga)" } else { "" })
    }
}

/// The game camera's near plane (`VIClient`'s `m_camera.Init(.., 0.1f, 900.0f)`),
/// which the GS's screen Z spans from: the Z bias is a shift of 1/w over it.
pub const GAME_NEAR: f32 = 0.1;

#[cfg(test)]
mod tests {
    use super::*;

    fn caster(at: [f32; 3], r: f32) -> Caster {
        let m = Matrix44::transform(&Vect3::of(0.0, 0.0, 0.0), F::ONE, &Vect3::of(at[0], at[1], at[2]));
        Caster { transform: m, location: m.m[3].xyz(), nodes: [None; 9], centre: Matrix44::identity(), bound: Some(Sphere { c: Vect3::of(at[0], at[1] + 1.0, at[2]), r: F::new(r) }), actor: None, off: crate::lod::OFF_DIST, casts: true }
    }

    /// `RasterActor`'s queue: within 50 of the eye (the distance squared
    /// under 2500, height and all), in view, in the casters' order, 128 at
    /// most. The controls: one 50.01 away, one 30 across but 45 above, and
    /// one behind the camera are not queued; with no view, the one behind is.
    #[test]
    fn the_queue_is_raster_actors() {
        let eye = Vect3::of(100.0, 10.0, 100.0);
        // a view down -z from the eye: everything with z < 100 + r is in it
        let planes = [Vec4::new(0.0, 0.0, -1.0, 100.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0)];
        let cs = vec![
            caster([100.0, 10.0, 60.0], 1.0),
            caster([100.0, 10.0, 49.99], 1.0),
            caster([100.0, 10.0, 49.0], 1.0),
            caster([100.0, 10.0 + 45.0, 70.0], 1.0),
            caster([100.0, 10.0, 130.0], 1.0),
            caster([130.0, 30.0, 70.0], 1.0),
        ];
        // 40, 50.01, 51, sqrt(2025 + 900) = 54.1, behind (z 130), and the
        // last sqrt(900 + 400 + 900) = 46.9
        assert_eq!(queue_of(&cs, &actors_of(&cs), &[], &eye, &planes), vec![0, 5]);
        let all = [Vec4::new(0.0, 0.0, 0.0, 1.0); 6];
        assert_eq!(queue_of(&cs, &actors_of(&cs), &[], &eye, &all), vec![0, 4, 5], "the control: no view, the one behind is queued");
        let many: Vec<Caster> = (0..200).map(|k| caster([100.0, 10.0, 99.0 - k as f32 * 0.2], 1.0)).collect();
        let q = queue_of(&many, &actors_of(&many), &[], &eye, &planes);
        assert_eq!((q.len(), q[0], q[127]), (128, 0, 127), "the first 128 in order");
    }

    /// Casters with actors go by the walk: in the order it rastered their
    /// actors (not the casters'), only those it rastered (in view or not by
    /// the frustum), each within 50; the actor-less after them by the
    /// frustum. The controls: the same casters with no actor go by the
    /// frustum and their own order.
    #[test]
    fn casters_with_actors_go_by_the_walk() {
        let eye = Vect3::of(100.0, 10.0, 100.0);
        let planes = [Vec4::new(0.0, 0.0, -1.0, 100.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0), Vec4::new(0.0, 0.0, 0.0, 1.0)];
        let cs = vec![
            caster([100.0, 10.0, 60.0], 1.0).on(Some(7), 100.0),
            caster([100.0, 10.0, 70.0], 1.0).on(Some(3), 100.0),
            caster([100.0, 10.0, 80.0], 1.0).on(Some(9), 100.0),
            caster([100.0, 10.0, 40.0], 1.0).on(Some(5), 100.0),
            caster([100.0, 10.0, 90.0], 1.0),
        ];
        // the walk rastered 9 (behind a wall the frustum would have taken 7)
        // then 3 then 5 (51 away)
        assert_eq!(queue_of(&cs, &actors_of(&cs), &[9, 3, 5], &eye, &planes), vec![2, 1, 4]);
        let none: Vec<Caster> = cs.iter().cloned().map(|c| c.on(None, 100.0)).collect();
        assert_eq!(queue_of(&none, &actors_of(&none), &[9, 3, 5], &eye, &planes), vec![0, 1, 2, 4], "the control: the frustum alone");
    }

    /// On the disc's Freeport, from inside the building by the docks (zone 84
    /// room 27) looking every way: a caster on an actor behind its walls (in
    /// view and within 50, so the frustum alone would take it) is not queued,
    /// and one on an actor the walk rasters within 50 is. The control: the
    /// caster behind the wall with no actor is queued by the frustum.
    #[test]
    fn behind_a_wall_casts_no_shadow() {
        let Some(mut w) = crate::walker::tests::tunaria_round(25488.0, 15629.0) else { return };
        let eye_g = Vec3::new(25488.0, 62.0, 15629.0);
        let eye = Vect3::of(eye_g.x, eye_g.y, eye_g.z);
        let mut hidden_checked = 0;
        for step in 0..32 {
            let yaw = step as f32 * std::f32::consts::TAU / 32.0;
            let dir = Vec3::new(yaw.sin(), -0.25, yaw.cos()).normalize();
            let v = glam::camera::rh::view::look_to_mat4(eye_g, dir, Vec3::Y);
            let p = crate::walker::projection_to(4.0 / 3.0, 300.0);
            let vp = p * v;
            let cam = game_camera(vp, eye_g);
            let planes = crate::particles::frustum(vp);
            let all = |_: usize| Some(F::<Ee>::new(500.0));
            let rastered = w.raster_actors(&cam, &eye, &all);
            let (cs, free) = {
                let near = |a: usize| within(&w.actors[a].location, &eye);
                let seen = rastered.iter().copied().find(|&a| near(a));
                let in_frustum = |a: usize| {
                    let b = &w.actors[a].bound;
                    let c = Vec3::new(b.c.x.0, b.c.y.0, b.c.z.0);
                    planes.iter().all(|p| p.dot(c.extend(1.0)) >= -b.r.0)
                };
                let hidden = (0..w.actors.len()).find(|&a| w.actors[a].flags & 5 == 0 && w.actors[a].sprite.is_some() && near(a) && in_frustum(a) && !rastered.contains(&a));
                let (Some(seen), Some(hidden)) = (seen, hidden) else { continue };
                let at = |a: usize| {
                    let l = w.actors[a].location;
                    let m = Matrix44::transform(&Vect3::of(0.0, 0.0, 0.0), F::ONE, &l);
                    Caster { transform: m, location: l, nodes: [None; 9], centre: Matrix44::identity(), bound: Some(w.actors[a].bound), actor: Some(a), off: 500.0, casts: true }
                };
                (vec![at(hidden), at(seen)], vec![at(hidden).on(None, 500.0)])
            };
            assert_eq!(queue(&mut w, &cs, &cam, &eye, &planes), vec![1], "step {step}: the one behind the wall casts none");
            assert_eq!(queue(&mut w, &free, &cam, &eye, &planes), vec![0], "step {step}: the control, the frustum alone");
            hidden_checked += 1;
        }
        assert!(hidden_checked >= 8, "views with an actor behind a wall: {hidden_checked}");
    }

    /// A Wisp's caster (`casts` false, petition 1449: its shadow is the
    /// human's under its armour) keeps its place in `RasterActor`'s queue and
    /// draws no shadow, and the shadow of the character beside it is byte for
    /// byte what it is with no Wisp there. The control: the same caster
    /// casting draws its own. Two characters a step and a half apart on
    /// Freeport's street, seen from 9 off.
    #[test]
    fn a_caster_that_casts_none_draws_no_shadow() {
        let (x, z) = (25275.115f32, 15766.627f32);
        let Some(mut w) = crate::walker::tests::tunaria_round(x, z) else { return };
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let mut iso = iso::Iso::open(&path).unwrap();
        let mut lib = Library::new();
        lib.add("FX.CSF", esf::Container::open(iso.read("FX.CSF").unwrap()).unwrap());
        let y = crate::walker::ground(&mut w, x, z).expect("the street");
        let (human, wisp) = (caster([x, y, z], 1.0), caster([x + 1.5, y, z], 1.0).casting(false));
        let eye_g = Vec3::new(x + 0.75, y + 4.0, z + 8.0);
        let vp = crate::walker::projection_to(4.0 / 3.0, 300.0) * glam::camera::rh::view::look_at_mat4(eye_g, Vec3::new(x + 0.75, y, z), Vec3::Y);
        let eye = Vect3::of(eye_g.x, eye_g.y, eye_g.z);
        let mut frame = |cs: &[Caster]| {
            let mut sh = Shadows::new();
            sh.frame(&mut w, &lib, cs, &eye, vp, eye_g);
            (sh.queued, sh.drawn, sh.verts)
        };
        let (alone, with_wisp, casting) = (frame(&[human.clone()]), frame(&[human.clone(), wisp.clone()]), frame(&[human.clone(), wisp.clone().casting(true)]));
        assert!(alone.1 == 1 && !alone.2.is_empty(), "the human's shadow on the street: {} triangles", alone.2.len() / 3);
        assert_eq!((with_wisp.0, with_wisp.1), (2, 1), "the Wisp queued, its shadow not drawn");
        let bits = |v: &[render::shadow::Vertex]| v.iter().flat_map(|v| v.at.into_iter().chain(v.uv).chain([v.alpha])).map(f32::to_bits).collect::<Vec<u32>>();
        assert_eq!(bits(&with_wisp.2), bits(&alone.2), "the human's shadow byte for byte as with no Wisp there");
        assert_eq!((casting.0, casting.1), (2, 2), "the control: casting, both drawn");
        assert!(casting.2.len() > alone.2.len(), "the control: its shadow's triangles too ({} against {})", casting.2.len() / 3, alone.2.len() / 3);
    }

    /// A slot the sprite lacks is the actor's own transform
    /// (`CalcSlotWorldTransform`'s else); one it has, its node's under the
    /// centre transform.
    #[test]
    fn a_missing_slot_is_the_actors_transform() {
        let mut c = caster([5.0, 6.0, 7.0], 1.0);
        c.nodes[4] = Some(Matrix44::transform(&Vect3::of(0.0, 0.0, 0.0), F::ONE, &Vect3::of(5.0, 7.3, 7.0)));
        assert_eq!(c.slot(5).m[3].y.0, 6.0);
        assert_eq!(c.slot(4).m[3].y.0, 7.3);
        assert_eq!(c.slot(9).m[3].y.0, 6.0, "past the table: the actor's");
        assert_eq!((c.slot_location(5).y.0, c.slot_location(4).y.0, c.slot_location(9).y.0), (6.0, 7.3, 6.0), "and their places");
    }

    /// A slot's place (`slot_location`, all `RenderShadow` reads of it) is
    /// its world transform's translation bit for bit, for nodes and centre
    /// transforms as a posed sprite has them (turned, scaled, far out in
    /// the world); a slot the sprite lacks, the actor's place.
    #[test]
    fn a_slots_place_is_its_transforms_translation() {
        let mut seed = 5u64;
        let mut r = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((seed >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        };
        for _ in 0..2000 {
            let at = Vect3::of(25_000.0 + 300.0 * r(), 50.0 * r(), 15_000.0 + 300.0 * r());
            let centre = Matrix44::transform(&Vect3::of(3.2 * r(), 0.4 * r(), 0.2 * r()), F::new(0.9 + 0.3 * r()), &at);
            let mut c = Caster { centre, ..caster([at.x.0, at.y.0, at.z.0], 1.0) };
            for (k, n) in c.nodes.iter_mut().enumerate() {
                *n = (k != 3).then(|| Matrix44::transform(&Vect3::of(3.0 * r(), 3.0 * r(), 3.0 * r()), F::ONE, &Vect3::of(0.6 * r(), 1.8 * (r() + 1.0), 0.6 * r())));
            }
            for slot in 0..10 {
                let (place, whole) = (c.slot_location(slot), c.slot(slot).m[3]);
                assert_eq!([place.x.0, place.y.0, place.z.0].map(f32::to_bits), [whole.x.0, whole.y.0, whole.z.0].map(f32::to_bits), "slot {slot}");
            }
        }
    }
}
