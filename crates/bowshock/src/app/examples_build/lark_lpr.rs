use super::*;

/// A small model on a BT-50 tube: plastic ogive, three balsa fins, a launch lug and an 18 mm mount; the motor's ejection charge opens
/// a 12 in parachute. Three configurations (C6-5, B6-4, A8-3) show how a delay is picked per motor.
pub(super) fn build_lark_lpr() -> Rocket {
    let db = MotorDb::bundled();
    let mut r = Rocket::default();
    describe(
        &mut r,
        "Lark LPR",
        "A first model rocket: BT-50 body, plastic nose, balsa fins and a launch lug, on Estes 18 mm motors. Three configurations (C6-5, \
         B6-4, A8-3) and a flight for each show how the ejection delay follows the motor.",
        &["low power", "estes", "beginner", "launch lug", "balsa"],
    );

    const L: f64 = 0.37;
    // Airframe: a 24.8 mm BT-50 cardboard tube with a polystyrene ogive and its shoulder.
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.085, diameter: 0.0248, tip_radius: 0.0 }).unwrap();
    name(&mut r, nose, "Plastic nose cone");
    shell(&mut r, nose, MaterialId::POLYSTYRENE, 0.0012);
    r.set_dim(nose, Dim::ShoulderLength, 0.025).expect("a shoulder");
    r.set_note(nose, "Shoulder fits the tube snugly: a layer of tape if it is loose, so it pops off with the motor's charge.");
    let body = r.insert(1, PartKind::BodyTube { length: L, diameter: 0.0248 }).unwrap();
    name(&mut r, body, "BT-50 body tube");
    shell(&mut r, body, MaterialId::CARDBOARD, 0.0012);
    assert!(r.set_finish(body, bowshock_model::Finish::Unfinished));

    // Three balsa fins with rounded edges, sealed and sanded, a fillet at each root; a launch lug on a 1/8 in rod.
    let fins = r
        .attach_radial(body, L - 0.044, 0.0, 3, RadialKind::FinSet { root_chord: 0.044, tip_chord: 0.018, span: 0.026, sweep: 0.023, thickness: 0.0032 })
        .unwrap();
    name(&mut r, fins, "Balsa fins");
    assert!(r.set_material(fins, MaterialId::BALSA));
    assert!(r.set_fin_section(fins, FinSection::Rounded));
    assert!(r.set_finish(fins, bowshock_model::Finish::SmoothPaint));
    assert!(r.set_fillet_radius(fins, 0.0015));
    let lug = r.attach_radial(body, 0.205, 0.0, 1, RadialKind::LaunchLug { length: 0.025, diameter: 0.0046 }).unwrap();
    name(&mut r, lug, "Launch lug");

    // The 18 mm motor mount (a BT-20 tube) with two centering rings.
    let mount = r.attach_internal(body, L - 0.076, mount_tube(0.0187, 0.0004, 0.076)).unwrap();
    name(&mut r, mount, "Motor mount");
    assert!(r.set_material(mount, MaterialId::CARDBOARD));
    for (at, label) in [(L - 0.076, "Forward centering ring"), (L - 0.003, "Aft centering ring")] {
        let ring = r.attach_internal(body, at, InternalKind::Bulkhead(Bulkhead::new(0.003))).unwrap();
        name(&mut r, ring, label);
    }

    // A small altimeter payload mid-body, ahead of the motor.
    let alt = r.attach_internal(body, 0.24, mass(0.012, 0.045, Some(0.016), MassRole::Altimeter)).unwrap();
    name(&mut r, alt, "Altimeter");

    // Recovery: elastic shock cord tying nose and body and a 12 in parachute, pushed out by the motor's ejection charge.
    let cord = r.attach_internal(body, 0.010, InternalKind::ShockCord { length: 0.45, packed_length: 0.035 }).unwrap();
    assert!(r.set_material(cord, MaterialId::ELASTIC_CORD_2MM));
    name(&mut r, cord, "Elastic shock cord");
    let main = r.attach_internal(body, 0.055, chute(12.0 * INCH, MaterialId::BRAIDED_NYLON_2MM, 0.075, DeployEvent::Ejection)).unwrap();
    name(&mut r, main, "12 in parachute");
    r.set_note(main, "Dust it with talc and wrap it loosely round the cord; a wad of recovery wadding goes in ahead of it to shield it from the charge.");

    // Three configurations, each with the delay that suits it: A8-3 and B6-4 coast for 3 and 4 s, C6-5 flies higher and later.
    let c6_5 = r.active_config_id();
    r.rename_configuration(c6_5, "C6-5");
    load(&mut r, &db, c6_5, mount, "C6", "Estes", Some(5.0));
    let b6_4 = r.add_configuration("B6-4");
    load(&mut r, &db, b6_4, mount, "B6", "Estes", Some(4.0));
    let a8_3 = r.add_configuration("A8-3");
    load(&mut r, &db, a8_3, mount, "A8", "Estes", Some(3.0));
    // Estes delays come in 2 s steps, so this model judges them by a second either side of the optimum, not the default half second.
    r.set_check_override("ejection_delay", bowshock_model::CheckOverride { enabled: None, threshold: Some(1.0) });

    // Flown off a 4 ft launch rod.
    let flights = vec![
        flight(1, "Nominal", FlightMotor::Active, |_| {}),
        flight(2, "Windy", FlightMotor::Active, |c| c.wind_speed = 5.0),
        flight(3, "B6-4", FlightMotor::Config(b6_4), |_| {}),
        flight(4, "A8-3", FlightMotor::Config(a8_3), |_| {}),
        flight(5, "C6-5, hot day", FlightMotor::Active, |c| c.temperature = 273.15 + 33.0),
    ];
    store_flights(&mut r, flights, 4.0 * FEET, 300.0);
    r
}

#[test]
fn lark_lpr_example_is_current() {
    is_current("lark_lpr", &build_lark_lpr());
}

#[test]
fn lark_lpr_flies_stable_and_lands_gently() {
    let r = build_lark_lpr();
    let f = fly(&r);
    assert!((100.0..400.0).contains(&f.apogee), "apogee {}", f.apogee);
    assert!(f.landed && f.deployed == ["12 in parachute"], "{:?}", f.deployed);
    assert!(f.landing < 6.0, "landing {}", f.landing);
    assert!((f.optimum_delay - 5.0).abs() < 1.5, "the C6-5's 5 s delay is near the optimum {}", f.optimum_delay);
    // All three configurations are stable and land under the parachute; the B6 goes lower than the C6.
    every_configuration_flies(&r, 1.0, 3.0, 6.0);
    let b6 = fly(&with_config(&r, "B6-4"));
    assert!(b6.apogee < f.apogee, "B6-4 {} m vs C6-5 {} m", b6.apogee, f.apogee);
}

// -- 2. A dual-deploy L2 ---------------------------------------------------------------------------------------------------------
