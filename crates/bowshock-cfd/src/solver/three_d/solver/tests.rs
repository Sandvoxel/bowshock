use super::*;
use crate::solver::axisymmetric::grid::{cone_grid, ConeGridParams, Grid};
use crate::solver::three_d::flux::tests::Rng;
use crate::solver::three_d::gas::freestream3;
use crate::solver::three_d::grid::{revolve, AxisRun, Part, SolidBox};

fn cfg(fs: Prim3, scheme: Scheme3, limiter: Limiter) -> Config3 {
    Config3 { freestream: fs, cfl: 0.5, limiter, first_order_iters: 0, low_mach: false, scheme }
}

fn max_du(s: &Solver3, q0: &Cons3) -> f64 {
    s.u.iter().flat_map(|q| (0..5).map(move |k| (q[k] - q0[k]).abs())).fold(0.0, f64::max)
}

#[test]
fn freestream_is_preserved() {
    let (ni, nj, nk) = (8, 8, 8);
    let mut rng = Rng::new(0x1234_5678);
    let (mut x, mut r) = (vec![0.0; (ni + 1) * (nj + 1)], vec![0.0; (ni + 1) * (nj + 1)]);
    for j in 0..=nj {
        for i in 0..=ni {
            let n = j * (ni + 1) + i;
            let (mut xx, mut rr) = (i as f64 / ni as f64, j as f64 / nj as f64);
            if i > 0 && i < ni && j > 0 && j < nj {
                xx += 0.1 * (2.0 * rng.next() - 1.0) / ni as f64;
                rr += 0.1 * (2.0 * rng.next() - 1.0) / nj as f64;
            }
            x[n] = xx;
            r[n] = rr;
        }
    }
    let g2 = Grid::try_from_nodes(ni, nj, x, r).unwrap();
    let theta: Vec<f64> = (0..=nk)
        .map(|k| {
            let s = k as f64 / nk as f64;
            std::f64::consts::PI * (s - 0.06 * (2.0 * std::f64::consts::PI * s).sin())
        })
        .collect();
    let mut g3 = revolve(&g2, nk, &theta).unwrap();
    g3.axis = vec![AxisRun { j: 0, i: 0..ni }];
    let fs = freestream3(0.8, 6f64.to_radians());
    let q0 = prim_to_cons3(&fs);
    for (name, scheme) in
        [("explicit", Scheme3::Explicit), ("implicit", Scheme3::Implicit(ImplicitParams { cfl_max: 20.0, growth: 5.0, ..ImplicitParams::DEFAULT }))]
    {
        let mut s = Solver3::new(g3.clone(), cfg(fs, scheme, Limiter::VanAlbada));
        s.step();
        let worst = max_du(&s, &q0);
        println!("free-stream {name}: max |dU| = {worst:e}");
        assert!(worst <= 1e-12, "{name}: {worst:e}");
    }
}

fn cone2d(ni: usize, nj: usize) -> Grid {
    cone_grid(&ConeGridParams { ni, nj, theta: 15f64.to_radians(), length: 1.0, x_up: -0.5, h_start: 1.0, h_end: 1.0, cluster: 1.5 })
}

fn n_up(g: &Grid) -> usize {
    (0..g.ni).filter(|&i| g.x[i + 1] <= 1e-12).count()
}

fn cone3(g2: &Grid, nk: usize) -> Grid3 {
    let theta: Vec<f64> = (0..=nk).map(|k| std::f64::consts::PI * k as f64 / nk as f64).collect();
    let mut g = revolve(g2, nk, &theta).unwrap();
    g.axis = vec![AxisRun { j: 0, i: 0..n_up(g2) }];
    g
}

#[test]
fn axisymmetric_flow_stays_axisymmetric() {
    let g2 = cone2d(32, 16);
    let nk = 8;
    let g3 = cone3(&g2, nk);
    let fs = freestream3(2.0, 0.0);
    // The scheme is rotation-equivariant, so the azimuthal velocity stays at roundoff for Minmod and first order; the smooth van Albada limiter is discontinuous at `b = 0`,
    // where a roundoff sign flip seeds ~1e-11 azimuthal velocity in the first step (no growth).
    let ip = ImplicitParams { cfl_max: 20.0, ..ImplicitParams::DEFAULT };
    // The implicit scheme (two defect-correction passes) amplifies roundoff in the azimuthal direction by ~1e5 in the
    // far-field corner before it saturates at ~5e-11 (1e-13 with `sub_iters = 1`); the converged solution is unaffected.
    for (scheme, lim, tol, tol_p) in [
        (Scheme3::Explicit, Limiter::Minmod, 1e-12, 1e-10),
        (Scheme3::Implicit(ip), Limiter::Minmod, 1e-9, 1e-10),
        (Scheme3::Explicit, Limiter::VanAlbada, 1e-9, 1e-8),
    ] {
        let mut s = Solver3::new(g3.clone(), cfg(fs, scheme, lim));
        for _ in 0..50 {
            s.step();
        }
        let (mut az, mut dp) = (0.0f64, 0.0f64);
        for k in 0..nk {
            for j in 0..g3.nj {
                for i in 0..g3.ni {
                    let c = g3.cell(i, j, k);
                    let w = cons_to_prim3(&s.u[c]);
                    let xc = g3.xc[c];
                    let th = xc[1].atan2(xc[2]);
                    az = az.max((w[2] * th.cos() - w[3] * th.sin()).abs());
                    let w0 = cons_to_prim3(&s.u[g3.cell(i, j, 0)]);
                    dp = dp.max((w[4] - w0[4]).abs());
                }
            }
        }
        println!("symmetry {scheme:?} {lim:?}: max azimuthal velocity {az:e}, max pressure spread over k {dp:e}");
        assert!(az <= tol && dp <= tol_p, "{az:e} {dp:e}");
    }
}

/// Wall `Cp` (first fluid cell) of the 3D solver at `k = 0` and of the 2D solver, converged; max over wall cells of the difference.
fn cone_error(nk: usize) -> f64 {
    use crate::solver::axisymmetric::gas::{cons_to_prim, freestream};
    use crate::solver::axisymmetric::solver::{Bc, Config, Scheme, Solver};
    let g2 = cone2d(40, 20);
    let g3 = cone3(&g2, nk);
    let mach = 2.0;
    let ip = ImplicitParams { cfl_max: 20.0, ..ImplicitParams::DEFAULT };
    let mut s3 = Solver3::new(g3, Config3 { first_order_iters: 50, ..cfg(freestream3(mach, 0.0), Scheme3::Implicit(ip), Limiter::VanAlbada) });
    let mut s2 = Solver::new(
        cone2d(40, 20),
        Config {
            cfl: 0.5,
            limiter: Limiter::VanAlbada,
            freestream: freestream(mach),
            bc: [Bc::Characteristic, Bc::Characteristic, Bc::SlipWall, Bc::Characteristic],
            first_order_iters: 50,
        },
    );
    s2.set_scheme(Scheme::Implicit(ip));
    let (mut r0, mut r) = (0.0, f64::INFINITY);
    for it in 0..3000 {
        r = s2.step();
        if it == 20 {
            r0 = r;
        }
        if it > 20 && r < 1e-6 * r0 {
            break;
        }
    }
    println!("2D residual {r:e} (r0 {r0:e}) after {} iterations", s2.iter);
    let (mut r0, mut r) = (0.0, f64::INFINITY);
    let t0 = std::time::Instant::now();
    for it in 0..3000 {
        r = s3.step();
        if it == 20 {
            r0 = r;
        }
        if it > 20 && r < 1e-6 * r0 {
            break;
        }
    }
    let us = t0.elapsed().as_secs_f64() * 1e6 / (s3.iter as f64 * s3.u.len() as f64);
    println!("3D nk={nk}: {us:.2} us per cell per implicit iteration ({} cells, {} threads)", s3.u.len(), rayon::current_num_threads());
    println!("3D nk={nk} residual {r:e} (r0 {r0:e}) after {} iterations", s3.iter);
    let (pinf, q) = (1.0 / crate::solver::three_d::gas::GAMMA, 0.5 * mach * mach);
    let mut e = 0.0f64;
    for i in n_up(&g2)..g2.ni {
        let cp2 = (cons_to_prim(&s2.u[i])[3] - pinf) / q;
        let cp3 = (cons_to_prim3(&s3.u[s3.grid.cell(i, 0, 0)])[4] - pinf) / q;
        e = e.max((cp3 - cp2).abs());
    }
    e
}

#[test]
fn wall_cp_converges_to_the_2d_solution() {
    let (e16, e32) = (cone_error(16), cone_error(32));
    println!("cone wall Cp error vs 2D: e(16) = {e16:e}, e(32) = {e32:e}, ratio {:.3}", e32 / e16);
    assert!(e16 <= 1e-2, "e(16) = {e16:e}");
    assert!(e32 <= 0.4 * e16, "e(32) = {e32:e} vs e(16) = {e16:e}");
}

/// Rectangular (aligned) revolved grid with one solid box.
pub(crate) fn fin_grid() -> Grid3 {
    let (ni, nj, nk) = (10, 8, 8);
    let (mut x, mut r) = (vec![0.0; (ni + 1) * (nj + 1)], vec![0.0; (ni + 1) * (nj + 1)]);
    for j in 0..=nj {
        for i in 0..=ni {
            x[j * (ni + 1) + i] = 2.0 * i as f64 / ni as f64;
            r[j * (ni + 1) + i] = j as f64 / nj as f64;
        }
    }
    let g2 = Grid::try_from_nodes(ni, nj, x, r).unwrap();
    let theta: Vec<f64> = (0..=nk).map(|k| std::f64::consts::PI * k as f64 / nk as f64).collect();
    let mut g = revolve(&g2, nk, &theta).unwrap();
    g.axis = vec![AxisRun { j: 0, i: 0..ni }];
    g.mark_solid(SolidBox { i: 3..5, j: 0..3, k: 3..4 }, Some(Part::Fin(0)));
    g
}

#[test]
fn fin_wall_is_impermeable_and_the_run_converges() {
    let g = fin_grid();
    let fs = freestream3(2.0, 0.0);
    let mut s = Solver3::new(g.clone(), cfg(fs, Scheme3::Implicit(ImplicitParams { cfl_max: 20.0, ..ImplicitParams::DEFAULT }), Limiter::VanAlbada));
    s.cfg.first_order_iters = 50;
    let (mut rmax, mut rn) = (0.0f64, 0.0);
    for _ in 0..200 {
        rn = s.step();
        rmax = rmax.max(rn);
    }
    let q0 = prim_to_cons3(&fs);
    assert!(s.u.iter().flatten().all(|v| v.is_finite()));
    println!("fin wall: residual max {rmax:e} -> {rn:e} (drop {:.2} orders)", (rmax / rn).log10());
    assert!(rn <= 1e-2 * rmax, "{rmax:e} -> {rn:e}");
    // solid cells untouched
    for k in 3..4 {
        for j in 0..3 {
            for i in 3..5 {
                assert_eq!(s.u[g.cell(i, j, k)], q0);
            }
        }
    }
    s.eval_residual();
    let scale = fs[0] * fs[1];
    let mut worst = 0.0f64;
    let mut nwall = 0;
    for k in 0..g.nk {
        for j in 0..g.nj {
            for i in 0..=g.ni {
                let a = i > 0 && s.solid[g.cell(i - 1, j, k)];
                let b = i < g.ni && s.solid[g.cell(i, j, k)];
                if a != b {
                    worst = worst.max(s.fi[(k * g.nj + j) * (g.ni + 1) + i][0].abs());
                    nwall += 1;
                }
            }
        }
        for j in 0..=g.nj {
            for i in 0..g.ni {
                let a = j > 0 && s.solid[g.cell(i, j - 1, k)];
                let b = j < g.nj && s.solid[g.cell(i, j, k)];
                if a != b {
                    worst = worst.max(s.fj[(k * (g.nj + 1) + j) * g.ni + i][0].abs());
                    nwall += 1;
                }
            }
        }
    }
    for k in 0..=g.nk {
        for j in 0..g.nj {
            for i in 0..g.ni {
                let a = k > 0 && s.solid[g.cell(i, j, k - 1)];
                let b = k < g.nk && s.solid[g.cell(i, j, k)];
                if a != b {
                    worst = worst.max(s.fk[(k * g.nj + j) * g.ni + i][0].abs());
                    nwall += 1;
                }
            }
        }
    }
    println!("fin wall: {nwall} wall faces, max |F[0]| = {worst:e} (rho u = {scale})");
    assert!(nwall > 0 && worst <= 1e-14 * scale, "{worst:e}");
}

/// A grid whose first row off the axis is a sliver (`r` of a few `1e-5` against cells `0.2` long, as ahead of the nose of a wall-resolved grid), `nk` cells over `span`.
fn sliver_grid(nk: usize, span: f64, sym: Symmetry) -> Grid3 {
    let (ni, nj) = (5, 6);
    let rr = [0.0, 1e-4, 1e-2, 0.1, 0.3, 0.6, 1.0];
    let (mut x, mut r) = (vec![0.0; (ni + 1) * (nj + 1)], vec![0.0; (ni + 1) * (nj + 1)]);
    for j in 0..=nj {
        for i in 0..=ni {
            x[j * (ni + 1) + i] = i as f64 / ni as f64;
            r[j * (ni + 1) + i] = rr[j];
        }
    }
    let g2 = Grid::try_from_nodes(ni, nj, x, r).unwrap();
    let theta: Vec<f64> = (0..=nk).map(|k| (k as f64 / nk as f64 - 0.5) * span).collect();
    let mut g3 = revolve(&g2, nk, &theta).unwrap();
    g3.axis = vec![AxisRun { j: 0, i: 0..ni }];
    g3.sym = sym;
    g3
}

/// The cells of an axis run do not count in the density residual: a residual of `1e6` in them leaves the norm of the cells off the axis (`1`) as it is.
#[test]
fn axis_cells_are_left_out_of_the_residual_norm() {
    let g3 = sliver_grid(4, std::f64::consts::PI, Symmetry::Half);
    let (ni, nj) = (g3.ni, g3.nj);
    let mut s = Solver3::new(g3, cfg(freestream3(0.5, 0.0), Scheme3::Explicit, Limiter::VanAlbada));
    for (c, r) in s.res.iter_mut().enumerate() {
        r[0] = if (c / ni) % nj == 0 { 1e6 } else { 1.0 };
    }
    let n = s.density_residual();
    assert!((n - 1.0).abs() < 1e-12, "{n:e}");
}

/// The time step of a wedge's axis cells is `WEDGE_AXIS_DT r_c / c` where the CFL step is larger; the rows above and the axis cells of a grid that is not a wedge
/// (their `k` faces are in the step) are not limited.
#[test]
fn wedge_axis_time_step_is_limited_by_the_radial_source() {
    let fs = freestream3(0.1, 0.0);
    let c_inf = sound_speed3(&fs);
    let implicit = Scheme3::Implicit(ImplicitParams { cfl_max: 50.0, ..ImplicitParams::DEFAULT });
    let mut wedge = Solver3::new(sliver_grid(1, 0.0873, Symmetry::Wedge), cfg(fs, implicit, Limiter::VanAlbada));
    wedge.eval_residual();
    wedge.compute_dt(50.0, DtMode::Sum, f64::INFINITY);
    let ni = wedge.grid.ni;
    for i in 0..ni {
        let x = wedge.grid.xc[i];
        let cap = WEDGE_AXIS_DT * x[1].hypot(x[2]) / c_inf;
        assert!((wedge.dt[i] - cap).abs() <= 1e-9 * cap, "axis cell {i}: dt {:e} vs {cap:e}", wedge.dt[i]);
        let above = wedge.grid.xc[ni + i];
        let cap_above = WEDGE_AXIS_DT * above[1].hypot(above[2]) / c_inf;
        assert!(wedge.dt[ni + i] > 2.0 * cap_above, "the row above is limited: dt {:e} vs {cap_above:e}", wedge.dt[ni + i]);
    }
    let mut half = Solver3::new(sliver_grid(2, std::f64::consts::PI, Symmetry::Half), cfg(fs, implicit, Limiter::VanAlbada));
    half.eval_residual();
    half.compute_dt(50.0, DtMode::Sum, f64::INFINITY);
    let x = half.grid.xc[0];
    let cap = WEDGE_AXIS_DT * x[1].hypot(x[2]) / c_inf;
    assert!(half.dt[0] > 1.5 * cap, "the axis cell of a half domain is limited: dt {:e} vs {cap:e}", half.dt[0]);
}

/// `ImplicitParams::dt_k_cap`: `CFL V / (L_i + L_j + min(L_k, cap (L_i + L_j)))` is never below the sum's step, equals it where `L_k <= cap (L_i + L_j)`, grows with a falling cap
/// where the narrow azimuthal cells make `L_k` the largest rate, and an infinite cap is the sum.
#[test]
fn capped_k_time_step_is_bounded_by_the_sum() {
    let fs = freestream3(0.5, 0.0);
    let implicit = Scheme3::Implicit(ImplicitParams { cfl_max: 50.0, ..ImplicitParams::DEFAULT });
    let mut s = Solver3::new(sliver_grid(4, 1.0, Symmetry::Half), cfg(fs, implicit, Limiter::VanAlbada));
    s.eval_residual();
    s.compute_dt(50.0, DtMode::Sum, f64::INFINITY);
    let sum = s.dt.clone();
    s.compute_dt(50.0, DtMode::Sum, 4.0);
    let cap4 = s.dt.clone();
    s.compute_dt(50.0, DtMode::Sum, 1.0);
    let cap1 = s.dt.clone();
    let (mut larger, mut equal) = (0, 0);
    for c in 0..sum.len() {
        assert!(cap4[c] >= sum[c] * (1.0 - 1e-12) && cap1[c] >= cap4[c] * (1.0 - 1e-12), "cell {c}: {:e} {:e} {:e}", sum[c], cap4[c], cap1[c]);
        if cap1[c] > sum[c] * (1.0 + 1e-9) {
            larger += 1;
        } else {
            equal += 1;
        }
    }
    assert!(larger > 0 && equal > 0, "the cap acts in {larger} cells and not in {equal}");
}

/// `restore` of a `snapshot` taken mid-run gives back the run: the same steps afterwards reach the same state, the conserved variables bit for bit (the residual norms
/// to the order of the parallel sum).
#[test]
fn a_snapshot_restores_the_run_exactly() {
    let g3 = cone3(&cone2d(24, 12), 6);
    let fs = freestream3(2.0, 3f64.to_radians());
    let ip = ImplicitParams { cfl_max: 10.0, ..ImplicitParams::DEFAULT };
    let mut s = Solver3::new(g3, cfg(fs, Scheme3::Implicit(ip), Limiter::Minmod));
    for _ in 0..4 {
        s.step();
    }
    let snap = s.snapshot();
    let first: Vec<f64> = (0..6).map(|_| s.step()).collect();
    let u_first = s.u.clone();
    s.restore(&snap);
    assert_eq!((s.iter, s.ramp_k), (4, 4));
    let again: Vec<f64> = (0..6).map(|_| s.step()).collect();
    for (a, b) in first.iter().zip(&again) {
        assert!((a - b).abs() <= 1e-12 * a.abs(), "the residuals of the repeated steps: {a} vs {b}");
    }
    assert_eq!(u_first, s.u, "the state after the repeated steps");
}
