//! The work items of a solve and the solver calls behind them.

use super::{built_up, lift_point, quality, restart_of, sink, solves_3d, Event, Job, Outbox, Session};
use crate::analyze::cfd::fields::FieldRef;
use crate::analyze::cfd::remote::Failed;
use crate::analyze::solve::{Outcome, PointDone};
use bowshock_app_core::cfd_plan::{DRAG_SIZING_MACH_FLOOR, DRAG_TOLERANCE, LIFT_ALPHAS, SOLVER_CEILING};
use bowshock_cfd as solver;
use bowshock_model::{CfdGrid, CfdPoint, CfdPowerPoint, CfdQuality};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// What a node needs solved.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::analyze::cfd) enum NodeKind {
    /// A Mach number at zero incidence.
    Drag,
    /// A Mach number at the angles of attack.
    Lift,
    /// A Mach number at zero incidence of the body alone (no fins: the axisymmetric wedge) with the motor jet on ([`Plan::motor`]), and [`NodeKind::PowerOff`]: the same without it.
    PowerOn,
    PowerOff,
}

/// The Mach number a node's grid walls are sized for on a shared sizing: its own, floored for drag nodes at [`DRAG_SIZING_MACH_FLOOR`] (a low-Mach drag
/// node sized for itself is under-resolved: Mach 0.1 reads CD +8 %), and never above `table_max`.
fn sizing_mach(kind: NodeKind, mach: f64, table_max: f64) -> f64 {
    match kind {
        NodeKind::Lift => mach.min(table_max),
        // the power-on pair is a wedge of the body alone at a drag node's Mach number: the grid of the drag node it is compared with
        NodeKind::Drag | NodeKind::PowerOn | NodeKind::PowerOff => mach.max(DRAG_SIZING_MACH_FLOOR).min(table_max),
    }
}

/// The [`solver::Analysis`] of one node of either kind: body, fins and outline, resolution (the job's grid for drag nodes, always coarse for angles), backend, fields,
/// flight conditions, roughness, drag tolerance (drag nodes) and shared grid. The legacy angle solver ignores the viscous settings; the 3D engine reads them for both.
pub(in crate::analyze::cfd) fn node_analysis(
    job: &Job,
    kind: NodeKind,
    session: &Session,
    altitude: f64,
    grid_mach: f64,
    shared_grid: bool,
    mach: f64,
    warm: bool,
) -> Result<solver::Analysis, Failed> {
    let mut analysis = solver::Analysis::new(&job.plan.body)
        .map_err(|e| Failed::Message(e.to_string()))?
        .resolution(match (kind, job.grid) {
            // Coarse is the default, for exploring; Medium (Refine) is about 3.5x slower per point and its Cd about 1 % different.
            (NodeKind::Lift, _) | (_, CfdGrid::Coarse) => solver::Resolution::Coarse,
            (_, CfdGrid::Medium) => solver::Resolution::Medium,
            (_, CfdGrid::Draft) => solver::Resolution::Draft,
        })
        .backend(session.backend())
        .keep_fields(true);
    analysis = analysis.viscous(solver::FlightConditions { atmosphere: solver::Atmosphere::Isa { altitude_m: altitude } }).roughness(job.plan.body_roughness);
    if kind != NodeKind::Lift {
        analysis = analysis.drag_tolerance(DRAG_TOLERANCE);
    }
    if let (NodeKind::PowerOn, Some(motor)) = (kind, job.plan.motor) {
        analysis = analysis.motor(motor);
    }
    if shared_grid {
        // a warm chain carries a field between Mach numbers, so its nodes share the grid the table's highest sizes; `mach` is the chain's first
        analysis = analysis.grid_mach(if warm { grid_mach } else { sizing_mach(kind, mach, grid_mach) });
    }
    if warm {
        analysis = analysis.warm_start(true);
    }
    // the power-on solves are of the body alone: the jet's effect is carried to the finned rocket as a ratio (see `solve_power_node`)
    let jet_pair = matches!(kind, NodeKind::PowerOn | NodeKind::PowerOff);
    if let (false, Some(fins)) = (jet_pair, &job.plan.fins) {
        analysis = analysis.fins(fins.clone()).fin_outline(job.plan.outline.clone());
    }
    Ok(analysis)
}

/// A Mach number of the drag table, solved: its point (none when the solver gave none) and where.
pub(super) struct DragNode {
    pub(super) point: Option<CfdPoint>,
    pub(super) cpu: bool,
    pub(super) fallback: Option<String>,
}

/// The Mach numbers of the stability part solved by one work item, at every angle: their points and where.
pub(super) struct LiftNode {
    pub(super) points: Vec<solver::PolarPoint>,
    pub(super) cpu: bool,
}

/// A Mach number of the power-on part, solved with the jet: its point (none when the solver gave none) and where.
pub(in crate::analyze::cfd) struct PowerNode {
    pub(in crate::analyze::cfd) mach: f64,
    pub(in crate::analyze::cfd) point: Option<CfdPowerPoint>,
    pub(in crate::analyze::cfd) cpu: bool,
}

/// What a machine solved of a work item (see [`work_list`]).
pub(super) enum Node {
    /// The drag nodes of the item, in the order of [`Item::nodes`].
    Drag(Vec<DragNode>),
    Lift(LiftNode),
    Power(PowerNode),
}

impl Node {
    pub(super) fn cpu(&self) -> bool {
        match self {
            Node::Drag(n) => n.iter().any(|d| d.cpu),
            Node::Lift(n) => n.cpu,
            Node::Power(n) => n.cpu,
        }
    }
}

/// One work item for a machine: drag nodes (indices into [`Job::nodes`]), stability nodes solved in one `run` (`lift`, into [`Job::stability`]) or one power-on node
/// (`power`, into [`Job::power_on`]; no tracker unit).
pub(in crate::analyze::cfd) struct Item {
    pub(in crate::analyze::cfd) lift: bool,
    pub(in crate::analyze::cfd) power: bool,
    pub(in crate::analyze::cfd) nodes: Vec<usize>,
}

/// The work items of `job`: every drag node, then stability node, then power-on node, one item each; with `warm` ([`warm_start`]) the nodes the engine solves from one another
/// ([`solver::warm_runs`]) form one item, since a machine takes them in turn.
pub(in crate::analyze::cfd) fn work_list(job: &Job, warm: bool) -> Vec<Item> {
    let items = |machs: &[f64], lift: bool| -> Vec<Item> {
        if !warm {
            return (0..machs.len()).map(|k| Item { lift, power: false, nodes: vec![k] }).collect();
        }
        solver::warm_runs(machs, lift, job.plan.fins.is_some()).into_iter().map(|nodes| Item { lift, power: false, nodes }).collect()
    };
    let mut all = items(&job.nodes, false);
    all.extend(items(&job.stability, true));
    all.extend((0..job.power_on.len()).map(|k| Item { lift: false, power: true, nodes: vec![k] }));
    all
}

/// Solves the power-on node at `mach`: the body alone on the axisymmetric wedge with the plan's motor jet on ([`NodeKind::PowerOn`]) and off ([`NodeKind::PowerOff`]), on the drag nodes'
/// grid and stop rule; the point is the ratio of the parts (wedges cost a tenth of the finned sector and agree within 5 % on base drag). No tracker unit; `None` when either run gave none.
pub(in crate::analyze::cfd) fn solve_power_node(
    job: &Job,
    grid_mach: f64,
    shared_grid: bool,
    mach: f64,
    session: &mut Session,
    cancel: &Arc<AtomicBool>,
) -> Result<PowerNode, Failed> {
    let altitude = job.altitude.clamp(0.0, SOLVER_CEILING);
    let mut cpu = false;
    let mut solve = |kind: NodeKind| -> Result<solver::PolarPoint, Failed> {
        let analysis = node_analysis(job, kind, session, altitude, grid_mach, shared_grid, mach, false)?;
        let progress = {
            let cancel = cancel.clone();
            move |_: &solver::Progress| if cancel.load(Ordering::Relaxed) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        };
        let polar = match session {
            Session::Remote(r) => {
                analysis.spec().map_err(|e| Failed::local(mach, e)).and_then(|spec| r.solve(&spec, &[solver::Condition::from(mach)], &progress))?
            }
            Session::Local { backend } => {
                let polar = analysis.on_progress(progress).run(&[mach]).map_err(|e| Failed::local(mach, e))?;
                if polar.backend == solver::BackendUsed::Cpu {
                    *backend = solver::Backend::Cpu;
                }
                polar
            }
        };
        cpu |= polar.backend == solver::BackendUsed::Cpu;
        Ok(polar.points[0].clone())
    };
    let (off, on) = (solve(NodeKind::PowerOff)?, solve(NodeKind::PowerOn)?);
    let ratio = |on: f64, off: f64| if off.abs() > 1e-9 { on / off } else { 1.0 };
    let point = quality(on.quality).zip(quality(off.quality)).filter(|_| on.drag.total.is_finite() && off.drag.total.is_finite()).map(|(a, b)| CfdPowerPoint {
        mach,
        friction: ratio(on.drag.friction.unwrap_or(0.0), off.drag.friction.unwrap_or(0.0)),
        pressure: ratio(on.drag.forebody_pressure, off.drag.forebody_pressure),
        base: ratio(on.drag.base, off.drag.base),
        quality: match (a, b) {
            (CfdQuality::Stalled, _) | (_, CfdQuality::Stalled) => CfdQuality::Stalled,
            (CfdQuality::Converged, CfdQuality::Converged) => CfdQuality::Converged,
            _ => CfdQuality::Stationary,
        },
    });
    Ok(PowerNode { mach, point, cpu })
}

/// Solves the stability nodes `nodes` of `job` (indices into [`Job::stability`]): every angle of [`LIFT_ALPHAS`] of each in one `run` (later angles warm-started from the first; with
/// `warm`, each Mach number from its neighbour's), coarse grid, with live snapshots of the running angle and the final field of each. The Euler solve ignores altitude, viscosity and roughness.
pub(super) fn solve_lift_nodes(
    job: &Job,
    grid_mach: f64,
    shared_grid: bool,
    warm: bool,
    nodes: &[usize],
    session: &mut Session,
    machine: usize,
    started: Instant,
    cancel: &Arc<AtomicBool>,
    send: &Outbox,
) -> Result<LiftNode, Failed> {
    let first = job.stability[nodes[0]];
    let mut analysis = node_analysis(job, NodeKind::Lift, session, job.altitude.clamp(0.0, SOLVER_CEILING), grid_mach, shared_grid, first, warm)?;
    let progress = sink(started, cancel.clone(), send.clone(), true, machine);
    let conditions: Vec<solver::Condition> =
        nodes.iter().flat_map(|&k| LIFT_ALPHAS.iter().map(move |&a| solver::Condition::new(job.stability[k], a))).collect();
    let mut polar = match session {
        Session::Remote(r) => analysis.spec().map_err(|e| Failed::local(first, e)).and_then(|spec| r.solve(&spec, &conditions, &progress))?,
        Session::Local { backend } => {
            // A picture of the flow every few hundred iterations; a remote worker brings back only the final fields.
            let live = send.clone();
            analysis = analysis.on_field3(solver::field::SNAPSHOT_INTERVAL, move |f| live(Event::Field(FieldRef::of(f))));
            let polar = analysis.on_progress(progress).run(&conditions).map_err(|e| Failed::local(first, e))?;
            if polar.backend == solver::BackendUsed::Cpu {
                // The GPU did not start: do not try it again for every point.
                *backend = solver::Backend::Cpu;
            }
            polar
        }
    };
    let cpu = polar.backend == solver::BackendUsed::Cpu;
    for p in &mut polar.points {
        let lift = lift_point(p);
        // the final field of each angle goes first, then the point (the viewer and the store see the field before the number)
        if let Some(field) = p.field3.take() {
            send(Event::PointField { field: FieldRef::of(field) });
        }
        send(Event::Point(PointDone {
            machine,
            at: started.elapsed().as_secs_f64(),
            mach: p.mach,
            alpha_deg: Some(p.alpha_deg),
            outcome: Outcome::from_quality(lift.map(|l| l.quality)),
            point: None,
            lift,
            iterations: p.detail.iterations,
            cpu,
            fallback: polar.fallback.clone(),
        }));
    }
    Ok(LiftNode { points: polar.points, cpu })
}

/// Solves the drag nodes `nodes` of `job` (indices into [`Job::nodes`], ascending): one `run` over their Mach numbers (with `warm`, each point from its neighbour's field),
/// with the live snapshots of the running point, and each point's field and result sent when the run ends.
pub(super) fn solve_drag_nodes(
    job: &Job,
    altitude: f64,
    grid_mach: f64,
    shared_grid: bool,
    warm: bool,
    nodes: &[usize],
    session: &mut Session,
    machine: usize,
    started: Instant,
    cancel: &Arc<AtomicBool>,
    send: &Outbox,
) -> Result<Vec<DragNode>, Failed> {
    let machs: Vec<f64> = nodes.iter().map(|&k| job.nodes[k]).collect();
    let mut analysis = node_analysis(job, NodeKind::Drag, session, altitude, grid_mach, shared_grid, machs[0], warm)?;
    let progress = sink(started, cancel.clone(), send.clone(), false, machine);
    let conditions: Vec<solver::Condition> = machs.iter().map(|&m| solver::Condition::from(m)).collect();
    let mut polar = match session {
        Session::Remote(r) => analysis.spec().map_err(|e| Failed::local(machs[0], e)).and_then(|spec| r.solve(&spec, &conditions, &progress))?,
        Session::Local { backend } => {
            // A picture of the flow every few hundred iterations (the first is the grid with the free stream on it, at once).
            // A remote worker brings back only the final field of the point: its snapshots stay on its side.
            if !solves_3d() {
                if let Ok(first) = analysis.initial_field(machs[0]) {
                    send(Event::Field(FieldRef::from_2d(&first)));
                }
            }
            let (live, live3) = (send.clone(), send.clone());
            analysis = analysis
                .on_field(solver::field::SNAPSHOT_INTERVAL, move |f| live(Event::Field(FieldRef::from_2d(&f))))
                .on_field3(solver::field::SNAPSHOT_INTERVAL, move |f| live3(Event::Field(FieldRef::of(f))));
            let polar = analysis.on_progress(progress).run(&conditions).map_err(|e| Failed::local(machs[0], e))?;
            if polar.backend == solver::BackendUsed::Cpu {
                // The GPU did not start: do not try it again for every point.
                *backend = solver::Backend::Cpu;
            }
            polar
        }
    };
    let cpu = polar.backend == solver::BackendUsed::Cpu;
    let mut out = Vec::with_capacity(machs.len());
    for (&mach, p) in machs.iter().zip(polar.points.iter_mut()) {
        // the final field: the axisymmetric solver's (2D), or the 3D engine's wedge (a Field3 the viewer shows side-on, like a 2D one)
        if let Some(field) = p.field.take() {
            send(Event::PointField { field: FieldRef::from_2d(&field) });
        } else if let Some(field) = p.field3.take() {
            send(Event::PointField { field: FieldRef::of(field) });
        }
        let stored = quality(p.quality).filter(|_| p.drag.total.is_finite()).map(|q| {
            let fins = p.drag.fins.map_or(0.0, |f| f.friction + f.pressure);
            let other = built_up(&job.plan, mach, altitude);
            let (friction, base) = (p.drag.friction.unwrap_or(0.0), p.drag.base);
            CfdPoint {
                mach,
                cd: p.drag.forebody_pressure + friction + base + fins + other,
                friction,
                pressure: p.drag.forebody_pressure,
                base,
                fins,
                other,
                interference: 0.0,
                quality: q,
                restart: restart_of(&p.detail),
            }
        });
        send(Event::Point(PointDone {
            machine,
            at: started.elapsed().as_secs_f64(),
            mach,
            alpha_deg: None,
            outcome: Outcome::from_quality(stored.map(|s| s.quality)),
            point: stored,
            lift: None,
            iterations: p.detail.iterations,
            cpu,
            fallback: polar.fallback.clone(),
        }));
        out.push(DragNode { point: stored, cpu, fallback: polar.fallback.clone() });
    }
    Ok(out)
}

/// Tells the engine which run `next` is, for the drag and stability items (the power-on pair is solved on wedges, there is nothing to build ahead): see [`solver::Analysis::hint_next`].
pub(super) fn hint_next(job: &Job, altitude: f64, grid_mach: f64, shared_grid: bool, warm: bool, next: &Item, session: &Session) {
    if next.power || warm || !solves_3d() {
        return;
    }
    let (kind, machs, conditions): (NodeKind, Vec<f64>, Vec<solver::Condition>) = if next.lift {
        let machs: Vec<f64> = next.nodes.iter().map(|&k| job.stability[k]).collect();
        let conditions = next.nodes.iter().flat_map(|&k| LIFT_ALPHAS.iter().map(move |&a| solver::Condition::new(job.stability[k], a))).collect();
        (NodeKind::Lift, machs, conditions)
    } else {
        let machs: Vec<f64> = next.nodes.iter().map(|&k| job.nodes[k]).collect();
        let conditions = machs.iter().map(|&m| solver::Condition::from(m)).collect();
        (NodeKind::Drag, machs, conditions)
    };
    let altitude = if kind == NodeKind::Lift { job.altitude.clamp(0.0, SOLVER_CEILING) } else { altitude };
    if let Ok(analysis) = node_analysis(job, kind, session, altitude, grid_mach, shared_grid, machs[0], warm) {
        analysis.hint_next(&conditions);
    }
}

#[cfg(test)]
mod sizing_tests {
    use super::*;

    /// An angle node is sized for its own Mach number, a drag node for its own with a floor, and none above the table's highest.
    #[test]
    fn the_nodes_are_sized_for_their_own_mach_number_the_drag_nodes_with_a_floor() {
        assert_eq!(sizing_mach(NodeKind::Lift, 0.5, 3.0), 0.5);
        assert_eq!(sizing_mach(NodeKind::Lift, 3.0, 2.0), 2.0);
        assert_eq!(sizing_mach(NodeKind::Drag, 0.1, 3.0), DRAG_SIZING_MACH_FLOOR);
        assert_eq!(sizing_mach(NodeKind::Drag, 2.3, 3.0), 2.3);
        assert_eq!(sizing_mach(NodeKind::Drag, 0.1, 0.5), 0.5);
        assert_eq!(sizing_mach(NodeKind::Drag, 3.0, 3.0), 3.0);
    }
}
