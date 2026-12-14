//! Design optimiser, flying `Fidelity::Summary` flights off the UI thread. Every design is flown in parallel batches (see [`evaluate`]); a
//! robust problem flies each design over dispersed draws and scores it by what [`ROBUST_QUANTILE`] of them reach.
//!
//! [`Mode::Best`] finds the one design that best meets the goal: the baseline, then (with a motor or nose-shape search) every candidate
//! discrete choice at the baseline dimensions to screen out the few worth searching, a Latin Hypercube sweep per kept choice, and CMA-ES
//! from the best diverse sweep designs of each, all instances advancing together so each round is one batch. A discrete-only search just
//! flies the choices. [`Mode::TradeOff`] evolves a population with NSGA-II over the goal and one more metric, each discrete choice an extra
//! gene, and reports the best single design as the default.

mod best;
mod evaluate;
mod fly;
#[cfg(test)]
mod tests;
mod tradeoff;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use bowshock_model::{ConfigId, FieldRef, MotorRef, NoseShape, PartId, PartKind, Rocket};
use bowshock_motors::MotorDb;

use bowshock_app_core::flight::{MotorChoice as FlightMotorChoice, Spec};

use crate::analyze::search::rng::Rng;

pub use evaluate::score;
use evaluate::{Candidate, Search};
pub(crate) use fly::apply_nose_shape;

/// The most variables a problem takes.
pub const MAX_VARIABLES: usize = 12;
/// The bounds of the evaluation budget.
pub const EVALUATIONS: std::ops::RangeInclusive<usize> = 20..=5000;
/// Designs fly in parallel, so a few hundred take about a second even on a laptop; CMA-ES needs that many to settle.
pub const DEFAULT_EVALUATIONS: usize = 600;

/// Which stage of the search produced an evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Starting (current) rocket design.
    Baseline,
    /// Candidate discrete choices (motors / nose shapes) at the starting dimensions, to pick the ones worth searching.
    Screen,
    /// Latin Hypercube global sweep.
    Sweep,
    /// CMA-ES local polish from the best sweep designs.
    Polish,
    /// A generation of the trade-off search (NSGA-II).
    Evolve,
}

impl Stage {
    /// Short tag shown in tables and status bars.
    pub fn tag(self) -> &'static str {
        match self {
            Stage::Baseline => "Base",
            Stage::Screen => "Screen",
            Stage::Sweep => "LHS",
            Stage::Polish => "CMA",
            Stage::Evolve => "GA",
        }
    }
}

/// X-axis trade-off metric paired against apogee on the Pareto frontier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParetoAxis {
    /// Landing drift distance (m), minimized.
    Drift,
    /// Liftoff mass (kg), minimized.
    Mass,
}

impl ParetoAxis {
    /// The metric value on this axis (SI).
    pub fn value(self, m: &Metrics) -> f64 {
        match self {
            ParetoAxis::Drift => m.landing_distance,
            ParetoAxis::Mass => m.mass,
        }
    }
}
/// One dimension the search moves, with its range (SI).
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub field: FieldRef,
    pub min: f64,
    pub max: f64,
    /// Discrete stock values inside `[min, max]`; empty means continuous.
    pub choices: Vec<f64>,
}

impl Variable {
    /// Maps a unit-box coordinate `u ∈ [0, 1]` to a physical value, snapping to the nearest stock choice when set.
    pub fn resolve(&self, u: f64) -> f64 {
        let raw = self.min + u.clamp(0.0, 1.0) * (self.max - self.min);
        if self.choices.is_empty() {
            return raw;
        }
        self.choices.iter().copied().min_by(|a, b| (a - raw).abs().total_cmp(&(b - raw).abs())).unwrap_or(raw)
    }
}

/// What the search minimises or aims for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Goal {
    MaxApogee,
    MinApogee,
    TargetApogee(f64),
    MaxVelocity,
    MinVelocity,
    TargetMargin(f64),
    MinLandingDistance,
    MinMass,
}

impl Goal {
    /// The metric the goal looks at, in the units [`Metrics`] has it.
    pub fn metric(self, m: &Metrics) -> f64 {
        match self {
            Goal::MaxApogee | Goal::MinApogee | Goal::TargetApogee(_) => m.apogee,
            Goal::MaxVelocity | Goal::MinVelocity => m.max_velocity,
            Goal::TargetMargin(_) => m.margin,
            Goal::MinLandingDistance => m.landing_distance,
            Goal::MinMass => m.mass,
        }
    }

    /// `m` with the goal's metric set to `value`.
    pub fn with_metric(self, mut m: Metrics, value: f64) -> Metrics {
        match self {
            Goal::MaxApogee | Goal::MinApogee | Goal::TargetApogee(_) => m.apogee = value,
            Goal::MaxVelocity | Goal::MinVelocity => m.max_velocity = value,
            Goal::TargetMargin(_) => m.margin = value,
            Goal::MinLandingDistance => m.landing_distance = value,
            Goal::MinMass => m.mass = value,
        }
        m
    }

    /// The value to minimise for a metric value.
    pub fn objective(self, metric: f64) -> f64 {
        match self {
            Goal::MaxApogee | Goal::MaxVelocity => -metric,
            Goal::MinApogee | Goal::MinVelocity | Goal::MinLandingDistance | Goal::MinMass => metric,
            Goal::TargetApogee(t) | Goal::TargetMargin(t) => (metric - t).abs(),
        }
    }
}

/// Limits a design has to keep; `None` is off.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Constraints {
    pub min_margin: Option<f64>,
    pub max_margin: Option<f64>,
    pub min_rail_exit: Option<f64>,
    pub max_mach: Option<f64>,
    pub min_flutter_margin: Option<f64>,
    pub max_apogee: Option<f64>,
}

/// Candidate motors to search in one mount of a configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct MotorSearch {
    pub config: ConfigId,
    pub mount: PartId,
    pub choices: Vec<MotorRef>,
}

/// Candidate nose cone shapes to search on one nose cone part.
#[derive(Debug, Clone, PartialEq)]
pub struct NoseShapeSearch {
    pub part: PartId,
    pub choices: Vec<NoseShape>,
}

/// How the search treats the goal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The one design that best meets the goal.
    Best,
    /// The best trade-offs between the goal and the axis's metric (NSGA-II).
    TradeOff(ParetoAxis),
}

/// Scores each design over dispersed flights instead of the nominal one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Robust {
    /// Dispersed flights per design (the same draws for every design).
    pub draws: usize,
    pub sigma: bowshock_sim::Dispersion,
}

/// The share of a robust design's flights its score holds for: the goal and each limit are read at this quantile, on their bad side.
pub const ROBUST_QUANTILE: f64 = 0.9;
/// The draw counts a robust search offers.
pub const ROBUST_DRAWS: [usize; 3] = [8, 16, 32];

/// A search to run.
#[derive(Debug, Clone)]
pub struct Problem {
    pub rocket: Rocket,
    pub motors: Arc<MotorDb>,
    pub spec: Spec,
    /// Dimensions to move (0 to [`MAX_VARIABLES`]; empty allowed when `motor_search` or `nose_shape` is set).
    pub variables: Vec<Variable>,
    /// Optional motor sweep over candidate motors in one mount.
    pub motor_search: Option<MotorSearch>,
    /// Optional nose cone shape search over discrete profile families.
    pub nose_shape: Option<NoseShapeSearch>,
    pub goal: Goal,
    pub constraints: Constraints,
    pub max_evaluations: usize,
    pub mode: Mode,
    /// `None`: each design is flown once, in the flight's own conditions.
    pub robust: Option<Robust>,
}

/// The numbers of one flown design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub margin: f64,
    pub mass: f64,
    pub apogee: f64,
    pub max_velocity: f64,
    pub max_mach: f64,
    pub rail_exit: f64,
    pub landing_distance: f64,
    pub flutter_margin: Option<f64>,
}

/// What the worker reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Evaluated {
        index: usize,
        stage: Stage,
        values: Vec<f64>,
        motor: Option<MotorRef>,
        nose_shape: Option<(PartId, NoseShape)>,
        goal: f64,
        score: f64,
        feasible: bool,
        metrics: Option<Metrics>,
    },
    Done {
        best: Vec<f64>,
        best_motor: Option<MotorRef>,
        best_nose_shape: Option<(PartId, NoseShape)>,
        reason: &'static str,
    },
    Failed(String),
    Tick,
}

/// Why `problem` cannot be searched, if it cannot.
pub fn check(problem: &Problem) -> Result<(), String> {
    if problem.variables.is_empty() && problem.motor_search.is_none() && problem.nose_shape.is_none() {
        return Err(format!("Choose 1 to {MAX_VARIABLES} variables, motor search, or nose cone shape"));
    }
    if problem.variables.len() > MAX_VARIABLES {
        return Err(format!("Choose 1 to {MAX_VARIABLES} variables"));
    }
    if problem.robust.is_some_and(|r| r.draws == 0) {
        return Err("A robust search needs at least one dispersed flight per design".to_string());
    }
    for v in &problem.variables {
        if !(v.min.is_finite() && v.max.is_finite() && v.min < v.max) {
            return Err("Each variable needs a minimum below its maximum".to_string());
        }
        if v.choices.iter().any(|c| !c.is_finite()) {
            return Err("A variable has an invalid stock size".to_string());
        }
        if problem.rocket.dim(v.field.part, v.field.dim).is_none() {
            return Err("A variable's part or dimension no longer exists".to_string());
        }
    }
    if let Some(ms) = &problem.motor_search {
        if ms.choices.is_empty() {
            return Err("No fitting motors available to search".to_string());
        }
        if problem.rocket.configuration(ms.config).is_none() {
            return Err("Motor search configuration no longer exists".to_string());
        }
        if !problem.rocket.motor_mounts().iter().any(|m| m.id == ms.mount) {
            return Err("Motor search mount no longer exists".to_string());
        }
    }
    if let Some(ns) = &problem.nose_shape {
        if ns.choices.is_empty() {
            return Err("Choose at least one nose cone shape to search".to_string());
        }
        if ns.choices.iter().any(|s| s.parameter().is_some_and(|p| !p.is_finite())) {
            return Err("A nose cone shape has an invalid parameter".to_string());
        }
        if !matches!(problem.rocket.part(ns.part).map(|p| &p.kind), Some(PartKind::NoseCone { .. })) {
            return Err("Nose cone part no longer exists".to_string());
        }
    }
    Ok(())
}

/// Generates `count` stratified Latin Hypercube samples in `[0, 1]^dims`.
pub fn latin_hypercube(dims: usize, count: usize) -> Vec<Vec<f64>> {
    if dims == 0 || count == 0 {
        return Vec::new();
    }
    let mut rng = Rng::new(0xB05C_0C41_5EED_0001);
    let mut samples = vec![vec![0.0; dims]; count];
    let mut perm: Vec<usize> = (0..count).collect();
    for d in 0..dims {
        for i in (1..count).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            perm.swap(i, j);
        }
        for (i, &stratum) in perm.iter().enumerate() {
            samples[i][d] = (stratum as f64 + rng.next_f64()) / count as f64;
        }
    }
    samples
}

/// Indices into `points` (`(x, y)`) that form the Pareto-optimal (non-dominated) frontier, sorted by ascending `x`.
pub fn pareto_frontier(points: &[(f64, f64)], minimize_x: bool, maximize_y: bool) -> Vec<usize> {
    let mut indexed: Vec<(usize, f64, f64)> =
        points.iter().enumerate().filter(|(_, (x, y))| x.is_finite() && y.is_finite()).map(|(i, &(x, y))| (i, x, y)).collect();
    indexed.sort_by(|a, b| {
        let cx = if minimize_x { a.1.total_cmp(&b.1) } else { b.1.total_cmp(&a.1) };
        cx.then_with(|| if maximize_y { b.2.total_cmp(&a.2) } else { a.2.total_cmp(&b.2) })
    });
    let mut frontier = Vec::new();
    let mut best_y = if maximize_y { f64::NEG_INFINITY } else { f64::INFINITY };
    for (idx, x, y) in indexed {
        let better = if maximize_y { y > best_y } else { y < best_y };
        if better {
            best_y = y;
            frontier.push((idx, x));
        }
    }
    frontier.sort_by(|a, b| a.1.total_cmp(&b.1));
    frontier.into_iter().map(|(i, _)| i).collect()
}

fn same_motor_ref(a: &MotorRef, b: &MotorRef) -> bool {
    if !a.id.is_empty() && !b.id.is_empty() {
        a.id == b.id
    } else {
        bowshock_motors::same_motor_name(&a.designation, &a.manufacturer, &b.designation, &b.manufacturer)
    }
}

/// Runs the search `problem.mode` asks for, reporting every flown design through `emit`.
pub fn run(problem: &Problem, cancel: &AtomicBool, emit: &(dyn Fn(Event) + Sync)) -> Event {
    if let Err(e) = check(problem) {
        return Event::Failed(e);
    }
    let limit = problem.max_evaluations.clamp(*EVALUATIONS.start(), *EVALUATIONS.end());
    let search = Search::new(problem, cancel, emit, limit);
    let x0: Vec<f64> = problem
        .variables
        .iter()
        .map(|v| ((problem.rocket.dim(v.field.part, v.field.dim).unwrap_or(v.min) - v.min) / (v.max - v.min)).clamp(0.0, 1.0))
        .collect();
    let base_motor: Option<MotorRef> = problem.motor_search.as_ref().and_then(|ms| match &problem.spec.motor {
        FlightMotorChoice::Motor(m) => Some(m.clone()),
        _ => problem.rocket.configuration(ms.config).and_then(|c| c.slot(ms.mount)).and_then(|s| s.motor.clone()),
    });
    let base_nose: Option<(PartId, NoseShape)> = problem.nose_shape.as_ref().and_then(|ns| match problem.rocket.part(ns.part).map(|p| &p.kind) {
        Some(PartKind::NoseCone { shape, .. }) => Some((ns.part, *shape)),
        _ => None,
    });
    match problem.mode {
        Mode::Best => best::best(&search, &x0, base_motor, base_nose),
        Mode::TradeOff(axis) => tradeoff::tradeoff(&search, axis, &x0, base_motor, base_nose),
    }
}

/// The search ended with `reason`: the best design flown so far.
fn finish(search: &Search<'_>, reason: &'static str) -> Event {
    let best = search.best.borrow();
    let values = best.as_ref().map(|c| c.values.clone()).unwrap_or_default();
    let best_motor = best.as_ref().and_then(|c| c.motor.clone());
    let best_nose_shape = best.as_ref().and_then(|c| c.nose_shape);
    Event::Done { best: values, best_motor, best_nose_shape, reason }
}

/// The search flew nothing usable: why the last design failed.
fn fail(search: &Search<'_>) -> Event {
    Event::Failed(search.last_error.borrow().clone().unwrap_or_else(|| "no design could be flown".to_string()))
}
