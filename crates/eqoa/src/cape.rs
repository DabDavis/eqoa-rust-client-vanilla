//! Capes: a wear slot of go-eqoa-server's own, on a server that turns it on
//! (the Heirloom Test Server; its owner, 2026-11-08: "lets add a new equip slot
//! for heirloom server only. capes for all. there are many capes we can borrow
//! from for various styles."). The game has no cape slot and no cape art, so a
//! PS2 is sent a cape as a plain item and never sees one worn; this client
//! answers the server's offer (`net::session::OP_CAPES`) and draws them.
//!
//! The art is borrowed from the capes the disc's own characters wear
//! ([`STYLES`]): a cape is the triangles of its body's cape materials, cut out
//! (`Source`), and put on a player's character skinned to its skeleton so it
//! moves with the body:
//!
//! - On the skeleton the cape was made on, as it is. Every player race's body
//!   is built on one of two skeletons, each the same bone for bone in every
//!   body that has it (forty nodes: the human, dark elf, gnome, halfling and
//!   dwarf of either sex; forty-three: the elf, troll, barbarian, erudite,
//!   ogre's), and the capes' bodies are built on them too (the knight's, the
//!   vampire's and the Dawn Maiden's on the forty, Dread's on the forty-three).
//!   Their capes hang from the shoulders, the spine and the two back flap
//!   bones every player skeleton has for a robe's tail, which the race's own
//!   walk and run swing: a cape sways as a robe's tail does.
//! - On the other player skeleton, each bone on the one of the same role
//!   (`ON_40`, `ON_43`), each vertex kept where it was about its bones, put
//!   about theirs on the wearer (every skeleton on the disc binds
//!   world-aligned, so a bone's bind is a place: `transfer`).
//! - On any other body that stands on two legs (a server's own races'
//!   bodies), likewise by its parts (`Frame::roles`): its spine by height, its
//!   head, its arms from the hands up and its legs from the thighs down; a
//!   bone with no counterpart (a back flap) on its nearest parent's, so a cape
//!   whose corners ride the arms (the vampire's) still folds with them.
//!   Bodies with wings wear none (`NO_CAPE`).
//!
//! On a body broader than the cape's own the cape goes wider and further
//! back, so the body does not show through it; on a body not a player's it is
//! sized to it, up and across (`spread`).
//!
//! Then it is settled on its wearer, so that what the wearer wears (plate,
//! a robe's skirt, broad shoulders) does not show through it as it stands,
//! walks and runs (`settle`; the owner, trying them: "they may need to sit
//! back off the armor a tad. the armor is clipping through the cape"). Where
//! it lies close over the back, the neck and the tops of the shoulders it is
//! skinned as the body right under it is, and below the hips it swings as the
//! robe's tail under it does (`follow`), so the two move as one; then the
//! wearer's own stand, walk and run are played and wherever the body still
//! comes through it, or within a little of it (a broad back, an arm swung
//! back), it is moved out from the body that far (`sway`): only there, and
//! never more than 8% of the body's height to the shoulders, so where nothing
//! comes near it it rests where it did. A collar or a mantle over the
//! shoulders lies near where it rests: the body moving moves a mantle a
//! fifth and a collar's sides half as far as the rest, and a face lying flat
//! moves up off the shoulders, not out, so a man's collar on a creature's
//! hunched shoulders (a minotaur's, under the knight's cape) comes up over
//! them instead of sinking in, and the vampire's mantle no longer stands out
//! wide and forward round a dark elf's neck: a flat top's way out is
//! measured from the spine below the neck (`facing`), and the neck passes
//! through a collar. Each cape is fitted both ways, flat
//! tops up and flat tops out from the body as the rest, and up is kept unless
//! out leaves clearly less of the body through it over the poses and no more
//! in the worst of them, as the body's edges through it measure (`through`:
//! a creature's back under a flat top clears out, not up, and its long edges
//! cross a cape with neither end under it).
//!
//! A cape fitted is in its wearer's bind pose and names its wearer's nodes, so
//! it is drawn with the body's own skin palette. With none worn nothing is
//! made and nothing more is drawn: the frame is the game's.

use esf::{Era, Library};
use glam::Vec3;
use std::collections::HashMap;
use std::rc::Rc;
use vi::character::{AnimCache, load_csprite};
use vi::csprite::{CSprite, Rand};
use vi::fpu::Ee;
use vi::hsprite::AnimScene;

pub use net::cape::{Cape, EQUIP_SLOT, WEAR_SLOT};

/// A cape's art: the body (CHAR.ESF DictID) whose cape it is and the palette
/// entries the cape is drawn in on it.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// What the server's items name it by (`itempattern.model`).
    pub id: u8,
    pub body: u32,
    pub entries: &'static [i32],
    /// What it is, for the log and the shots.
    pub what: &'static str,
}

/// The capes this client draws, by the style the server names. Every one is
/// a cape of its own material on its body (its triangles and none of the
/// body's): the vampire's is two (its outside and its lining, the same
/// triangles turned); Dread's is worn alone or with the fur over its
/// shoulders (a golem's, as wide on anyone).
pub const STYLES: &[Style] = &[
    Style { id: 1, body: 0xD130_0BD3, entries: &[6], what: "the silver knight's long blue cape" },
    Style { id: 2, body: 0xCE1B_8083, entries: &[7, 9], what: "Magnus Jaeger's high-collared black cape" },
    Style { id: 3, body: 0xD754_0FDA, entries: &[7], what: "the Dawn Maiden's pleated violet cape" },
    Style { id: 4, body: 0xDC3B_3450, entries: &[3], what: "Dread's maroon cape" },
    Style { id: 5, body: 0xDC3B_3450, entries: &[3, 1], what: "Dread's maroon cape and its fur mantle" },
];

/// The style of this id, if this client has its art.
pub fn style(id: u8) -> Option<&'static Style> {
    STYLES.iter().find(|s| s.id == id)
}

/// The bodies of a server's races that stand crouched, so a cape sized on
/// their bind pose hung to the ground and past it: the goblins' (race 13's own
/// body and every one its options offer, `slotless::GOBLINS`; the owner,
/// 2026-11-10: "on goblins they are too big"). A goblin is bound standing up
/// (its shoulders 1.11 over the ground) and rests in a crouch (0.79), its
/// pelvis, which the cape's lower half hangs from, a third lower, so its cape
/// is sized as it stands (`standing`), and across by its shoulders, not by the
/// harness or pads some wear over them (`shouldered`: the chieftain's). The
/// kobold and the froglok crouch too and are left as they are (their capes
/// were not asked about).
const CROUCHED: &[u32] = crate::slotless::GOBLINS;

/// The bodies of a server's races that wear no cape: wings where it would
/// hang (the pixie's and the fairy's, 0x94BA77CD and 0x7A85646C, and the
/// gargoyle's, 0xB4D2D132), which it would cut through.
pub const NO_CAPE: &[u32] = &[0x94BA_77CD, 0x7A85_646C, 0xB4D2_D132];

#[cfg(not(test))]
static OFFERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    /// A test's own, so tests running at once never see each other's.
    static OFFERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the server offered capes and this client took them (the session's
/// `capes`): a cape item then goes in its slot. One session a program.
pub fn offered() -> bool {
    #[cfg(not(test))]
    return OFFERED.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    return OFFERED.with(|o| o.get());
}

/// Set from the session as it stands (`Play`, each frame).
pub fn set_offered(on: bool) {
    #[cfg(not(test))]
    OFFERED.store(on, std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    OFFERED.with(|o| o.set(on));
}

/// `f` run with capes offered or not on this thread (a test's), put back after.
#[cfg(test)]
pub fn with_offered<T>(on: bool, f: impl FnOnce() -> T) -> T {
    let old = offered();
    set_offered(on);
    let out = f();
    set_offered(old);
    out
}

/// The word an item's description names the cape's slot by (WORDS.TXT has
/// none: no retail slot is a cape's).
pub const SLOT_WORD: &str = "Cape";

/// The forty-node player skeleton's parents (the human male's, `HumanMale`).
const P40_PARENTS: [i32; 40] = [-1, 0, 1, 2, 3, 4, 4, 6, 4, 8, 2, 2, 11, 12, 13, 14, 13, 16, 13, 12, 2, 20, 21, 22, 23, 22, 25, 22, 21, 0, 29, 30, 31, 0, 33, 34, 35, 0, 0, 38];
/// The forty-three-node player skeleton's parents (the elf's, Dread's).
const P43_PARENTS: [i32; 43] = [-1, 0, 1, 2, 3, 4, 5, 5, 7, 5, 3, 10, 11, 12, 13, 14, 13, 16, 13, 12, 3, 3, 21, 22, 23, 24, 25, 24, 27, 24, 23, 1, 0, 32, 33, 34, 0, 36, 37, 38, 0, 0, 41];

/// Each of the forty-three's nodes on the forty's of the same role: the
/// pelvis, the spine (both of its lower bones on the forty's one), the chest,
/// neck and head; the collarbones and upper arms on the forty's upper arms
/// (its arms hang from the spine), the arms, hands and fingers; the chest's
/// and belly's front on the forty's chest front and front flap; the legs; the
/// back flap's two bones on the forty's two.
const ON_40: [u8; 43] = [
    0, 1, 1, 2, 3, 4, 5, 6, 7, 8, //
    11, 11, 12, 13, 14, 15, 16, 17, 18, 19, //
    10, //
    20, 20, 21, 22, 23, 24, 25, 26, 27, 28, //
    37, //
    29, 30, 31, 32, //
    33, 34, 35, 36, //
    37, 38, 39,
];

/// Each of the forty's nodes on the forty-three's of the same role: as
/// `ON_40` the other way, the upper arms on the collarbones (a cape's corner
/// skinned to the shoulder stays on it as the arm swings), the spine on the
/// forty-three's upper spine bone.
const ON_43: [u8; 40] = [
    0, 2, 3, 4, 5, 6, 7, 8, 9, 9, //
    20, 10, 12, 13, 14, 15, 16, 17, 18, 19, //
    21, 23, 24, 25, 26, 27, 28, 29, 30, //
    32, 33, 34, 35, //
    36, 37, 38, 39, //
    40, 41, 42,
];

/// A skeleton's layout when it is one of the two player skeletons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Layout {
    P40,
    P43,
}

fn layout_of(parents: &[i32]) -> Option<Layout> {
    if parents == P40_PARENTS {
        Some(Layout::P40)
    } else if parents == P43_PARENTS {
        Some(Layout::P43)
    } else {
        None
    }
}

/// A skeleton's nodes' parents and bind places (model space: every rig on
/// the disc binds world-aligned), and its NodeIDList.
#[derive(Clone, Debug)]
struct Bones {
    parents: Vec<i32>,
    bind: Vec<Vec3>,
    ids: [i32; 10],
}

impl Bones {
    fn of(cs: &CSprite<Ee>) -> Bones {
        Bones {
            parents: cs.h.nodes.iter().map(|n| n.parent).collect(),
            bind: cs.h.nodes.iter().map(|n| Vec3::new(n.bind.trans.x.0, n.bind.trans.y.0, n.bind.trans.z.0)).collect(),
            ids: cs.node_ids,
        }
    }

    /// The same skeleton: the same parents and every bind within a millimetre.
    fn same(&self, o: &Bones) -> bool {
        self.parents == o.parents && self.bind.iter().zip(&o.bind).all(|(a, b)| a.distance(*b) < 1e-3)
    }
}

/// A style's cape cut out of its body: its batches alone, their vertices
/// gathered, skinned to the body's skeleton; with the body's skeleton and,
/// for fitting it to other bodies, the body's measures.
struct Source {
    model: esf::Model,
    bones: Bones,
    frame: Option<Frame>,
    /// How far each of the cape's vertices lies behind a man's back at its
    /// height (`Back`), the cape put on the human (`viewer::HUMAN`), of his
    /// height to the shoulders: what it keeps on a server's race's body
    /// (`to_the_back`).
    behind: Option<Vec<f32>>,
}

/// The triangles of `entries` out of `model`, every other batch and every
/// vertex they do not use let go.
fn cut(model: &esf::Model, entries: &[i32]) -> esf::Model {
    let mut out = esf::Model { skinned: model.skinned, ..Default::default() };
    let mut map: HashMap<u32, u32> = HashMap::new();
    for b in model.batches.iter().filter(|b| entries.contains(&b.material)) {
        let mut indices = Vec::with_capacity(b.indices.len());
        for &v in &b.indices {
            let k = *map.entry(v).or_insert_with(|| {
                let i = v as usize;
                out.pos.push(model.pos[i]);
                out.uv.push(model.uv.get(i).copied().unwrap_or_default());
                out.normal.push(model.normal.get(i).copied().unwrap_or([0.0, 1.0, 0.0]));
                out.color.push(model.color.get(i).copied().unwrap_or([1.0; 4]));
                out.bones.push(model.bones.get(i).copied().unwrap_or([255; 4]));
                out.weights.push(model.weights.get(i).copied().unwrap_or([0; 4]));
                out.pos.len() as u32 - 1
            });
            indices.push(k);
        }
        out.batches.push(esf::Batch { material: b.material, layers: b.layers.clone(), indices, lod: None });
    }
    out.parts = out.batches.len() as u32;
    out.triangles = out.batches.iter().map(|b| b.indices.len() as u32 / 3).sum();
    out
}

fn load_source(lib: &Library, s: &Style) -> Option<Source> {
    let r = lib.lookup(s.body as i32)?;
    let body = lib.build_model(r)?;
    let cs = load_csprite::<Ee>(lib, r, &mut AnimScene::default(), &mut AnimCache::new(), &mut Rand(1))?;
    let model = cut(&body, s.entries);
    if model.batches.is_empty() || !model.skinned {
        return None;
    }
    let bones = Bones::of(&cs);
    // measured without the cape, which hangs off its back
    let mut rest = body;
    rest.batches.retain(|b| !s.entries.contains(&b.material));
    let frame = Frame::of(&bones, &rest);
    let mut src = Source { model, bones, frame, behind: None };
    src.behind = behind_a_man(lib, &src);
    Some(src)
}

thread_local! {
    /// The styles' capes as cut, by style (`load_source`'s answer, kept).
    static SOURCES: std::cell::RefCell<HashMap<u8, Option<Rc<Source>>>> = Default::default();
    /// The capes fitted, by style, wearer and the art its skeleton is in.
    static FITTED: std::cell::RefCell<HashMap<(u8, u32, Era), Option<Rc<esf::Model>>>> = Default::default();
    /// The bodies' skin palettes in the poses a cape is fitted against
    /// (`palettes`), by wearer and art: one walk and run played a body.
    static POSED: std::cell::RefCell<HashMap<(u32, Era), Rc<Vec<Vec<glam::Mat4>>>>> = Default::default();
}

/// A style's cape as cut, in Frontiers' art (capes are the server's, not
/// the 2002 disc's), kept once its body (and the human it is measured on,
/// `Source::behind`) is in the library.
fn source(lib: &Library, s: &Style) -> Option<Rc<Source>> {
    if let Some(Some(src)) = SOURCES.with(|c| c.borrow().get(&s.id).cloned()) {
        return Some(src);
    }
    let got = lib.with_view(Era::Frontiers, || load_source(lib, s)).map(Rc::new);
    // a body not read yet (the pregame's library before CHAR.ESF's bodies
    // are in) is asked for again; one that is there and has no cape is not;
    // nor is one cut before the human came in
    if got.as_ref().is_some_and(|g| g.behind.is_none()) && lib.lookup(crate::viewer::HUMAN).is_none() {
        return got;
    }
    if got.is_some() || lib.lookup(s.body as i32).is_some() {
        SOURCES.with(|c| c.borrow_mut().insert(s.id, got.clone()));
    }
    got
}

/// The cape bodies a list of capes needs (the pregame reads them out of
/// CHAR.ESF, `res::Res::want_bodies`), and the human a cape is measured on
/// for a server's race's body (`Source::behind`).
pub fn bodies<'a>(capes: impl IntoIterator<Item = &'a Cape>) -> Vec<u32> {
    let mut out: Vec<u32> = capes.into_iter().filter_map(|c| style(c.style)).map(|s| s.body).collect();
    if !out.is_empty() {
        out.push(crate::viewer::HUMAN as u32);
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether the body `wearer` can wear a cape: not one with wings (`NO_CAPE`).
pub fn wears(wearer: u32) -> bool {
    !NO_CAPE.contains(&wearer)
}

/// The cape `cape` on the body `wearer` (CHAR.ESF's, or the pregame's), whose
/// sprite is `cs`, in `cape`'s colour: in the wearer's bind pose and naming
/// its nodes, so the body's skin palette draws it. None for style 0 or one
/// this client has no art for, a body that wears none or does not stand on
/// two legs, or a library without the style's body. Kept per style, wearer
/// and art (a body's mesh is built here, for its measures, only when a cape
/// is first fitted to it, and its walk and run played once a body).
pub fn model(lib: &Library, cape: Cape, wearer: u32, cs: &CSprite<Ee>) -> Option<esf::Model> {
    let s = style(cape.style)?;
    if !wears(wearer) {
        return None;
    }
    let era = lib.view_for(wearer as i32);
    let key = (s.id, wearer, era);
    let fitted = match FITTED.with(|c| c.borrow().get(&key).cloned()) {
        Some(f) => f,
        None => {
            let src = source(lib, s)?;
            let body = lib.with_view(era, || lib.lookup(wearer as i32).and_then(|r| lib.build_model(r)))?;
            let poses = match POSED.with(|c| c.borrow().get(&(wearer, era)).cloned()) {
                Some(p) => p,
                None => {
                    let p = Rc::new(lib.with_view(era, || palettes(lib, wearer)));
                    POSED.with(|c| c.borrow_mut().insert((wearer, era), p.clone()));
                    p
                }
            };
            let bones = worn_bones(wearer, cs);
            let f = fit(&src, &bones, &body, &poses, CROUCHED.contains(&wearer), wearer).map(|mut m| {
                tail_skin(&mut m, &bones);
                Rc::new(m)
            });
            // fitted before the human came in (`source`): fitted again then
            if src.behind.is_some() || lib.lookup(crate::viewer::HUMAN).is_some() {
                FITTED.with(|c| c.borrow_mut().insert(key, f.clone()));
            }
            f
        }
    }?;
    let mut m = (*fitted).clone();
    tint(&mut m, cape.color);
    Some(m)
}

/// The wearer's skeleton as a cape is fitted to it: a body whose item nodes are
/// no hands but which holds a player's items in its hands (`racebody::hand_items`:
/// the Jal'Raeth's, whose own item nodes hang off the root at the knee, so no arm
/// was found and no cape was fitted; the owner, 2026-11-11: "i dont see jal raethe
/// capes") names its hands by the nodes made under them.
fn worn_bones(wearer: u32, cs: &CSprite<Ee>) -> Bones {
    let mut b = Bones::of(cs);
    if let Some(h) = crate::racebody::hand_items(wearer, cs) {
        b.ids[0] = h[0];
        b.ids[1] = h[1];
    }
    b
}

/// A cape on a tail (a body whose NodeIDList names one node for both feet: the
/// merfolk's) skinned down it: each vertex below the root, to the node of the
/// tail whose span (its bind height to the next one's down) holds it, wholly, so
/// the cape sways with the tail in the tread and the swim. Above the root, and
/// on any body with two feet, as fitted.
fn tail_skin(m: &mut esf::Model, b: &Bones) {
    if b.ids[5] != b.ids[6] {
        return;
    }
    let n = b.parents.len();
    let Some(foot) = usize::try_from(b.ids[5]).ok().filter(|&f| f < n) else { return };
    let mut chain = vec![foot];
    while let Some(p) = usize::try_from(b.parents[*chain.last().unwrap()]).ok().filter(|&p| p < n) {
        chain.push(p);
    }
    chain.reverse(); // the root, then the tail down to its end
    if chain.len() < 3 {
        return;
    }
    let root_y = b.bind[chain[0]].y;
    for (v, p) in m.pos.iter().enumerate() {
        if p[1] >= root_y {
            continue;
        }
        // the deepest node of the tail at or above the vertex
        let k = chain[1..].iter().rev().find(|&&i| b.bind[i].y >= p[1]).copied().unwrap_or(chain[1]);
        if let (Some(bs), Some(ws)) = (m.bones.get_mut(v), m.weights.get_mut(v)) {
            *bs = [k as u8, 255, 255, 255];
            *ws = [127, 0, 0, 0]; // a weight whole, as the meshes sum theirs (127)
        }
    }
}

/// The cape coloured: every layer's colour times `color` (0xRRGGBBAA; its
/// alpha left out, so a cape is never made see-through), as a dye colours a
/// slot's layer. 0 leaves it as its art is.
fn tint(m: &mut esf::Model, color: u32) {
    if color == 0 {
        return;
    }
    let c = [(color >> 24) as u8, (color >> 16) as u8, (color >> 8) as u8];
    for b in &mut m.batches {
        for l in &mut b.layers {
            for k in 0..3 {
                l.color[k] = ((l.color[k] as u32 * c[k] as u32 + 127) / 255) as u8;
            }
        }
    }
}

/// `src` on the skeleton `to` (the wearer's, whose mesh is `body`): as it
/// is on the skeleton it was made on; on another, each of its bones on the
/// wearer's of the same role (`transfer`), the other player skeleton's by the
/// role tables, any other's by its parts (`Frame::roles`), and on a body
/// broader than the cape's own a little wider and further back (`spread`);
/// then settled on the body, posed as `poses` (skin palettes: `palettes`), so
/// no part of it shows through (`settle`). `EQOA_CAPE_DEBUG=1` says which way
/// and by what measures; `EQOA_CAPE_PLAIN=1` leaves it unsettled, to compare.
fn fit(src: &Source, to: &Bones, body: &esf::Model, poses: &[Vec<glam::Mat4>], crouched: bool, wearer: u32) -> Option<esf::Model> {
    let debug = std::env::var_os("EQOA_CAPE_DEBUG").is_some();
    let into = Frame::of(to, body);
    // a body that stands crouched (`CROUCHED`): sized as it stands, not as it
    // is bound, and across by its shoulders, not by what it wears over them
    // (`shouldered`); settled on the body as it is
    let stand = into.as_ref().filter(|_| crouched).and_then(|f| standing(f, to, poses)).unwrap_or(Vec3::ONE);
    let sized = into.as_ref().filter(|_| crouched).map(|f| shouldered(f, to));
    if debug && crouched {
        eprintln!("cape: crouched, sized as it stands: {stand:?}, across by its shoulders: {:?}", sized.as_ref().map(|f| f.half_width));
    }
    let mut m = placed(src, to, sized.as_ref().or(into.as_ref()), stand, debug)?;
    // a server's race's body (not a player skeleton, whose capes go on by the
    // role tables as they were made): its hem out of the ground, and down its
    // back as on a man's
    if let Some(f) = into.as_ref().filter(|_| layout_of(&to.parents).is_none() && !src.bones.same(to)) {
        off_the_ground(&mut m, to, f, body, poses, debug);
        to_the_back(&mut m, src, to, f, body, debug);
    }
    if let Some(f) = into.as_ref().filter(|_| PLAYER_BODIES.contains(&wearer)) {
        rest_on_shoulders(&mut m, body, f, debug);
    }
    if let Some(f) = into.as_ref().filter(|_| std::env::var_os("EQOA_CAPE_PLAIN").is_none()) {
        settle(&mut m, to, f, body, poses, debug);
    }
    Some(m)
}

/// A body's back by height, from its hips (the root's height) up past its
/// shoulders by `NECK` (to the neck a collar stands round), at `BACK_STEPS`
/// heights: at each the hindmost the body's
/// surface reaches there within half its half width of the middle (its
/// triangles of the nearest level of detail cut level, so a low body's back
/// between two rows of its vertices is found too), not counting its head,
/// its arms from the shoulders and its legs from the thighs (a man's back is
/// skinned to his robe's back flaps as much as to his spine; a tail, the
/// ratman's, only sets the back further back); a height the cut misses taken
/// between its neighbours.
struct Back {
    lo: f32,
    hi: f32,
    z: Vec<f32>,
}

const BACK_STEPS: usize = 10;

/// How far over the shoulders a body's back is measured (`Back`), of its
/// height to them: a man's tallest collar (Dread's) stands 0.22 over them.
/// Over a man's shoulders his back rises straight up his neck; over the
/// ratman's it runs on forward, up its hump to its neck.
const NECK: f32 = 0.25;

impl Back {
    fn of(f: &Frame, b: &Bones, body: &esf::Model) -> Option<Back> {
        let (lo, hi) = (b.bind[f.root].y, f.shoulder_y + NECK * (f.shoulder_y - f.ground));
        if hi - lo < 1e-3 {
            return None;
        }
        let skip = loose(f, b, true, 3);
        let tris: Vec<[Vec3; 3]> = body
            .batches
            .iter()
            .filter(|bt| bt.lod.unwrap_or(0) == 0)
            .flat_map(|bt| bt.indices.chunks_exact(3))
            .filter(|t| t.iter().all(|&v| !skip.get(heaviest(body, v as usize)).copied().unwrap_or(true)))
            .filter_map(|t| Some([0, 1, 2].map(|k| body.pos.get(t[k] as usize).map(|p| Vec3::from(*p))).map(|p| p.unwrap_or(Vec3::NAN))).filter(|t| t.iter().all(|p| p.is_finite())))
            .collect();
        let half = 0.5 * f.half_width;
        let got: Vec<Option<f32>> = (0..BACK_STEPS)
            .map(|i| {
                let y = lo + (hi - lo) * (i as f32 + 0.5) / BACK_STEPS as f32;
                let mut best: Option<f32> = None;
                for t in &tris {
                    // where the triangle's edges cross the level
                    let cuts: Vec<Vec3> = [(0, 1), (1, 2), (2, 0)]
                        .iter()
                        .filter_map(|&(a, c)| {
                            let (p, q) = (t[a], t[c]);
                            ((p.y - y) * (q.y - y) <= 0.0 && (p.y - q.y).abs() > 1e-6).then(|| p + (q - p) * ((y - p.y) / (q.y - p.y)))
                        })
                        .collect();
                    let [p, q] = match cuts.as_slice() {
                        [p, q, ..] => [*p, *q],
                        _ => continue,
                    };
                    // that segment within the middle
                    let (mut s0, mut s1) = (0.0f32, 1.0f32);
                    let dx = q.x - p.x;
                    if dx.abs() < 1e-6 {
                        if (p.x - f.mid_x).abs() > half {
                            continue;
                        }
                    } else {
                        let (u, w) = (((f.mid_x - half) - p.x) / dx, ((f.mid_x + half) - p.x) / dx);
                        s0 = s0.max(u.min(w));
                        s1 = s1.min(u.max(w));
                        if s0 > s1 {
                            continue;
                        }
                    }
                    let z = (p.z + (q.z - p.z) * s0).min(p.z + (q.z - p.z) * s1);
                    best = Some(best.map_or(z, |b| b.min(z)));
                }
                best
            })
            .collect();
        let known: Vec<usize> = (0..BACK_STEPS).filter(|&i| got[i].is_some()).collect();
        if known.len() < 2 {
            return None;
        }
        let z = (0..BACK_STEPS)
            .map(|i| {
                got[i].unwrap_or_else(|| {
                    let a = known.iter().rev().find(|&&k| k < i).copied();
                    let c = known.iter().find(|&&k| k > i).copied();
                    match (a, c) {
                        (Some(a), Some(c)) => got[a].unwrap() + (got[c].unwrap() - got[a].unwrap()) * (i - a) as f32 / (c - a) as f32,
                        (Some(a), None) => got[a].unwrap(),
                        (None, Some(c)) => got[c].unwrap(),
                        (None, None) => unreachable!(),
                    }
                })
            })
            .collect();
        Some(Back { lo, hi, z })
    }

    /// The back's depth at the height `y` (the hips' below them, the
    /// highest measured above it).
    fn at(&self, y: f32) -> f32 {
        let x = ((y - self.lo) / (self.hi - self.lo) * BACK_STEPS as f32 - 0.5).clamp(0.0, (BACK_STEPS - 1) as f32);
        let i = (x as usize).min(BACK_STEPS - 2);
        self.z[i] + (self.z[i + 1] - self.z[i]) * (x - i as f32)
    }
}

/// `src` put on the human (`viewer::HUMAN`, a player's body, where every
/// style is drawn as it was made to hang) as `placed` puts it: how far each
/// of its vertices lies behind his back at its height, of his height to the
/// shoulders (`Source::behind`). None without the human in the library.
fn behind_a_man(lib: &Library, src: &Source) -> Option<Vec<f32>> {
    let r = lib.lookup(crate::viewer::HUMAN)?;
    let body = lib.build_model(r)?;
    let cs = load_csprite::<Ee>(lib, r, &mut AnimScene::default(), &mut AnimCache::new(), &mut Rand(1))?;
    let bones = Bones::of(&cs);
    let f = Frame::of(&bones, &body)?;
    let back = Back::of(&f, &bones, &body)?;
    let on = placed(src, &bones, Some(&f), Vec3::ONE, false)?;
    let h = (f.shoulder_y - f.ground).max(1e-3);
    Some(on.pos.iter().map(|p| (back.at(p[1]) - p[2]) / h).collect())
}

/// A cape on a server's race's body no further behind its back, height for
/// height, than on a man's (`Source::behind`): the capes' skeletons' backs
/// stand straight, and a cape carried bone for bone onto a body whose back
/// leans forward up to its shoulders (the ratman's hunch: the owner,
/// 2026-12-07, of a ratman in Dread's cape, "capes are still messed up, please
/// fix this version so they fit normally") stood off them by a sixth of the
/// body's height, a board behind the back. Each place over the hips that
/// lies further behind the back at its height (`Back`, up the neck) than it
/// does behind a man's, of the bodies' heights to
/// the shoulders, by more than the least a settled cape sits off a body, is
/// brought forward to that; what lies nearer, or on a man
/// lies in front of his back (a collar's front), and what hangs below the
/// hips, stays. Never back: then settled as ever (`settle`), which moves it
/// out wherever the body would come through.
fn to_the_back(m: &mut esf::Model, src: &Source, to: &Bones, f: &Frame, body: &esf::Model, debug: bool) {
    let Some(behind) = src.behind.as_ref().filter(|b| b.len() == m.pos.len()) else { return };
    let Some(back) = Back::of(f, to, body) else { return };
    let h = (f.shoulder_y - f.ground).max(1e-3);
    let hips = to.bind[f.root].y;
    let mut most = 0.0f32;
    for (p, &man) in m.pos.iter_mut().zip(behind) {
        if p[1] < hips || man < 0.0 {
            continue;
        }
        // within the least a settled cape sits off the body (`SWAY`'s first)
        // of where it lies on a man, it is as near
        let over = (back.at(p[1]) - p[2]) - (man + SWAY.0) * h;
        if over > 0.0 {
            p[2] += over;
            most = most.max(over);
        }
    }
    if debug {
        eprintln!("cape: brought in to the back by up to {:.3} of the body's height", most / h);
    }
}

/// The lowest point of `m` (skinned to a body's nodes) posed by the palette
/// `pal`; None for a mesh with no skinned vertex.
fn posed_lowest(m: &esf::Model, pal: &[glam::Mat4]) -> Option<f32> {
    (0..m.pos.len())
        .filter_map(|v| {
            let (b, w) = (m.bones.get(v)?, m.weights.get(v)?);
            let (mut q, mut sum) = (0.0, 0.0);
            for k in (0..4).filter(|&k| b[k] != 255 && w[k] > 0 && (b[k] as usize) < pal.len()) {
                q += pal[b[k] as usize].transform_point3(Vec3::from(m.pos[v])).y * w[k] as f32;
                sum += w[k] as f32;
            }
            (sum > 0.0).then(|| q / sum)
        })
        .reduce(f32::min)
}

/// A cape on a server's race's body out of the ground as the body stands
/// (`palettes`' first pose): sized by the height to the shoulders, on a body
/// whose hips sit low for it (the ratman's, the kobold's, the aviaks') what
/// hangs from them went into the ground, a sixth of the body's height on the
/// ratman. What hangs below the hips is drawn up toward them by the share
/// that brings the hem to the ground under the feet; a hem over the ground
/// (a goblin's, sized as it stands) is left as it is.
fn off_the_ground(m: &mut esf::Model, to: &Bones, f: &Frame, body: &esf::Model, poses: &[Vec<glam::Mat4>], debug: bool) {
    let Some(pal) = poses.first() else { return };
    let (Some(hem), Some(ground)) = (posed_lowest(m, pal), posed_lowest(body, pal)) else { return };
    let short = ground - hem;
    let hips = to.bind[f.root].y;
    let low = m.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    if short <= 0.0 || hips - low <= short {
        return;
    }
    let k = (hips - low - short) / (hips - low);
    for p in &mut m.pos {
        if p[1] < hips {
            p[1] = hips - (hips - p[1]) * k;
        }
    }
    if debug {
        eprintln!("cape: the hem {short:.3} into the ground, below the hips drawn up to {k:.2}");
    }
}

/// The ten player races' bodies, man and woman (the wire's model ids):
/// `rest_on_shoulders`.
pub const PLAYER_BODIES: &[u32] = &[
    0x70D8_98C6, 0x0D53_7335, 0xD8D5_6FF8, 0xE189_19F7, 0x7ED8_9DAA, 0x8C9B_4B39, 0xA99C_6B15, 0x4C40_84FC, 0xAA5B_0447, 0x350B_FDBE,
    0x4C6F_A532, 0x4DE3_2701, 0x61CA_3EDF, 0xC44A_D516, 0xA3DB_3FE2, 0x8A27_A731, 0x320C_0B47, 0x4F1A_3CBE, 0x8480_7490, 0xACC0_0B4F,
];

/// How far over a player's shoulders a cape's top may rest (of the body's
/// height to the shoulders, the cloth's own thickness), and how far it is
/// moved down at the most (`rest_on_shoulders`).
const REST: (f32, f32) = (0.02, 0.1);

/// A cape on a player race's body rests on its shoulders (Heirloom petition
/// 2985, a human druid: "Capes rest a bit high above Human shoulders
/// currently. Likely need tweaks for other races as well"): the capes come
/// off the bodies they were made for (the silver knight's and the Dawn
/// Maiden's on the forty-node skeleton, Dread's on the forty-three), whose
/// armoured shoulders stand higher than a bare player's, and on a skeleton
/// that is its own a cape went on as it was. Over each shoulder, between
/// the neck and the arm's top (`SHOULDER_BAND` of the half width out from
/// the middle), the cape's top is measured against the body's own top
/// there, and the whole cape is moved down by what lies over `REST.0`, at
/// most `REST.1`; then settled as ever (`settle`), which lifts it only where
/// the body would come through. Never up.
fn rest_on_shoulders(m: &mut esf::Model, body: &esf::Model, f: &Frame, debug: bool) {
    let h = (f.shoulder_y - f.ground).max(1e-3);
    let band = |p: &[f32; 3]| {
        let off = (p[0] - f.mid_x).abs() / f.half_width.max(1e-3);
        (SHOULDER_BAND.0..=SHOULDER_BAND.1).contains(&off) && (p[1] - f.shoulder_y).abs() <= 0.25 * h
    };
    let top = |pos: &[[f32; 3]]| pos.iter().filter(|p| band(p)).map(|p| p[1]).reduce(f32::max);
    let (Some(cape), Some(own)) = (top(&m.pos), top(&body.pos)) else { return };
    let down = ((cape - own) - REST.0 * h).clamp(0.0, REST.1 * h);
    if debug {
        eprintln!("cape: its top over the shoulders {:+.3} of the body's height over the body's, moved down {:.3}", (cape - own) / h, down / h);
    }
    if down > 0.0 {
        for p in &mut m.pos {
            p[1] -= down;
        }
    }
}

/// Where a shoulder is measured (`rest_on_shoulders`): out from the body's
/// middle, of its half width (past the neck, short of the arm's end).
const SHOULDER_BAND: (f32, f32) = (0.6, 0.9);

/// The poses a cape is fitted against (`settle`): standing (`SetLocomotion`
/// 0, the pose a character rests in), and the walk and the run (`SetAction` 1
/// and 3) a frame every 80 milliseconds through their first second, as
/// (action, milliseconds in).
const POSES: &[(Option<i32>, &[i64])] = &[
    (None, &[1500]),
    (Some(1), &[80, 160, 240, 320, 400, 480, 560, 640, 720, 800, 880, 960, 1040]),
    (Some(3), &[80, 160, 240, 320, 400, 480, 560, 640, 720, 800, 880, 960, 1040]),
];
/// How many of `palettes`' first are poses a character rests in.
const AT_REST: usize = 1;

/// The body `wearer`'s skin palettes (a matrix a node, bind pose to posed)
/// in `POSES`, played on its own animations; none when its sprite does not
/// load.
fn palettes(lib: &Library, wearer: u32) -> Vec<Vec<glam::Mat4>> {
    let mut out = Vec::new();
    for &(action, times) in POSES {
        let Some(r) = lib.lookup(wearer as i32) else { return out };
        let (mut anims, mut rand) = (AnimScene::<Ee>::default(), Rand(1));
        let Some(mut cs) = load_csprite::<Ee>(lib, r, &mut anims, &mut AnimCache::new(), &mut rand) else { return out };
        let mut t = 0;
        for &ms in times {
            while t <= ms {
                anims.time = t;
                match action {
                    Some(a) if t == 0 => {
                        cs.set_action(a, &anims, &mut rand);
                    }
                    Some(_) => {}
                    None => cs.set_locomotion(0, &anims, &mut rand),
                }
                cs.h.process(0, &anims);
                t += 16;
            }
            cs.h.set_blend_matrices();
            out.push(cs.h.blend.iter().map(|b| glam::Mat4::from_cols_array_2d(&b.to_cols())).collect());
        }
    }
    out
}

/// How much lower a body stands than it is bound, as a cape's size goes
/// (`CROUCHED`): its shoulders' height over the ground in the pose it rests in
/// (`palettes`' first) over their height in the bind pose, as a scale on the
/// cape's height alone (its width is the torso's, which a crouch does not
/// narrow: a cape narrowed with it let a goblin's back and knees through); None
/// when the body has no rest pose. A goblin's 0.70.
fn standing(f: &Frame, to: &Bones, poses: &[Vec<glam::Mat4>]) -> Option<Vec3> {
    let rest = poses.first()?;
    let upper = |s: usize| f.arms[s][f.arms[s].len() - 3];
    let at = |i: usize| rest.get(i).map_or(to.bind[i], |m| m.transform_point3(to.bind[i]));
    let posed = (at(upper(0)).y + at(upper(1)).y) * 0.5;
    let k = ((posed - f.ground) / (f.shoulder_y - f.ground).max(1e-3)).clamp(0.5, 1.0);
    Some(Vec3::new(1.0, k, 1.0))
}

/// A crouched body's frame as its cape is sized by (`CROUCHED`): its torso no
/// wider than its shoulders' joints (its upper arms' binds), so what it wears
/// over its shoulders, skinned to its chest and so taken in by the torso's
/// measure, neither widens nor deepens the cape (`spread` sizes both by the
/// torso's width). The goblin chieftain's spiked shoulder harness measured its
/// torso 0.25 across each way, past its shoulders' 0.14 (the bare goblin's
/// torso 0.10): its cape went on two and a half times as wide and as deep as
/// a goblin's at a goblin's height, broad and short, and stood out from its
/// back like a board (the owner, 2026-11-10: "mad the goblin's model has cape
/// issues, it isnt sitting well"). The goblin mystic's spiked pads (0.16) a
/// little; every other goblin's torso lies within its shoulders, its cape as it
/// was. Only the size: the cape is settled on the body as it is (`settle`).
fn shouldered(f: &Frame, to: &Bones) -> Frame {
    let upper = |s: usize| f.arms[s][f.arms[s].len() - 3];
    let joints = (0..2).map(|s| (to.bind[upper(s)].x - f.mid_x).abs()).sum::<f32>() * 0.5;
    Frame { half_width: f.half_width.min(joints), ..f.clone() }
}

/// `src` on the skeleton `to` (frame `into`), before it is settled on the
/// body (`fit`); `stand` the share of its size the body stands at (`standing`).
fn placed(src: &Source, to: &Bones, into: Option<&Frame>, stand: Vec3, debug: bool) -> Option<esf::Model> {
    if src.bones.same(to) {
        if debug {
            eprintln!("cape: on its own skeleton");
        }
        return Some(src.model.clone());
    }
    let from = src.frame.as_ref();
    let n = src.bones.parents.len();
    let tables: Option<Vec<usize>> = match (layout_of(&src.bones.parents), layout_of(&to.parents)) {
        (Some(Layout::P40), Some(Layout::P43)) => Some(ON_43.iter().map(|&j| j as usize).collect()),
        (Some(Layout::P43), Some(Layout::P40)) => Some(ON_40.iter().map(|&j| j as usize).collect()),
        // the same skeleton with a bind that differs somewhere (a head's top
        // a little higher): each bone on its own
        (Some(a), Some(b)) if a == b => Some((0..n).collect()),
        _ => None,
    };
    let (map, anchor, scale, dz) = match tables {
        Some(map) => {
            // a player skeleton: every bone has its counterpart
            let anchor: Vec<usize> = (0..n).collect();
            let (scale, dz) = match (from, into) {
                (Some(f), Some(i)) => spread(f, i, &src.bones, to, &map, true),
                _ => (Vec3::ONE, 0.0),
            };
            (map, anchor, scale, dz)
        }
        None => {
            let (f, i) = (from?, into?);
            let (map, anchor) = Frame::roles(f, &src.bones, i, to);
            let (scale, dz) = spread(f, i, &src.bones, to, &map, false);
            (map, anchor, scale * stand, dz)
        }
    };
    if debug {
        eprintln!("cape: onto {} nodes, scale {scale:?}, back {dz:+.3}; from {from:?}\n  into {into:?}", to.parents.len());
    }
    let mut m = transfer(src, to, &map, &anchor, scale, dz);
    // the cape's shoulder line on the body's shoulders: on a tail body (the
    // merfolk's) their chest node is nearer under them than a human's (0.07
    // against 0.14), so what the chest carries sat 0.08 high and the collar rose
    // round the head; on any other body only ever down, where its chest node is
    // as near (the kappa's, 0.04 under) or over them (the aviak's, 0.02 over: its
    // cape sat 0.18 high, its collar to the top of its head; the owner,
    // 2026-11-14: "capes on aviaks sit a bit too high above the shoulders,
    // almost right")
    if let (Some(f), Some(i)) = (from, into) {
        let dy = i.shoulder_y - (to.bind[i.chest].y + (f.shoulder_y - src.bones.bind[f.chest].y) * scale.y);
        if i.tail || dy < 0.0 {
            for p in &mut m.pos {
                p[1] += dy;
            }
        }
        if debug {
            eprintln!("cape: the shoulder line {:+.3} off the body's{}", -dy, if i.tail || dy < 0.0 { ", moved onto them" } else { "" });
        }
    }
    Some(m)
}

/// How near the body a cape's place moves wholly as the body under it does
/// (`follow`), and how far off it still does in part, of the body's height to
/// the shoulders.
const FOLLOW: (f32, f32) = (0.15, 0.35);
/// How far off the body a cape sits at the least where the body would come
/// near it (`sway`), how far outside the cape a part of the body may lie and
/// still push it out (further, a tail or a hand swung back, which no cape
/// covers), and the most it is pushed, of the same height.
const SWAY: (f32, f32, f32) = (0.02, 0.12, 0.08);
/// How steep a face's way out is (its height's share) for the face to lie
/// flat over the body (`settle`).
const FLAT: f32 = 0.6;
/// The shares of `SWAY`'s most a cape's top is pushed for the body moving
/// (`settle`): where it lies flat over the shoulders (a mantle), and any
/// other of it over them (a collar's sides, a mantle's rim).
const TOP: (f32, f32) = (0.2, 0.5);

/// A cape fitted to the body `body` (skeleton `to`, frame `f`) put where the
/// body does not come through it: where it lies close over the back, the
/// neck and the shoulders skinned as the body under it is, and below the
/// hips swinging as a robe's tail does (`follow`), so the two move as one;
/// then moved out from the body as far as the body, posed as `poses`, still
/// comes through it (`sway`): as far as a broad back's shoulders or an arm
/// swung back reach, and only there. Neither looks at the head nor at the
/// arms from the elbows down, which swing free of a cape.
fn settle(m: &mut esf::Model, to: &Bones, f: &Frame, body: &esf::Model, poses: &[Vec<glam::Mat4>], debug: bool) {
    let tall = f.shoulder_y - f.ground;
    let weld = Weld::of(m);
    let b = |i: usize| to.bind[i];
    let axis = [Vec3::new(b(f.root).x, f.ground, b(f.root).z), b(f.root), b(f.chest), b(f.head)];
    let dir: Vec<Vec3> = weld.members.iter().map(|vs| outward(&axis, f.half_width, Vec3::from(m.pos[vs[0]]))).collect();
    let under = surface(body, &loose(f, to, true, 3));
    // the art's own hold on the arms and legs is kept: a place it hangs on
    // an arm rides it, and the legs carry the hem as they swing
    let kept = below(to, &f.arms.iter().map(|a| a[a.len() - 3]).chain(f.legs.iter().filter_map(|l| l.first().copied())).collect::<Vec<_>>());
    // a robe's tail: the nodes off the spine that are no limb's nor the head's
    // (the two back flaps every player skeleton has)
    let mut limbs: Vec<usize> = vec![f.head];
    limbs.extend(f.arms.iter().map(|a| a[0]).chain(f.legs.iter().filter_map(|l| l.first().copied())));
    let off = below(to, &limbs);
    let mut spine = vec![false; to.parents.len()];
    let mut k = f.head;
    while let Some(p) = usize::try_from(to.parents[k]).ok().filter(|&p| p < spine.len()) {
        spine[p] = true;
        k = p;
    }
    let tail: Vec<bool> = (0..spine.len()).map(|i| !off[i] && !spine[i]).collect();
    let followed = follow(m, &weld, &dir, &under, &kept, &tail, b(f.root).y, SWAY.1 * tall, FOLLOW.0 * tall, FOLLOW.1 * tall);

    let skip = free(f, to);
    // the body's vertices it is fitted against, and their edges
    let mut index = vec![usize::MAX; body.pos.len()];
    let mut pts: Vec<(Vec3, [u8; 4], [u8; 4])> = Vec::new();
    for v in used(body).filter(|&v| !skip.get(heaviest(body, v)).copied().unwrap_or(true)) {
        index[v] = pts.len();
        pts.push((Vec3::from(body.pos[v]), body.bones[v], body.weights[v]));
    }
    let edges = edges_of(body, &index);
    let nodes = [f.root, f.chest, f.head].map(|i| (i, to.bind[i]));
    // the push's way out: a place whose face lies flat (a mantle, a collar
    // over the shoulders) up along it, so it lifts off the shoulders rather
    // than standing out wider and further forward; any other straight out
    // from the body, as the follow looked
    // a face lying flat over the shoulders (above them): a mantle's, a collar's
    let faces = weld.faces(m, &axis, f.half_width);
    let flat: Vec<bool> = faces.iter().zip(&weld.members).map(|(n, vs)| n.y.abs() > FLAT && m.pos[vs[0]][1] > f.shoulder_y).collect();
    let away: Vec<Vec3> = faces.iter().zip(&dir).zip(&flat).map(|((&n, &o), &l)| if l { n } else { o }).collect();
    // a mantle lying flat over the shoulders stays where it rests: moving,
    // the body lifts it no more than `TOP`'s first share of what it pushes
    // the rest (an arm swung up under it lifts it a little, no more; and at
    // rest on them, near as the art lies on its own: half the gap); a
    // collar's sides and a mantle's rim go out no more than its second, so
    // an arm swung back moves them some, and the neck opening stays small
    let top = &flat;
    let over: Vec<bool> = weld.members.iter().map(|vs| m.pos[vs[0]][1] > f.shoulder_y - 0.05 * tall).collect();
    let caps: Vec<(f32, f32)> = top.iter().zip(&over).map(|(&t, &o)| (if t { TOP.0 } else if o { TOP.1 } else { 1.0 } * SWAY.2 * tall, SWAY.2 * tall)).collect();
    let gaps: Vec<f32> = top.iter().map(|&t| if t { 0.5 } else { 1.0 } * SWAY.0 * tall).collect();
    // a mantle's flat top up off the shoulders, or out from the body as the
    // rest: up, unless out leaves clearly less of the body through it over
    // the poses and no more in the worst of them (a creature's back under a
    // flat top is cleared out, not up), measured by the body's edges (a
    // creature's long ones cross a cape with neither end under it)
    let hips = b(f.root).y - f.ground;
    let tried: Vec<(esf::Model, f32, (f32, f32))> = [&away, &dir]
        .into_iter()
        .map(|way| {
            let mut c = m.clone();
            let moved = sway(&mut c, &weld, way, &pts, nodes, hips, poses, &gaps, SWAY.1 * tall, &caps);
            let left = through(&c, &weld, &pts, &edges, nodes, hips, poses);
            (c, moved, left)
        })
        .collect();
    let ((up, up_most), (out, out_most)) = (tried[0].2, tried[1].2);
    let pick = usize::from(up > out + 0.01 * tall && out_most <= up_most + 0.01 * tall);
    let moved = tried[pick].1;
    *m = tried[pick].0.clone();
    if debug {
        eprintln!("cape: {followed} of {} places skinned as the body under them; moved out by up to {moved:.3} over {} poses", weld.members.len(), poses.len());
        eprintln!("cape: the body through it by {up:.3} (at most {up_most:.3}) with flat tops up, {out:.3} ({out_most:.3}) out; {}", ["up", "out"][pick]);
    }
}

/// The vertices of the body's nearest level of detail.
fn used(body: &esf::Model) -> impl Iterator<Item = usize> + '_ {
    let mut on = vec![false; body.pos.len()];
    for bt in body.batches.iter().filter(|bt| bt.lod.unwrap_or(0) == 0) {
        for &v in &bt.indices {
            on[v as usize] = true;
        }
    }
    (0..body.pos.len()).filter(move |&v| on[v] && v < body.bones.len() && v < body.weights.len())
}

/// Which way a face at `c` looks out of the body: away from the nearest point
/// of the spine below the neck (`axis`' first three points: under the hips,
/// the hips, the chest). Not `outward`'s way: beside the neck its line runs
/// up to the head, so a collar's or a mantle's flat top would look along it,
/// neither up nor down, and could be turned to look down into the shoulders
/// it lies on.
fn facing(axis: &[Vec3; 4], c: Vec3) -> Vec3 {
    let mut best = (f32::MAX, Vec3::NEG_Z);
    for w in axis[..3].windows(2) {
        let (a, d) = (w[0], w[1] - w[0]);
        let t = ((c - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let r = c - (a + d * t);
        if r.length() < best.0 {
            best = (r.length(), r);
        }
    }
    best.1.try_normalize().unwrap_or(Vec3::NEG_Z)
}

/// The way out from the body at `c`: from the nearest point of the line
/// `axis` runs along (under the hips, the hips, the chest, the head), that
/// line widened to `half` either side as a torso is, so straight back behind
/// the back and round the sides beside it.
fn outward(axis: &[Vec3; 4], half: f32, c: Vec3) -> Vec3 {
    let mut best = (f32::MAX, Vec3::NEG_Z);
    for w in axis.windows(2) {
        let (a, d) = (w[0], w[1] - w[0]);
        let t = ((c - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
        let mut r = c - (a + d * t);
        r.x = r.x.signum() * (r.x.abs() - half).max(0.0);
        if r.length() < best.0 {
            best = (r.length(), r);
        }
    }
    best.1.try_normalize().unwrap_or(Vec3::NEG_Z)
}

/// The nodes a cape is not fitted against: the head's, and each arm's from
/// its `arm`th node above the hand (3 the shoulder, 2 the elbow) down; with
/// `legs`, each leg's from the thigh down too.
fn loose(f: &Frame, b: &Bones, legs: bool, arm: usize) -> Vec<bool> {
    let mut roots = vec![f.head];
    roots.extend(f.arms.iter().map(|a| a[a.len() - arm]));
    if legs {
        roots.extend(f.legs.iter().filter_map(|l| l.first().copied()));
    }
    below(b, &roots)
}

/// The nodes a cape may let through it: the head's and the neck's (which a
/// collar closes round), and each arm's from the elbow down (which swing
/// free of a cape).
fn free(f: &Frame, b: &Bones) -> Vec<bool> {
    let mut out = loose(f, b, false, 2);
    // the head's parent, when it is not the chest itself
    if let Some(neck) = usize::try_from(b.parents[f.head]).ok().filter(|&p| p < out.len() && !f.spine.contains(&p)) {
        out[neck] = true;
    }
    out
}

/// The nodes `roots` and every node below them.
fn below(b: &Bones, roots: &[usize]) -> Vec<bool> {
    let n = b.parents.len();
    let mut out = vec![false; n];
    let mut stack = roots.to_vec();
    while let Some(i) = stack.pop() {
        if i < n && !out[i] {
            out[i] = true;
            stack.extend((0..n).filter(|&c| b.parents[c] == i as i32));
        }
    }
    out
}

/// The node a body's vertex is skinned to most (255 for none).
fn heaviest(body: &esf::Model, v: usize) -> usize {
    let (b, w) = (body.bones.get(v).copied().unwrap_or([255; 4]), body.weights.get(v).copied().unwrap_or([0; 4]));
    (0..4).filter(|&k| b[k] != 255 && w[k] > 0).max_by_key(|&k| w[k]).map_or(255, |k| b[k] as usize)
}

/// A skin as a list of (node, share), the shares summing to one.
type Skin = Vec<(u8, f32)>;

fn skin_of(b: [u8; 4], w: [u8; 4]) -> Skin {
    let sum: f32 = (0..4).filter(|&k| b[k] != 255).map(|k| w[k] as f32).sum();
    (0..4).filter(|&k| b[k] != 255 && w[k] > 0 && sum > 0.0).map(|k| (b[k], w[k] as f32 / sum)).collect()
}

/// `a` and `b`, each counting as its share of `parts`.
fn mix(parts: &[(&Skin, f32)]) -> Skin {
    let mut out: Skin = Vec::new();
    for (s, a) in parts {
        for &(b, w) in s.iter() {
            match out.iter_mut().find(|x| x.0 == b) {
                Some(x) => x.1 += w * a,
                None => out.push((b, w * a)),
            }
        }
    }
    out
}

/// A skin as a vertex's four nodes and weights: its heaviest four, summing
/// to 127.
fn pack(mut s: Skin) -> ([u8; 4], [u8; 4]) {
    s.sort_by(|a, b| b.1.total_cmp(&a.1));
    s.truncate(4);
    let kept: f32 = s.iter().map(|x| x.1).sum();
    let (mut bones, mut weights) = ([255u8; 4], [0u8; 4]);
    for (k, &(b, w)) in s.iter().enumerate() {
        bones[k] = b;
        weights[k] = (w / kept.max(1e-9) * 127.0).round() as u8;
    }
    // the rounding's remainder on the heaviest, so they sum to 127
    let got: i32 = weights.iter().map(|&w| w as i32).sum();
    weights[0] = (weights[0] as i32 + 127 - got).clamp(0, 127) as u8;
    (bones, weights)
}

/// The body's triangles of its nearest level of detail that a cape lies on
/// (two of their corners skinned most to none of `skip`'s nodes), with
/// their corners' skins.
fn surface(body: &esf::Model, skip: &[bool]) -> Vec<([Vec3; 3], [Skin; 3])> {
    body.batches
        .iter()
        .filter(|bt| bt.lod.unwrap_or(0) == 0)
        .flat_map(|bt| bt.indices.chunks_exact(3))
        .filter(|t| t.iter().filter(|&&v| !skip.get(heaviest(body, v as usize)).copied().unwrap_or(true)).count() >= 2)
        .map(|t| {
            let v = [0, 1, 2].map(|k| t[k] as usize);
            let at = v.map(|i| Vec3::from(body.pos[i]));
            let skin = v.map(|i| skin_of(body.bones.get(i).copied().unwrap_or([255; 4]), body.weights.get(i).copied().unwrap_or([0; 4])));
            (at, skin)
        })
        .collect()
}

/// A cape's vertices by place: those at one place (a seam's, the two sides
/// of a cape drawn both ways) are one, so all of them move alike; and which
/// places a triangle joins.
struct Weld {
    /// Each place's vertices.
    members: Vec<Vec<usize>>,
    /// Each place's neighbours.
    next: Vec<Vec<usize>>,
    /// The triangles, by place (none whose corners share a place).
    tris: Vec<[usize; 3]>,
}

impl Weld {
    /// Each place's face: the mean of its triangles' (each turned away from
    /// the body, `facing`), the larger counting the more; straight out from
    /// the body where it has none.
    fn faces(&self, m: &esf::Model, axis: &[Vec3; 4], half: f32) -> Vec<Vec3> {
        let at: Vec<Vec3> = self.members.iter().map(|vs| Vec3::from(m.pos[vs[0]])).collect();
        let mut sum = vec![Vec3::ZERO; at.len()];
        for t in &self.tris {
            let c = t.map(|k| at[k]);
            let n = (c[1] - c[0]).cross(c[2] - c[0]);
            let n = if n.dot(facing(axis, (c[0] + c[1] + c[2]) / 3.0)) >= 0.0 { n } else { -n };
            for &k in t {
                sum[k] += n;
            }
        }
        sum.iter().zip(&at).map(|(n, &c)| n.try_normalize().unwrap_or_else(|| outward(axis, half, c))).collect()
    }

    fn of(m: &esf::Model) -> Weld {
        let mut at: HashMap<[i32; 3], usize> = HashMap::new();
        let mut members: Vec<Vec<usize>> = Vec::new();
        let of: Vec<usize> = m
            .pos
            .iter()
            .enumerate()
            .map(|(v, p)| {
                let key = p.map(|c| (c * 4096.0).round() as i32);
                let k = *at.entry(key).or_insert_with(|| {
                    members.push(Vec::new());
                    members.len() - 1
                });
                members[k].push(v);
                k
            })
            .collect();
        let mut next = vec![Vec::new(); members.len()];
        let mut tris = Vec::new();
        for t in m.batches.iter().flat_map(|b| b.indices.chunks_exact(3)) {
            let p = [0, 1, 2].map(|k| of[t[k] as usize]);
            if p[0] == p[1] || p[1] == p[2] || p[2] == p[0] {
                continue;
            }
            tris.push(p);
            for (x, y) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0]), (p[1], p[0]), (p[2], p[1]), (p[0], p[2])] {
                if !next[x].contains(&y) {
                    next[x].push(y);
                }
            }
        }
        Weld { members, next, tris }
    }
}

/// Each place of the cape `m` skinned as the body is right under it: where
/// the line it moves out along (`dir`) first meets the body's surface
/// (`under`), coming in from `reach` outside it, so the outermost skin there
/// (the back over the spine, the neck, the tops of the shoulders); wholly
/// where that is within `near` of it, in part out to `far`; its own share on
/// the nodes `kept` (the arms', the legs') kept as it was. Below the hips
/// (`hips`, a height) only its share on a robe's tail (`tail`'s nodes, the
/// back flaps) is shared among them as the body's under it is, so it swings
/// as the robe's hem does while the legs carry it as the art has them. A
/// place above the hips over none of the body (beside it) is blended toward
/// its neighbours' (twice over), so the cape does not tear where one gives
/// way to the other. How many places above the hips were over the body.
#[allow(clippy::too_many_arguments)]
fn follow(m: &mut esf::Model, weld: &Weld, dir: &[Vec3], under: &[([Vec3; 3], [Skin; 3])], kept: &[bool], tail: &[bool], hips: f32, reach: f32, near: f32, far: f32) -> usize {
    let own: Vec<Skin> = weld.members.iter().map(|vs| skin_of(m.bones[vs[0]], m.weights[vs[0]])).collect();
    let mut skins = own.clone();
    let mut over = vec![false; own.len()];
    for (k, vs) in weld.members.iter().enumerate() {
        let low = m.pos[vs[0]][1] < hips;
        let (o, d) = (Vec3::from(m.pos[vs[0]]) + dir[k] * reach, -dir[k]);
        // the nearest crossing of the line with a triangle (Moller-Trumbore)
        let mut hit: Option<(f32, usize, f32, f32)> = None;
        for (i, (c, _)) in under.iter().enumerate() {
            let (e1, e2) = (c[1] - c[0], c[2] - c[0]);
            let p = d.cross(e2);
            let det = e1.dot(p);
            if det.abs() < 1e-9 {
                continue;
            }
            let tv = o - c[0];
            let u = tv.dot(p) / det;
            let q = tv.cross(e1);
            let v = d.dot(q) / det;
            let t = e2.dot(q) / det;
            if u < 0.0 || v < 0.0 || u + v > 1.0 || t < 0.0 || t > reach + far {
                continue;
            }
            if hit.is_none_or(|h| t < h.0) {
                hit = Some((t, i, u, v));
            }
        }
        let Some((t, i, u, v)) = hit else { continue };
        let s = ((far - (t - reach).max(0.0)) / (far - near)).clamp(0.0, 1.0);
        let sk = &under[i].1;
        let at = mix(&[(&sk[0], 1.0 - u - v), (&sk[1], u), (&sk[2], v)]);
        if low {
            // the art's share on the tail, shared among its nodes as the
            // body's there is
            let on = |x: &(u8, f32)| tail.get(x.0 as usize).copied().unwrap_or(false);
            let (mine, theirs): (f32, f32) = (own[k].iter().filter(|x| on(x)).map(|x| x.1).sum(), at.iter().filter(|x| on(x)).map(|x| x.1).sum());
            if mine > 0.0 && theirs > 0.0 {
                let tailed: Skin = own[k].iter().filter(|x| !on(x)).copied().chain(at.iter().filter(|x| on(x)).map(|&(b, w)| (b, w / theirs * mine))).collect();
                skins[k] = mix(&[(&own[k], 1.0 - s), (&tailed, s)]);
            }
            continue;
        }
        skins[k] = keep(&own[k], &mix(&[(&own[k], 1.0 - s), (&at, s)]), kept);
        over[k] = true;
    }
    let followed = over.iter().filter(|&&o| o).count();
    // beside the body: toward the neighbours a ring at a time (below the
    // hips the art's own, as it hangs from the robe's tail and the legs)
    let mut done: Vec<bool> = over.iter().zip(&weld.members).map(|(&o, vs)| o || m.pos[vs[0]][1] < hips).collect();
    for share in [0.5, 0.25] {
        let was = skins.clone();
        let mut ring = Vec::new();
        for k in (0..own.len()).filter(|&k| !done[k]) {
            let by: Vec<usize> = weld.next[k].iter().copied().filter(|&j| done[j]).collect();
            if by.is_empty() {
                continue;
            }
            let parts: Vec<(&Skin, f32)> = by.iter().map(|&j| (&was[j], share / by.len() as f32)).chain(std::iter::once((&own[k], 1.0 - share))).collect();
            skins[k] = keep(&own[k], &mix(&parts), kept);
            ring.push(k);
        }
        for k in ring {
            done[k] = true;
        }
    }
    for (k, vs) in weld.members.iter().enumerate() {
        let (b, w) = pack(skins[k].clone());
        for &v in vs {
            m.bones[v] = b;
            m.weights[v] = w;
        }
    }
    followed
}

/// `new` with `own`'s share on the nodes `kept` put back: `own`'s on them,
/// and `new`'s on the rest scaled to fill what is left.
fn keep(own: &Skin, new: &Skin, kept: &[bool]) -> Skin {
    let on = |x: &(u8, f32)| kept.get(x.0 as usize).copied().unwrap_or(false);
    let held: f32 = own.iter().filter(|x| on(x)).map(|x| x.1).sum();
    let rest: f32 = new.iter().filter(|x| !on(x)).map(|x| x.1).sum();
    if held <= 0.0 || rest <= 0.0 {
        return if rest > 0.0 { new.iter().filter(|x| !on(x)).copied().collect() } else { own.clone() };
    }
    own.iter().filter(|x| on(x)).copied().chain(new.iter().filter(|x| !on(x)).map(|&(b, w)| (b, w / rest * (1.0 - held)))).collect()
}

/// Each place of the cape `m` moved out from the body its own way (`dir`) as
/// far as needed for it to lie at least its `gaps` outside every point of the body
/// (`pts`, with their skins) that comes under it in any of the poses `poses`
/// (skin palettes; the first `AT_REST` the poses the body rests in): each
/// point under a triangle of the posed cape (on the body's side of it, or
/// outside it by no more than `reach`) moves the triangle's corners out until
/// it is `gap` inside it. What the poses the body rests in ask and what those
/// it moves in ask are each spread so that every place moves at least half
/// as far as its neighbours (twice over), so the cape bends where it moves,
/// never creases; then a place moves the more of the two, each no further
/// than its `caps` (moving, resting). A posed triangle's face is turned away
/// from the posed spine below the neck (`nodes`: the root, the chest and the
/// head, with their binds; the root `hips` over the ground; `facing`). The
/// most any place moved.
#[allow(clippy::too_many_arguments)]
fn sway(m: &mut esf::Model, weld: &Weld, dir: &[Vec3], pts: &[(Vec3, [u8; 4], [u8; 4])], nodes: [(usize, Vec3); 3], hips: f32, poses: &[Vec<glam::Mat4>], gaps: &[f32], reach: f32, caps: &[(f32, f32)]) -> f32 {
    let at: Vec<Vec3> = weld.members.iter().map(|vs| Vec3::from(m.pos[vs[0]])).collect();
    let skin: Vec<([u8; 4], [u8; 4])> = weld.members.iter().map(|vs| (m.bones[vs[0]], m.weights[vs[0]])).collect();
    // what the poses the body moves in ask, and what those it rests in ask
    let (mut moving, mut resting) = (vec![0.0f32; at.len()], vec![0.0f32; at.len()]);
    for (i, pal) in poses.iter().enumerate() {
        let push = if i < AT_REST { &mut resting } else { &mut moving };
        let posed = |p: Vec3, b: [u8; 4], w: [u8; 4]| {
            let (mut q, mut sum) = (Vec3::ZERO, 0.0);
            for k in 0..4 {
                if b[k] != 255 && w[k] > 0 && (b[k] as usize) < pal.len() {
                    q += pal[b[k] as usize].transform_point3(p) * w[k] as f32;
                    sum += w[k] as f32;
                }
            }
            if sum > 0.0 { q / sum } else { p }
        };
        let node = |(i, bind): (usize, Vec3)| pal.get(i).map_or(bind, |x| x.transform_point3(bind));
        let [root, chest, head] = nodes.map(node);
        let axis = [root - Vec3::Y * hips, root, chest, head];
        let c: Vec<Vec3> = at.iter().zip(&skin).map(|(&p, &(b, w))| posed(p, b, w)).collect();
        // each place's way out, posed
        let d: Vec<Vec3> = at.iter().zip(&skin).zip(&c).zip(dir).map(|(((&p, &(b, w)), &q), &o)| ((posed(p + o * 0.01, b, w) - q) * 100.0).try_normalize().unwrap_or(o)).collect();
        // by height, so a triangle looks only at the points level with it
        let mut body: Vec<Vec3> = pts.iter().map(|&(p, b, w)| posed(p, b, w)).collect();
        body.sort_by(|a, b| a.y.total_cmp(&b.y));
        for t in &weld.tris {
            let gap = t.iter().map(|&k| gaps[k]).fold(f32::MAX, f32::min);
            let k3 = t.map(|k| c[k]);
            let Some(n) = (k3[1] - k3[0]).cross(k3[2] - k3[0]).try_normalize() else { continue };
            let n = if n.dot(facing(&axis, (k3[0] + k3[1] + k3[2]) / 3.0)) >= 0.0 { n } else { -n };
            let (lo, hi) = (k3[0].min(k3[1]).min(k3[2]) - Vec3::splat(reach), k3[0].max(k3[1]).max(k3[2]) + Vec3::splat(reach));
            let (e0, e1) = (k3[1] - k3[0], k3[2] - k3[0]);
            let (d00, d01, d11) = (e0.dot(e0), e0.dot(e1), e1.dot(e1));
            let den = d00 * d11 - d01 * d01;
            if den.abs() < 1e-12 {
                continue;
            }
            let mut need = 0.0f32;
            let level = &body[body.partition_point(|p| p.y < lo.y)..body.partition_point(|p| p.y <= hi.y)];
            for &p in level.iter().filter(|p| p.cmpge(lo).all() && p.cmple(hi).all()) {
                let h = (p - k3[0]).dot(n);
                if h <= -gap || h >= reach {
                    continue;
                }
                // under the triangle: its foot on the plane inside it
                let e2 = p - n * h - k3[0];
                let (d20, d21) = (e2.dot(e0), e2.dot(e1));
                let v = (d11 * d20 - d01 * d21) / den;
                let w = (d00 * d21 - d01 * d20) / den;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    need = need.max(h + gap);
                }
            }
            if need > 0.0 {
                for &k in t {
                    push[k] = push[k].max(need / d[k].dot(n).max(0.5));
                }
            }
        }
    }
    for push in [&mut moving, &mut resting] {
        for _ in 0..2 {
            let was = push.clone();
            for (k, p) in push.iter_mut().enumerate() {
                *p = weld.next[k].iter().map(|&j| 0.5 * was[j]).fold(*p, f32::max);
            }
        }
    }
    let mut most = 0.0f32;
    for (k, vs) in weld.members.iter().enumerate() {
        let p = moving[k].min(caps[k].0).max(resting[k].min(caps[k].1));
        most = most.max(p);
        let to = at[k] + dir[k] * p;
        for &v in vs {
            m.pos[v] = to.to_array();
        }
    }
    most
}

/// The edges (between `index`'s numbers, each once) of the body's nearest
/// level of detail's triangles whose corners `index` numbers all three of.
fn edges_of(body: &esf::Model, index: &[usize]) -> Vec<(usize, usize)> {
    let num = |v: u32| index.get(v as usize).copied().filter(|&i| i != usize::MAX);
    let mut out: Vec<(usize, usize)> = body
        .batches
        .iter()
        .filter(|bt| bt.lod.unwrap_or(0) == 0)
        .flat_map(|bt| bt.indices.chunks_exact(3))
        .filter_map(|t| Some([num(t[0])?, num(t[1])?, num(t[2])?]))
        .flat_map(|[a, b, c]| [(a, b), (b, c), (c, a)])
        .filter(|&(a, b)| a != b)
        .map(|(a, b)| (a.min(b), a.max(b)))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// How far the body comes through the cape `m` (its places `weld`) in the
/// poses `poses`, on the mean over them and in the worst of them, each pose's
/// measured as what shows is (`poke`): the furthest the outer end of an edge
/// of the body (`pts`, joined by `edges`) lies outside a cape triangle the
/// edge goes through, along the triangle's way out (`facing`, with `nodes`
/// and `hips` as `sway`'s). The mean, so a crossing that neither fit clears
/// in one pose (a tail swung through it) does not hide one fit clearing
/// more in the rest.
fn through(m: &esf::Model, weld: &Weld, pts: &[(Vec3, [u8; 4], [u8; 4])], edges: &[(usize, usize)], nodes: [(usize, Vec3); 3], hips: f32, poses: &[Vec<glam::Mat4>]) -> (f32, f32) {
    let at: Vec<Vec3> = weld.members.iter().map(|vs| Vec3::from(m.pos[vs[0]])).collect();
    let skin: Vec<([u8; 4], [u8; 4])> = weld.members.iter().map(|vs| (m.bones[vs[0]], m.weights[vs[0]])).collect();
    let (mut sum, mut most) = (0.0f32, 0.0f32);
    for pal in poses {
        let mut worst = 0.0f32;
        let posed = |p: Vec3, b: [u8; 4], w: [u8; 4]| {
            let (mut q, mut sum) = (Vec3::ZERO, 0.0);
            for k in 0..4 {
                if b[k] != 255 && w[k] > 0 && (b[k] as usize) < pal.len() {
                    q += pal[b[k] as usize].transform_point3(p) * w[k] as f32;
                    sum += w[k] as f32;
                }
            }
            if sum > 0.0 { q / sum } else { p }
        };
        let node = |(i, bind): (usize, Vec3)| pal.get(i).map_or(bind, |x| x.transform_point3(bind));
        let [root, chest, head] = nodes.map(node);
        let axis = [root - Vec3::Y * hips, root, chest, head];
        let c: Vec<Vec3> = at.iter().zip(&skin).map(|(&p, &(b, w))| posed(p, b, w)).collect();
        let body: Vec<Vec3> = pts.iter().map(|&(p, b, w)| posed(p, b, w)).collect();
        // the edges by their lower end, so a triangle looks only at those
        // level with it (none reaches higher than the tallest)
        let mut by: Vec<(f32, usize, usize)> = edges.iter().map(|&(a, e)| (body[a].y.min(body[e].y), a, e)).collect();
        by.sort_by(|x, y| x.0.total_cmp(&y.0));
        let span = edges.iter().map(|&(a, e)| (body[a].y - body[e].y).abs()).fold(0.0f32, f32::max);
        for t in &weld.tris {
            let k3 = t.map(|k| c[k]);
            let Some(n) = (k3[1] - k3[0]).cross(k3[2] - k3[0]).try_normalize() else { continue };
            let n = if n.dot(facing(&axis, (k3[0] + k3[1] + k3[2]) / 3.0)) >= 0.0 { n } else { -n };
            let (lo, hi) = (k3[0].min(k3[1]).min(k3[2]), k3[0].max(k3[1]).max(k3[2]));
            let (e0, e1) = (k3[1] - k3[0], k3[2] - k3[0]);
            let (d00, d01, d11) = (e0.dot(e0), e0.dot(e1), e1.dot(e1));
            let den = d00 * d11 - d01 * d01;
            if den.abs() < 1e-12 {
                continue;
            }
            let (from, end) = (by.partition_point(|x| x.0 < lo.y - span), by.partition_point(|x| x.0 <= hi.y));
            for &(_, a, e) in &by[from..end] {
                let (pa, pe) = (body[a], body[e]);
                if pa.max(pe).cmplt(lo).any() || pa.min(pe).cmpgt(hi).any() {
                    continue;
                }
                let (da, de) = ((pa - k3[0]).dot(n), (pe - k3[0]).dot(n));
                if da * de > 0.0 || da == de {
                    continue;
                }
                // where the edge meets the plane, inside the triangle
                let q = pa + (pe - pa) * (da / (da - de)) - k3[0];
                let (d20, d21) = (q.dot(e0), q.dot(e1));
                let v = (d11 * d20 - d01 * d21) / den;
                let w = (d00 * d21 - d01 * d20) / den;
                if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                    worst = worst.max(da.max(de));
                }
            }
        }
        sum += worst;
        most = most.max(worst);
    }
    (sum / poses.len().max(1) as f32, most)
}

/// How much wider (and deeper, and on a body not a player's taller) a cape
/// goes on a body of frame `into` than on its own of frame `from`, and how
/// far further back: by the torsos' widths at the shoulders (on a player's
/// body only ever wider, so a cape stays as made on a slimmer one), the
/// shoulders' height over the ground, and the backs (the source's back line
/// as the transfer would carry it off the chest, against the wearer's; on a
/// player's body only ever back).
fn spread(from: &Frame, into: &Frame, sb: &Bones, tb: &Bones, map: &[usize], player: bool) -> (Vec3, f32) {
    let w = into.half_width / from.half_width;
    // a tail's end is no ground: the cape is sized by the shoulders' height over
    // the hips (a merfolk's tail runs half again a human's legs below them, which
    // stretched the cape and its collar a fifth taller, over the head)
    let h = if into.tail {
        (into.shoulder_y - tb.bind[into.root].y) / (from.shoulder_y - sb.bind[from.root].y).max(1e-3)
    } else {
        (into.shoulder_y - into.ground) / (from.shoulder_y - from.ground)
    };
    let (sx, sy) = if player { (w.clamp(1.0, 2.0), 1.0) } else { (w.clamp(0.4, 3.0), h.clamp(0.3, 3.0)) };
    let carried = sx * (from.back - sb.bind[from.chest].z) + tb.bind[map[from.chest]].z;
    let dz = into.back - carried;
    (Vec3::new(sx, sy, sx), if player { dz.min(0.0) } else { dz })
}

/// Each vertex of `src` on the wearer's nodes: of each of its bones, the
/// node `map` gives the bone's `anchor` (itself where it has a counterpart,
/// else the nearest of its parents that has), where it was about the anchor
/// put about the wearer's node, scaled by `s`; weighted as it was, then moved
/// back `dz`.
fn transfer(src: &Source, to: &Bones, map: &[usize], anchor: &[usize], s: Vec3, dz: f32) -> esf::Model {
    let mut m = src.model.clone();
    for v in 0..m.pos.len() {
        let (b, w) = (m.bones[v], m.weights[v]);
        let p = Vec3::from(m.pos[v]);
        let mut at = Vec3::ZERO;
        let mut sum = 0.0;
        let mut bones = [255u8; 4];
        for k in 0..4 {
            let i = b[k] as usize;
            if b[k] == 255 || w[k] == 0 || i >= anchor.len() {
                continue;
            }
            let (a, j) = (anchor[i], map[anchor[i]]);
            let (Some(from), Some(onto)) = (src.bones.bind.get(a), to.bind.get(j)) else { continue };
            at += (s * (p - *from) + *onto) * w[k] as f32;
            sum += w[k] as f32;
            bones[k] = j as u8;
        }
        if sum > 0.0 {
            m.pos[v] = (at / sum + Vec3::new(0.0, 0.0, dz)).to_array();
        }
        m.bones[v] = bones;
    }
    m
}

/// What a body is measured by for a cape: its skeleton's root (the pelvis),
/// chest (the spine's node the arms hang from), head and the spine between;
/// each arm's chain from the spine to the hand and each leg's from the thigh
/// to the foot; where its shoulders are and the ground; how wide its torso is
/// at the shoulders, where its back is, and its middle.
#[derive(Clone, Debug)]
struct Frame {
    root: usize,
    chest: usize,
    head: usize,
    /// From the chest down to the root.
    spine: Vec<usize>,
    /// From the spine (not it) down to the hand: a collarbone if it has one,
    /// the upper arm, the forearm, the hand.
    arms: [Vec<usize>; 2],
    /// From the thigh down to the footstep node.
    legs: [Vec<usize>; 2],
    shoulder_y: f32,
    ground: f32,
    half_width: f32,
    back: f32,
    mid_x: f32,
    /// One foot named for both: a tail (the merfolk's), both legs.
    tail: bool,
}

impl Frame {
    /// The frame of a skeleton and its mesh; None when the skeleton's
    /// NodeIDList does not name two hands, two feet and a head joined by a
    /// spine, or its spine lies along the ground (not a body standing on two
    /// legs: a four-legged one), or its torso has no skin.
    fn of(b: &Bones, body: &esf::Model) -> Option<Frame> {
        let n = b.parents.len();
        let node = |i: i32| usize::try_from(i).ok().filter(|&i| i < n);
        let up = |i: usize| node(b.parents[i]);
        let head = node(b.ids[7])?;
        // the spine: the head's parents up to the root
        let mut chain = Vec::new();
        let mut k = up(head)?;
        loop {
            chain.push(k);
            match up(k) {
                Some(p) => k = p,
                None => break,
            }
        }
        let root = *chain.last()?;
        // the arms: a hand is its item node's parent; the chest is where the
        // arm's chain meets the spine
        let mut arms: [Vec<usize>; 2] = Default::default();
        let mut chests = [0usize; 2];
        for s in 0..2 {
            let hand = up(node(b.ids[s])?)?;
            let mut arm = vec![hand];
            let mut c = up(hand)?;
            while !chain.contains(&c) {
                arm.push(c);
                c = up(c)?;
            }
            if arm.len() < 3 {
                return None;
            }
            arm.reverse();
            (arms[s], chests[s]) = (arm, c);
        }
        let mut chest = if b.bind[chests[0]].y >= b.bind[chests[1]].y { chests[0] } else { chests[1] };
        // standing up: the spine rises from the pelvis to the chest more than
        // it runs along the ground. A body on four legs names two hands (its
        // forepaws), two feet and a head too, but its spine lies along the
        // ground (the leopard's, the bears', the wolves' and the lions' bodies
        // a player is turned into: 0.03 up for 1.18 along; every body that
        // stands, 0.14 up or more for 0.06 along at most), and a cape on it
        // hung from its tail (petition 1411: Leopard Form's cape "attached to
        // his arse").
        let (pelvis, top) = (b.bind[root], b.bind[chest]);
        if top.y - pelvis.y <= ((top.x - pelvis.x).powi(2) + (top.z - pelvis.z).powi(2)).sqrt() {
            return None;
        }
        // the legs: the chain from the root down to each footstep node, from
        // its first node off the middle (the thigh)
        let mut legs: [Vec<usize>; 2] = Default::default();
        let mut ground = f32::MAX;
        for s in 0..2 {
            let foot = node(b.ids[5 + s])?;
            let mut leg = vec![foot];
            while let Some(p) = up(*leg.last()?) {
                leg.push(p);
            }
            leg.reverse();
            if leg.first() != Some(&root) {
                return None;
            }
            let drop = (b.bind[root].y - b.bind[foot].y).max(1e-3);
            // one foot named for both (the merfolk's tail's end, go-eqoa-server's
            // race 32: petition "i dont see capes on mermaids"): the tail is both
            // legs, from the root's first node down, so a cape hangs down it
            let thigh = if b.ids[5] == b.ids[6] { 1 } else { leg.iter().skip(1).position(|&i| (b.bind[i].x - b.bind[root].x).abs() > 0.03 * drop)? + 1 };
            legs[s] = leg[thigh..].to_vec();
            // the foot's lowest node, the toes too
            let mut stack = vec![foot];
            while let Some(i) = stack.pop() {
                ground = ground.min(b.bind[i].y);
                stack.extend((0..n).filter(|&c| b.parents[c] == i as i32));
            }
        }
        // an arm's upper bone: the third from its hand
        let upper = |s: usize| arms[s][arms[s].len() - 3];
        let shoulder_y = (b.bind[upper(0)].y + b.bind[upper(1)].y) * 0.5;
        // on a tail body (the merfolk's) the chest is the spine's node under the
        // shoulders, as a human's is
        // (its 2, 0.14 under them): the merfolk's arms and neck hang from a node
        // over their shoulders (8, 0.04 over), and a cape's collar carried onto it
        // rose round the head (the owner, 2026-11-12: "mermaid cape is on head like
        // helm"); the spine's next node down takes it
        while b.ids[5] == b.ids[6] && b.bind[chest].y > shoulder_y {
            match up(chest).filter(|p| chain.contains(p)) {
                Some(p) => chest = p,
                None => break,
            }
        }
        let spine: Vec<usize> = chain.iter().copied().skip_while(|&i| i != chest).collect();
        if shoulder_y - ground < 0.2 * (b.bind[head].y - ground).max(1e-3) {
            return None;
        }
        let mid_x = b.bind[root].x;
        // the torso's skin: the vertices skinned most to the spine, on the
        // body's nearest level of detail
        let mut used = vec![false; body.pos.len()];
        for bt in body.batches.iter().filter(|bt| bt.lod.unwrap_or(0) == 0) {
            for &v in &bt.indices {
                used[v as usize] = true;
            }
        }
        let torso: Vec<Vec3> = (0..body.pos.len())
            .filter(|&v| used[v])
            .filter(|&v| {
                let (bb, w) = (body.bones.get(v).copied().unwrap_or([255; 4]), body.weights.get(v).copied().unwrap_or([0; 4]));
                let k = (0..4).max_by_key(|&k| w[k]).unwrap_or(0);
                spine.contains(&(bb[k] as usize))
            })
            .map(|v| Vec3::from(body.pos[v]))
            .collect();
        let tall = shoulder_y - ground;
        // its width over the top fifth below the shoulders, its back over the
        // middle of the torso (each the twentieth from the edge, so one stray
        // vertex does not set it)
        let edge = |mut v: Vec<f32>, top: bool| -> Option<f32> {
            if v.is_empty() {
                return None;
            }
            v.sort_by(f32::total_cmp);
            let k = v.len() / 20;
            Some(if top { v[v.len() - 1 - k] } else { v[k] })
        };
        let half_width = edge(torso.iter().filter(|p| (shoulder_y - 0.2 * tall..=shoulder_y).contains(&p.y)).map(|p| (p.x - mid_x).abs()).collect(), true)?;
        let (lo, hi) = (b.bind[root].y, b.bind[chest].y);
        let back = edge(torso.iter().filter(|p| (lo..=hi.max(lo + 1e-3)).contains(&p.y)).map(|p| p.z).collect(), false)?;
        let tail = b.ids[5] == b.ids[6];
        (half_width > 1e-3).then_some(Frame { root, chest, head, spine, arms, legs, shoulder_y, ground, half_width, back, mid_x, tail })
    }

    /// The source skeleton's nodes on another body's (frame `g`, skeleton
    /// `tb`) by their parts: the spine's by where they are between the root and
    /// the chest, the head's, each arm's from the hand up (the wearer's arm on
    /// the same side) and each leg's from the thigh down; every other node
    /// (a back flap, a finger, a chest's front) anchored on the nearest of its
    /// parents that has a counterpart. For each node its anchor's node, and
    /// its anchor.
    fn roles(f: &Frame, sb: &Bones, g: &Frame, tb: &Bones) -> (Vec<usize>, Vec<usize>) {
        let n = sb.parents.len();
        let mut role: Vec<Option<usize>> = vec![None; n];
        let frac = |fr: &Frame, b: &Bones, i: usize| (b.bind[i].y - b.bind[fr.root].y) / (b.bind[fr.chest].y - b.bind[fr.root].y).max(1e-4);
        for &i in &f.spine {
            let t = frac(f, sb, i);
            role[i] = g.spine.iter().copied().min_by(|&a, &b| (frac(g, tb, a) - t).abs().total_cmp(&(frac(g, tb, b) - t).abs()));
        }
        role[f.root] = Some(g.root);
        role[f.chest] = Some(g.chest);
        // a merfolk's head node sits high over its shoulders (0.23, a human's 0.14):
        // what hangs from the source's head (Dread's fur mantle) goes on its neck,
        // 0.08 over them as a human's neck is, or it stood up round the head
        role[f.head] = Some(if g.tail { usize::try_from(tb.parents[g.head]).ok().filter(|&p| p < tb.parents.len()).unwrap_or(g.head) } else { g.head });
        // a limb of the source on the wearer's limb on the same side
        let side = |fr: &Frame, b: &Bones, x: usize| (b.bind[x].x - fr.mid_x).signum();
        for s in 0..2 {
            let a = &f.arms[s];
            let t = &g.arms[(0..2).find(|&k| side(g, tb, g.arms[k][0]) == side(f, sb, a[0])).unwrap_or(s)];
            for k in 0..a.len() {
                role[a[a.len() - 1 - k]] = Some(t[t.len().saturating_sub(1 + k)]);
            }
            let a = &f.legs[s];
            let t = &g.legs[(0..2).find(|&k| side(g, tb, g.legs[k][0]) == side(f, sb, a[0])).unwrap_or(s)];
            for k in 0..a.len() {
                role[a[k]] = Some(t[k.min(t.len() - 1)]);
            }
        }
        let anchor: Vec<usize> = (0..n)
            .map(|i| {
                let mut k = i;
                while role[k].is_none() {
                    match usize::try_from(sb.parents[k]).ok().filter(|&p| p < n) {
                        Some(p) => k = p,
                        None => return f.root,
                    }
                }
                k
            })
            .collect();
        let map = (0..n).map(|i| role[i].unwrap_or(g.root)).collect();
        (map, anchor)
    }
}

/// How far the body `wearer`, dressed in `look`, shows through the cape `m`
/// fitted to it, posed as `action` (None standing) `ms` in: the furthest the
/// outer end of an edge of the body lies outside a cape triangle the edge goes
/// through, along the triangle's way out from the spine, and where (its
/// height of the body's to the shoulders, 0 the ground, and its node); 0
/// when none does. Of the body's triangles that show in the look (a robe's
/// skirt only under a robe), those of its torso, legs and shoulders: not its
/// head's, not its arms' from the elbows down, which swing free of a cape.
#[cfg(test)]
fn poke(lib: &Library, m: &esf::Model, wearer: u32, look: &vi::cust::Look, action: Option<i32>, ms: i64) -> (f32, String) {
    poke_of(lib, m, wearer, look, action, ms, None)
}

/// `poke`, of only the body's triangles skinned most to `only`'s nodes when
/// it names some.
#[cfg(test)]
fn poke_of(lib: &Library, m: &esf::Model, wearer: u32, look: &vi::cust::Look, action: Option<i32>, ms: i64, only: Option<&[bool]>) -> (f32, String) {
    let r = lib.lookup(wearer as i32).unwrap();
    let mut body = lib.build_model(r).unwrap();
    let mut anims = AnimScene::<Ee>::default();
    let mut rand = Rand(1);
    let mut cs = load_csprite::<Ee>(lib, r, &mut anims, &mut AnimCache::new(), &mut rand).unwrap();
    crate::play::dress_look(lib, wearer as i32, &mut body, &cs, look, false, &vi::cust::Tables::retail(), true);
    let frame = Frame::of(&Bones::of(&cs), &body).unwrap();
    let mut t = 0;
    while t <= ms {
        anims.time = t;
        match action {
            Some(a) if t == 0 => {
                cs.set_action(a, &anims, &mut rand);
            }
            Some(_) => {}
            None => cs.set_locomotion(0, &anims, &mut rand),
        }
        cs.h.process(0, &anims);
        t += 16;
    }
    cs.h.set_blend_matrices();
    let pal: Vec<glam::Mat4> = cs.h.blend.iter().map(|b| glam::Mat4::from_cols_array_2d(&b.to_cols())).collect();
    let skin = |p: [f32; 3], b: [u8; 4], w: [u8; 4]| {
        let (mut q, mut sum) = (Vec3::ZERO, 0.0);
        for k in 0..4 {
            if b[k] != 255 && (b[k] as usize) < pal.len() && w[k] > 0 {
                q += pal[b[k] as usize].transform_point3(Vec3::from(p)) * w[k] as f32;
                sum += w[k] as f32;
            }
        }
        if sum > 0.0 { q / sum } else { Vec3::from(p) }
    };
    let node = |i: usize| {
        let w = &cs.h.nodes[i].world;
        Vec3::new(w.m[3].x.0, w.m[3].y.0, w.m[3].z.0)
    };
    let (root, chest) = (node(frame.root), node(frame.chest));
    let skip = free(&frame, &Bones::of(&cs));
    let ax = chest - root;
    // each cape triangle's corners, its plane's normal turned away from the
    // spine (the root to the chest), and its bounds
    let planes: Vec<([Vec3; 3], Vec3, Vec3, Vec3)> = m
        .batches
        .iter()
        .flat_map(|b| b.indices.chunks_exact(3))
        .filter_map(|t| {
            let c = [0, 1, 2].map(|k| skin(m.pos[t[k] as usize], m.bones[t[k] as usize], m.weights[t[k] as usize]));
            let n = (c[1] - c[0]).cross(c[2] - c[0]).try_normalize()?;
            let mid = (c[0] + c[1] + c[2]) / 3.0;
            let tt = ((mid - root).dot(ax) / ax.length_squared()).clamp(0.0, 1.0);
            let n = if n.dot(mid - (root + ax * tt)) >= 0.0 { n } else { -n };
            Some((c, n, c[0].min(c[1]).min(c[2]), c[0].max(c[1]).max(c[2])))
        })
        .collect();
    let mut worst = (0.0f32, String::new());
    for b in body.batches.iter().filter(|b| b.lod.unwrap_or(0) == 0) {
        for t in b.indices.chunks_exact(3) {
            let uv = |l: &esf::Layer| [0, 1, 2].map(|k| l.apply_uv(body.uv[t[k] as usize]));
            if !b.layers.iter().filter(|l| l.blend == 0 && l.texture != 0).any(|l| crate::slotless::texture_shows(lib, l.texture, &uv(l))) {
                continue;
            }
            if t.iter().any(|&v| skip.get(heaviest(&body, v as usize)).copied().unwrap_or(true)) {
                continue;
            }
            if only.is_some_and(|only| t.iter().any(|&v| !only.get(heaviest(&body, v as usize)).copied().unwrap_or(false))) {
                continue;
            }
            let p = [0, 1, 2].map(|k| skin(body.pos[t[k] as usize], body.bones[t[k] as usize], body.weights[t[k] as usize]));
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let (a, e) = (p[i], p[j]);
                let (lo, hi) = (a.min(e), a.max(e));
                for (c, n, clo, chi) in &planes {
                    if hi.cmplt(*clo).any() || lo.cmpgt(*chi).any() {
                        continue;
                    }
                    let (da, de) = ((a - c[0]).dot(*n), (e - c[0]).dot(*n));
                    if da * de > 0.0 {
                        continue;
                    }
                    // where the edge meets the plane, inside the triangle
                    let f = a + (e - a) * (da / (da - de));
                    let (e0, e1, e2) = (c[1] - c[0], c[2] - c[0], f - c[0]);
                    let (d00, d01, d11, d20, d21) = (e0.dot(e0), e0.dot(e1), e1.dot(e1), e2.dot(e0), e2.dot(e1));
                    let den = d00 * d11 - d01 * d01;
                    if den.abs() < 1e-12 {
                        continue;
                    }
                    let (vv, ww) = ((d11 * d20 - d01 * d21) / den, (d00 * d21 - d01 * d20) / den);
                    if vv < 0.0 || ww < 0.0 || vv + ww > 1.0 {
                        continue;
                    }
                    // the edge goes through the cape: its end outside, how far
                    let (d, q, v) = if da > de { (da, a, t[i]) } else { (de, e, t[j]) };
                    if d > worst.0 {
                        let h = (q.y - frame.ground) / (frame.shoulder_y - frame.ground);
                        worst = (d, format!("h{h:.2}n{}", heaviest(&body, v as usize)));
                    }
                }
            }
        }
    }
    worst
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The disc's CHAR.ESF and CHARCUST.CSF in a library, or None (SKIP)
    /// without `run/eqoa.iso`.
    pub(crate) fn char_lib() -> Option<Library> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let mut iso = iso::Iso::open(&path).ok()?;
        let mut lib = Library::new();
        for f in ["CHARCUST.CSF", "CHARFACE.CSF", "CHAR.ESF", "ITEM.ESF"] {
            lib.add(f, esf::Container::open(iso.read(f).ok()?).ok()?);
        }
        Some(lib)
    }

    /// The merfolk wear capes (go-eqoa-server's race 32; the owner, 2026-11-12:
    /// "i dont see capes on mermaids"): each of their five bodies, given its hands
    /// (`racebody::grant`), takes every style, on its own nodes, its tail both legs
    /// (their NodeIDList names the tail's end for both feet); the cape hangs down
    /// the back past the hips toward the tail's end, and below the hips is skinned
    /// to the tail (`tail_skin`), so it moves with the tread and the swim. The control: the frame by the rule for
    /// two feet finds no thigh off the middle on a tail.
    #[test]
    fn the_merfolk_wear_capes() {
        let Some(lib) = char_lib() else { return };
        // how high each style rises over a human's shoulders, as a share of its head
        // over them (HumanMale: shoulders 1.44, the top of the head, node 5, 1.80)
        let (hcs, _) = sprite(&lib, 0x70D8_98C6);
        let rise = |m: &esf::Model, shoulders: f32, top: f32| (m.pos.iter().map(|p| p[1]).fold(f32::MIN, f32::max) - shoulders) / (top - shoulders);
        let human: Vec<f32> = STYLES.iter().map(|s| rise(&model(&lib, Cape { style: s.id, color: 0 }, 0x70D8_98C6, &hcs).unwrap(), 1.44, hcs.h.nodes[5].bind.trans.y.0)).collect();
        for &id in crate::racebody::MERFOLK {
            let (mut cs, _) = sprite(&lib, id);
            let body = lib.build_model(lib.lookup(id as i32).unwrap()).unwrap();
            let races = net::creation::Creation { classes: vec![], all_classes: true, races: vec![net::creation::Race { id: 32, like: 8, city: 0, bonus: [0; 7], class_mask: 0x7FFF, body: [id, id], name: "M".into(), short: "M".into(), desc: String::new() }] };
            crate::racebody::grant(&mut cs, id, true, Some(&races));
            let n = cs.h.nodes.len();
            let f = Frame::of(&worn_bones(id, &cs), &body).unwrap_or_else(|| panic!("{id:08X}: a frame"));
            assert_eq!((f.legs[0].clone(), f.legs[1].clone()), (vec![1, 2, 3, 4, 5], vec![1, 2, 3, 4, 5]), "{id:08X}: the tail both legs");
            let mut two = worn_bones(id, &cs);
            two.ids[6] = 4; // the control: two feet named apart, the rule for legs
            assert!(Frame::of(&two, &body).is_none(), "{id:08X}: the control, no thigh off the middle");
            let mut tails = 0;
            for s in STYLES {
                let m = model(&lib, Cape { style: s.id, color: 0 }, id, &cs).unwrap_or_else(|| panic!("{id:08X}: style {}", s.id));
                assert!(m.triangles > 0 && m.bones.iter().zip(&m.weights).all(|(b, w)| (0..4).all(|k| w[k] == 0 || (b[k] as usize) < n)), "{id:08X} style {}: on its own nodes", s.id);
                let on_tail = m.bones.iter().zip(&m.weights).any(|(b, w)| (0..4).any(|k| w[k] != 0 && (1..=5).contains(&b[k])));
                let low = m.pos.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
                assert!(low < cs.h.nodes[0].bind.trans.y.0, "{id:08X} style {}: down the tail ({low:.2})", s.id);
                // hung from the shoulders, rising over them no more than on a human,
                // as a share of the head over them (merfolk: shoulders 0.89, the top of
                // the head, node 23, 1.21): carried onto the merfolk's chest node over
                // their shoulders and stretched by the tail's length, it rose round the
                // head in the game (the owner: "mermaid cape is on head like helm"; style
                // 1 then 1.27 of the head's height over the shoulders, a human's 0.50;
                // Magnus Jaeger's high collar now 0.61 to 0.83 to its 0.45, the most: the sea
                // king's broad shoulders spread it)
                let k = STYLES.iter().position(|t| t.id == s.id).unwrap();
                let r = rise(&m, 0.891, cs.h.nodes[23].bind.trans.y.0);
                eprintln!("{id:08X} style {}: rises {r:.2} of the head, a human's {:.2}", s.id, human[k]);
                assert!(r <= human[k] + 0.4, "{id:08X} style {}: rises {r:.2} of the head over the shoulders, a human's {:.2}", s.id, human[k]);
                tails += on_tail as usize;
            }
            assert_eq!(tails, STYLES.len(), "{id:08X}: every style skinned to the tail (`tail_skin`)");
        }
    }

    /// A Jal'Raeth player wears a cape (the owner, 2026-11-11: "i dont see jal raethe
    /// capes"): each of its three bodies, given its hands (`racebody::grant`, as a
    /// player's character is), takes every style, on its own nodes. The control: the
    /// body as its header has it (its item nodes off the root, at the knee: no arms
    /// found) takes none, as before.
    #[test]
    fn a_jalraeth_wears_a_cape() {
        let Some(lib) = char_lib() else { return };
        for id in [0xF51B_AB09u32, 0x4B24_FF7E, 0x491F_6347] {
            let (mut cs, _) = sprite(&lib, id);
            let n = cs.h.nodes.len();
            assert!(Frame::of(&worn_bones(id, &cs), &lib.build_model(lib.lookup(id as i32).unwrap()).unwrap()).is_none(), "{id:08X}: the control, no frame as its header has it");
            let races = net::creation::Creation { classes: vec![], all_classes: true, races: vec![net::creation::Race { id: 30, like: 8, city: 0, bonus: [0; 7], class_mask: 0x7FFF, body: [id, id], name: "J".into(), short: "J".into(), desc: String::new() }] };
            crate::racebody::grant(&mut cs, id, true, Some(&races));
            for s in STYLES {
                let m = model(&lib, Cape { style: s.id, color: 0 }, id, &cs).unwrap_or_else(|| panic!("{id:08X}: style {}", s.id));
                assert!(m.triangles > 0 && m.bones.iter().zip(&m.weights).all(|(b, w)| (0..4).all(|k| w[k] == 0 || (b[k] as usize) < n)), "{id:08X} style {}: on its own nodes", s.id);
            }
        }
    }

    /// Petition 2985 ("Capes rest a bit high above Human shoulders"): on a
    /// human, man and woman, each cape's top (not the fur mantle's) over the shoulders (the body's
    /// own top between the neck and the arm, `SHOULDER_BAND`) is at most 4%
    /// of the height to the shoulders over the body's, settled as drawn; the
    /// control: fitted as before (no rest), the knight's cape stood higher
    /// than that on both.
    #[test]
    fn capes_rest_on_human_shoulders() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        for id in [0x70D8_98C6u32, 0x0D53_7335] {
            let (cs, body) = sprite(&lib, id);
            let bones = Bones::of(&cs);
            let poses = palettes(&lib, id);
            let f = Frame::of(&bones, &body).unwrap();
            let h = f.shoulder_y - f.ground;
            let band = |p: &[f32; 3]| {
                let off = (p[0] - f.mid_x).abs() / f.half_width;
                (SHOULDER_BAND.0..=SHOULDER_BAND.1).contains(&off) && (p[1] - f.shoulder_y).abs() <= 0.25 * h
            };
            let top = |pos: &[[f32; 3]]| pos.iter().filter(|p| band(p)).map(|p| p[1]).reduce(f32::max);
            let own = top(&body.pos).unwrap();
            // Dread's fur mantle (style 5) lies over the shoulders, its fur's depth
            // above them: the capes alone
            for s in STYLES.iter().filter(|s| s.id != 5) {
                let src = source(&lib, s).unwrap();
                // a cape with nothing over the shoulders' tops (one narrower) has none to rest
                let Some(t) = top(&fit(&src, &bones, &body, &poses, false, id).unwrap().pos) else { continue };
                let over = (t - own) / h;
                assert!(over <= 0.04, "{id:08X} style {}: {over:+.3} over the shoulders", s.id);
            }
            let src = source(&lib, &STYLES[0]).unwrap();
            let before = (top(&fit(&src, &bones, &body, &poses, false, 0).unwrap().pos).unwrap() - own) / h;
            assert!(before > 0.04, "{id:08X}: the control, {before:+.3} as before");
        }
    }

    fn sprite(lib: &Library, id: u32) -> (CSprite<Ee>, esf::Model) {
        let r = lib.lookup(id as i32).unwrap_or_else(|| panic!("{id:08X} in CHAR.ESF"));
        let cs = load_csprite::<Ee>(lib, r, &mut AnimScene::default(), &mut AnimCache::new(), &mut Rand(1)).unwrap();
        (cs, lib.build_model(r).unwrap())
    }

    /// The player bodies, male and female (the 0x002C model ids of the races
    /// 0-9 and the froglok's), and a server's races' bodies.
    const PLAYERS: &[u32] = &[
        0x70D8_98C6, 0x0D53_7335, 0xD8D5_6FF8, 0xE189_19F7, 0x7ED8_9DAA, 0x8C9B_4B39, 0xA99C_6B15, 0x4C40_84FC, 0xAA5B_0447, 0x350B_FDBE, 0x4C6F_A532, 0x61CA_3EDF, 0xC44A_D516,
        0xA3DB_3FE2, 0x8A27_A731, 0x320C_0B47, 0x4F1A_3CBE, 0x8480_7490,
    ];
    const RACES: &[u32] = &[
        0xFFB1_EA2C, 0x2217_6258, 0xB749_BF57, 0x6C13_08E0, 0x3151_DF13, 0x8EFD_12EA, 0x9112_20E2, 0x31A1_5F17, 0x4376_EB52, 0xCF41_5561, 0x8214_A32D, 0xCFC4_78EE, 0xC5CB_F4CF, 0xBADC_25C9,
        0xBE10_226F, 0x70EF_CE05, 0x6AF9_8A81, 0x4A4D_88FB, 0x141B_FE0C,
    ];

    /// A body on four legs wears no cape (petition 1411: a player's cape hung
    /// from Leopard Form's tail): every form a player is turned into on four
    /// legs, for every style; its spine lies along the ground, so it has no
    /// frame. The control: the forms on two legs (a were's, a golem's, Spirit
    /// Form's giant, Vampire Form) still wear one, with a frame.
    #[test]
    fn no_cape_on_a_body_on_four_legs() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        // Leopard Form, Bear Form, Wolf Form, Feral Lion Form, Panther Form,
        // Form of the Great Bear, Feral Rat Form
        const FOURS: &[u32] = &[0x125E_78F2, 0x1517_DBC3, 0x30F8_E15A, 0x485A_D952, 0xAC48_18AA, 0x87D4_A9A9, 0x1138_0781];
        // Gatorwere, Illusion: Clay Golem, Spirit Form, Vampire Form
        const TWOS: &[u32] = &[0x2C1D_8724, 0xBFF3_143C, 0x5271_A1F5, 0xCE1B_8083];
        for &id in FOURS.iter().chain(TWOS) {
            let (cs, body) = sprite(&lib, id);
            let four = FOURS.contains(&id);
            assert_eq!(Frame::of(&Bones::of(&cs), &body).is_none(), four, "{id:08X}: a frame only on two legs");
            for s in STYLES {
                assert_eq!(model(&lib, Cape { style: s.id, color: 0 }, id, &cs).is_none(), four, "style {} on {id:08X}", s.id);
            }
        }
    }

    /// Every style is a cape cut out of its body: its own materials' triangles
    /// alone, behind the body (its middle behind the spine) and long (from
    /// above the waist to below the knees); the control: a style of no art,
    /// and the body's other materials, make none.
    #[test]
    fn every_style_is_a_cape_of_its_body() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        for s in STYLES {
            let src = source(&lib, s).unwrap_or_else(|| panic!("style {}: {}", s.id, s.what));
            let m = &src.model;
            assert!(m.triangles >= 60 && m.batches.iter().all(|b| s.entries.contains(&b.material)), "style {}: {} triangles", s.id, m.triangles);
            let (lo, hi) = m.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
            let mid_z = m.pos.iter().map(|p| p[2]).sum::<f32>() / m.pos.len() as f32;
            assert!(mid_z < -0.05, "style {}: behind ({mid_z:.2})", s.id);
            assert!(hi.y > 1.3 && lo.y < 0.5, "style {}: from the shoulders down ({:.2}..{:.2})", s.id, lo.y, hi.y);
        }
        assert!(style(0).is_none() && style(200).is_none(), "the control: no art");
        let (_, knight) = sprite(&lib, 0xD130_0BD3);
        assert_eq!(cut(&knight, &[99]).triangles, 0, "the control: no such material");
    }

    /// A cape on the skeleton it was made on is the cape as it is, or moved
    /// out off the body a little where the body comes through it (the human's
    /// skeleton is the knight's, vampire's and Dawn Maiden's; the elf's
    /// Dread's); on any other player body or a server's race's body it names
    /// only the wearer's nodes, every vertex skinned, its top at the
    /// shoulders, and what hangs below the hips hangs behind the back to below
    /// them. The control: on a body with wings, none.
    #[test]
    fn a_cape_fits_every_player_body_and_the_races() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        for s in STYLES {
            let src = source(&lib, s).unwrap();
            for &id in PLAYERS.iter().chain(RACES) {
                let (cs, body) = sprite(&lib, id);
                let Some(m) = model(&lib, Cape { style: s.id, color: 0 }, id, &cs) else {
                    panic!("style {} on {id:08X}: none", s.id);
                };
                let n = cs.h.nodes.len();
                assert!(m.bones.iter().flatten().all(|&b| b == 255 || (b as usize) < n), "style {} on {id:08X}: its nodes alone", s.id);
                assert!(m.weights.iter().zip(&m.bones).all(|(w, b)| (0..4).any(|k| b[k] != 255 && w[k] > 0)), "style {} on {id:08X}: every vertex skinned", s.id);
                let f = Frame::of(&Bones::of(&cs), &body).unwrap_or_else(|| panic!("{id:08X}: a frame"));
                let tall = f.shoulder_y - f.ground;
                if Bones::of(&cs).same(&src.bones) {
                    let most = m.pos.iter().zip(&src.model.pos).map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b))).fold(0.0f32, f32::max);
                    // and on a player's own shoulders (`rest_on_shoulders`, petition 2985)
                    assert!(most <= (SWAY.2 + REST.1) * tall + 1e-4, "style {} on {id:08X}: as it is, or moved out and down a little ({most:.3})", s.id);
                    continue;
                }
                let (lo, hi) = m.pos.iter().fold((Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)), |(lo, hi), p| (lo.min(Vec3::from(*p)), hi.max(Vec3::from(*p))));
                // what hangs between the hips and the ankles is behind the back
                // (the collar and a vampire's sides wrap round to the front)
                let hips = Bones::of(&cs).bind[f.root].y;
                let low: Vec<f32> = m.pos.iter().filter(|p| p[1] < hips && p[1] > f.ground + 0.1 * tall).map(|p| p[2]).collect();
                let mid_z = low.iter().sum::<f32>() / low.len().max(1) as f32;
                assert!(!low.is_empty() && mid_z < f.back + 0.02 * tall, "style {} on {id:08X}: hanging behind its back ({mid_z:.2} against {:.2})", s.id, f.back);
                assert!(hi.y > f.shoulder_y - 0.15 * tall && hi.y < f.shoulder_y + 0.5 * tall, "style {} on {id:08X}: its top at the shoulders ({:.2} against {:.2})", s.id, hi.y, f.shoulder_y);
                assert!(lo.y < f.ground + 0.55 * tall, "style {} on {id:08X}: below the hips ({:.2})", s.id, lo.y);
            }
            for &id in NO_CAPE {
                let (cs, _) = sprite(&lib, id);
                assert!(model(&lib, Cape { style: s.id, color: 0 }, id, &cs).is_none(), "the control: {id:08X} has wings");
            }
        }
    }

    /// The lowest point of `m` (skinned to a body's nodes) posed by the palette
    /// `pal`.
    fn lowest(m: &esf::Model, pal: &[glam::Mat4]) -> f32 {
        (0..m.pos.len())
            .filter_map(|v| {
                let (b, w) = (m.bones[v], m.weights[v]);
                let (mut q, mut sum) = (Vec3::ZERO, 0.0);
                for k in (0..4).filter(|&k| b[k] != 255 && w[k] > 0 && (b[k] as usize) < pal.len()) {
                    q += pal[b[k] as usize].transform_point3(Vec3::from(m.pos[v])) * w[k] as f32;
                    sum += w[k] as f32;
                }
                (sum > 0.0).then(|| q.y / sum)
            })
            .fold(f32::MAX, f32::min)
    }

    /// A goblin rests in a crouch, its shoulders at 0.70 of their bind height
    /// (`standing`), and a cape sized on its bind pose hung to the ground (the
    /// owner, 2026-11-10: "on goblins they are too big"): now, on every goblin
    /// body (`CROUCHED`: race 13's own and every one its options offer) in
    /// every style, the cape posed as the goblin stands ends above the ground
    /// under its feet and no lower than before, the knight's long cape higher by more
    /// than a sixth of the goblin's standing height to the shoulders (it came
    /// to within 3 cm of the ground under the grey and green goblins, now 21 cm
    /// over it). The control: every other body a cape is drawn on, every player
    /// race's and every server's race's own, is fitted exactly as before (its
    /// cape the same to the bit as fitted on its bind pose, `crouched` false),
    /// the goblins' alone changed.
    #[test]
    fn a_goblins_cape_hangs_clear_of_the_ground() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        for &id in CROUCHED {
            let (cs, body) = sprite(&lib, id);
            let bones = Bones::of(&cs);
            let poses = palettes(&lib, id);
            let f = Frame::of(&bones, &body).unwrap();
            let k = standing(&f, &bones, &poses).unwrap().y;
            assert!((0.65..0.75).contains(&k), "{id:08X}: stands at {k:.2} of its bind height");
            let ground = lowest(&body, &poses[0]);
            let tall = (f.shoulder_y - f.ground) * k;
            for s in STYLES {
                let src = source(&lib, s).unwrap();
                let hem = lowest(&fit(&src, &bones, &body, &poses, true, 0).unwrap(), &poses[0]);
                let before = lowest(&fit(&src, &bones, &body, &poses, false, 0).unwrap(), &poses[0]);
                eprintln!("{id:08X} style {}: hem {:+.3} over the ground (before {:+.3}), of its height {:.2}", s.id, hem - ground, before - ground, tall);
                assert!(hem > ground, "{id:08X} style {}: its hem {:.3} over the ground", s.id, hem - ground);
                // (the goblin chieftain's high collar, style 2, comes down off its
                // pauldrons, and its lowest point, riding its legs, stays put)
                assert!(hem > before - 0.01, "{id:08X} style {}: no lower than before", s.id);
                if s.id == 1 {
                    assert!(hem - before > 0.15 * tall, "{id:08X}: the knight's cape shorter by {:.3}", hem - before);
                }
            }
        }
        // every other body as it was: its cape is the one fitted on its bind pose
        let mut others = 0;
        for &id in PLAYERS.iter().chain(RACES).chain(crate::slotless::GOBLINS) {
            let (cs, body) = sprite(&lib, id);
            let src = source(&lib, &STYLES[0]).unwrap();
            let Some(drawn) = model(&lib, Cape { style: 1, color: 0 }, id, &cs) else { continue };
            let as_before = fit(&src, &Bones::of(&cs), &body, &palettes(&lib, id), false, id).unwrap();
            let same = drawn.pos.iter().flatten().map(|f| f.to_bits()).eq(as_before.pos.iter().flatten().map(|f| f.to_bits())) && drawn.bones == as_before.bones && drawn.weights == as_before.weights;
            assert_eq!(same, !CROUCHED.contains(&id), "{id:08X}: changed only if a goblin's");
            others += !CROUCHED.contains(&id) as usize;
        }
        assert!(others >= 30, "{others} bodies checked");
    }

    /// The bounds of `m` (skinned to a body's nodes) posed by the palette
    /// `pal`.
    fn posed_bounds(m: &esf::Model, pal: &[glam::Mat4]) -> (Vec3, Vec3) {
        let mut b = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in 0..m.pos.len() {
            let (bones, w) = (m.bones[v], m.weights[v]);
            let (mut q, mut sum) = (Vec3::ZERO, 0.0);
            for k in (0..4).filter(|&k| bones[k] != 255 && w[k] > 0 && (bones[k] as usize) < pal.len()) {
                q += pal[bones[k] as usize].transform_point3(Vec3::from(m.pos[v])) * w[k] as f32;
                sum += w[k] as f32;
            }
            if sum > 0.0 {
                b = (b.0.min(q / sum), b.1.max(q / sum));
            }
        }
        b
    }

    /// The goblin chieftain's cape sits on it as the other goblins' do (the
    /// owner, 2026-11-10: "mad the goblin's model has cape issues, it isnt
    /// sitting well"): its spiked shoulder harness, skinned to its chest, made
    /// its torso measure 0.25 across each way, past its shoulders' joints
    /// (0.14), and its cape went on as if for a body two and a half times a
    /// goblin's breadth, at a goblin's height: standing as it rests, the
    /// knight's covered 2.8 times the ground the bare goblin's (race 13's own
    /// body) does, 1.9 times as wide and 1.5 as deep, standing out from its back
    /// like a board. Sized by its shoulders (`shouldered`), in every style its
    /// cape covers at most half as much again as the bare goblin's (it wears
    /// the harness under it) and is no narrower, and the body shows through it
    /// in the frames of the walk and the run it was not fitted in no more than
    /// through the capes of the goblins the owner saw sit (the bare goblin's,
    /// the king's, the warlord's). The control: sized by its torso as before,
    /// it covered nearly twice the bare goblin's or more in every style. Every
    /// other goblin's torso but the mystic's (its spiked pads past its
    /// shoulders too, a little) lies within its shoulders, so its cape is the
    /// one it wore before, to the bit.
    #[test]
    fn the_goblin_chieftains_cape_is_sized_by_its_shoulders() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        const GOBLIN: u32 = 0x6C13_08E0;
        const CHIEFTAIN: u32 = 0x507C_4A52;
        const MYSTIC: u32 = 0x5937_EA22;
        // the goblin king's and the warlord's, beside the bare goblin's
        const SEEN: &[u32] = &[GOBLIN, 0x2F34_B867, 0x3AB9_6672];
        let bare = vi::cust::Look { robe: -1, ..Default::default() };
        let worst = |m: &esf::Model, id: u32| checked().into_iter().map(|(_, a, ms)| poke(&lib, m, id, &bare, a, ms).0).fold(0.0f32, f32::max);
        let size = |m: &esf::Model, pal: &[glam::Mat4]| {
            let (lo, hi) = posed_bounds(m, pal);
            hi - lo
        };
        let worn = |id: u32| {
            let (cs, body) = sprite(&lib, id);
            let b = Bones::of(&cs);
            let f = Frame::of(&b, &body).unwrap();
            (b, body, palettes(&lib, id), f)
        };
        let (gb, gbody, gposes, _) = worn(GOBLIN);
        let (b, body, poses, f) = worn(CHIEFTAIN);
        let stand = standing(&f, &b, &poses).unwrap();
        for s in STYLES {
            let src = source(&lib, s).unwrap();
            let goblin = size(&fit(&src, &gb, &gbody, &gposes, true, 0).unwrap(), &gposes[0]);
            let after = fit(&src, &b, &body, &poses, true, 0).unwrap();
            // the cape it wore before: sized by its torso, as `fit` did
            let mut before = placed(&src, &b, Some(&f), stand, false).unwrap();
            settle(&mut before, &b, &f, &body, &poses, false);
            // its width and depth standing, and the ground they cover, of the
            // bare goblin's
            let (a, was) = (size(&after, &poses[0]) / goblin, size(&before, &poses[0]) / goblin);
            let (covers, covered) = (a.x * a.z, was.x * was.z);
            let through = worst(&after, CHIEFTAIN);
            let seen = SEEN
                .iter()
                .map(|&id| {
                    let (gb, gbody, gposes, _) = worn(id);
                    worst(&fit(&src, &gb, &gbody, &gposes, true, 0).unwrap(), id)
                })
                .fold(0.0f32, f32::max);
            eprintln!("style {}: {covers:.2} of the bare goblin's ground, {:.2} across and {:.2} deep (before {covered:.2}: {:.2}, {:.2}); the body through it by {through:.3} (the goblins seen, at most {seen:.3}; before {:.3})", s.id, a.x, a.z, was.x, was.z, worst(&before, CHIEFTAIN));
            assert!(covers <= 1.5 && a.x >= 1.0, "style {}: the chieftain's cape {covers:.2} of the bare goblin's ground, {:.2} across", s.id, a.x);
            assert!(covered >= 1.85, "the control, style {}: before, {covered:.2} of the bare goblin's ground", s.id);
            assert!(through <= seen, "style {}: the body through it by {through:.3}, at most {seen:.3} through the goblins' seen", s.id);
        }
        // every other goblin's cape as it was
        for &id in CROUCHED {
            let (b, _, _, f) = worn(id);
            let narrowed = shouldered(&f, &b).half_width.to_bits() != f.half_width.to_bits();
            assert_eq!(narrowed, [CHIEFTAIN, MYSTIC].contains(&id), "{id:08X}: its torso {:.3} across each way, narrowed only past its shoulders", f.half_width);
        }
    }

    /// The same cape fitted twice is the same (it is kept), and a colour
    /// multiplies its layers but their alpha; the control: colour 0 leaves the
    /// art as it is.
    #[test]
    fn a_colour_tints_the_cape_and_none_leaves_it() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let (cs, _) = sprite(&lib, 0x70D8_98C6);
        let plain = model(&lib, Cape { style: 1, color: 0 }, 0x70D8_98C6, &cs).unwrap();
        let again = model(&lib, Cape { style: 1, color: 0 }, 0x70D8_98C6, &cs).unwrap();
        assert_eq!(plain.pos, again.pos);
        let red = model(&lib, Cape { style: 1, color: 0xFF00_0000 }, 0x70D8_98C6, &cs).unwrap();
        for (a, b) in plain.batches.iter().zip(&red.batches) {
            for (la, lb) in a.layers.iter().zip(&b.layers) {
                assert_eq!(lb.color, [la.color[0], 0, 0, la.color[3]], "red over its colour, its alpha kept");
            }
        }
        assert_eq!(plain.batches[0].layers[0].color, again.batches[0].layers[0].color, "the control: no colour, the art's");
    }

    /// The capes `no_part_of_the_body_shows_through_a_settled_cape` checks,
    /// as (body, style, under a robe): the barbarian's in Dread's cape (its
    /// plate shoulders through the cape as it ran), the human's in the Dawn
    /// Maiden's (its arms through the sides), the elf's robe under Dread's
    /// (the hem kicking back through it as it walked) and AA5B0447 in the
    /// vampire's.
    const CASES: &[(u32, u8, bool)] = &[(0x8480_7490, 4, false), (0x70D8_98C6, 3, false), (0xA99C_6B15, 4, true), (0xAA5B_0447, 2, false)];
    /// The most of the body's height to the shoulders a checked case may show
    /// through the cape settled.
    const AFTER: f32 = 0.02;

    /// The frames a cape is checked in, none of them a frame it is fitted
    /// in (`POSES`): standing a second in, and the walk and the run between
    /// the frames fitted.
    fn checked() -> Vec<(&'static str, Option<i32>, i64)> {
        let mut v = vec![("idle", None, 1000)];
        for ms in [100, 325, 575, 825] {
            v.push(("walk", Some(1), ms));
            v.push(("run", Some(3), ms));
        }
        v
    }

    /// A cape settled on its wearer (`settle`) shows no part of the body
    /// through it in frames of the walk and the run it was not fitted in
    /// (`CASES`: a barbarian's plate shoulders, a human's arms, an elf's
    /// robe's hem) by more than a fiftieth of the body's height to the
    /// shoulders; the control: the same capes as placed, before they are
    /// settled, show each by more than a twentieth.
    #[test]
    fn no_part_of_the_body_shows_through_a_settled_cape() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let plate = vi::cust::Look { armor: [4; 6], robe: -1, ..Default::default() };
        let robe = vi::cust::Look { armor: [4; 6], robe: 1, ..Default::default() };
        for (id, st, look) in CASES.iter().map(|&(id, st, r)| (id, st, if r { &robe } else { &plate })) {
            let (cs, body) = sprite(&lib, id);
            let to = Bones::of(&cs);
            let f = Frame::of(&to, &body).unwrap();
            let tall = f.shoulder_y - f.ground;
            let placed = placed(&source(&lib, style(st).unwrap()).unwrap(), &to, Some(&f), Vec3::ONE, false).unwrap();
            let settled = model(&lib, Cape { style: st, color: 0 }, id, &cs).unwrap();
            let worst = |m: &esf::Model| checked().into_iter().map(|(p, a, ms)| { let (d, at) = poke(&lib, m, id, look, a, ms); (d, format!("{p}{ms} {at}")) }).fold((0.0f32, String::new()), |w, x| if x.0 > w.0 { x } else { w });
            let (before, after) = (worst(&placed), worst(&settled));
            assert!(before.0 > 0.05 * tall, "the control: style {st} on {id:08X} shows through as placed ({:.3}, {})", before.0, before.1);
            assert!(after.0 < AFTER * tall, "style {st} on {id:08X}: {:.3} through it ({}), {:.3} as placed", after.0, after.1, before.0);
        }
    }

    /// Two capes the owner saw clip and stand off: a minotaur's shoulders (its
    /// collarbones and upper arms) through the knight's cape (style 1)
    /// standing, walking and in the battle stance show through it no more than a
    /// fiftieth of the body's height to the shoulders (the control: as placed,
    /// more than a fortieth), and the vampire's mantle (style 2) on a dark
    /// elf's body moves off where the art put it no more than 5% of that height
    /// at its top while its lower part moves more (the control).
    #[test]
    fn a_minotaurs_shoulders_and_a_dark_elfs_neck() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let (id, (cs, body)) = (0xC5CB_F4CF, sprite(&lib, 0xC5CB_F4CF));
        let to = Bones::of(&cs);
        let f = Frame::of(&to, &body).unwrap();
        let tall = f.shoulder_y - f.ground;
        let mut upper = vec![false; to.parents.len()];
        for &k in f.arms.iter().flat_map(|a| &a[..a.len() - 2]) {
            upper[k] = true;
        }
        let plate = vi::cust::Look { armor: [4; 6], robe: -1, ..Default::default() };
        let placed_m = placed(&source(&lib, style(1).unwrap()).unwrap(), &to, Some(&f), Vec3::ONE, false).unwrap();
        let settled = model(&lib, Cape { style: 1, color: 0 }, id, &cs).unwrap();
        let worst = |m: &esf::Model| [(None, 1500), (Some(1), 500), (Some(17), 500)].into_iter().map(|(a, ms)| poke_of(&lib, m, id, &plate, a, ms, Some(&upper)).0).fold(0.0f32, f32::max);
        let (before, after) = (worst(&placed_m), worst(&settled));
        assert!(before > 0.025 * tall, "the control: the minotaur's shoulders through the cape as placed ({before:.3})");
        assert!(after < 0.02 * tall, "the minotaur's shoulders through the settled cape: {after:.3} ({before:.3} as placed)");

        let (id, (cs, body)) = (0x7ED8_9DAA, sprite(&lib, 0x7ED8_9DAA));
        let to = Bones::of(&cs);
        let f = Frame::of(&to, &body).unwrap();
        let tall = f.shoulder_y - f.ground;
        let placed_m = placed(&source(&lib, style(2).unwrap()).unwrap(), &to, Some(&f), Vec3::ONE, false).unwrap();
        let settled = model(&lib, Cape { style: 2, color: 0 }, id, &cs).unwrap();
        let (mut top, mut low) = (0.0f32, 0.0f32);
        for (a, b) in placed_m.pos.iter().zip(&settled.pos) {
            let d = Vec3::from(*a).distance(Vec3::from(*b));
            if a[1] > f.shoulder_y - 0.05 * tall { top = top.max(d) } else { low = low.max(d) }
        }
        assert!(top < 0.05 * tall, "the vampire's mantle on the dark elf moved {top:.3} off where the art put it");
        assert!(low > top, "the control: its lower part moves more ({low:.3} against {top:.3})");
    }

    /// The knight's cape (style 1) on a froglok's and a fungusman's bodies,
    /// whose backs come through its collar where a flat top is lifted up off
    /// the shoulders (`settle` fits it out from the body there instead):
    /// settled, the body shows through it in the frames of the walk and the
    /// run it was not fitted in (`checked`) by no more than three quarters of
    /// what it does as placed (the control: as placed, more than a twentieth
    /// of the body's height to the shoulders).
    #[test]
    fn a_froglok_and_a_fungusman_in_the_knights_cape() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let plate = vi::cust::Look { armor: [4; 6], robe: -1, ..Default::default() };
        for id in [0x141B_FE0C, 0x4A4D_88FB] {
            let (cs, body) = sprite(&lib, id);
            let to = Bones::of(&cs);
            let f = Frame::of(&to, &body).unwrap();
            let tall = f.shoulder_y - f.ground;
            let placed_m = placed(&source(&lib, style(1).unwrap()).unwrap(), &to, Some(&f), Vec3::ONE, false).unwrap();
            let settled = model(&lib, Cape { style: 1, color: 0 }, id, &cs).unwrap();
            let worst = |m: &esf::Model| checked().into_iter().map(|(_, a, ms)| poke(&lib, m, id, &plate, a, ms).0).fold(0.0f32, f32::max);
            let (before, after) = (worst(&placed_m), worst(&settled));
            assert!(before > 0.05 * tall, "the control: {id:08X} through the cape as placed ({before:.3})");
            assert!(after < 0.75 * before, "{id:08X} through the settled cape: {after:.3} ({before:.3} as placed)");
        }
    }

    /// SURVEY (ignored, a few minutes): every player body and race body in
    /// every style, plate and plate under a robe, how far it shows through
    /// the cape as placed and as settled at worst over `checked`, and how far
    /// the settle moved the cape.
    #[test]
    #[ignore]
    fn survey_what_shows_through() {
        let Some(lib) = char_lib() else { return };
        let looks = [("plate", vi::cust::Look { armor: [4; 6], robe: -1, ..Default::default() }), ("robe", vi::cust::Look { armor: [4; 6], robe: 1, ..Default::default() })];
        // `CAPE_BODIES=hex,hex` surveys those bodies alone
        let only: Option<Vec<u32>> = std::env::var("CAPE_BODIES").ok().map(|v| v.split(',').map(|h| u32::from_str_radix(h, 16).unwrap()).collect());
        for &id in PLAYERS.iter().chain(RACES).filter(|id| only.as_ref().is_none_or(|o| o.contains(id))) {
            let (cs, body) = sprite(&lib, id);
            let to = Bones::of(&cs);
            let Some(f) = Frame::of(&to, &body) else { continue };
            for s in STYLES {
                let Some(placed) = placed(&source(&lib, s).unwrap(), &to, Some(&f), Vec3::ONE, false) else { continue };
                let Some(settled) = model(&lib, Cape { style: s.id, color: 0 }, id, &cs) else { continue };
                let moved = placed.pos.iter().zip(&settled.pos).map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b))).fold(0.0f32, f32::max);
                let mut line = format!("{id:08X} c{} moved {moved:.3} of {:.2}", s.id, f.shoulder_y - f.ground);
                for (name, look) in &looks {
                    for m in [&placed, &settled] {
                        let w = checked().into_iter().map(|(p, a, ms)| { let (d, at) = poke(&lib, m, id, look, a, ms); (d, format!("{p}{ms}@{at}")) }).fold((0.0f32, String::new()), |w, x| if x.0 > w.0 { x } else { w });
                        line += &format!("  {name} {:.3} {:18}", w.0, w.1);
                    }
                }
                println!("{line}");
            }
        }
    }


    /// The ratman's back leans forward from its hips to its shoulders and on
    /// up its hump to its neck (the owner, 2026-12-07, of a ratman in Dread's
    /// cape, "capes are still messed up, please fix this version so they fit
    /// normally"): in every style its cape over its upper back (from three
    /// quarters of the way from its hips to its shoulders up), which as
    /// placed stood further behind its back, height for height, than on a
    /// man's by more than the most `settle` moves a cape out (`SWAY`'s last)
    /// on average, now lies within that of where it lies on a man
    /// (`to_the_back`, then `settle`, which still moves it out where the body
    /// comes through: the knight's cape from 0.13 to 0.05 of its height, Dread's
    /// from 0.12 to 0.02, Magnus Jaeger's collar round the neck from 0.09 to
    /// 0.07); and its hem, which went a tenth and more of its height into
    /// the ground, is out of it as the ratman stands (`off_the_ground`; the
    /// settle's swing on the tail leaves it within a fiftieth). The control: on a man every
    /// style is as it was (`a_cape_fits_every_player_body_and_the_races`).
    #[test]
    fn a_ratmans_cape_lies_down_its_hunched_back() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let id = 0xBADC_25C9;
        let (cs, body) = sprite(&lib, id);
        let to = Bones::of(&cs);
        let f = Frame::of(&to, &body).unwrap();
        let h = f.shoulder_y - f.ground;
        let back = Back::of(&f, &to, &body).unwrap();
        let hips = to.bind[f.root].y;
        let rest = &palettes(&lib, id)[0];
        let ground = posed_lowest(&body, rest).unwrap();
        for s in STYLES {
            let src = source(&lib, s).unwrap();
            let man = src.behind.as_ref().unwrap();
            // on average over its places from three quarters of the way from
            // the hips to the shoulders up, of the height
            let upper = hips + 0.75 * (f.shoulder_y - hips);
            let off = |m: &esf::Model| {
                let d: Vec<f32> = m.pos.iter().zip(man).filter(|&(p, &w)| p[1] >= upper && w >= 0.0).map(|(p, &w)| (back.at(p[1]) - p[2]) / h - w).collect();
                d.iter().sum::<f32>() / d.len().max(1) as f32
            };
            let (as_placed, fitted) = (placed(&src, &to, Some(&f), Vec3::ONE, false).unwrap(), model(&lib, Cape { style: s.id, color: 0 }, id, &cs).unwrap());
            let (before, after) = (off(&as_placed), off(&fitted));
            eprintln!("style {}: further behind its back than on a man by {before:.3} as placed, {after:.3} fitted", s.id);
            assert!(before > SWAY.2, "the control: style {} stood off its back ({before:.3})", s.id);
            assert!(after < SWAY.2, "style {}: {after:.3} further off its back than on a man ({before:.3} as placed)", s.id);
            let (was, hem) = (posed_lowest(&as_placed, rest).unwrap() - ground, posed_lowest(&fitted, rest).unwrap() - ground);
            assert!(was < -0.1 * h, "the control: style {}'s hem {was:.3} into the ground as placed", s.id);
            assert!(hem > -0.02 * h, "style {}: its hem {hem:.3} over the ground", s.id);
        }
    }

    /// The two role maps send each player skeleton's nodes to nodes of the
    /// other, the cape's bones (pelvis, spine, chest, shoulders, back flaps,
    /// thighs and shins) to the same places' bones within 0.3 (the forty-three's
    /// hips sit lower);
    /// the control: the layouts are told apart by their parents alone.
    #[test]
    fn the_role_maps_join_like_bones() {
        let Some(lib) = char_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let (h, _) = sprite(&lib, 0x70D8_98C6);
        let (e, _) = sprite(&lib, 0xA99C_6B15);
        let (h, e) = (Bones::of(&h), Bones::of(&e));
        assert_eq!((layout_of(&h.parents), layout_of(&e.parents)), (Some(Layout::P40), Some(Layout::P43)));
        assert_eq!(layout_of(&h.parents[..39]), None, "the control");
        for (from, to, map, bones) in [(&h, &e, &ON_43[..], &[0usize, 1, 2, 11, 20, 29, 30, 33, 34, 38, 39][..]), (&e, &h, &ON_40[..], &[0, 2, 3, 10, 21, 32, 33, 36, 37, 41, 42][..])] {
            assert!(map.iter().all(|&j| (j as usize) < to.bind.len()));
            for &b in bones {
                let d = from.bind[b].distance(to.bind[map[b] as usize]);
                assert!(d < 0.3, "{b} -> {}: {d:.2} apart", map[b]);
            }
        }
    }
}
