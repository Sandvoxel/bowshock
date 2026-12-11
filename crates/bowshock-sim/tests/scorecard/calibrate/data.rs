//! The training observations and the design matrix built from `Aero`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use bowshock_sim::aero::calibration::{band_weights, features, Factors, Gibbs, BANDS, FACTORS};
use bowshock_sim::{Aero, Vehicle};

use super::super::registry::{Config, Point, Split};
use super::super::stats;
use super::{group_of, EPS, NF};

/// One scored point in the units of the fit.
#[derive(Clone, Debug)]
pub struct Obs {
    pub config: usize,
    /// Calibration quantity: 0 drag, 1 normal force, 2 centre of pressure.
    pub q: usize,
    pub mach: f64,
    pub data: f64,
    /// The model at the base factors, and the residual in the fit's units (`ln(data/model)` for drag and normal force, `data - model` in calibres for the CP).
    pub model: f64,
    pub r: f64,
    /// Standard deviation of the stated measurement in the same units.
    pub sigma: f64,
    /// Derivative of the model (relative for drag and normal force) with respect to each factor.
    pub x: [f64; NF],
    pub w: [f64; BANDS],
    /// Band of the largest weight.
    pub band: usize,
    pub feat: [f64; 8],
}

pub struct Dataset {
    pub obs: Vec<Obs>,
    pub names: Vec<String>,
    pub split: Vec<Split>,
}

/// One (quantity, configuration) group of observations, with the Gibbs kernel between its Mach numbers.
pub(super) struct Block {
    pub(super) config: usize,
    pub(super) q: usize,
    pub(super) idx: Vec<usize>,
    pub(super) g: Vec<f64>,
}

pub(super) fn build_config(ci: usize, c: &Config, base: &Factors) -> Vec<Obs> {
    let wanted = |p: &Point| !p.reference_only && group_of(p.quantity).is_some();
    let make = |theta: Vec<f64>| move |v: &Vehicle| Aero::new(v).with_factors(Factors::new(&theta).expect("factor count"));
    let model = stats::evaluate_where(c, &make(base.values().to_vec()), &wanted);
    let pts: Vec<&Point> = c.points.iter().filter(|p| wanted(p)).collect();
    let mut deriv = vec![[0.0; NF]; pts.len()];
    for f in 0..NF {
        let fq = FACTORS[f].term.quantity();
        let keep = |p: &Point| wanted(p) && group_of(p.quantity) == Some(fq);
        let shifted = |sign: f64| {
            let mut th = base.values().to_vec();
            th[f] += sign * EPS;
            stats::evaluate_where(c, &make(th), &keep)
        };
        let (plus, minus) = (shifted(1.0), shifted(-1.0));
        let mut k = 0;
        for (i, p) in pts.iter().enumerate() {
            if keep(p) {
                deriv[i][f] = (plus[k].model - minus[k].model) / (2.0 * EPS);
                k += 1;
            }
        }
    }
    let mut out = Vec::new();
    for (i, p) in pts.iter().enumerate() {
        let q = group_of(p.quantity).expect("filtered");
        let m = model[i].model;
        let (r, sigma, x) = if q < 2 {
            if !(p.value > 0.0 && m > 0.0) {
                continue;
            }
            let mut x = deriv[i];
            x.iter_mut().for_each(|v| *v /= m);
            ((p.value / m).ln(), p.uncertainty / p.value, x)
        } else {
            (p.value - m, p.uncertainty, deriv[i])
        };
        if !(r.is_finite() && sigma > 0.0 && sigma.is_finite() && x.iter().all(|v| v.is_finite())) {
            continue;
        }
        let w = band_weights(p.mach);
        let band = (0..BANDS).max_by(|&a, &b| w[a].total_cmp(&w[b])).expect("bands");
        out.push(Obs {
            config: ci,
            q,
            mach: p.mach,
            data: p.value,
            model: m,
            r,
            sigma,
            x,
            w,
            band,
            feat: features(&c.vehicles[p.vehicle.as_str()], p.mach, p.reynolds.unwrap_or(0.0)),
        });
    }
    out
}

impl Dataset {
    /// The observations of `configs` with the model at the factors `base`; the design matrix is the derivative around `base`.
    pub fn build(configs: &[&Config], base: &Factors) -> Dataset {
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, usize::from).min(configs.len().max(1));
        let mut parts: Vec<(usize, Vec<Obs>)> = std::thread::scope(|s| {
            let handles: Vec<_> = (0..threads)
                .map(|_| {
                    let next = &next;
                    s.spawn(move || {
                        let mut done = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Ordering::Relaxed);
                            let Some(c) = configs.get(i) else { break };
                            done.push((i, build_config(i, c, base)));
                        }
                        done
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().expect("design worker")).collect()
        });
        parts.sort_by_key(|p| p.0);
        Dataset {
            obs: parts.into_iter().flat_map(|p| p.1).collect(),
            names: configs.iter().map(|c| c.name.clone()).collect(),
            split: configs.iter().map(|c| c.split).collect(),
        }
    }

    pub(super) fn blocks(&self, q: usize) -> Vec<Block> {
        let mut by: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, o) in self.obs.iter().enumerate().filter(|(_, o)| o.q == q) {
            by.entry(o.config).or_default().push(i);
        }
        by.into_iter()
            .map(|(config, idx)| {
                let n = idx.len();
                let mut g = vec![0.0; n * n];
                for a in 0..n {
                    for b in 0..n {
                        g[a * n + b] = Gibbs::DESIGN.kernel(self.obs[idx[a]].mach, self.obs[idx[b]].mach);
                    }
                }
                Block { config, q, idx, g }
            })
            .collect()
    }
}
