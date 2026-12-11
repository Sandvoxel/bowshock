use super::super::{df32s, f32s, GpuError, Precision, Result};
use super::RUN_SYNC;
use crate::solver::axisymmetric::grid::{Block, Grid};
use crate::solver::axisymmetric::solver::{Config, Nozzle, Scheme, Solver};
use crate::solver::sst::Viscous;
use luma::Context;

enum Inner {
    F32(f32s::LazySolver),
    Ext(df32s::LazySolver),
}

/// Runs `$e` on the solver `$s` of whichever precision `$self` holds.
macro_rules! on {
    ($self:expr, $s:ident => $e:expr) => {
        match &$self.inner {
            Inner::F32($s) => $e,
            Inner::Ext($s) => $e,
        }
    };
}

macro_rules! on_mut {
    ($self:expr, $s:ident => $e:expr) => {
        match &mut $self.inner {
            Inner::F32($s) => $e,
            Inner::Ext($s) => $e,
        }
    };
}

/// GPU solver of one grid: [`f32s::LazySolver`] or [`df32s::LazySolver`] behind one type. Mirrors `bowshock_cfd::solver::axisymmetric::solver::Solver` for the
/// supported options (explicit SSP-RK3 or line-implicit scheme, solid block, low-Mach correction, viscous terms with the SST model).
pub struct GpuSolver {
    inner: Inner,
    ctx: Context,
    prec: Precision,
    pub ni: usize,
    pub nj: usize,
}

impl GpuSolver {
    /// Uploads the geometry (rounded from the grid's f64 metrics), starts from the free stream.
    pub fn new(ctx: &Context, grid: &Grid, cfg: &Config, prec: Precision) -> Result<GpuSolver> {
        let inner = match prec {
            Precision::F32 => Inner::F32(f32s::LazySolver::new(ctx, grid, cfg)?),
            Precision::Extended => Inner::Ext(df32s::LazySolver::new(ctx, grid, cfg)?),
        };
        Ok(GpuSolver { inner, ctx: ctx.clone(), prec, ni: grid.ni, nj: grid.nj })
    }

    /// The solver of a host `bowshock_cfd::solver::axisymmetric::solver::Solver`: grid, config, low-Mach flag, block, scheme, state and iteration count and, for a viscous host,
    /// the viscous parameters with the SST state and the wall distance.
    pub fn from_host(ctx: &Context, host: &Solver, prec: Precision) -> Result<GpuSolver> {
        if !matches!(host.scheme(), Scheme::Explicit | Scheme::Implicit(_)) {
            return Err(GpuError::Unsupported("only Scheme::Explicit and Scheme::Implicit are implemented on the GPU"));
        }
        let inner = match prec {
            Precision::F32 => Inner::F32(f32s::LazySolver::from_host(ctx, host)?),
            Precision::Extended => Inner::Ext(df32s::LazySolver::from_host(ctx, host)?),
        };
        Ok(GpuSolver { inner, ctx: ctx.clone(), prec, ni: host.grid.ni, nj: host.grid.nj })
    }

    pub fn precision(&self) -> Precision {
        self.prec
    }

    pub fn context(&self) -> &Context {
        &self.ctx
    }

    pub fn config(&self) -> &Config {
        on!(self, s => s.config())
    }

    /// Replaces the configuration: free stream, CFL, limiter, `first_order_iters` and the boundary conditions may change between runs
    /// (a Mach sweep) without touching the state. The next [`GpuSolver::run`] uses it (the fixed ghost states are uploaded again).
    pub fn set_config(&mut self, cfg: &Config) -> Result<()> {
        if self.viscous().is_some() && cfg.bc != self.config().bc {
            return Err(GpuError::Unsupported("the boundary conditions of a viscous run (no-slip walls, wall distance) are fixed by set_viscous"));
        }
        on_mut!(self, s => s.set_config(cfg)?);
        Ok(())
    }

    /// Iterations since the last [`GpuSolver::set_state`] / [`GpuSolver::reset`]; the first `Config::first_order_iters` are first order.
    pub fn iter(&self) -> usize {
        on!(self, s => s.iter)
    }

    pub fn set_iter(&mut self, iter: usize) {
        on_mut!(self, s => s.iter = iter)
    }

    /// Switches the low-Mach correction of the reconstructed face states (`bowshock_cfd::solver::axisymmetric::flux::low_mach_states`).
    pub fn set_low_mach(&mut self, on: bool) {
        on_mut!(self, s => s.set_low_mach(on))
    }

    /// Declares the solid body block of a base / wake grid (`bowshock_cfd::solver::axisymmetric::solver::Solver::set_block`).
    pub fn set_block(&mut self, block: Option<Block>) -> Result<()> {
        if self.viscous().is_some() {
            return Err(GpuError::Unsupported("the solid block must be declared before the viscous terms"));
        }
        on_mut!(self, s => s.set_block(block)?);
        Ok(())
    }

    pub fn block(&self) -> Option<Block> {
        on!(self, s => s.block())
    }

    /// Declares the nozzle exit on the base face (`bowshock_cfd::solver::axisymmetric::solver::Solver::set_nozzle`): rows `0..j_end` of the face `i_end` are a fixed
    /// inflow state. Must follow [`GpuSolver::set_block`] and precede [`GpuSolver::set_viscous`].
    pub fn set_nozzle(&mut self, nozzle: Option<Nozzle>) -> Result<()> {
        if self.viscous().is_some() || (nozzle.is_some() && self.block().is_none()) {
            return Err(GpuError::Unsupported("set_nozzle must follow set_block and precede set_viscous"));
        }
        on_mut!(self, s => s.set_nozzle(nozzle)?);
        Ok(())
    }

    /// The nozzle exit on the base face.
    pub fn nozzle(&self) -> Option<Nozzle> {
        on!(self, s => s.nozzle())
    }

    /// Selects the convergence scheme: `Scheme::Explicit` or `Scheme::Implicit` (the CFL ramp restarts); multigrid and residual
    /// smoothing are not ported.
    pub fn set_scheme(&mut self, scheme: Scheme) -> Result<()> {
        if !matches!(scheme, Scheme::Explicit | Scheme::Implicit(_)) {
            return Err(GpuError::Unsupported("only Scheme::Explicit and Scheme::Implicit are implemented on the GPU"));
        }
        on_mut!(self, s => s.set_scheme(scheme)?);
        Ok(())
    }

    pub fn scheme(&self) -> Scheme {
        on!(self, s => s.scheme())
    }

    /// Restarts the CFL ramp of the implicit scheme (at the start of a run and after a change of the free stream).
    pub fn restart_ramp(&mut self) -> Result<()> {
        on_mut!(self, s => s.restart_ramp()?);
        Ok(())
    }

    /// Switches the viscous terms on (`Some`, with the SST model if `v.turbulence` says so) or off (`None`, the Euler equations). `grid` is the grid
    /// of the solver; declare the solid block first. The turbulence state restarts at the free stream, the mean flow is not touched.
    pub fn set_viscous(&mut self, v: Option<Viscous>, grid: &Grid) -> Result<()> {
        if (grid.ni, grid.nj) != (self.ni, self.nj) {
            return Err(GpuError::Unsupported("set_viscous: the grid is not the grid of the solver"));
        }
        on_mut!(self, s => s.set_viscous(v, grid)?);
        Ok(())
    }

    /// The viscous-flow parameters, `None` for the Euler equations.
    pub fn viscous(&self) -> Option<Viscous> {
        on!(self, s => s.viscous())
    }

    /// `([k, omega], mu_t)` of every cell of an SST run (`Solver::turb`, `Solver::mu_t`), as f64.
    pub fn turb_state(&self) -> Result<(Vec<[f64; 2]>, Vec<f64>)> {
        if !self.viscous().is_some_and(|v| v.turbulence == crate::solver::sst::Turbulence::Sst) {
            return Err(GpuError::Unsupported("turb_state needs the SST model"));
        }
        Ok(on!(self, s => s.turb_state_f64()?))
    }

    /// The density residual norm of `k` of the last turbulence update (`Solver::turb_residual`; 0 before the first).
    pub fn turb_residual(&self) -> Result<f64> {
        Ok(on!(self, s => s.turb_residual()?))
    }

    /// Overwrites the conserved state (e.g. with a CPU solution) and restarts the iteration counter and the CFL ramp.
    pub fn set_state(&mut self, u: &[[f64; 4]]) -> Result<()> {
        on_mut!(self, s => s.set_state(u)?);
        Ok(())
    }

    /// Resets to the free stream of the current configuration at iteration 0, the implicit CFL ramp restarted.
    pub fn reset(&mut self) -> Result<()> {
        let fs = crate::solver::axisymmetric::gas::prim_to_cons(&self.config().freestream);
        self.set_state(&vec![fs; self.ni * self.nj])
    }

    /// Conserved state, `ni * nj`, same layout as `bowshock_cfd::solver::axisymmetric::solver::Solver::u`.
    pub fn state_f64(&self) -> Result<Vec<[f64; 4]>> {
        Ok(on!(self, s => s.state_f64()?))
    }

    /// Runs `n` iterations and returns the density residual of every one (L2 of `d rho / dt` over `sqrt(N)` of the fluid cells, as in
    /// the CPU solver). The residual is recorded on the GPU, the host waits once per `RUN_SYNC` iterations and at the end.
    pub fn run(&mut self, n: usize) -> Result<Vec<f64>> {
        Ok(on_mut!(self, s => s.run(n, RUN_SYNC.min(n.max(1)))?))
    }

    /// Conserved state of the two first cells behind the base face, `[(i_end, j), (i_end + 1, j)]`, for every row `j_sting..j_end` (the
    /// extrapolation stencil of `bowshock_cfd::engine::axisymmetric::run::base_state`). Reads back only these rows.
    pub fn base_cells(&self) -> Result<Vec<[[f64; 4]; 2]>> {
        if self.block().is_none() {
            return Err(GpuError::Unsupported("base_cells needs a solid block"));
        }
        Ok(on!(self, s => s.base_cells()?))
    }
}
