//! A texture pack's level compressed to BC7 (Pack Compression; a player's ask
//! of 2026-12-09, passed on by the owner: "bc7 is about as good as it gets
//! for our application"): a quarter of the RGBA's memory, as BC3 was, with far less
//! of BC3's blocky colour (the lab's 4x pack: RGB PSNR 39 dB as BC3, 47 as
//! this).
//!
//! Every block is Intel's ISPC Texture Compressor's (`intel_tex_2`: its
//! prebuilt SIMD kernels, about 13 Mpx/s a thread here against 2.6 for
//! block_compression's pure Rust port of it, the same blocks; the owner's of
//! 2026-12-09: "Try faster encoder"), its ultra fast alpha preset: the slower
//! ones gain 1-3 dB more for four to twenty times the time. Then each block is
//! checked against its
//! texels' alpha, which BC3's own alpha block kept and BC7's shared indices
//! need not (the same pack: 6-23% of blocks): the GS reads 0x80 as solid and
//! a surface's alpha test cuts at half (`render`'s `lit.wgsl`), so a solid
//! 0x80 come back 0x7F is a hole. A block of one alpha that comes back
//! changed, one whose solid or clear edge (its least or greatest alpha, if
//! that is 0, 0x80 or 0xFF) does, or whose texel comes back on the other
//! side of 0x80 (`keeps_alpha`), is made again: a block of one alpha (most of them: an
//! RGB PNG's is all 0x80) as the encoder's opaque mode 6 block with that
//! alpha written in (`mode6_one_alpha`: its colour as fine, moved a step at
//! most); any other as a mode 5 block of our own (`mode5`): its alpha
//! endpoints the block's least and greatest exactly, each texel's alpha
//! index on its own side of 0x80, its colour 7 bits a channel (BC3's was
//! 5:6:5). One that keeps them but strays further (more than 2) is made
//! again too, and the nearer of the two kept (`off`: colour and alpha, the
//! alpha counted four times).

use intel_tex_2::RgbaSurface;
use intel_tex_2::bc7::{EncodeSettings, compress_blocks_into};

/// The encoder's settings (`encode`).
pub fn settings() -> EncodeSettings {
    intel_tex_2::bc7::alpha_ultra_fast_settings()
}

/// `w` x `h` RGBA8 texels (whole blocks) as BC7 blocks by `settings`.
fn ispc(settings: &EncodeSettings, w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; (w * h) as usize];
    compress_blocks_into(settings, &RgbaSurface { data: rgba, width: w, height: h, stride: w * 4 }, &mut out);
    out
}

/// The GS's 1.0, where a surface's alpha test cuts (`lit.wgsl`: a texel's
/// alpha under half is discarded).
const SOLID: u8 = 0x80;

/// A level's texels (`w` x `h` RGBA8) as BC7 blocks (`encode_with`'s
/// `settings`).
pub fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    encode_with(&settings(), w, h, rgba)
}

/// A level's texels as BC7 blocks, a whole number of blocks each way (a side
/// not a multiple of four padded with its last texels, as a level of 2 x 2
/// or 1 x 1 is drawn from one block), each block's alpha kept (module doc).
pub fn encode_with(settings: &EncodeSettings, w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let (pw, ph) = (w.div_ceil(4) * 4, h.div_ceil(4) * 4);
    let padded = pad(w, h, rgba);
    let mut out = ispc(settings, pw, ph, &padded);
    let bw = (pw / 4) as usize;
    let mut block = [0u8; 64];
    let mut dec = [0u8; 64];
    for (i, b) in out.chunks_exact_mut(16).enumerate() {
        let (bx, by) = (i % bw, i / bw);
        for y in 0..4 {
            let row = ((by * 4 + y) * pw as usize + bx * 4) * 4;
            block[y * 16..][..16].copy_from_slice(&padded[row..row + 16]);
        }
        bcdec_rs::bc7(b, &mut dec, 16);
        let kept = keeps_alpha(&block, &dec);
        if !kept || alpha_off(&block, &dec) > 2 {
            let (lo, hi) = alpha_range(&block);
            let m = if lo == hi { mode6_one_alpha(&block, lo).unwrap_or_else(|| mode5(&block)) } else { mode5(&block) };
            if !kept || off(&block, &decode(&m)) < off(&block, &dec) {
                b.copy_from_slice(&m);
            }
        }
    }
    out
}

/// `rgba` padded to whole blocks each way, its last column and row repeated.
fn pad(w: u32, h: u32, rgba: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    let (pw, ph) = (w.div_ceil(4) * 4, h.div_ceil(4) * 4);
    if (pw, ph) == (w, h) {
        return std::borrow::Cow::Borrowed(rgba);
    }
    let mut out = vec![0u8; (pw * ph * 4) as usize];
    for y in 0..ph {
        for x in 0..pw {
            let s = ((y.min(h - 1) * w + x.min(w - 1)) * 4) as usize;
            let d = ((y * pw + x) * 4) as usize;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// Whether `dec` (a block as the card reads it) keeps `src`'s alpha: a
/// block of one alpha exactly; its solid and clear edges exactly (its least
/// or greatest alpha where that is 0, 0x80 or 0xFF: a cutout's, whether its
/// pack calls solid 0x80, as the GS, or 0xFF); and every texel on its own
/// side of `SOLID`. (A soft edge's other values need only be near: `off`.)
pub fn keeps_alpha(src: &[u8; 64], dec: &[u8; 64]) -> bool {
    let (lo, hi) = alpha_range(src);
    (0..16).all(|i| {
        let (s, d) = (src[i * 4 + 3], dec[i * 4 + 3]);
        let exact = lo == hi || (s == lo || s == hi) && matches!(s, 0 | SOLID | 0xFF);
        (!exact || s == d) && (s >= SOLID) == (d >= SOLID)
    })
}

/// How far `dec` is from `src`: the squared error of every channel, alpha's
/// counted four times (an alpha off shows as a cutout's or a blend's edge).
fn off(src: &[u8; 64], dec: &[u8; 64]) -> u32 {
    (0..64).map(|k| (src[k].abs_diff(dec[k]) as u32).pow(2) * if k % 4 == 3 { 4 } else { 1 }).sum()
}

/// A block's least and greatest alpha.
fn alpha_range(block: &[u8; 64]) -> (u8, u8) {
    (0..16).map(|i| block[i * 4 + 3]).fold((255u8, 0u8), |(lo, hi), a| (lo.min(a), hi.max(a)))
}

/// A block whose texels all have alpha `a` as the encoder's opaque mode 6
/// block (its RGB alone, 4-bit indices) with `a` written into both alpha
/// endpoints: BC7 mode 6 is 7 mode bits, R0 R1 G0 G1 B0 B1 A0 A1 of 7 bits
/// (A0 from bit 49, A1 from 56), then a P bit an endpoint (63, 64) that is
/// every channel's lowest; both set to `a`'s, which moves the RGB endpoints
/// a step at most. `None` where the encoder gave another mode.
pub fn mode6_one_alpha(block: &[u8; 64], a: u8) -> Option<[u8; 16]> {
    let out: [u8; 16] = ispc(&intel_tex_2::bc7::opaque_ultra_fast_settings(), 4, 4, block).try_into().ok()?;
    let mut v = u128::from_le_bytes(out);
    if v & 0x7F != 1 << 6 {
        return None;
    }
    let (a7, p) = ((a >> 1) as u128, (a & 1) as u128);
    v = (v & !(0x7F << 49) & !(0x7F << 56) & !(0b11 << 63)) | a7 << 49 | a7 << 56 | p << 63 | p << 64;
    Some(v.to_le_bytes())
}

/// The most a texel's alpha in `dec` is off `src`'s.
fn alpha_off(src: &[u8; 64], dec: &[u8; 64]) -> u8 {
    (0..16).map(|i| src[i * 4 + 3].abs_diff(dec[i * 4 + 3])).max().unwrap_or(0)
}

/// A BC7 block as the card reads it (bcdec_rs, as `texcache` reads one).
fn decode(b: &[u8; 16]) -> [u8; 64] {
    let mut d = [0u8; 64];
    bcdec_rs::bc7(b, &mut d, 16);
    d
}

/// A 2-bit index's weight (BC7's, of 64).
const W2: [u32; 4] = [0, 21, 43, 64];

fn lerp(e0: u32, e1: u32, w: u32) -> u32 {
    ((64 - w) * e0 + w * e1 + 32) >> 6
}

/// A 7-bit endpoint as the card reads it.
fn unq7(q: u32) -> u32 {
    (q << 1) | (q >> 6)
}

/// An 8-bit value's nearest 7-bit endpoint.
fn q7(v: f32) -> u32 {
    (v.clamp(0.0, 255.0) * 127.0 / 255.0).round() as u32
}

/// The block (16 RGBA8 texels, row by row) as one BC7 mode 5 block: one
/// subset, no rotation; colour endpoints 7 bits a channel along the texels'
/// main axis, refined once by least squares, 2-bit colour indices; alpha
/// endpoints the block's least and greatest alpha (8 bits, exact), 2-bit
/// alpha indices each the nearest on its texel's side of `SOLID` (both
/// endpoints are, so there always is one).
pub fn mode5(block: &[u8; 64]) -> [u8; 16] {
    let px: Vec<[f32; 3]> = (0..16).map(|i| [block[i * 4] as f32, block[i * 4 + 1] as f32, block[i * 4 + 2] as f32]).collect();
    // colour: endpoints from the texels' extent along their main axis
    let mean = (0..3).map(|c| px.iter().map(|p| p[c]).sum::<f32>() / 16.0).collect::<Vec<_>>();
    let mut cov = [[0f32; 3]; 3];
    for p in &px {
        for a in 0..3 {
            for b in 0..3 {
                cov[a][b] += (p[a] - mean[a]) * (p[b] - mean[b]);
            }
        }
    }
    // the main axis by power iteration, from the most varied channel's
    // column (a start of (1,1,1) misses a line across it, such as red up as
    // green goes down)
    let most = (0..3).max_by(|&a, &b| cov[a][a].total_cmp(&cov[b][b])).unwrap_or(0);
    let mut axis = [cov[0][most], cov[1][most], cov[2][most]];
    let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
    axis = if len > 1e-6 { axis.map(|v| v / len) } else { [0.0; 3] };
    for _ in 0..8 {
        let n = [0, 1, 2].map(|a| cov[a][0] * axis[0] + cov[a][1] * axis[1] + cov[a][2] * axis[2]);
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len < 1e-6 {
            break;
        }
        axis = n.map(|v| v / len);
    }
    let t = |p: &[f32; 3]| (0..3).map(|c| (p[c] - mean[c]) * axis[c]).sum::<f32>();
    let (tmin, tmax) = px.iter().map(t).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
    let mut ends = [[0u32; 3]; 2];
    for c in 0..3 {
        ends[0][c] = q7(mean[c] + axis[c] * tmin);
        ends[1][c] = q7(mean[c] + axis[c] * tmax);
    }
    let (mut ci, err) = colour_indices(&px, &ends);
    // one least-squares pass over the endpoints, kept if it is better
    let (mut aa, mut ab, mut bb) = (0f32, 0f32, 0f32);
    let (mut ax, mut bx) = ([0f32; 3], [0f32; 3]);
    for (p, &k) in px.iter().zip(&ci) {
        let w = W2[k as usize] as f32 / 64.0;
        let (a, b) = (1.0 - w, w);
        aa += a * a;
        ab += a * b;
        bb += b * b;
        for c in 0..3 {
            ax[c] += a * p[c];
            bx[c] += b * p[c];
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() > 1e-3 {
        let mut refined = [[0u32; 3]; 2];
        for c in 0..3 {
            refined[0][c] = q7((ax[c] * bb - bx[c] * ab) / det);
            refined[1][c] = q7((bx[c] * aa - ax[c] * ab) / det);
        }
        let (ri, rerr) = colour_indices(&px, &refined);
        if rerr < err {
            (ends, ci) = (refined, ri);
        }
    }
    // alpha: the block's least and greatest exactly
    let alpha: Vec<u8> = (0..16).map(|i| block[i * 4 + 3]).collect();
    let (lo, hi) = alpha.iter().fold((255u8, 0u8), |(lo, hi), &a| (lo.min(a), hi.max(a)));
    let mut a_ends = [lo as u32, hi as u32];
    let levels = W2.map(|w| lerp(a_ends[0], a_ends[1], w));
    let mut ai: Vec<u32> = alpha
        .iter()
        .map(|&a| {
            let side = |v: u32| (v >= SOLID as u32) == (a >= SOLID);
            (0..4u32).filter(|&k| side(levels[k as usize])).min_by_key(|&k| levels[k as usize].abs_diff(a as u32)).unwrap_or(0)
        })
        .collect();
    // the anchor (the first texel's) index has its top bit 0: the ends swapped
    if ci[0] >= 2 {
        ends.swap(0, 1);
        ci.iter_mut().for_each(|k| *k = 3 - *k);
    }
    if ai[0] >= 2 {
        a_ends.swap(0, 1);
        ai.iter_mut().for_each(|k| *k = 3 - *k);
    }
    let mut bits = Bits::default();
    bits.put(1 << 5, 6); // mode 5
    bits.put(0, 2); // no rotation
    for c in 0..3 {
        bits.put(ends[0][c], 7);
        bits.put(ends[1][c], 7);
    }
    bits.put(a_ends[0], 8);
    bits.put(a_ends[1], 8);
    for (i, &k) in ci.iter().enumerate() {
        bits.put(k, if i == 0 { 1 } else { 2 });
    }
    for (i, &k) in ai.iter().enumerate() {
        bits.put(k, if i == 0 { 1 } else { 2 });
    }
    debug_assert_eq!(bits.at, 128);
    bits.v.to_le_bytes()
}

/// Each texel's nearest of the four colours between `ends` (7-bit), and the
/// block's summed squared error.
fn colour_indices(px: &[[f32; 3]], ends: &[[u32; 3]; 2]) -> (Vec<u32>, f32) {
    let pal: [[f32; 3]; 4] = W2.map(|w| [0, 1, 2].map(|c| lerp(unq7(ends[0][c]), unq7(ends[1][c]), w) as f32));
    let mut err = 0.0;
    let idx = px
        .iter()
        .map(|p| {
            let d = |k: usize| (0..3).map(|c| (pal[k][c] - p[c]).powi(2)).sum::<f32>();
            let k = (0..4).min_by(|&a, &b| d(a).total_cmp(&d(b))).unwrap();
            err += d(k);
            k as u32
        })
        .collect();
    (idx, err)
}

/// A block's bits, the first put lowest.
#[derive(Default)]
struct Bits {
    v: u128,
    at: u32,
}

impl Bits {
    fn put(&mut self, value: u32, n: u32) {
        self.v |= (value as u128 & ((1u128 << n) - 1)) << self.at;
        self.at += n;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A little generator of test texels (no game data).
    fn noise(seed: &mut u64) -> u8 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 56) as u8
    }

    fn dec(b: &[u8]) -> [u8; 64] {
        decode(b.try_into().unwrap())
    }

    /// Mode 5 as the card reads it: the block's least and greatest alpha
    /// exactly and every texel on its own side of 0x80, whatever the alpha;
    /// four colours on a line within 4 a channel, noise near; the control: a
    /// block of one colour and one alpha comes back as it was (its colour
    /// within a 7-bit endpoint's step).
    #[test]
    fn mode5_keeps_alpha_and_colour() {
        let mut seed = 7;
        for case in 0..4000 {
            let mut b = [0u8; 64];
            let alphas: [u8; 3] = match case % 4 {
                0 => [0x80, 0x80, 0x80],
                1 => [0, 0x80, 0x80],
                2 => [0x7F, 0x80, 0xFF],
                _ => [noise(&mut seed), noise(&mut seed), noise(&mut seed)],
            };
            let (c0, c1) = ([noise(&mut seed), noise(&mut seed), noise(&mut seed)], [noise(&mut seed), noise(&mut seed), noise(&mut seed)]);
            let on_line = case % 8 < 4;
            for i in 0..16 {
                // both ends always there (three of four would not fit four steps)
                let k = [0, 3].get(i).copied().unwrap_or(noise(&mut seed) as i32 % 4);
                for c in 0..3 {
                    b[i * 4 + c] = if on_line { (c0[c] as i32 + (c1[c] as i32 - c0[c] as i32) * k / 3) as u8 } else { c0[c].saturating_add(noise(&mut seed) / 8) };
                }
                b[i * 4 + 3] = alphas[noise(&mut seed) as usize % 3];
            }
            let d = dec(&mode5(&b));
            assert!(keeps_alpha(&b, &d), "case {case}: {:?} -> {:?}", b.chunks(4).map(|p| p[3]).collect::<Vec<_>>(), d.chunks(4).map(|p| p[3]).collect::<Vec<_>>());
            let rgb = || (0..16).flat_map(|i| (0..3).map(move |c| i * 4 + c));
            let worst = rgb().map(|k| b[k].abs_diff(d[k])).max().unwrap();
            let mean = rgb().map(|k| b[k].abs_diff(d[k]) as u32).sum::<u32>() as f32 / 48.0;
            if on_line {
                assert!(worst <= 4, "case {case}: four colours on a line, off by {worst}");
            } else {
                assert!(mean <= 10.0, "case {case}: noise, off by {mean} on average");
            }
        }
        let flat: [u8; 64] = std::array::from_fn(|i| [90, 140, 200, 0x80][i % 4]);
        let d = dec(&mode5(&flat));
        assert!(flat.iter().zip(&d).enumerate().all(|(k, (a, b))| if k % 4 == 3 { a == b } else { a.abs_diff(*b) <= 1 }), "{d:?}: within a 7-bit step");
    }

    /// One alpha written into the encoder's mode 6 block: every texel's
    /// alpha exactly that (0x80, 0xFF, 0, odd and even), colour within a
    /// step or two of the encoder's own block; the control: the encoder's
    /// own alpha preset changes some of these blocks' 0x80.
    #[test]
    fn one_alpha_written_in() {
        let mut seed = 3;
        let mut changed = 0;
        for case in 0..3000 {
            let a = [0x80, 0xFF, 0, 0x81, noise(&mut seed)][case % 5];
            let (c0, c1) = ([noise(&mut seed), noise(&mut seed), noise(&mut seed)], [noise(&mut seed), noise(&mut seed), noise(&mut seed)]);
            let b: [u8; 64] = std::array::from_fn(|k| {
                let (i, c) = (k / 4, k % 4);
                if c == 3 { a } else { (c0[c] as i32 + (c1[c] as i32 - c0[c] as i32) * (i as i32 % 7) / 6) as u8 }
            });
            let m = mode6_one_alpha(&b, a).expect("ultra fast opaque is mode 6 only");
            let d = dec(&m);
            assert!((0..16).all(|i| d[i * 4 + 3] == a), "case {case}: alpha {a:#x} -> {:?}", d.chunks(4).map(|p| p[3]).collect::<Vec<_>>());
            let o = dec(&ispc(&intel_tex_2::bc7::opaque_ultra_fast_settings(), 4, 4, &b));
            assert!((0..64).filter(|k| k % 4 != 3).all(|k| d[k].abs_diff(o[k]) <= 2), "case {case}: colour moved more than 2");
            changed += (a == 0x80 && !keeps_alpha(&b, &dec(&ispc(&settings(), 4, 4, &b)))) as usize;
        }
        assert!(changed > 0, "the control: the alpha preset alone keeps every 0x80");
    }

    /// A whole level: every block keeps its alpha, though the encoder's own
    /// blocks would not (the control: the encoder alone changes some of
    /// these blocks' 0x80); sides not a multiple of four are padded and come
    /// back as they were where drawn.
    #[test]
    fn a_level_keeps_its_alpha() {
        let mut seed = 11;
        let (w, h) = (64u32, 64u32);
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let (x, y) = (i % w, i / w);
                // a colour edge across a cutout, alpha 0 or 0x80
                let a = if (x / 3 + y / 5) % 2 == 0 { 0x80 } else { 0 };
                [(x * 4) as u8, noise(&mut seed), (y * 4) as u8, a]
            })
            .collect();
        let blocks = encode(w, h, &rgba);
        assert_eq!(blocks.len(), (w * h) as usize);
        let raw = ispc(&settings(), w, h, &rgba);
        let (mut kept, mut raw_kept) = (0, 0);
        for (i, (b, r)) in blocks.chunks_exact(16).zip(raw.chunks_exact(16)).enumerate() {
            let (bx, by) = (i % 16, i / 16);
            let src: [u8; 64] = std::array::from_fn(|k| rgba[(((by * 4 + k / 16) * w as usize) + bx * 4) * 4 + k % 16]);
            kept += keeps_alpha(&src, &dec(b)) as usize;
            raw_kept += keeps_alpha(&src, &dec(r)) as usize;
        }
        assert_eq!(kept, 256, "every block keeps its alpha");
        assert!(raw_kept < 256, "the control: the encoder alone does not ({raw_kept} of 256)");
        // 2 x 2 and 1 x 1: one block, the texels drawn as they were
        for (w, h) in [(2u32, 2u32), (1, 1), (6, 3)] {
            let px: Vec<u8> = (0..w * h).flat_map(|i| [(i * 40) as u8, 100, 200, 0x80]).collect();
            let b = encode(w, h, &px);
            assert_eq!(b.len(), (w.div_ceil(4) * h.div_ceil(4) * 16) as usize);
            for by in 0..h.div_ceil(4) {
                for bx in 0..w.div_ceil(4) {
                    let d = dec(&b[((by * w.div_ceil(4) + bx) * 16) as usize..][..16]);
                    for y in 0..4 {
                        for x in 0..4 {
                            let (tx, ty) = (bx * 4 + x, by * 4 + y);
                            if tx < w && ty < h {
                                let s = &px[((ty * w + tx) * 4) as usize..][..4];
                                let t = &d[((y * 4 + x) * 4) as usize..][..4];
                                assert_eq!(t[3], 0x80, "{w}x{h}: solid stays solid");
                                assert!(s.iter().zip(t).all(|(a, b)| a.abs_diff(*b) <= 6), "{w}x{h} texel {tx},{ty}: {s:?} -> {t:?}");
                            }
                        }
                    }
                }
            }
        }
    }
}
