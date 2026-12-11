// The 3D SST turbulence update in array ops (stage S5a): the port of `crate::solver::turbulence3` (read its module header: it is the specification). `include!`d twice
// by `gpu/mod.rs` after `viscous3.rs` (it reuses `S`, `c`, `up`, `to_f64`, `lhs`, `from_lhs`, `A`, `Rec3`, `Vec3`, `rec3`, `VGeo3`, `VCell3`, `Grad12`, `pad_edge3`,
// `LazySolver3::{face_mu3, staged3}` of the files before it; every name of this file carries a `3`).
//
// Every function mirrors the CPU routine of the same name in `crate::solver::turbulence3`, expression by expression:
//
//   wall_state_pass      -> `wall_state_pass3`     Reichardt-law inversion (`WALL_ITERATIONS` fixed Newton steps), Aupoix rough-wall state (`AUPOIX_ITERATIONS` fixed-point
//                                                  steps) for `ks > 0`, one state `[k_w, omega_w, mu_t,w]` per cell with a no-slip face
//   scalar_gradients     -> `scalar_gradients3`    Green-Gauss gradient of the `N` scalars (ghost sides: free stream, wall ghost `2 phi_w - phi`, the cell itself)
//   blends               -> `blends3`
//   face_data            -> `face_data3`           mass flow, conductance, diffusive flux, the two sides (`TFace3`), reflected scalar gradient across a symmetry plane
//   cell_terms           -> `cell_terms3`          `R = rho dphi/dt`, `diag0`, the line coefficients
//   solve_and_update     -> `solve_and_update3`    three scalar tridiagonal line solves (no k line on a wedge: `skip_k`), clipped update, new eddy viscosity, `rnorm`
//
// The model is a trait `TurbModel3<N>` of `N` scalar equations like the CPU `TurbModel<N>`; `Sst3` is the `N = 2` SST-2003. Everything is a plain function of its inputs
// (`TGeo3`: the host-built masks, `VGeo3`: the viscous face data, `TDev3`: the per-cell device inputs); the wall distance is computed on the host (`walldist3`).
//
// Where the array code cannot be the CPU code (the f32 round-off aside):
//
// * a cell that is solid on the CPU is skipped; here every kernel runs on every cell and the solid ones are replaced by the CPU's value of such a cell (zero, `d0 = 1`) with a
//   select at the end of the stage; solid cells of the inputs must be finite (the wall distance of a solid cell is `inf` on the host: the probe clamps it);
// * `u_tau = 0` at rest: the CPU returns early, here the Newton iteration of a cell at rest is a 0/0 whose result is replaced by 0;
// * `hypot` is `m sqrt(1 + (n / m)^2)` (Luma has no `hypot` for `Df32`, and the square overflows in f32 for large `m`), `a^4` of the blending function is bounded by `1e3`
//   (`tanh` is 1 there; `a^4` would overflow f32), as in the 2D `turbulence.rs`;
// * the line solves are Luma's `solve_tridiagonal_parts` in f32 (the left-hand side is f32 in both precisions, as everywhere in the implicit schemes).

use crate::solver::sst as sst2;
use crate::solver::turbulence3 as cpu3;
use crate::solver::viscous3 as cv3;

/// What a model needs of every cell, as arrays of `[ni, nj, nk]` (the CPU `CellIn`).
pub struct CellIn3<const N: usize> {
    pub rho: A,
    pub nu: A,
    /// Distance of the centroid to the nearest wall.
    pub d: A,
    pub phi: [A; N],
    /// Gradient `[d_x, d_y, d_z]` of each of the `N` scalars.
    pub grad: [[A; 3]; N],
    /// `S^2` of the mean flow.
    pub s2: A,
    /// Current eddy viscosity.
    pub mu_t: A,
    /// Squared speed of sound `gamma p / rho` (the CPU `CellIn::a2`).
    pub a2: A,
}

/// Blending function `F1` and the cross diffusion `X` of every cell.
pub struct Blend3 {
    pub f1: A,
    pub x: A,
}

/// A turbulence model as a list of `N` scalar transport equations (the CPU `TurbModel<N>` on arrays): free-stream values, the diffusion coefficients, sources and
/// linearised destruction, the wall face values, the clipping and the eddy viscosity.
pub trait TurbModel3<const N: usize> {
    /// Free-stream values (`Inf` ghosts, clipping floors).
    fn inf(&self) -> [f64; N];
    /// `[sigma_1, sigma_2]` of equation `e`.
    fn sigmas(&self, e: usize) -> [f64; 2];
    /// `F1` and `X` of every cell.
    fn blend(&self, cell: &CellIn3<N>) -> Blend3;
    /// Sources `S_e` and the linearised destruction coefficients `D_e`.
    fn terms(&self, cell: &CellIn3<N>, b: &Blend3) -> ([A; N], [A; N]);
    /// The face value of equation `e` at a no-slip wall from the wall state `[k_w, omega_w, mu_t,w]` (`None`: zero gradient).
    fn wall_value(&self, e: usize, wall: &[A; 3]) -> Option<A>;
    /// The new value of equation `e` in a smooth wall-adjacent cell (`y_plus`, `u_tau`, `nu` of the cell) from the value of its own equation (`solved`); the default keeps it
    /// (the CPU `TurbModel::wall_cell`).
    fn wall_cell(&self, _e: usize, solved: &A, _y_plus: &A, _u_tau: &A, _nu: &A) -> A {
        solved.clone()
    }
    /// Clip of the updated value of equation `e`.
    fn clip(&self, e: usize, old: &A, new: &A) -> A;
    /// The eddy viscosity from the (new) scalars of every cell.
    fn eddy_viscosity(&self, cell: &CellIn3<N>) -> A;
}

/// The Menter SST-2003 model `[k, omega]` (the CPU `Sst`), optionally with a dilatation-dissipation correction.
#[derive(Clone, Copy, Debug)]
pub struct Sst3 {
    /// Reynolds number `rho_inf c_inf d / mu_inf` (`omega_inf = 1e-6 re_c`, the eddy-viscosity cap `1e5 / re_c`).
    pub re_c: f64,
    /// Compressibility correction of the destruction terms (`Off`: the plain model).
    pub comp: sst2::Compressibility,
}

impl Sst3 {
    /// The plain SST model.
    pub fn new(re_c: f64) -> Self {
        Sst3 { re_c, comp: sst2::Compressibility::Off }
    }

    /// This model with the compressibility correction `comp`.
    pub fn with_compressibility(self, comp: sst2::Compressibility) -> Self {
        Sst3 { comp, ..self }
    }

    /// `(sqrt(k) / (beta* omega d), 500 nu / (d^2 omega))`.
    fn args(nu: &A, k: &A, om: &A, d: &A) -> (A, A) {
        (k.sqrt() / (c(sst2::BETA_STAR) * om * d), c(500.0) * nu / (d * d * om))
    }

    /// `xi F(M_t)` of the correction (`Compressibility::xi_f`) from `k`, the squared speed of sound and `F1`.
    fn xi_f(&self, k: &A, a2: &A, f1: &A) -> A {
        use sst2::Compressibility as K;
        let mt2 = match self.comp {
            K::WilcoxShear => c(2.0) * k / a2 * (c(1.0) - f1),
            _ => c(2.0) * k / a2,
        };
        let f = match self.comp {
            K::Off => &mt2 * c(0.0),
            K::Sarkar => mt2,
            K::Wilcox | K::WilcoxShear => (mt2 - c(sst2::MT0_WILCOX * sst2::MT0_WILCOX)).maximum(c(0.0)),
            K::Zeman => {
                let x = (mt2.sqrt() - c(sst2::MT0_ZEMAN)).maximum(c(0.0)) / c(sst2::LAMBDA_ZEMAN);
                c(1.0) - (-(&x * &x)).exp()
            }
        };
        c(self.comp.xi()) * f
    }
}

impl TurbModel3<2> for Sst3 {
    fn inf(&self) -> [f64; 2] {
        [sst2::K_INF, sst2::omega_inf(self.re_c)]
    }

    fn sigmas(&self, e: usize) -> [f64; 2] {
        if e == 0 {
            [sst2::SIGMA_K1, sst2::SIGMA_K2]
        } else {
            [sst2::SIGMA_W1, sst2::SIGMA_W2]
        }
    }

    fn blend(&self, cell: &CellIn3<2>) -> Blend3 {
        let [k, om] = &cell.phi;
        let g = &cell.grad;
        let x = c(2.0) * &cell.rho * c(sst2::SIGMA_W2) * (&g[0][0] * &g[1][0] + &g[0][1] * &g[1][1] + &g[0][2] * &g[1][2]) / om;
        let cd = x.maximum(c(1e-20));
        let (t1, t2) = Sst3::args(&cell.nu, k, om, &cell.d);
        let t3 = c(4.0) * &cell.rho * c(sst2::SIGMA_W2) * k / (&cd * &cell.d * &cell.d);
        // (`a` is bounded by `1e3` only to keep `a^4` finite in f32: `tanh` is 1 there)
        let a = t1.maximum(t2).minimum(t3).minimum(c(1e3));
        let a2 = &a * &a;
        Blend3 { f1: (&a2 * &a2).tanh(), x }
    }

    fn terms(&self, cell: &CellIn3<2>, b: &Blend3) -> ([A; 2], [A; 2]) {
        let [k, om] = &cell.phi;
        let rho = &cell.rho;
        let prod = (&cell.mu_t * &cell.s2).minimum(c(10.0 * sst2::BETA_STAR) * rho * k * om);
        let beta = &b.f1 * c(sst2::BETA1) + (c(1.0) - &b.f1) * c(sst2::BETA2);
        let gamma = &b.f1 * c(sst2::GAMMA1) + (c(1.0) - &b.f1) * c(sst2::GAMMA2);
        // dilatation dissipation (`Compressibility`): beta*_c = beta* (1 + xi F), beta_c = beta - beta* xi F (floored at 0); not built for `Off`
        let (sink_k, d_k, beta) = if self.comp == sst2::Compressibility::Off {
            (c(sst2::BETA_STAR) * rho * om * k, c(sst2::BETA_STAR) * om, beta)
        } else {
            let xf = self.xi_f(k, &cell.a2, &b.f1);
            let beta_star = c(sst2::BETA_STAR) * (c(1.0) + &xf);
            (&beta_star * rho * om * k, &beta_star * om, (beta - c(sst2::BETA_STAR) * &xf).maximum(c(0.0)))
        };
        (
            [&prod - sink_k, &gamma * rho * &prod / cell.mu_t.maximum(c(1e-30)) - &beta * rho * om * om + (c(1.0) - &b.f1) * &b.x],
            [d_k, c(2.0) * &beta * om],
        )
    }

    fn wall_value(&self, e: usize, wall: &[A; 3]) -> Option<A> {
        Some(wall[e].clone())
    }

    /// `k` of a smooth wall-adjacent cell is capped at the law-of-the-wall value [`k_wall3`] with the weight `x / (1 + x)`, `x = (y+ / Y_PIN)^8`: `min(solved, (1 - w) solved +
    /// w k_wall)`; `omega` solves its equation.
    fn wall_cell(&self, e: usize, solved: &A, y_plus: &A, u_tau: &A, _nu: &A) -> A {
        if e != 0 {
            return solved.clone();
        }
        let y = y_plus / c(cpu3::Y_PIN);
        let y2 = &y * &y;
        let y4 = &y2 * &y2;
        // (bounded: `x^8` of a huge `y+` would overflow, the weight is 1 there)
        let x = (&y4 * &y4).minimum(c(1e30));
        let w = &x / (c(1.0) + &x);
        ((c(1.0) - &w) * solved + &w * k_wall3(u_tau, y_plus)).minimum(solved)
    }

    fn clip(&self, e: usize, old: &A, new: &A) -> A {
        let inf = self.inf();
        new.maximum(c(0.1) * old).maximum(c(1e-3 * inf[e]))
    }

    fn eddy_viscosity(&self, cell: &CellIn3<2>) -> A {
        let [k, om] = &cell.phi;
        let (t1, t2) = Sst3::args(&cell.nu, k, om, &cell.d);
        // (`b` is bounded like the `a` of `blend`)
        let b = (c(2.0) * t1).maximum(t2).minimum(c(1e3));
        let f2 = (&b * &b).tanh();
        let s = cell.s2.maximum(c(0.0)).sqrt();
        (&cell.rho * c(sst2::A1) * k / (c(sst2::A1) * om).maximum(s * f2)).minimum(c(1e5 / self.re_c))
    }
}

/// `S^2 = 2 S_ij S_ij - 2/3 div^2` of the gradient record of the cell pass (`turbulence3::strain2`).
fn strain2_3(g: &[A]) -> A {
    let div = &g[0] + &g[4] + &g[8];
    let mut s: Option<A> = None;
    for a in 0..3 {
        for b in 0..3 {
            let sab = c(0.5) * (&g[3 * a + b] + &g[3 * b + a]);
            let term = &sab * &sab;
            s = Some(match s {
                None => term,
                Some(x) => x + term,
            });
        }
    }
    c(2.0) * s.expect("nine terms") - c(2.0 / 3.0) * &div * &div
}

/// The wall value of `k` and the cap of `k` in a wall-adjacent cell (`turbulence3::k_wall`): `u_tau^2 / sqrt(beta*) y+^4 / (y+^4 + Y_K^4)`.
fn k_wall3(u_tau: &A, yp: &A) -> A {
    let y2 = yp * yp;
    let y4 = &y2 * &y2;
    u_tau * u_tau / c(sst2::BETA_STAR.sqrt()) * &y4 / (&y4 + c(cpu3::Y_K.powi(4)))
}

/// `sqrt(a^2 + b^2)` of two positive fields without the overflow of the squares.
fn hypot3(a: &A, b: &A) -> A {
    let (m, n) = (a.maximum(b), a.minimum(b));
    let r = &n / &m;
    &m * (c(1.0) + &r * &r).sqrt()
}

/// `(U+, dU+/dy+)` of the law of the wall of the wall treatment (`turbulence3::{law_uplus, law_duplus}`): Reichardt's law times `1 + b(y+)`, `b` the Gaussian correction
/// `LAW_BUMP exp(-(ln(y+ / LAW_BUMP_Y) / LAW_BUMP_W)^2)` (zero below `y+ = 1e-3`).
fn law3(yp: &A) -> (A, A) {
    let kappa = cpu3::KAPPA;
    let (e11, e3) = ((-yp / c(11.0)).exp(), (-yp / c(3.0)).exp());
    let up = (c(1.0) + c(kappa) * yp).ln() / c(kappa) + c(7.8) * (c(1.0) - &e11 - yp / c(11.0) * &e3);
    let dup = c(1.0) / (c(1.0) + c(kappa) * yp) + c(7.8) * (&e11 / c(11.0) - &e3 / c(11.0) + yp / c(33.0) * &e3);
    let live = yp.ge(c(1e-3));
    let ys = yp.maximum(c(1e-3));
    let t = (&ys / c(cpu3::LAW_BUMP_Y)).ln() / c(cpu3::LAW_BUMP_W);
    let b = select(&live, c(cpu3::LAW_BUMP) * (-(&t * &t)).exp(), c(0.0));
    let db = select(&live, &b * (-(c(2.0) * &t) / (c(cpu3::LAW_BUMP_W) * &ys)), c(0.0));
    (&up * (c(1.0) + &b), &dup * (c(1.0) + &b) + &up * &db)
}

/// One Newton step `u <- max(u - (u U+(y+) - U) / (U+ + y+ dU+/dy+), u / 2)` of the inversion of the law of the wall [`law3`] (`turbulence3::u_tau_law`).
fn newton_step3(u: &A, nu: &A, speed: &A, d: &A) -> A {
    let yp = d * u / nu;
    let (up, dup) = law3(&yp);
    (u - (u * &up - speed) / (&up + &yp * &dup)).maximum(c(0.5) * u)
}

/// The per-grid masks of the turbulence kernels of one face family, in the face layout `[n0, n1, n2]` of `dir` (host-built from `face_cells`, the solid mask and the
/// scalar boundary kinds).
struct TFam3 {
    /// The lower / upper side is a domain ghost with the free-stream scalars (`ScalarBc::Inf`).
    inf: [Array<bool>; 2],
    /// The lower / upper side is a domain ghost across a symmetry plane (`SymSides`: the scalar gradient of that side is reflected).
    sym: [Array<bool>; 2],
    /// The lower / upper side is a fluid cell: the face couples to its neighbour (a ghost, a wall and a face without flux do not).
    coupled: [Array<bool>; 2],
    /// The lower / upper side is a domain ghost that follows its cell (`ScalarBc::Cell`): its face adds nothing to the diagonal.
    follows: [Array<bool>; 2],
}

/// Flat index of face `f = [i, j, k]` in the layout of the family `dir` (`Grid3::{iface, jface, kface}`).
fn face_q3(grid: &Grid3, dir: usize, f: [usize; 3]) -> usize {
    let [n0, n1, _] = cv3::face_shape(grid, dir);
    (f[2] * n1 + f[1]) * n0 + f[0]
}

/// The host-built geometry of the turbulence kernels.
pub(crate) struct TGeo3 {
    /// Isothermal wall condition (`None`: adiabatic) of the viscous geometry: the law of the wall takes the density and viscosity at the wall temperature (`turbulence3::wall_props`).
    iso: Option<sst2::IsoWall>,
    dir: [TFam3; 3],
    /// Fluid cells.
    fluid: Array<bool>,
    /// The flat indices of the fluid cells with a no-slip face (`None` without any): the wall state is computed on these cells only.
    wall_idx: Option<Array<u32>>,
    /// Per cell: its position in `wall_idx` (zero elsewhere) and whether it is a wall cell: the gather that puts a result of the wall cells back on the grid.
    wall_pos: Option<Array<u32>>,
    wall_cell: Array<bool>,
    /// The wall cells' faces of the law class: flags and directions `e` of the six faces (the `i` faces are never flagged without `law_i_walls`; `None` without wall
    /// cells), gathered like `wall_idx`; `wall_counted`: the cell has such a face (it takes the law of the wall; a plain wall cell does not).
    wall_ns: Option<[Array<bool>; 6]>,
    wall_e: Option<[[A; 3]; 6]>,
    wall_counted: Option<Array<bool>>,
    /// `1 / V` (zero in solid cells) and `V` (one in solid cells).
    inv_v: A,
    vol: A,
    n_active: usize,
}

impl TGeo3 {
    /// `solid` is the per-cell update mask, `sym` the symmetry sides of the domain box, `bc` the scalar ghost kind of the six domain sides, `vg` the viscous geometry of the
    /// same grid, mask and `sym` (its no-slip masks give the wall cells).
    pub(crate) fn new(ctx: &Context, grid: &Grid3, solid: &[bool], sym: &cv3::SymSides, bc: &cpu3::ScalarSides, vg: &VGeo3, law_i_walls: bool) -> Result<TGeo3> {
        let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
        let n = [ni, nj, nk];
        let family = |dir: usize| -> Result<TFam3> {
            let shape = cv3::face_shape(grid, dir);
            let nf = shape[0] * shape[1] * shape[2];
            let (mut inf, mut sm, mut coupled, mut follows) = ([vec![false; nf], vec![false; nf]], [vec![false; nf], vec![false; nf]], [vec![false; nf], vec![false; nf]], [vec![false; nf], vec![false; nf]]);
            for k in 0..shape[2] {
                for j in 0..shape[1] {
                    for i in 0..shape[0] {
                        let q = (k * shape[1] + j) * shape[0] + i;
                        let idx = [i, j, k][dir];
                        sm[0][q] = idx == 0 && sym[2 * dir];
                        sm[1][q] = idx == n[dir] && sym[2 * dir + 1];
                        let Some(fc) = cv3::face_cells(grid, solid, dir, i, j, k) else { continue };
                        for s in 0..2 {
                            coupled[s][q] = fc.kind[s] == cv3::SideKind::Cell;
                            let domain = fc.kind[s] == cv3::SideKind::Domain;
                            inf[s][q] = domain && bc[2 * dir + s] == cpu3::ScalarBc::Inf;
                            follows[s][q] = domain && bc[2 * dir + s] == cpu3::ScalarBc::Cell;
                        }
                    }
                }
            }
            let mask = |v: &[Vec<bool>; 2]| -> Result<[Array<bool>; 2]> { Ok([Array::from_slice_on(ctx, &v[0], shape)?, Array::from_slice_on(ctx, &v[1], shape)?]) };
            Ok(TFam3 { inf: mask(&inf)?, sym: mask(&sm)?, coupled: mask(&coupled)?, follows: mask(&follows)? })
        };
        let dir = [family(0)?, family(1)?, family(2)?];
        let shape = [ni, nj, nk];
        let fluid = Array::from_slice_on(ctx, &solid.iter().map(|s| !s).collect::<Vec<_>>(), shape)?;
        // a fluid cell with a no-slip face among its six (`wall_state_pass`)
        let noslip: [Vec<bool>; 3] = [vg.dir[0].noslip.to_vec()?, vg.dir[1].noslip.to_vec()?, vg.dir[2].noslip.to_vec()?];
        let mut wall: Vec<u32> = Vec::new();
        for c in 0..ni * nj * nk {
            if solid[c] {
                continue;
            }
            let (i, j, k) = (c % ni, (c / ni) % nj, c / (ni * nj));
            let has = (0..3).any(|d| {
                let lo = [i, j, k];
                let mut hi = lo;
                hi[d] += 1;
                let q = |f: [usize; 3]| face_q3(grid, d, f);
                noslip[d][q(lo)] || noslip[d][q(hi)]
            });
            if has {
                wall.push(c as u32);
            }
        }
        let wall_idx = if wall.is_empty() { None } else { Some(Array::from_slice_on(ctx, &wall, [wall.len()])?) };
        let mut pos = vec![0u32; ni * nj * nk];
        let mut is_wall = vec![false; ni * nj * nk];
        for (m, &cell) in wall.iter().enumerate() {
            pos[cell as usize] = m as u32;
            is_wall[cell as usize] = true;
        }
        let wall_pos = if wall.is_empty() { None } else { Some(Array::from_slice_on(ctx, &pos, shape)?) };
        let wall_cell = Array::from_slice_on(ctx, &is_wall, shape)?;
        // the no-slip faces of every wall cell (its six faces: `i`, `j`, `k` lower and upper) and their directions `e` for the tangential speed of the law of the wall
        let (wall_ns, wall_e, wall_counted) = if wall.is_empty() {
            (None, None, None)
        } else {
            let dirs = cv3::face_dirs(grid, solid, sym);
            let mut ns: Vec<Vec<bool>> = (0..6).map(|_| Vec::with_capacity(wall.len())).collect();
            let mut ev: Vec<[Vec<f64>; 3]> = (0..6).map(|_| [Vec::new(), Vec::new(), Vec::new()]).collect();
            let mut any_counted = vec![false; wall.len()];
            for (m, &cell) in wall.iter().enumerate() {
                let c = cell as usize;
                let lo = [c % ni, (c / ni) % nj, c / (ni * nj)];
                for f in 0..6 {
                    let (d, upper) = (f / 2, f % 2 == 1);
                    let mut at = lo;
                    at[d] += upper as usize;
                    let fd = &dirs.family(d)[face_q3(grid, d, at)];
                    // the faces of the law class: the `j` and `k` families, the `i` faces only with `law_i_walls` (`turbulence3::wall_speed`)
                    let counted = fd.noslip && (law_i_walls || f >= 2);
                    ns[f].push(counted);
                    if counted {
                        any_counted[m] = true;
                    }
                    for a in 0..3 {
                        ev[f][a].push(if counted { fd.e[a] } else { 0.0 });
                    }
                }
            }
            let nw = [wall.len()];
            let ns: Result<Vec<Array<bool>>> = ns.iter().map(|v| Array::from_slice_on(ctx, v, nw)).collect();
            let ev: Result<Vec<[A; 3]>> = ev.iter().map(|v| Ok([up(ctx, &v[0], nw)?, up(ctx, &v[1], nw)?, up(ctx, &v[2], nw)?])).collect();
            let counted = Array::from_slice_on(ctx, &any_counted, nw)?;
            (ns?.try_into().ok(), ev?.try_into().ok(), Some(counted))
        };
        Ok(TGeo3 {
            iso: vg.iso,
            dir,
            fluid,
            wall_idx,
            wall_pos,
            wall_cell,
            wall_ns,
            wall_e,
            wall_counted,
            inv_v: up(ctx, &grid.vol.iter().zip(solid).map(|(v, s)| if *s { 0.0 } else { 1.0 / v }).collect::<Vec<_>>(), shape)?,
            vol: up(ctx, &grid.vol.iter().zip(solid).map(|(v, s)| if *s { 1.0 } else { *v }).collect::<Vec<_>>(), shape)?,
            n_active: solid.iter().filter(|s| !**s).count().max(1),
        })
    }
}

/// The per-cell device inputs of the update (the arrays of the CPU `TurbIn`, `[ni, nj, nk]` unless stated).
pub(crate) struct TDev3<const N: usize> {
    /// Density.
    rho: A,
    /// Static pressure (the wall density of an isothermal wall is `gamma p / T_w`).
    pres: A,
    /// `mu` and the mean-flow gradient of the viscous cell pass.
    cell: VCell3,
    /// Eddy viscosity of the previous update.
    mu_t: A,
    /// `[k_w, omega_w, mu_t,w]` of the wall cells (read at cells with a no-slip face only).
    wall: [A; 3],
    /// Wall distance of the cell centroids (finite).
    dwall: A,
    /// `F[0]` of the inviscid face flux of the three families (face layouts).
    mass: [A; 3],
    /// Pseudo time step per cell.
    dt: A,
    /// The scalars.
    turb: [A; N],
    /// Speed of the cell tangential to its no-slip faces (`turbulence3::wall_speed`; zero at the cells without one): the speed of the law of the wall
    /// ([`LazySolver3::wall_speed_grid3`]).
    speed: A,
    /// Roughness per cell (`None`: all smooth).
    ks: Option<A>,
    /// Prescribed intermittency per cell (`transition3`; `None`: all turbulent).
    gamma: Option<A>,
    /// A smooth wall cell takes its `S^2` from the law of the wall and its `k` is capped (`TurbIn::law_strain`).
    law_strain: bool,
    /// The law of the wall at the smooth wall cells ([`LazySolver3::wall_law3`]); filled by [`LazySolver3::turbulence_update3`] (set `None`).
    law: Option<WallLaw3>,
}

/// The law of the wall at the smooth wall cells of a `law_strain` update, as cell arrays (zero elsewhere): the mask (`1` where the cell takes the law: `wall[1] > 0`,
/// `ks == 0`), `S^2` of the law (`strain_law^2`), `y+`, `u_tau` and `nu`.
pub(crate) struct WallLaw3 {
    smooth: A,
    s2: A,
    yp: A,
    u_tau: A,
    nu: A,
}

/// The scalar convection and diffusion data of every face of one family (the CPU `TFace`): face layout of the family.
pub(crate) struct TFace3<const N: usize> {
    m: A,
    g: [A; N],
    flux: [A; N],
    l: [A; N],
    r: [A; N],
}

/// Residual and line coefficients of every cell (the CPU `CellTerms`), per scalar; `[direction][scalar]`.
pub(crate) struct CellTerms3<const N: usize> {
    r: [A; N],
    d0: [A; N],
    lo: [[A; N]; 3],
    dd: [[A; N]; 3],
    up: [[A; N]; 3],
}

/// The result of an update: the new scalars, the new eddy viscosity and the `L2` norm of the residual `R_e` of every equation over the fluid cells (one element each).
pub(crate) struct TUpdate3<const N: usize> {
    turb: [A; N],
    mu_t: A,
    rnorm: [A; N],
}

/// `N` scalar tridiagonal systems (`lo x_{m-1} + d x_m + up x_{m+1} = rhs`) along `dir` in one launch of Luma's solver, in f32 (the left-hand side).
fn tridiag3<const N: usize>(dir: usize, lo: &[A; N], d: &[A; N], up: &[A; N], rhs: &[A; N]) -> [A; N] {
    let to32 = |v: &[A; N]| -> [Array<f32>; N] { std::array::from_fn(|e| lhs(&v[e])) };
    let (lo, d, up, rhs) = (to32(lo), to32(d), to32(up), to32(rhs));
    let systems: [(&Array<f32>, &Array<f32>, &Array<f32>, &Array<f32>); N] = std::array::from_fn(|e| (&lo[e], &d[e], &up[e], &rhs[e]));
    let sol = luma::solve_tridiagonal_parts(dir, systems);
    std::array::from_fn(|e| from_lhs(&sol[e]))
}

impl LazySolver3 {
    // -----------------------------------------------------------------------------------------------------------------
    // wall treatment

    /// The friction velocity of the law of the wall (`turbulence3::u_tau_law`): `WALL_ITERATIONS` Newton steps from `u_vis` (each evaluated, `staging`), zero at rest (the
    /// iteration there is a 0/0 whose result is replaced).
    fn u_tau3(&self, nu: &A, speed: &A, d: &A) -> A {
        let mut u = (nu * speed / d).sqrt();
        for _ in 0..cpu3::WALL_ITERATIONS {
            u = self.staged3(newton_step3(&u, nu, speed, d));
        }
        select(&speed.gt(c(0.0)), u, c(0.0))
    }

    /// Smooth-wall state `[k_w, omega_w, mu_t,w]` of the automatic treatment (`turbulence3::wall_state_smooth`): the friction velocity is the root of the law of the wall
    /// (`law3`) by `WALL_ITERATIONS` Newton steps from `u_vis` (each evaluated, `staging`), zero at rest.
    fn wall_smooth3(&self, rho: &A, nu: &A, speed: &A, d: &A) -> [A; 3] {
        let u_tau = self.u_tau3(nu, speed, d);
        self.wall_state_at_u_tau3(rho, nu, speed, d, &u_tau)
    }

    /// The wall state `[k_w, omega_w, mu_t,w]` of the log-layer wall values at the friction velocity `u_tau` (`turbulence3::wall_state_smooth` and
    /// `wall_state_rough_law` after their friction velocity): `omega_w` from the viscous and the log value, the eddy viscosity that makes the discrete shear the law's.
    fn wall_state_at_u_tau3(&self, rho: &A, nu: &A, speed: &A, d: &A, u_tau: &A) -> [A; 3] {
        let moving = speed.gt(c(0.0));
        let yp = d * u_tau / nu;
        let yb = &yp / c(cpu3::Y_BOOST);
        let yb2 = &yb * &yb;
        let boost = c(1.0) + c(cpu3::OMEGA_BOOST - 1.0) / (c(1.0) + &yb2 * &yb2);
        let omega_vis = c(6.0) * nu / (c(sst2::BETA1) * d * d) * &boost;
        let omega_log = u_tau / (c(sst2::BETA_STAR.sqrt() * cpu3::KAPPA) * d);
        let k_w = k_wall3(u_tau, &yp);
        let nu_t = (u_tau * u_tau * d / speed - nu).maximum(c(0.0)).minimum(c(sst2::NU_T_WALL_MAX) * nu);
        [k_w, hypot3(&omega_vis, &omega_log), rho * select(&moving, nu_t, c(0.0))]
    }

    /// The friction velocity of the rough law of the wall (`turbulence3::u_tau_rough_law`): `U = u_tau (U+(d u_tau / nu) - ln(1 + 0.3 ks u_tau / nu) / kappa)`, the root by
    /// `ROUGH_LAW_ITERATIONS` Newton steps from `u_vis` (each evaluated, `staging`), a step limited to halving `u` and to `u <= U`; zero at rest. `d >= ks`.
    fn u_tau_rough3(&self, nu: &A, speed: &A, d: &A, ks: &A) -> A {
        let mut u = (nu * speed / d).sqrt();
        for _ in 0..cpu3::ROUGH_LAW_ITERATIONS {
            let (yp, kp) = (d * &u / nu, ks * &u / nu);
            let (up, dup) = law3(&yp);
            let kappa = cpu3::KAPPA;
            let shift = (c(1.0) + c(0.3) * &kp).ln() / c(kappa);
            let dshift = c(0.3 / kappa) / (c(1.0) + c(0.3) * &kp);
            let (g, dg) = (&up - &shift, &dup * d / nu - &dshift * ks / nu);
            let next = (&u - (&u * &g - speed) / (&g + &u * &dg)).maximum(c(0.5) * &u).minimum(speed);
            u = self.staged3(next);
        }
        select(&speed.gt(c(0.0)), u, c(0.0))
    }

    /// Aupoix (2015) rough-wall state `[k_w, omega_w, nu_t,w]` (`turbulence::aupoix_wall`, as the 2D `LazySolver::aupoix_wall`): `AUPOIX_ITERATIONS` fixed-point iterations
    /// of `u_tau^2 = (nu + nu_t,w) U / d`, each evaluated (`staging`). `ks` positive.
    fn aupoix3(&self, nu: &A, speed: &A, d: &A, ks: &A) -> [A; 3] {
        let smooth = c(60.0) * nu / (c(sst2::BETA1) * d * d);
        let at = |u2: &A| -> [A; 3] {
            let u_tau = u2.sqrt();
            let ks_plus = (&u_tau * ks / nu).maximum(c(1e-30));
            let t = (&ks_plus / c(125.0)).tanh();
            let log10 = (&ks_plus / c(30.0)).ln() * c(std::f64::consts::LOG10_E);
            let k_plus = ((log10 + c(1.0) - &t) * &t).tanh().maximum(c(0.0)) * c(1.0 / sst2::BETA_STAR.sqrt());
            let om_rough = c(300.0) * nu / (ks * ks) / (c(15.0 / 4.0) / &ks_plus).tanh() + c(191.0) * &u_tau / ks * (c(1.0) - (-&ks_plus / c(250.0)).exp());
            let (k_w, om_w) = (k_plus * u2, om_rough.minimum(&smooth));
            let nu_t = (&k_w / &om_w).minimum(c(sst2::NU_T_WALL_MAX) * nu);
            [k_w, om_w, nu_t]
        };
        let mut u2 = nu * speed / d;
        for _ in 0..sst2::AUPOIX_ITERATIONS {
            u2 = self.staged3((nu + &at(&u2)[2]) * speed / d);
        }
        at(&u2)
    }

    /// `turbulence3::wall_speed` of the gathered wall cells from their velocity components: `|u - (u.e) e|` with `e` the unit direction of a no-slip face, the largest over
    /// the cell's no-slip faces.
    fn wall_speed_at3(&self, tg: &TGeo3, u: &A, v: &A, w: &A) -> A {
        let (Some(ns), Some(e)) = (&tg.wall_ns, &tg.wall_e) else { return (u * u + v * v + w * w).sqrt() };
        let q2 = u * u + v * v + w * w;
        let mut t2 = c(0.0) * &q2;
        for f in 0..6 {
            let un = u * &e[f][0] + v * &e[f][1] + w * &e[f][2];
            t2 = t2.maximum(select(&ns[f], (&q2 - &un * &un).maximum(c(0.0)), c(0.0)));
        }
        t2.sqrt()
    }

    /// [`LazySolver3::wall_speed_at3`] on the grid: the unpadded primitives `p`, zero at the cells that are no wall cells.
    pub(crate) fn wall_speed_grid3(&self, tg: &TGeo3, p: &Rec3) -> Result<A> {
        let (Some(idx), Some(pos)) = (&tg.wall_idx, &tg.wall_pos) else { return Ok(c(0.0) * &p[0]) };
        let s = self.wall_speed_at3(tg, &p[1].take(idx), &p[2].take(idx), &p[3].take(idx));
        Ok(select(&tg.wall_cell, s.take(pos), c(0.0)))
    }

    /// `turbulence3::wall_state_pass`: the wall state `[k_w, omega_w, mu_t,w]` of every fluid cell with a no-slip face (zero elsewhere) from the unpadded primitives `p`,
    /// the viscosity `mu`, the wall distance `dwall` and the roughness per cell `ks` (`None`: all smooth). The state is computed on the gathered wall cells only (the
    /// Newton and fixed-point iterations are transcendental: in `Df32` they cost as much as the rest of the update on all cells) and scattered into zeros.
    fn wall_state_pass3(&self, tg: &TGeo3, p: &Rec3, mu: &A, dwall: &A, ks: Option<&A>, gamma: Option<&A>) -> Result<[A; 3]> {
        let Some(idx) = &tg.wall_idx else { return Ok(std::array::from_fn(|_| c(0.0) * &p[0])) };
        let at = |a: &A| a.take(idx);
        let (rho, mu, d) = (at(&p[0]), at(mu), at(dwall));
        let (u, v, w) = (at(&p[1]), at(&p[2]), at(&p[3]));
        // the density and kinematic viscosity of the law of the wall: the cell's, or the ones at the wall temperature of an isothermal wall (`turbulence3::wall_props`)
        let (rho, nu) = match tg.iso {
            None => {
                let nu = &mu / &rho;
                (rho, nu)
            }
            Some(i) => {
                let rho_w = c(GAMMA) * at(&p[4]) / c(i.t_w);
                let nu = c(i.mu_w) / &rho_w;
                (rho_w, nu)
            }
        };
        let speed = self.wall_speed_at3(tg, &u, &v, &w);
        // a laminar cell (prescribed transition, `turbulence3::wall_state_pass`) is a plain resolved wall: speed 0, smooth
        let laminar = gamma.map(|g| at(g).lt(c(0.5)));
        let speed = match &laminar {
            Some(l) => select(l, c(0.0), &speed),
            None => speed,
        };
        let smooth = self.wall_smooth3(&rho, &nu, &speed, &d);
        let state = match ks {
            None => smooth,
            Some(ks) => {
                let ks = match &laminar {
                    Some(l) => select(l, c(0.0), at(ks)),
                    None => at(ks),
                };
                let rough_cell = ks.gt(c(0.0));
                let ks_safe = select(&rough_cell, &ks, c(1.0));
                let [k_w, om_w, nu_t] = self.aupoix3(&nu, &speed, &d, &ks_safe);
                let aupoix = [k_w, om_w, &rho * &nu_t];
                // `turbulence3::wall_state`: a runaway of the Aupoix state (`nu_t,w / nu` from `ROUGH_RUNAWAY_FROM`: a cell far above the roughness) is replaced by the smooth state,
                // smoothstep up to `ROUGH_RUNAWAY_FULL`; from `d = ROUGH_LAW_FROM ks` the rough law of the wall takes over (smoothstep in `ln(d / ks)`, whole from `ROUGH_LAW_FULL ks`)
                let mix = |w: &A, a: &[A; 3], b: &[A; 3]| -> [A; 3] { std::array::from_fn(|e| &a[e] * (c(1.0) - w) + &b[e] * w) };
                let smoothstep = |x: &A| x * x * (c(3.0) - c(2.0) * x);
                let t = ((&nu_t / &nu - c(cpu3::ROUGH_RUNAWAY_FROM)) / c(cpu3::ROUGH_RUNAWAY_FULL - cpu3::ROUGH_RUNAWAY_FROM)).maximum(c(0.0)).minimum(c(1.0));
                let blended = mix(&smoothstep(&t), &aupoix, &smooth);
                let state = std::array::from_fn(|e| select(&t.gt(c(0.0)), &blended[e], &aupoix[e]));
                let x = ((&d / &ks_safe).ln() / c((cpu3::ROUGH_LAW_FULL / cpu3::ROUGH_LAW_FROM).ln()) - c(cpu3::ROUGH_LAW_FROM.ln() / (cpu3::ROUGH_LAW_FULL / cpu3::ROUGH_LAW_FROM).ln()))
                    .maximum(c(0.0))
                    .minimum(c(1.0));
                let w = smoothstep(&x);
                // the rough law at `d >= ks` only (the Newton bracket is positive there); the cells below take the Aupoix state whatever it returns
                let d_r = d.maximum(&ks_safe);
                let u_rough = self.u_tau_rough3(&nu, &speed, &d_r, &ks_safe);
                let rough = self.wall_state_at_u_tau3(&rho, &nu, &speed, &d_r, &u_rough);
                let blended = mix(&w, &state, &rough);
                let state: [A; 3] = std::array::from_fn(|e| select(&w.gt(c(0.0)), &blended[e], &state[e]));
                let pick = |r: &A, s: &A| select(&rough_cell, r, s);
                [pick(&state[0], &smooth[0]), pick(&state[1], &smooth[1]), pick(&state[2], &smooth[2])]
            }
        };
        // scattered back by a gather over the grid (`wall_pos`) and a select, not `zeros_on` + `put`: a host-side clear aborts the recording of the loop step (the replay
        // would re-trace and run the whole step eagerly every iteration: 25 ms of host time per iteration on the wedge)
        let pos = tg.wall_pos.as_ref().expect("wall cells have positions");
        Ok(std::array::from_fn(|e| select(&tg.wall_cell, state[e].take(pos), c(0.0))))
    }

    // -----------------------------------------------------------------------------------------------------------------
    // the update

    /// The scalars on the two sides of every face of `dir` (`TurbIn::side_phi`): the cells, the free-stream values in an `Inf` domain ghost, the wall ghost
    /// `2 phi_w - phi` of a no-slip face, a ghost of kind `Cell` the value of its cell.
    fn phi_sides3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, turb: &[A; N], wall: &[A; 3], dir: usize) -> ([A; N], [A; N]) {
        let (l, r) = vg.cell_sides3(turb, dir);
        let (wl, wr) = vg.cell_sides3(wall, dir);
        let (f, t) = (&vg.dir[dir], &tg.dir[dir]);
        let inf = model.inf();
        let side = |ph: &[A; N], wc: &[A; 3], s: usize| -> [A; N] {
            std::array::from_fn(|e| {
                let v = match model.wall_value(e, wc) {
                    Some(fv) => select(&f.wall[s], c(2.0) * &fv - &ph[e], &ph[e]),
                    None => ph[e].clone(),
                };
                select(&t.inf[s], c(inf[e]), v)
            })
        };
        (side(&l, &wl, 0), side(&r, &wr, 1))
    }

    /// Cell data of a model (`TurbIn::cell_in`) from the scalars `phi` and their gradients.
    fn cell_in3<const N: usize>(&self, dev: &TDev3<N>, phi: &[A; N], grad: &[[A; 3]; N]) -> CellIn3<N> {
        CellIn3 {
            rho: dev.rho.clone(),
            nu: &dev.cell.mu / &dev.rho,
            d: dev.dwall.clone(),
            phi: phi.clone(),
            grad: grad.clone(),
            s2: match &dev.law {
                Some(l) => select(&l.smooth.gt(c(0.5)), &l.s2, strain2_3(&dev.cell.grad)),
                None => strain2_3(&dev.cell.grad),
            },
            mu_t: dev.mu_t.clone(),
            a2: c(GAMMA) * &dev.pres / &dev.rho,
        }
    }

    /// Kernel 1 (`turbulence3::scalar_gradients`): the Green-Gauss gradient `(1 / V) sum_faces phi_f S_f`, `phi_f = (phi_c + phi_neighbour) / 2`, of every scalar of every
    /// fluid cell (zero in solid cells).
    pub(crate) fn scalar_gradients3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, dev: &TDev3<N>) -> [[A; 3]; N] {
        let n = [self.ni, self.nj, self.nk];
        let g = &self.geo;
        let mut acc: Vec<Option<A>> = vec![None; 3 * N];
        for dir in 0..3 {
            let (f, fg) = (&vg.dir[dir], &g.f[dir]);
            let (l, r) = self.phi_sides3(tg, vg, model, &dev.turb, &dev.wall, dir);
            let na: Vec3 = std::array::from_fn(|a| &fg.n[a] * &fg.area);
            for e in 0..N {
                let (lo, hi) = (pad_edge3(&dev.turb[e], dir, 1, 0), pad_edge3(&dev.turb[e], dir, 0, 1));
                // the face value seen from the cell below (through its upper face) and from the cell above (through its lower face)
                let from_below = select(&f.fc, c(0.5) * (&lo + &r[e]), c(0.0));
                let from_above = select(&f.fc, c(0.5) * (&hi + &l[e]), c(0.0));
                for a in 0..3 {
                    let term = (&from_below * &na[a]).slice(dir, 1..n[dir] + 1) - (&from_above * &na[a]).slice(dir, 0..n[dir]);
                    let q = 3 * e + a;
                    acc[q] = Some(match acc[q].take() {
                        None => term,
                        Some(x) => x + term,
                    });
                }
            }
        }
        let out: [[A; 3]; N] = std::array::from_fn(|e| std::array::from_fn(|a| select(&tg.fluid, acc[3 * e + a].take().expect("six faces") * &tg.inv_v, c(0.0))));
        self.staged3(out)
    }

    /// Kernel 2 (`turbulence3::blends`): `F1` and the cross diffusion `X` of every fluid cell (zero in solid cells).
    pub(crate) fn blends3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N]) -> Blend3 {
        let b = model.blend(&self.cell_in3(dev, &dev.turb, grad));
        let (f1, x) = self.staged3((select(&tg.fluid, &b.f1, c(0.0)), select(&tg.fluid, &b.x, c(0.0))));
        Blend3 { f1, x }
    }

    /// Kernel 3 (`turbulence3::face_data`): the scalar face data of every face of the three families (zero where the face carries no flux).
    pub(crate) fn face_data3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N], blend: &Blend3) -> [TFace3<N>; 3] {
        let g = &self.geo;
        let wall_mut = &dev.wall[2];
        let scal: [A; 3] = [dev.cell.mu.clone(), dev.mu_t.clone(), wall_mut.clone()];
        std::array::from_fn(|dir| {
            let (f, fg, t) = (&vg.dir[dir], &g.f[dir], &tg.dir[dir]);
            let (l, r) = self.phi_sides3(tg, vg, model, &dev.turb, &dev.wall, dir);
            let m = &dev.mass[dir] * &fg.area;
            let (sl, sr) = vg.cell_sides3(&scal, dir);
            let (mu_f, mut_f) = self.face_mu3(vg, dir, &sl, &sr);
            let (f1l, f1r) = vg.cell_sides3(&blend.f1, dir);
            // the gradient of a scalar across a symmetry plane: `R g = g - 2 (g.n) n` on the ghost side
            let reflect = |gr: &[A; 3], mask: &Array<bool>| -> [A; 3] {
                let dn = &gr[0] * &fg.n[0] + &gr[1] * &fg.n[1] + &gr[2] * &fg.n[2];
                std::array::from_fn(|a| select(mask, &gr[a] - c(2.0) * &dn * &fg.n[a], &gr[a]))
            };
            let (mut g_flux, mut g_cond) = (Vec::with_capacity(N), Vec::with_capacity(N));
            for e in 0..N {
                let [s1, s2] = model.sigmas(e);
                let sigma = c(0.5) * (&f1l * c(s1) + (c(1.0) - &f1l) * c(s2) + &f1r * c(s1) + (c(1.0) - &f1r) * c(s2));
                let coef = &mu_f + sigma * &mut_f;
                let (gl, gr) = vg.cell_sides3(&grad[e], dir);
                let (gl, gr) = (reflect(&gl, &t.sym[0]), reflect(&gr, &t.sym[1]));
                let gb: [A; 3] = std::array::from_fn(|a| c(0.5) * (&gl[a] + &gr[a]));
                let corr = (&r[e] - &l[e]) * &f.inv_d - (&gb[0] * &f.e[0] + &gb[1] * &f.e[1] + &gb[2] * &f.e[2]);
                let gn = (&gb[0] + &corr * &f.e[0]) * &fg.n[0] + (&gb[1] + &corr * &f.e[1]) * &fg.n[1] + (&gb[2] + &corr * &f.e[2]) * &fg.n[2];
                g_flux.push(select(&f.flux, &coef * &gn * &fg.area, c(0.0)));
                g_cond.push(select(&f.flux, &coef * &fg.area * &f.inv_d, c(0.0)));
            }
            let zero = |x: &A| select(&f.flux, x, c(0.0));
            let out = TFace3 {
                m: zero(&m),
                g: std::array::from_fn(|e| g_cond[e].clone()),
                flux: std::array::from_fn(|e| g_flux[e].clone()),
                l: std::array::from_fn(|e| zero(&l[e])),
                r: std::array::from_fn(|e| zero(&r[e])),
            };
            let (m, gg, flux, l, r) = self.staged3((out.m, out.g, out.flux, out.l, out.r));
            TFace3 { m, g: gg, flux, l, r }
        })
    }

    /// Kernel 4 (`turbulence3::cell_terms`): the residual `R = rho dphi/dt`, `diag0` and the line coefficients of every fluid cell (solid cells: zero and `d0 = 1`).
    pub(crate) fn cell_terms3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N], blend: &Blend3, tf: &[TFace3<N>; 3]) -> CellTerms3<N> {
        let n = [self.ni, self.nj, self.nk];
        let (sources, dest) = model.terms(&self.cell_in3(dev, &dev.turb, grad), blend);
        let mut rate: Vec<Option<A>> = vec![None; N];
        let blank = || -> [[Option<A>; N]; 3] { std::array::from_fn(|_| std::array::from_fn(|_| None)) };
        let (mut lo, mut up, mut dd) = (blank(), blank(), blank());
        for dir in 0..3 {
            let (f, t) = (&tf[dir], &tg.dir[dir]);
            // a neighbour that is a ghost, a solid cell or across a face without flux is not coupled; a ghost that follows its cell adds nothing to the diagonal
            let lower = t.coupled[0].slice(dir, 0..n[dir]);
            let upper = t.coupled[1].slice(dir, 1..n[dir] + 1);
            let lower_id = t.follows[0].slice(dir, 0..n[dir]);
            let upper_id = t.follows[1].slice(dir, 1..n[dir] + 1);
            let a_lo = f.m.slice(dir, 0..n[dir]).maximum(c(0.0));
            let a_up = (-f.m.slice(dir, 1..n[dir] + 1)).maximum(c(0.0));
            for e in 0..N {
                let (g_lo, g_up) = (f.g[e].slice(dir, 0..n[dir]), f.g[e].slice(dir, 1..n[dir] + 1));
                let term = &a_lo * (f.l[e].slice(dir, 0..n[dir]) - &dev.turb[e]) + &a_up * (f.r[e].slice(dir, 1..n[dir] + 1) - &dev.turb[e]) + f.flux[e].slice(dir, 1..n[dir] + 1)
                    - f.flux[e].slice(dir, 0..n[dir]);
                rate[e] = Some(match rate[e].take() {
                    None => term,
                    Some(x) => x + term,
                });
                let (c_lo, c_up) = (&a_lo + &g_lo, &a_up + &g_up);
                lo[dir][e] = Some(select(&lower, -&c_lo, c(0.0)));
                up[dir][e] = Some(select(&upper, -&c_up, c(0.0)));
                dd[dir][e] = Some(select(&lower_id, c(0.0), &c_lo) + select(&upper_id, c(0.0), &c_up));
            }
        }
        let rho_vol = &dev.rho * &tg.vol;
        let solid_to = |x: A, other: f64| select(&tg.fluid, x, c(other));
        let take = |o: &mut [[Option<A>; N]; 3]| -> [[A; N]; 3] { std::array::from_fn(|dir| std::array::from_fn(|e| solid_to(o[dir][e].take().expect("every coefficient is set"), 0.0))) };
        let r: [A; N] = std::array::from_fn(|e| solid_to(rate[e].take().expect("three directions") * &tg.inv_v + &sources[e], 0.0));
        let d0: [A; N] = std::array::from_fn(|e| solid_to(&rho_vol / &dev.dt + &rho_vol * &dest[e], 1.0));
        let (lo, dd, upc) = (take(&mut lo), take(&mut dd), take(&mut up));
        // evaluated in four groups (the residual and `diag0`, then the coefficients of each direction): the residual feeds the line solves and the norm, the coefficients
        // the solves, and a `Df32` cell term is expensive to evaluate twice
        let (r, d0) = self.staged3((r, d0));
        let per_dir: Vec<([A; N], [A; N], [A; N])> = (0..3).map(|d| self.staged3((lo[d].clone(), dd[d].clone(), upc[d].clone()))).collect();
        CellTerms3 {
            r,
            d0,
            lo: std::array::from_fn(|d| per_dir[d].0.clone()),
            dd: std::array::from_fn(|d| per_dir[d].1.clone()),
            up: std::array::from_fn(|d| per_dir[d].2.clone()),
        }
    }

    /// Kernel 5 (`turbulence3::solve_and_update`): the three-factor line solves (i, j, k; no k line on a wedge), the clipped update and the new eddy viscosity. Solid rows are the
    /// identity.
    pub(crate) fn solve_and_update3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N], ct: &CellTerms3<N>) -> TUpdate3<N> {
        let fluid = &tg.fluid;
        let mut x: [A; N] = std::array::from_fn(|e| select(fluid, &tg.vol * &ct.r[e], c(0.0)));
        for dir in 0..(if self.skip_k { 2 } else { 3 }) {
            let lo: [A; N] = std::array::from_fn(|e| if dir == 0 { ct.lo[0][e].clone() } else { &ct.lo[dir][e] / &ct.d0[e] });
            let up: [A; N] = std::array::from_fn(|e| if dir == 0 { ct.up[0][e].clone() } else { &ct.up[dir][e] / &ct.d0[e] });
            let d: [A; N] = std::array::from_fn(|e| select(fluid, if dir == 0 { &ct.d0[e] + &ct.dd[0][e] } else { c(1.0) + &ct.dd[dir][e] / &ct.d0[e] }, c(1.0)));
            let (lo, up) = (lo.map(|a| select(fluid, a, c(0.0))), up.map(|a| select(fluid, a, c(0.0))));
            x = tridiag3(dir, &lo, &d, &up, &x);
        }
        let turb: [A; N] = std::array::from_fn(|e| select(fluid, model.clip(e, &dev.turb[e], &(&dev.turb[e] + &x[e])), c(0.0)));
        // the smooth wall cells of a `law_strain` update take the cap of the model (the CPU `wall_cell`)
        let turb: [A; N] = match &dev.law {
            Some(l) => {
                let smooth = l.smooth.gt(c(0.5));
                std::array::from_fn(|e| select(&smooth, model.wall_cell(e, &turb[e], &l.yp, &l.u_tau, &l.nu), &turb[e]))
            }
            None => turb,
        };
        let mu_t = model.eddy_viscosity(&self.cell_in3(dev, &turb, grad));
        // a laminar cell (prescribed transition) has no eddy viscosity, hence no production (`turbulence3::solve_and_update`)
        let mu_t = match &dev.gamma {
            Some(g) => mu_t * g,
            None => mu_t,
        };
        let mu_t = select(fluid, mu_t, c(0.0));
        let n_active = c(tg.n_active as f64);
        let rnorm: [A; N] = std::array::from_fn(|e| (select(fluid, &ct.r[e] * &ct.r[e], c(0.0)).sum() / n_active).sqrt());
        TUpdate3 { turb, mu_t, rnorm }
    }

    /// The law of the wall at the smooth wall cells (`TurbIn::is_smooth_wall` and `wall_law`): `u_tau` of the Newton inversion, `y+`, `strain_law^2` and the mask
    /// (`wall[1] > 0` and `ks == 0` among the fluid cells with a no-slip face), computed on the gathered wall cells and put back on the grid. `None` without `law_strain` or
    /// without wall cells.
    pub(crate) fn wall_law3<const N: usize>(&self, tg: &TGeo3, dev: &TDev3<N>) -> Option<WallLaw3> {
        if !dev.law_strain {
            return None;
        }
        let (idx, pos) = (tg.wall_idx.as_ref()?, tg.wall_pos.as_ref()?);
        let at = |a: &A| a.take(idx);
        let (rho, mu, speed, d, w1) = (at(&dev.rho), at(&dev.cell.mu), at(&dev.speed), at(&dev.dwall), at(&dev.wall[1]));
        let nu = match tg.iso {
            None => &mu / &rho,
            Some(i) => c(i.mu_w * i.t_w) / (c(GAMMA) * at(&dev.pres)),
        };
        let u_tau = self.u_tau3(&nu, &speed, &d);
        let yp = &d * &u_tau / &nu;
        let (_, dup) = law3(&yp);
        let strain = &u_tau * &u_tau / &nu * &dup;
        let counted = tg.wall_counted.as_ref()?;
        let smooth = match &dev.ks {
            Some(ks) => w1.gt(c(0.0)) & at(ks).eq(c(0.0)) & counted,
            None => w1.gt(c(0.0)) & counted,
        };
        // a laminar cell of a prescribed transition takes neither the strain of the law nor its cap
        let smooth = match &dev.gamma {
            Some(g) => smooth & at(g).ge(c(0.5)),
            None => smooth,
        };
        let (smooth, s2, yp, u_tau, nu) = self.staged3((select(&smooth, c(1.0), c(0.0)), &strain * &strain, yp, u_tau, nu));
        let full = |a: &A| select(&tg.wall_cell, a.take(pos), c(0.0));
        let (smooth, s2, yp, u_tau, nu) = self.staged3((full(&smooth), full(&s2), full(&yp), full(&u_tau), full(&nu)));
        Some(WallLaw3 { smooth, s2, yp, u_tau, nu })
    }

    /// `dev` with its [`WallLaw3`] filled.
    fn with_law3<const N: usize>(&self, tg: &TGeo3, dev: &TDev3<N>) -> TDev3<N> {
        TDev3 {
            rho: dev.rho.clone(),
            pres: dev.pres.clone(),
            cell: VCell3 { grad: dev.cell.grad.clone(), mu: dev.cell.mu.clone() },
            mu_t: dev.mu_t.clone(),
            wall: dev.wall.clone(),
            dwall: dev.dwall.clone(),
            mass: dev.mass.clone(),
            dt: dev.dt.clone(),
            turb: dev.turb.clone(),
            speed: dev.speed.clone(),
            ks: dev.ks.clone(),
            gamma: dev.gamma.clone(),
            law_strain: dev.law_strain,
            law: self.wall_law3(tg, dev),
        }
    }

    /// One turbulence update from explicit device inputs (`turbulence3::update`): the law of the wall at the smooth wall cells, gradients, blends, face data, cell terms,
    /// solves and update.
    pub(crate) fn turbulence_update3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, dev: &TDev3<N>) -> TUpdate3<N> {
        let dev = &self.with_law3(tg, dev);
        let grad = self.scalar_gradients3(tg, vg, model, dev);
        let blend = self.blends3(tg, model, dev, &grad);
        let tf = self.face_data3(tg, vg, model, dev, &grad, &blend);
        let ct = self.cell_terms3(tg, model, dev, &grad, &blend, &tf);
        self.solve_and_update3(tg, model, dev, &grad, &ct)
    }

    // -----------------------------------------------------------------------------------------------------------------
    // host probe

    /// Uploads the arrays of the CPU `TurbIn` (the padded host primitives reduced to the cells; `dwall` clamped to a finite value, a non-finite primitive of a solid cell
    /// replaced by 1) as the device inputs of the update.
    fn upload_turb3<const N: usize>(&self, tg: &TGeo3, cx: &cpu3::TurbIn<N>) -> Result<(TDev3<N>, Rec3)> {
        let (ni, nj, nk) = (self.ni, self.nj, self.nk);
        let nc = ni * nj * nk;
        let shape = [ni, nj, nk];
        let ctx = &self.ctx;
        let fin = |x: f64| if x.is_finite() { x } else { 1.0 };
        let p: Rec3 = {
            let mut v: [Vec<f64>; 5] = std::array::from_fn(|_| Vec::with_capacity(nc));
            for c in 0..nc {
                let w = &cx.w[crate::solver::solver3::pidx3(ni, nj, nk, (c % ni) as isize, ((c / ni) % nj) as isize, (c / (ni * nj)) as isize)];
                for q in 0..5 {
                    v[q].push(if cx.solid[c] { fin(w[q]) } else { w[q] });
                }
            }
            let mut a = Vec::with_capacity(5);
            for col in &v {
                a.push(up(ctx, col, shape)?);
            }
            a.try_into().unwrap_or_else(|_| unreachable!("five components"))
        };
        let per_cell = |f: &dyn Fn(usize) -> f64| up(ctx, &(0..nc).map(f).collect::<Vec<_>>(), shape);
        let grad: Grad12 = {
            let mut a = Vec::with_capacity(12);
            for q in 0..12 {
                a.push(per_cell(&|c| cx.grad[c][q])?);
            }
            a.try_into().unwrap_or_else(|_| unreachable!("twelve components"))
        };
        let mass = |dir: usize| -> Result<A> {
            let fl = [cx.fi, cx.fj, cx.fk][dir];
            up(ctx, &fl.iter().map(|f| f[0]).collect::<Vec<_>>(), cv3::face_shape(cx.grid, dir))
        };
        let dev = TDev3 {
            rho: p[0].clone(),
            pres: p[4].clone(),
            cell: VCell3 { grad, mu: per_cell(&|c| cx.mu[c])? },
            mu_t: per_cell(&|c| cx.mu_t[c])?,
            wall: [per_cell(&|c| cx.wall[c][0])?, per_cell(&|c| cx.wall[c][1])?, per_cell(&|c| cx.wall[c][2])?],
            dwall: per_cell(&|c| cx.dwall[c].min(DWALL_MAX3))?,
            mass: [mass(0)?, mass(1)?, mass(2)?],
            dt: per_cell(&|c| cx.dt[c])?,
            turb: {
                let mut a = Vec::with_capacity(N);
                for e in 0..N {
                    a.push(per_cell(&|c| cx.turb[c][e])?);
                }
                a.try_into().unwrap_or_else(|_| unreachable!("N scalars"))
            },
            speed: self.wall_speed_grid3(tg, &p)?,
            ks: if cx.ks.is_empty() { None } else { Some(per_cell(&|c| cx.ks[c])?) },
            gamma: if cx.gamma.is_empty() { None } else { Some(per_cell(&|c| cx.gamma[c])?) },
            law_strain: cx.law_strain,
            law: None,
        };
        Ok((dev, p))
    }

    /// The host geometry of the turbulence kernels of the grid of `cx` (`sym`: the symmetry sides of the domain box).
    fn geometry_turb3<const N: usize>(&self, cx: &cpu3::TurbIn<N>, sym: &cv3::SymSides) -> Result<(VGeo3, TGeo3)> {
        if (cx.grid.ni, cx.grid.nj, cx.grid.nk) != (self.ni, self.nj, self.nk) {
            return Err(luma::LumaError::Unsupported("the grid of the turbulence inputs differs from the grid of the solver".into()));
        }
        let visc = crate::solver::sst::Viscous { re_c: 1.0, sutherland: 0.368, turbulence: crate::solver::sst::Turbulence::Sst, wall_i_start: 0, roughness: 0.0 };
        let vg = VGeo3::new(&self.ctx, cx.grid, cx.solid, sym, visc, cx.iso)?;
        let tg = TGeo3::new(&self.ctx, cx.grid, cx.solid, sym, cx.bc, &vg, cx.law_i_walls)?;
        Ok((vg, tg))
    }

    /// Runs every stage of the update on the host arrays of the CPU `TurbIn` (`sym` the symmetry sides of the domain box; `cx.ks` the roughness per cell, empty: all smooth; `cx.law_strain`)
    /// and returns every intermediate, downloaded in the layouts of the CPU functions: the wall state of the inputs `w`, `mu`, `dwall`, `ks`, then the stages 2 to 5 from the
    /// `cx.wall` given (the stages chain on the device: the gradients of the stage 1 feed the blends and so on). The kernel-level comparison with `bowshock_cfd::solver::turbulence3`.
    pub fn turbulence_probe3<M: TurbModel3<N>, const N: usize>(&self, model: &M, cx: &cpu3::TurbIn<N>, sym: &cv3::SymSides) -> Result<TurbProbe<N>> {
        let (vg, tg) = self.geometry_turb3(cx, sym)?;
        let (dev, p) = self.upload_turb3(&tg, cx)?;
        let nc = self.ni * self.nj * self.nk;
        let wall_out = self.wall_state_pass3(&tg, &p, &dev.cell.mu, &dev.dwall, dev.ks.as_ref(), dev.gamma.as_ref())?;
        let dev = self.with_law3(&tg, &dev);
        let dev = &dev;
        let grad = self.scalar_gradients3(&tg, &vg, model, dev);
        let blend = self.blends3(&tg, model, dev, &grad);
        let tf = self.face_data3(&tg, &vg, model, dev, &grad, &blend);
        let ct = self.cell_terms3(&tg, model, dev, &grad, &blend, &tf);
        let upd = self.solve_and_update3(&tg, model, dev, &grad, &ct);
        let down = |a: &[A]| -> Result<Vec<Vec<f64>>> { a.iter().map(to_f64).collect() };
        let wall_cols = down(&wall_out)?;
        let grad_cols: Vec<Vec<f64>> = grad.iter().flat_map(|g| g.iter()).map(to_f64).collect::<Result<_>>()?;
        let (f1, x) = (to_f64(&blend.f1)?, to_f64(&blend.x)?);
        let faces: [Vec<cpu3::TFace<N>>; 3] = {
            let one = |t: &TFace3<N>| -> Result<Vec<cpu3::TFace<N>>> {
                let m = to_f64(&t.m)?;
                let (g, fl, l, r) = (down(&t.g)?, down(&t.flux)?, down(&t.l)?, down(&t.r)?);
                Ok((0..m.len())
                    .map(|q| cpu3::TFace { m: m[q], g: std::array::from_fn(|e| g[e][q]), flux: std::array::from_fn(|e| fl[e][q]), l: std::array::from_fn(|e| l[e][q]), r: std::array::from_fn(|e| r[e][q]) })
                    .collect())
            };
            [one(&tf[0])?, one(&tf[1])?, one(&tf[2])?]
        };
        let (r, d0) = (down(&ct.r)?, down(&ct.d0)?);
        let fam = |a: &[[A; N]; 3]| -> Result<Vec<Vec<Vec<f64>>>> { a.iter().map(|d| down(d)).collect() };
        let (lo, dd, upc) = (fam(&ct.lo)?, fam(&ct.dd)?, fam(&ct.up)?);
        let terms = (0..nc)
            .map(|c| cpu3::CellTerms {
                r: std::array::from_fn(|e| r[e][c]),
                d0: std::array::from_fn(|e| d0[e][c]),
                lo: std::array::from_fn(|d| std::array::from_fn(|e| lo[d][e][c])),
                dd: std::array::from_fn(|d| std::array::from_fn(|e| dd[d][e][c])),
                up: std::array::from_fn(|d| std::array::from_fn(|e| upc[d][e][c])),
            })
            .collect();
        let (turb, mu_t, rnorm) = (down(&upd.turb)?, to_f64(&upd.mu_t)?, down(&upd.rnorm)?);
        Ok(TurbProbe {
            wall: (0..nc).map(|c| [wall_cols[0][c], wall_cols[1][c], wall_cols[2][c]]).collect(),
            tg: (0..nc).map(|c| std::array::from_fn(|e| std::array::from_fn(|a| grad_cols[3 * e + a][c]))).collect(),
            blend: (0..nc).map(|c| cpu3::Blend { f1: f1[c], x: x[c] }).collect(),
            faces,
            terms,
            update: cpu3::Update { turb: (0..nc).map(|c| std::array::from_fn(|e| turb[e][c])).collect(), mu_t, rnorm: std::array::from_fn(|e| rnorm[e][0]) },
        })
    }

    /// Kernel launches and GPU time of the wall state pass and of one full turbulence update (stages 1 to 5, the three-factor line solves included) on the inputs of
    /// the CPU `TurbIn`: the device inputs are uploaded first, then each part is run once to compile, both run for half a second to bring the GPU to its working clock, and then `reps` times under the profiler; the run of the least GPU time is
    /// returned (the GPU is shared: a run can be slowed by other work). `(wall pass, update)`.
    pub fn turbulence_profile3<M: TurbModel3<N>, const N: usize>(&self, model: &M, cx: &cpu3::TurbIn<N>, sym: &cv3::SymSides, reps: usize) -> Result<(luma::Profile, luma::Profile)> {
        let (vg, tg) = self.geometry_turb3(cx, sym)?;
        let (dev, p) = self.upload_turb3(&tg, cx)?;
        let wall_run = || -> Result<()> {
            self.wall_state_pass3(&tg, &p, &dev.cell.mu, &dev.dwall, dev.ks.as_ref(), dev.gamma.as_ref())?.eval()?;
            self.ctx.sync()
        };
        let update_run = || -> Result<()> {
            let u = self.turbulence_update3(&tg, &vg, model, &dev);
            (u.turb.clone(), u.mu_t.clone(), u.rnorm.clone()).eval()?;
            self.ctx.sync()
        };
        wall_run()?;
        update_run()?;
        // the GPU idles at a low clock: half a second of the update before anything is measured
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs_f64() < 0.5 {
            update_run()?;
            wall_run()?;
        }
        let ctx = self.ctx.clone();
        let best = |run: &dyn Fn() -> Result<()>| -> Result<luma::Profile> {
            let mut best: Option<luma::Profile> = None;
            for _ in 0..reps.max(1) {
                let (out, profile) = ctx.profile(run)?;
                out?;
                if best.as_ref().is_none_or(|b| profile.total() < b.total()) {
                    best = Some(profile);
                }
            }
            Ok(best.expect("at least one run"))
        };
        Ok((best(&wall_run)?, best(&update_run)?))
    }
}

/// The wall distance is clamped to this value on upload (`walldist3` returns `inf` in solid cells and without a wall; `d^2` must stay finite in f32).
const DWALL_MAX3: f64 = 1e10;

/// Every stage of a turbulence update, downloaded to f64 in the layouts of the CPU `bowshock_cfd::solver::turbulence3` functions (`LazySolver3::turbulence_probe3`).
pub struct TurbProbe<const N: usize> {
    /// `wall_state_pass`: `[k_w, omega_w, mu_t,w]` per cell (zero without a no-slip face).
    pub wall: Vec<[f64; 3]>,
    /// `scalar_gradients`.
    pub tg: Vec<cpu3::SGrad<N>>,
    /// `blends`.
    pub blend: Vec<cpu3::Blend>,
    /// `face_data`.
    pub faces: [Vec<cpu3::TFace<N>>; 3],
    /// `cell_terms`.
    pub terms: Vec<cpu3::CellTerms<N>>,
    /// `solve_and_update`.
    pub update: cpu3::Update<N>,
}
