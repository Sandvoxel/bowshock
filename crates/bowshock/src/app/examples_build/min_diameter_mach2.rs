use super::*;

/// A 60 mm carbon airframe around a 54 mm motor tube: four thin swept hexagonal aluminium fins, a long Von Karman nose with the tracker,
/// a cord-tied booster that separates at apogee (a charge alone opens the joint) and a main at 800 ft. Plugged Cesaroni K or hotter AMW K.
pub(super) fn build_min_diameter_mach2() -> Rocket {
    const D: f64 = 0.0600;
    let db = MotorDb::bundled();
    let mut r = Rocket::default();
    describe(
        &mut r,
        "Minimum-diameter Mach 2",
        "A 54 mm minimum-diameter rocket built for speed: carbon airframe, aluminium fins, a Von Karman nose with a hot tip, thin swept fins with a \
         hexagonal section. Drogueless dual deploy: a charge splits the booster off at apogee and the tethered pair tumbles until the main \
         opens at 800 ft. Fly it to see the supersonic drag, the flutter margin and the heating checks.",
        &["supersonic", "minimum diameter", "carbon fiber", "54 mm", "drogueless", "mach 2"],
    );

    // Airframe.
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::VonKarman, length: 0.40, diameter: D, tip_radius: 0.002 }).unwrap();
    name(&mut r, nose, "Von Karman nose");
    shell(&mut r, nose, MaterialId::FIBERGLASS, 0.0020);
    r.set_dim(nose, Dim::ShoulderLength, 0.07).expect("a shoulder");
    assert!(r.set_finish(nose, bowshock_model::Finish::Polished));
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.30, diameter: D }).unwrap();
    let band = r.insert(2, PartKind::BodyTube { length: 0.16, diameter: D }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.74, diameter: D }).unwrap();
    for (id, label) in [(main_bay, "Main bay"), (band, "Switch band"), (booster, "Booster")] {
        name(&mut r, id, label);
        shell(&mut r, id, MaterialId::CARBON_FIBER, 0.0010);
        assert!(r.set_finish(id, bowshock_model::Finish::Polished));
    }

    // Four aluminium fins, 3.2 mm thick with a hexagonal section, through the wall to the motor tube (thin carbon ones flutter at Mach 2).
    let fins = r
        .attach_radial(booster, 0.74 - 0.18, 0.0, 4, RadialKind::FinSet { root_chord: 0.18, tip_chord: 0.07, span: 0.048, sweep: 0.11, thickness: 0.0032 })
        .unwrap();
    name(&mut r, fins, "Aluminum fins");
    assert!(r.set_material(fins, MaterialId::ALUMINUM));
    assert!(r.set_fin_section(fins, FinSection::Hexagonal(0.25)));
    assert!(r.set_fillet_radius(fins, 0.003));
    assert!(r.set_fillet_shape(fins, FilletShape::Straight));
    assert!(r.set_finish(fins, bowshock_model::Finish::Polished));
    let button = RadialKind::RailButton { height: 0.008, diameter: 0.012 };
    for (at, label) in [(0.03, "Forward rail button"), (0.60, "Aft rail button")] {
        let b = r.attach_radial(booster, at, 0.0, 1, button.clone()).unwrap();
        name(&mut r, b, label);
    }

    // The 54 mm motor tube inside the airframe, centred by two thin rings.
    let mount = r.attach_internal(booster, 0.74 - 0.60, mount_tube(0.0572, 0.0016, 0.60)).unwrap();
    name(&mut r, mount, "54 mm motor tube");
    assert!(r.set_material(mount, MaterialId::CARBON_FIBER));
    for (at, label) in [(0.74 - 0.60, "Forward centering ring"), (0.74 - 0.006, "Aft centering ring")] {
        let ring = r.attach_internal(booster, at, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        name(&mut r, ring, label);
        assert!(r.set_material(ring, MaterialId::AIRCRAFT_PLYWOOD));
    }
    assert!(r.set_fin_tab_to_motor_mount(fins));
    let shield = Bulkhead::new(0.006).with_hole(bowshock_model::Hole::Solid).with_hardware(bowshock_model::Hardware::Eyebolt, bowshock_model::Face::Fore);
    let bulkhead = r.attach_internal(booster, 0.10, InternalKind::Bulkhead(shield)).unwrap();
    name(&mut r, bulkhead, "Cord bulkhead");
    assert!(r.set_material(bulkhead, MaterialId::AIRCRAFT_PLYWOOD));

    // The tracker sits in the nose, the flight computers in a short avionics bay.
    let tracker = r.attach_internal(nose, 0.020, mass(0.060, 0.070, Some(0.032), MassRole::Tracker)).unwrap();
    name(&mut r, tracker, "GPS tracker");
    av_bay(
        &mut r,
        band,
        0.16,
        0.10,
        0.052,
        &[
            ("Primary altimeter", 0.020, 0.045, MassRole::Altimeter),
            ("Backup altimeter", 0.020, 0.045, MassRole::Altimeter),
            ("Battery", 0.028, 0.050, MassRole::Battery),
        ],
        Some(0.030),
    );

    // Recovery: a 60 in main at 800 ft; no drogue, the booster is cut away at apogee by a charge on the joint behind the bay and
    // hangs from its cord.
    let main = r.attach_internal(main_bay, 0.02, chute(60.0 * INCH, MaterialId::KEVLAR_LINE, 0.28, DeployEvent::Altitude(800.0 * FEET))).unwrap();
    name(&mut r, main, "60 in main");
    r.set_note(main, "Nomex-wrapped; keep the Kevlar lines clear of the charge.");
    for (tube, at, label) in [(main_bay, 0.22, "Main cord"), (booster, 0.03, "Booster cord")] {
        let cord = r.attach_internal(tube, at, InternalKind::ShockCord { length: 3.0, packed_length: 0.04 }).unwrap();
        assert!(r.set_material(cord, MaterialId::KEVLAR_LINE));
        name(&mut r, cord, label);
    }
    assert!(r.set_joint_separation(booster, Some(DeployEvent::Apogee)));
    charge(&mut r, main_bay, 0.26, ChargeRole::Primary, 2, PinKind::Nylon256, "Main charge");
    charge(&mut r, booster, 0.08, ChargeRole::Primary, 2, PinKind::Nylon256, "Apogee charge");
    log_ground_tests(&mut r, "2026-11-28");

    // The motors: both plugged, as the recovery is electronic.
    let k1440 = r.active_config_id();
    r.rename_configuration(k1440, "K1440");
    load(&mut r, &db, k1440, mount, "2372K1440-17A", "Cesaroni", None);
    let k1250 = r.add_configuration("K1250");
    load(&mut r, &db, k1250, mount, "1951K1250-P", "AMW", None);

    let flights = vec![
        flight(1, "Nominal", FlightMotor::Active, |_| {}),
        flight(2, "Windy", FlightMotor::Active, |c| {
            c.wind_speed = 6.0;
            c.turbulence = Turbulence::Medium;
        }),
        flight(3, "K1250", FlightMotor::Config(k1250), |_| {}),
        flight(4, "Mojave", FlightMotor::Active, |c| at_site(c, "FAR (Mojave, CA)")),
    ];
    store_flights(&mut r, flights, 6.0 * FEET, 800.0);
    r
}

#[test]
fn min_diameter_mach2_example_is_current() {
    is_current("min_diameter_mach2", &build_min_diameter_mach2());
}

#[test]
fn min_diameter_mach2_goes_supersonic_and_comes_down_on_the_main() {
    let r = build_min_diameter_mach2();
    let f = fly(&r);
    assert!(f.mach > 1.8, "mach {}", f.mach);
    assert!((3000.0..10_000.0).contains(&f.apogee), "apogee {}", f.apogee);
    // The booster is cut away at apogee, then the main opens.
    assert!(f.landed && f.deployed == ["Separation", "60 in main"], "{:?}", f.deployed);
    assert!(f.landing < 7.0, "landing {}", f.landing);
    every_configuration_flies(&r, 1.0, 5.0, 7.0);
}

// -- 4. An L3 certification rocket -----------------------------------------------------------------------------------------------
