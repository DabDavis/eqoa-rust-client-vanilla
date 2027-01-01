//! Row vectors times 4x4 matrices in the EE's arithmetic, a whole product at
//! a time: every element ((b0·x + b1·y) + b2·z) + b3·w, each step `mul`'s and
//! `add`'s answer to the bit.
//!
//! One step at a time each product goes through an f64 and back to be chopped.
//! An x86 has the EE's rules in its own single-precision unit, asked for in
//! MXCSR: round toward zero (an overflow is then ±`f32::MAX`, the EE's
//! saturation), denormals read as zero, a result under the least normal
//! flushed to a signed zero. What it does not have is the EE adder's one guard
//! bit, done here to the smaller operand before each sum (`tests` hold every
//! element to `mul` and `add` on values of every kind). MXCSR is set and put
//! back inside the one `asm` block, so no compiled Rust ever runs under it. A
//! matrix holding an exponent-255 pattern, which the EE reads as ±`f32::MAX`,
//! goes by the steps, as an ARM does; a page's are the steps too, each value
//! conditioned once.

/// Four rows of four.
pub type Rows = [[f32; 4]; 4];

/// `a * b`: each row of `a` times the matrix `b`.
#[inline]
pub fn mul<const N: usize>(a: &[[f32; 4]; N], b: &Rows) -> [[f32; 4]; N] {
    #[cfg(target_arch = "x86_64")]
    if const { N > 0 } && x86::plain(a) && x86::plain(b) {
        let mut out = [[0.0; 4]; N];
        // SAFETY: N rows read at `a` and written at `out`, all their lanes and
        // `b`'s just seen to be plain.
        unsafe { x86::rows(a.as_ptr().cast(), b, out.as_mut_ptr().cast(), N) };
        return out;
    }
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    return crate::wasm::rows(a, b);
    #[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
    a.map(|v| by_steps(&v, b))
}

/// One row of `mul`, by `mul4` and `add4`.
#[inline]
pub fn by_steps(v: &[f32; 4], b: &Rows) -> [f32; 4] {
    use crate::{add4, mul4};
    let s = mul4(b[0], [v[0]; 4]);
    let s = add4(s, mul4(b[1], [v[1]; 4]));
    let s = add4(s, mul4(b[2], [v[2]; 4]));
    add4(s, mul4(b[3], [v[3]; 4]))
}

#[cfg(target_arch = "x86_64")]
mod x86 {
    use super::Rows;
    use std::arch::x86_64::*;

    /// No lane's exponent is 255.
    #[inline(always)]
    pub fn plain(r: &[[f32; 4]]) -> bool {
        // SAFETY: SSE2 is part of the x86_64 baseline; unaligned loads of four floats.
        unsafe {
            let e = _mm_set1_epi32(0x7F80_0000);
            let any = r.iter().fold(_mm_setzero_si128(), |any, v| {
                let b = _mm_castps_si128(_mm_loadu_ps(v.as_ptr()));
                _mm_or_si128(any, _mm_cmpeq_epi32(_mm_and_si128(b, e), e))
            });
            _mm_movemask_epi8(any) == 0
        }
    }

    /// All exceptions masked, round toward zero, flush to zero, denormals
    /// are zero.
    static EE: u32 = 0x1F80 | 0x6000 | 0x8000 | 0x0040;

    /// `$p` put through the adder's alignment against the other operand: C,
    /// half the larger operand's power of two, is in xmm11 as an integer's
    /// compare reads it, |p| in `$abs`. Under C (2 exponents below or more),
    /// p + C - C toward zero drops what lies under the one guard bit;
    /// otherwise C is 0 and p stays as it is. Its sign is kept of a zero.
    macro_rules! aligned {
        ($p:literal, $abs:literal) => {
            concat!(
                "movaps xmm12, xmm11\n",
                "pcmpgtd xmm12, ", $abs, "\n",
                "andps xmm12, xmm11\n",
                "movaps ", $abs, ", xmm5\n",
                "andps ", $abs, ", ", $p, "\n",
                "orps xmm12, ", $abs, "\n",
                "addps ", $p, ", xmm12\n",
                "subps ", $p, ", xmm12\n",
                "orps ", $p, ", ", $abs, "\n",
            )
        };
    }

    /// xmm7 = xmm7 + xmm8, the EE's.
    macro_rules! add {
        () => {
            concat!(
                "movaps xmm9, xmm5\n",
                "andnps xmm9, xmm7\n",
                "movaps xmm10, xmm5\n",
                "andnps xmm10, xmm8\n",
                "movaps xmm11, xmm9\n",
                "maxps xmm11, xmm10\n",
                "andps xmm11, xmm4\n",
                "psubd xmm11, xmm13\n",
                aligned!("xmm7", "xmm9"),
                aligned!("xmm8", "xmm10"),
                "addps xmm7, xmm8\n",
            )
        };
    }

    /// `n` rows (at least one) at `a` times `b`, into `out`.
    ///
    /// # Safety
    /// `n` rows of four floats to read at `a` and to write at `out`, no lane of
    /// `a` or `b` with exponent 255 (`plain`).
    #[inline]
    pub unsafe fn rows(a: *const f32, b: &Rows, out: *mut f32, n: usize) {
        let mut was = 0u32;
        unsafe {
            std::arch::asm!(
                "stmxcsr dword ptr [{was}]",
                "ldmxcsr dword ptr [{ee}]",
                "2:",
                "movups xmm6, xmmword ptr [{a}]",
                "pshufd xmm7, xmm6, 0x00",
                "mulps xmm7, xmm0",
                "pshufd xmm8, xmm6, 0x55",
                "mulps xmm8, xmm1",
                add!(),
                "pshufd xmm8, xmm6, 0xAA",
                "mulps xmm8, xmm2",
                add!(),
                "pshufd xmm8, xmm6, 0xFF",
                "mulps xmm8, xmm3",
                add!(),
                "movups xmmword ptr [{out}], xmm7",
                "add {a}, 16",
                "add {out}, 16",
                "dec {n}",
                "jnz 2b",
                "ldmxcsr dword ptr [{was}]",
                was = in(reg) &mut was,
                ee = in(reg) &EE,
                a = inout(reg) a => _,
                out = inout(reg) out => _,
                n = inout(reg) n => _,
                in("xmm0") _mm_loadu_ps(b[0].as_ptr()),
                in("xmm1") _mm_loadu_ps(b[1].as_ptr()),
                in("xmm2") _mm_loadu_ps(b[2].as_ptr()),
                in("xmm3") _mm_loadu_ps(b[3].as_ptr()),
                in("xmm4") _mm_set1_epi32(0x7F80_0000),
                in("xmm5") _mm_set1_epi32(i32::MIN),
                in("xmm13") _mm_set1_epi32(0x0080_0000),
                out("xmm6") _, out("xmm7") _, out("xmm8") _, out("xmm9") _, out("xmm10") _, out("xmm11") _, out("xmm12") _,
                options(nostack),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(seed: &mut u64) -> u64 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed
    }

    /// Floats of every kind: `kind` 0 near one another (sums that cancel and
    /// borrow), 1 any bits at all, 2 the ends of the range, 3 the game's.
    fn float(seed: &mut u64, kind: u64) -> f32 {
        let r = next(seed);
        let (b, m) = ((r >> 32) as u32, r as u32 & 0x007F_FFFF);
        let sign = b & 0x8000_0000;
        // significands of few bits as often as full ones
        let m = match b & 3 {
            0 => m & 0x0070_0000,
            1 => m | 0x007F_FFF0,
            _ => m,
        };
        let e = (b >> 8) & 0xFF;
        f32::from_bits(match kind {
            0 => sign | (e % 30 + 112) << 23 | m,
            1 => r as u32,
            2 => match b >> 2 & 7 {
                0 => sign,
                1 => sign | m,
                2 => sign | 1 << 23 | m,
                3 => sign | 254 << 23 | m,
                4 => sign | 0x7F7F_FFFF,
                5 => sign | (e % 4 + 62) << 23 | m,
                6 => sign | (e % 4 + 189) << 23 | m,
                _ => sign | (e % 254 + 1) << 23 | m,
            },
            _ => match b >> 2 & 7 {
                0 | 1 => 0.0f32.to_bits(),
                2 => 1.0f32.to_bits(),
                3 => ((b >> 5) as f32 / 4096.0 - 16000.0).to_bits(),
                _ => (((b >> 5) as f32 / 67_108_864.0) - 1.0).to_bits(),
            },
        })
    }

    /// One element by `mul` and `add` alone, and with the sums the other way.
    fn element(v: &[f32; 4], b: &Rows, k: usize) -> (u32, u32) {
        use crate::{add, mul};
        let p = [0, 1, 2, 3].map(|i| mul(b[i][k], v[i]));
        (add(add(add(p[0], p[1]), p[2]), p[3]).to_bits(), add(p[0], add(p[1], add(p[2], p[3]))).to_bits())
    }

    /// Every element of a product, and of one row, is `mul`'s and `add`'s to
    /// the bit, on floats of every kind; the control, the same sum in another
    /// order, is not. The rounding mode is the one it was, after.
    #[test]
    fn a_product_is_the_steps_to_the_bit() {
        let n = std::env::var("EE_MAT_N").ok().and_then(|n| n.parse().ok()).unwrap_or(150_000u64);
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let (mut other, mut fast) = (0u64, 0u64);
        for i in 0..n {
            let (ka, kb) = (i % 4, i / 4 % 4);
            let mut rows = |k: u64| [(); 4].map(|_| [(); 4].map(|_| float(&mut seed, k)));
            let (a, b) = (rows(ka), rows(kb));
            fast += a.iter().chain(&b).flatten().all(|f| f.to_bits() & 0x7F80_0000 != 0x7F80_0000) as u64;
            let (whole, steps) = (mul(&a, &b), [0, 1, 2, 3].map(|r| by_steps(&a[r], &b)));
            for r in 0..4 {
                let [one] = mul(&[a[r]], &b);
                for k in 0..4 {
                    let (want, o) = element(&a[r], &b, k);
                    for (what, got) in [("mul", whole[r][k]), ("row", one[k]), ("by_steps", steps[r][k])] {
                        assert!(got.to_bits() == want, "{what} [{r}][{k}] of {i}: {:08X}, want {want:08X}; a {:08X?} b {:08X?}", got.to_bits(), a[r].map(f32::to_bits), b.map(|q| q[k].to_bits()));
                    }
                    other += (o != want) as u64;
                }
            }
        }
        eprintln!("{n} products, {fast} without an exponent of 255; the other order differs on {other} elements");
        assert!(other > n / 2 && fast > n / 4);
        assert_eq!((std::hint::black_box(1.0f32) / 3.0).to_bits(), 0x3EAA_AAAB, "to nearest");
        assert_ne!(std::hint::black_box(f32::from_bits(3)) + std::hint::black_box(0.0), 0.0, "denormals kept");
    }

    /// Two-operand sums through the product, every distance of exponents and
    /// both signs, with significands that leave bits under the guard.
    #[test]
    fn a_sum_of_every_distance_is_adds() {
        let sigs = [0u32, 1, 2, 3, 0x40_0000, 0x3F_FFFF, 0x7F_FFFF, 0x7F_FFFE, 0x55_5555, 0x2A_AAAA, 0x40_0001];
        let one = |x: f32, y: f32| [[x, 0.0, 0.0, 0.0], [y, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4]];
        for ea in [1u32, 2, 3, 27, 100, 127, 200, 253, 254] {
            for eb in 0..255u32 {
                for (&ma, &mb) in sigs.iter().flat_map(|a| sigs.iter().map(move |b| (a, b))) {
                    for s in 0..4u32 {
                        let (x, y) = (f32::from_bits((s & 1) << 31 | ea << 23 | ma), f32::from_bits((s >> 1) << 31 | eb << 23 | mb));
                        for (x, y) in [(x, y), (y, x)] {
                            let b = one(x, y);
                            let (got, want) = (mul(&[[1.0, 1.0, 0.0, 0.0]], &b)[0][0], element(&[1.0, 1.0, 0.0, 0.0], &b, 0).0);
                            assert_eq!(got.to_bits(), want, "{:08X} + {:08X}", x.to_bits(), y.to_bits());
                        }
                    }
                }
            }
        }
    }

    /// Not a check: `cargo test --release -p ee -- --ignored --nocapture speed`.
    #[test]
    #[ignore]
    fn speed() {
        let mut seed = 5u64;
        let m: Vec<Rows> = (0..256).map(|_| [(); 4].map(|_| [(); 4].map(|_| float(&mut seed, 3)))).collect();
        for round in 0..3 {
            let mut run = |what: &str, f: &dyn Fn(&Rows, &Rows) -> Rows| {
                let t = std::time::Instant::now();
                for k in 0..4000 {
                    for i in 0..256 {
                        std::hint::black_box(f(&m[i], &m[(i + k) % 256]));
                    }
                }
                eprintln!("{round} {what}: {:.1} ns", t.elapsed().as_secs_f64() * 1e9 / (4000.0 * 256.0));
            };
            run("steps", &|a, b| [0, 1, 2, 3].map(|r| by_steps(&a[r], b)));
            run("mul  ", &|a, b| mul(a, b));
            run("one row, steps", &|a, b| [by_steps(&a[0], b); 4]);
            run("one row       ", &|a, b| [mul(&[a[0]], b)[0]; 4]);
        }
    }
}
