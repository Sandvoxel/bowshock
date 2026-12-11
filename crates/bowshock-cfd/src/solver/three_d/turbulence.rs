//! Menter SST k-omega (2003) in 3D as a list of scalar transport equations with the automatic all-`y+` wall treatment ([`wall_state_pass`]); counterpart of [`bowshock_cfd::solver::axisymmetric::turbulence`], conventions of [`bowshock_cfd::solver::three_d::viscous`].
//! Data-parallel kernels of explicit inputs ([`TurbIn`]); three scalar-tridiagonal (Thomas) line solves per update; ghosts that follow their cell (`ScalarBc::Cell`) add nothing to the diagonal; units as in 2D.

use crate::solver::sst::{Compressibility, IsoWall, A1, BETA1, BETA2, BETA_STAR, GAMMA1, GAMMA2, SIGMA_K1, SIGMA_K2, SIGMA_W1, SIGMA_W2};
use crate::solver::three_d::gas::{Cons3, Prim3, GAMMA};
use crate::solver::three_d::grid::Grid3;
use crate::solver::three_d::solver::pidx3;
use crate::solver::three_d::viscous::{face_cells, face_mu_cells, face_of, face_shape, map_faces, FaceCells, FaceDirs3, Grad3, SideKind};
use rayon::prelude::*;

mod wall;

use wall::{k_wall, strain_law, wall_speed};

pub use wall::{
    law_uplus, u_tau_law, wall_props, wall_state_pass, KAPPA, LAW_BUMP, LAW_BUMP_W, LAW_BUMP_Y, OMEGA_BOOST, ROUGH_LAW_FROM, ROUGH_LAW_FULL,
    ROUGH_LAW_ITERATIONS, ROUGH_RUNAWAY_FROM, ROUGH_RUNAWAY_FULL, WALL_ITERATIONS, Y_BOOST, Y_K, Y_PIN,
};

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// the model: a list of N scalar transport equations

/// Gradient `[d_x, d_y, d_z]` of each of the `N` scalars of a cell.
pub type SGrad<const N: usize> = [[f64; 3]; N];

/// Everything a model needs of one cell.
#[derive(Clone, Copy, Debug)]
pub struct CellIn<const N: usize> {
    pub rho: f64,
    pub nu: f64,
    /// Distance of the centroid to the nearest wall (`f64::INFINITY` without a wall).
    pub d: f64,
    pub phi: [f64; N],
    pub grad: SGrad<N>,
    /// `S^2` of the mean flow ([`strain2`]).
    pub s2: f64,
    /// Current eddy viscosity of the cell.
    pub mu_t: f64,
    /// Squared speed of sound `gamma p / rho` of the cell (the turbulent Mach number of the compressibility correction, [`bowshock_cfd::solver::sst::Compressibility`]).
    pub a2: f64,
}

/// Blending function `F1` and the cross diffusion `X` of a cell (what the SST sources and the face `sigma` need; a model without blending returns `f1 = 1`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Blend {
    pub f1: f64,
    pub x: f64,
}

/// A turbulence model as a list of `N` scalar transport equations `rho dphi_e/dt + conv_e = diff_e + S_e - rho D_e phi_e`: free-stream values, diffusion coefficients, sources, linearised destruction, wall face values, clipping, eddy viscosity.
/// A transition scalar is another implementor with `N = 3`.
pub trait TurbModel<const N: usize>: Sync {
    /// Free-stream values (`Inf` ghosts, initial state).
    fn inf(&self) -> [f64; N];
    /// `[sigma_1, sigma_2]` of equation `e`.
    fn sigmas(&self, e: usize) -> [f64; 2];
    /// `F1` and `X` of a cell.
    fn blend(&self, c: &CellIn<N>) -> Blend;
    /// Sources `S_e` (per unit volume, `= rho dphi/dt` contributions) and the linearised destruction coefficients `D_e` (`dphi/dt = ... - D_e phi`).
    fn terms(&self, c: &CellIn<N>, b: &Blend) -> ([f64; N], [f64; N]);
    /// The face value of equation `e` at a no-slip wall from the wall state `[k_w, omega_w, mu_t,w]` (`None`: zero gradient, the ghost is the cell value).
    fn wall_value(&self, e: usize, wall: &[f64; 3]) -> Option<f64>;
    /// The new value of equation `e` in a smooth wall-adjacent cell of centroid `y+` (friction velocity `u_tau`, kinematic viscosity `nu`) from the value `solved` its own equation gave; the default keeps it.
    /// A cell of `y+ ~ 5` and more does not resolve the sublayer its equations describe.
    fn wall_cell(&self, _e: usize, solved: f64, _y_plus: f64, _u_tau: f64, _nu: f64) -> f64 {
        solved
    }
    /// Clip of the updated value of equation `e`.
    fn clip(&self, e: usize, old: f64, new: f64) -> f64;
    /// The eddy viscosity from the (new) scalars of a cell.
    fn eddy_viscosity(&self, c: &CellIn<N>) -> f64;
}

/// `S^2 = 2 S_ij S_ij - 2/3 div^2` of a cell from its mean-flow gradient (`viscous::Grad3`): the 2D `strain2` with the hoop terms contained in the 3D gradient.
#[inline]
pub fn strain2(g: &Grad3) -> f64 {
    let div = g[0] + g[4] + g[8];
    let mut s = 0.0;
    for a in 0..3 {
        for b in 0..3 {
            let sab = 0.5 * (g[3 * a + b] + g[3 * b + a]);
            s += sab * sab;
        }
    }
    2.0 * s - 2.0 / 3.0 * div * div
}

/// The Menter SST-2003 model: `[k, omega]`, optionally with a dilatation-dissipation [`Compressibility`] correction.
#[derive(Clone, Copy, Debug)]
pub struct Sst {
    /// Reynolds number `rho_inf c_inf d / mu_inf` (free-stream `omega_inf = 1e-6 re_c`, the eddy-viscosity cap `1e5 / re_c`).
    pub re_c: f64,
    /// Compressibility correction of the destruction terms (`Off`: the plain model).
    pub comp: Compressibility,
}

impl Sst {
    /// The plain SST model.
    pub fn new(re_c: f64) -> Self {
        Sst { re_c, comp: Compressibility::Off }
    }

    /// This model with the compressibility correction `comp`.
    pub fn with_compressibility(self, comp: Compressibility) -> Self {
        Sst { comp, ..self }
    }

    /// Argument pieces `(sqrt(k) / (beta* omega d), 500 nu / (d^2 omega))` of the blending functions.
    #[inline]
    fn args(nu: f64, k: f64, om: f64, d: f64) -> (f64, f64) {
        (k.sqrt() / (BETA_STAR * om * d), 500.0 * nu / (d * d * om))
    }
}

impl TurbModel<2> for Sst {
    fn inf(&self) -> [f64; 2] {
        [crate::solver::sst::K_INF, crate::solver::sst::omega_inf(self.re_c)]
    }

    fn sigmas(&self, e: usize) -> [f64; 2] {
        if e == 0 {
            [SIGMA_K1, SIGMA_K2]
        } else {
            [SIGMA_W1, SIGMA_W2]
        }
    }

    fn blend(&self, c: &CellIn<2>) -> Blend {
        let [k, om] = c.phi;
        let g = &c.grad;
        let x = 2.0 * c.rho * SIGMA_W2 * (g[0][0] * g[1][0] + g[0][1] * g[1][1] + g[0][2] * g[1][2]) / om;
        let cd = x.max(1e-20);
        let (t1, t2) = Sst::args(c.nu, k, om, c.d);
        let t3 = 4.0 * c.rho * SIGMA_W2 * k / (cd * c.d * c.d);
        let a = t1.max(t2).min(t3);
        Blend { f1: a.powi(4).tanh(), x }
    }

    fn terms(&self, c: &CellIn<2>, b: &Blend) -> ([f64; 2], [f64; 2]) {
        let [k, om] = c.phi;
        let prod = (c.mu_t * c.s2).min(10.0 * BETA_STAR * c.rho * k * om);
        let beta = b.f1 * BETA1 + (1.0 - b.f1) * BETA2;
        let gamma = b.f1 * GAMMA1 + (1.0 - b.f1) * GAMMA2;
        // dilatation dissipation (`Compressibility`): beta*_c = beta* (1 + xi F), beta_c = beta - beta* xi F; the identity for `Off`
        let (beta_star, beta) = if self.comp == Compressibility::Off {
            (BETA_STAR, beta)
        } else {
            let mt2 = 2.0 * k / c.a2 * if self.comp.masks_wall_layer() { 1.0 - b.f1 } else { 1.0 };
            let xf = self.comp.xi_f(mt2);
            (BETA_STAR * (1.0 + xf), (beta - BETA_STAR * xf).max(0.0))
        };
        (
            [prod - beta_star * c.rho * om * k, gamma * c.rho * prod / c.mu_t.max(1e-30) - beta * c.rho * om * om + (1.0 - b.f1) * b.x],
            [beta_star * om, 2.0 * beta * om],
        )
    }

    fn wall_value(&self, e: usize, wall: &[f64; 3]) -> Option<f64> {
        Some(wall[e])
    }

    /// `k` of a smooth wall-adjacent cell is capped at the law-of-the-wall value [`k_wall`] with weight `x / (1 + x)`, `x = (y+ / Y_PIN)^8`: `min(solved, (1 - w) solved + w k_wall)`.
    /// A cap only, never a raise (pinning `k` and `omega` blew up the `y+ = 1` plate); `omega` solves its equation.
    fn wall_cell(&self, e: usize, solved: f64, y_plus: f64, u_tau: f64, _nu: f64) -> f64 {
        if e != 0 {
            return solved;
        }
        let x = (y_plus / Y_PIN).powi(8);
        let w = x / (1.0 + x);
        ((1.0 - w) * solved + w * k_wall(u_tau, y_plus)).min(solved)
    }

    fn clip(&self, e: usize, old: f64, new: f64) -> f64 {
        let inf = self.inf();
        new.max(0.1 * old).max(1e-3 * inf[e])
    }

    fn eddy_viscosity(&self, c: &CellIn<2>) -> f64 {
        let [k, om] = c.phi;
        let (t1, t2) = Sst::args(c.nu, k, om, c.d);
        let b = (2.0 * t1).max(t2);
        let f2 = (b * b).tanh();
        let s = c.s2.max(0.0).sqrt();
        (c.rho * A1 * k / (A1 * om).max(s * f2)).min(1e5 / self.re_c)
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// the update

/// Ghost of a domain side for the scalars (`Inf`: the free-stream values; `Cell`: the cell values, with the reflected gradient across a symmetry plane).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarBc {
    Inf,
    Cell,
}

/// `[i = 0, i = ni, j = 0, j = nj, k = 0, k = nk]`, as `viscous::SymSides`.
pub type ScalarSides = [ScalarBc; 6];

/// Read-only data of one update. Arrays per cell (`ni nj nk`, index `Grid3::cell`) unless stated; `w` is `Solver3`'s padded primitive array.
pub struct TurbIn<'a, const N: usize> {
    pub grid: &'a Grid3,
    pub solid: &'a [bool],
    pub w: &'a [Prim3],
    /// `viscous::face_dirs` of the grid (`e`, `d`, no-slip and symmetry flags of every face).
    pub dirs: &'a FaceDirs3,
    pub bc: &'a ScalarSides,
    /// Viscosity, eddy viscosity and mean-flow gradient of `viscous::cell_pass` / the previous update.
    pub mu: &'a [f64],
    pub mu_t: &'a [f64],
    pub grad: &'a [Grad3],
    /// `[k_w, omega_w, mu_t,w]` of the wall cells ([`wall_state_pass`]); full length (entries of cells without a no-slip face are not read).
    pub wall: &'a [[f64; 3]],
    /// Isothermal wall condition (`None`: adiabatic): the wall properties of the law of the wall ([`wall_props`]) and the wall viscosity of the scalar diffusion.
    pub iso: Option<IsoWall>,
    /// Roughness per cell (empty: all smooth).
    pub ks: &'a [f64],
    /// Prescribed intermittency per cell (`transition`: `0` laminar, `1` turbulent; empty: all turbulent, the default). A laminar cell has `mu_t = 0` (so no production of `k` and
    /// `omega`), a laminar wall cell the plain resolved-wall state and the strain of its velocity gradient.
    pub gamma: &'a [f64],
    /// A smooth wall cell takes its `S^2` from the law of the wall ([`strain_law`]) instead of its mean-flow gradient (a rough one always keeps the gradient). `false`
    /// is the 2D module's treatment (the wedge parity tests); the solver runs with `true`.
    pub law_strain: bool,
    /// The no-slip faces of the `i` family take the automatic wall treatment too (`false`: a cell with only such faces is a plain wall cell, see [`wall_state_pass`]).
    pub law_i_walls: bool,
    /// Wall distance of the cell centroids (`walldist`; `f64::INFINITY` without a wall).
    pub dwall: &'a [f64],
    /// Inviscid face fluxes (layouts of `Grid3::{iface, jface, kface}`): `F[0] A` is the mass flow the scalars are convected with.
    pub fi: &'a [Cons3],
    pub fj: &'a [Cons3],
    pub fk: &'a [Cons3],
    /// Pseudo time step per cell.
    pub dt: &'a [f64],
    /// The scalars of every cell.
    pub turb: &'a [[f64; N]],
}

impl<const N: usize> TurbIn<'_, N> {
    #[inline]
    fn rho(&self, c: usize) -> f64 {
        let g = self.grid;
        self.w[pidx3(g.ni, g.nj, g.nk, (c % g.ni) as isize, ((c / g.ni) % g.nj) as isize, (c / (g.ni * g.nj)) as isize)][0]
    }

    #[inline]
    fn flux(&self, dir: usize) -> &[Cons3] {
        match dir {
            0 => self.fi,
            1 => self.fj,
            _ => self.fk,
        }
    }

    /// The scalars of one side of a face (the cell, a domain ghost, or the wall ghost `2 phi_w - phi_c`).
    #[inline]
    fn side_phi<M: TurbModel<N>>(&self, model: &M, fc: &FaceCells, s: usize, dir: usize) -> [f64; N] {
        let c = fc.cell[s];
        match fc.kind[s] {
            // a jet ghost holds the jet's `[k, omega]` (the jet cell's entry of the scalars: 2D `Kind::Fixed`)
            SideKind::Cell | SideKind::Jet => self.turb[c],
            SideKind::Domain => match self.bc[2 * dir + s] {
                ScalarBc::Inf => model.inf(),
                ScalarBc::Cell => self.turb[c],
            },
            SideKind::Wall => {
                let mut v = self.turb[c];
                for e in 0..N {
                    if let Some(fv) = model.wall_value(e, &self.wall[c]) {
                        v[e] = 2.0 * fv - self.turb[c][e];
                    }
                }
                v
            }
        }
    }

    #[inline]
    fn cell_in(&self, c: usize, phi: [f64; N], grad: SGrad<N>) -> CellIn<N> {
        let g = self.grid;
        let w = &self.w[pidx3(g.ni, g.nj, g.nk, (c % g.ni) as isize, ((c / g.ni) % g.nj) as isize, (c / (g.ni * g.nj)) as isize)];
        let nu = self.mu[c] / w[0];
        let s2 = match self.law_speed(c, w) {
            Some(speed) => {
                let s = strain_law(wall_props(w, self.mu[c], self.iso).1, speed, self.dwall[c]);
                s * s
            }
            None => strain2(&self.grad[c]),
        };
        CellIn { rho: w[0], nu, d: self.dwall[c], phi, grad, s2, mu_t: self.mu_t[c], a2: GAMMA * w[4] / w[0] }
    }

    /// Is the cell `c` turbulent (`gamma >= 1/2`; every cell without a prescribed field)?
    #[inline]
    fn turbulent(&self, c: usize) -> bool {
        self.gamma.get(c).is_none_or(|&g| g >= 0.5)
    }

    /// The speed the law of the wall takes in the cell `c` if it takes the law for its strain and its pinned scalars: `law_strain`, a smooth wall cell with a no-slip
    /// face of the law class ([`wall_speed`]); `None` otherwise (a plain wall cell, a rough one, no wall).
    #[inline]
    fn law_speed(&self, c: usize, w: &Prim3) -> Option<f64> {
        if !(self.law_strain && self.wall.get(c).is_some_and(|w| w[1] > 0.0) && self.ks.get(c).is_none_or(|&ks| ks == 0.0) && self.turbulent(c)) {
            return None;
        }
        let g = self.grid;
        wall_speed(g, self.dirs, c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj), w, self.law_i_walls)
    }

    /// The pin `(y+, u_tau, nu)` of the law of the wall of a smooth wall cell.
    fn wall_law(&self, c: usize) -> Option<(f64, f64, f64)> {
        let g = self.grid;
        let w = &self.w[pidx3(g.ni, g.nj, g.nk, (c % g.ni) as isize, ((c / g.ni) % g.nj) as isize, (c / (g.ni * g.nj)) as isize)];
        let speed = self.law_speed(c, w)?;
        let nu = wall_props(w, self.mu[c], self.iso).1;
        let u_tau = u_tau_law(nu, speed, self.dwall[c]);
        Some((self.dwall[c] * u_tau / nu, u_tau, nu))
    }
}

/// Kernel 1: Green-Gauss gradient of the scalars of every fluid cell, `phi_f = (phi_c + phi_neighbour) / 2` (ghosts as the face pass; zero in solid cells).
pub fn scalar_gradients<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M) -> Vec<SGrad<N>> {
    let g = cx.grid;
    let (ni, nj) = (g.ni, g.nj);
    let mut out = vec![[[0.0; 3]; N]; ni * nj * g.nk];
    out.par_chunks_mut(ni * nj).enumerate().for_each(|(k, pl)| {
        for j in 0..nj {
            for i in 0..ni {
                let c = g.cell(i, j, k);
                if cx.solid[c] {
                    continue;
                }
                let pc = cx.turb[c];
                let mut gr = [[0.0; 3]; N];
                for dir in 0..3 {
                    for hi in [false, true] {
                        let mut f = [i, j, k];
                        f[dir] += hi as usize;
                        let Some(fc) = face_cells(g, cx.solid, dir, f[0], f[1], f[2]) else { continue };
                        let nb = cx.side_phi(model, &fc, hi as usize, dir);
                        let (_, face) = face_of(g, dir, f[0], f[1], f[2]);
                        let sgn = if hi { 1.0 } else { -1.0 };
                        for e in 0..N {
                            let pf = 0.5 * (pc[e] + nb[e]);
                            for a in 0..3 {
                                gr[e][a] += sgn * pf * face.n[a] * face.area;
                            }
                        }
                    }
                }
                let inv_v = 1.0 / g.vol[c];
                for e in 0..N {
                    for a in 0..3 {
                        gr[e][a] *= inv_v;
                    }
                }
                pl[j * ni + i] = gr;
            }
        }
    });
    out
}

/// Kernel 2: `F1` and the cross diffusion `X` of every fluid cell.
pub fn blends<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M, tg: &[SGrad<N>]) -> Vec<Blend> {
    let n = cx.turb.len();
    let mut out = vec![Blend::default(); n];
    out.par_iter_mut().enumerate().for_each(|(c, b)| {
        if !cx.solid[c] {
            *b = model.blend(&cx.cell_in(c, cx.turb[c], tg[c]));
        }
    });
    out
}

/// Scalar convection and diffusion data of one face (`l` / `r`: the two sides, lower / upper index).
#[derive(Clone, Copy, Debug)]
pub struct TFace<const N: usize> {
    /// Mass flow `F[0] A` in the positive direction.
    pub m: f64,
    /// Diffusive conductance `G = (mu_f + sigma_f mu_t,f) A / d` per scalar.
    pub g: [f64; N],
    /// Diffusive flux `(mu_f + sigma_f mu_t,f) (g_f . n) A` per scalar in the positive direction.
    pub flux: [f64; N],
    pub l: [f64; N],
    pub r: [f64; N],
}

impl<const N: usize> TFace<N> {
    pub const ZERO: TFace<N> = TFace { m: 0.0, g: [0.0; N], flux: [0.0; N], l: [0.0; N], r: [0.0; N] };
}

/// Kernel 3 (one face): see the module documentation.
fn tface<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M, tg: &[SGrad<N>], blend: &[Blend], dir: usize, i: usize, j: usize, k: usize) -> TFace<N> {
    let (q, face) = face_of(cx.grid, dir, i, j, k);
    let fd = &cx.dirs.family(dir)[q];
    let Some(fc) = face_cells(cx.grid, cx.solid, dir, i, j, k) else { return TFace::ZERO };
    if fd.d == 0.0 {
        return TFace::ZERO;
    }
    let (l, r) = (cx.side_phi(model, &fc, 0, dir), cx.side_phi(model, &fc, 1, dir));
    let m = cx.flux(dir)[q][0] * face.area;
    let ghost = [fc.kind[0] != SideKind::Cell, fc.kind[1] != SideKind::Cell];
    let (mu_f, mut_f) = face_mu_cells(cx.mu, cx.mu_t, cx.wall, cx.iso, fc.cell, ghost, fc.noslip());
    let reflect = |g: [f64; 3]| {
        let d = g[0] * face.n[0] + g[1] * face.n[1] + g[2] * face.n[2];
        [g[0] - 2.0 * d * face.n[0], g[1] - 2.0 * d * face.n[1], g[2] - 2.0 * d * face.n[2]]
    };
    let mut out = TFace { m, g: [0.0; N], flux: [0.0; N], l, r };
    for e in 0..N {
        let [s1, s2] = model.sigmas(e);
        let sigma = 0.5 * (blend[fc.cell[0]].f1 * s1 + (1.0 - blend[fc.cell[0]].f1) * s2 + blend[fc.cell[1]].f1 * s1 + (1.0 - blend[fc.cell[1]].f1) * s2);
        let coef = mu_f + sigma * mut_f;
        let side_g = |s: usize| if fd.sym && ghost[s] { reflect(tg[fc.cell[s]][e]) } else { tg[fc.cell[s]][e] };
        let (gl, gr) = (side_g(0), side_g(1));
        let gb = [0.5 * (gl[0] + gr[0]), 0.5 * (gl[1] + gr[1]), 0.5 * (gl[2] + gr[2])];
        let corr = (r[e] - l[e]) / fd.d - (gb[0] * fd.e[0] + gb[1] * fd.e[1] + gb[2] * fd.e[2]);
        let gn = (gb[0] + corr * fd.e[0]) * face.n[0] + (gb[1] + corr * fd.e[1]) * face.n[1] + (gb[2] + corr * fd.e[2]) * face.n[2];
        out.flux[e] = coef * gn * face.area;
        out.g[e] = coef * face.area / fd.d;
    }
    out
}

/// Kernel 3: scalar face data of every i-, j- and k-face.
pub fn face_data<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M, tg: &[SGrad<N>], blend: &[Blend]) -> [Vec<TFace<N>>; 3] {
    [0, 1, 2].map(|dir| {
        let [n0, n1, n2] = face_shape(cx.grid, dir);
        let mut v = vec![TFace::ZERO; n0 * n1 * n2];
        map_faces(cx.grid, dir, &mut v, |i, j, k, _| tface(cx, model, tg, blend, dir, i, j, k));
        v
    })
}

/// Residual and line coefficients of one cell, per scalar; `[direction][scalar]`.
#[derive(Clone, Copy, Debug)]
pub struct CellTerms<const N: usize> {
    /// `R = rho dphi/dt`.
    pub r: [f64; N],
    pub d0: [f64; N],
    pub lo: [[f64; N]; 3],
    pub dd: [[f64; N]; 3],
    pub up: [[f64; N]; 3],
}

impl<const N: usize> CellTerms<N> {
    const ZERO: CellTerms<N> = CellTerms { r: [0.0; N], d0: [1.0; N], lo: [[0.0; N]; 3], dd: [[0.0; N]; 3], up: [[0.0; N]; 3] };
}

/// Kernel 4: residual `R`, `diag0` and the line coefficients of every fluid cell.
pub fn cell_terms<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M, tg: &[SGrad<N>], blend: &[Blend], tf: &[Vec<TFace<N>>; 3]) -> Vec<CellTerms<N>> {
    let g = cx.grid;
    let (ni, nj, nk) = (g.ni, g.nj, g.nk);
    let mut out = vec![CellTerms::ZERO; ni * nj * nk];
    out.par_chunks_mut(ni * nj).enumerate().for_each(|(k, pl)| {
        for j in 0..nj {
            for i in 0..ni {
                let c = g.cell(i, j, k);
                if cx.solid[c] {
                    continue;
                }
                let vol = g.vol[c];
                let rho = cx.rho(c);
                let phi = cx.turb[c];
                let (sources, dest) = model.terms(&cx.cell_in(c, phi, tg[c]), &blend[c]);
                let mut o = CellTerms { r: [0.0; N], d0: [0.0; N], lo: [[0.0; N]; 3], dd: [[0.0; N]; 3], up: [[0.0; N]; 3] };
                let mut rate = [0.0; N];
                for dir in 0..3 {
                    let mut f = [i, j, k];
                    let (fl, fh) = {
                        let lo = face_of(g, dir, f[0], f[1], f[2]).0;
                        f[dir] += 1;
                        (lo, face_of(g, dir, f[0], f[1], f[2]).0)
                    };
                    let (lo_f, up_f) = (&tf[dir][fl], &tf[dir][fh]);
                    // A neighbour that is a ghost, a solid cell or across a zero-area face is not coupled; a ghost that follows its cell (`ScalarBc::Cell`) is an exact identity, so its face adds nothing to the diagonal either
                    // (frozen ghosts, `Inf` and walls, keep the 2D diagonal).
                    let mut lf = [i, j, k];
                    let lfc = face_cells(g, cx.solid, dir, lf[0], lf[1], lf[2]);
                    lf[dir] += 1;
                    let ufc = face_cells(g, cx.solid, dir, lf[0], lf[1], lf[2]);
                    let lower = lfc.is_some_and(|fc| fc.kind[0] == SideKind::Cell);
                    let upper = ufc.is_some_and(|fc| fc.kind[1] == SideKind::Cell);
                    let lower_id = lfc.is_some_and(|fc| fc.kind[0] == SideKind::Domain && cx.bc[2 * dir] == ScalarBc::Cell);
                    let upper_id = ufc.is_some_and(|fc| fc.kind[1] == SideKind::Domain && cx.bc[2 * dir + 1] == ScalarBc::Cell);
                    let (a_lo, a_up) = (lo_f.m.max(0.0), (-up_f.m).max(0.0));
                    for e in 0..N {
                        rate[e] += a_lo * (lo_f.l[e] - phi[e]) + a_up * (up_f.r[e] - phi[e]) + up_f.flux[e] - lo_f.flux[e];
                        o.lo[dir][e] = if lower { -(a_lo + lo_f.g[e]) } else { 0.0 };
                        o.up[dir][e] = if upper { -(a_up + up_f.g[e]) } else { 0.0 };
                        o.dd[dir][e] = if lower_id { 0.0 } else { a_lo + lo_f.g[e] } + if upper_id { 0.0 } else { a_up + up_f.g[e] };
                    }
                }
                for e in 0..N {
                    o.r[e] = rate[e] / vol + sources[e];
                    o.d0[e] = rho * vol / cx.dt[c] + rho * vol * dest[e];
                }
                pl[j * ni + i] = o;
            }
        }
    });
    out
}

/// The scalar tridiagonal coefficients of one directional factor, per cell.
struct Factor<const N: usize> {
    lo: Vec<[f64; N]>,
    d: Vec<[f64; N]>,
    up: Vec<[f64; N]>,
}

/// Thomas solve of the line of `n` cells at `base + m * stride`: `lo_m x_{m-1} + d_m x_m + up_m x_{m+1} = rhs_m` for the `N` scalars at once (in place in
/// `rhs`, local to the line).
fn thomas<const N: usize>(n: usize, base: usize, stride: usize, f: &Factor<N>, rhs: &mut [[f64; N]]) {
    let mut cp = vec![[0.0; N]; n];
    for m in 0..n {
        let c = base + m * stride;
        for e in 0..N {
            let (mut den, mut num) = (f.d[c][e], rhs[m][e]);
            if m > 0 {
                den -= f.lo[c][e] * cp[m - 1][e];
                num -= f.lo[c][e] * rhs[m - 1][e];
            }
            cp[m][e] = f.up[c][e] / den;
            rhs[m][e] = num / den;
        }
    }
    for m in (0..n.saturating_sub(1)).rev() {
        for e in 0..N {
            rhs[m][e] -= cp[m][e] * rhs[m + 1][e];
        }
    }
}

/// `x <- A_dir^{-1} x` for every line of direction `dir`.
fn solve_lines<const N: usize>(grid: &Grid3, fac: &Factor<N>, dir: usize, x: &mut [[f64; N]]) {
    let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
    let (nl, stride, nlines) = match dir {
        0 => (ni, 1, nj * nk),
        1 => (nj, ni, ni * nk),
        _ => (nk, ni * nj, ni * nj),
    };
    let base_of = |l: usize| match dir {
        0 => l * ni,
        1 => (l / ni) * ni * nj + l % ni,
        _ => l,
    };
    let x_in: &[[f64; N]] = x;
    let lines: Vec<Vec<[f64; N]>> = (0..nlines)
        .into_par_iter()
        .map(|l| {
            let base = base_of(l);
            let mut rhs: Vec<[f64; N]> = (0..nl).map(|m| x_in[base + m * stride]).collect();
            thomas(nl, base, stride, fac, &mut rhs);
            rhs
        })
        .collect();
    for (l, line) in lines.iter().enumerate() {
        let base = base_of(l);
        for (m, v) in line.iter().enumerate() {
            x[base + m * stride] = *v;
        }
    }
}

/// Result of an update: the new scalars, the new eddy viscosity, and the density-weighted `L2` norm of the residual `R_e` of every equation over the fluid cells.
pub struct Update<const N: usize> {
    pub turb: Vec<[f64; N]>,
    pub mu_t: Vec<f64>,
    pub rnorm: [f64; N],
}

/// The solves and the clipped update of the scalars from the cell terms of [`cell_terms`] (three factors i, j, k), and the new eddy viscosity.
pub fn solve_and_update<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M, tg: &[SGrad<N>], cells: &[CellTerms<N>]) -> Update<N> {
    let g = cx.grid;
    let n = cells.len();
    let mut x = vec![[0.0; N]; n];
    let mut facs: [Factor<N>; 3] = [0, 1, 2].map(|_| Factor { lo: vec![[0.0; N]; n], d: vec![[1.0; N]; n], up: vec![[0.0; N]; n] });
    for c in 0..n {
        if cx.solid[c] {
            continue;
        }
        let t = &cells[c];
        for e in 0..N {
            x[c][e] = g.vol[c] * t.r[e];
        }
        for (dir, fac) in facs.iter_mut().enumerate() {
            for e in 0..N {
                if dir == 0 {
                    fac.lo[c][e] = t.lo[0][e];
                    fac.up[c][e] = t.up[0][e];
                    fac.d[c][e] = t.d0[e] + t.dd[0][e];
                } else {
                    fac.lo[c][e] = t.lo[dir][e] / t.d0[e];
                    fac.up[c][e] = t.up[dir][e] / t.d0[e];
                    fac.d[c][e] = 1.0 + t.dd[dir][e] / t.d0[e];
                }
            }
        }
    }
    for (dir, fac) in facs.iter().enumerate() {
        solve_lines(g, fac, dir, &mut x);
    }
    let mut turb = vec![[0.0; N]; n];
    let mut mu_t = vec![0.0; n];
    turb.par_iter_mut().zip(mu_t.par_iter_mut()).enumerate().for_each(|(c, (t, m))| {
        if cx.solid[c] {
            return;
        }
        let old = cx.turb[c];
        for e in 0..N {
            t[e] = model.clip(e, old[e], old[e] + x[c][e]);
        }
        if let Some((yp, u_tau, nu)) = cx.wall_law(c) {
            for e in 0..N {
                t[e] = model.wall_cell(e, t[e], yp, u_tau, nu);
            }
        }
        *m = model.eddy_viscosity(&cx.cell_in(c, *t, tg[c])) * cx.gamma.get(c).copied().unwrap_or(1.0);
    });
    let n_active = cx.solid.iter().filter(|s| !**s).count().max(1) as f64;
    let mut rnorm = [0.0; N];
    for e in 0..N {
        let sum: f64 = cells.par_iter().map(|t| t.r[e] * t.r[e]).sum();
        rnorm[e] = (sum / n_active).sqrt();
    }
    Update { turb, mu_t, rnorm }
}

/// One turbulence update from explicit inputs (see the module documentation): the scalar gradients, the blending functions, the face data, the residual and
/// the line coefficients, the three-factor line solves, the clipped update and the new eddy viscosity.
pub fn update<M: TurbModel<N>, const N: usize>(cx: &TurbIn<N>, model: &M) -> Update<N> {
    let tg = scalar_gradients(cx, model);
    let blend = blends(cx, model, &tg);
    let tf = face_data(cx, model, &tg, &blend);
    let cells = cell_terms(cx, model, &tg, &blend, &tf);
    solve_and_update(cx, model, &tg, &cells)
}

/// The free-stream state of the scalars of every fluid cell and the eddy viscosity of the model there (`rho k / omega` for SST, what `turbulence::init` gives):
/// `(turb, mu_t)`, with the density per cell from `rho`.
pub fn init<M: TurbModel<N>, const N: usize>(model: &M, solid: &[bool], rho: impl Fn(usize) -> f64 + Sync) -> (Vec<[f64; N]>, Vec<f64>) {
    let inf = model.inf();
    let turb = vec![inf; solid.len()];
    let cell = |c: usize| CellIn { rho: rho(c), nu: 0.0, d: f64::INFINITY, phi: inf, grad: [[0.0; 3]; N], s2: 0.0, mu_t: 0.0, a2: 1.0 };
    let mu_t: Vec<f64> = (0..solid.len()).map(|c| if solid[c] { 0.0 } else { model.eddy_viscosity(&cell(c)) }).collect();
    (turb, mu_t)
}

#[cfg(test)]
mod tests;
