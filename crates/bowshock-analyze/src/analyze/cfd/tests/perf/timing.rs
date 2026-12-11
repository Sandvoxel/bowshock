//! Timing of the 3D engine through the app path: the full solve, host set-up, CPU seed wedges, draft-first and memory budget.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use bowshock_model::CfdGrid;

use super::*;
use bowshock_ui::units::UnitSystem;

/// Where the time of the 3D engine goes, through the app path: the FINNED example under `BOWSHOCK_ENGINE=3d` (10 sector points at zero incidence, then 8 Mach numbers at 2 and 6 degrees
/// on the half domain, one `run` per node). Prints a line per point (`PointTiming` joined with `FacadeTiming`), the sums by kind, the whole solve and a `PERF` line; the grid setting is the app's unless `BOWSHOCK_SHARED_GRID=0|1` ([`shared_grid_setting`]).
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
    // the power-on part (the motor's jet at the nodes of `POWER_ON_NODES`) is opt-in: `BOWSHOCK_POWER_ON=1` adds it to the full solve
    let jet = plan.jet();
    let power_on = if plan.motor.is_some() && power_on_requested() { power_on_nodes(&nodes((0.1, 3.0)).unwrap()) } else { Vec::new() };
    // as the app: the draft grid solves the drag alone; `BOWSHOCK_NO_ANGLES` leaves the angles out of a coarse solve (the drag table alone)
    let stability =
        if draft || std::env::var_os("BOWSHOCK_NO_ANGLES").is_some() { Vec::new() } else { machs.clone().unwrap_or_else(|| lift_nodes((0.1, 3.0)).unwrap()) };
    let grid = if draft { CfdGrid::Draft } else { CfdGrid::Coarse };
    let job = Job { stability, power_on, ..job_for(plan, 120.0, machs.unwrap_or_else(|| nodes((0.1, 3.0)).unwrap()), grid) };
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
    // the finer parts: the set-up and the per-chunk host work by name, for the seed wedges (under 200 000 cells) and the finned points apart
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

/// The host-side set-up of the finned example's points, no GPU: for a drag node and an angle node of every Mach number, the grid cache emptied first, the seconds of the mesher, axis map, grid clone,
/// solver arrays, equations (wall distance included) and seed wedge. `RAYON_NUM_THREADS` or a loaded machine shows which parts are CPU bound.
#[test]
#[ignore = "timing of the host-side set-up of the finned example: seconds of CPU"]
fn host_setup_timing() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = Job { stability: lift_nodes((0.1, 3.0)).unwrap(), ..job_for(plan, 120.0, nodes((0.1, 3.0)).unwrap(), CfdGrid::Coarse) };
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

/// The seed wedges of the finned example on the CPU, no GPU: seconds and iterations of the wedge of a drag node, solved by the CPU solver in f64 (the GPU's
/// take 0.5 ms per iteration, 12-17 s for the table). `BOWSHOCK_PROBE_MACHS` picks the Mach numbers.
#[test]
#[ignore = "timing of the CPU solver on the seed wedges: minutes of CPU"]
fn cpu_seed_timing() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = job_for(plan, 120.0, nodes((0.1, 3.0)).unwrap(), CfdGrid::Coarse);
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

/// The draft-first flow as the app runs it, on the finned example: the draft solve (drag at every Mach node, no angles) then the coarse solve of the same job (drag and 3D angles) in one process. Prints the time
/// to the first result, the total, the two drag tables and their difference per Mach number, the coarse angles and a `PERF` line; `BOWSHOCK_DRAFT_ONLY=1` stops after the draft solve.
#[test]
#[ignore = "BOWSHOCK_ENGINE=3d: solves the finned example's draft and coarse tables on the GPU"]
fn engine3d_draft_first() {
    assert_eq!(solver::Engine::from_env(), solver::Engine::Solver3, "run with BOWSHOCK_ENGINE=3d");
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = |grid: CfdGrid| Job {
        stability: if grid == CfdGrid::Draft { Vec::new() } else { lift_nodes((0.1, 3.0)).unwrap() },
        ..job_for(plan.clone(), 120.0, nodes((0.1, 3.0)).unwrap(), grid)
    };
    // one `RUN` line per run of the solver: pass, dimension, Mach, angle, cells, iterations executed, stop, run seconds, ms per iteration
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

/// What a smaller device does to the biggest grids of the app's coarse solve, emulated on a big one: the sector (Mach 3) and the half domain at 2 degrees (Mach 3) on the shared grid, GPU alone, `BOWSHOCK_ITERS`
/// iterations (default 400) each. Run under `LUMA_MEMORY_BUDGET=<bytes>` (80 % of the device memory), with and without `BOWSHOCK_GPU_MEM_GUARD=off`; prints cells, ms per iteration and any refusal by the guard.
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
