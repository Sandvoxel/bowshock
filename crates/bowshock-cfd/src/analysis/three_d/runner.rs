//! The backends of the 3D sweep: the [`Runner3`] trait, its CPU implementation and the read-back of a finished state.

use super::start::{Carried, Seed, Start};
use crate::engine::result::StopReason;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::run::{drag_parts_on, run3_on, wall_faces, DragParts, PointResult3};
use crate::error::Error;
use crate::solver::three_d::gas::Cons3;
use crate::solver::three_d::grid::Grid3;
use crate::solver::three_d::solver::Solver3;

/// What a backend hands back about a finished run: the class forces, the state and its grid.
pub(super) struct Post3 {
    pub(super) drag: DragParts,
    pub(super) u: Vec<Cons3>,
    /// Eddy over molecular viscosity per cell, and the skin-friction coefficient vector of every wall face of `wall_faces` (empty unless RANS on the CPU).
    pub(super) eddy: Vec<f32>,
    pub(super) cf: Vec<[f32; 3]>,
}

/// The eddy-viscosity ratio of every cell and the skin-friction coefficient (over the free stream's `rho |V|^2 / 2`) of every wall face of a RANS state; empty for
/// Euler. The faces are in the order of [`wall_faces`], which is the order of `Field3::walls`.
pub(super) fn viscous_extras(case: &Case3, s: &Solver3) -> (Vec<f32>, Vec<[f32; 3]>) {
    let Some(r) = s.rans() else { return (Vec::new(), Vec::new()) };
    let ratio: Vec<f64> = r.mu_t.iter().zip(&r.mu).map(|(t, m)| t / m).collect();
    extras_of(case, &s.grid, &ratio, &s.wall_tractions())
}

/// [`viscous_extras`] from the eddy ratio per cell and the tractions of the no-slip faces.
pub(super) fn extras_of(case: &Case3, g: &Grid3, ratio: &[f64], tractions: &[crate::solver::three_d::viscous::WallTraction]) -> (Vec<f32>, Vec<[f32; 3]>) {
    let eddy = ratio.iter().map(|&r| r as f32).collect();
    let dir_of = |c: [(usize, usize, usize); 4]| {
        if c.iter().all(|n| n.0 == c[0].0) {
            0
        } else if c.iter().all(|n| n.1 == c[0].1) {
            1
        } else {
            2
        }
    };
    let faces = wall_faces(g);
    let index: std::collections::HashMap<(usize, usize, usize, usize), usize> =
        faces.iter().enumerate().map(|(n, w)| ((dir_of(w.corners), w.corners[0].0, w.corners[0].1, w.corners[0].2), n)).collect();
    let q = 0.5 * case.mach * case.mach;
    let mut cf = vec![[0.0f32; 3]; faces.len()];
    for t in tractions {
        if let Some(&n) = index.get(&(t.dir, t.idx[0], t.idx[1], t.idx[2])) {
            cf[n] = t.tau.map(|v| (v / q) as f32);
        }
    }
    (eddy, cf)
}

/// One backend of the sweep: a cold run that builds the solver state, a warm run on it, and what is read from a state afterwards.
pub(super) trait Runner3 {
    type State;
    fn cold(&self, case: &Case3) -> Result<(PointResult3, Self::State), Error>;
    /// A cold run that starts from `start` instead of the free stream (the axisymmetric seed, or the field of a neighbouring Mach number): the field carried to the grid of
    /// `case` and a warm run on it (the first-order start-up skipped, the CFL ramp restarted).
    fn cold_from(&self, case: &Case3, start: &Start) -> Result<(PointResult3, Self::State), Error>;
    /// A warm run on `state`; `cfl` is the CFL it goes on at (`None`: the ramp restarts; the CPU runner always restarts it).
    fn warm(&self, state: &mut Self::State, case: &Case3, cfl: Option<f64>) -> Result<PointResult3, Error>;
    /// Solves the wedge `case` to its stop rule and returns its field; `None` when it failed.
    fn seed(&self, wedge: &Case3) -> Result<Option<Seed>, Error>;
    fn grid<'a>(&self, state: &'a Self::State) -> &'a Grid3;
    /// The class forces and the state of `state` (the one download of a point).
    fn post(&self, state: &Self::State, case: &Case3) -> Result<Post3, Error>;
    /// The finished state of `state` as the field a neighbouring point starts from (`None` when it is not sound).
    fn carry(&self, state: &Self::State, case: &Case3, cfl: f64) -> Result<Option<Carried>, Error>;
    /// Whether `state` was built for an earlier point and kept (see [`Runner3::recycle`]).
    fn reused(&self, _state: &Self::State) -> bool {
        false
    }
    /// A state that is no longer needed: dropped, or kept for the next cold run on the same grid.
    fn recycle(&self, state: Self::State) {
        drop(state);
    }
}

pub(super) struct Cpu3;

impl Runner3 for Cpu3 {
    type State = Solver3;

    fn cold(&self, case: &Case3) -> Result<(PointResult3, Solver3), Error> {
        let mut s = case.build_solver_cached()?;
        let r = run3_on(case, &mut s, false);
        Ok((r, s))
    }

    fn cold_from(&self, case: &Case3, start: &Start) -> Result<(PointResult3, Solver3), Error> {
        let mut s = case.build_solver_cached()?;
        let (u, turb) = start.on(case, &s.grid);
        s.set_state_turb(&u, turb.as_deref());
        let r = run3_on(case, &mut s, true);
        Ok((r, s))
    }

    fn warm(&self, s: &mut Solver3, case: &Case3, _cfl: Option<f64>) -> Result<PointResult3, Error> {
        Ok(run3_on(case, s, true))
    }

    fn seed(&self, wedge: &Case3) -> Result<Option<Seed>, Error> {
        let mut s = wedge.build_solver_cached()?;
        let r = run3_on(wedge, &mut s, false);
        if r.stop_reason == StopReason::Cancelled {
            return Err(Error::Cancelled);
        }
        let turb = s.rans().map(|r| r.turb.clone()).filter(|t| !t.is_empty());
        Ok(Seed::of(&r, s.grid.clone(), s.u.clone(), turb))
    }

    fn grid<'a>(&self, s: &'a Solver3) -> &'a Grid3 {
        &s.grid
    }

    fn post(&self, s: &Solver3, case: &Case3) -> Result<Post3, Error> {
        let (eddy, cf) = viscous_extras(case, s);
        Ok(Post3 { drag: drag_parts_on(case, s), u: s.u.clone(), eddy, cf })
    }

    fn carry(&self, s: &Solver3, case: &Case3, cfl: f64) -> Result<Option<Carried>, Error> {
        let turb = s.rans().map(|r| r.turb.clone()).filter(|t| !t.is_empty());
        Ok(Carried::of(case, &s.grid, s.u.clone(), turb, cfl))
    }
}
