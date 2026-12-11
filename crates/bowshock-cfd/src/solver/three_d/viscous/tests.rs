use super::*;
use crate::solver::three_d::flux::tests::{random_rotation, rot, Rng};
use crate::solver::three_d::grid::{Part, SolidBox};
use crate::solver::three_d::solver::NG;

const RE_C: f64 = 2.0e3;
pub(crate) const VISC: Viscous =
    Viscous { re_c: RE_C, sutherland: 0.368, turbulence: crate::solver::sst::Turbulence::Laminar, wall_i_start: 0, roughness: 0.0 };

/// Per-cell solid mask of a grid (`Grid3::is_solid` of every cell, the `Solver3::solid` array).
pub(crate) fn solid_mask(g: &Grid3) -> Vec<bool> {
    (0..g.ni * g.nj * g.nk).map(|c| g.is_solid(c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj))).collect()
}

/// Declare the boxes solid walls of the grid (`Grid3::mark_solid`, which fills the per-cell `part` that `Grid3::is_solid` and `Solver3` read).
pub(crate) fn set_solids(g: &mut Grid3, boxes: Vec<SolidBox>) {
    for b in boxes {
        g.mark_solid(b, Some(Part::Body(0)));
    }
}

/// Padded primitive array: interior cells from `cells`, every ghost cell a copy of the nearest interior cell, solid cells NaN (a kernel that
/// reads one shows up as NaN in its output).
pub(crate) fn padded(g: &Grid3, solid: &[bool], cells: &[Prim3]) -> Vec<Prim3> {
    let (ni, nj, nk) = (g.ni, g.nj, g.nk);
    let mut w = vec![[f64::NAN; 5]; (ni + 2 * NG) * (nj + 2 * NG) * (nk + 2 * NG)];
    let ng = NG as isize;
    for k in -ng..nk as isize + ng {
        for j in -ng..nj as isize + ng {
            for i in -ng..ni as isize + ng {
                let (ci, cj, ck) = (i.clamp(0, ni as isize - 1) as usize, j.clamp(0, nj as isize - 1) as usize, k.clamp(0, nk as isize - 1) as usize);
                let c = g.cell(ci, cj, ck);
                if !solid[c] {
                    w[pidx3(ni, nj, nk, i, j, k)] = cells[c];
                }
            }
        }
    }
    w
}

/// Run the three passes on a state with no symmetry-plane ghosts; returns `(grad, mu, fvi, fvj, fvk)`.
#[allow(clippy::type_complexity)]
pub(crate) fn run_passes(
    g: &Grid3,
    solid: &[bool],
    w: &[Prim3],
    mu_t: &[f64],
    wall: &[[f64; 3]],
) -> (Vec<Grad3>, Vec<f64>, Vec<Cons3>, Vec<Cons3>, Vec<Cons3>) {
    run_passes_sym(g, solid, w, mu_t, wall, &[false; 6])
}

/// [`run_passes`] with the symmetry sides of the domain given.
#[allow(clippy::type_complexity)]
pub(crate) fn run_passes_sym(
    g: &Grid3,
    solid: &[bool],
    w: &[Prim3],
    mu_t: &[f64],
    wall: &[[f64; 3]],
    sym: &SymSides,
) -> (Vec<Grad3>, Vec<f64>, Vec<Cons3>, Vec<Cons3>, Vec<Cons3>) {
    let nc = g.ni * g.nj * g.nk;
    let (mut grad, mut mu) = (vec![[0.0; 12]; nc], vec![0.0; nc]);
    cell_pass(&VISC, g, solid, w, None, &mut grad, &mut mu);
    let dirs = face_dirs(g, solid, sym);
    let (mut fvi, mut fvj, mut fvk) = (vec![[0.0; 5]; g.iface.len()], vec![[0.0; 5]; g.jface.len()], vec![[0.0; 5]; g.kface.len()]);
    face_pass(g, solid, w, &dirs, &grad, &mu, mu_t, wall, None, &mut fvi, &mut fvj, &mut fvk);
    (grad, mu, fvi, fvj, fvk)
}

pub(crate) fn box_grid(n: [usize; 3], h: [f64; 3]) -> Grid3 {
    let (mut x, mut y, mut z) = (vec![], vec![], vec![]);
    for k in 0..=n[2] {
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                x.push(i as f64 * h[0]);
                y.push(j as f64 * h[1]);
                z.push(k as f64 * h[2]);
            }
        }
    }
    Grid3::try_from_nodes(n[0], n[1], n[2], x, y, z).unwrap()
}

fn close(a: f64, b: f64, tol: f64, what: &str) {
    assert!((a - b).abs() <= tol * (1.0 + b.abs()), "{what}: {a:e} vs {b:e}");
}

/// Linear fields on a uniform (non-cubic) Cartesian box: the cell gradients and the face fluxes are exact on every cell and face, boundary ones
/// included (the ghosts hold the continued linear field), the flux with the face viscosity `mean(mu_L, mu_R)` of the two sides.
#[test]
fn linear_fields_on_a_uniform_box_are_exact() {
    let h = [0.11, 0.07, 0.09];
    let n = [6, 5, 4];
    let g = box_grid(n, h);
    let solid = vec![false; g.ni * g.nj * g.nk];
    let mut rng = Rng::new(21);
    let gv = [
        [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)],
        [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)],
        [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)],
    ];
    let gt = [rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)];
    let u0 = [0.3, -0.2, 0.1];
    let state = |x: [f64; 3]| -> Prim3 {
        let vel: Vec<f64> = (0..3).map(|a| u0[a] + (0..3).map(|b| gv[a][b] * x[b]).sum::<f64>()).collect();
        let t = 1.0 + (0..3).map(|b| gt[b] * x[b]).sum::<f64>();
        let rho = 1.2;
        [rho, vel[0], vel[1], vel[2], rho * t / GAMMA]
    };
    let centre = |i: isize, j: isize, k: isize| [(i as f64 + 0.5) * h[0], (j as f64 + 0.5) * h[1], (k as f64 + 0.5) * h[2]];
    // padded array from the analytic field at every cell centre, ghosts included
    let (ni, nj, nk) = (n[0], n[1], n[2]);
    let mut w = vec![[0.0; 5]; (ni + 2 * NG) * (nj + 2 * NG) * (nk + 2 * NG)];
    let ng = NG as isize;
    for k in -ng..nk as isize + ng {
        for j in -ng..nj as isize + ng {
            for i in -ng..ni as isize + ng {
                w[pidx3(ni, nj, nk, i, j, k)] = state(centre(i, j, k));
            }
        }
    }
    let mu_t = vec![0.0; solid.len()];
    let (grad, mu, fvi, fvj, fvk) = run_passes(&g, &solid, &w, &mu_t, &[]);
    let mut want_g = [0.0; 12];
    for a in 0..3 {
        for b in 0..3 {
            want_g[3 * a + b] = gv[a][b];
        }
        want_g[9 + a] = gt[a];
    }
    for (c, gc) in grad.iter().enumerate() {
        for q in 0..12 {
            close(gc[q], want_g[q], 1e-12, &format!("grad cell {c} comp {q}"));
        }
    }
    let div = gv[0][0] + gv[1][1] + gv[2][2];
    for (dir, fam) in [(0, &fvi), (1, &fvj), (2, &fvk)] {
        let [n0, n1, n2] = face_shape(&g, dir);
        for k in 0..n2 {
            for j in 0..n1 {
                for i in 0..n0 {
                    let (q, face) = face_of(&g, dir, i, j, k);
                    // the two sides of the face
                    let mut lo = [i as isize, j as isize, k as isize];
                    let hi = lo;
                    lo[dir] -= 1;
                    let (xl, xr) = (centre(lo[0], lo[1], lo[2]), centre(hi[0], hi[1], hi[2]));
                    let (pl, pr) = (state(xl), state(xr));
                    // a ghost carries the viscosity of its fluid cell
                    let idx = [i, j, k][dir];
                    let m_of = |p: &Prim3| VISC.mu(temperature3(p));
                    let (ml, mr) = if idx == 0 {
                        (m_of(&pr), m_of(&pr))
                    } else if idx == n[dir] {
                        (m_of(&pl), m_of(&pl))
                    } else {
                        (m_of(&pl), m_of(&pr))
                    };
                    let mu_f = 0.5 * (ml + mr);
                    let uf = state(face.c);
                    let nn = face.n;
                    let mut t = [0.0; 3];
                    for a in 0..3 {
                        for b in 0..3 {
                            t[a] += mu_f * (gv[a][b] + gv[b][a] - if a == b { 2.0 / 3.0 * div } else { 0.0 }) * nn[b];
                        }
                    }
                    let heat = mu_f / PRANDTL / (GAMMA - 1.0) * (gt[0] * nn[0] + gt[1] * nn[1] + gt[2] * nn[2]);
                    let want = [0.0, t[0], t[1], t[2], uf[1] * t[0] + uf[2] * t[1] + uf[3] * t[2] + heat];
                    for m in 0..5 {
                        close(fam[q][m], want[m], 1e-12, &format!("flux dir {dir} face ({i},{j},{k}) comp {m}"));
                    }
                }
            }
        }
    }
    assert!(mu.iter().all(|m| *m > 0.0));
}

/// Constant viscosity (uniform `T`) and a linear velocity field: constant stress, so the viscous residual vanishes in every cell.
#[test]
fn constant_stress_has_no_divergence() {
    let h = [0.1, 0.12, 0.08];
    let g = box_grid([5, 4, 6], h);
    let solid = vec![false; g.ni * g.nj * g.nk];
    let state = |x: [f64; 3]| -> Prim3 { [1.0, 0.2 + 0.5 * x[1] - 0.3 * x[2], -0.1 + 0.4 * x[0], 0.3 * x[1] + 0.2 * x[2], 1.0 / GAMMA] };
    let (ni, nj, nk) = (g.ni, g.nj, g.nk);
    let mut w = vec![[0.0; 5]; (ni + 2 * NG) * (nj + 2 * NG) * (nk + 2 * NG)];
    let ng = NG as isize;
    for k in -ng..nk as isize + ng {
        for j in -ng..nj as isize + ng {
            for i in -ng..ni as isize + ng {
                w[pidx3(ni, nj, nk, i, j, k)] = state([(i as f64 + 0.5) * h[0], (j as f64 + 0.5) * h[1], (k as f64 + 0.5) * h[2]]);
            }
        }
    }
    let mu_t = vec![0.0; solid.len()];
    let (_, _, fvi, fvj, fvk) = run_passes(&g, &solid, &w, &mu_t, &[]);
    let mut res = vec![[0.0; 5]; solid.len()];
    add_viscous_residual(&g, &solid, &fvi, &fvj, &fvk, &mut res);
    // momentum fluxes are constant; the energy flux is not (u . tau varies), only momentum is checked
    for r in &res {
        for m in 1..4 {
            assert!(r[m].abs() < 1e-12, "{r:?}");
        }
    }
}

/// Couette flow above a stationary no-slip wall (a solid row of cells): `u = U y / H` is reproduced exactly, the wall shear is `mu U / H`, the face
/// velocity on the wall is 0 (no heat from `u . tau` there) and the residual of the momentum vanishes.
#[test]
fn couette_flow_has_exact_wall_shear() {
    let (ni, nj, nk) = (4, 8, 3);
    let h = [0.2, 0.05, 0.2];
    let mut g = box_grid([ni, nj, nk], h);
    set_solids(&mut g, vec![SolidBox { i: 0..ni, j: 0..1, k: 0..nk }]);
    let solid = solid_mask(&g);
    let (u_top, hh) = (0.6, (nj - 1) as f64 * h[1]);
    let state = |y: f64| -> Prim3 { [1.0, u_top * (y - h[1]) / hh, 0.0, 0.0, 1.0 / GAMMA] };
    let cells: Vec<Prim3> = (0..ni * nj * nk).map(|c| state(g.xc[c][1])).collect();
    let mut w = padded(&g, &solid, &cells);
    // top boundary: the continued linear profile
    for k in 0..nk as isize {
        for i in 0..ni as isize {
            for m in 0..NG as isize {
                w[pidx3(ni, nj, nk, i, nj as isize + m, k)] = state((nj as f64 + m as f64 + 0.5) * h[1]);
            }
        }
    }
    let mu_t = vec![0.0; solid.len()];
    let (grad, mu, fvi, fvj, fvk) = run_passes(&g, &solid, &w, &mu_t, &[]);
    let tau_w = mu[g.cell(0, 1, 0)] * u_top / hh;
    let mut res = vec![[0.0; 5]; solid.len()];
    add_viscous_residual(&g, &solid, &fvi, &fvj, &fvk, &mut res);
    for k in 0..nk {
        for i in 0..ni {
            let (q, face) = face_of(&g, 1, i, 1, k);
            assert_eq!(face.n, [0.0, 1.0, 0.0]);
            close(fvj[q][1], tau_w, 1e-12, "wall shear");
            assert!(fvj[q][2].abs() < 1e-14 && fvj[q][3].abs() < 1e-14);
            assert!(fvj[q][4].abs() < 1e-14, "u_f = 0 on the wall: no work, no heat: {}", fvj[q][4]);
            // the solid row carries no flux on its lower side and no gradient
            let (q0, _) = face_of(&g, 1, i, 0, k);
            assert_eq!(fvj[q0], [0.0; 5]);
            assert_eq!(grad[g.cell(i, 0, k)], [0.0; 12]);
            close(grad[g.cell(i, 1, k)][1], u_top / hh, 1e-12, "u_y of the first fluid cell");
            for j in 1..nj {
                let r = res[g.cell(i, j, k)];
                assert!(r[1].abs() < 1e-11 && r[2].abs() < 1e-13 && r[3].abs() < 1e-13, "{r:?}");
            }
            assert_eq!(res[g.cell(i, 0, k)], [0.0; 5]);
        }
    }
}

/// An isothermal wall under a uniform fluid at rest at `T = 1.5`, `T_w = 1`: the ghost has `T = 2 T_w - T = 0.5` and its cell's density (also for a cell hotter than `2 T_w`), the face `T` is `T_w`,
/// and the wall flux is `kappa(T_w) 2 (T - T_w) / h`; the adiabatic wall of the same state has no flux.
#[test]
fn isothermal_wall_conducts_with_the_wall_viscosity() {
    let (ni, nj, nk) = (3, 5, 2);
    let h = [0.2, 0.05, 0.2];
    let mut g = box_grid([ni, nj, nk], h);
    set_solids(&mut g, vec![SolidBox { i: 0..ni, j: 0..1, k: 0..nk }]);
    let solid = solid_mask(&g);
    let (rho, t_cell, t_wall) = (1.0, 1.5, 1.0);
    let cells = vec![[rho, 0.0, 0.0, 0.0, rho * t_cell / GAMMA]; ni * nj * nk];
    let w = padded(&g, &solid, &cells);
    let iso = crate::solver::sst::WallThermal::Isothermal(t_wall).iso(&VISC).expect("isothermal");
    assert!((iso.mu_w - VISC.mu(t_wall)).abs() < 1e-15);
    let ghost = wall_ghost_thermal3(&cells[0], Some(iso));
    assert!((temperature3(&ghost) - 0.5).abs() < 1e-14 && ghost[0] == cells[0][0] && ghost[1] == 0.0, "{ghost:?}");
    let hot = [rho, 0.0, 0.0, 0.0, rho * 3.0 / GAMMA];
    let ghost = wall_ghost_thermal3(&hot, Some(iso));
    assert!((temperature3(&ghost) - (2.0 * t_wall - 3.0)).abs() < 1e-14 && ghost[0] == rho, "the ghost temperature of a hot cell is exact: {ghost:?}");
    assert_eq!(wall_ghost_thermal3(&hot, None), wall_ghost3(&hot));

    let run = |iso: Option<IsoWall>| {
        let nc = ni * nj * nk;
        let (mut grad, mut mu) = (vec![[0.0; 12] as Grad3; nc], vec![0.0; nc]);
        cell_pass(&VISC, &g, &solid, &w, iso, &mut grad, &mut mu);
        let dirs = face_dirs(&g, &solid, &[false; 6]);
        let (mut fvi, mut fvj, mut fvk) = (vec![[0.0; 5]; g.iface.len()], vec![[0.0; 5]; g.jface.len()], vec![[0.0; 5]; g.kface.len()]);
        face_pass(&g, &solid, &w, &dirs, &grad, &mu, &vec![0.0; nc], &[], iso, &mut fvi, &mut fvj, &mut fvk);
        (grad, fvj)
    };
    let (grad_c, fvj_c) = run(Some(iso));
    let (grad_a, fvj_a) = run(None);
    let want = iso.mu_w / PRANDTL / (GAMMA - 1.0) * 2.0 * (t_cell - t_wall) / h[1];
    for k in 0..nk {
        for i in 0..ni {
            let (q, face) = face_of(&g, 1, i, 1, k);
            assert_eq!(face.n, [0.0, 1.0, 0.0]);
            close(fvj_c[q][4], want, 1e-12, "cold wall heat flux");
            assert!(fvj_c[q][1].abs() < 1e-14 && fvj_c[q][2].abs() < 1e-14 && fvj_c[q][3].abs() < 1e-14);
            close(grad_c[g.cell(i, 1, k)][10], (t_cell - t_wall) / h[1], 1e-12, "T_y of the first fluid cell: the face value is T_w");
            assert_eq!(fvj_a[q][4], 0.0, "adiabatic: no heat flux");
            assert_eq!(grad_a[g.cell(i, 1, k)][10], 0.0);
        }
    }
}

/// Jittered grid with a solid block, a random non-smooth state, eddy viscosity and wall states.
#[allow(clippy::type_complexity)]
fn random_case(rng: &mut Rng) -> (Vec<[f64; 3]>, [usize; 3], Vec<Prim3>, Vec<f64>, Vec<[f64; 3]>) {
    let n = [6, 5, 4];
    let mut nodes = vec![];
    for k in 0..=n[2] {
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let jit = |r: &mut Rng| r.range(-0.12, 0.12);
                nodes.push([0.1 * i as f64 + 0.1 * jit(rng), 0.08 * j as f64 + 0.08 * jit(rng) + 0.02 * i as f64, 0.09 * k as f64 + 0.09 * jit(rng)]);
            }
        }
    }
    let nc = n[0] * n[1] * n[2];
    let cells: Vec<Prim3> =
        (0..nc).map(|_| [rng.range(0.8, 1.2), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(0.6, 1.2)]).collect();
    let mu_t: Vec<f64> = (0..nc).map(|_| rng.range(0.0, 3.0e-3)).collect();
    let wall: Vec<[f64; 3]> = (0..nc).map(|_| [rng.range(0.0, 1.0), rng.range(0.0, 1.0), rng.range(0.0, 2.0e-3)]).collect();
    (nodes, n, cells, mu_t, wall)
}

fn grid_of(nodes: &[[f64; 3]], n: [usize; 3]) -> Grid3 {
    let mut g = Grid3::try_from_nodes(
        n[0],
        n[1],
        n[2],
        nodes.iter().map(|p| p[0]).collect(),
        nodes.iter().map(|p| p[1]).collect(),
        nodes.iter().map(|p| p[2]).collect(),
    )
    .unwrap();
    set_solids(&mut g, vec![SolidBox { i: 2..4, j: 1..3, k: 1..2 }]);
    g
}

fn assert_no_nan(r: &[Cons3], what: &str) {
    assert!(r.iter().all(|f| f.iter().all(|x| x.is_finite())), "{what} has a non-finite entry");
}

/// Rotating or mirroring the grid and the velocity vectors rotates or mirrors the viscous fluxes and leaves the energy flux and cell viscosity unchanged (`w` of the solid cells is NaN).
#[test]
fn rotated_and_mirrored_states_give_rotated_and_mirrored_fluxes() {
    let mut rng = Rng::new(7);
    for trial in 0..8 {
        let (nodes, n, cells, mu_t, wall) = random_case(&mut rng);
        let g = grid_of(&nodes, n);
        let solid = solid_mask(&g);
        let w = padded(&g, &solid, &cells);
        let (grad, mu, fvi, fvj, fvk) = run_passes(&g, &solid, &w, &mu_t, &wall);
        assert_no_nan(&fvi, "fvi");
        assert_no_nan(&fvj, "fvj");
        assert_no_nan(&fvk, "fvk");
        // rotation (trial 0..4) or rotation followed by the reflection about a random plane (4..8)
        let mut q = random_rotation(&mut rng);
        if trial >= 4 {
            let m = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)];
            let l = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
            let m = [m[0] / l, m[1] / l, m[2] / l];
            let refl: crate::solver::three_d::flux::tests::Rot = [
                [1.0 - 2.0 * m[0] * m[0], -2.0 * m[0] * m[1], -2.0 * m[0] * m[2]],
                [-2.0 * m[1] * m[0], 1.0 - 2.0 * m[1] * m[1], -2.0 * m[1] * m[2]],
                [-2.0 * m[2] * m[0], -2.0 * m[2] * m[1], 1.0 - 2.0 * m[2] * m[2]],
            ];
            let mut p = [[0.0; 3]; 3];
            for a in 0..3 {
                for b in 0..3 {
                    p[a][b] = (0..3).map(|c| refl[a][c] * q[c][b]).sum();
                }
            }
            q = p;
        }
        let nodes_b: Vec<[f64; 3]> = nodes.iter().map(|p| rot(&q, *p)).collect();
        let gb = grid_of(&nodes_b, n);
        let cells_b: Vec<Prim3> = cells
            .iter()
            .map(|c| {
                let v = rot(&q, [c[1], c[2], c[3]]);
                [c[0], v[0], v[1], v[2], c[4]]
            })
            .collect();
        let wb = padded(&gb, &solid, &cells_b);
        let (gradb, mub, fvib, fvjb, fvkb) = run_passes(&gb, &solid, &wb, &mu_t, &wall);
        for (a, b) in mu.iter().zip(&mub) {
            assert_eq!(a, b);
        }
        let _ = (&grad, &gradb);
        for (fa, fb) in [(&fvi, &fvib), (&fvj, &fvjb), (&fvk, &fvkb)] {
            for (a, b) in fa.iter().zip(fb.iter()) {
                let want = rot(&q, [a[1], a[2], a[3]]);
                close(b[1], want[0], 1e-11, "momentum x");
                close(b[2], want[1], 1e-11, "momentum y");
                close(b[3], want[2], 1e-11, "momentum z");
                close(b[4], a[4], 1e-11, "energy");
                assert_eq!(b[0], 0.0);
            }
        }
    }
}

/// Mirror about the plane `x = 0` realised as an index reversal `i -> ni - i` of the same cells (so the grids stay right-handed): the face normals of
/// the i-family point the other way, so their flux reverses (`Fv.n` is linear in `n`), the rest is the mirror image.
#[test]
fn index_reversal_mirror_reverses_the_normal_flux() {
    let mut rng = Rng::new(31);
    let (nodes, n, cells, mu_t, wall) = random_case(&mut rng);
    let g = grid_of(&nodes, n);
    // mirrored copy: x -> -x and cell column i -> ni - 1 - i, solid box mirrored too
    let nodes_b: Vec<[f64; 3]> = (0..nodes.len())
        .map(|q| {
            let (i, rest) = (q % (n[0] + 1), q / (n[0] + 1));
            let p = nodes[rest * (n[0] + 1) + (n[0] - i)];
            [-p[0], p[1], p[2]]
        })
        .collect();
    let mut gb = Grid3::try_from_nodes(
        n[0],
        n[1],
        n[2],
        nodes_b.iter().map(|p| p[0]).collect(),
        nodes_b.iter().map(|p| p[1]).collect(),
        nodes_b.iter().map(|p| p[2]).collect(),
    )
    .unwrap();
    set_solids(&mut gb, vec![SolidBox { i: (n[0] - 4)..(n[0] - 2), j: 1..3, k: 1..2 }]);
    let solid = solid_mask(&g);
    let solid_b = solid_mask(&gb);
    let mirror_cell = |c: usize| (c / n[0]) * n[0] + (n[0] - 1 - c % n[0]);
    let cells_b: Vec<Prim3> = (0..cells.len())
        .map(|c| {
            let s = cells[mirror_cell(c)];
            [s[0], -s[1], s[2], s[3], s[4]]
        })
        .collect();
    let mu_t_b: Vec<f64> = (0..cells.len()).map(|c| mu_t[mirror_cell(c)]).collect();
    let wall_b: Vec<[f64; 3]> = (0..cells.len()).map(|c| wall[mirror_cell(c)]).collect();
    let w = padded(&g, &solid, &cells);
    let wb = padded(&gb, &solid_b, &cells_b);
    let (_, _, fvi, fvj, fvk) = run_passes(&g, &solid, &w, &mu_t, &wall);
    let (_, _, fvib, fvjb, fvkb) = run_passes(&gb, &solid_b, &wb, &mu_t_b, &wall_b);
    let (ni, nj, nk) = (n[0], n[1], n[2]);
    for k in 0..nk {
        for j in 0..nj {
            for i in 0..=ni {
                let (a, b) = (fvi[(k * nj + j) * (ni + 1) + i], fvib[(k * nj + j) * (ni + 1) + (ni - i)]);
                // momentum: the vector is mirrored (x flips) and the normal flips
                for (m, f) in [(1, 1.0), (2, -1.0), (3, -1.0)] {
                    close(b[m], f * a[m], 1e-11, &format!("i-face ({i},{j},{k}) comp {m}"));
                }
                close(b[4], -a[4], 1e-11, "i-face energy");
            }
        }
        for j in 0..=nj {
            for i in 0..ni {
                let (a, b) = (fvj[(k * (nj + 1) + j) * ni + i], fvjb[(k * (nj + 1) + j) * ni + (ni - 1 - i)]);
                close(b[1], -a[1], 1e-11, "j-face momentum x");
                close(b[2], a[2], 1e-11, "j-face momentum y");
                close(b[3], a[3], 1e-11, "j-face momentum z");
                close(b[4], a[4], 1e-11, "j-face energy");
            }
        }
    }
    for k in 0..=nk {
        for j in 0..nj {
            for i in 0..ni {
                let (a, b) = (fvk[(k * nj + j) * ni + i], fvkb[(k * nj + j) * ni + (ni - 1 - i)]);
                close(b[1], -a[1], 1e-11, "k-face momentum x");
                close(b[2], a[2], 1e-11, "k-face momentum y");
                close(b[3], a[3], 1e-11, "k-face momentum z");
                close(b[4], a[4], 1e-11, "k-face energy");
            }
        }
    }
}

/// `reflect_grad` is the gradient of the mirror-image field: for a linear field `phi(x) = G x` the field `R phi(R x)` has the gradient `R G R` (velocity) and
/// `R grad T` (temperature), reflecting twice is the identity, and a gradient that is already symmetric about the plane is unchanged.
#[test]
fn reflected_gradient_is_the_gradient_of_the_mirror_image() {
    let mut rng = Rng::new(5);
    for _ in 0..50 {
        let n = {
            let v = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)];
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            [v[0] / l, v[1] / l, v[2] / l]
        };
        let g: Grad3 = std::array::from_fn(|_| rng.range(-1.0, 1.0));
        let rn = |x: [f64; 3]| {
            let d = x[0] * n[0] + x[1] * n[1] + x[2] * n[2];
            [x[0] - 2.0 * d * n[0], x[1] - 2.0 * d * n[1], x[2] - 2.0 * d * n[2]]
        };
        // phi_g(x) = R phi(R x) for the linear phi: velocity u_a = sum_b G[a][b] x_b, T = grad T . x
        let phi = |x: [f64; 3]| -> [f64; 4] { std::array::from_fn(|m| (0..3).map(|b| g[3 * m + b] * x[b]).sum()) };
        let phi_g = |x: [f64; 3]| -> [f64; 4] {
            let p = phi(rn(x));
            let v = rn([p[0], p[1], p[2]]);
            [v[0], v[1], v[2], p[3]]
        };
        let rg = reflect_grad(&g, n);
        let h = 0.37;
        for b in 0..3 {
            let mut e = [0.0; 3];
            e[b] = h;
            let (p1, p0) = (phi_g(e), phi_g([0.0; 3]));
            for m in 0..4 {
                close((p1[m] - p0[m]) / h, rg[3 * m + b], 1e-13, "gradient of the mirror image");
            }
        }
        let back = reflect_grad(&rg, n);
        for q in 0..12 {
            close(back[q], g[q], 1e-13, "reflect twice");
        }
    }
}

/// A symmetry plane carries only the normal stress `tau_nn`: no shear and no heat flux when the sides are flagged as symmetry; unflagged, the unreflected ghost gradient leaves the shear `mu dw/dx`.
#[test]
fn symmetry_plane_carries_normal_stress_only() {
    let h = [0.1, 0.1, 0.1];
    let n = [5, 4, 4];
    let g = box_grid(n, h);
    let solid = vec![false; g.ni * g.nj * g.nk];
    // mirror-symmetric about z = 0: u, v even in z, w odd, T even; the cell centres are at z = (k + 1/2) h with the plane at z = 0 as k = 0 face
    let state = |x: [f64; 3]| -> Prim3 {
        [1.0, 0.3 + 0.4 * x[0] + 0.2 * x[2] * x[2], 0.1 * x[1], 0.5 * x[2] * (1.0 + x[0]), (1.0 + 0.3 * x[0] + 0.1 * x[2] * x[2]) / GAMMA]
    };
    let (ni, nj, nk) = (n[0], n[1], n[2]);
    let ng = NG as isize;
    let mut w = vec![[0.0; 5]; (ni + 2 * NG) * (nj + 2 * NG) * (nk + 2 * NG)];
    for k in -ng..nk as isize + ng {
        for j in -ng..nj as isize + ng {
            for i in -ng..ni as isize + ng {
                w[pidx3(ni, nj, nk, i, j, k)] = state([(i as f64 + 0.5) * h[0], (j as f64 + 0.5) * h[1], (k as f64 + 0.5) * h[2]]);
            }
        }
    }
    let mu_t = vec![0.0; solid.len()];
    let sym = [false, false, false, false, true, false];
    let (_, _, _, _, fvk) = run_passes_sym(&g, &solid, &w, &mu_t, &[], &sym);
    let (_, _, _, _, fvk_plain) = run_passes_sym(&g, &solid, &w, &mu_t, &[], &[false; 6]);
    let mut shear_plain = 0.0f64;
    for j in 0..nj {
        for i in 0..ni {
            let f = fvk[g.cell(i, j, 0)];
            assert!(f[1].abs() < 1e-15 && f[2].abs() < 1e-15 && f[4].abs() < 1e-15, "plane k = 0 face ({i},{j}): {f:?}");
            assert!(f[3].abs() > 1e-6, "the normal stress is there: {f:?}");
            shear_plain = shear_plain.max(fvk_plain[g.cell(i, j, 0)][1].abs());
        }
    }
    assert!(shear_plain > 1e-7, "the unflagged plane has a shear of {shear_plain:e}");
}

/// The adiabatic wall carries no heat flux on a sheared grid (`x += 0.4 y`): the ghost is mirrored in the face plane, so the tangential temperature gradient never leaks into the normal flux.
#[test]
fn adiabatic_wall_has_no_heat_flux_on_a_sheared_grid() {
    let (ni, nj, nk) = (6, 5, 3);
    let (mut x, mut y, mut z) = (vec![], vec![], vec![]);
    for k in 0..=nk {
        for j in 0..=nj {
            for i in 0..=ni {
                x.push(0.1 * i as f64 + 0.04 * j as f64);
                y.push(0.05 * j as f64);
                z.push(0.1 * k as f64);
            }
        }
    }
    let mut g = Grid3::try_from_nodes(ni, nj, nk, x, y, z).unwrap();
    set_solids(&mut g, vec![SolidBox { i: 0..ni, j: 0..1, k: 0..nk }]);
    let solid = solid_mask(&g);
    // T varies along the wall (x) and away from it; rho uniform; no velocity
    let cells: Vec<Prim3> = (0..ni * nj * nk).map(|c| [1.0, 0.0, 0.0, 0.0, (1.0 + 0.8 * g.xc[c][0] + 0.5 * g.xc[c][1]) / GAMMA]).collect();
    let w = padded(&g, &solid, &cells);
    let mu_t = vec![0.0; solid.len()];
    let (_, _, _, fvj, _) = run_passes(&g, &solid, &w, &mu_t, &[]);
    for k in 0..nk {
        for i in 0..ni {
            let (q, face) = face_of(&g, 1, i, 1, k);
            assert!(face.n[0].abs() < 1e-12 && (face.n[1] - 1.0).abs() < 1e-12, "the wall face is horizontal: {:?}", face.n);
            assert!(fvj[q][4].abs() < 1e-15, "heat flux through the adiabatic wall: {:e}", fvj[q][4]);
        }
    }
}

/// `diffusion_rate` and the face `lambda` on a box of cell sizes `h`: `2 lv A_d^2 / V = 2 lv h_a h_b / h_d` per direction, and `gamma (mu / Pr + mu_t / Pr_t) / (rho d)` per face,
/// 0 on faces that carry no flux.
#[test]
fn diffusion_rates_and_face_lambdas_of_a_box() {
    let h = [0.1, 0.2, 0.3];
    let n = [4, 4, 4];
    let mut g = box_grid(n, h);
    set_solids(&mut g, vec![SolidBox { i: 1..2, j: 1..2, k: 1..2 }]);
    let solid = solid_mask(&g);
    let (rho, p) = (1.3, 0.9);
    let cells = vec![[rho, 0.2, 0.0, 0.0, p]; solid.len()];
    let w = padded(&g, &solid, &cells);
    let mu: Vec<f64> = vec![VISC.mu(temperature3(&cells[0])); solid.len()];
    let mu_t: Vec<f64> = (0..solid.len()).map(|c| 1e-4 * (1 + c % 3) as f64).collect();
    let dirs = face_dirs(&g, &solid, &[false; 6]);
    let c = g.cell(2, 2, 2);
    let rates = diffusion_rates(&g, 2, 2, 2, mu[c], mu_t[c], rho);
    let lv = GAMMA * (mu[c] / PRANDTL + mu_t[c] / PRANDTL_T) / rho;
    for (dir, rate) in rates.iter().enumerate() {
        close(*rate, 2.0 * lv * h[(dir + 1) % 3] * h[(dir + 2) % 3] / h[dir], 1e-12, "diffusion rate");
        let (_, f) = face_of(&g, dir, 2, 2, 2);
        close(*rate, crate::solver::axisymmetric::viscous::diffusion_rate(mu[c], mu_t[c], rho, f.area, g.vol[c]), 1e-12, "the 2D formula");
    }
    let (mut li, mut lj, mut lk) = (vec![0.0; g.iface.len()], vec![0.0; g.jface.len()], vec![0.0; g.kface.len()]);
    lambda_pass(&g, &solid, &w, &dirs, &mu, &mu_t, &[], None, &mut li, &mut lj, &mut lk);
    // interior face between two fluid cells: d = h
    let (q, _) = face_of(&g, 0, 3, 2, 2);
    let (mu_f, mut_f) = (mu[c], 0.5 * (mu_t[g.cell(2, 2, 2)] + mu_t[g.cell(3, 2, 2)]));
    close(li[q], GAMMA * (mu_f / PRANDTL + mut_f / PRANDTL_T) / (rho * h[0]), 1e-12, "interior face lambda");
    // a wall face (the solid cell (1,1,1) below the fluid cell (1,2,1) in j) has d = h as well and takes the wall ghost: the same mu, mu_t of the fluid cell
    // with the face eddy viscosity 0 (smooth wall: `wall` empty)
    let (qw, _) = face_of(&g, 1, 1, 2, 1);
    close(lj[qw], GAMMA * mu[c] / PRANDTL / (rho * h[1]), 1e-12, "wall face lambda (mu_t,w = 0)");
    assert!(dirs.j[qw].noslip);
    // a face between two solid cells carries nothing; the face between solid (1,1,1) and the fluid (0,1,1) is a wall
    let (q_in, _) = face_of(&g, 0, 1, 1, 1);
    assert!(dirs.i[q_in].noslip && li[q_in] > 0.0);
    // lambda_pass and the single-face function agree, `face_lambdas` returns the lower and upper face of a cell
    let (lo, hi) = face_lambdas(&g, &solid, &w, &dirs, &mu, &mu_t, &[], None, 0, 2, 2, 2);
    assert_eq!((lo, hi), (li[face_of(&g, 0, 2, 2, 2).0], li[face_of(&g, 0, 3, 2, 2).0]));
}
