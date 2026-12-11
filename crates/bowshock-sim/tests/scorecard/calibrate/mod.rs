//! The calibration fit (`docs/aero-calibration.md`): `cargo run --release -p bowshock-sim --example scorecard -- --calibrate`.

mod data;
mod diagnostics;
mod hashing;
mod holdout;
mod model;
mod numerics;
mod select;
#[cfg(test)]
mod tests;
mod training;

pub use hashing::{registry_hashes, sha256};
pub use holdout::holdout;
pub use training::fit_training;

use std::path::PathBuf;

use bowshock_sim::aero::calibration::FACTORS;

use super::registry::Quantity;

pub(super) const NF: usize = FACTORS.len();
/// Floor added to the data standard deviation: log units for drag and normal force, calibres for the centre of pressure.
pub(super) const FLOOR: [f64; 3] = [0.005, 0.005, 0.02];
/// Step of the central difference of the design matrix.
pub(super) const EPS: f64 = 0.01;
/// A band's `tau` (and a factor) is estimated only when at least this many configurations inform it; the literature prior otherwise.
pub(super) const MIN_CONFIGS: usize = 4;
/// Sensitivity (change of the quantity per unit factor, relative for drag and normal force, calibres for the CP) a point needs to inform a factor.
pub(super) const SENSITIVITY: [f64; 3] = [0.03, 0.03, 0.05];
/// Pseudo-configurations of the prior when `tau` is shrunk towards the literature value.
pub(super) const PRIOR_WEIGHT: f64 = 2.0;
pub(super) const KEYS: [&str; 3] = ["cd0", "cna", "cp"];
pub(super) const QUANTITY_NAMES: [&str; 3] = ["zero-lift drag (log)", "normal-force slope (log)", "centre of pressure (cal)"];

/// Factor groups: the unit of acceptance. `(name, quantity, factors)`.
pub(super) const GROUPS: [(&str, usize, &[usize]); 7] = [
    ("skin friction", 0, &[0]),
    ("base drag", 0, &[1, 2, 3]),
    ("fin drag", 0, &[4, 5, 6]),
    ("body normal force", 1, &[7]),
    ("fin normal force", 1, &[8, 9, 10]),
    ("body CP", 2, &[11]),
    ("fin CP", 2, &[12, 13]),
];

pub fn json_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/aero-calibration.json")
}

/// The calibration quantity a data quantity belongs to (`0` drag, `1` normal force, `2` centre of pressure).
pub(super) fn group_of(q: Quantity) -> Option<usize> {
    match q {
        Quantity::Cd0 | Quantity::CaNoBase => Some(0),
        Quantity::Cna => Some(1),
        Quantity::XcpCal => Some(2),
        _ => None,
    }
}
