//! LZMA unpacked: the one compressed part of a language's file (`file`). A
//! stream of the kind Python's `lzma` writes raw (LZMA1), its unpacked size
//! known and small, so the text already out is its own dictionary. Safe on
//! any bytes: what is cut off or no stream answers None.
//!
//! Deflate, which the client has already, leaves Spanish a third bigger: the
//! server cuts a long line in several places, each cut an entry of its own,
//! and they lie farther apart than deflate's 32 KB reach.

struct Coder<'a> {
    rest: &'a [u8],
    range: u32,
    code: u32,
    /// read past the end: what comes out is nothing's
    past: bool,
}

/// Half a chance, of 2048.
const HALF: u16 = 1024;

impl<'a> Coder<'a> {
    fn new(b: &'a [u8]) -> Option<Coder<'a>> {
        let (head, rest) = b.split_at_checked(5)?;
        (head[0] == 0).then(|| Coder { rest, range: !0, code: u32::from_be_bytes([head[1], head[2], head[3], head[4]]), past: false })
    }

    #[inline]
    fn more(&mut self) {
        if self.range < 1 << 24 {
            let b = match self.rest.split_first() {
                Some((&b, rest)) => {
                    self.rest = rest;
                    b
                }
                None => {
                    self.past = true;
                    0
                }
            };
            self.range <<= 8;
            self.code = self.code << 8 | b as u32;
        }
    }

    #[inline]
    fn bit(&mut self, p: &mut u16) -> usize {
        self.more();
        let bound = (self.range >> 11) * *p as u32;
        if self.code < bound {
            self.range = bound;
            *p += (2048 - *p) >> 5;
            0
        } else {
            self.range -= bound;
            self.code -= bound;
            *p -= *p >> 5;
            1
        }
    }

    /// `n` bits by a tree of chances, the highest first.
    #[inline]
    fn tree(&mut self, p: &mut [u16], n: u32) -> usize {
        let mut m = 1;
        for _ in 0..n {
            m = m << 1 | self.bit(&mut p[m]);
        }
        m - (1 << n)
    }

    /// `n` bits by a tree of chances, the lowest first.
    fn back(&mut self, p: &mut [u16], n: u32) -> usize {
        let (mut m, mut v) = (1, 0);
        for i in 0..n {
            let b = self.bit(&mut p[m]);
            m = m << 1 | b;
            v |= b << i;
        }
        v
    }

    /// `n` even bits.
    fn even(&mut self, n: u32) -> usize {
        let mut v = 0;
        for _ in 0..n {
            self.more();
            self.range >>= 1;
            let b = self.code >= self.range;
            if b {
                self.code -= self.range;
            }
            v = v << 1 | b as usize;
        }
        v
    }
}

/// A match's length, less two.
struct Length {
    choice: [u16; 2],
    low: [[u16; 8]; 16],
    mid: [[u16; 8]; 16],
    high: [u16; 256],
}

impl Length {
    fn new() -> Length {
        Length { choice: [HALF; 2], low: [[HALF; 8]; 16], mid: [[HALF; 8]; 16], high: [HALF; 256] }
    }

    fn read(&mut self, c: &mut Coder, at: usize) -> usize {
        if c.bit(&mut self.choice[0]) == 0 {
            c.tree(&mut self.low[at], 3)
        } else if c.bit(&mut self.choice[1]) == 0 {
            8 + c.tree(&mut self.mid[at], 3)
        } else {
            16 + c.tree(&mut self.high, 8)
        }
    }
}

/// `size` bytes unpacked of `stream`, its properties' byte `props`.
pub fn unpack(props: u8, stream: &[u8], size: usize) -> Option<Vec<u8>> {
    let props = props as usize;
    let (lc, lp, pb) = (props % 9, props / 9 % 5, props / 45);
    if pb > 4 || lc + lp > 4 {
        return None;
    }
    let mut c = Coder::new(stream)?;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut literal = vec![HALF; 0x300 << (lc + lp)];
    let mut is_match = [[HALF; 16]; 12];
    let mut is_rep = [HALF; 12];
    let mut rep_far = [[HALF; 12]; 3];
    let mut rep_long = [[HALF; 16]; 12];
    let mut slots = [[HALF; 64]; 4];
    let mut special = [HALF; 128];
    let mut align = [HALF; 16];
    let (mut fresh, mut again) = (Length::new(), Length::new());
    let mut state = 0usize;
    let mut reps = [0usize; 4];
    while out.len() < size {
        if c.past {
            return None;
        }
        let at = out.len() & ((1 << pb) - 1);
        if c.bit(&mut is_match[state][at]) == 0 {
            let before = out.last().copied().unwrap_or(0) as usize;
            let which = (out.len() & ((1 << lp) - 1)) << lc | before >> (8 - lc);
            let p = &mut literal[0x300 * which..0x300 * (which + 1)];
            let mut m = 1;
            if state >= 7 {
                let mut like = *out.get(out.len().checked_sub(reps[0] + 1)?)? as usize;
                while m < 0x100 {
                    let l = like >> 7 & 1;
                    like <<= 1;
                    let b = c.bit(&mut p[(1 + l) << 8 | m]);
                    m = m << 1 | b;
                    if l != b {
                        break;
                    }
                }
            }
            while m < 0x100 {
                m = m << 1 | c.bit(&mut p[m]);
            }
            out.push(m as u8);
            state = match state {
                0..4 => 0,
                4..10 => state - 3,
                _ => state - 6,
            };
            continue;
        }
        let length = if c.bit(&mut is_rep[state]) == 0 {
            let n = fresh.read(&mut c, at);
            state = if state < 7 { 7 } else { 10 };
            let slot = c.tree(&mut slots[n.min(3)], 6);
            let far = if slot < 4 {
                slot
            } else {
                let bits = (slot >> 1) as u32 - 1;
                let base = (2 | slot & 1) << bits;
                if slot < 14 {
                    // (each slot's tree starts at 1, so the first is one early)
                    base + c.back(&mut special[base - slot..], bits)
                } else {
                    base + (c.even(bits - 4) << 4) + c.back(&mut align, 4)
                }
            };
            reps = [far, reps[0], reps[1], reps[2]];
            n
        } else {
            if c.bit(&mut rep_far[0][state]) == 0 {
                if c.bit(&mut rep_long[state][at]) == 0 {
                    state = if state < 7 { 9 } else { 11 };
                    out.push(*out.get(out.len().checked_sub(reps[0] + 1)?)?);
                    continue;
                }
            } else {
                let k = if c.bit(&mut rep_far[1][state]) == 0 { 1 } else { 2 + c.bit(&mut rep_far[2][state]) };
                reps[..=k].rotate_right(1);
            }
            let n = again.read(&mut c, at);
            state = if state < 7 { 8 } else { 11 };
            n
        } + 2;
        let from = out.len().checked_sub(reps[0].checked_add(1)?)?;
        if length > size - out.len() {
            return None;
        }
        if from + length <= out.len() {
            out.extend_from_within(from..from + length);
        } else {
            for i in from..from + length {
                out.push(out[i]);
            }
        }
    }
    (!c.past).then_some(out)
}

/// `text` as a stream of single bytes and no match (properties 0): for a
/// test's file (`file::write`), not for a player's.
pub fn pack(text: &[u8]) -> Vec<u8> {
    let (mut low, mut range, mut kept, mut run) = (0u64, !0u32, 0u8, 1u64);
    let mut out = Vec::new();
    let mut shift = |low: &mut u64| {
        if *low < 0xff00_0000 || *low > 0xffff_ffff {
            let carry = (*low >> 32) as u8;
            let mut b = kept;
            while run > 0 {
                out.push(b.wrapping_add(carry));
                b = 0xff;
                run -= 1;
            }
            kept = (*low >> 24) as u8;
        }
        run += 1;
        *low = (*low & 0x00ff_ffff) << 8;
    };
    let mut put = |p: &mut u16, bit: usize| {
        let bound = (range >> 11) * *p as u32;
        if bit == 0 {
            range = bound;
            *p += (2048 - *p) >> 5;
        } else {
            low += bound as u64;
            range -= bound;
            *p -= *p >> 5;
        }
        while range < 1 << 24 {
            range <<= 8;
            shift(&mut low);
        }
    };
    let mut single = HALF;
    let mut literal = [HALF; 0x300];
    for &b in text {
        put(&mut single, 0);
        let mut m = 1;
        for i in (0..8).rev() {
            let bit = b as usize >> i & 1;
            put(&mut literal[m], bit);
            m = m << 1 | bit;
        }
    }
    for _ in 0..5 {
        shift(&mut low);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "one two one two one two, one three one three" by Python's `lzma`
    /// (raw, lc 3 pb 0), which finds the matches in it.
    #[test]
    fn a_stream_of_pythons() {
        let said = b"one two one two one two, one three one three".repeat(9);
        let z = GOLDEN.as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap()).collect::<Vec<_>>();
        assert!(z.len() * 6 < said.len(), "there are matches in it");
        assert_eq!(unpack(3, &z, said.len()).unwrap(), said);
        // the controls: other properties, a cut, a longer text than there is
        assert_ne!(unpack(4 * 9, &z, said.len()), Some(said.clone()));
        assert_eq!(unpack(225, &z, said.len()), None);
        assert_eq!(unpack(3, &z[..z.len() / 2], said.len()), None);
        assert_eq!(unpack(3, &[], 1), None);
        assert_ne!(unpack(3, &z, said.len() + 400).map(|t| t.len()), Some(said.len()));
    }

    #[test]
    fn single_bytes_there_and_back() {
        let all: Vec<u8> = (0..60_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8 & if i % 3 == 0 { 0xff } else { 0x1f }).collect();
        for t in [&b""[..], b"a", b"\0\0\0\0", &[0xff; 5000], &all] {
            assert_eq!(unpack(0, &pack(t), t.len()).as_deref(), Some(t));
        }
    }

    /// Any byte of a stream changed: other text or none, never a panic, never
    /// more than was asked for.
    #[test]
    fn a_spoiled_stream_is_no_panic() {
        let z: Vec<u8> = GOLDEN.as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).unwrap(), 16).unwrap()).collect();
        for i in 0..z.len() {
            for x in 1..=255 {
                let mut z = z.clone();
                z[i] ^= x;
                assert!(unpack(3, &z, 396).is_none_or(|t| t.len() == 396));
            }
        }
    }

    const GOLDEN: &str = "00379c660520d8dca1f8e6d3e645f1b23a58da6150b04517c521f0a7ffffbe740000";
}
