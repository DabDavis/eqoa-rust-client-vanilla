//! go-eqoa-server's own, no retail message: the craps tables' dice
//! ([`crate::session::OP_CRAPS_DATA`]; jibrish, 2026-12-31: "I need a craps
//! table with animations"). A roll is settled and kept by the server before it
//! is told here: what this client draws of it moves nothing.

use crate::stream::Reader;

/// The layout of [`crate::session::OP_CRAPS_DATA`] this client reads.
pub const LAYOUT: u8 = 1;

/// A table: the name of the NPC that is it, and in that NPC's own frame how
/// wide and long the bed inside its rails is, how high the felt lies and how
/// high the rails stand over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String,
    pub wide: f32,
    pub long: f32,
    pub felt: f32,
    pub rail: f32,
}

/// A roll, as it came out.
#[derive(Clone, Debug, PartialEq)]
pub struct Roll {
    pub table: String,
    pub world: u8,
    /// where the shooter stands
    pub from: [f32; 3],
    /// a number that is the shooter's
    pub shooter: u32,
    pub name: String,
    pub dice: [u8; 2],
    pub seed: u32,
    /// its place among the server's bets: 0 pass, 1 don't pass, 2 field, 3 any
    /// seven, 4 any craps, 5 eleven, 6 two, 7 twelve
    pub bet: u8,
    pub stake: u32,
    /// the point before the roll and after it, 0 none
    pub before: u8,
    pub after: u8,
    /// what it pays, the stake in it
    pub pays: u32,
    /// the bet is over
    pub over: bool,
    /// until the roll is told, ms
    pub ms: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Craps {
    /// every table there is
    Tables(Vec<Table>),
    Roll(Roll),
}

fn text(r: &mut Reader) -> String {
    let n = r.u8();
    let b: Vec<u8> = (0..n).map(|_| r.u8()).collect();
    String::from_utf8_lossy(&b).into_owned()
}

/// The message's body (after its opcode), none if it is not whole or says
/// what cannot be.
pub fn read(data: &[u8]) -> Option<Craps> {
    let mut r = Reader::new(data);
    let c = match r.u8() {
        1 => {
            let n = r.u8().min(32);
            let t: Vec<Table> = (0..n).map(|_| Table { name: text(&mut r), wide: r.f32(), long: r.f32(), felt: r.f32(), rail: r.f32() }).collect();
            if !t.iter().all(|t| [t.wide, t.long, t.felt, t.rail].iter().all(|v| v.is_finite() && (0.0..=20.0).contains(v)) && t.wide > 0.5 && t.long > 0.5) {
                return None;
            }
            Craps::Tables(t)
        }
        2 => {
            let roll = Roll {
                table: text(&mut r),
                world: r.u8(),
                from: [r.f32(), r.f32(), r.f32()],
                shooter: r.u32(),
                name: text(&mut r),
                dice: [r.u8(), r.u8()],
                seed: r.u32(),
                bet: r.u8(),
                stake: r.u32(),
                before: r.u8(),
                after: r.u8(),
                pays: r.u32(),
                over: r.u8() != 0,
                ms: r.u16(),
            };
            if !roll.dice.iter().all(|d| (1..=6).contains(d)) || !roll.from.iter().all(|v| v.is_finite()) {
                return None;
            }
            Craps::Roll(roll)
        }
        _ => return None,
    };
    (!r.error).then_some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's own bytes (`TestCrapsTheDiceAreShown` reads the same).
    #[test]
    fn the_servers_bytes_read_whole() {
        let mut b = vec![1u8, 1, 11];
        b.extend(b"Craps Table");
        for v in [1.44f32, 2.94, 0.92, 0.26] {
            b.extend(v.to_le_bytes());
        }
        assert_eq!(read(&b), Some(Craps::Tables(vec![Table { name: "Craps Table".into(), wide: 1.44, long: 2.94, felt: 0.92, rail: 0.26 }])));
        assert_eq!(read(&b[..b.len() - 1]), None);
        let mut b = vec![2u8, 11];
        b.extend(b"Craps Table");
        b.push(0);
        for v in [1.0f32, 2.0, 3.0] {
            b.extend(v.to_le_bytes());
        }
        b.extend(7u32.to_le_bytes());
        b.push(3);
        b.extend(b"Ulf");
        b.extend([2, 6]);
        b.extend(99u32.to_le_bytes());
        b.push(0);
        b.extend(250u32.to_le_bytes());
        b.extend([0, 8]);
        b.extend(0u32.to_le_bytes());
        b.push(0);
        b.extend(2600u16.to_le_bytes());
        let Some(Craps::Roll(r)) = read(&b) else { panic!("not read") };
        assert_eq!((r.dice, r.shooter, r.name.as_str(), r.stake, r.before, r.after, r.over, r.ms), ([2, 6], 7, "Ulf", 250, 0, 8, false, 2600));
        for n in 0..b.len() {
            assert_eq!(read(&b[..n]), None, "cut at {n}");
        }
        // a die with no such face, a place that is none
        let at = 2 + 11 + 1 + 12 + 4 + 1 + 3;
        b[at] = 7;
        assert_eq!(read(&b), None);
        b[at] = 0;
        assert_eq!(read(&b), None);
    }
}
