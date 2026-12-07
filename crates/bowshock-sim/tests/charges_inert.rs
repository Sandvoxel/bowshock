//! Ejection charges are a planning tool: a rocket with charge parts deploys, descends and lands exactly as the same rocket
//! without them (only their few grams of mass differ).

use bowshock_model::{
    ChargeRole, ChargeSetup, DeployEvent, Deployment, InternalKind, JointChoice, MassRole, MaterialId, NoseShape, PartId, PartKind, RadialKind, Rocket,
};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{sim_input, Phase};
use bowshock_sim::{simulate, EventKind, FlightResult, Launch};

/// A parachute of diameter `d` that deploys on `event`.
fn chute(d: f64, event: DeployEvent) -> InternalKind {
    InternalKind::Parachute {
        diameter: d,
        cd: 0.8,
        line_count: 6,
        line_length: d,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.15,
        packed_diameter: None,
        deploy: Deployment { event, delay: 0.0 },
    }
}

/// Nose | main bay (main chute on its own joint, cord) | av bay | booster (drogue, cord, fins, motor): dual deploy. Returns the
/// rocket and the main bay and av bay.
fn dual_deploy() -> (Rocket, PartId, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
    let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
    r.attach_radial(booster, 0.53, 0.0, 3, RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 }).unwrap();
    let mount = r
        .attach_internal(booster, 0.30, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let main = r.attach_internal(main_bay, 0.04, chute(0.9144, DeployEvent::Altitude(152.4))).unwrap();
    r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
    r.attach_internal(main_bay, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    r.attach_internal(av_bay, 0.10, InternalKind::MassComponent { mass: 0.06, length: 0.07, diameter: Some(0.03), role: MassRole::Altimeter }).unwrap();
    assert!(r.set_device_joint(main, JointChoice::Joint(av_bay)));
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
    r.set_motor_delay(id, mount, 8.0).unwrap();
    (r, main_bay, av_bay)
}

/// Flies `r` with the default launch.
fn fly(r: &Rocket) -> FlightResult {
    simulate(&sim_input(r, &MotorDb::bundled(), Phase::Full, Launch::default()).unwrap())
}

/// Whether `a` and `b` differ by less than `tolerance` (relative).
fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance * a.abs().max(b.abs()).max(1e-9)
}

#[test]
fn charge_parts_change_neither_the_plan_nor_the_flights_deployments() {
    let (plain, main_bay, av_bay) = dual_deploy();
    let mut charged = plain.clone();
    let mut put = |parent: PartId, at: f64, role: ChargeRole, pins: u8| {
        let id = charged.attach_internal(parent, at, InternalKind::EjectionCharge { setup: ChargeSetup::default() }).unwrap();
        assert!(charged.set_charge_setup(id, ChargeSetup { role, pins, charge: Some(0.0008), ..ChargeSetup::default() }));
    };
    put(av_bay, 0.02, ChargeRole::Primary, 3);
    put(av_bay, 0.04, ChargeRole::Backup, 4);
    put(main_bay, 0.30, ChargeRole::Primary, 2);
    assert_eq!(charged.charge_parts().len(), 3);

    // The plan: the same devices, joints and sections (their contents and masses aside), the same issues.
    let (a, b) = (plain.recovery_plan(), charged.recovery_plan());
    assert_eq!(a.devices, b.devices);
    assert_eq!(a.joints, b.joints);
    assert_eq!(a.sections.len(), b.sections.len());
    for (x, y) in a.sections.iter().zip(&b.sections) {
        assert_eq!((&x.parts, x.stage, x.anchor), (&y.parts, y.stage, y.anchor));
    }
    assert_eq!(plain.recovery_issues(), charged.recovery_issues());

    // The flight: the same events in the same order, the same descent, to within the charges' own mass.
    let (f, g) = (fly(&plain), fly(&charged));
    let kinds = |r: &FlightResult| r.trajectory.events.iter().map(|e| e.kind.clone()).collect::<Vec<EventKind>>();
    assert_eq!(kinds(&f), kinds(&g));
    assert!(kinds(&f).iter().any(|k| matches!(k, EventKind::Deploy(_))), "the flight deploys");
    assert_eq!(f.branches.len(), g.branches.len());
    assert!(close(f.summary.apogee, g.summary.apogee, 0.005), "{} against {}", f.summary.apogee, g.summary.apogee);
    assert!(close(f.summary.flight_time, g.summary.flight_time, 0.015), "{} against {}", f.summary.flight_time, g.summary.flight_time);
    assert!(close(f.summary.landing.0, g.summary.landing.0, 0.005) && close(f.summary.landing.1, g.summary.landing.1, 0.005));
    assert_eq!(f.summary.descent_rates.len(), g.summary.descent_rates.len());
}
