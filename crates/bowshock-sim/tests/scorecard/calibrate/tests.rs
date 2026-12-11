use super::super::registry::Split;
use super::data::*;
use super::model::*;
use super::numerics::*;
use super::select::elpd_delta;
use super::*;
use bowshock_sim::aero::calibration::{band_weights, BANDS};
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
