//! The descent through the rocket's recovery structure: bodies, tumble drag, mass, the dual-deploy fixture and the bundled example.

use bowshock_model::{DeployEvent, Deployment, InternalKind, MassRole, MaterialId, NoseShape, PartId, PartKind, RadialKind, Rocket};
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
/// (drogue, cord, fins, motor). With `tether_nose` the main bay has a cord; without it the nose comes down on its own.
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
    let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2 }).unwrap();
    r.move_internal(coupler, av_bay, -0.1).unwrap();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_delay(id, mount, 14.0).unwrap();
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
    let (r, [nose, main_bay, _, booster, _]) = dual_deploy(true);
    let input = input_of(&r);
    let desc = input.descent.as_ref().expect("a single-stage rocket with devices has a descent");
    let total: f64 = desc.sections.iter().map(|s| s.mass).sum();
    assert!((total - input.vehicle.stages[0].dry.mass).abs() < 1e-9, "{total} vs {}", input.vehicle.stages[0].dry.mass);
    // Three sections (nose | main + av bays | booster): the booster has the fins.
    assert_eq!(desc.sections.len(), 3);
    let plan = r.recovery_plan();
    assert_eq!(plan.sections[desc.motor_section].parts, vec![booster]);
    let fin = 3.0 * 0.5 * (0.120 + 0.050) * 0.0762;
    let hand = 0.56 * (0.0762 * 0.65) + 1.42 * fin;
    assert!((desc.sections[2].tumble_cda - hand).abs() < 1e-9, "{} vs {hand}", desc.sections[2].tumble_cda);
    assert!((desc.sections[0].tumble_cda - 0.56 * plan.sections[0].profile_area).abs() < 1e-12, "the nose has no fins");
    let _ = (nose, main_bay);
    // The recovery devices: main and drogue, no separator (both are canopies).
    assert_eq!(input.recovery.len(), 2);
    assert_eq!(desc.hangs, vec![Some(1), Some(2)]);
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
fn the_drogue_phase_falls_between_the_tumble_and_the_canopy_alone_and_at_the_steady_rate() {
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
    let hang: f64 = desc.sections.iter().map(|x| bowshock_sim::HANGING_CD * x.frontal_area).sum();
    let (slow, fast) = (terminal(s.mass, s.air_density, tumble_only), terminal(s.mass, s.air_density, drogue.cd_area));
    let rate = -s.vertical_velocity;
    assert!(slow < rate && rate < fast, "{slow} < {rate} < {fast}");
    let steady = terminal(s.mass, s.air_density, drogue.cd_area + hang);
    assert!((rate / steady - 1.0).abs() < 0.03, "{rate} vs {steady}");
    // The recorded descent rate of the phase is that fall.
    let (name, phase) = &f.summary.descent_rates[0];
    assert_eq!(name, "Drogue");
    assert!((phase / rate - 1.0).abs() < 0.02, "{phase} vs {rate}");
}

#[test]
fn under_the_main_the_rocket_falls_at_the_steady_rate_of_the_canopy_and_the_hanging_airframe() {
    let r = Rocket::from_bytes(EXAMPLE).unwrap();
    let input = input_of(&r);
    let desc = input.descent.as_ref().unwrap();
    let f = simulate(&input);
    let hang: f64 = desc.sections.iter().map(|x| bowshock_sim::HANGING_CD * x.frontal_area).sum();
    let s = f.trajectory.samples[f.trajectory.samples.len() - 3];
    let want = terminal(s.mass, s.air_density, input.recovery[0].cd_area + hang);
    assert!((f.summary.ground_hit_velocity / want - 1.0).abs() < 0.02, "{} vs {want}", f.summary.ground_hit_velocity);
}

#[test]
fn a_flight_with_no_hanging_airframe_is_the_flight_of_before() {
    // With no end-on area the descent is exactly the old model: the fade of the airframe drag, the whole mass.
    let r = Rocket::from_bytes(EXAMPLE).unwrap();
    let input = windy(input_of(&r));
    let mut bare = input.clone();
    for s in &mut bare.descent.as_mut().unwrap().sections {
        s.frontal_area = 0.0;
    }
    let (old, same) = (simulate(&SimInput { descent: None, ..input.clone() }), simulate(&bare));
    assert_eq!(old.summary.landing_position, same.summary.landing_position);
    assert_eq!(old.summary.ground_hit_velocity, same.summary.ground_hit_velocity);
    assert_eq!(old.summary.flight_time, same.summary.flight_time);
    assert!(same.branches.is_empty());
    // The deliberate change, the hanging airframe, is small for a chute of this size.
    let new = simulate(&input);
    assert!(new.summary.ground_hit_velocity < old.summary.ground_hit_velocity);
    assert!((new.summary.ground_hit_velocity / old.summary.ground_hit_velocity - 1.0).abs() < 0.02);
    assert!((new.summary.flight_time / old.summary.flight_time - 1.0).abs() < 0.02);
}

#[test]
fn a_separation_with_no_canopy_tumbles_the_whole_rocket_at_apogee() {
    // Drogueless dual deploy: the joint behind the nose separates at apogee with no canopy; the main opens low.
    let (mut r, [nose, main_bay, _, _, _]) = dual_deploy(true);
    let id = r.active_config_id();
    let _ = id;
    // Take the drogue off and let the booster joint separate at apogee instead.
    let drogue = r.internals().iter().find(|p| p.display_name() == "Drogue").map(|p| p.id).unwrap();
    r.remove_internal(drogue);
    assert!(r.set_joint_separation(main_bay, Some(DeployEvent::Apogee)) || r.joint_separation(main_bay).is_some());
    let _ = nose;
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
    // Only the canopy varies: the apogee does not, and the landing spreads along the wind (it blows towards the south).
    assert!(study.stats.apogee_std < 1e-6, "{}", study.stats.apogee_std);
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
