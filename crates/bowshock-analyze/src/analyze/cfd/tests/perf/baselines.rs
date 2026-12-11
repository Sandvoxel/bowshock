//! Baselines and A/B studies of the drag and stability tables as the app solves them.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bowshock_model::CfdGrid;

use super::*;
use bowshock_ui::units::UnitSystem;

/// End to end: the example rocket's drag table as the app solves it (`solve`, 10 Mach numbers over [0.1, 3.0], altitude 120 m,
/// coarse grid, this computer alone), with the per-point timing breakdown. Prints a `PERF` line for the `gpuq` ledger.
#[test]
#[ignore = "perf baseline: solves the example's whole drag table on the GPU"]
fn perf_2d_table_example() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = job_for(plan, 120.0, nodes((0.1, 3.0)).unwrap(), CfdGrid::Coarse);
    let _ = solver::engine::timing::take_timings();
    let t0 = Instant::now();
    let table = solve(&job, &Arc::new(AtomicBool::new(false)), |_| ()).expect("the example solves");
    let wall = t0.elapsed().as_secs_f64();
    println!("{} points on {} in {:.1} s; notes {:?}", table.points.len(), table.backend, table.solve_seconds, table.notes);
    timing_report("2d-table-example", &solver::engine::timing::take_timings(), wall);
}

/// End to end: the example rocket's 3D stability solve as the stability nodes of `solve` run it (the lift nodes of the example's Mach range
/// [0.1, 3.0], alpha 2 and 6 degrees, coarse grid, this computer alone), with the per-point timing breakdown and a `PERF` line.
#[test]
#[ignore = "perf baseline: solves the example's 3D stability table on the GPU"]
fn perf_3d_lift_example() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    // the angles alone: no drag nodes, so the time stays the 3D part's (the ledger's `3d-lift-example`)
    let job = Job { stability: lift_nodes((0.1, 3.0)).unwrap(), ..job_for(plan, 120.0, Vec::new(), CfdGrid::Coarse) };
    let _ = solver::engine::timing::take_timings();
    let t0 = Instant::now();
    let table = solve(&job, &Arc::new(AtomicBool::new(false)), |_| ()).expect("the example solves in 3D").lift.expect("with its 3D part");
    let wall = t0.elapsed().as_secs_f64();
    println!("{} points on {} in {:.1} s; notes {:?}", table.points.len(), table.backend, table.solve_seconds, table.notes);
    for p in &table.points {
        println!("M {:.2} alpha {:.0} CN {:.4} x_cp {:.4} {:?}", p.mach, p.alpha_deg, p.cn, p.x_cp, p.quality);
    }
    timing_report("3d-lift-example", &solver::engine::timing::take_timings(), wall);
}

/// A/B of the grid shape of the app's table solve: `BOWSHOCK_GRID=own` (a grid sized for each point's Mach number) or `shared` (one grid sized for the highest node): the example's
/// drag table with a `RESULT` line per point (Cd parts and iterations) and the timing breakdown.
#[test]
#[ignore = "A/B: solves the example's drag table twice-shaped on the GPU"]
fn perf_2d_table_grid_ab() {
    let shared = match std::env::var("BOWSHOCK_GRID").as_deref() {
        Ok("own") => false,
        Ok("shared") => true,
        other => panic!("BOWSHOCK_GRID must be own or shared, got {other:?}"),
    };
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = job_for(plan, 120.0, nodes((0.1, 3.0)).unwrap(), CfdGrid::Coarse);
    let iters = Arc::new(Mutex::new(Vec::new()));
    let sink = iters.clone();
    let _ = solver::engine::timing::take_timings();
    let t0 = Instant::now();
    let table = solve_sized(
        &job,
        &Arc::new(AtomicBool::new(false)),
        move |e| {
            if let Event::Point(p) = e {
                sink.lock().unwrap().push(p.iterations);
            }
        },
        shared,
        false,
    )
    .expect("the example solves");
    let wall = t0.elapsed().as_secs_f64();
    let iters = iters.lock().unwrap();
    for (p, n) in table.points.iter().zip(iters.iter()) {
        println!(
            "RESULT {{\"grid\":\"{}\",\"mach\":{},\"cd\":{:.6},\"friction\":{:.6},\"pressure\":{:.6},\"base\":{:.6},\"fins\":{:.6},\"other\":{:.6},\"quality\":\"{:?}\",\"iterations\":{n}}}",
            if shared { "shared" } else { "own" },
            p.mach,
            p.cd,
            p.friction,
            p.pressure,
            p.base,
            p.fins,
            p.other,
            p.quality
        );
    }
    timing_report(if shared { "2d-table-grid-shared" } else { "2d-table-grid-own" }, &solver::engine::timing::take_timings(), wall);
}

/// Diagnostic: how the Cd at M 0.1 and 1.0 depends on the grid shape (own / shared) and the stop rule: the app's rule, a shorter mean-stationary window, and fixed-length runs
/// without any stop rule (the spread over iteration counts is the limit cycle). One `STUDY` line per run.
#[test]
#[ignore = "diagnostic: M 0.1 / 1.0 stop-rule and grid-shape study on the GPU"]
fn perf_2d_stop_rule_study() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let build = |shared: bool| {
        let mut a = solver::Analysis::new(&plan.body)
            .unwrap()
            .viscous(solver::FlightConditions { atmosphere: solver::Atmosphere::Isa { altitude_m: 120.0 } })
            .drag_tolerance(DRAG_TOLERANCE)
            .resolution(solver::Resolution::Coarse)
            .roughness(plan.body_roughness)
            .backend(solver::Backend::Gpu);
        if shared {
            a = a.grid_mach(3.0);
        }
        if let Some(fins) = &plan.fins {
            a = a.fins(fins.clone());
        }
        a
    };
    // (label, mean_window, fixed iterations)
    let variants: [(&str, Option<usize>, Option<usize>); 7] = [
        ("app", None, None),
        ("window3000", Some(3000), None),
        ("window2000", Some(2000), None),
        ("fixed16000", None, Some(16000)),
        ("fixed20000", None, Some(20000)),
        ("fixed24000", None, Some(24000)),
        ("fixed28000", None, Some(28000)),
    ];
    for mach in [0.1, 1.0] {
        for shared in [false, true] {
            for (label, window, fixed) in variants {
                if mach > 0.5 && !(label == "app" || label == "fixed16000" || label == "fixed24000") {
                    continue;
                }
                let base = build(shared);
                let mut n = base.engine_cases(&[mach]).unwrap()[0].numerics;
                if let Some(w) = window {
                    n.mean_window = Some(w);
                }
                if let Some(f) = fixed {
                    (n.max_iter, n.min_iter) = (f, f);
                }
                let t0 = Instant::now();
                let polar = base.numerics(n).run(&[mach]).expect("the point solves");
                let p = &polar.points[0];
                println!(
                    "STUDY {{\"mach\":{mach},\"grid\":\"{}\",\"variant\":\"{label}\",\"iterations\":{},\"stop\":\"{:?}\",\"cd_solver\":{:.6},\"friction\":{:.6},\"pressure\":{:.6},\"base\":{:.6},\"wall_s\":{:.2}}}",
                    if shared { "shared" } else { "own" },
                    p.detail.iterations,
                    p.detail.stop_reason,
                    p.drag.forebody_pressure + p.drag.friction.unwrap_or(0.0) + p.drag.base,
                    p.drag.friction.unwrap_or(0.0),
                    p.drag.forebody_pressure,
                    p.drag.base,
                    t0.elapsed().as_secs_f64()
                );
            }
        }
    }
}

/// Diagnostic (no `PERF` line): the same 10 Mach numbers as one `Analysis::run` sweep (warm starts from point to point, one grid
/// for all points sized for the highest Mach), to show what the app's one-`Analysis`-per-Mach solve gives up.
#[test]
#[ignore = "diagnostic: the example's drag table as one warm-started sweep on the GPU"]
fn perf_2d_table_one_sweep() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let machs = nodes((0.1, 3.0)).unwrap();
    let mut analysis = solver::Analysis::new(&plan.body)
        .unwrap()
        .viscous(solver::FlightConditions { atmosphere: solver::Atmosphere::Isa { altitude_m: 120.0 } })
        .drag_tolerance(DRAG_TOLERANCE)
        .resolution(solver::Resolution::Coarse)
        .roughness(plan.body_roughness);
    if let Some(fins) = &plan.fins {
        analysis = analysis.fins(fins.clone());
    }
    let _ = solver::engine::timing::take_timings();
    let t0 = Instant::now();
    let polar = analysis.run(&machs).expect("the sweep solves");
    let wall = t0.elapsed().as_secs_f64();
    for p in &polar.points {
        println!("M {:.2} Cd {:.4} {:?} {} iterations", p.mach, p.drag.total, p.quality, p.detail.iterations);
    }
    timing_report("diag-2d-one-sweep", &solver::engine::timing::take_timings(), wall);
}

/// The example document without its fins (the 3D engine's finless wedge table), written to `BOWSHOCK_FINLESS_FIXTURE=<path>` for a drive script
/// (`BOWSHOCK_OPEN`): `BOWSHOCK_FINLESS_FIXTURE=/tmp/example-finless.bowshock cargo test -p bowshock -- --ignored the_finless_example --nocapture`.
#[test]
#[ignore = "writes the finless example document for the drive scripts"]
fn the_finless_example_document() {
    let (mut rocket, _) = example();
    let fins: Vec<_> = rocket.radials().iter().filter(|r| format!("{:?}", r.kind).contains("Fin")).map(|r| r.id).collect();
    assert!(!fins.is_empty(), "the example has fin sets");
    for id in fins {
        rocket.remove_radial(id);
    }
    let vehicle = from_model::vehicle(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
    assert!(plan(&rocket, &vehicle, UnitSystem::default()).unwrap().fins.is_none());
    let path = std::env::var_os("BOWSHOCK_FINLESS_FIXTURE").expect("set BOWSHOCK_FINLESS_FIXTURE=<path>");
    std::fs::write(path, rocket.to_bytes()).unwrap();
}

/// The half domain at incidence of the 3D engine (`Engine::Solver3`: base-wake grid, base solved) against the sting-grid lift case (`Engine::Legacy`) for the example rocket's stability nodes
/// (coarse grid, GPU): CN, `x_cp` and the axial force per Mach number and angle. Reported, not gated: the two differ because the base is solved instead of a sting, and by a mild fin-grid change.
#[test]
#[ignore = "solves the example's stability nodes twice on the GPU"]
fn half_domain_against_the_sting_grid() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let nodes = lift_nodes((0.1, 3.0)).unwrap();
    let conditions: Vec<solver::Condition> = nodes.iter().flat_map(|&m| LIFT_ALPHAS.iter().map(move |&a| solver::Condition::new(m, a))).collect();
    let run = |engine: solver::Engine| {
        let mut a = solver::Analysis::new(&plan.body).unwrap().engine(engine).resolution(solver::Resolution::Coarse).backend(solver::Backend::Gpu);
        if let Some(f) = &plan.fins {
            a = a.fins(f.clone());
        }
        let t = Instant::now();
        let polar = a.run(&conditions).expect("the stability nodes solve");
        println!("{engine:?}: {:.1} s on {:?}", t.elapsed().as_secs_f64(), polar.backend);
        polar
    };
    let (old, new) = (run(solver::Engine::Legacy), run(solver::Engine::Solver3));
    let cal = plan.body.nose.diameter;
    println!("| Mach | alpha | CN sting | CN base | dCN % | x_cp sting m | x_cp base m | d x_cp mm | d x_cp cal | CA sting | CA base | its sting | its base | quality base |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for (o, n) in old.points.iter().zip(&new.points) {
        let (fo, fn_) = (o.forces.unwrap(), n.forces.unwrap());
        println!(
            "| {:.2} | {:.0} | {:.4} | {:.4} | {:+.1} | {:.4} | {:.4} | {:+.1} | {:+.3} | {:.4} | {:.4} | {} | {} | {:?} |",
            o.mach,
            o.alpha_deg,
            fo.cn,
            fn_.cn,
            100.0 * (fn_.cn - fo.cn) / fo.cn,
            fo.x_cp,
            fn_.x_cp,
            1000.0 * (fn_.x_cp - fo.x_cp),
            (fn_.x_cp - fo.x_cp) / cal,
            fo.ca,
            fn_.ca,
            o.detail.iterations,
            n.detail.iterations,
            n.quality
        );
    }
}

/// The product default end to end on the GPU: with no `BOWSHOCK_ENGINE`, the FINNED example through the app's solve (`solve_sized`) must be the 3D engine's table (`bands`), with the drag
/// band of the points and the margin band of the angles, and its OpenRocket export must read back through the importer.
#[test]
#[ignore = "solves the finned example's table and angles on the GPU with the default engine"]
fn product_default_engine_end_to_end() {
    assert!(std::env::var("BOWSHOCK_ENGINE").is_err(), "the point is the default: run without BOWSHOCK_ENGINE");
    assert!(solver::gpu_name().is_some(), "needs a GPU");
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "the default engine on a machine with a GPU");
    let (mut rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    assert!(plan.fins.is_some());
    let job = Job { stability: lift_nodes((0.1, 3.0)).unwrap(), ..job_for(plan, 120.0, nodes((0.1, 3.0)).unwrap(), CfdGrid::Coarse) };
    let t0 = Instant::now();
    let table = solve_sized(&job, &Arc::new(AtomicBool::new(false)), |_| (), true, warm_start()).expect("the example solves");
    println!(
        "{} points + {} angle points on {}; {:.1} s wall; notes {:?}",
        table.points.len(),
        table.lift.as_ref().map_or(0, |l| l.points.len()),
        table.backend,
        t0.elapsed().as_secs_f64(),
        table.notes
    );
    assert!(table.bands && table.lift.as_ref().is_some_and(|l| l.bands), "a 3D table carries the bands");
    assert!(table.notes.iter().all(|n| !n.contains("No GPU")));
    for p in &table.points {
        let b = solver::uncertainty::cd_band(
            p.cd,
            p.mach,
            solver::Resolution::Coarse,
            solver::uncertainty::BodyFeatures { boattail: table.boattail, friction_share: p.friction / p.cd },
        );
        println!("BAND M {:.2} cd {:.4} [{:.4}, {:.4}]", p.mach, p.cd, p.cd - b.low, p.cd + b.high);
    }
    let files = crate::analyze::openrocket::export(&table);
    println!("{}", files.drag);
    let stability = files.stability.expect("the table has the angles");
    println!("{stability}");
    let drag = crate::analyze::import::parse(&files.drag, crate::analyze::import::Source::OpenRocket).unwrap();
    assert_eq!(drag.rows.len(), table.points.len());
    let stab = crate::analyze::import::parse(&stability, crate::analyze::import::Source::OpenRocket).unwrap();
    assert!(stab.rows.iter().all(|r| r.cn.is_some() && r.cm.is_some() && r.cp.is_some()));
    // the document with the table stored, for a drive script (`BOWSHOCK_OPEN`)
    if let Some(path) = std::env::var_os("BOWSHOCK_CFD_FIXTURE") {
        assert!(rocket.store_cfd_table(table));
        std::fs::write(path, rocket.to_bytes()).unwrap();
    }
}
