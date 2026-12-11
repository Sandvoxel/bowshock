//! The envelope of the measured data: where a flight goes that the model has little or no measured data for (it says nothing is
//! "validated" inside it: the held-out apogee error there is 11 % mean, `docs/accuracy.md`), said as a notice (never an
//! error: the flight still flies and the number is still the model's best).
//!
//! **Every limit of the app is in this file.** Each is a constant whose doc comment names the measurement or document it rests
//! on; a limit changes only when that source changes (`docs/accuracy.md` is regenerated from the scorecard, so re-read the cited
//! sections when it is). A notice is raised for what the flight *did* (the peak Mach of its result, the thrust coefficient it
//! flew at) and for what the vehicle *is* (its fin sections, tube fins, pods), never for a guess about what it might do.
//!
//! [`notices`] judges one flown result; the Simulate screen shows them under the results of each flight and the Health section of
//! the Rocket inspector shows those of the default launch. Neither counts them as issues in the status strip.

use bowshock_sim::aero::calibration::unvalidated;
use bowshock_sim::{FinCrossSection, FlightResult, Vehicle};

/// Peak Mach above which the flights are the model's weakest: `docs/accuracy.md` §3 ("Apogee error", band `high (> 2.5)`) has
/// 2 holdout flights there with 19.6 % mean error, all of it high (+19.6 %), and 2 training flights (+0.1 % bias); no other holdout band
/// reads above 14.3 %. The two holdout flights are Proteus 6 (an accelerometer integral with no second source)
/// and the Altus ARCAS (a barometric apogee on a motor the fixture calls "our estimate"; §3 limit 4, §7 "Proteus 6"). The model-form band of `docs/aero-calibration.md` carries only a prior above Mach 2.5
/// (1 configuration of data in the 2.5-4 band for drag, none above Mach 4).
pub const HIGH_MACH: f64 = 2.5;

/// Peak Mach above which an airfoil fin section is outside its data: the model's rounding of an airfoil's leading edge (changelog
/// entry 21) rests above Mach 1 on one unswept 3 % wing measured to Mach 1.9 (NACA RM A54A04, a training configuration), and
/// `docs/accuracy.md` §7 ("An airfoil fin's leading edge above Mach 2, and on swept fins") says what is under-charged beyond it.
pub const AIRFOIL_FIN_MACH: f64 = 1.9;

/// Free-stream Mach from which the power-on base-drag model is used instead of the no-engine-data rule (it is blended in from 0.9;
/// `bowshock_sim::aero::jet`: "the model is used from Mach 1.2"). Below it the credit is half the power-off base drag, a published
/// rule for a rocket without jet data, so nothing is claimed there.
pub const JET_MACH: f64 = 1.2;

/// Smallest thrust coefficient `C_T = T / (q A_ref)` the power-on base-drag correlation is checked against: NASA TP-2005 (Covell
/// 1982) Table II, eleven strut-mounted cold-jet base pressures at Mach 1.65-2.5 with `C_T` 5.5 to 34 (the smallest row computes to
/// 5.48, the Mach 2.5 / exit Mach 1.69 one; `docs/accuracy.md` §5 "Exhaust credit": "cold jets, thrust coefficient >= 5.5"; §6
/// "Power-on base drag": "cold jets start at thrust coefficient 5.5"). Moore and Hymer's tables themselves run to `C_T` 70.
pub const JET_THRUST_COEFFICIENT: f64 = 5.5;

/// Which limit a notice is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The peak Mach is above [`HIGH_MACH`].
    HighMach,
    /// Airfoil fins fly above [`AIRFOIL_FIN_MACH`].
    AirfoilFins,
    /// The thrust coefficient under power above [`JET_MACH`] is below [`JET_THRUST_COEFFICIENT`].
    PowerOnBase,
    /// The vehicle has a component the registry has no measurement of (`bowshock_sim::aero::calibration::unvalidated`): tube
    /// fins, fin sets on pods or strap-ons, a boattail behind fins (`docs/aero-calibration.md`, "Extrapolation inflation").
    Unvalidated,
}

/// A flight outside what the model has data for.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    /// The limit.
    pub kind: Kind,
    /// The chip's words: what, by how much.
    pub label: String,
    /// The sentence behind the chip (its hover tip): why that is outside the data, and where it is written down.
    pub detail: String,
}

/// The notices for `result`, flown with `vehicle`: in the order of [`Kind`]. Empty when the flight stays inside what the model has
/// data for.
pub fn notices(vehicle: &Vehicle, result: &FlightResult) -> Vec<Notice> {
    let mut out = Vec::new();
    let peak = result.summary.max_mach;
    if peak > HIGH_MACH {
        out.push(Notice {
            kind: Kind::HighMach,
            label: format!("Mach {peak:.1} · above the measured data"),
            detail: format!(
                "This flight reaches Mach {peak:.1}. Above Mach {HIGH_MACH} the model has few measured flights: the two held-out ones above it \
                 read 19.6 % high on average (Proteus 6 +20.3 %, an ARCAS +18.9 %; docs/accuracy.md, \"Against real flights\"); the uncertainty band there rests on a literature prior, not on data."
            ),
        });
    }
    if peak > AIRFOIL_FIN_MACH && vehicle.fin_sets.iter().any(|f| f.cross_section == FinCrossSection::Airfoil) {
        out.push(Notice {
            kind: Kind::AirfoilFins,
            label: format!("Airfoil fins above Mach {AIRFOIL_FIN_MACH}"),
            detail: format!(
                "The drag of an airfoil fin's leading edge is checked against measurements only to Mach {AIRFOIL_FIN_MACH}, on one unswept wing; this flight \
                 reaches Mach {peak:.1} (docs/accuracy.md, \"Known weak spots\"). A fin drawn as an airfoil that is really a plate with rounded edges is under-charged."
            ),
        });
    }
    if let Some((mach, c_t)) = powered_supersonic_coefficient(vehicle, result).filter(|&(_, c_t)| c_t < JET_THRUST_COEFFICIENT) {
        out.push(Notice {
            kind: Kind::PowerOnBase,
            label: format!("Base drag under thrust · C_T {c_t:.1}"),
            detail: format!(
                "Over the burn above Mach {JET_MACH} the median thrust coefficient (weighted by impulse) is {c_t:.1}, at Mach {mach:.1}. The power-on \
                 base-drag model is checked against cold jets at thrust coefficient {JET_THRUST_COEFFICIENT} and above, so its credit here is an \
                 extrapolation (docs/accuracy.md, \"Known weak spots\")."
            ),
        });
    }
    let parts = unvalidated(vehicle);
    if !parts.is_empty() {
        let list = parts.join(", ");
        out.push(Notice {
            kind: Kind::Unvalidated,
            label: format!("No measured data: {list}"),
            detail: format!(
                "No measurement in the validation registry covers {list}. The uncertainty band is widened for it, but the band is an estimate \
                 and nothing checks it here (docs/aero-calibration.md, \"Extrapolation inflation\")."
            ),
        });
    }
    out
}

/// The thrust coefficient `C_T = T / (q A_ref)` the burn flew at above Mach [`JET_MACH`], as `(Mach, C_T)`: the impulse-weighted
/// median over the powered samples at or above that Mach, with the Mach of that sample; `None` when the motor never burns that
/// fast. `C_T` is the value the power-on base-drag model was given (`bowshock_sim::aero::jet`: `C_T = 2 T / (gamma p M^2 A_ref)`).
/// The burn is judged as a whole: at its fastest instant the thrust has fallen to about drag plus weight, so `C_T` there is about
/// the drag coefficient whatever the motor did, and the tail-off adds tiny values of no weight in the median.
fn powered_supersonic_coefficient(vehicle: &Vehicle, result: &FlightResult) -> Option<(f64, f64)> {
    let a_ref = vehicle.reference_area();
    if a_ref <= 0.0 {
        return None;
    }
    let samples = &result.trajectory.samples;
    // (Mach, C_T, impulse of the step the sample opens); a trajectory without time steps weighs by thrust instead.
    let mut burn: Vec<(f64, f64, f64)> = Vec::new();
    for (i, s) in samples.iter().enumerate() {
        if s.thrust > 0.0 && s.mach >= JET_MACH && s.dynamic_pressure > 0.0 {
            let dt = samples.get(i + 1).map_or(0.0, |n| (n.t - s.t).max(0.0));
            burn.push((s.mach, s.thrust / (s.dynamic_pressure * a_ref), s.thrust * dt));
        }
    }
    if burn.is_empty() {
        return None;
    }
    if burn.iter().all(|b| b.2 <= 0.0) {
        for b in &mut burn {
            b.2 = 1.0;
        }
    }
    burn.sort_by(|a, b| a.1.total_cmp(&b.1));
    let half = burn.iter().map(|b| b.2).sum::<f64>() / 2.0;
    let mut running = 0.0;
    for b in &burn {
        running += b.2;
        if running >= half {
            return Some((b.0, b.1));
        }
    }
    burn.last().map(|b| (b.0, b.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_sim::Sample;

    fn flown(max_mach: f64, samples: Vec<Sample>) -> FlightResult {
        let mut r = FlightResult::default();
        r.summary.max_mach = max_mach;
        r.trajectory.samples = samples;
        r
    }

    fn vehicle(section: FinCrossSection) -> Vehicle {
        Vehicle {
            reference_diameter: 0.1,
            body: Vec::new(),
            fin_sets: vec![bowshock_sim::FinSet { cross_section: section, ..test_fin() }],
            tube_fins: Vec::new(),
            protuberances: Vec::new(),
            stages: Vec::new(),
            labels: Default::default(),
        }
    }

    fn test_fin() -> bowshock_sim::FinSet {
        bowshock_sim::FinSet {
            count: 4,
            station: 0.5,
            body_radius: 0.05,
            root_chord: 0.15,
            tip_chord: 0.06,
            span: 0.09,
            sweep: 0.07,
            thickness: 0.003,
            cross_section: FinCrossSection::Square,
            cant: 0.0,
            roughness: 0.0,
            planform: bowshock_sim::FinPlanform::Trapezoidal,
            angles: Vec::new(),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
        }
    }

    fn kinds(n: &[Notice]) -> Vec<Kind> {
        n.iter().map(|n| n.kind).collect()
    }

    #[test]
    fn a_subsonic_flight_has_no_notices() {
        assert!(notices(&vehicle(FinCrossSection::Square), &flown(0.6, Vec::new())).is_empty());
    }

    #[test]
    fn the_peak_mach_limits_are_strict_and_airfoil_fins_matter_only_on_airfoils() {
        let at = |m, s| kinds(&notices(&vehicle(s), &flown(m, Vec::new())));
        assert!(at(2.5, FinCrossSection::Airfoil) == [Kind::AirfoilFins]);
        assert!(at(2.51, FinCrossSection::Airfoil) == [Kind::HighMach, Kind::AirfoilFins]);
        assert!(at(1.9, FinCrossSection::Airfoil).is_empty());
        assert!(at(2.2, FinCrossSection::Square).is_empty());
        assert!(at(3.0, FinCrossSection::Square) == [Kind::HighMach]);
    }

    /// Samples of a burn: `(t, mach, thrust)` at 100 kPa dynamic pressure.
    fn burn(points: &[(f64, f64, f64)]) -> Vec<Sample> {
        points.iter().map(|&(t, mach, thrust)| Sample { t, mach, thrust, dynamic_pressure: 100_000.0, ..Sample::default() }).collect()
    }

    #[test]
    fn a_high_thrust_supersonic_burn_has_no_notice_even_though_its_fastest_moment_reads_low() {
        let v = vehicle(FinCrossSection::Square);
        let qa = 100_000.0 * v.reference_area();
        // Pushes at C_T 20 through Mach 1.3-2.0, then reaches its top Mach with thrust down at drag level (C_T 0.5) and tails off.
        let flown = flown(2.2, burn(&[(0.0, 1.3, 20.0 * qa), (0.5, 1.6, 20.0 * qa), (1.0, 2.0, 20.0 * qa), (1.5, 2.2, 0.5 * qa), (1.6, 2.1, 0.05 * qa)]));
        assert!(notices(&v, &flown).is_empty(), "{:?}", notices(&v, &flown));
    }

    #[test]
    fn a_low_thrust_sustainer_burn_above_mach_one_point_two_is_flagged_with_its_median_coefficient() {
        let v = vehicle(FinCrossSection::Square);
        let qa = 100_000.0 * v.reference_area();
        // C_T 1.5 for most of the impulse; a short harder push early on does not decide it.
        let flown = flown(1.8, burn(&[(0.0, 1.3, 9.0 * qa), (0.1, 1.4, 1.5 * qa), (2.0, 1.6, 1.5 * qa), (4.0, 1.8, 1.5 * qa), (6.0, 1.8, 0.0)]));
        let n = notices(&v, &flown);
        assert_eq!(kinds(&n), [Kind::PowerOnBase]);
        assert!(n[0].label.contains("1.5"), "{n:?}");
        // Coasting above Mach 1.2 and burning below it say nothing.
        assert!(notices(&v, &flown_coast()).is_empty());
    }

    fn flown_coast() -> FlightResult {
        flown(1.5, burn(&[(0.0, 1.5, 0.0), (1.0, 1.0, 50.0)]))
    }

    #[test]
    fn components_with_no_data_are_named() {
        let mut v = vehicle(FinCrossSection::Square);
        v.fin_sets[0].bodies = 3;
        let n = notices(&v, &flown(0.5, Vec::new()));
        assert_eq!(kinds(&n), [Kind::Unvalidated]);
        assert!(n[0].label.contains("pods or strap-ons"));
    }
}
