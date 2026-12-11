//! Viscous terms and the SST model of [`Solver3`]: [`bowshock_cfd::solver::three_d::viscous`], [`bowshock_cfd::solver::three_d::walldist`], [`bowshock_cfd::solver::three_d::turbulence`], [`bowshock_cfd::solver::three_d::lowmach`].
//! Per iteration: `cell_pass`, `wall_state_pass`, `face_pass`, inviscid fluxes (no-slip ghost), `add_viscous_residual`, `compute_dt` with the diffusive rate, implicit step, `turbulence::update` (the GPU port follows this order).

use super::Solver3;
use crate::solver::sst::{Compressibility, IsoWall, Turbulence, Viscous, WallThermal};
use crate::solver::three_d::gas::{Cons3, Prim3};
use crate::solver::three_d::grid::Grid3;
use crate::solver::three_d::transition::{gamma_field, Transition};
use crate::solver::three_d::turbulence::{self, ScalarBc, ScalarSides, Sst, TurbIn};
use crate::solver::three_d::viscous::{self, face_shape, FaceDirs3, Grad3, SymSides, WallTraction};
use crate::solver::three_d::walldist::{wall_distance3, wall_faces};

/// Boundary and roughness options of [`Solver3::set_viscous_with`].
#[derive(Clone, Debug, PartialEq)]
pub struct RansOpts3 {
    /// Sides `[i0, i1, j0, j1, k0, k1]` of the domain box whose ghost layer is the mirror image of the cells ([`viscous::SymSides`]).
    pub sym: SymSides,
    /// Scalar ghost of the sides of the domain box ([`ScalarBc`]).
    pub bc: ScalarSides,
    /// Sand-grain roughness `ks` of the no-slip walls per cell (the cell next to the wall; `ni nj nk` entries, `0` smooth); empty: `Viscous::roughness`
    /// everywhere (a roughness ramp is the caller's: put it into the array).
    pub ks: Vec<f64>,
    /// Static-pressure outflow `p = p_inf` at `i = ni` (subsonic faces take `rho, u` from the cell; supersonic ones extrapolate) instead of the characteristic
    /// ghost, which would impose the free-stream normal velocity on the boundary layer (what the 2D viscous runs use: `Bc::PressureOutflow`).
    pub pressure_outflow: bool,
    /// The automatic wall treatment of `turbulence` also for the no-slip faces of the `i` family (a body's base plane, a blunt fin edge).
    /// `false` (default): those walls are plain resolved walls (`k_w = 0`, Menter's `omega_w`, `mu_t,w = 0`), as in 2D; see [`turbulence::wall_state_pass`].
    pub law_i_walls: bool,
    /// Thermal condition of the no-slip walls ([`WallThermal`]; `Adiabatic` is the default and leaves every result bit-identical). An isothermal wall changes the ghost of the viscous
    /// kernels (`T_g = 2 T_w - T`, face viscosity `mu(T_w)`) and gives the law of the wall the density and viscosity at the wall temperature; the inviscid fluxes keep the adiabatic ghost.
    pub wall_thermal: WallThermal,
    /// Prescribed transition (`transition`; SST only): laminar walls upstream of the given stations, turbulent downstream. `None` (default): fully turbulent, bit-identical to a
    /// solver without the feature.
    pub transition: Option<Transition>,
    /// Dilatation-dissipation compressibility correction of the SST model ([`Compressibility`]). `Off` (default): the plain model, bit-identical to a solver
    /// without the feature.
    pub compressibility: Compressibility,
    /// The wall distance of every cell centroid ([`grid_wall_distance`]) when the caller has it already (the engine's grid cache keeps it for the cases of one grid): the exact
    /// distance is a function of the grid alone, and taking it is bit-identical to computing it. `None` (default): computed here; a vector of another length is ignored.
    pub dwall: Option<std::sync::Arc<Vec<f64>>>,
}

/// The exact wall distance of every fluid cell centroid of `grid` to its wall faces ([`wall_distance3`]; `f64::INFINITY` in solid cells): what [`Solver3::set_viscous_with`]
/// computes for an SST run, as a function of the grid alone.
pub fn grid_wall_distance(grid: &Grid3) -> Vec<f64> {
    let solid: Vec<bool> = grid.part.iter().map(|&p| p != crate::solver::three_d::grid::PART_FLUID).collect();
    wall_distance3(grid, &solid, &wall_faces(grid, &solid))
}

impl Default for RansOpts3 {
    fn default() -> Self {
        RansOpts3 {
            sym: [false, false, true, false, true, true],
            bc: [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell],
            ks: Vec::new(),
            pressure_outflow: true,
            law_i_walls: false,
            wall_thermal: WallThermal::Adiabatic,
            transition: None,
            compressibility: Compressibility::Off,
            dwall: None,
        }
    }
}

/// The viscous / turbulence state of a [`Solver3`].
pub struct Rans3 {
    pub visc: Viscous,
    pub model: Sst,
    /// Back pressure of the `i = ni` outflow (`None`: characteristic ghost).
    pub p_outflow: Option<f64>,
    pub bc: ScalarSides,
    /// Wall class switch of [`RansOpts3::law_i_walls`].
    pub law_i_walls: bool,
    /// Isothermal wall condition of the viscous kernels (`None`: adiabatic), [`RansOpts3::wall_thermal`] resolved against the gas.
    pub iso: Option<IsoWall>,
    /// Geometry of the compact face gradients (`viscous::face_dirs`).
    pub dirs: FaceDirs3,
    /// Gradient of `(u, v, w, T)`, laminar and eddy viscosity of every cell as of the last residual evaluation.
    pub grad: Vec<Grad3>,
    pub mu: Vec<f64>,
    pub mu_t: Vec<f64>,
    /// `[k_w, omega_w, mu_t,w]` of the cells with a no-slip face (SST; empty for a laminar run: smooth walls with `mu_t,w = 0`).
    pub wall: Vec<[f64; 3]>,
    /// Wall distance of the cell centroids (SST; empty otherwise) and the roughness per cell (empty: smooth).
    pub dwall: Vec<f64>,
    pub ks: Vec<f64>,
    /// Prescribed intermittency per cell (`transition::gamma_field`: `0` laminar, `1` turbulent; empty: fully turbulent).
    pub gamma: Vec<f64>,
    /// `[k, omega]` per cell (SST; empty otherwise) and the density residual norm `rho dk/dt` of the last update.
    pub turb: Vec<[f64; 2]>,
    pub turb_rnorm: f64,
    /// Viscous face fluxes `Fv.n` (layouts of `Grid3::{iface, jface, kface}`).
    pub fvi: Vec<Cons3>,
    pub fvj: Vec<Cons3>,
    pub fvk: Vec<Cons3>,
    /// Diffusive spectral radius of every face for the implicit operator (`face_lambdas`).
    pub lam: [Vec<f64>; 3],
}

impl Rans3 {
    /// The diffusive spectral radii of the lower and upper face of cell `(i, j, k)` in direction `dir` (as `viscous::face_lambdas`, from the stored arrays).
    #[inline]
    pub(crate) fn lam_pair(&self, grid: &Grid3, dir: usize, i: usize, j: usize, k: usize) -> (f64, f64) {
        let [n0, n1, _] = face_shape(grid, dir);
        let q = (k * n1 + j) * n0 + i;
        let up = q + [1, n0, n0 * n1][dir];
        (self.lam[dir][q], self.lam[dir][up])
    }
}

impl Solver3 {
    /// Switch the viscous terms on (`Some`) or off (`None`, the Euler equations) with the default boundary options ([`RansOpts3::default`]).
    pub fn set_viscous(&mut self, v: Option<Viscous>) {
        self.set_viscous_with(v, RansOpts3::default());
    }

    /// Switch the viscous terms on (`Some`) or off. Allocates the gradient, viscosity and face-flux arrays; with `Turbulence::Sst` also the turbulence state, the wall distance ([`wall_distance3`], once) and the roughness.
    /// Every fluid/solid face is a no-slip wall, adiabatic unless `opts.wall_thermal` is isothermal; faces with `area == 0` carry no flux.
    pub fn set_viscous_with(&mut self, v: Option<Viscous>, opts: RansOpts3) {
        let Some(v) = v else {
            self.rans = None;
            return;
        };
        let nc = self.u.len();
        let sst = v.turbulence == Turbulence::Sst;
        let model = Sst::new(v.re_c).with_compressibility(opts.compressibility);
        let dirs = viscous::face_dirs(&self.grid, &self.solid, &opts.sym);
        let (mut turb, mut mu_t, mut dwall, mut wall) = (Vec::new(), vec![0.0; nc], Vec::new(), Vec::new());
        let mut ks = Vec::new();
        let mut gamma = Vec::new();
        if sst {
            let given = opts.dwall.filter(|d| d.len() == nc);
            // the wall faces are needed by the distance and by the transition's intermittency
            let faces = if given.is_some() && opts.transition.is_none() { Vec::new() } else { wall_faces(&self.grid, &self.solid) };
            dwall = match given {
                Some(d) => d.as_ref().clone(),
                None => crate::solver::timing::timed("walldist", || wall_distance3(&self.grid, &self.solid, &faces)),
            };
            let rho = self.cfg.freestream[0];
            (turb, mu_t) = turbulence::init(&model, &self.solid, |_| rho);
            if let Some(tr) = opts.transition {
                gamma = gamma_field(&self.grid, &self.solid, &faces, tr);
                for (m, g) in mu_t.iter_mut().zip(&gamma) {
                    *m *= g;
                }
            }
            wall = vec![[0.0; 3]; nc];
            ks = if !opts.ks.is_empty() {
                assert_eq!(opts.ks.len(), nc, "one roughness per cell");
                opts.ks
            } else if v.roughness > 0.0 {
                vec![v.roughness; nc]
            } else {
                Vec::new()
            };
        }
        let g = &self.grid;
        self.rans = Some(Box::new(Rans3 {
            visc: v,
            model,
            bc: opts.bc,
            law_i_walls: opts.law_i_walls,
            iso: opts.wall_thermal.iso(&v),
            p_outflow: opts.pressure_outflow.then_some(self.cfg.freestream[4]),
            dirs,
            grad: vec![[0.0; 12]; nc],
            mu: vec![0.0; nc],
            mu_t,
            wall,
            dwall,
            ks,
            gamma,
            turb,
            turb_rnorm: 0.0,
            fvi: vec![[0.0; 5]; g.iface.len()],
            fvj: vec![[0.0; 5]; g.jface.len()],
            fvk: vec![[0.0; 5]; g.kface.len()],
            lam: [vec![0.0; g.iface.len()], vec![0.0; g.jface.len()], vec![0.0; g.kface.len()]],
        }));
    }

    /// Replaces the flow state by `u` (conserved variables of every cell) and, for an SST run with `turb` given, the `[k, omega]` of the fluid cells with `mu_t = min(rho k / omega, 1e5 / re_c)`.
    /// The iteration count and the CFL ramp are not touched.
    pub fn set_state_turb(&mut self, u: &[Cons3], turb: Option<&[[f64; 2]]>) {
        assert_eq!(u.len(), self.u.len(), "one state per cell");
        self.u.copy_from_slice(u);
        let (Some(r), Some(given)) = (self.rans.as_mut(), turb) else { return };
        if r.turb.is_empty() {
            return;
        }
        assert_eq!(given.len(), r.turb.len(), "one [k, omega] per cell");
        let cap = 1e5 / r.model.re_c;
        for c in 0..given.len() {
            if !self.solid[c] {
                r.turb[c] = given[c];
                r.mu_t[c] = (u[c][0] * given[c][0] / given[c][1]).min(cap) * r.gamma.get(c).copied().unwrap_or(1.0);
            }
        }
    }

    /// Viscous-flow parameters, `None` for the Euler equations.
    pub fn viscous(&self) -> Option<Viscous> {
        self.rans.as_ref().map(|r| r.visc)
    }

    /// The viscous / turbulence state.
    pub fn rans(&self) -> Option<&Rans3> {
        self.rans.as_deref()
    }

    /// Is the SST turbulence model active?
    pub(crate) fn sst(&self) -> bool {
        self.rans.as_ref().is_some_and(|r| r.visc.turbulence == Turbulence::Sst)
    }

    /// L2 norm of `rho dk/dt` of the last turbulence update over the fluid cells, normalised by sqrt(N) (`0.0` without SST).
    pub fn turb_residual(&self) -> f64 {
        self.rans.as_ref().map_or(0.0, |r| r.turb_rnorm)
    }

    /// State of the solid side of a wall seen from the fluid state `w` with outward normal `n`: the no-slip ghost in a viscous run, the mirror image otherwise.
    #[inline]
    pub(crate) fn wall_ghost(&self, w: &Prim3, n: [f64; 3]) -> Prim3 {
        if self.rans.is_some() {
            viscous::wall_ghost3(w)
        } else {
            crate::solver::three_d::gas::reflect3(w, n)
        }
    }

    /// Jacobian `d U_ghost / d U` of [`Solver3::wall_ghost`] in conservative variables (`diag(1, -1, -1, -1, 1)` no-slip, the reflection otherwise).
    pub(crate) fn wall_jacobian(&self, n: [f64; 3]) -> crate::solver::three_d::implicit::M5 {
        if self.rans.is_some() {
            let mut m = crate::solver::three_d::implicit::ZERO5;
            for (q, s) in [1.0, -1.0, -1.0, -1.0, 1.0].into_iter().enumerate() {
                m[6 * q] = s;
            }
            m
        } else {
            crate::solver::three_d::implicit::reflection3(n)
        }
    }

    /// Step 2 of the iteration: viscosity and gradients, the wall state, the viscous face fluxes. A no-op for the Euler equations.
    pub(crate) fn viscous_pass(&mut self) {
        {
            let Solver3 { grid, w, solid, rans, .. } = self;
            let Some(r) = rans.as_deref_mut() else { return };
            viscous::cell_pass(&r.visc, grid, solid, w, r.iso, &mut r.grad, &mut r.mu);
        }
        // the jet cells are the ghosts of the exit faces: their viscosity, scalars and gradient (`cell_pass` leaves the solid cells at zero)
        self.jet_viscous_fix();
        let Solver3 { grid, w, solid, rans, .. } = self;
        let Some(r) = rans.as_deref_mut() else { return };
        if !r.wall.is_empty() {
            turbulence::wall_state_pass(grid, solid, &r.dirs, w, &r.mu, &r.dwall, &r.ks, &r.gamma, r.iso, r.law_i_walls, &mut r.wall);
        }
        viscous::face_pass(grid, solid, w, &r.dirs, &r.grad, &r.mu, &r.mu_t, &r.wall, r.iso, &mut r.fvi, &mut r.fvj, &mut r.fvk);
    }

    /// Step 4: `res += (1/V) sum S Fv`. On a wedge the azimuthal momentum of the residual is then projected out: the mirror ghost of the symmetry planes damps a swirl perturbation at a rate no explicit scheme survives.
    /// With the projection the swirl is neutral, as in the inviscid wedge.
    pub(crate) fn add_viscous_residual(&mut self) {
        let wedge = self.is_wedge();
        let Solver3 { grid, solid, rans, res, .. } = self;
        let Some(r) = rans.as_deref() else { return };
        viscous::add_viscous_residual(grid, solid, &r.fvi, &r.fvj, &r.fvk, res);
        if wedge {
            let (s, c) = (0.5 * grid.theta_span).sin_cos();
            for q in res.iter_mut() {
                let t = q[2] * c - q[3] * s;
                q[2] -= t * c;
                q[3] += t * s;
            }
        }
    }

    /// Diffusive spectral radius of every face for the implicit operator (`viscous::lambda_pass`), from the primitives and viscosities of the last
    /// residual evaluation. A no-op for the Euler equations.
    pub(crate) fn face_lambdas(&mut self) {
        let Solver3 { grid, solid, w, rans, .. } = self;
        let Some(r) = rans.as_deref_mut() else { return };
        let [li, lj, lk] = &mut r.lam;
        viscous::lambda_pass(grid, solid, w, &r.dirs, &r.mu, &r.mu_t, &r.wall, r.iso, li, lj, lk);
    }

    /// Step 7: one update of `k`, `omega` and the eddy viscosity from the state and face fluxes of this iteration's residual evaluation.
    pub(crate) fn turbulence_update(&mut self) {
        let Solver3 { grid, w, solid, fi, fj, fk, dt, rans, .. } = self;
        let r = rans.as_deref_mut().expect("SST run");
        let cx = TurbIn {
            grid,
            solid,
            w,
            dirs: &r.dirs,
            bc: &r.bc,
            mu: &r.mu,
            mu_t: &r.mu_t,
            grad: &r.grad,
            wall: &r.wall,
            iso: r.iso,
            ks: &r.ks,
            gamma: &r.gamma,
            law_strain: true,
            law_i_walls: r.law_i_walls,
            dwall: &r.dwall,
            fi,
            fj,
            fk,
            dt,
            turb: &r.turb,
        };
        let u = turbulence::update(&cx, &r.model);
        r.turb = u.turb;
        r.mu_t = u.mu_t;
        r.turb_rnorm = u.rnorm[0];
    }

    /// The viscous traction of every no-slip face ([`viscous::wall_tractions`]) from the viscous fluxes of the last residual evaluation (empty for Euler).
    pub fn wall_tractions(&self) -> Vec<WallTraction> {
        self.rans.as_ref().map_or_else(Vec::new, |r| viscous::wall_tractions(&self.grid, &self.solid, &r.dirs, &r.fvi, &r.fvj, &r.fvk))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::implicit_params::{ImplicitParams, LineSolve3};
    use crate::solver::limiter::Limiter;
    use crate::solver::three_d::gas::{cons_to_prim3, freestream3, prim_to_cons3};
    use crate::solver::three_d::grid::{Part, SolidBox};
    use crate::solver::three_d::solver::{Config3, Scheme3};
    use crate::solver::three_d::viscous::diffusion_rates;
    use crate::solver::three_d::viscous::tests::box_grid;

    fn viscous(turbulence: Turbulence, re_c: f64) -> Viscous {
        Viscous { re_c, sutherland: 0.368, turbulence, wall_i_start: 0, roughness: 0.0 }
    }

    /// A `10 x 8 x 6` box of cubes of side 0.1, optionally with a solid block `3..5 x 0..3 x 2..4` on the floor (`j = 0` is the slip wall of the domain).
    fn solver(scheme: Scheme3, mach: f64, limiter: Limiter, block: bool, v: Viscous) -> Solver3 {
        let mut g = box_grid([10, 8, 6], [0.1, 0.1, 0.1]);
        if block {
            g.mark_solid(SolidBox { i: 3..5, j: 0..3, k: 2..4 }, Some(Part::Body(0)));
        }
        // the low-Mach flux correction on, as the 2D viscous tests: the right-hand side dissipation the preconditioned left-hand side stands for
        let cfg = Config3 { freestream: freestream3(mach, 0.0), cfl: 0.5, limiter, first_order_iters: 0, low_mach: true, scheme };
        let mut s = Solver3::new(g, cfg);
        s.set_viscous(Some(v));
        s
    }

    fn implicit_cfl(line_solve: LineSolve3, precond: bool, cfl_max: f64) -> Scheme3 {
        Scheme3::Implicit(ImplicitParams { cfl_max, growth: 1.5, low_mach_precond: precond, line_solve, ..ImplicitParams::VISCOUS })
    }

    fn implicit(line_solve: LineSolve3, precond: bool) -> Scheme3 {
        implicit_cfl(line_solve, precond, 10.0)
    }

    /// The diagonally dominant factorisation ([`ImplicitParams::ddadi`]) of the block lines with the correction relaxed by `omega`.
    fn implicit_dd(precond: bool, cfl_max: f64, omega: f64) -> Scheme3 {
        Scheme3::Implicit(ImplicitParams { cfl_max, growth: 1.5, low_mach_precond: precond, ddadi: Some(omega), ..ImplicitParams::VISCOUS })
    }

    const SCHEMES: [(&str, Option<(LineSolve3, bool)>); 5] = [
        ("explicit", None),
        ("block", Some((LineSolve3::Block, false))),
        ("diagonal", Some((LineSolve3::DiagonalCorrected, false))),
        ("block + P", Some((LineSolve3::Block, true))),
        ("diagonal + P", Some((LineSolve3::DiagonalCorrected, true))),
    ];

    fn scheme_of(c: Option<(LineSolve3, bool)>) -> Scheme3 {
        c.map_or(Scheme3::Explicit, |(l, p)| implicit(l, p))
    }

    fn max_du(s: &Solver3, q0: &crate::solver::three_d::gas::Cons3) -> f64 {
        s.u.iter().flat_map(|q| (0..5).map(move |k| (q[k] - q0[k]).abs())).fold(0.0, f64::max)
    }

    /// A uniform flow stays uniform with viscous terms (laminar and SST) in every scheme: no flux from the gradients of a constant field, no source from the
    /// preconditioner, the outflow ghost of a uniform state is the state.
    #[test]
    fn free_stream_is_preserved_by_every_scheme() {
        let q0 = prim_to_cons3(&freestream3(0.3, 0.0));
        for turbulence in [Turbulence::Laminar, Turbulence::Sst] {
            let dd = [("ddadi", implicit_dd(false, 10.0, 0.5)), ("ddadi + P", implicit_dd(true, 10.0, 0.5))];
            for (name, scheme) in SCHEMES.map(|(n, c)| (n, scheme_of(c))).into_iter().chain(dd) {
                let mut s = solver(scheme, 0.3, Limiter::VanAlbada, false, viscous(turbulence, 2e3));
                for _ in 0..3 {
                    s.step();
                }
                let worst = max_du(&s, &q0);
                assert!(worst <= 1e-12, "{turbulence:?} {name}: max |dU| = {worst:e}");
            }
        }
    }

    /// A no-slip block: the faces of the block carry no mass flux, the flow over its top is brought to rest at the wall (the first cell has lost most of its
    /// speed at `re_c = 500`) and the traction of the top face is a drag.
    #[test]
    fn no_slip_block_is_impermeable_and_drags() {
        let mach = 0.3;
        let mut s = solver(implicit(LineSolve3::Block, false), mach, Limiter::VanAlbada, true, viscous(Turbulence::Laminar, 500.0));
        for _ in 0..150 {
            s.step();
        }
        s.eval_residual();
        let r = s.rans().unwrap();
        let (mut n, mut worst) = (0, 0.0f64);
        for (dir, f) in [(0, &s.fi), (1, &s.fj), (2, &s.fk)] {
            for q in 0..f.len() {
                if r.dirs.family(dir)[q].noslip {
                    worst = worst.max(f[q][0].abs());
                    n += 1;
                }
            }
        }
        // 2 i-sides x 3 x 2 + the top 2 x 2 + 2 k-sides x 2 x 3 (the bottom is the domain's slip floor)
        assert_eq!(n, 12 + 4 + 12, "wall faces");
        assert!(worst <= 1e-14, "mass flux through a wall: {worst:e}");
        let u_top = s.prim(4, 3, 3)[1];
        let mut slip = solver(implicit(LineSolve3::Block, false), mach, Limiter::VanAlbada, true, viscous(Turbulence::Laminar, 500.0));
        slip.set_viscous(None);
        for _ in 0..150 {
            slip.step();
        }
        slip.eval_residual();
        let u_slip = slip.prim(4, 3, 3)[1];
        println!("u over the block / M: no-slip {:.3}, slip {:.3}", u_top / mach, u_slip / mach);
        assert!(u_top < 0.8 * u_slip, "u over the block: no-slip {u_top}, slip {u_slip}");
        let drag: f64 = s.wall_tractions().iter().map(|t| t.tau[0] * t.area).sum();
        println!("viscous drag of the block = {drag:.4e}");
        assert!(drag > 0.0);
    }

    /// `compute_dt` adds the diffusion of the cell to the convective spectral radii: `1 / dt_v - 1 / dt_e = sum_d lv_d / (CFL V)`.
    #[test]
    fn time_step_includes_the_diffusion() {
        let v = viscous(Turbulence::Laminar, 50.0);
        let mut sv = solver(Scheme3::Explicit, 0.3, Limiter::VanAlbada, true, v);
        let mut se = solver(Scheme3::Explicit, 0.3, Limiter::VanAlbada, true, v);
        se.set_viscous(None);
        for s in [&mut sv, &mut se] {
            s.eval_residual();
            s.compute_dt(0.5, crate::solver::implicit_params::DtMode::Sum, f64::INFINITY);
        }
        let g = &sv.grid;
        let r = sv.rans().unwrap();
        let mut checked = 0;
        for k in 0..g.nk {
            for j in 0..g.nj {
                for i in 0..g.ni {
                    let c = g.cell(i, j, k);
                    if sv.solid[c] {
                        assert_eq!(sv.dt[c], 0.0);
                        continue;
                    }
                    let d: f64 = diffusion_rates(g, i, j, k, r.mu[c], r.mu_t[c], sv.prim(i, j, k)[0]).iter().sum();
                    let want = 1.0 / se.dt[c] + d / (0.5 * g.vol[c]);
                    assert!((1.0 / sv.dt[c] - want).abs() <= 1e-9 * want, "cell ({i}, {j}, {k}): {} vs {want}", 1.0 / sv.dt[c]);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 10 * 8 * 6 - 2 * 3 * 2);
        // the diffusion matters at this Reynolds number
        assert!(sv.dt[g.cell(8, 6, 3)] < 0.9 * se.dt[g.cell(8, 6, 3)]);
    }

    /// The Jacobian of the no-slip wall ghost is `diag(1, -1, -1, -1, 1)` (the ghost `(rho, -u, -v, -w, p)` in conservative variables).
    #[test]
    fn wall_jacobian_is_the_derivative_of_the_ghost() {
        let s = solver(Scheme3::Explicit, 0.3, Limiter::VanAlbada, true, viscous(Turbulence::Laminar, 500.0));
        let w: Prim3 = [1.2, 0.5, -0.4, 0.9, 0.8];
        let u0 = prim_to_cons3(&w);
        let m = s.wall_jacobian([0.0, 1.0, 0.0]);
        for q in 0..5 {
            let h = 1e-6;
            let (mut up, mut um) = (u0, u0);
            up[q] += h;
            um[q] -= h;
            let gp = prim_to_cons3(&s.wall_ghost(&cons_to_prim3(&up), [0.0, 1.0, 0.0]));
            let gm = prim_to_cons3(&s.wall_ghost(&cons_to_prim3(&um), [0.0, 1.0, 0.0]));
            for r in 0..5 {
                assert!(((gp[r] - gm[r]) / (2.0 * h) - m[5 * r + q]).abs() < 1e-7, "[{r}][{q}]");
            }
        }
    }

    /// Block lines, diagonal factors, block lines with low-Mach preconditioning and the DDADI block factors (with and without it) converge to the same steady state of the viscous flow round the block at Mach 0.1; only the path differs.
    /// The diagonal form with the preconditioning does not converge here (see the header of `implicit`).
    #[test]
    fn implicit_variants_converge_to_the_same_viscous_state() {
        let variants = [
            ("block", implicit_cfl(LineSolve3::Block, false, 3.0)),
            ("diagonal", implicit_cfl(LineSolve3::DiagonalCorrected, false, 3.0)),
            ("block + P", implicit_cfl(LineSolve3::Block, true, 3.0)),
            ("ddadi", implicit_dd(false, 3.0, 0.5)),
            ("ddadi + P", implicit_dd(true, 3.0, 0.5)),
        ];
        let mut states: Vec<(&str, Vec<crate::solver::three_d::gas::Cons3>, usize)> = Vec::new();
        for (name, scheme) in variants {
            let mut s = solver(scheme, 0.1, Limiter::FirstOrder, true, viscous(Turbulence::Laminar, 500.0));
            let (mut peak, mut last, mut iters) = (0.0f64, 0.0, 0);
            for it in 0..4000 {
                let rn = s.step();
                iters = it + 1;
                last = rn;
                if it > 5 {
                    peak = peak.max(rn);
                    if rn < 1e-11 * peak {
                        break;
                    }
                }
            }
            println!("{name}: {iters} iterations, density residual {last:.2e} (peak {peak:.2e})");
            assert!(peak / last > 1e10, "{name}: residual {last:e}");
            states.push((name, s.u.clone(), iters));
        }
        for (name, u, _) in &states[1..] {
            let d = u.iter().zip(&states[0].1).flat_map(|(a, b)| (0..5).map(move |k| (a[k] - b[k]).abs())).fold(0.0, f64::max);
            println!("{name} vs block: max |dU| = {d:e}");
            assert!(d < 1e-8, "{name}: {d:e}");
        }
        assert!(states[2].2 < states[0].2, "the preconditioning must shorten the run: {} vs {}", states[2].2, states[0].2);
    }

    /// 400 steps of the viscous block (van Albada, SST, `re_c` 2e4) at `scheme`: the density residual after 100 / 200 / 400 steps (or the step of the first non-finite
    /// value), the final state and the last residual.
    fn run_block(scheme: Scheme3, mach: f64) -> (String, Option<Vec<crate::solver::three_d::gas::Cons3>>, f64) {
        let mut s = solver(scheme, mach, Limiter::VanAlbada, true, viscous(Turbulence::Sst, 2e4));
        let mut outcome = String::new();
        let mut last = f64::NAN;
        for it in 0..400 {
            last = s.step();
            if !last.is_finite() || last > 1e6 {
                return (format!("fails at {it}"), None, last);
            }
            if [99, 199, 399].contains(&it) {
                outcome.push_str(&format!(" {last:.1e}"));
            }
        }
        (outcome, Some(s.u.clone()), last)
    }

    fn max_diff(a: &[crate::solver::three_d::gas::Cons3], b: &[crate::solver::three_d::gas::Cons3]) -> f64 {
        a.iter().zip(b).flat_map(|(a, b)| (0..5).map(move |k| (a[k] - b[k]).abs())).fold(0.0, f64::max)
    }

    /// The plain block factors die above CFL ~40; the diagonally dominant factors do not, but their accurate first-order solve has a period-2 mode that the plain factors' error was damping.
    /// At CFL 10 the weight-1 correction stays on a limit cycle, and weight 0.5 converges to the plain scheme's state at CFL 50 where the plain factors are non-finite (Mach 2, 400 steps).
    #[test]
    fn relaxed_ddadi_converges_where_the_plain_factors_fail() {
        let mach = 2.0;
        let (_, reference, r_ref) = run_block(implicit_cfl(LineSolve3::Block, false, 6.0), mach);
        let reference = reference.expect("the plain scheme at CFL 6");
        assert!(r_ref < 1e-12, "the reference: {r_ref:e}");
        let (outcome, state, _) = run_block(implicit_cfl(LineSolve3::Block, false, 50.0), mach);
        assert!(state.is_none(), "the plain factors at CFL 50: {outcome}");
        let (outcome, state, r) = run_block(implicit_dd(false, 10.0, 1.0), mach);
        let d = max_diff(&state.expect("finite"), &reference);
        assert!(r > 1e-4 && d > 1e-4, "an accurate solve without the relaxation stalls on a cycle ({outcome}): residual {r:e}, state {d:e}");
        let (outcome, state, r) = run_block(implicit_dd(false, 50.0, 0.5), mach);
        let d = max_diff(&state.expect("finite"), &reference);
        assert!(r < 1e-10 && d < 1e-8, "the relaxed correction at CFL 50 ({outcome}): residual {r:e}, state {d:e}");
    }

    /// The plain and the diagonally dominant block factors on the viscous block over the CFL, the correction of weight 1 and of weight 0.5: residuals after 100 / 200 / 400 steps and
    /// the largest difference of the state from the converged state of the plain scheme at CFL 6 (`cargo test -- --ignored ddadi_cfl_scan --nocapture`).
    #[test]
    #[ignore]
    fn ddadi_cfl_scan() {
        for mach in [0.5, 2.0] {
            let reference = run_block(implicit_cfl(LineSolve3::Block, false, 6.0), mach).1.expect("the reference run");
            for cfl in [3.0, 6.0, 10.0, 20.0, 50.0, 300.0] {
                let mut row = format!("Mach {mach} cfl {cfl:6.0}:");
                for (name, scheme) in [
                    ("plain", implicit_cfl(LineSolve3::Block, false, cfl)),
                    ("ddadi 1.0", implicit_dd(false, cfl, 1.0)),
                    ("ddadi 0.8", implicit_dd(false, cfl, 0.8)),
                    ("ddadi 0.7", implicit_dd(false, cfl, 0.7)),
                    ("ddadi 0.6", implicit_dd(false, cfl, 0.6)),
                    ("ddadi 0.5", implicit_dd(false, cfl, 0.5)),
                ] {
                    let (outcome, u, _) = run_block(scheme, mach);
                    let d = u.map_or(f64::NAN, |u| max_diff(&u, &reference));
                    row.push_str(&format!("  {name}: {outcome:26} dU {d:.1e}"));
                }
                println!("{row}");
            }
        }
    }

    /// SST on the block: `k`, `omega` positive, `mu_t` non-negative and finite, the update residual finite, the wall state of the wall cells set.
    #[test]
    fn sst_run_stays_positive_and_sets_the_wall_state() {
        let mut s = solver(implicit(LineSolve3::Block, false), 0.3, Limiter::VanAlbada, true, viscous(Turbulence::Sst, 2e4));
        for _ in 0..100 {
            s.step();
        }
        let r = s.rans().unwrap();
        assert!(s.u.iter().all(|q| q.iter().all(|x| x.is_finite())));
        assert!(r.turb.iter().enumerate().all(|(c, t)| s.solid[c] || (t[0].is_finite() && t[0] > 0.0 && t[1].is_finite() && t[1] > 0.0)));
        assert!(r.mu_t.iter().all(|m| m.is_finite() && *m >= 0.0));
        assert!(s.turb_residual().is_finite() && s.turb_residual() > 0.0);
        let c = s.grid.cell(4, 3, 3);
        assert!(r.wall[c][1] > 0.0, "omega_w of a wall cell {:?}", r.wall[c]);
        assert!(r.dwall[c] > 0.0 && r.dwall[c] < 0.06, "wall distance {}", r.dwall[c]);
    }
}
