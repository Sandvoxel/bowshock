//! The descent through the rocket's recovery structure: bodies, tumble drag, mass, the dual-deploy fixture and the bundled example.

use bowshock_model::{DeployEvent, Deployment, InternalKind, JointChoice, MassRole, MaterialId, NoseShape, PartId, PartKind, RadialKind, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{sim_input, Phase};
use bowshock_sim::{monte_carlo, simulate, BranchKind, Deploy, Dispersion, EventKind, FlightResult, Launch, Sample, SimInput};

const EXAMPLE: &[u8] = include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock");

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

/// The dual-deploy fixture of the app (`write_the_dual_deploy_fixture`): nose | main bay (main chute, cord) | av bay | booster
/// (drogue, cord, fins, motor). Both canopies come out at the av bay. Without `tether_nose` the main bay has no cord and the
/// main is chosen to come out of the nose joint instead (the fixture's loose variant): the nose comes down on its own.
fn dual_deploy(tether_nose: bool) -> (Rocket, [PartId; 5]) {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
    let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
    r.set_name(main_bay, Some("Main bay".to_string()));
    r.set_name(av_bay, Some("Av bay".to_string()));
    r.set_name(booster, Some("Booster".to_string()));
    r.attach_radial(booster, 0.65 - 0.120, 0.0, 3, RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 })
        .unwrap();
    let mount = r
        .attach_internal(booster, 0.30, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let main = r.attach_internal(main_bay, 0.04, chute(0.9144, DeployEvent::Altitude(152.4))).unwrap();
    let drogue = r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
    r.set_name(main, Some("Main".to_string()));
    r.set_name(drogue, Some("Drogue".to_string()));
    if tether_nose {
        r.attach_internal(main_bay, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    }
    r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    r.attach_internal(av_bay, 0.10, InternalKind::MassComponent { mass: 0.06, length: 0.07, diameter: Some(0.03), role: MassRole::Altimeter }).unwrap();
    let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    r.move_internal(coupler, av_bay, -0.1).unwrap();
    if !tether_nose {
        assert!(r.set_device_joint(main, JointChoice::Joint(main_bay)));
    }
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
    r.set_motor_delay(id, mount, 8.0).unwrap();
    (r, [nose, main_bay, av_bay, booster, mount])
}

fn input_of(r: &Rocket) -> SimInput {
    sim_input(r, &MotorDb::bundled(), Phase::Full, Launch::default()).unwrap()
}

const G: f64 = bowshock_sim::G0;

/// The speed `sqrt(2 m g / (rho CdA))` at which a mass `m` falls at constant speed under drag area `cda` in air of density `rho`.
fn terminal(m: f64, rho: f64, cda: f64) -> f64 {
    (2.0 * m * G / (rho * cda)).sqrt()
}

fn deploy_time(f: &FlightResult, name: &str) -> f64 {
    f.trajectory.events.iter().find(|e| e.kind == EventKind::Deploy(name.to_string())).map(|e| e.t).unwrap_or_else(|| panic!("{name} deploys"))
}

/// The last recorded sample at or before `t`.
fn before(f: &FlightResult, t: f64) -> Sample {
    *f.trajectory.samples.iter().rev().find(|s| s.t <= t).unwrap()
}

fn windy(mut input: SimInput) -> SimInput {
    input.launch.wind_speed = 3.0;
    input
}

#[test]
fn the_sections_add_up_to_the_mass_of_the_stage_and_tumble_on_their_profile_and_fins() {
    let (r, [nose, main_bay, av_bay, booster, _]) = dual_deploy(true);
    let input = input_of(&r);
    let desc = input.descent.as_ref().expect("a single-stage rocket with devices has a descent");
    let total: f64 = desc.sections.iter().map(|s| s.mass).sum();
    assert!((total - input.vehicle.stages[0].dry.mass).abs() < 1e-9, "{total} vs {}", input.vehicle.stages[0].dry.mass);
    // Three sections, cut either side of the av bay (nose + main bay | av bay | booster): the booster has the fins.
    assert_eq!(desc.sections.len(), 3);
    let plan = r.recovery_plan();
    assert_eq!(plan.sections.iter().map(|s| s.parts.clone()).collect::<Vec<_>>(), vec![vec![nose, main_bay], vec![av_bay], vec![booster]]);
    assert_eq!(plan.sections[desc.motor_sections[0]].parts, vec![booster]);
    let fin = 3.0 * 0.5 * (0.120 + 0.050) * 0.0762;
    let hand = 0.56 * (0.0762 * 0.65) + 1.42 * fin;
    assert!((desc.sections[2].tumble_cda - hand).abs() < 1e-9, "{} vs {hand}", desc.sections[2].tumble_cda);
    assert!((desc.sections[0].tumble_cda - 0.56 * plan.sections[0].profile_area).abs() < 1e-12, "the nose and main bay have no fins");
    // The recovery devices: main and drogue, no separator (both are canopies), each hanging from its own bay.
    assert_eq!(input.recovery.len(), 2);
    assert_eq!(desc.hangs, vec![Some(0), Some(2)]);
}

#[test]
fn a_tethered_dual_deploy_stays_one_body_and_an_untethered_nose_lands_on_its_own() {
    let (r, _) = dual_deploy(true);
    let tied = simulate(&windy(input_of(&r)));
    assert!(tied.branches.is_empty(), "tied by cords: one body all the way down");
    assert_eq!(tied.summary.body, "Rocket + Main + Drogue");
    assert_eq!(tied.summary.canopies, vec!["Drogue".to_string(), "Main".to_string()]);

    let (r, _) = dual_deploy(false);
    let input = windy(input_of(&r));
    let f = simulate(&input);
    assert_eq!(f.branches.len(), 1, "{:?}", f.branches.iter().map(|b| &b.name).collect::<Vec<_>>());
    let nose = &f.branches[0];
    assert_eq!((nose.kind, nose.name.as_str()), (BranchKind::Body, "Nose cone"));
    assert!(nose.canopies.is_empty());
    // It is let go when the main deploys, from the state of the rocket then.
    let t_main = deploy_time(&f, "Main");
    assert!((nose.start - t_main).abs() < 0.05, "{} vs {t_main}", nose.start);
    let p = before(&f, t_main - 0.1);
    assert!((nose.trajectory.samples[0].position[2] - p.altitude).abs() < 3.0);
    // It lands on its own, sooner than the rocket under the main, and elsewhere.
    assert!(nose.summary.flight_time < f.summary.flight_time);
    let (a, b) = (nose.summary.landing_position, f.summary.landing_position);
    assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 5.0, "{a:?} {b:?}");
    // Its descent is the tumble: steady at sqrt(2 m g / (rho CdA)) with the nose's own tumble drag area, in sea-level air.
    let desc = input.descent.as_ref().unwrap();
    let rho = bowshock_sim::Atmosphere::new(0.0, 288.15).at_agl(0.0).density;
    let want = terminal(desc.sections[0].mass, rho, desc.sections[0].tumble_cda);
    assert!((nose.summary.ground_hit_velocity / want - 1.0).abs() < 0.04, "{} vs {want}", nose.summary.ground_hit_velocity);
    assert_eq!(nose.summary.descent_rates[0].0, "Tumble");
    // Mass is conserved at the split: the pieces add up to the rocket (less the cord the untethered fixture does not have).
    let whole = p.mass;
    assert!((nose.summary.landing_mass + f.summary.landing_mass - whole).abs() < 1e-6, "{} + {} vs {whole}", nose.summary.landing_mass, f.summary.landing_mass);
}

#[test]
fn the_drogue_phase_falls_slower_than_the_tumble_or_the_canopy_alone_at_the_steady_rate_of_both() {
    let (r, _) = dual_deploy(true);
    let input = windy(input_of(&r));
    let desc = input.descent.as_ref().unwrap();
    let f = simulate(&input);
    let drogue = &input.recovery[1];
    assert_eq!(drogue.name, "Drogue");
    let t_main = deploy_time(&f, "Main");
    // Sample just before the main: the drogue has been open for a minute, the fall is steady.
    let s = before(&f, t_main - 0.02);
    let tumble_only: f64 = desc.sections.iter().map(|x| x.tumble_cda).sum();
    let (slow, fast) = (terminal(s.mass, s.air_density, tumble_only), terminal(s.mass, s.air_density, drogue.cd_area));
    let rate = -s.vertical_velocity;
    assert!(rate < slow && rate < fast, "{rate} < {slow}, {fast}");
    // H1 (`docs/research/descent-preregistration.md`): under the drogue alone the airframe hangs broadside, not end-on.
    let steady = terminal(s.mass, s.air_density, drogue.cd_area + tumble_only);
    assert!((rate / steady - 1.0).abs() < 0.03, "{rate} vs {steady}");
    // The recorded descent rate of the phase is that fall.
    let (name, phase) = &f.summary.descent_rates[0];
    assert_eq!(name, "Drogue");
    assert!((phase / rate - 1.0).abs() < 0.02, "{phase} vs {rate}");
}

#[test]
fn under_a_drogue_class_canopy_alone_the_rocket_falls_at_the_steady_rate_of_the_canopy_and_the_broadside_airframe() {
    let r = Rocket::from_bytes(EXAMPLE).unwrap();
    let input = input_of(&r);
    let desc = input.descent.as_ref().unwrap();
    let f = simulate(&input);
    assert!(input.recovery[0].deploy.drogue_class(), "the example's only canopy opens at apogee or ejection");
    let tumble: f64 = desc.sections.iter().map(|x| x.tumble_cda).sum();
    let s = f.trajectory.samples[f.trajectory.samples.len() - 3];
    let want = terminal(s.mass, s.air_density, input.recovery[0].cd_area + tumble);
    assert!((f.summary.ground_hit_velocity / want - 1.0).abs() < 0.02, "{} vs {want}", f.summary.ground_hit_velocity);
}

#[test]
fn a_flight_with_no_hanging_airframe_is_the_flight_of_before() {
    // With no end-on or broadside area the descent is exactly the old model: the fade of the airframe drag, the whole mass. (The
    // canopy opens by a speed trigger: a main-class one, so that no drogue-class broadside area, H1, enters the flight with no plan.)
    let r = Rocket::from_bytes(EXAMPLE).unwrap();
    let input = windy(input_of(&r));
    let mut main_class = input.clone();
    main_class.recovery.iter_mut().for_each(|d| d.deploy = bowshock_sim::Deploy::SpeedBelow(1e9));
    let mut bare = main_class.clone();
    for s in &mut bare.descent.as_mut().unwrap().sections {
        s.frontal_area = 0.0;
        s.tumble_cda = 0.0;
    }
    let (old, same) = (simulate(&SimInput { descent: None, ..main_class }), simulate(&bare));
    assert_eq!(old.summary.landing_position, same.summary.landing_position);
    assert_eq!(old.summary.ground_hit_velocity, same.summary.ground_hit_velocity);
    assert_eq!(old.summary.flight_time, same.summary.flight_time);
    assert!(same.branches.is_empty());
    // Under a drogue-class canopy (H1) the flight with the sections' plan and the one with none are both broadside, and both take the
    // airframe's drag area from one formula (`bowshock_model::tumble_drag_area`) on the same outlines (`outline_area`) with the same
    // fade as the canopy fills, so they agree to the integration's noise.
    let (planned, plain) = (simulate(&input), simulate(&SimInput { descent: None, ..input.clone() }));
    assert!((planned.summary.ground_hit_velocity / plain.summary.ground_hit_velocity - 1.0).abs() < 0.001);
    assert!((planned.summary.flight_time / plain.summary.flight_time - 1.0).abs() < 0.001, "{} vs {}", planned.summary.flight_time, plain.summary.flight_time);
}

#[test]
fn a_separation_with_no_canopy_tumbles_the_whole_rocket_at_apogee() {
    // Drogueless dual deploy: the main's own joint at the av bay separates at apogee with no canopy; the main opens low.
    let (mut r, [_, _, av_bay, _, _]) = dual_deploy(true);
    // Take the drogue off and let the main bay | av bay joint separate at apogee instead.
    let drogue = r.internals().iter().find(|p| p.display_name() == "Drogue").map(|p| p.id).unwrap();
    r.remove_internal(drogue);
    assert!(r.set_joint_separation(av_bay, Some(DeployEvent::Apogee)));
    let input = windy(input_of(&r));
    assert!(input.recovery.iter().any(|d| d.name == "Separation" && d.cd_area == 0.0));
    let f = simulate(&input);
    let t_sep = deploy_time(&f, "Separation");
    let t_main = deploy_time(&f, "Main");
    assert!(t_sep < t_main);
    // Between the separation and the main the rocket falls at the tumble rate of its sections.
    let desc = input.descent.as_ref().unwrap();
    let s = before(&f, t_main - 0.02);
    let tumble: f64 = desc.sections.iter().map(|x| x.tumble_cda).sum();
    let steady = terminal(s.mass, s.air_density, tumble);
    assert!((-s.vertical_velocity / steady - 1.0).abs() < 0.05, "{} vs {steady}", -s.vertical_velocity);
    assert_eq!(f.summary.descent_rates[0].0, "Tumble");
}

#[test]
fn the_dispersion_study_varies_the_canopy_and_the_deployment_altitude() {
    let r = Rocket::from_bytes(EXAMPLE).unwrap();
    let mut input = input_of(&r);
    input.launch.wind_speed = 5.0;
    let nominal = simulate(&input);
    let sigma = Dispersion { canopy_cda: 0.1, ..Dispersion::default() };
    let study = monte_carlo(&input, 400, &sigma);
    // Only the canopy varies: the apogee hardly does (the 8 s charge opens it about a second before the apogee, at a few m/s: millimetres), and the landing spreads along the wind (it blows towards the south).
    assert!(study.stats.apogee_std < 1e-2, "{}", study.stats.apogee_std);
    // The time under the canopy is ~ sqrt(CdA) / rate: sigma_t / t = sigma_CdA / 2, and the drift of the descent (from the apogee
    // to the ground, wind x time, the climb's own offset left out) spreads by that fraction.
    let t_apogee = nominal.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).unwrap().t;
    let at_apogee = before(&nominal, t_apogee);
    let drift = (nominal.summary.landing_position[1] - at_apogee.position[1]).abs();
    let along = study.stats.landing_std[1];
    let want = 0.05 * drift;
    assert!((along / want - 1.0).abs() < 0.15, "{along} vs {want}");
    assert!(study.stats.landing_std[0] < 0.1 * along, "{:?}", study.stats.landing_std);
    // The deployment altitude varies the descent too (the example's chute is on ejection, so give it an altitude).
    input.recovery[0].deploy = Deploy::Altitude(150.0);
    let a = monte_carlo(&input, 40, &Dispersion { deploy_altitude: 30.0, ..Dispersion::default() });
    assert!(a.stats.landing_std[1] > 0.5, "{:?}", a.stats.landing_std);
    // Bodies released under recovery are in the runs.
    let (r, _) = dual_deploy(false);
    let mut input = input_of(&r);
    input.launch.wind_speed = 4.0;
    let b = monte_carlo(&input, 6, &Dispersion { wind_speed: 1.0, canopy_cda: 0.1, ..Dispersion::default() });
    assert!(b.runs.iter().all(|run| run.bodies.len() == 1 && run.bodies[0].0 == "Nose cone"));
}

#[test]
fn the_canopy_spread_of_the_dispersion_is_the_published_one_and_the_runs_carry_their_descent_rates() {
    use bowshock_sim::{canopy_scale, CANOPY_CDA_SIGMA};
    // The shipped spread (derivation: `CANOPY_CDA_SIGMA`): a 90 % interval of the descent speed of -13 % to +22 % of the nominal, Firth's -15 % to +19 % of 15 flights of one canopy.
    assert_eq!(CANOPY_CDA_SIGMA, 0.20);
    let (low, high) = (canopy_scale(CANOPY_CDA_SIGMA, 1.645).powf(-0.5), canopy_scale(CANOPY_CDA_SIGMA, -1.645).powf(-0.5));
    assert!((low - 0.87).abs() < 0.005 && (high - 1.22).abs() < 0.005, "{low} {high}");
    // The factor is floored: no canopy loses more than 70 % of its drag area, however far out the draw.
    assert_eq!(canopy_scale(CANOPY_CDA_SIGMA, -10.0), 0.3);
    // The runs of a study carry the rate under each canopy, which follows the drag area as its inverse square root: a still-air flight, only the canopy dispersed.
    let r = Rocket::from_bytes(EXAMPLE).unwrap();
    let mut input = input_of(&r);
    input.launch.wind_speed = 0.0;
    let nominal = simulate(&input).summary.descent_rates;
    assert_eq!(nominal.len(), 1);
    let study = monte_carlo(&input, 400, &Dispersion { canopy_cda: CANOPY_CDA_SIGMA, ..Dispersion::default() });
    let mut ratios: Vec<f64> = study
        .runs
        .iter()
        .map(|run| {
            assert_eq!(run.descent_rates.len(), 1);
            assert_eq!(run.descent_rates[0].0, nominal[0].0);
            run.descent_rates[0].1 / nominal[0].1
        })
        .collect();
    ratios.sort_by(f64::total_cmp);
    let (p05, p95) = (ratios[19], ratios[379]);
    assert!((p05 - low).abs() < 0.04 && (p95 - high).abs() < 0.06, "{p05} {p95} against {low} {high}");
}

#[test]
fn a_dispersion_run_without_dispersions_lands_where_the_flight_does() {
    // A Monte Carlo run is flown for its summary alone, with long steps through the steady descent (`Fidelity::Summary`): with
    // nothing dispersed it must still be the reported flight, to within 1 m or 0.5 % of the landing distance, 0.1 s of flight time
    // and 0.1 % of apogee, for the rocket and every piece that comes down on its own.
    let (dual, [_, _, _, _, mount]) = dual_deploy(false);
    let mut high = dual.clone();
    let id = high.active_config_id();
    high.set_motor(id, mount, Some(bowshock_model::MotorRef::new("J350W", "AeroTech"))).unwrap();
    let cert = Rocket::from_bytes(EXAMPLE).unwrap();
    let mut cert_altitude = input_of(&cert);
    cert_altitude.recovery[0].deploy = Deploy::Altitude(150.0);
    let two_stage = Rocket::from_bytes(include_bytes!("../../bowshock/assets/examples/two_stage.bowshock")).unwrap();
    let staged = two_stage_dual_deploy();
    let cases = [
        ("cert", input_of(&cert)),
        ("cert, main at 150 m", cert_altitude),
        ("dual deploy", input_of(&dual)),
        ("J350 dual deploy", input_of(&high)),
        ("two stage", input_of(&two_stage)),
        ("two stage, dual deploy in both", input_of(&staged)),
    ];
    for (name, mut input) in cases {
        input.launch.wind_speed = 5.0;
        input.launch.wind_from = 1.0;
        input.launch.angle_from_vertical = 5f64.to_radians();
        let flight = simulate(&input);
        let run = &monte_carlo(&input, 1, &Dispersion::default()).runs[0];
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) <= 1f64.max(0.005 * b[0].hypot(b[1]));
        let s = &flight.summary;
        assert!(near(run.landing, s.landing_position), "{name}: lands at {:?}, the flight at {:?}", run.landing, s.landing_position);
        assert!((run.flight_time - s.flight_time).abs() <= 0.1, "{name}: {} s vs {} s", run.flight_time, s.flight_time);
        assert!((run.apogee / s.apogee - 1.0).abs() <= 1e-3, "{name}: {} m vs {} m", run.apogee, s.apogee);
        assert_eq!(run.bodies.len(), flight.branches.len(), "{name}");
        for ((piece, at), b) in run.bodies.iter().zip(&flight.branches) {
            assert_eq!(piece, &b.name, "{name}");
            assert!(near(*at, b.summary.landing_position), "{name}: {piece} lands at {at:?}, in the flight at {:?}", b.summary.landing_position);
        }
        println!(
            "{name}: landing {:.3} m apart of {:.1} m, flight time {:+.4} s of {:.2} s, apogee {:+.2e}",
            (run.landing[0] - s.landing_position[0]).hypot(run.landing[1] - s.landing_position[1]),
            s.landing.0,
            run.flight_time - s.flight_time,
            s.flight_time,
            run.apogee / s.apogee - 1.0
        );
    }
}

/// A two-stage rocket with dual deploy around an av bay in each stage, no cord on the drogue sides. Sustainer: nose | payload
/// bay (drogue at apogee) | sustainer band (av bay) | sustainer tube (main at 200 m, cord, motor, fins). Booster: booster band
/// (av bay) | booster bay (booster main at apogee) | booster tube (motor, fins).
fn two_stage_dual_deploy() -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = |r: &mut Rocket, i: usize, length: f64, name: &str| {
        let id = r.insert(i, PartKind::BodyTube { length, diameter: 0.0762 }).unwrap();
        r.set_name(id, Some(name.to_string()));
        id
    };
    let band = |r: &mut Rocket, i: usize, name: &str| {
        let id = tube(r, i, 0.025, name);
        let cp = r.attach_internal(id, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
        r.move_internal(cp, id, -0.1375).unwrap();
        r.attach_internal(id, 0.0, InternalKind::MassComponent { mass: 0.15, length: 0.02, diameter: Some(0.03), role: MassRole::Altimeter }).unwrap();
    };
    let named = |r: &mut Rocket, parent: PartId, offset: f64, kind: InternalKind, name: &str| {
        let id = r.attach_internal(parent, offset, kind).unwrap();
        r.set_name(id, Some(name.to_string()));
    };
    let mount = InternalKind::InnerTube { outer_diameter: 0.032, thickness: 0.0015, length: 0.25, motor_mount: true, overhang: 0.0 };
    let fins = RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.00318 };
    let payload = tube(&mut r, 1, 0.6, "Payload bay");
    band(&mut r, 2, "Sustainer band");
    let sustainer = tube(&mut r, 3, 0.8, "Sustainer tube");
    band(&mut r, 4, "Booster band");
    let bay = tube(&mut r, 5, 0.4, "Booster bay");
    let booster = tube(&mut r, 6, 0.6, "Booster tube");
    named(&mut r, payload, 0.4, chute(0.4, DeployEvent::Apogee), "Drogue");
    named(&mut r, sustainer, 0.2, chute(0.9, DeployEvent::Altitude(200.0)), "Main");
    r.attach_internal(sustainer, 0.1, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    named(&mut r, bay, 0.05, chute(0.7, DeployEvent::Apogee), "Booster main");
    let upper = r.attach_internal(sustainer, 0.55, mount.clone()).unwrap();
    let lower = r.attach_internal(booster, 0.35, mount).unwrap();
    r.attach_radial(sustainer, 0.68, 0.0, 3, fins.clone()).unwrap();
    r.attach_radial(booster, 0.48, 0.0, 3, fins).unwrap();
    let id = r.active_config_id();
    for m in [upper, lower] {
        r.set_motor(id, m, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    }
    r
}

#[test]
fn each_stage_comes_apart_at_its_own_joints_and_the_pieces_land_on_their_own() {
    let r = two_stage_dual_deploy();
    assert_eq!(r.stages().len(), 2);
    assert!(r.recovery_issues().iter().all(|i| matches!(i, bowshock_model::RecoveryIssue::FreeFall { .. })), "{:?}", r.recovery_issues());
    let input = windy(input_of(&r));
    let desc = input.descent.as_ref().expect("a staged rocket with devices has a descent");
    let names: Vec<(&str, usize)> = desc.sections.iter().map(|s| (s.name.as_str(), s.stage)).collect();
    assert_eq!(
        names,
        vec![("Nose cone to Payload bay", 1), ("Sustainer band", 1), ("Sustainer tube", 1), ("Booster band", 0), ("Booster bay to Booster tube", 0)]
    );
    assert_eq!(desc.motor_sections, vec![4, 2]);
    let f = simulate(&input);

    // The sustainer: the drogue opens the payload bay | band joint at apogee, untethered, and the main the band | tube joint,
    // tied by its cord: the primary track is the band and the tube under the main.
    let t_drogue = deploy_time(&f, "Drogue");
    let t_main = deploy_time(&f, "Main");
    assert!(t_drogue < t_main);
    assert_eq!(f.summary.body, "Sustainer band to Sustainer tube + Main");
    assert_eq!(f.summary.canopies, vec!["Main".to_string()]);
    assert_eq!(f.trajectory.events.last().map(|e| e.kind.clone()), Some(EventKind::Landing));

    let kinds: Vec<(BranchKind, &str)> = f.branches.iter().map(|b| (b.kind, b.name.as_str())).collect();
    assert_eq!(
        kinds,
        vec![(BranchKind::Stage, "Booster"), (BranchKind::Body, "Booster band"), (BranchKind::Body, "Nose cone to Payload bay + Drogue")],
        "the booster, the piece it let go, then the sustainer's"
    );
    let (booster, band, nose) = (&f.branches[0], &f.branches[1], &f.branches[2]);
    // The booster: its main opens the band | bay joint at its own apogee, untethered: the band tumbles down on its own.
    let t_booster_main = booster.trajectory.events.iter().find(|e| e.kind == EventKind::Deploy("Booster main".to_string())).map(|e| e.t).unwrap();
    assert_eq!(booster.canopies, vec!["Booster main".to_string()]);
    assert!((band.start - t_booster_main).abs() < 1e-9);
    assert!(band.canopies.is_empty());
    assert_eq!(band.summary.descent_rates[0].0, "Tumble");
    // Mass is conserved at the booster's split: the band and the rest add up to the booster.
    let before_split = booster.trajectory.samples.iter().rev().find(|s| s.t < t_booster_main).unwrap().mass;
    assert!((band.summary.landing_mass + booster.summary.landing_mass - before_split).abs() < 1e-6);
    // The sustainer's nose and payload bay come down under the drogue from the moment it opens.
    assert!((nose.start - t_drogue).abs() < 1e-9);
    assert_eq!(nose.canopies, vec!["Drogue".to_string()]);
    assert_eq!(nose.summary.descent_rates[0].0, "Drogue");
    // Every piece lands on its own, somewhere else.
    let spots: Vec<[f64; 2]> = [f.summary.landing_position].into_iter().chain(f.branches.iter().map(|b| b.summary.landing_position)).collect();
    for (i, a) in spots.iter().enumerate() {
        for b in &spots[i + 1..] {
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 1.0, "{spots:?}");
        }
    }
    for b in &f.branches {
        assert_eq!(b.trajectory.events.last().map(|e| e.kind.clone()), Some(EventKind::Landing), "{}", b.name);
    }
}

#[test]
fn a_plugged_motor_never_fires_a_deploy_on_ejection_chute() {
    let build = |delay: f64| {
        let (mut r, [.., mount]) = dual_deploy(true);
        // Both canopies wait for the ejection charge.
        let cfg = r.active_config_id();
        let chutes: Vec<PartId> = r.internals().iter().filter(|p| matches!(p.kind, InternalKind::Parachute { .. })).map(|p| p.id).collect();
        for id in chutes {
            r.set_deployment(cfg, id, Deployment { event: DeployEvent::Ejection, delay: 0.0 }).unwrap();
        }
        r.set_motor_delay(cfg, mount, delay).unwrap();
        simulate(&input_of(&r))
    };
    let deploys = |f: &FlightResult| f.trajectory.events.iter().filter(|e| matches!(e.kind, EventKind::Deploy(_))).count();
    assert!(deploys(&build(8.0)) > 0, "a charge that fires deploys the chutes");
    assert_eq!(deploys(&build(f64::INFINITY)), 0, "a plugged motor has no charge, so nothing deploys on ejection");
}
