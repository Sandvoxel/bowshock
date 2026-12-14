//! The Optimize analysis: the state of a search (variables, goal, constraints, the run in progress) and the three columns that show it.
//! It owns its worker like the CFD solve views and bypasses [`bowshock_app_core::aero::compute`]; [`super::optimize`] is the engine.

use std::sync::Arc;
use std::time::Instant;

use bowshock_model::{ConfigId, Dim, FieldRef, FlightDef, FlightId, MotorMount, MotorRef, PartId};
use iced::Task;

use super::optimize::{self, Constraints, Event, Goal, Metrics, Mode, MotorSearch, ParetoAxis, Problem, Robust, Stage, Variable};
use super::Message;
use bowshock_app_core::flight::{first_mount_of, prepare_rocket, MotorChoice as FlightMotorChoice, Spec};
use bowshock_app_core::refs::{dim_name, dim_quantity};
use bowshock_app_core::worker;
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::plot::{PlotGroup, PlotMessage, PlotState};

mod panels;
mod picks;
mod results;

use picks::{default_row, eligible_dims, fitting_motors, part_choices, stock_catalog, stock_choices, StockSize};
pub use picks::{GoalKind, ImpulseFilter, Limit};
use results::score_plot;

/// Seconds between the worker's beats.
const BEAT: std::time::Duration = std::time::Duration::from_millis(250);

/// Which chart the centre panel displays above the ranked table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartMode {
    /// The goal's metric vs liftoff mass scatter + Pareto frontier.
    ParetoMass,
    /// The goal's metric vs landing drift scatter + Pareto frontier.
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

/// The metric the Pareto chart's Y axis plots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum YMetric {
    Apogee,
    Velocity,
    Margin,
    Landing,
    Mass,
}

impl YMetric {
    pub(super) fn quantity(self) -> Quantity {
        match self {
            YMetric::Apogee | YMetric::Landing => Quantity::Altitude,
            YMetric::Velocity => Quantity::Velocity,
            YMetric::Margin => Quantity::Calibers,
            YMetric::Mass => Quantity::Mass,
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            YMetric::Apogee => "Apogee",
            YMetric::Velocity => "Max speed",
            YMetric::Margin => "Static margin",
            YMetric::Landing => "Landing drift",
            YMetric::Mass => "Liftoff mass",
        }
    }
}

/// Which way the Pareto frontier pushes the Y metric.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum YSense {
    Max,
    Min,
    /// The frontier minimises the distance to this value (SI); the chart still plots the metric.
    Target(f64),
}

/// The Pareto chart's Y axis: what it plots and which way the frontier pushes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct YAxis {
    pub metric: YMetric,
    pub sense: YSense,
    /// Whether the metric is the goal's own (read from [`Evaluation::goal`], which robust runs hold at their 90 % quantile) rather than the apogee fallback.
    pub from_goal: bool,
}

impl YAxis {
    /// The design's Y reading, or `None` without metrics.
    pub(super) fn value(self, r: &Evaluation) -> Option<f64> {
        let m = r.metrics?;
        Some(if self.from_goal { r.goal } else { m.apogee })
    }

    /// The frontier's Y value for a row: minimised unless [`Self::maximize`].
    fn frontier_value(self, r: &Evaluation) -> Option<f64> {
        let y = self.value(r)?;
        Some(match self.sense {
            YSense::Target(t) => (y - t).abs(),
            _ => y,
        })
    }

    fn maximize(self) -> bool {
        self.sense == YSense::Max
    }
}

/// Whether the goal's own metric is the chart's X metric, so the Y axis and the table's primary column fall back to apogee.
pub(super) fn duplicates_axis(goal: Goal, axis: ParetoAxis) -> bool {
    matches!((goal, axis), (Goal::MinMass, ParetoAxis::Mass) | (Goal::MinLandingDistance, ParetoAxis::Drift))
}

/// The one rule for the Pareto chart's Y axis: the goal's metric and direction, apogee (maximised) when that metric is already X.
pub(super) fn y_axis(goal: Goal, axis: ParetoAxis) -> YAxis {
    if duplicates_axis(goal, axis) {
        return YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: false };
    }
    match goal {
        Goal::MaxApogee => YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: true },
        Goal::MinApogee => YAxis { metric: YMetric::Apogee, sense: YSense::Min, from_goal: true },
        Goal::TargetApogee(t) => YAxis { metric: YMetric::Apogee, sense: YSense::Target(t), from_goal: true },
        Goal::MaxVelocity => YAxis { metric: YMetric::Velocity, sense: YSense::Max, from_goal: true },
        Goal::MinVelocity => YAxis { metric: YMetric::Velocity, sense: YSense::Min, from_goal: true },
        Goal::TargetMargin(t) => YAxis { metric: YMetric::Margin, sense: YSense::Target(t), from_goal: true },
        Goal::MinLandingDistance => YAxis { metric: YMetric::Landing, sense: YSense::Min, from_goal: true },
        Goal::MinMass => YAxis { metric: YMetric::Mass, sense: YSense::Min, from_goal: true },
    }
}

/// What the search looks for: the one best design, or the trade-offs against an axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchMode {
    Best,
    TradeOff,
}

/// The messages of the Optimize screen.
#[derive(Debug, Clone)]
pub enum Msg {
    Flight(FlightId),
    AddVariable,
    RemoveVariable(usize),
    ToggleVariable(usize, bool),
    Part(usize, PartId),
    Dimension(usize, Dim),
    Min(usize, f64),
    Max(usize, f64),
    CommonSizes(bool),
    OptimizeMotor(bool),
    ImpulseFilter(ImpulseFilter),
    Goal(GoalKind),
    Mode(SearchMode),
    TradeAxis(ParetoAxis),
    Robust(bool),
    Draws(usize),
    Target(f64),
    Enable(Limit, bool),
    Value(Limit, f64),
    Evaluations(usize),
    Select(usize),
    SelectBest,
    Chart(ChartMode),
    Run,
    Cancel,
    Apply,
    Plot(PlotMessage),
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
    pub motor: Option<MotorRef>,
    pub goal: f64,
    pub score: f64,
    pub feasible: bool,
    pub metrics: Option<Metrics>,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq)]
pub enum End {
    Done { reason: &'static str },
    Cancelled,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct InputStamp {
    document: u64,
    revision: u64,
    motors: u64,
}

impl InputStamp {
    fn of(ctx: &Ctx) -> Self {
        Self { document: ctx.load_ticket, revision: ctx.doc.revision(), motors: ctx.physics.motor_revision() }
    }
}

#[derive(PartialEq, Eq)]
struct FlightCheckKey {
    source: InputStamp,
    flight: Option<FlightId>,
    motor_filter: Option<ImpulseFilter>,
}

/// A search in progress or finished, with what it was asked (the left panel may change meanwhile).
pub struct Run {
    stream: worker::StreamHandle,
    source: InputStamp,
    document_title: String,
    flight: FlightId,
    flight_name: String,
    common_sizes: bool,
    motor_filter: Option<ImpulseFilter>,
    variables: Vec<Variable>,
    names: Vec<(String, Quantity)>,
    stock_sizes: Vec<Vec<StockSize>>,
    pub motor_target: Option<(ConfigId, PartId)>,
    pub base_motor: Option<String>,
    goal_kind: GoalKind,
    goal: Goal,
    mode: Mode,
    robust: Option<Robust>,
    constraints: Constraints,
    budget: usize,
    base: Vec<f64>,
    pub rows: Vec<Evaluation>,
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

    /// The run's baseline evaluation, if the worker attempted one.
    pub fn baseline(&self) -> Option<&Evaluation> {
        self.rows.iter().find(|r| r.stage == Stage::Baseline)
    }

    /// The lowest-scoring feasible flown design, if any.
    pub fn best(&self) -> Option<&Evaluation> {
        self.rows.iter().filter(|r| r.feasible && r.metrics.is_some() && r.score.is_finite()).min_by(|a, b| a.score.total_cmp(&b.score))
    }

    /// The selected design, or the best available row for inspection.
    pub fn selected_row(&self) -> Option<&Evaluation> {
        match self.selected {
            Some(idx) => self.rows.iter().find(|r| r.index == idx),
            None => self
                .best()
                .or_else(|| self.rows.iter().filter(|r| r.score.is_finite()).min_by(|a, b| a.score.total_cmp(&b.score)))
                .or_else(|| self.rows.first()),
        }
    }

    /// Whether the right panel is currently showing the best feasible design.
    pub fn is_best_selected(&self) -> bool {
        self.best().is_some_and(|b| self.selected.is_none_or(|id| id == b.index))
    }

    /// All evaluated rows ranked best-first (feasible first, then lowest score).
    pub fn ranked(&self) -> Vec<&Evaluation> {
        let mut list: Vec<&Evaluation> = self.rows.iter().collect();
        list.sort_by(|a, b| b.feasible.cmp(&a.feasible).then_with(|| a.score.total_cmp(&b.score)).then_with(|| a.index.cmp(&b.index)));
        list
    }

    /// Evaluation indices of feasible Pareto-optimal candidates (minimize `axis`, push [`y_axis`] the goal's way), sorted by ascending `axis`.
    pub fn pareto_indices(&self, axis: ParetoAxis) -> Vec<usize> {
        let y = y_axis(self.goal, axis);
        let feasible: Vec<(usize, (f64, f64))> =
            self.rows.iter().filter(|r| r.feasible).filter_map(|r| Some((r.index, (axis.value(&r.metrics?), y.frontier_value(r)?)))).collect();
        let pts: Vec<(f64, f64)> = feasible.iter().map(|&(_, p)| p).collect();
        optimize::pareto_frontier(&pts, true, y.maximize()).into_iter().map(|k| feasible[k].0).collect()
    }

    /// Count of feasible evaluated designs.
    pub fn feasible_count(&self) -> usize {
        self.rows.iter().filter(|r| r.feasible).count()
    }

    /// Stage of the most recent evaluation.
    pub fn stage(&self) -> Option<Stage> {
        self.rows.last().map(|r| r.stage)
    }

    /// Whether this run searches motors.
    pub fn has_motor(&self) -> bool {
        self.motor_target.is_some() || self.rows.iter().any(|r| r.motor.is_some())
    }
}

/// The Optimize screen's state.
pub struct State {
    flight: Option<FlightId>,
    pub variables: Vec<VarRow>,
    pub common_sizes: bool,
    pub optimize_motor: bool,
    pub impulse_filter: ImpulseFilter,
    goal: GoalKind,
    mode: SearchMode,
    trade_axis: ParetoAxis,
    robust: bool,
    robust_draws: usize,
    target_apogee: f64,
    target_margin: f64,
    limits: [(bool, f64); 6],
    pub evaluations: usize,
    pub chart: ChartMode,
    pub run: Option<Run>,
    pub serial: u64,
    seeded: bool,
    flight_check: Option<(FlightCheckKey, Result<(), String>)>,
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
            optimize_motor: false,
            impulse_filter: ImpulseFilter::All,
            goal: GoalKind::MaxApogee,
            mode: SearchMode::Best,
            trade_axis: ParetoAxis::Mass,
            robust: false,
            robust_draws: optimize::ROBUST_DRAWS[0],
            target_apogee: 1000.0,
            target_margin: 1.5,
            limits: Limit::ALL.map(|l| (false, l.default_value())),
            evaluations: optimize::DEFAULT_EVALUATIONS,
            chart: ChartMode::ParetoMass,
            run: None,
            serial: 0,
            seeded: false,
            flight_check: None,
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
            // A search never trades away safety unless asked: the rocket's own stable margin and the flutter check are limits.
            self.limits[Limit::MinMargin as usize] = (true, rocket.stability_bands().stable);
            let checks = ctx.effective_checks();
            if checks.on(bowshock_app_core::checks::Id::Flutter) {
                self.limits[Limit::MinFlutter as usize] = (true, checks.flutter_min());
            }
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
        let stamp = FlightCheckKey { source: InputStamp::of(ctx), flight: self.flight, motor_filter: self.optimize_motor.then_some(self.impulse_filter) };
        if self.flight_check.as_ref().is_none_or(|(key, _)| *key != stamp) {
            let check = self.check_flight(ctx);
            if let Err(why) = &check {
                log::warn!(target: "bowshock::optimize", "flight blocked: {why}");
            }
            self.flight_check = Some((stamp, check));
        }
    }

    fn check_flight(&self, ctx: &Ctx) -> Result<(), String> {
        let mut spec = self.spec(ctx).ok_or_else(|| "The document has no flight".to_string())?;
        let mut rocket = ctx.doc.rocket().clone();
        if self.optimize_motor {
            let (config, mount, choices) = self.motor_candidates(ctx).ok_or("The rocket has no motor mount")?;
            let first = choices.first().ok_or("No fitting motors in the selected class")?;
            rocket.select_configuration(config);
            rocket.set_motor(config, mount.id, Some(first.clone())).map_err(|e| e.to_string())?;
            spec.motor = FlightMotorChoice::Config(config);
        }
        prepare_rocket(rocket, ctx.physics.motors(), &spec).map(|_| ())
    }

    /// Primary mount, target configuration, and fitting candidate motors for the current flight and impulse filter.
    pub(super) fn motor_candidates(&self, ctx: &Ctx) -> Option<(ConfigId, MotorMount, Vec<MotorRef>)> {
        let rocket = ctx.doc.rocket();
        let mount = first_mount_of(rocket)?;
        let config = match self.spec(ctx).map(|s| s.motor) {
            Some(FlightMotorChoice::Config(id)) if rocket.configuration(id).is_some() => id,
            _ => rocket.active_config_id(),
        };
        let choices = fitting_motors(ctx.physics.motors(), &mount, self.impulse_filter);
        Some((config, mount, choices))
    }

    fn flight_def<'a>(&self, ctx: &'a Ctx) -> Option<&'a FlightDef> {
        let flights = ctx.doc.rocket().flights();
        self.flight.and_then(|id| flights.iter().find(|f| f.id == id)).or_else(|| flights.first())
    }

    fn spec(&self, ctx: &Ctx) -> Option<Spec> {
        self.flight_def(ctx).map(Spec::of)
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
    fn blocker(&self) -> Option<&str> {
        if self.running() {
            return Some("A search is running");
        }
        if !self.optimize_motor && !self.variables.iter().any(|v| v.enabled) {
            return Some("Enable at least one variable or Optimize motor");
        }
        if self.variables.iter().filter(|v| v.enabled).count() > optimize::MAX_VARIABLES {
            return Some("Too many active variables");
        }
        for (i, v) in self.variables.iter().enumerate().filter(|(_, v)| v.enabled) {
            if !(v.min.is_finite() && v.max.is_finite() && v.min < v.max) {
                return Some("Each variable needs a minimum below its maximum");
            }
            if self.variables[..i].iter().any(|w| w.enabled && (w.part, w.dim) == (v.part, v.dim)) {
                return Some("Two variables move the same dimension");
            }
        }
        self.flight_check.as_ref().and_then(|(_, check)| check.as_ref().err().map(String::as_str))
    }

    /// The search mode the controls ask for.
    fn search_mode(&self) -> Mode {
        match self.mode {
            SearchMode::Best => Mode::Best,
            SearchMode::TradeOff => Mode::TradeOff(self.trade_axis),
        }
    }

    /// The dispersed-flight scoring the controls ask for, if on.
    fn robust_setting(&self) -> Option<Robust> {
        self.robust.then(|| Robust { draws: self.robust_draws, sigma: bowshock_app_core::aero::dispersion() })
    }

    /// Checks that a run may begin and returns the problem to search. `Err` is why not.
    pub fn prepare(&mut self, ctx: &Ctx) -> Result<Problem, String> {
        self.sync(ctx);
        if let Some(why) = self.blocker() {
            return Err(why.to_string());
        }
        let spec = self.spec(ctx).ok_or("The document has no flight")?;
        let rocket = ctx.doc.rocket().clone();
        let motor_search = if self.optimize_motor {
            let (config, mount, choices) = self.motor_candidates(ctx).ok_or("The rocket has no motor mount")?;
            Some(MotorSearch { config, mount: mount.id, choices })
        } else {
            None
        };
        let problem = Problem {
            variables: self.variables_list(&rocket),
            motor_search,
            goal: self.goal(),
            constraints: self.constraints(),
            max_evaluations: self.evaluations,
            mode: self.search_mode(),
            robust: self.robust_setting(),
            motors: Arc::new(ctx.physics.motors().clone()),
            spec,
            rocket,
        };
        optimize::check(&problem)?;
        self.serial += 1;
        Ok(problem)
    }

    /// Records the run of `problem` that `stream` (of serial `self.serial`) delivers.
    pub fn begin(&mut self, problem: &Problem, stream: worker::StreamHandle, ctx: &Ctx) {
        let base = problem.variables.iter().map(|v| problem.rocket.dim(v.field.part, v.field.dim).unwrap_or(v.min)).collect();
        let names: Vec<(String, Quantity)> = problem
            .variables
            .iter()
            .map(|v| {
                let FieldRef { part, dim } = v.field;
                let name = problem.rocket.kind_of(part).map(|p| p.name().to_string()).unwrap_or_default();
                (format!("{name} · {}", dim_name(&problem.rocket, part, dim)), dim_quantity(dim))
            })
            .collect();
        let stock_sizes = problem.variables.iter().map(|v| stock_catalog(&problem.rocket, v.field.part, v.field.dim)).collect();
        let flight = self.flight_def(ctx).expect("a prepared optimization has a flight");
        let motor_target = problem.motor_search.as_ref().map(|ms| (ms.config, ms.mount));
        let base_motor = problem.motor_search.as_ref().and_then(|ms| match &problem.spec.motor {
            FlightMotorChoice::Motor(m) => Some(m.designation.clone()),
            _ => problem.rocket.configuration(ms.config).and_then(|c| c.slot(ms.mount)).and_then(|s| s.motor.as_ref()).map(|m| m.designation.clone()),
        });
        let budget = problem.max_evaluations.clamp(*optimize::EVALUATIONS.start(), *optimize::EVALUATIONS.end());
        if log::log_enabled!(target: "bowshock::analyze", log::Level::Info) {
            let var_names: Vec<&str> = names.iter().map(|(n, _)| n.as_str()).collect();
            let motor_count = problem.motor_search.as_ref().map_or(0, |ms| ms.choices.len());
            log::info!(
                target: "bowshock::analyze",
                "optimize start flight={:?} goal={:?} mode={:?} draws={} vars={}[{}] motors={motor_count} budget={budget} constraints={}",
                flight.name,
                problem.goal,
                problem.mode,
                problem.robust.map_or(0, |r| r.draws),
                var_names.len(),
                var_names.join(","),
                fmt_constraints(&problem.constraints)
            );
        }
        self.run = Some(Run {
            stream,
            source: InputStamp::of(ctx),
            document_title: ctx.doc.title(),
            flight: flight.id,
            flight_name: flight.name.clone(),
            common_sizes: self.common_sizes,
            motor_filter: self.optimize_motor.then_some(self.impulse_filter),
            variables: problem.variables.clone(),
            names,
            stock_sizes,
            motor_target,
            base_motor,
            goal_kind: self.goal,
            goal: problem.goal,
            mode: problem.mode,
            robust: problem.robust,
            constraints: problem.constraints,
            budget,
            base,
            rows: Vec::new(),
            selected: None,
            started: Instant::now(),
            elapsed: 0.0,
            end: None,
            cancelling: false,
        });
        if let Mode::TradeOff(axis) = problem.mode {
            self.chart = match axis {
                ParetoAxis::Mass => ChartMode::ParetoMass,
                ParetoAxis::Drift => ChartMode::ParetoDrift,
            };
        }
        self.plot = PlotState::new((0.0, 1.0));
        self.group = None;
    }

    /// Handles one of the screen's messages.
    pub fn update(&mut self, msg: Msg, ctx: &mut Ctx) -> Task<Action<Message>> {
        self.sync(ctx);
        let task = self.apply_message(msg, ctx);
        self.sync(ctx);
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
            Msg::OptimizeMotor(on) => {
                self.optimize_motor = on;
                self.flight_check = None;
            }
            Msg::ImpulseFilter(f) => {
                self.impulse_filter = f;
                self.flight_check = None;
            }
            Msg::Goal(g) => self.goal = g,
            Msg::Mode(m) => self.mode = m,
            Msg::TradeAxis(a) => self.trade_axis = a,
            Msg::Robust(on) => self.robust = on,
            Msg::Draws(n) => self.robust_draws = n,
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
                    self.begin(&problem, stream, ctx);
                    return task;
                }
                Err(why) => {
                    log::warn!(target: "bowshock::optimize", "run blocked: {why}");
                    ctx.notify(format!("Cannot optimize: {why}"));
                }
            },
        }
        Task::none()
    }

    /// Apply was pressed: selected (or best) geometry and motor are written in one undo step.
    fn apply(&mut self, ctx: &mut Ctx) {
        let (run, chosen) = match self.applicable(ctx) {
            Ok(candidate) => candidate,
            Err(why) => {
                ctx.notify(why);
                return;
            }
        };
        let mut edited = ctx.doc.rocket().clone();
        if let (Some((config, mount)), Some(mref)) = (run.motor_target, &chosen.motor) {
            let Some(motor) = bowshock_sim::from_model::find_motor(ctx.physics.motors(), mref) else {
                ctx.notify("The candidate motor is no longer available");
                return;
            };
            let was_empty = edited.configuration(config).and_then(|c| c.slot(mount)).is_none_or(|s| s.motor.is_none() && s.delay == 0.0);
            if let Err(e) = edited.set_motor(config, mount, Some(mref.clone())).and_then(|()| {
                if was_empty {
                    let delay = motor.delays.iter().copied().reduce(f64::max).unwrap_or(f64::INFINITY);
                    edited.set_motor_delay(config, mount, delay)
                } else {
                    Ok(())
                }
            }) {
                ctx.notify(format!("Cannot apply the candidate motor: {e}"));
                return;
            }
        }
        for (v, &x) in run.variables.iter().zip(&chosen.values) {
            if edited.set_dim(v.field.part, v.field.dim, x).is_none() {
                ctx.notify(format!("Cannot apply candidate dimension: {}", dim_name(&edited, v.field.part, v.field.dim)));
                return;
            }
        }
        edited.apply_formulas();
        if run.variables.iter().zip(&chosen.values).any(|(v, &x)| edited.dim(v.field.part, v.field.dim).is_none_or(|actual| !same_value(actual, x))) {
            ctx.notify("The candidate dimensions could not be reproduced; no changes applied");
            return;
        }
        let design = chosen.index + 1;
        let revision = ctx.doc.revision();
        if &edited != ctx.doc.rocket() {
            ctx.doc.edit("Apply optimization", |r| *r = edited);
        }
        if ctx.doc.revision() == revision {
            ctx.notify(format!("Design #{design} already matches the document; no changes applied"));
        } else {
            ctx.notify(format!("Applied design #{design}"));
        }
    }

    fn stale_reason(&self, run: &Run, ctx: &Ctx) -> Option<&'static str> {
        let now = InputStamp::of(ctx);
        if now.document != run.source.document {
            return Some("These results belong to a different document");
        }
        if now.revision != run.source.revision {
            return Some("The document changed; run the search again");
        }
        if now.motors != run.source.motors {
            return Some("The motor catalogue changed; run the search again");
        }
        let same_variables = self
            .variables
            .iter()
            .filter(|v| v.enabled)
            .map(|v| (v.part, v.dim, v.min, v.max))
            .eq(run.variables.iter().map(|v| (v.field.part, v.field.dim, v.min, v.max)));
        if self.flight_def(ctx).is_none_or(|f| f.id != run.flight)
            || self.goal() != run.goal
            || self.search_mode() != run.mode
            || self.robust_setting() != run.robust
            || self.constraints() != run.constraints
            || self.evaluations.clamp(*optimize::EVALUATIONS.start(), *optimize::EVALUATIONS.end()) != run.budget
            || self.common_sizes != run.common_sizes
            || self.optimize_motor.then_some(self.impulse_filter) != run.motor_filter
            || !same_variables
        {
            return Some("The search setup changed; run the search again");
        }
        None
    }

    fn applicable(&self, ctx: &Ctx) -> Result<(&Run, &Evaluation), &'static str> {
        let run = self.run.as_ref().ok_or("Run a search first")?;
        match run.end {
            None if run.cancelling => return Err("The search is cancelling"),
            None => return Err("Wait for the search to finish"),
            Some(End::Cancelled) => return Err("A cancelled search cannot be applied"),
            Some(End::Failed(_)) => return Err("A failed search cannot be applied"),
            Some(End::Done { .. }) => {}
        }
        if let Some(why) = self.stale_reason(run, ctx) {
            return Err(why);
        }
        if ctx.doc.dragging() {
            return Err("Finish the active edit first");
        }
        let row = run.selected_row().ok_or("No candidate to apply")?;
        if row.metrics.is_none() || !row.score.is_finite() {
            return Err("The selected design failed to fly");
        }
        if !row.feasible {
            return Err(if run.best().is_none() { "No feasible design found" } else { "The selected design is infeasible" });
        }
        if row.values.len() != run.variables.len()
            || row.values.iter().any(|v| !v.is_finite())
            || row.motor.is_some() != run.motor_target.is_some()
            || (row.values.is_empty() && row.motor.is_none())
        {
            return Err("The selected design has no complete set of changes");
        }
        Ok((run, row))
    }

    /// A message from the worker of run `serial`.
    pub fn event(&mut self, serial: u64, event: Event, ctx: &mut Ctx) {
        let Some(run) = self.run.as_mut().filter(|r| r.running() && r.stream.serial() == serial) else { return };
        let end = match event {
            Event::Tick => return,
            Event::Evaluated { index, stage, values, motor, goal, score, feasible, metrics } => {
                run.rows.push(Evaluation { index, stage, values, motor, goal, score, feasible, metrics });
                run.rows.sort_by_key(|r| r.index);
                if run.rows.iter().any(|r| r.score.is_finite()) {
                    let group = score_plot(run);
                    self.plot.set_full(group.x_extent());
                    self.group = Some(group);
                }
                return;
            }
            Event::Done { reason, .. } if run.cancelling || reason == "cancelled" => End::Cancelled,
            Event::Done { reason, .. } => End::Done { reason },
            Event::Failed(e) => End::Failed(e),
        };
        run.elapsed = run.started.elapsed().as_secs_f64();
        let feasible = run.feasible_count();
        let pareto = run.pareto_indices(self.chart.pareto_axis()).len();
        let delta = fmt_goal_delta(run.baseline().map(|b| b.goal), run.best().map(|b| b.goal));
        let motor = run.best().and_then(|b| b.motor.as_ref()).map_or("none", |m| m.designation.as_str());
        let reason = match &end {
            End::Done { reason } => *reason,
            End::Cancelled => "cancelled",
            End::Failed(e) => e.as_str(),
        };
        if matches!(&end, End::Failed(_)) || (matches!(&end, End::Done { .. }) && feasible == 0) {
            log::warn!(target: "bowshock::analyze", "optimize done flight={:?} reason={reason:?} evals={} feasible={feasible} pareto={pareto} goal={delta} motor={motor} dt_s={:.2}", run.flight_name, run.rows.len(), run.elapsed);
        } else {
            log::info!(target: "bowshock::analyze", "optimize done flight={:?} reason={reason:?} evals={} feasible={feasible} pareto={pareto} goal={delta} motor={motor} dt_s={:.2}", run.flight_name, run.rows.len(), run.elapsed);
        }
        ctx.notify(match &end {
            End::Done { .. } if run.rows.is_empty() => "Optimization finished: no candidates evaluated".to_string(),
            End::Done { .. } if run.best().is_none() => "Optimization finished: no feasible design found".to_string(),
            End::Done { reason } => format!("Optimization finished: {reason}"),
            End::Cancelled => "Optimization cancelled".to_string(),
            End::Failed(e) => format!("Optimization failed: {e}"),
        });
        run.end = Some(end);
        run.cancelling = false;
        run.stream.abort();
    }
}

fn same_value(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().min(b.abs()).max(1.0)
}

fn fmt_constraints(c: &Constraints) -> String {
    let mut parts = Vec::new();
    if let Some(v) = c.min_margin {
        parts.push(format!("min_margin={v:.2}"));
    }
    if let Some(v) = c.max_margin {
        parts.push(format!("max_margin={v:.2}"));
    }
    if let Some(v) = c.min_rail_exit {
        parts.push(format!("min_rail={v:.1}"));
    }
    if let Some(v) = c.max_mach {
        parts.push(format!("max_mach={v:.2}"));
    }
    if let Some(v) = c.min_flutter_margin {
        parts.push(format!("min_flutter={v:.2}"));
    }
    if let Some(v) = c.max_apogee {
        parts.push(format!("max_apogee={v:.0}"));
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(",")
    }
}

fn fmt_goal_delta(base: Option<f64>, best: Option<f64>) -> String {
    match (base.filter(|x| x.is_finite()), best.filter(|x| x.is_finite())) {
        (Some(a), Some(b)) => format!("{a:.2}->{b:.2}({:+.2})", b - a),
        (None, Some(b)) => format!("none->{b:.2}"),
        (Some(a), None) => format!("{a:.2}->none"),
        (None, None) => "none".to_string(),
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
            motor: None,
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
            source: InputStamp { document: 0, revision: 0, motors: 0 },
            document_title: "Test rocket".into(),
            flight: 0,
            flight_name: "Test flight".into(),
            common_sizes: false,
            motor_filter: None,
            variables: Vec::new(),
            names: vec![("Fin · Span".into(), Quantity::Length)],
            stock_sizes: Vec::new(),
            motor_target: None,
            base_motor: None,
            goal_kind: GoalKind::MaxApogee,
            goal: Goal::MaxApogee,
            mode: Mode::Best,
            robust: None,
            constraints: Constraints::default(),
            budget: 50,
            base: vec![0.05],
            rows,
            selected: None,
            started: Instant::now(),
            elapsed: 1.0,
            end: Some(End::Done { reason: "converged" }),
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
        assert_eq!(y_axis(Goal::MaxApogee, ParetoAxis::Mass), YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: true });

        run.selected = Some(3);
        assert_eq!(run.selected_row().unwrap().index, 3);
        assert!(!run.is_best_selected());
        run.selected = None;
        assert_eq!(run.selected_row().unwrap().index, 2);
    }

    #[test]
    fn y_axis_follows_the_goal_and_falls_back_to_apogee_on_the_same_x_metric() {
        assert_eq!(y_axis(Goal::MaxVelocity, ParetoAxis::Mass), YAxis { metric: YMetric::Velocity, sense: YSense::Max, from_goal: true });
        assert_eq!(y_axis(Goal::MinLandingDistance, ParetoAxis::Mass), YAxis { metric: YMetric::Landing, sense: YSense::Min, from_goal: true });
        assert_eq!(y_axis(Goal::TargetMargin(2.0), ParetoAxis::Drift), YAxis { metric: YMetric::Margin, sense: YSense::Target(2.0), from_goal: true });
        assert_eq!(y_axis(Goal::MinMass, ParetoAxis::Mass), YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: false });
        assert_eq!(y_axis(Goal::MinMass, ParetoAxis::Drift), YAxis { metric: YMetric::Mass, sense: YSense::Min, from_goal: true });
        assert_eq!(y_axis(Goal::MinLandingDistance, ParetoAxis::Drift), YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: false });
    }

    #[test]
    fn frontier_maximises_velocity_for_max_velocity() {
        let mut rows = vec![eval(0, Stage::Sweep, 900.0, 1.0, true), eval(1, Stage::Sweep, 900.0, 2.0, true), eval(2, Stage::Sweep, 900.0, 3.0, true)];
        for (r, v) in rows.iter_mut().zip([150.0, 250.0, 200.0]) {
            r.metrics.as_mut().unwrap().max_velocity = v;
            r.goal = v;
        }
        let mut run = dummy_run(rows);
        run.goal = Goal::MaxVelocity;
        assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![0, 1]);
    }

    #[test]
    fn min_mass_with_the_mass_axis_builds_its_frontier_on_apogee() {
        let mut run =
            dummy_run(vec![eval(0, Stage::Sweep, 900.0, 1.0, true), eval(1, Stage::Sweep, 800.0, 2.0, true), eval(2, Stage::Sweep, 1000.0, 3.0, true)]);
        run.goal = Goal::MinMass;
        assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![0, 2]);
    }

    #[test]
    fn target_apogee_frontier_is_built_on_the_deviation() {
        // At the same mass the design at the target beats the higher one.
        let mut run = dummy_run(vec![
            eval(0, Stage::Sweep, 1000.0, 2.0, true),
            eval(1, Stage::Sweep, 1300.0, 2.0, true),
            eval(2, Stage::Sweep, 1500.0, 1.0, true),
            eval(3, Stage::Sweep, 1100.0, 3.0, true),
        ]);
        run.goal = Goal::TargetApogee(1000.0);
        // 1 (300 over) and 3 (100 over, heavier) are dominated by 0; 2 is the lightest.
        assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![2, 0]);
    }
}
