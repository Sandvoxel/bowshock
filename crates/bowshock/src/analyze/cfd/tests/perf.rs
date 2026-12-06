//! Performance baselines and A/B studies of the solves as the app runs them: all `#[ignore]`d (they solve on the GPU), instrumentation
//! only. Their `PERF` lines go to the ledger (`perf/ledger.jsonl`, see `bowshock-validate`'s `perf_e2e`).

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bowshock_model::CfdGrid;

use super::*;
use bowshock_ui::units::UnitSystem;

/// Prints the per-point timing table of the runs in `tm` (see `bowshock_core::engine::timing::PointTiming`) and the `PERF` line of
/// the end-to-end case `case` (`wall` seconds in total). Instrumentation only.
fn timing_report(case: &str, tm: &[solver::engine::timing::PointTiming], wall: f64) {
    let perf = !case.starts_with("diag-");
    println!("dim mach alpha warm cells | build ctx upload reset | first_chunk rest(n,s) | dl(n,s) forces final | run | iters(stop/exec) stop");
    for t in tm {
        println!(
            "{} {:.2} {:.0} {} {} | {:.3} {:.3} {:.3} {:.3} | {:.3} ({},{:.3}) | ({},{:.3}) {:.3} {:.3} | {:.3} | {}/{} {}",
            t.dim,
            t.mach,
            t.alpha_deg,
            if t.warm { "warm" } else { "cold" },
            t.cells,
            t.build_s,
            t.ctx_s,
            t.upload_s,
            t.reset_s,
            t.first_chunk_s,
            t.chunks_rest,
            t.rest_chunks_s,
            t.downloads,
            t.download_s,
            t.forces_s,
            t.final_s,
            t.run_s,
            t.iters_stop,
            t.iters_exec,
            t.stop
        );
    }
    let sum = |f: fn(&solver::engine::timing::PointTiming) -> f64| tm.iter().map(f).sum::<f64>();
    let iters: usize = tm.iter().map(|t| t.iters_exec).sum();
    println!(
        "TOTAL wall {wall:.2} s over {} runs ({} cold): build {:.2} ctx {:.2} upload {:.2} reset {:.2} first_chunks {:.2} rest_chunks {:.2} downloads {:.2} forces {:.2} final {:.2} run_sum {:.2}; {iters} iterations",
        tm.len(),
        tm.iter().filter(|t| !t.warm).count(),
        sum(|t| t.build_s),
        sum(|t| t.ctx_s),
        sum(|t| t.upload_s),
        sum(|t| t.reset_s),
        sum(|t| t.first_chunk_s),
        sum(|t| t.rest_chunks_s),
        sum(|t| t.download_s),
        sum(|t| t.forces_s),
        sum(|t| t.final_s),
        sum(|t| t.run_s),
    );
    let cells = tm.iter().map(|t| t.cells).max().unwrap_or(0);
    if perf {
        // The 3D solve runs in f32 on the GPU (`Analysis::run` at an angle of attack), the 2D drag table in df32.
        let precision = if case.starts_with("3d") { "f32" } else { "df32" };
        println!(
            "PERF {{\"case\":\"{case}\",\"precision\":\"{precision}\",\"cells\":{cells},\"iters\":{iters},\"us_per_iter\":{:.3},\"launches_per_iter\":null,\"gpu_us_per_iter\":null,\"wall_s\":{wall:.3}}}",
            1e6 * wall / iters.max(1) as f64
        );
    }
}

/// End to end: the example rocket's drag table as the app solves it (`solve`, 10 Mach numbers over [0.1, 3.0], altitude 120 m,
/// coarse grid, this computer alone), with the per-point timing breakdown. Prints a `PERF` line for the `gpuq` ledger.
#[test]
#[ignore = "perf baseline: solves the example's whole drag table on the GPU"]
fn perf_2d_table_example() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: Vec::new(),
        power_on: Vec::new(),
    };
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
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: Vec::new(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: lift_nodes((0.1, 3.0)).unwrap(),
        power_on: Vec::new(),
    };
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

/// A/B of the grid shape of the app's table solve: `BOWSHOCK_GRID=own` (a grid sized for each point's Mach number, the old way)
/// or `shared` (one grid sized for the highest node): the example's drag table with a `RESULT` line per point (Cd parts and
/// iterations) and the timing breakdown.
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
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: Vec::new(),
        power_on: Vec::new(),
    };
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

/// Diagnostic: how the Cd of the app's points at M 0.1 and 1.0 depends on the grid shape (own / shared) and on the stop rule:
/// the app's rule, a shorter mean-stationary window, and fixed-length runs without any stop rule (Cd at several iteration counts
/// shows the size of the limit cycle). One `STUDY` line per run.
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

/// The half domain at incidence of the 3D engine (`Engine::Solver3`: the base-wake grid, the base solved) against today's sting-grid lift case (`Engine::Legacy`)
/// for the example rocket as the app solves its stability nodes (coarse grid, GPU): CN, `x_cp` and the axial force per Mach number and angle. The two differ
/// because the base is now solved instead of a sting and a mild fin-grid change; reported, not gated. `cargo nextest run --release -p bowshock half_domain_against --run-ignored only --no-capture`
/// through `tools/gpuq/gpuq`.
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

/// The grid setting of the timing runs: what the app does (`shared_grid()`), unless `BOWSHOCK_SHARED_GRID` says `1` / `on` / `true` (every node on the grid sized for the table's highest
/// Mach number) or `0` / `off` / `false` (every node on the grid sized for its own Mach number).
fn shared_grid_setting() -> bool {
    match std::env::var("BOWSHOCK_SHARED_GRID").ok().as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("1" | "on" | "true") => true,
        Some("0" | "off" | "false") => false,
        _ => shared_grid(),
    }
}

/// The product default end to end on the GPU: no `BOWSHOCK_ENGINE`, the FINNED example rocket through the app's solve (`solve_sized`) must be the 3D engine's table
/// (`bands`), with the drag band of the points and the margin band of the angles, and its OpenRocket export must read back through the importer.
/// `tools/gpuq/gpuq submit --host local --name product-default -- cargo nextest run --release -p bowshock product_default_engine --run-ignored only --no-capture`.
#[test]
#[ignore = "solves the finned example's table and angles on the GPU with the default engine"]
fn product_default_engine_end_to_end() {
    assert!(std::env::var("BOWSHOCK_ENGINE").is_err(), "the point is the default: run without BOWSHOCK_ENGINE");
    assert!(solver::gpu_name().is_some(), "needs a GPU");
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "the default engine on a machine with a GPU");
    let (mut rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    assert!(plan.fins.is_some());
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: lift_nodes((0.1, 3.0)).unwrap(),
        power_on: Vec::new(),
    };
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

/// Where the time of the 3D engine goes, through the app path: the FINNED example rocket as the app solves it under `BOWSHOCK_ENGINE=3d`: 10 sector points
/// at zero incidence, then 8 Mach numbers at 2 and 6 degrees on the half domain, one `run` per node (`solve`). Prints one line per solved point (the runner's
/// `PointTiming` joined with the facade's `FacadeTiming`), the sums by kind and the whole solve, and a `PERF` line.
/// The grid setting is the app's (`shared_grid()`) unless `BOWSHOCK_SHARED_GRID=0|1` overrides it (see [`shared_grid_setting`]).
/// `tools/gpuq/gpuq submit --host local --name engine3d-timing -- env BOWSHOCK_ENGINE=3d cargo nextest run --release -p bowshock engine3d_finned_timing --run-ignored only --no-capture`.
#[test]
#[ignore = "BOWSHOCK_ENGINE=3d: solves the finned example's table and angles on the GPU"]
fn engine3d_finned_timing() {
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "run with BOWSHOCK_ENGINE=3d");
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    assert!(plan.fins.is_some());
    let shared = shared_grid_setting();
    // `BOWSHOCK_MACHS=3.0` (a comma list): these Mach numbers instead of the table's, for the drag and for the angles (one node of each: the biggest grids, in a minute)
    let machs: Option<Vec<f64>> = std::env::var("BOWSHOCK_MACHS").ok().map(|v| v.split(',').filter_map(|m| m.trim().parse().ok()).collect());
    let draft = std::env::var("BOWSHOCK_GRID").is_ok_and(|g| g == "draft");
    // the power-on part of the app's table (the motor's jet at the nodes of `POWER_ON_NODES`) is opt-in (DESIGN3D item 58): `BOWSHOCK_POWER_ON=1` adds it to the full solve, the default solve has none
    let jet = plan.jet();
    let power_on = if plan.motor.is_some() && power_on_requested() { power_on_nodes(&nodes((0.1, 3.0)).unwrap()) } else { Vec::new() };
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: machs.clone().unwrap_or_else(|| nodes((0.1, 3.0)).unwrap()),
        stage: 1,
        grid: if draft { CfdGrid::Draft } else { CfdGrid::Coarse },
        compute: Default::default(),
        cpu_only: false,
        // as the app: the draft grid solves the drag alone; `BOWSHOCK_NO_ANGLES` leaves the angles out of a coarse solve (the drag table alone)
        stability: if draft || std::env::var_os("BOWSHOCK_NO_ANGLES").is_some() {
            Vec::new()
        } else {
            machs.unwrap_or_else(|| lift_nodes((0.1, 3.0)).unwrap())
        },
        power_on,
    };
    let _ = solver::engine::timing::take_timings();
    let _ = solver::take_facade_timings();
    let t0 = Instant::now();
    let table = solve_sized(&job, &Arc::new(AtomicBool::new(false)), |_| (), shared, warm_start()).expect("the example solves");
    let wall = t0.elapsed().as_secs_f64();
    let runs = solver::engine::timing::take_timings();
    let facade = solver::take_facade_timings();
    println!(
        "{} points + {} angle points on {}; {:.1} s wall (app solve {:.1} s); notes {:?}",
        table.points.len(),
        table.lift.as_ref().map_or(0, |l| l.points.len()),
        table.backend,
        wall,
        table.solve_seconds,
        table.notes
    );
    for t in facade.iter().filter(|t| t.what == "point") {
        println!(
            "START {} M {:.2} alpha {:.0}: seed {:?} neighbour {:?} wedge {} its {:.1} s, run {:.1} s",
            t.kind, t.mach, t.alpha_deg, t.seed, t.neighbour, t.seed_iters, t.seed_s, t.run_s
        );
    }
    for p in &table.points {
        println!(
            "DRAG M {:.2} cd {:.5} friction {:.5} pressure {:.5} base {:.5} fins {:.5} other {:.5} {:?}",
            p.mach, p.cd, p.friction, p.pressure, p.base, p.fins, p.other, p.quality
        );
    }
    if let Some(l) = &table.lift {
        for p in &l.points {
            println!("LIFT M {:.2} alpha {:.0} CN {:.4} x_cp {:.4} cd {:?} {:?}", p.mach, p.alpha_deg, p.cn, p.x_cp, p.cd, p.quality);
        }
    }
    if let Some(on) = &table.power_on {
        println!("JET {:?}", on.jet);
        for p in &on.points {
            println!("POWER M {:.2} friction x{:.4} pressure x{:.4} base x{:.4} {:?}", p.mach, p.friction, p.pressure, p.base, p.quality);
        }
        super::power_on::print_apogee_effect("example", &rocket, &table, jet.as_ref());
        // the same ratios on the Draft grid (BOWSHOCK_NO_DRAFT_RATIOS=1 leaves it out): what a cheaper power-on solve would give
        if std::env::var_os("BOWSHOCK_NO_DRAFT_RATIOS").is_none() {
            let plan = super::plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
            super::power_on::solve_ratios("example", &plan, &table, CfdGrid::Draft);
        }
        // the long-burn case (BOWSHOCK_NO_LONG_BURN=1 leaves it out): the same rocket with a 6.5 s motor, its jet at the same nodes, on the example's table
        if std::env::var_os("BOWSHOCK_NO_LONG_BURN").is_none() {
            super::power_on::long_burn(&rocket, &table, "RATT", "I90L", table.grid);
        }
    }
    println!("| dim | Mach | alpha | cells | iters (stop/exec) | stop | build | ctx | upload | reset | first chunk | rest chunks n | rest s | ms/iter | monitor forces | final |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    // one row per run of a solver (a retried point has two); the facade's own costs are per point and are summed by kind below
    let mut sums = [0.0f64; 8];
    for r in &runs {
        let per_iter = if r.chunks_rest > 0 { 1000.0 * r.rest_chunks_s / (r.chunks_rest * 50) as f64 } else { f64::NAN };
        println!(
            "| {}D | {:.2} | {:.0} | {} | {}/{} | {} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {} | {:.3} | {:.2} | {:.3} | {:.3} |",
            r.dim,
            r.mach,
            r.alpha_deg,
            r.cells,
            r.iters_stop,
            r.iters_exec,
            r.stop,
            r.build_s,
            r.ctx_s,
            r.upload_s,
            r.reset_s,
            r.first_chunk_s,
            r.chunks_rest,
            r.rest_chunks_s,
            per_iter,
            r.forces_s + r.download_s,
            r.final_s,
        );
        for (k, v) in
            [r.build_s, r.ctx_s, r.upload_s, r.reset_s, r.first_chunk_s, r.rest_chunks_s, r.forces_s + r.download_s, r.final_s].into_iter().enumerate()
        {
            sums[k] += v;
        }
    }
    println!("| runs | build | ctx | upload | reset | first chunk | rest chunks | monitor forces | final |");
    println!("| {} runs | {} |", runs.len(), sums.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" | "));
    let by = |what: &str, f: &dyn Fn(&solver::FacadeTiming) -> f64| facade.iter().filter(|t| t.what == what).map(f).sum::<f64>();
    let (case_s, post_s, host_s, field_s, drop_s) =
        (by("point", &|t| t.case_s), by("point", &|t| t.post_s), by("point", &|t| t.host_s), by("point", &|t| t.field_s), by("drop", &|t| t.drop_s));
    println!(
        "REUSED {} of {} cold points ran on a kept GPU solver",
        facade.iter().filter(|t| t.what == "point" && t.reused).count(),
        facade.iter().filter(|t| t.what == "point").count()
    );
    println!("| facade: {} points | case {case_s:.3} | post (device reduction + state download) {post_s:.3} | host (guards, wall samples) {host_s:.3} | Field3 {field_s:.3} | teardown {drop_s:.3} |", facade.iter().filter(|t| t.what == "point").count());
    let iterations: f64 = runs.iter().map(|r| r.iters_exec as f64).sum();
    let capped: Vec<String> =
        runs.iter().filter(|r| r.iters_exec >= 7500).map(|r| format!("{:.2}/{:.0} ({} it, {:.1} s)", r.mach, r.alpha_deg, r.iters_exec, r.run_s)).collect();
    let capped_s: f64 = runs.iter().filter(|r| r.iters_exec >= 7500).map(|r| r.run_s).sum();
    let run_total: f64 = runs.iter().map(|r| r.run_s).sum();
    let fixed = sums[0] + sums[1] + sums[2] + sums[3] + sums[4] + case_s + post_s + host_s + field_s + drop_s;
    println!("SUM {} runs, {iterations} iterations: iterating {run_total:.1} s of {wall:.1} s wall; fixed costs per point (build, context, upload, reset, first chunk, facade) {fixed:.1} s; points at the iteration cap: {capped:?} = {capped_s:.1} s", runs.len());
    // the finer parts (item 69): the set-up and the per-chunk host work by name, for the seed wedges (under 200 000 cells) and the finned points apart
    for (name, small) in [("seed wedges", true), ("finned points", false)] {
        let rs: Vec<_> = runs.iter().filter(|r| (r.cells < 200_000) == small).collect();
        let mut parts: Vec<(&str, f64)> = Vec::new();
        for r in &rs {
            for &(k, v) in &r.parts {
                match parts.iter_mut().find(|(n, _)| *n == k) {
                    Some((_, t)) => *t += v,
                    None => parts.push((k, v)),
                }
            }
        }
        let sum = |f: &dyn Fn(&solver::engine::timing::PointTiming) -> f64| rs.iter().map(|r| f(r)).sum::<f64>();
        println!(
            "PARTS {name}: {} runs, {} it, run {:.2} s | build {:.2} ctx {:.2} upload {:.2} reset {:.2} first chunk {:.2} (steady-state equivalent {:.2}) rest {:.2} downloads {:.2} forces {:.2} final {:.2} | {}",
            rs.len(),
            rs.iter().map(|r| r.iters_exec).sum::<usize>(),
            sum(&|r| r.run_s),
            sum(&|r| r.build_s),
            sum(&|r| r.ctx_s),
            sum(&|r| r.upload_s),
            sum(&|r| r.reset_s),
            sum(&|r| r.first_chunk_s),
            rs.iter().filter(|r| r.chunks_rest > 0).map(|r| r.rest_chunks_s / r.chunks_rest as f64).sum::<f64>(),
            sum(&|r| r.rest_chunks_s),
            sum(&|r| r.download_s),
            sum(&|r| r.forces_s),
            sum(&|r| r.final_s),
            parts.iter().map(|(k, v)| format!("{k} {v:.2}")).collect::<Vec<_>>().join(", ")
        );
    }
    let kinds = ["wedge", "sector", "half"];
    for k in kinds {
        let f: Vec<_> = facade.iter().filter(|t| t.what == "point" && t.kind == k).collect();
        if f.is_empty() {
            continue;
        }
        println!(
            "FACADE {k}: {} points, run {:.2} s (of which seed {:.2} s, {} wedge iterations), case {:.3}, post {:.3}, host {:.3}, Field3 {:.3}",
            f.len(),
            f.iter().map(|t| t.run_s).sum::<f64>(),
            f.iter().map(|t| t.seed_s).sum::<f64>(),
            f.iter().map(|t| t.seed_iters).sum::<usize>(),
            f.iter().map(|t| t.case_s).sum::<f64>(),
            f.iter().map(|t| t.post_s).sum::<f64>(),
            f.iter().map(|t| t.host_s).sum::<f64>(),
            f.iter().map(|t| t.field_s).sum::<f64>()
        );
    }
    let all = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, iterations];
    println!("PERF {}", serde_json_perf(wall, all[13]));
}

/// The host-side set-up of the points of the finned example (DESIGN3D item 69), no GPU: for a drag node and an angle node of every Mach number of the table, the grid cache
/// emptied first, the seconds of the mesher, the axis map, the grid clone, the solver arrays, the equations (wall distance included) and the seed wedge's build. `RAYON_NUM_THREADS`
/// or a loaded machine shows which parts are CPU bound.
#[test]
#[ignore = "timing of the host-side set-up of the finned example: seconds of CPU"]
fn host_setup_timing() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: lift_nodes((0.1, 3.0)).unwrap(),
        power_on: Vec::new(),
    };
    let grid_mach = job.nodes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let altitude = job.altitude.clamp(0.0, SOLVER_CEILING);
    let session = Session::Local { backend: solver::Backend::Cpu };
    let mut total = 0.0;
    for (kind, machs) in [(NodeKind::Drag, job.nodes.clone()), (NodeKind::Lift, job.stability.clone())] {
        for &m in &machs {
            if std::env::var("BOWSHOCK_PROBE_MACHS").is_ok_and(|l| !l.split(',').any(|x| x.trim().parse::<f64>().is_ok_and(|x| (x - m).abs() < 1e-9))) {
                continue;
            }
            let analysis = node_analysis(&job, kind, &session, altitude, grid_mach, true, m, false).ok().expect("the node's analysis");
            let c = if kind == NodeKind::Lift { solver::Condition::new(m, 2.0) } else { solver::Condition::from(m) };
            let t = Instant::now();
            let (notes, main_s, wedge_s) = analysis.host_build_probe(c, kind == NodeKind::Drag).unwrap();
            total += t.elapsed().as_secs_f64();
            println!(
                "HOST {} M {m:.2}: solver {main_s:.3} s + seed wedge {wedge_s:.3} s | {}",
                if kind == NodeKind::Lift { "angle" } else { "drag" },
                notes.iter().map(|(k, v)| format!("{k} {v:.3}")).collect::<Vec<_>>().join(", ")
            );
        }
    }
    println!("HOST total {total:.2} s");
}

/// The seed wedges of the finned example on the CPU (DESIGN3D item 69), no GPU: seconds and iterations of the wedge of a drag node, solved by the CPU solver in f64 (the GPU's
/// take 0.5 ms per iteration, 12-17 s for the table). `BOWSHOCK_PROBE_MACHS` picks the Mach numbers.
#[test]
#[ignore = "timing of the CPU solver on the seed wedges: minutes of CPU"]
fn cpu_seed_timing() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: Vec::new(),
        power_on: Vec::new(),
    };
    let grid_mach = job.nodes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let altitude = job.altitude.clamp(0.0, SOLVER_CEILING);
    let session = Session::Local { backend: solver::Backend::Cpu };
    for &m in &job.nodes {
        if std::env::var("BOWSHOCK_PROBE_MACHS").is_ok_and(|l| !l.split(',').any(|x| x.trim().parse::<f64>().is_ok_and(|x| (x - m).abs() < 1e-9))) {
            continue;
        }
        let analysis = node_analysis(&job, NodeKind::Drag, &session, altitude, grid_mach, true, m, false).ok().expect("the node's analysis");
        let (s, its) = analysis.seed_probe(solver::Condition::from(m), true).unwrap();
        println!("SEEDCPU M {m:.2}: {its} iterations, {s:.2} s = {:.2} ms per iteration", 1e3 * s / its.max(1) as f64);
    }
}

/// The draft-first flow as the app runs it (DESIGN3D item 57), through the app path on the finned example rocket: the draft solve (the drag at every Mach node, no angles) and then
/// the coarse solve of the same job (drag and the 3D angles), in one process like the app's two solves. Prints the time to the first result, the total, the two drag tables and
/// their difference per Mach number, the coarse angles, and a `PERF` line. `BOWSHOCK_DRAFT_ONLY=1` stops after the draft solve (a time on a slow device or backend).
/// `tools/gpuq/gpuq submit --host local --name draft-first -- env BOWSHOCK_ENGINE=3d cargo nextest run --release -p bowshock engine3d_draft_first --run-ignored only --no-capture`.
#[test]
#[ignore = "BOWSHOCK_ENGINE=3d: solves the finned example's draft and coarse tables on the GPU"]
fn engine3d_draft_first() {
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "run with BOWSHOCK_ENGINE=3d");
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = |grid: CfdGrid| Job {
        plan: plan.clone(),
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid,
        compute: Default::default(),
        cpu_only: false,
        stability: if grid == CfdGrid::Draft { Vec::new() } else { lift_nodes((0.1, 3.0)).unwrap() },
        power_on: Vec::new(),
    };
    // one `RUN` line per run of the solver (the timing model of DESIGN3D item 57 is fitted on these): pass, dimension, Mach, angle, cells, iterations executed, stop, run seconds, ms per iteration
    let solve = |grid: CfdGrid| {
        let _ = solver::engine::timing::take_timings();
        let t = Instant::now();
        let table = solve_sized(&job(grid), &Arc::new(AtomicBool::new(false)), |_| (), shared_grid_setting(), warm_start()).expect("the example solves");
        let wall = t.elapsed().as_secs_f64();
        for r in solver::engine::timing::take_timings() {
            let per_iter = if r.chunks_rest > 0 { 1000.0 * r.rest_chunks_s / (r.chunks_rest * 50) as f64 } else { f64::NAN };
            println!("RUN {grid:?} {}D {:.2} {:.0} {} {} {} {:.2} {per_iter:.2}", r.dim, r.mach, r.alpha_deg, r.cells, r.iters_exec, r.stop, r.run_s);
        }
        (table, wall)
    };
    println!("DEVICE {:?}", solver::gpu_name());
    let (draft, t_draft) = solve(CfdGrid::Draft);
    println!("DRAFT-FIRST first result: {} points on {} in {t_draft:.1} s", draft.points.len(), draft.backend);
    if std::env::var_os("BOWSHOCK_DRAFT_ONLY").is_some() {
        for p in &draft.points {
            println!(
                "DRAFT M {:.2} cd {:.5} friction {:.5} pressure {:.5} base {:.5} fins {:.5} {:?}",
                p.mach, p.cd, p.friction, p.pressure, p.base, p.fins, p.quality
            );
        }
        println!("PERF {{\"case\":\"3d-engine-draft-only\",\"precision\":\"f32\",\"cells\":null,\"iters\":0,\"us_per_iter\":0,\"wall_s\":{t_draft:.3}}}");
        return;
    }
    let (coarse, t_coarse) = solve(CfdGrid::Coarse);
    println!(
        "DRAFT-FIRST final result: {} points and {} angle points in {t_coarse:.1} s; total {:.1} s ({:.0} % over the coarse solve alone)",
        coarse.points.len(),
        coarse.lift.as_ref().map_or(0, |l| l.points.len()),
        t_draft + t_coarse,
        100.0 * t_draft / t_coarse
    );
    println!("| Mach | CD draft | CD coarse | diff % | friction % | pressure % | base % | fins % |");
    println!("|---|---|---|---|---|---|---|---|");
    let pct = |d: f64, c: f64| 100.0 * (d - c) / c;
    for (d, c) in draft.points.iter().zip(&coarse.points) {
        println!(
            "| {:.2} | {:.5} | {:.5} | {:+.1} | {:+.1} | {:+.1} | {:+.1} | {:+.1} |",
            c.mach,
            d.cd,
            c.cd,
            pct(d.cd, c.cd),
            pct(d.friction, c.friction),
            pct(d.pressure, c.pressure),
            pct(d.base, c.base),
            pct(d.fins, c.fins)
        );
    }
    if let Some(l) = &coarse.lift {
        for p in &l.points {
            println!("LIFT M {:.2} alpha {:.0} CN {:.4} x_cp {:.4} {:?}", p.mach, p.alpha_deg, p.cn, p.x_cp, p.quality);
        }
    }
    println!(
        "PERF {{\"case\":\"3d-engine-draft-first\",\"precision\":\"f32\",\"cells\":null,\"iters\":0,\"us_per_iter\":0,\"wall_s\":{:.3}}}",
        t_draft + t_coarse
    );
}

/// What a smaller device does to the biggest grids of the app's coarse solve (DESIGN3D item 57), emulated on a big one: the sector (Mach 3) and the half domain at 2 degrees (Mach 3) of the
/// example rocket on the shared grid (the Mach-3 grid at every node, as the app solves), on the GPU alone (no CPU fallback), `BOWSHOCK_ITERS` iterations (default 400) each. Run it under
/// `LUMA_MEMORY_BUDGET=<bytes>` (Luma's budget of array data is 80 % of the device's memory: a 6 GiB card has 5 153 960 755, an 8 GiB card 6 871 947 674), with and without
/// `BOWSHOCK_GPU_MEM_GUARD=off`, through `tools/gpuq/gpumem` for the process peak. Prints per domain the cells, the ms per iteration and the guard's refusal if there is one.
#[test]
#[ignore = "BOWSHOCK_ENGINE=3d: the biggest grids of the example's coarse solve on the GPU"]
fn engine3d_memory_budget() {
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "run with BOWSHOCK_ENGINE=3d");
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let iters: usize = std::env::var("BOWSHOCK_ITERS").ok().and_then(|v| v.parse().ok()).unwrap_or(400);
    for (what, condition) in [("sector", solver::Condition::from(3.0)), ("half domain 2 deg", solver::Condition::new(3.0, 2.0))] {
        let mut analysis = solver::Analysis::new(&plan.body)
            .unwrap()
            .viscous(solver::FlightConditions { atmosphere: solver::Atmosphere::Isa { altitude_m: 120.0 } })
            .roughness(plan.body_roughness)
            .resolution(solver::Resolution::Coarse)
            .backend(solver::Backend::Gpu)
            .grid_mach(3.0)
            .max_iterations(iters);
        if let Some(fins) = &plan.fins {
            analysis = analysis.fins(fins.clone()).fin_outline(plan.outline.clone());
        }
        let _ = solver::engine::timing::take_timings();
        let t = Instant::now();
        match analysis.run(&[condition]) {
            Ok(_) => {
                for r in solver::engine::timing::take_timings() {
                    let per_iter = if r.chunks_rest > 0 { 1000.0 * r.rest_chunks_s / (r.chunks_rest * 50) as f64 } else { f64::NAN };
                    println!("MEMBUDGET {what}: {} cells, {} iterations, {per_iter:.2} ms/it, {:.1} s", r.cells, r.iters_exec, t.elapsed().as_secs_f64());
                }
            }
            Err(e) => println!("MEMBUDGET {what}: refused: {e}"),
        }
    }
}

/// The work items of a solve: one per node without the warm start; with it two runs per kind (the points at or below the split from the lowest up, the others from the highest
/// down), each ascending, covering every node once.
#[test]
fn the_warm_start_makes_two_runs_per_kind_and_the_cold_start_one_item_per_node() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: nodes((0.1, 3.0)).unwrap(),
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: lift_nodes((0.1, 3.0)).unwrap(),
        power_on: Vec::new(),
    };
    let cold = work_list(&job, false);
    assert_eq!(cold.len(), job.nodes.len() + job.stability.len());
    assert!(cold.iter().all(|i| i.nodes.len() == 1));
    let warm = work_list(&job, true);
    // the subsonic sector points chain (0.5 to 0.9: 0.1 is a factor 5 away), the supersonic ones start from their seed; the half domain chains from Mach 1.1 up
    assert_eq!(
        warm.iter().map(|i| (i.lift, i.nodes.len())).collect::<Vec<_>>(),
        vec![(false, 1), (false, 3), (false, 1), (false, 1), (false, 1), (false, 1), (false, 1), (false, 1), (true, 1), (true, 1), (true, 1), (true, 5)]
    );
    // every node once, each run ascending
    for lift in [false, true] {
        let mut seen: Vec<usize> = warm.iter().filter(|i| i.lift == lift).flat_map(|i| i.nodes.clone()).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..if lift { job.stability.len() } else { job.nodes.len() }).collect::<Vec<_>>());
    }
    for item in &warm {
        let machs: Vec<f64> = item.nodes.iter().map(|&k| if item.lift { job.stability[k] } else { job.nodes[k] }).collect();
        assert!(machs.windows(2).all(|w| w[0] < w[1]), "ascending: {machs:?}");
    }
}

/// Variants of the warm start on the finned example through the app's analysis (`node_analysis`, shared grid, one `run` over the Mach numbers): `cold` (the seeded sectors), `default`
/// (the engine's settings) and `KEY=VALUE+KEY=VALUE` variants that set `BOWSHOCK_WARM_<KEY>` (`RESCALE` none / velocity / perturbation, `DRIFT` the factor on the drift tolerance,
/// `RAMP` cap / restart, `SPLIT`, `SUB` up / down, `RATIO`, `MINMACH`, `MAXMACH`: see `WarmTuning`). `BOWSHOCK_VARIANTS` lists them separated by spaces, `BOWSHOCK_WARM_HALF=1` takes
/// the stability nodes at 2 degrees (CN) instead of the drag nodes (CD), `BOWSHOCK_MACHS=1.1,1.3` a subset of the Mach numbers, `BOWSHOCK_GRID=draft` the quick grid. Prints the
/// iterations, the value and its change against the first variant per point, and the totals.
#[test]
#[ignore = "GPU: solves the finned example's table once per variant"]
fn engine3d_warm_variants() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let half = std::env::var_os("BOWSHOCK_WARM_HALF").is_some();
    let grid = if std::env::var("BOWSHOCK_GRID").is_ok_and(|g| g == "draft") { CfdGrid::Draft } else { CfdGrid::Coarse };
    let machs: Vec<f64> = match std::env::var("BOWSHOCK_MACHS") {
        Ok(v) => v.split(',').map(|m| m.trim().parse().unwrap()).collect(),
        Err(_) if half => lift_nodes((0.1, 3.0)).unwrap(),
        Err(_) => nodes((0.1, 3.0)).unwrap(),
    };
    let grid_mach = nodes((0.1, 3.0)).unwrap().iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: machs.clone(),
        stage: 1,
        grid,
        compute: Default::default(),
        cpu_only: false,
        stability: Vec::new(),
        power_on: Vec::new(),
    };
    let session = Session::Local { backend: solver::Backend::Gpu };
    let conditions: Vec<solver::Condition> = machs.iter().map(|&m| solver::Condition::new(m, if half { LIFT_ALPHAS[0] } else { 0.0 })).collect();
    let variants = std::env::var("BOWSHOCK_VARIANTS").unwrap_or_else(|_| "cold default".to_string());
    let mut reference: Option<Vec<f64>> = None;
    for name in variants.split_whitespace() {
        for k in ["RESCALE", "DRIFT", "RAMP", "SPLIT", "SUB", "RATIO", "MINMACH", "MAXMACH"] {
            std::env::remove_var(format!("BOWSHOCK_WARM_{k}"));
        }
        let warm = name != "cold";
        if warm && name != "default" {
            for kv in name.split('+') {
                let (k, v) = kv.split_once('=').unwrap_or_else(|| panic!("variant {name}: KEY=VALUE+KEY=VALUE"));
                std::env::set_var(format!("BOWSHOCK_WARM_{k}"), v);
            }
        }
        let kind = if half { NodeKind::Lift } else { NodeKind::Drag };
        let analysis = node_analysis(&job, kind, &session, 120.0, grid_mach, true, grid_mach, warm).unwrap_or_else(|_| panic!("the node analysis"));
        let _ = solver::take_facade_timings();
        let t = Instant::now();
        let polar = analysis.run(&conditions).expect("the table solves");
        let wall = t.elapsed().as_secs_f64();
        let starts = solver::take_facade_timings();
        let value = |p: &solver::PolarPoint| p.forces.map_or(p.drag.total, |f| f.cn);
        let values: Vec<f64> = polar.points.iter().map(value).collect();
        let (mut its, mut worst) = (0usize, 0.0f64);
        for (k, p) in polar.points.iter().enumerate() {
            let how = starts.iter().find(|s| s.what == "point" && s.mach == p.mach).map_or("", |s| if s.neighbour.is_empty() { s.seed } else { s.neighbour });
            let change = reference.as_ref().map_or(0.0, |r| 100.0 * (values[k] / r[k] - 1.0));
            worst = worst.max(change.abs());
            its += p.detail.iterations;
            println!(
                "VARIANT {name} M {:.2}: {} its, {} {:.5} ({change:+.2} % against cold), {:?}, start {how:?}",
                p.mach,
                p.detail.iterations,
                if half { "CN" } else { "CD" },
                values[k],
                p.detail.stop_reason
            );
        }
        println!("VSUM {name}: {its} iterations, {wall:.1} s wall, worst change {worst:.2} %");
        if reference.is_none() {
            reference = Some(values);
        }
    }
}

fn serde_json_perf(wall: f64, iters: f64) -> String {
    format!(
        "{{\"case\":\"3d-engine-finned-example\",\"precision\":\"f32\",\"cells\":null,\"iters\":{iters},\"us_per_iter\":{:.3},\"wall_s\":{wall:.3}}}",
        1e6 * wall / iters
    )
}

/// A/B of warm starts across Mach numbers on the 3D engine: the finned example's zero-incidence sector table (10 Mach numbers) cold per point against
/// `warm_start(true)` (ascending, each point from the neighbouring Mach number's field): iterations, Cd and wall per point, and the largest change of Cd.
/// The legacy 2D path found warm starts slower; this measures the 3D engine. `BOWSHOCK_WARM_HALF=1` does the same for the half domain (8 Mach numbers at 2 and 6 degrees).
#[test]
#[ignore = "A/B on the GPU: solves the finned example's sector table twice"]
fn engine3d_warm_start_ab() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let half = std::env::var("BOWSHOCK_WARM_HALF").is_ok();
    let conditions: Vec<solver::Condition> = if half {
        lift_nodes((0.1, 3.0)).unwrap().iter().flat_map(|&m| LIFT_ALPHAS.iter().map(move |&a| solver::Condition::new(m, a))).collect()
    } else {
        nodes((0.1, 3.0)).unwrap().into_iter().map(solver::Condition::from).collect()
    };
    let run = |warm: bool| {
        let mut a = solver::Analysis::new(&plan.body)
            .unwrap()
            .engine(solver::Engine::Solver3)
            .resolution(solver::Resolution::Coarse)
            .backend(solver::Backend::Gpu)
            .warm_start(warm);
        if let Some(f) = &plan.fins {
            a = a.fins(f.clone());
        }
        let t = Instant::now();
        let polar = a.run(&conditions).expect("the points solve");
        (polar, t.elapsed().as_secs_f64())
    };
    let ((cold, t_cold), (warm, t_warm)) = (run(false), run(true));
    println!("cold {t_cold:.1} s, warm {t_warm:.1} s");
    println!("| Mach | alpha | its cold | its warm | stop cold | stop warm | value cold | value warm | change % |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let (mut worst, mut its_c, mut its_w) = (0.0f64, 0usize, 0usize);
    for (c, w) in cold.points.iter().zip(&warm.points) {
        let value = |p: &solver::PolarPoint| p.forces.map_or(p.drag.total, |f| f.cn);
        let rel = 100.0 * (value(w) - value(c)) / value(c);
        worst = worst.max(rel.abs());
        its_c += c.detail.iterations;
        its_w += w.detail.iterations;
        println!(
            "| {:.2} | {:.0} | {} | {} | {:?} | {:?} | {:.5} | {:.5} | {:+.3} |",
            c.mach,
            c.alpha_deg,
            c.detail.iterations,
            w.detail.iterations,
            c.detail.stop_reason,
            w.detail.stop_reason,
            value(c),
            value(w),
            rel
        );
    }
    println!("WARM total iterations cold {its_c} warm {its_w}; worst change {worst:.3} % ({})", if half { "CN" } else { "Cd" });
}

/// What oscillates at the points the finless half domain does not settle (see the table of `half_domain_against_the_sting_grid`): the finless example body on
/// the base-wake half domain at M 0.5 and 0.8 at 2 and 6 degrees, M 0.95 at 2 degrees, with M 1.1 and 1.3 as settled controls. Runs 3000 iterations cold, then
/// 4000 more in chunks of 10 sampling CN, CA, the base axial force, the nose and afterbody CN from the device reductions: per series the mean, the slope over
/// the window (relative drift), the peak-to-peak and the dominant period (iterations) of the detrended samples.
#[test]
#[ignore = "GPU: eight cases of 7000 iterations on the half domain"]
fn engine3d_subsonic_wake_history() {
    use std::sync::Mutex;
    static CASE: Mutex<Option<solver::engine::case3::Case3>> = Mutex::new(None);
    fn capture(c: &mut solver::engine::case3::Case3) {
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
        let mut r = solver::engine::gpu3::GpuRunner3::new(&case, solver::Precision::F32).expect("a GPU");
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
        // an offline stop rule on the CN history sampled every 50 iterations (the first 3000 from the run, then every fifth sample of the series): the first
        // iteration at which two successive windows of 5 samples (250 iterations) have means within `tol` of each other, and what that mean is against the mean
        // over iterations 3000 to 7000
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
    use solver::engine::case3::{Case3, Tier};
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
        let samples = solver::engine::run3::wall_samples(&s.grid, &s.u);
        let ws = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let f = solver::engine::field3::field3_of(case, &s.grid, &s.u, 100, 1.0);
        let fs = t.elapsed().as_secs_f64();
        let t = Instant::now();
        let d = solver::engine::run3::drag_parts(case, &s.grid, &s.u, s.cfg.freestream[4]);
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

/// The finned example's drag table with the drag split the app's table does not keep, per Mach number: body friction, forebody pressure, base, fin friction, fin pressure
/// (the facade's `Drag`), the point's wall time, iterations and ms/iter, y+, from the analysis the app builds for its drag nodes (`node_analysis`). Works for both
/// engines (`BOWSHOCK_ENGINE=3d` or unset, the legacy 2D RANS with the empirical fins: its split has no fin friction).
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
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: machs.clone(),
        stage: 1,
        grid,
        compute: Default::default(),
        cpu_only: false,
        stability: Vec::new(),
        power_on: Vec::new(),
    };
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
    let job = Job {
        plan,
        altitude: 120.0,
        nodes: vec![mach],
        stage: 1,
        grid: CfdGrid::Coarse,
        compute: Default::default(),
        cpu_only: false,
        stability: Vec::new(),
        power_on: Vec::new(),
    };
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

/// The stop rule of an angle-of-attack point of the stability solve, as the app solves it (the example rocket's half domain at 2 degrees, the Lift tier on the Coarse grid, one cold
/// `run` per Mach number): stop reason, iterations, wall seconds, CN and `x_cp` (calibres from the nose). `BOWSHOCK_INC_REF=1` runs the reference instead: the range rule off, the mean rule at
/// 5e-4 over windows of 2000, 24 000 iterations at most. `BOWSHOCK_MACHS=0.5,1.1,2.3` picks the Mach numbers.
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
