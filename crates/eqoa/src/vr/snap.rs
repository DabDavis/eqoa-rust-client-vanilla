//! Snap Turn (Extended > System > VR (Early Alpha)): in the headset a push to the
//! side of the camera's stick, or a turning key, turns by a step at once
//! (`mouse::turn_right`), easier on the stomach than the view sliding round.
//! Held, the steps come no faster than the game's own quarter turn a second.

use vi::fpu::{Ee, F};

/// The push that turns, and the one it must come back under to turn again.
const PRESS: f32 = 0.6;
const LET_GO: f32 = 0.4;

#[derive(Default)]
pub struct Snap {
    /// The way held, -1 or 1 (right); 0 let go.
    way: i32,
    /// The game's frames since its last step.
    held: u32,
}

impl Snap {
    /// A frame drawn with the push at `x` (right 1), steps of `degrees`,
    /// `game_frame` one of the game's (`frames.rs`): the way to turn a step
    /// now, 1 right, -1 left, 0 none.
    pub fn frame(&mut self, x: f32, degrees: u8, game_frame: bool) -> i32 {
        let f = F::<Ee>::new;
        let x = f(x);
        let way = if f(PRESS) < x {
            1
        } else if x < f(-PRESS) {
            -1
        } else if (self.way > 0 && f(LET_GO) < x) || (self.way < 0 && x < f(-LET_GO)) {
            self.way
        } else {
            0
        };
        if way != self.way {
            (self.way, self.held) = (way, 0);
            return way;
        }
        self.held += (way != 0 && game_frame) as u32;
        // 90 degrees in the game's 30 frames
        if way == 0 || self.held * 3 < degrees as u32 {
            return 0;
        }
        self.held = 0;
        way
    }
}

/// A step's angle.
pub fn angle(degrees: u8) -> F<Ee> {
    F::new((degrees as f32).to_radians())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The times of the steps, each its way, at a display of `hz`: `push` by
    /// the second.
    fn steps(hz: f64, degrees: u8, push: impl Fn(f64) -> f32) -> Vec<(f64, i32)> {
        let (mut s, mut frames) = (Snap::default(), crate::frames::Frames::default());
        (0..(3.0 * hz) as usize)
            .map(|k| k as f64 / hz)
            .filter_map(|t| {
                let way = s.frame(push(t), degrees, frames.due(t * 1000.0));
                (way != 0).then_some((t, way))
            })
            .collect()
    }

    /// A press is one step, its way, at any rate; trembling about the edge is
    /// still the one press, and a push short of it none. The control: let go
    /// and pressed again, two.
    #[test]
    fn a_press_is_one_step() {
        for hz in [30.0, 72.0, 165.0] {
            let ways = |push: &dyn Fn(f64) -> f32| steps(hz, 30, push).iter().map(|s| s.1).collect::<Vec<_>>();
            let press = |t: f64, x: f32| if (0.5..0.7).contains(&t) { x } else { 0.0 };
            assert_eq!(ways(&|t| press(t, 1.0)), [1], "{hz}");
            assert_eq!(ways(&|t| press(t, -1.0)), [-1], "{hz}");
            assert_eq!(ways(&|t| press(t, if (t * hz) as i64 % 2 == 0 { 0.65 } else { 0.5 })), [1], "{hz}: trembling");
            assert!(ways(&|t| press(t, 0.5)).is_empty(), "{hz}: a light push");
            assert_eq!(ways(&|t| press(t, 1.0) + press(t - 1.0, 1.0)), [1, 1], "{hz}: the control");
            assert_eq!(ways(&|t| if t < 0.1 { 1.0 } else if t < 0.2 { -1.0 } else { 0.0 }), [1, -1], "{hz}: across");
        }
    }

    /// Held, the steps come at the game's quarter turn a second at any
    /// display's rate: a third of a second for 30 degrees, a half for 45. The
    /// control: a count of the frames drawn would come over five times as
    /// often at 165 as at 30.
    #[test]
    fn held_it_turns_at_the_games_pace() {
        for (degrees, gap) in [(30, 1.0 / 3.0), (45, 0.5)] {
            for hz in [30.0, 165.0] {
                let at = steps(hz, degrees, |_| 1.0);
                assert_eq!(at.len(), (3.0f64 / gap).round() as usize, "{degrees} at {hz}: {at:?}");
                for (k, (t, _)) in at.iter().enumerate() {
                    assert!((t - k as f64 * gap).abs() < 0.04, "{degrees} at {hz}: {at:?}");
                }
            }
        }
        let mut s = Snap::default();
        let drawn = (0..495).filter(|_| s.frame(1.0, 30, true) != 0).count();
        assert!(drawn > 5 * 9, "the control: {drawn}");
    }
}
