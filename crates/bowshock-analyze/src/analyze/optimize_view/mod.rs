//! The Optimize analysis: the state of a search (variables, goal, constraints, the run in progress) and the three columns that show it.
//! It owns its worker like the CFD solve views and bypasses [`bowshock_app_core::aero::compute`]; [`super::optimize`] is the engine.

use std::sync::Arc;
use std::time::Instant;

use bowshock_model::{Dim, FieldRef, FlightId, PartId};
use iced::Task;

use super::optimize::{self, Constraints, Event, Goal, Metrics, ParetoAxis, Problem, Stage, Variable};
use super::Message;
use bowshock_app_core::flight::{prepare_rocket, Spec};
use bowshock_app_core::refs::{dim_name, dim_quantity};
use bowshock_app_core::worker;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::plot::{PlotGroup, PlotMessage, PlotState};

mod panels;
mod picks;
mod results;

use picks::{default_row, eligible_dims, part_choices, stock_choices};
use results::score_plot;

/// Seconds between the worker's beats.
const BEAT: std::time::Duration = std::time::Duration::from_millis(250);

/// Which chart the centre panel displays above the ranked table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartMode {
    /// Apogee vs liftoff mass scatter + Pareto frontier.
    ParetoMass,
    /// Apogee vs landing drift scatter + Pareto frontier.
    ParetoDrift,
    /// Score convergence over evaluations (`PlotView`).
    Score,
}

impl ChartMode {
    pub(super) fn pareto_axis(self) -> ParetoAxis {
        match self {
            ChartMode::ParetoDrift => ParetoAxis::Drift,
            ChartMode::ParetoMass | ChartMode::Score => ParetoAxis::Mass,
        }
    }
}

/// The messages of the Optimize screen.
#[derive(Debug, Clone)]
pub enum Msg {
    /// The flight to fly.
    Flight(FlightId),
    /// Add a variable row.
    AddVariable,
    /// Remove a variable row.
    RemoveVariable(usize),
    /// Check or uncheck variable `i`.
    ToggleVariable(usize, bool),
    /// Variable `i` moves another part.
    Part(usize, PartId),
    /// Variable `i` moves another dimension of its part.
    Dimension(usize, Dim),
    /// The smallest value of variable `i` (SI).
    Min(usize, f64),
    /// The largest value of variable `i` (SI).
    Max(usize, f64),
    /// Restrict eligible dimensions to stock sizes.
    CommonSizes(bool),
    /// The goal.
    Goal(GoalKind),
    /// The target of a Target goal (SI: m or calibers).
    Target(f64),
    /// A constraint on or off.
    Enable(Limit, bool),
    /// A constraint's value (SI).
    Value(Limit, f64),
    /// The evaluation budget.
    Evaluations(usize),
    /// Select a candidate (by evaluation index) for preview in the right panel.
    Select(usize),
    /// Return selection to the `#1 Best` candidate.
    SelectBest,
    /// Switch the centre chart mode.
    Chart(ChartMode),
    /// Start the search.
    Run,
    /// Stop the search after the design in flight.
    Cancel,
    /// Put the selected (or best) design in the document.
    Apply,
    /// From the score plot.
    Plot(PlotMessage),
}

/// The goals as the pick list names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalKind {
    MaxApogee,
    MinApogee,
    TargetApogee,
    MaxVelocity,
    MinVelocity,
    TargetMargin,
    MinLanding,
    MinMass,
}

impl GoalKind {
    const ALL: [GoalKind; 8] = [
        GoalKind::MaxApogee,
        GoalKind::MinApogee,
        GoalKind::TargetApogee,
        GoalKind::MaxVelocity,
        GoalKind::MinVelocity,
        GoalKind::TargetMargin,
        GoalKind::MinLanding,
        GoalKind::MinMass,
    ];

    fn name(self) -> &'static str {
        match self {
            GoalKind::MaxApogee => "Maximize apogee",
            GoalKind::MinApogee => "Minimize apogee",
            GoalKind::TargetApogee => "Target apogee",
            GoalKind::MaxVelocity => "Maximize max speed",
            GoalKind::MinVelocity => "Minimize max speed",
            GoalKind::TargetMargin => "Target static margin",
            GoalKind::MinLanding => "Minimize landing distance",
            GoalKind::MinMass => "Minimize mass",
        }
    }

    /// The quantity of the goal's value, and the label it is shown under.
    fn quantity(self) -> (Quantity, &'static str) {
        match self {
            GoalKind::MaxApogee | GoalKind::MinApogee | GoalKind::TargetApogee => (Quantity::Altitude, "Apogee"),
            GoalKind::MaxVelocity | GoalKind::MinVelocity => (Quantity::Velocity, "Max speed"),
            GoalKind::TargetMargin => (Quantity::Scalar, "Static margin"),
            GoalKind::MinLanding => (Quantity::Altitude, "Landing distance"),
            GoalKind::MinMass => (Quantity::Mass, "Liftoff mass"),
        }
    }

    fn target(self) -> Option<(&'static str, Quantity)> {
        match self {
            GoalKind::TargetApogee => Some(("Apogee", Quantity::Altitude)),
            GoalKind::TargetMargin => Some(("Margin", Quantity::Scalar)),
            _ => None,
        }
    }
}

impl std::fmt::Display for GoalKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The constraints, in the order of [`State::limits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    MinMargin,
    MaxMargin,
    MinRailExit,
    MaxMach,
    MinFlutter,
    MaxApogee,
}

impl Limit {
    const ALL: [Limit; 6] = [Limit::MinMargin, Limit::MinFlutter, Limit::MinRailExit, Limit::MaxMargin, Limit::MaxMach, Limit::MaxApogee];

    fn name(self) -> &'static str {
        match self {
            Limit::MinMargin => "Min margin",
            Limit::MaxMargin => "Max margin",
            Limit::MinRailExit => "Min rail exit",
            Limit::MaxMach => "Max Mach",
            Limit::MinFlutter => "Min flutter",
            Limit::MaxApogee => "Max apogee",
        }
    }

    fn quantity(self) -> Quantity {
        match self {
            Limit::MinMargin | Limit::MaxMargin => Quantity::Calibers,
            Limit::MinRailExit => Quantity::Velocity,
            Limit::MaxApogee => Quantity::Altitude,
            _ => Quantity::Scalar,
        }
    }
    /// The value of this constraint's metric in a measured design.
    fn measured(self, m: &Metrics) -> Option<f64> {
        match self {
            Limit::MinMargin | Limit::MaxMargin => Some(m.margin),
            Limit::MinRailExit => Some(m.rail_exit),
            Limit::MaxMach => Some(m.max_mach),
            Limit::MinFlutter => m.flutter_margin,
            Limit::MaxApogee => Some(m.apogee),
        }
    }

    fn holds(self, measured: f64, limit: f64) -> bool {
        match self {
            Limit::MinMargin | Limit::MinRailExit | Limit::MinFlutter => measured >= limit,
            Limit::MaxMargin | Limit::MaxMach | Limit::MaxApogee => measured <= limit,
        }
    }

    fn default_value(self) -> f64 {
        match self {
            Limit::MinMargin => 1.0,
            Limit::MaxMargin => 3.0,
            Limit::MinRailExit => 15.0,
            Limit::MaxMach => 0.9,
            Limit::MinFlutter => bowshock_app_core::checks::FLUTTER_MIN_MARGIN,
            Limit::MaxApogee => 1500.0,
        }
    }
}

/// One variable row.
#[derive(Debug, Clone, PartialEq)]
pub struct VarRow {
    pub part: PartId,
    pub dim: Dim,
    pub min: f64,
    pub max: f64,
    pub enabled: bool,
}

/// One flown design as the table keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    pub index: usize,
    pub stage: Stage,
    pub values: Vec<f64>,
    pub goal: f64,
    pub score: f64,
    pub feasible: bool,
    pub metrics: Option<Metrics>,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Done { best: Vec<f64>, reason: &'static str },
    Failed(String),
}

/// A search in progress or finished, with what it was asked (the left panel may change meanwhile).
pub struct Run {
    stream: worker::StreamHandle,
    variables: Vec<Variable>,
    /// The variables' names and quantities, as the table heads them.
    names: Vec<(String, Quantity)>,
    goal_kind: GoalKind,
    goal: Goal,
    constraints: Constraints,
    budget: usize,
    /// The variables' values when the run began.
    base: Vec<f64>,
    pub rows: Vec<Evaluation>,
    /// Candidate currently selected for preview (`None` follows `#1 Best`).
    pub selected: Option<usize>,
    started: Instant,
    elapsed: f64,
    pub end: Option<End>,
    cancelling: bool,
}

impl Run {
    pub(super) fn running(&self) -> bool {
        self.end.is_none()
    }

    /// The starting (current) design evaluation.
    pub fn baseline(&self) -> Option<&Evaluation> {
        self.rows.iter().find(|r| r.stage == Stage::Baseline).or_else(|| self.rows.first())
    }

    /// The best flown design: feasible always beats infeasible, then lowest finite score.
    pub fn best(&self) -> Option<&Evaluation> {
        self.rows.iter().filter(|r| r.score.is_finite()).min_by(|a, b| b.feasible.cmp(&a.feasible).then_with(|| a.score.total_cmp(&b.score)))
    }

    /// The candidate previewed in the right panel (selected row, or `#1 Best` by default).
    pub fn selected_row(&self) -> Option<&Evaluation> {
        self.selected.and_then(|idx| self.rows.iter().find(|r| r.index == idx)).or_else(|| self.best())
    }

    /// Whether the right panel is currently showing `#1 Best`.
    pub fn is_best_selected(&self) -> bool {
        self.selected.is_none() || self.selected == self.best().map(|b| b.index)
    }

    /// All evaluated rows ranked best-first (feasible first, then lowest score).
    pub fn ranked(&self) -> Vec<&Evaluation> {
        let mut list: Vec<&Evaluation> = self.rows.iter().collect();
        list.sort_by(|a, b| b.feasible.cmp(&a.feasible).then_with(|| a.score.total_cmp(&b.score)).then_with(|| a.index.cmp(&b.index)));
        list
    }

    /// Evaluation indices of feasible Pareto-optimal candidates (minimize `axis`, maximize apogee), sorted by ascending `axis`.
    pub fn pareto_indices(&self, axis: ParetoAxis) -> Vec<usize> {
        let feasible: Vec<(usize, (f64, f64))> =
            self.rows.iter().filter(|r| r.feasible).filter_map(|r| r.metrics.map(|m| (r.index, (axis.value(&m), m.apogee)))).collect();
        let pts: Vec<(f64, f64)> = feasible.iter().map(|&(_, p)| p).collect();
        optimize::pareto_frontier(&pts, true, true).into_iter().map(|k| feasible[k].0).collect()
    }

    /// Count of feasible evaluated designs.
    pub fn feasible_count(&self) -> usize {
        self.rows.iter().filter(|r| r.feasible).count()
    }

    /// Stage of the most recent evaluation.
    pub fn stage(&self) -> Option<Stage> {
        self.rows.last().map(|r| r.stage)
    }
}

/// The Optimize screen's state.
pub struct State {
    flight: Option<FlightId>,
    pub variables: Vec<VarRow>,
    pub common_sizes: bool,
    goal: GoalKind,
    target_apogee: f64,
    target_margin: f64,
    limits: [(bool, f64); 6],
    pub evaluations: usize,
    pub chart: ChartMode,
    pub run: Option<Run>,
    pub serial: u64,
    seeded: bool,
    /// Whether the chosen flight can fly (for the document revision and flight it was checked at).
    flight_check: Option<(u64, Option<FlightId>, Result<(), String>)>,
    /// Why Run is not possible, as of the last message.
    blocked: Option<String>,
    plot: PlotState,
    pub group: Option<PlotGroup>,
}

impl Default for State {
    fn default() -> Self {
        State::new()
    }
}

impl State {
    /// An empty setup; the first variable is chosen when the screen first shows a document.
    pub fn new() -> Self {
        State {
            flight: None,
            variables: Vec::new(),
            common_sizes: false,
            goal: GoalKind::MaxApogee,
            target_apogee: 1000.0,
            target_margin: 1.5,
            limits: Limit::ALL.map(|l| (false, l.default_value())),
            evaluations: optimize::DEFAULT_EVALUATIONS,
            chart: ChartMode::ParetoMass,
            run: None,
            serial: 0,
            seeded: false,
            flight_check: None,
            blocked: None,
            plot: PlotState::new((0.0, 1.0)),
            group: None,
        }
    }

    /// Whether a search is running (the app keeps its frames coming).
    pub fn running(&self) -> bool {
        self.run.as_ref().is_some_and(Run::running)
    }

    /// Brings the setup up to date with the document: the first variable, vanished parts and flights, and whether the flight flies.
    pub fn sync(&mut self, ctx: &Ctx) {
        let rocket = ctx.doc.rocket();
        if !self.seeded {
            self.seeded = true;
            let fin_id = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id);
            let nose_id = rocket.parts().first().map(|p| p.id);
            let mut defaults: Vec<(PartId, Dim)> = Vec::new();
            if let Some(id) = fin_id {
                defaults.push((id, Dim::Span));
                defaults.push((id, Dim::Sweep));
            }
            if let Some(id) = nose_id {
                defaults.push((id, Dim::Length));
            }
            for (part, dim) in defaults {
                if !self.variables.iter().any(|v| (v.part, v.dim) == (part, dim)) {
                    if let Some(row) = default_row(rocket, part, dim) {
                        self.variables.push(row);
                    }
                }
            }
        }
        self.variables.retain(|v| rocket.dim(v.part, v.dim).is_some());
        if self.flight.is_none_or(|f| !rocket.flights().iter().any(|d| d.id == f)) {
            // The flight selected on the Simulate screen, else the first.
            let selected = ctx.selected_flight.filter(|id| rocket.flights().iter().any(|d| d.id == *id));
            self.flight = selected.or_else(|| rocket.flights().first().map(|f| f.id));
        }
        let stamp = (ctx.doc.revision(), self.flight);
        if self.flight_check.as_ref().map(|c| (c.0, c.1)) != Some(stamp) {
            let check = self
                .spec(ctx)
                .ok_or_else(|| "The document has no flight".to_string())
                .and_then(|spec| prepare_rocket(rocket.clone(), ctx.physics.motors(), &spec).map(|_| ()));
            self.flight_check = Some((stamp.0, stamp.1, check));
        }
    }

    fn spec(&self, ctx: &Ctx) -> Option<Spec> {
        let flights = ctx.doc.rocket().flights();
        let def = self.flight.and_then(|id| flights.iter().find(|f| f.id == id)).or_else(|| flights.first())?;
        Some(Spec::of(def))
    }

    fn goal(&self) -> Goal {
        match self.goal {
            GoalKind::MaxApogee => Goal::MaxApogee,
            GoalKind::MinApogee => Goal::MinApogee,
            GoalKind::TargetApogee => Goal::TargetApogee(self.target_apogee),
            GoalKind::MaxVelocity => Goal::MaxVelocity,
            GoalKind::MinVelocity => Goal::MinVelocity,
            GoalKind::TargetMargin => Goal::TargetMargin(self.target_margin),
            GoalKind::MinLanding => Goal::MinLandingDistance,
            GoalKind::MinMass => Goal::MinMass,
        }
    }

    fn constraints(&self) -> Constraints {
        let on = |l: Limit| self.limits[l as usize].0.then_some(self.limits[l as usize].1);
        Constraints {
            min_margin: on(Limit::MinMargin),
            max_margin: on(Limit::MaxMargin),
            min_rail_exit: on(Limit::MinRailExit),
            max_mach: on(Limit::MaxMach),
            min_flutter_margin: on(Limit::MinFlutter),
            max_apogee: on(Limit::MaxApogee),
        }
    }

    fn variables_list(&self, rocket: &bowshock_model::Rocket) -> Vec<Variable> {
        self.variables
            .iter()
            .filter(|v| v.enabled)
            .map(|v| {
                let choices =
                    if self.common_sizes { stock_choices(rocket, v.part, v.dim, v.min, v.max).into_iter().map(|s| s.value).collect() } else { Vec::new() };
                Variable { field: FieldRef::new(v.part, v.dim), min: v.min, max: v.max, choices }
            })
            .collect()
    }

    /// Why Run is not possible, if it is not.
    fn blocker(&self) -> Option<String> {
        if self.running() {
            return Some("A search is running".to_string());
        }
        let active: Vec<&VarRow> = self.variables.iter().filter(|v| v.enabled).collect();
        if active.is_empty() {
            return Some("Enable at least one variable".to_string());
        }
        if active.len() > optimize::MAX_VARIABLES {
            return Some(format!("At most {} active variables", optimize::MAX_VARIABLES));
        }
        if active.iter().any(|v| v.min >= v.max) {
            return Some("Each variable needs a minimum below its maximum".to_string());
        }
        for (i, v) in active.iter().enumerate() {
            if active[..i].iter().any(|w| (w.part, w.dim) == (v.part, v.dim)) {
                return Some("Two variables move the same dimension".to_string());
            }
        }
        match &self.flight_check {
            Some((_, _, Err(e))) => Some(e.clone()),
            _ => None,
        }
    }

    /// Checks that a run may begin and returns the problem to search. `Err` is why not.
    pub fn prepare(&mut self, ctx: &Ctx) -> Result<Problem, String> {
        self.sync(ctx);
        if let Some(why) = self.blocker() {
            return Err(why);
        }
        let spec = self.spec(ctx).ok_or("The document has no flight")?;
        let rocket = ctx.doc.rocket().clone();
        let problem = Problem {
            variables: self.variables_list(&rocket),
            goal: self.goal(),
            constraints: self.constraints(),
            max_evaluations: self.evaluations,
            motors: Arc::new(ctx.physics.motors().clone()),
            spec,
            rocket,
        };
        optimize::check(&problem)?;
        self.serial += 1;
        Ok(problem)
    }

    /// Records the run of `problem` that `stream` (of serial `self.serial`) delivers.
    pub fn begin(&mut self, problem: &Problem, stream: worker::StreamHandle) {
        let base = problem.variables.iter().map(|v| problem.rocket.dim(v.field.part, v.field.dim).unwrap_or(v.min)).collect();
        let names = self
            .variables
            .iter()
            .filter(|v| v.enabled)
            .map(|v| {
                let part = problem.rocket.kind_of(v.part).map(|p| p.name().to_string()).unwrap_or_default();
                (format!("{part} · {}", dim_name(&problem.rocket, v.part, v.dim)), dim_quantity(v.dim))
            })
            .collect();
        self.run = Some(Run {
            stream,
            variables: problem.variables.clone(),
            names,
            goal_kind: self.goal,
            goal: problem.goal,
            constraints: problem.constraints,
            budget: problem.max_evaluations.clamp(*optimize::EVALUATIONS.start(), *optimize::EVALUATIONS.end()),
            base,
            rows: Vec::new(),
            selected: None,
            started: Instant::now(),
            elapsed: 0.0,
            end: None,
            cancelling: false,
        });
        self.plot = PlotState::new((0.0, 1.0));
    }

    /// Handles one of the screen's messages.
    pub fn update(&mut self, msg: Msg, ctx: &mut Ctx) -> Task<Action<Message>> {
        self.sync(ctx);
        let task = self.apply_message(msg, ctx);
        self.sync(ctx);
        self.blocked = self.blocker();
        task
    }

    fn apply_message(&mut self, msg: Msg, ctx: &mut Ctx) -> Task<Action<Message>> {
        match msg {
            Msg::Flight(id) => {
                self.flight = Some(id);
                self.flight_check = None;
            }
            Msg::AddVariable => {
                if self.variables.len() < optimize::MAX_VARIABLES {
                    let rocket = ctx.doc.rocket();
                    let taken = |p: PartId, d: Dim| self.variables.iter().any(|v| (v.part, v.dim) == (p, d));
                    let pick =
                        part_choices(rocket).into_iter().find_map(|c| eligible_dims(rocket, c.id).into_iter().find(|&d| !taken(c.id, d)).map(|d| (c.id, d)));
                    if let Some(row) = pick.and_then(|(p, d)| default_row(rocket, p, d)) {
                        self.variables.push(row);
                    }
                }
            }
            Msg::RemoveVariable(i) => {
                if i < self.variables.len() {
                    self.variables.remove(i);
                }
            }
            Msg::ToggleVariable(i, on) => {
                if let Some(v) = self.variables.get_mut(i) {
                    v.enabled = on;
                }
            }
            Msg::Part(i, part) => {
                let rocket = ctx.doc.rocket();
                let dims = eligible_dims(rocket, part);
                let cur = self.variables.get(i).map(|v| v.dim);
                let taken = |d| self.variables.iter().enumerate().any(|(j, o)| j != i && (o.part, o.dim) == (part, d));
                let dim = cur
                    .and_then(|d| (dims.contains(&d) && !taken(d)).then_some(d))
                    .or_else(|| dims.iter().copied().find(|&d| !taken(d)))
                    .or_else(|| dims.first().copied());
                if let (Some(dim), Some(v)) = (dim, self.variables.get_mut(i)) {
                    if let Some(row) = default_row(rocket, part, dim) {
                        *v = row;
                    }
                }
            }
            Msg::Dimension(i, dim) => {
                if let Some(v) = self.variables.get_mut(i) {
                    if let Some(row) = default_row(ctx.doc.rocket(), v.part, dim) {
                        *v = row;
                    }
                }
            }
            Msg::Min(i, x) => {
                let rocket = ctx.doc.rocket();
                if let Some(v) = self.variables.get_mut(i) {
                    v.min = rocket.clamp_dim(v.part, v.dim, x).map_or(x, |c| c.0);
                }
            }
            Msg::Max(i, x) => {
                let rocket = ctx.doc.rocket();
                if let Some(v) = self.variables.get_mut(i) {
                    v.max = rocket.clamp_dim(v.part, v.dim, x).map_or(x, |c| c.0);
                }
            }
            Msg::CommonSizes(on) => self.common_sizes = on,
            Msg::Goal(g) => self.goal = g,
            Msg::Target(x) => {
                if self.goal == GoalKind::TargetApogee {
                    self.target_apogee = x.max(0.0);
                } else {
                    self.target_margin = x;
                }
            }
            Msg::Enable(l, on) => self.limits[l as usize].0 = on,
            Msg::Value(l, x) => self.limits[l as usize].1 = x,
            Msg::Evaluations(n) => self.evaluations = n.clamp(*optimize::EVALUATIONS.start(), *optimize::EVALUATIONS.end()),
            Msg::Select(index) => {
                if let Some(run) = &mut self.run {
                    if run.rows.iter().any(|r| r.index == index) {
                        run.selected = Some(index);
                    }
                }
            }
            Msg::SelectBest => {
                if let Some(run) = &mut self.run {
                    run.selected = None;
                }
            }
            Msg::Chart(mode) => self.chart = mode,
            Msg::Plot(PlotMessage::Hover(None)) => self.plot.set_hover(None),
            Msg::Plot(m) => self.plot.update(m),
            Msg::Cancel => {
                if let Some(run) = self.run.as_mut().filter(|r| r.running()) {
                    run.stream.request_cancel();
                    run.cancelling = true;
                }
            }
            Msg::Apply => self.apply(ctx),
            Msg::Run => match self.prepare(ctx) {
                Ok(problem) => {
                    let (task, stream) = spawn(problem.clone(), self.serial);
                    self.begin(&problem, stream);
                    return task;
                }
                Err(e) => ctx.notify(format!("Cannot optimize: {e}")),
            },
        }
        Task::none()
    }

    /// Apply was pressed: every variable takes the selected (or best) candidate's value, as one undo step.
    fn apply(&mut self, ctx: &mut Ctx) {
        let Some(run) = &self.run else { return };
        let chosen = run.selected_row().map(|r| (r.values.clone(), run.is_best_selected(), r.index)).or_else(|| match &run.end {
            Some(End::Done { best, .. }) => Some((best.clone(), true, 0)),
            _ => None,
        });
        let Some((values, is_best, idx)) = chosen else { return };
        let variables = run.variables.clone();
        ctx.doc.edit("Apply optimization", |r| {
            for (v, &x) in variables.iter().zip(&values) {
                r.set_dim(v.field.part, v.field.dim, x);
            }
            r.apply_formulas();
        });
        if is_best {
            ctx.notify("Applied the best design");
        } else {
            ctx.notify(format!("Applied design #{}", idx + 1));
        }
    }

    /// Whether Apply can currently write a design to the document.
    pub fn can_apply(&self) -> bool {
        !self.running() && self.run.as_ref().is_some_and(|r| r.selected_row().is_some() || matches!(r.end, Some(End::Done { .. })))
    }

    /// A message from the worker of run `serial`.
    pub fn event(&mut self, serial: u64, event: Event, ctx: &mut Ctx) {
        let Some(run) = self.run.as_mut().filter(|r| r.stream.serial() == serial) else { return };
        match event {
            Event::Tick => {}
            Event::Evaluated { index, stage, values, goal, score, feasible, metrics } => {
                run.rows.push(Evaluation { index, stage, values, goal, score, feasible, metrics });
                run.rows.sort_by_key(|r| r.index);
                self.group = Some(score_plot(run));
                if let Some(g) = &self.group {
                    self.plot.set_full(g.x_extent());
                }
            }
            Event::Done { best, reason } => {
                run.elapsed = run.started.elapsed().as_secs_f64();
                run.end = Some(End::Done { best, reason });
                run.stream.abort();
                ctx.notify(format!("Optimization finished: {reason}"));
            }
            Event::Failed(e) => {
                run.elapsed = run.started.elapsed().as_secs_f64();
                ctx.notify(format!("Optimization stopped: {e}"));
                run.end = Some(End::Failed(e));
                run.stream.abort();
            }
        }
        self.blocked = self.blocker();
    }
}

/// Runs the search on its own thread and delivers its events as [`Message::OptEvent`]; a beat sends [`Event::Tick`] every
/// quarter second until the search is over, so the clock on screen moves between evaluations.
fn spawn(problem: Problem, serial: u64) -> (Task<Action<Message>>, worker::StreamHandle) {
    worker::spawn_stream(
        serial,
        Some((BEAT, || Event::Tick)),
        move |cancel, tx| {
            let sender = std::sync::Mutex::new(tx);
            optimize::run(&problem, &cancel, &move |e| {
                let _ = sender.lock().unwrap_or_else(|p| p.into_inner()).unbounded_send(e);
            })
        },
        |serial, event| Action::Own(Message::OptEvent(serial, event)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(index: usize, stage: Stage, apogee: f64, mass: f64, feasible: bool) -> Evaluation {
        let metrics = Metrics {
            margin: if feasible { 1.8 } else { 0.6 },
            mass,
            apogee,
            max_velocity: 200.0,
            max_mach: 0.6,
            rail_exit: 18.0,
            landing_distance: 100.0 + index as f64 * 10.0,
            flutter_margin: Some(2.5),
        };
        Evaluation {
            index,
            stage,
            values: vec![0.05 + index as f64 * 0.01],
            goal: apogee,
            score: if feasible { -apogee } else { 1e5 - apogee },
            feasible,
            metrics: Some(metrics),
        }
    }

    fn dummy_run(rows: Vec<Evaluation>) -> Run {
        let (_task, stream) = worker::spawn_iter(1, Vec::new(), |_, e: Event| e);
        Run {
            stream,
            variables: Vec::new(),
            names: vec![("Fin · Span".into(), Quantity::Length)],
            goal_kind: GoalKind::MaxApogee,
            goal: Goal::MaxApogee,
            constraints: Constraints::default(),
            budget: 50,
            base: vec![0.05],
            rows,
            selected: None,
            started: Instant::now(),
            elapsed: 1.0,
            end: Some(End::Done { best: vec![0.07], reason: "converged" }),
            cancelling: false,
        }
    }

    #[test]
    fn candidate_selection_defaults_to_best_feasible_and_switches_on_select() {
        let mut run = dummy_run(vec![
            eval(0, Stage::Baseline, 900.0, 2.0, true),
            eval(1, Stage::Sweep, 1400.0, 1.5, false), // infeasible higher apogee
            eval(2, Stage::Polish, 1200.0, 1.8, true), // best feasible
            eval(3, Stage::Sweep, 1050.0, 1.6, true),  // lighter feasible on Pareto
        ]);
        assert_eq!(run.best().unwrap().index, 2);
        assert_eq!(run.selected_row().unwrap().index, 2);
        assert!(run.is_best_selected());
        assert_eq!(run.ranked().iter().map(|r| r.index).collect::<Vec<_>>(), vec![2, 3, 0, 1]);
        assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![3, 2]);

        run.selected = Some(3);
        assert_eq!(run.selected_row().unwrap().index, 3);
        assert!(!run.is_best_selected());
        run.selected = None;
        assert_eq!(run.selected_row().unwrap().index, 2);
    }
}
