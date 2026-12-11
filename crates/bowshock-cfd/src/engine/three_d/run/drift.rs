//! The extrapolated-drift rule of the stop rule: block means of the judged coefficients and the period of a shedding wake.

/// The extrapolated-drift rule of [`StopRule3`](super::stop::StopRule3): block means of the judged coefficients over `block` summed CFL and, from the last three, the ratio `rho` of a geometric tail
/// and the remaining change. With a shedding wake the blocks end after a whole number of the measured period ([`dominant_period`]), so a limit cycle is judged by its mean.
#[derive(Clone, Debug)]
pub(super) struct Drift {
    block: f64,
    tol: f64,
    /// The judged coefficients of `[CA, CN, CN x_cp]`: CA at zero incidence, CN and the moment at incidence.
    judged: [bool; 3],
    last_it: Option<usize>,
    /// Iteration the block being filled started after, summed CFL, sums and count of its samples.
    start_it: usize,
    summed: f64,
    acc: [f64; 3],
    n: usize,
    /// The iteration at which the block ends (a whole number of periods from its start), once its summed CFL is reached.
    target: Option<f64>,
    /// Every sample since the blocks started: the period is measured on the last of them.
    samples: Vec<[f64; 3]>,
    pub(super) means: Vec<[f64; 3]>,
    prev_rho: [Option<f64>; 3],
    /// The limit `m3 + e` the last block's judgement gave, per judged coefficient.
    prev_limit: [Option<f64>; 3],
    /// The period-aware rule (blocks of whole periods, limit test of consecutive blocks) instead of the original one (blocks of `block` summed CFL, ratio test of consecutive blocks).
    pub(super) aligned: bool,
    pub(super) settled: bool,
    /// The period of the last block (iterations; `None`: none was found in it) and the largest relative half range of the judged coefficients in it.
    pub(super) period: Option<f64>,
    swing: f64,
}

/// Range of periods (iterations) the drift rule aligns its blocks to: below 8 iterations a period is not resolved by samples every 2.
const PERIOD_RANGE: (f64, f64) = (8.0, 120.0);
/// The autocorrelation of the sample-to-sample changes at the period below which an oscillation is not taken for one.
const PERIOD_MIN_CORRELATION: f64 = 0.3;
/// A block is extended to a whole number of periods only when a period is found whose whole number fits in `PERIOD_MAX_BLOCKS` times the block's length.
const PERIOD_MAX_BLOCKS: f64 = 4.0;
/// The extrapolated limits of two consecutive blocks must agree within this fraction of the tolerance ([`Drift::judge`]).
const LIMIT_AGREEMENT: f64 = 0.5;

/// The dominant period (iterations) of the oscillation in `x` (samples `every` iterations apart), or `None`: the first autocorrelation peak of the sample-to-sample changes above
/// [`PERIOD_MIN_CORRELATION`] with a lag in [`PERIOD_RANGE`], refined by a parabola. Needs at least 12 changes, and three periods of them for the longest lag looked for.
pub(super) fn dominant_period(x: &[f64], every: f64) -> Option<f64> {
    let n = x.len().checked_sub(1)?;
    if n < 12 {
        return None;
    }
    let mut d: Vec<f64> = x.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = d.iter().sum::<f64>() / n as f64;
    d.iter_mut().for_each(|v| *v -= mean);
    let var: f64 = d.iter().map(|v| v * v).sum();
    if var <= 0.0 {
        return None;
    }
    let kmax = (n / 3).min((PERIOD_RANGE.1 / every) as usize);
    let kmin = ((PERIOD_RANGE.0 / every).ceil() as usize).max(2);
    // unbiased autocorrelation at lag k, normalised by the variance
    let ac: Vec<f64> = (0..=kmax + 1).map(|k| d[..n - k].iter().zip(&d[k..]).map(|(a, b)| a * b).sum::<f64>() / var * n as f64 / (n - k) as f64).collect();
    (kmin..=kmax).find(|&k| ac[k] > ac[k - 1] && ac[k] >= ac[k + 1] && ac[k] > PERIOD_MIN_CORRELATION).map(|k| {
        let den = ac[k - 1] - 2.0 * ac[k] + ac[k + 1];
        let off = if den != 0.0 { 0.5 * (ac[k - 1] - ac[k + 1]) / den } else { 0.0 };
        (k as f64 + off) * every
    })
}

impl Drift {
    pub(super) fn new(block: f64, tol: f64, incidence: bool, aligned: bool) -> Drift {
        let judged = if incidence { [false, true, true] } else { [true, false, false] };
        Drift {
            block,
            tol,
            judged,
            last_it: None,
            start_it: 0,
            summed: 0.0,
            acc: [0.0; 3],
            n: 0,
            target: None,
            samples: Vec::new(),
            means: Vec::new(),
            prev_rho: [None; 3],
            prev_limit: [None; 3],
            aligned,
            settled: false,
            period: None,
            swing: 0.0,
        }
    }

    pub(super) fn on(&self) -> bool {
        self.block > 0.0
    }

    /// The coefficients `x` of the state after `it` iterations, `cfl` the CFL of the iterations since the last sample. A sample at or before the last one (the runner went
    /// back to a snapshot) starts the blocks again.
    pub(super) fn feed(&mut self, it: usize, cfl: f64, x: [f64; 3]) {
        let Some(last) = self.last_it.filter(|&l| it > l) else {
            *self = Drift { last_it: Some(it), start_it: it, ..Drift::new(self.block, self.tol, self.judged[1], self.aligned) };
            return;
        };
        self.last_it = Some(it);
        self.summed += cfl * (it - last) as f64;
        for c in 0..3 {
            self.acc[c] += x[c];
        }
        self.n += 1;
        self.samples.push(x);
        if self.summed < self.block || self.n < 3 {
            return;
        }
        let (every, elapsed) = ((it - last) as f64, (it - self.start_it) as f64);
        let target = match self.target {
            Some(t) => t,
            None => {
                let t = match self.aligned.then(|| self.block_period(every)).flatten() {
                    Some(t) if t <= PERIOD_MAX_BLOCKS * elapsed => self.start_it as f64 + (elapsed / t - 0.15).ceil().max(1.0) * t,
                    _ => it as f64,
                };
                self.target = Some(t);
                t
            }
        };
        if (it as f64) < target - 0.5 * every {
            return;
        }
        let mean = self.acc.map(|a| a / self.n as f64);
        self.swing = self.relative_half_range();
        self.means.push(mean);
        (self.start_it, self.summed, self.acc, self.n, self.target) = (it, 0.0, [0.0; 3], 0, None);
        self.judge();
    }

    /// The period of the first judged coefficient that oscillates, measured on the samples of the block being filled and the two before it (at most 300 samples).
    fn block_period(&mut self, every: f64) -> Option<f64> {
        let from = self.samples.len().saturating_sub((3 * self.n).clamp(60, 300));
        let window = &self.samples[from..];
        let found = (0..3).filter(|&c| self.judged[c]).find_map(|c| dominant_period(&window.iter().map(|s| s[c]).collect::<Vec<_>>(), every));
        self.period = found;
        found
    }

    /// The largest half range of the judged coefficients over the block just filled (its last `n` samples), relative to its mean.
    fn relative_half_range(&self) -> f64 {
        let block = &self.samples[self.samples.len() - self.n..];
        (0..3)
            .filter(|&c| self.judged[c])
            .map(|c| {
                let (lo, hi, sum) = block.iter().fold((f64::INFINITY, f64::NEG_INFINITY, 0.0), |(l, h, a), s| (l.min(s[c]), h.max(s[c]), a + s[c]));
                0.5 * (hi - lo) / (sum / block.len() as f64).abs().max(1e-12)
            })
            .fold(0.0, f64::max)
    }

    /// `(CA, CN, x_cp)` of the last block (whole periods) when a period was found in it and the swing of a judged coefficient is beyond the tolerance, each `None` where it is not
    /// judged: the state at the stop is then one phase of the cycle and the means are the result.
    pub(super) fn oscillation_mean(&self) -> Option<(Option<f64>, Option<f64>, Option<f64>)> {
        let m = self.means.last().filter(|_| self.period.is_some() && self.swing > self.tol)?;
        Some(if self.judged[0] { (Some(m[0]), None, None) } else { (None, Some(m[1]), (m[1].abs() > 1e-12).then(|| m[2] / m[1])) })
    }

    /// Whether every judged coefficient has settled: its last two block changes are below a fifth of the tolerance, or the tail is geometric (`0 < rho < 0.95`) with remaining change
    /// `e = d2 rho / (1 - rho)` within the tolerance and a limit `m3 + e` within [`LIMIT_AGREEMENT`] of the tolerance of the previous block's (a merely repeating ratio is not enough).
    fn judge(&mut self) {
        let Some(&[m1, m2, m3]) = self.means.last_chunk::<3>() else { return };
        let mut settled = true;
        for c in (0..3).filter(|&c| self.judged[c]) {
            let (d1, d2) = (m2[c] - m1[c], m3[c] - m2[c]);
            let tol = self.tol * m3[c].abs() + 1e-4;
            let flat = d1.abs() <= 0.2 * tol && d2.abs() <= 0.2 * tol;
            let rho = d2 / d1;
            let geometric = rho > 0.0 && rho < 0.95;
            let remaining = if geometric { d2 * rho / (1.0 - rho) } else { 0.0 };
            let stable = if !self.aligned {
                self.prev_rho[c].is_some_and(|p| (rho - p).abs() < 0.15)
            } else {
                self.prev_limit[c].is_some_and(|p| (m3[c] + remaining - p).abs() <= LIMIT_AGREEMENT * tol)
            };
            let small = geometric && remaining.abs() <= tol;
            self.prev_rho[c] = geometric.then_some(rho);
            self.prev_limit[c] = geometric.then_some(m3[c] + remaining);
            settled &= flat || (geometric && stable && small);
        }
        self.settled = settled;
    }
}
