//! The uncertainty band of a flight's headline numbers: the 90 % interval of apogee, peak speed, peak Mach and landing distance
//! over a Monte Carlo of the flight, computed off the UI thread after the flight itself has landed.
//!
//! It is the Analyze screen's dispersion ([`crate::aero::dispersion`]) flown on the Simulate flight's own input, with a smaller
//! default sample ([`RUNS`]) so it comes back about as quickly as a few flights. What it varies: motor thrust (3 %), dry mass
//! (2 %), the aerodynamic model-form uncertainty (drag, normal force and centre of pressure per Mach band, `docs/aero-calibration.md`),
//! the ground wind (1 m/s and 10 degrees around the flight's own), the rail tilt (1 degree), each canopy's drag area (10 %) and the
//! altitude of an altitude deployment (10 m). What it does not: the flown mass of an unweighed design (published as-built mass runs
//! well above the design file, `docs/accuracy.md` section 3), anything the model has no data for (`crate::envelope`), a wind
//! profile that differs from the one set, and the descent, which is checked against logged descent rates and times only on a few
//! flights (`docs/validation.md`, "Descent rate and descent time"; not drift or landing point), so the landing band is the model's
//! spread, not a measured one.
//!
//! How well the apogee band is calibrated: with the same draw, 81 % of the 36 measured flights of the registry lie inside the
//! central 68 % interval and 94 % inside the 90 % one (`docs/accuracy.md` section 3, "Coverage of the uncertainty band"; Level 3 of
//! the scorecard). That test flies 400 runs with wind, rail, canopy and deployment draws off, since they do not move a vertical
//! flight's apogee.

use bowshock_sim::{monte_carlo, MonteCarloRun, SimInput};

/// Runs of a band. The interval's ends are the 5th and 95th percentile of this many flights, so each end rests on the few runs
/// nearest it; [`bowshock_sim::monte_carlo`] derives every draw from the flight's seed, so the same flight always gets the same
/// band.
pub const RUNS: usize = 100;

/// The central probability of a band.
pub const COVERAGE: f64 = 0.90;

/// The angle of attack (rad, 45 degrees) a flight must exceed between rail exit and apogee, at 30 m/s or more, to count as having lost
/// stability ([`bowshock_sim::Summary::peak_angle_of_attack`]): a wind or a gust gives a few degrees to a stable rocket; a rocket whose
/// centre of pressure has crossed its centre of gravity turns over within a fraction of a second and passes this at once.
pub const LOST_STABILITY_ANGLE: f64 = std::f64::consts::FRAC_PI_4;

/// What the hover tip of a band says it varies. Kept beside [`crate::aero::dispersion`], whose sigmas it lists.
pub const INCLUDES: &str = "Motor thrust (3 %), dry mass (2 %), the aerodynamic model's own error (drag, lift and centre of pressure at each Mach), \
the ground wind (1 m/s and 10° around the flight's own, so it also varies in a calm flight), rail tilt (1°), each parachute's drag area (10 %) and the \
altitude of an altitude deployment (10 m). The runs are centred on thrust 2.7 % below the certified value (the impulse a motor delivers is \
on average lower), so the band sits slightly under the headline flight.";

/// What it does not vary.
pub const LEAVES_OUT: &str = "The mass the rocket really flew at (a design file's mass is often low), anything the model has no data for \
(see the notices under the results), and a wind profile unlike the one set.";

/// How well the apogee band holds, from `docs/accuracy.md` section 3 ("Coverage of the uncertainty band"): the same draw against the
/// apogees of the registry's measured flights. Update it when that table is regenerated.
pub const HOLDS: &str = "Against measured flights the apogee band held: 81 % of 36 flights fell inside the 68 % range and 94 % inside the 90 % range.";

/// What the landing band is not.
pub const LANDING_NOTE: &str = "The landing distance is the model's spread only: descent and drift are not checked against any measured landing.";

/// Where to read more, in the repository and in the user guide.
pub const MORE: &str = "docs/accuracy.md section 3 · Guide: Simulating flights, Uncertainty bands";

/// A central interval of one quantity (SI).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Interval {
    /// The 5th percentile.
    pub low: f64,
    /// The 95th percentile.
    pub high: f64,
}

/// The bands of the headline numbers of one flight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Band {
    /// How many dispersed flights it rests on.
    pub runs: usize,
    /// Apogee above the pad (m).
    pub apogee: Interval,
    /// Peak ground speed (m/s).
    pub max_speed: Interval,
    /// Peak Mach number.
    pub max_mach: Interval,
    /// Distance of the landing from the pad (m).
    pub landing: Interval,
    /// How many of the [`runs`](Self::runs) lost stability ([`LOST_STABILITY_ANGLE`]): their apogee is the tumble's, not a spread of the
    /// design's, and it is what drags the low end of the apogee interval down.
    pub unstable: usize,
}

/// Flies `input` `runs` times with the app's dispersion and reads the bands off the runs. All cores are used (see
/// [`bowshock_sim::monte_carlo`]), so call it from a worker thread.
pub fn band(input: &SimInput, runs: usize) -> Band {
    let mc = monte_carlo(input, runs.max(2), &crate::aero::dispersion());
    of_runs(&mc.runs)
}

/// The band of `runs`.
fn of_runs(runs: &[MonteCarloRun]) -> Band {
    let interval = |value: &dyn Fn(&MonteCarloRun) -> f64| {
        let mut v: Vec<f64> = runs.iter().map(value).collect();
        v.sort_by(f64::total_cmp);
        let tail = (1.0 - COVERAGE) / 2.0;
        Interval { low: percentile(&v, tail), high: percentile(&v, 1.0 - tail) }
    };
    Band {
        runs: runs.len(),
        apogee: interval(&|r| r.apogee),
        max_speed: interval(&|r| r.max_velocity),
        max_mach: interval(&|r| r.max_mach),
        landing: interval(&|r| r.landing[0].hypot(r.landing[1])),
        unstable: runs.iter().filter(|r| r.peak_angle_of_attack > LOST_STABILITY_ANGLE).count(),
    }
}

/// The `p` quantile of the sorted `v`, interpolated linearly between the two runs it falls between (type 7). `0` for no runs.
fn percentile(v: &[f64], p: f64) -> f64 {
    match v.len() {
        0 => 0.0,
        n => {
            let at = p.clamp(0.0, 1.0) * (n - 1) as f64;
            let (i, f) = (at.floor() as usize, at.fract());
            v[i] + (v[(i + 1).min(n - 1)] - v[i]) * f
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_sim::simulate;

    #[test]
    fn percentiles_interpolate_and_clamp() {
        let v: Vec<f64> = (0..=100).map(f64::from).collect();
        assert_eq!((percentile(&v, 0.05), percentile(&v, 0.95)), (5.0, 95.0));
        assert_eq!(percentile(&[3.0], 0.95), 3.0);
        assert_eq!(percentile(&[1.0, 2.0], 0.5), 1.5);
        assert_eq!(percentile(&[], 0.5), 0.0);
    }

    #[test]
    fn the_band_reads_each_quantity_of_the_runs() {
        let runs: Vec<MonteCarloRun> = (0..=100)
            .map(|i| MonteCarloRun {
                landing: [3.0 * f64::from(i), 4.0 * f64::from(i)],
                apogee: 1000.0 + f64::from(i),
                max_velocity: 200.0,
                max_mach: 0.5 + f64::from(i) / 100.0,
                peak_angle_of_attack: if i % 10 == 0 { 1.0 } else { 0.1 },
                flight_time: 0.0,
                ground_hit_velocity: 0.0,
                bodies: Vec::new(),
            })
            .collect();
        let b = of_runs(&runs);
        assert_eq!(b.runs, 101);
        assert_eq!(b.unstable, 11);
        assert_eq!(b.apogee, Interval { low: 1005.0, high: 1095.0 });
        assert_eq!(b.max_speed, Interval { low: 200.0, high: 200.0 });
        assert!((b.max_mach.high - 1.45).abs() < 1e-9);
        assert!((b.landing.low - 25.0).abs() < 1e-9 && (b.landing.high - 475.0).abs() < 1e-9);
    }

    #[test]
    fn the_band_of_the_example_flight_brackets_the_flight() {
        let rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let motors = bowshock_motors::MotorDb::bundled();
        let (input, _) = crate::flight::prepare_rocket(rocket, &motors, &crate::flight::Spec::default()).unwrap();
        let nominal = bowshock_sim::simulate(&input).summary;
        let started = std::time::Instant::now();
        let b = band(&input, RUNS);
        eprintln!("{RUNS} runs: {:.2} s; apogee {:?} against {:.0}", started.elapsed().as_secs_f64(), b.apogee, nominal.apogee);
        assert_eq!(b.runs, RUNS);
        // The band is centred on thrust 2.7 % below certified, so the headline flight sits in it, usually in its upper half.
        for (i, v) in [(b.apogee, nominal.apogee), (b.max_speed, nominal.max_velocity), (b.max_mach, nominal.max_mach), (b.landing, nominal.landing.0)] {
            assert!(i.low < i.high, "{i:?}");
            assert!(i.low <= v && v <= i.high, "the flight itself lies inside its band: {i:?} {v}");
        }
        // Same flight, same seed, same band.
        assert_eq!(band(&input, 20), band(&input, 20));
    }

    /// The fixture of the supersonic-stability study: the example 3 inch rocket on a Loki M1650LC, 2 cal at liftoff, Mach 2.6 at
    /// burnout, with little margin left at its top speed.
    fn fixture(section: bowshock_model::FinSection, span_scale: f64) -> SimInput {
        let mut rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../bowshock/scripts/fixtures/supersonic-m1650.bowshock")).unwrap();
        let fins: Vec<_> = rocket.radials().iter().map(|r| (r.id, r.kind.clone(), r.count)).collect();
        for (id, mut kind, count) in fins {
            if let bowshock_model::RadialKind::FinSet { span, .. } = &mut kind {
                *span *= span_scale;
            }
            rocket.set_radial(id, kind, count);
            rocket.set_fin_section(id, section);
        }
        crate::flight::prepare_rocket(rocket, &bowshock_motors::MotorDb::bundled(), &crate::flight::Spec::default()).unwrap().0
    }

    #[test]
    fn longer_fins_keep_the_margin_and_a_faster_airfoil_rocket_flies_the_whole_way() {
        use bowshock_model::FinSection::{Airfoil, Square};
        let lost = |s: &bowshock_sim::Summary| s.peak_angle_of_attack > LOST_STABILITY_ANGLE;
        let margin = |r: &bowshock_sim::FlightResult| r.trajectory.samples.iter().map(|s| s.stability_margin).fold(f64::INFINITY, f64::min);
        let (square, airfoil) = (simulate(&fixture(Square, 1.0)), simulate(&fixture(Airfoil, 1.0)));
        // The airfoil's leading edge carries less drag, so it flies faster; the two sections have the same lift and centre of pressure.
        assert!(airfoil.summary.max_mach > square.summary.max_mach, "{} {}", airfoil.summary.max_mach, square.summary.max_mach);
        assert!(margin(&airfoil) <= margin(&square) + 1e-9, "{} {}", margin(&airfoil), margin(&square));
        // Fins half as long again give back margin: the rocket does not tumble and flies higher than the one that does.
        let longer = simulate(&fixture(Airfoil, 1.5));
        assert!(margin(&longer) > margin(&airfoil), "{} {}", margin(&longer), margin(&airfoil));
        assert!(!lost(&longer.summary) && longer.summary.apogee >= airfoil.summary.apogee, "{} m", longer.summary.apogee);
    }

    #[test]
    fn longer_fins_lose_stability_in_fewer_dispersed_flights() {
        let shorter = band(&fixture(bowshock_model::FinSection::Square, 1.0), 40);
        let longer = band(&fixture(bowshock_model::FinSection::Square, 1.4), 40);
        assert!(shorter.unstable < 40 && longer.unstable < shorter.unstable, "{} against {}", longer.unstable, shorter.unstable);
    }
}
