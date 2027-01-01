//! Window-local presentation settings. Original data, chat routing, tags,
//! server restrictions and the player's other color picks stay untouched.
//! A color is chosen by meaning, never by matching an incoming RGB triple.

use std::fmt::Write;

pub const MODE: i32 = 600;
pub const CONTRAST: i32 = 601;
pub const FIRST_CUE: i32 = 602;
pub const FIRST_COLOR: i32 = 610;
const COUNT: usize = 36;
const CUES: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue { Con, Signs, Meters, Map, Effects, Chat, Player, Npc, Pet, Merc, Pvp }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    RedCon, YellowCon, WhiteCon, BlueCon, LightCon, GreenCon, Hit, Taken, Heal, Health, Power, Effect, Debuff, Npc, Player, Pet, Merc, Pvp, Spells, Smith, Merchant, Bank, Trainer, Coach, Quest, Say, Tell, Group, Guild, Shout, Combat, Loot, Roll, Xp, System, Raid
}

// Stable names in client.opt. Slots also give the color pages their order.
const KEYS: [&str; COUNT] = [
    "redcon", "yellowcon", "whitecon", "bluecon", "lightcon", "greencon", "hit", "taken", "heal", "health", "power", "effect", "debuff", "npc", "player", "pet", "merc", "pvp", "spells", "smith", "merchant", "bank", "trainer", "coach", "quest", "say", "tell", "group", "guild", "shout", "combat", "loot", "roll", "xp", "system", "raid"
];
// In Cue order. Keep the existing menu IDs and client.opt keys for the other
// cues. The five name tags replace the old combined "names" setting (606).
const CUE_KEYS: [(i32, &str); CUES] = [
    (FIRST_CUE, "con"), (603, "signs"), (604, "meters"), (605, "map"), (607, "effects"), (608, "chat"),
    (646, "tag.pc"), (647, "tag.npc"), (648, "tag.pet"), (649, "tag.merc"), (650, "tag.pvp"),
];

fn cue_index(item: i32) -> Option<usize> {
    CUE_KEYS.iter().position(|&(id, _)| id == item)
}

pub fn con(index: u8) -> Option<Ink> {
    use Ink::*;
    [RedCon, YellowCon, WhiteCon, BlueCon, LightCon, GreenCon].get(index as usize).copied()
}

pub fn map(role: crate::minimapcolor::Role) -> Ink {
    use Ink::*;
    [Spells, Smith, Merchant, Bank, Trainer, Coach, Quest][role as usize]
}

pub fn channel(kind: crate::chat::Kind) -> Ink {
    use crate::chat::Kind;
    match kind {
        Kind::Say => Ink::Say, Kind::Tells => Ink::Tell, Kind::Group => Ink::Group,
        Kind::Guild => Ink::Guild, Kind::Shouts => Ink::Shout, Kind::Combat => Ink::Combat,
        Kind::Loot => Ink::Loot, Kind::Rolls => Ink::Roll, Kind::Experience => Ink::Xp,
        Kind::System => Ink::System, Kind::Raid => Ink::Raid,
        // heard as a shout is, and set with it
        Kind::Lfg => Ink::Shout,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode { #[default] Off, Protanopia, Deuteranopia, Tritanopia, Custom }

impl Mode {
    const ALL: [Self; 5] = [Self::Off, Self::Protanopia, Self::Deuteranopia, Self::Tritanopia, Self::Custom];
    fn label(self) -> &'static str {
        match self {
            Self::Off => "Off", Self::Protanopia => "Protanopia",
            Self::Deuteranopia => "Deuteranopia", Self::Tritanopia => "Tritanopia",
            Self::Custom => "Custom",
        }
    }
}

// Named swatches so the selector works without distinguishing the sample.
// The presets use luminance as well as hue. Cues carry the same information
// even where six difficulty levels cannot be distinguished by color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Paint { White, Silver, Gold, Amber, Peach, Coral, Rose, Pink, Lilac, Violet, Blue, Sky, Cyan, Aqua, Mint, Lime, Yellow, Sand, Red, Green, Berry, Teal }

use Paint::*;
const SWATCHES: [(Paint, &str, [u8; 3]); 22] = [
    (White,"White",[255,255,255]), (Silver,"Silver",[182,193,201]),
    (Gold,"Gold",[255,213,79]), (Amber,"Amber",[255,166,48]),
    (Peach,"Peach",[255,198,155]), (Coral,"Coral",[255,133,104]),
    (Rose,"Rose",[255,134,175]), (Pink,"Pink",[255,185,231]),
    (Lilac,"Lilac",[211,191,255]), (Violet,"Violet",[177,148,255]),
    (Blue,"Blue",[104,151,255]), (Sky,"Sky",[124,204,255]),
    (Cyan,"Cyan",[100,243,255]), (Aqua,"Aqua",[62,210,198]),
    (Mint,"Mint",[144,255,195]), (Lime,"Lime",[196,246,104]),
    (Yellow,"Yellow",[255,245,112]), (Sand,"Sand",[255,231,181]),
    (Red,"Red",[255,95,95]), (Green,"Green",[74,227,108]),
    (Berry,"Berry",[230,90,130]), (Teal,"Teal",[0,174,168]),
];

type Scheme = [Paint; COUNT];
// Con, combat/vitals/effects, nameplates, minimap roles, chat channels.
const PROTAN: Scheme = [
    Amber,Yellow,White,Blue,Sky,Mint,
    White,Amber,Cyan,Cyan,Gold,Sky,Amber,
    Sand,Sky,Mint,Lilac,Amber,
    Lilac,Amber,Sand,Cyan,Mint,Sky,Yellow,
    White,Pink,Cyan,Mint,Amber,Peach,Yellow,Sky,Lilac,Silver,Gold,
];
const DEUTAN: Scheme = [
    Gold,Peach,White,Violet,Sky,Aqua,
    White,Gold,Sky,Sky,Gold,Cyan,Gold,
    Sand,Cyan,Lilac,Pink,Gold,
    Pink,Gold,Sand,Sky,Lilac,Aqua,Yellow,
    White,Pink,Sky,Lilac,Gold,Sand,Cyan,Silver,Peach,White,Yellow,
];
const TRITAN: Scheme = [
    Rose,Peach,White,Violet,Cyan,Aqua,
    White,Rose,Cyan,Cyan,Rose,Aqua,Rose,
    Sand,Cyan,Pink,Silver,Rose,
    Pink,Coral,Sand,Cyan,Rose,Aqua,White,
    White,Rose,Cyan,Mint,Peach,Pink,Sand,Aqua,Lilac,Silver,Coral,
];
const HIGH: Scheme = [
    Yellow,Peach,White,Lilac,Cyan,Mint,
    White,Yellow,Cyan,White,Yellow,Cyan,Yellow,
    Sand,White,Cyan,Lilac,Yellow,
    Lilac,Peach,White,Cyan,Mint,Pink,Yellow,
    White,Pink,Cyan,Mint,Yellow,Peach,Sand,White,Lilac,White,Gold,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Vision {
    mode: Mode,
    pub contrast: bool,
    cues: [Option<bool>; CUES],
    custom: Option<Scheme>,
}

impl Default for Vision {
    fn default() -> Self {
        Self { mode: Mode::Off, contrast: false, cues: [None; CUES], custom: None }
    }
}

pub fn current() -> Vision { crate::settings::client().vision }

/// Only the target debuff list establishes a harmful effect. Party effects
/// can be unclassified, and "cannot remove" alone does not mean harmful.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect { Removable, Debuff, Other }

/// A small backed corner mark, leaving the timer and stack count clear.
/// Callers choose the coordinate space (moving HUD piece or overhead plate).
pub fn effect_mark(vision: &Vision, effect: Effect, [x,y,w,h]: [f32;4], mut rect: impl FnMut([f32;4], [f32;4])) {
    if !vision.cue(Cue::Effects) { return; }
    let size = (w.min(h)*0.44).clamp(5.0,12.0).min(w.min(h));
    let stroke = (size*0.19).max(1.0);
    let mid = (size-stroke)/2.0;
    let ink = if effect == Effect::Debuff { Ink::Debuff } else { Ink::Effect };
    let color = vision.color(ink).unwrap_or([1.0;4]);
    rect([x,y,size,size], [0.0,0.0,0.0,1.0]);
    let inner = size-2.0;
    if effect == Effect::Other {
        rect([x+1.0,y+1.0,inner,inner], color);
    } else {
        rect([x+1.0,y+mid,inner,stroke], color);
        if effect == Effect::Removable {
            rect([x+mid,y+1.0,stroke,inner], color);
        }
    }
}

fn rgba(rgb: [u8; 3]) -> [f32; 4] {
    let [r,g,b] = rgb.map(|v| v as f32 / 255.0);
    [r,g,b,1.0]
}

impl Vision {
    fn scheme(&self) -> Option<&Scheme> {
        match self.mode {
            Mode::Off => self.contrast.then_some(&HIGH),
            Mode::Protanopia => Some(&PROTAN),
            Mode::Deuteranopia => Some(&DEUTAN),
            Mode::Tritanopia => Some(&TRITAN),
            Mode::Custom => Some(self.custom.as_ref().unwrap_or(&PROTAN)),
        }
    }

    pub fn cue(&self, cue: Cue) -> bool {
        self.cues[cue as usize].unwrap_or_else(|| self.scheme().is_some())
    }

    fn rgb_for(&self, paint: Paint) -> [u8; 3] {
        let rgb = SWATCHES[paint as usize].2;
        if self.contrast { rgb.map(|c| c + (255-c)/8) } else { rgb }
    }

    pub fn rgb(&self, ink: Ink) -> Option<[u8; 3]> {
        Some(self.rgb_for(self.scheme()?[ink as usize]))
    }

    pub fn color(&self, ink: Ink) -> Option<[f32; 4]> { self.rgb(ink).map(rgba) }

    pub fn con_label(&self, index: Option<u8>) -> Option<&'static str> {
        let c = index.filter(|&c| self.cue(Cue::Con) && con(c).is_some())?;
        Some(crate::mobwnd::con_word(c))
    }

    pub fn target(&self, index: Option<u8>, name: &str) -> Option<String> {
        self.con_label(index).map(|label| format!("[{}] {name}", lang::text(label)))
    }

    pub fn combat(&self, amount: i32, incoming: bool) -> Option<[f32; 4]> {
        use crate::settings::qol;
        if qol::off(qol::NUMBER_COLORS) { return None; }
        self.color(if amount > 0 { Ink::Heal } else if incoming { Ink::Taken } else { Ink::Hit })
    }

    pub fn item(item: i32) -> bool {
        matches!(item, MODE | CONTRAST) || cue_index(item).is_some()
            || (FIRST_COLOR..FIRST_COLOR+COUNT as i32).contains(&item)
    }

    fn custom_preview(&self) -> &Scheme {
        self.custom.as_ref().or_else(|| self.scheme()).unwrap_or(&PROTAN)
    }

    pub fn swatch(&self, item: i32) -> Option<[f32; 4]> {
        let paint = *self.custom_preview().get((item - FIRST_COLOR) as usize)?;
        Some(rgba(self.rgb_for(paint)))
    }

    pub fn value(&self, item: i32) -> &'static str {
        if let Some(i) = cue_index(item) {
            return match self.cues[i] {
                None => "Auto", Some(true) => "On", Some(false) => "Off",
            };
        }
        match item {
            MODE => self.mode.label(),
            CONTRAST => if self.contrast { "On" } else { "Off" },
            _ => SWATCHES[self.custom_preview()[(item-FIRST_COLOR) as usize] as usize].1,
        }
    }

    pub fn change(&mut self, item: i32, dir: i32) {
        let step = |n: usize, len: usize| (n as i32 + dir.signum()).rem_euclid(len as i32) as usize;
        if let Some(i) = cue_index(item) {
            let states = [None, Some(true), Some(false)];
            let index = states.iter().position(|&v| v == self.cues[i]).unwrap();
            self.cues[i] = states[step(index, states.len())];
            return;
        }
        match item {
            MODE => self.mode = Mode::ALL[step(self.mode as usize, Mode::ALL.len())],
            CONTRAST => self.contrast = !self.contrast,
            _ => {
                let mut paints = *self.custom_preview();
                let p = &mut paints[(item-FIRST_COLOR) as usize];
                *p = SWATCHES[step(*p as usize, SWATCHES.len())].0;
                self.custom = Some(paints);
                self.mode = Mode::Custom;
            }
        }
    }

    pub fn save(&self, out: &mut String) {
        if self.mode != Mode::Off {
            writeln!(out, "vision.mode={}", self.mode.label()).unwrap();
        }
        if self.contrast { out.push_str("vision.contrast=on\n"); }
        for ((_, k), v) in CUE_KEYS.iter().zip(self.cues) {
            if let Some(on) = v {
                writeln!(out, "vision.{k}={}", if on { "on" } else { "off" }).unwrap();
            }
        }
        if let Some(custom) = self.custom {
            for (key, color) in KEYS.iter().zip(custom) {
                writeln!(out, "vision.color.{key}={}", SWATCHES[color as usize].1).unwrap();
            }
        }
    }

    pub fn load(&mut self, key: &str, value: &str) {
        if key == "mode" {
            if let Some(m) = Mode::ALL.into_iter().find(|m| m.label() == value) { self.mode = m; }
        } else if let Some(k) = key.strip_prefix("color.") {
            if let Some(i) = KEYS.iter().position(|s| *s == k)
                && let Some(&(paint, _, _)) = SWATCHES.iter().find(|s| s.1 == value)
            {
                self.custom.get_or_insert(PROTAN)[i] = paint;
            }
        } else if let Some(on) = match value { "on" => Some(true), "off" => Some(false), _ => None } {
            if key == "contrast" { self.contrast = on; }
            else if key == "names" {
                // Older settings set all five. Explicit per-tag choices win in either order.
                for tag in [Cue::Player, Cue::Npc, Cue::Pet, Cue::Merc, Cue::Pvp] {
                    self.cues[tag as usize].get_or_insert(on);
                }
            } else if let Some(i) = CUE_KEYS.iter().position(|&(_, k)| k == key) {
                self.cues[i] = Some(on);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ClientOptions;

    #[test]
    fn original_settings_round_trip_and_indicators_work_independently() {
        let mut c = ClientOptions::default();
        c.number_colors[0] = 3;
        c.minimap_colors[0] = 5;
        let original = c.to_text();
        assert!(!original.contains("vision."));
        assert_eq!(c.vision.color(Ink::Health), None);
        assert!(!c.vision.cue(Cue::Signs));
        assert_eq!(c.vision.target(Some(0),"wolf"),None);
        c.vision.change(FIRST_CUE,1);
        assert_eq!(c.vision.target(Some(0),"wolf").as_deref(),Some("[red] wolf"));
        assert!(!c.vision.cue(Cue::Signs));
        c.vision.change(FIRST_CUE,-1);
        for mode in Mode::ALL {
            c.vision.mode = mode;
            assert_eq!(ClientOptions::from_text(&c.to_text()).vision,c.vision);
        }
        c.vision.mode = Mode::Off;
        assert_eq!(c.to_text(),original);
        let ignored = "vision.mode=bad\nvision.contrast=maybe\nvision.color.redcon=missing\nvision.nope=off";
        assert_eq!(ClientOptions::from_text(ignored).vision,Vision::default());
    }

    #[test]
    fn name_tags_inherit_old_choices_and_save_independently() {
        for (old, on) in [("off", false), ("on", true)] {
            let c = ClientOptions::from_text(&format!("vision.names={old}\n"));
            for cue in [Cue::Player, Cue::Npc, Cue::Pet, Cue::Merc, Cue::Pvp] {
                assert_eq!(c.vision.cue(cue), on);
            }
            let saved = c.to_text();
            assert!(!saved.contains("vision.names="));
            assert_eq!(saved.matches("vision.tag.").count(), 5);
            assert_eq!(ClientOptions::from_text(&saved).vision, c.vision);
        }
        let mut c = ClientOptions::from_text("vision.tag.pc=off\nvision.names=on\nvision.tag.pet=off\n");
        assert!(!c.vision.cue(Cue::Player));
        assert!(c.vision.cue(Cue::Npc));
        assert!(!c.vision.cue(Cue::Pet));
        c.vision.change(648, 1); // Pet back to Auto
        assert!(!c.to_text().contains("vision.tag.pet="));
        c.vision.change(MODE, 1);
        let v = ClientOptions::from_text(&c.to_text()).vision;
        assert_eq!(v, c.vision);
        assert!(!v.cue(Cue::Player));
        assert!(v.cue(Cue::Pet));
    }

    #[test]
    fn custom_picks_survive_presets_and_do_not_replace_original_choices() {
        let mut c = ClientOptions::default();
        c.vision.mode = Mode::Tritanopia;
        let preset = c.vision;
        c.vision.change(FIRST_COLOR,1);
        assert_eq!(c.vision.mode,Mode::Custom);
        assert_eq!(c.vision.rgb(Ink::Power),preset.rgb(Ink::Power));
        assert_ne!(c.vision.rgb(Ink::RedCon),preset.rgb(Ink::RedCon));
        for i in 0..COUNT {
            c.vision.change(FIRST_COLOR+i as i32,-1);
        }
        let custom = c.vision;
        c.vision.change(MODE,1);
        let mut restored = ClientOptions::from_text(&c.to_text());
        assert_eq!(restored.vision.scheme(),None);
        restored.vision.change(MODE,-1);
        assert_eq!(restored.vision,custom);
        assert_eq!(restored.number_colors,crate::numcolor::DEFAULTS);
        assert_eq!(restored.minimap_colors,crate::minimapcolor::DEFAULTS);
    }

    #[test]
    fn each_palette_retains_all_six_con_names_and_unknown_stays_unknown() {
        for mode in Mode::ALL {
            let v = Vision {mode,contrast:true,..Vision::default()};
            assert!(v.cue(Cue::Con));
            for n in 0..6 {
                let ink = con(n).unwrap();
                assert!(v.rgb(ink).is_some());
                let label = v.target(Some(n),"Wolf").unwrap();
                assert!(label.starts_with(&format!("[{}]",crate::mobwnd::con_word(n))));
            }
            assert!(v.target(None,"Wolf").is_none());
            assert!(v.target(Some(99),"Wolf").is_none());
            assert_ne!(v.rgb(Ink::Heal),v.rgb(Ink::Taken));
            assert_ne!(v.rgb(Ink::Health),v.rgb(Ink::Power));
        }
    }

    #[test]
    fn effect_cues_use_only_known_status_and_stay_in_the_icon() {
        let mut vision = Vision::default();
        let marks = |v:&Vision, effect| {
            let mut out = Vec::new();
            effect_mark(v, effect, [20.0,50.0,12.0,12.0], |[x,y,w,h],_| {
                assert!(x >= 20.0 && y >= 50.0 && x+w <= 32.0 && y+h <= 62.0);
                out.push([w,h]);
            });
            out
        };
        assert!(marks(&vision,Effect::Removable).is_empty());
        vision.contrast = true;
        assert_eq!(marks(&vision,Effect::Removable).len(),3);
        assert_ne!(marks(&vision,Effect::Other),marks(&vision,Effect::Debuff));
        vision.cues[Cue::Effects as usize] = Some(false);
        assert!(marks(&vision,Effect::Debuff).is_empty());
    }

    #[test]
    fn darker_swatches_wrap_and_round_trip_by_name() {
        let mut c = ClientOptions::default();
        let hit = FIRST_COLOR + Ink::Hit as i32;
        let heal = FIRST_COLOR + Ink::Heal as i32;
        c.vision.change(hit,-1); // White wraps to the last swatch.
        assert_eq!(c.vision.value(hit),"Teal");
        c.vision.change(hit,-1);
        c.vision.load("color.heal","Teal");
        assert_eq!(c.vision.value(hit),"Berry");
        assert_eq!(c.vision.rgb(Ink::Hit),Some([230,90,130]));
        assert_eq!(c.vision.rgb(Ink::Heal),Some([0,174,168]));
        assert_eq!(c.vision.swatch(heal),c.vision.color(Ink::Heal));
        let saved = c.to_text();
        assert!(saved.contains("vision.color.hit=Berry\n"));
        assert!(saved.contains("vision.color.heal=Teal\n"));
        assert_eq!(ClientOptions::from_text(&saved).vision,c.vision);
        c.vision.change(heal,1);
        assert_eq!(c.vision.value(heal),"White");
    }

    #[test]
    fn high_contrast_swatches_clear_seven_to_one_on_black() {
        let vision = Vision { contrast:true,..Default::default() };
        for (i,(paint, name, _)) in SWATCHES.into_iter().enumerate() {
            assert_eq!(i,paint as usize);
            let [r,g,b] = vision.rgb_for(paint).map(|c| ((f64::from(c)/255.0+0.055)/1.055).powf(2.4));
            let ratio = (0.2126*r+0.7152*g+0.0722*b+0.05)/0.05;
            assert!(ratio >= 7.0,"{name}: {ratio}");
        }
    }
}
