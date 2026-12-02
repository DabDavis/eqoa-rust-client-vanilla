//! Number Colors (Extended > Number Colors; the server owner's of 2026-11-09,
//! from a player's ask "to see/change colors of damage/procs/healing for
//! player/pets similar to the way SS does ... Really helpful in testing to see
//! if things are working correctly": "we can add the number colors to extended
//! menu"): the floating numbers (`damage`) of the player's own figures and its
//! pet's in a colour chosen for what made them, where the server says what that
//! was. The game colours a number by its sign and by who made it (white a hit
//! made, yellow one taken, green a heal), and a pet's hit reaches its owner as
//! the owner's own, so a proc, a spell and a swing look alike; go-eqoa-server
//! tags each figure the player or its pet made with one byte after 0x00DB's body
//! once the client answers its offer (`net::session::OP_NUMBER_TAGS_OFFER`,
//! `number_tag`): the client answers 1 while any row is not Default.
//!
//! Six rows: Your Damage (a swing, a spell or an ability, a damage over time's
//! tick, a damage shield), Your Procs, Your Heals (a heal and a heal over time's
//! tick), and the same three for the pet. Each is Default, the game's own colour,
//! or one of `PALETTE`; every row is Default until chosen, so nothing changes
//! for a player who never picks one. An untagged number (any other server's,
//! a figure on the player that another made, a heal from another) is always the
//! game's colour, and so is any number while a server's patch colours them
//! (the reference server's S2: `s2::Rules::damage_rgb`, its three bytes, read as before).
//!
//! Two rows more, Merc Damage and Merc Heals, on a page of their own (Extended
//! > Merc Colors: Number Colors' page is full), for the figures the player's
//! merc made (go-eqoa-server's layout 2, the tag's bit 6; petition 1613,
//! Thorinoak: "Is there a way that the text color for mercs damage be changed
//! to be different than the chars?"). Unlike the others they are not Default
//! until chosen: Light Blue and Purple (`DEFAULTS`), so a merc's numbers stand
//! apart from the player's own without a pick, and the client asks for the tags
//! from the first login (`wanted`). Set to Default they are the game's colour:
//! a merc's hit the white of the player's own, its heal the green of any.
//!
//! One row more on Number Colors' page, Damage Taken (Heirloom petition 3081:
//! "change the colour of the damage numbers a mob does to me"): a hit another
//! made on the player, drawn over the player (the game's yellow,
//! `damage::Numbers`), in its colour. It needs no tag: the client knows a hit
//! taken by its attacker and defender (`TAKEN`, `taken_rgb`), so it asks
//! nothing of the server (`wanted` leaves it out) and works on any server but
//! one whose patch colours the numbers.

use net::session::NumberTag;

/// The rows, in the page's order: what each is called and its key in
/// `client.opt`.
pub const ROWS: usize = 9;
pub const LABELS: [&str; ROWS] = ["Your Damage", "Your Procs", "Your Heals", "Pet Damage", "Pet Procs", "Pet Heals", "Merc Damage", "Merc Heals", "Damage Taken"];
pub const KEYS: [&str; ROWS] = ["damage", "procs", "heals", "pet_damage", "pet_procs", "pet_heals", "merc_damage", "merc_heals", "taken"];

/// Damage Taken's row: a hit another made on the player (no tag says it).
pub const TAKEN: usize = 8;
/// Damage Taken's Extended item (290, not the next free: sibling lanes take
/// the next ones).
pub const TAKEN_ITEM: i32 = 290;

/// The Extended page's items for the rows (`options::EXTENDED_ITEMS`), in the
/// rows' order.
pub const ITEMS: [i32; ROWS] = [64, 65, 66, 67, 68, 69, 80, 81, TAKEN_ITEM];
/// Number Colors' page: the player's and the pet's rows, then Damage Taken
/// (seven: the page takes the menu's place, as Chat Tabs').
pub const NUMBER_ITEMS: [i32; 7] = [64, 65, 66, 67, 68, 69, TAKEN_ITEM];
/// Merc Colors' page: the merc's rows.
pub const MERC_ITEMS: [i32; 2] = [80, 81];

/// The row of an Extended item, none for another's.
pub fn row_of_item(item: i32) -> Option<usize> {
    ITEMS.iter().position(|&i| i == item)
}

/// Each row's choice until the player picks: Default (the game's colour) but
/// for the merc's, Light Blue for its damage and Purple for its heals, each
/// unlike the game's white, yellow and green (the owner, petition 1613: a
/// merc's numbers distinct from the player's own as they come).
pub const DEFAULTS: [Choice; ROWS] = [0, 0, 0, 0, 0, 0, 8, 6, 0];

/// One colour a row may take: its name on the page, its key in `client.opt`,
/// and the number's RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Paint {
    pub name: &'static str,
    pub key: &'static str,
    pub rgb: [u8; 3],
}

/// The colours after Default, each one clearly unlike the others and the
/// game's own (white, the yellow of a hit taken, the green of a heal: the
/// game's are named White and Green here), bright enough to read over the
/// world in the damage font (ours).
pub const PALETTE: [Paint; 11] = [
    Paint { name: "White", key: "white", rgb: [255, 255, 255] },
    Paint { name: "Yellow", key: "yellow", rgb: [255, 236, 40] },
    Paint { name: "Orange", key: "orange", rgb: [255, 140, 0] },
    Paint { name: "Red", key: "red", rgb: [255, 48, 48] },
    Paint { name: "Pink", key: "pink", rgb: [255, 110, 199] },
    Paint { name: "Purple", key: "purple", rgb: [176, 96, 255] },
    Paint { name: "Blue", key: "blue", rgb: [64, 112, 255] },
    Paint { name: "Light Blue", key: "light_blue", rgb: [130, 190, 255] },
    Paint { name: "Cyan", key: "cyan", rgb: [0, 240, 240] },
    Paint { name: "Green", key: "green", rgb: [0, 255, 0] },
    Paint { name: "Gray", key: "gray", rgb: [160, 160, 160] },
];

/// A row's choice: 0 Default, else `PALETTE[choice - 1]`.
pub type Choice = u8;

/// The colour a choice paints, none for Default (or a choice past the
/// palette, which reads as Default).
pub fn paint(choice: Choice) -> Option<&'static Paint> {
    (choice as usize).checked_sub(1).and_then(|i| PALETTE.get(i))
}

/// A choice's name on the page.
pub fn name(choice: Choice) -> &'static str {
    paint(choice).map_or("Default", |p| p.name)
}

/// A choice moved a step, right (`d` > 0) or left, round Default and the
/// palette.
pub fn step(choice: Choice, d: i32) -> Choice {
    let n = PALETTE.len() as i32 + 1;
    let at = (choice as i32).clamp(0, n - 1);
    (at + if d < 0 { n - 1 } else { 1 }).rem_euclid(n) as Choice
}

/// The choice a `client.opt` value names, none for one not understood.
pub fn from_key(key: &str) -> Option<Choice> {
    if key == "default" {
        return Some(0);
    }
    PALETTE.iter().position(|p| p.key == key).map(|i| i as Choice + 1)
}

/// The row a tag colours: Damage for a swing, a spell, a tick and a shield
/// (kinds 1-4), Procs for a proc (5), Heals for a heal and its ticks (6, 7),
/// the pet's three for the pet's, a merc's own pet's too (both bits, layout
/// 3: its colour as before that layout); the merc's Merc Damage for any that
/// hurts (a proc too) and Merc Heals for a heal and its ticks; none for a kind this client does not know.
pub fn row(tag: NumberTag) -> Option<usize> {
    let r = match tag.kind {
        1..=4 => 0,
        5 => 1,
        6 | 7 => 2,
        _ => return None,
    };
    Some(if tag.pet {
        r + 3
    } else if tag.merc {
        if r == 2 { 7 } else { 6 }
    } else {
        r
    })
}

/// The colour a tagged number is drawn in with the rows `choices`: its row's,
/// none (the game's own) when it is Default, untagged, or of a kind not known.
pub fn rgb(tag: Option<NumberTag>, choices: &[Choice; ROWS]) -> Option<[u8; 3]> {
    paint(choices[row(tag?)?]).map(|p| p.rgb)
}

/// Whether the server should tag the numbers: any row read off a tag not
/// Default (`Session::agree_number_tags`; Damage Taken needs none); with the
/// merc's rows' `DEFAULTS`, from the first login.
pub fn wanted(choices: &[Choice; ROWS]) -> bool {
    choices.iter().enumerate().any(|(i, &c)| i != TAKEN && paint(c).is_some())
}

/// The colour a hit taken is drawn in (a negative figure another made on the
/// player, untagged): Damage Taken's, none (the game's yellow) when Default.
pub fn taken_rgb(choices: &[Choice; ROWS]) -> Option<[u8; 3]> {
    paint(choices[TAKEN]).map(|p| p.rgb)
}

/// How a row's value is drawn on the page: in its colour (each channel a
/// float), with a shadow so a light one reads on the window; none for
/// Default, drawn as every other value.
pub fn swatch(choice: Choice) -> Option<[f32; 4]> {
    paint(choice).map(|p| [p.rgb[0] as f32 / 255.0, p.rgb[1] as f32 / 255.0, p.rgb[2] as f32 / 255.0, 1.0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(kind: u8, pet: bool) -> Option<NumberTag> {
        Some(NumberTag { kind, pet, merc: false })
    }

    fn merc(kind: u8) -> Option<NumberTag> {
        Some(NumberTag { kind, pet: false, merc: true })
    }

    /// Each kind to its row, the pet's three after the player's; a kind not
    /// known, and no tag, to none (the game's colour).
    #[test]
    fn kinds_go_to_their_rows() {
        let want = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (6, 2), (7, 2)];
        for (kind, r) in want {
            assert_eq!(row(NumberTag { kind, pet: false, merc: false }), Some(r), "kind {kind}");
            assert_eq!(row(NumberTag { kind, pet: true, merc: false }), Some(r + 3), "the pet's kind {kind}");
        }
        assert_eq!(row(NumberTag { kind: 8, pet: false, merc: false }), None);
        assert_eq!(row(NumberTag { kind: 0, pet: true, merc: false }), None);
        // the merc's: its damage (a proc too) and its heals
        for kind in 1..=5 {
            assert_eq!(row(NumberTag { kind, pet: false, merc: true }), Some(6), "the merc's kind {kind}");
        }
        for kind in [6, 7] {
            assert_eq!(row(NumberTag { kind, pet: false, merc: true }), Some(7), "the merc's kind {kind}");
        }
        // a merc's own pet's (both bits): the pet's rows, as before layout 3
        for (kind, r) in want {
            assert_eq!(row(NumberTag { kind, pet: true, merc: true }), Some(r + 3), "the merc's pet's kind {kind}");
        }
        assert_eq!(row(NumberTag { kind: 9, pet: false, merc: true }), None);
        // the control: a table that put procs with damage would fail the above
        assert_ne!(row(NumberTag { kind: 5, pet: false, merc: false }), row(NumberTag { kind: 1, pet: false, merc: false }));
    }

    /// Default draws the game's colour (none), a choice its paint, each row
    /// its own; an untagged number is the game's whatever is chosen.
    #[test]
    fn a_rows_colour_is_its_choice() {
        // the defaults: the merc's numbers coloured, every other the game's
        let d = DEFAULTS;
        assert!(wanted(&d), "the merc's rows ask for the tags from the first login");
        assert_eq!(rgb(merc(1), &d), Some([130, 190, 255]), "Merc Damage: Light Blue");
        assert_eq!(rgb(merc(3), &d), Some([130, 190, 255]), "its tick too");
        assert_eq!(rgb(merc(6), &d), Some([176, 96, 255]), "Merc Heals: Purple");
        assert_eq!(rgb(merc(7), &d), Some([176, 96, 255]), "its heal over time's tick");
        for k in 1..=7 {
            assert_eq!(rgb(tag(k, false), &d), None, "the player's own: the game's");
            assert_eq!(rgb(tag(k, true), &d), None, "the pet's: the game's");
        }
        // the control: the same merc tag read as a layout 1 server's pet bit is the pet's row
        assert_eq!(rgb(tag(1, true), &d), None);
        let mut c = [0; ROWS];
        for k in 1..=7 {
            assert_eq!(rgb(tag(k, false), &c), None, "every row Default: the game's colours");
            assert_eq!(rgb(tag(k, true), &c), None);
        }
        assert!(!wanted(&c), "nothing asked of the server");
        c[1] = from_key("red").unwrap();
        c[5] = from_key("cyan").unwrap();
        assert!(wanted(&c));
        assert_eq!(rgb(tag(5, false), &c), Some([255, 48, 48]), "Your Procs");
        assert_eq!(rgb(tag(6, true), &c), Some([0, 240, 240]), "Pet Heals");
        assert_eq!(rgb(tag(7, true), &c), Some([0, 240, 240]), "the pet's heal over time: Pet Heals");
        assert_eq!(rgb(tag(1, false), &c), None, "Your Damage still Default");
        assert_eq!(rgb(tag(5, true), &c), None, "Pet Procs still Default");
        assert_eq!(rgb(None, &c), None, "untagged: the game's");
        assert_eq!(rgb(tag(9, false), &c), None, "a kind not known: the game's");
        assert_eq!(rgb(merc(1), &c), None, "Merc Damage set to Default: the game's");
        assert!(LABELS.iter().zip(KEYS).all(|(l, k)| LABELS.iter().filter(|&&m| m == *l).count() == 1 && KEYS.iter().filter(|&&j| j == k).count() == 1));
        let mut paged: Vec<i32> = NUMBER_ITEMS.iter().chain(&MERC_ITEMS).copied().collect();
        paged.sort();
        let mut all = ITEMS.to_vec();
        all.sort();
        assert_eq!(paged, all, "the two pages hold every row once");
        assert_eq!(ITEMS.map(|i| row_of_item(i)), core::array::from_fn(Some));
    }

    /// The round: Default, then the palette, then Default again, either way;
    /// every name and key its own; keys read back to their choice.
    #[test]
    fn the_round_and_the_keys() {
        let n = PALETTE.len() as Choice + 1;
        let mut c = 0;
        let mut seen = vec![name(c)];
        for _ in 1..n {
            c = step(c, 1);
            seen.push(name(c));
        }
        assert_eq!(seen[0], "Default");
        assert_eq!(seen[1..], PALETTE.iter().map(|p| p.name).collect::<Vec<_>>()[..]);
        assert_eq!(step(c, 1), 0, "round to Default");
        assert_eq!(step(0, -1), n - 1, "left of Default: the last");
        assert_eq!(step(200, 1), 0, "a choice past the palette steps on from the last");
        for (i, p) in PALETTE.iter().enumerate() {
            assert_eq!(from_key(p.key), Some(i as Choice + 1));
            assert_eq!(PALETTE.iter().filter(|q| q.name == p.name || q.key == p.key || q.rgb == p.rgb).count(), 1, "{} is its own", p.name);
        }
        assert_eq!(from_key("default"), Some(0));
        assert_eq!(from_key("mauve"), None);
        assert_eq!(name(200), "Default", "past the palette reads as Default");
        assert_eq!(swatch(0), None);
        assert_eq!(swatch(from_key("white").unwrap()), Some([1.0; 4]));
    }

    /// Damage Taken (petition 3081): its own row, read off no tag; chosen, it
    /// colours a hit taken and asks nothing of the server; Default, the game's.
    #[test]
    fn damage_taken_is_its_own_row_and_needs_no_tag() {
        let mut c = [0; ROWS];
        assert_eq!(taken_rgb(&c), None, "Default: the game's yellow");
        c[TAKEN] = from_key("red").unwrap();
        assert_eq!(taken_rgb(&c), Some([255, 48, 48]));
        assert!(!wanted(&c), "no tag asked for it");
        for k in 1..=7 {
            assert_ne!(row(NumberTag { kind: k, pet: false, merc: false }), Some(TAKEN), "no tag reads as Damage Taken");
            assert_eq!(rgb(Some(NumberTag { kind: k, pet: true, merc: false }), &c), None);
        }
        assert_eq!((row_of_item(TAKEN_ITEM), LABELS[TAKEN], KEYS[TAKEN]), (Some(TAKEN), "Damage Taken", "taken"));
        assert!(NUMBER_ITEMS.contains(&TAKEN_ITEM) && !MERC_ITEMS.contains(&TAKEN_ITEM));
        // the control: another row chosen asks for the tags
        c[0] = 1;
        assert!(wanted(&c));
    }
}
