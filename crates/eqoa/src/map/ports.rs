//! Where the wizards' and druids' port spells land, marked on the map (a
//! player's request, Heirloom ticket 4782, approved by the owner 2026-12-16):
//! a badge with "W", "D" or "WD", its card the spells and their levels, at
//! the places go-eqoa-server lands them. They go with the other markers
//! (`markers`: Map Markers hides them all). A port that lands beside a coach
//! (Freeport's, Highpass Hold's) has no badge of its own over the coach's
//! horseshoe: the coach's card says it.

use super::markers_data::COACHES;

/// A place ports land at.
#[derive(Clone, Copy, Debug)]
pub struct Port {
    pub place: &'static str,
    /// `gWorldInfo`'s index
    pub world: i32,
    /// (x, z), game units
    pub at: [f32; 2],
    /// the wizard's spells that land there, and the level of each
    pub wizard: &'static [(&'static str, u8)],
    /// the druid's
    pub druid: &'static [(&'static str, u8)],
}

/// The badge's fill: a wizard's, a druid's, both's; and its letters.
pub const WIZARD: [f32; 4] = [0.12, 0.2, 0.62, 1.0];
pub const DRUID: [f32; 4] = [0.08, 0.4, 0.14, 1.0];
pub const BOTH: [f32; 4] = [0.05, 0.36, 0.42, 1.0];
pub const LETTERS: [f32; 4] = [0.92, 0.95, 1.0, 1.0];

/// How near a coach a port is said on the coach's card instead.
const BESIDE: f32 = 60.0;

impl Port {
    pub fn letters(&self) -> &'static str {
        match (self.wizard.is_empty(), self.druid.is_empty()) {
            (false, false) => "WD",
            (true, _) => "D",
            _ => "W",
        }
    }

    pub fn fill(&self) -> [f32; 4] {
        match self.letters() {
            "WD" => BOTH,
            "D" => DRUID,
            _ => WIZARD,
        }
    }

    /// Its spells, a line a class: "Wizard: Baga Gate (20), Baga Portal (25)".
    pub fn lines(&self) -> Vec<String> {
        [("Wizard", self.wizard), ("Druid", self.druid)]
            .into_iter()
            .filter(|(_, s)| !s.is_empty())
            .map(|(class, s)| format!("{}: {}", lang::text(class), s.iter().map(|(n, l)| format!("{n} ({l})")).collect::<Vec<_>>().join(", ")))
            .collect()
    }

    /// The coach it lands beside, if any (its index).
    pub fn coach(&self) -> Option<usize> {
        COACHES.iter().position(|c| c.world == self.world && (c.at[0] - self.at[0]).hypot(c.at[1] - self.at[1]) < BESIDE)
    }
}

/// The ports that land beside coach `i`.
pub fn beside(i: usize) -> impl Iterator<Item = &'static Port> {
    PORTS.iter().filter(move |p| p.coach() == Some(i))
}

pub const PORTS: [Port; 27] = [
    Port { place: "Zentar's Keep", world: 0, at: [5215.3, 6474.4], wizard: &[("Zentar's Keep Portal", 45)], druid: &[] },
    Port { place: "Melton, in Druid's Watch", world: 0, at: [6310.9, 18533.9], wizard: &[("Melton Gate", 29), ("Melton Portal", 35), ("Melton Evacuation", 37)], druid: &[] },
    Port { place: "Surefall Glade", world: 0, at: [9282.0, 12312.3], wizard: &[], druid: &[("Jaggedpine Circle", 27)] },
    Port { place: "Wymondham", world: 0, at: [10570.5, 12341.5], wizard: &[("Wymondham Portal", 40)], druid: &[] },
    // the Escape's own spot is 160 off the Gate's: one badge
    Port { place: "Kelinar", world: 0, at: [12487.3, 25490.2], wizard: &[("Kelinar's Gate", 44), ("Kelinar's Escape", 44)], druid: &[] },
    Port { place: "Cazic-Thule", world: 0, at: [15371.3, 30679.4], wizard: &[("Cazic Thule Portal", 45)], druid: &[] },
    Port { place: "Baga Village", world: 0, at: [15671.1, 11918.1], wizard: &[("Baga Gate", 20), ("Baga Portal", 25)], druid: &[] },
    Port { place: "Highpass Hold", world: 0, at: [16778.9, 15353.9], wizard: &[("Highpass Evacuation", 47)], druid: &[] },
    Port { place: "Stone Watchers", world: 0, at: [19045.0, 30541.0], wizard: &[("Stonewatcher's Portal", 50)], druid: &[] },
    Port { place: "Desert Hate", world: 0, at: [19546.2, 20370.7], wizard: &[("Desert Hate Portal", 35)], druid: &[] },
    Port { place: "Saerk Towers", world: 0, at: [20333.3, 12333.3], wizard: &[], druid: &[("Kithicor Circle", 37)] },
    Port { place: "Kara Village", world: 0, at: [21329.2, 7650.9], wizard: &[("Nerius Gate", 16), ("Nerius Escape", 16), ("Nerius Portal", 23)], druid: &[] },
    Port { place: "Northern Ro, in Muniel's Tea Garden", world: 0, at: [22233.2, 19020.1], wizard: &[("North Ro Gate", 39), ("North Ro Portal", 43)], druid: &[] },
    Port { place: "Sslathis", world: 0, at: [22708.7, 29311.9], wizard: &[("Sslathis Gate", 24), ("Sslathis Escape", 24), ("Sslathis Portal", 30)], druid: &[] },
    Port { place: "The Commons, in Mu Lin's Reach", world: 0, at: [22910.9, 13572.5], wizard: &[("Commons Gate", 34), ("Commons Escape", 34)], druid: &[] },
    Port { place: "Sycamore Joy's Rest", world: 0, at: [22963.0, 23015.3], wizard: &[], druid: &[("Sycamor Circle", 47)] },
    Port { place: "Freeport", world: 0, at: [25273.7, 15722.1], wizard: &[("Freeport Evacuation", 27)], druid: &[] },
    Port { place: "Dead Hills, the lizardman ruins", world: 1, at: [4380.0, 7090.0], wizard: &[("Astral Displacement", 53)], druid: &[("Astral Displacement", 53)] },
    Port { place: "The Prophet of Envar's tower", world: 1, at: [5276.4, 9261.2], wizard: &[("Envaric Acension", 60)], druid: &[("Envaric Acension", 60)] },
    Port { place: "Dead Hills", world: 1, at: [5650.0, 7647.0], wizard: &[("Dead Hills Port", 55)], druid: &[("Dead Hills Port", 55)] },
    Port { place: "Cyclops Fortress", world: 1, at: [6257.0, 2703.0], wizard: &[("Rathe Mountains Portal", 50)], druid: &[("Circle of Rathe", 50)] },
    Port { place: "Kerra Isle", world: 2, at: [5624.6, 7792.8], wizard: &[], druid: &[("Toxxulia Circle", 57)] },
    Port { place: "Arcadin", world: 2, at: [8827.7, 4321.7], wizard: &[("Odus Gate", 55), ("Odus Escape", 55), ("Odus Portal", 57)], druid: &[] },
    Port { place: "Theatre Bizarre", world: 2, at: [8856.9, 11537.4], wizard: &[("Theatre Bizarre Portal", 60)], druid: &[] },
    Port { place: "Stonebrunt Mountains", world: 2, at: [8961.7, 7092.4], wizard: &[("Stonebrunt Portal", 55)], druid: &[("Circle of Stonebrunt", 55)] },
    Port { place: "South Barren Coast", world: 2, at: [10915.0, 9800.0], wizard: &[("Barrens Coast Portal", 50)], druid: &[("Circle of Barren Coast", 50)] },
    Port { place: "The Plane of Sky", world: 4, at: [4834.8, 5524.7], wizard: &[("Sky Portal", 60)], druid: &[("Sky Portal", 60)] },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::markers::{Marker, of_world};

    /// Every port is on the map once: by its own badge, or, beside a coach, on
    /// the coach's card, where no badge covers the horseshoe.
    #[test]
    fn every_port_is_on_the_map_once() {
        let mut by_coach = Vec::new();
        for (i, p) in PORTS.iter().enumerate() {
            assert!(!p.lines().is_empty(), "{}: no spell", p.place);
            let marked = of_world(p.world).filter(|m| *m == Marker::Port(i)).count();
            match p.coach() {
                None => assert_eq!(marked, 1, "{}", p.place),
                Some(c) => {
                    assert_eq!(marked, 0, "{}", p.place);
                    let card = Marker::Coach(c).card();
                    assert!(p.lines().iter().all(|l| card.iter().any(|(t, _)| t.contains(l.as_str()))), "{}: {card:?}", p.place);
                    by_coach.push(p.place);
                }
            }
        }
        assert_eq!(by_coach, ["Highpass Hold", "Freeport"]);
    }

    #[test]
    fn a_ports_card_says_its_spells() {
        let i = PORTS.iter().position(|p| p.place == "Cyclops Fortress").unwrap();
        let card: Vec<String> = Marker::Port(i).card().into_iter().map(|(t, _)| t).collect();
        assert_eq!(card, ["Port: Cyclops Fortress", "Wizard: Rathe Mountains Portal (50)", "Druid: Circle of Rathe (50)"]);
        assert_eq!((PORTS[i].letters(), PORTS[i].fill()), ("WD", BOTH));
    }
}
