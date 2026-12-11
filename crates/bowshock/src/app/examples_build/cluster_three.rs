use super::*;

/// A 4 in rocket with a ring of three 29 mm tubes firing the same motor: AeroTech G79W, or H128W or G40W. An altimeter fires a charge at
/// apogee to open a 60 in parachute; the motors' own charges are the backup. Printed nose, fiberglass fins, plywood rings.
pub(super) fn build_cluster_three() -> Rocket {
    const D: f64 = 0.1016;
    let db = MotorDb::bundled();
    let mut r = Rocket::default();
    describe(
        &mut r,
        "Cluster of three",
        "A 4 in rocket with three 29 mm motors in a ring, lit together: the configurations (3x H70W, 3x G104T, 3x H128W) show how a \
         cluster adds thrust and impulse. Recovery is an altimeter-fired charge at apogee with the motors' own charges as a late backup \
         (the H128W configuration is plugged, so the altimeter alone opens the chute). The nose is printed and the fins and rings are \
         cut from sheet.",
        &["cluster", "3 motors", "29 mm", "mid power", "printed nose", "fiberglass fins"],
    );

    // Airframe: a printed PLA ogive on a blue-tube airframe.
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.35, diameter: D, tip_radius: 0.0 }).unwrap();
    name(&mut r, nose, "Printed nose cone");
    shell(&mut r, nose, MaterialId::PLA, 0.0020);
    r.set_dim(nose, Dim::ShoulderLength, 0.08).expect("a shoulder");
    let body = r.insert(1, PartKind::BodyTube { length: 1.00, diameter: D }).unwrap();
    name(&mut r, body, "Airframe");
    shell(&mut r, body, MaterialId::BLUE_TUBE, 0.0016);
    assert!(r.set_finish(body, bowshock_model::Finish::SmoothPaint));
    assert!(r.set_sourcing(
        nose,
        Some(bowshock_model::Choice {
            method: bowshock_model::Method::Print,
            print: bowshock_model::PrintOptions { pieces: bowshock_model::Pieces::Two, ..Default::default() },
            ..Default::default()
        })
    ));

    // Three G10 fins with rounded edges and fillets, cut from 1/4 in sheet; two rail buttons.
    let fins = r
        .attach_radial(body, 1.0 - 0.20, 0.0, 3, RadialKind::FinSet { root_chord: 0.20, tip_chord: 0.08, span: 0.14, sweep: 0.12, thickness: 0.0064 })
        .unwrap();
    name(&mut r, fins, "G10 fins");
    assert!(r.set_material(fins, MaterialId::FIBERGLASS));
    assert!(r.set_fin_section(fins, FinSection::Rounded));
    assert!(r.set_fillet_radius(fins, 0.008));
    assert!(r.set_fillet_shape(fins, FilletShape::Straight));
    assert!(r.set_finish(fins, bowshock_model::Finish::SmoothPaint));
    assert!(r.set_sourcing(fins, Some(bowshock_model::Choice { method: bowshock_model::Method::Cut, ..Default::default() })));
    let button = RadialKind::RailButton { height: 0.011, diameter: 0.016 };
    for (at, label) in [(0.45, "Forward rail button"), (0.90, "Aft rail button")] {
        let b = r.attach_radial(body, at, 0.0, 1, button.clone()).unwrap();
        name(&mut r, b, label);
    }

    // The cluster: three 29 mm tubes on a ring, held by two centering rings cut from plywood.
    let mount = r.attach_internal(body, 1.0 - 0.28, mount_tube(0.0320, 0.0015, 0.28)).unwrap();
    name(&mut r, mount, "29 mm cluster mount");
    assert!(r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
    for (at, label) in [(1.0 - 0.28, "Forward centering ring"), (1.0 - 0.006, "Aft centering ring")] {
        let ring = r.attach_internal(body, at, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        name(&mut r, ring, label);
        assert!(r.set_material(ring, MaterialId::AIRCRAFT_PLYWOOD));
        assert!(r.set_sourcing(ring, Some(bowshock_model::Choice { method: bowshock_model::Method::Cut, ..Default::default() })));
    }
    let altimeter = r.attach_internal(body, 0.34, mass(0.030, 0.050, Some(0.030), MassRole::Altimeter)).unwrap();
    name(&mut r, altimeter, "Altimeter");
    let battery = r.attach_internal(body, 0.40, mass(0.046, 0.050, Some(0.030), MassRole::Battery)).unwrap();
    name(&mut r, battery, "Battery");

    let nose_weight = r.attach_internal(nose, 0.12, mass(0.120, 0.030, None, MassRole::Ballast)).unwrap();
    name(&mut r, nose_weight, "Nose weight");

    // Recovery: a 60 in chute at apogee from the altimeter; a charge opens the nose joint; the nose hangs from a cord.
    let main = r.attach_internal(body, 0.06, chute(60.0 * INCH, MaterialId::BRAIDED_NYLON_3MM, 0.30, DeployEvent::Apogee)).unwrap();
    name(&mut r, main, "60 in parachute");
    r.set_note(main, "The three motors' charges fire together at the delay and back the altimeter up.");
    let cord = r.attach_internal(body, 0.30, InternalKind::ShockCord { length: 4.0, packed_length: 0.06 }).unwrap();
    assert!(r.set_material(cord, MaterialId::TUBULAR_NYLON_11MM));
    name(&mut r, cord, "Shock cord");
    let bulkhead = r.attach_internal(body, 0.46, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(bowshock_model::Hole::Solid))).unwrap();
    name(&mut r, bulkhead, "Bay bulkhead");
    assert!(r.set_material(bulkhead, MaterialId::AIRCRAFT_PLYWOOD));
    charge(&mut r, body, 0.44, ChargeRole::Primary, 2, PinKind::Nylon256, "Apogee charge");
    log_ground_tests(&mut r, "2026-12-05");

    let h70 = r.active_config_id();
    r.rename_configuration(h70, "3x H70W");
    load(&mut r, &db, h70, mount, "H70W", "AeroTech", Some(12.0));
    let g104 = r.add_configuration("3x G104T");
    load(&mut r, &db, g104, mount, "G104T", "AeroTech", Some(8.0));
    let h128 = r.add_configuration("3x H128W");
    load(&mut r, &db, h128, mount, "H128W", "AeroTech", None);

    let flights = vec![
        flight(1, "Nominal", FlightMotor::Active, |_| {}),
        flight(2, "Windy", FlightMotor::Active, |c| c.wind_speed = 6.0),
        flight(3, "3x G104T", FlightMotor::Config(g104), |_| {}),
        flight(4, "3x H128W, hot day", FlightMotor::Config(h128), |c| c.temperature = 273.15 + 33.0),
    ];
    store_flights(&mut r, flights, 6.0 * FEET, 300.0);
    r
}

#[test]
fn cluster_three_example_is_current() {
    is_current("cluster_three", &build_cluster_three());
}

#[test]
fn cluster_three_flies_stable_on_all_three_motors() {
    let r = build_cluster_three();
    let f = fly(&r);
    assert!((300.0..1500.0).contains(&f.apogee), "apogee {}", f.apogee);
    assert!(f.landed && f.deployed == ["60 in parachute"], "{:?}", f.deployed);
    assert!(f.landing < 7.0, "landing {}", f.landing);
    assert!((f.optimum_delay - 12.0).abs() < 1.0, "the H70W's 12 s delay is near the optimum {}", f.optimum_delay);
    every_configuration_flies(&r, 1.0, 3.0, 7.0);
    let g = fly(&with_config(&r, "3x G104T"));
    assert!(g.apogee < f.apogee, "three G104T fly lower than three H70W: {} m vs {} m", g.apogee, f.apogee);
}
