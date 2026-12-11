//! Wind, rotating earth, air starts, the H128W flight and recovery events.

use super::*;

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
