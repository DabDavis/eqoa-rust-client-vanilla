//! The controllers a thread of its own reads (a Mac's: `mac`), as the game's
//! thread finds them each frame: each one's last state and the buttons it
//! pressed since the last frame, by `take`, as Windows' are kept.

use super::{DS4_ADAPTER, FirstReport, Found, Model, PsPad, name, switchpro, take};
use crate::input::Latch;
use std::time::{Duration, Instant};

/// A controller as the system lists it: what tells it from another (the same
/// in every program, and while it stays on its port or paired), its USB ids,
/// and whether it is on Bluetooth (its reports are read by it, `parse`).
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub key: String,
    pub ids: (u16, u16),
    pub model: Model,
    pub bluetooth: bool,
}

impl Listed {
    /// As the log calls it.
    pub fn who(&self) -> String {
        format!("{} {}{}", self.model.label(), name(&self.key, self.ids), if self.bluetooth { " on Bluetooth" } else { "" })
    }
}

/// One open for reading, and what it last said.
struct Slot {
    listed: Listed,
    pad: PsPad,
    /// the buttons it pressed since the last read (`take`)
    latch: Latch,
    sticks: switchpro::Sticks,
    /// when a report last held its state
    valid: Option<Instant>,
    /// the first report of each ID it sent, each said once in the log
    first: Vec<FirstReport>,
}

/// The controllers open for reading, by their keys, and the ones the system
/// would not open.
#[derive(Default)]
pub struct Slots {
    open: Vec<Slot>,
    refused: Vec<Listed>,
}

impl Slots {
    /// One opened: at rest until its first report.
    pub fn opened(&mut self, listed: Listed) {
        self.gone(&listed.key);
        let at = self.open.partition_point(|s| s.listed.key < listed.key);
        self.open.insert(at, Slot { listed, pad: PsPad::default(), latch: Latch::default(), sticks: switchpro::Sticks::default(), valid: None, first: Vec::new() });
    }

    /// One the system would not open; whether it is news.
    pub fn refused(&mut self, listed: Listed) -> bool {
        let news = !self.refused.contains(&listed);
        if news {
            self.refused.push(listed);
        }
        news
    }

    /// One unplugged, or switched off.
    pub fn gone(&mut self, key: &str) {
        self.open.retain(|s| s.listed.key != key);
        self.refused.retain(|l| l.key != key);
    }

    /// A report it sent, its ID first; the first of its ID as the log says it.
    pub fn report(&mut self, key: &str, data: &[u8], now: Instant) -> Option<String> {
        let s = self.open.iter_mut().find(|s| s.listed.key == key)?;
        let state = take(s.listed.model, s.listed.bluetooth, data, &mut s.pad, &mut s.latch, &mut s.sticks).is_some();
        if state {
            s.valid = Some(now);
        }
        let f = FirstReport::of(data, state).filter(|f| !s.first.iter().any(|g| g.id == f.id))?;
        let line = format!("{}: {}", s.listed.who(), f.describe());
        s.first.push(f);
        Some(line)
    }

    /// Each one open, in their keys' order (the same in every program), with
    /// its key: its last state, and the buttons pressed and let go since the
    /// last read. The DualShock 4's adapter counts only while a controller
    /// answers through it.
    pub fn read(&mut self, now: Instant) -> Vec<(String, Found)> {
        let mut out = Vec::new();
        for s in &mut self.open {
            // taken every read, a controller counted or not, so nothing
            // waits in its latch for a later one
            let between = s.latch.take(s.pad.report().buttons);
            if s.listed.ids.1 == DS4_ADAPTER && s.valid.is_none_or(|t| now.duration_since(t) >= Duration::from_secs(1)) {
                continue;
            }
            let l = &s.listed;
            out.push((l.key.clone(), Found { name: name(&l.key, l.ids), model: l.model, ids: l.ids, pad: s.pad, between, bluetooth: l.bluetooth }));
        }
        out
    }

    /// Whether one with these USB ids would not open: the system's own
    /// reading of it stays.
    pub fn is_refused(&self, ids: (u16, u16)) -> bool {
        self.refused.iter().any(|l| l.ids == ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::bit;

    const DS4: (u16, u16) = (0x054C, 0x09CC);

    fn listed(key: &str, ids: (u16, u16), bluetooth: bool) -> Listed {
        Listed { key: key.into(), ids, model: Model::of(ids.0, ids.1).unwrap(), bluetooth }
    }

    /// A DualShock 4's reports over Bluetooth: the ten bytes it starts in,
    /// and its full one (0x11, 78 bytes, the state from byte 3), which a Mac
    /// whose controller service has asked it for more gets instead (petition
    /// 8127); cross is 0x20 beside the hat's 8, at rest.
    fn reduced(face: u8) -> Vec<u8> {
        vec![0x01, 128, 128, 128, 128, 8 | face, 0, 0, 0, 0]
    }
    fn full(face: u8) -> Vec<u8> {
        let mut r = vec![0u8; 78];
        r[..10].copy_from_slice(&[0x11, 0xC0, 0, 128, 128, 128, 128, 8 | face, 0, 0]);
        r
    }

    /// Both of a Bluetooth DualShock 4's reports are read, each ID said once
    /// for the log. The control: its full report without its HID data's flag
    /// holds no state, and nothing changes.
    #[test]
    fn a_bluetooth_dualshock_4_is_read_in_both_its_reports() {
        let t = Instant::now();
        let mut s = Slots::default();
        s.opened(listed("bt:aa", DS4, true));
        assert_eq!(s.read(t)[0].1.pad, PsPad::default(), "at rest until it says something");
        let line = s.report("bt:aa", &reduced(0x20), t).unwrap();
        assert!(line.contains("DualShock 4") && line.contains("on Bluetooth") && line.contains("report 0x01, 10 bytes"), "{line}");
        assert_eq!(s.report("bt:aa", &reduced(0x20), t), None, "said once");
        assert_eq!(s.read(t)[0].1.pad.report().buttons, bit::CROSS);
        assert_eq!(s.report("bt:aa", &reduced(0), t), None);
        assert_eq!(s.read(t)[0].1.pad.report().buttons, 0);
        assert!(s.report("bt:aa", &full(0x40), t).unwrap().contains("report 0x11, 78 bytes"));
        assert_eq!(s.read(t)[0].1.pad.report().buttons, bit::CIRCLE);
        let mut none = full(0x20);
        none[1] = 0;
        s.report("bt:aa", &none, t);
        assert_eq!(s.read(t)[0].1.pad.report().buttons, bit::CIRCLE, "a report without a state changes nothing");
    }

    /// A press let go before the frame reaches it once (`Latch`); a report
    /// of a controller that is gone goes nowhere; two are in their keys'
    /// order whichever came first; one opened again starts at rest.
    #[test]
    fn each_controller_keeps_its_own_presses() {
        let t = Instant::now();
        let mut s = Slots::default();
        s.opened(listed("usb:2", DS4, false));
        s.opened(listed("bt:aa", DS4, true));
        for r in [reduced(0x20), reduced(0)] {
            s.report("usb:2", &r, t);
        }
        let got = s.read(t);
        assert_eq!(got.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(), ["bt:aa", "usb:2"]);
        assert_eq!((got[0].1.between, got[1].1.between), (0, bit::CROSS), "the tap, on its own controller");
        assert_eq!(s.read(t)[1].1.between, 0, "once");
        assert_ne!(got[0].1.name, got[1].1.name, "two of a kind have two names");
        s.report("bt:aa", &reduced(0x20), t);
        s.gone("bt:aa");
        assert_eq!(s.report("bt:aa", &reduced(0x20), t), None);
        assert_eq!(s.read(t).len(), 1);
        s.opened(listed("bt:aa", DS4, true));
        assert_eq!(s.read(t)[0].1.pad, PsPad::default());
    }

    /// One the system would not open is news once and leaves the system's own
    /// reading in place until it goes or opens; the adapter counts only while
    /// a controller answers through it.
    #[test]
    fn one_that_would_not_open_is_said_once() {
        let t = Instant::now();
        let mut s = Slots::default();
        let l = listed("bt:aa", DS4, true);
        assert!(s.refused(l.clone()));
        assert!(!s.refused(l.clone()), "said once");
        assert!(s.is_refused(DS4) && !s.is_refused((0x054C, 0x0CE6)));
        assert!(s.read(t).is_empty());
        s.opened(l);
        assert!(!s.is_refused(DS4), "open now");
        assert_eq!(s.read(t).len(), 1);
        let adapter = (0x054C, DS4_ADAPTER);
        s.opened(listed("usb:9", adapter, false));
        assert_eq!(s.read(t).len(), 1, "no controller behind it yet");
        let mut usb = vec![0u8; 64];
        usb[..10].copy_from_slice(&reduced(0x20));
        s.report("usb:9", &usb, t);
        assert_eq!(s.read(t).len(), 2);
        assert_eq!(s.read(t + Duration::from_secs(2)).len(), 1, "silent for a while");
    }
}
