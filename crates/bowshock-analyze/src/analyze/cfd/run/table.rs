//! The table a solve ends in, whole or stopped early.

use super::{backend_text, solves_3d, Job, Part};
use crate::analyze::cfd::fresh::now;
use crate::analyze::solve::{Outcome, Slot, Tracker};
use bowshock_app_core::cfd_plan::{lift_key, nodes, table_key, Plan, SOLVER_CEILING};
use bowshock_app_core::cfd_wording;
use bowshock_cfd as solver;
use bowshock_model::{CfdLiftTable, CfdPoint, CfdQuality, CfdTable};

/// What a table of `job` is made of when its solve ends, whole or early.
pub(in crate::analyze) struct Tally {
    /// The solved points.
    pub(in crate::analyze) points: Vec<CfdPoint>,
    /// Notes on the table, the plan's first.
    pub(in crate::analyze) notes: Vec<String>,
    /// Points solved on the GPU and on the CPU.
    pub(in crate::analyze) gpu: usize,
    pub(in crate::analyze) cpu: usize,
    /// Why the GPU was not used.
    pub(in crate::analyze) fallback: Option<String>,
}

/// The notes a table starts with: the plan's, and why the legacy engine solved it when the 3D engine would have but there is no GPU ([`solver::Engine::no_gpu_fallback`]).
pub(in crate::analyze::cfd) fn job_notes(job: &Job) -> Vec<String> {
    let mut notes = job.plan.notes.clone();
    notes.extend(solver::Engine::no_gpu_fallback().map(str::to_string));
    notes
}

/// The table of `job` from `tally`. `attempted` is how many of the job's Mach numbers were tried (all of them for a whole solve):
/// the key is the one of those nodes, so a table that stopped early reads as not the table of the whole range (see [`partial_of`]).
pub(in crate::analyze) fn table_from(job: &Job, tally: Tally, attempted: usize, seconds: f64) -> CfdTable {
    let Tally { points, mut notes, gpu, cpu, fallback } = tally;
    let stalled = points.iter().filter(|p| p.quality == CfdQuality::Stalled).count();
    if stalled > 0 {
        notes.push(format!("{stalled} point{} stopped at the iteration cap before the drag settled.", if stalled == 1 { "" } else { "s" }));
    }
    let backend = match (gpu, cpu) {
        (_, 0) => "GPU (Luma)",
        (0, _) => "CPU",
        _ => "GPU (Luma) and CPU",
    };
    let altitude = job.altitude.clamp(0.0, SOLVER_CEILING);
    CfdTable {
        key: table_key(job.plan.geometry, altitude, &job.nodes[..attempted.min(job.nodes.len())]),
        geometry: job.plan.geometry,
        stage: job.stage,
        solved_at: now(),
        solve_seconds: seconds,
        bands: solves_3d(),
        boattail: job.plan.body.boattail(),
        backend: backend.to_string(),
        fallback,
        altitude,
        notes,
        points,
        grid: job.grid,
        lift: None,
        power_on: None,
    }
}

/// The note for a Mach number the solver gave no point at.
pub(super) fn fallback_note(mach: f64) -> String {
    format!("Mach {mach:.2} did not converge and is interpolated from its neighbours.")
}

/// The table of a solve stopped after some points, from what `tracker` saw finish: `None` with fewer than two (a table needs a curve).
/// Its key is that of the Mach numbers tried, so it reads as stale for the whole range; [`partial_of`] says how much of it is covered.
pub fn partial_table(job: &Job, tracker: &Tracker, seconds: f64) -> Option<CfdTable> {
    // Machines that share the work finish out of order: the table keeps the Mach numbers from the first up to the first gap.
    let points = tracker.prefix_points();
    if points.len() < 2 {
        return None;
    }
    let attempted = tracker.done_prefix();
    let mut notes = job_notes(job);
    notes.extend(
        tracker
            .units()
            .iter()
            .enumerate()
            .take(attempted)
            .filter(|(i, _)| matches!(tracker.slot(*i), Slot::Done(d) if d.outcome == Outcome::Fallback))
            .map(|(_, u)| fallback_note(u.mach)),
    );
    let parts: Vec<Part> = tracker
        .prefix_machines()
        .into_iter()
        .filter_map(|(m, units, cpu_units)| {
            let row = tracker.machines().get(m)?;
            Some(Part { device: row.device().unwrap_or_default().to_string(), remote: row.remote, units, cpu_units })
        })
        .collect();
    // The 3D angles: the leading Mach numbers with every angle in are kept (like the drag points they read as stale for the whole
    // range); a Mach number with only some of its angles is left out, and says so.
    let (lift_points, lift_kept, half) = tracker.stability_kept();
    let mut stability = None;
    if job.stability.is_empty() {
        notes.push(cfd_wording::stopped_early(attempted, job.nodes.len(), None));
    } else {
        notes.push(cfd_wording::stopped_early(attempted, job.nodes.len(), Some((lift_kept, job.stability.len()))));
        notes.extend(half.map(cfd_wording::half_angle_note));
        if lift_kept > 0 {
            stability = Some(CfdLiftTable {
                key: lift_key(job.plan.geometry, &job.stability[..lift_kept]),
                solved_at: now(),
                solve_seconds: seconds,
                bands: solves_3d(),
                backend: backend_text(&parts),
                points: lift_points,
                notes: Vec::new(),
            });
        }
    }
    let (cpu, gpu) = (parts.iter().map(|p| p.cpu_units).sum(), parts.iter().map(|p| p.units - p.cpu_units).sum());
    let mut table = table_from(job, Tally { points, notes, gpu, cpu, fallback: tracker.fallback.clone() }, attempted, seconds);
    if parts.iter().any(|p| p.remote) {
        table.backend = backend_text(&parts);
    }
    table.lift = stability;
    Some(table)
}

/// How much of the table of the current range `table` is, when it is a table that stopped early: `(solved, of)` Mach numbers,
/// the first `solved` of the `of` that `mach` (the range on screen) asks for. `None` for any other table.
pub fn partial_of(plan: &Result<Plan, String>, table: &CfdTable, altitude: f64, mach: (f64, f64)) -> Option<(usize, usize)> {
    let (plan, nodes) = (plan.as_ref().ok()?, nodes(mach)?);
    (1..nodes.len()).find(|&n| table.key == table_key(plan.geometry, altitude, &nodes[..n])).map(|n| (n, nodes.len()))
}
