/// `S^2 = 2 S_ij S_ij - 2/3 div^2` of the gradient record of the cell pass (`turbulence::strain2`).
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

/// The wall value of `k` and the cap of `k` in a wall-adjacent cell (`turbulence::k_wall`): `u_tau^2 / sqrt(beta*) y+^4 / (y+^4 + Y_K^4)`.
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

/// `(U+, dU+/dy+)` of the law of the wall of the wall treatment (`turbulence::{law_uplus, law_duplus}`): Reichardt's law times `1 + b(y+)`, `b` the Gaussian correction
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

/// One Newton step `u <- max(u - (u U+(y+) - U) / (U+ + y+ dU+/dy+), u / 2)` of the inversion of the law of the wall [`law3`] (`turbulence::u_tau_law`).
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
    /// Isothermal wall condition (`None`: adiabatic) of the viscous geometry: the law of the wall takes the density and viscosity at the wall temperature (`turbulence::wall_props`).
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
                    // the faces of the law class: the `j` and `k` families, the `i` faces only with `law_i_walls` (`turbulence::wall_speed`)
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
    /// Speed of the cell tangential to its no-slip faces (`turbulence::wall_speed`; zero at the cells without one): the speed of the law of the wall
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
