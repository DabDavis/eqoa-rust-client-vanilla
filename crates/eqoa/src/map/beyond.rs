//! The names the map gives a world's dark corners (the server owner's, 2026-12-04, over Tunaria's map: its
//! bottom left corner, drawn as a whole rectangle, is where the Dead Hills lie, so name that part "Frontiers"; the
//! water gets no name). A world's map is the rectangle round its zones' cells, and a cell with no zone is left the
//! colour outside the world (`OUTSIDE`). Tunaria's south-west corner is such a block: no zone of the Frontiers
//! disc's TUNARIA.ESF lies in it, and the game's own grid of area names (`zones`) names none of its cells. The Dead
//! Hills, which Frontiers brought, are in a world of their own (RATHE.ESF, `gWorldInfo` 1, which `places` shows),
//! so the corner is named and left dark, not drawn. The other empty cells, sea off the coasts, stay as they are.
//!
//! The name is drawn as an area's is (`chrome::names`), in the middle of the part of the block in the window, clear
//! of the chrome's panels and words (its legend runs along the window's bottom, where the corner often is), while
//! that part is big enough to hold it.

/// One dark corner: `gWorldInfo`'s world, its pieces (x0, z0, x1, z1, world units on the cells' lines; the name
/// goes in the first that has room for it), and its name.
pub struct Area {
    pub world: i32,
    pub rects: &'static [[f32; 4]],
    pub name: &'static str,
}

/// Tunaria's south-west, the cells the game names nothing in: columns 1 to 5, rows 12 to 16 (x 2,000..12,000, z
/// 24,000..34,000), a square, first; then row 11's three (columns 3 to 5, z 22,000..24,000) above it, for when the
/// legend along the window's bottom covers the square.
pub const AREAS: &[Area] = &[Area { world: 0, rects: &[[2000.0, 24000.0, 12000.0, 34000.0], [6000.0, 22000.0, 12000.0, 24000.0]], name: "Frontiers" }];

/// The blocks of world `world`.
pub fn of_world(world: i32) -> impl Iterator<Item = &'static Area> {
    AREAS.iter().filter(move |a| a.world == world)
}

/// Where a block's name goes (all in one unit, the frame's in play): the middle of the part of `block` (x0, y0, x1,
/// y1) inside `window`, when that part is wider than the name (`w`) by 16 and twice as tall as it (`h`), as an
/// area's name must be (`compose`); moved up or down to the nearest place, within the part, where it covers none of
/// `panels` (the chrome's footprint): the middle, else just above or just below a panel. None when the part is too
/// small or every place is covered.
pub fn place(block: [f32; 4], window: [f32; 4], w: f32, h: f32, panels: &[[f32; 4]]) -> Option<[f32; 2]> {
    let part = [block[0].max(window[0]), block[1].max(window[1]), block[2].min(window[2]), block[3].min(window[3])];
    if part[2] - part[0] < w + 16.0 || part[3] - part[1] < h * 2.0 {
        return None;
    }
    let mid = [(part[0] + part[2]) / 2.0, (part[1] + part[3]) / 2.0];
    // the name's half height with its 2 of clearance, and its rect at height y
    let half = h / 2.0 + 2.0;
    let rect = |y: f32| [mid[0] - w / 2.0 - 2.0, y - half, mid[0] + w / 2.0 + 2.0, y + half];
    let clear = |y: f32| {
        let r = rect(y);
        r[1] >= part[1] && r[3] <= part[3] && !panels.iter().any(|q| r[0] < q[2] && q[0] < r[2] && r[1] < q[3] && q[1] < r[3])
    };
    std::iter::once(mid[1])
        .chain(panels.iter().flat_map(|q| [q[1] - half, q[3] + half]))
        .filter(|&y| clear(y))
        .min_by(|a, b| (a - mid[1]).abs().total_cmp(&(b - mid[1]).abs()))
        .map(|y| [mid[0], y])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::cells::CELL;

    /// Each block lies on the cells' lines, inside its world's grid (Tunaria's, x 2,000..28,000, z 0..34,000), and
    /// every cell in it is one the game names nothing in (`ZoneName`'s 641, as `cells::name` asks it: a row and a
    /// column less one); a cell beside it that the game names is outside it.
    #[test]
    fn the_frontiers_corner_is_cells_the_game_names_nothing_in() {
        let tunaria: Vec<&Area> = of_world(0).collect();
        assert_eq!(tunaria.len(), 1);
        let a = tunaria[0];
        assert_eq!(a.name, "Frontiers");
        for rect in a.rects {
            for v in rect {
                assert_eq!(v % CELL, 0.0, "{v} is on a cell line");
            }
            assert!(rect[0] >= 2000.0 && rect[2] <= 28000.0 && rect[1] >= 0.0 && rect[3] <= 34000.0, "inside Tunaria's grid");
            let (c0, r0, c1, r1) = ((rect[0] / CELL) as i32, (rect[1] / CELL) as i32, (rect[2] / CELL) as i32, (rect[3] / CELL) as i32);
            for r in r0..r1 {
                for c in c0..c1 {
                    assert_eq!(crate::zones::zone(0, r - 1, c - 1), Some(641), "cell column {c}, row {r} is named nothing");
                }
                // the control: the column east of it is named (the coast)
                assert_ne!(crate::zones::zone(0, r - 1, c1 - 1), Some(641), "column {c1}, row {r}, east of it");
            }
        }
        // the controls: Highbourne's cell (row 10, column 1) and the sea west of row 11's strip are named
        assert_ne!(crate::zones::zone(0, 9, 0), Some(641), "Highbourne's cell");
        assert_ne!(crate::zones::zone(0, 10, 1), Some(641), "row 11, column 2: sea");
    }

    /// Only Tunaria has a block: the sea off its north coast and the other worlds have none.
    #[test]
    fn the_sea_and_the_other_worlds_get_no_name() {
        assert!(of_world(0).all(|a| a.rects.iter().all(|r| r[1] >= 2.0 * CELL)), "nothing in the north strip (rows 0 and 1)");
        for w in 1..6 {
            assert_eq!(of_world(w).count(), 0, "world {w}");
        }
    }

    const WINDOW: [f32; 4] = [0.0, 0.0, 1280.0, 960.0];

    /// The name goes in the middle of the block's part in the window: the whole block's middle when it is all in
    /// the window, the shown part's when the window cuts it; none off the window, or with the part too small for it
    /// (zoomed far out, or only a sliver shown).
    #[test]
    fn the_name_goes_in_the_middle_of_what_is_shown() {
        assert_eq!(place([100.0, 500.0, 380.0, 780.0], WINDOW, 90.0, 14.0, &[]), Some([240.0, 640.0]));
        assert_eq!(place([100.0, 700.0, 380.0, 1300.0], WINDOW, 90.0, 14.0, &[]), Some([240.0, 830.0]), "cut by the bottom: the shown part's middle");
        assert_eq!(place([-400.0, 500.0, -100.0, 780.0], WINDOW, 90.0, 14.0, &[]), None, "off the window's left");
        assert_eq!(place([100.0, 940.0, 380.0, 1300.0], WINDOW, 90.0, 14.0, &[]), None, "a sliver shown at the bottom");
        assert_eq!(place([100.0, 500.0, 200.0, 600.0], WINDOW, 90.0, 14.0, &[]), None, "too narrow for the name");
        assert_eq!(place([100.0, 500.0, 380.0, 520.0], WINDOW, 90.0, 14.0, &[]), None, "too short for it");
    }

    /// A legend line over the middle moves the name to the nearest clear place in the block, up before down; a
    /// block the panels cover wholly gets none.
    #[test]
    fn the_name_keeps_clear_of_the_chrome() {
        let legend = [[20.0, 630.0, 800.0, 660.0]];
        let at = place([100.0, 500.0, 380.0, 780.0], WINDOW, 90.0, 14.0, &legend).unwrap();
        assert_eq!(at[0], 240.0);
        assert!(at[1] < 630.0 && at[1] + 7.0 + 2.0 <= 630.0 && at[1] > 600.0, "just above the line: {at:?}");
        let covered = [[0.0, 400.0, 1280.0, 900.0]];
        assert_eq!(place([100.0, 500.0, 380.0, 780.0], WINDOW, 90.0, 14.0, &covered), None);
    }

    /// The whole of Tunaria in a 1280 x 960 window, as play lays it out (frame units, 640 x 448): the block runs
    /// from 314.7 down past the legend, whose first line's panel starts at 347; the name fits in the gap above it.
    #[test]
    fn zoomed_out_the_name_sits_above_the_legend() {
        let legend = [[4.0, 347.0, 409.0, 382.0], [4.0, 378.0, 562.0, 413.0], [4.0, 409.0, 430.0, 444.0]];
        let at = place([139.4, 314.7, 278.3, 444.4], [0.0, 0.0, 640.0, 448.0], 80.0, 21.0, &legend).unwrap();
        assert!(at[1] - 12.5 >= 314.7 && at[1] + 12.5 <= 347.0, "in the gap: {at:?}");
    }
}
