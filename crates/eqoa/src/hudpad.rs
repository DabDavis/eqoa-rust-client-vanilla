//! Optional controller pointer for Move HUD. Intercept its physical inputs
//! before remapping, so dragging cannot start an attack or trigger a macro.
use super::Play;
use crate::input::{Report, bit::{CROSS, L3}};
use crate::hudlayout::{self, Beyond};

#[derive(Default)]
pub(super) struct Cursor {
    at: Option<[f32; 2]>,
    last: i64,
    previous: u16,
    consumed: u16,
    centering: bool,
    grabbed: bool,
}

impl Play {
    /// Drive a real title or grip with controller reports in the offline UI tests.
    #[cfg(test)]
    pub(super) fn test_pad_drag(&mut self, size: (u32, u32), from: [f32; 2], to: [f32; 2]) {
        let mut now = self.hud_cursor.last;
        let mut poll = |p: &mut Play, buttons, axes: [f32; 2]| {
            now += 50;
            let mut r = Report { buttons, sticks: [0., 0., axes[0], axes[1]], ..Default::default() };
            p.hud_pad(&mut r, size, now, false);
            assert_eq!(r, Report::default(), "editor owns the pad input");
        };
        poll(self, L3, [0.; 2]);
        for (point, buttons) in [(from, 0), (to, CROSS)] {
            poll(self, buttons, [0.; 2]);
            if buttons == CROSS { assert!(self.hud_cursor.grabbed, "nothing picked up at {from:?}"); }
            for _ in 0..80 {
                let here = self.hud_cursor.at.expect("cursor active");
                let delta = [point[0] - here[0], point[1] - here[1]];
                if delta.iter().all(|v| v.abs() < 0.01) { break; }
                poll(self, buttons, delta.map(|d| d.signum() * (d.abs() / 22.).min(1.).sqrt()));
            }
        }
        poll(self, 0, [0.; 2]);
        poll(self, L3, [0.; 2]);
        poll(self, 0, [0.; 2]);
        assert!(self.hud_cursor.at.is_none());
    }

    pub fn hud_pad(&mut self, report: &mut Report, size: (u32, u32), now: i64, capturing: bool) {
        let enabled = !capturing && hudlayout::unlocked() && !crate::settings::pc_mode()
            && (self.hud_moving() || self.pc_window().is_some());
        let cursor = &mut self.hud_cursor;
        let buttons = report.buttons;
        let fresh = buttons & !std::mem::replace(&mut cursor.previous, buttons);
        // A press on Lock (or leaving the editor mid-drag) must not send
        // the rest of that press to the game on the following frame.
        cursor.consumed &= buttons;
        if enabled && fresh & L3 != 0 {
            cursor.consumed |= L3;
            cursor.at = if cursor.at.is_some() { None } else { Some([320., 224.]) };
            cursor.last = now;
        }
        if !enabled { cursor.at = None; }
        if cursor.at.is_some() && fresh & CROSS != 0 { cursor.consumed |= CROSS; }
        report.buttons &= !cursor.consumed;
        let [x, y] = [report.sticks[2], report.sticks[3]];
        if cursor.at.is_some() || cursor.centering {
            cursor.centering = x != 0. || y != 0.;
            report.sticks[2..].fill(0.);
        }
        let Some(mut at) = cursor.at else {
            if std::mem::take(&mut cursor.grabbed) { self.hud_release(); }
            return;
        };
        let dt = (now - cursor.last).clamp(0, 50) as f32 / 1000.;
        cursor.last = now;
        let screen = Beyond::of(size).screen();
        // Slow near the centre for the small corner grips.
        for (i, v) in [x, y].into_iter().enumerate() {
            at[i] = (at[i] + 440. * dt * v * v.abs()).clamp(screen[i], screen[i + 2] - 0.5);
        }
        cursor.at = Some(at);
        let point = render::ui::window_from_frame(size, at);
        if fresh & CROSS != 0 {
            self.hud_cursor.grabbed = self.hud_press(point, size);
        } else if cursor.grabbed {
            if buttons & CROSS == 0 {
                cursor.grabbed = false;
                self.hud_release();
            } else if x != 0. || y != 0. {
                self.hud_drag(point, size);
            }
        }
    }
}

impl Cursor {
    pub(super) fn draw(&self, r: &mut crate::ui::UiRaster) {
        let (Some([x, y]), Some(tex)) = (self.at, r.assets.white) else { return };
        if !hudlayout::unlocked() { return; }
        let ink = if self.grabbed { [1., 0.79, 0.22, 1.] } else { [1.; 4] };
        // Leave the centre clear to show the grip or button under the cursor.
        for [w, h, dx, dy] in [[1., 3., 0., -6.], [1., 3., 0., 6.], [3., 1., -6., 0.], [3., 1., 6., 0.]] {
            for (pad, color) in [(1., [0., 0., 0., 1.]), (0., ink)] {
                let (l, t, right, b) = (x+dx-w-pad, y+dy-h-pad, x+dx+w+pad, y+dy+h+pad);
                r.ui.push_whole(render::ui::Quad { tex, blend: 3, color, clip: None, uv: [[0.5; 2]; 4],
                    pos: [[l,t], [right,t], [right,b], [l,b]] });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hudlayout::Piece;
    use crate::input::bit::DOWN;

    #[test]
    fn cursor_drag_and_lock_do_not_leak_a_press_or_steal_normal_controls() {
        crate::settings::testing::reset(false);
        hudlayout::testing_reset();
        let mut p = super::super::commands::play();
        p.loading.wait = None;
        let size = (960, 540);
        let mut now = 0;
        let mut poll = |p: &mut Play, buttons, dx| {
            now += 50;
            let mut r = Report { buttons, sticks: [0., 0., dx, 0.], ..Default::default() };
            p.hud_pad(&mut r, size, now, false);
            r
        };
        assert_eq!(poll(&mut p, L3, 0.).buttons, L3);
        poll(&mut p, 0, 0.);
        hudlayout::set_unlocked(true);
        hudlayout::frame_begin();
        hudlayout::note(Piece::Target, [280., 200., 360., 240.], [0.; 2]);
        hudlayout::frame_end();
        assert_eq!(poll(&mut p, L3, 0.).buttons, 0);
        assert_eq!(poll(&mut p, CROSS, 0.).buttons, 0);
        assert_eq!(hudlayout::dragged(), Some(Piece::Target));
        let moved = poll(&mut p, CROSS | DOWN, 1.);
        assert_eq!((moved.buttons, moved.sticks), (DOWN, [0.; 4]));
        hudlayout::set_unlocked(false);
        assert_eq!(poll(&mut p, CROSS, 1.), Report::default());
        assert_eq!(hudlayout::shift(Piece::Target, Beyond::of(size)), [22., 0.]);
        poll(&mut p, 0, 0.);
        assert_eq!(poll(&mut p, CROSS, 1.).buttons, CROSS);
        crate::settings::set_ui_mode(true).unwrap();
        hudlayout::set_unlocked(true);
        let pc = poll(&mut p, L3 | CROSS, 1.);
        assert_eq!((pc.buttons, pc.sticks[2]), (L3 | CROSS, 1.));
    }
}
