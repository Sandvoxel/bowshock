//! The uncertainty band of a flight's headline numbers: the 90 % interval of apogee, peak speed, peak Mach, landing distance and descent rate under each canopy,
//! from [`crate::aero::dispersion`] flown on the Simulate flight's input with [`RUNS`] samples, off the UI thread. Calibration: `docs/accuracy.md`, `docs/validation.md`.

use bowshock_sim::{monte_carlo, MonteCarloRun, SimInput};

/// Runs of a band. The ends are the 5th and 95th percentile, so each rests on few runs; [`bowshock_sim::monte_carlo`] seeds every draw from the flight,
/// so the same flight always gets the same band.
pub const RUNS: usize = 100;

/// The central probability of a band.
pub const COVERAGE: f64 = 0.90;

/// The angle of attack (rad, 45 degrees) a flight must exceed between rail exit and apogee, at 30 m/s or more, to count as unstable
/// ([`bowshock_sim::Summary::peak_angle_of_attack`]): a gust gives a stable rocket a few degrees; a CP past the CG passes this at once.
pub const LOST_STABILITY_ANGLE: f64 = std::f64::consts::FRAC_PI_4;

/// What the hover tip of a band says it varies. Kept beside [`crate::aero::dispersion`], whose sigmas it lists.
pub const INCLUDES: &str = "Motor thrust (3 %), dry mass (2 %), the aerodynamic model's own error (drag, lift and centre of pressure at each Mach), \
the ground wind (1 m/s and 10° around the flight's own, so it also varies in a calm flight), rail tilt (1°), each parachute's drag area (20 %, the spread of \
flown canopies against their stated Cd) and the altitude of an altitude deployment (10 m). The runs are centred on thrust 2.7 % below the certified \
value, as is the headline flight (the median of published static repeat tests; the two weighed flights give 1.8 % and 2.3 %).";

/// What it does not vary.
pub const LEAVES_OUT: &str = "The mass the rocket really flew at (a design file's mass is often low), anything the model has no data for \
(see the notices under the results), and a wind profile unlike the one set.";

/// How well the apogee band holds, from `docs/accuracy.md`, "Against real flights" ("Coverage of the uncertainty band"): the same draw against the
/// apogees of the registry's measured flights. Update it when that table is regenerated.
pub const HOLDS: &str = "Against measured flights the apogee band held: 77 % of 64 flights fell inside the 68 % range and 91 % inside the 90 % range (70 % and 88 % of the 43 holdout flights). The band is wide: its median 90 % range spans 32 % of the predicted apogee, the 68 % range 21 %. The headline apogee itself read 4 % high on average on held-out flights, and 56 % of the measured apogees fall below the band's median (65 % of the held-out ones), so the band is centred slightly high. The supersonic flights whose motor curves are not published, Proteus 6 among them, are not in this count.";

/// What the landing band is not.
pub const LANDING_NOTE: &str = "The landing distance is the model's spread only: descent and drift are not checked against any measured landing.";

/// What the hover tip of a descent rate's range says it varies: mostly the canopy. See [`bowshock_sim::CANOPY_CDA_SIGMA`] for the derivation.
pub const DESCENT_VARIES: &str = "Each parachute's drag area varies by 20 % (one sigma), the published spread of flown canopies against their stated Cd: \
Firth's 15 flights of one canopy fell -15 % to +19 % of the predicted speed, and Knacke reads Cd 0.85 to 1.05 at hobby descent speeds where 0.75 to 0.8 is usually \
entered. Dry mass (2 %) and the other draws above vary too.";

/// What a descent rate's range does not vary.
pub const DESCENT_LEAVES_OUT: &str =
    "The mass and the canopy the rocket really flew with (design files are often far from both), the airframe's broadside drag under a drogue (flown in full, which overshoots), and \
the wind's vertical component.";

/// How well the descent range holds, from `docs/validation.md` ("Descent rate and descent time", coverage of the descent-rate band): the same draw against the
/// logged main-canopy rates of the scorecard. Update it when that table is regenerated.
pub const DESCENT_HOLDS: &str = "Against 13 logged main-canopy descents this range is too narrow: 5 of 13 fell inside the 68 % range and 6 of 13 inside the 90 % \
one, because the stated canopies and the design-file masses differ from what flew by more than a canopy's own spread. Read it as the least the descent rate can vary.";

/// Where to read more about the descent range.
pub const DESCENT_MORE: &str = "docs/aero-calibration.md, Parachute drag \u{00B7} docs/validation.md, Descent rate and descent time";

/// Where to read more, in the repository and in the user guide.
pub const MORE: &str = "docs/accuracy.md, Against real flights · Guide: Simulating flights, Reading the results";

/// A central interval of one quantity (SI).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Interval {
    /// The 5th percentile.
    pub low: f64,
    /// The 95th percentile.
    pub high: f64,
}

/// The bands of the headline numbers of one flight.
#[derive(Clone, Debug, Default, PartialEq)]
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
    /// The descent rate under each canopy, `(device name, rate m/s)` in the order of [`bowshock_sim::Summary::descent_rates`]; a run where
    /// that position holds another device leaves it out. Empty without a canopy.
    pub descent: Vec<(String, Interval)>,
}

/// Flies `input` `runs` times with the app's dispersion and reads the bands off the runs. All cores are used (see
/// [`bowshock_sim::monte_carlo`]), so call it from a worker thread.
pub fn band(input: &SimInput, runs: usize) -> Band {
    let mc = monte_carlo(input, runs.max(2), &crate::aero::dispersion());
    of_runs(&mc.runs)
}

/// The band of `runs`.
fn of_runs(runs: &[MonteCarloRun]) -> Band {
    let interval = |value: &dyn Fn(&MonteCarloRun) -> f64| interval_of(runs.iter().map(value).collect());
    Band {
        runs: runs.len(),
        apogee: interval(&|r| r.apogee),
        max_speed: interval(&|r| r.max_velocity),
        max_mach: interval(&|r| r.max_mach),
        landing: interval(&|r| r.landing[0].hypot(r.landing[1])),
        unstable: runs.iter().filter(|r| r.peak_angle_of_attack > LOST_STABILITY_ANGLE).count(),
        descent: descent_bands(runs),
    }
}

/// The central [`COVERAGE`] interval of `v`.
fn interval_of(mut v: Vec<f64>) -> Interval {
    v.sort_by(f64::total_cmp);
    let tail = (1.0 - COVERAGE) / 2.0;
    Interval { low: percentile(&v, tail), high: percentile(&v, 1.0 - tail) }
}

/// The interval of the rate under each device of the first run, over the runs that have a device of that name at that position ([`Band::descent`]).
fn descent_bands(runs: &[MonteCarloRun]) -> Vec<(String, Interval)> {
    let Some(first) = runs.first() else { return Vec::new() };
    first
        .descent_rates
        .iter()
        .enumerate()
        .map(|(i, (name, _))| {
            let rates = runs.iter().filter_map(|r| r.descent_rates.get(i).filter(|(n, _)| n == name).map(|d| d.1)).collect();
            (name.clone(), interval_of(rates))
        })
        .collect()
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
                descent_rates: vec![("Drogue".to_string(), 30.0), ("Main".to_string(), 5.0 + f64::from(i) / 100.0)],
            })
            .collect();
        let b = of_runs(&runs);
        assert_eq!(b.runs, 101);
        assert_eq!(b.unstable, 11);
        assert_eq!(b.apogee, Interval { low: 1005.0, high: 1095.0 });
        assert_eq!(b.max_speed, Interval { low: 200.0, high: 200.0 });
        assert!((b.max_mach.high - 1.45).abs() < 1e-9);
        assert!((b.landing.low - 25.0).abs() < 1e-9 && (b.landing.high - 475.0).abs() < 1e-9);
        assert_eq!(b.descent.len(), 2);
        assert_eq!(b.descent[0], ("Drogue".to_string(), Interval { low: 30.0, high: 30.0 }));
        assert_eq!(b.descent[1].0, "Main");
        assert!((b.descent[1].1.low - 5.05).abs() < 1e-9 && (b.descent[1].1.high - 5.95).abs() < 1e-9);
    }

    #[test]
    fn the_band_of_the_example_flight_brackets_the_flight() {
        let rocket = crate::examples::load("hpr_l1_cert");
        let motors = bowshock_motors::MotorDb::bundled();
        let (input, _) = crate::flight::prepare_rocket(rocket, &motors, &crate::flight::Spec::default()).unwrap();
        let nominal = bowshock_sim::simulate(&input).summary;
        let started = std::time::Instant::now();
        let b = band(&input, RUNS);
        eprintln!("{RUNS} runs: {:.2} s; apogee {:?} against {:.0}", started.elapsed().as_secs_f64(), b.apogee, nominal.apogee);
        assert_eq!(b.runs, RUNS);
        for (i, v) in [(b.apogee, nominal.apogee), (b.max_speed, nominal.max_velocity), (b.max_mach, nominal.max_mach), (b.landing, nominal.landing.0)] {
            assert!(i.low < i.high, "{i:?}");
            assert!(i.low <= v && v <= i.high, "the flight itself lies inside its band: {i:?} {v}");
        }
        // Same flight, same seed, same band.
        assert_eq!(band(&input, 20), band(&input, 20));
    }

    /// Descent rate goes as `(Cd A)^-1/2`, so a drag-area spread of [`bowshock_sim::CANOPY_CDA_SIGMA`] gives a 90 % interval of
    /// `(1 + 1.645 s)^-1/2` to `(1 - 1.645 s)^-1/2` of nominal (-13 % to +22 % at 0.2); the example flight's interval has that width.
    #[test]
    fn the_descent_band_of_the_example_flight_follows_the_canopy_spread() {
        let rocket = crate::examples::load("hpr_l1_cert");
        let motors = bowshock_motors::MotorDb::bundled();
        let (input, _) = crate::flight::prepare_rocket(rocket, &motors, &crate::flight::Spec::default()).unwrap();
        let nominal = bowshock_sim::simulate(&input).summary;
        let b = band(&input, 200);
        assert_eq!(b.descent.len(), nominal.descent_rates.len(), "{:?}", b.descent);
        assert!(!b.descent.is_empty());
        let s = bowshock_sim::CANOPY_CDA_SIGMA;
        let (lo, hi) = ((1.0 + 1.645 * s).powf(-0.5), (1.0 - 1.645 * s).powf(-0.5));
        for ((name, i), (nominal_name, rate)) in b.descent.iter().zip(&nominal.descent_rates) {
            assert_eq!(name, nominal_name);
            assert!(i.low < *rate && *rate < i.high, "{name}: {i:?} against {rate}");
            // A device deployed at apogee is flown through the dispersed apogee's density, so the width is the canopy's within a tolerance.
            let (low, high) = (i.low / rate, i.high / rate);
            assert!((low - lo).abs() < 0.08 && (high - hi).abs() < 0.12, "{name}: {low:.3}..{high:.3} against {lo:.3}..{hi:.3}");
        }
    }

    /// The fixture of the supersonic-stability study: the example 3 inch rocket on a Loki M1650LC, 2 cal at liftoff, Mach 2.6 at
    /// burnout, with little margin left at its top speed.
    fn fixture(section: bowshock_model::FinSection, span_scale: f64) -> SimInput {
        let mut rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../bowshock/scripts/fixtures/supersonic-m1650.bowshock")).unwrap();
        // The study was set up at 20 µm and the certified impulse, where the airfoil rocket loses its margin at its top speed; more drag or less
        // thrust keeps it too slow to.
        let ids: Vec<_> = rocket.parts().iter().map(|p| p.id).chain(rocket.radials().iter().map(|r| r.id)).collect();
        for id in ids {
            rocket.set_finish(id, bowshock_model::Finish::custom(20e-6));
        }
        let fins: Vec<_> = rocket.radials().iter().map(|r| (r.id, r.kind.clone(), r.count)).collect();
        for (id, mut kind, count) in fins {
            if let bowshock_model::RadialKind::FinSet { span, .. } = &mut kind {
                *span *= span_scale;
            }
            rocket.set_radial(id, kind, count);
            rocket.set_fin_section(id, section);
        }
        let mut input = crate::flight::prepare_rocket(rocket, &bowshock_motors::MotorDb::bundled(), &crate::flight::Spec::default()).unwrap().0;
        for motor in input.vehicle.stages.iter_mut().filter_map(|s| s.motor.as_mut()) {
            motor.curve.points.iter_mut().for_each(|p| p.1 /= 1.0 + bowshock_motors::DELIVERED_IMPULSE_BIAS);
        }
        input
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
