//! What a skin shade ([`crate::recolor::SKIN`], go-eqoa-server's `Shade`)
//! knows of the game's ten races' art: the skin each body's limbs are painted
//! in, and the clothes that paint some of it themselves.
//!
//! A shade moves a texture from a skin to the shade ([`SkinRef`]). Moved each
//! from its own middle, two textures the disc paints to meet no longer do: an
//! elf's face is darker in the middle than his chest, so his neck came out up
//! to 40 of 255 lighter than the chest under it (a player's report, 2026-12-29:
//! "you get mismatched colors between body and face"). So everything a body's
//! skin is drawn with is moved from one skin, the torso's ([`limbs`]), and
//! where the disc's neck meets the disc's chest the shade's does too.
//!
//! A few faces are painted off their body's skin on the disc itself (an
//! erudite's golden brown over a red-brown chest): each is moved from the skin
//! that brings its neck to the chest it meets ([`face`]).
//!
//! The 2002 disc's bodies (F9) are other bodies in other paint, each race's
//! skin five textures at most, a palette entry each: [`LIMBS_2002`], and
//! [`FACES_2002`] of the same faces in that disc's paint. Which entries they
//! are is read off the body itself (the server names Frontiers' bodies').
//!
//! Nothing here is game data but these numbers: the art is the discs', read at
//! run time (`skinart_is_the_discs`, in the eqoa crate's `raceopts`).

use crate::recolor::SkinRef;
use esf::Era;

/// The skin textures of the player bodies' limbs, a set a line, its torso's
/// first, and that one's skin.
pub const LIMBS: &[(&[u32], SkinRef)] = &[
    // the human's, the elf's, the barbarian's and the erudite's
    (&[0xB037_9A45, 0xD88F_EA71, 0x058D_23D3, 0x75BF_0EB0], SkinRef { hue: 0.0441, sat: 0.5185, light: 0.7000, chroma: 0.3137 }),
    // the dark elf's
    (&[0x6700_2AE6, 0x819B_FFC8, 0xF6ED_FA35, 0xDA07_99B4], SkinRef { hue: 0.5930, sat: 0.1028, light: 0.4627, chroma: 0.0941 }),
    // the gnome's, the dwarf's, the halfling's (and his feet) and the ogre's
    // (and its bracers)
    (&[0x3D16_BF74, 0xDB97_7B56, 0x5F15_CA48, 0x029E_33DF, 0x7EE8_7508, 0x48D0_7DC4], SkinRef { hue: 0.0527, sat: 0.4586, light: 0.5882, chroma: 0.3608 }),
    // the troll's
    (&[0x1CD5_F9EE, 0xF0D7_79D4, 0x20A8_E426, 0xE25D_6E59], SkinRef { hue: 0.2093, sat: 0.1756, light: 0.4314, chroma: 0.1490 }),
];

/// [`LIMBS`] of the 2002 disc's bodies: the torso's, the legs', the hands',
/// the wrists' and, where the race goes barefoot there, the feet's.
pub const LIMBS_2002: &[(&[u32], SkinRef)] = &[
    // the human's and the gnome's
    (&[0xA437_CD2A, 0x0182_3CE8, 0x69BF_4195, 0x9364_D57A], SkinRef { hue: 0.0459, sat: 0.5514, light: 0.7020, chroma: 0.3294 }),
    // the elf's and the halfling's
    (&[0x8F80_726E, 0x8830_B754, 0x5507_E6D9, 0xD51E_59A6, 0xD653_567D], SkinRef { hue: 0.0434, sat: 0.4188, light: 0.5255, chroma: 0.3804 }),
    // the dark elf's
    (&[0x3166_85CA, 0x819B_FFC8, 0xF6ED_FA35, 0xA176_BE5A], SkinRef { hue: 0.5928, sat: 0.1025, light: 0.4627, chroma: 0.0941 }),
    // the dwarf's and the barbarian's
    (&[0xEE06_8FA8, 0x07EF_4C12, 0xB38E_0413, 0x48D0_7DC4], SkinRef { hue: 0.0534, sat: 0.4885, light: 0.6078, chroma: 0.3804 }),
    // the troll's
    (&[0x9D93_D992, 0x1500_0260, 0x631B_4DFD, 0xE3AB_A072, 0x6322_A189], SkinRef { hue: 0.1541, sat: 0.4548, light: 0.2902, chroma: 0.2549 }),
    // the erudite's, painted dark there
    (&[0x520A_3638, 0xD9CC_2642, 0x1791_AAA3, 0x0F3F_A6F4], SkinRef { hue: 0.0851, sat: 0.3538, light: 0.3882, chroma: 0.2824 }),
    // the ogre's
    (&[0xAB79_E5A8, 0x2E82_BE12, 0x7101_5A13, 0x1A83_8FC4, 0x7CA5_5D3B], SkinRef { hue: 0.0654, sat: 0.3935, light: 0.5451, chroma: 0.3098 }),
];

/// The skin a limb's texture is painted in, in `art`: its set's torso's; none
/// for a texture that is no player body's skin.
pub fn limbs(art: Era, texture: u32) -> Option<SkinRef> {
    let sets = match art {
        Era::Frontiers => LIMBS,
        Era::Y2002 => LIMBS_2002,
    };
    sets.iter().find(|(t, _)| texture != 0 && t.contains(&texture)).map(|(_, s)| *s)
}

/// The skin to move a face from that the disc (`art`'s) paints off its body's
/// own, by the face's texture; none for any other, which is the limbs' own
/// through their layer's colour ([`SkinRef::through`]).
pub fn face(art: Era, texture: u32) -> Option<SkinRef> {
    let faces = match art {
        Era::Frontiers => FACES,
        Era::Y2002 => FACES_2002,
    };
    faces.iter().find(|(f, _)| f.contains(&texture)).map(|(_, s)| *s)
}

/// [`face`]'s: the limbs' skin turned by what the face's neck and the chest it
/// meets differ by on the disc (the vertices the two share, their texels'
/// means), so in a shade the two meet.
pub const FACES: &[(&[u32], SkinRef)] = &[
    // the erudites', golden brown over a red-brown chest: his four, hers
    (&[0xD425_9B41, 0xE5B3_5192, 0xF741_07E3, 0x08CE_BE34], SkinRef { hue: 0.0550, sat: 0.7563, light: 0.2387, chroma: 0.2 }),
    (&[0x07D0_B508, 0x195E_6B59, 0x2AEC_21AA, 0x3C79_D7FB], SkinRef { hue: 0.0559, sat: 0.7872, light: 0.2305, chroma: 0.2 }),
    // the gnome man's and the dwarf man's, a little darker than their chests,
    // the third of each more so
    (&[0x99B0_BB43, 0xAB3E_7194, 0xCE59_DE36], SkinRef { hue: 0.0543, sat: 0.4225, light: 0.5633, chroma: 0.36 }),
    (&[0xBCCC_27E5], SkinRef { hue: 0.0545, sat: 0.3926, light: 0.5380, chroma: 0.36 }),
    (&[0x6F7E_7049, 0x810C_269A, 0xA427_933C], SkinRef { hue: 0.0542, sat: 0.4274, light: 0.5650, chroma: 0.36 }),
    (&[0x9299_DCEB], SkinRef { hue: 0.0547, sat: 0.4036, light: 0.5421, chroma: 0.36 }),
    // the dark elf man's third and fourth
    (&[0x6616_FC74, 0x77A4_B2C5], SkinRef { hue: 0.5625, sat: 0.1030, light: 0.4348, chroma: 0.0941 }),
];

/// [`FACES`] in the 2002 disc's paint: the dwarf woman's four, darker and
/// greyer than her chest there.
pub const FACES_2002: &[(&[u32], SkinRef)] = &[(&[0xBDB1_4A50, 0xCF3F_00A1, 0xE0CC_B6F2, 0xF25A_6D43], SkinRef { hue: 0.0567, sat: 0.3710, light: 0.5527, chroma: 0.369 })];

/// The parts of a race's own clothes (`[u0, v0, u1, v1]`, the texture's 0..1
/// across and down) that paint its skin, which a shade moves with the skin
/// under them: an elf's through the lace of her shirt, and a barbarian's
/// tattoo, drawn on his chest and round their arms in his own skin's colour.
/// None for a texture that paints none.
pub fn painted(texture: u32) -> Option<&'static [[f32; 4]]> {
    PAINTED.iter().find(|(t, _)| *t == texture).map(|(_, r)| *r)
}

const T: f32 = 1.0 / 128.0;

/// [`painted`]'s.
pub const PAINTED: &[(u32, &[[f32; 4]])] = &[
    // the elves' shirt: the lace at her neck, over her waist and under it
    (0xF286_1E22, &[[104.0 * T, 30.0 * T, 1.0, 39.0 * T], [88.0 * T, 61.0 * T, 1.0, 76.0 * T], [88.0 * T, 84.0 * T, 1.0, 98.0 * T]]),
    // the barbarians' chest: the crest on his, the bands round his arm and
    // round hers
    (0xEB71_B584, &[[0.0, 72.0 * T, 29.0 * T, 126.0 * T], [49.0 * T, 39.0 * T, 64.0 * T, 89.0 * T], [63.0 * T, 0.0, 71.0 * T, 40.0 * T], [63.0 * T, 119.0 * T, 71.0 * T, 1.0]]),
];
