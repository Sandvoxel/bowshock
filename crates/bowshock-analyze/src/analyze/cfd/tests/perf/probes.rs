//! Diagnostic probes of single points, stop rules and the example's fins.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bowshock_model::CfdGrid;

use super::*;
use bowshock_ui::units::UnitSystem;

/// What oscillates at the points the finless half domain does not settle (see `half_domain_against_the_sting_grid`): the finless body on the base-wake half domain at M 0.5 and 0.8 at 2 and 6 degrees, M 0.95 at 2 degrees,
/// M 1.1 and 1.3 as controls. 3000 cold iterations then 4000 in chunks of 10 sampling CN, CA, base axial force, nose and afterbody CN: per series the mean, relative drift, peak-to-peak and dominant period of the detrended samples.
#[test]
#[ignore = "GPU: eight cases of 7000 iterations on the half domain"]
fn engine3d_subsonic_wake_history() {
    use std::sync::Mutex;
    static CASE: Mutex<Option<solver::engine::three_d::case::Case3>> = Mutex::new(None);
    fn capture(c: &mut solver::engine::three_d::case::Case3) {
        *CASE.lock().unwrap() = Some(c.clone());
    }
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let analysis = || {
        solver::Analysis::new(&plan.body)
            .unwrap()
            .engine(solver::Engine::Solver3)
            .resolution(solver::Resolution::Coarse)
            .case3_hook(capture)
            .max_iterations(1)
            .backend(solver::Backend::Cpu)
    };
    // dominant period of a detrended series sampled every `dt` iterations: the largest DFT bin below Nyquist, (period, amplitude)
    let spectrum = |x: &[f64], dt: f64| -> (f64, f64) {
        let n = x.len();
        let mean = x.iter().sum::<f64>() / n as f64;
        let (mut best, mut at) = (0.0, 0usize);
        for k in 1..n / 2 {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let ph = std::f64::consts::TAU * (k * i) as f64 / n as f64;
                re += (v - mean) * ph.cos();
                im += (v - mean) * ph.sin();
            }
            let amp = 2.0 * re.hypot(im) / n as f64;
            if amp > best {
                (best, at) = (amp, k);
            }
        }
        (n as f64 * dt / at.max(1) as f64, best)
    };
    println!("| Mach | alpha | series | mean | drift over window % | p2p % of mean | dominant period (its) | amp % of mean |");
    println!("|---|---|---|---|---|---|---|---|");
    for (mach, alpha) in [(0.5, 2.0), (0.5, 6.0), (0.8, 2.0), (0.8, 6.0), (0.95, 2.0), (1.1, 6.0), (1.3, 2.0)] {
        let _ = analysis().run(&[solver::Condition::new(mach, alpha)]);
        let mut case = CASE.lock().unwrap().take().expect("the hook saw the case");
        case.numerics.max_iter = 3000;
        case.numerics.rel_tol = 0.0;
        case.snapshots = None;
        let mut r = solver::engine::three_d::gpu::GpuRunner3::new(&case, solver::Precision::F32).expect("a GPU");
        let first = r.run_on(&case, false).expect("the first 3000 iterations");
        let chunk = 10;
        let mut series: [Vec<f64>; 5] = Default::default();
        let mut xcp: Vec<f64> = Vec::new();
        for _ in 0..400 {
            r.gpu.run(chunk).unwrap();
            let f = r.lift_forces(&case).unwrap();
            let b = r.breakdown(&case).unwrap();
            let d = r.drag_parts(&case).unwrap();
            for (s, v) in series.iter_mut().zip([f.cn, f.ca, d.base, b.nose.cn, b.afterbody.cn]) {
                s.push(v);
            }
            xcp.push(f.x_cp);
        }
        // the raw histories (iteration, CA, CA of the base, CN, x_cp in nose diameters), every 10 iterations from 3010 on: for the stop rule of the 3D engine
        std::fs::create_dir_all("out/wake-csv").unwrap();
        let rows: String =
            (0..xcp.len()).map(|i| format!("{},{:.8},{:.8},{:.8},{:.6}\n", 3010 + 10 * i, series[1][i], series[2][i], series[0][i], xcp[i])).collect();
        std::fs::write(format!("out/wake-csv/M{mach}_a{alpha:.0}.csv"), format!("it,ca,ca_base,cn,x_cp\n{rows}")).unwrap();
        println!("INFO M {mach} alpha {alpha}: first 3000 iterations stop {:?}, {:.2} orders", first.stop_reason, first.drop_orders);
        // an offline stop rule on the CN history (sampled every 50 iterations): the first iteration at which two successive windows of 5 samples have means within `tol`, and that mean against the mean over iterations 3000 to 7000
        let mut hist: Vec<(usize, f64)> = first.cn_history.clone();
        hist.extend(series[0].iter().enumerate().filter(|(i, _)| i % 5 == 4).map(|(i, v)| (3000 + 10 * (i + 1), *v)));
        let late = series[0].iter().sum::<f64>() / series[0].len() as f64;
        for tol in [0.002, 0.005, 0.01, 0.02] {
            let win = |end: usize| hist[end - 5..end].iter().map(|h| h.1).sum::<f64>() / 5.0;
            let fired = (15..=hist.len()).find(|&e| {
                let (m0, m1, m2) = (win(e - 10), win(e - 5), win(e));
                (m1 - m0).abs() < tol * m1.abs() && (m2 - m1).abs() < tol * m2.abs()
            });
            match fired {
                Some(e) => println!(
                    "RULE M {mach} alpha {alpha}: mean-stationary within {:.1} % fires at iteration {}, window mean {:.5} vs late mean {late:.5} ({:+.2} %)",
                    100.0 * tol,
                    hist[e - 1].0,
                    win(e),
                    100.0 * (win(e) - late) / late
                ),
                None => println!(
                    "RULE M {mach} alpha {alpha}: mean-stationary within {:.1} % never fires by iteration {}",
                    100.0 * tol,
                    hist.last().map_or(0, |h| h.0)
                ),
            }
        }
        for (name, x) in ["CN", "CA", "CA base", "CN nose", "CN aft"].iter().zip(&series) {
            let n = x.len() as f64;
            let mean = x.iter().sum::<f64>() / n;
            let (lo, hi) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
            // least-squares slope over the window, as the change across it
            let tbar = (n - 1.0) / 2.0;
            let slope = x.iter().enumerate().map(|(i, v)| (i as f64 - tbar) * (v - mean)).sum::<f64>()
                / x.iter().enumerate().map(|(i, _)| (i as f64 - tbar).powi(2)).sum::<f64>();
            let (period, amp) = spectrum(x, chunk as f64);
            println!(
                "| {mach} | {alpha:.0} | {name} | {mean:.5} | {:+.2} | {:.2} | {period:.0} | {:.2} |",
                100.0 * slope * (n - 1.0) / mean.abs().max(1e-12),
                100.0 * (hi - lo) / mean.abs().max(1e-12),
                100.0 * amp / mean.abs().max(1e-12)
            );
        }
    }
}

/// The finned example's half domain at Mach 3.0 and 6 degrees on the GPU, which went non-finite in single precision in the table runs: prints the point and its quality.
#[test]
#[ignore = "GPU: one half-domain point, with the precision retry"]
fn engine3d_mach3_6deg_point() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let mut a = solver::Analysis::new(&plan.body).unwrap().engine(solver::Engine::Solver3).resolution(solver::Resolution::Coarse).backend(solver::Backend::Gpu);
    if let Some(f) = &plan.fins {
        a = a.fins(f.clone());
    }
    let t = Instant::now();
    let p = a.run(&[solver::Condition::new(3.0, 6.0)]).expect("solves").points.remove(0);
    let f = p.forces.unwrap();
    println!(
        "M3 6deg: CN {:.4} CA {:.4} x_cp {:.4} m, {} iterations, {:?} {:?}, {:.1} s (CPU f64 reference: CN 0.9102 CA 0.3062 on the ANF case)",
        f.cn,
        f.ca,
        f.x_cp,
        p.detail.iterations,
        p.detail.stop_reason,
        p.quality,
        t.elapsed().as_secs_f64()
    );
}

/// The host-side costs of a 3D point that do not need a device: building the grid of the finned example (sector and half domain; cache miss, then hit), building the CPU
/// solver from it, the wall samples and the `Field3` of a free-stream state. CPU only.
#[test]
#[ignore = "CPU: builds the finned example's 3D grids"]
fn engine3d_host_costs() {
    use solver::engine::three_d::case::{Case3, Tier};
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let a = solver::Analysis::new(&plan.body).unwrap().engine(solver::Engine::Solver3).resolution(solver::Resolution::Coarse).fins(plan.fins.clone().unwrap());
    static CASE: Mutex<Vec<Case3>> = Mutex::new(Vec::new());
    fn capture(c: &mut Case3) {
        CASE.lock().unwrap().push(c.clone());
    }
    let a = a.case3_hook(capture).max_iterations(1).backend(solver::Backend::Cpu);
    let _ = a.run(&[solver::Condition::from(2.0), solver::Condition::new(2.0, 6.0)]);
    let cases = std::mem::take(&mut *CASE.lock().unwrap());
    let _ = Tier::Euler;
    for case in &cases {
        let t = Instant::now();
        let s = case.build_solver_cached().expect("grid");
        let miss = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let _ = case.build_solver_cached().expect("grid");
        let hit = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let samples = solver::engine::three_d::run::wall_samples(&s.grid, &s.u);
        let ws = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let f = solver::engine::three_d::field::field3_of(case, &s.grid, &s.u, 100, 1.0);
        let fs = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let d = solver::engine::three_d::run::drag_parts(case, &s.grid, &s.u, s.cfg.freestream[4]);
        let dp = t.elapsed().as_secs_f64();
        println!(
            "HOST {:?}: {}x{}x{} = {} cells; grid {miss:.3} s then {hit:.3} s from the cache (incl. the solver tables); wall_samples {ws:.3} s ({} faces); Field3 {fs:.3} s ({} cells); drag_parts {dp:.3} s ({:.3})",
            case.grid.domain,
            s.grid.ni,
            s.grid.nj,
            s.grid.nk,
            s.grid.ni * s.grid.nj * s.grid.nk,
            samples.len(),
            f.cells(),
            d.total
        );
    }
}

/// Cold single points of the finned example's half domain (the points that diverged in the table runs), each its own `run` call, capped at 1000 iterations:
/// the stop reason, iterations and quality: the same test at two commits tells whether the divergence came with a change of code.
#[test]
#[ignore = "GPU: five cold half-domain points"]
fn engine3d_probe_cold_half_points() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    for (mach, alpha) in [(0.5, 2.0), (0.8, 2.0), (0.8, 6.0), (3.0, 2.0), (3.0, 6.0)] {
        let mut a = solver::Analysis::new(&plan.body)
            .unwrap()
            .engine(solver::Engine::Solver3)
            .resolution(solver::Resolution::Coarse)
            .backend(solver::Backend::Gpu)
            .max_iterations(1000);
        if let Some(f) = &plan.fins {
            a = a.fins(f.clone());
        }
        let p = a.run(&[solver::Condition::new(mach, alpha)]).expect("solves").points.remove(0);
        println!("PROBE M {mach} alpha {alpha}: {} iterations, {:?}, {:?}", p.detail.iterations, p.detail.stop_reason, p.quality);
    }
}

/// The finned example's drag table with the split the app's table does not keep, per Mach number: body friction, forebody pressure, base, fin friction and pressure (the facade's `Drag`), wall time, iterations, ms/iter and y+,
/// from the analysis the app builds for its drag nodes. Works for both engines (`BOWSHOCK_ENGINE=3d` or unset: the legacy 2D RANS with empirical fins has no fin friction).
#[test]
#[ignore = "solves the finned example's table on the GPU"]
fn finned_drag_split() {
    let (rocket, vehicle) = example();
    let mut plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    // BOWSHOCK_SMOOTH=1: the walls solved smooth (the body and the fins), to compare with a direct engine run that has no roughness
    if std::env::var_os("BOWSHOCK_SMOOTH").is_some() {
        plan.body_roughness = 0.0;
        if let Some(f) = plan.fins.as_mut() {
            f.roughness = 0.0;
        }
    }
    // BOWSHOCK_FINLESS=1: the body alone (the axisymmetric wedge), for the jet's effect on the wedge against the sector's
    if std::env::var_os("BOWSHOCK_FINLESS").is_some() {
        plan.fins = None;
    }
    println!("ROUGHNESS body {:.1} um, fins {:.1} um", plan.body_roughness * 1e6, plan.fins.as_ref().map_or(0.0, |f| f.roughness * 1e6));
    // BOWSHOCK_MACHS=1.0,1.1 picks the Mach numbers (default: the table's ten), BOWSHOCK_GRID=draft the quick grid
    let machs: Vec<f64> =
        std::env::var("BOWSHOCK_MACHS").map(|v| v.split(',').map(|m| m.trim().parse().unwrap()).collect()).unwrap_or_else(|_| nodes((0.1, 3.0)).unwrap());
    let grid = if std::env::var("BOWSHOCK_GRID").is_ok_and(|g| g == "draft") { CfdGrid::Draft } else { CfdGrid::Coarse };
    println!("GRID {grid:?}");
    // BOWSHOCK_POWER=1: the nodes with the jet of the example's motor on (`NodeKind::PowerOn`, `plan.motor`), the power-on part of the app's table
    let kind = if std::env::var_os("BOWSHOCK_POWER").is_some() { NodeKind::PowerOn } else { NodeKind::Drag };
    println!("KIND {} JET {:?}", if kind == NodeKind::PowerOn { "power on" } else { "power off" }, plan.motor);
    let grid_mach = machs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let job = job_for(plan, 120.0, machs.clone(), grid);
    let session = Session::Local { backend: solver::Backend::Gpu };
    println!("ENGINE {:?}", solver::Engine::from_env());
    println!(
        "| Mach | CD | body friction | forebody pressure | base | fin friction | fin pressure | iterations | wall s | ms/iter | y+ max | Cp base | stop |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let t_all = Instant::now();
    for &mach in &machs {
        let analysis = node_analysis(&job, kind, &session, 120.0, grid_mach, solves_3d(), mach, false).unwrap_or_else(|_| panic!("the node analysis"));
        let _ = solver::engine::timing::take_timings();
        let t = Instant::now();
        let polar = analysis.run(&[mach]).expect("the point solves");
        let wall = t.elapsed().as_secs_f64();
        // every run of the point (a retry after a NonFinite shows as a second row)
        for r in solver::engine::timing::take_timings() {
            println!("RUN M {mach:.2}: {} cells, {} its, stop {}, {:.1} s", r.cells, r.iters_exec, r.stop, r.run_s);
        }
        let (p, d) = (&polar.points[0], &polar.points[0].drag);
        let (ff, fp) = d.fins.map_or((f64::NAN, f64::NAN), |f| (f.friction, f.pressure));
        println!(
            "| {mach:.2} | {:.5} | {:.5} | {:.5} | {:.5} | {ff:.5} | {fp:.5} | {} | {wall:.1} | {:.2} | {:.2} | {:.4} | {} |",
            d.total,
            d.friction.unwrap_or(f64::NAN),
            d.forebody_pressure,
            d.base,
            p.detail.iterations,
            1000.0 * wall / p.detail.iterations as f64,
            p.detail.y_plus_max,
            p.detail.cp_base,
            p.detail.stop_reason
        );
    }
    println!("TOTAL {:.1} s for {} points", t_all.elapsed().as_secs_f64(), machs.len());
}

/// One subsonic point of the finned example through the app's path (`solve_sized` with one node), to see what a point that diverges looks like to the user: how long it
/// takes, the error or the note, the runs behind it (a retry with the CFL halved is a second `RUN` row) and the facade's own verdict on the point.
#[test]
#[ignore = "solves one subsonic point of the finned example on the GPU"]
fn finned_subsonic_failure_path() {
    let mach: f64 = std::env::var("BOWSHOCK_MACH").ok().and_then(|m| m.parse().ok()).unwrap_or(0.5);
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = job_for(plan, 120.0, vec![mach], CfdGrid::Coarse);
    let _ = solver::engine::timing::take_timings();
    let t = Instant::now();
    let table = solve_sized(
        &job,
        &Arc::new(AtomicBool::new(false)),
        |e| println!("EVENT {}", format!("{e:?}").chars().take(160).collect::<String>()),
        solves_3d(),
        false,
    );
    println!("APP RESULT after {:.1} s: {:?}", t.elapsed().as_secs_f64(), table.as_ref().map(|t| (t.points.len(), t.notes.clone())));
    for r in solver::engine::timing::take_timings() {
        println!("RUN M {:.2}: {} cells, {} its (stop {}), {:.1} s, {}", r.mach, r.cells, r.iters_exec, r.iters_stop, r.run_s, r.stop);
    }
}

/// The fins the app's plan gives the example document, for comparing with another harness's helper.
#[test]
#[ignore = "prints the example's solved fins"]
fn example_fins_dump() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let d = plan.body.nose.diameter;
    println!("NOSE D {d}  REF D {}", vehicle.reference_diameter);
    println!("FINS {:?}", plan.fins);
    if let Some(f) = &plan.fins {
        println!(
            "FINS in calibres: count {} root {:.4} tip {:.4} span {:.4} sweep {:.4} t {:.5} te_to_base {:.4} roughness {} profile {:?}",
            f.count,
            f.root_chord / d,
            f.tip_chord / d,
            f.span / d,
            f.sweep / d,
            f.thickness / d,
            f.root_te_to_base / d,
            f.roughness,
            f.profile
        );
    }
}

/// The stop rule of an angle-of-attack point as the app solves it (the half domain at 2 degrees, Lift tier on the coarse grid, one cold `run` per Mach number): stop reason, iterations, wall seconds, CN and `x_cp`
/// (calibres). `BOWSHOCK_INC_REF=1` runs the reference (range rule off, mean rule 5e-4 over windows of 2000, at most 24 000 iterations); `BOWSHOCK_MACHS=0.5,1.1,2.3` picks the Mach numbers.
#[test]
#[ignore = "BOWSHOCK_ENGINE=3d: three half-domain points on the GPU"]
fn engine3d_incidence_stop_rule() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let machs: Vec<f64> =
        std::env::var("BOWSHOCK_MACHS").map(|v| v.split(',').map(|m| m.trim().parse().unwrap()).collect()).unwrap_or_else(|_| vec![0.5, 1.1, 2.3]);
    let reference = std::env::var_os("BOWSHOCK_INC_REF").is_some();
    let cal = plan.body.nose.diameter;
    println!("ENGINE {:?} reference {reference}", solver::Engine::from_env());
    for mach in machs {
        let mut a = solver::Analysis::new(&plan.body)
            .unwrap()
            .resolution(solver::Resolution::Coarse)
            .backend(solver::Backend::Gpu)
            .viscous(solver::FlightConditions { atmosphere: solver::Atmosphere::Isa { altitude_m: 0.0 } })
            .roughness(plan.body_roughness);
        if let Some(f) = &plan.fins {
            a = a.fins(f.clone()).fin_outline(plan.outline.clone());
        }
        if reference {
            a = a.case3_hook(|c| {
                c.numerics.rel_tol = 0.0;
                c.numerics.incidence_tol = 5e-4;
                (c.numerics.incidence_window, c.numerics.incidence_from) = (2000, 2000);
                c.numerics.max_iter = 24_000;
            });
        } else if std::env::var_os("BOWSHOCK_INC_WIN").is_some() {
            // a shorter mean window at incidence (BOWSHOCK_INC_WIN, BOWSHOCK_INC_FROM), the range rule as it is
            a = a.case3_hook(|c| {
                c.numerics.incidence_window = std::env::var("BOWSHOCK_INC_WIN").unwrap().parse().unwrap();
                c.numerics.incidence_from = std::env::var("BOWSHOCK_INC_FROM").unwrap().parse().unwrap();
            });
        }
        let t = Instant::now();
        let p = a.run(&[solver::Condition::new(mach, LIFT_ALPHAS[0])]).expect("solves").points.remove(0);
        let wall = t.elapsed().as_secs_f64();
        let f = p.forces.expect("forces");
        println!(
            "INC M {mach} its {} stop {:?} wall {wall:.1} s CN {:.5} x_cp {:.4} m {:.4} cal quality {:?}",
            p.detail.iterations,
            p.detail.stop_reason,
            f.cn,
            f.x_cp,
            f.x_cp / cal,
            p.quality
        );
    }
}
