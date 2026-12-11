//! Level-3 (dispersed) flight coverage.

use std::path::PathBuf;

use bowshock_motors::MotorDb;
use bowshock_sim::simulate;
use serde_json::Value;

use super::super::registry::Split;
use super::conditions::launch;
use super::fixture::{need, Setting};
use super::input::input_of;
use super::run::json_files;
use super::{dir, FT};
use super::{indicated_above_pad, SplitLists};

/// The dispersions compared: the app's apogee Monte Carlo (thrust 3 %, dry mass 2 %), with the old scalar drag dispersion (5 %), with the aerodynamic model-form draw instead,
/// and with the thrust draw centred on the delivered impulse (`bowshock_sim::DELIVERED_IMPULSE_BIAS`). Wind, rail, canopy and deployment draws stay 0.
pub fn level3_variants() -> Vec<(&'static str, bowshock_sim::Dispersion)> {
    use bowshock_sim::Dispersion;
    let base = Dispersion { thrust_scale: 0.03, mass: 0.02, ..Dispersion::default() };
    vec![
        ("thrust + mass", base),
        ("+ scalar drag 5 %", Dispersion { cd_scale: 0.05, ..base }),
        ("+ aero model form", Dispersion { aero_model_form: 1.0, ..base }),
        ("+ aero model form, delivered impulse -2.7 %", Dispersion { aero_model_form: 1.0, thrust_bias: bowshock_sim::DELIVERED_IMPULSE_BIAS, ..base }),
    ]
}

/// One flight's predicted apogee distribution, as the instrument reads it (ft above the pad): the 5, 16, 50, 84 and 95 % points, per dispersion variant.
#[derive(Clone, Debug)]
pub struct Level3Row {
    pub id: String,
    pub name: String,
    pub split: Split,
    pub measured_ft: f64,
    pub nominal_ft: f64,
    pub peak_mach: f64,
    pub variants: Vec<(String, [f64; 5])>,
}

impl Level3Row {
    /// Whether the measured apogee lies inside the central 68 % and 90 % interval of `variant`.
    pub fn inside(&self, variant: usize) -> (bool, bool) {
        let q = self.variants[variant].1;
        ((q[1]..=q[3]).contains(&self.measured_ft), (q[0]..=q[4]).contains(&self.measured_ft))
    }
}

/// Flies the Monte Carlo of every fixture that does not need the owner's local RASP file, `runs` flights per variant.
pub fn level3(runs: usize) -> Vec<Level3Row> {
    let db = MotorDb::bundled();
    let lists = SplitLists::load();
    let variants = level3_variants();
    let files: Vec<PathBuf> = json_files(&dir()).into_iter().chain(json_files(&dir().join("ork"))).collect();
    let one = |p: &PathBuf| -> Option<Level3Row> {
        let f = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())).ok()?;
        let id = f["id"].as_str().map(str::to_string)?;
        if lists.split_of(&id) == Split::Sealed {
            return None;
        }
        let launch = launch(&f).ok()?;
        let input = input_of(&f, &launch, &db, None, Setting::Headline).ok()?;
        let measured = need(&f["measured"], "apogee_ft", "measured").ok()?;
        let barometric = f["measured"]["instrument"].as_str().or_else(|| f["measured"]["data"].as_str()).unwrap_or("").to_lowercase().contains("barometric");
        let read = |z: f64| (if barometric { indicated_above_pad(&launch, z) } else { z }) / FT;
        let nominal = simulate(&input).summary;
        let mut out = Vec::new();
        for (name, sigma) in &variants {
            let mut apogees: Vec<f64> = bowshock_sim::monte_carlo(&input, runs, sigma).runs.iter().map(|r| read(r.apogee)).collect();
            apogees.sort_by(f64::total_cmp);
            let at = |q: f64| apogees[((apogees.len() - 1) as f64 * q).round() as usize];
            out.push((name.to_string(), [at(0.05), at(0.16), at(0.5), at(0.84), at(0.95)]));
        }
        Some(Level3Row {
            name: f["name"].as_str().unwrap_or(&id).to_string(),
            split: lists.split_of(&id),
            id,
            measured_ft: measured,
            nominal_ft: read(nominal.apogee),
            peak_mach: nominal.max_mach,
            variants: out,
        })
    };
    // `monte_carlo` already spreads its runs over the cores: the flights go one after another
    files.iter().filter_map(one).collect()
}

/// The fraction of flights of `split` (all when `None`) with the measured apogee inside the 68 % and 90 % interval of variant `v`, and the number of flights.
pub fn level3_coverage(rows: &[Level3Row], split: Option<Split>, v: usize) -> (usize, f64, f64) {
    let sel: Vec<&Level3Row> = rows.iter().filter(|r| split.is_none_or(|s| r.split == s)).collect();
    let n = sel.len().max(1) as f64;
    (sel.len(), sel.iter().filter(|r| r.inside(v).0).count() as f64 / n, sel.iter().filter(|r| r.inside(v).1).count() as f64 / n)
}

/// The fraction of flights of `split` (all when `None`) whose measured apogee lies below the median of variant `v`: 0.5 for a prediction centred on the flights.
pub fn level3_below_median(rows: &[Level3Row], split: Option<Split>, v: usize) -> f64 {
    let sel: Vec<&Level3Row> = rows.iter().filter(|r| split.is_none_or(|s| r.split == s)).collect();
    sel.iter().filter(|r| r.measured_ft < r.variants[v].1[2]).count() as f64 / sel.len().max(1) as f64
}

/// `tests/data/validation/level3.json`: the stored intervals (the table of `docs/aero-calibration.md`).
pub fn level3_path() -> PathBuf {
    super::super::registry::root().join("level3.json")
}

pub fn level3_json(rows: &[Level3Row], runs: usize) -> Value {
    let variants = level3_variants();
    let cov = |split: Option<Split>| -> Vec<Value> {
        (0..variants.len())
            .map(|v| {
                let (n, c68, c90) = level3_coverage(rows, split, v);
                serde_json::json!({ "variant": variants[v].0, "flights": n, "inside_68": c68, "inside_90": c90, "below_median": level3_below_median(rows, split, v) })
            })
            .collect()
    };
    serde_json::json!({
        "note": "Level 3 of the calibration (docs/aero-calibration.md): the central 68 % and 90 % apogee intervals of the dispersion Monte Carlo (thrust 3 %, dry mass 2 %, and the drag dispersion of each variant; the last variant centres the thrust draw on the published delivered impulse, 2.7 % below the certified one) against the measured apogee of each flight fixture, written by `scorecard --level3`; `below_median` is the fraction of flights whose measured apogee is below the predicted median (0.5 for a centred prediction). Evaluation only.",
        "runs_per_variant": runs,
        "coverage": { "all": cov(None), "training": cov(Some(Split::Training)), "holdout": cov(Some(Split::Holdout)) },
        "flights": rows.iter().map(|r| serde_json::json!({
            "id": r.id, "name": r.name, "split": r.split.name(), "measured_ft": r.measured_ft, "nominal_ft": r.nominal_ft, "peak_mach": r.peak_mach,
            "intervals": r.variants.iter().map(|(n, q)| serde_json::json!({ "variant": n, "p05": q[0], "p16": q[1], "p50": q[2], "p84": q[3], "p95": q[4] })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}
