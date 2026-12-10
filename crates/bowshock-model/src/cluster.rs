//! Clusters of motors in one mount: several identical tubes in a pattern across the airframe, each holding the same motor.
//!
//! A cluster is stored on the inner tube it multiplies ([`InternalPart::cluster`](crate::InternalPart::cluster)): the tube is one
//! of `count` identical tubes placed in a [`ClusterLayout`] about the airframe axis, and the mount's motor in a configuration is
//! the motor of every tube. The pattern is centred on the axis (its centroid is the axis), so the cluster's CG is on the axis and
//! only the moments of inertia see the offsets.
//!
//! Positions are written from the plain geometry of each pattern, in tube diameters `d`, with `s` the cluster's `spacing`:
//!
//! | layout | `count` tubes | positions |
//! |---|---|---|
//! | [`Row`](ClusterLayout::Row) | `n` in a line | evenly `s d` apart along X, centred |
//! | [`Ring`](ClusterLayout::Ring) | `n` on a circle | a regular `n`-gon whose neighbours are `s d` apart (circumradius `s d / (2 sin(pi/n))`), a flat side down |
//! | [`Star`](ClusterLayout::Star) | one in the middle and `n - 1` round it | the ring tubes on a circle of radius `s d`, one straight up |
//! | [`Grid`](ClusterLayout::Grid) | `n` in rows | a square grid of pitch `s d`, `ceil(sqrt(n))` wide, filled row by row, centred on its centroid |
//!
//! Rotation turns the whole pattern about the axis the way the angle of a radial part does: from +Y towards +X (so a rotation of a quarter turn
//! takes the tube that was straight up to +X, and a fin at angle 0 and the first tube of a ring both point to +Y).
//!
//! The moments of inertia follow the parallel-axis theorem: a mass `m` at distance `r` from the axis adds `m r^2` about the long
//! axis and, averaged over the directions the offset can point in, `m r^2 / 2` about a transverse axis through the CG (the same
//! averaging the model already uses for off-axis parts, see [`Rocket::component_mass`](crate::Rocket::component_mass)). For a
//! ring of three or more that average is exact; for two tubes it is the mean over the pattern's turn.

use std::cell::Cell;
use std::f64::consts::{FRAC_PI_2, PI};

use serde::{Deserialize, Serialize, Serializer};

/// The most tubes a cluster has.
pub const MAX_CLUSTER: u8 = 12;

/// The smallest and largest [`MotorCluster::spacing`] (tube diameters): at least touching.
pub const SPACING_RANGE: (f64, f64) = (1.0, 5.0);

/// How the tubes of a cluster are arranged (see the module docs for the positions).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ClusterLayout {
    /// In a line.
    Row,
    /// On a circle, a regular polygon.
    Ring,
    /// One in the middle and the rest on a circle round it.
    Star,
    /// In a square grid.
    Grid,
}

impl ClusterLayout {
    /// Every layout, in the order the inspector lists them.
    pub const ALL: [ClusterLayout; 4] = [ClusterLayout::Row, ClusterLayout::Ring, ClusterLayout::Star, ClusterLayout::Grid];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            ClusterLayout::Row => "Row",
            ClusterLayout::Ring => "Ring",
            ClusterLayout::Star => "Star",
            ClusterLayout::Grid => "Grid",
        }
    }
}

/// A cluster of identical tubes about the axis: how many, in which pattern, how far apart and turned how far.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotorCluster {
    /// The pattern.
    pub layout: ClusterLayout,
    /// How many tubes (motors) in all, `2..=`[`MAX_CLUSTER`].
    pub count: u8,
    /// The pitch in tube outer diameters: between neighbours of a row, a ring or a grid, from the middle tube to the ring of a
    /// star. At least 1 (touching).
    pub spacing: f64,
    /// Turn of the pattern about the axis, radians, from +Y towards +X like a radial part's angle.
    pub rotation: f64,
}

impl MotorCluster {
    /// A cluster of `count` tubes in `layout`, touching, unturned.
    pub fn new(layout: ClusterLayout, count: u8) -> MotorCluster {
        MotorCluster { layout, count, spacing: SPACING_RANGE.0, rotation: 0.0 }
    }

    /// This cluster with its numbers made sensible: a count in `2..=MAX_CLUSTER`, a finite spacing in [`SPACING_RANGE`] and a finite
    /// rotation within a turn either way. `None` for a count below two (a single tube is no cluster).
    pub fn clean(self) -> Option<MotorCluster> {
        let finite = |x: f64, fallback: f64| if x.is_finite() { x } else { fallback };
        (self.count >= 2).then(|| MotorCluster {
            count: self.count.min(MAX_CLUSTER),
            spacing: finite(self.spacing, SPACING_RANGE.0).clamp(SPACING_RANGE.0, SPACING_RANGE.1),
            rotation: finite(self.rotation, 0.0).rem_euclid(2.0 * PI).min(2.0 * PI),
            ..self
        })
    }

    /// The tube centres across the airframe axis, metres, for tubes of outer diameter `tube_diameter`: `(x, y)` in the rocket's axes
    /// (angle 0 of a radial part is +Y, increasing towards +X). Their centroid is the origin.
    pub fn offsets(&self, tube_diameter: f64) -> Vec<(f64, f64)> {
        let n = usize::from(self.count.max(1));
        let u = self.spacing * tube_diameter;
        let on_circle = |radius: f64, first: f64, k: usize, of: usize| {
            let a = first + 2.0 * PI * k as f64 / of as f64;
            (radius * a.cos(), radius * a.sin())
        };
        let mut points: Vec<(f64, f64)> = match self.layout {
            ClusterLayout::Row => (0..n).map(|k| (u * k as f64, 0.0)).collect(),
            ClusterLayout::Ring if n >= 2 => {
                // A flat side down: a vertex straight up for an odd count, half a step round for an even one.
                let first = FRAC_PI_2 + if n % 2 == 0 { PI / n as f64 } else { 0.0 };
                (0..n).map(|k| on_circle(u / (2.0 * (PI / n as f64).sin()), first, k, n)).collect()
            }
            ClusterLayout::Ring => vec![(0.0, 0.0)],
            ClusterLayout::Star => std::iter::once((0.0, 0.0)).chain((0..n - 1).map(|k| on_circle(u, FRAC_PI_2, k, n - 1))).collect(),
            ClusterLayout::Grid => {
                let columns = (n as f64).sqrt().ceil() as usize;
                (0..n).map(|k| (u * (k % columns) as f64, -u * (k / columns) as f64)).collect()
            }
        };
        let (cx, cy) = (points.iter().map(|p| p.0).sum::<f64>() / n as f64, points.iter().map(|p| p.1).sum::<f64>() / n as f64);
        let (sin, cos) = self.rotation.sin_cos();
        for p in &mut points {
            let (x, y) = (p.0 - cx, p.1 - cy);
            // a turn from +Y towards +X is clockwise in the (x, y) plane
            *p = (x * cos + y * sin, -x * sin + y * cos);
        }
        points
    }

    /// The mean of the squared distance of the tube centres from the axis, m^2: what the parallel-axis terms of the cluster use.
    pub fn mean_radius_squared(&self, tube_diameter: f64) -> f64 {
        let points = self.offsets(tube_diameter);
        points.iter().map(|p| p.0 * p.0 + p.1 * p.1).sum::<f64>() / points.len() as f64
    }

    /// The radius of the smallest circle about the axis that holds every tube, m: the farthest centre plus a tube's radius.
    pub fn reach(&self, tube_diameter: f64) -> f64 {
        self.offsets(tube_diameter).iter().map(|p| p.0.hypot(p.1)).fold(0.0, f64::max) + tube_diameter / 2.0
    }

    /// `"Ring of 3"`.
    pub fn label(&self) -> String {
        format!("{} of {}", self.layout.name(), self.count)
    }
}

thread_local! {
    /// Whether a [`MotorCluster`] was serialised since [`sees_cluster`] started.
    static CLUSTER_SEEN: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` (which serialises a document) and tells whether it wrote a [`MotorCluster`] (a file format 1.2 addition).
pub(crate) fn sees_cluster<T>(f: impl FnOnce() -> T) -> (T, bool) {
    let outer = CLUSTER_SEEN.with(|seen| seen.replace(false));
    let out = f();
    (out, CLUSTER_SEEN.with(|seen| seen.replace(outer)))
}

/// Serde for `InternalPart::cluster`: the derived encoding, noting that the document uses a cluster ([`sees_cluster`]).
pub(crate) fn serialize_noted<S: Serializer>(cluster: &Option<MotorCluster>, s: S) -> Result<S::Ok, S::Error> {
    if cluster.is_some() {
        CLUSTER_SEEN.with(|seen| seen.set(true));
    }
    cluster.serialize(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    fn near(a: (f64, f64), b: (f64, f64)) -> bool {
        close(a.0, b.0) && close(a.1, b.1)
    }

    /// Whether the two sets of points are the same set.
    fn same_set(a: &[(f64, f64)], b: &[(f64, f64)]) -> bool {
        a.len() == b.len() && a.iter().all(|p| b.iter().any(|q| (p.0 - q.0).abs() < 1e-9 && (p.1 - q.1).abs() < 1e-9))
    }

    #[test]
    fn every_pattern_is_centred_with_the_right_neighbour_distance() {
        for layout in ClusterLayout::ALL {
            for count in 2..=MAX_CLUSTER {
                let c = MotorCluster { layout, count, spacing: 1.3, rotation: 0.4 };
                let points = c.offsets(0.02);
                assert_eq!(points.len(), usize::from(count));
                let (cx, cy) = (points.iter().map(|p| p.0).sum::<f64>(), points.iter().map(|p| p.1).sum::<f64>());
                assert!(cx.abs() < 1e-12 && cy.abs() < 1e-12, "{layout:?} {count}: centroid ({cx}, {cy})");
            }
        }
        // two tubes: a spacing of 1 puts them touching
        let two = MotorCluster::new(ClusterLayout::Row, 2).offsets(0.02);
        assert!(close((two[0].0 - two[1].0).abs(), 0.02));
        // a ring's neighbours are one pitch apart, the circumradius of a triangle is the side over root 3
        let ring = MotorCluster { layout: ClusterLayout::Ring, count: 3, spacing: 1.5, rotation: 0.0 }.offsets(0.02);
        for i in 0..3 {
            let (a, b) = (ring[i], ring[(i + 1) % 3]);
            assert!(close((a.0 - b.0).hypot(a.1 - b.1), 0.03));
            assert!(close(a.0.hypot(a.1), 0.03 / 3.0_f64.sqrt()));
        }
        // a flat side down: the two lowest tubes of a triangle share a height, the third is straight up
        assert!(close(ring[1].1, ring[2].1) && ring[0].0.abs() < 1e-12 && ring[0].1 > 0.0);
    }

    #[test]
    fn the_patterns_have_their_published_shapes() {
        let d = 1.0;
        // a square of side 1 is the 4-ring: corners at (+-0.5, +-0.5)
        let square = MotorCluster::new(ClusterLayout::Ring, 4).offsets(d);
        assert!(same_set(&square, &[(0.5, 0.5), (-0.5, 0.5), (0.5, -0.5), (-0.5, -0.5)]));
        // a 3-star is a middle tube and three at a unit radius, one up
        let star = MotorCluster::new(ClusterLayout::Star, 4).offsets(d);
        let s3 = 3.0_f64.sqrt() / 2.0;
        assert!(same_set(&star, &[(0.0, 0.0), (0.0, 1.0), (s3, -0.5), (-s3, -0.5)]));
        // a 3 x 3 grid at a pitch of 1.4
        let grid = MotorCluster { layout: ClusterLayout::Grid, count: 9, spacing: 1.4, rotation: 0.0 }.offsets(d);
        assert!(grid.iter().all(|p| (p.0.abs() < 1e-12 || close(p.0.abs(), 1.4)) && (p.1.abs() < 1e-12 || close(p.1.abs(), 1.4))));
        assert!(grid.iter().any(|p| near(*p, (0.0, 0.0))));
        // a row of three is centred on its middle tube
        assert!(same_set(&MotorCluster::new(ClusterLayout::Row, 3).offsets(d), &[(-1.0, 0.0), (0.0, 0.0), (1.0, 0.0)]));
    }

    #[test]
    fn rotation_turns_the_pattern_from_y_towards_x_like_a_radial_angle() {
        let row = MotorCluster { layout: ClusterLayout::Row, count: 2, spacing: 1.0, rotation: FRAC_PI_2 };
        let p = row.offsets(2.0);
        // along X before, along Y after the quarter turn (the first tube was at -x: it goes to +y)
        assert!(near(p[0], (0.0, 1.0)) && near(p[1], (0.0, -1.0)), "{p:?}");
        // a ring's first tube is straight up (+Y, where a fin at angle 0 points); a quarter turn puts it at +X
        let ring = MotorCluster { layout: ClusterLayout::Ring, count: 3, spacing: 1.0, rotation: FRAC_PI_2 }.offsets(1.0);
        assert!(close(ring[0].1, 0.0) && ring[0].0 > 0.5, "{ring:?}");
        assert!(close(row.mean_radius_squared(2.0), 1.0));
    }

    #[test]
    fn a_count_below_two_is_no_cluster_and_numbers_are_made_sensible() {
        assert_eq!(MotorCluster::new(ClusterLayout::Ring, 1).clean(), None);
        let c = MotorCluster { layout: ClusterLayout::Ring, count: 200, spacing: f64::NAN, rotation: -0.5 }.clean().unwrap();
        assert_eq!((c.count, c.spacing), (MAX_CLUSTER, SPACING_RANGE.0));
        assert!(c.rotation >= 0.0 && close(c.rotation, 2.0 * PI - 0.5));
        assert_eq!(MotorCluster { spacing: 0.2, ..c }.clean().unwrap().spacing, 1.0);
        assert_eq!(MotorCluster { spacing: 9.0, ..c }.clean().unwrap().spacing, 5.0);
    }

    use crate::format::{peek, FormatVersion, FORMAT, FORMAT_BASE};
    use crate::geometry::{NoseShape, PartKind, PodBody, RadialKind};
    use crate::internal::InternalKind;
    use crate::material::MaterialId;
    use crate::{PartId, Rocket};

    const TUBE_D: f64 = 0.041;

    /// A 4" rocket with a 41 mm motor mount holding an H128W, and the mount's id.
    fn with_mount() -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1016, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.9, diameter: 0.1016 }).unwrap();
        let mount = r
            .attach_internal(tube, 0.55, InternalKind::InnerTube { outer_diameter: TUBE_D, thickness: 0.0015, length: 0.25, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let config = r.active_config_id();
        r.set_motor(config, mount, Some(crate::MotorRef::new("H128W", "AeroTech"))).unwrap();
        (r, tube, mount)
    }

    #[test]
    fn a_cluster_weighs_n_tubes_with_the_parallel_axis_terms() {
        let (mut r, _, mount) = with_mount();
        let one = r.component_mass(mount).unwrap();
        assert!(r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
        let three = r.component_mass(mount).unwrap();
        let r2 = TUBE_D * TUBE_D / 3.0;
        assert!(close(three.mass, 3.0 * one.mass) && close(three.cg, one.cg));
        assert!(close(three.i_rot, 3.0 * (one.i_rot + one.mass * r2)), "{} vs {}", three.i_rot, 3.0 * (one.i_rot + one.mass * r2));
        assert!(close(three.i_long, 3.0 * (one.i_long + one.mass * r2 / 2.0)));
        // the dry rocket carries all three
        let dry_with = r.dry_mass().mass;
        r.set_cluster(mount, None);
        assert!((dry_with - r.dry_mass().mass - 2.0 * one.mass).abs() < 1e-12);
        // a mass override on a cluster is for all its tubes
        r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Row, 2)));
        r.set_mass_override(mount, Some(0.5));
        assert!(close(r.component_mass(mount).unwrap().mass, 0.5));
    }

    #[test]
    fn the_mount_reports_its_cluster_and_a_lone_tube_is_unchanged() {
        let (mut r, tube, mount) = with_mount();
        let m = r.motor_mounts()[0];
        assert_eq!((m.cluster, m.tubes(), m.motors(), m.spread_squared()), (None, 1, 1, 0.0));
        assert!(close(m.reach(), TUBE_D / 2.0));
        r.set_cluster(mount, Some(MotorCluster { layout: ClusterLayout::Star, count: 5, spacing: 1.1, rotation: 0.2 }));
        let m = r.motor_mounts()[0];
        assert_eq!((m.tubes(), m.motors()), (5, 5));
        assert!(close(m.reach(), 1.1 * TUBE_D + TUBE_D / 2.0));
        // 4 of the 5 tubes sit at 1.1 d, one on the axis
        assert!(close(m.spread_squared(), 4.0 * (1.1 * TUBE_D).powi(2) / 5.0));
        // the configuration is named for the count: `5× H128W`, and a lone tube's by the motor alone
        let config = r.active_config_id();
        assert!(r.configuration_name(config).unwrap().starts_with("5\u{00D7} H128W"), "{:?}", r.configuration_name(config));
        assert_eq!(m.labelled("H128W-8"), "5\u{00D7} H128W-8");
        // a count of one is no cluster; a part that is not an inner tube takes none
        assert!(r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Row, 1))));
        assert_eq!(r.cluster(mount), None);
        assert!(r.configuration_name(config).unwrap().starts_with("H128W"));
        assert!(!r.set_cluster(tube, Some(MotorCluster::new(ClusterLayout::Row, 2))));
        let chute = r
            .attach_internal(
                tube,
                0.1,
                InternalKind::Parachute {
                    diameter: 0.9,
                    cd: 0.75,
                    line_count: 8,
                    line_length: 0.9,
                    line_material: MaterialId::BRAIDED_NYLON_2MM,
                    packed_length: 0.15,
                    packed_diameter: None,
                    deploy: Default::default(),
                },
            )
            .unwrap();
        assert!(!r.set_cluster(chute, Some(MotorCluster::new(ClusterLayout::Row, 2))));
    }

    /// A document that uses a cluster raises `requires` to 1.2 (a 1.1 reader would fly one motor); one that does not still opens in a 1.0 build.
    #[test]
    fn a_cluster_raises_requires_to_1_2_round_trips_and_is_deterministic() {
        let requires_of = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
        let (mut r, _, mount) = with_mount();
        assert_eq!(r.requires(), FORMAT_BASE);
        assert_eq!(requires_of(&r.to_bytes()), (1, 0), "no cluster: a 1.0 build opens it");
        let cluster = MotorCluster { layout: ClusterLayout::Ring, count: 4, spacing: 1.25, rotation: 0.5 };
        r.set_cluster(mount, Some(cluster));
        assert_eq!(r.requires(), FormatVersion { major: 1, minor: 2 });
        let bytes = r.to_bytes();
        assert_eq!(requires_of(&bytes), (1, 2));
        assert_eq!(peek(&bytes).unwrap().requires, FormatVersion { major: 1, minor: 2 });
        assert!(r.requires() <= FORMAT);
        let back = Rocket::from_bytes(&bytes).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.cluster(mount), Some(cluster));
        assert_eq!(back.to_bytes(), bytes, "the same document writes the same bytes");
        // back to a lone tube: 1.0 again
        r.set_cluster(mount, None);
        assert_eq!(requires_of(&r.to_bytes()), (1, 0));
    }

    /// The same holds for a cluster in a pod's body, which a rocket carries inside its pod set.
    #[test]
    fn a_cluster_in_a_pods_mount_raises_requires_too() {
        let (mut r, tube, _) = with_mount();
        let pod = r.attach_radial(tube, 0.3, 0.0, 2, RadialKind::Pod { gap: 0.0, body: PodBody::standard(0.1, 1.0) }).unwrap();
        let pod_tube = r.radial(pod).unwrap().kind.pod_body().unwrap().parts()[1].id;
        let pod_mount = r
            .attach_internal(
                pod_tube,
                0.1,
                InternalKind::InnerTube { outer_diameter: 0.0229, thickness: 0.0005, length: 0.2, motor_mount: true, overhang: 0.0 },
            )
            .unwrap();
        assert_eq!(r.requires(), FORMAT_BASE);
        assert!(r.set_cluster(pod_mount, Some(MotorCluster::new(ClusterLayout::Row, 2))));
        assert_eq!(r.requires(), FormatVersion { major: 1, minor: 2 });
        // the pod's mount stands for 2 pod copies x 2 tubes
        let m = r.motor_mounts().into_iter().find(|m| m.id == pod_mount).unwrap();
        assert_eq!((m.copies, m.tubes(), m.motors()), (2, 2, 4));
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().cluster(pod_mount), r.cluster(pod_mount));
    }

    #[test]
    fn the_reach_holds_every_tube() {
        let c = MotorCluster::new(ClusterLayout::Ring, 4);
        // a square of unit side: centres at 0.707, plus a tube radius
        assert!(close(c.reach(1.0), 0.5_f64.sqrt() + 0.5));
        assert!(close(c.mean_radius_squared(1.0), 0.5));
    }
}
