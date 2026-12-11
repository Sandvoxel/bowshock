//! The GPU backend of the 3D sweep: [`Gpu3`] and the pool of the last solver of a thread.

use super::prefetch::{fire_next_hint, take_ahead};
use super::runner::{extras_of, Post3, Runner3};
use super::start::{Carried, Seed, Start};
use crate::engine::result::StopReason;
use crate::engine::three_d::cache::GridKey;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::gpu::GpuRunner3;
use crate::engine::three_d::grid::Domain3;
use crate::engine::three_d::run::PointResult3;
use crate::error::Error;
use crate::solver::gpu::Precision;
use crate::solver::three_d::gas::{cons_to_prim3, GAMMA};
use crate::solver::three_d::grid::{Grid3, PART_FLUID};
use crate::solver::three_d::viscous::wall_tractions;

/// A GPU solver with the grid and precision it was built for.
pub(super) struct GpuState {
    pub(super) runner: GpuRunner3,
    pub(super) key: (GridKey, bool),
    pub(super) reused: bool,
}

thread_local! {
    /// The GPU solver of the last point of this thread, kept for the next cold run on the same grid (device arrays, geometry and traced kernels do not depend on the
    /// Mach number; a cold run resets the state to the free stream).
    static POOL: std::cell::RefCell<Option<GpuState>> = const { std::cell::RefCell::new(None) };
}

pub(super) struct Gpu3;

impl Runner3 for Gpu3 {
    type State = GpuState;

    fn cold(&self, case: &Case3) -> Result<(PointResult3, GpuState), Error> {
        // The wedge (a few thousand cells, solved to a tight stop rule at low Mach number too) runs in extended precision as the axisymmetric solver did; the half
        // domain and the sector (hundreds of thousands of cells, within 0.01 % of extended on the ANF table) in single precision.
        self.cold_in(case, matches!(case.grid.domain, Domain3::Wedge { .. }), None)
    }

    fn cold_from(&self, case: &Case3, start: &Start) -> Result<(PointResult3, GpuState), Error> {
        self.cold_in(case, matches!(case.grid.domain, Domain3::Wedge { .. }), Some(start))
    }

    fn warm(&self, r: &mut GpuState, case: &Case3, cfl: Option<f64>) -> Result<PointResult3, Error> {
        r.runner.start_cfl = cfl;
        r.runner.run_on(case, true)
    }

    fn seed(&self, wedge: &Case3) -> Result<Option<Seed>, Error> {
        // single precision like the finned run it seeds (the wedge's own product runs stay extended: `Gpu3::cold`); the solver is dropped on return
        let mut runner = GpuRunner3::new(wedge, Precision::F32)?;
        let r = runner.run_on(wedge, false)?;
        if r.stop_reason == StopReason::Cancelled {
            return Err(Error::Cancelled);
        }
        let (u, turb) = (runner.gpu.state_f64()?, runner.gpu.turb_state()?.map(|(t, _)| t));
        Ok(Seed::of(&r, runner.host.grid.clone(), u, turb))
    }

    fn grid<'a>(&self, r: &'a GpuState) -> &'a Grid3 {
        &r.runner.host.grid
    }

    fn post(&self, r: &GpuState, case: &Case3) -> Result<Post3, Error> {
        // the state and the readings the run ended with (`GpuRunner3::end`), not read from the device again
        let end = r.runner.end.as_ref();
        let u = if end.is_some() { r.runner.host.u.clone() } else { r.runner.gpu.state_f64()? };
        let (mut eddy, mut cf) = (Vec::new(), Vec::new());
        // a viscous run keeps its field's extras: the eddy ratio from the device's `mu_t` and the molecular viscosity of the device state, the skin friction from the
        // device's viscous face fluxes (which the wall forces were reduced from)
        let read;
        let fluxes = match end {
            Some(e) => e.flux.as_ref(),
            None => {
                read = r.runner.gpu.viscous_flux()?;
                read.as_ref()
            }
        };
        if let (Some(host), Some((_, mu_t)), Some(fluxes)) = (r.runner.host.rans(), r.runner.gpu.turb_state()?, fluxes) {
            let g = &r.runner.host.grid;
            let ratio: Vec<f64> = u
                .iter()
                .zip(&mu_t)
                .map(|(c, t)| {
                    let w = cons_to_prim3(c);
                    t / host.visc.mu(GAMMA * w[4] / w[0])
                })
                .collect();
            let solid: Vec<bool> = g.part.iter().map(|&p| p != PART_FLUID).collect();
            let tractions = wall_tractions(g, &solid, &host.dirs, &fluxes[0], &fluxes[1], &fluxes[2]);
            (eddy, cf) = extras_of(case, g, &ratio, &tractions);
        }
        Ok(Post3 { drag: r.runner.end_drag_parts(case)?, u, eddy, cf })
    }

    fn carry(&self, r: &GpuState, case: &Case3, cfl: f64) -> Result<Option<Carried>, Error> {
        let (u, turb) = (r.runner.gpu.state_f64()?, r.runner.gpu.turb_state()?.map(|(t, _)| t));
        Ok(Carried::of(case, &r.runner.host.grid, u, turb, cfl))
    }

    fn reused(&self, r: &GpuState) -> bool {
        r.reused
    }

    fn recycle(&self, state: GpuState) {
        // opt-in (`BOWSHOCK_RUNNER_REUSE`): it saves under 4 % of a table, and a pooled finned half domain diverged at points a fresh solver does not
        if std::env::var_os("BOWSHOCK_RUNNER_REUSE").is_some() {
            POOL.with(|p| *p.borrow_mut() = Some(state));
        }
    }
}

impl Gpu3 {
    /// A cold run in extended (`extended`) or single precision, on the pooled solver of this thread when it was built for the same grid and precision; from the free stream, or
    /// (`start`) from the field of an axisymmetric wedge or of a neighbouring Mach number.
    pub(super) fn cold_in(&self, case: &Case3, extended: bool, start: Option<&Start>) -> Result<(PointResult3, GpuState), Error> {
        let key = (GridKey::of(&case.grid), extended);
        let kept = POOL.with(|p| p.borrow_mut().take()).filter(|s| s.key == key);
        let mut state = match kept {
            Some(s) => GpuState { reused: true, ..s },
            None => {
                let precision = if extended { Precision::Extended } else { Precision::F32 };
                let ahead = if extended { None } else { take_ahead(&(case.build_key(), false)) };
                let runner = match ahead {
                    Some(runner) => runner,
                    None => GpuRunner3::new(case, precision)?,
                };
                GpuState { runner, key, reused: false }
            }
        };
        // the iterations of a finned point are the time the next run's host set-up is built in (a wedge's are too short to hide a build in)
        if !extended {
            fire_next_hint(&state.runner);
        }
        let p = match start {
            Some(start) => {
                let (u, turb) = crate::solver::timing::timed("start_field", || start.on(case, &state.runner.host.grid));
                crate::solver::timing::timed("start_upload", || state.runner.gpu.set_state_turb(&u, turb.as_deref()))?;
                if let Start::Neighbour { cfl, .. } = start {
                    state.runner.start_cfl = *cfl;
                }
                state.runner.run_on(case, true)?
            }
            None => state.runner.run_on(case, false)?,
        };
        Ok((p, state))
    }
}
