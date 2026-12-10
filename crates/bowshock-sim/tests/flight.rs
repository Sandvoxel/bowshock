//! Integration tests: full flights of an H128W-class rocket.

use bowshock_sim::*;

/// Approximate Aerotech H128W: 176 N s, ~1.4 s burn (hand table), 38 mm x 0.2 m, 0.115 kg propellant.
fn h128() -> ThrustCurve {
    ThrustCurve {
        points: vec![(0.0, 0.0), (0.04, 190.0), (0.1, 170.0), (0.3, 140.0), (0.7, 125.0), (1.1, 105.0), (1.35, 60.0), (1.45, 0.0)],
        propellant_mass: 0.105,
        total_mass: 0.230,
        length: 0.205,
        diameter: 0.038,
        nozzle_diameter: None,
    }
}

fn rocket() -> Vehicle {
    let r = 0.038;
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![
            BodySegment {
                station: 0.0,
                length: 0.30,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(NoseShape::TangentOgive),
                tip_radius: 0.0,
                roughness: 30e-6,
                aft_bore_radius: 0.0,
            },
            BodySegment {
                station: 0.30,
                length: 0.80,
                fore_radius: r,
                aft_radius: r,
                kind: BodyKind::Tube,
                tip_radius: 0.0,
                roughness: 30e-6,
                aft_bore_radius: 0.0,
            },
        ],
        tube_fins: vec![],
        fin_sets: vec![FinSet {
            count: 4,
            station: 0.93,
            body_radius: r,
            root_chord: 0.17,
            tip_chord: 0.07,
            span: 0.10,
            sweep: 0.09,
            thickness: 0.003,
            cross_section: FinCrossSection::Rounded,
            cant: 0.0,
            roughness: 30e-6,
            planform: FinPlanform::Trapezoidal,
            angles: Vec::new(),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
        }],
        protuberances: vec![Protuberance::RailButton { station: 0.8, height: 0.008, diameter: 0.009 }],
        stages: vec![StageMass {
            // Airframe without motor: 1.3 kg total at pad with the motor (0.23 kg).
            dry: MassProps { mass: 1.07, cg: 0.62, i_long: 0.1, i_rot: 0.0008 },
            fore_station: 0.0,
            aft_station: 1.10,
            motor: Some(StageMotor {
                curve: h128(),
                mount_aft_station: 1.10,
                ignition: Timing::LAUNCH,
                ejection_delay: Some(9.0),
                tilt_lockout: None,
                lateral_r2: 0.0,
            }),
            separation: Timing::BURNOUT,
        }],
        labels: Default::default(),
    }
}

fn input() -> SimInput {
    let launch = Launch { rail_length: 1.5, wind_speed: 2.0, wind_from: 1.0, ..Launch::default() };
    let recovery = vec![RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 0.9, deploy: Deploy::Ejection, delay: 0.0 }];
    SimInput::new(rocket(), launch, recovery)
}

#[test]
fn the_wind_profile_interpolates_between_levels_and_holds_above() {
    let west = 270f64.to_radians();
    let launch = Launch { wind_speed: 2.0, wind_from: west, wind_levels: vec![WindPoint { altitude: 1000.0, speed: 20.0, from: west }], ..Launch::default() };
    // A wind from the west blows east: +x.
    let at = |h: f64| launch.wind_at(h);
    assert!((at(500.0)[0] - 11.0).abs() < 1e-9 && at(500.0)[1].abs() < 1e-9, "{:?}", at(500.0));
    assert!((at(2000.0)[0] - 20.0).abs() < 1e-9);
    assert!((at(0.0)[0] - 2.0).abs() < 1e-9);
    // No levels: the same wind everywhere.
    let flat = Launch { wind_speed: 2.0, wind_from: west, ..Launch::default() };
    assert_eq!(flat.wind_at(0.0), flat.wind_at(5000.0));
}

#[test]
fn the_rotating_earth_moves_the_landing_and_gravity_follows_latitude() {
    assert!(normal_gravity(std::f64::consts::FRAC_PI_2) > normal_gravity(0.0));
    assert!((normal_gravity(0.0) - 9.7803253359).abs() < 1e-9);
    let fly = |latitude: Option<f64>| {
        let launch = Launch { rail_length: 1.5, latitude, ..Launch::default() };
        let rec = vec![RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 0.9, deploy: Deploy::Ejection, delay: 0.0 }];
        let mut input = SimInput::new(rocket(), launch, rec);
        input.model = FlightModel::PointMass;
        simulate(&input).summary.landing_position
    };
    let (flat, turning) = (fly(None), fly(Some(45f64.to_radians())));
    assert!(turning.iter().all(|x| x.is_finite()));
    let moved = (turning[0] - flat[0]).hypot(turning[1] - flat[1]);
    assert!(moved > 0.01, "the landing moved {moved} m");
}

#[test]
fn an_air_start_begins_at_its_altitude_and_speed() {
    let launch = Launch { air_start: Some((1000.0, 100.0)), ..Launch::default() };
    let r = simulate(&SimInput::new(rocket(), launch, vec![]));
    let first = &r.trajectory.samples[0];
    assert!((first.altitude - 1000.0).abs() < 1e-9 && (first.speed - 100.0).abs() < 1e-9, "{} m at {} m/s", first.altitude, first.speed);
    assert!(r.summary.apogee > 1000.0);
    assert_eq!(r.summary.rail_exit_velocity, 100.0);
    let rail_exit = r.trajectory.events.iter().find(|e| e.kind == EventKind::RailExit).unwrap();
    assert_eq!((rail_exit.t, rail_exit.altitude), (0.0, 1000.0));
}

#[test]
fn h128_flight_is_plausible_and_ordered() {
    let h = h128();
    assert!((h.total_impulse() - 176.0).abs() < 12.0, "impulse {}", h.total_impulse());
    let r = simulate(&input());
    let s = &r.summary;
    assert!((400.0..800.0).contains(&s.apogee), "apogee {}", s.apogee);
    assert!(s.max_velocity > 60.0 && s.max_velocity < 250.0, "vmax {}", s.max_velocity);
    assert!(s.rail_exit_velocity > 15.0, "rail exit {}", s.rail_exit_velocity);
    assert!(s.stability_off_rail_cal > 1.0 && s.stability_off_rail_cal < 5.0, "margin {}", s.stability_off_rail_cal);
    assert!(s.optimum_delay > 4.0 && s.optimum_delay < 12.0, "delay {}", s.optimum_delay);
    assert!(s.ground_hit_velocity < 10.0 && s.ground_hit_velocity > 2.0, "hit {}", s.ground_hit_velocity);
    assert_eq!(s.descent_rates.len(), 1);

    let ev = &r.trajectory.events;
    let order: Vec<&EventKind> = ev.iter().map(|e| &e.kind).collect();
    let pos = |k: &EventKind| order.iter().position(|x| *x == k).unwrap_or_else(|| panic!("missing {k:?} in {order:?}"));
    let (i_ign, i_rail, i_bo, i_ap, i_land) =
        (pos(&EventKind::Ignition), pos(&EventKind::RailExit), pos(&EventKind::Burnout), pos(&EventKind::Apogee), pos(&EventKind::Landing));
    let i_dep = pos(&EventKind::Deploy("Main".into()));
    assert!(i_ign < i_rail && i_rail < i_bo && i_bo < i_ap && i_ap < i_dep && i_dep < i_land, "{order:?}");
    assert!(ev.windows(2).all(|w| w[0].t <= w[1].t + 1e-9));
    // Ejection at burnout + 9 s, after the ballistic apogee (~8 s after burnout).
    let burnout = ev[i_bo].t;
    assert!((ev[i_dep].t - (burnout + 9.0)).abs() < 1e-6);
    // Flight really ends at the ground.
    assert!(ev[i_land].altitude.abs() < 1e-9);

    let n = r.trajectory.samples.len();
    assert!(n > 200 && n <= 2300, "{n} samples");
    assert!(r.trajectory.samples.windows(2).all(|w| w[0].t < w[1].t));
    // Wind from direction 1 rad (NNE-ish) pushes the rocket downwind (south-west).
    assert!(s.landing.0 > 5.0);
}

/// A motor's thrust is `mdot v_e + (p_e - p_amb) A_e`: a curve measured at sea level gains `(p_sl - p_amb) A_e` in thinner air, so the same motor with a wider nozzle exit
/// climbs higher (Sutton and Biblarz, eq. 2-14). Nothing changes at the curve's own pressure.
#[test]
fn a_wider_nozzle_exit_gains_more_thrust_as_the_air_thins() {
    let fly = |d: f64| {
        let mut v = rocket();
        v.stages[0].motor.as_mut().unwrap().curve.nozzle_diameter = Some(d);
        let launch = Launch { rail_length: 1.5, wind_speed: 0.0, ..Launch::default() };
        simulate(&SimInput::new(v, launch, vec![])).summary.apogee
    };
    let (tiny, wide) = (fly(0.001), fly(0.030));
    // 0.03 m: 7e-4 m^2 of exit, 0-3 kPa less pressure over the 1.4 s burn below 200 m: about 1 N of a 150 N motor, 1.7 m of 514
    assert!(wide > tiny + 0.5 && wide < tiny + 10.0, "{tiny} -> {wide}");
}

#[test]
fn the_summary_flight_matches_the_full_flights_numbers() {
    let input = input();
    let full = simulate(&input).summary;
    let quick = simulate_summary(&input);
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-4 * b.abs().max(1.0);
    assert!(close(quick.apogee, full.apogee), "apogee {} vs {}", quick.apogee, full.apogee);
    assert!(close(quick.max_velocity, full.max_velocity));
    assert!(close(quick.rail_exit_velocity, full.rail_exit_velocity));
    assert!(close(quick.stability_off_rail_cal, full.stability_off_rail_cal));
    assert!(close(quick.optimum_delay, full.optimum_delay));
}

#[test]
fn runs_fast() {
    let inp = input();
    let t0 = std::time::Instant::now();
    let _ = simulate(&inp);
    let dt = t0.elapsed();
    // 50 ms in release; generous in debug builds.
    let limit = if cfg!(debug_assertions) { 2000 } else { 50 };
    assert!(dt.as_millis() < limit, "took {dt:?}");
}

#[test]
fn no_wind_vertical_flight_lands_near_pad() {
    let mut inp = input();
    inp.launch.wind_speed = 0.0;
    let r = simulate(&inp);
    assert!(r.summary.landing.0 < 1.0, "{:?}", r.summary.landing);
}

#[test]
fn heavier_rocket_flies_lower() {
    let mut inp = input();
    inp.launch.wind_speed = 0.0;
    let base = simulate(&inp).summary.apogee;
    inp.vehicle.stages[0].dry.mass += 0.5;
    let heavy = simulate(&inp).summary.apogee;
    assert!(heavy < base, "{heavy} vs {base}");
}

#[test]
fn drogue_then_main() {
    let mut inp = input();
    inp.recovery = vec![
        RecoveryDevice { name: "Drogue".into(), stage: 0, cd_area: 0.1, deploy: Deploy::Apogee, delay: 1.0 },
        RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 1.2, deploy: Deploy::Altitude(150.0), delay: 0.0 },
    ];
    let r = simulate(&inp);
    let s = &r.summary;
    assert_eq!(s.descent_rates.len(), 2);
    assert!(s.descent_rates[0].1 > s.descent_rates[1].1);
    let names: Vec<_> =
        r.trajectory.events.iter().filter_map(|e| if let EventKind::Deploy(n) = &e.kind { Some((n.clone(), e.altitude)) } else { None }).collect();
    assert_eq!(names[0].0, "Drogue");
    assert_eq!(names[1].0, "Main");
    assert!(names[1].1 <= 150.0 && names[1].1 > 140.0, "{names:?}");
}

/// The two-stage example: the H128 booster below the H128 sustainer; `ignition` and `separation` are the sustainer's ignition and
/// the booster's separation.
fn two_stage(ignition: Timing, separation: Timing) -> Vehicle {
    let mut v = rocket();
    let booster = StageMass {
        dry: MassProps { mass: 0.4, cg: 1.3, i_long: 0.01, i_rot: 0.0003 },
        fore_station: 1.10,
        aft_station: 1.50,
        motor: Some(StageMotor { curve: h128(), mount_aft_station: 1.50, ignition: Timing::LAUNCH, ejection_delay: None, tilt_lockout: None, lateral_r2: 0.0 }),
        separation,
    };
    let mut sustainer = v.stages[0].clone();
    sustainer.motor.as_mut().unwrap().ignition = ignition;
    sustainer.motor.as_mut().unwrap().ejection_delay = Some(6.0);
    v.stages = vec![booster, sustainer];
    v.body.push(BodySegment {
        station: 1.10,
        length: 0.4,
        fore_radius: 0.038,
        aft_radius: 0.038,
        kind: BodyKind::Tube,
        tip_radius: 0.0,
        roughness: 30e-6,
        aft_bore_radius: 0.0,
    });
    v
}

fn fly_two_stage(ignition: Timing, separation: Timing) -> FlightResult {
    let launch = Launch { rail_length: 2.0, ..Launch::default() };
    let rec = vec![RecoveryDevice { name: "Main".into(), stage: 1, cd_area: 0.9, deploy: Deploy::Ejection, delay: 0.0 }];
    simulate(&SimInput::new(two_stage(ignition, separation), launch, rec))
}

/// `(time, altitude)` of the event of `kind` for `stage`.
fn event_of(r: &FlightResult, kind: EventKind, stage: usize) -> (f64, f64) {
    let e = r.trajectory.events.iter().find(|e| e.kind == kind && e.stage == Some(stage)).unwrap_or_else(|| panic!("no {kind:?} of stage {stage}"));
    (e.t, e.altitude)
}

#[test]
fn two_stage_separates_and_sustainer_flies_higher_than_booster_alone() {
    // Booster at launch, sustainer after a 1 s coast.
    let r = fly_two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT);
    let kinds: Vec<_> = r.trajectory.events.iter().map(|e| e.kind.clone()).collect();
    assert!(kinds.contains(&EventKind::Separation), "{kinds:?}");
    assert_eq!(kinds.iter().filter(|k| **k == EventKind::Ignition).count(), 2);
    assert!(r.summary.apogee > 600.0, "{}", r.summary.apogee);
}

#[test]
fn burnout_triggers_separate_at_burnout_and_ignite_a_delay_later() {
    let r = fly_two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT);
    let burnout = event_of(&r, EventKind::Burnout, 0).0;
    assert!((event_of(&r, EventKind::Separation, 0).0 - burnout).abs() < 0.02, "separation at burnout");
    assert!((event_of(&r, EventKind::Ignition, 1).0 - (burnout + 1.0)).abs() < 0.02, "sustainer lights 1 s after the booster burns out");
}

#[test]
fn separation_trigger_lights_the_upper_stage_after_the_separation_not_the_burnout() {
    // Separation 0.25 s after burnout, then ignition 0.5 s after that: separation and ignition are different instants.
    let r = fly_two_stage(Timing::new(Trigger::Separation, 0.5), Timing::new(Trigger::Burnout, 0.25));
    let burnout = event_of(&r, EventKind::Burnout, 0).0;
    let (sep, ign) = (event_of(&r, EventKind::Separation, 0).0, event_of(&r, EventKind::Ignition, 1).0);
    assert!((sep - (burnout + 0.25)).abs() < 0.02, "sep {sep} burnout {burnout}");
    assert!((ign - (sep + 0.5)).abs() < 0.02, "ign {ign} sep {sep}");
}

#[test]
fn a_tilt_lockout_holds_off_the_upper_stage_of_a_leaning_rocket() {
    let mut v = two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT);
    v.stages[1].motor.as_mut().unwrap().tilt_lockout = Some(20f64.to_radians());
    let launch = Launch { rail_length: 2.0, angle_from_vertical: 30f64.to_radians(), ..Launch::default() };
    let mut input = SimInput::new(v.clone(), launch.clone(), vec![]);
    input.model = FlightModel::PointMass;
    let r = simulate(&input);
    let inhibited = r.trajectory.events.iter().find(|e| e.kind == EventKind::IgnitionInhibited).expect("the sustainer is held off");
    assert_eq!(inhibited.stage, Some(1));
    assert!(!r.trajectory.events.iter().any(|e| e.kind == EventKind::Ignition && e.stage == Some(1)));
    let burnout0 = event_of(&r, EventKind::Burnout, 0).0;
    assert!(r.trajectory.samples.iter().filter(|s| s.t > burnout0 + 0.01).all(|s| s.thrust == 0.0), "no upper motor burns");
    // Upright, the same lockout lets it light.
    let upright = SimInput::new(v, Launch { angle_from_vertical: 0.0, ..launch }, vec![]);
    assert!(simulate(&upright).trajectory.events.iter().any(|e| e.kind == EventKind::Ignition && e.stage == Some(1)));
}

#[test]
fn a_speed_deployment_waits_for_apogee_and_the_slow_descent() {
    let rec = vec![RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 0.9, deploy: Deploy::SpeedBelow(20.0), delay: 0.0 }];
    let r = simulate(&SimInput::new(rocket(), Launch { rail_length: 1.5, ..Launch::default() }, rec));
    let apogee = r.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).unwrap().t;
    let deploy = r.trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Deploy(_))).expect("deploys").t;
    assert!(deploy >= apogee, "after apogee: {deploy} vs {apogee}");
    let at = r.trajectory.samples.iter().find(|s| s.t >= deploy - 1e-9).unwrap();
    assert!(at.air_speed < 20.5, "deployed at {} m/s", at.air_speed);
}

#[test]
fn time_from_launch_triggers_fire_at_those_times() {
    let r = fly_two_stage(Timing::new(Trigger::Launch, 5.0), Timing::new(Trigger::Launch, 4.0));
    assert!((event_of(&r, EventKind::Separation, 0).0 - 4.0).abs() < 0.02);
    assert!((event_of(&r, EventKind::Ignition, 1).0 - 5.0).abs() < 0.02);
    // The booster burned out before it was separated.
    assert!(event_of(&r, EventKind::Burnout, 0).0 < 4.0);
}

#[test]
fn a_stage_dropped_before_its_burnout_never_burns_out() {
    let r = fly_two_stage(Timing::new(Trigger::Separation, 0.0), Timing::new(Trigger::Launch, 0.5));
    assert!(!r.trajectory.events.iter().any(|e| e.kind == EventKind::Burnout && e.stage == Some(0)));
    assert!((event_of(&r, EventKind::Separation, 0).0 - 0.5).abs() < 0.02);
}

#[test]
fn altitude_triggers_fire_climbing_through_the_altitude() {
    // Separate on the way up through 150 m, light the sustainer 0.5 s after climbing through 200 m.
    let r = fly_two_stage(Timing::new(Trigger::Altitude(200.0), 0.5), Timing::new(Trigger::Altitude(150.0), 0.0));
    let (t_sep, h_sep) = event_of(&r, EventKind::Separation, 0);
    assert!((150.0..160.0).contains(&h_sep), "separated at {h_sep} m");
    let (t_ign, _) = event_of(&r, EventKind::Ignition, 1);
    // The ignition is 0.5 s after the rocket crossed 200 m: find that crossing in the samples.
    let crossing = r.trajectory.samples.iter().find(|s| s.altitude >= 200.0 && s.t > t_sep).expect("the rocket climbs through 200 m").t;
    assert!(t_ign > crossing && t_ign - crossing < 0.6, "ignition {t_ign}, crossing {crossing}");
    assert!(r.summary.apogee > 600.0);
}

#[test]
fn an_altitude_never_reached_never_fires() {
    let r = fly_two_stage(Timing::new(Trigger::Separation, 0.0), Timing::new(Trigger::Altitude(50_000.0), 0.0));
    assert!(!r.trajectory.events.iter().any(|e| matches!(e.kind, EventKind::Separation)));
    // The sustainer never lights either: it waits for a separation that never comes.
    assert!(!r.trajectory.events.iter().any(|e| e.kind == EventKind::Ignition && e.stage == Some(1)));
}

#[test]
fn the_static_timeline_and_the_flight_agree() {
    let tl = Timeline::of(&two_stage(Timing::new(Trigger::Separation, 0.5), Timing::new(Trigger::Burnout, 0.25)));
    let r = fly_two_stage(Timing::new(Trigger::Separation, 0.5), Timing::new(Trigger::Burnout, 0.25));
    for (kind, stage, time) in [
        (EventKind::Burnout, 0, tl.burnout[0]),
        (EventKind::Separation, 0, tl.separation[0]),
        (EventKind::Ignition, 1, tl.ignition[1]),
        (EventKind::Burnout, 1, tl.burnout[1]),
    ] {
        let flown = event_of(&r, kind.clone(), stage).0;
        assert!((flown - time.unwrap()).abs() < 0.02, "{kind:?} {stage}: flown {flown}, timeline {time:?}");
    }
    // Altitude triggers are unknown to the static timeline and resolved from a flight by `staging_times`.
    let alt = two_stage(Timing::new(Trigger::Separation, 0.0), Timing::new(Trigger::Altitude(150.0), 0.0));
    assert_eq!(Timeline::of(&alt).separation[0], None);
    let resolved = staging_times(&SimInput::new(alt, Launch { rail_length: 2.0, ..Launch::default() }, vec![]));
    let t_sep = resolved.separation[0].expect("resolved by a flight");
    assert!(resolved.ignition[1].is_some_and(|t| (t - t_sep).abs() < 1e-9));
}

#[test]
fn deployment_after_launch_fires_that_many_seconds_in() {
    let rec = vec![RecoveryDevice { name: "Drogue".into(), stage: 0, cd_area: 0.1, deploy: Deploy::Launch, delay: 3.0 }];
    let r = simulate(&SimInput::new(rocket(), Launch { rail_length: 1.5, ..Launch::default() }, rec));
    let e = r.trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Deploy(_))).expect("deploys");
    assert!((e.t - 3.0).abs() < 0.02, "deployed at {}", e.t);
}

#[test]
fn monte_carlo_is_reproducible_and_spreads() {
    let inp = input();
    let sigma = Dispersion {
        wind_speed: 1.0,
        wind_dir: 0.3,
        launch_angle: 0.02,
        thrust_scale: 0.03,
        thrust_bias: 0.0,
        cd_scale: 0.05,
        mass: 0.02,
        canopy_cda: 0.1,
        deploy_altitude: 10.0,
        aero_model_form: 0.0,
    };
    let a = monte_carlo(&inp, 24, &sigma);
    let b = monte_carlo(&inp, 24, &sigma);
    assert_eq!(a, b);
    assert_eq!(a.runs.len(), 24);
    assert!(a.stats.apogee_std > 1.0 && a.stats.ellipse_major > 1.0, "{:?}", a.stats);
}

#[test]
fn the_thrust_bias_moves_the_centre_of_the_thrust_draw_and_nothing_else() {
    let inp = input();
    let base = Dispersion { thrust_scale: 0.03, mass: 0.02, ..Dispersion::default() };
    let centred = monte_carlo(&inp, 24, &base);
    assert_eq!(centred, monte_carlo(&inp, 24, &Dispersion { thrust_bias: 0.0, ..base }));
    let low = monte_carlo(&inp, 24, &Dispersion { thrust_bias: bowshock_sim::DELIVERED_IMPULSE_BIAS, ..base });
    // Common random numbers: every run flies the same draws with 2.7 % less thrust, so each is lower, by a few percent.
    assert!(low.runs.iter().zip(&centred.runs).all(|(l, c)| l.apogee < c.apogee && l.apogee > 0.9 * c.apogee));
    // No spread and no bias is the nominal flight; the bias alone is one flight at 0.973 of the thrust.
    let nominal = simulate(&inp).summary.apogee;
    let only = monte_carlo(&inp, 2, &Dispersion { thrust_bias: bowshock_sim::DELIVERED_IMPULSE_BIAS, ..Dispersion::default() });
    assert!(only.runs.iter().all(|r| r.apogee < nominal && r.apogee > 0.9 * nominal), "{nominal} {:?}", only.runs);
}

#[test]
fn canopy_inflation_limits_opening_shock() {
    let mut inp = input();
    inp.launch.wind_speed = 0.0;
    inp.recovery = vec![
        RecoveryDevice { name: "Drogue".into(), stage: 0, cd_area: 0.1, deploy: Deploy::Apogee, delay: 0.0 },
        RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 1.2, deploy: Deploy::Altitude(150.0), delay: 0.0 },
    ];
    let r = simulate(&inp);
    let t_first = r.trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Deploy(_))).unwrap().t;
    let peak_g = r.trajectory.samples.iter().filter(|s| s.t >= t_first).map(|s| s.acceleration).fold(0.0, f64::max) / G0;
    assert!(peak_g < 20.0, "opening shock {peak_g} g");
    // The canopy takes a finite time to fill: speed right after the main deploys is still near the drogue rate.
    let t_main = r.trajectory.events.iter().find(|e| e.kind == EventKind::Deploy("Main".into())).unwrap().t;
    let v = |t: f64| r.trajectory.samples.iter().min_by(|a, b| (a.t - t).abs().total_cmp(&(b.t - t).abs())).unwrap().vertical_velocity.abs();
    assert!(v(t_main + 0.1) > 0.9 * v(t_main), "no inflation delay");
    println!("peak opening shock {peak_g:.2} g");
}

/// A calm flight (no wind, no gusts) of the H128W-class rocket, so air-relative and ground-relative values coincide.
fn calm() -> FlightResult {
    let mut inp = input();
    inp.launch.wind_speed = 0.0;
    inp.launch.turbulence = Turbulence::Off;
    simulate(&inp)
}

#[test]
fn samples_carry_consistent_kinematic_and_atmosphere_channels() {
    let inp = input();
    let site = inp.launch.site_altitude;
    let r = calm();
    let samples = &r.trajectory.samples;
    for s in samples {
        assert!((s.altitude_msl - (site + s.altitude)).abs() < 1e-9);
        assert!((s.ground_distance - s.position[0].hypot(s.position[1])).abs() < 1e-9);
        assert!((s.horizontal_velocity - s.velocity[0].hypot(s.velocity[1])).abs() < 1e-9);
        // Calm air: the air-relative speed is the ground speed and the wind is zero.
        assert!((s.air_speed - s.speed).abs() < 1e-9 && s.wind_speed == 0.0);
        assert!((s.mach - s.air_speed / s.speed_of_sound).abs() < 1e-9);
        assert!((s.dynamic_pressure - 0.5 * s.air_density * s.air_speed * s.air_speed).abs() < 1e-6 * s.dynamic_pressure.max(1.0));
        // Ideal gas: p = rho R T for dry air.
        assert!((s.air_pressure - s.air_density * 287.05 * s.air_temperature).abs() < 0.01 * s.air_pressure);
        assert!((-std::f64::consts::FRAC_PI_2 - 1e-9..=std::f64::consts::FRAC_PI_2 + 1e-9).contains(&s.flight_path_angle));
    }
    // ISA at a 120 m site on a 15 degC day: a = sqrt(1.4 R T) ~ 340 m/s, rho ~ 1.2 kg/m^3.
    let first = samples.first().unwrap();
    assert!((first.speed_of_sound - 340.3).abs() < 1.0, "{}", first.speed_of_sound);
    assert!((first.air_density - 1.21).abs() < 0.03, "{}", first.air_density);
    // Climbing at the start, descending at the end, and the angle always has the sign of the vertical velocity.
    assert!(samples[20].flight_path_angle > 1.4 && samples.last().unwrap().flight_path_angle < -1.4);
    assert!(samples.iter().filter(|s| s.vertical_velocity.abs() > 1e-6).all(|s| s.flight_path_angle.signum() == s.vertical_velocity.signum()));
}

#[test]
fn samples_carry_consistent_drag_mass_and_balance_channels() {
    let inp = input();
    let r = calm();
    let samples = &r.trajectory.samples;
    let d_ref = inp.vehicle.reference_diameter;
    for s in samples {
        let parts = s.cd_friction + s.cd_pressure + s.cd_base + s.cd_fins + s.cd_protuberances;
        assert!((s.cd - parts).abs() < 1e-9, "Cd build-up does not add up at t = {}", s.t);
        assert!((s.stability_margin - (s.cp - s.cg) / d_ref).abs() < 1e-9);
        assert!((s.cd_recovery - s.recovery_cd_area / inp.vehicle.reference_area()).abs() < 1e-12);
        // F = q Cd A (the deployed devices and the airframe share one reference area in this model).
        if s.dynamic_pressure > 1.0 {
            assert!((s.drag - s.dynamic_pressure * (s.cd + s.cd_recovery) * inp.vehicle.reference_area()).abs() < 1e-6 * s.drag.max(1.0), "t = {}", s.t);
        }
    }
    // A slender rocket at low Mach: Cd of order 0.3 to 0.9 with the motor lit.
    let cruise = samples.iter().find(|s| s.t > 1.0 && s.mach > 0.2).unwrap();
    assert!((0.3..1.0).contains(&cruise.cd), "Cd {}", cruise.cd);
    // The propellant burns out and the mass drops by exactly that much; nothing else leaves the rocket.
    let (start, end) = (samples.first().unwrap(), samples.last().unwrap());
    assert!((start.propellant_mass - 0.105).abs() < 1e-9 && end.propellant_mass < 1e-9);
    assert!(((start.mass - end.mass) - 0.105).abs() < 1e-6, "{} -> {}", start.mass, end.mass);
    // Stable at the pad (CP aft of CG), and the CG moves forward as the propellant burns.
    assert!(start.stability_margin > 1.0 && end.cg < start.cg);
    // Thrust only while burning; the recovery drag area is zero until the canopy opens and full at the end.
    assert!(start.thrust < 1.0 && end.thrust == 0.0 && samples.iter().any(|s| s.thrust > 100.0));
    assert_eq!(start.recovery_cd_area, 0.0);
    assert!((end.recovery_cd_area - 0.9).abs() < 1e-9, "{}", end.recovery_cd_area);
    // Reynolds number of a 1.1 m rocket at ~100 m/s: rho v L / mu ~ 7e6 (sanity range).
    let fast = samples.iter().max_by(|a, b| a.air_speed.total_cmp(&b.air_speed)).unwrap();
    assert!((1e6..2e7).contains(&fast.reynolds), "Re {}", fast.reynolds);
}

#[test]
fn wind_and_angle_of_attack_channels_follow_the_launch_conditions() {
    let r = simulate(&input());
    // Mean wind 2 m/s plus Low-turbulence gusts (5 %): always near 2.
    assert!(r.trajectory.samples.iter().all(|s| (1.0..3.0).contains(&s.wind_speed)));
    // The rigid-body model flies a real angle of attack: the crosswind and the gusts push it off the relative wind, but the
    // rocket is stable, so once it has weathercocked it stays within a few degrees under thrust (the point-mass model weathercocks
    // perfectly and has none).
    let exit = r.trajectory.events.iter().find(|e| e.kind == EventKind::RailExit).unwrap().t;
    let boost: Vec<&Sample> = r.trajectory.samples.iter().filter(|s| s.t > exit + 1.0 && s.t < 1.4 && s.air_speed > 1.0).collect();
    assert!(!boost.is_empty() && boost.iter().all(|s| s.angle_of_attack < 3f64.to_radians()));
    let mut point = input();
    point.model = FlightModel::PointMass;
    let p = simulate(&point);
    assert!(p.trajectory.samples.iter().filter(|s| s.t > exit + 0.1 && s.air_speed > 1.0).all(|s| s.angle_of_attack < 1e-6));
}

// ---- CFD drag table ----

const TABLE_ALT: f64 = 1000.0;

fn re_tab(mach: f64) -> f64 {
    let a = Atmosphere::standard().at_msl(TABLE_ALT);
    mach * a.speed_of_sound * a.density / a.viscosity
}

/// A table that is the build-up scaled by `k`, at the nodes, with distinct parts.
fn table_from_buildup(aero: &Aero, k: f64) -> DragTable {
    let points = [0.3, 0.6, 0.9, 1.2, 2.0]
        .iter()
        .map(|&m| {
            let d = aero.drag(m, re_tab(m), None);
            DragTablePoint { mach: m, friction: k * d.friction, pressure: k * d.pressure, base: k * d.base, fins: k * d.fins, other: k * d.protuberances }
        })
        .collect();
    DragTable { points, altitude: TABLE_ALT, power_on: Vec::new() }
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-12, "{a} vs {b}");
}

#[test]
fn a_table_node_at_its_own_reynolds_number_is_returned_as_is() {
    let plain = Aero::new(&input().vehicle);
    let mut table = table_from_buildup(&plain, 1.0);
    for (i, p) in table.points.iter_mut().enumerate() {
        let f = 1.0 + 0.1 * i as f64;
        p.friction *= f;
        p.pressure *= f + 0.05;
        p.base *= f + 0.1;
        p.fins += 0.01;
        p.other += 0.02;
    }
    let aero = plain.clone().with_table(table.clone());
    for p in &table.points {
        let d = aero.drag(p.mach, re_tab(p.mach), None);
        close(d.friction, p.friction);
        close(d.pressure, p.pressure);
        close(d.base, p.base);
        close(d.fins, p.fins);
        close(d.protuberances, p.other);
        close(d.total, p.friction + p.pressure + p.base + p.fins + p.other);
    }
}

#[test]
fn motor_on_scales_only_the_table_base_by_the_buildup_ratio() {
    let plain = Aero::new(&input().vehicle);
    let table = table_from_buildup(&plain, 1.2);
    let aero = plain.clone().with_table(table.clone());
    let m = 0.6;
    let (off, on) = (aero.drag(m, re_tab(m), None), aero.drag(m, re_tab(m), burn()));
    let (b_off, b_on) = (plain.drag(m, re_tab(m), None), plain.drag(m, re_tab(m), burn()));
    assert!(b_on.base < b_off.base);
    close(on.base, off.base * b_on.base / b_off.base);
    close(on.friction, off.friction);
    close(on.pressure, off.pressure);
    close(on.fins, off.fins);
    close(on.protuberances, off.protuberances);
}

#[test]
fn a_solved_jet_replaces_the_exit_area_correction_of_the_motor_on_base() {
    use bowshock_sim::PowerRatio;
    let plain = Aero::new(&input().vehicle);
    let mut table = table_from_buildup(&plain, 1.2);
    let ratio = |mach: f64, base: f64| PowerRatio { mach, friction: 1.0, pressure: 1.05, base };
    table.power_on = vec![ratio(0.6, 0.4), ratio(1.2, 0.8)];
    let aero = plain.clone().with_table(table.clone());
    // at a node: the table's part times the jet's effect, the exit area is not taken out again
    let m = 0.6;
    let (off, on) = (aero.drag(m, re_tab(m), None), aero.drag(m, re_tab(m), burn()));
    close(on.base, 0.4 * off.base);
    close(on.pressure, 1.05 * off.pressure);
    close(on.fins, off.fins);
    close(on.friction, off.friction);
    // between the nodes the effect is linear, beyond them the end node's is held
    let m = 0.9;
    let (off, on) = (aero.drag(m, re_tab(m), None), aero.drag(m, re_tab(m), burn()));
    close(on.base, 0.6 * off.base);
    let (off, on) = (aero.drag(2.0, re_tab(2.0), None), aero.drag(2.0, re_tab(2.0), burn()));
    close(on.base, 0.8 * off.base);
    let (off, on) = (aero.drag(0.3, re_tab(0.3), None), aero.drag(0.3, re_tab(0.3), burn()));
    close(on.base, 0.4 * off.base);
    // the motor off flies the table as it is
    let a = plain.clone().with_table(table_from_buildup(&plain, 1.2));
    close(aero.drag(0.9, re_tab(0.9), None).total, a.drag(0.9, re_tab(0.9), None).total);
}

#[test]
fn reynolds_number_changes_friction_exactly_as_the_buildup() {
    let plain = Aero::new(&input().vehicle);
    let aero = plain.clone().with_table(table_from_buildup(&plain, 1.2));
    let m = 0.9;
    let hi = 3.0 * re_tab(m);
    let (a, b) = (aero.drag(m, re_tab(m), None), aero.drag(m, hi, None));
    close(b.friction - a.friction, plain.drag(m, hi, None).friction - plain.drag(m, re_tab(m), None).friction);
}

#[test]
fn below_the_first_node_the_end_follows_the_buildup_trend() {
    let plain = Aero::new(&input().vehicle);
    let table = table_from_buildup(&plain, 1.3);
    let aero = plain.clone().with_table(table.clone());
    let (m, first) = (0.1, &table.points[0]);
    let d = aero.drag(m, re_tab(m), None);
    let (here, at) = (plain.drag(m, re_tab(m), None), plain.drag(first.mach, re_tab(first.mach), None));
    close(d.friction, first.friction * here.friction / at.friction);
    // the nose pressure drag of a tangent ogive is exactly zero at these subsonic Mach numbers: the end value then, as in the build-up
    close(d.pressure, if at.pressure.abs() < 1e-12 { first.pressure } else { first.pressure * here.pressure / at.pressure });
    close(d.base, first.base * here.base / at.base);
    close(d.fins, first.fins * here.fins / at.fins);
    let last = table.points.last().unwrap();
    let hi = aero.drag(3.0, re_tab(3.0), None);
    let (here, at) = (plain.drag(3.0, re_tab(3.0), None), plain.drag(last.mach, re_tab(last.mach), None));
    close(hi.friction, last.friction * here.friction / at.friction);
}

#[test]
fn without_a_table_the_drag_is_the_buildup() {
    let plain = Aero::new(&input().vehicle);
    let none = plain.clone();
    for m in [0.05, 0.4, 1.1, 2.5] {
        let burning = Some(bowshock_sim::Exhaust { thrust: 500.0, pressure: 101_325.0 });
        assert_eq!(none.drag(m, 2.0e6, burning), plain.drag(m, 2.0e6, burning));
    }
    let mut i = input();
    i.drag_tables = vec![None];
    assert_eq!(simulate(&i).summary.apogee, simulate(&input()).summary.apogee);
}

#[test]
fn a_heavier_drag_table_flies_lower() {
    let plain = Aero::new(&input().vehicle);
    let mut i = input();
    i.drag_tables = vec![Some(table_from_buildup(&plain, 1.3))];
    assert!(simulate(&i).summary.apogee < simulate(&input()).summary.apogee);
}

// ---- The dropped stage flies on its own ----------------------------------------------------------------------------

/// A first stage below the booster of [`two_stage`]: three stages, the booster separating second.
fn three_stage() -> Vehicle {
    let mut v = two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT);
    v.stages[0].motor.as_mut().unwrap().ignition = Timing::new(Trigger::Burnout, 0.5);
    let first = StageMass {
        dry: MassProps { mass: 0.3, cg: 1.7, i_long: 0.008, i_rot: 0.0003 },
        fore_station: 1.50,
        aft_station: 1.90,
        motor: Some(StageMotor { curve: h128(), mount_aft_station: 1.90, ignition: Timing::LAUNCH, ejection_delay: None, tilt_lockout: None, lateral_r2: 0.0 }),
        separation: Timing::BURNOUT,
    };
    v.stages.insert(0, first);
    v.body.push(BodySegment {
        station: 1.50,
        length: 0.4,
        fore_radius: 0.038,
        aft_radius: 0.038,
        kind: BodyKind::Tube,
        tip_radius: 0.0,
        roughness: 30e-6,
        aft_bore_radius: 0.0,
    });
    v
}

fn booster_chute() -> RecoveryDevice {
    RecoveryDevice { name: "Booster chute".into(), stage: 0, cd_area: 0.5, deploy: Deploy::Apogee, delay: 0.0 }
}

/// The two-stage rocket flown with the sustainer's `Main` and the extra devices `more`.
fn fly_with_booster_devices(more: Vec<RecoveryDevice>) -> FlightResult {
    let launch = Launch { rail_length: 2.0, ..Launch::default() };
    let mut rec = vec![RecoveryDevice { name: "Main".into(), stage: 1, cd_area: 0.9, deploy: Deploy::Ejection, delay: 0.0 }];
    rec.extend(more);
    simulate(&SimInput::new(two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT), launch, rec))
}

#[test]
fn a_single_stage_flight_has_no_branches() {
    assert!(simulate(&input()).branches.is_empty());
}

#[test]
fn the_dropped_stage_is_the_part_between_its_joint_and_its_aft_end_on_its_own_stations() {
    let v = two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT);
    let booster = v.dropped_stage(0).expect("the booster is dropped");
    // Only the tube behind the joint at 1.10 m; the fins and the rail button belong to the sustainer.
    assert_eq!(booster.body.len(), 1);
    assert!((booster.body[0].station).abs() < 1e-12 && (booster.body[0].length - 0.4).abs() < 1e-12);
    assert!(booster.fin_sets.is_empty() && booster.protuberances.is_empty());
    assert_eq!(booster.stages.len(), 1);
    let (stage, original) = (&booster.stages[0], &v.stages[0]);
    assert!((stage.dry.cg - (original.dry.cg - 1.10)).abs() < 1e-12 && stage.dry.mass == original.dry.mass);
    assert!((stage.motor.as_ref().unwrap().mount_aft_station - 0.4).abs() < 1e-12);
    assert_eq!(booster.reference_diameter, v.reference_diameter);
    // The top stage separates from nothing.
    assert!(v.dropped_stage(1).is_none());
}

#[test]
fn the_booster_branch_starts_at_the_separation_state_with_the_booster_mass() {
    let r = fly_with_booster_devices(vec![]);
    assert_eq!(r.branches.len(), 1);
    let b = &r.branches[0];
    assert_eq!((b.name.as_str(), b.stage), ("Booster", 0));
    let (t_sep, _) = event_of(&r, EventKind::Separation, 0);
    assert!((b.start - t_sep).abs() < 1e-9);
    assert_eq!(b.trajectory.events[0].kind, EventKind::Separation);

    // Position and velocity continue the rocket's own at the separation, at the booster's own CG: aft of the sustainer's (the
    // rocket's track goes on from its own) along the axis by the difference of their CG stations; the rocket hardly turns, so
    // the velocity barely changes.
    let at = r.trajectory.samples.iter().find(|s| (s.t - b.start).abs() < 1e-12).expect("the separation instant is always a sample");
    let first = &b.trajectory.samples[0];
    assert!((first.t - b.start).abs() < 1e-12);
    let own_cg = cg_moved(at, first);
    for i in 0..3 {
        assert!((first.position[i] - own_cg[i]).abs() < 1e-9, "position {i}: {:?} vs {own_cg:?}", first.position);
        assert!((first.velocity[i] - at.velocity[i]).abs() < 0.1, "velocity {i}");
    }
    assert!((first.cg - at.cg) > 0.1, "the booster's CG is aft of the sustainer's");
    // The mass is the booster's alone: its dry mass and what is left of its motor.
    let ignition = event_of(&r, EventKind::Ignition, 0).0;
    let expected = 0.4 + h128().mass(b.start - ignition);
    assert!((first.mass - expected).abs() < 1e-9, "{} vs {expected}", first.mass);
    assert!(first.mass < at.mass, "the sustainer stack is heavier than the booster alone");
    // The stations are from the nose tip of the whole rocket: the booster's CG is aft of the joint.
    assert!(first.cg > 1.10 && first.cg < 1.50, "{}", first.cg);
}

#[test]
fn the_booster_lands_after_the_separation_and_the_summary_says_where() {
    let r = fly_with_booster_devices(vec![]);
    let b = &r.branches[0];
    let landing = b.trajectory.events.last().expect("events");
    assert_eq!(landing.kind, EventKind::Landing);
    assert!(landing.t > b.start && landing.altitude.abs() < 1e-9);
    assert!(b.trajectory.samples.windows(2).all(|w| w[0].t < w[1].t));
    let end = b.trajectory.samples.last().unwrap();
    assert!(end.altitude.abs() < 1e-9 && (end.t - landing.t).abs() < 1e-12);
    let s = &b.summary;
    assert!((s.flight_time - landing.t).abs() < 1e-12);
    assert!(s.max_velocity > 20.0 && s.ground_hit_velocity > 0.0 && s.descent_rate > 0.0 && s.descent_rates.is_empty());
    assert!((s.landing_position[0].hypot(s.landing_position[1]) - s.landing.0).abs() < 1e-9);
    assert!((end.position[0] - s.landing_position[0]).abs() < 1e-9 && (end.position[1] - s.landing_position[1]).abs() < 1e-9);
}

#[test]
fn a_recovery_device_on_the_booster_slows_its_landing_and_leaves_the_primary_track_alone() {
    let bare = fly_with_booster_devices(vec![]);
    let saved = fly_with_booster_devices(vec![booster_chute()]);
    let (a, b) = (&bare.branches[0], &saved.branches[0]);
    assert!(b.trajectory.events.iter().any(|e| e.kind == EventKind::Deploy("Booster chute".into())));
    assert_eq!(b.summary.descent_rates.len(), 1);
    assert!(b.summary.ground_hit_velocity < 0.25 * a.summary.ground_hit_velocity, "{} vs {}", b.summary.ground_hit_velocity, a.summary.ground_hit_velocity);
    assert!(b.summary.flight_time > a.summary.flight_time, "the canopy takes longer to come down");
    // What the booster carries does not touch the upper stack's flight.
    assert_eq!(bare.trajectory, saved.trajectory);
    assert_eq!(bare.summary, saved.summary);
}

#[test]
fn each_separation_of_a_three_stage_rocket_drops_its_own_branch() {
    let launch = Launch { rail_length: 2.0, ..Launch::default() };
    let r = simulate(&SimInput::new(three_stage(), launch, vec![]));
    assert_eq!(r.branches.len(), 2);
    assert_eq!(r.branches.iter().map(|b| (b.name.as_str(), b.stage)).collect::<Vec<_>>(), [("Stage 1", 0), ("Stage 2", 1)]);
    assert!(r.branches[0].start < r.branches[1].start);
    for b in &r.branches {
        let at = r.trajectory.samples.iter().find(|s| (s.t - b.start).abs() < 1e-12).expect("a sample at the separation");
        let own_cg = cg_moved(at, &b.trajectory.samples[0]);
        assert!((0..3).all(|i| (b.trajectory.samples[0].position[i] - own_cg[i]).abs() < 1e-9));
        assert!(b.trajectory.events.last().is_some_and(|e| e.kind == EventKind::Landing), "{} lands", b.name);
    }
}

/// Where the CG of the stage whose first sample is `first` was at the separation, from the rocket's sample `at` then (the stack
/// left flying, at its own CG): that position moved aft along the axis to the stage's CG station.
fn cg_moved(at: &Sample, first: &Sample) -> [f64; 3] {
    let [w, x, y, z] = at.attitude;
    let nose = [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + w * z), 2.0 * (x * z - w * y)];
    let back = at.cg - first.cg;
    [at.position[0] + nose[0] * back, at.position[1] + nose[1] * back, at.position[2] + nose[2] * back]
}

/// A plane through the pad rising `slope` metres per metre towards `towards` (`[east, north]`, any length).
fn ramp(slope: f64, towards: [f64; 2]) -> std::sync::Arc<terrain::Terrain> {
    let len = towards[0].hypot(towards[1]);
    let (ux, uy) = (towards[0] / len, towards[1] / len);
    std::sync::Arc::new(terrain::Terrain::sampled(0.0, 20_000.0, move |e, n| slope * (e * ux + n * uy)))
}

#[test]
fn over_rising_ground_the_rocket_lands_sooner_and_nearer_and_over_falling_ground_later_and_farther() {
    let flat = simulate(&input());
    let to = flat.summary.landing_position;
    let (t_flat, d_flat) = (flat.summary.flight_time, flat.summary.landing.0);
    assert!(d_flat > 20.0, "the wind carries it off the pad: {d_flat} m");
    for slope in [0.15, -0.15] {
        let mut input = input();
        input.terrain = Some(ramp(slope, to));
        let r = simulate(&input);
        let s = &r.summary;
        let last = r.trajectory.samples.last().unwrap();
        let ground = input.ground(last.position[0], last.position[1]);
        // It touches down exactly on the ground under the landing point, at the landing time, and says so.
        assert!((last.position[2] - ground).abs() < 1e-9, "{} vs ground {ground}", last.position[2]);
        let landing = r.trajectory.events.iter().find(|e| e.kind == EventKind::Landing).unwrap();
        assert!((landing.t - last.t).abs() < 1e-12 && (landing.altitude - ground).abs() < 1e-9);
        assert!((s.landing_position[0] - last.position[0]).abs() < 1e-9 && (s.landing_position[1] - last.position[1]).abs() < 1e-9);
        // Under the main it sinks at about 5 m/s and drifts at about the wind speed: the ground it meets, `slope` times as far out
        // as it lands, changes the flight time by about that height over the sink rate, and the distance with it.
        let height = ground;
        let sink = s.descent_rates.last().unwrap().1;
        let expected = -height / sink;
        let dt = s.flight_time - t_flat;
        assert!((dt - expected).abs() < 0.25 * expected.abs() + 0.5, "slope {slope}: {dt:.2} s vs {expected:.2} s");
        if slope > 0.0 {
            assert!(height > 1.0 && s.flight_time < t_flat && s.landing.0 < d_flat, "rising: {height} m, {} s, {} m", s.flight_time, s.landing.0);
        } else {
            assert!(height < -1.0 && s.flight_time > t_flat && s.landing.0 > d_flat, "falling: {height} m, {} s, {} m", s.flight_time, s.landing.0);
        }
        // The climb and apogee are flown above the same pad: unchanged.
        assert_eq!(s.apogee, flat.summary.apogee);
    }
}

#[test]
fn flat_terrain_flies_the_flight_of_flat_ground_and_the_pieces_and_runs_land_on_terrain() {
    // A terrain of zero height is flat ground: the same flight, to the bit.
    let mut level = input();
    level.terrain = Some(std::sync::Arc::new(terrain::Terrain::sampled(0.0, 20_000.0, |_, _| 0.0)));
    let (a, b) = (simulate(&input()), simulate(&level));
    assert_eq!(a.summary.flight_time, b.summary.flight_time);
    assert_eq!(a.summary.landing_position, b.summary.landing_position);

    // A dropped booster comes down on the terrain too.
    let launch = Launch { rail_length: 2.0, wind_speed: 3.0, wind_from: 1.0, ..Launch::default() };
    let rec = vec![RecoveryDevice { name: "Main".into(), stage: 1, cd_area: 0.9, deploy: Deploy::Ejection, delay: 0.0 }];
    let mut staged = SimInput::new(two_stage(Timing::new(Trigger::Burnout, 1.0), Timing::BURNOUT), launch, rec);
    staged.terrain = Some(ramp(0.3, [1.0, 0.0]));
    let r = simulate(&staged);
    assert!(!r.branches.is_empty());
    for b in &r.branches {
        let last = b.trajectory.samples.last().unwrap();
        assert!((last.position[2] - staged.ground(last.position[0], last.position[1])).abs() < 1e-9, "{} lands on the terrain", b.name);
    }

    // So does every Monte Carlo run: its landing time is the flight's over the same terrain when nothing is varied.
    let mut over = input();
    over.terrain = Some(ramp(0.15, simulate(&input()).summary.landing_position));
    let nominal = simulate(&over).summary;
    let mc = monte_carlo(&over, 2, &Dispersion::default());
    for run in &mc.runs {
        assert!((run.flight_time - nominal.flight_time).abs() < 0.1, "{} vs {}", run.flight_time, nominal.flight_time);
    }
}

/// A burning motor's exhaust at sea level, for the drag-table tests of the power-on base drag.
fn burn() -> Option<bowshock_sim::Exhaust> {
    Some(bowshock_sim::Exhaust { thrust: 500.0, pressure: 101_325.0 })
}

/// A study with the model-form draw alone: constant 2 m/s wind with no spread, so the only thing that varies is the aerodynamics.
fn aero_only(inp: &SimInput, runs: usize, aero_model_form: f64, cd_scale: f64) -> MonteCarlo {
    let sigma = Dispersion { aero_model_form, cd_scale, ..Dispersion::default() };
    monte_carlo(inp, runs, &sigma)
}

fn landing_spread(m: &MonteCarlo) -> f64 {
    m.stats.landing_std[0].hypot(m.stats.landing_std[1])
}

#[test]
fn the_aerodynamic_model_form_draw_spreads_the_flights_and_replaces_the_drag_scalar() {
    let inp = input();
    let runs = 40;
    let off = aero_only(&inp, runs, 0.0, 0.0);
    // Degenerate: every flight is the same one (the statistics only carry rounding of the mean).
    assert!(off.runs.iter().all(|r| *r == off.runs[0]));
    assert!(off.stats.apogee_std < 1e-9 && landing_spread(&off) < 1e-9, "{:?}", off.stats);

    let one = aero_only(&inp, runs, 1.0, 0.0);
    let two = aero_only(&inp, runs, 2.0, 0.0);
    assert!(one.stats.apogee_std > 0.0, "{:?}", one.stats);
    assert!(landing_spread(&one) > landing_spread(&off), "{} m", landing_spread(&one));
    assert!(two.stats.apogee_std > one.stats.apogee_std, "{} against {}", two.stats.apogee_std, one.stats.apogee_std);
    assert!(landing_spread(&two) > landing_spread(&one), "{} against {}", landing_spread(&two), landing_spread(&one));

    // Reproducible with the seed, different with another.
    assert_eq!(one, aero_only(&inp, runs, 1.0, 0.0));
    let mut other = inp.clone();
    other.launch.seed ^= 0x1234_5678;
    assert_ne!(one, aero_only(&other, runs, 1.0, 0.0));

    // The draw replaces the drag scalar: a large cd_scale changes nothing once it is on, and does when it is off.
    assert_eq!(aero_only(&inp, runs, 1.0, 0.5), one);
    assert!(aero_only(&inp, runs, 0.0, 0.5).stats.apogee_std > 0.0);
}

#[test]
fn the_model_form_draw_does_not_move_the_other_draws() {
    let inp = input();
    let base = Dispersion { wind_speed: 1.0, wind_dir: 0.3, launch_angle: 0.02, thrust_scale: 0.03, cd_scale: 0.05, mass: 0.02, ..Dispersion::default() };
    let a = monte_carlo(&inp, 12, &base);
    let b = monte_carlo(&inp, 12, &Dispersion { aero_model_form: 0.0, ..base });
    assert_eq!(a, b);
    let c = monte_carlo(&inp, 12, &Dispersion { aero_model_form: 1.0, ..base });
    assert_ne!(a, c);
    // The wind, rail and motor draws are common random numbers: the apogee is moved by the aerodynamics, not reshuffled.
    assert!(c.runs.iter().zip(&a.runs).all(|(x, y)| (x.apogee - y.apogee).abs() < 0.5 * y.apogee));
}
