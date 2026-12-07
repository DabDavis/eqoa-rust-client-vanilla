//! A pet's dyes as this client draws them (the server owner, 2026-11-16:
//! a player's drachnid pet should "have 2 different color areas that can be
//! changed like armor dye (will be a template for pet color dye)"; `net::petdye`
//! has the message, go-eqoa-server's `entity/petdyes.go` the tables and its
//! Pet Groomers the dyeing).
//!
//! The server says, by the id this client knows each by, which pets in view
//! are dyed: the body the dyes are for, a colour for each of its two areas and
//! which of the body's palette materials are area 2 (every other area 1). A
//! creature of that id in that body is built with each batch's layer colours
//! times its area's colour ([`apply`]), as an NPC's body tint multiplies the
//! whole body (`npctint::apply`, whose multipliers it uses): the colour the
//! strip programs modulate each texel by, so each area is darker or shifted in
//! hue under the game's own light and fog. An area of colour 0 keeps its own
//! colours; a creature not in the set, or in another body than the dyes' (a
//! pet summoned anew in another look), is drawn exactly as before.
//!
//! One set a thread, as `npctint`'s: a new set replaces the last whole, and a
//! creature made in other dyes than its id's now is made again (`play::apply`).

use std::cell::RefCell;
use std::collections::HashMap;

pub use net::petdye::PetDye;

thread_local! {
    static DYES: RefCell<HashMap<u32, PetDye>> = RefCell::default();
    /// The dyers' colour picker's preview (`dyeplay`): a pet's dyes while
    /// its colour is picked, over the server's.
    static PREVIEW: RefCell<Option<(u32, PetDye)>> = const { RefCell::new(None) };
}

/// The picker's preview of a pet's dyes (by its id), or none.
pub fn preview(p: Option<(u32, PetDye)>) {
    PREVIEW.with_borrow_mut(|v| *v = p);
}

/// The dyed pets the server sent (`net::session::OP_PET_DYES`), by id: the
/// whole set, the last one standing.
pub fn set(dyes: Vec<(u32, PetDye)>) {
    DYES.with_borrow_mut(|d| *d = dyes.into_iter().filter(|(_, p)| p.area != [0, 0]).collect());
}

/// The dyes the creature of this id is drawn in while in body `look`, if any.
pub fn of(id: u32, look: u32) -> Option<PetDye> {
    if let Some(p) = PREVIEW.with_borrow(|v| v.filter(|(i, p)| *i == id && p.look == look)) {
        return Some(p.1);
    }
    DYES.with_borrow(|d| if d.is_empty() { None } else { d.get(&id).copied().filter(|p| p.look == look) })
}

/// `model` in dyes `d`: each batch's layer colours' red, green and blue times
/// its area's colour (`npctint::multipliers`: as much of it as its alpha
/// says), rounded, their alpha kept; an area of colour 0 (or one that changes
/// nothing) left as it is, and a batch with no layer too.
pub fn apply(model: &mut esf::Model, d: PetDye) {
    let m = d.area.map(|c| if c == 0 { [255; 3] } else { crate::npctint::multipliers(c) });
    if m == [[255; 3]; 2] {
        return;
    }
    for b in model.batches.iter_mut() {
        let m = m[d.area_of(b.material)];
        if m == [255; 3] {
            continue;
        }
        for l in b.layers.iter_mut() {
            for (v, m) in l.color.iter_mut().zip(m) {
                *v = ((*v as u32 * m + 127) / 255) as u8;
            }
        }
    }
}

/// The least a dyed pet's particles' colour keeps of its largest channel
/// (`particle_tint`): a darker dye is lifted to it, its hue kept.
pub const PARTICLE_LEAST: u32 = 72;

/// Whether a body is drawn by its particles alone (Heirloom petition 3837:
/// "pet dye doesn't appear to be working on Red Swarming Death"): it
/// carries emitters of its own (`emitters`, `particles::part_emitters`) and
/// no opaque surface (no batch whose first layer is opaque, blend 0): its
/// mesh none, or only a blended one. Of the disc's bodies, two: the Red
/// Swarming Death (0x6E5E0E2A, a faint alpha-blended shape under its nine
/// swarms) and the insect swarm (0x3670482D, no mesh). A dye on such a body's
/// layers changes next to nothing of what is seen. The control: a body with
/// a solid surface keeps its particles as they are, dyed or not.
pub fn particles_only(model: &esf::Model, emitters: usize) -> bool {
    emitters > 0 && !model.batches.iter().any(|b| b.layers.first().is_some_and(|l| l.blend == 0))
}

/// The colour a dyed body drawn by its particles alone ([`particles_only`])
/// draws them in (`particles::InHand::tint`: each particle in its hue at its
/// own brightness, `aura::recolor_quads`): the area the Pet Groomer dyes on
/// such a body (it wears no clothing, so by the rule its one area is area 2,
/// on a body of a `petdyeareas` row area 1), else the other; as much of the
/// colour as its alpha says (`npctint::multipliers`). A row of two areas (a
/// mask) is the particles' area 1 alone, its mask's batches area 2: the Red
/// Swarming Death's row names its cloud and its face and hands (its one
/// glowing batch), each dyed on its own, so a dye on the face alone leaves
/// the cloud its own red. A colour darker than `PARTICLE_LEAST` is lifted to
/// it, its hue kept: the particles light what is behind them, and a black one
/// would put the pet out. None for dyes that change nothing.
pub fn particle_tint(d: PetDye) -> Option<[u8; 3]> {
    let order: &[usize] = if d.rule {
        &[1, 0]
    } else if d.mask != 0 {
        &[0]
    } else {
        &[0, 1]
    };
    let c = order.iter().map(|&i| d.area[i]).find(|&c| c != 0 && crate::npctint::changes(c))?;
    particle_rgb(c)
}

/// A dye 0xRRGGBBAA as a body drawn by its particles alone wears it
/// ([`particle_tint`], [`apply_particle_body`]): as much of it as its alpha
/// says, lifted to `PARTICLE_LEAST` when darker, its hue kept. None for 0 or
/// a dye that changes nothing.
fn particle_rgb(c: u32) -> Option<[u8; 3]> {
    if c == 0 || !crate::npctint::changes(c) {
        return None;
    }
    let m = crate::npctint::multipliers(c);
    let hi = m.into_iter().max().unwrap_or(0);
    let m = if hi >= PARTICLE_LEAST {
        m
    } else if hi == 0 {
        [PARTICLE_LEAST; 3]
    } else {
        m.map(|v| (v * PARTICLE_LEAST + hi / 2) / hi)
    };
    Some(m.map(|v| v.min(255) as u8))
}

/// The recolour (`render::recolor::DYE`) that draws a texture in colour `c`
/// as `aura::glow` draws a particle in it: `c`'s hue and saturation, each
/// texel's own lightness times how much of a colour `c` is (a full colour
/// keeps all of it, a grey its own lightness's share: black puts it out).
pub fn glow_recolor(c: [u8; 3]) -> u32 {
    let f = c.map(|v| v as f32 / 255.0);
    let (h, s, _) = render::recolor::hsl_of(f);
    let (hi, lo) = (f[0].max(f[1]).max(f[2]), f[0].min(f[1]).min(f[2]));
    let sat = if hi > 0.0 { (hi - lo) / hi } else { 0.0 };
    let keep = sat + (1.0 - sat) * hi;
    let byte = |v: f32| v.round().clamp(0.0, 255.0) as u32;
    render::recolor::DYE << 24 | (byte(h * 256.0) & 0xFF) << 16 | byte(s * 255.0) << 8 | byte(keep * 128.0)
}

/// `model`, a body drawn by its particles alone ([`particles_only`]), in dyes
/// `d`: each batch of a dyed area in that area's colour as its particles take
/// theirs ([`particle_rgb`], [`glow_recolor`]: the dye's hue at each texel's
/// own brightness), its layers' colours made grey at their own brightness so
/// the dye is the whole of their hue, their alpha kept. A multiply would put
/// it out: the Red Swarming Death's face and hands (its one batch, an
/// additive glow) are a dark brown texture that a blue dye leaves black. By
/// the rule (a body of no clothing) every batch is area 2; by a row, its
/// mask's are area 2 and the rest area 1 (the swarm's row: the cloud area 1,
/// its face and hands, material 0, area 2). An undyed area keeps its own.
/// `taken` is what a recoloured name must not be (a library's lookup).
pub fn apply_particle_body(model: &mut esf::Model, d: PetDye, taken: &dyn Fn(i32) -> bool) {
    for b in model.batches.iter_mut() {
        let area = if d.rule { 1 } else { d.area_of(b.material) };
        let Some(c) = particle_rgb(d.area[area]) else { continue };
        let r = glow_recolor(c);
        for l in b.layers.iter_mut() {
            l.texture = render::recolor::recolored(l.texture, r, taken);
            let hi = l.color[0].max(l.color[1]).max(l.color[2]);
            l.color = [hi, hi, hi, l.color[3]];
        }
    }
}

/// How much of texture `tex` is clothing, by the rule (go-eqoa-server's
/// layout 2, [`PetDye::rule`]): an armour set's or robe's texture all of it
/// (`vi::cust::is_garment`), a pet texture's as `render::petart` has it; none
/// for the body's own (skin, fur, hide, bone).
pub fn cloth_of(tex: i32) -> Option<render::petart::Cloth> {
    if vi::cust::is_garment(tex as u32) {
        return Some(render::petart::Cloth::Whole);
    }
    render::petart::cloth_of(tex as u32)
}

/// Whether a body wears clothing by the rule: some of its layers' textures
/// are clothing ([`cloth_of`]) and some of it is its own. A body all of
/// clothing (an animation, all plate) or of none is dyed whole, as its body.
pub fn clothed(model: &esf::Model) -> bool {
    let (mut cloth, mut bare) = (false, false);
    for l in model.batches.iter().flat_map(|b| b.layers.iter()) {
        match cloth_of(l.texture) {
            Some(render::petart::Cloth::Whole) => cloth = true,
            Some(render::petart::Cloth::Parts(_)) => (cloth, bare) = (true, true),
            None => bare = true,
        }
    }
    cloth && bare
}

/// `model` in dyes `d` by the rule (area 1 its clothing, area 2 the rest;
/// [`clothed`]: a body of no clothing all area 2): a layer of a texture all
/// clothing takes area 1's colour on its layer colour, one of none area 2's;
/// one of a texture part clothing draws a recoloured texture
/// (`render::recolor::CLOTH` and `BARE`, the parts `render::petart`'s), its
/// layer colour kept. `taken` is what a recoloured name must not be (a
/// library's lookup).
pub fn apply_rule(model: &mut esf::Model, d: PetDye, taken: &dyn Fn(i32) -> bool) {
    let m = d.area.map(|c| if c == 0 { [255; 3] } else { crate::npctint::multipliers(c) });
    if m == [[255; 3]; 2] {
        return;
    }
    let clothed = clothed(model);
    let rgb = |m: [u32; 3]| m[0] << 16 | m[1] << 8 | m[2];
    for l in model.batches.iter_mut().flat_map(|b| b.layers.iter_mut()) {
        let cloth = if clothed { cloth_of(l.texture) } else { None };
        match cloth {
            Some(render::petart::Cloth::Parts(_)) => {
                let mut t = l.texture;
                if m[0] != [255; 3] {
                    t = render::recolor::recolored(t, render::recolor::CLOTH << 24 | rgb(m[0]), taken);
                }
                if m[1] != [255; 3] {
                    t = render::recolor::recolored(t, render::recolor::BARE << 24 | rgb(m[1]), taken);
                }
                l.texture = t;
            }
            whole => {
                let m = m[usize::from(whole.is_none())];
                for (v, m) in l.color.iter_mut().zip(m) {
                    *v = ((*v as u32 * m + 127) / 255) as u8;
                }
            }
        }
    }
}

/// go-eqoa-server's `internal/entity/petclothes.go`: the bodies that wear
/// clothing by the rule (`eqoa petclothes`), so its Pet Groomers ask after a
/// clothed pet's clothing and its body, and dye an unclothed one whole.
pub fn go_list(ids: &[u32]) -> String {
    let mut out = String::from("// Code generated by vanilla's `eqoa petclothes` (eqoa-rust-client-vanilla\n// crates/eqoa/src/petdye.rs, render's petart.rs) off the Frontiers disc's\n// CHAR.ESF. DO NOT EDIT: run it again when the rule changes.\n\npackage entity\n\n");
    out += &format!("// petClothedBodies is every CHAR.ESF body ({}) that wears clothing by the\n// client's pet dye rule: some of it clothing, some of it its own.\nvar petClothedBodies = map[uint32]bool{{\n", ids.len());
    for c in ids.chunks(5) {
        out += "\t";
        out += &c.iter().map(|id| format!("0x{id:08X}: true,")).collect::<Vec<_>>().join(" ");
        out += "\n";
    }
    out += "}";
    out
}

/// What each material of a body is (`eqoa dress <body> out.png
/// petareas=1`): a line per palette material, its batches' triangles, the
/// textures its layers draw (each with the file it lives in, `garment` for an
/// armour set's or robe's, and the rule's `clothing` or `part clothing`), the
/// text slots that drive it; and whether the body is clothed by the rule.
pub fn areas_report(lib: &esf::Library, model: &esf::Model, slots: Option<&[(i32, i32); 19]>) -> String {
    let mut by: std::collections::BTreeMap<i32, (usize, Vec<i32>)> = Default::default();
    for b in &model.batches {
        let e = by.entry(b.material).or_default();
        e.0 += b.indices.len() / 3;
        for l in &b.layers {
            if !e.1.contains(&l.texture) {
                e.1.push(l.texture);
            }
        }
    }
    let name = |t: i32| {
        let file = lib.lookup(t).map_or("-".to_string(), |r| lib.file_name(r.file).to_string());
        let rule = match cloth_of(t) {
            Some(render::petart::Cloth::Whole) => " clothing",
            Some(render::petart::Cloth::Parts(_)) => " part clothing",
            None => "",
        };
        format!("{:08X} {file}{}{rule}", t as u32, if vi::cust::is_garment(t as u32) { " garment" } else { "" })
    };
    let mut out: String = by
        .iter()
        .map(|(m, (tris, tex))| {
            let driven: Vec<usize> = slots.map(|s| (0..19).filter(|&i| s[i].0 == *m).collect()).unwrap_or_default();
            format!("material {m}: {tris} triangles, slots {driven:?}, textures [{}]\n", tex.iter().map(|&t| name(t)).collect::<Vec<_>>().join(", "))
        })
        .collect();
    out += &format!("clothed by the rule: {}\n", clothed(model));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(color: [u8; 4]) -> esf::Layer {
        esf::Layer { flags: 1, texture: 7, wrap: 0, blend: 0, color, uv_transform: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], lod_bias: 0.8, uv_rate: [0.0, 0.0], emissive: [10, 20, 30, 0] }
    }

    fn body() -> esf::Model {
        esf::Model {
            batches: vec![
                esf::Batch { material: 0, layers: vec![layer([255; 4])], indices: vec![0, 1, 2], lod: None },
                esf::Batch { material: 1, layers: vec![layer([128, 64, 200, 77])], indices: vec![0, 2, 3], lod: None },
                esf::Batch { material: -1, layers: vec![layer([255; 4])], indices: vec![0, 2, 3], lod: None },
            ],
            ..Default::default()
        }
    }

    /// Area 1's colour is on every batch of a material not in the mask (none,
    /// -1, too), area 2's on those in it; each a multiply of the layer
    /// colours' red, green and blue, alpha, emissive and texture kept. An
    /// area of 0 keeps its own; dyes of 0 and 0, or white, change nothing (the
    /// control).
    #[test]
    fn each_area_takes_its_own_colour() {
        let mut m = body();
        apply(&mut m, PetDye { look: 1, area: [0xFF00_00FF, 0x0000_FFFF], mask: 0b10, rule: false });
        assert_eq!(m.batches[0].layers[0].color, [255, 0, 0, 255]);
        assert_eq!(m.batches[1].layers[0].color, [0, 0, 200, 77], "area 2: blue times its own, alpha kept");
        assert_eq!(m.batches[2].layers[0].color, [255, 0, 0, 255], "no material: area 1");
        assert_eq!((m.batches[1].layers[0].emissive, m.batches[1].layers[0].texture), ([10, 20, 30, 0], 7));
        let mut one = body();
        apply(&mut one, PetDye { look: 1, area: [0, 0x0000_FFFF], mask: 0b10, rule: false });
        assert_eq!((one.batches[0].layers[0].color, one.batches[1].layers[0].color), ([255; 4], [0, 0, 200, 77]), "area 1 undyed keeps its own");
        for area in [[0, 0], [0xFFFF_FFFF, 0xFFFF_FFFF], [0xFF00_0000, 0]] {
            let mut same = body();
            apply(&mut same, PetDye { look: 1, area, mask: 0b10, rule: false });
            let colours = |m: &esf::Model| m.batches.iter().flat_map(|b| b.layers.iter().map(|l| l.color)).collect::<Vec<_>>();
            assert_eq!(colours(&same), colours(&body()), "{area:08X?} changed something");
        }
        let mut whole = body();
        apply(&mut whole, PetDye { look: 1, area: [0x8080_80FF, 0x0000_FFFF], mask: 0, rule: false });
        assert_eq!(whole.batches[1].layers[0].color, [64, 32, 100, 77], "no mask: the whole body area 1's");
    }

    /// By the rule (layout 2): a texture all clothing takes area 1's colour on
    /// its layer, the body's own area 2's, one part clothing draws a texture
    /// recoloured by both (`render::recolor::CLOTH`, then `BARE`) on its layer
    /// colour as it was. A body all of clothing, or of none, is dyed whole as
    /// its body (the controls).
    #[test]
    fn the_rule_dyes_clothing_and_body_apart() {
        let tex = |t: u32, c: [u8; 4]| esf::Layer { texture: t as i32, ..layer(c) };
        let model = |ts: &[u32]| esf::Model {
            batches: ts.iter().enumerate().map(|(i, &t)| esf::Batch { material: i as i32, layers: vec![tex(t, [255; 4])], indices: vec![0, 1, 2], lod: None }).collect(),
            ..Default::default()
        };
        let d = PetDye { look: 0x1576_4DA8, area: [0xFF00_00FF, 0x0000_FFFF], mask: 0, rule: true };
        // the drachnid: plating (clothing), the spider (its own), a djinn's sash texture (part)
        let mut m = model(&[0xFF88_DE6B, 0xAC3E_6DF0, 0x4F83_8CC3]);
        assert!(clothed(&m));
        apply_rule(&mut m, d, &|_| false);
        assert_eq!((m.batches[0].layers[0].color, m.batches[1].layers[0].color), ([255, 0, 0, 255], [0, 0, 255, 255]));
        let part = &m.batches[2].layers[0];
        assert_eq!(part.color, [255; 4], "a part's layer colour kept");
        let (src, r) = render::recolor::source_of(part.texture).expect("a recoloured texture");
        assert_eq!(r, render::recolor::BARE << 24 | 0x0000FF);
        assert_eq!(render::recolor::source_of(src), Some((0x4F83_8CC3u32 as i32, render::recolor::CLOTH << 24 | 0xFF0000)));
        // all clothing (an animation's plate) and none (a fire elemental): whole, the body's colour
        for ts in [&[0x0638_5212u32, 0x40B0_DDA7][..], &[0x91C0_13E3][..]] {
            let mut m = model(ts);
            assert!(!clothed(&m));
            apply_rule(&mut m, d, &|_| false);
            assert!(m.batches.iter().all(|b| b.layers[0].color == [0, 0, 255, 255]), "{ts:08X?}");
        }
        assert_eq!(cloth_of(0x40B0_DDA7u32 as i32), Some(render::petart::Cloth::Whole), "set 4's plate: a garment");
    }

    /// Petition 3837: a body drawn by its particles alone (emitters of its
    /// own, no opaque surface: none, or a blended glow) takes the dye on its
    /// particles; the controls: a body with an opaque batch, and one with no
    /// emitters, do not.
    #[test]
    fn a_particle_body_is_one_of_emitters_and_glow() {
        let blended = |blend| esf::Model { batches: vec![esf::Batch { material: 0, layers: vec![esf::Layer { blend, ..layer([255; 4]) }], indices: vec![0, 1, 2], lod: None }], ..Default::default() };
        assert!(particles_only(&esf::Model::default(), 9), "no mesh: the insect swarm");
        assert!(particles_only(&blended(1), 9), "an additive glow: the Red Swarming Death's");
        assert!(particles_only(&blended(3), 1), "an alpha-blended one");
        assert!(!particles_only(&blended(0), 9), "the control: an opaque surface");
        assert!(!particles_only(&esf::Model::default(), 0), "the control: no emitters");
    }

    /// Petition 3837: the particles' colour is the area the groomer dyes on
    /// such a body (the rule's area 2, a row's area 1), the other when that
    /// one is undyed; its alpha's share; a dark one lifted to
    /// `PARTICLE_LEAST`, its hue kept (black a dim grey). The controls: no
    /// dye, and a white or clear one, give none.
    #[test]
    fn the_particles_take_the_groomers_colour() {
        let rule = |a: u32, b: u32| PetDye { look: 0x6E5E_0E2A, area: [a, b], mask: 0, rule: true };
        let row = |a: u32, b: u32| PetDye { rule: false, ..rule(a, b) };
        assert_eq!(particle_tint(rule(0, 0x28E6_1AFF)), Some([0x28, 0xE6, 0x1A]), "the petition's green, the rule's area 2");
        assert_eq!(particle_tint(rule(0xFF00_00FF, 0x0000_FFFF)), Some([0, 0, 255]), "area 2 first by the rule");
        assert_eq!(particle_tint(row(0xFF00_00FF, 0x0000_FFFF)), Some([255, 0, 0]), "area 1 first by a row");
        assert_eq!(particle_tint(rule(0xFF00_00FF, 0)), Some([255, 0, 0]), "the other when one is undyed");
        assert_eq!(particle_tint(rule(0, 0x0000_FF80)), Some([127, 127, 255]), "half its alpha: half the colour");
        assert_eq!(particle_tint(rule(0, 0x0000_00FF)), Some([72, 72, 72]), "black: a dim grey");
        assert_eq!(particle_tint(rule(0, 0x2000_00FF)), Some([72, 0, 0]), "a dark red lifted, still red");
        for none in [rule(0, 0), rule(0, 0xFFFF_FFFF), rule(0, 0xFF00_0000)] {
            assert_eq!(particle_tint(none), None, "{:08X?}", none.area);
        }
    }

    /// A Red Swarming Death of a row of two areas (area 1 "Cloud", area 2
    /// "Face and hands", material 0: its one batch, an additive glow): the
    /// cloud takes area 1 alone and the face and hands area 2 alone, so each
    /// is dyed apart. The control: a row of one area (no mask) still falls
    /// back as before.
    #[test]
    fn the_swarms_cloud_and_face_are_dyed_apart() {
        let two = |a: u32, b: u32| PetDye { look: 0x6E5E_0E2A, area: [a, b], mask: 1, rule: false };
        let (red, blue) = (0xFF00_00FF, 0x0000_FFFF);
        assert_eq!(particle_tint(two(red, blue)), Some([255, 0, 0]), "both: the cloud area 1's");
        assert_eq!(particle_tint(two(red, 0)), Some([255, 0, 0]), "the cloud alone");
        assert_eq!(particle_tint(two(0, blue)), None, "the face alone: the cloud its own");
        // its face and hands: material 0, an additive glow
        let glow = || esf::Model { batches: vec![esf::Batch { material: 0, layers: vec![esf::Layer { blend: 1, ..layer([200, 120, 80, 77]) }], indices: vec![0, 1, 2], lod: None }], ..Default::default() };
        let face = |d: PetDye| {
            let mut m = glow();
            apply_particle_body(&mut m, d, &|_| false);
            let l = &m.batches[0].layers[0];
            (l.color, render::recolor::source_of(l.texture))
        };
        let blue_face = ([200, 200, 200, 77], Some((7, glow_recolor([0, 0, 255]))));
        assert_eq!(face(two(red, blue)), blue_face, "both: the face area 2's, its layer grey at its own brightness, alpha kept");
        assert_eq!(face(two(0, blue)), blue_face, "the face alone");
        assert_eq!(face(two(red, 0)), ([200, 120, 80, 77], None), "the cloud alone: the face its own");
        let one = PetDye { look: 0x6E5E_0E2A, area: [0, blue], mask: 0, rule: false };
        assert_eq!(particle_tint(one), Some([0, 0, 255]), "the control: no mask, the other when area 1 is undyed");
        // by the rule (no row: the dyes the groomer put on before it) the
        // face is the cloud's area 2, as the particles' first
        let rule = PetDye { look: 0x6E5E_0E2A, area: [0, blue], mask: 0, rule: true };
        assert_eq!((face(rule), particle_tint(rule)), (blue_face, Some([0, 0, 255])));
    }

    /// The glow's recolour is the particles' colour (`aura::glow`): a full
    /// colour's hue and saturation at the texel's own lightness, a grey its
    /// lightness's share (black: the least a particle keeps, `PARTICLE_LEAST`).
    /// On the swarm's own dark brown, a blue dye draws a blue as bright as
    /// the brown, where a multiply left (0, 0, 32).
    #[test]
    fn the_glow_takes_the_dyes_hue_at_its_own_brightness() {
        use render::recolor::{recolor_rgb, DYE};
        assert_eq!(glow_recolor([0, 0, 255]), DYE << 24 | 171 << 16 | 255 << 8 | 128, "blue: two thirds of a turn, all of the colour");
        assert_eq!(glow_recolor([255, 0, 0]), DYE << 24 | 255 << 8 | 128, "red");
        assert_eq!(glow_recolor([128, 128, 128]), DYE << 24 | 64, "a grey: half the lightness");
        let brown = [82, 56, 32];
        let blue = recolor_rgb(brown, glow_recolor([0, 0, 255]));
        assert!(blue[2] >= 82 && blue[0] < 8 && blue[1] < 8, "{blue:?}");
        let dim = recolor_rgb(brown, glow_recolor(particle_rgb(0x0000_00FF).unwrap()));
        assert!(dim[0] == dim[1] && dim[1] == dim[2] && dim[0] > 0 && dim[0] < 40, "black: a dim grey, {dim:?}");
        assert_eq!(particle_rgb(0), None);
        assert_eq!(particle_rgb(0xFFFF_FFFF), None, "white changes nothing");
    }

    /// Petition 3837 on the disc (CHAR.ESF; skips without one): the Red
    /// Swarming Death (0x6E5E0E2A) and the insect swarm (0x3670482D) are
    /// drawn by their particles alone, and no other CSprite is; the control:
    /// a human (no emitters) is not.
    #[test]
    fn the_swarms_on_the_disc_are_particle_bodies() {
        let path = std::env::var_os("EQOA_ISO").map(std::path::PathBuf::from).unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../run/eqoa.iso"));
        let Ok(mut disc) = iso::Iso::open(&path) else {
            eprintln!("SKIP: no disc ($EQOA_ISO or run/eqoa.iso)");
            return;
        };
        let mut lib = esf::Library::new();
        lib.add("CHAR.ESF", esf::Container::open(disc.read("CHAR.ESF").unwrap()).unwrap());
        let body = |id: u32| {
            let model = lib.lookup(id as i32).and_then(|r| lib.build_model(r)).unwrap_or_default();
            let emitters = crate::particles::part_emitters(&lib, id).len();
            let blends: Vec<i32> = model.batches.iter().filter_map(|b| b.layers.first().map(|l| l.blend)).collect();
            eprintln!("{id:08X}: {} batches, first layers' blends {blends:?}, {emitters} emitters", model.batches.len());
            particles_only(&model, emitters)
        };
        assert!(body(0x6E5E_0E2A), "the Red Swarming Death");
        // its face and hands are its one batch, material 0: what go-eqoa-server's
        // petdyeareas row for it names as area 2 ("Face and hands", the cloud area 1)
        let swarm = lib.lookup(0x6E5E_0E2Au32 as i32).and_then(|r| lib.build_model(r)).unwrap_or_default();
        for b in &swarm.batches {
            eprintln!("swarm batch: material {}, {} triangles, layers {:?}", b.material, b.indices.len() / 3, b.layers.iter().map(|l| (l.texture as u32, l.blend, l.color, l.emissive)).collect::<Vec<_>>());
        }
        assert_eq!(swarm.batches.iter().map(|b| b.material).collect::<Vec<_>>(), [0]);
        assert!(body(0x3670_482D), "the insect swarm");
        assert!(!body(0x70D8_98C6), "the control: a human");
        // of CHAR.ESF's CSprites, those two alone
        let c = lib.file(0);
        let mut all: Vec<u32> = c.models().iter().filter(|m| m.ty == esf::types::CSPRITE).map(|m| m.dict_id as u32).filter(|&id| body(id)).collect();
        all.sort();
        assert_eq!(all, [0x3670_482D, 0x6E5E_0E2A], "{all:08X?}");
    }

    /// The set is by id and body: a pet in another body than the dyes' is
    /// drawn as it is (the control), and a new set replaces the last whole.
    #[test]
    fn dyes_hold_for_their_id_and_body_alone() {
        set(vec![(5, PetDye { look: 0x1576_4DA8, area: [0xFF00_00FF, 0], mask: 0, rule: false }), (6, PetDye { look: 1, area: [0, 0], mask: 0, rule: false })]);
        assert_eq!(of(5, 0x1576_4DA8).map(|d| d.area), Some([0xFF00_00FF, 0]));
        assert_eq!(of(5, 0x9CF7_2381), None, "another body: undyed");
        assert_eq!((of(6, 1), of(7, 1)), (None, None), "an entry dyeing nothing, and an id not in the set");
        set(Vec::new());
        assert_eq!(of(5, 0x1576_4DA8), None);
    }
}
