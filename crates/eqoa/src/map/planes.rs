//! A world that holds more than one plane is shown one plane at a time (the
//! server owner, 2026-12-25: "the minimap and map need per plane view so if
//! players are on a different plane it shows only that"). World 5, the Secret
//! Zones, is one grid holding the Plane of Disease (the disc names it "Last
//! Home") and the Zaoran Plateau, lava tiles between: the map and the minimap
//! show the one the player is on, and nothing of the other, its picture,
//! names, marks, waypoints and members included. Every other world is one
//! plane (the Plane of Sky's two tiles are one plane), and a world looked at
//! from the list of places is shown whole.

/// The planes of world `world`, each the tile (x0, z0, x1, z1) that holds it
/// (the world's zones with anything placed in them); none where the world is
/// one plane.
pub fn of_world(world: i32) -> &'static [[f32; 4]] {
    match world {
        5 => &[[4000.0, 2000.0, 6000.0, 4000.0], [4000.0, 6000.0, 6000.0, 8000.0]],
        _ => &[],
    }
}

/// The plane the point `p` (x, z) is on: the one holding it, else (in the
/// lava between) the nearest; none where the world is one plane.
pub fn at(world: i32, p: [f32; 2]) -> Option<[f32; 4]> {
    let far = |r: &[f32; 4]| {
        let dx = (r[0] - p[0]).max(p[0] - r[2]).max(0.0);
        let dz = (r[1] - p[1]).max(p[1] - r[3]).max(0.0);
        dx * dx + dz * dz
    };
    of_world(world).iter().copied().min_by(|a, b| far(a).total_cmp(&far(b)))
}

/// Whether the point `at` (x, z) is shown when `plane` is: everything where
/// no plane is.
pub fn shows(plane: Option<[f32; 4]>, at: [f32; 2]) -> bool {
    plane.is_none_or(|r| at[0] >= r[0] && at[0] <= r[2] && at[1] >= r[1] && at[1] <= r[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_secret_zones_are_two_planes_and_other_worlds_one() {
        let disease = at(5, [4519.0, 2500.0]).unwrap();
        assert!(shows(Some(disease), [4200.0, 2238.0]), "the Plane of Disease's creatures");
        assert!(!shows(Some(disease), [4280.0, 6700.0]), "the other plane's are not shown from it");
        assert!(shows(at(5, [4280.0, 6700.0]), [4280.0, 6700.0]), "nor its own left out on it");
        // in the lava below the Plane of Disease, still that plane
        assert_eq!(at(5, [4500.0, 4200.0]), Some(disease));
        assert_ne!(at(5, [4280.0, 8700.0]), Some(disease));
        for world in 0..5 {
            assert_eq!(at(world, [4519.0, 2500.0]), None, "world {world}");
        }
        assert!(shows(None, [4280.0, 6700.0]));
    }
}
