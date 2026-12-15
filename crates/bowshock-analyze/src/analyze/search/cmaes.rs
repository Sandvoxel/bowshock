//! CMA-ES (Hansen, "The CMA Evolution Strategy: A Tutorial"): rank-mu and rank-one covariance
//! updates with cumulative step-size adaptation, on the unit box via coordinate mirroring.

use bowshock_sim::rng::Rng;

/// Cyclic Jacobi eigen-decomposition of a symmetric matrix: eigenvalues and eigenvectors as columns of `v`.
fn jacobi(a: &[Vec<f64>]) -> (Vec<f64>, Vec<Vec<f64>>) {
    let n = a.len();
    let mut a: Vec<Vec<f64>> = a.to_vec();
    let mut v = vec![vec![0.0; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..60 {
        let off: f64 = (0..n).flat_map(|p| (p + 1..n).map(move |q| (p, q))).map(|(p, q)| a[p][q] * a[p][q]).sum();
        let diag: f64 = (0..n).map(|i| a[i][i] * a[i][i]).sum();
        if off <= 1e-30 * diag.max(f64::MIN_POSITIVE) {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = a[p][q];
                if apq == 0.0 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = theta.signum() / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                for row in a.iter_mut().chain(v.iter_mut()) {
                    let (x, y) = (row[p], row[q]);
                    row[p] = c * x - s * y;
                    row[q] = s * x + c * y;
                }
                for k in 0..n {
                    let (x, y) = (a[p][k], a[q][k]);
                    a[p][k] = c * x - s * y;
                    a[q][k] = s * x + c * y;
                }
            }
        }
    }
    ((0..n).map(|i| a[i][i]).collect(), v)
}

/// Reflects `v` at 0 and 1 until it lies inside the unit interval.
fn mirror(v: f64) -> f64 {
    let m = v.rem_euclid(2.0);
    if m > 1.0 {
        2.0 - m
    } else {
        m
    }
}

pub struct Cmaes {
    n: usize,
    lambda: usize,
    weights: Vec<f64>,
    mueff: f64,
    cs: f64,
    ds: f64,
    cc: f64,
    c1: f64,
    cmu: f64,
    chi_n: f64,
    mean: Vec<f64>,
    sigma: f64,
    ps: Vec<f64>,
    pc: Vec<f64>,
    cov: Vec<Vec<f64>>,
    /// Eigenvectors of `cov` as columns.
    b: Vec<Vec<f64>>,
    /// Square roots of the (clamped) eigenvalues of `cov`.
    d: Vec<f64>,
    cond: f64,
    rng: Rng,
    generation: usize,
    /// Unmirrored steps `y = (x - mean) / sigma` of the last `ask`, and their mirrored points.
    steps: Vec<Vec<f64>>,
    points: Vec<Vec<f64>>,
    best: Option<(Vec<f64>, f64)>,
    history: Vec<f64>,
}

impl Cmaes {
    pub fn new(mean: &[f64], sigma: f64, lambda: Option<usize>, seed: u64) -> Cmaes {
        let n = mean.len();
        let nf = n as f64;
        let lambda = lambda.unwrap_or(4 + (3.0 * nf.ln()).floor() as usize).max(4);
        let mu = lambda / 2;
        let raw: Vec<f64> = (1..=mu).map(|i| ((lambda as f64 + 1.0) / 2.0).ln() - (i as f64).ln()).collect();
        let total: f64 = raw.iter().sum();
        let weights: Vec<f64> = raw.iter().map(|w| w / total).collect();
        let mueff = 1.0 / weights.iter().map(|w| w * w).sum::<f64>();
        let cs = (mueff + 2.0) / (nf + mueff + 5.0);
        let ds = 1.0 + 2.0 * (((mueff - 1.0) / (nf + 1.0)).sqrt() - 1.0).max(0.0) + cs;
        let cc = (4.0 + mueff / nf) / (nf + 4.0 + 2.0 * mueff / nf);
        let c1 = 2.0 / ((nf + 1.3).powi(2) + mueff);
        let cmu = (1.0 - c1).min(2.0 * (mueff - 2.0 + 1.0 / mueff) / ((nf + 2.0).powi(2) + mueff));
        let identity: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| f64::from(i == j)).collect()).collect();
        Cmaes {
            n,
            lambda,
            weights,
            mueff,
            cs,
            ds,
            cc,
            c1,
            cmu,
            chi_n: nf.sqrt() * (1.0 - 1.0 / (4.0 * nf) + 1.0 / (21.0 * nf * nf)),
            mean: mean.to_vec(),
            sigma,
            ps: vec![0.0; n],
            pc: vec![0.0; n],
            cov: identity.clone(),
            b: identity,
            d: vec![1.0; n],
            cond: 1.0,
            rng: Rng::new(seed),
            generation: 0,
            steps: Vec::new(),
            points: Vec::new(),
            best: None,
            history: Vec::new(),
        }
    }

    pub fn lambda(&self) -> usize {
        self.lambda
    }

    /// Samples `lambda` points, mirrored into the unit box; the update keeps the unmirrored samples,
    /// so the search sees the continuous function `f` composed with the mirror.
    pub fn ask(&mut self) -> Vec<Vec<f64>> {
        self.steps.clear();
        self.points.clear();
        for _ in 0..self.lambda {
            let scaled: Vec<f64> = (0..self.n).map(|i| self.d[i] * self.rng.normal_single()).collect();
            let y: Vec<f64> = (0..self.n).map(|r| (0..self.n).map(|c| self.b[r][c] * scaled[c]).sum()).collect();
            self.points.push((0..self.n).map(|i| mirror(self.mean[i] + self.sigma * y[i])).collect());
            self.steps.push(y);
        }
        self.points.clone()
    }

    /// Scores of the last `ask` in order; lower is better, non-finite counts as worst.
    pub fn tell(&mut self, scores: &[f64]) {
        assert_eq!(scores.len(), self.lambda, "tell needs one score per asked point");
        assert_eq!(self.steps.len(), self.lambda, "tell without a matching ask");
        let n = self.n;
        let key = |s: f64| if s.is_finite() { s } else { f64::INFINITY };
        let mut order: Vec<usize> = (0..self.lambda).collect();
        order.sort_by(|&a, &b| key(scores[a]).total_cmp(&key(scores[b])));

        let top = order[0];
        self.history.push(key(scores[top]));
        if scores[top].is_finite() && self.best.as_ref().is_none_or(|(_, s)| scores[top] < *s) {
            self.best = Some((self.points[top].clone(), scores[top]));
        }

        let mut yw = vec![0.0; n];
        for (w, &i) in self.weights.iter().zip(&order) {
            for (acc, y) in yw.iter_mut().zip(&self.steps[i]) {
                *acc += w * y;
            }
        }
        for (m, y) in self.mean.iter_mut().zip(&yw) {
            *m += self.sigma * y;
        }

        // C^(-1/2) yw = B D^-1 B^T yw
        let bt: Vec<f64> = (0..n).map(|c| (0..n).map(|r| self.b[r][c] * yw[r]).sum::<f64>() / self.d[c]).collect();
        let whitened: Vec<f64> = (0..n).map(|r| (0..n).map(|c| self.b[r][c] * bt[c]).sum()).collect();
        let k = (self.cs * (2.0 - self.cs) * self.mueff).sqrt();
        for (p, w) in self.ps.iter_mut().zip(&whitened) {
            *p = (1.0 - self.cs) * *p + k * w;
        }
        let ps_norm = self.ps.iter().map(|v| v * v).sum::<f64>().sqrt();
        let decay = (1.0 - (1.0 - self.cs).powi(2 * (self.generation as i32 + 1))).sqrt();
        let hsig = f64::from(ps_norm / decay / self.chi_n < 1.4 + 2.0 / (n as f64 + 1.0));
        let kc = hsig * (self.cc * (2.0 - self.cc) * self.mueff).sqrt();
        for (p, y) in self.pc.iter_mut().zip(&yw) {
            *p = (1.0 - self.cc) * *p + kc * y;
        }

        let stall = (1.0 - hsig) * self.cc * (2.0 - self.cc);
        let keep = 1.0 - self.c1 - self.cmu;
        for r in 0..n {
            for c in 0..n {
                let rank_mu: f64 = self.weights.iter().zip(&order).map(|(w, &i)| w * self.steps[i][r] * self.steps[i][c]).sum();
                self.cov[r][c] = keep * self.cov[r][c] + self.c1 * (self.pc[r] * self.pc[c] + stall * self.cov[r][c]) + self.cmu * rank_mu;
            }
        }
        for r in 0..n {
            for c in 0..r {
                let avg = 0.5 * (self.cov[r][c] + self.cov[c][r]);
                self.cov[r][c] = avg;
                self.cov[c][r] = avg;
            }
        }
        self.sigma *= (self.cs / self.ds * (ps_norm / self.chi_n - 1.0)).exp();

        let (values, vectors) = jacobi(&self.cov);
        let top_eig = values.iter().cloned().fold(f64::MIN_POSITIVE, f64::max);
        let floor = top_eig * 1e-30;
        let low_eig = values.iter().cloned().fold(f64::INFINITY, f64::min).max(floor);
        self.cond = top_eig / low_eig;
        self.d = values.iter().map(|v| v.max(floor).sqrt()).collect();
        self.b = vectors;
        self.generation += 1;
        self.steps.clear();
    }

    pub fn converged(&self) -> bool {
        let max_diag = self.cov.iter().enumerate().map(|(i, r)| r[i]).fold(0.0, f64::max);
        if self.sigma * max_diag.sqrt() < 1e-3 || self.cond > 1e14 {
            return true;
        }
        let window = 10 + (30 * self.n).div_ceil(self.lambda);
        if self.history.len() < window {
            return false;
        }
        let recent = &self.history[self.history.len() - window..];
        let (lo, hi) = recent.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        let scale = self.best.as_ref().map_or(1.0, |(_, s)| s.abs().max(1.0));
        hi.is_finite() && hi - lo < 1e-6 * scale
    }

    /// Best mirrored point and its score over every generation so far.
    #[cfg(test)]
    pub fn best(&self) -> Option<(Vec<f64>, f64)> {
        self.best.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs until the score is tiny or `cap` generations pass; `converged()` is deliberately not the
    /// stop here, its 1e-3 step-size rule is looser than the accuracy these tests demand.
    fn run(f: &dyn Fn(&[f64]) -> f64, start: &[f64], sigma: f64, seed: u64) -> (Cmaes, usize) {
        let mut cma = Cmaes::new(start, sigma, None, seed);
        let mut gens = 0;
        while cma.best().is_none_or(|(_, s)| s > 1e-11) && gens < 500 {
            let pts = cma.ask();
            assert!(pts.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
            let scores: Vec<f64> = pts.iter().map(|p| f(p)).collect();
            cma.tell(&scores);
            gens += 1;
        }
        (cma, gens)
    }

    #[test]
    fn sphere_five_dims() {
        let f = |x: &[f64]| x.iter().map(|v| (v - 0.3).powi(2)).sum::<f64>();
        let (cma, gens) = run(&f, &[0.8; 5], 0.3, 1);
        let (_, best) = cma.best().unwrap();
        assert!(best < 1e-8, "best {best} after {gens} generations");
        assert!(cma.converged());
    }

    #[test]
    fn rotated_ill_conditioned_ellipsoid() {
        let (c, s) = (0.6f64, 0.8f64);
        let centre = [0.4, 0.55, 0.6, 0.35];
        let f = |x: &[f64]| {
            let d: Vec<f64> = x.iter().zip(&centre).map(|(a, b)| a - b).collect();
            // Rotate in the (0,1) and (2,3) planes, then stretch by 1..100 per axis (cond 1e4).
            let r = [c * d[0] - s * d[1], s * d[0] + c * d[1], c * d[2] - s * d[3], s * d[2] + c * d[3]];
            [1.0, 10.0, 30.0, 100.0].iter().zip(r).map(|(k, v)| k * k * v * v).sum::<f64>()
        };
        let (cma, gens) = run(&f, &[0.5; 4], 0.3, 2);
        let (_, best) = cma.best().unwrap();
        assert!(best < 1e-8, "best {best} after {gens} generations");
        assert!(cma.converged());
    }

    #[test]
    fn optimum_on_the_box_boundary() {
        let f = |x: &[f64]| (x[0] - 1.4).powi(2) + (x[1] - 0.5).powi(2) + (x[2] - 0.2).powi(2);
        let mut cma = Cmaes::new(&[0.5; 3], 0.3, None, 3);
        for _ in 0..500 {
            if cma.converged() {
                break;
            }
            let pts = cma.ask();
            cma.tell(&pts.iter().map(|p| f(p)).collect::<Vec<_>>());
        }
        let (x, _) = cma.best().unwrap();
        assert!((x[0] - 1.0).abs() < 1e-3 && (x[1] - 0.5).abs() < 1e-2 && (x[2] - 0.2).abs() < 1e-2, "{x:?}");
        assert!(cma.converged());
    }

    #[test]
    fn same_seed_same_asks() {
        let f = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
        let trace = |seed| {
            let mut cma = Cmaes::new(&[0.5; 3], 0.3, Some(8), seed);
            let mut all = Vec::new();
            for _ in 0..5 {
                let pts = cma.ask();
                cma.tell(&pts.iter().map(|p| f(p)).collect::<Vec<_>>());
                all.push(pts);
            }
            all
        };
        assert_eq!(trace(9), trace(9));
        assert_ne!(trace(9), trace(10));
    }

    #[test]
    fn non_finite_scores_are_worst() {
        let mut cma = Cmaes::new(&[0.5; 2], 0.2, None, 4);
        let pts = cma.ask();
        let mut scores = vec![f64::NAN; pts.len()];
        scores[2] = 1.0;
        cma.tell(&scores);
        assert_eq!(cma.best().unwrap().0, pts[2]);
    }

    #[test]
    fn mirror_reflects_into_the_box() {
        assert!((mirror(-0.25) - 0.25).abs() < 1e-12);
        assert!((mirror(1.25) - 0.75).abs() < 1e-12);
        assert!((mirror(2.25) - 0.25).abs() < 1e-12);
        assert!((mirror(-1.25) - 0.75).abs() < 1e-12);
    }
}
