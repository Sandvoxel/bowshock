//! The CFD solve: its job and events, the machines it runs on and the table it ends in.

use super::fields::FieldRef;
use super::fresh::Status;
use super::remote::{self, Failed};
use super::share::{self, Lost, Stop};
use crate::analyze::solve::{Iteration, MachineInfo, MachineState, PointDone, Tracker};
use bowshock_app_core::cfd_plan::{Plan, LIFT_ALPHAS, SHARED_GRID, WARM_START};
use bowshock_app_core::cfd_wording;
use bowshock_app_core::settings::{Compute, Where};
use bowshock_cfd as solver;
use bowshock_model::{CfdGrid, CfdLiftPoint, CfdQuality, CfdRestart, CfdTable};
use bowshock_sim::{vs_mach, Atmosphere};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

mod driver;
mod nodes;
mod table;

pub use driver::solve;
#[cfg(test)]
pub(super) use driver::solve_sized;
#[cfg(test)]
pub(super) use nodes::{node_analysis, NodeKind};
pub(super) use nodes::{solve_power_node, work_list};
pub(super) use table::job_notes;
pub use table::{partial_of, partial_table};
pub(in crate::analyze) use table::{table_from, Tally};

/// What a solve was asked for.
#[derive(Debug, Clone)]
pub struct Job {
    /// The mapped geometry.
    pub plan: Plan,
    /// Altitude that sets the Reynolds number (m).
    pub altitude: f64,
    /// The Mach numbers to solve, ascending.
    pub nodes: Vec<f64>,
    /// The stack the table is for (first flying stage).
    pub stage: u32,
    /// The grid to solve on.
    pub grid: CfdGrid,
    /// Where to solve: this computer and the machines that are on, one or all of them.
    pub compute: Compute,
    /// Solve on this computer's CPU even if it has a usable GPU (Preferences > Compute); ignored for a remote machine.
    pub cpu_only: bool,
    /// The Mach numbers of the stability part, solved at [`LIFT_ALPHAS`] ([`lift_nodes`]), ascending; empty: the drag table alone.
    pub stability: Vec<f64>,
    /// The Mach numbers of the power-on part ([`power_on_nodes`]), solved with the jet of [`Plan::motor`] after the stability part, ascending; empty: no power-on solve.
    pub power_on: Vec<f64>,
}

impl Job {
    /// The units the screen tracks for it (see [`Tracker::solve_units`]).
    pub fn units(&self) -> Vec<crate::analyze::solve::Unit> {
        Tracker::solve_units(&self.nodes, &self.stability, &LIFT_ALPHAS)
    }
}

/// A message from a running solve (the drag table, and its 3D stability part when it has one).
#[derive(Debug, Clone)]
pub enum Event {
    /// The machines the solve runs on, sent first.
    Machines(Vec<MachineInfo>),
    /// A machine's state changed (a set-up step, ready on a device, skipped, dropped), `at` seconds into the solve.
    Machine {
        /// Its index in [`Event::Machines`].
        index: usize,
        /// Seconds since the solve began.
        at: f64,
        /// What it is now.
        state: MachineState,
    },
    /// A running Mach number (and angle) reports, about ten times a second per machine.
    Iteration(Iteration),
    /// A picture of the flow of the point in flight, every few hundred iterations (the first of a point is the grid with the free
    /// stream on it). A remote machine sends none.
    Field(FieldRef),
    /// The final flow field of a point (the Mach number is the field's), sent before its [`Event::Point`].
    PointField {
        /// The field, on the grid the point's drag was computed on.
        field: FieldRef,
    },
    /// A Mach number (and angle) ended.
    Point(PointDone),
    /// A beat every quarter second from the worker's side, so the clock on screen keeps moving between reports (the grid and
    /// the GPU kernels of a point take seconds to build).
    Tick,
    /// The solve is over: the table (with its 3D stability part), or why there is none ([`CANCELLED`] for a cancel).
    Finished(Result<CfdTable, String>),
}

/// The stored point of a 3D result: `None` for a point of quality Failed, without forces or with a non-finite normal force or centre
/// of pressure. The Euler solve has no drag, so `cd` is empty.
fn lift_point(p: &solver::PolarPoint) -> Option<CfdLiftPoint> {
    let f = p.forces?;
    quality(p.quality).filter(|_| f.cn.is_finite() && f.x_cp.is_finite()).map(|q| CfdLiftPoint {
        mach: p.mach,
        alpha_deg: p.alpha_deg,
        cn: f.cn,
        x_cp: f.x_cp,
        cd: None,
        cm: f.cm.is_finite().then_some(f.cm),
        quality: q,
    })
}

/// Keeps the usable points of a 3D solve: points of quality Failed or with a non-finite value are dropped with a note on
/// `notes`. An error when fewer than two Mach numbers keep a point although two or more were asked for.
pub fn reduce_lift(raw: &[solver::PolarPoint], requested: usize, notes: &mut Vec<String>) -> Result<Vec<CfdLiftPoint>, String> {
    let mut points = Vec::with_capacity(raw.len());
    for p in raw {
        match lift_point(p) {
            Some(l) => points.push(l),
            None => notes.push(cfd_wording::angle_left_out(p.mach, p.alpha_deg)),
        }
    }
    let mut machs: Vec<f64> = points.iter().map(|p| p.mach).collect();
    machs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    if machs.len() < 2 && requested >= 2 {
        return Err(cfd_wording::angles_few().to_string());
    }
    if points.is_empty() {
        return Err(cfd_wording::angles_none().to_string());
    }
    Ok(points)
}

/// What a machine is during a solve.
pub(super) enum Session {
    /// This computer, solving on `backend` (it turns to the CPU for good once the GPU does not start).
    Local { backend: solver::Backend },
    /// A remote GPU.
    Remote(Box<remote::Session>),
}

impl Session {
    /// The backend an analysis for this machine asks for: a remote never falls back to the CPU, its failure is the solve's.
    fn backend(&self) -> solver::Backend {
        match self {
            Session::Local { backend } => *backend,
            Session::Remote(_) => solver::Backend::Gpu,
        }
    }
}

/// The machines of a solve, solved on.
struct Fleet<R> {
    done: share::Finished<R>,
    /// Where each machine is.
    places: Vec<Where>,
    /// The device each machine reported (empty for one that never connected).
    devices: Vec<String>,
}

/// Runs `nodes` nodes of a solve on the machines `compute` names, `work(session, machine, node)` solving one. Sends the machines
/// first and each one's state as it changes; the error is the text of the solve's.
fn run_fleet<R: Send + 'static>(
    compute: &Compute,
    cpu_only: bool,
    nodes: usize,
    started: Instant,
    cancel: &Arc<AtomicBool>,
    send: &Outbox,
    work: impl Fn(&mut Session, usize, usize) -> Result<R, Failed> + Send + Sync + 'static,
) -> Result<Fleet<R>, String> {
    let places = compute.places()?;
    send(Event::Machines(places.iter().map(|w| MachineInfo { name: w.name().to_string(), remote: matches!(w, Where::Remote { .. }) }).collect()));
    let devices = Arc::new(Mutex::new(vec![String::new(); places.len()]));
    let connect = {
        let (places, devices, send) = (places.clone(), devices.clone(), send.clone());
        move |m: usize| -> Result<Session, String> {
            let device = match &places[m] {
                Where::This => {
                    let device = if cpu_only { "CPU".to_string() } else { device_label() };
                    send(Event::Machine { index: m, at: started.elapsed().as_secs_f64(), state: MachineState::Ready(device.clone()) });
                    devices.lock().unwrap_or_else(PoisonError::into_inner)[m].clone_from(&device);
                    return Ok(Session::Local { backend: if cpu_only { solver::Backend::Cpu } else { solver::Backend::Auto } });
                }
                Where::Remote { name, host, .. } => remote::connect(host, name, m, started, &send).inspect(|s| {
                    devices.lock().unwrap_or_else(PoisonError::into_inner)[m].clone_from(&s.label);
                }),
            };
            device.map(|s| Session::Remote(Box::new(s)))
        }
    };
    let left = {
        let send = send.clone();
        move |l: &Lost| {
            let state = if l.dropped { MachineState::Dropped(l.why.clone()) } else { MachineState::Skipped(l.why.clone()) };
            send(Event::Machine { index: l.machine, at: started.elapsed().as_secs_f64(), state });
        }
    };
    let finished =
        share::schedule(places.len(), nodes, cancel, Arc::new(connect), Arc::new(move |m, session: &mut Session, node| work(session, m, node)), Arc::new(left));
    match finished {
        Ok(done) => {
            let devices = devices.lock().unwrap_or_else(PoisonError::into_inner).clone();
            Ok(Fleet { done, places, devices })
        }
        Err(Stop::Cancelled) => Err(CANCELLED.to_string()),
        Err(Stop::NoMachineLeft(lost)) => Err(match (places.len(), lost.first()) {
            (1, Some(only)) => only.why.clone(),
            _ => format!(
                "No machine could finish the solve. {}",
                lost.iter().map(|l| format!("{}: {}", places[l.machine].name(), l.why)).collect::<Vec<_>>().join("; ")
            ),
        }),
    }
}

/// One line per machine that left a solve, for the notes of its table.
fn lost_notes<R>(fleet: &Fleet<R>) -> Vec<String> {
    fleet
        .done
        .lost
        .iter()
        .map(|l| {
            let name = fleet.places[l.machine].name();
            if l.dropped {
                format!("{name} was lost during the solve and its Mach number was solved elsewhere: {}", l.why)
            } else {
                format!("{name} could not be used and was left out: {}", l.why)
            }
        })
        .collect()
}

/// What a machine did of a solve, for the backend text of its table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// Its device (`NVIDIA GeForce RTX 3090`, `<gpu> on <host>`, `CPU`).
    pub device: String,
    /// Another computer over SSH.
    pub remote: bool,
    /// Units it solved.
    pub units: usize,
    /// Of those, on its CPU.
    pub cpu_units: usize,
}

/// What a table says of where it was solved: on this computer alone `GPU (Luma)`, `CPU` or both; with remote machines
/// `GPU (Luma) · RTX 3090 on this computer, RTX 3080 Laptop GPU on omarchy`.
pub fn backend_text(parts: &[Part]) -> String {
    if parts.iter().all(|p| !p.remote) {
        let cpu: usize = parts.iter().map(|p| p.cpu_units).sum();
        let gpu: usize = parts.iter().map(|p| p.units - p.cpu_units).sum();
        return match (gpu, cpu) {
            (_, 0) => "GPU (Luma)",
            (0, _) => "CPU",
            _ => "GPU (Luma) and CPU",
        }
        .to_string();
    }
    let names: Vec<String> = parts.iter().map(|p| if p.remote { p.device.clone() } else { format!("{} on this computer", p.device) }).collect();
    format!("GPU (Luma) · {}", names.join(", "))
}

/// The parts of `fleet`: what each machine that solved a node did, `cpu(result)` telling whether a node ran on a CPU.
fn parts<R>(fleet: &Fleet<R>, cpu: impl Fn(&R) -> bool) -> Vec<Part> {
    (0..fleet.places.len())
        .filter_map(|m| {
            let mine: Vec<&R> = fleet.done.results.iter().filter(|(who, _)| *who == m).map(|(_, r)| r).collect();
            (!mine.is_empty()).then(|| Part {
                device: fleet.devices[m].clone(),
                remote: matches!(fleet.places[m], Where::Remote { .. }),
                units: mine.len(),
                cpu_units: mine.iter().filter(|r| cpu(r)).count(),
            })
        })
        .collect()
}

/// The text of a cancelled solve's error.
pub const CANCELLED: &str = "cancelled";

pub(super) fn quality(q: solver::Quality) -> Option<CfdQuality> {
    match q {
        solver::Quality::Converged => Some(CfdQuality::Converged),
        solver::Quality::Stationary => Some(CfdQuality::Stationary),
        solver::Quality::Stalled => Some(CfdQuality::Stalled),
        solver::Quality::Failed => None,
    }
}

/// Drag the solver does not model, from the build-up method: the other fin sets, lugs and rail buttons at `mach`.
pub(super) fn built_up(plan: &Plan, mach: f64, altitude: f64) -> f64 {
    if plan.rest.fin_sets.is_empty() && plan.rest.protuberances.is_empty() {
        return 0.0;
    }
    let d = vs_mach(&plan.rest, 0.0, (mach, mach), 1, 0.0, &Atmosphere::standard(), altitude)[0].drag;
    d.fins + d.protuberances
}

/// Seconds between two [`Event::Iteration`]s (about 10 Hz): the solver reports every 50 iterations, which on a fast GPU is
/// several times a second more than a screen needs.
pub const REPORT_INTERVAL: f64 = 0.1;

/// Whether an iteration report goes on: the first of a run (its iteration did not increase) and one `REPORT_INTERVAL` after the
/// last that went.
pub fn report_due(last_at: f64, last_iteration: usize, now: f64, iteration: usize) -> bool {
    iteration <= last_iteration || now - last_at >= REPORT_INTERVAL - 1e-9
}

/// What a solve sends to the screen.
pub(super) type Outbox = Arc<dyn Fn(Event) + Send + Sync>;

/// The solver's progress callback: ends the run in flight when `cancel` is set (seen within 50 iterations) and forwards the reports as
/// [`Event::Iteration`]s of `machine` at most every [`REPORT_INTERVAL`]; `lift` marks a 3D run, so its angle is reported.
pub(super) fn sink(
    started: Instant,
    cancel: Arc<AtomicBool>,
    send: Outbox,
    lift: bool,
    machine: usize,
) -> impl Fn(&solver::Progress) -> ControlFlow<()> + Send + Sync + 'static {
    let last = Mutex::new((f64::NEG_INFINITY, 0usize));
    move |p| {
        if cancel.load(Ordering::Relaxed) {
            return ControlFlow::Break(());
        }
        let at = started.elapsed().as_secs_f64();
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        if report_due(last.0, last.1, at, p.iteration) {
            *last = (at, p.iteration);
            send(Event::Iteration(Iteration {
                machine,
                at,
                mach: p.mach,
                alpha_deg: lift.then(|| p.alpha.to_degrees()),
                iteration: p.iteration,
                max_iterations: p.max_iterations,
                residual_orders: p.residual_drop_orders,
                monitor: p.monitor,
                spread: p.spread,
                tolerance: p.tolerance,
            }));
        }
        ControlFlow::Continue(())
    }
}

/// Where the solve runs, for the screen: the GPU's name, or `CPU` when there is no GPU the solver can use.
pub(super) fn device_label() -> String {
    solver::gpu_name().unwrap_or_else(|| "CPU".to_string())
}

/// How a point that was taken back by the solver's CFL controller was obtained, for the stored point: `None` when the run went through.
pub(super) fn restart_of(d: &solver::PointDetail) -> Option<CfdRestart> {
    let (first, last) = (d.rollbacks.first()?, d.rollbacks.last()?);
    Some(CfdRestart { rollbacks: d.rollbacks.len() as u32, cfl_from: first.cfl_before, cfl_to: last.cfl_after })
}

/// Whether the points of a table share one grid sized for its highest Mach number ([`solver::Analysis::grid_mach`]): the 3D engine's wall-resolved grids follow
/// the free stream's Reynolds number (one grid shape, one set of compiled kernels); the 2D engine's stay per point ([`SHARED_GRID`]).
pub(super) fn shared_grid() -> bool {
    SHARED_GRID || solver::Engine::from_env() == solver::Engine::Solver3
}

/// Whether the 3D engine (`BOWSHOCK_ENGINE=3d`) solves this process's nodes: it has no 2D grid to show a picture of before the first snapshot.
pub fn solves_3d() -> bool {
    solver::Engine::from_env() == solver::Engine::Solver3
}

/// `BOWSHOCK_DRAFT_FIRST=off` turns the draft-first flow off (a solve for the coarse grid then goes straight to it).
const DRAFT_FIRST_ENV: &str = "BOWSHOCK_DRAFT_FIRST";

/// Whether a solve for `grid` goes through the draft grid first: the 3D engine, a coarse solve, and no fresh drag table to keep (`verdict` is
/// [`Status::Missing`] or [`Status::Stale`]). The draft table is stored when done, then the coarse solve of the same job replaces it.
pub fn draft_first(grid: CfdGrid, verdict: &Status) -> bool {
    draft_first_rule(solves_3d(), std::env::var(DRAFT_FIRST_ENV).is_ok_and(|v| v.eq_ignore_ascii_case("off")), grid, verdict)
}

/// [`draft_first`] with its two switches given: the 3D engine, and the opt-out.
fn draft_first_rule(three_d: bool, opted_out: bool, grid: CfdGrid, verdict: &Status) -> bool {
    three_d && !opted_out && grid == CfdGrid::Coarse && matches!(verdict, Status::Missing | Status::Stale)
}

/// Whether the points of a table start from a converged neighbouring Mach number ([`solver::Analysis::warm_start`]): the 3D engine only, opt-in
/// (`BOWSHOCK_WARM_START` or [`WARM_START`]). A table then splits into the chained runs of [`work_list`]; otherwise every Mach number is its own item.
pub(super) fn warm_start() -> bool {
    solves_3d() && (WARM_START || std::env::var_os("BOWSHOCK_WARM_START").is_some())
}

#[cfg(test)]
mod draft_first_tests {
    use super::*;

    /// Only a coarse solve on the 3D engine with nothing fresh on screen goes through the draft grid; Quick, Refine, a fresh table, the legacy engine and the opt-out do not.
    #[test]
    fn only_a_coarse_solve_with_no_fresh_table_goes_through_the_draft_grid() {
        let rule = |three_d, off, grid, verdict: Status| draft_first_rule(three_d, off, grid, &verdict);
        assert!(rule(true, false, CfdGrid::Coarse, Status::Missing));
        assert!(rule(true, false, CfdGrid::Coarse, Status::Stale));
        assert!(!rule(true, false, CfdGrid::Coarse, Status::Fresh));
        assert!(!rule(true, false, CfdGrid::Draft, Status::Missing));
        assert!(!rule(true, false, CfdGrid::Medium, Status::Missing));
        assert!(!rule(false, false, CfdGrid::Coarse, Status::Missing));
        assert!(!rule(true, true, CfdGrid::Coarse, Status::Missing));
        assert!(!rule(true, false, CfdGrid::Coarse, Status::Unsupported("x".into())));
    }
}
