//! The training fit: runs selection and writes `data/aero-calibration.json`.

use std::collections::BTreeMap;

use bowshock_sim::aero::calibration::{
    Calibration, FactorFit, Factors, Gibbs, Inflation, QuantityUncertainty, SplitNames, Uncertainty, BANDS, BAND_CENTRES, BAND_NAMES, FACTORS, FEATURES,
    TAU_PRIOR,
};
use serde_json::{json, Value};

use super::super::registry::{Config, Split};
use super::data::Dataset;
use super::diagnostics::{coverage, estimate_tau, feature_sd, infl_of, jackknife_factor, loco_rms, residual_structure, round, tau_at, training_rows};
use super::hashing::registry_hashes;
use super::model::FoldOut;
use super::select::{informing, select};
use super::{json_path, EPS, FLOOR, GROUPS, KEYS, MIN_CONFIGS, NF, PRIOR_WEIGHT, SENSITIVITY};

/// Stage one: the fit on the training configurations. Writes `data/aero-calibration.json` (factors not yet tested on the holdout are `accepted` but the file says
/// `holdout_evaluated: false` and `enabled_by_default: false`). Returns the text of the log.
pub fn fit_training(configs: &[Config]) -> Result<String, String> {
    if let Ok(text) = std::fs::read_to_string(json_path()) {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            if v["evidence"]["holdout_evaluated"].as_bool() == Some(true) && std::env::var_os("BOWSHOCK_NEW_CALIBRATION_VERSION").is_none() {
                return Err("the holdout was already evaluated for the stored calibration: it is burned. A new fit needs new sealed data (set BOWSHOCK_NEW_CALIBRATION_VERSION=1 to refit knowingly)".into());
            }
        }
    }
    // a sensitivity run (not written): `CALIB_EXCLUDE=name,name` leaves those training configurations out
    let exclude: Vec<String> = std::env::var("CALIB_EXCLUDE").map(|v| v.split(',').map(str::to_string).collect()).unwrap_or_default();
    let training: Vec<&Config> = configs.iter().filter(|c| c.split == Split::Training && !exclude.contains(&c.name)).collect();
    let mut out = String::new();
    let mut log = |s: String| {
        println!("{s}");
        out += &s;
        out.push('\n');
    };
    log(format!("fitting {} training configurations (holdout not read)", training.len()));
    let d = Dataset::build(&training, &Factors::zero());
    log(format!("{} observations", d.obs.len()));
    let rows = training_rows(&d);
    let sd = feature_sd(&rows);
    let row_vecs: Vec<(usize, Vec<f64>)> = rows.iter().map(|r| (r.0, r.1.to_vec())).collect();
    let inflation = Inflation {
        gain: 0.5,
        cap: 3.0,
        unvalidated: 1.5,
        features: FEATURES.iter().map(|s| s.to_string()).collect(),
        sd: sd.iter().map(|x| round(*x, 4)).collect(),
        training: row_vecs.iter().map(|r| r.1.iter().map(|x| round(*x, 4)).collect()).collect(),
    };
    // inflation of every training observation against the other configurations
    let infl: Vec<f64> = d
        .obs
        .iter()
        .map(|o| {
            let others: Vec<Vec<f64>> = row_vecs.iter().filter(|r| r.0 != o.config).map(|r| r.1.clone()).collect();
            infl_of(&inflation, &others, &o.feat)
        })
        .collect();

    let infl_stats = {
        let mut v = infl.clone();
        v.sort_by(f64::total_cmp);
        let at = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
        json!({ "median": round(at(0.5), 3), "p90": round(at(0.9), 3), "max": round(at(1.0), 3), "training_rows": rows.len(), "feature_sd": sd.iter().map(|x| round(*x, 3)).collect::<Vec<_>>() })
    };
    log(format!("  extrapolation inflation of the training points against the other configurations: {infl_stats}"));
    let mut selected = Vec::new();
    for q in 0..3 {
        selected.push(select(&d, q, &mut log));
    }

    let mut quantities = BTreeMap::new();
    let mut evidence_q = serde_json::Map::new();
    let mut fallback = serde_json::Map::new();
    let mut config_means: Vec<BTreeMap<usize, f64>> = Vec::new();
    let mut structure = serde_json::Map::new();
    for q in 0..3 {
        let s = &selected[q];
        let blocks_n = d.blocks(q).len();
        let (tau, nc) = estimate_tau(&d, q, &s.folds, &infl);
        let (tau_base, nc_base) = estimate_tau(&d, q, &s.baseline, &infl);
        let (dr, infl_r) = (&d, &infl);
        let points = move |folds: &[FoldOut], tau: &[f64; BANDS]| -> Vec<(usize, usize, f64, f64, f64)> {
            folds
                .iter()
                .flat_map(|f| {
                    f.points.iter().map(|&(i, e, vd, vp)| {
                        let o = &dr.obs[i];
                        (o.config, o.band, e, (vd + vp).sqrt(), tau_at(tau, &o.w) * infl_r[i])
                    })
                })
                .collect()
        };
        let pts = points(&s.folds, &tau);
        let jk = jackknife_factor(&pts);
        let cov1 = coverage(&pts, 1.0);
        let cov_final = coverage(&pts, jk);
        let pts_base = points(&s.baseline, &tau_base);
        let jk_base = jackknife_factor(&pts_base);
        log(format!(
            "  {} final model {:?}: LOCO rms {:.4} (physics-only {:.4}); tau {:?} (configs {:?}); coverage 68/90 before inflation {:.2}/{:.2}, jackknife {:.2}, after {:.2}/{:.2}",
            KEYS[q],
            s.active.iter().map(|&f| FACTORS[f].name).collect::<Vec<_>>(),
            loco_rms(&s.folds),
            loco_rms(&s.baseline),
            tau.map(|t| round(t, 3)),
            nc,
            cov1.c68,
            cov1.c90,
            jk,
            cov_final.c68,
            cov_final.c90
        ));
        // configuration means of the standardised LOCO residuals (for the correlation of the configuration effects)
        let mut means = BTreeMap::new();
        for f in &s.folds {
            let z: f64 = f.points.iter().map(|&(i, e, vd, vp)| e / (vd + vp + (tau_at(&tau, &d.obs[i].w) * infl[i]).powi(2)).sqrt()).sum::<f64>()
                / f.points.len() as f64;
            means.insert(f.config, z);
        }
        config_means.push(means);
        structure.insert(KEYS[q].to_string(), residual_structure(&d, &s.folds));
        quantities.insert(
            KEYS[q].to_string(),
            QuantityUncertainty {
                unit: if q < 2 { "log" } else { "cal" }.into(),
                tau: tau.map(|t| round(t * jk, 5)),
                tau_prior: TAU_PRIOR[q],
                tau_source: (0..BANDS).map(|b| if nc[b] >= MIN_CONFIGS { "loco" } else { "prior" }.to_string()).collect(),
                shared_fraction: round(s.fit.hyper.rho, 3),
                jackknife: round(jk, 4),
            },
        );
        let group_json: Vec<Value> = s
            .groups
            .iter()
            .map(|g| {
                json!({ "group": g.name, "factors": g.factors.iter().map(|&f| FACTORS[f].name).collect::<Vec<_>>(), "fitted": g.used.iter().map(|&f| FACTORS[f].name).collect::<Vec<_>>(),
                    "step": g.step, "delta_elpd": round(g.delta, 2), "se": round(g.se, 2), "max_bound_mass": round(g.max_bound_mass, 4), "accepted": g.accepted, "reason": g.reason })
            })
            .collect();
        let sum_elpd = |f: &[FoldOut]| f.iter().map(|x| x.logpdf).sum::<f64>();
        evidence_q.insert(
            KEYS[q].to_string(),
            json!({
                "configurations": blocks_n,
                "points": d.obs.iter().filter(|o| o.q == q).count(),
                "factors_accepted": s.active.iter().map(|&f| FACTORS[f].name).collect::<Vec<_>>(),
                "loco_elpd_physics_only": round(sum_elpd(&s.baseline), 2),
                "loco_elpd_final": round(sum_elpd(&s.folds), 2),
                "loco_rms_physics_only": round(loco_rms(&s.baseline), 5),
                "loco_rms_final": round(loco_rms(&s.folds), 5),
                "groups": group_json,
                "tau_reml_full_fit": s.fit.hyper.tau.map(|t| round(t, 4)),
                "tau_reml_physics_only": s.base_fit.hyper.tau.map(|t| round(t, 4)),
                "rho_physics_only": round(s.base_fit.hyper.rho, 3),
                "tau_loco": tau.map(|t| round(t, 5)),
                "tau_configs": nc,
                "loco_coverage_before_inflation": { "c68": round(cov1.c68, 3), "c90": round(cov1.c90, 3), "points": cov1.n },
                "loco_coverage_final": { "c68": round(cov_final.c68, 3), "c90": round(cov_final.c90, 3),
                    "bands": cov_final.bands.iter().map(|b| json!({ "points": b.0, "c68": round(b.1, 3), "c90": round(b.2, 3) })).collect::<Vec<_>>() },
            }),
        );
        fallback.insert(
            KEYS[q].to_string(),
            json!({ "tau": tau_base.map(|t| round(t * jk_base, 5)), "tau_source": (0..BANDS).map(|b| if nc_base[b] >= MIN_CONFIGS { "loco" } else { "prior" }).collect::<Vec<_>>(),
                "shared_fraction": round(s.base_fit.hyper.rho, 3), "jackknife": round(jk_base, 4) }),
        );
    }

    // correlation of the configuration effects, shrunk towards independence (LKJ(4)-like prior sample size)
    let mut corr = [[0.0; 3]; 3];
    for a in 0..3 {
        corr[a][a] = 1.0;
        for b in 0..a {
            let shared: Vec<(f64, f64)> = config_means[a].iter().filter_map(|(c, x)| config_means[b].get(c).map(|y| (*x, *y))).collect();
            let n = shared.len() as f64;
            if shared.len() >= 5 {
                let (mx, my) = (shared.iter().map(|p| p.0).sum::<f64>() / n, shared.iter().map(|p| p.1).sum::<f64>() / n);
                let (sxy, sxx, syy) =
                    shared.iter().fold((0.0, 0.0, 0.0), |s, p| (s.0 + (p.0 - mx) * (p.1 - my), s.1 + (p.0 - mx).powi(2), s.2 + (p.1 - my).powi(2)));
                let r = (sxy / (sxx * syy).sqrt().max(1e-12)).clamp(-0.99, 0.99);
                let z = 0.5 * ((1.0 + r) / (1.0 - r)).ln() * n / (n + 8.0);
                let rho = z.tanh();
                corr[a][b] = round(rho, 3);
                corr[b][a] = corr[a][b];
            }
            log(format!("  correlation {}-{}: {} configurations in common, shrunk {:.3}", KEYS[a], KEYS[b], shared.len(), corr[a][b]));
        }
    }

    // the factors
    let mut factors = Vec::new();
    let mut cov = vec![vec![0.0; NF]; NF];
    for (k, def) in FACTORS.iter().enumerate() {
        let q = def.term.quantity();
        let s = &selected[q];
        let n_cfg = informing(&d, k);
        let group = GROUPS.iter().find(|g| g.2.contains(&k)).expect("group");
        let res = s.groups.iter().find(|g| g.name == group.0);
        let (status, reason, mean, sd_f) = if let Some(j) = s.fit.active.iter().position(|&a| a == k) {
            let p = s.fit.active.len();
            ("accepted", res.map_or(String::new(), |r| r.reason.clone()), s.fit.mean[j].clamp(-def.bound, def.bound), s.fit.cov[j * p + j].sqrt())
        } else if n_cfg < MIN_CONFIGS {
            ("prior-only", format!("only {n_cfg} training configurations inform it (needs {MIN_CONFIGS})"), 0.0, def.prior_sd)
        } else {
            ("rejected", res.map_or(String::new(), |r| r.reason.clone()), 0.0, def.prior_sd)
        };
        factors.push(FactorFit {
            name: def.name.into(),
            term: def.term,
            bands: def.bands.to_vec(),
            prior_sd: def.prior_sd,
            bound: def.bound,
            status: status.into(),
            reason,
            mean: round(mean, 5),
            sd: round(sd_f, 5),
            n_configs: n_cfg,
        });
        cov[k][k] = def.prior_sd.powi(2);
    }
    for q in 0..3 {
        let s = &selected[q];
        let p = s.fit.active.len();
        for (a, &fa) in s.fit.active.iter().enumerate() {
            for (b, &fb) in s.fit.active.iter().enumerate() {
                cov[fa][fb] = round(s.fit.cov[a * p + b], 8);
            }
        }
    }
    let any = factors.iter().any(|f| f.status == "accepted");
    let calibration = Calibration {
        schema: 1,
        description: format!(
            "Own calibration of the published terms, fitted by `scorecard --calibrate` on {} training configurations ({} observations); {}.",
            training.len(),
            d.obs.len(),
            if any {
                "factors accepted by the leave-one-configuration-out rule, awaiting the single holdout evaluation"
            } else {
                "no factor accepted: physics-only model with the model-form uncertainty"
            }
        ),
        enabled_by_default: false,
        split: SplitNames {
            training: configs.iter().filter(|c| c.split == Split::Training).map(|c| c.name.clone()).collect(),
            holdout: configs.iter().filter(|c| c.split == Split::Holdout).map(|c| c.name.clone()).collect(),
        },
        data_hashes: registry_hashes(),
        bands: BAND_NAMES.iter().zip(BAND_CENTRES).map(|(n, c)| (n.to_string(), c)).collect(),
        factors,
        covariance: cov,
        uncertainty: Uncertainty { gibbs: Gibbs::DESIGN, quantities, correlation: corr, inflation },
        evidence: json!({
            "holdout_evaluated": false,
            "stage": "training fit",
            "quantities": Value::Object(evidence_q),
            "physics_only_fallback": Value::Object(fallback),
            "residual_structure": Value::Object(structure),
            "inflation_loco": infl_stats,
            "settings": { "floor": FLOOR, "eps": EPS, "min_configs": MIN_CONFIGS, "prior_weight": PRIOR_WEIGHT, "sensitivity": SENSITIVITY },
        }),
    };
    if !exclude.is_empty() {
        log(format!("sensitivity run without {exclude:?}: nothing written"));
        return Ok(out);
    }
    write_json(&calibration)?;
    log(format!("wrote {}", json_path().display()));
    Ok(out)
}

pub(super) fn write_json(c: &Calibration) -> Result<(), String> {
    let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())? + "\n";
    std::fs::write(json_path(), text).map_err(|e| format!("{}: {e}", json_path().display()))
}
