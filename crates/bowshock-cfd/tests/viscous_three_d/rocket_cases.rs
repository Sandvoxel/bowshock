//! TP-2005 jet and 10-Mach table points on the viscous wedge.

use super::*;

/// The TP-2005 motor-on case of `ref2d.json` (`tp2005-M<mach>-Me<exit_mach>`): ogive-cylinder of 0.0635 m (3 d nose, 10 d tube), 11 455 Pa / 210.42 K, a nozzle of 0.8 d at exit Mach `exit_mach`, exit pressure `p_exit` Pa,
/// total temperature 305 K, SST, the base wake; the jet state as `Analysis::viscous` builds it (`k = 1.5 (0.01 u)^2`, `omega = rho k / (10 mu)`).
pub fn tp2005_case(mach: f64, exit_mach: f64, p_exit: f64, level: u32) -> Case {
    use bowshock_cfd::engine::meshing::Jet;
    // the facade cases' atmosphere of each Mach number (`ref2d.json` inputs)
    let (temperature_k, pressure_pa) = match mach {
        m if m < 1.8 => (210.424_084_564_550_17, 11_455.082_439_789_36),
        m if m < 2.2 => (180.555_555_555_555_51, 7_672.259_674_998_845),
        _ => (144.444_444_444_444_46, 4_484.817_118_370_865),
    };
    let air = Atmosphere::Explicit { temperature_k, pressure_pa }.state().unwrap();
    let d = 0.0635;
    let body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 10.0);
    let (re_c, sutherland) = (air.density * air.sound_speed * d / air.viscosity, 110.4 / air.temperature_k);
    let t = 305.0 / (1.0 + 0.2 * exit_mach * exit_mach) / air.temperature_k;
    let p = p_exit / air.pressure_pa;
    let (rho, u) = (p / t, exit_mach * t.sqrt());
    let k = 1.5 * (0.01 * u).powi(2);
    let mu = bowshock_cfd::solver::sst::Viscous { re_c, sutherland, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 }.mu(t);
    let jet = Jet { r_exit: 0.5 * 0.0508 / d, state: [rho, u, 0.0, p / bowshock_cfd::solver::three_d::gas::GAMMA], turb: [k, rho * k / (10.0 * mu)] };
    Case::viscous(mach, body, level, Wake::Base, re_c, sutherland, mach).with_motor(jet)
}

/// G-J on the CPU wedge: one TP-2005 case (`MACH`, `EXIT_MACH`, `P_EXIT` Pa; default Mach 2.5, exit Mach 1.69, 149 368 Pa) as a wedge against the 2D solver on the same grid
/// (`LEVEL`, 1: the facade's `Medium`): the area-mean base `Cp` of the annulus and `p_b / p_inf = 1 + 0.7 M^2 Cp` (the gate: within 0.15 of the 2D value) and the force parts.
#[test]
#[ignore]
fn gate_j_tp2005_jet_case_on_the_wedge() {
    let (mach, exit_mach, p_exit): (f64, f64, f64) = (env("MACH", 2.5), env("EXIT_MACH", 1.69), env("P_EXIT", 34_497.438_192_913_876));
    let (iters, level): (usize, u32) = (env("ITERS", 4000), env("LEVEL", 1));
    let case = tp2005_case(mach, exit_mach, p_exit, level);
    let (_, r2, secs2) = run2(&case, iters, 1000);
    let ratio = |cp: f64| 1.0 + 0.7 * mach * mach * cp;
    println!(
        "G-J 2D {iters} its ({secs2:.1} s): cp_base {:.4}  pb/pinf {:.4}  CD nose+aft {:.4} friction {:.4} base {:.4} total {:.4}",
        r2.cp_base,
        ratio(r2.cp_base),
        r2.cd_nose + r2.cd_aft.iter().sum::<f64>(),
        r2.cd_friction,
        r2.cd_base,
        r2.cd_total
    );
    let (c3, mut s3) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, level);
    assert!(s3.jet().is_some(), "the wedge has the jet");
    println!("G-J grid {} x {}, {} cells", s3.grid.ni, s3.grid.nj, s3.grid.ni * s3.grid.nj);
    let t0 = Instant::now();
    iterate3(&c3, &mut s3, iters, 1000);
    let secs = t0.elapsed().as_secs_f64();
    let f = forces3(&c3, &s3);
    let samples = run_3d::wall_samples(&s3.grid, &s3.u);
    let (mut a, mut pa) = (0.0, 0.0);
    for w in samples.iter().filter(|w| w.class == run_3d::Wall::Base) {
        a += w.face.area;
        pa += w.pw * w.face.area;
    }
    let cp3 = (pa / a - s3.cfg.freestream[4]) / (0.5 * mach * mach);
    println!(
        "G-J 3D {iters} its ({secs:.1} s, {:.0} ms each): cp_base {cp3:.4}  pb/pinf {:.4}  CD p {:.4} friction {:.4} base {:.4} total {:.4}  y+ {:.3}",
        1e3 * secs / iters as f64,
        ratio(cp3),
        f.cd_pressure,
        f.cd_friction,
        f.cd_base,
        f.total(),
        f.y_plus_max
    );
    println!("G-J 3D vs 2D: pb/pinf {:+.4} (band 0.15), CD {:+.2} %", ratio(cp3) - ratio(r2.cp_base), 100.0 * (f.total() / r2.cd_total - 1.0));
    assert!((ratio(cp3) - ratio(r2.cp_base)).abs() < 0.15, "base pressure ratio {} against the 2D solver's {}", ratio(cp3), ratio(r2.cp_base));
}

/// The cells of the largest `|d rho / dt|` of the last residual evaluation, with their place in the grid (axis row, volume, whether the cell touches the axis).
pub fn residual_map(s: &Solver3, n: usize) {
    let g = &s.grid;
    let mut v: Vec<(f64, usize)> = (0..s.res.len()).filter(|&c| g.part[c] == 0).map(|c| (s.res[c][0].abs(), c)).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (r, c) in v.iter().take(n) {
        let (i, j, k) = (c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj));
        let x = g.xc[*c];
        let w = s.prim(i, j, k);
        println!(
            "    |d rho/dt| {r:.3e} at ({i}, {j}, {k})  x {:.4} r {:.5}  vol {:.2e}  axis {}  rho {:.4} u {:.4} p {:.4}  dt {:.2e}",
            x[0],
            x[1].hypot(x[2]),
            g.vol[*c],
            g.is_axis(i, j),
            w[0],
            w[1],
            w[4],
            s.dt[*c]
        );
    }
}

/// The 2D case of the fixture's RANS table (`table-rans-M<mach>`: ogive 3 d + tube 12 d of 0.0762 m, ISA 120 m, roughness 6e-5 m, wake of the base, `drag_tolerance` 2e-3) with
/// the grid sized for `mach_max` (the fixture's points are single-Mach runs: the point's own Mach number), and its `Re_c`.
pub fn table_case(mach: f64, mach_max: f64, level: u32) -> (Case, f64) {
    let d = 0.0762;
    let air = Atmosphere::Isa { altitude_m: 120.0 }.state().unwrap();
    let body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 0.9134 / d);
    let (re_c, sutherland) = (air.density * air.sound_speed * d / air.viscosity, 110.4 / air.temperature_k);
    let mut case = Case::viscous(mach, body, level, Wake::Base, re_c, sutherland, mach_max);
    if let Some(v) = case.viscous.as_mut() {
        v.roughness = 6e-5 / d;
    }
    case.numerics.drag_rel_tol = Some(2e-3);
    (case, re_c)
}

/// The RANS table of the fixture (`table-rans-M<mach>`: ogive 3 d + tube 12 d of 0.0762 m, ISA 120 m, roughness 6e-5 m, wake of the base, grid sized for Mach 3) at `MACH` as
/// a viscous wedge (`LEVEL` 0 = coarse): forces, the minimum density and pressure, and the cells of the largest residual. `WITH2D=1` runs the 2D solver too.
#[test]
#[ignore]
fn table_point_on_the_wedge() {
    let mach: f64 = env("MACH", 0.1);
    let (iters, level): (usize, u32) = (env("ITERS", 2000), env("LEVEL", 0));
    let (case, re_c) = table_case(mach, env("MACH_MAX", mach), level);
    if std::env::var_os("WITH2D").is_some() {
        let (_, r2, secs2) = run2(&case, iters, 1000);
        println!(
            "table 2D {iters} its ({secs2:.1} s): CD {:.5} (p {:.5} f {:.5} base {:.5})",
            r2.cd_total,
            r2.cd_nose + r2.cd_aft.iter().sum::<f64>(),
            r2.cd_friction,
            r2.cd_base
        );
    }
    let (c3, mut s3) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, level);
    let g = &s3.grid;
    println!("table M {mach}: {} x {} cells, axis runs {:?}, Re_c {re_c:.4e}", g.ni, g.nj, g.axis);
    let t0 = Instant::now();
    for it in 0..iters {
        let r = s3.step();
        if !r.is_finite() {
            println!("  non-finite residual at iteration {}", it + 1);
            break;
        }
        if (it + 1) % 250 == 0 || it + 1 == iters {
            let f = forces3(&c3, &s3);
            let (mut rho_min, mut p_min) = (f64::INFINITY, f64::INFINITY);
            for c in 0..s3.u.len() {
                if s3.grid.part[c] == 0 {
                    let w = bowshock_cfd::solver::three_d::gas::cons_to_prim3(&s3.u[c]);
                    rho_min = rho_min.min(w[0]);
                    p_min = p_min.min(w[4]);
                }
            }
            println!(
                "  it {:5}  r {r:.3e}  CD {:.5} (p {:.5} f {:.5} base {:.5})  y+ {:.3}  rho min {rho_min:.4} p min {p_min:.4}  {:.1} s",
                it + 1,
                f.total(),
                f.cd_pressure,
                f.cd_friction,
                f.cd_base,
                f.y_plus_max,
                t0.elapsed().as_secs_f64()
            );
        }
    }
    residual_map(&s3, 10);
    if let Some(i) = std::env::var("PROBE_I").ok().and_then(|v| v.parse::<usize>().ok()) {
        let j0 = (0..s3.grid.nj).find(|&j| s3.grid.is_axis(i, j)).unwrap_or(0);
        println!("axis probe at i {i}: first axis row j {j0}");
        for j in j0.saturating_sub(1)..(j0 + 6).min(s3.grid.nj) {
            let c = s3.grid.cell(i, j, 0);
            let w = s3.prim(i, j, 0);
            let x = s3.grid.xc[c];
            println!(
                "  j {j}: r {:.2e} vol {:.2e} dt {:.2e}  w [{:.5} {:.5} {:.3e} {:.3e} {:.5}]  res [{:.2e} {:.2e} {:.2e} {:.2e} {:.2e}]",
                x[1].hypot(x[2]),
                s3.grid.vol[c],
                s3.dt[c],
                w[0],
                w[1],
                w[2],
                w[3],
                w[4],
                s3.res[c][0],
                s3.res[c][1],
                s3.res[c][2],
                s3.res[c][3],
                s3.res[c][4]
            );
        }
        let before = s3.u.clone();
        s3.step();
        println!("  the next step's update du / (state) at i {i}:");
        for j in j0..(j0 + 4).min(s3.grid.nj) {
            let c = s3.grid.cell(i, j, 0);
            let d: Vec<String> = (0..5).map(|m| format!("{:.2e}", s3.u[c][m] - before[c][m])).collect();
            println!("  j {j}: du [{}]  u [{:.5} {:.5} {:.3e} {:.3e} {:.5}]", d.join(" "), s3.u[c][0], s3.u[c][1], s3.u[c][2], s3.u[c][3], s3.u[c][4]);
        }
    }
}
