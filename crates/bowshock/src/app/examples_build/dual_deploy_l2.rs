use super::*;

/// A 4 in fiberglass rocket on a 54 mm mount: AeroTech J415W, or a Cesaroni K. Drogue at apogee and an 84 in main at 500 ft, each by a
/// primary and a backup charge on shear pins; the motor's charge, set a few seconds late, is the third backup.
pub(super) fn build_dual_deploy_l2() -> Rocket {
    const D: f64 = 0.1016;
    let db = MotorDb::bundled();
    let mut r = Rocket::default();
    describe(
        &mut r,
        "Dual-deploy L2",
        "A 4 in fiberglass rocket for a Level 2 certification flight. Drogue at apogee and main at 500 ft from redundant altimeters in an \
         avionics bay; every separation has a sized black-powder charge on shear pins, a backup charge and a ground-test log. The motor's own \
         charge is a late third backup. Two configurations: a J415W and a Cesaroni K.",
        &["level 2", "dual deploy", "fiberglass", "avionics bay", "shear pins", "54 mm"],
    );

    // Airframe: nose, main bay, the switch band of the avionics bay, and the booster.
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.40, diameter: D, tip_radius: 0.0 }).unwrap();
    name(&mut r, nose, "Fiberglass nose cone");
    shell(&mut r, nose, MaterialId::FIBERGLASS, 0.0020);
    r.set_dim(nose, Dim::ShoulderLength, 0.10).expect("a shoulder");
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.55, diameter: D }).unwrap();
    let band = r.insert(2, PartKind::BodyTube { length: 0.22, diameter: D }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.80, diameter: D }).unwrap();
    for (id, label) in [(main_bay, "Main bay"), (band, "Switch band"), (booster, "Booster")] {
        name(&mut r, id, label);
        shell(&mut r, id, MaterialId::FIBERGLASS, 0.0018);
        assert!(r.set_finish(id, bowshock_model::Finish::SmoothPaint));
    }
    assert!(r.set_finish(nose, bowshock_model::Finish::SmoothPaint));

    // Four fiberglass fins through the wall to the motor mount, filleted, with an airfoil section; two rail buttons.
    let fins = r
        .attach_radial(booster, 0.80 - 0.22, 0.0, 4, RadialKind::FinSet { root_chord: 0.22, tip_chord: 0.08, span: 0.085, sweep: 0.12, thickness: 0.0048 })
        .unwrap();
    name(&mut r, fins, "Fiberglass fins");
    assert!(r.set_material(fins, MaterialId::FIBERGLASS));
    assert!(r.set_fin_section(fins, FinSection::Airfoil));
    assert!(r.set_fillet_radius(fins, 0.006));
    assert!(r.set_fillet_shape(fins, FilletShape::Curved));
    assert!(r.set_finish(fins, bowshock_model::Finish::SmoothPaint));
    let button = RadialKind::RailButton { height: 0.011, diameter: 0.016 };
    for (at, label) in [(0.04, "Forward rail button"), (0.60, "Aft rail button")] {
        let b = r.attach_radial(booster, at, 0.0, 1, button.clone()).unwrap();
        name(&mut r, b, label);
    }

    // Motor mount: a 54 mm phenolic tube with a centering ring at each end and a bulkhead closing the drogue bay.
    let mount = r.attach_internal(booster, 0.80 - 0.43, mount_tube(0.0580, 0.0020, 0.43)).unwrap();
    name(&mut r, mount, "54 mm motor mount");
    assert!(r.set_material(mount, MaterialId::KRAFT_PHENOLIC));
    for (at, label) in [(0.80 - 0.43, "Forward centering ring"), (0.80 - 0.012, "Aft centering ring")] {
        let ring = r.attach_internal(booster, at, InternalKind::Bulkhead(Bulkhead::new(0.012))).unwrap();
        name(&mut r, ring, label);
        assert!(r.set_material(ring, MaterialId::AIRCRAFT_PLYWOOD));
    }
    let shield = Bulkhead::new(0.012).with_hole(bowshock_model::Hole::Solid).with_hardware(bowshock_model::Hardware::UBolt, bowshock_model::Face::Fore);
    let bulkhead = r.attach_internal(booster, 0.37 - 0.012, InternalKind::Bulkhead(shield)).unwrap();
    name(&mut r, bulkhead, "Drogue bay bulkhead");
    assert!(r.set_material(bulkhead, MaterialId::AIRCRAFT_PLYWOOD));
    assert!(r.set_fin_tab_to_motor_mount(fins));

    // The avionics bay: two altimeters, two batteries and the arming switches in a fiberglass coupler.
    av_bay(
        &mut r,
        band,
        0.22,
        0.11,
        0.0945,
        &[
            ("Primary altimeter", 0.030, 0.050, MassRole::Altimeter),
            ("Backup altimeter", 0.030, 0.050, MassRole::Altimeter),
            ("Battery A", 0.046, 0.048, MassRole::Battery),
            ("Battery B", 0.046, 0.048, MassRole::Battery),
        ],
        Some(0.045),
    );
    let tracker = r.attach_internal(nose, 0.012, mass(0.085, 0.080, Some(0.040), MassRole::Tracker)).unwrap();
    name(&mut r, tracker, "GPS tracker");

    // Recovery: an 84 in main in the main bay, a 24 in drogue ahead of the booster's bulkhead, each on 11 mm tubular nylon.
    let main = r.attach_internal(main_bay, 0.04, chute(84.0 * INCH, MaterialId::BRAIDED_NYLON_3MM, 0.34, DeployEvent::Altitude(500.0 * FEET))).unwrap();
    name(&mut r, main, "84 in main");
    r.set_note(main, "Packed in a Nomex blanket; ground-test the charge with the chute folded as it flies.");
    let drogue = r.attach_internal(booster, 0.04, chute(24.0 * INCH, MaterialId::BRAIDED_NYLON_3MM, 0.16, DeployEvent::Apogee)).unwrap();
    name(&mut r, drogue, "24 in drogue");
    r.set_note(drogue, "Packed in a Nomex blanket.");
    for (tube, at, label) in [(main_bay, 0.40, "Main shock cord"), (booster, 0.22, "Drogue shock cord")] {
        let cord = r.attach_internal(tube, at, InternalKind::ShockCord { length: 5.0, packed_length: 0.10 }).unwrap();
        assert!(r.set_material(cord, MaterialId::TUBULAR_NYLON_11MM));
        name(&mut r, cord, label);
    }

    // Black-powder charges on shear pins: a primary and a backup at each joint, the backup on the second altimeter.
    charge(&mut r, main_bay, 0.51, ChargeRole::Primary, 3, PinKind::Nylon256, "Main charge");
    charge(&mut r, main_bay, 0.53, ChargeRole::Backup, 3, PinKind::Nylon256, "Main backup charge");
    charge(&mut r, booster, 0.01, ChargeRole::Primary, 3, PinKind::Nylon256, "Drogue charge");
    charge(&mut r, booster, 0.03, ChargeRole::Backup, 3, PinKind::Nylon256, "Drogue backup charge");
    log_ground_tests(&mut r, "2026-11-14");

    // J415W drilled to 14 s and the K454 to 15 s, each near its optimum, so the motor's charge backs the drogue up at apogee; the K
    // config opens its main 200 ft higher.
    let j415 = r.active_config_id();
    r.rename_configuration(j415, "J415W");
    load(&mut r, &db, j415, mount, "J415W", "AeroTech", Some(14.0));
    let k = r.add_configuration("K454");
    load(&mut r, &db, k, mount, "1364K454-19A", "Cesaroni", Some(15.0));
    r.set_deployment(k, main, Deployment { event: DeployEvent::Altitude(700.0 * FEET), delay: 0.0 }).unwrap();

    let flights = vec![
        flight(1, "Nominal", FlightMotor::Active, |_| {}),
        flight(2, "Windy", FlightMotor::Active, |c| {
            c.wind_speed = 7.0;
            c.turbulence = Turbulence::Medium;
        }),
        flight(3, "K454, hot day", FlightMotor::Config(k), |c| c.temperature = 273.15 + 35.0),
        flight(4, "Argonia", FlightMotor::Active, |c| at_site(c, "KLOUDBusters, Argonia (KS)")),
    ];
    store_flights(&mut r, flights, 6.0 * FEET, 400.0);
    r
}

#[test]
fn dual_deploy_l2_example_is_current() {
    is_current("dual_deploy_l2", &build_dual_deploy_l2());
}

#[test]
fn dual_deploy_l2_flies_stable_and_opens_both_chutes() {
    let r = build_dual_deploy_l2();
    let f = fly(&r);
    assert!((500.0..2000.0).contains(&f.apogee), "apogee {}", f.apogee);
    assert!(f.landed && f.deployed == ["24 in drogue", "84 in main"], "{:?}", f.deployed);
    assert!(f.landing < 7.0, "landing {}", f.landing);
    assert!(f.optimum_delay - 1.0 <= 14.0, "the motor's 14 s charge fires at or after apogee (optimum {})", f.optimum_delay);
    every_configuration_flies(&r, 1.0, 3.0, 7.0);
}

// -- 3. A minimum-diameter rocket past Mach 2 ------------------------------------------------------------------------------------
