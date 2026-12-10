//! Motor clusters through the model -> simulation bridge: a ring of three H128W in one mount of a 4" airframe against the same rocket with
//! one motor in the mount.

use bowshock_model::{ClusterLayout, InternalKind, MotorCluster, MotorRef, NoseShape, PartKind, RadialKind, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{balance, sim_input, vehicle, warnings, Phase};
use bowshock_sim::{simulate, Launch};

const BODY: f64 = 0.1016;
/// Outer diameter of the mount tube: a 38 mm motor's 41 mm.
const TUBE: f64 = 0.041;

/// A 4" rocket with one mount holding an H128W, as a lone tube or as `cluster`.
fn rocket(cluster: Option<MotorCluster>) -> (Rocket, bowshock_model::PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: BODY, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.9, diameter: BODY }).unwrap();
    let mount = r
        .attach_internal(tube, 0.55, InternalKind::InnerTube { outer_diameter: TUBE, thickness: 0.0015, length: 0.25, motor_mount: true, overhang: 0.0 })
        .unwrap();
    r.attach_radial(tube, 0.7, 0.0, 3, RadialKind::FinSet { root_chord: 0.18, tip_chord: 0.08, span: 0.1, sweep: 0.09, thickness: 0.003 }).unwrap();
    assert!(r.set_cluster(mount, cluster));
    let cfg = r.active_config_id();
    r.set_motor(cfg, mount, Some(MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_delay(cfg, mount, 6.0).unwrap();
    (r, mount)
}

fn ring3() -> Option<MotorCluster> {
    Some(MotorCluster::new(ClusterLayout::Ring, 3))
}

#[test]
fn a_cluster_flies_n_times_the_thrust_mass_and_nozzle_area_at_the_motors_own_station() {
    let db = MotorDb::bundled();
    let (one, _) = rocket(None);
    let (three, mount) = rocket(ring3());
    let (a, b) = (vehicle(&one, &db, Phase::Full).unwrap(), vehicle(&three, &db, Phase::Full).unwrap());
    let (ma, mb) = (a.stages[0].motor.as_ref().unwrap(), b.stages[0].motor.as_ref().unwrap());
    for t in [0.05, 0.3, 0.8, 1.5] {
        assert!((mb.curve.thrust(t) - 3.0 * ma.curve.thrust(t)).abs() < 1e-9 * ma.curve.thrust(t).max(1.0), "thrust at {t}");
    }
    assert!((mb.curve.total_mass - 3.0 * ma.curve.total_mass).abs() < 1e-12);
    assert!((mb.curve.propellant_mass - 3.0 * ma.curve.propellant_mass).abs() < 1e-12);
    assert!((mb.curve.total_impulse() - 3.0 * ma.curve.total_impulse()).abs() < 1e-9 * ma.curve.total_impulse());
    // the motors lie side by side: the one CG station of the lone motor, the motor's own case
    assert!((mb.cg_station() - ma.cg_station()).abs() < 1e-12);
    assert_eq!((mb.curve.length, mb.curve.diameter), (ma.curve.length, ma.curve.diameter));
    // three nozzles: three exit areas, as one equivalent circle
    assert!(
        (mb.curve.nozzle_exit_area() - 3.0 * ma.curve.nozzle_exit_area()).abs() < 1e-12,
        "{} vs {}",
        mb.curve.nozzle_exit_area(),
        ma.curve.nozzle_exit_area()
    );
    // the offsets of a ring of three touching 41 mm tubes: circumradius d / sqrt(3), so r^2 = d^2 / 3
    assert!((mb.lateral_r2 - TUBE * TUBE / 3.0).abs() < 1e-12 && ma.lateral_r2 == 0.0);
    // the airframe (and so its base) is the same
    assert_eq!(a.body, b.body);
    assert_eq!(three.cluster(mount).unwrap().count, 3);
}

#[test]
fn the_balance_counts_every_motor() {
    let db = MotorDb::bundled();
    let (one, _) = rocket(None);
    let (three, _) = rocket(ring3());
    let (a, b) = (balance(&one, &db, Phase::Full, 0.3, 0.0, true).unwrap(), balance(&three, &db, Phase::Full, 0.3, 0.0, true).unwrap());
    assert!((b.motor_mass - 3.0 * a.motor_mass).abs() < 1e-12);
    // the cluster's tubes are heavier too (two more tubes of cardboard), and the extra mass sits aft: the CG moves back
    assert!(b.mass > a.mass + 2.0 * a.motor_mass && b.cg > a.cg, "{a:?} {b:?}");
    // the airframe alone sets the CP
    assert_eq!(a.cp, b.cp);
    // and the burnout case carries three casings
    let burnt = balance(&three, &db, Phase::Full, 0.3, 0.0, false).unwrap();
    assert!((b.mass - burnt.mass - 3.0 * 0.09408).abs() < 1e-6);
}

#[test]
fn three_motors_fly_higher_and_a_cluster_that_does_not_fit_is_flagged() {
    let db = MotorDb::bundled();
    let apogee = |r: &Rocket| {
        let input = sim_input(r, &db, Phase::Full, Launch::default()).unwrap();
        simulate(&input).summary.apogee
    };
    let (one, _) = rocket(None);
    let (three, mount) = rocket(ring3());
    assert!(apogee(&three) > apogee(&one) * 1.5, "{} vs {}", apogee(&three), apogee(&one));
    let health = |r: &Rocket| warnings(r, &db, &balance(r, &db, Phase::Full, 0.3, 0.0, true).unwrap());
    assert!(!health(&three).iter().any(|w| w.message.contains("Cluster does not fit")));
    // spread so wide the tubes are past the airframe's wall
    let mut wide = three.clone();
    wide.set_cluster(mount, Some(MotorCluster { spacing: 2.0, ..MotorCluster::new(ClusterLayout::Ring, 3) }));
    let w = health(&wide);
    assert!(w.iter().any(|w| w.message.contains("Cluster does not fit")), "{w:?}");
}
