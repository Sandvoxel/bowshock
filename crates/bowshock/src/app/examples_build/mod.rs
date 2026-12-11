//! The example rockets in `assets/examples/`, each built through the model API; a test keeps the shipped file current.
//! Regenerate with `BOWSHOCK_WRITE_EXAMPLE=1 cargo test -p bowshock --bin bowshock examples_build`.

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

/// A black-powder charge on a bulkhead of `parent` at `offset`, firing the joint its tube faces, sized for `pins` shear pins of `pin`
/// with the default margin; a backup charge is sized from its primary.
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

/// An avionics bay: a coupler through the switch band `band` (`band_len` long), reaching `reach` into the tube each side, with `items`
/// (name, mass, length, role) laid end to end in the band; closed stepped ends, U-bolts, all-thread rods, static ports. Returns the coupler.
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

mod cluster_three;
mod dual_deploy_l2;
mod l3_cert;
mod lark_lpr;
mod min_diameter_mach2;
mod sounding_rocket;

use cluster_three::build_cluster_three;
use dual_deploy_l2::build_dual_deploy_l2;
use l3_cert::build_l3_cert;
use lark_lpr::build_lark_lpr;
use min_diameter_mach2::build_min_diameter_mach2;
use sounding_rocket::build_sounding_rocket;

/// Every shipped example by id.
fn every_example() -> [(&'static str, Rocket); 6] {
    [
        ("lark_lpr", build_lark_lpr()),
        ("dual_deploy_l2", build_dual_deploy_l2()),
        ("min_diameter_mach2", build_min_diameter_mach2()),
        ("l3_cert", build_l3_cert()),
        ("sounding_rocket", build_sounding_rocket()),
        ("cluster_three", build_cluster_three()),
    ]
}

/// Every example describes itself, names every part, keeps its stored flights and ships the ground-test log of every primary charge.
#[test]
fn every_example_describes_itself_and_names_its_parts() {
    for (id, r) in every_example() {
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

/// What the app's checks say of every example: no health issue in any configuration; every stored flight but the windy one
/// leaves the pad fast enough, stays stable, lands softly in its field and drops no part hard.
#[test]
fn the_apps_checks_pass_on_every_example() {
    use bowshock_app_core::checks::{Checks, Id};
    use bowshock_app_core::flight::{prepare_rocket, Spec};
    let db = MotorDb::bundled();
    for (id, r) in every_example() {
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
