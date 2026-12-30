//! A creature nothing is heard of keeps to its floor (petition 8125: "this tae
//! ew is pathing off the platform into the air, floating").
//!
//! CLIENT carries a creature along the velocity of its last update until the
//! next one (`ExtrapolateMove`), onto any floor within 1.5 over and under it,
//! and at the height it had where there is none (`vi::creature`). go-eqoa-server
//! says where a walking creature is ten times a second, so that is half a unit
//! past an edge at the most, and nothing to see. On a line that loses what it
//! is sent for a second or two it is ten: a lizardman walking a pyramid's top went
//! on over its side, and hung in the air until the line was back.
//!
//! So a creature on foot (`jump::FLOOR_GAITS`) not heard of for `LATE_MS`,
//! come to where no floor is found, goes back to the last place it had one, eased
//! there as an update eases it, and stands until it is heard of. One heard of in
//! time is CLIENT's to the bit, over an edge or not; so is one that swims, one in
//! the air, and one whose own update found no floor (a drake on the wing).

use crate::jump::FLOOR_GAITS;

/// How long nothing is heard of a creature before its floor's edge holds it
/// (ms): two updates' time (a healthy line's gaps between two were 135 at the most).
pub const LATE_MS: i64 = 200;

/// A place, and how a creature stood in it.
pub type Place = ([f32; 3], [f32; 3]);

/// Where a creature last had a floor since its last update (`Play::footing`,
/// by slot).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Footing {
    at: Option<Place>,
    held: bool,
}

impl Footing {
    /// An update of it, which found a floor under its `place` or not.
    pub fn heard(floor: bool, place: Place) -> Footing {
        Footing { at: floor.then_some(place), held: false }
    }

    /// A frame's step brought it to `place`, over a `floor` or not, its gait
    /// `state`, its last update `silent` ms ago: where it stands instead when its
    /// edge holds it, and whether that is from this frame on.
    pub fn step(&mut self, floor: bool, place: Place, state: u8, silent: i64) -> Option<(Place, bool)> {
        let was = self.held;
        if !was {
            if floor {
                self.at = Some(place);
                return None;
            }
            self.held = silent >= LATE_MS && FLOOR_GAITS.contains(&state);
        }
        Some((self.at.filter(|_| self.held)?, !was))
    }

    /// Held at its edge: it stands there.
    pub fn held(&self) -> bool {
        self.held && self.at.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vi::fpu::{Ee, F};
    use vi::vect::Vect3;

    /// The pyramid of petition 8125 (Tunaria, 14868, 30981: the landing of its
    /// ramp, a floor at 102.88 that ends at x 14876.9, eight over the pyramid's
    /// face), a creature walking east over the side at 4.92, a frame every 16 ms:
    /// where it is after each, and whether it stands.
    fn walk(heard_every: i64, ms: i64, held: bool, state: u8) -> Option<Vec<([f32; 3], bool)>> {
        let mut world = crate::walker::tests::tunaria_round(14868.0, 30981.0)?;
        let vel = Vect3::<Ee>::of(4.92, 0.0, 0.0);
        let (mut p, mut h) = (Vect3::<Ee>::of(14874.0, 102.9, 30981.0), Vect3::<Ee>::of(1.57, 0.0, 0.0));
        let floor = crate::jump::ground(&mut world, -1, 0, false, &mut p, &mut h);
        assert!(floor, "it starts on the landing");
        let mut footing = Footing::heard(floor, (p.to_array(), h.to_array()));
        let mut last = 0;
        let mut out = Vec::new();
        for t in (16..=ms).step_by(16) {
            if heard_every > 0 && t - last >= heard_every {
                // an update: where the server has it, which here goes with it
                last = t;
                footing = Footing::heard(crate::jump::ground(&mut world, -1, 0, false, &mut p, &mut h), (p.to_array(), h.to_array()));
            }
            let floor = crate::jump::extrapolate_move(&mut world, -1, 0, None, &vel, F::new(0.016), &mut p, &mut h);
            if held && let Some(((at, hpr), _)) = footing.step(floor, (p.to_array(), h.to_array()), state, t - last) {
                (p, h) = (Vect3::of(at[0], at[1], at[2]), Vect3::of(hpr[0], hpr[1], hpr[2]));
            }
            out.push((p.to_array(), footing.held()));
        }
        Some(out)
    }

    /// Not heard of for 2.4 s, the walker goes no more than `LATE_MS` of its way past the
    /// landing's side, and stands at it from then on, on the landing's floor.
    /// The controls: CLIENT's own ends eight units out in the air at the
    /// landing's height (what the ticket saw); one heard of every 100 ms, and
    /// one in the air or in water, are CLIENT's to the bit.
    #[test]
    fn a_creature_not_heard_of_stands_at_the_edge_of_its_floor() {
        let Some(client) = walk(0, 2400, false, 1) else { return };
        let (end, _) = client[client.len() - 1];
        assert!(end[0] > 14885.0 && (end[1] - 102.88).abs() < 0.2, "the control: out in the air, {end:?}");
        let ours = walk(0, 2400, true, 1).unwrap();
        let far = ours.iter().map(|(p, _)| p[0]).fold(0.0, f32::max);
        let (end, stands) = ours[ours.len() - 1];
        assert!(stands && (14876.0..14877.5).contains(&end[0]) && (end[1] - 102.88).abs() < 0.2, "at its edge: {end:?}");
        assert!(far - end[0] < 4.92 * LATE_MS as f32 * 0.001 + 0.2, "never farther than {far}");
        let first = ours.iter().position(|(_, s)| *s).unwrap();
        assert!(ours[first..].iter().all(|(p, s)| *s && *p == end), "it stays there");
        let bits = |v: &[([f32; 3], bool)]| v.iter().map(|(p, _)| p.map(f32::to_bits)).collect::<Vec<_>>();
        assert_eq!(bits(&walk(100, 2400, true, 1).unwrap()), bits(&walk(100, 2400, false, 1).unwrap()), "heard of in time: CLIENT's");
        for state in [6, 12, 13] {
            assert_eq!(bits(&walk(0, 2400, true, state).unwrap()), bits(&client), "gait {state}: CLIENT's");
        }
    }

    /// The rules one at a time: a floor found moves the footing on; none found
    /// holds it only once it is late, on foot, and had a floor since its
    /// update; held, it stays though a later step would find a floor; heard
    /// of, it goes on.
    #[test]
    fn what_holds_a_creature_at_its_edge() {
        let at = |x: f32| ([x, 0.0, 0.0], [0.0; 3]);
        let mut f = Footing::heard(true, at(1.0));
        assert_eq!(f.step(true, at(2.0), 1, 900), None, "a floor under it");
        assert_eq!(f.step(false, at(3.0), 1, LATE_MS - 1), None, "in time");
        assert!(!f.held());
        assert_eq!(f.step(false, at(4.0), 1, LATE_MS), Some((at(2.0), true)), "late: back to its last floor");
        assert!(f.held());
        assert_eq!(f.step(true, at(2.1), 1, LATE_MS + 16), Some((at(2.0), false)), "it stays");
        f = Footing::heard(true, at(5.0));
        assert!(!f.held());
        assert_eq!(f.step(true, at(5.1), 1, 0), None, "heard of: on its way again");
        let mut flier = Footing::heard(false, at(1.0));
        assert_eq!(flier.step(false, at(2.0), 1, 5000), None, "no floor since its update");
        assert!(!flier.held());
        let mut swimmer = Footing::heard(true, at(1.0));
        assert_eq!(swimmer.step(false, at(2.0), 12, 5000), None, "in water");
        assert_eq!(swimmer.step(false, at(2.0), 6, 5000), None, "in the air");
    }
}
