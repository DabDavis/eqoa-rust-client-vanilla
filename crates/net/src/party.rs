//! go-eqoa-server's own, no retail message: the New Year's ball drop in
//! Freeport and its vendors' goods ([`crate::session::OP_PARTY_DATA`];
//! jibrish, 2026-12-27: a countdown that "needs to sync up to real time",
//! fireworks, and champagne that "turns your screen woozy"). The server says
//! its own clock with the midnights each side of it, so every client draws the
//! same second whatever its computer's clock says.

use crate::stream::Reader;

/// The layout of [`crate::session::OP_PARTY_DATA`] this client reads.
pub const LAYOUT: u8 = 1;
/// The most places fireworks go up from that are kept.
const MOST_SPOTS: usize = 24;
/// The most signs.
const MOST_SIGNS: usize = 8;

/// A midnight the ball drops for: Unix milliseconds (0 none) and the place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drop {
    pub at: i64,
    pub place: String,
}

/// The show, as the server last told it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Show {
    pub world: u8,
    /// the rod's foot
    pub foot: [f32; 3],
    /// the ball's middle over the foot, at the bottom and the top
    pub low: f32,
    pub high: f32,
    pub radius: f32,
    /// the server's clock as it sent this, Unix milliseconds
    pub now: i64,
    pub year: u16,
    pub last: Drop,
    pub next: Drop,
    pub spots: Vec<[f32; 3]>,
    /// the signs that show the clock
    pub signs: Vec<Sign>,
}

/// A sign of lamps: its middle, the way its front faces (radians, 0 toward
/// +z), and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sign {
    pub at: [f32; 3],
    pub yaw: f32,
    pub size: [f32; 2],
}

/// What [`crate::session::OP_PARTY_DATA`] says.
#[derive(Clone, Debug, PartialEq)]
pub enum Party {
    /// the show, none while there is none
    Show(Option<Show>),
    /// a firework someone set off: 0 fire, 1 frost, 2 storm
    Rocket { kind: u8, world: u8, at: [f32; 3], seed: u32 },
    /// how long the player is drunk for from now, and the glasses in it
    Drunk { ms: u32, glasses: u8 },
    /// a Party Popper one player used on another
    Popper { world: u8, from: [f32; 3], to: [f32; 3], seed: u32 },
}

/// The message's body (after its opcode), none if it is not whole.
pub fn read(data: &[u8]) -> Option<Party> {
    let mut r = Reader::new(data);
    let at = |r: &mut Reader| [r.f32(), r.f32(), r.f32()];
    let p = match r.u8() {
        1 if r.u8() == 0 => Party::Show(None),
        1 => {
            let world = r.u8();
            let foot = at(&mut r);
            let (low, high, radius) = (r.f32(), r.f32(), r.f32());
            let now = long(&mut r);
            let year = r.u16();
            let mut day = || {
                let at = long(&mut r);
                let n = r.u8();
                let name: Vec<u8> = (0..n).map(|_| r.u8()).collect();
                Drop { at, place: String::from_utf8_lossy(&name).into_owned() }
            };
            let (last, next) = (day(), day());
            let n = r.u8() as usize;
            let spots = (0..n).map(|_| at(&mut r)).take(MOST_SPOTS).collect();
            let n = r.u8() as usize;
            let signs = (0..n).map(|_| Sign { at: at(&mut r), yaw: r.f32(), size: [r.f32(), r.f32()] }).take(MOST_SIGNS).collect();
            Party::Show(Some(Show { world, foot, low, high, radius, now, year, last, next, spots, signs }))
        }
        2 => Party::Rocket { kind: r.u8(), world: r.u8(), at: at(&mut r), seed: r.u32() },
        3 => Party::Drunk { ms: r.u32(), glasses: r.u8() },
        4 => Party::Popper { world: r.u8(), from: at(&mut r), to: at(&mut r), seed: r.u32() },
        _ => return None,
    };
    let sound = match &p {
        Party::Show(Some(s)) => s.foot.iter().chain([&s.low, &s.high, &s.radius])
            .chain(s.spots.iter().flatten()).chain(s.signs.iter().flat_map(|g| g.at.iter().chain([&g.yaw]).chain(&g.size))).all(|v| v.is_finite()),
        Party::Rocket { at, .. } => at.iter().all(|v| v.is_finite()),
        Party::Popper { from, to, .. } => from.iter().chain(to).all(|v| v.is_finite()),
        _ => true,
    };
    (!r.error && sound).then_some(p)
}

fn long(r: &mut Reader) -> i64 {
    r.u64() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's own bytes (its `TestTheShowsBytes` holds the same).
    #[test]
    fn the_servers_show_reads_whole() {
        let mut b = vec![1u8, 1, 0];
        for v in [10.0f32, 20.0, 30.0, 34.0, 69.0, 150.0] {
            b.extend(v.to_le_bytes());
        }
        b.extend(1_798_779_595_000i64.to_le_bytes());
        b.extend(2027u16.to_le_bytes());
        for (t, n) in [(0i64, ""), (1_798_779_600_000, "New York")] {
            b.extend(t.to_le_bytes());
            b.push(n.len() as u8);
            b.extend(n.bytes());
        }
        b.push(1);
        for v in [1.0f32, 2.0, 3.0] {
            b.extend(v.to_le_bytes());
        }
        b.push(1);
        for v in [4.0f32, 5.0, 6.0, 0.5, 26.0, 7.0] {
            b.extend(v.to_le_bytes());
        }
        let Some(Party::Show(Some(s))) = read(&b) else { panic!("not read") };
        assert_eq!((s.now, s.next.at - s.now, s.next.place.as_str(), s.year, s.spots.len()), (1_798_779_595_000, 5000, "New York", 2027, 1));
        assert_eq!(s.signs, [Sign { at: [4.0, 5.0, 6.0], yaw: 0.5, size: [26.0, 7.0] }]);
        for n in 1..b.len() {
            assert_eq!(read(&b[..n]), None, "cut at {n}");
        }
        assert_eq!(read(&[1, 0]), Some(Party::Show(None)));
        assert_eq!(read(&[3, 0x10, 0x27, 0, 0, 1]), Some(Party::Drunk { ms: 10_000, glasses: 1 }));
        let mut b = vec![4u8, 0];
        for v in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
            b.extend(v.to_le_bytes());
        }
        b.extend(7u32.to_le_bytes());
        assert_eq!(read(&b), Some(Party::Popper { world: 0, from: [1.0, 2.0, 3.0], to: [4.0, 5.0, 6.0], seed: 7 }));
        assert_eq!(read(&b[..b.len() - 1]), None);
        assert_eq!(read(&[9]), None);
    }
}
