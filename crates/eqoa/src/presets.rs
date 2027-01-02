//! Graphics Preset (the Extended > Graphics folder's first entry, "Graphics:
//! High", or "Graphics: Custom" when the rows are none of them;
//! jibrish, 2026-12-08: "add to the top of this for graphics defaults
//! low/medium/high/ultra. Ultra is everything cranked on ... low (everything
//! off)"): four sets of the Graphics pages' rows, any of them put on from
//! the Preset page, and one put on a new install by the device it starts on
//! (`recommend`, `settings::note_device`).
//!
//! Low is everything off (Mipmaps and Level of Detail stay on: off, each
//! costs more, not less), the PS2's 24 characters to 100 and its 24 spell
//! effects. Medium is the defaults with Dynamic Lighting and both shadows,
//! Improved Sky, Foliage Reacts, the plants drawn twice as far and Texture
//! Filtering 4x (his "dybamic lighting and shadows should be on for medium for
//! sure, and improved sky if its not too texing, foliage reacts as well, and
//! 2x distance": Improved Sky measured under a millisecond a frame on a
//! card). Medium also blends nearby terrain edges and shows wet surfaces
//! during rain. High adds Material Detail's texture samples and the rest of
//! the lighting (HDR, Glow's Halo, Ambient
//! Occlusion), Edge Smoothing, Improved Water, twice the plants, 96
//! characters (his "high 90's or low 100's"), World Distance 1.5x. Ultra is
//! every row at its most, including Procedural Grass, ray tracing with Bounce light and World Distance
//! 3x too; it is never put on by itself. (World Distance came after the
//! values were reviewed; his "Yes, those values": Retail, Retail, 1.5x, 3x.)
//!
//! Original, last on the page (jibrish, 2026-12-29: 'add a new one "Original",
//! keep low'), is the PS2 game's look: every addition off as in Low, but what
//! the game itself drew kept as it drew it, its plants, ambient effects, rain
//! and snow, and round shadows. It alone also turns off Advanced Weather and
//! Footprints and puts Particle Style and Ground Fog Style on PS2 (`apply`).
//! It is never put on by itself.
//!
//! A preset sets these rows only. What the screen or the player's taste
//! decides is left as it is: Display, Frame Rate Limit, VSync, Brightness,
//! Field of View, Fog, Particle Style and Ground Fog Style (a look, PS2 or
//! Exact, not a cost), Dark Places (Bounce's look indoors, Painted Fill or
//! Torches Only, not a cost), World Art, the texture packs, and every row outside
//! Graphics. The rows a preset sets keep no preset of their own: the page
//! shows the one they are (`Preset::of`), none when one was changed by hand
//! (Custom).
//!
//! The device's preset (2026-12-06, from the client notes that come with the
//! players' bug reports: most play in a browser on a computer, which names no
//! card; a third in the Windows app on a card; a few on built-in graphics,
//! which ran 19 to 36 frames a second at the defaults; a few on phones): a
//! phone, a page on WebGL, software or built-in graphics Low; a strong card,
//! or an Apple M chip's Pro, Max or Ultra, High; any other computer, and a
//! browser, Medium.

use crate::settings::ClientOptions;
use render::finish::GlowLook;

/// The presets, in the page's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Low,
    Medium,
    High,
    Ultra,
    Original,
}

/// The rows a preset sets, as it sets them, in the Graphics pages' order.
#[derive(Clone, Copy, Debug)]
struct Look {
    // Image Quality
    texture_filtering: u8,
    edge_smoothing: bool,
    // Lighting & Shadows
    dynamic_lighting: bool,
    sun_shadows: bool,
    light_shadows: bool,
    shadow_distance: u16,
    hdr_lighting: bool,
    glow: GlowLook,
    material_detail: bool,
    ambient_occlusion: bool,
    // Ray Tracing
    ray_tracing: bool,
    traced_light: u8,
    traced_reflections: bool,
    // Effects
    spell_effects: u8,
    environment: u8,
    weather: u8,
    // World
    world_distance: u16,
    improved_water: bool,
    character_reflections: bool,
    improved_sky: bool,
    terrain_blending: bool,
    wet_surfaces: bool,
    // Foliage
    flora: u8,
    foliage_density: u8,
    foliage_distance: u16,
    foliage_reacts: bool,
    procedural_grass: bool,
    // Characters
    entity_slots: u8,
    entity_view: u16,
    lod: bool,
    shadows: bool,
    feet_on_slopes: bool,
}

const LOW: Look = Look {
    texture_filtering: 1,
    edge_smoothing: false,
    dynamic_lighting: false,
    sun_shadows: false,
    light_shadows: false,
    shadow_distance: crate::settings::SHADOW_DISTANCE_GAME,
    hdr_lighting: false,
    glow: GlowLook::Off,
    material_detail: false,
    ambient_occlusion: false,
    ray_tracing: false,
    traced_light: 0,
    traced_reflections: false,
    spell_effects: crate::settings::SPELL_FX_GAME,
    environment: 0,
    weather: 0,
    world_distance: crate::settings::WORLD_DISTANCE_RETAIL,
    improved_water: false,
    character_reflections: false,
    improved_sky: false,
    terrain_blending: false,
    wet_surfaces: false,
    flora: 0,
    foliage_density: 1,
    foliage_distance: vi::flora::DISTANCE_RETAIL,
    foliage_reacts: false,
    procedural_grass: false,
    entity_slots: crate::settings::ENTITY_SLOTS_GAME,
    entity_view: crate::settings::ENTITY_VIEW_GAME,
    // on: the game's levels, cheaper than every body at its nearest
    lod: true,
    shadows: false,
    feet_on_slopes: false,
};

const MEDIUM: Look = Look {
    texture_filtering: 4,
    dynamic_lighting: true,
    sun_shadows: true,
    light_shadows: true,
    spell_effects: crate::settings::SPELL_FX_DEFAULT,
    environment: crate::settings::SHARE_FULL,
    weather: crate::settings::SHARE_FULL,
    improved_sky: true,
    // Short strips at texture boundaries, plus rain shading on existing surfaces.
    terrain_blending: true,
    wet_surfaces: true,
    flora: crate::settings::SHARE_FULL,
    foliage_distance: 200,
    foliage_reacts: true,
    entity_slots: crate::settings::ENTITY_SLOTS_DEFAULT,
    entity_view: crate::settings::ENTITY_VIEW_DEFAULT,
    shadows: true,
    feet_on_slopes: true,
    ..LOW
};

const HIGH: Look = Look {
    texture_filtering: 8,
    edge_smoothing: true,
    shadow_distance: 500,
    hdr_lighting: true,
    glow: GlowLook::Halo,
    // Four extra texture samples per eligible pixel under Dynamic Lighting.
    material_detail: true,
    ambient_occlusion: true,
    spell_effects: 80,
    world_distance: 150,
    improved_water: true,
    foliage_density: 2,
    foliage_distance: vi::flora::DISTANCE_MOST,
    entity_slots: 96,
    entity_view: 300,
    ..MEDIUM
};

const ULTRA: Look = Look {
    texture_filtering: 16,
    shadow_distance: crate::settings::SHADOW_DISTANCE_MAX,
    ray_tracing: true,
    traced_light: 2,
    traced_reflections: true,
    character_reflections: true,
    spell_effects: crate::settings::SPELL_FX_MAX,
    // 3x natively; a page and a phone draw their most, 2x
    // (`settings::world_distance_drawn`)
    world_distance: 300,
    foliage_density: 3,
    // The nearby grass mesh can add thousands of animated clumps.
    procedural_grass: true,
    entity_slots: crate::settings::ENTITY_SLOTS_MAX,
    entity_view: crate::settings::ENTITY_VIEW_MAX,
    // off: every body drawn at its nearest level out to its off distance
    lod: false,
    ..HIGH
};

/// The original game's look: Low's rows are the PS2's but for these four, which
/// the game draws. Feet on Slopes stays off: the game stands a body on the one
/// floor point under it.
const ORIGINAL: Look = Look {
    environment: crate::settings::SHARE_FULL,
    weather: crate::settings::SHARE_FULL,
    flora: crate::settings::SHARE_FULL,
    shadows: true,
    ..LOW
};

impl Preset {
    pub const ALL: [Preset; 5] = [Preset::Low, Preset::Medium, Preset::High, Preset::Ultra, Preset::Original];

    /// Its name on its row and in the Graphics menu.
    pub fn name(self) -> &'static str {
        match self {
            Preset::Low => "Low",
            Preset::Medium => "Medium",
            Preset::High => "High",
            Preset::Ultra => "Ultra",
            Preset::Original => "Original",
        }
    }

    /// Its name in `EQOA_PRESET` and the log.
    pub fn key(self) -> &'static str {
        match self {
            Preset::Low => "low",
            Preset::Medium => "medium",
            Preset::High => "high",
            Preset::Ultra => "ultra",
            Preset::Original => "original",
        }
    }

    pub fn from_key(s: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key().eq_ignore_ascii_case(s.trim()))
    }

    /// What it is, in a few words (the Preset page's note beside Back).
    pub fn about(self) -> &'static str {
        match self {
            Preset::Low => "Everything off",
            Preset::Medium => "Shadows, terrain and rain",
            Preset::High => "HDR, water and material detail",
            Preset::Ultra => "Grass and ray tracing too",
            Preset::Original => "As it looked on the PS2",
        }
    }

    fn look(self) -> Look {
        match self {
            Preset::Low => LOW,
            Preset::Medium => MEDIUM,
            Preset::High => HIGH,
            Preset::Ultra => ULTRA,
            Preset::Original => ORIGINAL,
        }
    }

    /// `c` with this preset's rows; every other row as `c` has it.
    pub fn apply(self, c: ClientOptions) -> ClientOptions {
        let l = self.look();
        // the additions no other preset touches, off too in the game's own look
        let c = match self {
            Preset::Original => ClientOptions { advanced_weather: 0, underwater_life: 0, footprints: false, ps2_fog: true, ps2_particles: true, ..c },
            _ => c,
        };
        ClientOptions {
            texture_filtering: l.texture_filtering,
            edge_smoothing: l.edge_smoothing,
            // on in every preset: off is sharper and shimmers, not cheaper
            mipmaps: true,
            dynamic_lighting: l.dynamic_lighting,
            sun_shadows: l.sun_shadows,
            light_shadows: l.light_shadows,
            shadow_distance: l.shadow_distance,
            hdr_lighting: l.hdr_lighting,
            glow: l.glow,
            material_detail: l.material_detail,
            ambient_occlusion: l.ambient_occlusion,
            ray_tracing: l.ray_tracing,
            traced_light: l.traced_light,
            traced_reflections: l.traced_reflections,
            spell_effects: l.spell_effects,
            environment: l.environment,
            weather: l.weather,
            world_distance: l.world_distance,
            improved_water: l.improved_water,
            character_reflections: l.character_reflections,
            improved_sky: l.improved_sky,
            terrain_blending: l.terrain_blending,
            wet_surfaces: l.wet_surfaces,
            flora: l.flora,
            foliage_density: l.foliage_density,
            foliage_distance: l.foliage_distance,
            foliage_reacts: l.foliage_reacts,
            procedural_grass: l.procedural_grass,
            entity_slots: l.entity_slots,
            entity_view: l.entity_view,
            lod: l.lod,
            shadows: l.shadows,
            feet_on_slopes: l.feet_on_slopes,
            ..c
        }
    }

    /// Whether `c`'s rows are this preset's.
    /// The two limits a new character's setup raises (`playstyle::raised`) do
    /// not make them Custom.
    pub fn matches(self, c: &ClientOptions) -> bool {
        let p = self.apply(*c);
        p == *c || [false, true].into_iter().any(|weak| {
            let r = crate::playstyle::raised(p, weak);
            ClientOptions { entity_slots: r.entity_slots, spell_effects: r.spell_effects, ..p } == *c
        })
    }

    /// The preset `c`'s rows are, if any (else Custom).
    pub fn of(c: &ClientOptions) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.matches(c))
    }
}

/// What the graphics adapter is, by wgpu's device type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    /// A graphics card (`DiscreteGpu`).
    Card,
    /// Built into the processor (`IntegratedGpu`), as Apple's are too.
    Builtin,
    /// Drawn by the processor (`Cpu`, or a software rasterizer's name).
    Software,
    /// Not said (a page's WebGPU, a virtual machine's).
    Unknown,
}

impl Chip {
    pub fn of(t: render::wgpu::DeviceType) -> Chip {
        use render::wgpu::DeviceType;
        match t {
            DeviceType::DiscreteGpu => Chip::Card,
            DeviceType::IntegratedGpu => Chip::Builtin,
            DeviceType::Cpu => Chip::Software,
            _ => Chip::Unknown,
        }
    }
}

/// The device the game starts on, as far as it can tell.
#[derive(Clone, Copy, Debug)]
pub struct Device<'a> {
    /// The adapter's name as its driver gives it ("" in a page on WebGPU).
    pub name: &'a str,
    pub chip: Chip,
    /// The browser build.
    pub page: bool,
    /// A phone or a tablet: the Android app, or a page the browser says is
    /// one (`web/main.js`'s `eqoaMobile`).
    pub mobile: bool,
    /// Drawn through WebGL2 or OpenGL (wgpu's Gl backend): a browser that
    /// has no WebGPU on that machine, mostly older built-in graphics.
    pub gl: bool,
}

/// The preset a device starts on: a phone, WebGL, software or built-in
/// graphics Low; a strong card, or an Apple M chip's Pro, Max or Ultra,
/// High; any other computer, and a browser (which names no card), Medium.
/// Never Ultra.
pub fn recommend(d: &Device) -> Preset {
    let name = d.name.to_ascii_lowercase();
    if d.mobile || d.gl || software(d) {
        return Preset::Low;
    }
    if let Some(rest) = name.strip_prefix("apple m") {
        let big = ["pro", "max", "ultra"].iter().any(|w| rest.split_whitespace().any(|t| t == *w));
        return if big { Preset::High } else { Preset::Medium };
    }
    if d.page {
        return Preset::Medium;
    }
    match d.chip {
        Chip::Builtin => Preset::Low,
        Chip::Card if strong_card(&name) => Preset::High,
        _ => Preset::Medium,
    }
}

/// Drawn by the processor: the driver says so, or its name is a software
/// renderer's (`gpustart::software`, natively; a page's WebGPU names none).
fn software(d: &Device) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    let named = crate::gpustart::software(d.name, false);
    #[cfg(target_arch = "wasm32")]
    let named = false;
    d.chip == Chip::Software || named
}

/// A card that runs the extra lighting at 60 at 1080p and over: NVIDIA's RTX
/// 2070 and up, 3060 and up, and every 4000 or 5000 from the 60; AMD's RX 6700
/// to 6950, 7700 and up, and 9060 and up. The rest (GTX, RTX 2060 and 3050,
/// RX 580 to 6600, 7600, Intel Arc, workstation cards) Medium.
fn strong_card(lower: &str) -> bool {
    let number_after = |tag: &str| -> Option<u32> {
        let at = lower.find(tag)? + tag.len();
        let digits: String = lower[at..].chars().skip_while(|c| *c == ' ').take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    };
    if lower.contains("titan") {
        return true;
    }
    if let Some(m) = number_after("rtx") {
        let (series, tier) = (m / 1000, m % 1000 / 10);
        return match series {
            2 => tier >= 7,
            3 => tier >= 6,
            4.. => tier >= 6,
            _ => false,
        } && m >= 1000;
    }
    if let Some(m) = number_after("rx") {
        return (6700..7000).contains(&m) || (7700..9000).contains(&m) || m >= 9060;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::*;

    fn card(name: &str) -> Device<'_> {
        Device { name, chip: Chip::Card, page: false, mobile: false, gl: false }
    }
    fn builtin(name: &str) -> Device<'_> {
        Device { name, chip: Chip::Builtin, page: false, mobile: false, gl: false }
    }

    /// Every adapter named in the players' notes of 2026-12-06 starts where
    /// its frame rates put it.
    #[test]
    fn the_players_adapters() {
        for (name, want) in [
            ("NVIDIA GeForce RTX 5070", Preset::High),
            ("NVIDIA GeForce RTX 5060 Ti", Preset::High),
            ("NVIDIA GeForce RTX 5060 Laptop GPU", Preset::High),
            ("NVIDIA GeForce RTX 4080 SUPER", Preset::High),
            ("NVIDIA GeForce RTX 4070 Ti", Preset::High),
            ("NVIDIA GeForce RTX 3090", Preset::High),
            ("NVIDIA GeForce RTX 3060", Preset::High),
            ("NVIDIA GeForce RTX 3060 Ti", Preset::High),
            ("NVIDIA GeForce RTX 2080 with Max-Q Design", Preset::High),
            ("NVIDIA GeForce RTX 2070 SUPER", Preset::High),
            ("AMD Radeon RX 9070 XT", Preset::High),
            ("AMD Radeon RX 6900 XT", Preset::High),
            ("NVIDIA GeForce RTX 3050", Preset::Medium),
            ("NVIDIA GeForce RTX 2060", Preset::Medium),
            ("NVIDIA GeForce GTX 1080", Preset::Medium),
            ("NVIDIA GeForce GTX 980 Ti", Preset::Medium),
            ("Radeon RX 580 Series", Preset::Medium),
            ("AMD Radeon RX 5500", Preset::Medium),
            ("AMD Radeon Pro 5500M", Preset::Medium),
            ("AMD Radeon RX 7600", Preset::Medium),
            ("Intel(R) Arc(TM) A770 Graphics", Preset::Medium),
        ] {
            assert_eq!(recommend(&card(name)), want, "{name}");
        }
        for name in ["AMD Radeon(TM) Graphics", "Intel(R) Iris(R) Xe Graphics", "AMD Radeon(TM) RX Vega 10 Graphics", "AMD Radeon(TM) R5 Graphics", "Intel(R) HD Graphics 630", "AMD Radeon 680M (RADV REMBRANDT)", "AMD Custom GPU 0932 (RADV VANGOGH)"] {
            assert_eq!(recommend(&builtin(name)), Preset::Low, "{name}");
        }
        assert_eq!(recommend(&builtin("Apple M1")), Preset::Medium);
        assert_eq!(recommend(&builtin("Apple M2 Pro")), Preset::High);
        assert_eq!(recommend(&builtin("Apple M3 Max")), Preset::High);
        assert_eq!(recommend(&Device { chip: Chip::Software, ..card("Microsoft Basic Render Driver") }), Preset::Low);
        assert_eq!(recommend(&card("llvmpipe (LLVM 19.1.7, 256 bits)")), Preset::Low, "a software name, whatever its type says");
        // the control: a type unknown and no name is a computer's middle
        assert_eq!(recommend(&Device { chip: Chip::Unknown, ..card("") }), Preset::Medium);
    }

    /// A page names no card: a computer's Medium, WebGL's Low, a phone's Low;
    /// the Android app Low whatever its chip; Ultra for nothing.
    #[test]
    fn pages_and_phones() {
        let page = Device { name: "", chip: Chip::Unknown, page: true, mobile: false, gl: false };
        assert_eq!(recommend(&page), Preset::Medium);
        assert_eq!(recommend(&Device { gl: true, name: "ANGLE (Intel, Intel(R) UHD Graphics 630 Direct3D11 vs_5_0 ps_5_0, D3D11)", ..page }), Preset::Low);
        assert_eq!(recommend(&Device { mobile: true, name: "apple", ..page }), Preset::Low);
        assert_eq!(recommend(&Device { mobile: true, ..builtin("Adreno (TM) 740") }), Preset::Low);
        assert_eq!(recommend(&Device { mobile: true, ..card("NVIDIA GeForce RTX 5090") }), Preset::Low, "a phone's, whatever it says");
        assert_eq!(recommend(&Device { page: true, ..builtin("Apple M3 Max") }), Preset::High, "a Mac's page that names its chip");
        assert_eq!(recommend(&card("NVIDIA GeForce RTX 5090")), Preset::High, "the strongest card is High, never Ultra");
    }

    /// The values the owner reviewed (2026-12-08), row by row.
    #[test]
    fn the_reviewed_values() {
        let d = ClientOptions::default();
        let [low, medium, high, ultra, _] = Preset::ALL.map(|p| p.apply(d));
        let row = |f: fn(&ClientOptions) -> String| [f(&low), f(&medium), f(&high), f(&ultra)];
        let s = |v: &[&str; 4]| v.map(str::to_string);
        assert_eq!(row(|c| c.texture_filtering.to_string()), s(&["1", "4", "8", "16"]), "Texture Filtering");
        assert_eq!(row(|c| c.edge_smoothing.to_string()), s(&["false", "false", "true", "true"]), "Edge Smoothing");
        assert_eq!(row(|c| c.mipmaps.to_string()), s(&["true"; 4]), "Mipmaps");
        assert_eq!(row(|c| c.dynamic_lighting.to_string()), s(&["false", "true", "true", "true"]), "Dynamic Lighting");
        assert_eq!(row(|c| c.sun_shadows.to_string()), s(&["false", "true", "true", "true"]), "Sun Shadows");
        assert_eq!(row(|c| c.light_shadows.to_string()), s(&["false", "true", "true", "true"]), "Light Shadows");
        assert_eq!(row(|c| c.shadow_distance.to_string()), s(&["250", "250", "500", "1000"]), "Shadow Distance");
        assert_eq!(row(|c| c.hdr_lighting.to_string()), s(&["false", "false", "true", "true"]), "HDR Lighting");
        assert_eq!(row(|c| format!("{:?}", c.glow)), s(&["Off", "Off", "Halo", "Halo"]), "Glow");
        assert_eq!(row(|c| c.ambient_occlusion.to_string()), s(&["false", "false", "true", "true"]), "Ambient Occlusion");
        assert_eq!(row(|c| c.ray_tracing.to_string()), s(&["false", "false", "false", "true"]), "Ray Tracing");
        assert_eq!(row(|c| c.traced_light.to_string()), s(&["0", "0", "0", "2"]), "Traced Light: Bounce");
        assert_eq!(row(|c| c.traced_reflections.to_string()), s(&["false", "false", "false", "true"]), "Traced Reflections");
        assert_eq!(row(|c| c.spell_effects.to_string()), s(&["24", "64", "80", "96"]), "Spell Effect Limit");
        assert_eq!(row(|c| c.environment.to_string()), s(&["0", "100", "100", "100"]), "Ambient Effects");
        assert_eq!(row(|c| c.weather.to_string()), s(&["0", "100", "100", "100"]), "Weather");
        assert_eq!(row(|c| c.world_distance.to_string()), s(&["100", "100", "150", "300"]), "World Distance");
        assert_eq!(row(|c| c.improved_water.to_string()), s(&["false", "false", "true", "true"]), "Improved Water");
        assert_eq!(row(|c| c.character_reflections.to_string()), s(&["false", "false", "false", "true"]), "Character Reflections");
        assert_eq!(row(|c| c.improved_sky.to_string()), s(&["false", "true", "true", "true"]), "Improved Sky");
        assert_eq!(row(|c| c.flora.to_string()), s(&["0", "100", "100", "100"]), "Foliage Shown");
        assert_eq!(row(|c| c.foliage_density.to_string()), s(&["1", "1", "2", "3"]), "Foliage Density");
        assert_eq!(row(|c| c.foliage_distance.to_string()), s(&["100", "200", "300", "300"]), "Foliage Distance");
        assert_eq!(row(|c| c.foliage_reacts.to_string()), s(&["false", "true", "true", "true"]), "Foliage Reacts");
        assert_eq!(row(|c| c.entity_slots.to_string()), s(&["24", "48", "96", "204"]), "Characters Shown");
        assert_eq!(row(|c| c.entity_view.to_string()), s(&["100", "200", "300", "1000"]), "Draw Distance");
        assert_eq!(row(|c| c.lod.to_string()), s(&["true", "true", "true", "false"]), "Level of Detail");
        assert_eq!(row(|c| c.shadows.to_string()), s(&["false", "true", "true", "true"]), "Round Shadows");
        assert_eq!(row(|c| c.feet_on_slopes.to_string()), s(&["false", "true", "true", "true"]), "Feet on Slopes");
    }

    /// Original is the PS2 game's look, from whatever was on: its grass and
    /// other plants, ambient effects, rain, snow and round shadows as the PS2
    /// draws them, every addition off. Low stays everything off.
    #[test]
    fn original_is_the_ps2_games_look() {
        let added = ClientOptions { advanced_weather: 2, underwater_life: 2, footprints: true, ps2_fog: false, ps2_particles: false, ..Preset::Ultra.apply(ClientOptions::default()) };
        assert_eq!(Preset::of(&added), Some(Preset::Ultra), "the control: those four are no other preset's rows");
        // the defaults are the game's but for how many are drawn and the feet
        let game = ClientOptions {
            spell_effects: SPELL_FX_GAME,
            entity_slots: ENTITY_SLOTS_GAME,
            entity_view: ENTITY_VIEW_GAME,
            feet_on_slopes: false,
            ..ClientOptions::default()
        };
        assert_eq!(Preset::Original.apply(added), game);
        assert_eq!((game.flora, game.environment, game.weather, game.shadows), (SHARE_FULL, SHARE_FULL, SHARE_FULL, true));
        assert_eq!((game.foliage_density, game.foliage_distance), (1, vi::flora::DISTANCE_RETAIL));
        assert_eq!(Preset::of(&ClientOptions { advanced_weather: 1, ..game }), None);
        let low = ClientOptions { flora: 0, environment: 0, weather: 0, shadows: false, ..game };
        assert_eq!((Preset::Low.apply(game), Preset::of(&low)), (low, Some(Preset::Low)), "Low: everything off");
    }

    /// Each preset is itself and no other, and only its rows change: the
    /// screen's and the taste's rows (Display's, Fog, the PS2 blends but in
    /// Original, the
    /// art, the text), the interface, the HUD's sizes and the sound stay as
    /// they were.
    #[test]
    fn each_preset_its_own_rows() {
        let mine = ClientOptions {
            pc_mode: true,
            hud_scale: 85,
            master_volume: 50,
            fov: 70,
            brightness: 7,
            fog: 3,
            vsync: false,
            frame_rate: Some(FrameRate::Thirty),
            ps2_fog: false,
            ps2_particles: false,
            art: esf::Era::Y2002,
            text: render::ui::TextFilter::Smooth,
            texture_packs: true,
            dark_places: 1,
            personal_light: false,
            ..ClientOptions::default()
        };
        for p in Preset::ALL {
            let c = p.apply(mine);
            assert_eq!(Preset::of(&c), Some(p), "{p:?}");
            assert_eq!((c.pc_mode, c.hud_scale, c.master_volume, c.fov, c.brightness, c.fog, c.vsync), (true, 85, 50, 70, 7, 3, false), "{p:?} touches no other row");
            assert_eq!(
                (c.frame_rate, c.ps2_fog, c.ps2_particles, c.art, c.text, c.texture_packs, c.dark_places, c.personal_light),
                (Some(FrameRate::Thirty), p == Preset::Original, p == Preset::Original, esf::Era::Y2002, render::ui::TextFilter::Smooth, true, 1, false),
                "{p:?} touches no other row"
            );
            // a row of the preset's moved by hand is Custom (the control)
            assert_eq!(Preset::of(&ClientOptions { spell_effects: 40, ..c }), None, "{p:?}");
            assert_eq!(Preset::of(&ClientOptions { mipmaps: false, ..c }), None, "{p:?}: Mipmaps is one of its rows");
            assert_eq!(Preset::of(&ClientOptions { world_distance: 200, ..c }), None, "{p:?}: World Distance too");
        }
        // the defaults (an install from before presets) are none of them
        assert_eq!(Preset::of(&ClientOptions::default()), None);
    }

    #[test]
    fn landscape_and_material_tiers_apply_in_both_directions() {
        let d = ClientOptions::default();
        for (p, expected) in [
            (Preset::Low,    [false, false, false, false]),
            (Preset::Medium, [true,  true,  false, false]),
            (Preset::High,   [true,  true,  true,  false]),
            (Preset::Ultra,  [true,  true,  true,  true]),
            (Preset::Original, [false, false, false, false]),
        ] {
            let c = p.apply(d);
            assert_eq!([c.terrain_blending, c.wet_surfaces, c.material_detail, c.procedural_grass], expected, "{p:?}");
            assert!(!c.material_detail || c.dynamic_lighting);
            assert!(!c.procedural_grass || c.flora > 0);
            assert!(!c.wet_surfaces || c.weather > 0);
            for old in Preset::ALL {
                assert_eq!(p.apply(old.apply(d)), c, "{old:?} to {p:?}");
            }
            for custom in [
                ClientOptions { terrain_blending: !c.terrain_blending, ..c },
                ClientOptions { wet_surfaces: !c.wet_surfaces, ..c },
                ClientOptions { material_detail: !c.material_detail, ..c },
                ClientOptions { procedural_grass: !c.procedural_grass, ..c },
            ] {
                let saved = ClientOptions::from_text(&custom.to_text());
                assert_eq!(saved, custom);
                assert_eq!(Preset::of(&saved), None);
                assert_eq!(p.apply(saved), c);
            }
        }
    }

    /// Every value a preset sets is one its row steps to, and kept through
    /// client.opt as it is.
    #[test]
    fn on_the_rows_steps() {
        for p in Preset::ALL {
            let c = p.apply(ClientOptions::default());
            assert!(render::ANISOTROPY_STEPS.contains(&c.texture_filtering), "{p:?}");
            assert!(c.entity_slots == ENTITY_SLOTS_MAX || (c.entity_slots - ENTITY_SLOTS_GAME) % ENTITY_SLOTS_STEP == 0, "{p:?}");
            assert!((ENTITY_SLOTS_GAME..=ENTITY_SLOTS_MAX).contains(&c.entity_slots), "{p:?}");
            assert_eq!(c.entity_view % ENTITY_VIEW_STEP, 0, "{p:?}");
            assert!((ENTITY_VIEW_GAME..=ENTITY_VIEW_MAX).contains(&c.entity_view), "{p:?}");
            assert_eq!((c.spell_effects - SPELL_FX_GAME) % SPELL_FX_STEP, 0, "{p:?}");
            assert!(c.spell_effects <= SPELL_FX_MAX, "{p:?}");
            assert!([c.flora, c.environment, c.weather].iter().all(|v| v % SHARE_STEP == 0 && *v <= SHARE_FULL), "{p:?}");
            assert!(FOLIAGE_DISTANCES.contains(&c.foliage_distance), "{p:?}");
            assert!(WORLD_DISTANCES.contains(&c.world_distance), "{p:?}");
            assert!((1..=3).contains(&c.foliage_density), "{p:?}");
            assert!(c.traced_light <= 2, "{p:?}");
            assert_eq!((c.shadow_distance - SHADOW_DISTANCE_GAME) % SHADOW_DISTANCE_STEP, 0, "{p:?}");
            assert!(c.shadow_distance <= SHADOW_DISTANCE_MAX, "{p:?}");
            assert_eq!(ClientOptions::from_text(&c.to_text()), c, "{p:?} kept as it is");
        }
    }

    #[test]
    fn keys() {
        for p in Preset::ALL {
            assert_eq!(Preset::from_key(p.key()), Some(p));
            assert_eq!(Preset::from_key(&p.key().to_uppercase()), Some(p));
        }
        assert_eq!(Preset::from_key("nope"), None);
    }
}
