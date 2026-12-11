//! The CFL controller by rollback and the collapse test that triggers it.

use crate::solver::three_d::gas::{cons_to_prim3, Cons3};
use crate::solver::three_d::grid::{Grid3, PART_FLUID};

/// A step whose density residual is above this (or not finite), or a force monitor that is not finite, is a failure for the CFL controller ([`CflControl`]).
pub const ROLLBACK_RESIDUAL: f64 = 1e5;

/// A state with a density or pressure below this fraction of the free stream's in any cell is a failure for the controller at the next sample ([`collapsed`]): an unstable wake
/// collapses towards vacuum while residual and monitor stay finite, and the snapshots taken meanwhile would restore the damage.
pub const COLLAPSE_FLOOR: f64 = 1e-3;

/// Whether the smallest density `rho_min` and pressure `p_min` of a state are below [`COLLAPSE_FLOOR`] of the free stream `fs` (`[rho, u, v, w, p]`); a NaN counts.
pub fn collapsed(rho_min: f64, p_min: f64, fs: &[f64; 5]) -> bool {
    !(rho_min >= COLLAPSE_FLOOR * fs[0] && p_min >= COLLAPSE_FLOOR * fs[4])
}

/// [`collapsed`] for the state `u` on `g`, over the fluid cells.
pub(super) fn state_collapsed(g: &Grid3, u: &[Cons3], fs: &[f64; 5]) -> bool {
    let (mut rho, mut p) = (f64::INFINITY, f64::INFINITY);
    for (cell, q) in u.iter().enumerate() {
        if g.part[cell] == PART_FLUID {
            let w = cons_to_prim3(q);
            (rho, p) = (rho.min(w[0]), p.min(w[4]));
            if w[0].is_nan() || w[4].is_nan() {
                return true;
            }
        }
    }
    collapsed(rho, p, fs)
}

/// The factor of `cfl_max` after a failure.
pub const CFL_BACKOFF: f64 = 0.7;
/// A failure within this many iterations of a restore is a repeat: the restored state holds the growing mode, and [`CflControl::fail`] goes back past it to a state from a CFL at or below the new cap.
const REPEAT_WITHIN: usize = 250;
/// Failures after which the controller gives up (0.7^12 = 0.014 of the start cap): the run then fails as it would have without it.
pub(super) const MAX_ROLLBACKS: usize = 12;
/// The hard floor of the controller: it never lowers `cfl_max` below this; a point that fails again there is a failed point, not retried.
pub(super) const CFL_FLOOR: f64 = 5.0;
/// Fail-fast: a failure after this many answers of the controller ends the run (`StopReason::GaveUp`); what still fails after six is a grid or wake defect that the CFL does not touch.
pub const GIVEUP_ROLLBACKS: usize = 6;

/// One answer of the CFL controller to a failed stretch of a run: the run went back to the snapshot at `restored_to` with `cfl_max` lowered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CflEvent {
    /// Iteration (of the accepted path of the run) at which the failure showed.
    pub iteration: usize,
    /// The CFL in force at the failure (the ramp's value, at most `cfl_before`).
    pub cfl_reached: f64,
    /// `cfl_max` before and after the answer.
    pub cfl_before: f64,
    pub cfl_after: f64,
    /// Iteration of the snapshot the run returned to: `iteration - restored_to` iterations were run for nothing.
    pub restored_to: usize,
}

/// Where a run goes back to after a failure ([`CflControl::fail`]).
pub struct Restore<S> {
    pub snapshot: S,
    /// Its iteration and the CFL in force then.
    pub iteration: usize,
    pub cfl: f64,
    /// The new `cfl_max`.
    pub cap: f64,
}

/// The CFL controller by rollback: the runner starts at the engine's `cfl_max`, hands over a snapshot `S` after every good stretch of `SAMPLE_EVERY` iterations ([`CflControl::accept`]) and at a failure
/// ([`CflControl::fail`]) goes back to the last one with `cfl_max` times [`CFL_BACKOFF`]; a repeat within `REPEAT_WITHIN` goes back further. The cap only goes down; the converged state does not depend on it.
pub struct CflControl<S> {
    snaps: Vec<(S, usize, f64)>,
    restored_at: Option<usize>,
    cap: f64,
    enabled: bool,
    /// The answers so far.
    pub events: Vec<CflEvent>,
}

impl<S: Clone> CflControl<S> {
    /// A controller whose first snapshot is `first` (iteration 0, the CFL `cfl` in force) under the cap `cap`.
    pub fn new(first: S, cap: f64, cfl: f64) -> CflControl<S> {
        CflControl { snaps: vec![(first, 0, cfl)], restored_at: None, cap, enabled: true, events: Vec::new() }
    }

    /// The current `cfl_max`.
    pub fn cap(&self) -> f64 {
        self.cap
    }

    /// Whether the controller still answers failures: switched on, under [`MAX_ROLLBACKS`] answers and a next cap not below [`CFL_FLOOR`].
    pub fn active(&self) -> bool {
        self.enabled && self.events.len() < MAX_ROLLBACKS && self.cap * CFL_BACKOFF >= CFL_FLOOR
    }

    /// Whether the controller is switched on and has answered `limit` failures (`Numerics3::giveup_rollbacks`, `0`: never): the next one ends the run.
    pub fn spent(&self, limit: usize) -> bool {
        self.enabled && limit > 0 && self.events.len() >= limit
    }

    /// The controller answers failures (`true`, the default) or only watches (`false`).
    pub fn with_enabled(mut self, on: bool) -> CflControl<S> {
        self.enabled = on;
        self
    }

    /// The state after a good stretch ending at `iteration` with the CFL `cfl` in force. Kept: the last two, and those taken below the cap (the ramp's); the states no longer kept are
    /// given back (a runner reuses their memory).
    pub fn accept(&mut self, snapshot: S, iteration: usize, cfl: f64) -> Vec<S> {
        self.snaps.push((snapshot, iteration, cfl));
        let (n, cap) = (self.snaps.len(), self.cap);
        let (mut kept, mut dropped) = (Vec::with_capacity(n), Vec::new());
        for (i, s) in std::mem::take(&mut self.snaps).into_iter().enumerate() {
            if i + 3 > n || s.2 < cap {
                kept.push(s);
            } else {
                dropped.push(s.0);
            }
        }
        self.snaps = kept;
        dropped
    }

    /// A failure at `iteration` with the CFL `cfl_reached` in force: where to go back to, or `None` when the controller has given up.
    pub fn fail(&mut self, iteration: usize, cfl_reached: f64) -> Option<Restore<S>> {
        if !self.active() {
            return None;
        }
        let before = self.cap;
        let cap = before * CFL_BACKOFF;
        let from = match self.restored_at.filter(|&r| iteration <= r + REPEAT_WITHIN) {
            // a repeat: past the state restored last time, to the latest that came from a CFL the new cap allows (the oldest if none did)
            Some(r) => self.snaps.iter().rposition(|s| s.1 < r && s.2 <= cap).or_else(|| self.snaps.iter().position(|s| s.1 < r)).unwrap_or(0),
            None => self.snaps.len() - 1,
        };
        self.snaps.truncate(from + 1);
        let (snapshot, at, cfl_at) = self.snaps[from].clone();
        self.cap = cap;
        self.restored_at = Some(at);
        self.events.push(CflEvent { iteration, cfl_reached, cfl_before: before, cfl_after: cap, restored_to: at });
        Some(Restore { snapshot, iteration: at, cfl: cfl_at.min(cap), cap })
    }
}
