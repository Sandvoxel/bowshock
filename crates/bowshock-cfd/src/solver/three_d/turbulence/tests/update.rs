use super::*;

const ALL_INF: ScalarSides = [ScalarBc::Inf; 6];

/// A jittered grid with a solid block, a smooth state with random perturbation and positive random scalars: the generic test case.
pub(super) fn random_case(rng: &mut Rng, ks: f64) -> (Vec<[f64; 3]>, [usize; 3], Vec<Prim3>, Vec<[f64; 2]>, Vec<f64>) {
    let n = [8, 7, 6];
    let mut nodes = vec![];
    for k in 0..=n[2] {
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let jit = |r: &mut Rng| r.range(-0.1, 0.1);
                nodes.push([0.05 * i as f64 + 0.05 * jit(rng), 0.04 * j as f64 + 0.04 * jit(rng) + 0.01 * i as f64, 0.05 * k as f64 + 0.05 * jit(rng)]);
            }
        }
    }
    let nc = n[0] * n[1] * n[2];
    let cells: Vec<Prim3> =
        (0..nc).map(|_| [rng.range(0.8, 1.2), rng.range(-0.4, 0.9), rng.range(-0.3, 0.3), rng.range(-0.3, 0.3), rng.range(0.6, 1.1)]).collect();
    let turb: Vec<[f64; 2]> = (0..nc).map(|_| [10f64.powf(rng.range(-6.0, -2.0)), 10f64.powf(rng.range(0.0, 2.0))]).collect();
    let ks = (0..nc).map(|c| if c % 3 == 0 { ks } else { 0.0 }).collect();
    (nodes, n, cells, turb, ks)
}

pub(super) fn grid_with_solid(nodes: &[[f64; 3]], n: [usize; 3]) -> Grid3 {
    let mut g = Grid3::try_from_nodes(
        n[0],
        n[1],
        n[2],
        nodes.iter().map(|p| p[0]).collect(),
        nodes.iter().map(|p| p[1]).collect(),
        nodes.iter().map(|p| p[2]).collect(),
    )
    .unwrap();
    set_solids(&mut g, vec![SolidBox { i: 3..5, j: 0..3, k: 2..4 }]);
    g
}

/// A uniform stream with free-stream scalars and `Inf` ghosts has no transport residual and the update only decays (sources); the decrement is uniform away from the boundaries,
/// where frozen far-field ghosts add inflow mass flow and conductance to the diagonal and damp it (the corner cell by half); `mu_t` is the `rho k / omega` of the new scalars.
#[test]
fn free_stream_has_no_transport_residual_and_stays_uniform() {
    let model = Sst::new(SST_RE);
    let g = box_grid([7, 6, 5], [0.1, 0.12, 0.09]);
    let nc = 7 * 6 * 5;
    let cells = vec![[1.1, 0.8, 0.1, -0.05, 0.9]; nc];
    let inf = model.inf();
    let case = Case::new(g, &cells, [false; 6], ALL_INF, &[], 0.1, vec![inf; nc], SST_RE);
    let cx = case.input();
    let tg = scalar_gradients(&cx, &model);
    let blend = blends(&cx, &model, &tg);
    let tf = face_data(&cx, &model, &tg, &blend);
    let terms = cell_terms(&cx, &model, &tg, &blend, &tf);
    let rho = 1.1;
    for t in &terms {
        // sources of the free stream: no production (S = 0), decay -beta* rho omega k and -beta rho omega^2 (F1 = 0: the cells have no wall: beta2 / (1 - F1) X = 0)
        let (src, _) = model.terms(
            &CellIn { rho, nu: 0.0, d: f64::INFINITY, phi: inf, grad: [[0.0; 3]; 2], s2: 0.0, mu_t: rho * inf[0] / inf[1], a2: 1.0 },
            &Blend { f1: 0.0, x: 0.0 },
        );
        for e in 0..2 {
            assert!((t.r[e] - src[e]).abs() <= 1e-12 * src[e].abs(), "R_{e} = {:e} vs sources {:e}", t.r[e], src[e]);
        }
    }
    let up = solve_and_update(&cx, &model, &tg, &terms);
    let mid = case.grid.cell(3, 3, 2);
    for c in 0..nc {
        let (i, j, k) = (c % 7, (c / 7) % 6, c / 42);
        for e in 0..2 {
            assert!(up.turb[c][e] > 0.0 && up.turb[c][e] <= inf[e], "scalar {e} grew or vanished: {:e} from {:e}", up.turb[c][e], inf[e]);
            let (dec, dec_mid) = (inf[e] - up.turb[c][e], inf[e] - up.turb[mid][e]);
            if (2..5).contains(&i) && (2..4).contains(&j) && (1..4).contains(&k) {
                assert!((dec - dec_mid).abs() <= 0.1 * dec_mid, "decrement of scalar {e} at cell {c}: {dec:e} vs {dec_mid:e}");
            }
        }
        assert!((up.mu_t[c] / (rho * up.turb[c][0] / up.turb[c][1]) - 1.0).abs() < 1e-12);
    }
}

/// The update of random positive scalars on a jittered grid with a solid block and rough and smooth wall cells keeps `k`, `omega` positive and at least `0.1` of
/// their old values, `mu_t >= 0` and finite, zero in the solid cells, and is deterministic.
#[test]
fn update_keeps_the_scalars_positive_and_finite() {
    let mut rng = Rng::new(11);
    for ks in [0.0, 1e-3] {
        let (nodes, n, cells, turb, ksv) = random_case(&mut rng, ks);
        let case = Case::new(
            grid_with_solid(&nodes, n),
            &cells,
            [false; 6],
            [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell],
            &ksv,
            0.5,
            turb,
            SST_RE,
        );
        let model = Sst::new(SST_RE);
        let cx = case.input();
        let a = update(&cx, &model);
        let b = update(&cx, &model);
        assert_eq!(a.turb, b.turb);
        for c in 0..case.solid.len() {
            if case.solid[c] {
                assert_eq!((a.turb[c], a.mu_t[c]), ([0.0; 2], 0.0));
                continue;
            }
            for e in 0..2 {
                assert!(
                    a.turb[c][e].is_finite() && a.turb[c][e] >= 0.1 * case.turb[c][e],
                    "cell {c} scalar {e}: {:e} from {:e}",
                    a.turb[c][e],
                    case.turb[c][e]
                );
            }
            assert!(a.mu_t[c].is_finite() && a.mu_t[c] >= 0.0 && a.mu_t[c] <= 1e5 / SST_RE);
        }
        assert!(a.rnorm.iter().all(|r| r.is_finite() && *r >= 0.0));
    }
}

/// The update does not depend on the orientation of the coordinate axes: rotating (or mirroring) the grid and the velocity vectors leaves `k`, `omega` and `mu_t`
/// unchanged to roundoff (the scalar gradients, the strain, the wall distance and the wall treatment are all invariants; line solves run along the grid lines).
#[test]
fn update_is_invariant_under_rotations_and_mirror_images() {
    let mut rng = Rng::new(5);
    let (nodes, n, cells, turb, ksv) = random_case(&mut rng, 5e-4);
    let model = Sst::new(SST_RE);
    let bc = [ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell];
    let base = Case::new(grid_with_solid(&nodes, n), &cells, [false; 6], bc, &ksv, 0.3, turb.clone(), SST_RE);
    let a = update(&base.input(), &model);
    for trial in 0..4 {
        let mut q = random_rotation(&mut rng);
        if trial >= 2 {
            // reflect about x = 0 as well
            for r in q.iter_mut() {
                r[0] = -r[0];
            }
        }
        let nodes_b: Vec<[f64; 3]> = nodes.iter().map(|p| rot(&q, *p)).collect();
        let cells_b: Vec<Prim3> = cells
            .iter()
            .map(|c| {
                let v = rot(&q, [c[1], c[2], c[3]]);
                [c[0], v[0], v[1], v[2], c[4]]
            })
            .collect();
        let case = Case::new(grid_with_solid(&nodes_b, n), &cells_b, [false; 6], bc, &ksv, 0.3, turb.clone(), SST_RE);
        let b = update(&case.input(), &model);
        for c in 0..case.solid.len() {
            for e in 0..2 {
                assert!(
                    (a.turb[c][e] - b.turb[c][e]).abs() <= 1e-9 * a.turb[c][e].abs(),
                    "trial {trial} cell {c} scalar {e}: {:e} vs {:e}",
                    a.turb[c][e],
                    b.turb[c][e]
                );
            }
            assert!((a.mu_t[c] - b.mu_t[c]).abs() <= 1e-9 * a.mu_t[c].abs() + 1e-30, "trial {trial} cell {c} mu_t");
        }
    }
}

/// Timing of the 3D kernels on a `100 x 100 x 50` = 0.5 M cell grid with two solid blocks (`--ignored --no-capture`).
#[test]
#[ignore = "timing"]
fn timing_of_half_a_million_cells() {
    use std::time::Instant;
    let n = [100, 100, 50];
    let mut g = box_grid(n, [0.02, 0.02, 0.04]);
    set_solids(&mut g, vec![SolidBox { i: 20..80, j: 20..80, k: 0..24 }, SolidBox { i: 10..14, j: 10..90, k: 24..50 }]);
    let solid = solid_mask(&g);
    let nc = solid.len();
    let re_c = 1.0e6;
    let mut rng = Rng::new(1);
    let cells: Vec<Prim3> = (0..nc)
        .map(|c| {
            let x = g.xc[c];
            [1.0 + 0.1 * (3.0 * x[0]).sin(), 0.8 + 0.1 * (2.0 * x[1]).cos(), 0.05 * (x[2] * 5.0).sin(), 0.02 * rng.range(-1.0, 1.0), 0.7]
        })
        .collect();
    let w = padded(&g, &solid, &cells);
    let model = Sst::new(re_c);
    let t = Instant::now();
    let dirs = face_dirs(&g, &solid, &[false; 6]);
    let t_dirs = t.elapsed();
    let t = Instant::now();
    let dwall = wall_distance3(&g, &solid, &wall_faces(&g, &solid));
    let t_dist = t.elapsed();
    let (mut grad, mut mu) = (vec![[0.0; 12]; nc], vec![0.0; nc]);
    let t = Instant::now();
    cell_pass(&visc(re_c), &g, &solid, &w, None, &mut grad, &mut mu);
    let t_cell = t.elapsed();
    let mut wall = vec![[0.0; 3]; nc];
    let t = Instant::now();
    wall_state_pass(&g, &solid, &dirs, &w, &mu, &dwall, &[], &[], None, false, &mut wall);
    let t_wall = t.elapsed();
    let mu_t = vec![1e-5; nc];
    let (mut fi, mut fj, mut fk) = (vec![[0.0; 5]; g.iface.len()], vec![[0.0; 5]; g.jface.len()], vec![[0.0; 5]; g.kface.len()]);
    let t = Instant::now();
    face_pass(&g, &solid, &w, &dirs, &grad, &mu, &mu_t, &wall, None, &mut fi, &mut fj, &mut fk);
    let t_face = t.elapsed();
    // mass flux for the update
    let f = [0, 1, 2].map(|dir| {
        let [n0, n1, n2] = face_shape(&g, dir);
        let mut v = vec![[0.0; 5]; n0 * n1 * n2];
        map_faces(&g, dir, &mut v, |i, j, k, _| match face_sides3(&g, &solid, &w, None, dir, i, j, k) {
            Some(s) => {
                let n = face_of(&g, dir, i, j, k).1.n;
                let mf = |w: &Prim3| w[0] * (w[1] * n[0] + w[2] * n[1] + w[3] * n[2]);
                [0.5 * (mf(&s.l.w) + mf(&s.r.w)), 0.0, 0.0, 0.0, 0.0]
            }
            None => [0.0; 5],
        });
        v
    });
    let dt = vec![1e-3; nc];
    let turb = vec![model.inf(); nc];
    let cx = TurbIn {
        grid: &g,
        solid: &solid,
        w: &w,
        dirs: &dirs,
        bc: &ALL_INF,
        mu: &mu,
        mu_t: &mu_t,
        grad: &grad,
        wall: &wall,
        iso: None,
        ks: &[],
        gamma: &[],
        law_strain: false,
        law_i_walls: false,
        dwall: &dwall,
        fi: &f[0],
        fj: &f[1],
        fk: &f[2],
        dt: &dt,
        turb: &turb,
    };
    let t = Instant::now();
    let tg = scalar_gradients(&cx, &model);
    let t_grad = t.elapsed();
    let t = Instant::now();
    let blend = blends(&cx, &model, &tg);
    let t_blend = t.elapsed();
    let t = Instant::now();
    let tf = face_data(&cx, &model, &tg, &blend);
    let t_tface = t.elapsed();
    let t = Instant::now();
    let cells = cell_terms(&cx, &model, &tg, &blend, &tf);
    let t_terms = t.elapsed();
    let t = Instant::now();
    let up = solve_and_update(&cx, &model, &tg, &cells);
    let t_solve = t.elapsed();
    let t = Instant::now();
    let up2 = update(&cx, &model);
    let t_update = t.elapsed();
    assert_eq!(up.turb, up2.turb);
    println!("{nc} cells ({} fluid), {} threads", solid.iter().filter(|s| !**s).count(), rayon::current_num_threads());
    println!("viscous: face_dirs (once per grid) {t_dirs:?}, cell_pass {t_cell:?}, face_pass {t_face:?}  (cell_pass + face_pass {:?})", t_cell + t_face);
    println!("walldist (once per grid) {t_dist:?}; wall_state_pass {t_wall:?}");
    println!("turbulence update {t_update:?} = gradients {t_grad:?} + blends {t_blend:?} + face data {t_tface:?} + cell terms {t_terms:?} + solves/update {t_solve:?}");
}

/// The line solves are exact tridiagonal solves along i, j and k, broken at solid cells: random coefficients (zero off-diagonals next to solids, as the kernel builds
/// them) and a random right-hand side, then `A x = rhs` is checked line by line, for the two scalars at once; solid rows return 0.
#[test]
fn line_solves_are_exact_along_all_three_directions_with_solid_breaks() {
    let mut rng = Rng::new(9);
    let n = [6, 5, 4];
    let mut g = box_grid(n, [0.1; 3]);
    set_solids(&mut g, vec![SolidBox { i: 2..3, j: 1..4, k: 0..4 }, SolidBox { i: 0..6, j: 0..1, k: 2..3 }]);
    let solid = solid_mask(&g);
    let nc = solid.len();
    for dir in 0..3 {
        let stride = [1, n[0], n[0] * n[1]][dir];
        let len = n[dir];
        let pos = |c: usize| [c % n[0], (c / n[0]) % n[1], c / (n[0] * n[1])][dir];
        let mut fac = Factor::<2> { lo: vec![[0.0; 2]; nc], d: vec![[1.0; 2]; nc], up: vec![[0.0; 2]; nc] };
        for c in 0..nc {
            if solid[c] {
                continue;
            }
            let lower = pos(c) > 0 && !solid[c - stride];
            let upper = pos(c) + 1 < len && !solid[c + stride];
            for e in 0..2 {
                fac.lo[c][e] = if lower { -rng.range(0.1, 1.0) } else { 0.0 };
                fac.up[c][e] = if upper { -rng.range(0.1, 1.0) } else { 0.0 };
                fac.d[c][e] = 1.0 + rng.range(0.0, 2.0) - fac.lo[c][e] - fac.up[c][e];
            }
        }
        let rhs: Vec<[f64; 2]> = (0..nc).map(|c| if solid[c] { [0.0; 2] } else { [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)] }).collect();
        let mut x = rhs.clone();
        solve_lines(&g, &fac, dir, &mut x);
        for c in 0..nc {
            for e in 0..2 {
                let mut ax = fac.d[c][e] * x[c][e];
                if pos(c) > 0 {
                    ax += fac.lo[c][e] * x[c - stride][e];
                }
                if pos(c) + 1 < len {
                    ax += fac.up[c][e] * x[c + stride][e];
                }
                assert!((ax - rhs[c][e]).abs() < 1e-12, "dir {dir} cell {c} scalar {e}: A x = {ax} vs rhs {}", rhs[c][e]);
            }
            if solid[c] {
                assert_eq!(x[c], [0.0; 2]);
            }
        }
    }
}
