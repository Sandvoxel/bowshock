//! Wedge against the 2D state: laminar wedge, G3 body, residual comparison.

use super::*;

/// What the grid of the wedge looks like: dead cells, walls, axis runs and the fluid / dead faces.
#[test]
#[ignore]
fn wedge_grid_report() {
    let case = g3_case(0.5, 0);
    let c3 = Case3::wedge_of(&case, 0);
    let s = c3.build_solver().unwrap();
    let g = &s.grid;
    let dead = g.part.iter().filter(|&&p| p == bowshock_cfd::solver::three_d::grid::PART_DEAD).count();
    let walls = g.part.iter().filter(|&&p| p != 0 && p != bowshock_cfd::solver::three_d::grid::PART_DEAD).count();
    println!("wedge grid {} x {} x {}: {dead} dead cells, {walls} wall cells", g.ni, g.nj, g.nk);
    println!("axis runs {:?}  wall_j0 {:?}  parts {:?}  sym {:?}  theta_span {}", g.axis, g.wall_j0, g.parts, g.sym, g.theta_span);
    println!("viscous {:?}", case.viscous.map(|v| (v.re_c, v.sutherland, v.wall_i_start)));
    let s2 = case.build_solver();
    println!("2D grid {} x {}", s2.grid.ni, s2.grid.nj);
}

/// G-V1, second half: the laminar wedge body against the 2D CPU state. A laminar low-Reynolds-number case (`RE_C`, Re_d = 0.5 Re_c) on the G3 body's grid
/// of Mach 0.5: both solvers iterate `ITERS` times; `max |dU| / (1 + |U|)` of the converged states at 2 degrees (<= 5e-4) and at 1 degree (a quarter of it).
#[test]
#[ignore]
fn laminar_wedge_matches_the_2d_state() {
    // minimum radii of the cells of the comparison: all cells, and those away from the axis
    const R_MINS: [f64; 3] = [0.0, 0.1, 0.25];
    let re_c: f64 = env("RE_C", 1000.0);
    let iters: usize = env("ITERS", 3000);
    let level: u32 = env("LEVEL", 0);
    let mut case = Case::viscous(0.5, g3_body(), level, Wake::Base, re_c, flight().1, 0.5);
    if let Some(v) = case.viscous.as_mut() {
        v.turbulence = Turbulence::Laminar;
    }
    if std::env::var_os("EULER").is_some() {
        // the Euler equations on the same grid: the geometry and axis of the wedge without the viscous terms
        case.viscous = None;
    }
    let (s2, r2, secs2) = run2(&case, iters, 500);
    println!(
        "G-V1 wedge: 2D after {iters} iterations ({:.1} s): cd p {:.5} f {:.5} base {:.5}  cp_base {:.4}  y+ {:.3}",
        secs2,
        r2.cd_nose + r2.cd_aft.iter().sum::<f64>(),
        r2.cd_friction,
        r2.cd_base,
        r2.cp_base,
        r2.y_plus_max
    );
    let mut worst = Vec::new();
    let mut states: Vec<(f64, Vec<[f64; 4]>)> = Vec::new();
    // the last angle is the reference of the angle convergence
    let degs: Vec<f64> = std::env::var("DEGS").unwrap_or_else(|_| "2,1,0.5".into()).split(',').filter_map(|d| d.parse().ok()).collect();
    let mut grid = None;
    for deg in degs {
        let (c3, mut s3) = build3(&case, deg.to_radians(), level);
        let t0 = Instant::now();
        iterate3(&c3, &mut s3, iters, 500);
        let secs = t0.elapsed().as_secs_f64();
        let f = forces3(&c3, &s3);
        print_worst(&s2, &s3, 4);
        let mut row = Vec::new();
        for r_min in R_MINS {
            let (d, at) = state_difference(&s2, &s3, r_min);
            let m = d[..4].iter().copied().fold(0.0, f64::max);
            println!(
                "G-V1 wedge {deg} deg vs 2D, cells with r >= {r_min}: max |dU|/(1+|U|) {m:.3e} at {at:?} per component {:.2e} {:.2e} {:.2e} {:.2e}  swirl {:.1e}",
                d[0], d[1], d[2], d[3], d[4]
            );
            row.push(m);
        }
        println!("G-V1 wedge {deg} deg ({secs:.1} s): cd p {:.5} f {:.5} base {:.5}  y+ {:.3}", f.cd_pressure, f.cd_friction, f.cd_base, f.y_plus_max);
        worst.push(row);
        states.push((deg, as_2d(&s3)));
        grid = Some(s3.grid.clone());
    }
    // the wedge-angle error: each wedge against the smallest one (its own `O(dtheta^2)` error is in the reference, so the ratio of 2 and 1 degrees is `(4 - 1/4) / (1 - 1/4)` = 5)
    let g = grid.expect("at least one angle");
    let mut angle_err = Vec::new();
    if let Some((ref_deg, reference)) = states.last() {
        for (deg, s) in &states[..states.len() - 1] {
            let e: Vec<f64> = R_MINS.iter().map(|&r| array_difference(reference, s, &g, r)).collect();
            println!("G-V1 wedge {deg} deg against {ref_deg} deg: max |dU|/(1+|U|) {:.3e} (r >= 0), {:.3e} (r >= 0.1), {:.3e} (r >= 0.25)", e[0], e[1], e[2]);
            angle_err.push(e);
        }
    }
    if angle_err.len() >= 2 {
        for (q, r_min) in R_MINS.iter().enumerate() {
            println!("G-V1 wedge: r >= {r_min}: angle error ratio {:.2} (first / second angle)", angle_err[0][q] / angle_err[1][q]);
        }
    }
    assert!(angle_err[0][0] <= 5e-4, "wedge at {} degrees against the smallest wedge: {}", states[0].0, angle_err[0][0]);
}

/// G-V3 on the CPU: the G3 ogive-cylinder RANS case of `tests/viscous.rs` (Mach 0.5, ISA sea level, d = 0.1 m, `Resolution::Coarse`) on the wedge against the 2D solver's CD 0.21300, friction 0.09003, base 0.12257:
/// CD within 2 %, friction within 3 %, base within 4 %, y+ max < 3.
#[test]
#[ignore]
fn g3_ogive_cylinder_rans_on_the_wedge() {
    let iters: usize = env("ITERS", 4000);
    let level: u32 = env("LEVEL", 0);
    let case = g3_case(0.5, level);
    let (c3, mut s3) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, level);
    println!("G-V3: {} x {} cells, Re_c {:.4e}, 2D numerics {:?}", s3.grid.ni, s3.grid.nj, case.viscous.unwrap().re_c, case.numerics.scheme);
    let t0 = Instant::now();
    iterate3(&c3, &mut s3, iters, 250);
    let secs = t0.elapsed().as_secs_f64();
    let f = forces3(&c3, &s3);
    println!(
        "G-V3 3D {iters} iterations ({secs:.1} s, {:.1} ms each): CD {:.5}  friction {:.5}  base {:.5}  pressure {:.5}  cp_base {:.4}  y+ max {:.3}",
        1e3 * secs / iters as f64,
        f.total(),
        f.cd_friction,
        f.cd_base,
        f.cd_pressure,
        -f.cd_base,
        f.y_plus_max
    );
    let (r_cd, r_f, r_b) = (f.total() / 0.21300 - 1.0, f.cd_friction / 0.09003 - 1.0, f.cd_base / 0.12257 - 1.0);
    println!("G-V3 vs 2D reference: CD {:+.2} %  friction {:+.2} %  base {:+.2} %", 100.0 * r_cd, 100.0 * r_f, 100.0 * r_b);
    assert!(r_cd.abs() < 0.02 && r_f.abs() < 0.03 && r_b.abs() < 0.04 && f.y_plus_max < 3.0);
}

/// The G3 wedge against the 2D solver on the same grid and the same number of iterations (`ITERS`, 4000): the forces of both, the largest state differences and
/// where they are.
#[test]
#[ignore]
fn g3_wedge_against_the_2d_state() {
    let iters: usize = env("ITERS", 4000);
    let level: u32 = env("LEVEL", 0);
    let case = g3_case(env("MACH", 0.5), level);
    let (s2, r2, secs2) = run2(&case, iters, 1000);
    println!(
        "G-V3 2D {iters} iterations ({secs2:.1} s, {:.1} ms each): CD {:.5}  p {:.5}  friction {:.5}  base {:.5}  cp_base {:.4}  y+ {:.3}",
        1e3 * secs2 / iters as f64,
        r2.cd_total,
        r2.cd_nose + r2.cd_aft.iter().sum::<f64>(),
        r2.cd_friction,
        r2.cd_base,
        r2.cp_base,
        r2.y_plus_max
    );
    let (c3, mut s3) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, level);
    let t3 = Instant::now();
    iterate3(&c3, &mut s3, iters, 1000);
    println!("G-V3 3D cost: {:.1} ms per iteration (the 2D solver {:.1})", 1e3 * t3.elapsed().as_secs_f64() / iters as f64, 1e3 * secs2 / iters as f64);
    let f = forces3(&c3, &s3);
    println!(
        "G-V3 3D {iters} iterations: CD {:.5}  p {:.5}  friction {:.5}  base {:.5}  y+ {:.3}",
        f.total(),
        f.cd_pressure,
        f.cd_friction,
        f.cd_base,
        f.y_plus_max
    );
    println!(
        "G-V3 3D vs 2D: CD {:+.2} %  friction {:+.2} %  base {:+.2} %",
        100.0 * (f.total() / r2.cd_total - 1.0),
        100.0 * (f.cd_friction / r2.cd_friction - 1.0),
        100.0 * (f.cd_base / r2.cd_base - 1.0)
    );
    print_worst(&s2, &s3, 8);
    let (d, at) = state_difference(&s2, &s3, 0.0);
    println!("  max per component {:.2e} {:.2e} {:.2e} {:.2e} at {at:?}", d[0], d[1], d[2], d[3]);
    i_wall_report(&s3);
}

/// The residual of the wedge operator on a converged 2D state against the 2D residual of the same state (both `dU/dt` per volume; the 2D one is ~0 after
/// convergence): where and how much the two operators differ, without the convergence of the two solvers in the way. `RE_C`, `ITERS`, `EULER` as above.
#[test]
#[ignore]
fn wedge_residual_of_the_2d_state() {
    let re_c: f64 = env("RE_C", 2000.0);
    let iters: usize = env("ITERS", 2500);
    let level: u32 = env("LEVEL", 0);
    let mut case = Case::viscous(0.5, g3_body(), level, Wake::Base, re_c, flight().1, 0.5);
    if let Some(v) = case.viscous.as_mut() {
        v.turbulence = Turbulence::Laminar;
    }
    if std::env::var_os("EULER").is_some() {
        case.viscous = None;
    }
    let (mut s2, _, _) = run2(&case, iters, 0);
    let (_, mut s3) = build3(&case, env("DEG", 2.0f64).to_radians(), level);
    let g = &s3.grid;
    let (sn, cs) = (0.5 * g.theta_span).sin_cos();
    for c in 0..g.ni * g.nj {
        if g.part[c] != 0 {
            continue;
        }
        let a = s2.u[c];
        s3.u[c] = [a[0], a[1], a[2] * sn, a[2] * cs, a[3]];
    }
    // the first-order phase of both solvers is over (the 2D solver ran `iters` iterations; the wedge one has to be told)
    s2.eval_residual(false);
    s3.iter = iters.max(s3.cfg.first_order_iters);
    s3.eval_residual();
    let (full2, full3) = (s2.res.clone(), s3.res.clone());
    report_residuals("whole residual", &full2, &full3, &s3.grid);
    if case.viscous.is_some() {
        // the viscous terms alone: the residual with them minus the one without
        s2.set_viscous(None);
        s3.set_viscous_with(None, RansOpts3::default());
        s2.eval_residual(false);
        s3.eval_residual();
        let v2: Vec<[f64; 4]> = full2.iter().zip(&s2.res).map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3]]).collect();
        let v3: Vec<Cons3> = full3.iter().zip(&s3.res).map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2], a[3] - b[3], a[4] - b[4]]).collect();
        report_residuals("viscous part", &v2, &v3, &s3.grid);
    }
}

/// Where the residual of the wedge `r3` differs from the 2D one `r2` of the same state: rms and the worst cells.
pub fn report_residuals(label: &str, r2: &[[f64; 4]], r3: &[Cons3], g: &Grid3) {
    let (sn, cs) = (0.5 * g.theta_span).sin_cos();
    let mut rows: Vec<(f64, usize, [f64; 4], [f64; 4])> = Vec::new();
    for c in 0..g.ni * g.nj {
        if g.part[c] != 0 {
            continue;
        }
        let (a, b) = (r2[c], r3[c]);
        let b = [b[0], b[1], b[2] * sn + b[3] * cs, b[4]];
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2], b[3] - a[3]];
        rows.push((d.iter().fold(0.0f64, |m, x| m.max(x.abs())), c, a, b));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    let rms = |f: &dyn Fn(&(f64, usize, [f64; 4], [f64; 4])) -> f64| (rows.iter().map(|r| f(r).powi(2)).sum::<f64>() / rows.len() as f64).sqrt();
    println!("{label}: rms 2D {:.3e}  rms difference {:.3e}", rms(&|r| r.2.iter().fold(0.0f64, |m, x| m.max(x.abs()))), rms(&|r| r.0));
    for (m, c, a, b) in rows.iter().take(10) {
        println!(
            "  |res3 - res2| {m:.3e} at ({}, {}) x {:.3} r {:.4}  res2 {:?}  res3 {:?}",
            c % g.ni,
            c / g.ni,
            g.xc[*c][0],
            g.xc[*c][1].hypot(g.xc[*c][2]),
            a.map(|x| (x * 1e6).round() / 1e6),
            b.map(|x| (x * 1e6).round() / 1e6)
        );
        // the skew of the cell over its lower j face: the angle between the face normal and the line from the face centroid to the cell centroid (the wall normal and the
        // direction of the 2D solver's ghost, a point image in the face centre, apart)
        let f = &g.jface[(c / g.ni) * g.ni + c % g.ni];
        let v = [g.xc[*c][0] - f.c[0], g.xc[*c][1] - f.c[1], g.xc[*c][2] - f.c[2]];
        let skew = ((v[0] * f.n[0] + v[1] * f.n[1] + v[2] * f.n[2]).abs() / (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).acos().to_degrees();
        println!("      skew of the lower j face: {skew:.1} deg");
    }
}
