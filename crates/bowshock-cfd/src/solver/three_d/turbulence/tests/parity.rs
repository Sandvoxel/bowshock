use super::*;
use crate::solver::axisymmetric::gas::{freestream, prim_to_cons};
use crate::solver::axisymmetric::solver::{Bc, Config, Solver};
use crate::solver::axisymmetric::viscous::{iface_sides, jface_sides};
use crate::solver::limiter::Limiter;
use crate::solver::three_d::viscous::wedge::{col_x, smooth_state, wedge};

const DT: f64 = 0.05;
const WEDGE_BC: ScalarSides = [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell];
const WEDGE_SYM: SymSides = [false, false, false, false, true, true];

/// Smooth positive `[k, omega]` and eddy viscosity fields of `(x, r)`.
fn kw(x: f64, r: f64) -> [f64; 2] {
    [2e-4 * (1.0 + 0.5 * (1.7 * x).sin() * (2.0 * r).cos()), 30.0 * (1.0 + 0.4 * (1.3 * x + r).cos())]
}

fn mut_of(x: f64, r: f64) -> f64 {
    1.5e-3 * (1.0 + 0.5 * (x + r).sin())
}

/// One update of the 2D `turbulence::update` and of the 3D wedge on the same state: relative `L2` and `Linf` differences of `[dk, domega, mu_t]` over the inner cells (>= 2 cells from the boundaries, > 8 from the axis).
/// `auto`: the 3D case uses the automatic wall treatment (else the 2D wall state `[0, 60 nu / (beta1 d^2), 0]`).
pub(super) fn run(ni: usize, nj: usize, wall: bool, deg: f64, auto: bool) -> ([f64; 3], [f64; 3]) {
    let f = smooth_state(wall.then(|| col_x(ni / 2, ni)));
    let wd = wedge(ni, nj, wall, deg.to_radians(), true, &f);
    let g2 = wedge(ni, nj, wall, deg.to_radians(), true, &f).g2;
    let blk = wd.blk;
    // ---- 2D
    let cfg = Config {
        cfl: 0.5,
        limiter: Limiter::VanAlbada,
        freestream: freestream(0.5),
        bc: [Bc::Characteristic, Bc::PressureOutflow, Bc::SlipWall, Bc::Characteristic],
        first_order_iters: 0,
    };
    let mut s = Solver::new(g2, cfg);
    s.set_block(blk);
    // without a body the `j = 0` slip wall of the 2D module would be a no-slip plate from `wall_i_start`: put its start beyond the grid (the axis is no wall)
    s.set_viscous(Some(Viscous { wall_i_start: if wall { 0 } else { ni }, ..visc(SST_RE) }));
    let nc = ni * nj;
    let fluid = |c: usize| !blk.is_some_and(|b| b.solid(c % ni, c / ni));
    for c in 0..nc {
        if fluid(c) {
            s.u[c] = prim_to_cons(&f(s.grid.xc[c], s.grid.rc[c]));
        }
    }
    s.eval_residual(true);
    let walls = s.walls();
    let mass = |nx: f64, nr: f64, fs: &crate::solver::axisymmetric::viscous::FaceSides, ni: usize, w: &[crate::solver::axisymmetric::gas::Prim]| {
        // a far-field ghost carries the flux of its cell
        let st = |sd: &crate::solver::axisymmetric::viscous::Side| {
            if sd.ghost && !fs.noslip {
                w[crate::solver::axisymmetric::solver::pidx(ni, (sd.cell % ni) as isize, (sd.cell / ni) as isize)]
            } else {
                sd.w
            }
        };
        let (a, b) = (st(&fs.l), st(&fs.r));
        0.5 * (a[0] * (a[1] * nx + a[2] * nr) + b[0] * (b[1] * nx + b[2] * nr))
    };
    for j in 0..nj {
        for i in 0..=ni {
            let q = j * (ni + 1) + i;
            s.fi[q][0] = iface_sides(&s.grid, &s.w, &walls, i, j).map_or(0.0, |sd| mass(s.grid.iface[q].nx, s.grid.iface[q].nr, &sd, ni, &s.w));
        }
    }
    for j in 0..=nj {
        for i in 0..ni {
            let q = j * ni + i;
            s.fj[q][0] = jface_sides(&s.grid, &s.w, &walls, i, j).map_or(0.0, |sd| mass(s.grid.jface[q].nx, s.grid.jface[q].nr, &sd, ni, &s.w));
        }
    }
    let turb0: Vec<[f64; 2]> = (0..nc).map(|c| if fluid(c) { kw(s.grid.xc[c], s.grid.rc[c]) } else { [0.0; 2] }).collect();
    for c in 0..nc {
        if fluid(c) {
            s.turb[c] = turb0[c];
            s.mu_t[c] = mut_of(s.grid.xc[c], s.grid.rc[c]);
            s.dt[c] = DT;
        }
    }
    crate::solver::axisymmetric::turbulence::update(&mut s);
    // ---- 3D
    let g3 = &wd.g3;
    let own = |c: usize| (g3.xc[c][0], g3.xc[c][1].hypot(g3.xc[c][2]));
    let turb3: Vec<[f64; 2]> = (0..nc).map(|c| if fluid(c) { kw(own(c).0, own(c).1) } else { [0.0; 2] }).collect();
    let mu_t3: Vec<f64> = (0..nc).map(|c| if fluid(c) { mut_of(own(c).0, own(c).1) } else { 0.0 }).collect();
    let mut case =
        Case::from_w(wedge(ni, nj, wall, deg.to_radians(), true, &f).g3, wd.w3.clone(), WEDGE_SYM, WEDGE_BC, &[], DT, turb3.clone(), Some(mu_t3), SST_RE);
    // the strain of both updates is the one of the 2D cell gradient (`s.grad`, with the boundary ghosts of the 2D solver), written as a Cartesian tensor in the meridian
    // frame of the wedge cell: the comparison is then of the turbulence kernels, not of the two mean-flow gradients (`viscous` parity is tested there)
    let (sn, co) = wd.theta_m.sin_cos();
    for c in 0..nc {
        if !fluid(c) {
            continue;
        }
        let (gm, v, r) = (s.grad[c], s.w[crate::solver::axisymmetric::solver::pidx(ni, (c % ni) as isize, (c / ni) as isize)][2], s.grid.rc[c]);
        let (ex, er, et) = ([1.0, 0.0, 0.0], [0.0, sn, co], [0.0, co, -sn]);
        let mut g = [0.0; 12];
        for a in 0..3 {
            for b in 0..3 {
                g[3 * a + b] = gm[0] * ex[a] * ex[b] + gm[1] * ex[a] * er[b] + gm[2] * er[a] * ex[b] + gm[3] * er[a] * er[b] + v / r * et[a] * et[b];
            }
        }
        case.grad[c] = g;
    }
    if !auto {
        for c in 0..nc {
            if case.wall[c] != [0.0; 3] {
                let nu = case.mu[c] / case.w[pidx3(ni, nj, 1, (c % ni) as isize, (c / ni) as isize, 0)][0];
                case.wall[c] = [0.0, 60.0 * nu / (BETA1 * case.dwall[c] * case.dwall[c]), 0.0];
            }
        }
    }
    let up = update(&case.input(), &Sst::new(SST_RE));
    // ---- compare
    let keep: Vec<bool> = (0..nc)
        .map(|c| {
            let (i, j) = (c % ni, c / ni);
            let axis = blk.is_none_or(|b| i >= b.i_end);
            fluid(c) && i >= 2 && i + 2 < ni && j + 2 < nj && !(axis && j < 8)
        })
        .collect();
    let (mut d2, mut n2, mut dm, mut nm) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
    for c in (0..nc).filter(|&c| keep[c]) {
        let a = [s.turb[c][0] - turb0[c][0], s.turb[c][1] - turb0[c][1], s.mu_t[c]];
        let b = [up.turb[c][0] - turb3[c][0], up.turb[c][1] - turb3[c][1], up.mu_t[c]];
        for m in 0..3 {
            d2[m] += (a[m] - b[m]).powi(2);
            n2[m] += a[m] * a[m];
            dm[m] = dm[m].max((a[m] - b[m]).abs());
            nm[m] = nm[m].max(a[m].abs());
        }
    }
    ([0, 1, 2].map(|m| (d2[m] / n2[m]).sqrt()), [0, 1, 2].map(|m| dm[m] / nm[m]))
}

/// Table of the measured differences (`--ignored --no-capture`).
#[test]
#[ignore = "prints the parity table"]
fn parity_report() {
    for (wall, auto) in [(false, false), (true, false), (true, true)] {
        for (ni, nj) in [(48usize, 36usize), (96, 72)] {
            for deg in [6.0, 2.0, 1.0] {
                let (l2, linf) = run(ni, nj, wall, deg, auto);
                println!(
                    "wall {wall:5} auto {auto:5} {ni}x{nj} {deg} deg: l2 [{:.2e} {:.2e} {:.2e}] linf [{:.2e} {:.2e} {:.2e}]",
                    l2[0], l2[1], l2[2], linf[0], linf[1], linf[2]
                );
            }
        }
    }
}

/// One turbulence update of the 3D wedge against `turbulence::update` of the 2D solver on the same state (relative `L2` difference over the inner cells of `dk`, `domega` and `mu_t`).
/// Independent of the opening angle (6, 2, 1 degrees agree to 3 digits), so it is the difference of the discretisations; `[1.4e-4 1.0e-4 1.5e-5]` (48x36, no body) falling with the grid, the automatic wall treatment gives the same numbers.
#[test]
fn wedge_update_matches_the_2d_update() {
    let bound = |wall: bool, g: usize| match (wall, g) {
        (false, 0) => [3e-4, 3e-4, 5e-5],
        (false, _) => [5e-4, 4e-4, 6e-5],
        (true, 0) => [1e-3, 1.2e-2, 3e-3],
        (true, _) => [6e-4, 4e-3, 6e-4],
    };
    for (wall, auto) in [(false, false), (true, false), (true, true)] {
        let mut ref_l2 = [0.0; 3];
        for (g, (ni, nj)) in [(48usize, 36usize), (96, 72)].into_iter().enumerate() {
            for deg in [6.0, 1.0] {
                let (l2, _) = run(ni, nj, wall, deg, auto);
                for m in 0..3 {
                    assert!(l2[m] <= bound(wall, g)[m], "wall {wall} auto {auto} {ni}x{nj} {deg} deg component {m}: {:e} > {:e}", l2[m], bound(wall, g)[m]);
                }
                if deg == 6.0 {
                    ref_l2 = l2;
                } else {
                    // the same numbers at 1 degree
                    for m in 0..3 {
                        assert!((l2[m] / ref_l2[m] - 1.0).abs() < 0.02, "wall {wall} component {m}: {:e} at 6 deg, {:e} at 1 deg", ref_l2[m], l2[m]);
                    }
                }
            }
        }
    }
}
