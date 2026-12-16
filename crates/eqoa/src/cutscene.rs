//! Camera-only introductions offered by the instance server. The player's body
//! and position reports continue to use the ordinary walk camera.
use crate::ui::{Layout, UiRaster, wide};
use glam::Vec3;
use vi::camera::Eye;
use vi::fpu::Ee;
use vi::vect::Vect3;

#[cfg(test)]
mod tests;

pub const OP: u16 = 0x7EC5;
pub const ANNOUNCEMENT_CAP: &[u8] = &[0xC5, 0x7E, 7, 1];
const ANNOUNCEMENT_LINE: u8 = 8;
const ARENA_MUSIC_PRELOAD: u8 = 9;
pub const SACRIFICE_CAP: &[u8] = &[0xC5, 0x7E, 10, 1];
const SACRIFICE_STACKS: u8 = 11;
const MUSIC_PRELOAD_WAIT_MS: i64 = 5_000;
type Ticket = [u32; 2];

#[derive(Clone, Copy)]
struct Mark {
    at: u16,
    cut: bool,
    eye: Vec3,
    look: Vec3,
}

struct Scene {
    title: String,
    title_at: u16,
    marks: Vec<Mark>,
}

fn take<const N: usize>(b: &mut &[u8]) -> Option<[u8; N]> {
    b.split_off(..N)?.try_into().ok()
}

fn point(b: &mut &[u8]) -> Option<Vec3> {
    let result = Vec3::new(f32::from_le_bytes(take(b)?), f32::from_le_bytes(take(b)?), f32::from_le_bytes(take(b)?));
    (result.is_finite() && result.abs().max_element() <= 65536.0).then_some(result)
}

impl Scene {
    fn read(mut b: &[u8]) -> Option<Self> {
        let title_at = u16::from_le_bytes(take(&mut b)?);
        let [n] = take(&mut b)?;
        if !(1..=80).contains(&n) {
            return None;
        }
        let title = std::str::from_utf8(b.split_off(..usize::from(n))?).ok()?.to_owned();
        if title.trim().is_empty() || title.chars().any(char::is_control) {
            return None;
        }
        let [count] = take(&mut b)?;
        if !(2..=24).contains(&count) || b.len() != usize::from(count) * 27 {
            return None;
        }
        let mut marks = Vec::<Mark>::with_capacity(count.into());
        for _ in 0..count {
            let at = u16::from_le_bytes(take(&mut b)?);
            let [cut] = take(&mut b)?;
            let (eye, look) = (point(&mut b)?, point(&mut b)?);
            let d = look - eye;
            if cut > 1 || d.x.hypot(d.z) < 0.001 || at > 60000 || marks.last().map_or(at != 0, |m| at <= m.at) {
                return None;
            }
            marks.push(Mark { at, cut: cut != 0, eye, look });
        }
        (title_at < marks.last()?.at).then_some(Self { title, title_at, marks })
    }

    fn duration(&self) -> i64 {
        i64::from(self.marks.last().unwrap().at)
    }

    fn sample(&self, ms: i64) -> Eye<Ee> {
        let i = self.marks.partition_point(|m| i64::from(m.at) <= ms).clamp(1, self.marks.len() - 1);
        let (a, b) = (self.marks[i - 1], self.marks[i]);
        let t = ((ms - i64::from(a.at)) as f32 / f32::from(b.at - a.at)).clamp(0.0, 1.0);
        let u = if b.cut { if t < 1.0 { 0.0 } else { 1.0 } } else { t * t * (3.0 - 2.0 * t) };
        let at = a.eye.lerp(b.eye, u);
        let mut dir = a.look.lerp(b.look, u) - at;
        // Opposing shots can momentarily look straight up or have a zero-length ray.
        if dir.x.hypot(dir.z) < 0.001 {
            dir = if u < 0.5 { a.look - a.eye } else { b.look - b.eye };
        }
        let dir = dir.normalize();
        Eye { position: Vect3::of(at.x, at.y, at.z), direction: Vect3::of(dir.x, dir.y, dir.z) }
    }
}

struct Request {
    ticket: Ticket,
    world: u8,
    ready: bool,
}
struct Playing {
    scene: Scene,
    since: i64,
}

struct MusicPreload {
    ticket: Ticket,
    world: u8,
    track: String,
    until: i64,
}

struct Announcement {
    world: u8,
    until: i64,
    text: String,
}

#[derive(Default)]
pub struct Player {
    pub finale: crate::finale::Screen,
    request: Option<Request>,
    playing: Option<Playing>,
    /// the arena's music (kind 6, `arenamusic`): the world it plays in and
    /// its track, from the server's start until its stop
    music: Option<(u8, String)>,
    music_preload: Option<MusicPreload>,
    announcement: Option<Announcement>,
    // The King's object id belongs to this viewer. Keep it across target switches.
    sacrifice: Option<(u8, u32, u8)>,
}

fn reply(kind: u8, ticket: Ticket) -> Vec<u8> {
    let mut b = OP.to_le_bytes().to_vec();
    b.push(kind);
    for value in ticket {
        b.extend_from_slice(&value.to_le_bytes());
    }
    b
}

impl Player {
    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    pub fn for_preview(data: &[u8]) -> Option<(Self, i64)> {
        let scene = Scene::read(data)?;
        let duration = scene.duration();
        let player = Self { playing: Some(Playing { scene, since: 0 }), ..Self::default() };
        Some((player, duration))
    }

    #[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
    pub fn cut_between(&self, previous: i64, now: i64) -> bool {
        self.playing.as_ref().is_some_and(|p| p.scene.marks.iter().any(|m| m.cut && previous < i64::from(m.at) && i64::from(m.at) <= now))
    }

    pub fn active(&self) -> bool {
        self.finale.active() || self.playing.is_some()
    }
    pub fn loading(&self) -> bool {
        self.request.as_ref().is_some_and(|r| !r.ready)
    }

    pub fn message(&mut self, mut b: &[u8], ms: i64) -> Option<Vec<u8>> {
        if b == [0, 1] {
            return Some(vec![OP as u8, (OP >> 8) as u8, 0, 1]);
        }
        let [kind] = take(&mut b)?;
        if kind == SACRIFICE_STACKS {
            let instance = u32::from_le_bytes(take(&mut b)?);
            let id = u32::from_le_bytes(take(&mut b)?);
            let [world, stacks] = take(&mut b)?;
            if b.is_empty() && instance != 0 && id != 0 && stacks <= 15 {
                self.sacrifice = (stacks > 0).then_some((world, id, stacks));
            }
            return None;
        }
        if kind == ANNOUNCEMENT_LINE {
            let [world] = take(&mut b)?;
            let instance = u32::from_le_bytes(take(&mut b)?);
            let duration = u16::from_le_bytes(take(&mut b)?);
            let text = std::str::from_utf8(b).ok()?;
            if instance != 0 && (1000..=10000).contains(&duration) && (1..=180).contains(&b.len())
                && !text.trim().is_empty() && !text.chars().any(char::is_control)
            {
                self.announcement = Some(Announcement { world, until: ms.saturating_add(duration.into()), text: text.to_owned() });
            }
            return None;
        }
        let ticket = [u32::from_le_bytes(take(&mut b)?), u32::from_le_bytes(take(&mut b)?)];
        if ticket.contains(&0) {
            return None;
        }
        // the arena's music: u8 world, u8 length and the track (length 0: stop)
        if kind == 6 || kind == ARENA_MUSIC_PRELOAD {
            let [world, n] = take(&mut b)?;
            if b.len() != n as usize || !b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-')) {
                return None;
            }
            let track = || String::from_utf8_lossy(b).into_owned();
            if kind == 6 {
                self.music = (n > 0).then(|| (world, track()));
            } else if n > 0 {
                self.music_preload = Some(MusicPreload { ticket, world, track: track(), until: ms.saturating_add(MUSIC_PRELOAD_WAIT_MS) });
            }
            return None;
        }
        if kind == 1 && b.len() == 1 {
            if self.request.as_ref().is_none_or(|r| r.ticket != ticket) {
                self.announcement = None;
                self.request = Some(Request { ticket, world: b[0], ready: false });
                self.playing = None;
            }
            return None;
        }
        let r = self.request.as_ref().filter(|r| r.ticket == ticket)?;
        match kind {
            3 if r.ready && self.playing.is_none() => {
                let Some(scene) = Scene::read(b) else { return self.finish() };
                self.playing = Some(Playing { scene, since: ms });
            }
            5 if b.is_empty() => {
                self.request = None;
                self.playing = None;
                self.music_preload = None;
            }
            _ => {}
        }
        None
    }

    /// Called after the destination's geometry is installed and uploaded.
    pub fn ready(&mut self, world: i64, settled: bool) -> Option<Vec<u8>> {
        let r = self.request.as_mut()?;
        if !settled || i64::from(r.world) != world || r.ready {
            return None;
        }
        r.ready = true;
        Some(reply(2, r.ticket))
    }

    /// The pending intro's track can fetch while the destination loads. Give it a bounded
    /// head start so a slow or unavailable download cannot keep the party waiting.
    pub fn intro_music_to_preload(&self, ms: i64) -> Option<&str> {
        let r = self.request.as_ref()?;
        let preload = self.music_preload.as_ref()?;
        (!r.ready && r.ticket == preload.ticket && r.world == preload.world && ms < preload.until)
            .then_some(preload.track.as_str())
    }

    /// Select the arena track from the first shot through combat. A selection can
    /// arrive before the start packet on the reliable channel.
    pub fn music(&self, world: i64) -> Option<&str> {
        if self.request.is_some() && !self.active() {
            return None;
        }
        self.music.as_ref().filter(|m| i64::from(m.0) == world).map(|m| m.1.as_str())
    }

    fn announcement(&self, world: i64, ms: i64) -> Option<&str> {
        self.announcement.as_ref().filter(|a| i64::from(a.world) == world && ms < a.until).map(|a| a.text.as_str())
    }

    pub fn sacrifice_stacks(&self, world: i64, target: u32) -> u8 {
        match self.sacrifice {
            Some((w, id, count)) if i64::from(w) == world && id == target => count,
            _ => 0,
        }
    }

    pub fn clear_dungeon_hud(&mut self) {
        self.finale.stop();
        self.announcement = None;
        self.sacrifice = None;
    }

    pub fn draw_announcement(&self, r: &mut UiRaster, world: i64, ms: i64) {
        use render::ui::{Anchor, SCREEN_W, Vertical};
        let (Some(message), Some(font)) = (self.announcement(world, ms), r.assets.font) else { return };
        let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
        r.ui.anchor = Anchor::Middle;
        r.ui.vertical = Vertical::Top;
        let text = wide(message);
        let width = r.ui.fonts[font].string_width(&text).max(1) as f32;
        let scale = (17.0 / r.ui.fonts[font].height.max(1) as f32).min((SCREEN_W - 52.0) / width);
        let half = width * scale * 0.5;
        let mid = SCREEN_W * 0.5;
        r.solid(3, [0.018, 0.027, 0.051, 0.91], [
            [mid - half - 12.0, 70.0], [mid + half + 12.0, 70.0],
            [mid + half + 12.0, 99.0], [mid - half - 12.0, 99.0],
        ]);
        r.ui.text_scaled(font, mid - half, 76.0, scale, [1.0, 0.91, 0.79, 1.0], &text);
        (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
    }

    pub fn finish(&mut self) -> Option<Vec<u8>> {
        self.finale.stop();
        self.playing = None;
        self.music_preload = None;
        self.request.take().map(|r| reply(4, r.ticket))
    }

    pub fn frame(&mut self, ms: i64) -> (Option<Eye<Ee>>, Option<Vec<u8>>) {
        self.finale.tick(ms);
        let Some(p) = &self.playing else { return (None, None) };
        let elapsed = ms.saturating_sub(p.since);
        if elapsed >= p.scene.duration() {
            return (None, self.finish());
        }
        (Some(p.scene.sample(elapsed)), None)
    }

    pub fn draw(&self, r: &mut UiRaster, ms: i64, show_skip: bool) {
        use render::ui::{Anchor, SCREEN_H, SCREEN_W, Vertical};
        if self.finale.active() { return self.finale.draw(r); }
        let Some(p) = &self.playing else { return };
        let elapsed = (ms - p.since).max(0);
        let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
        r.ui.anchor = Anchor::Span(0, 640);
        let band = [0.012, 0.014, 0.022, 0.97];
        r.ui.vertical = Vertical::Top;
        r.solid(3, band, [[0.0, 0.0], [SCREEN_W, 0.0], [SCREEN_W, 36.0], [0.0, 36.0]]);
        r.ui.vertical = Vertical::Bottom;
        r.solid(3, band, [[0.0, SCREEN_H - 36.0], [SCREEN_W, SCREEN_H - 36.0], [SCREEN_W, SCREEN_H], [0.0, SCREEN_H]]);
        if let Some(font) = r.assets.font {
            let font_h = r.ui.fonts[font].height.max(1) as f32;
            r.ui.anchor = Anchor::Middle;
            if show_skip {
                let hint = wide("Skip");
                let scale = 13.0 / font_h;
                let width = r.ui.fonts[font].string_width(&hint) as f32 * scale;
                r.ui.text_scaled(font, (SCREEN_W - width) * 0.5, SCREEN_H - 25.0, scale, [0.87, 0.85, 0.78, 1.0], &hint);
            }
            r.ui.vertical = Vertical::Top;
            let phase = elapsed - i64::from(p.scene.title_at);
            if phase >= 0 {
                let alpha = (phase as f32 / 450.0).min((p.scene.duration() - elapsed) as f32 / 350.0).clamp(0.0, 1.0);
                let title = wide(&p.scene.title);
                let raw_w = (r.ui.fonts[font].string_width(&title) as f32).max(1.0);
                let scale = (32.0 / font_h).min((SCREEN_W - 60.0) / raw_w);
                let x = (SCREEN_W - raw_w * scale) * 0.5;
                let y = SCREEN_H * 0.64;
                r.ui.text_scaled(font, x + 1.5, y + 2.0, scale, [0.0, 0.0, 0.0, alpha], &title);
                r.ui.text_scaled(font, x, y, scale, [1.0, 0.94, 0.76, alpha], &title);
            }
        }
        (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
    }
}
