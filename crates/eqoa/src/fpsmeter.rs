//! Show FPS on a computer, a phone and a tablet (jibrish, 2026-12-08: "make
//! sure the option to turn on show fps or not is under options > extended >
//! system", then "add it to the other clients as well"): a page shows its
//! frames a second on its status line (`web`); a window has none, so the
//! count is drawn small in the screen's top right corner, over the HUD and
//! the game's own screens, while Extended > System > Performance > Show FPS
//! is On. Hide UI leaves it, as it leaves the update's notice: it is the
//! player's own reading, not the game's.
//!
//! The viewer counts every frame it draws (`tick`, the title's and the
//! world's alike) and the count is the frames of the last whole second.

use crate::ui::{UiRaster, wide};
use std::cell::Cell;
use web_time::Instant;

thread_local! {
    /// The second being counted (its start and frames so far) and the last
    /// whole second's frames a second.
    static METER: Cell<(Option<Instant>, u32, Option<u32>)> = const { Cell::new((None, 0, None)) };
}

/// One frame drawn at `now` (the viewer's frame start).
pub fn tick(now: Instant) {
    METER.with(|m| m.set(step(m.get(), now)));
}

/// The frames a second of the last whole second counted; none before one has
/// passed.
pub fn fps() -> Option<u32> {
    METER.with(|m| m.get().2)
}

/// A frame counted at `now`: a second's frames over its seconds once one has
/// passed (a stall longer than a second reads as the frames it held, under
/// one a second), then the next second from this frame.
fn step((since, frames, last): (Option<Instant>, u32, Option<u32>), now: Instant) -> (Option<Instant>, u32, Option<u32>) {
    let Some(since) = since else {
        return (Some(now), 0, last);
    };
    let frames = frames + 1;
    let span = now.duration_since(since).as_secs_f64();
    if span < 1.0 {
        return (Some(since), frames, last);
    }
    (Some(now), 0, Some((frames as f64 / span).round() as u32))
}

/// The count's words: "60 FPS".
pub fn words(fps: u32) -> String {
    format!("{fps} FPS")
}

/// The count in the top right corner, outlined to read over any sky, while
/// Show FPS is on and a second has been counted.
pub fn draw(ui: &mut UiRaster) {
    use render::ui::{Anchor, Vertical};
    if !crate::settings::client().show_fps {
        return;
    }
    let (Some(fps), Some(font)) = (fps(), ui.assets.font) else { return };
    let (anchor, vertical) = (ui.ui.anchor, ui.ui.vertical);
    ui.ui.anchor = Anchor::Right;
    ui.ui.vertical = Vertical::Top;
    let s = wide(&words(fps));
    let scale = TEXT_H / ui.ui.fonts[font].height.max(1) as f32;
    let w = ui.ui.fonts[font].string_width(&s) as f32 * scale;
    let (x, y) = (render::ui::SCREEN_W - EDGE - w, EDGE);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        ui.ui.text_scaled(font, x + dx, y + dy, scale, OUTLINE, &s);
    }
    ui.ui.text_scaled(font, x, y, scale, COLOR, &s);
    (ui.ui.anchor, ui.ui.vertical) = (anchor, vertical);
}

const EDGE: f32 = 3.0;
const TEXT_H: f32 = 11.0;
const OUTLINE: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const COLOR: [f32; 4] = [0.55, 1.0, 0.55, 1.0];

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Sixty frames a second read 60 once the first second has passed,
    /// none before it; one frame in two seconds reads 1 (0.5, rounded).
    #[test]
    fn counts_a_seconds_frames() {
        let t0 = Instant::now();
        let mut m = (None, 0, None);
        for i in 0..60 {
            m = step(m, t0 + Duration::from_millis(i * 1000 / 60));
            assert_eq!(m.2, None, "frame {i}: no whole second yet");
        }
        m = step(m, t0 + Duration::from_millis(1000));
        assert_eq!(m.2, Some(60));
        m = step(m, t0 + Duration::from_millis(3000));
        assert_eq!(m.2, Some(1), "one frame in two seconds rounds to 1");
        assert_eq!(words(60), "60 FPS");
    }
}
