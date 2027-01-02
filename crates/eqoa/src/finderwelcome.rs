//! The group finder's welcome (jibrish, 2026-12-30: "a tutorial that pops up ONCE that is
//! pretty, has images and only small amounts of text"): three cards in the finder's own
//! window (`groupfinder::FinderWnd`), each a picture, a line and a few words; the last one's
//! button opens the finder. The client's own, and so are the pictures: none is off a disc.
//!
//! It comes by itself once an install (`settings::finder_welcome_due`), on a server with the
//! finder, to a player alone, standing still, out of a fight and with nothing else up
//! (`groupfinderplay`).

/// A card: its picture's id in the 2D layer, the picture, its headline and its words.
pub struct Card {
    pub id: u32,
    png: &'static [u8],
    pub title: &'static str,
    pub words: &'static str,
}

/// The ids are the client's own, no DictID (`groupfinder::MSG_GROUP_FINDER`'s number space).
pub const CARDS: [Card; 3] = [
    Card { id: 0x7EDB_0101, png: include_bytes!("welcome/camp.png"), title: "Never adventure alone!", words: "The Group Finder gets you into a group, fast." },
    Card { id: 0x7EDB_0102, png: include_bytes!("welcome/look.png"), title: "Want a group?", words: "Press Look for group. Auto join puts you in one that fits." },
    Card { id: 0x7EDB_0103, png: include_bytes!("welcome/board.png"), title: "Leading one?", words: "List it and pick who you need. Players come to you." },
];

/// Where to find it again, under the last card's buttons.
pub const WHERE: &str = "Find it any time: type /lfg";

/// A picture's size in its texels; it is drawn half as large in the frame.
pub const SIZE: [i32; 2] = [1080, 440];

impl Card {
    /// The picture, for the 2D layer.
    pub fn picture(&self) -> Option<esf::Image> {
        crate::texpack::read_png(self.png).ok()
    }
}

/// How long the player stands still with nothing up before it comes (ms).
const STILL_MS: i64 = 4000;

/// When it may come: the player's place, and since when it has stood there undisturbed.
#[derive(Default)]
pub struct Wait {
    at: [f32; 3],
    since: Option<i64>,
}

impl Wait {
    /// Whether it comes now: `free` while nothing is in its way.
    pub fn over(&mut self, free: bool, at: [f32; 3], now: i64) -> bool {
        if !free || at != self.at {
            (self.at, self.since) = (at, None);
        }
        if !free {
            return false;
        }
        now - *self.since.get_or_insert(now) >= STILL_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pictures_are_read() {
        for c in CARDS {
            let i = c.picture().unwrap();
            assert_eq!([i.width as i32, i.height as i32], SIZE, "{}", c.title);
        }
    }

    /// It waits for four seconds on one spot; a step, or anything in its way, starts them
    /// again.
    #[test]
    fn it_waits_for_a_quiet_moment() {
        let (mut w, a, b) = (Wait::default(), [1.0; 3], [2.0; 3]);
        assert!(!w.over(true, a, 1000) && !w.over(true, a, 4999));
        assert!(!w.over(true, b, 5000), "a step");
        assert!(!w.over(false, b, 8000), "a fight");
        assert!(!w.over(true, b, 9500));
        assert!(!w.over(true, b, 13_499) && w.over(true, b, 13_500));
    }
}
