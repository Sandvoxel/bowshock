//! The validated envelope: where a flight goes that the model has little or no measured data for, said as a notice (never an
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
/// 2 holdout flights there with 27.7 % mean error, all of it high (+27.7 %), and 1 training flight; no other band is nearly as
/// far off (the other holdout bands read 5.8-10.0 %). Both holdout flights are accelerometer integrals with no second source
/// (§3 limit 4, §7 "Proteus 6 and Qu8k"). The model-form band of `docs/aero-calibration.md` carries only a prior above Mach 2.5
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
/// 1982) Table II, eleven strut-mounted cold-jet base pressures at Mach 1.65-2.5 with `C_T` 5 to 34 (`docs/accuracy.md` §5
/// "Exhaust credit": "cold jets, thrust coefficient >= 5.5; nothing at moderate thrust"; §6 "Power-on base drag": "cold jets start
/// at thrust coefficient 5.5"). Moore and Hymer's tables themselves run to `C_T` 70.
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
            label: format!("Mach {peak:.1} · above validated range"),
            detail: format!(
                "This flight reaches Mach {peak:.1}. Above Mach {HIGH_MACH} the model has few measured flights and predicted the held-out ones well \
                 above what was measured (docs/accuracy.md, section 3); the uncertainty band there rests on a literature prior, not on data."
            ),
        });
    }
    if peak > AIRFOIL_FIN_MACH && vehicle.fin_sets.iter().any(|f| f.cross_section == FinCrossSection::Airfoil) {
        out.push(Notice {
            kind: Kind::AirfoilFins,
            label: format!("Airfoil fins above Mach {AIRFOIL_FIN_MACH}"),
            detail: format!(
                "The drag of an airfoil fin's leading edge is checked against measurements only to Mach {AIRFOIL_FIN_MACH}, on one unswept wing; this flight \
                 reaches Mach {peak:.1} (docs/accuracy.md, section 7). A fin drawn as an airfoil that is really a plate with rounded edges is under-charged."
            ),
        });
    }
    if let Some((mach, c_t)) = powered_supersonic_coefficient(vehicle, result).filter(|&(_, c_t)| c_t < JET_THRUST_COEFFICIENT) {
        out.push(Notice {
            kind: Kind::PowerOnBase,
            label: format!("Base drag under thrust · C_T {c_t:.1}"),
            detail: format!(
                "At Mach {mach:.1} with the motor burning the thrust coefficient is {c_t:.1}. The power-on base-drag model is checked against cold jets \
                 at thrust coefficient {JET_THRUST_COEFFICIENT} and above, so its credit here is an extrapolation (docs/accuracy.md, sections 5 and 6)."
            ),
        });
    }
    let parts = unvalidated(vehicle);
    if !parts.is_empty() {
        let list = parts.join(", ");
        out.push(Notice {
            kind: Kind::Unvalidated,
            label: format!("Unvalidated: {list}"),
            detail: format!(
                "No measurement in the validation registry covers {list}. The uncertainty band is widened for it, but the band is an estimate \
                 and nothing checks it here (docs/aero-calibration.md, \"Extrapolation inflation\")."
            ),
        });
    }
    out
}

/// The thrust coefficient `C_T = T / (q A_ref)` at the fastest moment of powered flight at or above [`JET_MACH`], as
/// `(Mach, C_T)`; `None` when the motor never burns that fast. It is the value the power-on base-drag model was given there
/// (`bowshock_sim::aero::jet`: `C_T = 2 T / (gamma p M^2 A_ref)`), taken at the fastest moment because the thrust tail-off gives
/// every burn a few meaningless tiny values.
fn powered_supersonic_coefficient(vehicle: &Vehicle, result: &FlightResult) -> Option<(f64, f64)> {
    let a_ref = vehicle.reference_area();
    if a_ref <= 0.0 {
        return None;
    }
    result
        .trajectory
        .samples
        .iter()
        .filter(|s| s.thrust > 0.0 && s.mach >= JET_MACH && s.dynamic_pressure > 0.0)
        .max_by(|a, b| a.mach.total_cmp(&b.mach))
        .map(|s| (s.mach, s.thrust / (s.dynamic_pressure * a_ref)))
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

    #[test]
    fn power_on_base_is_flagged_by_the_thrust_coefficient_at_the_fastest_powered_moment() {
        let v = vehicle(FinCrossSection::Square);
        let a = v.reference_area();
        let sample = |mach: f64, thrust: f64| Sample { mach, thrust, dynamic_pressure: 100_000.0, ..Sample::default() };
        // q A = 785 N: 200 N is C_T 0.25 at Mach 1.5; the slower, harder-pushed Mach 1.3 sample does not decide it.
        let low = flown(1.5, vec![sample(1.3, 9000.0), sample(1.5, 200.0)]);
        let n = notices(&v, &low);
        assert_eq!(kinds(&n), [Kind::PowerOnBase]);
        assert!(n[0].label.contains("0.3") && n[0].detail.contains("Mach 1.5"), "{n:?}");
        // The same flight with a motor that pushes 20 times harder is inside the data (C_T 5.1 is not; 6 is).
        let enough = 6.0 * 100_000.0 * a;
        assert!(notices(&v, &flown(1.5, vec![sample(1.5, enough)])).is_empty());
        // Coasting above Mach 1.2 and burning below it say nothing.
        assert!(notices(&v, &flown(1.5, vec![sample(1.5, 0.0), sample(1.0, 50.0)])).is_empty());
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
