//! The stop rules of a 3-D run, shared by the CPU and GPU runners.

use crate::engine::result::StopReason;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::grid::Domain3;
use crate::engine::three_d::run::drift::Drift;
use crate::engine::three_d::run::forces::LiftForces;
use crate::engine::three_d::run::result::{PointResult3, WindowMean};
use crate::progress::{drop_orders, spread, Progress};
use std::ops::ControlFlow;

/// Largest magnitude of the convergence monitor (a drag or pressure coefficient) of a meaningful solution; a sample beyond it, or a
/// non-finite one, means the state has blown up (the residual of such a state can still be finite).
pub const MONITOR_LIMIT: f64 = 1e3;

/// Iterations between samples of the normal force.
pub const SAMPLE_EVERY: usize = 50;
/// Iterations between the force samples the runners offer to [`StopRule3::wants_forces`]: the period-aware drift rule takes every one, since a subsonic base wake sheds with a period of
/// 10 to 30 iterations that the 50-iteration samples alias. The original drift rule and the mean rule take every [`MEAN_SAMPLE_EVERY`]-th.
pub const MEAN_EVERY: usize = 2;
/// Iterations between the samples of the mean-stationary rule and of the original drift rule.
const MEAN_SAMPLE_EVERY: usize = 10;
/// Orders of density-residual drop that end a run as [`StopReason::ResidualDrop`].
const DROP_ORDERS: f64 = 6.0;

/// The stop rules of a 3D run, shared by the CPU and GPU runners: feed it every iteration's residual (and, at iterations `it + 1 = 0 mod SAMPLE_EVERY`, the sampled CN). In order: a non-finite
/// residual or CN; a residual drop of [`DROP_ORDERS`] below the peak of the second-order phase; a range of the last window of CN samples below `rel_tol |mean|`; then the mean and drift rules.
#[derive(Clone)]
pub struct StopRule3 {
    skip: usize,
    nwin: usize,
    window: usize,
    rel_tol: f64,
    rmax: f64,
    r: f64,
    hist: Vec<(usize, f64)>,
    reason: StopReason,
    min_iters: usize,
    mean_window: usize,
    mean_from: usize,
    mean_tol: f64,
    incidence: bool,
    /// `(iteration, [CA, CN, CN x_cp])` every [`MEAN_EVERY`] iterations after `mean_from`.
    samples: Vec<(usize, [f64; 3])>,
    mean_ready: bool,
    last_window: Option<WindowMean>,
    /// `cfl_ref` of the numerics and the CFL in force (`NaN`: not told): the windows and floors are multiplied by `max(1, cfl_ref / cfl_now)`.
    cfl_ref: f64,
    cfl_now: f64,
    /// The extrapolated-drift rule (`Numerics3::drift_block`) and the iteration after which it is fed (past the first-order start-up).
    drift: Drift,
    drift_from: usize,
}

impl StopRule3 {
    pub fn new(case: &Case3, warm: bool) -> StopRule3 {
        let n = &case.numerics;
        let incidence = case.alpha.abs() >= 1e-12 && matches!(case.grid.domain, Domain3::Half { .. });
        // at incidence the mean rule has its own window, start and tolerance, judging CN and the moment (CA is not a product there)
        let (mean_window, mean_from, mean_tol) =
            if incidence { (n.incidence_window, n.incidence_from, n.incidence_tol) } else { (n.mean_window, n.mean_from, n.mean_tol) };
        StopRule3 {
            skip: if warm { 0 } else { n.first_order_iters.max(20) },
            nwin: (n.window / SAMPLE_EVERY).max(1),
            window: n.window,
            rel_tol: n.rel_tol,
            rmax: 0.0,
            r: f64::NAN,
            hist: Vec::new(),
            reason: StopReason::MaxIterations,
            min_iters: if warm { n.warm_min_iters } else { n.stationary_min_iters },
            mean_window,
            mean_from,
            mean_tol,
            incidence,
            samples: Vec::new(),
            mean_ready: false,
            last_window: None,
            cfl_ref: n.cfl_ref,
            cfl_now: f64::NAN,
            drift: Drift::new(n.drift_block, n.drift_tol, incidence, n.drift_period_aware),
            drift_from: if warm { 0 } else { n.first_order_iters.max(20) } + 2 * SAMPLE_EVERY,
        }
    }

    /// Tells the rule the CFL in force (a runner calls it before the iterations it feeds): every window and floor scales with `max(1, cfl_ref / cfl)`, so a run at a lower CFL, which settles
    /// proportionally slower, is judged over proportionally longer windows (`Numerics3::cfl_ref`).
    pub fn set_cfl(&mut self, cfl: f64) {
        self.cfl_now = cfl;
    }

    /// The factor of the windows and floors now: 1 at and above `cfl_ref`, without a CFL or with `cfl_ref` 0.
    fn scale(&self) -> f64 {
        if self.cfl_ref > 0.0 && self.cfl_now > 0.0 {
            (self.cfl_ref / self.cfl_now).max(1.0)
        } else {
            1.0
        }
    }

    /// Whether the runner is to feed [`StopRule3::observe`] after `iterations` iterations: the iteration is a multiple of `every` and the drift rule is on and past the start-up
    /// (and, unless it is the period-aware one, a multiple of [`MEAN_SAMPLE_EVERY`]), or the mean rule is on, past `mean_from` (scaled with the CFL) and at a multiple of [`MEAN_SAMPLE_EVERY`].
    pub fn wants_forces(&self, iterations: usize, every: usize) -> bool {
        let mean = self.mean_window > 0 && iterations as f64 > self.mean_from as f64 * self.scale() && iterations.is_multiple_of(MEAN_SAMPLE_EVERY);
        let drift = self.drift.on() && iterations > self.drift_from && (self.drift.aligned || iterations.is_multiple_of(MEAN_SAMPLE_EVERY));
        (mean || drift) && iterations.is_multiple_of(every)
    }

    /// The force coefficients `f` of the state after `iterations` iterations (see [`StopRule3::wants_forces`]); call before [`StopRule3::check`] of the same iteration. Agreeing window means
    /// (`window_means`) end the run as [`StopReason::MeanStationary`] and the drift rule's verdict as [`StopReason::Settled`], both at the next `check`.
    pub fn observe(&mut self, iterations: usize, f: &LiftForces) {
        if !(f.ca.is_finite() && f.cn.is_finite()) {
            return;
        }
        let cm = if self.incidence && f.x_cp.is_finite() { f.cn * f.x_cp } else { 0.0 };
        if self.drift.on() && iterations > self.drift_from && (self.drift.aligned || iterations.is_multiple_of(MEAN_SAMPLE_EVERY)) {
            let cfl = if self.cfl_now > 0.0 { self.cfl_now } else { self.cfl_ref.max(1.0) };
            self.drift.feed(iterations, cfl, [f.ca, f.cn, cm]);
        }
        let s = self.scale();
        if self.mean_window == 0 || iterations as f64 <= self.mean_from as f64 * s || !iterations.is_multiple_of(MEAN_SAMPLE_EVERY) {
            return;
        }
        self.samples.push((iterations, [f.ca, f.cn, cm]));
        if let Some((mean, agree)) =
            window_means(&self.samples, (self.mean_window as f64 * s).round() as usize, (self.mean_from as f64 * s) as usize, self.mean_tol, self.incidence)
        {
            self.last_window = Some(mean);
            self.mean_ready = agree;
        }
    }

    /// Reports the run's progress after `iterations` iterations to the case's sink; `Break` when the sink asks to stop, and `Continue`
    /// without a sink.
    pub fn report(&self, case: &Case3, iterations: usize) -> ControlFlow<()> {
        let Some(sink) = &case.progress else { return ControlFlow::Continue(()) };
        sink.report(&Progress {
            mach: case.mach,
            alpha: case.alpha,
            iteration: iterations,
            max_iterations: case.numerics.max_iter,
            residual_drop_orders: drop_orders(self.rmax, self.r),
            monitor: self.hist.last().map_or(f64::NAN, |h| h.1),
            spread: spread(&self.hist, self.nwin),
            tolerance: Some(self.rel_tol),
        })
    }

    /// Ends the run for `why` without a stop rule firing (a runner's fail-fast): [`StopRule3::finish`] reports it.
    pub fn abort(&mut self, why: StopReason) {
        self.reason = why;
    }

    /// Marks the run as ended by the sink: [`StopRule3::finish`] reports [`StopReason::Cancelled`].
    pub fn cancel(&mut self) {
        self.reason = StopReason::Cancelled;
    }

    /// Residual `r` of iteration `it` (0-based) and, at a sample iteration, the CN of the state after it. `Some(reason)` ends the run
    /// with `it + 1` iterations.
    pub fn check(&mut self, it: usize, r: f64, cn: Option<f64>) -> Option<StopReason> {
        self.r = r;
        let stop = |s: &mut Self, why| {
            s.reason = why;
            Some(why)
        };
        if !r.is_finite() {
            return stop(self, StopReason::NonFinite);
        }
        if it >= self.skip {
            self.rmax = self.rmax.max(r);
        }
        let drop = if self.rmax > 0.0 { (self.rmax / r.max(1e-300)).log10() } else { 0.0 };
        if drop >= DROP_ORDERS {
            return stop(self, StopReason::ResidualDrop);
        }
        if let Some(cn) = cn {
            if !cn.is_finite() || cn.abs() > MONITOR_LIMIT {
                return stop(self, StopReason::NonFinite);
            }
            self.hist.push((it + 1, cn));
            let (nwin, floor) = (((self.nwin as f64) * self.scale()).ceil() as usize, (self.window.max(self.min_iters) as f64 * self.scale()) as usize);
            if it + 1 >= floor && self.hist.len() >= nwin {
                let w = &self.hist[self.hist.len() - nwin..];
                // a state that no longer changes (every sample bit-identical) without a residual drop is a frozen run, not a converged one
                if drop < 1.0 && w.iter().all(|&(_, c)| c.to_bits() == w[0].1.to_bits()) {
                    return stop(self, StopReason::NonFinite);
                }
                let (lo, hi, sum) = w.iter().fold((f64::INFINITY, f64::NEG_INFINITY, 0.0), |a, &(_, c)| (a.0.min(c), a.1.max(c), a.2 + c));
                if hi - lo < self.rel_tol * (sum / nwin as f64).abs() {
                    return stop(self, StopReason::CdStationary);
                }
            }
        }
        if self.mean_ready {
            return stop(self, StopReason::MeanStationary);
        }
        if self.drift.settled {
            return stop(self, StopReason::Settled);
        }
        None
    }

    /// Result after `iterations` iterations with the final forces `f`.
    pub fn finish(self, case: &Case3, f: LiftForces, iterations: usize) -> PointResult3 {
        let mut reason = self.reason;
        if reason != StopReason::NonFinite && !(f.cn.is_finite() && f.ca.is_finite() && f.cn.abs() <= MONITOR_LIMIT) {
            reason = StopReason::NonFinite;
        }
        let drop_orders = if self.rmax > 0.0 && self.r.is_finite() { (self.rmax / self.r.max(1e-300)).log10() } else { 0.0 };
        let mut f = f;
        if let (StopReason::MeanStationary, Some(w)) = (reason, self.last_window) {
            // the state at the stop is one phase of the oscillation: the result is the mean of the window
            (f.ca, f.cn, f.x_cp) = (w.ca, w.cn, if self.incidence { w.x_cp } else { f.x_cp });
        }
        if let (StopReason::Settled, Some((ca, cn, x_cp))) = (reason, self.drift.oscillation_mean()) {
            // the same for a limit cycle the drift rule judged by its period means, when its swing is beyond the rule's tolerance
            (f.ca, f.cn, f.x_cp) = (ca.unwrap_or(f.ca), cn.unwrap_or(f.cn), x_cp.unwrap_or(f.x_cp));
        }
        PointResult3 {
            mach: case.mach,
            alpha: case.alpha,
            cn: f.cn,
            ca: f.ca,
            x_cp: f.x_cp,
            window: self.last_window,
            iterations,
            stop_reason: reason,
            drop_orders,
            cn_history: self.hist,
            y_plus_max: f64::NAN,
            cp_base: f64::NAN,
            cfl_events: Vec::new(),
        }
    }
}

/// Means of CA, CN and the moment over the last window of `length` iterations of `samples` and of the window before it, and whether they agree for every judged coefficient (CA; at incidence CN
/// and the moment) within `tol |m| + 1e-4`. `None` until both windows lie after `from` and hold at least 8 samples each; returns the second window's means with its oscillation.
pub(super) fn window_means(samples: &[(usize, [f64; 3])], length: usize, from: usize, tol: f64, incidence: bool) -> Option<(WindowMean, bool)> {
    let &(end, _) = samples.last()?;
    if length == 0 || end < from + 2 * length {
        return None;
    }
    let lo1 = end - length;
    let lo0 = lo1 - length;
    let second: Vec<&[f64; 3]> = samples.iter().filter(|s| s.0 > lo1).map(|s| &s.1).collect();
    let first: Vec<&[f64; 3]> = samples.iter().filter(|s| s.0 > lo0 && s.0 <= lo1).map(|s| &s.1).collect();
    if first.len() < 8 || second.len() < 8 {
        return None;
    }
    let mean = |w: &[&[f64; 3]], c: usize| w.iter().map(|s| s[c]).sum::<f64>() / w.len() as f64;
    let n = if incidence { 3 } else { 1 };
    let (mut agree, mut oscillation) = (true, 0.0f64);
    for c in 0..n {
        let (m0, m1) = (mean(&first, c), mean(&second, c));
        let m = 0.5 * (m0 + m1);
        if !incidence || c > 0 {
            agree &= (m1 - m0).abs() <= tol * m.abs() + 1e-4;
        }
        let (lo, hi) = second.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), s| (l.min(s[c]), h.max(s[c])));
        // the moment is a ratio (CN x_cp) whose mean can vanish while its swing does not: it takes part in the agreement, not in the oscillation
        if c < 2 {
            oscillation = oscillation.max(0.5 * (hi - lo) / m1.abs().max(1e-12));
        }
    }
    let (ca, cn, cm) = (mean(&second, 0), mean(&second, 1), mean(&second, 2));
    let x_cp = if incidence && cn.abs() > 1e-12 { cm / cn } else { f64::NAN };
    Some((WindowMean { end, length, ca, cn: if incidence { cn } else { 0.0 }, x_cp, oscillation }, agree))
}
