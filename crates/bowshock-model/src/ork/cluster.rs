//! OpenRocket's named cluster patterns (`<clusterconfiguration>`, `<clusterscale>`, `<clusterrotation>` of an inner tube) as
//! [`MotorCluster`]s and back.
//!
//! OpenRocket names thirteen patterns besides `single` and places their tubes in units of one tube *diameter* times `clusterscale` (the separation
//! of neighbouring tubes is `2 r scale`). Each pattern here is the plain geometry it names, read off by listing the positions of
//! each in OpenRocket's own units: a `double` is two tubes a pitch apart, `3-row` and `4-row` are in a line, `n-ring` a regular
//! polygon of side one pitch, `n-star` a middle tube with `n` round it at a pitch of one, `9-grid` a 3 x 3 grid at a pitch of 1.4
//! and `9-star` a middle tube with eight round it at 1.4. The pitch of the named pattern at scale 1 is [`Named::pitch`].
//!
//! The rotation of the file is clockwise, the same sense as [`MotorCluster::rotation`] (from +Y towards +X), so it is that rotation less
//! the turn each pattern's first position differs by from [`MotorCluster::offsets`]: a 6-ring has a vertex straight up in
//! OpenRocket (a flat side down here) and a 4-star's ring has its tubes on the diagonals (on the axes here).

use std::f64::consts::PI;

use crate::cluster::{ClusterLayout, MotorCluster};

/// One of OpenRocket's named patterns.
struct Named {
    /// The `<clusterconfiguration>` text.
    name: &'static str,
    layout: ClusterLayout,
    count: u8,
    /// The pitch in tube diameters at `clusterscale` 1.
    pitch: f64,
    /// How far [`MotorCluster::offsets`] at rotation 0 has to be turned (radians, clockwise) to be the pattern OpenRocket draws at rotation 0.
    turn: f64,
}

const NAMED: [Named; 13] = [
    Named { name: "double", layout: ClusterLayout::Row, count: 2, pitch: 1.0, turn: 0.0 },
    Named { name: "3-row", layout: ClusterLayout::Row, count: 3, pitch: 1.0, turn: 0.0 },
    Named { name: "4-row", layout: ClusterLayout::Row, count: 4, pitch: 1.0, turn: 0.0 },
    Named { name: "3-ring", layout: ClusterLayout::Ring, count: 3, pitch: 1.0, turn: 0.0 },
    Named { name: "4-ring", layout: ClusterLayout::Ring, count: 4, pitch: 1.0, turn: 0.0 },
    Named { name: "5-ring", layout: ClusterLayout::Ring, count: 5, pitch: 1.0, turn: 0.0 },
    Named { name: "6-ring", layout: ClusterLayout::Ring, count: 6, pitch: 1.0, turn: PI / 6.0 },
    Named { name: "3-star", layout: ClusterLayout::Star, count: 4, pitch: 1.0, turn: 0.0 },
    Named { name: "4-star", layout: ClusterLayout::Star, count: 5, pitch: 1.0, turn: PI / 4.0 },
    Named { name: "5-star", layout: ClusterLayout::Star, count: 6, pitch: 1.0, turn: 0.0 },
    Named { name: "6-star", layout: ClusterLayout::Star, count: 7, pitch: 1.0, turn: 0.0 },
    Named { name: "9-grid", layout: ClusterLayout::Grid, count: 9, pitch: 1.4, turn: 0.0 },
    Named { name: "9-star", layout: ClusterLayout::Star, count: 9, pitch: 1.4, turn: 0.0 },
];

/// The cluster a file's `<clusterconfiguration>` `name` with `scale` and `rotation` (radians, clockwise) is: `Ok(None)` for `single`,
/// `Err(())` for a name that is not one of OpenRocket's.
pub(super) fn from_ork(name: &str, scale: f64, rotation: f64) -> Result<Option<MotorCluster>, ()> {
    if name == "single" {
        return Ok(None);
    }
    let n = NAMED.iter().find(|n| n.name == name).ok_or(())?;
    Ok(MotorCluster { layout: n.layout, count: n.count, spacing: n.pitch * scale, rotation: n.turn + rotation }.clean())
}

/// How a cluster is written: its name, scale and rotation (radians, clockwise); `None` for a pattern OpenRocket has no name for.
pub(super) fn to_ork(c: &MotorCluster) -> Option<(&'static str, f64, f64)> {
    // Two tubes are a `double` whether they were a row, a ring or a grid of two (a star of two is a vertical pair, which has no name).
    let n = NAMED.iter().find(|n| (n.layout == c.layout && n.count == c.count) || (n.name == "double" && c.count == 2 && c.layout != ClusterLayout::Star))?;
    Some((n.name, c.spacing / n.pitch, c.rotation - n.turn))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OpenRocket's own positions of the patterns at scale 1, rotation 0, in tube diameters (listed from the program: `ClusterConfiguration.getPoints`).
    fn openrocket_points(name: &str) -> Vec<(f64, f64)> {
        let h = 3.0_f64.sqrt() / 2.0;
        let s = 0.5_f64.sqrt();
        let pent = |k: usize| {
            let a = PI / 2.0 - 2.0 * PI * k as f64 / 5.0;
            let r = 0.5 / (PI / 5.0).sin();
            (r * a.cos(), r * a.sin())
        };
        match name {
            "double" => vec![(-0.5, 0.0), (0.5, 0.0)],
            "3-row" => vec![(-1.0, 0.0), (0.0, 0.0), (1.0, 0.0)],
            "4-row" => vec![(-1.5, 0.0), (-0.5, 0.0), (0.5, 0.0), (1.5, 0.0)],
            "3-ring" => vec![(-0.5, -0.5 / 3.0_f64.sqrt()), (0.5, -0.5 / 3.0_f64.sqrt()), (0.0, 1.0 / 3.0_f64.sqrt())],
            "4-ring" => vec![(-0.5, 0.5), (0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)],
            "5-ring" => (0..5).map(pent).collect(),
            "6-ring" => vec![(0.0, 1.0), (h, 0.5), (h, -0.5), (0.0, -1.0), (-h, -0.5), (-h, 0.5)],
            "3-star" => vec![(0.0, 0.0), (0.0, 1.0), (h, -0.5), (-h, -0.5)],
            "4-star" => vec![(0.0, 0.0), (-s, s), (s, s), (s, -s), (-s, -s)],
            "5-star" => std::iter::once((0.0, 0.0))
                .chain((0..5).map(|k| ((PI / 2.0 - 2.0 * PI * k as f64 / 5.0).cos(), (PI / 2.0 - 2.0 * PI * k as f64 / 5.0).sin())))
                .collect(),
            "6-star" => vec![(0.0, 0.0), (0.0, 1.0), (h, 0.5), (h, -0.5), (0.0, -1.0), (-h, -0.5), (-h, 0.5)],
            "9-grid" => (0..9).map(|k| (1.4 * ((k % 3) as f64 - 1.0), 1.4 * (1.0 - (k / 3) as f64))).collect(),
            "9-star" => std::iter::once((0.0, 0.0)).chain((0..8).map(|k| (1.4 * (PI / 4.0 * k as f64).cos(), 1.4 * (PI / 4.0 * k as f64).sin()))).collect(),
            _ => unreachable!(),
        }
    }

    fn same_set(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
        a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| (p.0 - q.0).abs() < 1e-3 && (p.1 - q.1).abs() < 1e-3))
    }

    /// Every named pattern reproduces OpenRocket's positions (the set of centres, in tube diameters) at scale 1, and at another scale and
    /// rotation (clockwise in the file and in the cluster: the points are those of the pattern turned clockwise).
    #[test]
    fn the_named_patterns_are_the_positions_openrocket_lists() {
        for n in &NAMED {
            let c = from_ork(n.name, 1.0, 0.0).unwrap().unwrap();
            assert_eq!(c.count, n.count);
            assert!(same_set(&c.offsets(1.0), &openrocket_points(n.name)), "{}: {:?}", n.name, c.offsets(1.0));
            // scale 1.5, turned 0.3 rad clockwise: the points of the file are rotated by -0.3 and scaled
            let c = from_ork(n.name, 1.5, 0.3).unwrap().unwrap();
            let want: Vec<(f64, f64)> = openrocket_points(n.name)
                .iter()
                .map(|p| {
                    let (s, k) = ((-0.3_f64).sin(), (-0.3_f64).cos());
                    (1.5 * (p.0 * k - p.1 * s), 1.5 * (p.0 * s + p.1 * k))
                })
                .collect();
            assert!(same_set(&c.offsets(1.0), &want), "{} turned", n.name);
        }
    }

    #[test]
    fn names_round_trip_and_unknown_ones_are_refused() {
        for n in &NAMED {
            let c = from_ork(n.name, 1.2, 0.5).unwrap().unwrap();
            let (name, scale, rotation) = to_ork(&c).unwrap();
            assert_eq!(name, n.name);
            assert!((scale - 1.2).abs() < 1e-12);
            let off = (rotation - 0.5).rem_euclid(2.0 * PI);
            assert!(off < 1e-9 || 2.0 * PI - off < 1e-9, "{name}: {rotation}");
        }
        assert_eq!(from_ork("single", 1.0, 0.0), Ok(None));
        assert_eq!(from_ork("7-ring", 1.0, 0.0), Err(()));
        // a pattern OpenRocket has no name for
        assert!(to_ork(&MotorCluster::new(ClusterLayout::Ring, 7)).is_none());
        assert!(to_ork(&MotorCluster::new(ClusterLayout::Row, 5)).is_none());
    }
}
