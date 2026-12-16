//! Dark Places' Torches Only by the named zone the player stands in: the
//! game's own area names (`zones::zone`, the cell's word that the travel
//! window and the Location line show), a place in this table its own
//! Torches Only knobs (`render::rt::Torches`), everywhere else Torches Only's
//! (`render::rt::TORCHES`). Painted Fill is never changed.
//!
//! The user, 2026-12-08, shown Torches Only in Klick'Anon, Neriak,
//! Blackburrow and Guk: "is it possible to just slightly reduce it only in
//! klik anon? It looks great everywhere else in those pictures", then, shown
//! Klick'Anon "a little less" and "less": "Looks great, build and publish
//! this". Klick'Anon's pale stone took the lamps at 3 and the exposure up to
//! 4 to yellow (a room 83 of 255 against the PS2's 42); "a little less" is
//! its own here (the room 61, a hall 32, a corner 42). Guk, shown after the
//! blue lanterns were made to light blue at full (Dynamic Lighting's
//! `over_bake`), went deep blue and brighter under Torches Only (its pool 65
//! to 76, a lantern wall 35 to 50); shown it "a little less" too, the user
//! chose "A little less" (its pool 56, the wall 35).
//!
//! As the player walks into or out of such a place the knobs go to its own
//! over about a second (`Ease`), only uniforms changing
//! (`render::rt::Gi::same_but_knobs`).

use render::rt::{Gi, Torches, TORCHES};

/// Klick'Anon's word (WORDS.TXT): `ZoneName`'s for Tunaria's cell x 22,000
/// to 24,000, z 6,000 to 8,000, the city under its roof (its floor y 32.6,
/// its merchants x 23,250 to 24,000, z 6,000 to 6,250) and the land round it.
pub const KLICKANON: u16 = 361;

/// A named zone's own Torches Only.
struct Own {
    world: i32,
    word: u16,
    name: &'static str,
    torches: Torches,
}

/// Guk's word: Tunaria's cell x 24,000 to 26,000, z 28,000 to 30,000, the
/// froglok halls under the swamp (their creatures x 24,500 to 25,000, z
/// 28,500 to 29,500, y -33 to 5) and the swamp over them; Grobb (363) and
/// Hazinak (1168) are the cells south and north.
pub const GUK: u16 = 1167;

/// "A little less" (the look test's): the lamps at 2 and twice their reach
/// (Torches Only's 3 and 2.5), the exposure up to 3 (4) and the eye's key
/// 0.035 (0.05). Klick'Anon's room has its exposure at its floor, so the
/// lamps do it there; its hall and corner gather so little that the
/// exposure sits at its ceiling: all four together.
const A_LITTLE_LESS: Torches = Torches { points: 2.0, reach: 2.0, indoor: 3.0, key: 0.035 };

/// The places with their own Torches Only.
const OWN: [Own; 2] = [
    Own { world: 0, word: KLICKANON, name: "Klick'Anon", torches: A_LITTLE_LESS },
    Own { world: 0, word: GUK, name: "Guk", torches: A_LITTLE_LESS },
];

/// How long a change of place's knobs takes, in milliseconds.
pub const EASE_MS: i64 = 1000;

/// The game's zone word at world `world`'s (x, z): `UpdateLocation`'s cell
/// (2,000 a side from the world's origin) one row and one column back, as
/// `ZoneName` takes it; `None` for none (641) or off the grid.
pub fn zone_at(world: i32, x: f32, z: f32) -> Option<u16> {
    let (col, row) = ((x / crate::map::cells::CELL).floor() as i32, (z / crate::map::cells::CELL).floor() as i32);
    crate::zones::zone(world, row - 1, col - 1).filter(|&w| w != 641)
}

/// The world a world file is (`play::WORLD_FILES`: TUNARIA.ESF 0 ...), by
/// its name, any case, any folder before it.
pub fn world_of_file(name: &str) -> Option<i32> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    crate::play::WORLD_FILES.iter().position(|f| f.eq_ignore_ascii_case(base)).map(|i| i as i32)
}

/// Torches Only's knobs at world `world`'s (x, z), and the place's name
/// where they are its own.
pub fn torches_at(world: i32, x: f32, z: f32) -> (Torches, Option<&'static str>) {
    let word = zone_at(world, x, z);
    match OWN.iter().find(|o| o.world == world && Some(o.word) == word) {
        Some(o) => (o.torches, Some(o.name)),
        None => (TORCHES, None),
    }
}

/// `g` with the place's own Torches Only at once (a shot's, by its spawn):
/// unchanged unless Torches Only.
pub fn at_place(g: Gi, world: i32, x: f32, z: f32) -> Gi {
    g.torches(torches_at(world, x, z).0)
}

/// The knobs on their way to a place's.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Going {
    from: Torches,
    to: Torches,
    /// when they left `from`, in the clock's milliseconds
    began: i64,
    /// the place they go to (`None` everywhere else), and whether its
    /// arrival was said
    place: Option<&'static str>,
    said: bool,
}

impl Going {
    /// The knobs at `now`: smoothly from `from` to `to` over `EASE_MS`.
    fn at(&self, now: i64) -> Torches {
        let t = ((now - self.began) as f32 / EASE_MS as f32).clamp(0.0, 1.0);
        self.from.toward(self.to, t * t * (3.0 - 2.0 * t))
    }
}

/// A play's Torches Only knobs, eased from one place's to the next.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ease {
    going: Option<Going>,
}

impl Ease {
    /// `g` (Traced Light as the options have it) with the knobs of the place
    /// at `at` (world, x, z; `None` with no player, everywhere's), eased
    /// there from the last frame's over `EASE_MS`; the first frame of Torches
    /// Only takes them at once. Unchanged unless Torches Only, which then
    /// starts again from the place's own.
    pub fn apply(&mut self, g: Gi, at: Option<(i32, f32, f32)>, now: i64) -> Gi {
        if g.torches_knobs().is_none() {
            self.going = None;
            return g;
        }
        let (to, place) = at.map_or((TORCHES, None), |(w, x, z)| torches_at(w, x, z));
        let going = match self.going {
            None => {
                if let Some(p) = place {
                    crate::say(&format!("lighting: Dark Places' Torches Only as {p}'s own ({})", knobs(to)));
                }
                Going { from: to, to, began: now, place, said: true }
            }
            Some(was) if was.to != to => {
                let from = was.at(now);
                crate::say(&format!("lighting: Dark Places' Torches Only easing to {} over {} ms ({})", place.map_or("its own everywhere".to_string(), |p| format!("{p}'s own")), EASE_MS, knobs(to)));
                Going { from, to, began: now, place, said: false }
            }
            Some(was) => was,
        };
        let k = going.at(now);
        let mut going = going;
        if !going.said && k == going.to {
            going.said = true;
            crate::say(&format!("lighting: Dark Places' Torches Only eased in: {} ({})", going.place.map_or("everywhere's", |p| p), knobs(k)));
        }
        self.going = Some(going);
        g.torches(k)
    }
}

/// The knobs for the log.
fn knobs(t: Torches) -> String {
    format!("lamps x{:.2}, reach x{:.2}, exposure up to {:.2}, key {:.3}", t.points, t.reach, t.indoor, t.key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use render::rt::{Dark, GiMode};

    const OWN_KLICKANON: Torches = Torches { points: 2.0, reach: 2.0, indoor: 3.0, key: 0.035 };
    const OWN_GUK: Torches = OWN_KLICKANON;

    /// The look test's spots: Klick'Anon's room, hall and corner and its
    /// merchant's spot (the real-menu test's) are the city's word and take
    /// its own, Guk's pool and lantern wall and its deepest froglok Guk's;
    /// Neriak's plaza and chain lamp, Blackburrow's door, Freeport's street,
    /// the Klick'Anon coast, Grobb and Hazinak take Torches Only's, and so
    /// does another world at Klick'Anon's place.
    #[test]
    fn klickanon_has_its_own_and_nowhere_else() {
        for (x, z) in [(23800.0, 6125.0), (23780.0, 6142.0), (23794.1, 6153.5), (23460.0, 6488.0)] {
            assert_eq!(zone_at(0, x, z), Some(KLICKANON), "{x} {z}");
            assert_eq!(torches_at(0, x, z), (OWN_KLICKANON, Some("Klick'Anon")), "{x} {z}");
        }
        for (x, z) in [(24629.1, 28950.7), (24744.2, 29337.4)] {
            assert_eq!(zone_at(0, x, z), Some(GUK), "{x} {z}");
            assert_eq!(torches_at(0, x, z), (OWN_GUK, Some("Guk")), "{x} {z}");
        }
        for (what, x, z) in [
            ("Neriak's plaza", 25087.0, 8786.0),
            ("Neriak's chain lamp", 25099.7, 8762.0),
            ("Blackburrow", 12924.0, 12620.0),
            ("Freeport", 25300.0, 15200.0),
            ("the Klick'Anon coast's pirates", 25410.1, 6519.1),
            ("Grobb", 25257.0, 31226.0),
            ("Hazinak", 25130.0, 27159.0),
        ] {
            assert_ne!(zone_at(0, x, z), Some(KLICKANON), "{what}");
            assert_eq!(torches_at(0, x, z), (TORCHES, None), "{what}");
        }
        assert_eq!(zone_at(0, 25300.0, 15200.0), Some(358), "the control: Freeport's word, as the map names it");
        assert_eq!(torches_at(1, 23794.1, 6153.5), (TORCHES, None), "Rathe at Klick'Anon's place");
        assert_eq!(zone_at(0, -10.0, 6153.5), None, "off the grid");
    }

    #[test]
    fn a_world_file_is_its_world() {
        assert_eq!(world_of_file("TUNARIA.ESF"), Some(0));
        assert_eq!(world_of_file("tunaria.esf"), Some(0));
        assert_eq!(world_of_file("C:\\x\\RATHE.ESF"), Some(1));
        assert_eq!(world_of_file("CHAR.ESF"), None);
    }

    /// In play: in Klick'Anon at once on the first frame; out of it the
    /// knobs go back to Torches Only's over a second, smoothly, there
    /// exactly at a second and held; back in the same. Painted Fill is left
    /// as it is and the next Torches Only starts from the place's own.
    #[test]
    fn the_knobs_ease_over_a_second() {
        let t = Gi::with(GiMode::Bounce).dark(Dark::Torches);
        let city = Some((0, 23794.1, 6153.5));
        let plaza = Some((0, 25087.0, 8786.0));
        let mut e = Ease::default();
        assert_eq!(e.apply(t, city, 0).torches_knobs(), Some(OWN_KLICKANON), "at once on the first frame");
        assert_eq!(e.apply(t, city, 16).torches_knobs(), Some(OWN_KLICKANON));
        // walked out at 100
        let a = e.apply(t, plaza, 100).torches_knobs().unwrap();
        assert_eq!(a, OWN_KLICKANON, "the ease begins where it was");
        let mid = e.apply(t, plaza, 600).torches_knobs().unwrap();
        assert!(mid.points > 2.0 && mid.points < 3.0 && mid.indoor > 3.0 && mid.indoor < 4.0, "half way: {mid:?}");
        assert!((mid.points - 2.5).abs() < 1e-4, "smooth, half way at half the time: {mid:?}");
        let near = e.apply(t, plaza, 1050).torches_knobs().unwrap();
        assert!(near.points > mid.points && near.points < 3.0, "{near:?}");
        assert_eq!(e.apply(t, plaza, 1100).torches_knobs(), Some(TORCHES), "there at a second");
        assert_eq!(e.apply(t, plaza, 5000).torches_knobs(), Some(TORCHES), "held");
        // back in, turned round half way back out
        e.apply(t, city, 6000);
        let half = e.apply(t, city, 6500).torches_knobs().unwrap();
        let turned = e.apply(t, plaza, 6500).torches_knobs().unwrap();
        assert_eq!(turned, half, "turned round from where it was, no jump");
        assert_eq!(e.apply(t, plaza, 7500).torches_knobs(), Some(TORCHES));
        // from one place's own to another's alike: nothing to ease, nothing said
        let guk = Some((0, 24629.1, 28950.7));
        e.apply(t, city, 7600);
        e.apply(t, city, 8700);
        assert_eq!(e.apply(t, guk, 8716).torches_knobs(), Some(OWN_GUK));
        // Painted Fill: untouched, and Torches Only again starts at the place's
        let f = Gi::with(GiMode::Bounce).dark(Dark::Fill);
        assert_eq!(e.apply(f, city, 9000), f);
        assert_eq!(e.apply(t, city, 9016).torches_knobs(), Some(OWN_KLICKANON), "at once, not eased");
        // no player: everywhere's
        let mut n = Ease::default();
        assert_eq!(n.apply(t, None, 0), t);
    }

    /// A shot by its spawn: Klick'Anon's own there, Torches Only's in
    /// Neriak, Painted Fill as it is.
    #[test]
    fn a_shot_takes_its_spawns_place() {
        let t = Gi::with(GiMode::Bounce).dark(Dark::Torches);
        assert_eq!(at_place(t, 0, 23800.0, 6125.0).torches_knobs(), Some(OWN_KLICKANON));
        assert_eq!(at_place(t, 0, 25087.0, 8786.0), t);
        let f = Gi::with(GiMode::Bounce).dark(Dark::Fill);
        assert_eq!(at_place(f, 0, 23800.0, 6125.0), f);
    }
}
