//! Scores the written calibration on the holdout configurations.

use std::collections::BTreeMap;

use bowshock_sim::aero::calibration::{Calibration, FACTORS};
use bowshock_sim::{Aero, Vehicle};
use serde_json::{json, Value};

use super::super::registry::{Config, Split};
use super::super::stats::{self, Scorecard};
use super::data::Dataset;
use super::diagnostics::{coverage, infl_of, round, tau_at};
use super::training::write_json;
use super::{json_path, FLOOR, KEYS, NF};

/// What the holdout stage reports.
pub struct HoldoutReport {
    pub log: String,
}

/// Stage two, run **once** per calibration: the final model on the holdout. Reverts a quantity's factors when its holdout headline is worse than physics-only, records
/// the coverage of the intervals, sets `enabled_by_default` and `holdout_evaluated` and rewrites the file.
pub fn holdout(configs: &[Config]) -> Result<HoldoutReport, String> {
    let text = std::fs::read_to_string(json_path()).map_err(|e| format!("{}: {e}", json_path().display()))?;
    let mut cal = Calibration::from_json(&text)?;
    if cal.evidence["holdout_evaluated"].as_bool() == Some(true) {
        return Err("the holdout was already evaluated for this calibration (it is burned); refit with new sealed data before looking again".into());
    }
    let mut out = String::new();
    let mut log = |s: String| {
        println!("{s}");
        out += &s;
        out.push('\n');
    };
    let hold: Vec<&Config> = configs.iter().filter(|c| c.split == Split::Holdout).collect();
    // headlines: physics-only against the candidate factors
    let theta = cal.factors_in_use();
    let phys = |v: &Vehicle| Aero::new(v).physics_only();
    let calibrated = |v: &Vehicle| Aero::new(v).with_factors(theta.clone());
    let headline = |split: Split, make: &dyn Fn(&Vehicle) -> Aero| -> BTreeMap<&'static str, f64> {
        let cfgs: Vec<&Config> = configs.iter().filter(|c| c.split == split).collect();
        let card = Scorecard { points: cfgs.iter().flat_map(|c| stats::evaluate_with(c, make)).collect() };
        stats::HEADLINES.iter().filter_map(|(name, qs)| card.headline(split, qs).map(|s| (*name, s.rms_z))).collect()
    };
    let hold_phys = headline(Split::Holdout, &phys);
    let hold_cal = headline(Split::Holdout, &calibrated);
    let train_phys = headline(Split::Training, &phys);
    let train_cal = headline(Split::Training, &calibrated);
    let quantity_headline = ["CD", "CNa", "Xcp_cal"];
    let mut reverted = [false; 3];
    let mut table = Vec::new();
    for q in 0..3 {
        let name = quantity_headline[q];
        let (p, c) = (hold_phys.get(name).copied().unwrap_or(f64::NAN), hold_cal.get(name).copied().unwrap_or(f64::NAN));
        let has = cal.factors.iter().zip(FACTORS.iter()).any(|(f, d)| f.status == "accepted" && d.term.quantity() == q);
        log(format!("  holdout {name}: physics-only rms z {p:.3}, calibrated {c:.3}; training {:.3} -> {:.3}", train_phys[name], train_cal[name]));
        table.push(json!({ "headline": name, "holdout_physics": round(p, 4), "holdout_calibrated": round(c, 4), "training_physics": round(train_phys[name], 4), "training_calibrated": round(train_cal[name], 4) }));
        if has && (c.is_nan() || c > p) {
            reverted[q] = true;
            log(format!("    {name}: the holdout headline is worse with the factors: reverted to physics-only"));
        }
    }
    for (f, d) in cal.factors.iter_mut().zip(FACTORS.iter()) {
        if f.status == "accepted" && reverted[d.term.quantity()] {
            f.status = "rejected".into();
            f.reason = "holdout headline of its quantity worse than physics-only".into();
            f.mean = 0.0;
        }
    }
    // the physics-only tau for a reverted quantity
    let fallback = cal.evidence["physics_only_fallback"].clone();
    for q in 0..3 {
        if reverted[q] {
            let fb = &fallback[KEYS[q]];
            let u = cal.uncertainty.quantities.get_mut(KEYS[q]).expect("quantity");
            u.tau = serde_json::from_value(fb["tau"].clone()).map_err(|e| e.to_string())?;
            u.tau_source = serde_json::from_value(fb["tau_source"].clone()).map_err(|e| e.to_string())?;
            u.shared_fraction = fb["shared_fraction"].as_f64().unwrap_or(0.5);
            u.jackknife = fb["jackknife"].as_f64().unwrap_or(1.0);
        }
    }
    // coverage of the intervals of the final model on the holdout
    let theta = cal.factors_in_use();
    let d = Dataset::build(&hold, &theta);
    let inf = &cal.uncertainty.inflation;
    let rows = inf.training.clone();
    let mut cov_json = serde_json::Map::new();
    for q in 0..3 {
        let u = &cal.uncertainty.quantities[KEYS[q]];
        let active: Vec<usize> = (0..NF).filter(|&k| cal.factors[k].status == "accepted" && FACTORS[k].term.quantity() == q).collect();
        let points: Vec<(usize, usize, f64, f64, f64)> = d
            .obs
            .iter()
            .filter(|o| o.q == q)
            .map(|o| {
                let vp: f64 = active.iter().map(|&a| active.iter().map(|&b| o.x[a] * cal.covariance[a][b] * o.x[b]).sum::<f64>()).sum();
                let vd = o.sigma * o.sigma + FLOOR[q] * FLOOR[q];
                let tau = tau_at(&u.tau, &o.w) * infl_of(inf, &rows, &o.feat);
                (o.config, o.band, o.r, (vd + vp).sqrt(), tau)
            })
            .collect();
        let c = coverage(&points, 1.0);
        let rms = (points.iter().map(|p| p.2 * p.2).sum::<f64>() / points.len().max(1) as f64).sqrt();
        log(format!(
            "  holdout coverage {}: 68 % -> {:.2}, 90 % -> {:.2} ({} points, {} configurations); rms residual {rms:.4}",
            KEYS[q],
            c.c68,
            c.c90,
            c.n,
            points.iter().map(|p| p.0).collect::<std::collections::BTreeSet<_>>().len()
        ));
        cov_json.insert(
            KEYS[q].into(),
            json!({ "c68": round(c.c68, 3), "c90": round(c.c90, 3), "points": c.n, "rms_residual": round(rms, 5),
                "bands": c.bands.iter().map(|b| json!({ "points": b.0, "c68": round(b.1, 3), "c90": round(b.2, 3) })).collect::<Vec<_>>() }),
        );
    }
    let any = cal.factors.iter().any(|f| f.status == "accepted");
    cal.enabled_by_default = any;
    cal.description = if any {
        format!("{} Holdout evaluated once: the accepted factors are on by default.", cal.description.split(", awaiting").next().unwrap_or(&cal.description))
    } else {
        "Own calibration run: no factor survived the acceptance rules (leave-one-configuration-out ELPD by two standard errors, no posterior mass at a bound, holdout headline not worse). The physics-only model ships, with the model-form uncertainty layer.".to_string()
    };
    if let Value::Object(e) = &mut cal.evidence {
        e.insert("holdout_evaluated".into(), json!(true));
        e.insert("stage".into(), json!("final: holdout evaluated once"));
        e.insert("holdout".into(), json!({ "headlines": table, "coverage": Value::Object(cov_json), "reverted": reverted }));
    }
    write_json(&cal)?;
    log(format!("wrote {}", json_path().display()));
    Ok(HoldoutReport { log: out })
}
