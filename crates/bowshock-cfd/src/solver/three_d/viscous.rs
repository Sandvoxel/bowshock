//! Viscous terms of the 3D compressible Navier-Stokes equations on a [`Grid3`], Cartesian counterpart of [`bowshock_cfd::solver::axisymmetric::viscous`]; units as in 2D (`rho_inf = c_inf = 1`, lengths in nose diameters).
//! Passes: [`cell_pass`] (`mu(T)`, gradient [`Grad3`]), [`face_pass`] (flux `Fv.n`), [`add_viscous_residual`]; [`face_cells`] classifies walls, boundaries and ghosts (mirror image in the face plane; [`SymSides`] reflect the gradient).

use crate::solver::sst::{IsoWall, Viscous, PRANDTL, PRANDTL_T};
use crate::solver::three_d::gas::{Cons3, Prim3, GAMMA};
use crate::solver::three_d::grid::{Face3, Grid3, Part, PART_DEAD, PART_FLUID};
use crate::solver::three_d::solver::pidx3;
use rayon::prelude::*;

/// Cell gradient `[u_x u_y u_z, v_x v_y v_z, w_x w_y w_z, T_x T_y T_z]`: `grad[3 m + d] = d phi_m / d x_d` of `phi = (u, v, w, T)`.
pub type Grad3 = [f64; 12];

/// Static temperature `gamma p / rho` of a primitive state.
#[inline]
pub fn temperature3(w: &Prim3) -> f64 {
    GAMMA * w[4] / w[0]
}

/// Ghost state across a no-slip adiabatic wall: `(rho, -u, -v, -w, p)` (zero normal pressure and temperature gradient).
#[inline]
pub fn wall_ghost3(w: &Prim3) -> Prim3 {
    [w[0], -w[1], -w[2], -w[3], w[4]]
}

/// Ghost of the viscous kernels across a no-slip wall: the adiabatic [`wall_ghost3`] for `iso == None`, else temperature `T_g = 2 T_w - T` at the density of its cell.
/// The pressure `p_g = rho T_g / gamma` only carries `T_g` (negative for a cell hotter than `2 T_w`); inviscid fluxes and the implicit Jacobian keep the adiabatic ghost.
#[inline]
pub fn wall_ghost_thermal3(w: &Prim3, iso: Option<IsoWall>) -> Prim3 {
    match iso {
        None => wall_ghost3(w),
        Some(i) => [w[0], -w[1], -w[2], -w[3], 2.0 * i.t_w * w[0] / GAMMA - w[4]],
    }
}

/// `(u, v, w, T)` of a primitive state.
#[inline]
pub fn phi3(w: &Prim3) -> [f64; 4] {
    [w[1], w[2], w[3], temperature3(w)]
}

/// Number of faces per index of a family: `[ni + 1, nj, nk]` (i-faces), `[ni, nj + 1, nk]`, `[ni, nj, nk + 1]`; the faces are stored `(k * n1 + j) * n0 + i`.
#[inline]
pub fn face_shape(grid: &Grid3, dir: usize) -> [usize; 3] {
    [grid.ni + (dir == 0) as usize, grid.nj + (dir == 1) as usize, grid.nk + (dir == 2) as usize]
}

/// Index and geometry of face `(i, j, k)` of the family `dir` (0: i-faces, 1: j-faces, 2: k-faces).
#[inline]
pub fn face_of(grid: &Grid3, dir: usize, i: usize, j: usize, k: usize) -> (usize, &Face3) {
    let [n0, n1, _] = face_shape(grid, dir);
    let q = (k * n1 + j) * n0 + i;
    (
        q,
        match dir {
            0 => &grid.iface[q],
            1 => &grid.jface[q],
            _ => &grid.kface[q],
        },
    )
}

/// What a side of a face is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SideKind {
    /// A fluid cell.
    Cell,
    /// A ghost of the padded primitive array `w` across a domain boundary.
    Domain,
    /// The solid side of a fluid/solid face: the no-slip wall ghost of the fluid cell ([`wall_ghost3`]).
    Wall,
    /// The exit of a motor jet: the solid `Part::Jet` cell behind the face holds the jet state, the ghost of the face ([`is_jet_cell`]).
    /// Its viscosity, eddy viscosity and gradient are those the solver stored in that cell; not a no-slip wall.
    Jet,
}

/// The two sides of a face (`l`: lower index, `r`: upper index) as indices: the fluid cell of each side (for a ghost: the adjacent fluid cell), its kind and
/// the index into the padded array `w` of the state it is made of (the cell, the domain ghost, or the fluid cell a wall ghost mirrors).
#[derive(Clone, Copy, Debug)]
pub struct FaceCells {
    pub cell: [usize; 2],
    pub kind: [SideKind; 2],
    pub pad: [usize; 2],
}

impl FaceCells {
    /// Is the face a no-slip wall (a fluid/solid face)?
    #[inline]
    pub fn noslip(&self) -> bool {
        self.kind[0] == SideKind::Wall || self.kind[1] == SideKind::Wall
    }
}

/// Is cell `c` a `Part::Jet` cell, the exit of a motor jet? It is solid (never updated) and holds the jet state, but is no wall: no reflection or no-slip ghost is built
/// at its faces. See [`SideKind::Jet`].
#[inline]
pub fn is_jet_cell(grid: &Grid3, c: usize) -> bool {
    let p = grid.part[c];
    p != PART_FLUID && p != PART_DEAD && grid.parts[usize::from(p) - 1] == Part::Jet
}

/// Sides of face `(i, j, k)` of family `dir`; `None` for a face without flux: `area == 0`, between two solid cells, or on the boundary in front of a solid cell.
/// A `j = 0` boundary face inside a run of [`Grid3::wall_j0`] is a no-slip wall (ghost side `Wall`).
pub fn face_cells(grid: &Grid3, solid: &[bool], dir: usize, i: usize, j: usize, k: usize) -> Option<FaceCells> {
    let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
    let (_, face) = face_of(grid, dir, i, j, k);
    if face.area == 0.0 {
        return None;
    }
    let c = [i, j, k];
    let n = [ni, nj, nk];
    let idx = c[dir];
    let hi = (idx < n[dir]).then(|| grid.cell(i, j, k));
    let lo = (idx > 0).then(|| {
        let mut l = c;
        l[dir] -= 1;
        grid.cell(l[0], l[1], l[2])
    });
    let hi_p = pidx3(ni, nj, nk, i as isize, j as isize, k as isize);
    let mut l = [i as isize, j as isize, k as isize];
    l[dir] -= 1;
    let lo_p = pidx3(ni, nj, nk, l[0], l[1], l[2]);
    use SideKind::{Cell, Domain, Jet, Wall};
    match (lo, hi) {
        (Some(a), Some(b)) => match (solid[a], solid[b]) {
            (true, true) => None,
            (true, false) if is_jet_cell(grid, a) => Some(FaceCells { cell: [a, b], kind: [Jet, Cell], pad: [lo_p, hi_p] }),
            (false, true) if is_jet_cell(grid, b) => Some(FaceCells { cell: [a, b], kind: [Cell, Jet], pad: [lo_p, hi_p] }),
            (true, false) => Some(FaceCells { cell: [b, b], kind: [Wall, Cell], pad: [hi_p, hi_p] }),
            (false, true) => Some(FaceCells { cell: [a, a], kind: [Cell, Wall], pad: [lo_p, lo_p] }),
            (false, false) => Some(FaceCells { cell: [a, b], kind: [Cell, Cell], pad: [lo_p, hi_p] }),
        },
        (None, Some(b)) if solid[b] => None,
        (None, Some(b)) if dir == 1 && grid.wall_j0.iter().any(|(r, _)| r.contains(&i)) => {
            Some(FaceCells { cell: [b, b], kind: [Wall, Cell], pad: [hi_p, hi_p] })
        }
        (None, Some(b)) => Some(FaceCells { cell: [b, b], kind: [Domain, Cell], pad: [lo_p, hi_p] }),
        (Some(a), None) => (!solid[a]).then_some(FaceCells { cell: [a, a], kind: [Cell, Domain], pad: [lo_p, hi_p] }),
        (None, None) => None,
    }
}

/// One side of a face: its primitive state, the fluid cell it belongs to (for a ghost: the adjacent fluid cell) and whether it is a ghost.
#[derive(Clone, Copy, Debug)]
pub struct Side3 {
    pub w: Prim3,
    pub cell: usize,
    pub ghost: bool,
}

/// The two sides of a face with their states and whether the face is a no-slip wall.
#[derive(Clone, Copy, Debug)]
pub struct FaceSides3 {
    pub l: Side3,
    pub r: Side3,
    pub noslip: bool,
}

/// States of the two sides of face `(i, j, k)` of family `dir` (see [`face_cells`]); `w` is the padded primitive array of `Solver3`, `iso` the isothermal wall
/// condition (`None`: adiabatic; see [`wall_ghost_thermal3`]).
pub fn face_sides3(grid: &Grid3, solid: &[bool], w: &[Prim3], iso: Option<IsoWall>, dir: usize, i: usize, j: usize, k: usize) -> Option<FaceSides3> {
    let fc = face_cells(grid, solid, dir, i, j, k)?;
    let side = |s: usize| {
        let st = w[fc.pad[s]];
        Side3 { w: if fc.kind[s] == SideKind::Wall { wall_ghost_thermal3(&st, iso) } else { st }, cell: fc.cell[s], ghost: fc.kind[s] != SideKind::Cell }
    };
    Some(FaceSides3 { l: side(0), r: side(1), noslip: fc.noslip() })
}

/// Geometry of the compact gradient of one face: unit vector `e` from the lower to the upper side, their distance `d`, the no-slip flag and the symmetry-reflection flag.
/// `d == 0` marks a face that carries no flux (see [`face_cells`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FaceDir3 {
    pub e: [f64; 3],
    pub d: f64,
    pub noslip: bool,
    pub sym: bool,
}

impl FaceDir3 {
    pub const NONE: FaceDir3 = FaceDir3 { e: [0.0; 3], d: 0.0, noslip: false, sym: false };
}

/// Which of the six sides of the domain box `[i = 0, i = ni, j = 0, j = nj, k = 0, k = nk]` are symmetry planes (ghost = reflection, `gas::reflect3`).
/// A ghost there carries the reflected gradient of its cell; any other ghost carries the gradient of its cell.
pub type SymSides = [bool; 6];

/// [`FaceDir3`] of every face of the three families (layouts of `Grid3::{iface, jface, kface}`).
#[derive(Clone, Debug)]
pub struct FaceDirs3 {
    pub i: Vec<FaceDir3>,
    pub j: Vec<FaceDir3>,
    pub k: Vec<FaceDir3>,
}

impl FaceDirs3 {
    /// The family `dir` (0: i, 1: j, 2: k).
    #[inline]
    pub fn family(&self, dir: usize) -> &[FaceDir3] {
        match dir {
            0 => &self.i,
            1 => &self.j,
            _ => &self.k,
        }
    }
}

/// Apply `f(i, j, k, q)` to every face `(i, j, k)` (flat index `q`) of family `dir` into `out`, in parallel over the `k` planes.
pub(crate) fn map_faces<T: Send>(grid: &Grid3, dir: usize, out: &mut [T], f: impl Fn(usize, usize, usize, usize) -> T + Sync) {
    let [nfi, nfj, _] = face_shape(grid, dir);
    let plane = nfi * nfj;
    out.par_chunks_mut(plane).enumerate().for_each(|(k, po)| {
        for j in 0..nfj {
            for i in 0..nfi {
                po[j * nfi + i] = f(i, j, k, k * plane + j * nfi + i);
            }
        }
    });
}

/// Geometry of the compact face gradients of all faces, once per grid; a ghost takes the mirror image of its cell centre in the face plane, so `e` is the normal on a wall or boundary face.
pub fn face_dirs(grid: &Grid3, solid: &[bool], sym: &SymSides) -> FaceDirs3 {
    let family = |dir: usize| {
        let [n0, n1, n2] = face_shape(grid, dir);
        let mut v = vec![FaceDir3::NONE; n0 * n1 * n2];
        map_faces(grid, dir, &mut v, |i, j, k, _| {
            let Some(fc) = face_cells(grid, solid, dir, i, j, k) else { return FaceDir3::NONE };
            let (_, face) = face_of(grid, dir, i, j, k);
            let pos = |s: usize| {
                // the ghost of a jet face is the jet cell's state, placed (as a wall ghost) at the mirror image of the centre of the fluid cell
                let x = grid.xc[if fc.kind[s] == SideKind::Jet { fc.cell[1 - s] } else { fc.cell[s] }];
                if fc.kind[s] == SideKind::Cell {
                    x
                } else {
                    let h = (x[0] - face.c[0]) * face.n[0] + (x[1] - face.c[1]) * face.n[1] + (x[2] - face.c[2]) * face.n[2];
                    [x[0] - 2.0 * h * face.n[0], x[1] - 2.0 * h * face.n[1], x[2] - 2.0 * h * face.n[2]]
                }
            };
            let (pl, pr) = (pos(0), pos(1));
            let d = [pr[0] - pl[0], pr[1] - pl[1], pr[2] - pl[2]];
            let dd = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if dd == 0.0 {
                return FaceDir3::NONE;
            }
            let n = [grid.ni, grid.nj, grid.nk][dir];
            let idx = [i, j, k][dir];
            let on_sym = ((idx == 0 && sym[2 * dir]) || (idx == n && sym[2 * dir + 1])) && !fc.noslip();
            FaceDir3 { e: [d[0] / dd, d[1] / dd, d[2] / dd], d: dd, noslip: fc.noslip(), sym: on_sym }
        });
        v
    };
    FaceDirs3 { i: family(0), j: family(1), k: family(2) }
}

/// Pass 1: viscosity and Green-Gauss gradient of `(u, v, w, T)` of every fluid cell (zero in solid cells). The neighbour across a no-slip wall is the wall
/// ghost, so the face value of the velocity there is 0; a face without flux (zero area) adds nothing.
#[allow(clippy::too_many_arguments)]
pub fn cell_pass(v: &Viscous, grid: &Grid3, solid: &[bool], w: &[Prim3], iso: Option<IsoWall>, grad: &mut [Grad3], mu: &mut [f64]) {
    let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
    let plane = ni * nj;
    grad.par_chunks_mut(plane).zip(mu.par_chunks_mut(plane)).enumerate().for_each(|(k, (gpl, mpl))| {
        for j in 0..nj {
            for i in 0..ni {
                let c = grid.cell(i, j, k);
                if solid[c] {
                    gpl[j * ni + i] = [0.0; 12];
                    mpl[j * ni + i] = 0.0;
                    continue;
                }
                let wc = &w[pidx3(ni, nj, nk, i as isize, j as isize, k as isize)];
                mpl[j * ni + i] = v.mu(temperature3(wc));
                let pc = phi3(wc);
                let mut g = [0.0; 12];
                for dir in 0..3 {
                    for hi in [false, true] {
                        let mut f = [i, j, k];
                        f[dir] += hi as usize;
                        let (_, face) = face_of(grid, dir, f[0], f[1], f[2]);
                        let Some(s) = face_sides3(grid, solid, w, iso, dir, f[0], f[1], f[2]) else { continue };
                        let pn = phi3(&if hi { s.r.w } else { s.l.w });
                        let sign = if hi { 1.0 } else { -1.0 };
                        for m in 0..4 {
                            let pf = 0.5 * (pc[m] + pn[m]);
                            for a in 0..3 {
                                g[3 * m + a] += sign * pf * face.n[a] * face.area;
                            }
                        }
                    }
                }
                let inv_v = 1.0 / grid.vol[c];
                for x in g.iter_mut() {
                    *x *= inv_v;
                }
                gpl[j * ni + i] = g;
            }
        }
    });
}

/// Face viscosity and eddy viscosity: mean of the two sides, a ghost taking its cell's values; across a no-slip face the face eddy viscosity is `mu_t,w = wall[cell][2]` (0 when `wall` is empty).
/// Across an isothermal wall (`iso`) the face viscosity is `mu(T_w)`.
#[inline]
pub fn face_mu3(mu: &[f64], mu_t: &[f64], wall: &[[f64; 3]], iso: Option<IsoWall>, sides: &FaceSides3) -> (f64, f64) {
    face_mu_cells(mu, mu_t, wall, iso, [sides.l.cell, sides.r.cell], [sides.l.ghost, sides.r.ghost], sides.noslip)
}

/// [`face_mu3`] from the fluid cells of the two sides (`cell`, for a ghost the adjacent fluid cell) and their ghost flags.
#[inline]
pub fn face_mu_cells(mu: &[f64], mu_t: &[f64], wall: &[[f64; 3]], iso: Option<IsoWall>, cell: [usize; 2], ghost: [bool; 2], noslip: bool) -> (f64, f64) {
    let mut_side = |s: usize| {
        let c = cell[s];
        if ghost[s] && noslip {
            if wall.is_empty() {
                -mu_t[c]
            } else {
                2.0 * wall[c][2] - mu_t[c]
            }
        } else {
            mu_t[c]
        }
    };
    let mu_side = |s: usize| match iso {
        Some(i) if ghost[s] && noslip => 2.0 * i.mu_w - mu[cell[s]],
        _ => mu[cell[s]],
    };
    (0.5 * (mu_side(0) + mu_side(1)), 0.5 * (mut_side(0) + mut_side(1)))
}

/// The gradient record of the mirror image of the field about the plane with unit normal `n`: the field `phi_g(x) = R phi(R x)` of a symmetry-plane ghost
/// (`R = I - 2 n n^T`, the velocity vector reflected, the scalars copied) has the gradient `R G R` (velocity) and `R grad T` (temperature).
#[inline]
pub fn reflect_grad(g: &Grad3, n: [f64; 3]) -> Grad3 {
    let r = |a: usize, b: usize| (a == b) as usize as f64 - 2.0 * n[a] * n[b];
    let mut out = [0.0; 12];
    for a in 0..3 {
        for b in 0..3 {
            for c in 0..3 {
                for d in 0..3 {
                    out[3 * a + b] += r(a, c) * g[3 * c + d] * r(d, b);
                }
            }
        }
        for c in 0..3 {
            out[9 + a] += r(a, c) * g[9 + c];
        }
    }
    out
}

/// Face gradient of `(u, v, w, T)`: `g_f = gbar + ((phi_R - phi_L) / d - gbar.e) e`, `gbar` the mean of the two side gradients.
/// Across a symmetry plane (`dir.sym`, normal `n`) the ghost carries the reflected gradient ([`reflect_grad`]), which removes the spurious shear `n.G.t` on a plane cutting a curved flow.
#[inline]
pub fn face_gradient(dir: &FaceDir3, n: [f64; 3], grad: &[Grad3], sides: &FaceSides3) -> Grad3 {
    let side_grad = |s: &Side3| if dir.sym && s.ghost { reflect_grad(&grad[s.cell], n) } else { grad[s.cell] };
    let (gl, gr) = (side_grad(&sides.l), side_grad(&sides.r));
    let (pl, pr) = (phi3(&sides.l.w), phi3(&sides.r.w));
    let e = dir.e;
    let mut gf = [0.0; 12];
    for m in 0..4 {
        let gb = [0.5 * (gl[3 * m] + gr[3 * m]), 0.5 * (gl[3 * m + 1] + gr[3 * m + 1]), 0.5 * (gl[3 * m + 2] + gr[3 * m + 2])];
        let corr = (pr[m] - pl[m]) / dir.d - (gb[0] * e[0] + gb[1] * e[1] + gb[2] * e[2]);
        for a in 0..3 {
            gf[3 * m + a] = gb[a] + corr * e[a];
        }
    }
    gf
}

/// Viscous flux `Fv.n` of one face (per unit area; see the module documentation); `[0; 5]` for a face without flux (`dir.d == 0`).
#[allow(clippy::too_many_arguments)]
pub fn viscous_flux3(
    face: &Face3,
    dir: &FaceDir3,
    grad: &[Grad3],
    mu: &[f64],
    mu_t: &[f64],
    wall: &[[f64; 3]],
    iso: Option<IsoWall>,
    sides: &FaceSides3,
) -> Cons3 {
    let gf = face_gradient(dir, face.n, grad, sides);
    let (mu_f, mut_f) = face_mu3(mu, mu_t, wall, iso, sides);
    let uf = [0.5 * (sides.l.w[1] + sides.r.w[1]), 0.5 * (sides.l.w[2] + sides.r.w[2]), 0.5 * (sides.l.w[3] + sides.r.w[3])];
    let div = gf[0] + gf[4] + gf[8];
    let mue = mu_f + mut_f;
    let kappa = (mu_f / PRANDTL + mut_f / PRANDTL_T) / (GAMMA - 1.0);
    let n = face.n;
    // t_i = tau_ij n_j
    let mut t = [0.0; 3];
    for (a, ta) in t.iter_mut().enumerate() {
        for (b, nb) in n.iter().enumerate() {
            let tau = mue * (gf[3 * a + b] + gf[3 * b + a] - if a == b { 2.0 / 3.0 * div } else { 0.0 });
            *ta += tau * nb;
        }
    }
    let heat = kappa * (gf[9] * n[0] + gf[10] * n[1] + gf[11] * n[2]);
    [0.0, t[0], t[1], t[2], uf[0] * t[0] + uf[1] * t[1] + uf[2] * t[2] + heat]
}

/// Pass 2: viscous fluxes `Fv.n` (mass component 0) of every i-, j- and k-face, in the layouts of `Grid3::{iface, jface, kface}`; zero for a face without flux.
/// `wall` is the per-cell wall state `[k_w, omega_w, mu_t,w]` (empty: smooth), `mu_t` the eddy viscosity per cell (zeros when laminar).
#[allow(clippy::too_many_arguments)]
pub fn face_pass(
    grid: &Grid3,
    solid: &[bool],
    w: &[Prim3],
    dirs: &FaceDirs3,
    grad: &[Grad3],
    mu: &[f64],
    mu_t: &[f64],
    wall: &[[f64; 3]],
    iso: Option<IsoWall>,
    fvi: &mut [Cons3],
    fvj: &mut [Cons3],
    fvk: &mut [Cons3],
) {
    for (dir, out) in [(0, fvi), (1, fvj), (2, fvk)] {
        let fam = dirs.family(dir);
        map_faces(grid, dir, out, |i, j, k, q| {
            if fam[q].d == 0.0 {
                return [0.0; 5];
            }
            let s = face_sides3(grid, solid, w, iso, dir, i, j, k).expect("a face with a direction carries flux");
            viscous_flux3(face_of(grid, dir, i, j, k).1, &fam[q], grad, mu, mu_t, wall, iso, &s)
        });
    }
}

/// Adds the viscous part of the residual `dU/dt += (1 / V) sum_faces +-(Fv.n) A` to the fluid cells of `res` (solid cells untouched).
pub fn add_viscous_residual(grid: &Grid3, solid: &[bool], fvi: &[Cons3], fvj: &[Cons3], fvk: &[Cons3], res: &mut [Cons3]) {
    let (ni, nj) = (grid.ni, grid.nj);
    res.par_chunks_mut(ni * nj).enumerate().for_each(|(k, pl)| {
        for j in 0..nj {
            for i in 0..ni {
                let c = grid.cell(i, j, k);
                if solid[c] {
                    continue;
                }
                let (il, jl) = ((k * nj + j) * (ni + 1) + i, (k * (nj + 1) + j) * ni + i);
                let (ir, jr, kr) = (il + 1, jl + ni, c + ni * nj);
                let inv_v = 1.0 / grid.vol[c];
                let r = &mut pl[j * ni + i];
                for q in 0..5 {
                    r[q] += ((fvi[ir][q] * grid.iface[ir].area - fvi[il][q] * grid.iface[il].area)
                        + (fvj[jr][q] * grid.jface[jr].area - fvj[jl][q] * grid.jface[jl].area)
                        + (fvk[kr][q] * grid.kface[kr].area - fvk[c][q] * grid.kface[c].area))
                        * inv_v;
                }
            }
        }
    });
}

/// The viscous force on the body at one no-slip face: the family `dir` and index `idx` of the face (as [`face_of`]), its `area`, the unit normal `n` out of the
/// fluid into the solid, and the force per unit area `tau` that the fluid exerts on the wall by viscous stress (shear and the small normal viscous stress).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WallTraction {
    pub dir: usize,
    pub idx: [usize; 3],
    pub area: f64,
    pub n: [f64; 3],
    pub tau: [f64; 3],
}

/// The viscous traction of every no-slip face from the face fluxes of [`face_pass`]: the force on the wall is `tau = -sigma Fv.n[1..4]`, `sigma = +1` where the fluid cell is the lower side, `-1` where it is the upper.
/// This is the very force the mean-flow equations see (face viscosity `mu + mu_t,w`), so the friction drag is `sum tau.e_x area`.
pub fn wall_tractions(grid: &Grid3, solid: &[bool], dirs: &FaceDirs3, fvi: &[Cons3], fvj: &[Cons3], fvk: &[Cons3]) -> Vec<WallTraction> {
    let mut out = Vec::new();
    for (dir, fv) in [(0, fvi), (1, fvj), (2, fvk)] {
        let [n0, n1, n2] = face_shape(grid, dir);
        for k in 0..n2 {
            for j in 0..n1 {
                for i in 0..n0 {
                    let (q, face) = face_of(grid, dir, i, j, k);
                    if !dirs.family(dir)[q].noslip {
                        continue;
                    }
                    let Some(fc) = face_cells(grid, solid, dir, i, j, k) else { continue };
                    let sigma = if fc.kind[0] == SideKind::Cell { 1.0 } else { -1.0 };
                    let f = &fv[q];
                    out.push(WallTraction {
                        dir,
                        idx: [i, j, k],
                        area: face.area,
                        n: [sigma * face.n[0], sigma * face.n[1], sigma * face.n[2]],
                        tau: [-sigma * f[1], -sigma * f[2], -sigma * f[3]],
                    });
                }
            }
        }
    }
    out
}

/// Diffusive contribution `2 lv A_f^2 / V` to the spectral radius `L_d` of one direction (`area`: mean area of the two faces of that direction, `vol` the cell
/// volume), with `lv = gamma (mu / PRANDTL + mu_t / PRANDTL_T) / rho`. The 2D [`bowshock_cfd::solver::axisymmetric::viscous::diffusion_rate`] with face length -> area, cell area -> volume.
#[inline]
pub fn diffusion_rate(mu_c: f64, mu_t_c: f64, rho_c: f64, area: f64, vol: f64) -> f64 {
    let lv = GAMMA * (mu_c / PRANDTL + mu_t_c / PRANDTL_T) / rho_c;
    2.0 * lv * area * area / vol
}

/// [`diffusion_rate`] of the three directions `[i, j, k]` of cell `(i, j, k)` (mean area of its two faces per direction).
pub fn diffusion_rates(grid: &Grid3, i: usize, j: usize, k: usize, mu_c: f64, mu_t_c: f64, rho_c: f64) -> [f64; 3] {
    let vol = grid.vol[grid.cell(i, j, k)];
    [0, 1, 2].map(|dir| {
        let mut up = [i, j, k];
        up[dir] += 1;
        let (a, b) = (face_of(grid, dir, i, j, k).1.area, face_of(grid, dir, up[0], up[1], up[2]).1.area);
        diffusion_rate(mu_c, mu_t_c, rho_c, 0.5 * (a + b), vol)
    })
}

/// Diffusive spectral radius `lam = gamma (mu_f / PRANDTL + mu_t,f / PRANDTL_T) / (rho_f |d|)` of face `(i, j, k)` of family `dir` (`0.0` for a face without
/// flux): the implicit operator adds `2 lam I` to the dissipation matrix of the face (`rho_f` the mean density of its two sides).
#[allow(clippy::too_many_arguments)]
pub fn face_lambda3(
    grid: &Grid3,
    solid: &[bool],
    w: &[Prim3],
    dirs: &FaceDirs3,
    mu: &[f64],
    mu_t: &[f64],
    wall: &[[f64; 3]],
    iso: Option<IsoWall>,
    dir: usize,
    i: usize,
    j: usize,
    k: usize,
) -> f64 {
    let (q, _) = face_of(grid, dir, i, j, k);
    let d = dirs.family(dir)[q].d;
    if d == 0.0 {
        return 0.0;
    }
    let s = face_sides3(grid, solid, w, iso, dir, i, j, k).expect("a face with a direction carries flux");
    let (mu_f, mut_f) = face_mu3(mu, mu_t, wall, iso, &s);
    let rho_f = 0.5 * (s.l.w[0] + s.r.w[0]);
    let lam = GAMMA * (mu_f / PRANDTL + mut_f / PRANDTL_T) / (rho_f * d);
    // an isothermal wall face conducts with the ghost `T_g = 2 T_w - T`: the derivative of its flux against the cell is twice that of an interior face (the adiabatic ghost has none)
    if iso.is_some() && s.noslip {
        2.0 * lam
    } else {
        lam
    }
}

/// [`face_lambda3`] of the lower and upper face of cell `(i, j, k)` in the direction `dir` (the 2D `viscous::face_lambdas`).
#[allow(clippy::too_many_arguments)]
pub fn face_lambdas(
    grid: &Grid3,
    solid: &[bool],
    w: &[Prim3],
    dirs: &FaceDirs3,
    mu: &[f64],
    mu_t: &[f64],
    wall: &[[f64; 3]],
    iso: Option<IsoWall>,
    dir: usize,
    i: usize,
    j: usize,
    k: usize,
) -> (f64, f64) {
    let mut up = [i, j, k];
    up[dir] += 1;
    (face_lambda3(grid, solid, w, dirs, mu, mu_t, wall, iso, dir, i, j, k), face_lambda3(grid, solid, w, dirs, mu, mu_t, wall, iso, dir, up[0], up[1], up[2]))
}

/// [`face_lambda3`] of every face of the three families (layouts of `Grid3::{iface, jface, kface}`).
#[allow(clippy::too_many_arguments)]
pub fn lambda_pass(
    grid: &Grid3,
    solid: &[bool],
    w: &[Prim3],
    dirs: &FaceDirs3,
    mu: &[f64],
    mu_t: &[f64],
    wall: &[[f64; 3]],
    iso: Option<IsoWall>,
    li: &mut [f64],
    lj: &mut [f64],
    lk: &mut [f64],
) {
    for (dir, out) in [(0, li), (1, lj), (2, lk)] {
        map_faces(grid, dir, out, |i, j, k, _| face_lambda3(grid, solid, w, dirs, mu, mu_t, wall, iso, dir, i, j, k));
    }
}

#[cfg(test)]
pub(crate) mod wedge;

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod parity;
