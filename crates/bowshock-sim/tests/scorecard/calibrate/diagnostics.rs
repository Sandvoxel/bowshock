//! Layer-3 diagnostics: tau per band, coverage, inflation and residual structure.

use std::collections::BTreeMap;

use bowshock_sim::aero::calibration::{distance, Inflation, BANDS, FEATURES, TAU_PRIOR};
use serde_json::{json, Value};

use super::data::Dataset;
use super::model::FoldOut;
use super::{MIN_CONFIGS, PRIOR_WEIGHT};

/// Feature rows of the training configurations (at most 12 per configuration, evenly over their Mach numbers).
pub(super) fn training_rows(d: &Dataset) -> Vec<(usize, [f64; 8])> {
    let mut rows = Vec::new();
    for c in 0..d.names.len() {
        let mut feats: Vec<(f64, [f64; 8])> = d.obs.iter().filter(|o| o.config == c).map(|o| (o.mach, o.feat)).collect();
        feats.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1[0].total_cmp(&b.1[0])));
        feats.dedup_by(|a, b| a.1.iter().zip(&b.1).all(|(x, y)| (x - y).abs() < 0.02));
        let step = (feats.len() as f64 / 12.0).max(1.0);
        let mut k = 0.0;
        while (k as usize) < feats.len() {
            rows.push((c, feats[k as usize].1));
            k += step;
        }
    }
    rows
}

pub(super) fn feature_sd(rows: &[(usize, [f64; 8])]) -> Vec<f64> {
    (0..8)
        .map(|k| {
            let n = rows.len() as f64;
            let mean = rows.iter().map(|r| r.1[k]).sum::<f64>() / n;
            ((rows.iter().map(|r| (r.1[k] - mean).powi(2)).sum::<f64>() / n).sqrt()).max(1e-3)
        })
        .collect()
}

pub(super) fn infl_of(inf: &Inflation, rows: &[Vec<f64>], feat: &[f64; 8]) -> f64 {
    inf.factor(distance(rows, &inf.sd, feat))
}

/// Standardised-residual summaries.
pub(super) struct Coverage {
    pub(super) c68: f64,
    pub(super) c90: f64,
    pub(super) n: usize,
    pub(super) bands: [(usize, f64, f64); BANDS],
}

/// Coverage of the 68 % and 90 % central intervals, each configuration weighted equally: `points` are `(config, band, residual, sd_without_tau, tau_i)`.
pub(super) fn coverage(points: &[(usize, usize, f64, f64, f64)], kappa: f64) -> Coverage {
    let mut per: BTreeMap<usize, Vec<(usize, bool, bool)>> = BTreeMap::new();
    for &(c, band, e, sd0, tau) in points {
        let sd = (sd0 * sd0 + (kappa * tau).powi(2)).sqrt();
        per.entry(c).or_default().push((band, e.abs() <= 1.0 * sd, e.abs() <= 1.644_853_6 * sd));
    }
    let mut bands = [(0usize, 0.0, 0.0); BANDS];
    let mut band_cfg = [0usize; BANDS];
    let (mut c68, mut c90) = (0.0, 0.0);
    for pts in per.values() {
        let n = pts.len() as f64;
        c68 += pts.iter().filter(|p| p.1).count() as f64 / n;
        c90 += pts.iter().filter(|p| p.2).count() as f64 / n;
        for b in 0..BANDS {
            let inb: Vec<_> = pts.iter().filter(|p| p.0 == b).collect();
            if !inb.is_empty() {
                let m = inb.len() as f64;
                bands[b].0 += inb.len();
                bands[b].1 += inb.iter().filter(|p| p.1).count() as f64 / m;
                bands[b].2 += inb.iter().filter(|p| p.2).count() as f64 / m;
                band_cfg[b] += 1;
            }
        }
    }
    let nc = per.len().max(1) as f64;
    for b in 0..BANDS {
        let k = band_cfg[b].max(1) as f64;
        bands[b].1 /= k;
        bands[b].2 /= k;
    }
    Coverage { c68: c68 / nc, c90: c90 / nc, n: points.len(), bands }
}

pub(super) fn tau_at(tau: &[f64; BANDS], w: &[f64; BANDS]) -> f64 {
    w.iter().zip(tau).map(|(w, t)| w * t * t).sum::<f64>().sqrt()
}

/// `tau` per band from LOCO residuals: per configuration and band the mean of `(e^2 - data variance - parameter variance) / inflation^2`, configurations
/// weighted equally; shrunk towards the literature value with [`PRIOR_WEIGHT`] pseudo-configurations when at least [`MIN_CONFIGS`] inform the band, the prior as is otherwise.
pub(super) fn estimate_tau(d: &Dataset, q: usize, folds: &[FoldOut], infl: &[f64]) -> ([f64; BANDS], [usize; BANDS]) {
    let mut sum = [0.0; BANDS];
    let mut n = [0usize; BANDS];
    for f in folds {
        let mut per = [(0.0, 0usize); BANDS];
        for &(i, e, vd, vp) in &f.points {
            let b = d.obs[i].band;
            per[b].0 += (e * e - vd - vp) / (infl[i] * infl[i]);
            per[b].1 += 1;
        }
        for b in 0..BANDS {
            if per[b].1 >= 2 {
                sum[b] += per[b].0 / per[b].1 as f64;
                n[b] += 1;
            }
        }
    }
    let mut tau = TAU_PRIOR[q];
    for b in 0..BANDS {
        if n[b] >= MIN_CONFIGS {
            let est = (sum[b] / n[b] as f64).max(0.0);
            let s2 = TAU_PRIOR[q][b].powi(2);
            tau[b] = ((n[b] as f64 * est + PRIOR_WEIGHT * s2) / (n[b] as f64 + PRIOR_WEIGHT)).sqrt();
        }
    }
    (tau, n)
}

/// The inflation of `tau` that brings the LOCO coverage of the 90 % interval to 0.90 (1 when it already holds): a Jackknife+-style conformal calibration of the
/// interval scale from the leave-one-configuration-out residuals (Barber et al. 2021).
pub(super) fn jackknife_factor(points: &[(usize, usize, f64, f64, f64)]) -> f64 {
    if coverage(points, 1.0).c90 >= 0.90 {
        return 1.0;
    }
    let (mut lo, mut hi) = (1.0, 8.0);
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if coverage(points, mid).c90 >= 0.90 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// Do the leave-one-configuration-out residuals line up with a geometric feature? The mean residual of each configuration against the configuration's mean of each
/// feature of [`FEATURES`] (Pearson r over the configurations), and the configurations with the largest mean residual. A strong correlation is a physics gap, not a new factor.
pub(super) fn residual_structure(d: &Dataset, folds: &[FoldOut]) -> Value {
    let rows: Vec<(usize, f64, [f64; 8])> = folds
        .iter()
        .map(|f| {
            let n = f.points.len() as f64;
            let e = f.points.iter().map(|p| p.1).sum::<f64>() / n;
            let mut feat = [0.0; 8];
            for p in &f.points {
                for k in 0..8 {
                    feat[k] += d.obs[p.0].feat[k] / n;
                }
            }
            (f.config, e, feat)
        })
        .collect();
    let n = rows.len() as f64;
    let me = rows.iter().map(|r| r.1).sum::<f64>() / n;
    let corr: Vec<Value> = (0..8)
        .map(|k| {
            let mf = rows.iter().map(|r| r.2[k]).sum::<f64>() / n;
            let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
            for r in &rows {
                sxy += (r.2[k] - mf) * (r.1 - me);
                sxx += (r.2[k] - mf).powi(2);
                syy += (r.1 - me).powi(2);
            }
            let r = if sxx > 1e-12 && syy > 1e-12 { sxy / (sxx * syy).sqrt() } else { 0.0 };
            json!({ "feature": FEATURES[k], "r": round(r, 3), "structured": r.abs() > 0.6 })
        })
        .collect();
    let mut worst: Vec<&(usize, f64, [f64; 8])> = rows.iter().collect();
    worst.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    json!({
        "configurations": rows.len(),
        "mean_residual": round(me, 4),
        "correlation_with_features": corr,
        "largest_mean_residuals": worst.iter().take(4).map(|r| json!({ "config": d.names[r.0], "mean_residual": round(r.1, 4) })).collect::<Vec<_>>(),
    })
}

pub(super) fn loco_rms(folds: &[FoldOut]) -> f64 {
    let per: Vec<f64> = folds.iter().map(|f| f.points.iter().map(|p| p.1 * p.1).sum::<f64>() / f.points.len().max(1) as f64).collect();
    (per.iter().sum::<f64>() / per.len().max(1) as f64).sqrt()
}

pub(super) fn round(x: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (x * k).round() / k
}
