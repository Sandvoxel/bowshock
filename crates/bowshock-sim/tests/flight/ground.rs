//! Terrain, ground-relative landings and the aerodynamic model-form draw.

use super::staging::two_stage;
use super::*;

/// Where the CG of the stage whose first sample is `first` was at the separation, from the rocket's sample `at` then (the stack
/// left flying, at its own CG): that position moved aft along the axis to the stage's CG station.
pub(super) fn cg_moved(at: &Sample, first: &Sample) -> [f64; 3] {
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
pub(super) fn burn() -> Option<bowshock_sim::Exhaust> {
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
