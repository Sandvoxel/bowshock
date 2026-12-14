//! Active/finished optimization run state and Pareto chart axis rules.

use std::time::Instant;

use bowshock_model::{ConfigId, FlightId, MotorRef, NoseShape, PartId};

use super::picks::{GoalKind, ImpulseFilter, StockSize};
use crate::analyze::optimize::{self, Constraints, Goal, Metrics, Mode, ParetoAxis, Robust, Stage, Variable};
use bowshock_app_core::{worker, Ctx};
use bowshock_ui::units::Quantity;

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

/// One flown design as the table keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluation {
    pub index: usize,
    pub stage: Stage,
    pub values: Vec<f64>,
    pub motor: Option<MotorRef>,
    pub nose_shape: Option<(PartId, NoseShape)>,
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
pub(super) struct InputStamp {
    pub(super) document: u64,
    pub(super) revision: u64,
    pub(super) motors: u64,
}

impl InputStamp {
    pub(super) fn of(ctx: &Ctx) -> Self {
        Self { document: ctx.load_ticket, revision: ctx.doc.revision(), motors: ctx.physics.motor_revision() }
    }
}

#[derive(PartialEq, Eq)]
pub(super) struct FlightCheckKey {
    pub(super) source: InputStamp,
    pub(super) flight: Option<FlightId>,
    pub(super) motor_filter: Option<ImpulseFilter>,
}

/// A search in progress or finished, with what it was asked (the left panel may change meanwhile).
pub struct Run {
    pub(super) stream: worker::StreamHandle,
    pub(super) source: InputStamp,
    pub(super) document_title: String,
    pub(super) flight: FlightId,
    pub(super) flight_name: String,
    pub(super) common_sizes: bool,
    pub(super) motor_filter: Option<ImpulseFilter>,
    pub(super) nose_shapes: Option<[bool; NoseShape::LIST.len()]>,
    pub(super) variables: Vec<Variable>,
    pub(super) names: Vec<(String, Quantity)>,
    pub(super) stock_sizes: Vec<Vec<StockSize>>,
    pub motor_target: Option<(ConfigId, PartId)>,
    pub base_motor: Option<String>,
    pub nose_target: Option<PartId>,
    pub base_nose_shape: Option<NoseShape>,
    pub(super) goal_kind: GoalKind,
    pub(super) goal: Goal,
    pub(super) mode: Mode,
    pub(super) robust: Option<Robust>,
    pub(super) constraints: Constraints,
    pub(super) budget: usize,
    pub(super) base: Vec<f64>,
    pub rows: Vec<Evaluation>,
    pub selected: Option<usize>,
    pub(super) started: Instant,
    pub(super) elapsed: f64,
    pub end: Option<End>,
    pub(super) cancelling: bool,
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

    /// Whether this run searches nose cone shapes.
    pub fn has_nose_shape(&self) -> bool {
        self.nose_target.is_some() || self.rows.iter().any(|r| r.nose_shape.is_some())
    }
}

pub(super) fn same_value(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * a.abs().min(b.abs()).max(1.0)
}

pub(super) fn fmt_constraints(c: &Constraints) -> String {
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

pub(super) fn fmt_goal_delta(base: Option<f64>, best: Option<f64>) -> String {
    match (base.filter(|x| x.is_finite()), best.filter(|x| x.is_finite())) {
        (Some(a), Some(b)) => format!("{a:.2}->{b:.2}({:+.2})", b - a),
        (None, Some(b)) => format!("none->{b:.2}"),
        (Some(a), None) => format!("{a:.2}->none"),
        (None, None) => "none".to_string(),
    }
}
