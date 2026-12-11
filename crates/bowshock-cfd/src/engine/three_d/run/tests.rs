use super::cfl::{CflControl, CFL_BACKOFF, CFL_FLOOR, GIVEUP_ROLLBACKS, MAX_ROLLBACKS};
use super::drift::{dominant_period, Drift};
use super::forces::LiftForces;
use super::result::PointResult3;
use super::run3_on;
use super::stop::{window_means, StopRule3, MEAN_EVERY, SAMPLE_EVERY};
use crate::engine::result::StopReason;
use crate::engine::three_d::case::Case3;

/// Feeds a synthetic run: residual `res(it)` every iteration, `cn(it + 1)` at the sample iterations. The stop, if any.
fn feed(res: impl Fn(usize) -> f64, cn: impl Fn(usize) -> f64) -> Option<(usize, StopReason)> {
    let mut rule = StopRule3::new(&Case3::tiny_anf(2.0, 2f64.to_radians()), false);
    for it in 0..3000 {
        let sample = (it + 1) % SAMPLE_EVERY == 0;
        if let Some(why) = rule.check(it, res(it), sample.then(|| cn(it + 1))) {
            return Some((it + 1, why));
        }
    }
    None
}

#[test]
fn a_frozen_state_without_a_residual_drop_is_a_failure() {
    // every CN sample bit-identical, the residual flat at 0.5: frozen, not stationary
    let stop = feed(|_| 0.5, |_| 0.316_928_495_035_045);
    assert_eq!(stop, Some((250, StopReason::NonFinite)));
}

#[test]
fn a_stationary_state_with_a_residual_drop_still_stops_stationary() {
    // identical CN samples but the residual fell 2 orders (a converged limit): CdStationary as before
    let stop = feed(|it| if it < 150 { 1.0 } else { 1e-2 }, |_| 0.3);
    assert_eq!(stop, Some((250, StopReason::CdStationary)));
    // a CN that wiggles at round-off level without a drop is not frozen (not bit-identical): CdStationary
    let stop = feed(|_| 0.5, |it| 0.3 + 1e-9 * (it % 3) as f64);
    assert_eq!(stop, Some((250, StopReason::CdStationary)));
}

#[test]
fn the_residual_drop_is_counted_from_the_second_order_phase() {
    // the first-order start-up (100 iterations) has a residual 6 orders above the second-order phase's, which is flat: no drop within the phase that
    // counts, so no stop on the drop (CN keeps changing, so not stationary either)
    let stop = feed(|it| if it < 100 { 1e3 } else { 1e-3 }, |it| 0.3 + 0.1 * ((it / 50) % 2) as f64);
    assert_eq!(stop, None);
    // the same drop inside the second-order phase stops the run
    let stop = feed(|it| if it < 200 { 1.0 } else { 1e-7 }, |it| 0.3 + 0.1 * ((it / 50) % 2) as f64);
    assert_eq!(stop, Some((201, StopReason::ResidualDrop)));
}

/// A subsonic base wake as measured on the GPU (M 0.5, 2 degrees): CA oscillating 57 % peak to peak with a period of 222 iterations plus a second line at 108,
/// CN 120 % at 108, on a start-up transient that dies out.
fn wake(it: usize, drift_per_1000: f64) -> LiftForces {
    let t = it as f64;
    let w = |p: f64, ph: f64| (2.0 * std::f64::consts::PI * t / p + ph).sin();
    let settle = 1.0 + 0.5 * (-t / 600.0).exp();
    let trend = 1.0 + drift_per_1000 * t / 1000.0;
    LiftForces {
        ca: 0.234 * trend * settle * (1.0 + 0.22 * w(222.0, 0.3) + 0.08 * w(108.0, 1.1)),
        cn: 0.0766 * settle * (1.0 + 0.5 * w(108.0, 0.7) + 0.1 * w(222.0, 2.0)),
        x_cp: 7.0 + 0.5 * w(150.0, 0.0),
    }
}

fn run_wake(drift: f64, alpha_deg: f64) -> (Option<(usize, StopReason)>, PointResult3) {
    let case = Case3::tiny_anf(0.5, alpha_deg.to_radians());
    let mut rule = StopRule3::new(&case, false);
    let mut stop = None;
    let mut last = 0;
    for it in 1..=8000 {
        last = it;
        let f = wake(it, drift);
        if rule.wants_forces(it, MEAN_EVERY) {
            rule.observe(it, &f);
        }
        // the monitor samples of the range rule every 50 iterations; the residual stays high (a limit cycle)
        let sample = (it % SAMPLE_EVERY == 0).then_some(f.cn);
        if let Some(why) = rule.check(it - 1, 1e-2, sample) {
            stop = Some((it, why));
            break;
        }
    }
    (stop, rule.finish(&case, wake(last, drift), last))
}

#[test]
fn an_oscillating_wake_with_a_stationary_mean_stops_on_the_window_mean() {
    let (stop, r) = run_wake(0.0, 2.0);
    let (it, why) = stop.expect("the run stops");
    assert_eq!(why, StopReason::MeanStationary);
    // two windows of 1000 after iteration 1000, and the start-up transient (600 iterations) decayed
    assert!((3000..=8000).contains(&it), "stopped at {it}");
    // the result is the window mean (exact: 0.234 times the settled factor), within the leftover of a window that is not a whole number of cycles, and the oscillation is reported
    let w = r.window.expect("a window");
    assert!((r.ca - 0.234).abs() < 0.234 * 0.012, "mean CA {} vs 0.234", r.ca);
    assert_eq!(r.ca, w.ca);
    assert!((r.cn - 0.0766).abs() < 0.0766 * 0.04, "mean CN {}", r.cn);
    assert!((r.x_cp - 7.0).abs() < 0.2, "x_cp {}", r.x_cp);
    assert!(w.oscillation > 0.5 && w.oscillation < 0.7, "oscillation {} (CN: 0.5 + 0.1 half range)", w.oscillation);
}

#[test]
fn an_oscillating_wake_whose_mean_drifts_does_not_stop_on_the_mean() {
    // 4 % of CA per 1000 iterations: the means of consecutive windows differ by 6 %
    let (stop, r) = run_wake(0.04, 0.0);
    assert!(stop.is_none(), "{stop:?}");
    assert!(r.window.is_some());
}

#[test]
fn at_incidence_a_drift_of_ca_alone_does_not_hold_the_mean_rule() {
    // the same CA drift at 2 degrees: CN and the moment are stationary in the mean, CA is not a target
    let (stop, _) = run_wake(0.04, 2.0);
    assert!(matches!(stop, Some((_, StopReason::MeanStationary))), "{stop:?}");
}

#[test]
fn at_incidence_the_window_means_judge_cn_and_the_moment_only() {
    // samples every 10 iterations to 400, windows of 100: CA drifts 10 % per window, CN and the moment are steady
    let steady = |ca_drift: f64, cn_drift: f64| -> Vec<(usize, [f64; 3])> {
        (1..=40).map(|k| (k * 10, [0.3 * (1.0 + ca_drift * k as f64 / 10.0), 0.1 * (1.0 + cn_drift * k as f64 / 10.0), 0.7])).collect()
    };
    let drifting_ca = steady(0.1, 0.0);
    let (_, agree) = window_means(&drifting_ca, 100, 100, 5e-3, false).expect("windows");
    assert!(!agree, "CA drifting: the zero-incidence rule waits");
    let (w, agree) = window_means(&drifting_ca, 100, 100, 2e-3, true).expect("windows");
    assert!(agree, "CA is not judged at incidence");
    assert!((w.cn - 0.1).abs() < 1e-12 && (w.x_cp - 7.0).abs() < 1e-12);
    // CN drifting 1 % per window is judged against incidence_tol
    let drifting_cn = steady(0.0, 0.01);
    assert!(!window_means(&drifting_cn, 100, 100, 2e-3, true).expect("windows").1);
    assert!(window_means(&drifting_cn, 100, 100, 2e-2, true).expect("windows").1);
}

#[test]
fn the_mean_rule_is_off_with_a_zero_window() {
    let mut case = Case3::tiny_anf(0.5, 2f64.to_radians());
    case.numerics.mean_window = 0;
    case.numerics.incidence_window = 0;
    let mut rule = StopRule3::new(&case, false);
    assert!(!rule.wants_forces(5000, MEAN_EVERY));
    rule.observe(5000, &wake(5000, 0.0));
    assert_eq!(rule.check(4999, 1e-2, None), None);
}

/// The windows and floors of the range rule lengthen as the CFL in force falls below `cfl_ref`: an algebraic settling `1 + 50 / t` looks stationary (5e-4 over a window) later
/// with a window of 2000 iterations than with 1000, and a CFL at or above `cfl_ref` changes nothing.
#[test]
fn the_stop_rule_windows_scale_with_the_cfl() {
    let mut case = Case3::tiny_anf(2.0, 0.0);
    case.numerics = crate::engine::three_d::case::Numerics3::viscous(2.0, 0);
    let stop_at = |cfl: Option<f64>| {
        let mut rule = StopRule3::new(&case, false);
        if let Some(c) = cfl {
            rule.set_cfl(c);
        }
        for it in 0..30_000 {
            let sample = (it + 1) % SAMPLE_EVERY == 0;
            if let Some(why) = rule.check(it, 1.0, sample.then(|| 1.0 + 50.0 / (it + 1) as f64)) {
                return (it + 1, why);
            }
        }
        panic!("no stop");
    };
    let (told_nothing, why) = stop_at(None);
    assert_eq!(why, StopReason::CdStationary);
    assert_eq!(stop_at(Some(20.0)), (told_nothing, why), "at cfl_ref");
    assert_eq!(stop_at(Some(50.0)), (told_nothing, why), "above cfl_ref");
    let (at10, _) = stop_at(Some(10.0));
    assert!(at10 as f64 > 1.25 * told_nothing as f64, "cfl 10 stopped at {at10}, cfl 20 at {told_nothing}");
}

/// The controller goes back to the last snapshot, lowers the cap by `CFL_BACKOFF` each time, logs it, and gives up after `MAX_ROLLBACKS`; a failure that repeats within
/// `REPEAT_WITHIN` iterations of a restore goes back past the restored state, to the latest older snapshot taken at a CFL the new cap allows.
#[test]
fn the_cfl_controller_goes_back_and_logs() {
    let mut ctl = CflControl::new('a', 50.0, 1.0);
    ctl.accept('b', 50, 2.7);
    ctl.accept('c', 100, 7.2);
    let back = ctl.fail(120, 12.0).expect("answers");
    assert_eq!((back.snapshot, back.iteration), ('c', 100));
    assert!((back.cap - 35.0).abs() < 1e-12 && (back.cfl - 7.2).abs() < 1e-12);
    // a failure straight after the restore: the older snapshot
    let again = ctl.fail(105, 8.0).expect("answers");
    assert_eq!((again.snapshot, again.iteration), ('b', 50));
    assert!((again.cap - 24.5).abs() < 1e-12 && (again.cfl - 2.7).abs() < 1e-12);
    // a failure long after it: the last one
    ctl.accept('d', 150, 5.0);
    let later = ctl.fail(400, 20.0).expect("answers");
    assert_eq!((later.snapshot, later.iteration), ('d', 150));
    assert_eq!(ctl.events.len(), 3);
    let e = ctl.events[0];
    assert_eq!((e.iteration, e.restored_to), (120, 100));
    assert!((e.cfl_before - 50.0).abs() < 1e-12 && (e.cfl_after - 35.0).abs() < 1e-12 && (e.cfl_reached - 12.0).abs() < 1e-12);
    while ctl.fail(5000 + 1000 * ctl.events.len(), 3.0).is_some() {}
    // the floor ends it: the cap never goes below CFL_FLOOR (50 x 0.7^k: 35, 24.5, 17.15, 12.0, 8.4, 5.88)
    assert!(ctl.cap() >= CFL_FLOOR && ctl.cap() * CFL_BACKOFF < CFL_FLOOR, "cap {}", ctl.cap());
    assert!(ctl.events.len() < MAX_ROLLBACKS);
    assert!(!ctl.active());
    let mut off = CflControl::new('a', 50.0, 1.0).with_enabled(false);
    assert!(off.fail(100, 9.0).is_none() && off.events.is_empty());
}

/// Fail-fast: the controller is spent after `GIVEUP_ROLLBACKS` answers (a switched-off controller never), and the next failure is where the CPU runner ends the run, `GaveUp`.
#[test]
fn a_failure_after_six_answers_ends_the_run() {
    let mut ctl = CflControl::new('a', 100.0, 1.0);
    for k in 0..GIVEUP_ROLLBACKS {
        assert!(!ctl.spent(GIVEUP_ROLLBACKS), "after {k} answers");
        ctl.fail(300 + 1000 * k, 50.0).expect("answers");
    }
    assert!(ctl.spent(GIVEUP_ROLLBACKS) && !ctl.spent(0), "0 is off");
    assert!(!CflControl::new('a', 100.0, 1.0).with_enabled(false).spent(GIVEUP_ROLLBACKS));
    // a point that fails at every CFL: the runner stops at the fourth failure instead of the ninth
    let mut case = Case3::tiny_anf(2.0, 2f64.to_radians());
    case.numerics.implicit.cfl_max = 4000.0;
    case.numerics.implicit.growth = 1.3;
    case.numerics.giveup_rollbacks = GIVEUP_ROLLBACKS;
    case.numerics.max_iter = 800;
    let mut s = case.build_solver().expect("solver");
    let r = run3_on(&case, &mut s, false);
    // the failed state is not finite here, which `finish` reports as such; a collapsed cell in a finite state is `GaveUp`
    assert!(matches!(r.stop_reason, StopReason::GaveUp | StopReason::NonFinite), "{:?} after {} iterations, {:?}", r.stop_reason, r.iterations, r.cfl_events);
    assert_eq!(r.cfl_events.len(), GIVEUP_ROLLBACKS);
}

/// The ramp's snapshots are kept: a slowly growing mode that survives a restore to the snapshot before the failure is answered by a restore to a state the lower cap would have
/// produced from the start (CFL ramp x1.02 per iteration to a cap of 100, a snapshot every 50 iterations).
#[test]
fn a_repeated_failure_goes_back_to_the_ramp() {
    let mut ctl = CflControl::new(0usize, 100.0, 1.0);
    let cfl = |it: usize| 1.02f64.powi(it as i32).min(100.0);
    for it in (50..=450).step_by(50) {
        ctl.accept(it, it, cfl(it));
    }
    // the ramp (iterations 0 to 200, below the cap) and the last two are kept
    let first = ctl.fail(500, 100.0).expect("answers");
    assert_eq!(first.iteration, 450);
    // collapse again within a chunk of the restore: back to a state at a CFL of at most 49 (iteration 150: 19.5; 200 is at 52.5)
    let again = ctl.fail(500, 70.0).expect("answers");
    assert_eq!((again.snapshot, again.iteration), (150, 150));
    assert!((again.cap - 49.0).abs() < 1e-9 && (again.cfl - cfl(150)).abs() < 1e-12);
    // and once more: at most 34.3
    let third = ctl.fail(300, 49.0).expect("answers");
    assert!(third.iteration < 150 && cfl(third.iteration) <= 34.3, "{}", third.iteration);
}

/// A run that goes unstable at a large `cfl_max` is taken back by the CPU runner with a lower one and finishes; the events are in the result and cost iterations.
#[test]
fn the_cpu_runner_answers_a_failure_with_a_lower_cfl() {
    let mut case = Case3::tiny_anf(2.0, 2f64.to_radians());
    case.numerics.implicit.cfl_max = 400.0;
    case.numerics.implicit.growth = 1.15;
    case.numerics.max_iter = 600;
    let mut s = case.build_solver().expect("solver");
    let r = run3_on(&case, &mut s, false);
    assert!(!r.cfl_events.is_empty(), "no failure at cfl_max 400: raise it");
    assert!(r.stop_reason != StopReason::NonFinite, "{:?} after {} iterations with {:?}", r.stop_reason, r.iterations, r.cfl_events);
    assert!(r.cn.is_finite() && r.ca.is_finite());
    assert!(r.final_cfl_cap().unwrap() < 400.0 && r.wasted_iterations() > 0);
    for w in r.cfl_events.windows(2) {
        assert!(w[1].cfl_before == w[0].cfl_after, "the cap only goes down, one step at a time: {:?}", r.cfl_events);
    }
}

/// Feeds `x(it)` every `MEAN_EVERY` iterations from 300 at CFL `cfl`; the iteration at which the drift rule (period-aware or the original one) settles, if it does by `max_it`.
fn drift_stop(aligned: bool, cfl: f64, max_it: usize, x: impl Fn(usize) -> f64) -> Option<usize> {
    let mut d = Drift::new(10_000.0, 5e-3, false, aligned);
    (300..=max_it).step_by(MEAN_EVERY).find(|&it| {
        d.feed(it, cfl, [x(it), 0.0, 0.0]);
        d.settled
    })
}

#[test]
fn the_drift_rule_stops_a_geometric_tail_within_its_tolerance_of_the_limit() {
    for aligned in [false, true] {
        // CA -> 0.35 with an e-fold of 50 000 summed CFL (2 500 iterations at CFL 20), the G-F1 sector's slow mode, 10 % away at the start
        let ca = |it: usize| 0.35 * (1.0 + 0.1 * (-(it as f64) * 20.0 / 50_000.0).exp());
        let stop = drift_stop(aligned, 20.0, 20_000, ca).expect("a geometric tail settles");
        let err = (ca(stop) / 0.35 - 1.0).abs();
        assert!(err < 6e-3, "stopped at {stop} with {err:.4} left");
        assert!(stop < 9_000, "stopped late: {stop}");
        // the same tail at CFL 100 is the same stretch of pseudo-time: five times fewer iterations
        let fast = |it: usize| 0.35 * (1.0 + 0.1 * (-(it as f64) * 100.0 / 50_000.0).exp());
        let stop100 = drift_stop(aligned, 100.0, 20_000, fast).expect("settles");
        assert!(stop100 * 4 < stop, "{stop100} vs {stop}");
    }
}

#[test]
fn the_drift_rule_does_not_stop_an_oscillation_or_a_steady_drift() {
    for aligned in [false, true] {
        // a limit cycle of 4 % around a fixed mean whose period (3 blocks) aliases the block means into an oscillation: rho < 0, never settled by the drift rule
        assert_eq!(drift_stop(aligned, 20.0, 20_000, |it| 0.4 * (1.0 + 0.04 * (it as f64 * std::f64::consts::TAU / 1_500.0).sin())), None);
        // a linear drift: rho = 1
        assert_eq!(drift_stop(aligned, 20.0, 20_000, |it| 0.4 + 1e-6 * it as f64), None);
    }
}

#[test]
fn the_period_of_a_shedding_wake_is_measured_under_a_settling_trend() {
    let tail = |it: usize| 0.35 * (1.0 + 0.1 * (-(it as f64) / 800.0).exp());
    let cycle = |it: usize, period: f64| tail(it) * (1.0 + 0.002 * (it as f64 * std::f64::consts::TAU / period).sin());
    for period in [11.4, 17.0, 22.3, 41.0] {
        let x: Vec<f64> = (600..1_000).step_by(MEAN_EVERY).map(|it| cycle(it, period)).collect();
        let t = dominant_period(&x, MEAN_EVERY as f64).unwrap_or(f64::NAN);
        assert!((t / period - 1.0).abs() < 0.03, "period {period} measured as {t}");
    }
    // no oscillation: a settling tail alone, a constant
    let tail_only: Vec<f64> = (600..1_000).step_by(MEAN_EVERY).map(tail).collect();
    assert_eq!(dominant_period(&tail_only, MEAN_EVERY as f64), None);
    assert_eq!(dominant_period(&[0.4; 200], MEAN_EVERY as f64), None);
}

#[test]
fn the_drift_rule_judges_a_limit_cycle_by_its_period_means() {
    // CA settles to 0.35 with an e-fold of 50 000 summed CFL (1 000 iterations at CFL 50) under a 10 % limit cycle of period 22.3 iterations: blocks of 200 iterations are 8.97
    // periods, the rule ends them after 9 and stops on the mean; the result of the run is that mean (the state at the stop is one phase of a 10 % cycle)
    let period = 22.3;
    let ca = |it: usize| 0.35 * (1.0 + 0.1 * (-(it as f64) * 50.0 / 50_000.0).exp()) * (1.0 + 0.1 * (it as f64 * std::f64::consts::TAU / period).sin());
    let mut d = Drift::new(10_000.0, 5e-3, false, true);
    let stop = (300..=20_000).step_by(MEAN_EVERY).find(|&it| {
        d.feed(it, 50.0, [ca(it), 0.0, 0.0]);
        d.settled
    });
    let stop = stop.expect("the period means of a limit cycle settle");
    let t = d.period.expect("the period is found");
    assert!((t / period - 1.0).abs() < 0.03, "period {t}");
    let (m, _, _) = d.oscillation_mean().expect("the swing is beyond the tolerance");
    let err = (m.unwrap() / 0.35 - 1.0).abs();
    assert!(err < 6e-3, "the mean of the last block is {err:.4} from the limit at {stop}");
    assert!(stop < 4_000, "stopped late: {stop}");
}

#[test]
fn a_rollback_starts_the_drift_blocks_again() {
    let mut d = Drift::new(10_000.0, 5e-3, false, true);
    for it in (300..=3_000).step_by(MEAN_EVERY) {
        d.feed(it, 20.0, [0.4, 0.0, 0.0]);
    }
    assert!(d.settled, "a flat CA settles");
    d.feed(2_000, 14.0, [0.4, 0.0, 0.0]);
    assert!(!d.settled && d.means.is_empty(), "the run went back: no block survives");
}
