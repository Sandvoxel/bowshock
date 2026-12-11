//! The hierarchical Gaussian model: marginal likelihood, fit, prediction and leave-one-configuration-out.

use std::sync::atomic::{AtomicUsize, Ordering};

use bowshock_sim::aero::calibration::{BANDS, FACTORS, TAU_PRIOR};

use super::data::{Block, Dataset};
use super::numerics::{chol, chol_solve, log_det, nelder_mead};
use super::{FLOOR, MIN_CONFIGS};

#[derive(Clone, Copy, Debug)]
pub(super) struct Hyper {
    pub(super) tau: [f64; BANDS],
    pub(super) rho: f64,
}

impl Hyper {
    pub(super) fn prior(q: usize) -> Hyper {
        Hyper { tau: TAU_PRIOR[q], rho: 0.5 }
    }
}

/// The covariance of a block's configuration effect and noise.
pub(super) fn sigma_matrix(d: &Dataset, b: &Block, h: &Hyper) -> Vec<f64> {
    let n = b.idx.len();
    let tau: Vec<f64> = b.idx.iter().map(|&i| d.obs[i].w.iter().zip(&h.tau).map(|(w, t)| w * t * t).sum::<f64>().sqrt()).collect();
    let mut s = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let k = tau[i] * tau[j] * (h.rho + (1.0 - h.rho) * b.g[i * n + j]);
            s[i * n + j] = k;
            s[j * n + i] = k;
        }
        let o = &d.obs[b.idx[i]];
        s[i * n + i] += o.sigma * o.sigma + FLOOR[b.q] * FLOOR[b.q] + 1e-9;
    }
    s
}

pub(super) struct Acc {
    pub(super) logdet: f64,
    pub(super) qf: f64,
    pub(super) a: Vec<f64>,
    pub(super) b: Vec<f64>,
}

pub(super) fn accumulate(d: &Dataset, blocks: &[&Block], active: &[usize], h: &Hyper) -> Option<Acc> {
    let p = active.len();
    let mut acc = Acc { logdet: 0.0, qf: 0.0, a: vec![0.0; p * p], b: vec![0.0; p] };
    for blk in blocks {
        let n = blk.idx.len();
        let mut l = sigma_matrix(d, blk, h);
        if !chol(&mut l, n) {
            return None;
        }
        acc.logdet += log_det(&l, n);
        let r: Vec<f64> = blk.idx.iter().map(|&i| d.obs[i].r).collect();
        let mut z = r.clone();
        chol_solve(&l, n, &mut z);
        acc.qf += r.iter().zip(&z).map(|(a, b)| a * b).sum::<f64>();
        let xs: Vec<Vec<f64>> = active.iter().map(|&f| blk.idx.iter().map(|&i| d.obs[i].x[f]).collect()).collect();
        let sx: Vec<Vec<f64>> = xs
            .iter()
            .map(|x| {
                let mut v = x.clone();
                chol_solve(&l, n, &mut v);
                v
            })
            .collect();
        for j in 0..p {
            acc.b[j] += xs[j].iter().zip(&z).map(|(a, b)| a * b).sum::<f64>();
            for k in 0..p {
                acc.a[j * p + k] += xs[j].iter().zip(&sx[k]).map(|(a, b)| a * b).sum::<f64>();
            }
        }
    }
    Some(acc)
}

/// `-2 log` marginal likelihood of the factors integrated out (constants dropped), and their posterior mean and covariance.
pub(super) fn marginal(acc: &Acc, active: &[usize]) -> Option<(f64, Vec<f64>, Vec<f64>)> {
    let p = active.len();
    if p == 0 {
        return Some((acc.logdet + acc.qf, Vec::new(), Vec::new()));
    }
    let mut m = acc.a.clone();
    let mut log_s = 0.0;
    for (j, &f) in active.iter().enumerate() {
        let s2 = FACTORS[f].prior_sd.powi(2);
        m[j * p + j] += 1.0 / s2;
        log_s += s2.ln();
    }
    if !chol(&mut m, p) {
        return None;
    }
    let mut mean = acc.b.clone();
    chol_solve(&m, p, &mut mean);
    let mut cov = vec![0.0; p * p];
    for j in 0..p {
        let mut e = vec![0.0; p];
        e[j] = 1.0;
        chol_solve(&m, p, &mut e);
        for k in 0..p {
            cov[k * p + j] = e[k];
        }
    }
    let value = acc.logdet + acc.qf + log_det(&m, p) + log_s - acc.b.iter().zip(&mean).map(|(a, b)| a * b).sum::<f64>();
    Some((value, mean, cov))
}

/// Which bands have enough configurations to estimate `tau` (at least [`MIN_CONFIGS`] with two points or more in the band).
pub(super) fn free_bands(d: &Dataset, blocks: &[&Block]) -> [bool; BANDS] {
    let mut n = [0usize; BANDS];
    for b in blocks {
        let mut count = [0usize; BANDS];
        for &i in &b.idx {
            count[d.obs[i].band] += 1;
        }
        for k in 0..BANDS {
            if count[k] >= 2 {
                n[k] += 1;
            }
        }
    }
    n.map(|c| c >= MIN_CONFIGS)
}

pub(super) struct Fit {
    pub(super) hyper: Hyper,
    pub(super) active: Vec<usize>,
    pub(super) mean: Vec<f64>,
    pub(super) cov: Vec<f64>,
}

pub(super) fn fit(d: &Dataset, blocks: &[&Block], q: usize, active: &[usize], start: Option<&Hyper>, max_evals: usize) -> Option<Fit> {
    let free = free_bands(d, blocks);
    let prior = Hyper::prior(q);
    let init = start.copied().unwrap_or(prior);
    let to_hyper = |x: &[f64]| -> Hyper {
        let mut h = prior;
        let mut k = 0;
        for b in 0..BANDS {
            if free[b] {
                h.tau[b] = x[k].exp().clamp(1e-4, 5.0);
                k += 1;
            }
        }
        h.rho = 1.0 / (1.0 + (-x[k]).exp());
        h.rho = h.rho.clamp(0.02, 0.98);
        h
    };
    let mut x0: Vec<f64> = (0..BANDS).filter(|&b| free[b]).map(|b| init.tau[b].ln()).collect();
    x0.push((init.rho / (1.0 - init.rho)).ln());
    let mut objective = |x: &[f64]| -> f64 {
        let h = to_hyper(x);
        let Some(acc) = accumulate(d, blocks, active, &h) else { return f64::INFINITY };
        let Some((v, _, _)) = marginal(&acc, active) else { return f64::INFINITY };
        let penalty: f64 = (0..BANDS).filter(|&b| free[b]).map(|b| h.tau[b].powi(2) / (2.0 * prior.tau[b].powi(2))).sum::<f64>()
            + (x[x.len() - 1]).powi(2) / (2.0 * 1.5 * 1.5);
        v + 2.0 * penalty
    };
    // two starts (the warm hyperparameters and the prior), the better kept
    let mut starts = vec![x0];
    if start.is_some() {
        let mut cold: Vec<f64> = (0..BANDS).filter(|&b| free[b]).map(|b| prior.tau[b].ln()).collect();
        cold.push(0.0);
        starts.push(cold);
    }
    let (mut x, mut v) = (Vec::new(), f64::INFINITY);
    for s0 in &starts {
        let (xs, vs) = nelder_mead(&mut objective, s0, 0.4, max_evals);
        if vs < v {
            (x, v) = (xs, vs);
        }
    }
    if !v.is_finite() {
        return None;
    }
    let hyper = to_hyper(&x);
    let acc = accumulate(d, blocks, active, &hyper)?;
    let (_, mean, cov) = marginal(&acc, active)?;
    Some(Fit { hyper, active: active.to_vec(), mean, cov })
}

/// What predicting one held-out configuration gave.
pub(super) struct FoldOut {
    pub(super) config: usize,
    /// Log predictive density of the configuration's whole vector.
    pub(super) logpdf: f64,
    /// `(observation, residual, data variance, parameter variance)` per point.
    pub(super) points: Vec<(usize, f64, f64, f64)>,
    pub(super) hyper: Hyper,
}

pub(super) fn predict(d: &Dataset, f: &Fit, held: &Block) -> Option<FoldOut> {
    let n = held.idx.len();
    let p = f.active.len();
    let mut cov = sigma_matrix(d, held, &f.hyper);
    let mut points = Vec::with_capacity(n);
    let mut e = Vec::with_capacity(n);
    for &i in &held.idx {
        let o = &d.obs[i];
        let x: Vec<f64> = f.active.iter().map(|&k| o.x[k]).collect();
        let mu: f64 = x.iter().zip(&f.mean).map(|(a, b)| a * b).sum();
        e.push(o.r - mu);
        let vd = o.sigma * o.sigma + FLOOR[held.q] * FLOOR[held.q];
        let vp = (0..p).map(|j| (0..p).map(|k| x[j] * f.cov[j * p + k] * x[k]).sum::<f64>()).sum::<f64>();
        points.push((i, o.r - mu, vd, vp));
    }
    for a in 0..n {
        for b in 0..n {
            let xa: Vec<f64> = f.active.iter().map(|&k| d.obs[held.idx[a]].x[k]).collect();
            let xb: Vec<f64> = f.active.iter().map(|&k| d.obs[held.idx[b]].x[k]).collect();
            let mut s = 0.0;
            for j in 0..p {
                for k in 0..p {
                    s += xa[j] * f.cov[j * p + k] * xb[k];
                }
            }
            cov[a * n + b] += s;
        }
    }
    if !chol(&mut cov, n) {
        return None;
    }
    let mut z = e.clone();
    chol_solve(&cov, n, &mut z);
    let quad: f64 = e.iter().zip(&z).map(|(a, b)| a * b).sum();
    let logpdf = -0.5 * (n as f64 * (2.0 * std::f64::consts::PI).ln() + log_det(&cov, n) + quad);
    Some(FoldOut { config: held.config, logpdf, points, hyper: f.hyper })
}

/// Leave-one-configuration-out predictions of quantity `q` with the factors `active`, hyperparameters re-estimated in every fold.
pub(super) fn loco(d: &Dataset, blocks: &[Block], q: usize, active: &[usize], warm: Option<&Hyper>) -> Vec<FoldOut> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(blocks.len().max(1));
    let mut out: Vec<(usize, FoldOut)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let next = &next;
                s.spawn(move || {
                    let mut done = Vec::new();
                    loop {
                        let k = next.fetch_add(1, Ordering::Relaxed);
                        let Some(held) = blocks.get(k) else { break };
                        let train: Vec<&Block> = blocks.iter().filter(|b| b.config != held.config).collect();
                        let fitted = fit(d, &train, q, active, warm, 160).unwrap_or_else(|| panic!("fold fit failed: {}", d.names[held.config]));
                        done.push((k, predict(d, &fitted, held).unwrap_or_else(|| panic!("fold prediction failed: {}", d.names[held.config]))));
                    }
                    done
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("fold worker")).collect()
    });
    out.sort_by_key(|o| o.0);
    out.into_iter().map(|o| o.1).collect()
}
