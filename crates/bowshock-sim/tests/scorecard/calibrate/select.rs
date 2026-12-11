//! Greedy forward selection of factor groups by LOCO ELPD.

use bowshock_sim::aero::calibration::FACTORS;

use super::data::{Block, Dataset};
use super::model::{fit, loco, Fit, FoldOut};
use super::numerics::normal_cdf;
use super::{GROUPS, MIN_CONFIGS, QUANTITY_NAMES, SENSITIVITY};

/// Training configurations that inform factor `f`: those with a point where the factor moves the quantity by at least [`SENSITIVITY`] per unit.
pub(super) fn informing(d: &Dataset, f: usize) -> usize {
    let q = FACTORS[f].term.quantity();
    let mut seen: Vec<usize> = d.obs.iter().filter(|o| o.q == q && o.x[f].abs() >= SENSITIVITY[q]).map(|o| o.config).collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

#[derive(Clone, Debug)]
pub(super) struct GroupResult {
    pub(super) name: &'static str,
    pub(super) factors: Vec<usize>,
    /// Identified factors the fit used.
    pub(super) used: Vec<usize>,
    pub(super) step: usize,
    pub(super) delta: f64,
    pub(super) se: f64,
    pub(super) max_bound_mass: f64,
    pub(super) accepted: bool,
    pub(super) reason: String,
}

/// The posterior mass of each factor beyond its bound under the full-training posterior.
pub(super) fn bound_mass(f: &Fit) -> Vec<(usize, f64)> {
    let p = f.active.len();
    f.active
        .iter()
        .enumerate()
        .map(|(j, &k)| {
            let (m, sd, b) = (f.mean[j], f.cov[j * p + j].sqrt(), FACTORS[k].bound);
            (k, 1.0 - (normal_cdf((b - m) / sd) - normal_cdf((-b - m) / sd)))
        })
        .collect()
}

pub(super) fn elpd_delta(a: &[FoldOut], base: &[FoldOut]) -> (f64, f64) {
    let diff: Vec<f64> = a.iter().zip(base).map(|(x, y)| x.logpdf - y.logpdf).collect();
    let n = diff.len() as f64;
    let sum: f64 = diff.iter().sum();
    let mean = sum / n;
    let var = diff.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (sum, (n * var).sqrt())
}

pub(super) struct Selected {
    pub(super) active: Vec<usize>,
    /// Final LOCO predictions (of `active`).
    pub(super) folds: Vec<FoldOut>,
    /// LOCO predictions of the physics-only model.
    pub(super) baseline: Vec<FoldOut>,
    pub(super) groups: Vec<GroupResult>,
    pub(super) fit: Fit,
    /// The model without factors, fitted on all the training configurations.
    pub(super) base_fit: Fit,
}

pub(super) fn select(d: &Dataset, q: usize, log: &mut dyn FnMut(String)) -> Selected {
    let blocks = d.blocks(q);
    let all: Vec<&Block> = blocks.iter().collect();
    let base_fit = fit(d, &all, q, &[], None, 400).expect("baseline fit");
    log(format!(
        "  {}: {} configurations, {} points; baseline tau {:?} rho {:.2}",
        QUANTITY_NAMES[q],
        blocks.len(),
        d.obs.iter().filter(|o| o.q == q).count(),
        base_fit.hyper.tau.map(|t| (t * 1000.0).round() / 1000.0),
        base_fit.hyper.rho
    ));
    let baseline = loco(d, &blocks, q, &[], Some(&base_fit.hyper));
    let mut current: Vec<usize> = Vec::new();
    let mut current_folds: Vec<FoldOut> = loco(d, &blocks, q, &[], Some(&base_fit.hyper));
    let mut results: Vec<GroupResult> = Vec::new();
    let mut remaining: Vec<usize> = (0..GROUPS.len()).filter(|&g| GROUPS[g].1 == q).collect();
    let mut step = 0;
    // factors identified by enough configurations
    let identified = |g: usize| -> (Vec<usize>, Vec<(usize, usize)>) {
        let counts: Vec<(usize, usize)> = GROUPS[g].2.iter().map(|&f| (f, informing(d, f))).collect();
        (counts.iter().filter(|c| c.1 >= MIN_CONFIGS).map(|c| c.0).collect(), counts)
    };
    for &g in &remaining {
        let (_, counts) = identified(g);
        log(format!(
            "    group {}: configurations informing each factor {:?}",
            GROUPS[g].0,
            counts.iter().map(|(f, n)| format!("{}={n}", FACTORS[*f].name)).collect::<Vec<_>>()
        ));
    }
    loop {
        step += 1;
        let mut best: Option<(usize, Vec<FoldOut>, f64, f64, f64, Vec<usize>)> = None;
        let mut tested = Vec::new();
        for &g in &remaining {
            let (used, _) = identified(g);
            if used.is_empty() {
                continue;
            }
            let mut active = current.clone();
            active.extend(&used);
            let Some(full) = fit(d, &all, q, &active, Some(&base_fit.hyper), 300) else { continue };
            let mass = bound_mass(&full).into_iter().filter(|(k, _)| used.contains(k)).map(|m| m.1).fold(0.0, f64::max);
            let folds = loco(d, &blocks, q, &active, Some(&base_fit.hyper));
            let (delta, se) = elpd_delta(&folds, &current_folds);
            if std::env::var_os("CALIB_DEBUG").is_some() {
                for (a, b) in folds.iter().zip(&current_folds) {
                    log(format!(
                        "        {:<34} n {:>3} logpdf {:>10.1} -> {:>10.1}  tau {:?}",
                        d.names[a.config],
                        a.points.len(),
                        b.logpdf,
                        a.logpdf,
                        a.hyper.tau.map(|t| (t * 100.0).round() / 100.0)
                    ));
                }
            }
            log(format!("    step {step} + {}: dELPD {delta:+.1} (se {se:.1}, {:.1} se), bound mass {:.3}", GROUPS[g].0, delta / se.max(1e-9), mass));
            let passes = delta >= 2.0 * se && delta > 0.0 && mass < 0.05;
            tested.push((g, delta, se, mass, passes, used.clone()));
            if passes && best.as_ref().is_none_or(|b| delta / se > b.2 / b.3) {
                best = Some((g, folds, delta, se, mass, used));
            }
        }
        for (g, delta, se, mass, passes, used) in tested {
            if best.as_ref().is_some_and(|b| b.0 == g) {
                continue;
            }
            let reason = if !passes {
                if mass >= 0.05 {
                    format!("{:.0} % of the posterior beyond a bound", 100.0 * mass)
                } else {
                    format!("LOCO ELPD change {delta:+.1} is {:.1} standard errors (needs 2)", delta / se.max(1e-9))
                }
            } else {
                "passes but a better group was added first".to_string()
            };
            results.retain(|r| r.name != GROUPS[g].0);
            results.push(GroupResult {
                name: GROUPS[g].0,
                factors: GROUPS[g].2.to_vec(),
                used,
                step,
                delta,
                se,
                max_bound_mass: mass,
                accepted: false,
                reason,
            });
        }
        let Some((g, folds, delta, se, mass, used)) = best else { break };
        results.retain(|r| r.name != GROUPS[g].0);
        results.push(GroupResult {
            name: GROUPS[g].0,
            factors: GROUPS[g].2.to_vec(),
            used: used.clone(),
            step,
            delta,
            se,
            max_bound_mass: mass,
            accepted: true,
            reason: format!("LOCO ELPD +{delta:.1} ({:.1} se), bound mass {:.3}", delta / se.max(1e-9), mass),
        });
        current.extend(&used);
        current_folds = folds;
        remaining.retain(|&r| r != g);
    }
    for &g in &remaining {
        let (used, counts) = identified(g);
        if used.is_empty() {
            results.retain(|r| r.name != GROUPS[g].0);
            results.push(GroupResult {
                name: GROUPS[g].0,
                factors: GROUPS[g].2.to_vec(),
                used,
                step: 0,
                delta: 0.0,
                se: 0.0,
                max_bound_mass: 0.0,
                accepted: false,
                reason: format!("not identified: configurations informing each factor {:?}", counts.iter().map(|c| c.1).collect::<Vec<_>>()),
            });
        }
    }
    let fitted = fit(d, &all, q, &current, Some(&base_fit.hyper), 400).expect("final fit");
    Selected { active: current, folds: current_folds, baseline, groups: results, fit: fitted, base_fit }
}
