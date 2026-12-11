//! The facade's per-point timing log (instrumentation only).

use super::runner::Runner3;
use crate::analysis::Condition;

#[cfg(doc)]
use crate::analysis::Analysis;

/// Where the time of one point went outside the runner's own `PointTiming` (instrumentation only): case build, run, read-back, host work, field and teardown.
/// Logged per point and read with [`take_facade_timings`]; printed as `TIMING3 {json}` under `BOWSHOCK_TIMING`.
#[derive(Clone, Debug, Default)]
#[doc(hidden)]
pub struct FacadeTiming {
    /// `"point"` or `"drop"` (the teardown of a state).
    pub what: &'static str,
    pub mach: f64,
    pub alpha_deg: f64,
    pub kind: &'static str,
    /// Building the case ([`Analysis::solver3_case`]).
    pub case_s: f64,
    /// The whole run call: `cold` (grid or cache, context, upload, kernels, iterations) or `warm`.
    pub run_s: f64,
    /// [`Runner3::post`]: the device force reduction and the state download.
    pub post_s: f64,
    /// The guards, the wall samples and the point's numbers on the host.
    pub host_s: f64,
    /// The final `Field3`.
    pub field_s: f64,
    /// Dropping a solver state (device arrays, kernels).
    pub drop_s: f64,
    /// The cold run was on a solver kept from an earlier point.
    pub reused: bool,
    /// The axisymmetric seed of the point ([`Analysis::seed_axisymmetric`]): `""` none, `"seeded"` the run started from the wedge, `"no-seed"` the wedge failed,
    /// `"rerun"` the seeded run ended `Failed` or `Stalled` and was run again from the free stream.
    pub seed: &'static str,
    /// Wall seconds and iterations of the seed wedge solved for this point (zero when the wedge of its Mach number and tier was solved for an earlier point of the sweep).
    pub seed_s: f64,
    pub seed_iters: usize,
    /// The start from the converged field of a neighbouring Mach number ([`Analysis::warm_start`]): `""` none, `"warm"` it settled, `"rerun"` it ended `Failed` or `Stalled`
    /// and the point was run again from its seed or the free stream.
    pub neighbour: &'static str,
}

static FACADE_TIMINGS: std::sync::Mutex<Vec<FacadeTiming>> = std::sync::Mutex::new(Vec::new());

pub(super) fn record_facade(t: FacadeTiming) {
    if std::env::var_os("BOWSHOCK_TIMING").is_some() {
        eprintln!(
            "TIMING3 {{\"what\":\"{}\",\"kind\":\"{}\",\"mach\":{},\"alpha_deg\":{:.1},\"case_s\":{:.4},\"run_s\":{:.4},\"post_s\":{:.4},\"host_s\":{:.4},\"field_s\":{:.4},\"drop_s\":{:.4},\"reused\":{},\"seed\":\"{}\",\"seed_s\":{:.4},\"seed_iters\":{}}}",
            t.what, t.kind, t.mach, t.alpha_deg, t.case_s, t.run_s, t.post_s, t.host_s, t.field_s, t.drop_s, t.reused, t.seed, t.seed_s, t.seed_iters
        );
    }
    FACADE_TIMINGS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(t);
}

/// Drains the facade's timing log (see [`FacadeTiming`]).
#[doc(hidden)]
pub fn take_facade_timings() -> Vec<FacadeTiming> {
    std::mem::take(&mut *FACADE_TIMINGS.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// Hands `state` back to the runner (dropped or kept), logging how long that took.
pub(super) fn drop_timed<R: Runner3>(runner: &R, state: Option<R::State>, c: Condition) {
    if let Some(s) = state {
        let t = std::time::Instant::now();
        runner.recycle(s);
        record_facade(FacadeTiming { what: "drop", mach: c.mach, alpha_deg: c.alpha_deg, drop_s: t.elapsed().as_secs_f64(), ..Default::default() });
    }
}
