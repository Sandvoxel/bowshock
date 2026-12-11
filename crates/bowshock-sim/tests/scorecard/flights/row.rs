//! One flown validation flight and its comparison with the measurement.

use super::super::registry::Split;
use super::super::stats::Band;
use super::LAUNCH_WEIGHT;
use super::{MAX_VELOCITY, TIME_TO_APOGEE};

/// One flight's result.
#[derive(Clone, Debug)]
pub struct FlightRow {
    pub id: String,
    pub name: String,
    pub split: Split,
    pub motor: String,
    pub instrument: String,
    /// Measured apogee above the pad (ft) and the model's, as the instrument would read it (`predicted_ft`) and geometric.
    pub measured_ft: f64,
    pub predicted_ft: f64,
    /// The same flight at the design program's own setting, read like `predicted_ft`: every roughness at the design file's own setting of the fixture (`roughness_in`), or an
    /// `.ork` fixture's own per-part finishes; equal to it when the fixture has none or it equals the headline's. `None` in a stored local row from before this field.
    pub design_setting_ft: Option<f64>,
    pub geometric_ft: f64,
    pub peak_mach: f64,
    /// Flown from a motor curve that exists only on the owner's machine (`BOWSHOCK_RASP_ENG`), or read from `flights-local.json`, the numbers of the last such run.
    pub local: bool,
    /// The fixture's own confidence in its geometry and weights (`confidence`), when it states one.
    pub confidence: String,
    /// `(name, unit, measured, predicted)` of the optional measured values.
    pub extras: Vec<(String, String, f64, f64)>,
    /// The fixture's `mass_provenance` (one of [`MASS_PROVENANCES`]; empty in a stored local row from before this field).
    pub mass_provenance: String,
    /// `(name, unit, logged, predicted, reason)` of the logged values that are shown for reference and not scored (`measured.peak_velocity_unscored`).
    pub reference: Vec<(String, String, f64, f64, String)>,
    /// The recovery phase against the log's (`measured.descent`, see `descent.rs`), for the fixtures that have one; separate from every apogee number above.
    pub descent: Option<super::super::descent::DescentRow>,
    /// Why `measured.descent` could not be evaluated (the fixture contradicts its own design); the apogee row is unaffected.
    pub descent_error: Option<String>,
}

impl FlightRow {
    /// Model against the measured apogee, percent.
    pub fn error_pct(&self) -> f64 {
        100.0 * (self.predicted_ft / self.measured_ft - 1.0)
    }

    /// The flight at the design program's setting against the measured apogee, percent.
    pub fn design_setting_error_pct(&self) -> Option<f64> {
        self.design_setting_ft.map(|p| 100.0 * (p / self.measured_ft - 1.0))
    }

    fn extra_error_pct(&self, name: &str) -> Option<f64> {
        self.extras.iter().find(|e| e.0 == name).map(|e| 100.0 * (e.3 / e.2 - 1.0))
    }

    /// Model against the measured peak speed (`max velocity`), percent, when the fixture has one.
    pub fn peak_speed_error_pct(&self) -> Option<f64> {
        self.extra_error_pct(MAX_VELOCITY)
    }

    /// Model against the measured time to apogee, percent, when the fixture has one.
    pub fn time_to_apogee_error_pct(&self) -> Option<f64> {
        self.extra_error_pct(TIME_TO_APOGEE)
    }

    pub fn band(&self) -> Band {
        Band::of(self.peak_mach)
    }

    /// Whether the launch weight of this flight was recorded for the flight (`mass_provenance: launch_weight`): the flights of the second headline.
    pub fn recorded_launch_weight(&self) -> bool {
        self.mass_provenance == LAUNCH_WEIGHT
    }
}

/// A fixture that could not be flown, with the reason.
#[derive(Clone, Debug)]
pub struct Skipped {
    pub id: String,
    pub reason: String,
}
