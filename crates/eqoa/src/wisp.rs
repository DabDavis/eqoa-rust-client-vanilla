//! The Wisp, a race of go-eqoa-server's own (race 31; the owner, 2026-11-09: "lets
//! add a wisp also as a playable race, the armor will form like a human and also
//! the weapons swing like humans. like when humans are invis, but the wisp is inside
//! the helm").
//!
//! A Wisp is a human underneath: its body is a human's of its sex (the character's
//! model, so a PS2 draws a human in its armour), which walks, swings its weapons and
//! emotes with the human's own animations. The server marks it with a race option
//! laid always (`raceopts`: a texture row "wisp" of one step, whose value is the will
//! o' wisp's body, CHAR.ESF 0x8143DC70, the one the world's wisps and orbs of light
//! wear), so every client that asked for the looks knows its Wisps by name, at
//! character select and in the world; a client that does not draw them lays nothing
//! (the value is no texture). Here such a body is drawn as its armour alone, the way
//! CLIENT's invisibility shows only what hangs on a body, but the worn slots kept:
//! the triangles of the palette entries its chest, bracer, gloves, legs and boots
//! slots name, where `ApplyLook` lays armour or a robe on them, and nothing of its
//! skin, face or hair ([`strip`]): not even the skin under the armour, the
//! layers of a worn entry below the slot's (a human's limbs are skin with the
//! armour a layer over it, and the skin showed through the armour's see-through
//! texels: a female Wisp's bosom in a robe, petition 3277). A set the clamp makes bare is bare (the character
//! list sends 0xFF for a slot with nothing on it, the world's channel 0). The wisp
//! hangs where the helm does, at the head's top node, inside any helm, sized to a
//! head ([`mesh`]), an attachment beside the held items and the helm ([`attachment`]:
//! `play::attach` hangs it with them, so a weapon swapped keeps it). With nothing
//! worn it is the wisp floating where a human's head would be, its hands' weapons
//! still swinging. It casts no shadow ([`is`]): the human's would show under the
//! armour.
//!
//! A Wisp makes no footsteps (the owner, 2026-11-11: "wisps shouldnt have footsteps
//! or the sounds of" walking): the sounds its walk, run, turns, falls, landings,
//! strides and swims fire ([`step_sounds`], the CPlayList slots [`STEP_SLOTS`]) are
//! not played ([`Hushed`]), its own and every other player's Wisp, while it is one
//! (a Wisp in a mortal form, a glamour, is drawn and heard as that body). Its
//! swings, casts and hits sound as ever. go-eqoa-server sends a Wisp in its own
//! form with nothing worn (its `entity/wispform.go`): the wisp alone, and its cape.

use esf::Library;
use net::raceopts::{Kind, Look};
use vi::csprite::{CSprite, SoundSink};
use vi::fpu::Ee;
use vi::geom::Matrix44;
use vi::vect::Vect3;

/// The wisp's size, across its widest: inside a human's head (HumanMale's skull is
/// about 0.3 from ear to ear in its bind pose), so a helm closes round it.
pub const HEAD: f32 = 0.26;

/// How far from the helm's node toward the head's the wisp's middle sits: the
/// helm's node is the skull's top, the head's its root, and between them the
/// middle of the head (where a helm's face shows it).
pub const DOWN: f32 = 0.55;

/// The wisp a server's race look carries: the value of a texture part that names a
/// body (a CSprite record) rather than a texture; none for any other look.
pub fn of(lib: &Library, look: &Look) -> Option<u32> {
    look.parts.iter().find(|(k, v, _)| *k == Kind::Texture && is_body(lib, *v)).map(|(_, v, _)| *v)
}

/// The wisp's colour a look carries (the owner, 2026-11-12: "also add color
/// customize to wisp char sel"): a colour part on the wisp's own part
/// (go-eqoa-server's row `wispcolor`, laid on the head entry the wisp is laid on,
/// which a Wisp's body never draws); none for the wisp's own glow.
pub fn colour_of(lib: &Library, look: &Look) -> Option<u32> {
    let (_, _, at) = look.parts.iter().find(|(k, v, _)| *k == Kind::Texture && is_body(lib, *v))?;
    look.parts.iter().find(|(k, v, p)| *k == Kind::Colour && p == at && *v != 0).map(|(_, v, _)| *v)
}

/// Whether `id` is a CSprite record (0x2700) in the library.
fn is_body(lib: &Library, id: u32) -> bool {
    lib.lookup(id as i32).is_some_and(|r| lib.file(r.file).node(r.node).ty == 0x2700)
}

/// The palette entries of the worn slots `look` covers on `cs`: chest, bracer,
/// gloves, legs and boots where `ApplyLook` (by the tables `t`, as `dress_look`
/// lays it) puts a texture, an armour set's or a robe's; a set at or past the
/// tables' limit is clamped to none, as the game draws it.
pub fn worn_entries(lib: &Library, cs: &CSprite<Ee>, look: &vi::cust::Look, t: &vi::cust::Tables) -> Vec<i32> {
    worn_slots(lib, cs, look, t).into_iter().map(|(e, _)| e).collect()
}

/// The worn slots of [`worn_entries`] as the text slots name them: palette
/// entry and the layer the armour or robe is laid on.
pub fn worn_slots(lib: &Library, cs: &CSprite<Ee>, look: &vi::cust::Look, t: &vi::cust::Tables) -> Vec<(i32, i32)> {
    let changes = vi::cust::apply_look_with(cs, look, false, |id| lib.surface(id as i32).is_some(), t);
    (0..5)
        .map(|i| cs.text_slots[i])
        .filter(|&(e, l)| e >= 0 && changes.iter().any(|c| c.entry == e && c.layer == l && c.texture.is_some()))
        .collect()
}

/// The body as a Wisp: only its worn slots' triangles (its armour, a robe), the rest
/// (its skin, face, hair, the bare slots) taken out, and of what is left the
/// layers under the worn slot's layer drawn as nothing. Whether any is left.
///
/// A human's chest, arms and legs are two layers, its skin (layer 0) and the
/// armour or robe over it (layer 1, the layer the text slot names), both drawn
/// alpha-tested: where the armour's texture is see-through the skin showed. On
/// HumanFemale in the robe the Ascended Robe of Intense Heat wears (robe 0) 30
/// of the chest's 500 triangles are see-through at their middle, the bosom, where
/// HumanMale's are 0 of 454 (petition 3277: "skin on the chest area" on a female
/// Wisp in Wisp's Raiment). The skin layer stays (the slots' layer numbers, which
/// the auras and trims read, are kept) with its alpha 0, which the alpha test
/// discards: through the armour's see-through texels the Wisp shows nothing.
pub fn strip(lib: &Library, model: &mut esf::Model, cs: &CSprite<Ee>, look: &vi::cust::Look, t: &vi::cust::Tables) -> bool {
    let keep = worn_slots(lib, cs, look, t);
    model.batches.retain(|b| keep.iter().any(|&(e, _)| e == b.material));
    for b in &mut model.batches {
        let over = keep.iter().filter(|&&(e, _)| e == b.material).map(|&(_, l)| l.max(0) as usize).min().unwrap_or(0);
        for under in b.layers.iter_mut().take(over) {
            under.color[3] = 0;
        }
    }
    !model.batches.is_empty()
}

/// The node the wisp hangs on: the one a helm goes on (NodeIDList slot 8), else the
/// head's (7); -1 none.
pub fn node(cs: &CSprite<Ee>) -> i32 {
    if cs.node_ids[8] >= 0 { cs.node_ids[8] } else { cs.node_ids[7] }
}

/// The wisp's body as a rigid attachment: its mesh as built (the bind pose, in the
/// model's own space), centred on its middle and scaled to [`HEAD`], unskinned.
pub fn mesh(lib: &Library, id: u32) -> Option<esf::Model> {
    let mut m = lib.build_model(lib.lookup(id as i32)?)?;
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &m.pos {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    if m.pos.is_empty() || lo[0] > hi[0] {
        return None;
    }
    let mid: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
    let s = HEAD / (0..3).map(|k| hi[k] - lo[k]).fold(0f32, f32::max).max(1e-3);
    for p in &mut m.pos {
        for k in 0..3 {
            p[k] = (p[k] - mid[k]) * s;
        }
    }
    m.skinned = false;
    m.lod_dists.clear();
    for b in &mut m.batches {
        b.lod = None;
    }
    Some(m)
}

/// The wisp of `race_look` when it is on `body` (the drawn one) and has one.
fn wisp_on(lib: &Library, body: u32, race_look: Option<&Look>) -> Option<u32> {
    race_look.filter(|l| l.body == body).and_then(|l| of(lib, l))
}

/// Whether a character drawn as `body` with `race_look` is a Wisp, which casts
/// no shadow at all (petition 1449, a GM: "The wisp player model should
/// not project a shadow, because people can tell its just an invisible human"):
/// no blob shadow (`shadows::Caster::casts`), and nothing of it in Sun Shadows'
/// or Light Shadows' maps (`render::GpuModel::casts`), neither its armour nor
/// what it holds, its helm, its cape or the wisp. A Wisp under an illusion is
/// drawn as the illusion's body, which casts as any body does.
pub fn is(lib: &Library, body: u32, race_look: Option<&Look>) -> bool {
    wisp_on(lib, body, race_look).is_some()
}

/// A Wisp's body dressed: `model` (the human's, its look laid by the tables `t`)
/// stripped to its armour, when `race_look` (on `body`, the drawn one) has a wisp;
/// else nothing changes. Whether it is a Wisp's.
pub fn dress(lib: &Library, body: u32, model: &mut esf::Model, cs: &CSprite<Ee>, look: &vi::cust::Look, race_look: Option<&Look>, t: &vi::cust::Tables) -> bool {
    if wisp_on(lib, body, race_look).is_none() {
        return false;
    }
    strip(lib, model, cs, look, t);
    true
}

/// A Wisp's wisp, to hang on [`node`] as the helm hangs: its mesh ([`mesh`]) moved
/// from the helm's node toward the head's, in its colour ([`colour_of`]), when
/// `race_look` (on `body`) has one; none for any other body.
pub fn attachment(lib: &Library, body: u32, cs: &CSprite<Ee>, race_look: Option<&Look>) -> Option<(i32, esf::Model)> {
    let w = wisp_on(lib, body, race_look)?;
    let n = node(cs);
    if n < 0 {
        return None;
    }
    let mut m = mesh(lib, w)?;
    if let Some(c) = race_look.and_then(|l| colour_of(lib, l)) {
        crate::raceopts::colour_all(lib, &mut m, c);
    }
    // from the helm's node down toward the head's, in the helm node's own space
    let off = toward_head(cs);
    for p in &mut m.pos {
        *p = (glam::Vec3::from(*p) + off).to_array();
    }
    Some((n, m))
}

/// The handles of a [`Rig`]'s actions start here (`CSprite::action_seq`), so
/// the spell scene tells them from the body's (`spells`' `is_action_complete`):
/// the body's count one a frame from 0 and would take months to reach it.
pub const RIG_ACTIONS: i32 = 1 << 30;

/// A [`Rig`]'s triggers are handed to the spell scene from here (`spells`'
/// `find_trigger`), the body's below.
pub const RIG_TRIGGERS: i32 = 1 << 20;

/// Whether an action a spell plays on a Wisp is its wisp's ([`Rig`]): every
/// action but a weapon's swing (the slots `SetAttackAction` gives,
/// `vi::spell::attack_action`), which a Wisp's hands swing as a human's (the
/// owner, 2026-11-09: "the weapons swing like humans"). Its casts (37 to 39,
/// the most of the disc's), a hit taken (34) and the rest are the wisp's,
/// which plays its own: the will o' wisp's cast is its clip 5 for every cast
/// slot, its flinch clip 6, the rest its idle.
pub fn owns(action: i32) -> bool {
    !matches!(action, 22..=33 | 35 | 36 | 40..=42)
}

/// The will o' wisp's own sprite, a Wisp's (the owner, 2026-12-08: "wisps
/// still cast as if they are a human, not a wisp, please use the existing
/// wisp animations instead"). A Wisp's body is a human's, so the casts a spell
/// played on it were the human's, the wisp in its helm carried through them and
/// the spell's particles at the human's hands. Now the wisp is the will o'
/// wisp's body as the world's wisps are drawn: its sprite (CHAR.ESF 0x8143DC70,
/// its 10 nodes and 7 clips) idles, walks and runs as the body does, a spell's
/// actions but a swing ([`owns`]) play on it rather than on the body, its
/// triggers time the spell, and the spell's particles hang on its nodes (its
/// hands, slots 0 and 1, are its node 7, the rest its root) from the spell's
/// start, but while the body swings a weapon ([`Rig::swing`]: a combat art's
/// glow on the blade). Its model is drawn skinned to it, where [`attachment`]
/// hung it, in the helm.
pub struct Rig {
    pub cs: CSprite<Ee>,
    pub anims: vi::hsprite::AnimScene<Ee>,
    pub rand: vi::csprite::Rand,
    /// The wisp's model's place in the helm node's space: its sprite's own
    /// scale undone, its middle moved to the origin, sized to [`HEAD`], and
    /// moved toward the head ([`attachment`]'s place for it).
    place: Matrix44<Ee>,
    /// Its centre transform as last posed ([`Rig::pose`]), in the world:
    /// what its nodes are under.
    pub centre: Matrix44<Ee>,
    /// The body's swing the spell scene played last (its action's handle),
    /// while it plays: the triggers and the slots a spell reads are the
    /// body's then, else the wisp's ([`Rig::wisps`]).
    pub swing: Option<i32>,
}

/// A Wisp's [`Rig`], when `race_look` (on `body`, `cs` its sprite) has a wisp
/// the disc has: the will o' wisp's sprite loaded and idling at `time`.
pub fn rig(lib: &Library, body: u32, cs: &CSprite<Ee>, race_look: Option<&Look>, time: i64) -> Option<Rig> {
    let w = wisp_on(lib, body, race_look)?;
    let r = lib.lookup(w as i32)?;
    let mut anims = vi::hsprite::AnimScene { time, ..Default::default() };
    let mut rand = vi::csprite::Rand(1);
    let mut wcs = vi::character::load_csprite(lib, r, &mut anims, &mut vi::character::AnimCache::new(), &mut rand)?;
    wcs.action_seq = RIG_ACTIONS;
    wcs.set_locomotion(0, &anims, &mut rand);
    let (lo, hi) = bounds(&lib.build_model(r)?)?;
    let mid: [f32; 3] = std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5);
    let s = HEAD / (0..3).map(|k| hi[k] - lo[k]).fold(0f32, f32::max).max(1e-3);
    let off = toward_head(cs);
    let f = vi::fpu::F::<Ee>::new;
    let ds = wcs.h.default_scale.0;
    let place = [
        Matrix44::scale(f(1.0 / if ds.abs() > 1e-6 { ds } else { 1.0 })),
        Matrix44::translate(&Vect3::new(f(-mid[0]), f(-mid[1]), f(-mid[2]))),
        Matrix44::scale(f(s)),
        Matrix44::translate(&Vect3::new(f(off.x), f(off.y), f(off.z))),
    ]
    .iter()
    .fold(Matrix44::identity(), |a, m| Matrix44::mul(&a, m));
    Some(Rig { cs: wcs, anims, rand, place, centre: Matrix44::identity(), swing: None })
}

/// The wisp's model for its [`Rig`]: as built (its bind pose, skinned to the
/// rig's nodes), in its colour ([`colour_of`]); its place is the rig's, given
/// as the instance ([`Rig::pose`]). On the node [`attachment`] hangs it on.
pub fn rigged_attachment(lib: &Library, body: u32, cs: &CSprite<Ee>, race_look: Option<&Look>) -> Option<(i32, esf::Model)> {
    let w = wisp_on(lib, body, race_look)?;
    let n = node(cs);
    if n < 0 {
        return None;
    }
    let mut m = lib.build_model(lib.lookup(w as i32)?)?;
    bounds(&m)?;
    m.lod_dists.clear();
    for b in &mut m.batches {
        b.lod = None;
    }
    if let Some(c) = race_look.and_then(|l| colour_of(lib, l)) {
        crate::raceopts::colour_all(lib, &mut m, c);
    }
    Some((n, m))
}

impl Rig {
    /// A frame: the wisp moves as the body does (its idle, walk, run, fall,
    /// death, as the body's lower layer plays; an action of the body's, a
    /// swing, leaves it idling), an action of its own playing on over that
    /// ([`CSprite::set_locomotion`]'s ranks); posed at `time` in the body's
    /// helm (`centre` the body's centre transform this frame, its nodes
    /// posed). Its instance matrix and palette to draw its model with; none
    /// for a body with no helm or head node.
    pub fn pose(&mut self, body: &CSprite<Ee>, centre: &Matrix44<Ee>, time: i64) -> Option<([[f32; 4]; 4], Vec<[[f32; 4]; 4]>)> {
        let n = usize::try_from(node(body)).ok()?;
        let helm = Matrix44::mul(&body.h.nodes.get(n)?.world, centre);
        self.anims.time = time;
        if self.swing.is_some_and(|h| body.is_action_complete(h)) {
            self.swing = None;
        }
        let moving = body.cur[0].anim;
        let loco = if body.dead { 14 } else if (0..=18).contains(&moving) && moving != 15 { moving } else { 0 };
        self.cs.set_locomotion(loco, &self.anims, &mut self.rand);
        self.cs.h.process(0, &self.anims);
        self.centre = self.cs.h.calc_trans_about_center(&Matrix44::mul(&self.place, &helm), &self.anims);
        self.cs.h.set_blend_matrices();
        Some((self.centre.to_cols(), self.cs.h.blend.iter().map(|m| m.to_cols()).collect()))
    }

    /// Whether a spell's slots and triggers are the wisp's: but while the
    /// body swings ([`Rig::swing`]).
    pub fn wisps(&self) -> bool {
        self.swing.is_none()
    }

    /// Where a spell's slot is on the wisp (`CalcSlotWorldTransform` on its
    /// sprite): `under` (the body's centre transform: the spell's scale and
    /// way, as on the body) moved to the slot's node on the wisp as last
    /// posed; none for a slot the wisp has no node for.
    pub fn slot(&self, slot: i32, under: &Matrix44<Ee>) -> Option<Matrix44<Ee>> {
        let n = usize::try_from(*self.cs.node_ids.get(usize::try_from(slot).ok()?)?).ok()?;
        let at = Matrix44::mul(&self.cs.h.nodes.get(n)?.world, &self.centre).m[3];
        let mut m = *under;
        m.m[3] = at;
        Some(m)
    }
}

/// A model's bounds in its own space; none for an empty one.
fn bounds(m: &esf::Model) -> Option<([f32; 3], [f32; 3])> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &m.pos {
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (!m.pos.is_empty() && lo[0] <= hi[0]).then_some((lo, hi))
}

/// From the helm's node toward the head's ([`DOWN`] of the way), in the helm
/// node's own space; nothing on a body whose wisp hangs on its head's node.
fn toward_head(cs: &CSprite<Ee>) -> glam::Vec3 {
    let at = |i: i32| usize::try_from(i).ok().and_then(|i| cs.h.nodes.get(i)).map(|n| glam::Mat4::from_cols_array_2d(&n.inv_bind_world.to_cols()));
    if node(cs) == cs.node_ids[8]
        && let (Some(helm), Some(head)) = (at(cs.node_ids[8]), at(cs.node_ids[7]))
    {
        helm.transform_point3(head.inverse().w_axis.truncate()) * DOWN
    } else {
        glam::Vec3::ZERO
    }
}

/// The CPlayList slots of a body's moving (`anim-slot-semantics`): 1 walk, 2 walk
/// back, 3 run, 4 and 5 (the turns), 6 fall, 7 landing, 8 and 9, 10 and 11 the
/// strides, 12 and 13 swims.
pub const STEP_SLOTS: std::ops::RangeInclusive<usize> = 1..=13;

/// The sounds a body's moving fires, its footsteps: its [`STEP_SLOTS`]' entries'
/// sounds, wherever else they fire (the human's step, 0x4F6D_B580, is its walk's,
/// its turns' and strides', and its idle's, special idles' and emotes' shuffles
/// too; its run's and swim's are theirs alone; none is a swing's).
pub fn step_sounds(cs: &CSprite<Ee>) -> Vec<u32> {
    let mut steps: Vec<u32> = STEP_SLOTS.flat_map(|i| cs.entries[i].sound).filter(|&s| s != 0).collect();
    steps.sort_unstable();
    steps.dedup();
    steps
}

/// A sound device that plays none of `quiet` (a Wisp's [`step_sounds`]): such a
/// play is refused as a device with no voice free refuses it (below 0), and the
/// trigger is spent as ever; everything else goes to `inner`.
pub struct Hushed<'a> {
    pub inner: &'a mut dyn SoundSink,
    pub quiet: Vec<u32>,
}

impl SoundSink for Hushed<'_> {
    fn play(&mut self, sound: u32) -> i32 {
        if self.quiet.contains(&sound) { -1 } else { self.inner.play(sound) }
    }
    fn stop(&mut self, h: i32) {
        self.inner.stop(h)
    }
    fn is_playing(&mut self, h: i32) -> bool {
        self.inner.is_playing(h)
    }
    fn set_volume(&mut self, h: i32, v: f32) {
        self.inner.set_volume(h, v)
    }
    fn set_pan(&mut self, h: i32, p: f32) {
        self.inner.set_pan(h, p)
    }
    fn set_pitch(&mut self, h: i32, p: i32) {
        self.inner.set_pitch(h, p)
    }
    fn rand(&mut self) -> i32 {
        self.inner.rand()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::raceopts::Part;
    use vi::character::{AnimCache, load_csprite};
    use vi::csprite::Rand;

    const HUMAN: u32 = 0x70D8_98C6;
    const WISP: u32 = 0x8143_DC70;

    fn disc_lib() -> Option<Library> {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso");
        let mut iso = iso::Iso::open(&p).ok()?;
        let mut lib = Library::new();
        for f in crate::dressview::FILES {
            lib.add(*f, esf::Container::open(iso.read(f).ok()?).ok()?);
        }
        Some(lib)
    }

    fn human(lib: &Library) -> (esf::Model, CSprite<Ee>) {
        let r = lib.lookup(HUMAN as i32).unwrap();
        let cs = load_csprite(lib, r, &mut vi::hsprite::AnimScene::default(), &mut AnimCache::new(), &mut Rand(1)).unwrap();
        (lib.build_model(r).unwrap(), cs)
    }

    fn look(body: u32, value: u32) -> Look {
        Look { body, parts: vec![(Kind::Texture, value, Part { entries: vec![2], rects: vec![] })] }
    }

    /// On the disc: a look whose texture part names the will o' wisp's body is a
    /// Wisp's, one naming a texture (a hair) is not; a Wisp in plate keeps only its
    /// five worn slots' triangles (none of its head, its hair or its bare skin), in a
    /// chest alone only the chest's, in a robe its chest's and legs', bare nothing,
    /// and bare too as the character list sends bare (0xFF a slot) and with a set
    /// the clamp makes none (9 on retail's tables); the wisp is a rigid model a head
    /// across, centred, on the helm's node. The control: a human's own look (no wisp)
    /// leaves the body as it was.
    #[test]
    fn a_wisp_is_its_armour_and_the_wisp_in_the_helm() {
        let Some(lib) = disc_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        assert_eq!(of(&lib, &look(HUMAN, WISP)), Some(WISP));
        assert_eq!(of(&lib, &look(HUMAN, 0x98F8_6489)), None, "a hair's texture is no wisp");
        let (built, cs) = human(&lib);
        let plate = vi::cust::Look { armor: [4; 6], robe: -1, ..Default::default() };
        let mut m = built.clone();
        let t = vi::cust::Tables::retail();
        assert!(dress(&lib, HUMAN, &mut m, &cs, &plate, Some(&look(HUMAN, WISP)), &t), "a Wisp's");
        let (n, w) = attachment(&lib, HUMAN, &cs, Some(&look(HUMAN, WISP))).expect("a wisp");
        assert_eq!(n, cs.node_ids[8], "the helm's node");
        let slots: Vec<i32> = (0..5).map(|i| cs.text_slots[i].0).collect();
        assert!(!m.batches.is_empty() && m.batches.iter().all(|b| slots.contains(&b.material)), "the worn slots only");
        assert!(m.batches.len() < built.batches.len(), "the head, hair and skin taken out");
        let mut chest = built.clone();
        assert!(strip(&lib, &mut chest, &cs, &vi::cust::Look { armor: [4, 0, 0, 0, 0, 0], robe: -1, ..Default::default() }, &t));
        assert!(chest.batches.iter().all(|b| b.material == cs.text_slots[0].0));
        let mut robed = built.clone();
        assert!(strip(&lib, &mut robed, &cs, &vi::cust::Look { robe: 1, ..Default::default() }, &t));
        let halves = [cs.text_slots[0].0, cs.text_slots[3].0];
        assert!(robed.batches.iter().all(|b| halves.contains(&b.material)) && halves.iter().all(|e| robed.batches.iter().any(|b| b.material == *e)), "a robe: its chest and legs");
        for (what, bare_look) in [
            ("bare", vi::cust::Look { robe: -1, ..Default::default() }),
            ("bare as the character list sends it", vi::cust::Look { armor: [0xFF; 6], robe: -1, ..Default::default() }),
            ("a set the clamp makes none", vi::cust::Look { armor: [9; 6], robe: -1, ..Default::default() }),
        ] {
            let mut bare = built.clone();
            assert!(!strip(&lib, &mut bare, &cs, &bare_look, &t), "{what}: nothing but the wisp");
        }
        assert!(!w.skinned && !w.pos.is_empty());
        let (lo, hi) = w.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))));
        let across = (0..3).map(|k| hi[k] - lo[k]).fold(0f32, f32::max);
        assert!((across - HEAD).abs() < 1e-3, "{across} across");
        let mid = glam::Vec3::from_array(std::array::from_fn(|k| (lo[k] + hi[k]) * 0.5));
        assert!(mid.length() > 0.02 && mid.length() < 0.3, "its middle below the helm node, toward the head: {mid}");
        // the control: no wisp in the look, the body as it was
        let mut plain = built.clone();
        assert!(!dress(&lib, HUMAN, &mut plain, &cs, &plate, Some(&look(HUMAN, 0x98F8_6489)), &t));
        assert!(attachment(&lib, HUMAN, &cs, Some(&look(HUMAN, 0x98F8_6489))).is_none());
        assert_eq!(format!("{:?}", plain.batches), format!("{:?}", built.batches));
        assert!(!dress(&lib, HUMAN, &mut plain, &cs, &plate, Some(&look(0x1234, WISP)), &t), "a look on another body");
        assert!(attachment(&lib, HUMAN, &cs, Some(&look(0x1234, WISP))).is_none(), "a look on another body");
        assert_eq!(format!("{:?}", plain.batches), format!("{:?}", built.batches));
    }

    /// On the disc (the owner, 2026-12-08: "use the existing wisp animations
    /// instead"): a Wisp's [`Rig`] is the will o' wisp's sprite, every cast
    /// slot its cast (clip 5), its hands one node; a cast on it plays that
    /// clip and moves the wisp, which stays in the helm of the body idling
    /// under it. What a spell plays on a Wisp is its wisp's but a swing
    /// ([`owns`]). The controls: the same frames uncast leave the wisp as it
    /// idles, and a look with no wisp has no rig.
    #[test]
    fn a_wisp_casts_with_the_will_o_wisps_own_cast() {
        let Some(lib) = disc_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        assert!([34, 37, 38, 39, 50, 56].into_iter().all(owns), "a hit, the casts, the rest");
        assert!([22, 23, 25, 26, 29, 33, 35, 36, 41, 42].into_iter().all(|a| !owns(a)), "the swings");
        let wl = look(HUMAN, WISP);
        let run = |cast: bool| -> Vec<Vec<[[f32; 4]; 4]>> {
            let mut anims = vi::hsprite::AnimScene::<Ee>::default();
            let mut rand = Rand(1);
            let mut body = load_csprite(&lib, lib.lookup(HUMAN as i32).unwrap(), &mut anims, &mut AnimCache::new(), &mut rand).unwrap();
            let mut rig = rig(&lib, HUMAN, &body, Some(&wl), 0).expect("a rig");
            assert!((22..=44).chain(50..=53).filter(|&i| i != 34).all(|i| rig.cs.entries[i].animation[0] == 5), "the wisp's cast for every cast slot");
            assert_eq!(rig.cs.node_ids[0], rig.cs.node_ids[1], "its hands one node");
            let (mut frames, mut lunge, mut rest) = (Vec::new(), 0f32, None);
            for t in (0..3000i64).step_by(33) {
                anims.time = t;
                body.set_locomotion(0, &anims, &mut rand);
                body.h.process(0, &anims);
                let c = body.h.calc_trans_about_center(&Matrix44::identity(), &anims);
                if cast && t == 495 {
                    rig.cs.set_action(39, &rig.anims, &mut rig.rand);
                }
                let (_, palette) = rig.pose(&body, &c, t).expect("posed");
                let helm = Matrix44::mul(&body.h.nodes[node(&body) as usize].world, &c).m[3].xyz();
                let at = rig.slot(3, &c).unwrap().m[3].xyz();
                // in the helm, but for its cast's lunge: the will o' wisp's
                // cast draws back, darts ahead about four wisps' width (about
                // 1 at a head's size) and comes back; its idle bobs a tenth
                let off = glam::Vec3::new((at.x - helm.x).0, (at.y - helm.y).0, (at.z - helm.z).0);
                let rest = *rest.get_or_insert(off);
                assert!(rest.length() < 0.2, "the wisp in the helm: {rest}");
                let away = (off - rest).length();
                assert!(away < 0.1 || (cast && (495..2500).contains(&t) && away < 1.2), "{t}: the wisp in the helm: {away} {at:?} {helm:?}");
                lunge = lunge.max(away);
                assert!(t < 495 || !cast || t > 1500 || rig.cs.cur[0].anim == 39, "{t}: casting");
                assert!(body.cur[0].anim == 0 || body.cur[0].anim == 17, "{t}: the body idles: {}", body.cur[0].anim);
                frames.push(palette);
            }
            assert!(!cast || lunge > 0.2, "the cast's lunge: {lunge}");
            eprintln!("cast {cast}: the wisp's farthest from its rest {lunge}");
            frames
        };
        let (cast, idle) = (run(true), run(false));
        let moved = |i: usize| cast[i].iter().zip(&idle[i]).flat_map(|(a, b)| a.iter().flatten().zip(b.iter().flatten())).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
        assert!((0..15).all(|i| moved(i) < 1e-6), "the same before the cast");
        assert!((16..45).any(|i| moved(i) > 0.05), "the cast moves the wisp: {:?}", (16..45).map(moved).collect::<Vec<_>>());
        let (_, cs) = human(&lib);
        assert!(rig(&lib, HUMAN, &cs, Some(&look(HUMAN, 0x98F8_6489)), 0).is_none(), "the control: no wisp, no rig");
    }

    /// On the disc (petition 3277): a female Wisp in a robe shows nothing of its
    /// skin through the robe. HumanFemale's chest in robe 0 is its skin (layer
    /// 0) under the robe (layer 1), and the robe is see-through on some of its
    /// triangles (the bosom), so the skin showed there; stripped, every worn
    /// entry's layers under its slot's are alpha 0 (the alpha test draws
    /// nothing) and the slot's own layer and the layer count are as they were
    /// (the auras and trims read the slot's layer). A one-layer slot (her
    /// boots, laid on layer 0) is untouched. The control: HumanMale in the
    /// same robe has no see-through chest triangle, and a human's own body
    /// (no wisp) keeps its skin.
    #[test]
    fn a_female_wisp_shows_no_skin_through_her_robe() {
        let Some(lib) = disc_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        const HUMAN_FEMALE: u32 = 0x0D53_7335;
        let t = vi::cust::Tables::retail();
        let robed = vi::cust::Look { armor: [1; 6], robe: 0, ..Default::default() };
        let body = |id: u32| {
            let r = lib.lookup(id as i32).unwrap();
            let cs = load_csprite(&lib, r, &mut vi::hsprite::AnimScene::default(), &mut AnimCache::new(), &mut Rand(1)).unwrap();
            let mut m = lib.build_model(r).unwrap();
            crate::play::dress_look(&lib, id as i32, &mut m, &cs, &robed, false, &t, false);
            (m, cs)
        };
        // the chest's triangles whose slot layer is see-through at the middle
        let see_through = |m: &esf::Model, cs: &CSprite<Ee>| {
            let (ce, cl) = cs.text_slots[0];
            let l = m.batches.iter().find(|b| b.material == ce).unwrap().layers[cl as usize].clone();
            let im = lib.surface(l.texture).and_then(|(c, s)| s.decode(&c.data)).unwrap();
            m.batches
                .iter()
                .filter(|b| b.material == ce)
                .flat_map(|b| b.indices.chunks_exact(3))
                .filter(|tri| {
                    let uv = tri.iter().map(|&v| l.apply_uv(m.uv[v as usize])).fold([0f32; 2], |a, p| [a[0] + p[0] / 3.0, a[1] + p[1] / 3.0]);
                    let (x, y) = ((uv[0].rem_euclid(1.0) * im.width as f32) as usize % im.width as usize, (uv[1].rem_euclid(1.0) * im.height as f32) as usize % im.height as usize);
                    im.rgba[(y * im.width as usize + x) * 4 + 3] < 128
                })
                .count()
        };
        let (female, fcs) = body(HUMAN_FEMALE);
        let (male, mcs) = body(HUMAN);
        assert!(see_through(&female, &fcs) > 0, "her robe is see-through on her chest");
        assert_eq!(see_through(&male, &mcs), 0, "the control: his is not");
        let (ce, cl) = fcs.text_slots[0];
        assert_eq!(cl, 1, "her chest's robe is a layer over her skin");
        let skin = female.batches.iter().find(|b| b.material == ce).unwrap().layers[0].clone();
        assert!(skin.color[3] > 0 && skin.texture != 0, "the skin drawn, before");
        let mut stripped = female.clone();
        assert!(dress(&lib, HUMAN_FEMALE, &mut stripped, &fcs, &robed, Some(&look(HUMAN_FEMALE, WISP)), &t));
        let slots = worn_slots(&lib, &fcs, &robed, &t);
        assert!(slots.contains(&(ce, 1)), "{slots:?}");
        for b in &stripped.batches {
            let was = female.batches.iter().find(|o| o.material == b.material && o.indices == b.indices).unwrap();
            assert_eq!(b.layers.len(), was.layers.len(), "the layers kept");
            let over = slots.iter().filter(|s| s.0 == b.material).map(|s| s.1 as usize).min().unwrap();
            for (i, (l, w)) in b.layers.iter().zip(&was.layers).enumerate() {
                if i < over {
                    assert_eq!(l.color[3], 0, "entry {} layer {i}: the skin under the armour drawn as nothing", b.material);
                } else {
                    assert_eq!(format!("{l:?}"), format!("{w:?}"), "entry {} layer {i}: the armour as it was", b.material);
                }
            }
        }
        let boots = fcs.text_slots[4];
        assert_eq!(boots.1, 0);
        assert!(stripped.batches.iter().filter(|b| b.material == boots.0).all(|b| b.layers[0].color[3] > 0), "her boots, one layer, as they were");
        // the control: a human's own body, no wisp, keeps its skin
        let mut plain = female.clone();
        assert!(!dress(&lib, HUMAN_FEMALE, &mut plain, &fcs, &robed, Some(&look(HUMAN_FEMALE, 0x98F8_6489)), &t));
        assert_eq!(plain.batches.iter().find(|b| b.material == ce).unwrap().layers[0].color, skin.color);
    }

    /// On the disc: a colour part on the wisp's own part is the wisp's colour
    /// (`colour_of`), and the wisp hangs in it: its layers' textures recoloured
    /// (or their colours), the same mesh. The controls: the wisp alone (its own
    /// glow), a colour on another part, and a colour of 0 (Natural) leave it as
    /// it was; a look with no wisp has no colour.
    #[test]
    fn a_wisp_in_its_colour() {
        let Some(lib) = disc_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let (_, cs) = human(&lib);
        let at = Part { entries: vec![2], rects: vec![] };
        let gold = (48 * 256 / 360) << 16 | 217 << 8 | 154 | 1 << 24;
        let with = |parts: Vec<(Kind, u32, Part)>| Look { body: HUMAN, parts };
        let plain = with(vec![(Kind::Texture, WISP, at.clone())]);
        let coloured = with(vec![(Kind::Texture, WISP, at.clone()), (Kind::Colour, gold, at.clone())]);
        assert_eq!(colour_of(&lib, &plain), None);
        assert_eq!(colour_of(&lib, &coloured), Some(gold));
        assert_eq!(colour_of(&lib, &with(vec![(Kind::Colour, gold, at.clone())])), None, "no wisp, no colour");
        let layers = |l: &Look| attachment(&lib, HUMAN, &cs, Some(l)).map(|(_, m)| (m.pos.len(), m.batches.iter().flat_map(|b| b.layers.iter().map(|l| (l.texture, l.color))).collect::<Vec<_>>())).unwrap();
        let (n0, own) = layers(&plain);
        let (n1, gilt) = layers(&coloured);
        assert_eq!(n0, n1, "the same mesh");
        assert_ne!(own, gilt, "in its colour");
        let elsewhere = with(vec![(Kind::Texture, WISP, at.clone()), (Kind::Colour, gold, Part { entries: vec![3], rects: vec![] })]);
        assert_eq!(layers(&elsewhere).1, own, "the control: a colour on another part");
        let natural = with(vec![(Kind::Texture, WISP, at.clone()), (Kind::Colour, 0, at)]);
        assert_eq!(layers(&natural).1, own, "the control: Natural");
    }

    /// A sound device that records what it was asked to play.
    #[derive(Default)]
    struct Heard(Vec<u32>);

    impl SoundSink for Heard {
        fn play(&mut self, sound: u32) -> i32 {
            self.0.push(sound);
            self.0.len() as i32
        }
        fn stop(&mut self, _: i32) {}
        fn is_playing(&mut self, _: i32) -> bool {
            false
        }
        fn set_volume(&mut self, _: i32, _: f32) {}
        fn set_pan(&mut self, _: i32, _: f32) {}
        fn set_pitch(&mut self, _: i32, _: i32) {}
        fn rand(&mut self) -> i32 {
            7
        }
    }

    /// On the disc: the human's walk, run and swim fire their sounds (the step
    /// also its idle's shuffle), which a Wisp (`Hushed`) does not play, and none is
    /// an attack's; its swings' sounds it plays, and the rand stream
    /// goes on as ever. The control: the sink unhushed plays the footsteps.
    #[test]
    fn a_wisp_makes_no_footsteps() {
        let Some(lib) = disc_lib() else {
            eprintln!("SKIP: no run/eqoa.iso");
            return;
        };
        let (_, cs) = human(&lib);
        let steps = step_sounds(&cs);
        assert!(!steps.is_empty(), "the human's moving has sounds: {:?}", (1..=3).map(|i| cs.entries[i].sound).collect::<Vec<_>>());
        assert_eq!(steps, vec![0x2AC3_235B, 0x4F6D_B580, 0x6565_6A36], "the human's step, swim and run");
        for s in &steps {
            assert!((22..45).all(|i| !cs.entries[i].sound.contains(s)), "{s:#x} is no attack's");
        }
        let walk = cs.entries[1].sound.into_iter().chain(cs.entries[3].sound).find(|&s| s != 0).expect("a walk's or run's sound");
        let swing = (14..66).flat_map(|i| cs.entries[i].sound).find(|s| *s != 0 && !steps.contains(s)).expect("a sound of another slot");
        let mut heard = Heard::default();
        let mut hushed = Hushed { inner: &mut heard, quiet: steps.clone() };
        assert_eq!(hushed.play(walk), -1, "a footstep refused");
        assert!(hushed.play(swing) >= 0, "a swing played");
        assert_eq!(hushed.rand(), 7);
        assert_eq!(heard.0, vec![swing]);
        // the control
        let mut plain = Heard::default();
        assert!(plain.play(walk) >= 0 && plain.0 == vec![walk]);
    }
}
