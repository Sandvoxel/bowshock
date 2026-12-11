//! The validation scorecard: Bowshock's `Aero` and flight simulation against every dataset of the registry (`tests/data/validation/`).
//!
//! Shared by the `scorecard` example (`cargo run --release -p bowshock-sim --example scorecard`, writes `docs/validation.md` and `target/scorecard.json`) and
//! the regression test `tests/scorecard_regression.rs`, each through `#[path = ".../scorecard/mod.rs"] mod scorecard;`.

#![allow(dead_code)]

pub mod calibrate;
pub mod descent;
pub mod flights;
pub mod registry;
pub mod report;
pub mod sealed;
pub mod stats;

use registry::{Config, Split};
use stats::{Band, Scorecard};

/// Everything one run computes.
pub struct Run {
    pub configs: Vec<Config>,
    pub card: Scorecard,
    pub flights: Vec<flights::FlightRow>,
    pub skipped: Vec<flights::Skipped>,
}

impl Run {
    pub fn new() -> Result<Run, String> {
        let configs = registry::load_all()?;
        let card = Scorecard::run(&configs);
        let (flights, skipped) = flights::run();
        Ok(Run { configs, card, flights, skipped })
    }

    /// Flies the dispersed descents of every flight that has a logged one and stores the rate bands ([`descent::DescentRow::fill_bands`]): the report's coverage table needs them, the
    /// harness's own checks do not.
    pub fn add_descent_bands(&mut self) {
        for row in self.flights.iter_mut().filter_map(|f| f.descent.as_mut()) {
            row.fill_bands(descent::BAND_RUNS);
        }
    }

    /// The SEALED configurations and flights only, for `scorecard --sealed` (`sealed::evaluate`). Nothing else may call this.
    pub fn new_sealed_in(root: &std::path::Path, with_flights: bool) -> Result<Run, String> {
        let configs = registry::load_sealed_in(root)?;
        let card = Scorecard::run(&configs);
        let (flights, skipped) = if with_flights { flights::run_sealed() } else { (Vec::new(), Vec::new()) };
        Ok(Run { configs, card, flights, skipped })
    }

    /// The coverage rule of the split: the holdout must keep at least one finned configuration with scored data below Mach 1.2 and one with scored data from
    /// Mach 1.2 up. Returns the rules that fail.
    /// The plausibility check of every vehicle of the registry.
    pub fn geometry(&self) -> Vec<stats::GeometryRow> {
        self.configs.iter().flat_map(stats::check_geometry).collect()
    }

    pub fn coverage_failures(&self) -> Vec<&'static str> {
        let holdout_finned = || self.configs.iter().filter(|c| c.split == Split::Holdout && c.finned);
        let covers = |pred: fn(f64) -> bool| holdout_finned().any(|c| c.points.iter().any(|p| !p.reference_only && pred(p.mach)));
        let mut failures = Vec::new();
        if !covers(|m| m < 1.2) {
            failures.push("no holdout finned configuration with subsonic or transonic data (Mach < 1.2)");
        }
        if !covers(|m| m >= 1.2) {
            failures.push("no holdout finned configuration with supersonic data (Mach >= 1.2)");
        }
        failures
    }
}

/// `f` over `items` on every core (scoped threads, each taking every `threads`-th item), the results in the order of `items`: the registry
/// configurations and the flights are independent, so the scorecard is the same as a serial run.
pub fn par_map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(items.len().max(1));
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let f = &f;
                s.spawn(move || items.iter().enumerate().skip(t).step_by(threads).map(|(i, x)| (i, f(x))).collect::<Vec<_>>())
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("scorecard worker panicked")).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, r)| r).collect()
}

/// Mean absolute, signed and worst percent apogee error of the flights of `split` (restricted to a band when given).
/// `local` includes the flights of the owner's RASP file (flown now or stored); the regression baseline excludes them.
pub fn flight_stats(rows: &[flights::FlightRow], split: Split, band: Option<Band>, local: bool) -> Option<(usize, f64, f64, f64)> {
    stats_of(rows, split, band, local, |r| Some(r.error_pct()))
}

/// [`flight_stats`] of the flights whose launch weight was recorded for the flight (`mass_provenance: launch_weight`, [`flights::FlightRow::recorded_launch_weight`]):
/// the second flight headline. The regression gate stays on [`flight_stats`], every flight.
pub fn recorded_weight_stats(rows: &[flights::FlightRow], split: Split, band: Option<Band>, local: bool) -> Option<(usize, f64, f64, f64)> {
    stats_of(rows, split, band, local, |r| r.recorded_launch_weight().then(|| r.error_pct()))
}

/// [`flight_stats`] of the flights of one `mass_provenance` ([`flights::MASS_PROVENANCES`]).
pub fn provenance_stats(rows: &[flights::FlightRow], split: Split, provenance: &str) -> Option<(usize, f64, f64, f64)> {
    stats_of(rows, split, None, true, |r| (r.mass_provenance == provenance).then(|| r.error_pct()))
}

/// [`flight_stats`] of the flights flown at the design program's own setting (RASAero II's `roughness_in`, an `.ork`'s own finishes; the rows that carry one).
pub fn design_setting_stats(rows: &[flights::FlightRow], split: Split, band: Option<Band>, local: bool) -> Option<(usize, f64, f64, f64)> {
    stats_of(rows, split, band, local, flights::FlightRow::design_setting_error_pct)
}

/// [`flight_stats`] of the peak speed (percent of the measured one) of the flights whose fixture has one.
pub fn peak_speed_stats(rows: &[flights::FlightRow], split: Split, band: Option<Band>, local: bool) -> Option<(usize, f64, f64, f64)> {
    stats_of(rows, split, band, local, flights::FlightRow::peak_speed_error_pct)
}

/// [`flight_stats`] of the time to apogee (report only, no gate) of the flights whose fixture has one.
pub fn time_to_apogee_stats(rows: &[flights::FlightRow], split: Split, band: Option<Band>, local: bool) -> Option<(usize, f64, f64, f64)> {
    stats_of(rows, split, band, local, flights::FlightRow::time_to_apogee_error_pct)
}

fn stats_of(
    rows: &[flights::FlightRow],
    split: Split,
    band: Option<Band>,
    local: bool,
    error: impl Fn(&flights::FlightRow) -> Option<f64>,
) -> Option<(usize, f64, f64, f64)> {
    let e: Vec<f64> = rows.iter().filter(|r| r.split == split && (local || !r.local) && band.is_none_or(|b| r.band() == b)).filter_map(error).collect();
    if e.is_empty() {
        return None;
    }
    let n = e.len() as f64;
    Some((e.len(), e.iter().map(|x| x.abs()).sum::<f64>() / n, e.iter().sum::<f64>() / n, e.iter().map(|x| x.abs()).fold(0.0, f64::max)))
}
