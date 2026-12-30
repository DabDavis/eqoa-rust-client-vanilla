//! The game's time in a headset's frame.
//!
//! The runtime says when a frame will be shown, a whole number of the
//! headset's periods after the last. The game's own clock is read once the
//! frame is begun, which wakes early or late by milliseconds, so a walk drawn
//! by it goes in uneven steps while the head goes by the runtime's times: the
//! world shakes against the head. So in a headset the frame's time steps by
//! the times shown, and is only led, slowly, after the game's clock, which
//! everything between the frames still goes by.

/// Ahead of the clock by this much (ms): what the clock stamped before the
/// frame (a key, a packet) stays in its past, however early it woke.
const LEAD_MS: f64 = 5.0;
/// Of what the time is off, this much is put right a frame, and at most
/// `SLEW` of the frame's step.
const GAIN: f64 = 0.02;
const SLEW: f64 = 0.02;
/// Off by more, or a step longer than this (a stall, a loading screen, the
/// headset taken off): begun again from the clock.
const LOST_MS: f64 = 60.0;
const STALL_MS: f64 = 250.0;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    /// The last headset frame: when it is shown (ns, the runtime's), and the
    /// time the game had in it (ms).
    last: Option<(i64, f64)>,
}

impl Pace {
    /// The time of the last frame that was a headset's.
    pub fn at(&self) -> Option<f64> {
        self.last.map(|l| l.1)
    }

    /// The frame's time (ms), never before the last one's: `clock` is the
    /// game's now, `shown` when the headset shows the frame (None, no
    /// headset's: the clock's).
    pub fn frame(&mut self, clock: f64, shown: Option<i64>) -> f64 {
        let Some(shown) = shown else {
            // (the lead let run out)
            return match self.last {
                Some((_, at)) if at > clock && at - clock <= LOST_MS => at,
                _ => {
                    self.last = None;
                    clock
                }
            };
        };
        let want = clock + LEAD_MS;
        let at = match self.last {
            None => want,
            Some((was, at)) => {
                let step = (shown - was) as f64 / 1e6;
                let on = at + step;
                if step <= 0.0 || step > STALL_MS || (want - on).abs() > LOST_MS {
                    want.max(at)
                } else {
                    on + ((want - on) * GAIN).clamp(-SLEW * step, SLEW * step)
                }
            }
        };
        self.last = Some((shown, at));
        at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Frames shown every `every` periods of `period` ms, begun up to `late`
    /// ms late: the steps by the clock and by `Pace`, once settled.
    fn steps(period: f64, every: &[u32], late: f64) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let (mut pace, mut seed, mut shown) = (Pace::default(), 0x2545_F491u32, 1e12);
        let (mut clock, mut paced, mut truth) = (vec![], vec![], vec![]);
        for k in 0..3000 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let step = period * every[k % every.len()] as f64;
            shown += step;
            // the clock's own zero is another, and it runs 0.01% fast
            let now = (shown - 1e12) * 1.0001 + 777.0 + (seed % 1001) as f64 / 1000.0 * late;
            clock.push(now);
            paced.push(pace.frame(now, Some((shown * 1e6) as i64)));
            truth.push(step);
        }
        let ends = |v: &[f64]| v.windows(2).map(|w| w[1] - w[0]).skip(1000).collect::<Vec<_>>();
        for (c, p) in clock.iter().zip(&paced) {
            assert!(p - c > -late - 1.0 && p - c < LEAD_MS + late + 1.0, "{p} against {c}");
        }
        (ends(&clock), ends(&paced), truth[1001..].to_vec())
    }

    fn worst(steps: &[f64], truth: &[f64]) -> f64 {
        steps.iter().zip(truth).map(|(s, t)| (s - t).abs()).fold(0.0, f64::max)
    }

    /// At a headset's rates, at half and a quarter of them, and where some
    /// frames miss: the steps are those shown, whenever the frame woke.
    #[test]
    fn the_steps_are_those_the_headset_shows() {
        for hz in [72.0, 80.0, 90.0, 120.0] {
            for every in [&[1][..], &[2], &[4], &[1, 1, 2], &[2, 1, 3, 1]] {
                let (clock, paced, truth) = steps(1000.0 / hz, every, 6.0);
                assert!(worst(&clock, &truth) > 4.0, "the clock alone shakes");
                assert!(worst(&paced, &truth) < 0.3, "{hz} {every:?}: {}", worst(&paced, &truth));
            }
        }
    }

    /// What was stamped before the frame is in its past.
    #[test]
    fn the_frame_is_not_before_the_clock() {
        let mut pace = Pace::default();
        for k in 0..500 {
            let clock = 1000.0 + k as f64 * 12.5 + (k % 4) as f64;
            assert!(pace.frame(clock, Some(k * 12_500_000)) >= clock);
        }
    }

    /// Never back, and with the clock again at once: after a stall, a jump of
    /// the runtime's times either way, and the headset gone and come back.
    #[test]
    fn it_begins_again_from_the_clock() {
        let mut pace = Pace::default();
        let mut last = 0.0;
        let mut go = |clock: f64, shown: Option<i64>| {
            let at = pace.frame(clock, shown);
            assert!(at >= last, "{at} after {last}");
            last = at;
            at
        };
        go(100.0, Some(5_000_000_000));
        go(112.0, Some(5_012_500_000));
        assert_eq!(go(5000.0, Some(9_900_000_000)), 5000.0 + LEAD_MS);
        assert_eq!(go(5012.0, Some(1_000_000)), 5012.0 + LEAD_MS, "times that went back");
        assert_eq!(go(5100.0, Some(2_000_000)), 5100.0 + LEAD_MS, "a clock that went on alone");
        assert_eq!(go(5101.0, None), 5100.0 + LEAD_MS, "flat again: the lead held");
        assert_eq!(go(5106.0, None), 5106.0);
        assert_eq!(go(5107.0, None), 5107.0);
        assert_eq!(go(5120.0, Some(2_100_000)), 5120.0 + LEAD_MS, "back in the headset");
    }

    /// With no headset it is the clock, to the bit.
    #[test]
    fn flat_play_is_the_clocks() {
        let mut pace = Pace::default();
        for clock in [0.0, 1.25, 16.7, 16.7, 900.123] {
            assert_eq!(pace.frame(clock, None), clock);
        }
    }
}
