//! Wedge parity: the 3D kernels on a one-cell wedge `revolve(g2, 1, [0, dtheta])` against [`bowshock_cfd::solver::axisymmetric::viscous`] (with its hoop-stress source) on the same smooth axisymmetric state,
//! laminar, with and without a body; what is left is the difference of the two discretisations. The `report` test prints the table.

use super::tests::run_passes_sym;
use super::wedge::{analytic_viscous_residual, col_x, smooth_state, viscous_residual_2d, wedge, Wedge};
use super::*;

/// The wedge sides: `k = 0` and `k = nk` are symmetry planes.
const SYM: SymSides = [false, false, false, false, true, true];

/// The 3D viscous residual of a wedge case in the meridian frame `[x-momentum, radial momentum, energy]` per cell (radial = `v sin + w cos` at the mid
/// azimuth), the largest azimuthal momentum and mass residual relative to the largest x-momentum residual.
pub(super) struct Run3 {
    pub r: Vec<[f64; 3]>,
    pub azimuthal: f64,
    pub mass: f64,
}

pub(super) fn run3(wd: &Wedge) -> Run3 {
    let n = wd.g2.ni * wd.g2.nj;
    let mu_t = vec![0.0; n];
    let (_, _, fvi, fvj, fvk) = run_passes_sym(&wd.g3, &wd.solid, &wd.w3, &mu_t, &[], &SYM);
    let mut res = vec![[0.0; 5]; n];
    add_viscous_residual(&wd.g3, &wd.solid, &fvi, &fvj, &fvk, &mut res);
    let (s, c) = wd.theta_m.sin_cos();
    let scale = res.iter().fold(0.0f64, |m, r| m.max(r[1].abs()));
    let azimuthal = res.iter().fold(0.0f64, |m, r| m.max((r[2] * c - r[3] * s).abs())) / scale;
    let mass = res.iter().fold(0.0f64, |m, r| m.max(r[0].abs())) / scale;
    Run3 { r: res.iter().map(|r| [r[1], r[2] * s + r[3] * c, r[4]]).collect(), azimuthal, mass }
}

pub(super) fn run2(wd: &Wedge) -> Vec<[f64; 3]> {
    viscous_residual_2d(wd, &vec![0.0; wd.g2.ni * wd.g2.nj]).iter().map(|r| [r[1], r[2], r[3]]).collect()
}

/// Cells compared: every fluid cell (`all`), or those at least 2 cells from the domain boundaries and more than 8 from the axis where it bounds the fluid (`inner`).
/// Both schemes have an `O(h / r)` error in the radial momentum of the first rows beside the axis.
pub(super) fn mask(wd: &Wedge, inner: bool) -> Vec<bool> {
    let (ni, nj) = (wd.g2.ni, wd.g2.nj);
    (0..ni * nj)
        .map(|c| {
            let (i, j) = (c % ni, c / ni);
            let axis = wd.blk.is_none_or(|b| i >= b.i_end);
            !wd.solid[c] && (!inner || (i >= 2 && i + 2 < ni && j + 2 < nj && !(axis && j < 8)))
        })
        .collect()
}

/// `(L2, Linf)` per component of `a - b` relative to the same norm of `b` over the cells of `keep`.
pub(super) fn rel(a: &[[f64; 3]], b: &[[f64; 3]], keep: &[bool]) -> ([f64; 3], [f64; 3]) {
    let (mut d2, mut n2, mut dm, mut nm) = ([0.0f64; 3], [0.0f64; 3], [0.0f64; 3], [0.0f64; 3]);
    for c in (0..a.len()).filter(|&c| keep[c]) {
        for m in 0..3 {
            d2[m] += (a[c][m] - b[c][m]).powi(2);
            n2[m] += b[c][m] * b[c][m];
            dm[m] = dm[m].max((a[c][m] - b[c][m]).abs());
            nm[m] = nm[m].max(b[c][m].abs());
        }
    }
    ([0, 1, 2].map(|m| (d2[m] / n2[m]).sqrt()), [0, 1, 2].map(|m| dm[m] / nm[m]))
}

pub(super) fn build(ni: usize, nj: usize, wall: bool, deg: f64, matched: bool) -> Wedge {
    wedge(ni, nj, wall, deg.to_radians(), matched, &smooth_state(wall.then(|| col_x(ni / 2, ni))))
}

/// Table of the measured differences (run with `--ignored --no-capture`): per grid, angle and wedge variant, the `L2` and `Linf` relative differences of the 3D
/// residual to the 2D one and to the same wedge at 0.05 degrees (the wedge-angle error alone), over all fluid cells and over the `inner` ones.
#[test]
#[ignore = "prints the parity table"]
fn report() {
    for matched in [false, true] {
        for wall in [false, true] {
            for (ni, nj) in [(48usize, 36usize), (96, 72)] {
                let lim = run3(&build(ni, nj, wall, 0.05, matched));
                for deg in [12.0, 6.0, 2.0, 1.0] {
                    let wd = build(ni, nj, wall, deg, matched);
                    let r3 = run3(&wd);
                    let r2 = run2(&wd);
                    let fmt = |n: ([f64; 3], [f64; 3])| {
                        format!("l2 [{:.2e} {:.2e} {:.2e}] linf [{:.2e} {:.2e} {:.2e}]", n.0[0], n.0[1], n.0[2], n.1[0], n.1[1], n.1[2])
                    };
                    println!("matched {matched:5} wall {wall:5} {ni}x{nj} {deg:4} deg  azimuthal {:.1e} mass {:.1e}", r3.azimuthal, r3.mass);
                    println!("    3D-2D inner {}", fmt(rel(&r3.r, &r2, &mask(&wd, true))));
                    println!("    3D-2D all   {}", fmt(rel(&r3.r, &r2, &mask(&wd, false))));
                    println!("    3D-3D(0.05 deg) all   {}", fmt(rel(&r3.r, &lim.r, &mask(&wd, false))));
                    println!("    3D-3D(0.05 deg) inner {}", fmt(rel(&r3.r, &lim.r, &mask(&wd, true))));
                }
            }
        }
    }
}

/// The wedge-angle error alone (against the same wedge at 0.05 degrees) falls by 4 per halving and 9 per third of the angle (`err(12) / err(6) = 4`, `err(6) / err(2) = 9`, `err(2) / err(1) = 4`).
/// It is at most `5e-4` at 2 degrees (relative `L2` over the `inner` cells), with and without a body, `matched` and, without a body, for the plain `grid::revolve` wedge.
#[test]
fn wedge_angle_error_falls_with_the_square_of_the_angle() {
    for (wall, matched) in [(false, true), (true, true), (false, false)] {
        let (ni, nj) = (48, 36);
        let lim = run3(&build(ni, nj, wall, 0.05, matched));
        let err = |deg: f64| {
            let wd = build(ni, nj, wall, deg, matched);
            rel(&run3(&wd).r, &lim.r, &mask(&wd, true)).0
        };
        let (e12, e6, e2, e1) = (err(12.0), err(6.0), err(2.0), err(1.0));
        for m in 0..3 {
            let tag = format!("wall {wall} matched {matched} component {m}: errors {:e} {:e} {:e} {:e}", e12[m], e6[m], e2[m], e1[m]);
            assert!((3.7..4.3).contains(&(e12[m] / e6[m])), "12 -> 6 deg: {tag}");
            assert!((8.0..10.0).contains(&(e6[m] / e2[m])), "6 -> 2 deg: {tag}");
            assert!((3.7..4.3).contains(&(e2[m] / e1[m])), "2 -> 1 deg: {tag}");
            assert!(e2[m] <= 5e-4, "2 deg: {tag}");
        }
    }
}

/// At 2 degrees the relative `L2` difference of the `inner` cells to the 2D viscous residual is below the bounds for `[x-momentum, radial momentum, energy]`; it is the difference of two second-order discretisations, not an angle effect.
/// It falls with the grid for the axial momentum and the energy; the radial momentum keeps an `O(h / r)` difference at the axis and body surface (one-sided cell gradients, area-weighted in 3D).
#[test]
fn wedge_matches_the_2d_viscous_residual() {
    let bound = |wall: bool, matched: bool| match (wall, matched) {
        (true, _) => [2.0e-3, 3.5e-2, 3.0e-4],
        (false, true) => [3.0e-4, 1.5e-3, 2.0e-4],
        (false, false) => [3.0e-4, 1.5e-3, 6.0e-4],
    };
    let mut errs = [[0.0; 3]; 2];
    for wall in [false, true] {
        for (g, (ni, nj)) in [(48usize, 36usize), (96, 72)].into_iter().enumerate() {
            for matched in [true, false] {
                if wall && !matched {
                    continue; // the plain revolve puts the wall `dtheta^2 / 8` inside the cylinder on which the state of the 2D grid vanishes
                }
                let wd = build(ni, nj, wall, 2.0, matched);
                let e = rel(&run3(&wd).r, &run2(&wd), &mask(&wd, true)).0;
                for m in 0..3 {
                    assert!(
                        e[m] <= bound(wall, matched)[m],
                        "wall {wall} matched {matched} {ni}x{nj} component {m}: {:e} > {:e}",
                        e[m],
                        bound(wall, matched)[m]
                    );
                }
                if matched {
                    errs[g] = e;
                }
            }
        }
        // the axial momentum and the energy fall with the grid
        for m in [0, 2] {
            assert!(errs[1][m] < 0.6 * errs[0][m], "wall {wall} component {m}: {:?} -> {:?}", errs[0], errs[1]);
        }
    }
}

/// The 3D wedge approaches the continuous axisymmetric viscous operator (`wedge::analytic_viscous_residual`) with the grid: at 1 degree, no body, the axial momentum and energy converge at second order (ratio `>= 3` per halving of `h`).
/// The radial momentum stays within `3e-3`.
#[test]
fn wedge_residual_converges_to_the_continuous_operator() {
    let mut errs = vec![];
    for (ni, nj) in [(48usize, 36usize), (96, 72)] {
        let wd = build(ni, nj, false, 1.0, true);
        let f = smooth_state(None);
        let an: Vec<[f64; 3]> = (0..ni * nj).map(|c| analytic_viscous_residual(&f, wd.g3.xc[c][0], wd.g3.xc[c][1].hypot(wd.g3.xc[c][2]))).collect();
        errs.push(rel(&run3(&wd).r, &an, &mask(&wd, true)).0);
    }
    for m in [0, 2] {
        assert!(errs[0][m] > 3.0 * errs[1][m], "component {m}: {:e} -> {:e}", errs[0][m], errs[1][m]);
    }
    assert!(errs[1][1] < 3e-3, "radial momentum {:e}", errs[1][1]);
}

/// An axisymmetric state has no azimuthal momentum and no mass flux in the viscous residual of the wedge, to roundoff (the sum of the two symmetric `k`
/// faces), at every angle.
#[test]
fn wedge_residual_has_no_azimuthal_momentum_or_mass() {
    for wall in [false, true] {
        for deg in [12.0, 2.0] {
            let r = run3(&build(48, 36, wall, deg, true));
            assert!(r.azimuthal < 1e-9 && r.mass == 0.0, "wall {wall} {deg} deg: azimuthal {:e} mass {:e}", r.azimuthal, r.mass);
        }
    }
}
