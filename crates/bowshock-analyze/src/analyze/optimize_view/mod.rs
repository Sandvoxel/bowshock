//! The Optimize analysis: the state of a search (variables, goal, constraints, the run in progress) and the three columns that show it.
//! It owns its worker like the CFD solve views and bypasses [`bowshock_app_core::aero::compute`]; [`super::optimize`] is the engine.

use std::sync::Arc;
use std::time::Instant;

use bowshock_model::{ConfigId, Dim, FieldRef, FlightId, MotorMount, MotorRef, PartId};
use iced::Task;

use super::optimize::{self, Constraints, Event, Goal, Metrics, MotorSearch, ParetoAxis, Problem, Stage, Variable};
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

use picks::{default_row, eligible_dims, fitting_motors, part_choices, stock_choices};
pub use picks::{GoalKind, ImpulseFilter, Limit};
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
    Done { best: Vec<f64>, best_motor: Option<MotorRef>, reason: &'static str },
    Failed(String),
}

/// A search in progress or finished, with what it was asked (the left panel may change meanwhile).
pub struct Run {
    stream: worker::StreamHandle,
    variables: Vec<Variable>,
    names: Vec<(String, Quantity)>,
    pub motor_target: Option<(ConfigId, PartId)>,
    pub base_motor: Option<String>,
    goal_kind: GoalKind,
    goal: Goal,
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
    target_apogee: f64,
    target_margin: f64,
    limits: [(bool, f64); 6],
    pub evaluations: usize,
    pub chart: ChartMode,
    pub run: Option<Run>,
    pub serial: u64,
    seeded: bool,
    flight_check: Option<(u64, Option<FlightId>, bool, ImpulseFilter, Result<(), String>)>,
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
            optimize_motor: false,
            impulse_filter: ImpulseFilter::All,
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
        let stamp = (ctx.doc.revision(), self.flight, self.optimize_motor, self.impulse_filter);
        if self.flight_check.as_ref().map(|c| (c.0, c.1, c.2, c.3)) != Some(stamp) {
            let check = self.check_flight(ctx);
            self.flight_check = Some((stamp.0, stamp.1, stamp.2, stamp.3, check));
        }
    }

    fn check_flight(&self, ctx: &Ctx) -> Result<(), String> {
        let mut spec = self.spec(ctx).ok_or_else(|| "The document has no flight".to_string())?;
        let mut rocket = ctx.doc.rocket().clone();
        if self.optimize_motor {
            let (config, _mount, choices) = self.motor_candidates(ctx).ok_or_else(|| "The rocket has no motor mount".to_string())?;
            let first = choices.first().ok_or_else(|| "No fitting motors in the selected class".to_string())?;
            let mount = first_mount_of(&rocket).unwrap().id;
            rocket.select_configuration(config);
            let _ = rocket.set_motor(config, mount, Some(first.clone()));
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
        if active.is_empty() && !self.optimize_motor {
            return Some("Enable at least one variable or Optimize motor".to_string());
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
            Some((_, _, _, _, Err(e))) => Some(e.clone()),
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
        let motor_target = problem.motor_search.as_ref().map(|ms| (ms.config, ms.mount));
        let base_motor = problem.motor_search.as_ref().and_then(|ms| match &problem.spec.motor {
            FlightMotorChoice::Motor(m) => Some(m.designation.clone()),
            _ => problem.rocket.configuration(ms.config).and_then(|c| c.slot(ms.mount)).and_then(|s| s.motor.as_ref()).map(|m| m.designation.clone()),
        });
        self.run = Some(Run {
            stream,
            variables: problem.variables.clone(),
            names,
            motor_target,
            base_motor,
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
            Msg::OptimizeMotor(on) => {
                self.optimize_motor = on;
                self.flight_check = None;
            }
            Msg::ImpulseFilter(f) => {
                self.impulse_filter = f;
                self.flight_check = None;
            }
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

    /// Apply was pressed: selected (or best) geometry and motor are written in one undo step.
    fn apply(&mut self, ctx: &mut Ctx) {
        let Some(run) = &self.run else { return };
        let chosen = run.selected_row().map(|r| (r.values.clone(), r.motor.clone(), run.is_best_selected(), r.index)).or_else(|| match &run.end {
            Some(End::Done { best, best_motor, .. }) => Some((best.clone(), best_motor.clone(), true, 0)),
            _ => None,
        });
        let Some((values, motor, is_best, idx)) = chosen else { return };
        let variables = run.variables.clone();
        let motor_target = run.motor_target;
        let fallback_delay = motor.as_ref().and_then(|mref| {
            bowshock_sim::from_model::find_motor(ctx.physics.motors(), mref)
                .and_then(|m| m.delays.iter().copied().fold(None::<f64>, |a, d| Some(a.map_or(d, |x| x.max(d)))))
        });
        ctx.doc.edit("Apply optimization", |r| {
            for (v, &x) in variables.iter().zip(&values) {
                r.set_dim(v.field.part, v.field.dim, x);
            }
            if let (Some((config, mount)), Some(mref)) = (motor_target, motor) {
                let was_empty = r.configuration(config).and_then(|c| c.slot(mount)).is_none_or(|s| s.motor.is_none() && s.delay == 0.0);
                let _ = r.set_motor(config, mount, Some(mref));
                if was_empty {
                    let _ = r.set_motor_delay(config, mount, fallback_delay.unwrap_or(f64::INFINITY));
                }
            }
            r.apply_formulas();
        });
        ctx.notify(if is_best { "Applied the best design".to_string() } else { format!("Applied design #{}", idx + 1) });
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
            Event::Evaluated { index, stage, values, motor, goal, score, feasible, metrics } => {
                run.rows.push(Evaluation { index, stage, values, motor, goal, score, feasible, metrics });
                run.rows.sort_by_key(|r| r.index);
                self.group = Some(score_plot(run));
                if let Some(g) = &self.group {
                    self.plot.set_full(g.x_extent());
                }
            }
            Event::Done { best, best_motor, reason } => {
                run.elapsed = run.started.elapsed().as_secs_f64();
                run.end = Some(End::Done { best, best_motor, reason });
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
            variables: Vec::new(),
            names: vec![("Fin · Span".into(), Quantity::Length)],
            motor_target: None,
            base_motor: None,
            goal_kind: GoalKind::MaxApogee,
            goal: Goal::MaxApogee,
            constraints: Constraints::default(),
            budget: 50,
            base: vec![0.05],
            rows,
            selected: None,
            started: Instant::now(),
            elapsed: 1.0,
            end: Some(End::Done { best: vec![0.07], best_motor: None, reason: "converged" }),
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
