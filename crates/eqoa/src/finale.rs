//! Icetomb's victory film. The offer, asset hash and packet duration all
//! select one version. No file path or frame bytes come from the game server.
//! A late frame can be dropped independently. Gameplay and networking continue.
use crate::ui::{UiRaster, wide};
use render::ui::{Anchor, Quad, Ui, Vertical};
use render::wgpu;
use std::sync::{
    OnceLock,
    atomic::{AtomicU32, Ordering},
};

pub const NAME: &str = "icetomb-end-v3";
pub const OFFER: &[u8] = &[12, 1];
pub const READY: &[u8] = &[0xc5, 0x7e, 12, 1];
pub const START: u8 = 13;
const MS: i64 = 44_000;
const FRAMES: usize = 44 * 24;
const PCM: usize = 44 * 48000 * 2 * 2;
const W: u32 = 960;
const H: u32 = 540;
const STOP: u32 = u32::MAX;
static FILM: OnceLock<Film> = OnceLock::new();
static SAMPLE: AtomicU32 = AtomicU32::new(STOP);
static GAIN: AtomicU32 = AtomicU32::new(0);

struct Film {
    bytes: Vec<u8>,
    offsets: Vec<std::ops::Range<usize>>,
}
impl Film {
    fn read(bytes: Vec<u8>) -> Option<Self> {
        if bytes.get(..8)? != b"ICEEND01" {
            return None;
        }
        let mut pos = 8 + PCM;
        let mut offsets = Vec::with_capacity(FRAMES);
        for _ in 0..FRAMES {
            let n = u32::from_le_bytes(bytes.get(pos..pos + 4)?.try_into().ok()?) as usize;
            pos += 4;
            if !(4..=1_000_000).contains(&n) {
                return None;
            }
            let frame = bytes.get(pos..pos + n)?;
            if !frame.starts_with(&[0xff, 0xd8]) || !frame.ends_with(&[0xff, 0xd9]) {
                return None;
            }
            offsets.push(pos..pos + n);
            pos += n;
        }
        (pos == bytes.len()).then_some(Self { bytes, offsets })
    }
    fn frame(&self, index: usize) -> Option<Vec<u8>> {
        let mut decoder = jpeg_decoder::Decoder::new(&self.bytes[self.offsets.get(index)?.clone()]);
        decoder.set_max_decoding_buffer_size((W * H * 3) as usize);
        let rgb = decoder.decode().ok()?;
        let info = decoder.info()?;
        if (info.width as u32, info.height as u32, info.pixel_format)
            != (W, H, jpeg_decoder::PixelFormat::RGB24)
        {
            return None;
        }
        let mut rgba = Vec::with_capacity((W * H * 4) as usize);
        for c in rgb.chunks_exact(3) {
            rgba.extend_from_slice(&[c[0], c[1], c[2], 255]);
        }
        Some(rgba)
    }
}

// Only after arenamusic has checked the exact size and SHA-256.
pub fn install(bytes: Vec<u8>) -> Result<(), String> {
    let film = Film::read(bytes).ok_or("invalid finale")?;
    film.frame(0).ok_or("unreadable first frame")?;
    let _ = FILM.set(film);
    Ok(())
}

// The game's 48 kHz mix before output gain/mute, on both native and web.
// Keep stepping the underlying driver. No I/O, locks or decoding in its callback.
pub fn soundtrack(dst: &mut [i16]) {
    let pos = SAMPLE.load(Ordering::Acquire);
    if pos == STOP {
        return;
    }
    let Some(film) = FILM.get() else { return };
    let gain = f32::from_bits(GAIN.load(Ordering::Relaxed));
    let bytes = &film.bytes[8 + pos as usize * 2..8 + PCM];
    dst.fill(0);
    for (out, pair) in dst.iter_mut().zip(bytes.chunks_exact(2)) {
        *out = (i16::from_le_bytes([pair[0], pair[1]]) as f32 * gain) as i16;
    }
    let next = (pos + dst.len() as u32).min(PCM as u32 / 2);
    let _ = SAMPLE.compare_exchange(pos, next, Ordering::Release, Ordering::Relaxed);
}

#[derive(Default)]
pub struct Screen {
    offered: bool,
    ready: bool,
    since: Option<i64>,
    seen: Option<u32>,
    texture: Option<(u64, usize, usize)>, // UI generation, texture, frame
}
impl Screen {
    pub fn offer(&mut self) {
        self.offered = true;
        self.ready = false;
    }
    pub fn preload(&mut self, world: i64) -> bool {
        if !self.offered || self.ready || world != 20 {
            return false;
        }
        crate::arenamusic::loading(NAME);
        self.ready = FILM.get().is_some();
        self.ready
    }
    pub fn start(&mut self, b: &[u8], world: i64, now: i64, volume: f32) {
        if !self.ready
            || world != 20
            || self.active()
            || b.len() != 10
            || b[0] != START
            || b[5] != 20
        {
            return;
        }
        let instance = u32::from_le_bytes(b[1..5].try_into().unwrap());
        if instance == 0 || Some(instance) == self.seen || b[6..] != (MS as u32).to_le_bytes() {
            return;
        }
        self.seen = Some(instance);
        self.since = Some(now);
        GAIN.store(volume.clamp(0., 1.).to_bits(), Ordering::Relaxed);
        SAMPLE.store(0, Ordering::Release);
    }
    pub fn active(&self) -> bool {
        self.since.is_some()
    }
    pub fn stop(&mut self) {
        if self.since.take().is_some() {
            SAMPLE.store(STOP, Ordering::Release);
        }
    }
    pub fn tick(&mut self, now: i64) {
        let Some(start) = self.since else { return };
        let ms = now.saturating_sub(start).max(0);
        if ms >= MS {
            self.stop();
            return;
        }
        // Rejoin the picture after a suspended tab or a lost device.
        let expected = ms as u32 * 96;
        let at = SAMPLE.load(Ordering::Acquire);
        if at != STOP && at.abs_diff(expected) > 96 * 300 {
            let _ = SAMPLE.compare_exchange(at, expected, Ordering::Release, Ordering::Relaxed);
        }
    }
    pub fn upload(&mut self, ui: &mut Ui, device: &wgpu::Device, queue: &wgpu::Queue, now: i64) {
        let Some(start) = self.since else { return };
        let frame = (now.saturating_sub(start).clamp(0, MS - 1) * 24 / 1000) as usize;
        let current = self.texture.filter(|t| t.0 == ui.serial());
        if current.is_some_and(|t| t.2 == frame) {
            return;
        }
        let Some(rgba) = FILM.get().and_then(|f| f.frame(frame)) else {
            self.stop();
            return;
        };
        let tex = if let Some((_, tex, _)) = current {
            ui.replace_texture(device, queue, tex, W, H, &rgba);
            tex
        } else {
            ui.add_texture(device, queue, W, H, &rgba)
        };
        self.texture = Some((ui.serial(), tex, frame));
    }
    pub fn draw(&self, r: &mut UiRaster) {
        let Some((_, tex, _)) = self.texture.filter(|t| t.0 == r.ui.serial()) else {
            return;
        };
        let sx = r.ui.side() + 320.;
        let sy = r.ui.top() + 224.;
        // The game's 640 x 448 coordinate space displays as 4:3.
        let h = sy.min(sx * 0.525);
        let w = h / 0.525;
        let rect = |x: f32, y: f32| {
            [
                [320. - x, 224. - y],
                [320. + x, 224. - y],
                [320. + x, 224. + y],
                [320. - x, 224. + y],
            ]
        };
        let image = Quad {
            tex,
            blend: 3,
            pos: rect(w, h),
            uv: [[0., 0.], [1., 0.], [1., 1.], [0., 1.]],
            color: [1.; 4],
            clip: None,
        };
        r.ui.push_whole(Quad {
            pos: rect(sx + 2., sy + 2.),
            color: [0., 0., 0., 1.],
            ..image
        });
        r.ui.push_whole(image);
        if let Some(font) = r.assets.font {
            let old = (r.ui.anchor, r.ui.vertical);
            r.ui.anchor = Anchor::Middle;
            r.ui.vertical = Vertical::Bottom;
            let text = wide("Skip");
            let scale = 13. / r.ui.fonts[font].height.max(1) as f32;
            let x = 320. - r.ui.fonts[font].string_width(&text) as f32 * scale * 0.5;
            r.ui.text_scaled(font, x, 427., scale, [0.81, 0.91, 1., 1.], &text);
            (r.ui.anchor, r.ui.vertical) = old;
        }
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests;
