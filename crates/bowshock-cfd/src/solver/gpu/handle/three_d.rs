use super::super::{df32s, f32s, GpuError, Precision, Result};
use super::RUN_SYNC;
use crate::solver::three_d::gas::Cons3;
use crate::solver::three_d::grid::Grid3;
use crate::solver::three_d::solver::{Config3, Solver3};
use luma::Context;

/// One wall face of the device force integration: class, first fluid cell `a` and the cell `b` behind it, `k = d0 / (d1 - d0)` of `p_w = p_a + k (p_a - p_b)`, the weights
/// `cx`, `cz`, `cm` (`Fx = sum (p_w - p_inf) cx`, ...) and whether the face counts for the monitor's cut.
#[derive(Clone, Copy, Debug)]
pub struct WallFace3 {
    pub class: usize,
    pub a: usize,
    pub b: Option<usize>,
    pub k: f64,
    pub cx: f64,
    pub cz: f64,
    pub cm: f64,
    pub cut: bool,
}

/// One no-slip face of the viscous force reduction: class, family `dir` (0: i, 1: j, 2: k), flat index `q` in the family layout, `sigma` (+1 where the fluid cell is the lower side),
/// the area and the centroid abscissa.
#[derive(Clone, Copy, Debug)]
pub struct TractionFace3 {
    pub class: usize,
    pub dir: usize,
    pub q: usize,
    pub sigma: f64,
    pub area: f64,
    pub cx: f64,
}

/// Everything the viscous kernels produce on a padded host state (`LazySolver3::viscous_probe3`): cell gradients and viscosity, face fluxes `Fv.n`, diffusive spectral radii,
/// diffusion rates, the viscous residual and the viscous wall forces by class.
#[derive(Clone, Debug)]
pub struct VisProbe {
    pub grad: Vec<[f64; 12]>,
    pub mu: Vec<f64>,
    pub fv: [Vec<[f64; 5]>; 3],
    pub lambda: [Vec<f64>; 3],
    pub dr: Vec<[f64; 3]>,
    pub residual: Vec<[f64; 5]>,
    pub tractions: Vec<[f64; 3]>,
}

/// A copy of the loop state of a [`GpuSolver3`] at one iteration ([`GpuSolver3::snapshot`]), in host memory.
#[derive(Clone)]
pub struct Snapshot3(SnapInner);

#[derive(Clone)]
enum SnapInner {
    F32(f32s::Snapshot3),
    Ext(df32s::Snapshot3),
}

enum Inner3 {
    F32(f32s::LazySolver3),
    Ext(df32s::LazySolver3),
}

macro_rules! on3 {
    ($self:expr, $s:ident => $e:expr) => {
        match &$self.inner {
            Inner3::F32($s) => $e,
            Inner3::Ext($s) => $e,
        }
    };
}

macro_rules! on3_mut {
    ($self:expr, $s:ident => $e:expr) => {
        match &mut $self.inner {
            Inner3::F32($s) => $e,
            Inner3::Ext($s) => $e,
        }
    };
}

/// GPU solver of one 3D grid: [`f32s::LazySolver3`] or [`df32s::LazySolver3`] behind one type. Mirrors `bowshock_cfd::solver::three_d::solver::Solver3` (SSP-RK3 or the three-factor
/// line-implicit scheme, characteristic far field, axis, slip wall, symmetry planes, fins, low-Mach); the implicit left-hand side is f32.
pub struct GpuSolver3 {
    inner: Inner3,
    ctx: Context,
    prec: Precision,
    pub ni: usize,
    pub nj: usize,
    pub nk: usize,
}

impl GpuSolver3 {
    /// Uploads the geometry (rounded from the grid's f64 metrics), starts from the free stream.
    pub fn new(ctx: &Context, grid: &Grid3, cfg: &Config3, prec: Precision) -> Result<GpuSolver3> {
        let inner = match prec {
            Precision::F32 => Inner3::F32(f32s::LazySolver3::new(ctx, grid, cfg)?),
            Precision::Extended => Inner3::Ext(df32s::LazySolver3::new(ctx, grid, cfg)?),
        };
        Ok(GpuSolver3 { inner, ctx: ctx.clone(), prec, ni: grid.ni, nj: grid.nj, nk: grid.nk })
    }

    /// The solver of a host [`Solver3`]: its grid and config, conserved state and iteration count.
    pub fn from_host(ctx: &Context, host: &Solver3, prec: Precision) -> Result<GpuSolver3> {
        let inner = match prec {
            Precision::F32 => Inner3::F32(f32s::LazySolver3::from_host(ctx, host)?),
            Precision::Extended => Inner3::Ext(df32s::LazySolver3::from_host(ctx, host)?),
        };
        Ok(GpuSolver3 { inner, ctx: ctx.clone(), prec, ni: host.grid.ni, nj: host.grid.nj, nk: host.grid.nk })
    }

    pub fn precision(&self) -> Precision {
        self.prec
    }

    pub fn context(&self) -> &Context {
        &self.ctx
    }

    pub fn config(&self) -> &Config3 {
        on3!(self, s => s.config())
    }

    /// Replaces the configuration: free stream, CFL, limiter, `first_order_iters` and the low-Mach flag may change between runs (a Mach / incidence
    /// sweep) without touching the state or the geometry. Changing the scheme restarts the CFL ramp.
    pub fn set_config(&mut self, cfg: &Config3) -> Result<()> {
        on3_mut!(self, s => s.set_config(cfg)?);
        Ok(())
    }

    /// Iterations since the last [`GpuSolver3::set_state`] / [`GpuSolver3::reset`]; the first `Config3::first_order_iters` are first order.
    pub fn iter(&self) -> usize {
        on3!(self, s => s.iter)
    }

    pub fn set_iter(&mut self, iter: usize) {
        on3_mut!(self, s => s.iter = iter)
    }

    /// Restarts the CFL ramp (the explicit scheme has a constant CFL: nothing changes until E2).
    pub fn restart_ramp(&mut self) -> Result<()> {
        on3_mut!(self, s => s.restart_ramp()?);
        Ok(())
    }

    /// Puts the ramp of the implicit scheme at `cfl` (at most `cfl_max`) instead of restarting it ([`LazySolver3::set_cfl`]).
    pub fn set_cfl(&mut self, cfl: f64) -> Result<()> {
        on3_mut!(self, s => s.set_cfl(cfl)?);
        Ok(())
    }

    /// The four parts of wedge mode one by one: `(skip_k, no_dt_k, k_wall_flux, k_src)` (experiments); all on for `Symmetry::Wedge` grids, as on the CPU (`Solver3::is_wedge`).
    pub fn set_wedge_parts(&mut self, skip_k: bool, no_dt_k: bool, k_wall_flux: bool, k_src: bool) {
        on3_mut!(self, s => (s.skip_k, s.no_dt_k, s.k_wall_flux, s.k_src) = (skip_k, no_dt_k, k_wall_flux, k_src))
    }

    /// Whether all four parts of wedge mode are on.
    pub fn wedge_mode(&self) -> bool {
        on3!(self, s => s.skip_k && s.no_dt_k && s.k_wall_flux && s.k_src)
    }

    /// Overwrites the conserved state (e.g. with a CPU solution) and restarts the iteration counter and the CFL ramp.
    pub fn set_state(&mut self, u: &[Cons3]) -> Result<()> {
        on3_mut!(self, s => s.set_state(u)?);
        Ok(())
    }

    /// [`GpuSolver3::set_state`] with the `[k, omega]` of every cell (`Some`; SST runs only, `mu_t = rho k / omega` capped as the host init): a warm start from another field.
    pub fn set_state_turb(&mut self, u: &[Cons3], turb: Option<&[[f64; 2]]>) -> Result<()> {
        on3_mut!(self, s => s.set_state_turb(u, turb)?);
        Ok(())
    }

    /// A copy of the loop state, downloaded to host memory, to return to with [`GpuSolver3::restore`] (bit for bit): the CFL controller of the 3D runner.
    pub fn snapshot(&self) -> Result<Snapshot3> {
        self.snapshot_into(None)
    }

    /// [`GpuSolver3::snapshot`] into the host buffers of `spare`, a snapshot that is no longer needed (of the same solver; any other is ignored and its buffers dropped).
    pub fn snapshot_into(&self, spare: Option<Snapshot3>) -> Result<Snapshot3> {
        Ok(Snapshot3(match (&self.inner, spare.map(|s| s.0)) {
            (Inner3::F32(s), Some(SnapInner::F32(old))) => SnapInner::F32(s.snapshot_into(Some(old))?),
            (Inner3::F32(s), _) => SnapInner::F32(s.snapshot_into(None)?),
            (Inner3::Ext(s), Some(SnapInner::Ext(old))) => SnapInner::Ext(s.snapshot_into(Some(old))?),
            (Inner3::Ext(s), _) => SnapInner::Ext(s.snapshot_into(None)?),
        }))
    }

    /// Returns to a [`Snapshot3`] of this solver (state, CFL ramp value, iteration count); with `cfl_cap` the CFL of the restored state is at most that. Set the new
    /// configuration ([`GpuSolver3::set_config`]) first: a changed scheme restarts the ramp.
    pub fn restore(&mut self, snap: &Snapshot3, cfl_cap: Option<f64>) -> Result<()> {
        match (&mut self.inner, &snap.0) {
            (Inner3::F32(s), SnapInner::F32(n)) => s.restore(n, cfl_cap)?,
            (Inner3::Ext(s), SnapInner::Ext(n)) => s.restore(n, cfl_cap)?,
            _ => return Err(GpuError::Unsupported("a snapshot of the other precision")),
        }
        Ok(())
    }

    /// Resets to the free stream of the current configuration at iteration 0, the CFL ramp restarted.
    pub fn reset(&mut self) -> Result<()> {
        let fs = crate::solver::three_d::gas::prim_to_cons3(&self.config().freestream);
        self.set_state(&vec![fs; self.ni * self.nj * self.nk])
    }

    /// Conserved state, `ni * nj * nk`, same layout as `bowshock_cfd::solver::three_d::solver::Solver3::u` (`Grid3::cell`).
    pub fn state_f64(&self) -> Result<Vec<Cons3>> {
        Ok(on3!(self, s => s.state_f64()?))
    }

    /// Runs `n` iterations and returns the density residual of every one (L2 of `d rho / dt` over `sqrt(N)` of the fluid cells, as in the CPU
    /// solver). The residual is recorded on the GPU, the host waits once per `RUN_SYNC` iterations and at the end.
    pub fn run(&mut self, n: usize) -> Result<Vec<f64>> {
        Ok(on3_mut!(self, s => s.run(n, RUN_SYNC.min(n.max(1)))?))
    }

    /// [`GpuSolver3::run`] with the force monitor of every iteration (`[Fx, Fz, Mz]` of the classes of [`GpuSolver3::set_force_monitor`]; entry `i` is the state the
    /// step `i` started from).
    pub fn run_monitored(&mut self, n: usize) -> Result<(Vec<f64>, Vec<[f64; 3]>)> {
        Ok(on3_mut!(self, s => s.run_monitored(n, RUN_SYNC.min(n.max(1)))?))
    }

    /// The force monitor of the loop: see [`LazySolver3::set_force_monitor`] (`faces` / `tfaces` as given to `set_wall_faces` / `set_traction_faces`).
    pub fn set_force_monitor(&mut self, faces: &[WallFace3], tfaces: &[TractionFace3], keep: &[bool]) -> Result<()> {
        on3_mut!(self, s => s.set_force_monitor(faces, tfaces, keep)?);
        Ok(())
    }

    /// GPU time per kernel of one full SSP-RK3 step as the `eval` loop launches it, and where fusion cut the expressions (`Profile::launches`,
    /// `Profile::total`).
    pub fn profile_step(&mut self) -> Result<luma::Profile> {
        Ok(on3_mut!(self, s => s.profile_step()?))
    }

    /// Switches the 3D viscous kernels on (the host geometry of the face passes: `grid`, the symmetry sides of the domain box, the isothermal wall condition, `None`: adiabatic); see `LazySolver3::set_viscous3`.
    pub fn set_viscous(
        &mut self,
        grid: &Grid3,
        v: crate::solver::sst::Viscous,
        sym: &crate::solver::three_d::viscous::SymSides,
        iso: Option<crate::solver::sst::IsoWall>,
    ) -> Result<()> {
        on3_mut!(self, s => s.set_viscous3(grid, v, sym, iso)?);
        Ok(())
    }

    /// Launches and GPU time of one evaluation of the viscous residual of the current state (kernels alone); needs [`GpuSolver3::set_viscous`].
    pub fn profile_viscous(&mut self) -> Result<luma::Profile> {
        Ok(on3_mut!(self, s => s.profile_viscous3()?))
    }

    /// The stages of one implicit block step and their GPU profiles (best of `reps`), the state unchanged: see `three_d/stages.rs`.
    pub fn profile_stages(&mut self, reps: usize) -> Result<Vec<(String, luma::Profile)>> {
        Ok(on3_mut!(self, s => s.profile_stages3(reps)?))
    }

    /// The device bytes of the arrays the solver holds, `(group, bytes)` (geometry by family, the f32 left-hand-side geometry, the viscous and SST data, the force
    /// arrays, one set of the loop state): see `three_d/memory.rs`. The transients of the step are not in it: the process peak minus the sum of these.
    pub fn memory_report(&self) -> Vec<(&'static str, usize)> {
        on3!(self, s => s.memory_report())
    }

    /// Are the viscous terms on?
    pub fn has_viscous(&self) -> bool {
        on3!(self, s => s.has_viscous())
    }

    /// Sets the motor jet of the run (the solver was built from a host that has one: `Solver3::set_jet`); the jet cells of the current state take it. A warm run at another Mach
    /// number sets its jet this way.
    pub fn set_jet(&mut self, jet: crate::solver::three_d::solver::JetState3) -> Result<()> {
        on3_mut!(self, s => s.set_jet(jet)?);
        Ok(())
    }

    /// The viscous face fluxes of the current state on the host (`None` for the Euler equations): the input of `viscous::wall_tractions`.
    pub fn viscous_flux(&self) -> Result<Option<[Vec<[f64; 5]>; 3]>> {
        if !on3!(self, s => s.has_viscous()) {
            return Ok(None);
        }
        Ok(Some(on3!(self, s => s.viscous_flux_f64()?)))
    }

    /// The rates `[L_i, L_j, L_k]` (convective plus diffusive, f32 as the implicit step sees them) of every cell of the current state on the host: the pseudo-time step is
    /// `cfl V / (L_i + L_j + L_k)` (`DtMode::Sum`). A diagnostic of the time step (`finned_table --dt-diag`); the implicit scheme only.
    pub fn dt_rates(&self) -> Result<[Vec<f64>; 3]> {
        Ok(on3!(self, s => s.dt_rates_f64()?))
    }

    /// `[k, omega]` and `mu_t` of every cell on the host (`None` without SST).
    pub fn turb_state(&self) -> Result<Option<(Vec<[f64; 2]>, Vec<f64>)>> {
        Ok(on3!(self, s => s.turb_f64()?))
    }

    /// Uploads the no-slip faces of the viscous force reduction (see [`TractionFace3`]).
    pub fn set_traction_faces(&mut self, faces: &[TractionFace3], n_classes: usize) -> Result<()> {
        on3_mut!(self, s => s.set_traction_faces(faces, n_classes)?);
        Ok(())
    }

    /// The viscous wall force by class `[Fx, Fz, Mz]` of the current state, reduced on the device.
    pub fn viscous_wall_forces(&self) -> Result<Vec<[f64; 3]>> {
        Ok(on3!(self, s => s.viscous_wall_forces()?))
    }

    /// GPU time per kernel of `n` iterations of the `iterate_all` replay (the profile adds up all `n`).
    pub fn profile_replay(&mut self, n: usize) -> Result<luma::Profile> {
        Ok(on3_mut!(self, s => s.profile_replay(n)?))
    }

    /// Host seconds to trace the lazy expression of one step `n` times, nothing evaluated.
    pub fn trace_step_seconds(&self, n: usize) -> f64 {
        on3!(self, s => s.trace_step_seconds(n))
    }

    /// `n` iterations calling the step every iteration and evaluating the new state (no replay): the loop a host-driven solver would run.
    pub fn run_eval(&mut self, n: usize) -> Result<()> {
        on3_mut!(self, s => {
            s.run_eval(n)?;
        });
        Ok(())
    }

    /// `n` iterations as `iterate_all` replays (no residual history: what a benchmark times); call [`GpuSolver3::sync`] to wait for the GPU.
    pub fn run_replay(&mut self, n: usize) -> Result<()> {
        on3_mut!(self, s => s.run_replay(n)?);
        Ok(())
    }

    /// Waits for the GPU.
    pub fn sync(&self) -> Result<()> {
        on3!(self, s => s.sync()?);
        Ok(())
    }

    /// Uploads the wall faces of the on-device force integration (`n_classes` classes): see [`WallFace3`].
    pub fn set_wall_faces(&mut self, faces: &[WallFace3], n_classes: usize) -> Result<()> {
        on3_mut!(self, s => s.set_wall_faces(faces, n_classes)?);
        Ok(())
    }

    /// `[rho_min, p_min]` of the state over every cell, reduced on the device (see `LazySolver3::state_extrema`): the CFL controller's health check.
    pub fn state_extrema(&self) -> Result<[f64; 2]> {
        Ok(on3!(self, s => s.state_extrema()?))
    }

    /// Pressure forces `[Fx, Fz, Mz]` per class reduced on the device (`2 n_classes` triples: all faces, then the faces flagged `cut`); no state download.
    pub fn wall_forces(&self, p_inf: f64) -> Result<Vec<[f64; 3]>> {
        Ok(on3!(self, s => s.wall_forces(p_inf)?))
    }
}
