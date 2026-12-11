//! The example rockets that ship in `assets/examples/`, each written against the model API and kept current by a test.
//!
//! One builder per rocket (`build_<id>`), one `<id>_example_is_current` test that compares the shipped file with the built rocket
//! (regenerate with `BOWSHOCK_WRITE_EXAMPLE=1 cargo test -p bowshock --bin bowshock examples_build`) and one flight test that checks
//! the rocket is stable, free of errors and flies a plausible flight. Together they show what the app can do for six kinds of
//! rocket: a low-power model with a launch lug, a dual-deploy L2, a minimum-diameter supersonic rocket, an L3 certification rocket, a
//! sounding rocket with a boattail and a clustered 4" rocket.

use bowshock_model::{
    Bay, Bulkhead, ChargeRole, ChargeSetup, ClusterLayout, Conditions, DeployEvent, Deployment, Dim, FilletShape, FinSection, FlightDef, FlightMotor,
    InternalKind, JointFit, Location, MassRole, MaterialId, MotorCluster, MotorRef, NoseShape, PartId, PartKind, PinKind, RadialKind, Rocket, SizeBy, TestShot,
    Turbulence, Vent, WindLevel,
};
use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::from_model::{self, Level, Phase};
use bowshock_sim::{simulate, EventKind, Launch};

const FEET: f64 = 0.3048;
const INCH: f64 = 0.0254;

/// The motor `designation` of `maker` from the bundled catalogue.
fn bundled<'a>(db: &'a MotorDb, designation: &str, maker: &str) -> &'a Motor {
    db.motors.iter().find(|m| m.designation == designation && m.manufacturer == maker).unwrap_or_else(|| panic!("{maker} {designation} is bundled"))
}

/// Puts the bundled motor `designation` of `maker` in `mount` of configuration `config`, drilled to `delay` seconds (`None`: plugged,
/// for a motor with no ejection charge or one whose recovery is all electronic).
fn load(r: &mut Rocket, db: &MotorDb, config: u64, mount: PartId, designation: &str, maker: &str, delay: Option<f64>) {
    let motor = bundled(db, designation, maker);
    r.set_motor(config, mount, Some(MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()))).unwrap();
    match delay {
        Some(delay) => {
            assert!(motor.delays.contains(&delay) || motor.delays.iter().any(|d| *d > delay), "{designation}: no delay of {delay} s can be drilled");
            r.set_motor_shipped(config, mount, motor.shipped_delay()).unwrap();
            r.set_motor_delay(config, mount, delay).unwrap();
        }
        None => r.set_motor_delay(config, mount, f64::INFINITY).unwrap(),
    }
}

/// A flight of the example named `name` on `motor`, with `edit` applied to its conditions.
fn flight(id: u64, name: &str, motor: FlightMotor, edit: impl FnOnce(&mut Conditions)) -> FlightDef {
    let mut def = FlightDef { name: name.to_string(), motor, ..FlightDef::nominal(id) };
    edit(&mut def.conditions);
    def
}

/// Stores `flights` in `r`, all launched from a rail of `rail` metres and judged against a landing field of `field` metres.
fn store_flights(r: &mut Rocket, mut flights: Vec<FlightDef>, rail: f64, field: f64) {
    for f in &mut flights {
        f.conditions.rail_length = rail;
        f.conditions.field_radius = field;
    }
    r.set_flights(flights);
}

/// Name, description and tags: what the example shows, for the picker and the document's inspector.
fn describe(r: &mut Rocket, name: &str, description: &str, tags: &[&str]) {
    r.name = name.to_string();
    r.designer = "Bowshock".to_string();
    r.info.description = description.to_string();
    r.info.tags = tags.iter().map(|t| t.to_string()).collect();
}

/// Sets a tube's, nose's or transition's stock and wall together (the wall of a part follows its stock only when it is made).
fn shell(r: &mut Rocket, id: PartId, material: MaterialId, wall: f64) {
    assert!(r.set_material(id, material));
    assert!(r.set_thickness(id, wall));
}

/// Gives the airframe part `id` a name.
fn name(r: &mut Rocket, id: PartId, name: &str) {
    assert!(r.set_name(id, Some(name.to_string())));
}

fn chute(diameter: f64, line_material: MaterialId, packed_length: f64, deploy: DeployEvent) -> InternalKind {
    InternalKind::Parachute {
        diameter,
        cd: 0.8,
        line_count: if diameter < 0.5 { 6 } else { 8 },
        line_length: diameter,
        line_material,
        packed_length,
        packed_diameter: None,
        deploy: Deployment { event: deploy, delay: 0.0 },
    }
}

fn mass(mass: f64, length: f64, diameter: Option<f64>, role: MassRole) -> InternalKind {
    InternalKind::MassComponent { mass, length, diameter, role }
}

fn mount_tube(outer_diameter: f64, thickness: f64, length: f64) -> InternalKind {
    InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount: true, overhang: 0.0 }
}

/// A black-powder charge on a bulkhead of `parent` at `offset`, firing the joint its tube faces; `pins` shear pins of `pin` hold the
/// joint and the charge is sized for the force they need, with the default margin. A backup charge is sized from its primary by the
/// model.
fn charge(r: &mut Rocket, parent: PartId, offset: f64, role: ChargeRole, pins: u8, pin: PinKind, label: &str) -> PartId {
    let setup = ChargeSetup { role, pins, pin, size_by: SizeBy::Force, fit: JointFit::Tight, ..ChargeSetup::default() };
    let id = r.attach_internal(parent, offset, InternalKind::EjectionCharge { setup }).unwrap();
    assert!(r.set_name(id, Some(label.to_string())));
    id
}

/// Adds the ground-test log every primary charge of a real dual-deploy rocket has: a short shot that left the pins in, then the
/// charge the calculator recommends (rounded to 0.1 g), which opened the joint cleanly. Run last: it reads the finished rocket.
fn log_ground_tests(r: &mut Rocket, date: &str) {
    for id in r.charge_parts() {
        let setup = r.charge_setup(id).unwrap().clone();
        if setup.role != ChargeRole::Primary {
            continue;
        }
        let grams = (r.charge(id).expect("a charge with a joint").charge * 10_000.0).round() / 10.0;
        let tests = vec![
            TestShot { date: date.to_string(), charge: (grams * 8.0).round() / 10_000.0, passed: false, note: "Pins held, no separation".to_string() },
            TestShot { date: date.to_string(), charge: grams / 1000.0, passed: true, note: "Clean separation, packed as flown".to_string() },
        ];
        assert!(r.set_charge_setup(id, ChargeSetup { tests, ..setup }));
    }
}

/// Reaches fin `fins`' through-the-wall tab to the motor mount, stopping `clear` short of the aft end of the root (a centering ring
/// stands there, slotted for nothing).
fn tab_to_mount(r: &mut Rocket, fins: PartId, clear: f64) {
    let target = r.fin_tab_target(fins).expect("a motor mount under the fins");
    let tab = bowshock_model::FinTab { length: target.tab.length - clear, ..target.tab };
    assert!(r.set_fin_tab(fins, Some(tab)));
}

/// An avionics bay: a coupler through the switch band `band` (`band_len` long), reaching `reach` into the tube on each side, with the
/// flight electronics in `items` (name, mass, length, role) laid end to end in the band. The bay has closed, stepped ends with
/// U-bolts and all-thread rods, and the band has static ports. Returns the coupler.
fn av_bay(r: &mut Rocket, band: PartId, band_len: f64, reach: f64, bore: f64, items: &[(&str, f64, f64, MassRole)], diameter: Option<f64>) -> PartId {
    let coupler =
        r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: band_len + 2.0 * reach, bay: None }).unwrap();
    assert!(r.set_material(coupler, MaterialId::FIBERGLASS));
    r.move_internal(coupler, band, -reach).unwrap();
    assert!(r.set_bay(coupler, Bay::default_for(bore)));
    name(r, coupler, "Avionics bay");
    assert!(r.set_vent(band, Some(Vent::default())));
    let mut at = 0.003;
    for (label, kg, length, role) in items {
        let id = r.attach_internal(band, at, mass(*kg, *length, diameter, *role)).unwrap();
        name(r, id, label);
        at += length + 0.003;
    }
    assert!(at <= band_len + 0.003, "the electronics ({at:.3} m) fit the band ({band_len} m)");
    coupler
}

/// The built-in launch site `name`: its location and altitude in `c`, with the copy a flight keeps and its standard-day temperature.
fn at_site(c: &mut Conditions, site: &str) {
    let found = bowshock_simulate::simulate::sites::sites().iter().find(|s| s.name == site).unwrap_or_else(|| panic!("{site} is a built-in site"));
    c.location = Some(Location { latitude: found.latitude, longitude: found.longitude });
    c.site_altitude = found.altitude;
    c.temperature = bowshock_simulate::simulate::sites::isa_temperature(found.altitude);
    c.site = Some(found.copy());
}

fn manifest_path(id: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/examples").join(format!("{id}.bowshock"))
}

/// The shared body of every `<id>_example_is_current` test: with `BOWSHOCK_WRITE_EXAMPLE` set it rewrites the shipped file from the
/// built rocket; either way the file must equal the built rocket.
fn is_current(id: &str, built: &Rocket) {
    let path = manifest_path(id);
    if std::env::var_os("BOWSHOCK_WRITE_EXAMPLE").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, built.to_bytes()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}; regenerate it (see this module's docs)", path.display()));
    let shipped = Rocket::from_bytes(&bytes).expect("the shipped example loads");
    assert_eq!(&shipped, built, "assets/examples/{id}.bowshock is stale: regenerate it (see this module's docs)");
}

/// What a flight of an example came to.
struct Flown {
    apogee: f64,
    mach: f64,
    landing: f64,
    deployed: Vec<String>,
    landed: bool,
    /// The ejection delay that would fire at apogee.
    optimum_delay: f64,
}

/// Flies the rocket's active configuration on the default pad and weather.
fn fly(r: &Rocket) -> Flown {
    let db = MotorDb::bundled();
    let input = from_model::sim_input(r, &db, Phase::Full, Launch::default()).expect("the rocket flies");
    let result = simulate(&input);
    let s = &result.summary;
    Flown {
        apogee: s.apogee,
        mach: s.max_mach,
        landing: s.ground_hit_velocity,
        deployed: result
            .trajectory
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Deploy(name) => Some(name.clone()),
                _ => None,
            })
            .collect(),
        landed: result.trajectory.events.iter().any(|e| e.kind == EventKind::Landing),
        optimum_delay: s.optimum_delay,
    }
}

/// The checks every example passes: stable at lift-off between `lo` and `hi` calibers and no error among the warnings. Returns the
/// lift-off margin.
fn stable_and_clean(r: &Rocket, lo: f64, hi: f64) -> f64 {
    let db = MotorDb::bundled();
    let balance = from_model::balance(r, &db, Phase::Full, 0.3, 0.0, true).expect("the rocket has a balance");
    assert!(balance.margin_cal > lo && balance.margin_cal < hi, "margin {} cal (want {lo}..{hi})", balance.margin_cal);
    let warnings = from_model::warnings(r, &db, &balance);
    assert!(warnings.iter().all(|w| w.level != Level::Err), "{warnings:?}");
    balance.margin_cal
}

/// Every configuration of `r` is stable in the same range, has no error, and flies to a landing under its canopies.
fn every_configuration_flies(r: &Rocket, lo: f64, hi: f64, landing: f64) {
    for config in r.configurations() {
        let mut copy = r.clone();
        assert!(copy.select_configuration(config.id));
        stable_and_clean(&copy, lo, hi);
        let f = fly(&copy);
        assert!(f.landed && !f.deployed.is_empty() && f.landing < landing, "{}: landed {} under {:?} at {} m/s", config.name, f.landed, f.deployed, f.landing);
    }
}

/// A configuration of `r` named `label`, flown by selecting it on a copy.
fn with_config(r: &Rocket, label: &str) -> Rocket {
    let mut copy = r.clone();
    let id = copy.configurations().iter().find(|c| c.name == label).unwrap_or_else(|| panic!("configuration {label}")).id;
    assert!(copy.select_configuration(id));
    copy
}

// -- 1. Lark: a low-power rocket -------------------------------------------------------------------------------------------------

/// A small model on a BT-50 tube: a plastic ogive, three balsa fins, a launch lug for a 1/8 in rod and an 18 mm mount. The motor's
/// ejection charge opens a 12 in parachute (no electronics, nothing to size); three configurations (C6-5, B6-4, A8-3) show how a
/// delay is picked per motor.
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

/// A 4 in fiberglass rocket on a 54 mm mount: AeroTech J415W, or a Cesaroni K in the second configuration. A drogue opens at apogee
/// and an 84 in main at 500 ft, both pushed out by black-powder charges (a primary and a backup each) on shear pins; the motor's
/// charge, set a few seconds late, is the third backup.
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
    tab_to_mount(&mut r, fins, 0.014);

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

/// A 60 mm carbon airframe around a 54 mm motor tube: four thin, swept aluminium fins with a hexagonal section, a long Von Karman nose with the
/// tracker in it, a cord-tied booster that separates at apogee with no drogue (a charge alone opens the joint) and a main at
/// 800 ft. The motor is a plugged Cesaroni K; the second configuration is a hotter AMW K.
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
    tab_to_mount(&mut r, fins, 0.010);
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

/// A 6 in fiberglass rocket on a 75 mm mount: AeroTech M1297W (or an M1500G), electronics from two altimeters with a GPS tracker,
/// a 48 in drogue at apogee and a 156 in main at 700 ft, each on four 4-40 shear pins with a primary and a backup charge. The fins
/// are laminated tip to tip through the wall.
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
    assert!(r.set_fin_tip_to_tip(fins, true));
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
    tab_to_mount(&mut r, fins, 0.015);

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

/// A slender 4 in sounding rocket: a Von Karman nose over a payload section, dual deploy, clipped-delta aluminium fins on the can and
/// a boattail narrowing to the 75 mm motor that sticks into it. A science payload and a tracker ride in the nose; the fins carry a
/// fraction of a degree of cant to keep it spinning.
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
    tab_to_mount(&mut r, fins, 0.015);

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

/// A 4 in rocket whose motor mount is a ring of three 29 mm tubes, all firing the same motor: AeroTech G79W, or H128W or G40W in the
/// other configurations. An altimeter fires a charge at apogee to open the 60 in parachute; the motors' own charges, set a little
/// later, are the backup. The nose is 3D printed and the fiberglass fins and plywood rings are cut from sheet.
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

/// Every example describes itself, names every part, keeps its stored flights and ships the ground-test log of every primary charge.
#[test]
fn every_example_describes_itself_and_names_its_parts() {
    for (id, r) in [
        ("lark_lpr", build_lark_lpr()),
        ("dual_deploy_l2", build_dual_deploy_l2()),
        ("min_diameter_mach2", build_min_diameter_mach2()),
        ("l3_cert", build_l3_cert()),
        ("sounding_rocket", build_sounding_rocket()),
        ("cluster_three", build_cluster_three()),
    ] {
        assert!(!r.name.is_empty() && r.info.description.len() > 80 && r.info.tags.len() >= 4, "{id}: name, description and tags");
        assert!(r.flights().len() >= 4 && r.configurations().len() >= 2, "{id}: flights and configurations");
        let unnamed: Vec<String> = r
            .parts()
            .iter()
            .filter(|p| p.name.is_none())
            .map(|p| p.display_name())
            .chain(r.radials().iter().filter(|p| p.name.is_none()).map(|p| p.display_name()))
            .chain(r.internals().iter().filter(|p| p.name.is_none()).map(|p| p.display_name()))
            .collect();
        assert!(unnamed.is_empty(), "{id}: unnamed parts {unnamed:?}");
        for charge in r.charge_parts() {
            let setup = r.charge_setup(charge).unwrap();
            assert_eq!(setup.tests.len(), if setup.role == ChargeRole::Primary { 2 } else { 0 }, "{id}: ground tests of {charge}");
        }
    }
}

/// What the app's own checks say of every example: no health issue (fin flutter, ejection delay) in any configuration, and every
/// stored flight but the windy one leaves the pad fast enough, stays stable off the rail, lands softly inside its field and drops
/// no part hard. The windy flights are there to show the checks failing.
#[test]
fn the_apps_checks_pass_on_every_example() {
    use bowshock_app_core::checks::{Checks, Id};
    use bowshock_app_core::flight::{prepare_rocket, Spec};
    let db = MotorDb::bundled();
    for (id, r) in [
        ("lark_lpr", build_lark_lpr()),
        ("dual_deploy_l2", build_dual_deploy_l2()),
        ("min_diameter_mach2", build_min_diameter_mach2()),
        ("l3_cert", build_l3_cert()),
        ("sounding_rocket", build_sounding_rocket()),
        ("cluster_three", build_cluster_three()),
    ] {
        let checks = Checks::default().with_overrides(&r);
        for config in r.configurations() {
            let mut copy = r.clone();
            assert!(copy.select_configuration(config.id));
            let flight = bowshock_app_core::health::fly(&copy, &db).expect("the configuration flies");
            let issues = bowshock_app_core::health::issues(&copy, &db, &flight, &checks);
            assert!(issues.is_empty(), "{id} [{}]: {issues:?}", config.name);
        }
        for def in r.flights() {
            let spec = Spec::of(def);
            let (input, _) = prepare_rocket(r.clone(), &db, &spec).expect("the stored flight flies");
            let result = simulate(&input);
            let s = &result.summary;
            assert!(result.trajectory.events.iter().any(|e| e.kind == EventKind::Landing), "{id} [{}] lands", def.name);
            if def.name == "Windy" {
                continue;
            }
            let note = format!("{id} [{}]", def.name);
            assert!(s.rail_exit_velocity >= checks.rail_exit(), "{note}: rail exit {} m/s", s.rail_exit_velocity);
            assert!(s.stability_off_rail_cal >= checks.value(Id::OffRail), "{note}: {} cal off the rail", s.stability_off_rail_cal);
            assert!(s.ground_hit_velocity <= checks.landing_speed(), "{note}: lands at {} m/s", s.ground_hit_velocity);
            assert!(s.landing.0 <= spec.field_radius, "{note}: lands {} m from the pad, field {} m", s.landing.0, spec.field_radius);
            let hard = result.branches.iter().any(|b| checks.lands_hard(b.summary.ground_hit_velocity, b.summary.landing_mass));
            assert!(!hard, "{note}: a part lands hard");
        }
    }
}
