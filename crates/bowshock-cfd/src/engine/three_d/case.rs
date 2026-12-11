//! A single (Mach number, incidence) 3D Euler case: sting-mounted body with optional thick fins, grid parameters and numerics, and the
//! CPU solver built from them. Lengths are in nose diameters (`d = 1`).

use crate::engine::axisymmetric::body_grid::{BaseBody, Body, Nose};
use crate::engine::axisymmetric::case::Case;
use crate::engine::meshing::{base_grid, draft_coarsen, motor_rows, refine_boattail, resolve_walls, sting_grid, wall_spacing, Jet};
use crate::engine::three_d::field::Snapshots3;
use crate::engine::three_d::grid::{body_grid3, Domain3, FinStack, Fins3, Grid3Params, WEDGE_ANGLE};
use crate::error::Error;
use crate::progress::ProgressSink;
use crate::solver::axisymmetric::solver::{Bc, Scheme};
use crate::solver::implicit_params::{DtMode, ImplicitParams, LineSolve3};
use crate::solver::limiter::Limiter;
use crate::solver::sst::{Compressibility, Turbulence, Viscous, WallThermal};
use crate::solver::three_d::gas::freestream3;
use crate::solver::three_d::grid::{Grid3, PartRoughness};
use crate::solver::three_d::solver::{Config3, RansOpts3, Scheme3, Solver3};
use crate::solver::three_d::transition::Transition;
use crate::spec::FinProfile;

/// `cfl_max` of a wall-resolved 3D half domain or sector under the fixed rule (the wedge keeps the 50 below Mach 1 and 20 above of [`Numerics3::viscous`]): the three-factor implicit step goes non-finite
/// on every 3D grid tried above a CFL of 30 to 40, and the 50 / 20 defaults went non-finite after the ramp passed 40 and, at 20, on supersonic Draft and Coarse sectors; the Lift-tier gates ran at 10.
pub const VISCOUS_3D_CFL_MAX: f64 = 10.0;

/// `cfl_max` of a viscous 3D domain (half domain, sector) with the DDADI line solve ([`Case3::with_tier`]): the rollback controller starts here.
const DDADI_CFL_MAX: f64 = 100.0;

/// `ImplicitParams::lhs_dis_boost` of the DDADI line solve on the viscous 3D domains: 0.7 is the smallest boost that holds CFL 100-300 without a period-2 cycle at Mach 2.
const DDADI_DIS_BOOST: f64 = 0.7;

/// Numerical settings and stop-rule tolerances of a 3D run.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numerics3 {
    pub limiter: Limiter,
    pub low_mach: bool,
    pub implicit: ImplicitParams,
    /// First-order start-up iterations.
    pub first_order_iters: usize,
    pub max_iter: usize,
    /// Stationary rule: relative CN range over the last `window` iterations.
    pub rel_tol: f64,
    /// Window \[iterations\] of the stationary rule (a multiple of `SAMPLE_EVERY`).
    pub window: usize,
    /// Iterations (from the start of a cold run) before the stationary rule may fire (the rule also needs one full window).
    pub stationary_min_iters: usize,
    /// The same floor for a warm-started run, counted from the warm start.
    pub warm_min_iters: usize,
    /// Mean-stationary rule (`StopRule3`): length of one averaging window \[iterations\] (`0`: off). The run stops with `StopReason::MeanStationary` when the means of CA (at incidence of CN and the moment about the nose)
    /// over two consecutive windows agree within `mean_tol` (relative, plus 1e-4) and both lie after `mean_from`; the result is the second window's mean. For the oscillating subsonic base wake.
    pub mean_window: usize,
    pub mean_from: usize,
    pub mean_tol: f64,
    /// The mean rule at incidence (a half domain at an angle of attack) uses these instead of `mean_window`, `mean_from` and `mean_tol`, and judges CN and the moment about the nose only (CA is not a product there);
    /// `incidence_window` 0: off.
    pub incidence_window: usize,
    pub incidence_from: usize,
    pub incidence_tol: f64,
    /// Explicit 3D line solve overriding the backend default (`None`: [`Numerics3::implicit_for`]).
    pub line_solve: Option<LineSolve3>,
    /// Static-pressure outflow `p = p_inf` at the last `i` plane instead of the characteristic ghost (the plates of the viscous gates; bodies use the characteristic outflow). Read by the viscous solver only.
    pub pressure_outflow: bool,
    /// The CFL the windows and floors above are calibrated for (10: the Euler numerics; 20: the viscous ones). Settling is pseudo-time, so `StopRule3` multiplies every window and floor by `max(1, cfl_ref / CFL in force)`:
    /// unchanged at and above `cfl_ref`, twice as long at 10 for a viscous run. `0`: off.
    pub cfl_ref: f64,
    /// The runners answer a failed stretch (a residual that is not finite or above 1e5, a non-finite force monitor) by going back to the last snapshot with `cfl_max` x 0.7, down to the controller's floor (`CflControl`).
    /// Off: no rollback, and [`Case3::without_cfl_control`] takes the fixed [`VISCOUS_3D_CFL_MAX`].
    pub cfl_control: bool,
    /// Extrapolated-drift rule (`StopRule3`, `StopReason::Settled`): the judged coefficients (CA; at incidence CN and the moment about the nose) are averaged over blocks of `drift_block` summed CFL; three consecutive block
    /// means give the ratio `rho` of a geometric tail and the remaining change `e = (m3 - m2) rho / (1 - rho)`; the run stops when `0 < rho < 0.95`, `rho` is within 0.15 of the previous block's and `|e| <= drift_tol |m3| + 1e-4`. `0`: off.
    pub drift_block: f64,
    pub drift_tol: f64,
    /// The period-aware variant of the drift rule (opt-in): blocks end after a whole number of periods of the judged coefficient's oscillation (measured on `MEAN_EVERY`-spaced samples) and consecutive blocks must agree in their
    /// extrapolated limits `m3 + e` within half the tolerance; a run that stops on a cycle beyond the tolerance reports the means of the last block.
    pub drift_period_aware: bool,
    /// Fail-fast: a run whose CFL controller has answered this many failures and fails again ends with `StopReason::GaveUp` (`0`: off). [`Numerics3::viscous`] sets `GIVEUP_ROLLBACKS` (`BOWSHOCK_NO_FAILFAST` takes it back), the Euler numerics 0.
    pub giveup_rollbacks: usize,
}

impl Numerics3 {
    /// Van Albada with the low-Mach correction below Mach 0.85, minmod above; the implicit defaults with `cfl_max` 10 for every Mach number (the three-factor scheme diverges on coarse grids past about 15); stationary window and
    /// floor of 250 iterations. The line solve is chosen in [`Numerics3::implicit_for`]: block lines on the CPU, the diagonalised form on the GPU.
    pub fn auto(mach: f64, level: u32) -> Numerics3 {
        let subsonic = mach < 0.85;
        Numerics3 {
            limiter: if subsonic { Limiter::VanAlbada } else { Limiter::Minmod },
            low_mach: subsonic,
            implicit: ImplicitParams { cfl_max: 10.0, ..ImplicitParams::DEFAULT },
            first_order_iters: 100,
            max_iter: 8000 << level,
            rel_tol: 0.002,
            window: 250,
            stationary_min_iters: 250,
            warm_min_iters: 250,
            mean_window: 1500,
            mean_from: 1000,
            mean_tol: 1e-2,
            incidence_window: 1000,
            incidence_from: 1000,
            incidence_tol: 2e-3,
            line_solve: None,
            pressure_outflow: false,
            cfl_ref: 10.0,
            cfl_control: true,
            drift_block: 0.0,
            drift_tol: 5e-3,
            drift_period_aware: false,
            giveup_rollbacks: 0,
        }
    }

    /// The settings of an Euler wedge, the 2D engine's `Numerics::auto` for the base-wake grid: [`Numerics3::auto`] below Mach 0.85 with the implicit defaults' CFL limit and `10 000 << level` iterations, above it 60 000 iterations
    /// with 300 first-order iterations below Mach 1.2 (at Mach 2 they take the boattailed Arcas wake to a second steady state); block lines. What [`Case3::wedge`] runs with.
    pub fn euler_wedge(mach: f64, level: u32) -> Numerics3 {
        let mut n = Numerics3::auto(mach, level);
        if mach < 0.85 {
            n.implicit = ImplicitParams::DEFAULT;
            n.max_iter = 10_000 << level;
        } else {
            n.first_order_iters = if mach < 1.2 { 300 } else { n.first_order_iters };
            n.max_iter = 60_000;
        }
        n.line_solve = Some(LineSolve3::Block);
        n
    }

    /// The settings of a wall-resolved RANS run as the 2D engine's `Numerics::viscous` has them: `cfl_max` 50 (20 from Mach 1), `DtMode::Sum`, three factored solves per iteration (one is not stable on a finned grid), low-Mach
    /// correction and preconditioning below Mach 1, 200 first-order iterations, block lines, characteristic outflow; the stationary rule waits 1000 iterations over a window of 1000 (friction settles slowly).
    pub fn viscous(mach: f64, level: u32) -> Numerics3 {
        let subsonic = mach < 0.85;
        Numerics3 {
            limiter: if subsonic { Limiter::VanAlbada } else { Limiter::Minmod },
            low_mach: subsonic,
            implicit: ImplicitParams {
                dt_mode: DtMode::Sum,
                cfl_max: if mach < 1.0 { 50.0 } else { 20.0 },
                sub_iters: 3,
                low_mach_precond: mach < 1.0,
                ..ImplicitParams::DEFAULT
            },
            first_order_iters: 200,
            max_iter: 80_000 << level,
            rel_tol: 5e-4,
            window: 1000,
            stationary_min_iters: 1000,
            warm_min_iters: 1000,
            mean_window: 2000,
            mean_from: 2000,
            mean_tol: 5e-3,
            incidence_window: 1000,
            incidence_from: 1000,
            incidence_tol: 2e-3,
            line_solve: Some(LineSolve3::Block),
            cfl_ref: 20.0,
            cfl_control: true,
            pressure_outflow: false,
            drift_block: 10_000.0,
            drift_tol: 5e-3,
            drift_period_aware: std::env::var_os("BOWSHOCK_DRIFT_PERIODS").is_some(),
            giveup_rollbacks: if std::env::var_os("BOWSHOCK_NO_FAILFAST").is_some() { 0 } else { crate::engine::three_d::run::GIVEUP_ROLLBACKS },
        }
    }

    /// The numerics of a 2D engine case on the wedge: its limiter, low-Mach flags, first-order iterations, implicit parameters (block lines) and outflow, with one factored solve per iteration for a viscous case below Mach 1
    /// (the same iterations and `C_D` as three, cheaper; not from Mach 1, where it is non-finite on some bodies). A `drag_rel_tol` stops the run as the 2D engine does: relative range below it over [`DRAG_REL_WINDOW`] iterations.
    pub fn from_2d(case: &Case, level: u32) -> Numerics3 {
        let mut n = if case.viscous.is_some() { Numerics3::viscous(case.mach, level) } else { Numerics3::auto(case.mach, level) };
        n.limiter = case.numerics.limiter;
        n.low_mach = case.numerics.low_mach;
        // not the 300 of the 2D transonic regime for an Euler case from Mach 1.2: [`Numerics3::euler_wedge`] explains why
        if case.viscous.is_some() || case.mach < 1.2 {
            n.first_order_iters = case.numerics.first_order_iters;
        }
        n.max_iter = case.numerics.max_iter;
        if let Scheme::Implicit(p) = case.numerics.scheme {
            let sub_iters = if case.viscous.is_some() && case.mach < 1.0 { 1 } else { p.sub_iters };
            n.implicit = ImplicitParams { line_solve: LineSolve3::Block, sub_iters, ..p };
        }
        if let (Some(tol), true) = (case.numerics.drag_rel_tol, case.viscous.is_some()) {
            (n.rel_tol, n.window, n.stationary_min_iters, n.warm_min_iters) = (tol, DRAG_REL_WINDOW, DRAG_REL_WINDOW, DRAG_REL_WINDOW);
        }
        n.line_solve = Some(LineSolve3::Block);
        n.pressure_outflow = case.numerics.outflow == Bc::PressureOutflow;
        n
    }

    /// The implicit parameters for a backend with the line solve resolved: `line_solve` if set, else the backend default: the diagonalised form with one defect-correction pass ([`LineSolve3::DiagonalCorrected`]) on the GPU
    /// (1.56x faster to the stop rule, the same CN), block lines on the CPU (the diagonal form diverges on the tiny ANF grid at `cfl_max` 10). A wedge is always `Block` ([`Case3::on_wedge`]).
    pub fn implicit_for(&self, gpu: bool) -> ImplicitParams {
        let default = if gpu { LineSolve3::DiagonalCorrected } else { LineSolve3::Block };
        ImplicitParams { line_solve: self.line_solve.unwrap_or(default), ..self.implicit }
    }
}

/// Free-stream and surface data a wall-resolved 3D grid is sized from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallFlow {
    /// `rho c d / mu` of the free stream (`d` the nose diameter).
    pub re_c: f64,
    /// Largest Mach number of the table the grid serves (the wall spacing is for the highest Reynolds number).
    pub mach_max: f64,
    /// Equivalent sand-grain roughness heights of the body and of the fins \[d\].
    pub ks_body: f64,
    pub ks_fin: f64,
    /// Sutherland's constant over the free-stream temperature, `110.4 K / T_inf` ([`SUTHERLAND_SEA_LEVEL`] for the ISA at sea level): the viscosity law of the RANS run.
    pub sutherland: f64,
}

/// `110.4 K / 288.15 K`: the Sutherland ratio of the ISA at sea level.
pub const SUTHERLAND_SEA_LEVEL: f64 = 110.4 / 288.15;

/// Cells over the fin root chord of the Draft tier at level 0 (Coarse and Fine: `COARSE_CHORD_CELLS`): 20 left the fin pressure 8-10 % low, 32 closes it for 11 % more cells.
pub const DRAFT_CHORD_CELLS: usize = 32;

/// Cells over the fin root chord of the Coarse and Fine tiers at level 0 (Lift keeps the grid default, 32): 32 under-resolves the fin leading edge (2-7 % of CD0), 64 lands within 0.8 %.
const COARSE_CHORD_CELLS: usize = 64;

/// Window \[iterations\] of the relative drag rule on a wedge ([`Case3::with_drag_tolerance`]; the number of the 2D engine's rule).
pub const DRAG_REL_WINDOW: usize = 500;

/// Target `y+` of the first cell of the Draft tier on the body and on the fin sides.
const DRAFT_Y_PLUS: f64 = 40.0;

/// Below this Mach number the Draft tier takes its safe variant ([`Case3::draft_subsonic`]): the facade applies it to every Draft case (and its seed wedge) under it.
pub const DRAFT_SAFE_BELOW_MACH: f64 = 0.8;

/// What a 3D grid is resolved for: the wall spacing of the body and of the fin sides, and the azimuthal policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tier {
    /// Inviscid: no wall spacing, uniform azimuthal cells.
    Euler,
    /// `Resolution::Coarse` of a wall-resolved case: body `y+` ~ 1, fin sides `y+` ~ 15 (automatic wall treatment), the fin stack of [`FinStack`].
    Coarse(WallFlow),
    /// Body and fin sides `y+` ~ 1.
    Fine(WallFlow),
    /// A cheaper RANS solve: wall functions on the body and fins (first cell at the `y+` of the second field, `DRAFT_Y_PLUS` by default), a coarser axial grid and a smaller domain (`meshing::DRAFT_AXIAL`,
    /// `meshing::DRAFT_DOMAIN`); with fins the fin stack at that `y+`.
    Draft(WallFlow, f64),
    /// The lift tier of a half domain: body and fins `y+` ~ 60 (wall functions); without fins uniform azimuthal cells, `32 << level` over the half domain, with fins the
    /// fin stack of [`FinStack`] at `y+` 60 (a uniform azimuth puts the first cell of a fin side at thousands of wall units).
    Lift(WallFlow),
}

impl Tier {
    /// The Draft tier of `flow` at the default `y+` of 40.
    pub fn draft(flow: WallFlow) -> Tier {
        Tier::Draft(flow, DRAFT_Y_PLUS)
    }

    /// The flow the walls are sized for (`None` for [`Tier::Euler`]).
    pub fn flow(&self) -> Option<&WallFlow> {
        match self {
            Tier::Euler => None,
            Tier::Coarse(f) | Tier::Fine(f) | Tier::Lift(f) | Tier::Draft(f, _) => Some(f),
        }
    }

    /// Target `y+` of the first cell on the body and on the fin sides (`None` for [`Tier::Euler`]).
    pub fn y_plus(&self) -> Option<(f64, f64)> {
        match self {
            Tier::Euler => None,
            Tier::Coarse(_) => Some((1.0, 15.0)),
            Tier::Fine(_) => Some((1.0, 1.0)),
            Tier::Lift(_) => Some((60.0, 60.0)),
            Tier::Draft(_, y) => Some((*y, *y)),
        }
    }
}

/// One Mach number and incidence on one body.
#[derive(Clone, Debug)]
pub struct Case3 {
    pub mach: f64,
    /// Incidence \[rad\]; the air moves towards `+z`.
    pub alpha: f64,
    pub body: BaseBody,
    pub grid: Grid3Params,
    pub numerics: Numerics3,
    pub tier: Tier,
    /// Where the run reports its progress and can be stopped; `None`: silent.
    pub progress: Option<ProgressSink>,
    /// Where the run hands snapshots of its flow field; `None`: none.
    pub snapshots: Option<Snapshots3>,
    /// The motor jet at the nozzle exit of the base ([`Case3::with_motor`]); `None`: power off.
    pub jet: Option<Jet>,
    /// The viscous (RANS, SST) equations: set by [`Case3::with_tier`] for the wall-resolved tiers and by [`Case3::wedge_of`] for a viscous 2D case, `None`: Euler ([`Case3::euler_equations`] keeps the grid, drops the viscous terms).
    pub viscous: Option<Viscous>,
    /// Thermal condition of the no-slip walls ([`WallThermal`]): adiabatic by default; not part of the grid, whose wall spacing is sized for the adiabatic wall (a cold wall raises the `y+` of the first cells).
    pub wall_thermal: WallThermal,
    /// Prescribed transition of the viscous equations ([`Case3::with_transition`]): laminar walls upstream of the given stations, turbulent downstream; `None` (default): fully
    /// turbulent from the nose tip.
    pub transition: Option<Transition>,
    /// Dilatation-dissipation compressibility correction of the SST model ([`Case3::with_compressibility`]); `Off` (default): the plain model.
    pub compressibility: Compressibility,
}

/// What the solver needs of the motor jet at the nozzle exit faces (`Wall::Jet`): the primitive state `[rho, u, v, w, p]` (axial, supersonic) and `[k, omega]`
/// (defined with the solver: `bowshock_cfd::solver::three_d::solver::JetState3`, `Solver3::set_jet`).
pub use crate::solver::three_d::solver::JetState3;

impl Case3 {
    /// Sting grid of the 2D case ([`Case::new`] with `Wake::Sting`), the half domain with `24 << level` azimuthal cells and [`Numerics3::auto`].
    pub fn new(mach: f64, alpha: f64, body: BaseBody, fins: Option<Fins3>, level: u32) -> Case3 {
        let finned = fins.is_some();
        let grid = Grid3Params::half(sting_grid(&body, level), fins, Grid3Params::default_nk(level), level);
        let mut numerics = Numerics3::auto(mach, level);
        if finned {
            // the diagonal line solve (the GPU default) blows up on a finned half domain at incidence (Mach 3, 6 degrees): the block lines are stable on both backends
            numerics.line_solve = Some(LineSolve3::Block);
        }
        Case3 {
            mach,
            alpha,
            body,
            grid,
            numerics,
            tier: Tier::Euler,
            progress: None,
            snapshots: None,
            jet: None,
            viscous: None,
            wall_thermal: WallThermal::Adiabatic,
            transition: None,
            compressibility: Compressibility::Off,
        }
    }

    /// This case with a motor jet from the centre of the base ([`Case::with_motor`]): the gap behind the base is split into the nozzle exit (`n_jet` rows at the axis, marked `Part::Jet`, their `+i` faces `Wall::Jet`) and the annulus,
    /// from the grid's wall spacing `dr_wall`, so **call it after [`Case3::with_tier`]**. Needs the base-wake grid and a base without a sting.
    pub fn with_motor(mut self, jet: Jet) -> Result<Case3, Error> {
        let base = self.grid.base.as_mut().ok_or_else(|| Error::Grid("a motor needs the base-wake grid".to_string()))?;
        if base.n_sting != 0 {
            return Err(Error::Grid("a motor needs a base without a sting".to_string()));
        }
        if !(jet.r_exit > 0.0 && jet.r_exit < self.body.base_radius()) {
            return Err(Error::Grid("the nozzle exit must lie inside the base".to_string()));
        }
        let [rho, u, _, p] = jet.state;
        if !(rho > 0.0 && p > 0.0 && u >= (1.4 * p / rho).sqrt()) {
            return Err(Error::Grid("the nozzle exit state must be supersonic and axial (rho, p > 0, u >= c)".to_string()));
        }
        motor_rows(base, &self.body, &jet);
        self.jet = Some(jet);
        Ok(self)
    }

    /// A viscous case that stops on a relative drag tolerance `tol` over [`DRAG_REL_WINDOW`] iterations (the facade's `Analysis::drag_tolerance`); an Euler case is unchanged.
    pub fn with_drag_tolerance(mut self, tol: f64) -> Case3 {
        if self.viscous.is_some() {
            (self.numerics.rel_tol, self.numerics.window, self.numerics.stationary_min_iters, self.numerics.warm_min_iters) =
                (tol, DRAG_REL_WINDOW, DRAG_REL_WINDOW, DRAG_REL_WINDOW);
        }
        self
    }

    /// The jet state the solver gives the `Wall::Jet` faces (`None`: power off).
    pub fn jet_state3(&self) -> Option<JetState3> {
        self.jet.map(|j| JetState3 { state: [j.state[0], j.state[1], 0.0, 0.0, j.state[3]], turb: j.turb })
    }

    /// An axisymmetric body at zero incidence as a single-cell wedge of [`WEDGE_ANGLE`] on the base-wake grid of the 2D case
    /// ([`bowshock_cfd::engine::axisymmetric::case::Case::new`] with `Wake::Base`), [`Numerics3::auto`] with the block line solve ([`Case3::on_wedge`]).
    pub fn wedge(mach: f64, body: BaseBody, level: u32) -> Case3 {
        let mut c = Case3::new(mach, 0.0, body, None, level);
        c.grid.base = Some(base_grid(&c.body, level));
        c.numerics = Numerics3::euler_wedge(mach, level);
        c.on_wedge()
    }

    /// A 2D engine case ([`Case::new`] with `Wake::Base`) as a wedge of [`WEDGE_ANGLE`]: its body, base-wake and sting grids, its numerics ([`Numerics3::from_2d`]) and, for a viscous case, its RANS parameters and motor jet.
    /// `level` is the grid level (the 2D case does not keep it).
    pub fn wedge_of(case: &Case, level: u32) -> Case3 {
        let mut c = Case3::new(case.mach, 0.0, case.body.clone(), None, level);
        c.grid.sting = case.grid_sting.clone();
        c.grid.base = Some(case.grid_base.clone());
        c.numerics = Numerics3::from_2d(case, level);
        c.viscous = case.viscous;
        c.jet = case.motor;
        c.on_wedge()
    }

    /// This case on a single-cell wedge of [`WEDGE_ANGLE`], with the block line solve on every backend: the GPU default [`LineSolve3::DiagonalCorrected`] is non-finite on the wedge at every `cfl_max` (its diagonal solve
    /// lacks the source block of the wedge's pressure source). Whoever builds a wedge goes through here.
    pub fn on_wedge(mut self) -> Case3 {
        self.grid.domain = Domain3::Wedge { dtheta: WEDGE_ANGLE };
        self.numerics.line_solve = Some(LineSolve3::Block);
        self
    }

    /// The fixed rule instead of the controller: [`Numerics3::cfl_control`] off and, on a viscous half domain or sector (not the wedge, which keeps the engine's 50 / 20), `cfl_max`
    /// at most [`VISCOUS_3D_CFL_MAX`]. For the CPU runner of a test that pins its numerics and for a run that must not roll back.
    pub fn without_cfl_control(mut self) -> Case3 {
        self.numerics.cfl_control = false;
        if self.viscous.is_some() && !matches!(self.grid.domain, Domain3::Wedge { .. }) {
            self.numerics.implicit.cfl_max = self.numerics.implicit.cfl_max.min(VISCOUS_3D_CFL_MAX);
        }
        self
    }

    /// A body, finned or not, on the base-wake grid as a half domain (incidence `alpha`, fins between the pitch plane and each other): `24 << level` azimuthal
    /// cells (`32 << level` on the lift tier), the walls resolved for `tier`.
    pub fn base_half(mach: f64, alpha: f64, body: BaseBody, fins: Option<Fins3>, tier: Tier, level: u32) -> Case3 {
        let mut c = Case3::new(mach, alpha, body, fins, level);
        c.grid.base = Some(base_grid(&c.body, level));
        c.with_tier(tier)
    }

    /// A body with `fins.count` fins at zero incidence as the sector `[0, pi/count]` on the base-wake grid (the product grid: the wake and the base are
    /// solved): `8 << level` azimuthal cells for [`Tier::Euler`], the fin stack for the wall-resolved tiers, the walls resolved for `tier`.
    pub fn sector(mach: f64, body: BaseBody, fins: Fins3, tier: Tier, level: u32) -> Case3 {
        let mut c = Case3::new(mach, 0.0, body, Some(fins), level);
        c.grid.base = Some(base_grid(&c.body, level));
        c.grid.domain = Domain3::Sector;
        c.grid.nk = 8usize << level;
        c.with_tier(tier)
    }

    /// This case's grids refined by the uniform factor `s` (`s = 1`: unchanged): every meridian cell count is multiplied by `s` (rounded to an even count, at least 2; 0 and 1 stay), end-cell sizes and wall spacings are divided by `s`,
    /// the fin stack's growth ratios become `1 + (g - 1) / s`; `fin_cells_across` and a motor's nozzle rows are not scaled. Call it after [`Case3::with_tier`] / [`Case3::sector`]: the tier's `y+` becomes `y+ / s`.
    pub fn with_refinement(mut self, s: f64) -> Case3 {
        assert!(s > 0.0 && s.is_finite(), "refinement factor must be positive");
        let n = |c: usize| -> usize {
            if c <= 1 {
                c
            } else {
                (2 * (c as f64 * s / 2.0).round() as usize).max(2)
            }
        };
        let sting = &mut self.grid.sting;
        (sting.n_up, sting.n_nose, sting.n_ext, sting.nj) = (n(sting.n_up), n(sting.n_nose), n(sting.n_ext), n(sting.nj));
        sting.n_seg.iter_mut().for_each(|c| *c = n(*c));
        (sting.dx_tip, sting.dr_wall) = (sting.dx_tip / s, sting.dr_wall / s);
        if let Some(b) = &mut self.grid.base {
            (b.n_up, b.n_nose, b.n_wake, b.n_sting, b.n_gap, b.nj_out) = (n(b.n_up), n(b.n_nose), n(b.n_wake), n(b.n_sting), n(b.n_gap), n(b.nj_out));
            b.n_seg.iter_mut().for_each(|c| *c = n(*c));
            (b.dx_tip, b.dr_wall) = (b.dx_tip / s, b.dr_wall / s);
            b.dr_gap = b.dr_gap.map(|d| d / s);
        }
        if self.grid.fins.is_some() {
            self.grid.fin_chord_cells = Some(n(self.grid.fin_chord_cells.unwrap_or(32usize << self.grid.level)));
            self.grid.span_cells = self.grid.span_cells.map(n);
        }
        if let Some(st) = &mut self.grid.fin_stack {
            (st.y1, st.growth_bl, st.growth_out) = (st.y1 / s, 1.0 + (st.growth_bl - 1.0) / s, 1.0 + (st.growth_out - 1.0) / s);
        }
        self
    }

    /// This case with `n` cells across the thickness of its fins ([`Grid3Params::fin_cells_across`]; 1 is the default one-cell layer), added to the cells of the fin stack; a half fin on a symmetry plane gets half; no effect without fins.
    pub fn with_fin_cells_across(mut self, n: usize) -> Case3 {
        self.grid.fin_cells_across = n;
        self
    }

    /// This case with the thermal condition `thermal` on its no-slip walls (the viscous equations only: an Euler case has no heat flux). `Isothermal(t)` is the wall temperature
    /// over the free-stream static temperature; the ghost, the wall viscosity and the wall properties of the law of the wall follow `bowshock_cfd::solver::sst::WallThermal`.
    pub fn with_wall_thermal(mut self, thermal: WallThermal) -> Case3 {
        self.wall_thermal = thermal;
        self
    }

    /// This case with a prescribed transition (SST only): the walls of the body (and the sting) upstream of `x_tr` nose diameters from the tip are laminar, turbulent downstream; the fins are laminar over the fraction
    /// `fin_chord_fraction` of their local chord from the leading edge. `with_transition(0.0, 0.0)` is the default, a fully turbulent run.
    pub fn with_transition(mut self, x_tr_body_calibers: f64, fin_chord_fraction: f64) -> Case3 {
        self.transition = Some(Transition { x_tr: x_tr_body_calibers, fin_frac: fin_chord_fraction });
        self
    }

    /// This case with the compressibility correction `comp` of the SST model (Sarkar, Wilcox, Zeman, the shear-layer-only Wilcox variant). Opt-in: `Off`, the default, leaves the model and the results unchanged.
    pub fn with_compressibility(mut self, comp: Compressibility) -> Case3 {
        self.compressibility = comp;
        self
    }

    /// This case sized for `tier`: the first cell of the body walls on both meridian grids for the body `y+`, the fin stack for the fin `y+` (the wall-resolved
    /// tiers; the lift tier keeps uniform azimuthal cells, `32 << level` over a half domain), the roughness of the body and of the fins carried on the grid.
    pub fn with_tier(mut self, tier: Tier) -> Case3 {
        self.tier = tier;
        let (Some(flow), Some((y_body, y_fin))) = (tier.flow(), tier.y_plus()) else {
            return self;
        };
        let level = self.grid.level;
        let y1 = wall_spacing(&self.body, flow.re_c, flow.mach_max, y_body);
        let mut base = self.grid.base.clone().unwrap_or_else(|| base_grid(&self.body, level));
        if matches!(tier, Tier::Draft(..)) {
            draft_coarsen(&mut base, &mut self.grid.sting, &self.body);
        }
        resolve_walls(&mut base, &mut self.grid.sting, &self.body, y1);
        if matches!(tier, Tier::Coarse(..) | Tier::Fine(..)) {
            refine_boattail(&mut base, &self.body);
        }
        if self.grid.base.is_some() {
            self.grid.base = Some(base);
        }
        self.grid.roughness = PartRoughness { body: flow.ks_body, fin: flow.ks_fin };
        // a wall-resolved tier is a RANS run (SST, the automatic wall treatment): the equations follow the grid; `euler_equations` keeps the grid only
        self.viscous = Some(Viscous { re_c: flow.re_c, sutherland: flow.sutherland, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 });
        self.numerics = Numerics3::viscous(self.mach, level);
        if matches!(self.grid.domain, Domain3::Wedge { .. }) && self.mach < 1.0 {
            // one factored solve per iteration on a subsonic wedge (the supersonic wedges keep three: they go non-finite with one): same state, 20-25 % cheaper
            self.numerics.implicit.sub_iters = 1;
        }
        if self.grid.fins.is_some() {
            // two factored solves per iteration on a finned domain (GPU, Coarse sector): 24-32 % less wall time for the same state as three; one is not stable on the finned sector (see [`Numerics3::viscous`])
            self.numerics.implicit.sub_iters = 2;
        }
        if !matches!(self.grid.domain, Domain3::Wedge { .. }) {
            // the diagonally dominant factors (DDADI, omega 1) with the implicit face dissipation x 1.7 hold `cfl_max` 100 where the plain factors stop at 14-35 (CA within 0.5 % after a fifth of the iterations)
            self.numerics.implicit.ddadi = Some(1.0);
            self.numerics.implicit.lhs_dis_boost = DDADI_DIS_BOOST;
            self.numerics.implicit.cfl_max = DDADI_CFL_MAX;
            // `BOWSHOCK_DT_CAPK=<cap>,<from_iter>,<cfl_max>`: cap the `k` rate of the pseudo-time step at `cap (L_i + L_j)` from `from_iter` on, at `cfl_max` at most ([`crate::solver::implicit_params::KCap`])
            if let Some(k) = std::env::var("BOWSHOCK_DT_CAPK").ok().and_then(|v| {
                let f: Vec<&str> = v.split(',').collect();
                Some(crate::solver::implicit_params::KCap {
                    cap: f.first()?.parse().ok()?,
                    from_iter: f.get(1)?.parse().ok()?,
                    cfl_max: f.get(2)?.parse().ok()?,
                })
            }) {
                self.numerics.implicit.dt_k_cap = Some(k);
            }
        }
        // the engine's `cfl_max` (100 with DDADI on the 3D domains; on the wedge 50 below Mach 1, 20 above) with the rollback controller of the runners
        // ([`Numerics3::cfl_control`]); the fixed rule of [`VISCOUS_3D_CFL_MAX`] is [`Case3::without_cfl_control`]
        match (&self.grid.fins, tier) {
            (Some(f), Tier::Draft(..)) => {
                // growth 1.35 / 1.6 in and outside the layer (1.25 / 1.35 otherwise), `DRAFT_CHORD_CELLS` cells over the root chord (Coarse and Fine: `COARSE_CHORD_CELLS`)
                self.grid.fin_stack = Some(FinStack { growth_bl: 1.35, growth_out: 1.6, ..FinStack::from_flow(flow.re_c, flow.mach_max, f.root_chord, y_fin) });
                self.grid.fin_chord_cells = Some(DRAFT_CHORD_CELLS << level);
            }
            (Some(f), Tier::Coarse(..) | Tier::Fine(..)) => {
                self.grid.fin_stack = Some(FinStack::from_flow(flow.re_c, flow.mach_max, f.root_chord, y_fin));
                self.grid.fin_chord_cells = Some(COARSE_CHORD_CELLS << level);
            }
            (Some(f), _) => self.grid.fin_stack = Some(FinStack::from_flow(flow.re_c, flow.mach_max, f.root_chord, y_fin)),
            (None, Tier::Lift(_)) if matches!(self.grid.domain, Domain3::Half { .. }) => self.grid.nk = 32usize << level,
            _ => {}
        }
        self
    }

    /// The safe variant of the [`Tier::Draft`] grid for Mach numbers below 0.8 (the subsonic base wake is at the edge of shedding, and the coarse gap rows, small domain and short wake push it over): gap rows from the wall
    /// spacing, the full domain and the full wake columns of the wall-resolved tiers, the rest as Draft. Other tiers: unchanged.
    pub fn draft_subsonic(mut self) -> Case3 {
        let Tier::Draft(flow, y) = self.tier else { return self };
        let Some(mut base) = self.grid.base.take() else { return self };
        let full = base_grid(&self.body, self.grid.level);
        (base.x_up, base.r_far, base.x_down, base.n_wake, base.dr_gap) = (full.x_up, full.r_far, full.x_down, full.n_wake, None);
        let y1 = wall_spacing(&self.body, flow.re_c, flow.mach_max, y);
        resolve_walls(&mut base, &mut self.grid.sting, &self.body, y1);
        self.grid.base = Some(base);
        self
    }

    /// The Euler equations on the grid of the tier (the fin-stack and wall-resolved grids of the Euler gates): drops the viscous terms and takes the numerics of
    /// [`Numerics3::auto`] (the block lines on a wedge).
    pub fn euler_equations(mut self) -> Case3 {
        self.viscous = None;
        self.numerics = Numerics3::auto(self.mach, self.grid.level);
        if matches!(self.grid.domain, Domain3::Wedge { .. }) || self.grid.fins.is_some() {
            self.numerics.line_solve = Some(LineSolve3::Block);
        }
        self
    }

    /// Free-stream state at the case's Mach number and incidence.
    pub fn freestream(&self) -> crate::solver::three_d::gas::Prim3 {
        freestream3(self.mach, self.alpha)
    }

    /// Cartesian grid, then the implicit CPU solver with the free stream everywhere.
    pub fn build_solver(&self) -> Result<Solver3, Error> {
        Ok(self.solver_on(body_grid3(&self.grid)?))
    }

    /// The implicit CPU solver of this case's numerics and free stream on `grid` (a grid the mesher did not build: the validation cases' wedges).
    pub fn solver_on(&self, grid: Grid3) -> Solver3 {
        let s = Solver3::new(grid, self.config3());
        self.with_equations(s, None)
    }

    /// [`Case3::solver_on`] with the axis map of `grid` already built (the grid cache shares it).
    /// `dwall`: the wall distance of the grid's cells when it is at hand ([`bowshock_cfd::solver::three_d::solver::grid_wall_distance`]).
    pub fn solver_with_axis(&self, grid: Grid3, axis: crate::solver::three_d::axis::AxisMap, dwall: Option<std::sync::Arc<Vec<f64>>>) -> Solver3 {
        let s = crate::solver::timing::timed("solver_new", || Solver3::with_axis(grid, axis, self.config3()));
        crate::solver::timing::timed("equations", || self.with_equations(s, dwall))
    }

    pub(crate) fn config3(&self) -> Config3 {
        let n = &self.numerics;
        Config3 {
            freestream: self.freestream(),
            cfl: 0.5,
            limiter: n.limiter,
            first_order_iters: n.first_order_iters,
            low_mach: n.low_mach,
            scheme: Scheme3::Implicit(n.implicit_for(false)),
        }
    }

    /// Switches the viscous (SST) terms of `s` on when the case is viscous: the walls' sand-grain roughness from the grid's per-part values, the numerics' outflow (characteristic for a body; `RansOpts3::default` suits plates only);
    /// gives the `Part::Jet` cells of a motor case their jet state.
    fn with_equations(&self, mut s: Solver3, dwall: Option<std::sync::Arc<Vec<f64>>>) -> Solver3 {
        s.set_jet(self.jet_state3());
        if let Some(v) = self.viscous {
            let ks = s.grid.wall_ks();
            let ks = if ks.iter().any(|&k| k > 0.0) { ks } else { Vec::new() };
            s.set_viscous_with(
                Some(v),
                RansOpts3 {
                    pressure_outflow: self.numerics.pressure_outflow,
                    ks,
                    wall_thermal: self.wall_thermal,
                    transition: self.transition,
                    compressibility: self.compressibility,
                    dwall,
                    ..RansOpts3::default()
                },
            );
        }
        s
    }

    /// Army-Navy Basic Finner body: 10 d long, 10 degree half-angle cone nose, cylindrical afterbody.
    #[doc(hidden)]
    pub fn anf_body() -> BaseBody {
        let nose = Body { nose: Nose::Cone { half_angle: 10f64.to_radians() } };
        let l_nose = nose.nose_length();
        BaseBody::cylinder(nose, 10.0 - l_nose)
    }

    /// ANF fins: four fins of 1 d chord and 1 d exposed span, thickness [`bowshock_gasdynamics::anf::FIN_THICKNESS_CAL`], flush with the base, a wedge over the whole chord (`FinProfile::Custom` section
    /// `[[0,0.1],[0.5,0.55],[1,1]]`: leading-edge half thickness 0.004 cal) after Dupuis, DRDC TM 2002-136, p. 18, and Bolz and Nicolaides, BRL Report 711, p. 29.
    #[doc(hidden)]
    pub fn anf_fins() -> Fins3 {
        let profile = FinProfile::Custom { section: vec![[0.0, 0.1], [0.5, 0.55], [1.0, 1.0]] };
        Fins3 {
            count: 4,
            root_chord: 1.0,
            tip_chord: 1.0,
            span: 1.0,
            sweep: 0.0,
            thickness: bowshock_gasdynamics::anf::FIN_THICKNESS_CAL,
            te_to_base: 0.0,
            profile,
            planform: None,
        }
    }

    /// Coarse ANF-like case for tests: [`Case3::anf_body`] with [`Case3::anf_fins`], level 0, `nk = 8`, 16 cells over the fin chord and the sting grid counts
    /// `n_up 10, n_nose 16, n_seg [12], n_ext 10, nj 24`. `max_iter` 3000.
    #[doc(hidden)]
    pub fn tiny_anf(mach: f64, alpha: f64) -> Case3 {
        let mut c = Case3::new(mach, alpha, Case3::anf_body(), Some(Case3::anf_fins()), 0);
        let s = &mut c.grid.sting;
        s.n_up = 10;
        s.n_nose = 16;
        s.n_seg = vec![12];
        s.n_ext = 10;
        s.nj = 24;
        c.grid.nk = 8;
        c.grid.fin_chord_cells = Some(16);
        c.numerics.max_iter = 3000;
        c
    }
}

#[cfg(test)]
mod tests;
