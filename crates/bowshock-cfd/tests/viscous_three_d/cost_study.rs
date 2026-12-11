//! Iterations to the stop rule on the viscous wedge, and jet turbulence probes.

use super::*;

// ---------------------------------------------------------------------------------------------------------------------------------
// the cost study: iterations to the stop rule on the viscous wedge

/// One wedge point run with the 3D stop rule ([`run_3d::StopRule3`]) and, on the same history, the 2D facade's (`run::stop_reason`, `drag_tolerance` 2e-3 every 50 iterations): the iteration each fires first and the total CD there, until both fired or `ITERS`.
/// `POINT` = `g3-<mach>` or `tab-<mach>` (the RANS table body); `SUB`, `CFL`, `PRECOND`, `LINES` as `build3`; `HIST` lines (iteration, total CD, CA, residual) every 50 iterations.
#[test]
#[ignore]
fn cost_point() {
    let point = std::env::var("POINT").unwrap_or_else(|_| "tab-0.5".into());
    let (kind, mach) = point.split_once('-').map(|(k, m)| (k.to_string(), m.parse::<f64>().unwrap())).expect("POINT=<g3|tab>-<mach>");
    let level: u32 = env("LEVEL", 0);
    let mut case = if kind == "g3" { g3_case(mach, level) } else { table_case(mach, mach, level).0 };
    case.numerics.drag_rel_tol = Some(2e-3);
    let cap: usize = env("ITERS", 9000);
    let (c3, mut s) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, level);
    let scheme = format!("{:?}", s.cfg.scheme);
    println!("COSTPOINT {point} {}x{} cells; {}", s.grid.ni, s.grid.nj, scheme.split("line_solve").next().unwrap_or(""));
    let mut rule3 = run_3d::StopRule3::new(&c3, false);
    let (mut hist2, mut rmax2) = (Vec::<(usize, f64)>::new(), 0.0f64);
    let (mut fire3, mut fire2): (Option<(usize, StopReason, f64)>, Option<(usize, StopReason, f64)>) = (None, None);
    let t0 = Instant::now();
    let mut it = 0;
    while it < cap {
        let r = s.step();
        let ca = ((it + 1) % run_3d::SAMPLE_EVERY == 0).then(|| run_3d::lift_forces(&c3, &s).ca);
        let total = ((it + 1) % 50 == 0).then(|| forces3(&c3, &s).total());
        if it >= 20 {
            rmax2 = rmax2.max(r);
        }
        if let Some(t) = total {
            hist2.push((it + 1, t));
            println!("HIST {} {:.6} {:.6} {:.4e}", it + 1, t, ca.unwrap_or(f64::NAN), r);
        }
        it += 1;
        if rule3.wants_forces(it, run_3d::MEAN_EVERY) {
            rule3.observe(it, &run_3d::lift_forces(&c3, &s));
        }
        let why3 = rule3.check(it - 1, r, ca);
        if let (Some(w), None) = (why3, &fire3) {
            fire3 = Some((it, w, hist2.last().map_or(f64::NAN, |h| h.1)));
        }
        if fire2.is_none() {
            if let Some(w) = run::stop_reason(&case, it - 1, r, rmax2, 20, &hist2) {
                fire2 = Some((it, w, hist2.last().map_or(f64::NAN, |h| h.1)));
            }
        }
        if matches!(why3, Some(StopReason::NonFinite)) || !r.is_finite() {
            println!("  non-finite at iteration {it}");
            break;
        }
        if it % 250 == 0 {
            println!("  it {it:5} r {r:.3e} {:.1} s ({:.0} ms/it)", t0.elapsed().as_secs_f64(), 1e3 * t0.elapsed().as_secs_f64() / it as f64);
        }
        if fire3.is_some() && fire2.is_some() {
            break;
        }
    }
    let fmt = |f: &Option<(usize, StopReason, f64)>| f.map_or("none".to_string(), |(i, w, cd)| format!("{i} {w:?} cd {cd:.5}"));
    println!(
        "COSTROW {point} sub {} cfl {} | rule3d: {} | rule2d: {} | iterations run {it} | {:.0} ms/it",
        env("SUB", 3usize),
        std::env::var("CFL").unwrap_or_else(|_| "default".into()),
        fmt(&fire3),
        fmt(&fire2),
        1e3 * t0.elapsed().as_secs_f64() / it.max(1) as f64
    );
}

/// What the CPU holds in the jet cells (`Part::Jet`, the ghosts of the exit faces) of a TP-2005 case, `k`, `omega`, `mu_t`, `mu` and the density, at the three moments a dump can
/// take it: after `step()` (the turbulence update has run, the jet fix not since), after `eval_residual()` (`viscous_pass` -> `jet_viscous_fix`), and the values the jet gives (`JetState3`).
#[test]
#[ignore]
fn jet_turb_probe() {
    use bowshock_cfd::solver::three_d::grid::Part;
    let (mach, exit_mach, p_exit): (f64, f64, f64) = (env("MACH", 2.5), env("EXIT_MACH", 1.69), env("P_EXIT", 34_497.438_192_913_876));
    let case = tp2005_case(mach, exit_mach, p_exit, env("LEVEL", 0));
    let (_, mut s) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, env("LEVEL", 0));
    let jet = s.jet().expect("the wedge has the jet");
    let (rho, kj, oj) = (jet.state[0], jet.turb[0], jet.turb[1]);
    let mu_j = s.viscous().expect("viscous").mu(bowshock_cfd::solver::axisymmetric::gas::GAMMA * jet.state[4] / rho);
    println!(
        "jet: rho {rho:.5} p {:.5} u {:.5}  k {kj:.4e} omega {oj:.4e}  mu {mu_j:.4e}  rho k / omega {:.4e} (= {:.2} mu)",
        jet.state[4],
        jet.state[1],
        rho * kj / oj,
        rho * kj / oj / mu_j
    );
    let cells: Vec<usize> = (0..s.grid.part.len())
        .filter(|&c| s.grid.part_of(c % s.grid.ni, (c / s.grid.ni) % s.grid.nj, c / (s.grid.ni * s.grid.nj)) == Some(Part::Jet))
        .collect();
    println!("{} jet cells", cells.len());
    let show = |s: &Solver3, tag: &str| {
        let r = s.rans().expect("viscous");
        let c = cells[cells.len() / 2];
        let (i, j, k) = (c % s.grid.ni, (c / s.grid.ni) % s.grid.nj, c / (s.grid.ni * s.grid.nj));
        let f = s.grid.cell(i + 1, j, k);
        println!(
            "  {tag:>28}: jet cell ({i},{j},{k}) k {:.4e} omega {:.4e} mu_t {:.4e} mu {:.4e} | fluid cell behind: k {:.4e} omega {:.4e} mu_t {:.4e} mu {:.4e}",
            r.turb[c][0], r.turb[c][1], r.mu_t[c], r.mu[c], r.turb[f][0], r.turb[f][1], r.mu_t[f], r.mu[f]
        );
    };
    show(&s, "before any step");
    for n in [1usize, 5, 30] {
        while s.iter < n {
            s.step();
        }
        show(&s, &format!("after step {n}"));
        s.eval_residual();
        show(&s, &format!("then eval_residual {n}"));
    }
}

/// The sensitivity of the TP-2005 base pressure to the turbulence of the jet: the G-J case (`MACH`, `EXIT_MACH`, `P_EXIT`, `LEVEL`, `ITERS`) on the wedge with `k` of the jet scaled by
/// `K_SCALE` (`omega` kept, so `mu_t = rho k / omega` scales with it; 1: the gate's jet), the area-mean base `Cp` and `p_b / p_inf` as in `gate_j_tp2005_jet_case_on_the_wedge`.
#[test]
#[ignore]
fn jet_turbulence_sensitivity() {
    let (mach, exit_mach, p_exit): (f64, f64, f64) = (env("MACH", 2.5), env("EXIT_MACH", 1.69), env("P_EXIT", 34_497.438_192_913_876));
    let (iters, level): (usize, u32) = (env("ITERS", 3000), env("LEVEL", 0));
    let scale: f64 = env("K_SCALE", 1.0);
    let mut case = tp2005_case(mach, exit_mach, p_exit, level);
    if let Some(j) = case.motor.as_mut() {
        j.turb[0] *= scale;
    }
    let (c3, mut s3) = build3(&case, bowshock_cfd::engine::three_d::grid::WEDGE_ANGLE, level);
    iterate3(&c3, &mut s3, iters, 1000);
    let f = forces3(&c3, &s3);
    let samples = run_3d::wall_samples(&s3.grid, &s3.u);
    let (mut a, mut pa) = (0.0, 0.0);
    for w in samples.iter().filter(|w| w.class == run_3d::Wall::Base) {
        a += w.face.area;
        pa += w.pw * w.face.area;
    }
    let cp3 = (pa / a - s3.cfg.freestream[4]) / (0.5 * mach * mach);
    println!(
        "JETK scale {scale}: {iters} its  cp_base {cp3:.5}  pb/pinf {:.5}  CD p {:.5} friction {:.5} base {:.5} total {:.5}",
        1.0 + 0.7 * mach * mach * cp3,
        f.cd_pressure,
        f.cd_friction,
        f.cd_base,
        f.total()
    );
}
