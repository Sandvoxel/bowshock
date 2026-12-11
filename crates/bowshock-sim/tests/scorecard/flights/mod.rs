//! Flight validation: public rockets with a measured apogee flown through the simulator on the build-up drag.
//! Fixtures are the JSON files of `crates/bowshock/assets/validation/flights/` (format and sources: the `README.md` there).

mod conditions;
mod fixture;
mod input;
mod level3;
mod row;
mod run;

pub use conditions::{indicated_above_pad, indicated_above_pad_direct};
pub use fixture::own_motor_file;
pub use input::{input_for, SplitLists};
pub use level3::{level3, level3_below_median, level3_coverage, level3_json, level3_path, level3_variants, Level3Row};
pub use row::{FlightRow, Skipped};
pub use run::{local_json, local_path, run, run_sealed};

use std::path::{Path, PathBuf};

pub(super) const IN: f64 = 0.0254;
pub(super) const FT: f64 = 0.3048;
pub(super) const LB: f64 = 0.453_592_37;
pub(super) const MPH: f64 = 0.447_04;

/// `mass_provenance` of a fixture: `launch_weight` (as flown, published), `dry_weighed` (source's dry mass plus the catalogue motor's loaded mass) or `design_file` (an `.ork`/simulation file's mass).
pub const MASS_PROVENANCES: [&str; 3] = [LAUNCH_WEIGHT, "dry_weighed", "design_file"];
/// The provenance of the flights the second flight headline is computed on ([`FlightRow::recorded_launch_weight`]).
pub const LAUNCH_WEIGHT: &str = "launch_weight";

/// The names of the optional measured values in [`FlightRow::extras`].
pub(super) const MAX_VELOCITY: &str = "max velocity";
pub(super) const TIME_TO_APOGEE: &str = "time to apogee";

pub fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../bowshock/assets/validation/flights")
}
