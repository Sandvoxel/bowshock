//! Warm-start work lists and A/B runs across Mach numbers.

use std::time::Instant;

use bowshock_model::CfdGrid;

use super::*;
use bowshock_ui::units::UnitSystem;

/// The work items of a solve: one per node without the warm start; with it two runs per kind (the points at or below the split from the lowest up, the others from the highest
/// down), each ascending, covering every node once.
#[test]
fn the_warm_start_makes_two_runs_per_kind_and_the_cold_start_one_item_per_node() {
    let (rocket, vehicle) = example();
    let plan = plan(&rocket, &vehicle, UnitSystem::default()).unwrap();
    let job = Job { stability: lift_nodes((0.1, 3.0)).unwrap(), ..job_for(plan, 120.0, nodes((0.1, 3.0)).unwrap(), CfdGrid::Coarse) };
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

/// Variants of the warm start on the finned example through `node_analysis` (shared grid, one `run` over the Mach numbers): `cold`, `default` and `KEY=VALUE+KEY=VALUE` variants setting `BOWSHOCK_WARM_<KEY>` (see `WarmTuning`).
/// `BOWSHOCK_VARIANTS` lists them space-separated, `BOWSHOCK_WARM_HALF=1` takes the 2-degree stability nodes (CN) instead of the drag nodes, `BOWSHOCK_MACHS` a subset, `BOWSHOCK_GRID=draft` the quick grid; prints iterations, value and change against the first variant.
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
    let job = job_for(plan, 120.0, machs.clone(), grid);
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

/// A/B of warm starts across Mach numbers on the 3D engine: the finned example's zero-incidence sector table (10 Mach numbers) cold per point against `warm_start(true)` (ascending, each point from the neighbouring
/// Mach number's field): iterations, Cd and wall per point, and the largest change of Cd. `BOWSHOCK_WARM_HALF=1` does the same for the half domain (8 Mach numbers at 2 and 6 degrees).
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
