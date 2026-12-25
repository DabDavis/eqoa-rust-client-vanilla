//! Nintendo's Switch Pro Controller (057E:2009, and the 8BitDo pads that
//! pass for one), its input reports read as the controller lays them out.
//!
//! Over USB it streams report 0x30, and its HID descriptor describes that
//! report wrongly: it has buttons 1 to 8 in the byte that is the report's
//! counter and 9 to 14 in the battery's, and the sticks across the buttons'
//! bytes. Windows.Gaming.Input (gilrs's) reads by the descriptor, so the
//! face buttons and the shoulders pressed themselves without end (Slagbreath
//! petition 7000, "a constant spam of unusable inputs"; Firefox had the same,
//! its bug 1704419, and reads the report itself since). The layouts are SDL's
//! (`SDL_hidapi_switch.c`) and Firefox's (`ParseSwitchProReport`).
//!
//! Nothing is written to the controller: over USB it sends 0x30 unasked, and
//! on Bluetooth its reduced report 0x3F until another program (Steam) asks
//! for the full one, which is read too. So it does not rumble.

use super::PsPad;

pub const NINTENDO: u16 = 0x057E;
pub const SWITCH_PRO: u16 = 0x2009;

/// A stick's middle, in the 12 bits a full report gives an axis.
const MIDDLE: i32 = 2048;
/// How far from `MIDDLE` a stick may rest.
const REST: i32 = 300;
/// How still a stick is at rest from one report to the next, and for how
/// many reports before its place is taken for its middle.
const STILL: i32 = 12;
const STILL_REPORTS: u8 = 8;
/// How far a stick goes before it has been seen to go further (SDL's start:
/// 0.7 of 0.7 of the middle, its default calibration).
const REACH: i32 = 1003;

/// The sticks' middles and reach, learned from what they send: a full report
/// has them as measured, and the calibration that goes with them is in the
/// controller's memory, which is read only by writing to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sticks {
    /// whether the reports were full ones (the reduced one's are scaled
    /// another way: learned afresh when it changes)
    full: bool,
    /// left x and y, right x and y
    middle: [i32; 4],
    reach: [[i32; 2]; 4],
    last: [i32; 4],
    /// each stick's reports in a row at rest, `STILL_REPORTS` once learned
    still: [u8; 2],
}

impl Default for Sticks {
    fn default() -> Self {
        Sticks { full: true, middle: [MIDDLE; 4], reach: [[REACH; 2]; 4], last: [MIDDLE; 4], still: [0; 2] }
    }
}

impl Sticks {
    /// The axes as `PsPad` has them (0 left, 255 right, 128 at rest), of
    /// their 12 bits.
    fn read(&mut self, full: bool, raw: [i32; 4]) -> [u8; 4] {
        if self.full != full {
            *self = Sticks { full, ..Default::default() };
        }
        for (s, still) in self.still.iter_mut().enumerate() {
            if *still >= STILL_REPORTS {
                continue;
            }
            let at = [2 * s, 2 * s + 1];
            let rests = at.iter().all(|&k| (raw[k] - MIDDLE).abs() <= REST && (raw[k] - self.last[k]).abs() <= STILL);
            *still = if rests { *still + 1 } else { 0 };
            if *still == STILL_REPORTS {
                for k in at {
                    self.middle[k] = raw[k];
                }
            }
        }
        self.last = raw;
        std::array::from_fn(|k| {
            let v = raw[k] - self.middle[k];
            let reach = &mut self.reach[k][usize::from(v >= 0)];
            *reach = (*reach).max(v.abs());
            // to the nearest step, 128 of them down and 127 up
            let steps = if v >= 0 { 127 } else { 128 };
            (128 + v.signum() * ((v.abs() * steps + *reach / 2) / *reach)) as u8
        })
    }
}

/// A set of its own buttons as `PsPad`'s bits, by position: B is the bottom
/// one (cross), A the right (circle), Y the left (square), X the top
/// (triangle); - is Select and + Start, as its SDL mapping has them.
#[derive(Default)]
struct Held {
    face: u8,
    middle: u8,
    system: u8,
    triggers: [u8; 2],
}

fn held(bits: &[(bool, u8)]) -> u8 {
    bits.iter().filter(|b| b.0).fold(0, |a, b| a | b.1)
}

/// What a report holds (its ID first), its sticks by `sticks`; None for one
/// that holds no state (the answers to USB's own commands, 0x81).
pub fn parse(data: &[u8], sticks: &mut Sticks) -> Option<PsPad> {
    let (h, hat, full, raw) = match *data.first()? {
        // the full report, with the motion sensors after (0x30), or a
        // command's answer (0x21), or the infrared camera's (0x31)
        0x21 | 0x30 | 0x31 => {
            let d = data.get(..12)?;
            // 1 the counter, 2 the battery and the link
            let (right, shared, left) = (d[3], d[4], d[5]);
            let h = Held {
                face: held(&[(right & 0x04 != 0, 0x20), (right & 0x08 != 0, 0x40), (right & 0x01 != 0, 0x10), (right & 0x02 != 0, 0x80)]),
                middle: held(&[(left & 0x40 != 0, 0x01), (right & 0x40 != 0, 0x02), (shared & 0x01 != 0, 0x10), (shared & 0x02 != 0, 0x20), (shared & 0x08 != 0, 0x40), (shared & 0x04 != 0, 0x80)]),
                system: held(&[(shared & 0x10 != 0, 0x01)]),
                triggers: [if left & 0x80 != 0 { 255 } else { 0 }, if right & 0x80 != 0 { 255 } else { 0 }],
            };
            // two 12-bit axes in three bytes, up the greater
            let axes = |p: &[u8]| (p[0] as i32 | (p[1] as i32 & 0x0F) << 8, p[1] as i32 >> 4 | (p[2] as i32) << 4);
            let ((lx, ly), (rx, ry)) = (axes(&d[6..9]), axes(&d[9..12]));
            (h, hat_of(left), true, [lx, 2 * MIDDLE - ly, rx, 2 * MIDDLE - ry])
        }
        // Bluetooth's reduced report, sent when something changes
        0x3F => {
            let d = data.get(..12)?;
            let (a, b) = (d[1], d[2]);
            let h = Held {
                face: held(&[(a & 0x01 != 0, 0x20), (a & 0x02 != 0, 0x40), (a & 0x04 != 0, 0x10), (a & 0x08 != 0, 0x80)]),
                middle: held(&[(a & 0x10 != 0, 0x01), (a & 0x20 != 0, 0x02), (b & 0x01 != 0, 0x10), (b & 0x02 != 0, 0x20), (b & 0x04 != 0, 0x40), (b & 0x08 != 0, 0x80)]),
                system: held(&[(b & 0x10 != 0, 0x01)]),
                triggers: [if a & 0x40 != 0 { 255 } else { 0 }, if a & 0x80 != 0 { 255 } else { 0 }],
            };
            // 16 bits an axis, down the greater
            let axis = |k: usize| i32::from(u16::from_le_bytes([d[k], d[k + 1]])) >> 4;
            (h, d[3].min(8), false, [axis(4), axis(6), axis(8), axis(10)])
        }
        _ => return None,
    };
    Some(PsPad { sticks: sticks.read(full, raw), triggers: h.triggers, buttons: [h.face | hat, h.middle, h.system] })
}

/// The full report's four d-pad bits (down, up, right, left) as a hat: up 0,
/// then clockwise, 8 at rest; two opposite ways are neither.
fn hat_of(left: u8) -> u8 {
    let way = |less: u8, more: u8| i32::from(left & more != 0) - i32::from(left & less != 0);
    match (way(0x08, 0x04), way(0x02, 0x01)) {
        (0, -1) => 0,
        (1, -1) => 1,
        (1, 0) => 2,
        (1, 1) => 3,
        (0, 1) => 4,
        (-1, 1) => 5,
        (-1, 0) => 6,
        (-1, -1) => 7,
        _ => 8,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Model, take};
    use super::*;
    use crate::input::{Console, Latch, Report, bit};

    /// A stick's two 12-bit axes in their three bytes.
    fn pack(x: u16, y: u16) -> [u8; 3] {
        [x as u8, (x >> 8) as u8 | (y << 4) as u8, (y >> 4) as u8]
    }

    /// A USB report 0x30 (64 bytes): its counter, its three button bytes,
    /// the sticks.
    fn full(counter: u8, b: [u8; 3], l: (u16, u16), r: (u16, u16)) -> Vec<u8> {
        let mut d = vec![0u8; 64];
        d[..3].copy_from_slice(&[0x30, counter, 0x91]);
        d[3..6].copy_from_slice(&b);
        d[6..9].copy_from_slice(&pack(l.0, l.1));
        d[9..12].copy_from_slice(&pack(r.0, r.1));
        d
    }

    const MID: (u16, u16) = (2048, 2048);

    fn simple(a: u8, b: u8, hat: u8, sticks: [u16; 4]) -> Vec<u8> {
        let mut d = vec![0x3F, a, b, hat];
        d.extend(sticks.iter().flat_map(|s| s.to_le_bytes()));
        d
    }

    fn buttons(d: &[u8]) -> u16 {
        parse(d, &mut Sticks::default()).unwrap().report().buttons
    }

    /// Buttons 1 to 8 as the controller's own HID descriptor places them,
    /// which is how Windows.Gaming.Input reads it: the byte after the ID.
    fn by_descriptor(d: &[u8]) -> u16 {
        [bit::CROSS, bit::CIRCLE, bit::SQUARE, bit::TRIANGLE, bit::L1, bit::R1, bit::L2, bit::R2].iter().enumerate().filter(|(k, _)| d[1] >> k & 1 != 0).fold(0, |a, (_, b)| a | b)
    }

    /// Petition 7000: a controller on USB lying untouched, its counter
    /// running through every value, presses nothing in the game. The
    /// control: read by its descriptor, the same reports press buttons over
    /// and over.
    #[test]
    fn a_pad_left_alone_presses_nothing() {
        let keys = |ours: bool| {
            let (mut pad, mut latch, mut sticks) = (PsPad::default(), Latch::default(), Sticks::default());
            let mut c = Console::new();
            c.poll(Report::default(), true, false, false);
            let mut n = 0;
            for frame in 0..60u32 {
                let mut r = Report::default();
                for k in 0..4 {
                    let d = full((frame * 4 + k) as u8, [0; 3], (2100, 1990), (2010, 2075));
                    if ours {
                        take(Model::SwitchPro, false, &d, &mut pad, &mut latch, &mut sticks).unwrap();
                        r = pad.report();
                        r.buttons |= latch.take(r.buttons);
                    } else {
                        r.buttons = by_descriptor(&d);
                    }
                }
                r.rest(crate::input::dead_zone());
                n += c.poll(r, true, false, false).len();
            }
            n
        };
        assert_eq!(keys(true), 0);
        assert!(keys(false) > 50, "the control: {}", keys(false));
    }

    /// Every button of the full report, by position, whatever the counter
    /// says. Home and Capture are none of the game's.
    #[test]
    fn the_full_reports_buttons() {
        let of = |k: usize, m: u8| {
            let mut b = [0u8; 3];
            b[k] = m;
            for counter in [0, 0x55, 0xFF] {
                assert_eq!(buttons(&full(counter, b, MID, MID)), buttons(&full(1, b, MID, MID)));
            }
            buttons(&full(0, b, MID, MID))
        };
        assert_eq!([0x04, 0x08, 0x01, 0x02].map(|m| of(0, m)), [bit::CROSS, bit::CIRCLE, bit::SQUARE, bit::TRIANGLE], "B A Y X");
        assert_eq!([0x40, 0x80].map(|m| of(0, m)), [bit::R1, bit::R2]);
        assert_eq!([0x40, 0x80].map(|m| of(2, m)), [bit::L1, bit::L2]);
        assert_eq!([0x01, 0x02, 0x04, 0x08].map(|m| of(1, m)), [bit::SELECT, bit::START, bit::R3, bit::L3], "- + and the sticks'");
        assert_eq!([0x10, 0x20].map(|m| of(1, m)), [0, 0], "Home, Capture");
        assert_eq!([0x02, 0x06, 0x04, 0x05, 0x01, 0x09, 0x08, 0x0A].map(|m| of(2, m)), super::super::HAT, "the d-pad, up first, clockwise");
        assert_eq!([0, 0x03, 0x0C].map(|m| of(2, m)), [0; 3], "at rest, and opposite ways");
    }

    /// Bluetooth's reduced report: the same buttons at its own places, its
    /// d-pad a hat, its sticks 16 bits with down the greater.
    #[test]
    fn the_reduced_reports_buttons_and_sticks() {
        let m = [0x8000; 4];
        let a = [bit::CROSS, bit::CIRCLE, bit::SQUARE, bit::TRIANGLE, bit::L1, bit::R1, bit::L2, bit::R2];
        for (k, b) in a.iter().enumerate() {
            assert_eq!(buttons(&simple(1 << k, 0, 8, m)), *b, "{k}");
        }
        for (k, b) in [bit::SELECT, bit::START, bit::L3, bit::R3, 0, 0].iter().enumerate() {
            assert_eq!(buttons(&simple(0, 1 << k, 8, m)), *b, "{k}");
        }
        for (h, w) in super::super::HAT.iter().enumerate() {
            assert_eq!(buttons(&simple(0, 0, h as u8, m)), *w);
        }
        assert_eq!((buttons(&simple(0, 0, 8, m)), buttons(&simple(0, 0, 0xFF, m))), (0, 0));
        let s = parse(&simple(0, 0, 8, [0, 0, 0xFFFF, 0xFFFF]), &mut Sticks::default()).unwrap().report().sticks;
        assert_eq!(s, [1.0, 1.0, -1.0, -1.0], "left stick up and left, right stick down and right");
    }

    /// The sticks' ways, ends and middle: up is -1 in the game's report
    /// though the full report has it the greater, a stick that rests off the
    /// middle is at rest once learned, and neither passes the ends.
    #[test]
    fn the_full_reports_sticks() {
        let mut s = Sticks::default();
        let rest = full(0, [0; 3], (2200, 1900), (1950, 2170));
        let mut read = |d: &[u8]| parse(d, &mut s).unwrap().report().sticks;
        let first = read(&rest);
        assert!(first[2] > 0.1, "the control: off the middle before it is learned, {first:?}");
        for _ in 0..STILL_REPORTS {
            read(&rest);
        }
        assert!(read(&rest).iter().all(|v| v.abs() < 0.01), "at rest");
        let up_left = read(&full(0, [0; 3], (700, 3400), (1950, 2170)));
        assert_eq!(up_left[2..], [-1.0, -1.0]);
        assert!(up_left[..2].iter().all(|v| v.abs() < 0.01), "the right stick not moved");
        assert_eq!(read(&full(0, [0; 3], (0, 0), (4095, 4095))), [1.0, -1.0, -1.0, 1.0]);
        let half = read(&full(0, [0; 3], (1100, 1900), (1950, 2170)));
        assert!((-0.55..-0.45).contains(&half[2]), "half of the furthest it has gone: {half:?}");
        assert!(read(&rest).iter().all(|v| v.abs() < 0.01), "back at rest");
    }

    /// A stick held over as the controller comes is not taken for its
    /// middle, and one passing slowly through it is not either.
    #[test]
    fn a_held_stick_is_not_its_middle() {
        let mut s = Sticks::default();
        for _ in 0..50 {
            parse(&full(0, [0; 3], (3200, 2048), MID), &mut s);
        }
        assert_eq!(s.middle[..2], [MIDDLE; 2]);
        let mut s = Sticks::default();
        for x in (1700..2400).step_by(20) {
            parse(&full(0, [0; 3], (x, 2048), MID), &mut s);
        }
        assert_eq!(s.middle[..2], [MIDDLE; 2]);
    }

    /// Reports that hold no state, or are cut short, say nothing.
    #[test]
    fn other_reports_are_nothing() {
        let mut s = Sticks::default();
        assert_eq!(parse(&[0x81, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &mut s), None);
        assert_eq!(parse(&full(0, [0xFF; 3], MID, MID)[..11], &mut s), None);
        assert_eq!(parse(&simple(1, 0, 8, [0; 4])[..11], &mut s), None);
        assert_eq!(parse(&[], &mut s), None);
        assert_eq!(s, Sticks::default());
    }
}
