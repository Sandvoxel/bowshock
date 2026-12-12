//! Two-stage design optimiser: Stage 1 Latin Hypercube global sweep + Stage 2 Nelder–Mead local polish (α=1, γ=2, ρ=σ=½)
//! in the variables' unit box, flying `Fidelity::Summary` flights off the UI thread.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use bowshock_model::{FieldRef, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{self, Phase};
use bowshock_sim::{flutter_velocity, simulate_summary, Atmosphere};

use bowshock_app_core::flight::{prepare_rocket, Spec};
use bowshock_app_core::flutter::stocks;

/// The most variables a problem takes.
pub const MAX_VARIABLES: usize = 12;
/// The bounds of the evaluation budget.
pub const EVALUATIONS: std::ops::RangeInclusive<usize> = 20..=2000;
pub const DEFAULT_EVALUATIONS: usize = 150;
/// Mach at which the static margin is taken (the builder's).
const MARGIN_MACH: f64 = 0.3;
/// Penalty weight of normalised constraint violations.
const PENALTY: f64 = 1e3;
/// Minimum separation in the unit box between Stage 2 Nelder–Mead seeds.
const SEED_SEPARATION: f64 = 0.15;
/// Reflection, expansion, contraction and shrink coefficients.
const ALPHA: f64 = 1.0;
const GAMMA: f64 = 2.0;
const RHO: f64 = 0.5;
const SIGMA: f64 = 0.5;

/// Which stage of the search produced an evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Starting (current) rocket design.
    Baseline,
    /// Stage 1: Latin Hypercube global sweep.
    Sweep,
    /// Stage 2: Nelder–Mead local polish.
    Polish,
}

impl Stage {
    /// Short tag shown in tables and status bars.
    pub fn tag(self) -> &'static str {
        match self {
            Stage::Baseline => "Base",
            Stage::Sweep => "LHS",
            Stage::Polish => "NM",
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
    /// The part and dimension.
    pub field: FieldRef,
    /// Smallest value (m or rad).
    pub min: f64,
    /// Largest value.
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
    /// The highest apogee.
    MaxApogee,
    /// The lowest apogee.
    MinApogee,
    /// An apogee (m above the site).
    TargetApogee(f64),
    /// The highest speed before apogee.
    MaxVelocity,
    /// The lowest speed before apogee.
    MinVelocity,
    /// A static margin (calibers).
    TargetMargin(f64),
    /// The landing nearest the pad.
    MinLandingDistance,
    /// The lightest rocket.
    MinMass,
}

impl Goal {
    /// The metric the goal looks at, in the units [`Metrics`] has it.
    fn metric(self, m: &Metrics) -> f64 {
        match self {
            Goal::MaxApogee | Goal::MinApogee | Goal::TargetApogee(_) => m.apogee,
            Goal::MaxVelocity | Goal::MinVelocity => m.max_velocity,
            Goal::TargetMargin(_) => m.margin,
            Goal::MinLandingDistance => m.landing_distance,
            Goal::MinMass => m.mass,
        }
    }

    /// The value to minimise for a metric value.
    fn objective(self, metric: f64) -> f64 {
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
    /// Lowest static margin (calibers).
    pub min_margin: Option<f64>,
    /// Highest static margin (calibers).
    pub max_margin: Option<f64>,
    /// Lowest speed at rail exit (m/s).
    pub min_rail_exit: Option<f64>,
    /// Highest Mach number.
    pub max_mach: Option<f64>,
    /// Lowest fin flutter margin (flutter speed ÷ speed).
    pub min_flutter_margin: Option<f64>,
    /// Highest apogee (m).
    pub max_apogee: Option<f64>,
}

/// A search to run.
#[derive(Debug, Clone)]
pub struct Problem {
    /// The design the search starts from.
    pub rocket: Rocket,
    /// The motors the flight draws on.
    pub motors: Arc<MotorDb>,
    /// The flight every candidate flies.
    pub spec: Spec,
    /// The dimensions to move (1 to [`MAX_VARIABLES`]).
    pub variables: Vec<Variable>,
    /// What to reach.
    pub goal: Goal,
    /// What to keep.
    pub constraints: Constraints,
    /// How many designs to fly at most ([`EVALUATIONS`]).
    pub max_evaluations: usize,
}

/// The numbers of one flown design.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// Static margin at liftoff (calibers).
    pub margin: f64,
    /// Liftoff mass (kg).
    pub mass: f64,
    /// Apogee above the site (m).
    pub apogee: f64,
    /// Peak speed before apogee (m/s).
    pub max_velocity: f64,
    /// Peak Mach before apogee.
    pub max_mach: f64,
    /// Speed at rail exit (m/s).
    pub rail_exit: f64,
    /// Distance of the landing from the pad (m).
    pub landing_distance: f64,
    /// Lowest flutter margin; `None` when not asked for or the rocket has no fins.
    pub flutter_margin: Option<f64>,
}

/// What the worker reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// A design was flown.
    Evaluated {
        /// Count of this evaluation, from 0.
        index: usize,
        /// Which solver stage produced this evaluation.
        stage: Stage,
        /// The variables' values as the rocket took them (m or rad).
        values: Vec<f64>,
        /// The goal's metric (apogee, margin…) in SI; `NaN` when the design could not be flown.
        goal: f64,
        /// The value being minimised, penalty included; infinite when the design could not be flown.
        score: f64,
        /// Whether every constraint holds (and the design flew).
        feasible: bool,
        /// Everything measured; `None` when the design could not be flown.
        metrics: Option<Metrics>,
    },
    /// The search ended: the best design's values and why it stopped.
    Done {
        /// The values of the best design.
        best: Vec<f64>,
        /// `evaluation limit`, `converged` or `cancelled`.
        reason: &'static str,
    },
    /// The search could not run.
    Failed(String),
    /// The worker's beat, so the clock on screen moves.
    Tick,
}

/// Why a search step did not produce a score.
enum Stop {
    Limit,
    Cancelled,
}

/// A design flown.
struct Flown {
    values: Vec<f64>,
    metrics: Metrics,
}

/// Flies the design with `values` (SI, one per variable) using `Fidelity::Summary` and measures it.
fn fly(problem: &Problem, values: &[f64]) -> Result<Flown, String> {
    let mut rocket = problem.rocket.clone();
    let mut set = Vec::with_capacity(values.len());
    for (v, &value) in problem.variables.iter().zip(values) {
        rocket.set_dim(v.field.part, v.field.dim, value).ok_or("a dimension cannot be set")?;
        set.push(v.field);
    }
    rocket.apply_formulas();
    let actual: Vec<f64> = set.iter().map(|f| rocket.dim(f.part, f.dim).unwrap_or(f64::NAN)).collect();
    let balance = from_model::balance(&rocket, &problem.motors, Phase::Full, MARGIN_MACH, 0.0, true).map_err(|e| e.to_string())?;
    let (input, _delay) = prepare_rocket(rocket.clone(), &problem.motors, &problem.spec)?;
    let s = simulate_summary(&input);
    let fin_stocks = stocks(&rocket, &input.vehicle);
    let flutter_margin = if !fin_stocks.is_empty() && s.max_velocity > 1.0 {
        let air = Atmosphere::new(input.launch.site_altitude, input.launch.ground_temperature).at_agl(0.0);
        let min_vf = fin_stocks.iter().map(|st| flutter_velocity(&st.fin, &air)).fold(f64::INFINITY, f64::min);
        let ratio = min_vf / s.max_velocity;
        ratio.is_finite().then_some(ratio)
    } else {
        None
    };
    let metrics = Metrics {
        margin: balance.margin_cal,
        mass: balance.mass,
        apogee: s.apogee,
        max_velocity: s.max_velocity,
        max_mach: s.max_mach,
        rail_exit: s.rail_exit_velocity,
        landing_distance: s.landing.0,
        flutter_margin,
    };
    if !(metrics.apogee.is_finite() && metrics.margin.is_finite()) {
        return Err("the flight gave no result".to_string());
    }
    Ok(Flown { values: actual, metrics })
}

/// The normalised shortfall of `value` against a lower limit (0 when met).
fn below(value: f64, limit: f64) -> f64 {
    if value < limit {
        (limit - value) / if limit.abs() > 0.0 { limit.abs() } else { 1.0 }
    } else {
        0.0
    }
}

/// The normalised excess of `value` over an upper limit (0 when met).
fn above(value: f64, limit: f64) -> f64 {
    if value > limit {
        (value - limit) / if limit.abs() > 0.0 { limit.abs() } else { 1.0 }
    } else {
        0.0
    }
}

/// The score of a measured design (to minimise) and whether it keeps every constraint.
pub fn score(goal: Goal, constraints: &Constraints, m: &Metrics) -> (f64, bool) {
    let mut violations = Vec::new();
    if let Some(l) = constraints.min_margin {
        violations.push(below(m.margin, l));
    }
    if let Some(l) = constraints.max_margin {
        violations.push(above(m.margin, l));
    }
    if let Some(l) = constraints.min_rail_exit {
        violations.push(below(m.rail_exit, l));
    }
    if let Some(l) = constraints.max_mach {
        violations.push(above(m.max_mach, l));
    }
    if let (Some(l), Some(v)) = (constraints.min_flutter_margin, m.flutter_margin) {
        violations.push(below(v, l));
    }
    if let Some(l) = constraints.max_apogee {
        violations.push(above(m.apogee, l));
    }
    let base = goal.objective(goal.metric(m));
    let feasible = violations.iter().all(|&v| v == 0.0);
    if feasible {
        return (base, true);
    }
    let viol_sq: f64 = violations.iter().map(|v| v * v).sum();
    let viol_lin: f64 = violations.iter().sum();
    let scale = base.abs().max(1.0);
    (base + PENALTY * scale * (viol_sq + 0.1 * viol_lin), false)
}

/// Why `problem` cannot be searched, if it cannot.
pub fn check(problem: &Problem) -> Result<(), String> {
    if problem.variables.is_empty() || problem.variables.len() > MAX_VARIABLES {
        return Err(format!("Choose 1 to {MAX_VARIABLES} variables"));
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
    Ok(())
}

/// Deterministic SplitMix64 PRNG for reproducible Latin Hypercube sampling.
struct Rng(u64);

impl Rng {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
}

/// Generates `count` stratified Latin Hypercube samples in `[0, 1]^dims`.
pub fn latin_hypercube(dims: usize, count: usize) -> Vec<Vec<f64>> {
    if dims == 0 || count == 0 {
        return Vec::new();
    }
    let mut rng = Rng(0xB05C_0C41_5EED_0001);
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

/// One evaluated point remembered by the solver.
#[derive(Clone)]
struct Candidate {
    u: Vec<f64>,
    values: Vec<f64>,
    score: f64,
    feasible: bool,
}

/// Ordering where feasible designs always beat infeasible ones, then lower score wins.
fn cmp_candidate(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    b.feasible.cmp(&a.feasible).then_with(|| a.score.total_cmp(&b.score))
}

/// The search state shared across stages.
struct Search<'a> {
    problem: &'a Problem,
    cancel: &'a AtomicBool,
    emit: &'a (dyn Fn(Event) + Sync),
    count: AtomicUsize,
    limit: usize,
    last_error: Mutex<Option<String>>,
    best: Mutex<Option<Candidate>>,
}

impl Search<'_> {
    fn value_of(&self, u: &[f64]) -> Vec<f64> {
        self.problem.variables.iter().zip(u).map(|(v, &u)| v.resolve(u)).collect()
    }

    fn evals(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// Flies the design at `u` in the unit box and reports it. `Err` when the search must stop instead.
    fn eval(&self, u: &[f64], stage: Stage, cap: usize) -> Result<Candidate, Stop> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(Stop::Cancelled);
        }
        let effective_limit = self.limit.min(cap);
        let index = self.count.fetch_add(1, Ordering::SeqCst);
        if index >= effective_limit {
            self.count.fetch_sub(1, Ordering::SeqCst);
            return Err(Stop::Limit);
        }
        let values = self.value_of(u);
        let (event, cand) = match fly(self.problem, &values) {
            Ok(flown) => {
                let (sc, feasible) = score(self.problem.goal, &self.problem.constraints, &flown.metrics);
                let goal = self.problem.goal.metric(&flown.metrics);
                let cand = Candidate { u: u.to_vec(), values: flown.values.clone(), score: sc, feasible };
                (Event::Evaluated { index, stage, values: flown.values, goal, score: sc, feasible, metrics: Some(flown.metrics) }, cand)
            }
            Err(e) => {
                *self.last_error.lock().unwrap_or_else(|p| p.into_inner()) = Some(e);
                let cand = Candidate { u: u.to_vec(), values: values.clone(), score: f64::INFINITY, feasible: false };
                (Event::Evaluated { index, stage, values, goal: f64::NAN, score: f64::INFINITY, feasible: false, metrics: None }, cand)
            }
        };
        if cand.score.is_finite() {
            let mut best = self.best.lock().unwrap_or_else(|p| p.into_inner());
            if best.as_ref().is_none_or(|b| cmp_candidate(&cand, b).is_lt()) {
                *best = Some(cand.clone());
            }
        }
        (self.emit)(event);
        Ok(cand)
    }
}

/// `a + t·(b − a)` clamped into the unit box.
fn along(a: &[f64], b: &[f64], t: f64) -> Vec<f64> {
    a.iter().zip(b).map(|(a, b)| (a + t * (b - a)).clamp(0.0, 1.0)).collect()
}

fn dist(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()
}

/// Runs the two-stage search (Stage 1: LHS sweep, Stage 2: Nelder–Mead polish), reporting every flown design through `emit`.
/// `cancel` is checked before each design is flown.
pub fn run(problem: &Problem, cancel: &AtomicBool, emit: &(dyn Fn(Event) + Sync)) -> Event {
    if let Err(e) = check(problem) {
        return Event::Failed(e);
    }
    let n = problem.variables.len();
    let limit = problem.max_evaluations.clamp(*EVALUATIONS.start(), *EVALUATIONS.end());
    let search = Search { problem, cancel, emit, count: AtomicUsize::new(0), limit, last_error: Mutex::new(None), best: Mutex::new(None) };
    let x0: Vec<f64> = problem
        .variables
        .iter()
        .map(|v| (problem.rocket.dim(v.field.part, v.field.dim).unwrap_or(v.min) - v.min) / (v.max - v.min))
        .map(|u| u.clamp(0.0, 1.0))
        .collect();

    // Stage 0: evaluate current design as baseline (index 0).
    let mut pool: Vec<Candidate> = Vec::new();
    match search.eval(&x0, Stage::Baseline, limit) {
        Ok(c) if c.score.is_finite() => pool.push(c),
        Ok(_) => {}
        Err(Stop::Cancelled) => return finish(&search, "cancelled"),
        Err(Stop::Limit) => return finish(&search, "evaluation limit"),
    }

    // Stage 1: Latin Hypercube global sweep (~40 % of budget, preserving room for Stage 2 polish).
    let remaining = limit.saturating_sub(1);
    let min_nm = (n + 2).max(6);
    let lhs_count = if remaining <= min_nm { 0 } else { ((limit * 2) / 5).clamp(4, remaining - min_nm) };
    for sample in latin_hypercube(n, lhs_count) {
        match search.eval(&sample, Stage::Sweep, limit) {
            Ok(c) if c.score.is_finite() => pool.push(c),
            Ok(_) => {}
            Err(Stop::Cancelled) => return finish(&search, "cancelled"),
            Err(Stop::Limit) => return finish(&search, "evaluation limit"),
        }
    }

    if pool.is_empty() {
        let why = search.last_error.lock().unwrap_or_else(|p| p.into_inner()).clone().unwrap_or_else(|| "no design could be flown".to_string());
        return Event::Failed(why);
    }

    // Stage 2: Nelder–Mead local polish from the top diverse feasible (or least-infeasible) Stage 1 candidates.
    pool.sort_by(cmp_candidate);
    let rem = limit.saturating_sub(search.evals());
    let max_seeds = (rem / (n + 8)).clamp(1, 3);
    let mut seeds: Vec<Candidate> = vec![pool[0].clone()];
    let any_feasible = pool[0].feasible;
    for c in pool.iter().skip(1) {
        if seeds.len() >= max_seeds {
            break;
        }
        if any_feasible && !c.feasible {
            break;
        }
        let min_sep = SEED_SEPARATION * (n as f64).sqrt();
        if seeds.iter().all(|s| dist(&s.u, &c.u) >= min_sep) {
            seeds.push(c.clone());
        }
    }

    let total_seeds = seeds.len();
    let mut all_converged = true;
    for (k, seed) in seeds.into_iter().enumerate() {
        let left = limit.saturating_sub(search.evals());
        if left == 0 {
            all_converged = false;
            break;
        }
        let seed_cap = if k + 1 == total_seeds {
            limit
        } else {
            let share = if k == 0 && total_seeds == 2 { (left * 3) / 5 } else { left / (total_seeds - k) };
            (search.evals() + share.max(n + 4)).min(limit)
        };
        let step = if k == 0 { 0.10 } else { 0.08 };
        let mut simplex: Vec<(Vec<f64>, f64)> = Vec::with_capacity(n + 1);
        simplex.push((seed.u.clone(), seed.score));
        for i in 0..n {
            let mut p = seed.u.clone();
            p[i] = if p[i] + step > 1.0 { p[i] - step } else { p[i] + step };
            p[i] = p[i].clamp(0.0, 1.0);
            match search.eval(&p, Stage::Polish, seed_cap) {
                Ok(c) => simplex.push((p, c.score)),
                Err(Stop::Cancelled) => return finish(&search, "cancelled"),
                Err(Stop::Limit) => {
                    all_converged = false;
                    break;
                }
            }
        }
        if simplex.len() < n + 1 {
            continue;
        }
        match descend(&search, &mut simplex, seed_cap) {
            "cancelled" => return finish(&search, "cancelled"),
            "converged" => {}
            _ => all_converged = false,
        }
        if search.evals() >= limit {
            all_converged = false;
            break;
        }
    }
    finish(&search, if all_converged { "converged" } else { "evaluation limit" })
}

fn finish(search: &Search<'_>, reason: &'static str) -> Event {
    let best = search.best.lock().unwrap_or_else(|p| p.into_inner()).as_ref().map(|c| c.values.clone()).unwrap_or_default();
    Event::Done { best, reason }
}

/// Nelder–Mead iterations on `simplex` (`n + 1` scored points of the unit box) up to `cap` total evaluations.
fn descend(search: &Search<'_>, simplex: &mut [(Vec<f64>, f64)], cap: usize) -> &'static str {
    let n = simplex[0].0.len();
    macro_rules! eval {
        ($u:expr) => {
            match search.eval(&$u, Stage::Polish, cap) {
                Ok(c) => c.score,
                Err(Stop::Cancelled) => return "cancelled",
                Err(Stop::Limit) => return "evaluation limit",
            }
        };
    }
    loop {
        simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (best, worst) = (simplex[0].1, simplex[simplex.len() - 1].1);
        let diameter = simplex.iter().map(|(p, _)| dist(p, &simplex[0].0)).fold(0.0, f64::max);
        if diameter < 1e-3 || (worst - best).abs() < 1e-6 * best.abs().max(1.0) {
            return "converged";
        }
        if search.cancel.load(Ordering::Relaxed) {
            return "cancelled";
        }
        let last = simplex.len() - 1;
        let centroid: Vec<f64> = (0..n).map(|i| simplex[..last].iter().map(|(p, _)| p[i]).sum::<f64>() / last as f64).collect();
        let worst_point = simplex[last].0.clone();
        let reflected = along(&centroid, &worst_point, -ALPHA);
        let fr = eval!(reflected);
        if fr < simplex[0].1 {
            let expanded = along(&centroid, &worst_point, -GAMMA);
            let fe = eval!(expanded);
            simplex[last] = if fe < fr { (expanded, fe) } else { (reflected, fr) };
        } else if fr < simplex[last - 1].1 {
            simplex[last] = (reflected, fr);
        } else {
            let (target, bound) = if fr < simplex[last].1 { (&reflected, fr) } else { (&worst_point, simplex[last].1) };
            let contracted = along(&centroid, target, RHO);
            let fc = eval!(contracted);
            if fc <= bound {
                simplex[last] = (contracted, fc);
            } else {
                let anchor = simplex[0].0.clone();
                for i in 1..simplex.len() {
                    let p = along(&anchor, &simplex[i].0, SIGMA);
                    let f = eval!(p);
                    simplex[i] = (p, f);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::Dim;
    use std::sync::Mutex;

    const EXAMPLE: &[u8] = include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock");

    fn problem(goal: Goal, evaluations: usize) -> Problem {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
        let spec = Spec::of(&rocket.flights()[0]);
        Problem {
            rocket,
            motors: Arc::new(MotorDb::bundled()),
            spec,
            variables: vec![Variable { field: FieldRef::new(fins, Dim::Span), min: 0.03, max: 0.12, choices: Vec::new() }],
            goal,
            constraints: Constraints::default(),
            max_evaluations: evaluations,
        }
    }

    #[test]
    fn the_search_finds_the_fin_span_that_gives_the_target_margin() {
        let p = problem(Goal::TargetMargin(1.5), 60);
        let rows = Mutex::new(Vec::new());
        let end = run(&p, &AtomicBool::new(false), &|e| {
            if let Event::Evaluated { index, metrics, values, .. } = e {
                rows.lock().unwrap().push((index, metrics, values));
            }
        });
        let Event::Done { best, reason } = end else { panic!("{end:?}") };
        let rows = rows.into_inner().unwrap();
        assert!(rows.len() <= 60 && rows.len() >= 3, "{} evaluations ({reason})", rows.len());
        assert!(best[0] >= 0.03 - 1e-9 && best[0] <= 0.12 + 1e-9);
        let (margin, _) =
            rows.iter().filter_map(|(_, m, v)| m.map(|m| (m.margin, v[0]))).min_by(|a, b| (a.0 - 1.5).abs().total_cmp(&(b.0 - 1.5).abs())).unwrap();
        assert!((margin - 1.5).abs() < 0.05, "best margin {margin} ({reason})");
    }

    #[test]
    fn a_cancel_stops_the_search_within_one_evaluation() {
        let p = problem(Goal::MaxApogee, 200);
        let cancel = AtomicBool::new(false);
        let evaluated = AtomicUsize::new(0);
        let end = run(&p, &cancel, &|e| {
            if let Event::Evaluated { .. } = e {
                // Cancel after the third design (the simplex of one variable has two, so this is the first search step).
                if evaluated.fetch_add(1, Ordering::SeqCst) + 1 == 3 {
                    cancel.store(true, Ordering::SeqCst);
                }
            }
        });
        assert!(matches!(end, Event::Done { reason: "cancelled", .. }), "{end:?}");
        assert_eq!(evaluated.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn a_violated_constraint_costs_the_score_and_is_not_feasible() {
        let m = Metrics {
            margin: 0.5,
            mass: 1.0,
            apogee: 1000.0,
            max_velocity: 200.0,
            max_mach: 0.6,
            rail_exit: 15.0,
            landing_distance: 100.0,
            flutter_margin: None,
        };
        let free = score(Goal::MaxApogee, &Constraints::default(), &m);
        let held = score(Goal::MaxApogee, &Constraints { min_margin: Some(1.0), ..Constraints::default() }, &m);
        assert!(free.1 && !held.1 && held.0 > free.0 + 100.0, "{free:?} {held:?}");
    }

    #[test]
    fn problems_without_variables_or_with_empty_ranges_are_refused() {
        let mut p = problem(Goal::MaxApogee, 50);
        p.variables[0].max = p.variables[0].min;
        assert!(matches!(run(&p, &AtomicBool::new(false), &|_| {}), Event::Failed(_)));
        p.variables.clear();
        assert!(check(&p).is_err());
    }

    #[test]
    fn lhs_plus_nelder_mead_improves_apogee_over_baseline_while_feasible() {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
        let spec = Spec::of(&rocket.flights()[0]);
        let p = Problem {
            rocket,
            motors: Arc::new(MotorDb::bundled()),
            spec,
            variables: vec![
                Variable { field: FieldRef::new(fins, Dim::Span), min: 0.04, max: 0.12, choices: Vec::new() },
                Variable { field: FieldRef::new(fins, Dim::RootChord), min: 0.08, max: 0.22, choices: Vec::new() },
            ],
            goal: Goal::MaxApogee,
            constraints: Constraints { min_margin: Some(1.2), min_rail_exit: Some(12.0), ..Constraints::default() },
            max_evaluations: 60,
        };
        let rows = Mutex::new(Vec::new());
        let end = run(&p, &AtomicBool::new(false), &|e| {
            if let Event::Evaluated { index, stage, feasible, metrics, .. } = e {
                rows.lock().unwrap().push((index, stage, feasible, metrics));
            }
        });
        assert!(matches!(end, Event::Done { .. }), "{end:?}");
        let rows = rows.into_inner().unwrap();
        assert!(rows.iter().any(|(_, s, _, _)| *s == Stage::Baseline));
        assert!(rows.iter().any(|(_, s, _, _)| *s == Stage::Sweep));
        assert!(rows.iter().any(|(_, s, _, _)| *s == Stage::Polish));
        let baseline_apogee = rows[0].3.unwrap().apogee;
        let best_feasible = rows.iter().filter(|(_, _, f, _)| *f).filter_map(|(_, _, _, m)| m.map(|m| m.apogee)).fold(f64::NEG_INFINITY, f64::max);
        assert!(best_feasible > baseline_apogee, "expected {best_feasible} > {baseline_apogee}");
    }

    #[test]
    fn pareto_frontier_identifies_non_dominated_candidates() {
        // Minimize x (mass/drift), maximize y (apogee).
        let pts = [
            (10.0, 500.0),     // 0: frontier
            (12.0, 480.0),     // 1: dominated by 0
            (12.0, 600.0),     // 2: frontier
            (15.0, 590.0),     // 3: dominated by 2
            (18.0, 720.0),     // 4: frontier
            (10.0, 450.0),     // 5: dominated by 0 (same x, lower y)
            (f64::NAN, 999.0), // 6: ignored
        ];
        assert_eq!(pareto_frontier(&pts, true, true), vec![0, 2, 4]);
    }

    #[test]
    fn variable_resolve_snaps_to_nearest_choice_and_falls_back_when_empty() {
        let field = FieldRef::new(1, Dim::Diameter);
        let discrete = Variable { field, min: 0.06, max: 0.12, choices: vec![0.0660, 0.0762, 0.1016] };
        assert_eq!(discrete.resolve(0.0), 0.0660);
        assert_eq!(discrete.resolve(0.25), 0.0762);
        assert_eq!(discrete.resolve(0.8), 0.1016);
        assert_eq!(discrete.resolve(1.0), 0.1016);
        let continuous = Variable { field, min: 0.06, max: 0.12, choices: Vec::new() };
        assert!((continuous.resolve(0.5) - 0.09).abs() < 1e-12);
    }
}
