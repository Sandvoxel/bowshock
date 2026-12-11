//! 3D Euler finite-volume solver on a [`Grid3`] (CPU, f64, `rayon`): MUSCL + HLLC/Rusanov fluxes ([`bowshock_cfd::solver::three_d::flux`]), SSP-RK3 or the line-implicit scheme of [`bowshock_cfd::solver::three_d::implicit`].
//! Far field on `i = 0, ni`, `j = nj`; axis runs use [`bowshock_cfd::solver::three_d::axis::AxisMap`]; the rest of `j = 0` is a slip wall, `k = 0, nk` symmetry planes; cells with a part never update (see [`Solver3::new`]).

use crate::solver::implicit_params::{DtMode, ImplicitParams};
use crate::solver::limiter::Limiter;
use crate::solver::three_d::axis::AxisMap;
use crate::solver::three_d::bc::{characteristic_ghost3, pressure_outflow_ghost3};
use crate::solver::three_d::flux::{face_flux_lm3, face_rot};
use crate::solver::three_d::gas::{cons_to_prim3, prim_to_cons3, reflect3, sound_speed3, Cons3, Prim3};
use crate::solver::three_d::grid::{Face3, Grid3, Symmetry, PART_DEAD, PART_FLUID};
use crate::solver::three_d::lowmach::{spectral_pc3, LowMach};
use crate::solver::three_d::viscous::{diffusion_rates, wall_ghost3};
use rayon::prelude::*;

pub(crate) mod jet;
pub(crate) mod rans;
pub use jet::JetState3;
pub use rans::{grid_wall_distance, RansOpts3};

/// Ghost layers per side.
pub(crate) const NG: usize = 2;

/// Stability limit of a wedge's axis cells: time step at most `WEDGE_AXIS_DT r_c / c`, the pressure source being stiff as `c / r_c`.
/// Measured on the RANS wedge at Mach 0.1: 4 is stable, 12 and 40 are not; 2 is used.
pub(crate) const WEDGE_AXIS_DT: f64 = 2.0;

/// Index of cell `(i, j, k)` (ghost cells have negative / out-of-range indices) in the padded primitive array.
#[inline]
pub(crate) fn pidx3(ni: usize, nj: usize, _nk: usize, i: isize, j: isize, k: isize) -> usize {
    let ng = NG as isize;
    ((k + ng) as usize * (nj + 2 * NG) + (j + ng) as usize) * (ni + 2 * NG) + (i + ng) as usize
}

/// Convergence acceleration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scheme3 {
    /// SSP-RK3 + local time stepping.
    Explicit,
    /// Three-factor approximate-factorization pseudo-time stepping with a CFL ramp (`implicit.rs`).
    Implicit(ImplicitParams),
}

#[derive(Clone, Debug)]
pub struct Config3 {
    pub freestream: Prim3,
    /// CFL of the explicit scheme (the implicit scheme ramps its own, see [`ImplicitParams`]).
    pub cfl: f64,
    pub limiter: Limiter,
    /// Number of initial iterations run with first-order reconstruction.
    pub first_order_iters: usize,
    pub low_mach: bool,
    pub scheme: Scheme3,
}

/// The evolving state of a [`Solver3`] ([`Solver3::snapshot`]).
#[derive(Clone, Debug)]
pub struct Snapshot3 {
    u: Vec<Cons3>,
    turb: Option<Vec<[f64; 2]>>,
    ramp_k: usize,
    iter: usize,
}

pub struct Solver3 {
    pub grid: Grid3,
    pub cfg: Config3,
    /// Conserved variables, `ni*nj*nk`, index `Grid3::cell`.
    pub u: Vec<Cons3>,
    /// Primitive variables with `NG` ghost layers, `(ni+4)*(nj+4)*(nk+4)`, index [`pidx3`].
    pub w: Vec<Prim3>,
    pub res: Vec<Cons3>,
    pub dt: Vec<f64>,
    pub iter: usize,
    /// Face fluxes `F.n` of the three face families (layouts of `Grid3::{iface, jface, kface}`).
    pub(crate) fi: Vec<Cons3>,
    pub(crate) fj: Vec<Cons3>,
    pub(crate) fk: Vec<Cons3>,
    u0: Vec<Cons3>,
    /// Per cell: not fluid (a wall or a dead cell): never updated.
    pub(crate) solid: Vec<bool>,
    /// Per cell: a wall for its fluid neighbours (solid and not dead).
    pub(crate) wall: Vec<bool>,
    /// Per cell: counts in [`Solver3::density_residual`] (fluid and not on an axis run).
    in_norm: Vec<bool>,
    n_norm: usize,
    /// Iterations since the start of the implicit CFL ramp.
    pub(crate) ramp_k: usize,
    /// Ghost states across the axis runs of the grid.
    axis: AxisMap,
    /// `face_rot` of every face of the three families.
    rot_i: Vec<[f64; 2]>,
    rot_j: Vec<[f64; 2]>,
    rot_k: Vec<[f64; 2]>,
    /// Viscous / turbulence state ([`Solver3::set_viscous`], `solver/rans.rs`); `None`: the Euler equations.
    pub(crate) rans: Option<Box<rans::Rans3>>,
    /// Low-Mach preconditioning of the current implicit step (set by `implicit::step` from `ImplicitParams::low_mach_precond`).
    pub(crate) precond: Option<LowMach>,
    /// The motor-jet patch ([`Solver3::set_jet`], `solver/jet.rs`); `None`: no jet (the `Part::Jet` cells, if any, are walls).
    pub(crate) jet: Option<Box<jet::JetPatch>>,
}

impl Solver3 {
    /// Solver on `grid` with the free stream everywhere.
    pub fn new(grid: Grid3, cfg: Config3) -> Solver3 {
        let axis = AxisMap::new(&grid);
        Solver3::with_axis(grid, axis, cfg)
    }

    /// [`Solver3::new`] with the axis map of `grid` already built (`AxisMap::new(&grid)`; the engine's grid cache shares it between the solvers of one grid).
    pub fn with_axis(grid: Grid3, axis: AxisMap, cfg: Config3) -> Solver3 {
        let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
        let nc = ni * nj * nk;
        let solid: Vec<bool> = grid.part.iter().map(|&p| p != PART_FLUID).collect();
        let wall: Vec<bool> = grid.part.iter().map(|&p| !matches!(p, PART_FLUID | PART_DEAD)).collect();
        let in_norm: Vec<bool> = (0..nc).map(|c| !solid[c] && !grid.is_axis(c % ni, (c / ni) % nj)).collect();
        let n_norm = in_norm.iter().filter(|&&m| m).count();
        let rot = |f: &[Face3]| f.iter().map(|f| face_rot(f.c)).collect::<Vec<_>>();
        let q = prim_to_cons3(&cfg.freestream);
        Solver3 {
            u: vec![q; nc],
            w: vec![cfg.freestream; (ni + 2 * NG) * (nj + 2 * NG) * (nk + 2 * NG)],
            res: vec![[0.0; 5]; nc],
            dt: vec![0.0; nc],
            iter: 0,
            fi: vec![[0.0; 5]; grid.iface.len()],
            fj: vec![[0.0; 5]; grid.jface.len()],
            fk: vec![[0.0; 5]; grid.kface.len()],
            u0: vec![[0.0; 5]; nc],
            solid,
            wall,
            in_norm,
            n_norm,
            ramp_k: 0,
            axis,
            rot_i: rot(&grid.iface),
            rot_j: rot(&grid.jface),
            rot_k: rot(&grid.kface),
            rans: None,
            precond: None,
            jet: None,
            grid,
            cfg,
        }
    }

    /// Whether the grid is a single-cell wedge about an axisymmetric flow: no `k` line solve and no `k` term in the time step.
    pub(crate) fn is_wedge(&self) -> bool {
        self.grid.sym == Symmetry::Wedge
    }

    /// Restart the CFL ramp of the implicit scheme (call at the start of a run / after a change of the free stream).
    pub fn restart_ramp(&mut self) {
        self.ramp_k = 0;
    }

    /// The CFL of the next implicit step: the ramp's `cfl0 growth^k` capped at `cfl_max` (as [`bowshock_cfd::solver::three_d::implicit`]'s step takes it); `NaN` for the explicit scheme.
    pub fn current_cfl(&self) -> f64 {
        match &self.cfg.scheme {
            Scheme3::Implicit(p) => (p.cfl0 * p.growth.powi(self.ramp_k.min(10_000) as i32)).min(p.cfl_max),
            Scheme3::Explicit => f64::NAN,
        }
    }

    /// The `cfl_max` of the implicit scheme (the CFL of the explicit one).
    pub fn cfl_cap(&self) -> f64 {
        match &self.cfg.scheme {
            Scheme3::Implicit(p) => p.cfl_max,
            Scheme3::Explicit => self.cfg.cfl,
        }
    }

    /// Sets the `cfl_max` of the implicit scheme (the CFL controller lowers it after a failure); nothing for the explicit scheme.
    pub fn set_cfl_cap(&mut self, cap: f64) {
        if let Scheme3::Implicit(p) = &mut self.cfg.scheme {
            p.cfl_max = cap;
        }
    }

    /// A copy of the state that evolves (the conserved variables, the turbulence variables, the CFL ramp and the iteration count) to come back to with [`Solver3::restore`].
    pub fn snapshot(&self) -> Snapshot3 {
        Snapshot3 { u: self.u.clone(), turb: self.rans.as_ref().map(|r| r.turb.clone()), ramp_k: self.ramp_k, iter: self.iter }
    }

    /// Return to a [`Solver3::snapshot`] of this solver.
    pub fn restore(&mut self, s: &Snapshot3) {
        self.u.clone_from(&s.u);
        if let (Some(r), Some(t)) = (self.rans.as_mut(), s.turb.as_ref()) {
            r.turb.clone_from(t);
        }
        (self.ramp_k, self.iter) = (s.ramp_k, s.iter);
    }

    /// Primitive state of interior cell `(i, j, k)` as of the last residual evaluation.
    pub fn prim(&self, i: usize, j: usize, k: usize) -> Prim3 {
        self.w[pidx3(self.grid.ni, self.grid.nj, self.grid.nk, i as isize, j as isize, k as isize)]
    }

    /// L2 norm of `d rho / dt` normalised by sqrt(N), N the number of fluid cells off the axis runs.
    /// The tiny volume of an axis cell makes its residual noise dominate the norm while the cell follows its neighbours.
    pub fn density_residual(&self) -> f64 {
        let s: f64 = self.res.par_iter().zip(self.in_norm.par_iter()).map(|(r, &m)| if m { r[0] * r[0] } else { 0.0 }).sum();
        (s / self.n_norm as f64).sqrt()
    }

    /// One iteration with the configured [`Scheme3`]; returns the density residual at the start of the iteration.
    pub fn step(&mut self) -> f64 {
        let rn = match self.cfg.scheme {
            Scheme3::Explicit => self.rk3_step(),
            Scheme3::Implicit(p) => crate::solver::three_d::implicit::step(self, &p),
        };
        if self.sst() {
            self.turbulence_update();
        }
        self.iter += 1;
        rn
    }

    fn ghost_char(fs: &Prim3, edge: &Prim3, n: [f64; 3], outward: f64) -> Prim3 {
        characteristic_ghost3(fs, edge, [outward * n[0], outward * n[1], outward * n[2]]).0
    }

    fn fill_ghosts(&mut self) {
        let (ni, nj, nk) = (self.grid.ni, self.grid.nj, self.grid.nk);
        let fs = self.cfg.freestream;
        let p_out = self.rans.as_ref().and_then(|r| r.p_outflow);
        let noslip = self.rans.is_some();
        let (w, g, axis) = (&mut self.w, &self.grid, &self.axis);
        let id = |i: isize, j: isize, k: isize| pidx3(ni, nj, nk, i, j, k);
        let (nii, njj, nkk) = (ni as isize, nj as isize, nk as isize);
        for k in 0..nkk {
            for j in 0..njj {
                let base = (k as usize * nj + j as usize) * (ni + 1);
                let (fl, fr) = (&g.iface[base], &g.iface[base + ni]);
                let gl = Self::ghost_char(&fs, &w[id(0, j, k)], fl.n, -1.0);
                // viscous run: static-pressure outflow at `i = ni` (the characteristic ghost would impose the free-stream normal velocity on the boundary layer)
                let gr = match p_out {
                    Some(p) => pressure_outflow_ghost3(p, &w[id(nii - 1, j, k)], fr.n),
                    None => Self::ghost_char(&fs, &w[id(nii - 1, j, k)], fr.n, 1.0),
                };
                for m in 1..=NG as isize {
                    w[id(-m, j, k)] = gl;
                    w[id(nii + m - 1, j, k)] = gr;
                }
            }
            for i in 0..nii {
                let iu = i as usize;
                if !g.is_axis(iu, 0) {
                    let f = &g.jface[(k as usize * (nj + 1)) * ni + iu];
                    // a body-surface boundary face of a viscous run (`Grid3::wall_j0`) is the no-slip wall, any other one a slip wall
                    let wall = noslip && g.wall_j0.iter().any(|(r, _)| r.contains(&iu));
                    for m in 1..=NG as isize {
                        let inner = w[id(i, m - 1, k)];
                        w[id(i, -m, k)] = if wall { crate::solver::three_d::viscous::wall_ghost3(&inner) } else { reflect3(&inner, f.n) };
                    }
                }
                let f = &g.jface[(k as usize * (nj + 1) + nj) * ni + iu];
                let gh = Self::ghost_char(&fs, &w[id(i, njj - 1, k)], f.n, 1.0);
                for m in 1..=NG as isize {
                    w[id(i, njj + m - 1, k)] = gh;
                }
            }
        }
        // the axis: the state across it (rows below the run's row)
        for (run, map) in g.axis.iter().zip(&axis.runs) {
            for k in 0..nk {
                for i in run.i.clone() {
                    let ghost = &map.ghost[(i - map.i0) * nk + k];
                    for m in 1..=NG {
                        let s = ghost.state(|kk| w[id(i as isize, (run.j + m - 1) as isize, kk as isize)]);
                        w[id(i as isize, run.j as isize - m as isize, k as isize)] = s;
                    }
                }
            }
        }
        for j in 0..njj {
            for i in 0..nii {
                let (fl, fh) = (&g.kface[j as usize * ni + i as usize], &g.kface[(nk * nj + j as usize) * ni + i as usize]);
                for m in 1..=NG as isize {
                    w[id(i, j, -m)] = reflect3(&w[id(i, j, m - 1)], fl.n);
                    w[id(i, j, nkk + m - 1)] = reflect3(&w[id(i, j, nkk - m)], fh.n);
                }
            }
        }
    }

    /// Evaluate `res = dU/dt` for the current `self.u` (also refreshes `w` and the face fluxes).
    pub fn eval_residual(&mut self) {
        let (ni, nj, nk) = (self.grid.ni, self.grid.nj, self.grid.nk);
        let lim = if self.iter < self.cfg.first_order_iters { Limiter::FirstOrder } else { self.cfg.limiter };
        let low_mach = self.cfg.low_mach;
        {
            let (nw, plane) = (ni + 2 * NG, (ni + 2 * NG) * (nj + 2 * NG));
            let u = &self.u;
            self.w.par_chunks_mut(plane).enumerate().filter(|(kk, _)| *kk >= NG && *kk < nk + NG).for_each(|(kk, pl)| {
                let k = kk - NG;
                for j in 0..nj {
                    for i in 0..ni {
                        pl[(j + NG) * nw + i + NG] = cons_to_prim3(&u[(k * nj + j) * ni + i]);
                    }
                }
            });
        }
        self.fill_ghosts();
        self.viscous_pass();
        let noslip = self.rans.is_some();
        let Solver3 { grid, w, fi, fj, fk, res, solid, wall, rot_i, rot_j, rot_k, jet, .. } = self;
        let has_solid = !grid.solid.is_empty();
        let wedge = grid.sym == Symmetry::Wedge;
        let jet = jet.as_deref().map(|j| (&j.mask[..], j.state.state));
        let fam = Family { ni, nj, nk, w, solid, wall, has_solid, lim, low_mach, wedge, noslip, jet };
        fam.fluxes(0, &grid.iface, rot_i, fi);
        fam.fluxes(1, &grid.jface, rot_j, fj);
        fam.fluxes(2, &grid.kface, rot_k, fk);
        let (grid, fi, fj, fk) = (&*grid, &*fi, &*fj, &*fk);
        let solid: &[bool] = solid;
        res.par_chunks_mut(ni * nj).enumerate().for_each(|(k, pl)| {
            for j in 0..nj {
                for i in 0..ni {
                    let c = (k * nj + j) * ni + i;
                    if solid[c] {
                        pl[j * ni + i] = [0.0; 5];
                        continue;
                    }
                    let (il, jl) = ((k * nj + j) * (ni + 1) + i, (k * (nj + 1) + j) * ni + i);
                    let (ir, jr, kr) = (il + 1, jl + ni, c + ni * nj);
                    let inv_v = 1.0 / grid.vol[c];
                    let mut out = [0.0; 5];
                    for q in 0..5 {
                        out[q] = -((fi[ir][q] * grid.iface[ir].area - fi[il][q] * grid.iface[il].area)
                            + (fj[jr][q] * grid.jface[jr].area - fj[jl][q] * grid.jface[jl].area)
                            + (fk[kr][q] * grid.kface[kr].area - fk[c][q] * grid.kface[c].area))
                            * inv_v;
                    }
                    pl[j * ni + i] = out;
                }
            }
        });
        self.add_viscous_residual();
    }

    /// Local pseudo-time step into `self.dt` from the primitives of the last residual: `CFL V / (L_i + L_j + L_k)` (`DtMode::Sum`; `L_k` capped by `k_cap (L_i + L_j)`, [`ImplicitParams::dt_k_cap`]) or `CFL V / (3 min L_d)`.
    /// `L_d = (lam(lo) + lam(hi)) / 2`, `lam(f) = (|u.n| + c) area`; zero in solid cells, at most [`WEDGE_AXIS_DT`]` r_c / c` in wedge axis cells.
    pub(crate) fn compute_dt(&mut self, cfl: f64, mode: DtMode, k_cap: f64) {
        let (ni, nj, nk) = (self.grid.ni, self.grid.nj, self.grid.nk);
        let wedge = self.is_wedge();
        let (grid, w, solid) = (&self.grid, &self.w, &self.solid);
        let (rans, lm) = (self.rans.as_deref(), self.precond);
        self.dt.par_chunks_mut(ni * nj).enumerate().for_each(|(k, pl)| {
            for j in 0..nj {
                for i in 0..ni {
                    let c = (k * nj + j) * ni + i;
                    if solid[c] {
                        pl[j * ni + i] = 0.0;
                        continue;
                    }
                    let wc = &w[pidx3(ni, nj, nk, i as isize, j as isize, k as isize)];
                    let cs = sound_speed3(wc);
                    let lam = |f: &Face3| match &lm {
                        Some(l) => spectral_pc3(wc, f.n, l),
                        None => (wc[1] * f.n[0] + wc[2] * f.n[1] + wc[3] * f.n[2]).abs() + cs,
                    } * f.area;
                    let il = (k * nj + j) * (ni + 1) + i;
                    let jl = (k * (nj + 1) + j) * ni + i;
                    let mut li = 0.5 * (lam(&grid.iface[il]) + lam(&grid.iface[il + 1]));
                    let mut lj = 0.5 * (lam(&grid.jface[jl]) + lam(&grid.jface[jl + ni]));
                    let mut lk = if wedge { 0.0 } else { 0.5 * (lam(&grid.kface[c]) + lam(&grid.kface[c + ni * nj])) };
                    if let Some(r) = rans {
                        let d = diffusion_rates(grid, i, j, k, r.mu[c], r.mu_t[c], wc[0]);
                        (li, lj) = (li + d[0], lj + d[1]);
                        if !wedge {
                            lk += d[2];
                        }
                    }
                    let dtc = match mode {
                        DtMode::Sum => cfl * grid.vol[c] / (li + lj + lk.min(k_cap * (li + lj))),
                        DtMode::MinDirection if wedge => cfl * grid.vol[c] / (2.0 * li.min(lj)),
                        DtMode::MinDirection => cfl * grid.vol[c] / (3.0 * li.min(lj).min(lk)),
                    };
                    pl[j * ni + i] = if wedge && grid.is_axis(i, j) {
                        let x = grid.xc[c];
                        dtc.min(WEDGE_AXIS_DT * x[1].hypot(x[2]) / cs)
                    } else {
                        dtc
                    };
                }
            }
        });
    }

    /// One SSP-RK3 (Shu-Osher) step with local time stepping; returns the density residual of the first stage.
    fn rk3_step(&mut self) -> f64 {
        self.eval_residual();
        let rn = self.density_residual();
        self.compute_dt(self.cfg.cfl, DtMode::Sum, f64::INFINITY);
        self.u0.copy_from_slice(&self.u);
        self.stage(1.0, 0.0);
        self.eval_residual();
        self.stage(0.25, 0.75);
        self.eval_residual();
        self.stage(2.0 / 3.0, 1.0 / 3.0);
        rn
    }

    /// `u = a (u + dt res) + b u0` (fluid cells).
    fn stage(&mut self, a: f64, b: f64) {
        let (res, dt, u0, solid) = (&self.res, &self.dt, &self.u0, &self.solid);
        self.u.par_iter_mut().enumerate().for_each(|(c, q)| {
            if solid[c] {
                return;
            }
            for k in 0..5 {
                q[k] = a * (q[k] + dt[c] * res[c][k]) + b * u0[c][k];
            }
        });
    }
}

/// Everything the face-flux kernel of one direction reads.
struct Family<'a> {
    ni: usize,
    nj: usize,
    nk: usize,
    w: &'a [Prim3],
    solid: &'a [bool],
    wall: &'a [bool],
    has_solid: bool,
    lim: Limiter,
    low_mach: bool,
    /// Viscous run: the solid side of a wall is the no-slip ghost `(rho, -u, -v, -w, p)` instead of the mirror image.
    noslip: bool,
    /// Single-cell wedge: the `k` faces carry the pressure flux only.
    wedge: bool,
    /// Motor jet: the per-cell mask of the `Part::Jet` cells and the jet state they hold; a solid jet cell is no wall.
    jet: Option<(&'a [bool], Prim3)>,
}

impl Family<'_> {
    #[inline]
    fn is_solid(&self, c: [isize; 3]) -> bool {
        self.has_solid
            && c[0] >= 0
            && c[1] >= 0
            && c[2] >= 0
            && (c[0] as usize) < self.ni
            && (c[1] as usize) < self.nj
            && (c[2] as usize) < self.nk
            && self.solid[(c[2] as usize * self.nj + c[1] as usize) * self.ni + c[0] as usize]
    }

    /// The jet state if the cell is a `Part::Jet` cell of the motor-jet patch (inside the grid), else `None`.
    #[inline]
    fn jet_at(&self, c: [isize; 3]) -> Option<Prim3> {
        let (mask, state) = self.jet?;
        let inside = c.iter().all(|&x| x >= 0) && (c[0] as usize) < self.ni && (c[1] as usize) < self.nj && (c[2] as usize) < self.nk;
        (inside && mask[(c[2] as usize * self.nj + c[1] as usize) * self.ni + c[0] as usize]).then_some(state)
    }

    /// Whether the cell is a wall for its fluid neighbours (a solid cell that is not dead: the stencil beyond a dead cell reads the padded state, which
    /// holds the axis ghost).
    #[inline]
    fn is_wall(&self, c: [isize; 3]) -> bool {
        self.has_solid
            && c[0] >= 0
            && c[1] >= 0
            && c[2] >= 0
            && (c[0] as usize) < self.ni
            && (c[1] as usize) < self.nj
            && (c[2] as usize) < self.nk
            && self.wall[(c[2] as usize * self.nj + c[1] as usize) * self.ni + c[0] as usize]
    }

    #[inline]
    fn at(&self, c: [isize; 3]) -> Prim3 {
        self.w[pidx3(self.ni, self.nj, self.nk, c[0], c[1], c[2])]
    }

    /// State of the solid side of a wall with outward normal `n` seen from the fluid state `w`: the no-slip ghost (viscous run) or the mirror image (slip wall).
    #[inline]
    fn wall_ghost(&self, w: &Prim3, n: [f64; 3]) -> Prim3 {
        if self.noslip {
            wall_ghost3(w)
        } else {
            reflect3(w, n)
        }
    }

    /// Fluxes of the faces of direction `dir` (`faces` / `rots` / `out` share the layout of `Grid3::{iface, jface, kface}`); no flux between two solid cells.
    /// Against a solid cell the right states are `reflect3(a)` and `reflect3(a-1)` (`a-1` the next fluid cell behind `a`, or `a`); a fluid face with a solid outer stencil cell reflects the adjacent fluid cell.
    fn fluxes(&self, dir: usize, faces: &[Face3], rots: &[[f64; 2]], out: &mut [Cons3]) {
        let nfi = self.ni + (dir == 0) as usize;
        let nfj = self.nj + (dir == 1) as usize;
        let plane = nfi * nfj;
        let e: [isize; 3] = match dir {
            0 => [1, 0, 0],
            1 => [0, 1, 0],
            _ => [0, 0, 1],
        };
        let fstride = [1, nfi, plane][dir];
        out.par_chunks_mut(plane).enumerate().for_each(|(k, po)| {
            for j in 0..nfj {
                for i in 0..nfi {
                    let fidx = k * plane + j * nfi + i;
                    let f = &faces[fidx];
                    if f.area == 0.0 {
                        po[j * nfi + i] = [0.0; 5];
                        continue;
                    }
                    let p0 = [i as isize, j as isize, k as isize];
                    let off = |s: isize| [p0[0] + s * e[0], p0[1] + s * e[1], p0[2] + s * e[2]];
                    let (cm2, cm1, cp1) = (off(-2), off(-1), off(1));
                    let (mut wm2, mut wm1, mut wp0, mut wp1) = (self.at(cm2), self.at(cm1), self.at(p0), self.at(cp1));
                    if self.wedge && dir == 2 {
                        // a wedge's `k` faces are the symmetry planes of an axisymmetric flow: the flux is the pressure of the cell (the 2D radial
                        // momentum source), not a Riemann problem against the mirror image (which would carry acoustic waves across the wedge)
                        let w = if k == 0 { wp0 } else { wm1 };
                        po[j * nfi + i] = [0.0, w[4] * f.n[0], w[4] * f.n[1], w[4] * f.n[2], 0.0];
                        continue;
                    }
                    if self.has_solid {
                        let (sm1, sp0) = (self.is_solid(cm1), self.is_solid(p0));
                        if sm1 && sp0 {
                            po[j * nfi + i] = [0.0; 5];
                            continue;
                        }
                        if sm1 {
                            if let Some(j) = self.jet_at(cm1) {
                                // the exit face of a motor jet: the stencil behind it is the jet state (the 2D `(jet, jet, p0, p1)`)
                                (wm1, wm2) = (j, j);
                            } else {
                                wm1 = self.wall_ghost(&wp0, f.n);
                                wm2 = if self.is_solid(cp1) { wm1 } else { self.wall_ghost(&wp1, f.n) };
                            }
                        } else if sp0 {
                            if let Some(j) = self.jet_at(p0) {
                                (wp0, wp1) = (j, j);
                            } else {
                                wp0 = self.wall_ghost(&wm1, f.n);
                                wp1 = if self.is_solid(cm2) { wp0 } else { self.wall_ghost(&wm2, f.n) };
                            }
                        } else {
                            if self.is_wall(cm2) {
                                wm2 = self.wall_ghost(&wm1, faces[fidx - fstride].n);
                            }
                            if self.is_wall(cp1) {
                                wp1 = self.wall_ghost(&wp0, faces[fidx + fstride].n);
                            }
                        }
                    }
                    po[j * nfi + i] = face_flux_lm3(&wm2, &wm1, &wp0, &wp1, self.lim, f.n, rots[fidx], self.low_mach);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
