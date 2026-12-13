use super::*;

/// A slender 4 in sounding rocket: Von Karman nose over a payload section, dual deploy, clipped-delta aluminium fins with a fraction of a degree
/// of cant to keep it spinning, and a boattail to the 75 mm motor. A science payload and a tracker ride in the nose.
pub(super) fn build_sounding_rocket() -> Rocket {
    const D: f64 = 0.1016;
    let db = MotorDb::bundled();
    let mut r = Rocket::default();
    describe(
        &mut r,
        "Sounding rocket",
        "A slender 4 in sounding rocket, fineness 27: Von Karman nose with a science payload and tracker, dual deploy with a bay of \
         redundant altimeters, clipped-delta aluminium fins on a canted fin can and a boattail that narrows to the 75 mm motor. Flights \
         through a wind profile and at a high desert site are stored with it.",
        &["sounding rocket", "slender", "boattail", "clipped delta", "dual deploy", "aluminum fins", "75 mm"],
    );

    // Airframe: nose, payload section, main bay, avionics band, booster (drogue bay and fin can) and boattail.
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::VonKarman, length: 0.60, diameter: D, tip_radius: 0.0 }).unwrap();
    name(&mut r, nose, "Von Karman nose");
    shell(&mut r, nose, MaterialId::FIBERGLASS, 0.0025);
    r.set_dim(nose, Dim::ShoulderLength, 0.12).expect("a shoulder");
    assert!(r.set_finish(nose, bowshock_model::Finish::SmoothPaint));
    let payload = r.insert(1, PartKind::BodyTube { length: 0.35, diameter: D }).unwrap();
    let main_bay = r.insert(2, PartKind::BodyTube { length: 0.45, diameter: D }).unwrap();
    let band = r.insert(3, PartKind::BodyTube { length: 0.24, diameter: D }).unwrap();
    let booster = r.insert(4, PartKind::BodyTube { length: 0.95, diameter: D }).unwrap();
    let tail = r.insert(5, PartKind::Transition { length: 0.15, fore_diameter: D, aft_diameter: 0.086 }).unwrap();
    for (id, label) in [(payload, "Payload section"), (main_bay, "Main bay"), (band, "Switch band"), (booster, "Fin can")] {
        name(&mut r, id, label);
        shell(&mut r, id, MaterialId::FIBERGLASS, 0.0018);
        assert!(r.set_finish(id, bowshock_model::Finish::SmoothPaint));
    }
    name(&mut r, tail, "Boattail");
    shell(&mut r, tail, MaterialId::FIBERGLASS, 0.0018);
    assert!(r.set_open_aft(tail, true));
    assert!(r.set_finish(tail, bowshock_model::Finish::SmoothPaint));

    // Clipped-delta aluminium fins with a double-wedge section, a quarter of a degree of cant.
    let clipped = RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.13, 0.085), (0.24, 0.085), (0.30, 0.0)], thickness: 0.0048 };
    let fins = r.attach_radial(booster, 0.95 - 0.30, 0.0, 4, clipped).unwrap();
    name(&mut r, fins, "Clipped-delta fins");
    assert!(r.set_material(fins, MaterialId::ALUMINUM));
    assert!(r.set_fin_section(fins, FinSection::DoubleWedge));
    assert!(r.set_fillet_radius(fins, 0.004));
    assert!(r.set_cant(fins, 0.25_f64.to_radians()));
    assert!(r.set_finish(fins, bowshock_model::Finish::SmoothPaint));
    let button = RadialKind::RailButton { height: 0.011, diameter: 0.016 };
    for (at, label) in [(0.10, "Forward rail button"), (0.70, "Aft rail button")] {
        let b = r.attach_radial(booster, at, 0.0, 1, button.clone()).unwrap();
        name(&mut r, b, label);
    }

    // The motor mount reaches 100 mm into the boattail so the motor's nozzle sits inside it.
    let mount = r.attach_internal(booster, 0.95 - 0.58 + 0.10, mount_tube(0.0790, 0.0020, 0.58)).unwrap();
    name(&mut r, mount, "75 mm motor mount");
    assert!(r.set_material(mount, MaterialId::FIBERGLASS));
    for (at, label) in [(0.95 - 0.58 + 0.10, "Forward centering ring"), (0.95 - 0.0127, "Aft centering ring")] {
        let ring = r.attach_internal(booster, at, InternalKind::Bulkhead(Bulkhead::new(0.0127))).unwrap();
        name(&mut r, ring, label);
        assert!(r.set_material(ring, MaterialId::AIRCRAFT_PLYWOOD));
    }
    let shield = Bulkhead::new(0.0127).with_hole(bowshock_model::Hole::Solid).with_hardware(bowshock_model::Hardware::UBolt, bowshock_model::Face::Fore);
    let bulkhead = r.attach_internal(booster, 0.37 - 0.0127, InternalKind::Bulkhead(shield)).unwrap();
    name(&mut r, bulkhead, "Drogue bay bulkhead");
    assert!(r.set_material(bulkhead, MaterialId::AIRCRAFT_PLYWOOD));
    assert!(r.set_fin_tab_to_motor_mount(fins));

    // Payload: a science package and a tracker in the nose, a camera and sensor board in the payload section.
    let tracker = r.attach_internal(nose, 0.020, mass(0.090, 0.080, Some(0.045), MassRole::Tracker)).unwrap();
    name(&mut r, tracker, "GPS tracker");
    let science = r.attach_internal(nose, 0.150, mass(0.650, 0.150, Some(0.070), MassRole::Payload)).unwrap();
    name(&mut r, science, "Science package");
    let camera = r.attach_internal(payload, 0.040, mass(0.350, 0.110, Some(0.060), MassRole::Payload)).unwrap();
    name(&mut r, camera, "Camera");
    let sensors = r.attach_internal(payload, 0.190, mass(0.120, 0.080, Some(0.060), MassRole::Generic)).unwrap();
    name(&mut r, sensors, "Sensor board");
    av_bay(
        &mut r,
        band,
        0.24,
        0.12,
        0.0945,
        &[
            ("Primary altimeter", 0.030, 0.050, MassRole::Altimeter),
            ("Backup altimeter", 0.030, 0.050, MassRole::Altimeter),
            ("Battery A", 0.046, 0.048, MassRole::Battery),
            ("Battery B", 0.046, 0.048, MassRole::Battery),
        ],
        Some(0.045),
    );

    // Recovery: 36 in drogue at apogee, 120 in main at 800 ft.
    let main = r.attach_internal(main_bay, 0.03, chute(120.0 * INCH, MaterialId::BRAIDED_NYLON_3MM, 0.40, DeployEvent::Altitude(800.0 * FEET))).unwrap();
    name(&mut r, main, "120 in main");
    let drogue = r.attach_internal(booster, 0.03, chute(36.0 * INCH, MaterialId::BRAIDED_NYLON_3MM, 0.18, DeployEvent::Apogee)).unwrap();
    name(&mut r, drogue, "36 in drogue");
    for (tube, at, label) in [(main_bay, 0.30, "Main shock cord"), (booster, 0.22, "Drogue shock cord")] {
        let cord = r.attach_internal(tube, at, InternalKind::ShockCord { length: 6.0, packed_length: 0.12 }).unwrap();
        assert!(r.set_material(cord, MaterialId::TUBULAR_NYLON_11MM));
        name(&mut r, cord, label);
    }
    charge(&mut r, main_bay, 0.41, ChargeRole::Primary, 3, PinKind::Nylon256, "Main charge");
    charge(&mut r, main_bay, 0.43, ChargeRole::Backup, 3, PinKind::Nylon256, "Main backup charge");
    charge(&mut r, booster, 0.01, ChargeRole::Primary, 3, PinKind::Nylon256, "Drogue charge");
    charge(&mut r, booster, 0.03, ChargeRole::Backup, 3, PinKind::Nylon256, "Drogue backup charge");
    log_ground_tests(&mut r, "2026-12-02");

    let l1150 = r.active_config_id();
    r.rename_configuration(l1150, "L1150R");
    load(&mut r, &db, l1150, mount, "L1150R", "AeroTech", None);
    let l1520 = r.add_configuration("L1520T");
    load(&mut r, &db, l1520, mount, "L1520T", "AeroTech", None);

    let spaceport = "Spaceport America VLA (NM)";
    let flights = vec![
        flight(1, "Nominal", FlightMotor::Active, |c| at_site(c, spaceport)),
        flight(2, "Winds aloft", FlightMotor::Active, |c| {
            at_site(c, spaceport);
            c.wind_levels = vec![
                WindLevel { altitude: 500.0, speed: 5.0, from: 240.0_f64.to_radians() },
                WindLevel { altitude: 2000.0, speed: 12.0, from: 255.0_f64.to_radians() },
                WindLevel { altitude: 4000.0, speed: 20.0, from: 270.0_f64.to_radians() },
            ];
            c.turbulence = Turbulence::Medium;
        }),
        flight(3, "L1520T", FlightMotor::Config(l1520), |c| at_site(c, spaceport)),
        flight(4, "Sea level", FlightMotor::Active, |c| c.site_altitude = 10.0),
    ];
    store_flights(&mut r, flights, 12.0 * FEET, 2000.0);
    r
}

#[test]
fn sounding_rocket_example_is_current() {
    is_current("sounding_rocket", &build_sounding_rocket());
}

#[test]
fn sounding_rocket_flies_stable_and_opens_both_chutes() {
    let r = build_sounding_rocket();
    let f = fly(&r);
    assert!((1500.0..6000.0).contains(&f.apogee), "apogee {}", f.apogee);
    assert!(f.landed && f.deployed == ["36 in drogue", "120 in main"], "{:?}", f.deployed);
    assert!(f.landing < 7.0, "landing {}", f.landing);
    let fineness = r.length() / r.reference_diameter().unwrap();
    assert!(fineness > 15.0, "fineness {fineness}");
    every_configuration_flies(&r, 1.0, 3.0, 7.0);
}

// -- 6. Three motors in a ring ---------------------------------------------------------------------------------------------------
