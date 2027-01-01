//! A macro's icon (jibrish, 2026-12-25: "the ability to pick a 'spell gem' aka
//! icon, pick 10 unique icons used for spells or abilities", "and also 3
//! colored square icons, red green and blue"): ten of the disc's own ability
//! pictures (UI.CSF surfaces, `spellpattern`'s icon and the gem it sits on),
//! three plain squares, and, with none picked, the blue plate with the
//! macro's name a macro gem always was (`hudmenu::draw_macro_gem`).
//!
//! It is kept in the macro's text as a first line of its own, `/icon <n>`
//! (`macrolines::icon`), which is no line of the macro's.

/// An ability's picture: its name, its icon and its gem.
pub const PICTURES: [(&str, i32, i32); 10] = [
    ("Sword", -1265863830, 486870879),
    ("Flame", 829958967, 486870879),
    ("Chalice", -2105187409, -1809115846),
    ("Snowflake", 282007337, 439871130),
    ("Shield", 1920746744, 593297002),
    ("Skull", -818129029, -1580294943),
    ("Boot", 638503769, -1809115846),
    ("Bow", 2089043806, 486870879),
    ("Moon", -568605204, -1809115846),
    ("Lute", -2143509564, 593297002),
];
/// The squares: a name and a colour.
pub const SQUARES: [(&str, [f32; 3]); 3] = [("Red", [0.75, 0.10, 0.10]), ("Green", [0.10, 0.60, 0.15]), ("Blue", [0.12, 0.30, 0.85])];
/// Every choice, 0 the name's plate.
pub const COUNT: usize = 1 + PICTURES.len() + SQUARES.len();

/// Icon `n`'s picture and gem.
pub fn picture(n: usize) -> Option<(i32, i32)> {
    PICTURES.get(n.checked_sub(1)?).map(|p| (p.1, p.2))
}

pub fn square(n: usize) -> Option<[f32; 3]> {
    SQUARES.get(n.checked_sub(1 + PICTURES.len())?).map(|s| s.1)
}

pub fn name(n: usize) -> &'static str {
    match n.checked_sub(1) {
        None => "the macro's name",
        Some(k) if k < PICTURES.len() => PICTURES[k].0,
        Some(k) => SQUARES.get(k - PICTURES.len()).map_or("", |s| s.0),
    }
}

/// `name` as it is drawn: the bow is the weapon's, no emote's.
pub fn shown(n: usize) -> std::borrow::Cow<'static, str> {
    match name(n) {
        "Bow" => lang::meaning("Bow", "weapon"),
        name => name.into(),
    }
}

/// A macro gem as a bar draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plate {
    pub name: Vec<u16>,
    pub icon: usize,
}

impl Plate {
    pub fn of(gem: &crate::macrogems::Gem) -> Plate {
        Plate { name: gem.name.clone(), icon: crate::macrolines::icon(&gem.line) }
    }
}
