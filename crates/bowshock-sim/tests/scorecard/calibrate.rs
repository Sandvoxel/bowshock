//! The calibration fit (layers 2 and 3 of the own algorithm, `docs/aero-calibration.md`): `cargo run --release -p bowshock-sim --example scorecard -- --calibrate`.
//!
//! * Data: the measured points of the **training** configurations of the registry (the holdout is not read until [`holdout`]). A point is one of three quantities:
//!   zero-lift drag (`CD0`, `CA_nobase`, as `ln(data / model)`), normal-force slope (`ln(data / model)`) and centre of pressure (calibres, additive).
//! * Model (per quantity, hierarchical Gaussian, closed form): `r_ci = x_ci . theta + delta_c(M_i) + eps_ci`, `theta ~ N(0, diag(s^2))` (the priors of
//!   `aero::calibration::FACTORS`), `delta_c` the configuration's model-form error, a Gaussian process in Mach with covariance
//!   `tau(M) tau(M') [rho + (1 - rho) Gibbs(M, M')]` (`tau(M)^2` the band-weighted `tau_b^2`), `eps ~ N(0, sigma_i^2 + floor^2)` the stated data uncertainty. The design
//!   matrix `x_ci` is the derivative of the model with respect to each factor, taken from `Aero` itself (central difference around no correction), so the fit
//!   and the application cannot disagree about what a factor does.
//! * Hyperparameters `tau_b` (bands with data from at least four configurations; the literature prior elsewhere) and `rho`: maximum marginal likelihood with
//!   `theta` integrated out and a half-normal penalty on `tau_b` (Gelman 2006), re-estimated inside every fold.
//! * Selection: leave-one-configuration-out (LOCO), one factor group at a time, greedy forward; a group is kept when its LOCO expected log predictive density (ELPD)
//!   beats the model without it by at least two standard errors (Vehtari, Gelman and Gabry 2017) and under 5 % of its posterior mass sits beyond a bound.
//! * Layer 3: `tau` per band from the LOCO residuals; extrapolation inflation by the standardised distance to the other training configurations; a Jackknife+-style
//!   inflation (Barber et al. 2021) if the LOCO coverage of the 90 % interval is short; correlation of the configuration effects (LKJ-style shrinkage).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use bowshock_sim::aero::calibration::{
    band_weights, distance, features, Calibration, FactorFit, Factors, Gibbs, Inflation, QuantityUncertainty, SplitNames, Uncertainty, BANDS, BAND_CENTRES,
    BAND_NAMES, FACTORS, FEATURES, TAU_PRIOR,
};
use bowshock_sim::{Aero, Vehicle};
use serde_json::{json, Value};

use super::registry::{Config, Point, Quantity, Split};
use super::stats::{self, Scorecard};

const NF: usize = FACTORS.len();
/// Floor added to the data standard deviation: log units for drag and normal force, calibres for the centre of pressure.
const FLOOR: [f64; 3] = [0.005, 0.005, 0.02];
/// Step of the central difference of the design matrix.
const EPS: f64 = 0.01;
/// A band's `tau` (and a factor) is estimated only when at least this many configurations inform it; the literature prior otherwise.
const MIN_CONFIGS: usize = 4;
/// Sensitivity (change of the quantity per unit factor, relative for drag and normal force, calibres for the CP) a point needs to inform a factor.
const SENSITIVITY: [f64; 3] = [0.03, 0.03, 0.05];
/// Pseudo-configurations of the prior when `tau` is shrunk towards the literature value.
const PRIOR_WEIGHT: f64 = 2.0;
const KEYS: [&str; 3] = ["cd0", "cna", "cp"];
const QUANTITY_NAMES: [&str; 3] = ["zero-lift drag (log)", "normal-force slope (log)", "centre of pressure (cal)"];

/// Factor groups: the unit of acceptance. `(name, quantity, factors)`.
const GROUPS: [(&str, usize, &[usize]); 7] = [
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
fn group_of(q: Quantity) -> Option<usize> {
    match q {
        Quantity::Cd0 | Quantity::CaNoBase => Some(0),
        Quantity::Cna => Some(1),
        Quantity::XcpCal => Some(2),
        _ => None,
    }
}

// ---------------------------------------------------------------------------------------------
// Small numerics.
// ---------------------------------------------------------------------------------------------

/// In-place Cholesky factor (lower triangle) of the symmetric positive definite `a` (row-major, `n` by `n`); false if it is not positive definite.
fn chol(a: &mut [f64], n: usize) -> bool {
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        if d <= 0.0 || !d.is_finite() {
            return false;
        }
        let d = d.sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / d;
        }
    }
    true
}

/// Solves `L L^T x = b` in place with the factor `l` of [`chol`].
fn chol_solve(l: &[f64], n: usize, b: &mut [f64]) {
    for i in 0..n {
        let mut s = b[i];
        for k in 0..i {
            s -= l[i * n + k] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
    for i in (0..n).rev() {
        let mut s = b[i];
        for k in i + 1..n {
            s -= l[k * n + i] * b[k];
        }
        b[i] = s / l[i * n + i];
    }
}

fn log_det(l: &[f64], n: usize) -> f64 {
    2.0 * (0..n).map(|i| l[i * n + i].ln()).sum::<f64>()
}

/// Nelder-Mead minimisation of `f` from `x0` (initial simplex edge `step`), at most `max_evals` evaluations.
fn nelder_mead(f: &mut dyn FnMut(&[f64]) -> f64, x0: &[f64], step: f64, max_evals: usize) -> (Vec<f64>, f64) {
    let n = x0.len();
    if n == 0 {
        return (Vec::new(), f(x0));
    }
    let mut pts: Vec<(Vec<f64>, f64)> = Vec::new();
    pts.push((x0.to_vec(), f(x0)));
    for i in 0..n {
        let mut x = x0.to_vec();
        x[i] += step;
        let v = f(&x);
        pts.push((x, v));
    }
    let mut evals = n + 1;
    while evals < max_evals {
        pts.sort_by(|a, b| a.1.total_cmp(&b.1));
        if (pts[n].1 - pts[0].1).abs() < 1e-7 * (1.0 + pts[0].1.abs()) {
            break;
        }
        let centroid: Vec<f64> = (0..n).map(|j| pts[..n].iter().map(|p| p.0[j]).sum::<f64>() / n as f64).collect();
        let along = |t: f64| -> Vec<f64> { (0..n).map(|j| centroid[j] + t * (pts[n].0[j] - centroid[j])).collect() };
        let xr = along(-1.0);
        let fr = f(&xr);
        evals += 1;
        if fr < pts[0].1 {
            let xe = along(-2.0);
            let fe = f(&xe);
            evals += 1;
            pts[n] = if fe < fr { (xe, fe) } else { (xr, fr) };
        } else if fr < pts[n - 1].1 {
            pts[n] = (xr, fr);
        } else {
            let (xc, fc) = if fr < pts[n].1 {
                let x = along(-0.5);
                let v = f(&x);
                (x, v)
            } else {
                let x = along(0.5);
                let v = f(&x);
                (x, v)
            };
            evals += 1;
            if fc < pts[n].1.min(fr) {
                pts[n] = (xc, fc);
            } else {
                let best = pts[0].0.clone();
                for p in pts.iter_mut().skip(1) {
                    for j in 0..n {
                        p.0[j] = best[j] + 0.5 * (p.0[j] - best[j]);
                    }
                    p.1 = f(&p.0);
                    evals += 1;
                }
            }
        }
    }
    pts.sort_by(|a, b| a.1.total_cmp(&b.1));
    pts.swap_remove(0)
}

fn erf(x: f64) -> f64 {
    // Abramowitz and Stegun 7.1.26 (|error| < 1.5e-7)
    let t = 1.0 / (1.0 + 0.327_591_1 * x.abs());
    let y = 1.0 - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592) * t * (-x * x).exp();
    y.copysign(x)
}

fn normal_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

/// SHA-256 of `data` as lower-case hex.
pub fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

/// SHA-256 of every `data.csv` and `geometry.toml` of the registry, by `folder/file` (sealed configurations excluded).
pub fn registry_hashes() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let Ok(dir) = std::fs::read_dir(super::registry::root()) else { return out };
    for e in dir.filter_map(Result::ok) {
        let folder = e.file_name().to_string_lossy().to_string();
        // a sealed configuration is not part of the registry the calibration sees (its hash would also put sealed data into a checked-in file)
        if super::registry::is_sealed(&e.path()) {
            continue;
        }
        for file in ["data.csv", "geometry.toml"] {
            if let Ok(bytes) = std::fs::read(e.path().join(file)) {
                out.insert(format!("{folder}/{file}"), sha256(&bytes));
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// The data set: one observation per scored point, with the design matrix from `Aero`.
// ---------------------------------------------------------------------------------------------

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
struct Block {
    config: usize,
    q: usize,
    idx: Vec<usize>,
    g: Vec<f64>,
}

fn build_config(ci: usize, c: &Config, base: &Factors) -> Vec<Obs> {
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

    fn blocks(&self, q: usize) -> Vec<Block> {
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

// ---------------------------------------------------------------------------------------------
// The hierarchical model.
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Hyper {
    tau: [f64; BANDS],
    rho: f64,
}

impl Hyper {
    fn prior(q: usize) -> Hyper {
        Hyper { tau: TAU_PRIOR[q], rho: 0.5 }
    }
}

/// The covariance of a block's configuration effect and noise.
fn sigma_matrix(d: &Dataset, b: &Block, h: &Hyper) -> Vec<f64> {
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

struct Acc {
    logdet: f64,
    qf: f64,
    a: Vec<f64>,
    b: Vec<f64>,
}

fn accumulate(d: &Dataset, blocks: &[&Block], active: &[usize], h: &Hyper) -> Option<Acc> {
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
fn marginal(acc: &Acc, active: &[usize]) -> Option<(f64, Vec<f64>, Vec<f64>)> {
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
fn free_bands(d: &Dataset, blocks: &[&Block]) -> [bool; BANDS] {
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

struct Fit {
    hyper: Hyper,
    active: Vec<usize>,
    mean: Vec<f64>,
    cov: Vec<f64>,
}

fn fit(d: &Dataset, blocks: &[&Block], q: usize, active: &[usize], start: Option<&Hyper>, max_evals: usize) -> Option<Fit> {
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
struct FoldOut {
    config: usize,
    /// Log predictive density of the configuration's whole vector.
    logpdf: f64,
    /// `(observation, residual, data variance, parameter variance)` per point.
    points: Vec<(usize, f64, f64, f64)>,
    hyper: Hyper,
}

fn predict(d: &Dataset, f: &Fit, held: &Block) -> Option<FoldOut> {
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
fn loco(d: &Dataset, blocks: &[Block], q: usize, active: &[usize], warm: Option<&Hyper>) -> Vec<FoldOut> {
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

// ---------------------------------------------------------------------------------------------
// Selection.
// ---------------------------------------------------------------------------------------------

/// Training configurations that inform factor `f`: those with a point where the factor moves the quantity by at least [`SENSITIVITY`] per unit.
fn informing(d: &Dataset, f: usize) -> usize {
    let q = FACTORS[f].term.quantity();
    let mut seen: Vec<usize> = d.obs.iter().filter(|o| o.q == q && o.x[f].abs() >= SENSITIVITY[q]).map(|o| o.config).collect();
    seen.sort_unstable();
    seen.dedup();
    seen.len()
}

#[derive(Clone, Debug)]
struct GroupResult {
    name: &'static str,
    factors: Vec<usize>,
    /// Identified factors the fit used.
    used: Vec<usize>,
    step: usize,
    delta: f64,
    se: f64,
    max_bound_mass: f64,
    accepted: bool,
    reason: String,
}

/// The posterior mass of each factor beyond its bound under the full-training posterior.
fn bound_mass(f: &Fit) -> Vec<(usize, f64)> {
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

fn elpd_delta(a: &[FoldOut], base: &[FoldOut]) -> (f64, f64) {
    let diff: Vec<f64> = a.iter().zip(base).map(|(x, y)| x.logpdf - y.logpdf).collect();
    let n = diff.len() as f64;
    let sum: f64 = diff.iter().sum();
    let mean = sum / n;
    let var = diff.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (sum, (n * var).sqrt())
}

struct Selected {
    active: Vec<usize>,
    /// Final LOCO predictions (of `active`).
    folds: Vec<FoldOut>,
    /// LOCO predictions of the physics-only model.
    baseline: Vec<FoldOut>,
    groups: Vec<GroupResult>,
    fit: Fit,
    /// The model without factors, fitted on all the training configurations.
    base_fit: Fit,
}

fn select(d: &Dataset, q: usize, log: &mut dyn FnMut(String)) -> Selected {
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

// ---------------------------------------------------------------------------------------------
// Layer 3.
// ---------------------------------------------------------------------------------------------

/// Feature rows of the training configurations (at most 12 per configuration, evenly over their Mach numbers).
fn training_rows(d: &Dataset) -> Vec<(usize, [f64; 8])> {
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

fn feature_sd(rows: &[(usize, [f64; 8])]) -> Vec<f64> {
    (0..8)
        .map(|k| {
            let n = rows.len() as f64;
            let mean = rows.iter().map(|r| r.1[k]).sum::<f64>() / n;
            ((rows.iter().map(|r| (r.1[k] - mean).powi(2)).sum::<f64>() / n).sqrt()).max(1e-3)
        })
        .collect()
}

fn infl_of(inf: &Inflation, rows: &[Vec<f64>], feat: &[f64; 8]) -> f64 {
    inf.factor(distance(rows, &inf.sd, feat))
}

/// Standardised-residual summaries.
struct Coverage {
    c68: f64,
    c90: f64,
    n: usize,
    bands: [(usize, f64, f64); BANDS],
}

/// Coverage of the 68 % and 90 % central intervals, each configuration weighted equally: `points` are `(config, band, residual, sd_without_tau, tau_i)`.
fn coverage(points: &[(usize, usize, f64, f64, f64)], kappa: f64) -> Coverage {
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

fn tau_at(tau: &[f64; BANDS], w: &[f64; BANDS]) -> f64 {
    w.iter().zip(tau).map(|(w, t)| w * t * t).sum::<f64>().sqrt()
}

/// `tau` per band from LOCO residuals: per configuration and band the mean of `(e^2 - data variance - parameter variance) / inflation^2`, configurations
/// weighted equally; shrunk towards the literature value with [`PRIOR_WEIGHT`] pseudo-configurations when at least [`MIN_CONFIGS`] inform the band, the prior as is otherwise.
fn estimate_tau(d: &Dataset, q: usize, folds: &[FoldOut], infl: &[f64]) -> ([f64; BANDS], [usize; BANDS]) {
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
fn jackknife_factor(points: &[(usize, usize, f64, f64, f64)]) -> f64 {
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
fn residual_structure(d: &Dataset, folds: &[FoldOut]) -> Value {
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

fn loco_rms(folds: &[FoldOut]) -> f64 {
    let per: Vec<f64> = folds.iter().map(|f| f.points.iter().map(|p| p.1 * p.1).sum::<f64>() / f.points.len().max(1) as f64).collect();
    (per.iter().sum::<f64>() / per.len().max(1) as f64).sqrt()
}

fn round(x: f64, digits: i32) -> f64 {
    let k = 10f64.powi(digits);
    (x * k).round() / k
}

// ---------------------------------------------------------------------------------------------
// The two stages.
// ---------------------------------------------------------------------------------------------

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

fn write_json(c: &Calibration) -> Result<(), String> {
    let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())? + "\n";
    std::fs::write(json_path(), text).map_err(|e| format!("{}: {e}", json_path().display()))
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_sim::rng::Rng;

    /// A synthetic data set of the model's own structure: `n_cfg` configurations of ten Mach numbers each, drag quantity, factor 0 with a real effect
    /// (`theta0`) and factor 1 with none, a configuration effect of scale `tau` and noise `noise`.
    fn synthetic(n_cfg: usize, theta0: f64, tau: f64, noise: f64, seed: u64) -> Dataset {
        let mut rng = Rng::new(seed);
        let mut obs = Vec::new();
        for c in 0..n_cfg {
            let shared = tau * rng.normal();
            let share = 0.3 + 0.5 * rng.uniform();
            for k in 0..10 {
                let mach = 1.95 + 0.13 * k as f64 + 0.005 * c as f64;
                let w = band_weights(mach);
                let mut x = [0.0; NF];
                x[0] = share;
                x[1] = 0.4 * rng.uniform();
                let r = x[0] * theta0 + shared + noise * rng.normal();
                let band = (0..BANDS).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap();
                obs.push(Obs { config: c, q: 0, mach, data: 1.0, model: 1.0, r, sigma: noise, x, w, band, feat: [0.0; 8] });
            }
        }
        Dataset { obs, names: (0..n_cfg).map(|c| format!("c{c}")).collect(), split: vec![Split::Training; n_cfg] }
    }

    #[test]
    fn the_fit_recovers_a_real_factor_and_the_selection_keeps_only_that() {
        let d = synthetic(24, -0.15, 0.04, 0.01, 7);
        let blocks = d.blocks(0);
        let all: Vec<&Block> = blocks.iter().collect();
        let f = fit(&d, &all, 0, &[0, 1], None, 300).expect("fit");
        // factor 0 is recovered within a few posterior standard deviations, factor 1 (no effect) stays near 0
        let sd0 = f.cov[0].sqrt();
        assert!((f.mean[0] + 0.15).abs() < 4.0 * sd0 + 0.02, "{} +- {sd0}", f.mean[0]);
        assert!(f.mean[1].abs() < 0.08, "{}", f.mean[1]);
        // hyperparameters: the band with data (1.3-2.5 and 2.5-4) get a tau near the truth
        assert!((f.hyper.tau[3] - 0.04).abs() < 0.04, "{:?}", f.hyper.tau);
        let base = loco(&d, &blocks, 0, &[], None);
        let real = loco(&d, &blocks, 0, &[0], None);
        let null = loco(&d, &blocks, 0, &[1], None);
        let (gain, se) = elpd_delta(&real, &base);
        assert!(gain > 2.0 * se && gain > 0.0, "the real factor: {gain} ({se})");
        let (gain, se) = elpd_delta(&null, &base);
        assert!(gain < 2.0 * se, "the null factor: {gain} ({se})");
    }

    #[test]
    fn sha256_known_answers() {
        assert_eq!(sha256(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn the_cholesky_solver_inverts() {
        let mut a = vec![4.0, 1.0, 0.5, 1.0, 3.0, 0.2, 0.5, 0.2, 2.0];
        let orig = a.clone();
        assert!(chol(&mut a, 3));
        let mut x = vec![1.0, 2.0, 3.0];
        chol_solve(&a, 3, &mut x);
        for i in 0..3 {
            let b: f64 = (0..3).map(|j| orig[i * 3 + j] * x[j]).sum();
            assert!((b - [1.0, 2.0, 3.0][i]).abs() < 1e-12);
        }
        assert!((erf(0.5) - 0.520_499_9).abs() < 1e-6);
    }
}
