//! Monte Carlo draws and the sampled flight channels.

use super::*;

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
        cluster_ignition_jitter: 0.0,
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
        // F = q Cd A (the deployed devices and the airframe share one reference area in this model).
        if s.dynamic_pressure > 1.0 {
            assert!(
                (s.drag - s.dynamic_pressure * (s.cd + s.recovery_cd_area / inp.vehicle.reference_area()) * inp.vehicle.reference_area()).abs()
                    < 1e-6 * s.drag.max(1.0),
                "t = {}",
                s.t
            );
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
    // The rigid-body model flies a real angle of attack: crosswind and gusts push it off the relative wind, but a stable rocket stays within a few degrees under thrust (the point-mass model has none).
    let exit = r.trajectory.events.iter().find(|e| e.kind == EventKind::RailExit).unwrap().t;
    let boost: Vec<&Sample> = r.trajectory.samples.iter().filter(|s| s.t > exit + 1.0 && s.t < 1.4 && s.air_speed > 1.0).collect();
    assert!(!boost.is_empty() && boost.iter().all(|s| s.angle_of_attack < 3f64.to_radians()));
    let mut point = input();
    point.model = FlightModel::PointMass;
    let p = simulate(&point);
    assert!(p.trajectory.samples.iter().filter(|s| s.t > exit + 0.1 && s.air_speed > 1.0).all(|s| s.angle_of_attack < 1e-6));
}

#[test]
fn off_rail_stability_summary_matches_sample_at_rail_exit() {
    let check = |inp: &SimInput, label: &str| {
        let r = simulate(inp);
        let exit_t = r.trajectory.events.iter().find(|e| e.kind == EventKind::RailExit).expect(label).t;
        let sample = r.trajectory.samples.iter().find(|s| (s.t - exit_t).abs() < 1e-9).expect(label);
        let diff = (r.summary.stability_off_rail_cal - sample.stability_margin).abs();
        assert!(
            diff < 0.05,
            "{label}: summary {:.4} cal vs sample {:.4} cal at RailExit t={exit_t:.4}s (aoa={:.1} deg)",
            r.summary.stability_off_rail_cal,
            sample.stability_margin,
            sample.angle_of_attack.to_degrees(),
        );
    };
    let mut windy = input();
    windy.launch.wind_speed = 6.0;
    check(&windy, "rigid windy");
    let mut point = windy.clone();
    point.model = FlightModel::PointMass;
    check(&point, "point-mass windy");
    let mut air = windy;
    air.launch.air_start = Some((100.0, 25.0));
    check(&air, "rigid air-start");
}
