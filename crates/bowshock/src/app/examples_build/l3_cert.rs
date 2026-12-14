use super::*;

/// A 6 in fiberglass rocket on a 75 mm mount: AeroTech M1297W (or M1500G), two altimeters and a GPS tracker, a 48 in drogue at apogee
/// and a 156 in main at 700 ft on 4-40 shear pins with primary and backup charges; fins laminated tip to tip through the wall.
pub(super) fn build_l3_cert() -> Rocket {
    const D: f64 = 0.1524;
    let db = MotorDb::bundled();
    let mut r = Rocket::default();
    describe(
        &mut r,
        "L3 certification",
        "A 6 in fiberglass rocket for a Level 3 certification flight on a 75 mm M motor: redundant altimeters and a GPS tracker in the avionics \
         bay, drogue at apogee and a 156 in main at 700 ft, each separation on 4-40 shear pins with a primary and a backup charge, and fins \
         laminated tip to tip. The M1500G configuration carries ballast in the bay to hold its altitude down.",
        &["level 3", "dual deploy", "fiberglass", "75 mm", "certification", "tracker"],
    );

    // Airframe: a 5:1 ogive, the main bay, the avionics band and the booster with the drogue bay above the motor.
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.76, diameter: D, tip_radius: 0.0 }).unwrap();
    name(&mut r, nose, "Fiberglass nose cone");
    shell(&mut r, nose, MaterialId::FIBERGLASS, 0.0030);
    r.set_dim(nose, Dim::ShoulderLength, 0.15).expect("a shoulder");
    assert!(r.set_finish(nose, bowshock_model::Finish::SmoothPaint));
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.80, diameter: D }).unwrap();
    let band = r.insert(2, PartKind::BodyTube { length: 0.30, diameter: D }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 1.25, diameter: D }).unwrap();
    for (id, label) in [(main_bay, "Main bay"), (band, "Switch band"), (booster, "Booster")] {
        name(&mut r, id, label);
        shell(&mut r, id, MaterialId::FIBERGLASS, 0.0025);
        assert!(r.set_finish(id, bowshock_model::Finish::SmoothPaint));
    }

    // Four 1/4 in fiberglass fins laminated tip to tip, through the wall to the motor mount.
    let fins = r
        .attach_radial(booster, 1.25 - 0.38, 0.0, 4, RadialKind::FinSet { root_chord: 0.38, tip_chord: 0.14, span: 0.15, sweep: 0.20, thickness: 0.0064 })
        .unwrap();
    name(&mut r, fins, "Fiberglass fins");
    assert!(r.set_material(fins, MaterialId::FIBERGLASS));
    assert!(r.set_fin_section(fins, FinSection::Rounded));
    assert!(r.set_fillet_radius(fins, 0.010));
    assert!(r.set_fin_tip_to_tip(fins, Some(bowshock_model::TipToTipLayup::default())));
    assert!(r.set_finish(fins, bowshock_model::Finish::SmoothPaint));
    let button = RadialKind::RailButton { height: 0.013, diameter: 0.022 };
    for (at, label) in [(0.10, "Forward rail button"), (0.95, "Aft rail button")] {
        let b = r.attach_radial(booster, at, 0.0, 1, button.clone()).unwrap();
        name(&mut r, b, label);
    }

    // The 75 mm motor mount with three centering rings and a bulkhead shielding the drogue bay.
    let mount = r.attach_internal(booster, 1.25 - 0.70, mount_tube(0.0790, 0.0020, 0.70)).unwrap();
    name(&mut r, mount, "75 mm motor mount");
    assert!(r.set_material(mount, MaterialId::FIBERGLASS));
    for (at, label) in [(1.25 - 0.70, "Forward centering ring"), (1.25 - 0.38 - 0.0127 - 0.004, "Middle centering ring"), (1.25 - 0.0127, "Aft centering ring")]
    {
        let ring = r.attach_internal(booster, at, InternalKind::Bulkhead(Bulkhead::new(0.0127))).unwrap();
        name(&mut r, ring, label);
        assert!(r.set_material(ring, MaterialId::AIRCRAFT_PLYWOOD));
    }
    let shield = Bulkhead::new(0.0127).with_hole(bowshock_model::Hole::Solid).with_hardware(bowshock_model::Hardware::Eyebolt, bowshock_model::Face::Fore);
    let bulkhead = r.attach_internal(booster, 0.55 - 0.0127, InternalKind::Bulkhead(shield)).unwrap();
    name(&mut r, bulkhead, "Drogue bay bulkhead");
    assert!(r.set_material(bulkhead, MaterialId::AIRCRAFT_PLYWOOD));
    assert!(r.set_fin_tab_to_motor_mount(fins));

    // Avionics: two altimeters, two batteries and a GPS transmitter in the bay.
    av_bay(
        &mut r,
        band,
        0.30,
        0.17,
        0.1465,
        &[
            ("Primary altimeter", 0.040, 0.050, MassRole::Altimeter),
            ("Backup altimeter", 0.040, 0.050, MassRole::Altimeter),
            ("Battery A", 0.090, 0.050, MassRole::Battery),
            ("Battery B", 0.090, 0.050, MassRole::Battery),
            ("GPS transmitter", 0.080, 0.060, MassRole::Tracker),
        ],
        Some(0.070),
    );
    let nose_weight = r.attach_internal(nose, 0.30, mass(0.900, 0.050, None, MassRole::Ballast)).unwrap();
    name(&mut r, nose_weight, "Nose weight");

    // Recovery.
    let main = r.attach_internal(main_bay, 0.04, chute(156.0 * INCH, MaterialId::KEVLAR_LINE, 0.48, DeployEvent::Altitude(700.0 * FEET))).unwrap();
    name(&mut r, main, "156 in main");
    r.set_note(main, "Nomex blanket and a deployment bag; ground-test the charge with everything packed.");
    let drogue = r.attach_internal(booster, 0.03, chute(48.0 * INCH, MaterialId::KEVLAR_LINE, 0.25, DeployEvent::Apogee)).unwrap();
    name(&mut r, drogue, "48 in drogue");
    r.set_note(drogue, "Nomex blanket.");
    for (tube, at, label) in [(main_bay, 0.60, "Main shock cord"), (booster, 0.30, "Drogue shock cord")] {
        let cord = r.attach_internal(tube, at, InternalKind::ShockCord { length: 9.0, packed_length: 0.18 }).unwrap();
        assert!(r.set_material(cord, MaterialId::TUBULAR_NYLON_11MM));
        name(&mut r, cord, label);
    }
    charge(&mut r, main_bay, 0.74, ChargeRole::Primary, 4, PinKind::Nylon440, "Main charge");
    charge(&mut r, main_bay, 0.77, ChargeRole::Backup, 4, PinKind::Nylon440, "Main backup charge");
    charge(&mut r, booster, 0.01, ChargeRole::Primary, 4, PinKind::Nylon440, "Drogue charge");
    charge(&mut r, booster, 0.04, ChargeRole::Backup, 4, PinKind::Nylon440, "Drogue backup charge");
    log_ground_tests(&mut r, "2026-11-21");

    // Both motors are plugged (an M has no ejection charge); the second configuration adds ballast ahead of the CG.
    let m1297 = r.active_config_id();
    r.rename_configuration(m1297, "M1297W");
    load(&mut r, &db, m1297, mount, "M1297W", "AeroTech", None);
    let m1500 = r.add_configuration("M1500G");
    load(&mut r, &db, m1500, mount, "M1500G", "AeroTech", None);
    r.set_ballast(m1500, Some(bowshock_model::Ballast { mass: 0.5, station: 1.70 })).unwrap();

    let flights = vec![
        flight(1, "Nominal", FlightMotor::Active, |c| at_site(c, "Black Rock Desert (AeroPac, NV)")),
        flight(2, "Windy", FlightMotor::Active, |c| {
            at_site(c, "Black Rock Desert (AeroPac, NV)");
            c.wind_speed = 8.0;
            c.turbulence = Turbulence::Medium;
        }),
        flight(3, "M1500G", FlightMotor::Config(m1500), |c| at_site(c, "Black Rock Desert (AeroPac, NV)")),
        flight(4, "Wind aloft", FlightMotor::Active, |c| {
            at_site(c, "Black Rock Desert (AeroPac, NV)");
            c.wind_levels = vec![
                WindLevel { altitude: 500.0, speed: 6.0, from: 250.0_f64.to_radians() },
                WindLevel { altitude: 1500.0, speed: 11.0, from: 260.0_f64.to_radians() },
                WindLevel { altitude: 3000.0, speed: 18.0, from: 270.0_f64.to_radians() },
            ];
        }),
    ];
    store_flights(&mut r, flights, 10.0 * FEET, 1000.0);
    r
}

#[test]
fn l3_cert_example_is_current() {
    is_current("l3_cert", &build_l3_cert());
}

#[test]
fn l3_cert_flies_stable_and_opens_both_chutes() {
    let r = build_l3_cert();
    let f = fly(&r);
    assert!((1000.0..4000.0).contains(&f.apogee), "apogee {}", f.apogee);
    assert!(f.landed && f.deployed == ["48 in drogue", "156 in main"], "{:?}", f.deployed);
    assert!(f.landing < 7.0, "landing {}", f.landing);
    every_configuration_flies(&r, 1.0, 3.0, 7.0);
    let m1500 = fly(&with_config(&r, "M1500G"));
    assert!(m1500.apogee < f.apogee, "the ballast and the lower-impulse motor fly lower: {} m vs {} m", m1500.apogee, f.apogee);
}

// -- 5. A sounding rocket --------------------------------------------------------------------------------------------------------
