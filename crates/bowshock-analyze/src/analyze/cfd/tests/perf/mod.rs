//! Performance baselines and A/B studies of the solves as the app runs them: all `#[ignore]`d (they solve on the GPU), instrumentation only. Their `PERF` lines go
//! to the perf ledger (outside the repository; see `bowshock-cfd examples`'s `perf_e2e`).

use super::*;

mod baselines;
mod probes;
mod timing;
mod warm;

/// Prints the per-point timing table of the runs in `tm` (see `bowshock_cfd::engine::timing::PointTiming`) and the `PERF` line of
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

/// The grid setting of the timing runs: what the app does (`shared_grid()`), unless `BOWSHOCK_SHARED_GRID` says `1` / `on` / `true` (every node on the grid sized for the table's highest
/// Mach number) or `0` / `off` / `false` (every node on the grid sized for its own Mach number).
fn shared_grid_setting() -> bool {
    match std::env::var("BOWSHOCK_SHARED_GRID").ok().as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("1" | "on" | "true") => true,
        Some("0" | "off" | "false") => false,
        _ => shared_grid(),
    }
}

fn serde_json_perf(wall: f64, iters: f64) -> String {
    format!(
        "{{\"case\":\"3d-engine-finned-example\",\"precision\":\"f32\",\"cells\":null,\"iters\":{iters},\"us_per_iter\":{:.3},\"wall_s\":{wall:.3}}}",
        1e6 * wall / iters
    )
}
