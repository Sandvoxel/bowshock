//! The CPU runner: iterates a [`Solver3`] under the stop rules and the CFL controller.

use crate::engine::result::StopReason;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::run::cfl::{state_collapsed, CflControl, ROLLBACK_RESIDUAL};
use crate::engine::three_d::run::forces::{lift_forces, zero_incidence};
use crate::engine::three_d::run::result::PointResult3;
use crate::engine::three_d::run::stop::{StopRule3, MEAN_EVERY, MONITOR_LIMIT, SAMPLE_EVERY};
use crate::engine::three_d::run::walls::{base_cp, y_plus_max};
use crate::solver::three_d::solver::{Scheme3, Solver3};

/// The quantity a run waits on: CN of a half domain at incidence; the axial force coefficient of a wedge, a sector, or a half domain at zero incidence (CN is
/// zero by symmetry there, only round-off to wait on).
fn monitor(case: &Case3, s: &Solver3) -> f64 {
    let f = lift_forces(case, s);
    if zero_incidence(&s.grid) || case.alpha.abs() < 1e-12 {
        f.ca
    } else {
        f.cn
    }
}

/// Iterate `s` (built from `case`) until a stop rule fires (see [`StopRule3`]). `warm` keeps the field of the previous run, sets the free stream of `case` and restarts the CFL ramp (no
/// first-order start-up). A step with a residual above [`ROLLBACK_RESIDUAL`] or a failed monitor goes back to the last snapshot with a lower `cfl_max` (`PointResult3::cfl_events`).
pub fn run3_on(case: &Case3, s: &mut Solver3, warm: bool) -> PointResult3 {
    s.cfg.freestream = case.freestream();
    s.restart_ramp();
    if warm {
        s.iter = s.iter.max(case.numerics.first_order_iters);
    }
    let mut rule = StopRule3::new(case, warm);
    rule.set_cfl(s.current_cfl());
    let mut ctl = matches!(s.cfg.scheme, Scheme3::Implicit(_))
        .then(|| CflControl::new((s.snapshot(), rule.clone()), s.cfl_cap(), s.current_cfl()).with_enabled(case.numerics.cfl_control));
    let mut it = 0;
    while it < case.numerics.max_iter {
        let cfl_now = s.current_cfl();
        let r = s.step();
        let cn = ((it + 1) % SAMPLE_EVERY == 0).then(|| monitor(case, s));
        if !r.is_finite()
            || r > ROLLBACK_RESIDUAL
            || cn.is_some_and(|c| !c.is_finite() || c.abs() > MONITOR_LIMIT || state_collapsed(&s.grid, &s.u, &case.freestream()))
        {
            if ctl.as_ref().is_some_and(|c| c.spent(case.numerics.giveup_rollbacks)) {
                it += 1;
                rule.abort(StopReason::GaveUp);
                break;
            }
            if let Some(back) = ctl.as_mut().and_then(|c| c.fail(it + 1, cfl_now)) {
                let (snapshot, saved_rule) = back.snapshot;
                s.restore(&snapshot);
                s.set_cfl_cap(back.cap);
                (rule, it) = (saved_rule, back.iteration);
                rule.set_cfl(s.current_cfl());
                continue;
            }
        }
        it += 1;
        if rule.wants_forces(it, MEAN_EVERY) {
            rule.observe(it, &lift_forces(case, s));
        }
        if rule.check(it - 1, r, cn).is_some() {
            break;
        }
        if let (Some(c), true) = (ctl.as_mut(), cn.is_some()) {
            c.accept((s.snapshot(), rule.clone()), it, s.current_cfl());
        }
        if let Some(t) = case.snapshots.as_ref().filter(|t| t.due(it)) {
            t.send(case, &s.grid, &s.u, it);
        }
        if cn.is_some() && rule.report(case, it).is_break() {
            rule.cancel();
            break;
        }
        rule.set_cfl(s.current_cfl());
    }
    let mut r = rule.finish(case, lift_forces(case, s), it);
    r.y_plus_max = y_plus_max(s);
    r.cp_base = base_cp(case, s);
    r.cfl_events = ctl.map(|c| c.events).unwrap_or_default();
    r
}

/// Cold run on a fresh solver.
pub fn run3_cold(case: &Case3) -> Result<PointResult3, crate::error::Error> {
    let mut s = case.build_solver()?;
    Ok(run3_on(case, &mut s, false))
}
