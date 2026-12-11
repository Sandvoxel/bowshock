//! The result of one 3-D run.

use crate::engine::result::StopReason;
use crate::engine::three_d::run::cfl::CflEvent;

/// Result of one 3D run.
#[derive(Clone, Debug)]
pub struct PointResult3 {
    pub mach: f64,
    /// Incidence \[rad\].
    pub alpha: f64,
    pub cn: f64,
    pub ca: f64,
    /// Nose diameters from the tip.
    pub x_cp: f64,
    pub iterations: usize,
    /// `ResidualDrop` (converged), `CdStationary` (CN stationary), `MaxIterations` or `NonFinite`.
    pub stop_reason: StopReason,
    /// Orders of density-residual drop below the reference (peak) at the end of the run.
    pub drop_orders: f64,
    /// `(iteration, CN)` every `SAMPLE_EVERY` iterations.
    pub cn_history: Vec<(usize, f64)>,
    /// Largest `y+` of the streamwise no-slip walls (`y_plus_max`) and the mean Cp of the base (`base_cp`): `NaN` for Euler and from the GPU runner.
    pub y_plus_max: f64,
    pub cp_base: f64,
    /// Means over the last averaging window of the force samples (`StopRule3::observe`) when the run sampled one full window: `cn`, `ca` and `x_cp` above are
    /// these means when `stop_reason` is `MeanStationary`, the last state otherwise (a `MaxIterations` run of an oscillating wake has them here).
    pub window: Option<WindowMean>,
    /// The answers of the CFL controller to failures of the run, in order (`CflControl`); empty when it never had to step in. The `iterations` above count the accepted path;
    /// [`PointResult3::wasted_iterations`] are the ones run for nothing.
    pub cfl_events: Vec<CflEvent>,
}

impl PointResult3 {
    /// Iterations run and thrown away by the CFL controller.
    pub fn wasted_iterations(&self) -> usize {
        self.cfl_events.iter().map(|e| e.iteration - e.restored_to).sum()
    }

    /// The `cfl_max` the run ended with: the last event's, `None` when the controller never stepped in.
    pub fn final_cfl_cap(&self) -> Option<f64> {
        self.cfl_events.last().map(|e| e.cfl_after)
    }
}

/// Mean of the force coefficients over one averaging window of an oscillating run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMean {
    /// Iteration at the end of the window and its length.
    pub end: usize,
    pub length: usize,
    pub ca: f64,
    /// Zero without incidence.
    pub cn: f64,
    /// `cm / cn`, nose diameters from the tip; NaN without incidence.
    pub x_cp: f64,
    /// Largest relative half range `(max - min) / (2 |mean|)` of CA (and, at incidence, CN) over the window: the size of the oscillation, for an unsteady-wake warning.
    pub oscillation: f64,
}
