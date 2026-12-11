//! The blocking solve of a whole table.

use super::nodes::{hint_next, solve_drag_nodes, solve_lift_nodes, Node};
use super::table::fallback_note;
use super::{backend_text, job_notes, lost_notes, parts, reduce_lift, run_fleet, shared_grid, solve_power_node, solves_3d, table_from, warm_start, work_list};
use super::{Event, Job, Outbox, Session, Tally};
use crate::analyze::cfd::fresh::now;
use crate::analyze::cfd::remote::Failed;
use bowshock_app_core::cfd_plan::{lift_key, SOLVER_CEILING};
use bowshock_app_core::cfd_wording;
use bowshock_cfd as solver;
use bowshock_model::{CfdLiftTable, CfdPowerOn, CfdPowerPoint, CfdTable};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

/// Solves the table of `job`, blocking: every Mach number of the drag table, then of the stability part, is a work item ([`work_list`]) taken by whichever machine is free.
/// `progress` gets [`Event::Machines`] first, then per point its [`Event::Iteration`]s and an [`Event::Point`]; a set `cancel` ends the solve with [`CANCELLED`] within one report.
pub fn solve(job: &Job, cancel: &Arc<AtomicBool>, progress: impl Fn(Event) + Send + Sync + 'static) -> Result<CfdTable, String> {
    solve_sized(job, cancel, progress, shared_grid(), warm_start())
}

/// [`solve`], with the grid of every point sized for the table's highest Mach number (`shared_grid`) or, as before, for the point's own, and the points started from a
/// neighbouring Mach number's field (`warm`) or from the free stream (their axisymmetric seed).
pub(in crate::analyze::cfd) fn solve_sized(
    job: &Job,
    cancel: &Arc<AtomicBool>,
    progress: impl Fn(Event) + Send + Sync + 'static,
    shared_grid: bool,
    warm: bool,
) -> Result<CfdTable, String> {
    let started = Instant::now();
    let grid_mach = job.nodes.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let send: Outbox = Arc::new(progress);
    let altitude = job.altitude.clamp(0.0, SOLVER_CEILING);
    let n_drag = job.nodes.len();
    let items = Arc::new(work_list(job, warm));
    let mut notes = job_notes(job);
    if job.altitude > SOLVER_CEILING {
        notes.push("The solver's atmosphere ends at 20 km; solved there.".to_string());
    }
    let work = {
        let (job, cancel, send, items) = (Arc::new(job.clone()), cancel.clone(), send.clone(), items.clone());
        move |session: &mut Session, machine: usize, item: usize| -> Result<Node, Failed> {
            // the host set-up of the item that follows is built while the GPU iterates this one (a hint to the engine: the solve is the same without it)
            if let Some(next) = items.get(item + 1) {
                hint_next(&job, altitude, grid_mach, shared_grid, warm, next, session);
            }
            let item = &items[item];
            if item.power {
                return solve_power_node(&job, grid_mach, shared_grid, job.power_on[item.nodes[0]], session, &cancel).map(Node::Power);
            }
            if item.lift {
                return solve_lift_nodes(&job, grid_mach, shared_grid, warm, &item.nodes, session, machine, started, &cancel, &send).map(Node::Lift);
            }
            solve_drag_nodes(&job, altitude, grid_mach, shared_grid, warm, &item.nodes, session, machine, started, &cancel, &send).map(Node::Drag)
        }
    };
    let fleet = run_fleet(&job.compute, job.cpu_only, items.len(), started, cancel, &send, work);
    solver::release_prefetch();
    let fleet = fleet?;
    let mut tally = Tally { points: Vec::with_capacity(n_drag), notes, gpu: 0, cpu: 0, fallback: None };
    tally.notes.extend(lost_notes(&fleet));
    let mut raw: Vec<solver::PolarPoint> = Vec::new();
    let mut power: Vec<CfdPowerPoint> = Vec::new();
    for (item, (_, node)) in items.iter().zip(&fleet.done.results) {
        match node {
            Node::Drag(nodes) => {
                for (&k, node) in item.nodes.iter().zip(nodes) {
                    if node.cpu {
                        tally.cpu += 1;
                    } else {
                        tally.gpu += 1;
                    }
                    tally.fallback = tally.fallback.take().or_else(|| node.fallback.clone());
                    match node.point {
                        Some(point) => {
                            if let Some(r) = point.restart {
                                tally.notes.push(cfd_wording::restart_note(point.mach, &r));
                            }
                            tally.points.push(point);
                        }
                        None => tally.notes.push(fallback_note(job.nodes[k])),
                    }
                }
            }
            Node::Lift(node) => raw.extend(node.points.iter().cloned()),
            Node::Power(node) => match node.point {
                Some(point) => power.push(point),
                None => tally.notes.push(cfd_wording::power_on_left_out(node.mach)),
            },
        }
    }
    // the items of a warm solve are runs of the engine's order: back to ascending Mach number (then angle)
    tally.points.sort_by(|a, b| a.mach.total_cmp(&b.mach));
    raw.sort_by(|a, b| a.mach.total_cmp(&b.mach).then(a.alpha_deg.total_cmp(&b.alpha_deg)));
    if tally.points.len() < 2 && n_drag >= 2 {
        return Err("the solver did not converge at enough Mach numbers".to_string());
    }
    // The angles of the table: a stability part that gave too little leaves the drag table whole, with its reason in the notes.
    let mut stability_notes = Vec::new();
    let stability = if job.stability.is_empty() {
        None
    } else {
        match reduce_lift(&raw, job.stability.len(), &mut stability_notes) {
            Ok(points) => Some(points),
            Err(why) => {
                stability_notes.push(cfd_wording::stability_left_out(&why));
                None
            }
        }
    };
    let backend = backend_text(&parts(&fleet, Node::cpu));
    let seconds = started.elapsed().as_secs_f64();
    let mut table = table_from(job, tally, n_drag, seconds);
    table.backend.clone_from(&backend);
    table.lift = stability.map(|points| CfdLiftTable {
        key: lift_key(job.plan.geometry, &job.stability),
        solved_at: now(),
        solve_seconds: seconds,
        bands: solves_3d(),
        backend,
        points,
        notes: stability_notes.clone(),
    });
    if table.lift.is_none() {
        table.notes.extend(stability_notes);
    }
    if let (false, Some(jet)) = (job.power_on.is_empty(), job.plan.jet()) {
        power.sort_by(|a, b| a.mach.total_cmp(&b.mach));
        if power.is_empty() {
            table.notes.push(cfd_wording::power_on_none().to_string());
        } else {
            let ratios: Vec<(f64, f64)> = power.iter().map(|p| (p.mach, p.base)).collect();
            table.notes.push(cfd_wording::power_on_note(&jet, &ratios));
            table.power_on = Some(Box::new(CfdPowerOn { jet, solved_at: now(), solve_seconds: seconds, points: power, notes: Vec::new() }));
        }
    }
    Ok(table)
}
