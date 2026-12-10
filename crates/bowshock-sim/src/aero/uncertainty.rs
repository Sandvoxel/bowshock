//! The model-form uncertainty of the aerodynamics, sampled for the Monte Carlo (layer 3 of the design, section 5.5 and 7 of
//! `docs/aero-calibration.md`).
//!
//! **What it samples.** What [`Calibration`] says is left of the error of the build-up for a rocket the fit has not seen: three random
//! functions of Mach, drawn once per flight, `delta_D(M)` and `delta_N(M)` (the logarithm of a multiplier of the zero-lift drag and of
//! the normal-force slope) and `delta_P(M)` (a shift of the centre of pressure in calibres of the reference diameter, positive aft).
//! Each is a Gaussian process on a Mach grid of 25 nodes with the scale `tau_q(M)` of the calibration (inflated outside the validated
//! domain and by the jackknife factor, times the user's `scale`) and the covariance
//!
//! `Sigma_ij = tau_i tau_j [rho + (1 - rho) Gibbs(M_i, M_j)]`
//!
//! where `rho` is the share of the variance that is one value for the whole flight (the configuration's random effect) and the Gibbs
//! kernel `sqrt(2 l l' / (l^2 + l'^2)) exp(-(M - M')^2 / (l^2 + l'^2))` (Rasmussen and Williams 2006, section 4.2.3) has the length
//! scale `l(M)` of the calibration: short in the transonic band, where the error changes fast. Between the nodes a draw is interpolated
//! by a monotone cubic (PCHIP, Fritsch and Carlson 1980), C1 and without overshoot, and held beyond the ends of the grid.
//!
//! **Correlation between the quantities.** Three independent unit fields (zero mean, unit variance, the correlation of their own `rho`)
//! are mixed with the Cholesky factor of the 3x3 correlation of the calibration and then scaled by their `tau`. The mixing is of the
//! unit fields, so the correlation between two quantities at one Mach number is exactly the entry of the matrix only when their `rho`
//! agree; when they differ the mixed field has the Mach correlation of the weighted sum of the two kernels, an approximation.
//!
//! **What it does not do.** It does not replace the thrust, mass, wind, rail, canopy and deployment draws of
//! [`monte_carlo`](crate::monte_carlo), and when it is on it replaces the scalar drag draw (`Dispersion::cd_scale`) because it is the
//! same uncertainty. It is a draw per flight, not per step, a function of Mach alone (no Reynolds number, angle of attack or altitude
//! dependence of the error), it does not carry the parameter uncertainty of the fitted factors (only the residual model-form error),
//! and it is no better than the tau it is built from: for a vehicle far from the training set the calibration only widens it.

use super::calibration::Calibration;
use crate::rng::Rng;
use crate::vehicle::Vehicle;
use std::sync::Arc;

/// The Mach grid of the field: denser where the error changes fast (0.7-1.5).
const GRID: [f64; 25] = [0.0, 0.2, 0.4, 0.55, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.7, 1.9, 2.2, 2.5, 2.8, 3.1, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0];

/// Keys of the quantities, in the order of the correlation matrix and of [`AeroDraw`]: zero-lift drag, normal-force slope, centre of pressure.
const KEYS: [&str; 3] = ["cd0", "cna", "cp"];

/// The distribution of the model-form error of one vehicle's aerodynamics, ready to draw from (see the module docs).
#[derive(Clone, Debug)]
pub struct AeroUncertainty {
    mach: Arc<[f64]>,
    /// Scale of each quantity at each node: log units (drag, normal force) or calibres (centre of pressure).
    tau: [Vec<f64>; 3],
    /// Lower Cholesky factor (row-major `n x n`) of the unit correlation `rho + (1 - rho) Gibbs` of each quantity.
    unit: [Vec<f64>; 3],
    /// Lower Cholesky factor of the correlation of the three quantities.
    mix: [[f64; 3]; 3],
}

impl AeroUncertainty {
    /// The uncertainty of `vehicle` under `cal`, with every scale multiplied by `scale` (0 draws the identity, 1 is the estimate):
    /// `tau_q(M) = scale jackknife_q tau(q, M) inflation(vehicle, M)` at each node, the inflation taken in sea-level air.
    pub fn new(cal: &Calibration, vehicle: &Vehicle, scale: f64) -> AeroUncertainty {
        let n = GRID.len();
        // The node at Mach 0 takes the inflation of the next one: the distance to the training set uses the Reynolds number of sea-level air
        // at the Mach number, which is zero at rest (its logarithm is 0 against 14 for the data), so Mach 0 would read as the farthest point of
        // the domain and double the scale of a rocket on the pad and at rail exit, where the draw is interpolated between the first two nodes.
        let inflation: Vec<f64> = GRID.iter().map(|&m| cal.inflation(vehicle, m.max(GRID[1]), 0.0)).collect();
        let ell: Vec<f64> = GRID.iter().map(|&m| cal.length_scale(m)).collect();
        let tau = KEYS.map(|k| (0..n).map(|i| scale * cal.quantity(k).jackknife * cal.tau(k, GRID[i]) * inflation[i]).collect::<Vec<f64>>());
        let unit = KEYS.map(|k| {
            let rho = cal.quantity(k).shared_fraction.clamp(0.0, 1.0);
            let mut r = vec![0.0; n * n];
            for i in 0..n {
                for j in 0..n {
                    r[i * n + j] = rho + (1.0 - rho) * gibbs(GRID[i], GRID[j], ell[i], ell[j]);
                }
            }
            cholesky(&r, n)
        });
        let c = &cal.uncertainty.correlation;
        let mut corr = vec![0.0; 9];
        for a in 0..3 {
            for b in 0..3 {
                corr[a * 3 + b] = c[a][b];
            }
        }
        let l = cholesky(&corr, 3);
        let mix = std::array::from_fn(|a| std::array::from_fn(|b| l[a * 3 + b]));
        AeroUncertainty { mach: GRID.to_vec().into(), tau, unit, mix }
    }

    /// The Mach nodes of the field.
    pub fn nodes(&self) -> &[f64] {
        &self.mach
    }

    /// The scale of `key` (`"cd0"`, `"cna"` or `"cp"`) at node `i`: the standard deviation of its draws there (log units for drag and
    /// normal force, calibres for the centre of pressure).
    pub fn node_scale(&self, key: &str, i: usize) -> f64 {
        self.tau[KEYS.iter().position(|k| *k == key).expect("cd0, cna or cp")][i]
    }

    /// One flight's draw: three independent unit fields mixed by the correlation of the quantities and scaled, then interpolated.
    pub fn draw(&self, rng: &mut Rng) -> AeroDraw {
        let n = self.mach.len();
        let unit: [Vec<f64>; 3] = std::array::from_fn(|q| {
            let z: Vec<f64> = (0..n).map(|_| rng.normal()).collect();
            let l = &self.unit[q];
            (0..n).map(|i| (0..=i).map(|j| l[i * n + j] * z[j]).sum()).collect()
        });
        let delta: [Vec<f64>; 3] =
            std::array::from_fn(|a| (0..n).map(|i| self.tau[a][i] * (0..=a).map(|b| self.mix[a][b] * unit[b][i]).sum::<f64>()).collect());
        let slope = std::array::from_fn(|q| pchip_slopes(&self.mach, &delta[q]));
        AeroDraw { field: Some(Arc::new(Field { mach: self.mach.clone(), delta, slope })) }
    }
}

/// The nodes and values of one flight's draw, with the PCHIP slopes.
#[derive(Debug)]
struct Field {
    mach: Arc<[f64]>,
    delta: [Vec<f64>; 3],
    slope: [Vec<f64>; 3],
}

impl Field {
    /// The interpolant of quantity `q` at `mach`, held beyond the grid.
    fn at(&self, q: usize, mach: f64) -> f64 {
        let x = &self.mach;
        let (y, d) = (&self.delta[q], &self.slope[q]);
        let n = x.len();
        let m = mach.clamp(x[0], x[n - 1]);
        let k = x.partition_point(|&v| v <= m).clamp(1, n - 1) - 1;
        let h = x[k + 1] - x[k];
        let t = (m - x[k]) / h;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * y[k] + (t3 - 2.0 * t2 + t) * h * d[k] + (-2.0 * t3 + 3.0 * t2) * y[k + 1] + (t3 - t2) * h * d[k + 1]
    }
}

/// One flight's model-form error of the aerodynamics: smooth functions of Mach for the drag, the normal-force slope and the centre of
/// pressure. Cheap to clone (the field is shared).
#[derive(Clone, Debug, Default)]
pub struct AeroDraw {
    field: Option<Arc<Field>>,
}

impl AeroDraw {
    /// No error: multipliers 1 and shift 0 at every Mach number.
    pub fn none() -> AeroDraw {
        AeroDraw { field: None }
    }

    fn at(&self, q: usize, mach: f64) -> f64 {
        self.field.as_ref().map_or(0.0, |f| f.at(q, mach))
    }

    /// The factor on the zero-lift drag at `mach`, `exp(delta_D)`.
    pub fn drag_multiplier(&self, mach: f64) -> f64 {
        self.at(0, mach).exp()
    }

    /// The factor on the normal-force slope at `mach`, `exp(delta_N)`.
    pub fn cn_multiplier(&self, mach: f64) -> f64 {
        self.at(1, mach).exp()
    }

    /// The shift of the centre of pressure at `mach` in calibres of the reference diameter, positive aft.
    pub fn cp_shift_cal(&self, mach: f64) -> f64 {
        self.at(2, mach)
    }
}

/// The Gibbs kernel of two Mach numbers with length scales `l` and `lp` (Rasmussen and Williams 2006, eq. 4.32): positive definite
/// and non-stationary.
fn gibbs(x: f64, xp: f64, l: f64, lp: f64) -> f64 {
    let s = l * l + lp * lp;
    (2.0 * l * lp / s).sqrt() * (-(x - xp) * (x - xp) / s).exp()
}

/// The lower Cholesky factor (row-major) of the symmetric positive semi-definite `a` (`n x n`) after adding the smallest jitter of
/// 1e-8, 1e-7, ... to the diagonal that makes it positive definite numerically (the identity if none up to 1e-1 does).
fn cholesky(a: &[f64], n: usize) -> Vec<f64> {
    for k in 0..8 {
        let jitter = 1e-8 * 10f64.powi(k);
        let mut l = vec![0.0; n * n];
        let mut ok = true;
        'rows: for i in 0..n {
            for j in 0..=i {
                let s: f64 = (0..j).map(|p| l[i * n + p] * l[j * n + p]).sum();
                if i == j {
                    let d = a[i * n + i] + jitter - s;
                    if d.is_nan() || d <= 0.0 {
                        ok = false;
                        break 'rows;
                    }
                    l[i * n + i] = d.sqrt();
                } else {
                    l[i * n + j] = (a[i * n + j] - s) / l[j * n + j];
                }
            }
        }
        if ok {
            return l;
        }
    }
    (0..n * n).map(|p| if p / n == p % n { 1.0 } else { 0.0 }).collect()
}

/// Fritsch-Carlson slopes of the monotone cubic through `(x, y)` (Fritsch and Butland weights inside, the shape-preserving three-point
/// formula at the ends), so the interpolant is C1 and neither overshoots nor invents extrema.
fn pchip_slopes(x: &[f64], y: &[f64]) -> Vec<f64> {
    let n = x.len();
    let h: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let del: Vec<f64> = (0..n - 1).map(|k| (y[k + 1] - y[k]) / h[k]).collect();
    let mut d = vec![0.0; n];
    for k in 1..n - 1 {
        if del[k - 1] * del[k] > 0.0 {
            let (w1, w2) = (2.0 * h[k] + h[k - 1], h[k] + 2.0 * h[k - 1]);
            d[k] = (w1 + w2) / (w1 / del[k - 1] + w2 / del[k]);
        }
    }
    let end = |h0: f64, h1: f64, d0: f64, d1: f64| {
        let s = ((2.0 * h0 + h1) * d0 - h0 * d1) / (h0 + h1);
        if s * d0 <= 0.0 {
            0.0
        } else if d0 * d1 <= 0.0 && s.abs() > 3.0 * d0.abs() {
            3.0 * d0
        } else {
            s
        }
    };
    d[0] = end(h[0], h[1], del[0], del[1]);
    d[n - 1] = end(h[n - 2], h[n - 3], del[n - 2], del[n - 3]);
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::aero::tests::typical;
    use crate::aero::Aero;

    /// The shipped calibration with every `rho` at `rho`, so the tests do not depend on the fitted value.
    fn with_rho(rho: f64) -> Calibration {
        let mut c = Calibration::shipped().clone();
        for q in c.uncertainty.quantities.values_mut() {
            q.shared_fraction = rho;
        }
        c
    }

    /// `n` draws of the three log/shift fields at the grid nodes: `[draw][quantity][node]`.
    fn samples(u: &AeroUncertainty, n: usize, seed: u64) -> Vec<[Vec<f64>; 3]> {
        let mut rng = Rng::new(seed);
        (0..n)
            .map(|_| {
                let d = u.draw(&mut rng);
                [
                    u.nodes().iter().map(|&m| d.drag_multiplier(m).ln()).collect(),
                    u.nodes().iter().map(|&m| d.cn_multiplier(m).ln()).collect(),
                    u.nodes().iter().map(|&m| d.cp_shift_cal(m)).collect(),
                ]
            })
            .collect()
    }

    fn corr(s: &[[Vec<f64>; 3]], q: usize, i: usize, j: usize) -> f64 {
        let n = s.len() as f64;
        let (mi, mj) = (s.iter().map(|d| d[q][i]).sum::<f64>() / n, s.iter().map(|d| d[q][j]).sum::<f64>() / n);
        let cov = s.iter().map(|d| (d[q][i] - mi) * (d[q][j] - mj)).sum::<f64>() / n;
        let (vi, vj) = (s.iter().map(|d| (d[q][i] - mi).powi(2)).sum::<f64>() / n, s.iter().map(|d| (d[q][j] - mj).powi(2)).sum::<f64>() / n);
        cov / (vi * vj).sqrt()
    }

    fn node(u: &AeroUncertainty, mach: f64) -> usize {
        u.nodes().iter().position(|&m| (m - mach).abs() < 1e-12).expect("a grid node")
    }

    #[test]
    fn draws_have_zero_mean_and_the_scale_of_each_node() {
        let v = typical();
        let u = AeroUncertainty::new(Calibration::shipped(), &v, 1.0);
        let n = 4000;
        let s = samples(&u, n, 7);
        for (q, key) in KEYS.iter().enumerate() {
            for i in 0..u.nodes().len() {
                let tau = u.node_scale(key, i);
                assert!(tau > 0.0, "{key} node {i}");
                let mean = s.iter().map(|d| d[q][i]).sum::<f64>() / n as f64;
                let sd = (s.iter().map(|d| (d[q][i] - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
                assert!(mean.abs() < 4.5 * tau / (n as f64).sqrt(), "{key} M {}: mean {mean} for tau {tau}", u.nodes()[i]);
                assert!((sd / tau - 1.0).abs() < 0.08, "{key} M {}: sd {sd} for tau {tau}", u.nodes()[i]);
            }
        }
        // The scale is linear in the user's scale.
        let double = AeroUncertainty::new(Calibration::shipped(), &v, 2.0);
        let i = node(&u, 1.0);
        assert!((double.node_scale("cp", i) / u.node_scale("cp", i) - 2.0).abs() < 1e-12);
    }

    #[test]
    fn neighbouring_nodes_correlate_and_the_transonic_band_decorrelates_faster() {
        let v = typical();
        let u = AeroUncertainty::new(&with_rho(0.0), &v, 1.0);
        let s = samples(&u, 4000, 11);
        let (a, b, c, d) = (node(&u, 2.2), node(&u, 2.5), node(&u, 1.0), node(&u, 1.2));
        let smooth = corr(&s, 0, a, b);
        let fast = corr(&s, 0, c, d);
        assert!(smooth > 0.85, "supersonic neighbours {smooth}");
        assert!(fast < smooth, "a 0.2 step in the transonic band {fast} against a 0.3 step at M 2.2: {smooth}");
        // Far apart nodes are nearly independent without a shared part, and one value for the flight with it.
        assert!(corr(&s, 0, node(&u, 0.2), node(&u, 5.0)).abs() < 0.1);
        let shared = AeroUncertainty::new(&with_rho(1.0), &v, 1.0);
        let s1 = samples(&shared, 400, 13);
        assert!(corr(&s1, 0, node(&shared, 0.2), node(&shared, 5.0)) > 0.99);
    }

    #[test]
    fn the_quantities_are_correlated_as_the_calibration_says() {
        let v = typical();
        let cal = with_rho(0.5);
        let u = AeroUncertainty::new(&cal, &v, 1.0);
        let s = samples(&u, 6000, 17);
        let i = node(&u, 2.5);
        let n = s.len() as f64;
        let sample = |a: usize, b: usize| {
            let (ma, mb) = (s.iter().map(|d| d[a][i]).sum::<f64>() / n, s.iter().map(|d| d[b][i]).sum::<f64>() / n);
            let cov = s.iter().map(|d| (d[a][i] - ma) * (d[b][i] - mb)).sum::<f64>() / n;
            let (va, vb) = (s.iter().map(|d| (d[a][i] - ma).powi(2)).sum::<f64>() / n, s.iter().map(|d| (d[b][i] - mb).powi(2)).sum::<f64>() / n);
            cov / (va * vb).sqrt()
        };
        for (a, b) in [(0, 1), (0, 2), (1, 2)] {
            let want = cal.uncertainty.correlation[a][b];
            assert!((sample(a, b) - want).abs() < 0.06, "({a}, {b}): {} against {want}", sample(a, b));
        }
    }

    #[test]
    fn a_zero_scale_is_the_identity_and_none_is_too() {
        let v = typical();
        let u = AeroUncertainty::new(Calibration::shipped(), &v, 0.0);
        let mut rng = Rng::new(3);
        for d in [u.draw(&mut rng), AeroDraw::none()] {
            for m in [0.0, 0.3, 0.95, 1.07, 2.4, 6.0, 9.0] {
                assert_eq!(d.drag_multiplier(m), 1.0);
                assert_eq!(d.cn_multiplier(m), 1.0);
                assert_eq!(d.cp_shift_cal(m), 0.0);
            }
        }
    }

    #[test]
    fn the_interpolant_is_smooth_hits_the_nodes_and_holds_beyond_the_grid() {
        let v = typical();
        let u = AeroUncertainty::new(Calibration::shipped(), &v, 1.0);
        let d = u.draw(&mut Rng::new(5));
        let nodes = u.nodes();
        // Beyond the ends the value is held.
        assert_eq!(d.cp_shift_cal(-1.0), d.cp_shift_cal(0.0));
        assert_eq!(d.cp_shift_cal(20.0), d.cp_shift_cal(*nodes.last().unwrap()));
        // No jump anywhere (C1: the finite-difference slope has no step across a node) and no overshoot of the node values.
        let (lo, hi) = nodes.iter().map(|&m| d.drag_multiplier(m)).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| (l.min(x), h.max(x)));
        let eps = 1e-6;
        for &m in &nodes[1..nodes.len() - 1] {
            let (before, after) = ((d.cp_shift_cal(m) - d.cp_shift_cal(m - eps)) / eps, (d.cp_shift_cal(m + eps) - d.cp_shift_cal(m)) / eps);
            assert!((before - after).abs() < 1e-3 * (1.0 + before.abs()), "kink at {m}: {before} against {after}");
        }
        for k in 0..600 {
            let x = d.drag_multiplier(k as f64 * 0.01);
            assert!(x >= lo - 1e-12 && x <= hi + 1e-12);
        }
    }

    #[test]
    fn an_identity_perturbation_leaves_the_aerodynamics_unchanged() {
        let v = typical();
        let aero = Aero::new(&v);
        let none = AeroDraw::none();
        for m in [0.1, 0.8, 1.2, 3.0] {
            let nf = aero.normal_force(m, 5e6, 0.05);
            let same = nf.perturbed(none.cn_multiplier(m), none.cp_shift_cal(m) * v.reference_diameter);
            assert_eq!(nf, same);
            assert_eq!(nf.damping_sum(0.7), same.damping_sum(0.7));
        }
    }

    #[test]
    fn the_normal_force_perturbation_is_exact() {
        // Two components: CN 2 at station 0.3 and CN 4 at station 1.0.
        let (c1, x1, c2, x2) = (2.0_f64, 0.3_f64, 4.0_f64, 1.0_f64);
        let nf = super::super::NormalForce { cn_alpha: c1 + c2, cp: (c1 * x1 + c2 * x2) / (c1 + c2), s1: c1 * x1 + c2 * x2, s2: c1 * x1 * x1 + c2 * x2 * x2 };
        let (k, d, cg) = (1.2, 0.05, 0.6);
        let p = nf.perturbed(k, d);
        assert!((p.cn_alpha - k * (c1 + c2)).abs() < 1e-12);
        assert!((p.cp - (nf.cp + d)).abs() < 1e-12);
        // By hand: the same two components with their slopes times k and every station moved by d.
        let hand = k * (c1 * (x1 + d - cg).powi(2) + c2 * (x2 + d - cg).powi(2));
        assert!((p.damping_sum(cg) - hand).abs() < 1e-12, "{} against {hand}", p.damping_sum(cg));
    }

    #[test]
    fn a_stiffer_and_more_aft_normal_force_raises_the_pitch_frequency() {
        let v = typical();
        let aero = Aero::new(&v);
        let nf = aero.normal_force(0.3, 5e6, 0.02);
        let cg = nf.cp - 1.5 * v.reference_diameter;
        let freq = |n: &crate::NormalForce| crate::pitch_frequency(1000.0, v.reference_area(), n.cn_alpha, n.cp - cg, 0.1);
        let base = freq(&nf);
        assert!(freq(&nf.perturbed(1.2, 0.0)) > base);
        assert!(freq(&nf.perturbed(1.0, 0.3 * v.reference_diameter)) > base);
        assert!(freq(&nf.perturbed(1.0, -0.3 * v.reference_diameter)) < base);
    }

    #[test]
    fn a_rocket_at_rest_is_not_scaled_beyond_its_flying_nodes() {
        // Mach 0 has no Reynolds number, so it would read as far from the data and double the scale on the pad (see `AeroUncertainty::new`).
        let u = AeroUncertainty::new(Calibration::shipped(), &typical(), 1.0);
        assert_eq!(u.nodes()[0], 0.0);
        for key in KEYS {
            let flying = (1..u.nodes().len()).map(|i| u.node_scale(key, i)).fold(0.0, f64::max);
            assert!(u.node_scale(key, 0) <= flying, "{key}");
        }
    }
}
