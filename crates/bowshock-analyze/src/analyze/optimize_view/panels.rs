//! The Optimize screen's three columns.

use iced::widget::{column, container, row, text, Space};
use iced::{alignment, Element, Fill, Length, Widget};

use super::picks::{eligible_dims, part_choices, DimChoice, FlightChoice, PartChoice};
use super::results::table;
use super::{End, GoalKind, Limit, Msg, Run, State};
use crate::analyze::optimize::{Goal, Metrics};
use crate::analyze::readout::{Row as ReadoutRow, Section, Tag};
use crate::analyze::Message;
use bowshock_app_core::refs::{dim_name, dim_quantity};
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::field::{checkbox, select};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::plot::PlotView;
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the label column of the left panel's rows.
const LABEL_W: f32 = 70.0;

impl State {
    /// The left panel's controls (below the analyses list).
    pub fn left<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let units = &ctx.units;
        let head = |s: &'a str| -> Element<'a, Message> { container(ui::label(s)).padding([SPACE_2, 0.0]).boxed() };
        let opt = |m: Msg| Message::Optimize(m);

        let flights: Vec<FlightChoice> = rocket.flights().iter().map(|f| FlightChoice { id: f.id, name: f.name.clone() }).collect();
        let chosen = flights.iter().find(|f| Some(f.id) == self.flight).cloned();
        let flight = select(flights, chosen, move |c: FlightChoice| Message::Optimize(Msg::Flight(c.id)));

        let parts = part_choices(rocket);
        let mut variables: Vec<Element<'a, Message>> = Vec::new();
        for (i, v) in self.variables.iter().enumerate() {
            let part = parts.iter().find(|c| c.id == v.part).cloned();
            let dims: Vec<DimChoice> = eligible_dims(rocket, v.part).into_iter().map(|d| DimChoice { dim: d, label: dim_name(rocket, v.part, d) }).collect();
            let dim = dims.iter().find(|c| c.dim == v.dim).cloned();
            let q = dim_quantity(v.dim);
            variables.push(
                column![
                    row![
                        select(parts.clone(), part, move |c: PartChoice| Message::Optimize(Msg::Part(i, c.id))),
                        Element::from(bowshock_ui::widgets::button::icon_button(Mark::Close, "Remove variable").on_press(opt(Msg::RemoveVariable(i))))
                    ]
                    .spacing(SPACE_1)
                    .align_y(iced::Center),
                    select(dims, dim, move |c: DimChoice| Message::Optimize(Msg::Dimension(i, c.dim))),
                    row![
                        unit_input("Min", v.min, q, units).label_width(LABEL_W / 2.0).on_commit(move |x| Message::Optimize(Msg::Min(i, x))),
                        unit_input("Max", v.max, q, units).label_width(LABEL_W / 2.0).on_commit(move |x| Message::Optimize(Msg::Max(i, x))),
                    ]
                    .spacing(SPACE_2),
                ]
                .spacing(SPACE_1)
                .boxed(),
            );
        }
        let mut add = push("Add variable", Weight::Secondary).small().icon(Mark::Plus);
        add = if self.variables.len() < crate::analyze::optimize::MAX_VARIABLES {
            add.on_press(opt(Msg::AddVariable))
        } else {
            add.disabled("At most four variables")
        };
        variables.push(add.into());

        let goals = select(GoalKind::ALL.to_vec(), Some(self.goal), move |g| Message::Optimize(Msg::Goal(g)));
        let mut goal_rows: Vec<Element<'a, Message>> = vec![goals];
        if let Some((label, q)) = self.goal.target() {
            let value = if self.goal == GoalKind::TargetApogee { self.target_apogee } else { self.target_margin };
            goal_rows.push(unit_input(label, value, q, units).label_width(LABEL_W).on_commit(move |x| Message::Optimize(Msg::Target(x))).into());
        }

        let mut limits: Vec<Element<'a, Message>> = Vec::new();
        for l in Limit::ALL {
            let (on, value) = self.limits[l as usize];
            let toggle = checkbox(l.name(), on, move |b| Message::Optimize(Msg::Enable(l, b)));
            limits.push(if on {
                column![toggle, unit_input("", value, l.quantity(), units).label_width(0.0).on_commit(move |x| Message::Optimize(Msg::Value(l, x)))]
                    .spacing(SPACE_1)
                    .boxed()
            } else {
                toggle
            });
        }

        let evaluations = unit_input("Evaluations", self.evaluations as f64, Quantity::Count, units)
            .label_width(LABEL_W + 14.0)
            .on_commit(|x| Message::Optimize(Msg::Evaluations(x.round().max(0.0) as usize)));

        let running = self.running();
        let mut run = push("Run", Weight::Primary);
        run = match &self.blocked {
            None => run.on_press(opt(Msg::Run)),
            Some(why) => run.disabled(why.as_str()),
        };
        let mut cancel = push(if self.run.as_ref().is_some_and(|r| r.cancelling) { "Cancelling…" } else { "Cancel" }, Weight::Secondary);
        cancel = if running && !self.run.as_ref().is_some_and(|r| r.cancelling) {
            cancel.on_press(opt(Msg::Cancel))
        } else {
            cancel.disabled("No search is running")
        };
        let mut apply = push("Apply best", Weight::Secondary);
        apply = if matches!(self.run.as_ref().and_then(|r| r.end.as_ref()), Some(End::Done { .. })) {
            apply.on_press(opt(Msg::Apply))
        } else {
            apply.disabled("Run a search first")
        };
        let (run, cancel, apply): (Element<'a, Message>, Element<'a, Message>, Element<'a, Message>) = (run.into(), cancel.into(), apply.into());

        container(
            column![
                row![run, cancel, apply].spacing(SPACE_2),
                head("FLIGHT"),
                flight,
                head("VARIABLES"),
                column(variables).spacing(SPACE_2),
                head("GOAL"),
                column(goal_rows).spacing(SPACE_1),
                head("CONSTRAINTS"),
                column(limits).spacing(SPACE_1),
                Space::new().height(SPACE_1),
                evaluations,
            ]
            .spacing(SPACE_1),
        )
        .padding([0.0, SPACE_3])
        .boxed()
    }

    /// The centre column: the score plot and the table of designs.
    pub fn centre<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(run) = &self.run else {
            let message = self.blocker().map_or_else(|| "Choose the variables and a goal, then Run.".to_string(), |why| format!("Cannot run yet: {why}."));
            return container(text(message).size(TEXT_BODY).style(theme::muted)).center(Fill).boxed();
        };
        let elapsed = if run.running() { run.started.elapsed().as_secs_f64() } else { run.elapsed };
        let status = match &run.end {
            None => format!("OPTIMIZING · {} of {} evaluations · {elapsed:.0} s", run.rows.len(), run.budget),
            Some(End::Done { reason, .. }) => format!("DONE · {reason} · {} evaluations · {elapsed:.0} s", run.rows.len()),
            Some(End::Failed(e)) => format!("STOPPED · {e}"),
        };
        let mut header: Vec<Element<'a, Message>> = vec![ui::label(status)];
        if run.running() {
            header.push(bowshock_ui::widgets::spinner::spinner(14.0));
        }
        let top = container(row(header).spacing(SPACE_2).align_y(alignment::Vertical::Center)).padding([SPACE_2, SPACE_3]);
        let plot: Element<'a, Message> = match &self.group {
            Some(group) => container(PlotView::new(group, &self.plot).element().map(|m| Message::Optimize(Msg::Plot(m))))
                .width(Fill)
                .height(Length::FillPortion(2))
                .boxed(),
            None => container(Space::new()).height(Length::FillPortion(2)).boxed(),
        };
        column![top, plot, container(table(run, ctx.units)).height(Length::FillPortion(3)).padding([0.0, SPACE_3])].height(Fill).boxed()
    }

    /// The right panel's sections: the best design against the current one, the goal, the constraints and why it stopped.
    pub fn readout(&self, ctx: &Ctx) -> Vec<Section> {
        let Some(run) = &self.run else {
            return vec![Section::new("optimize", "Result", "", vec![plain("No search yet", "", "")])];
        };
        let units = ctx.units;
        let best = run.best();
        let mut result = vec![plain("Evaluations", format!("{} of {}", run.rows.len(), run.budget), "")];
        result.push(match &run.end {
            None => plain("Status", "running", ""),
            Some(End::Done { reason, .. }) => plain("Stopped", *reason, ""),
            Some(End::Failed(e)) => plain("Stopped", e.clone(), ""),
        });
        if let Some(b) = best {
            let (text, severity) = if b.feasible { ("feasible", Severity::Ok) } else { ("violates a constraint", Severity::Warn) };
            let mut r = plain("Best design", format!("#{}", b.index + 1), "");
            r.tag = Some(Tag::Chip(severity, text.to_string()));
            result.push(r);
        }
        let mut sections = vec![Section::new("optimize", "Result", "", result)];
        if let Some(b) = best {
            let mut rows = Vec::new();
            for (i, (name, q)) in run.names.iter().enumerate() {
                let (value, unit) = ui::readout(b.values[i], *q, units);
                let mut r = plain(name.clone(), value, unit);
                r.share = Some(format!("was {}", ui::readout(run.base[i], *q, units).0));
                rows.push(r);
            }
            sections.push(Section::new("optimize", "Variables · best vs current", "", rows));
            if let Some(m) = &b.metrics {
                let (q, label) = run.goal_kind.quantity();
                let (value, unit) = ui::readout(run.goal_kind_value(m), q, units);
                let mut goal = vec![plain(label, value, unit)];
                if let Some((_, tq)) = run.goal_kind.target() {
                    let target = match run.goal {
                        Goal::TargetApogee(t) | Goal::TargetMargin(t) => t,
                        _ => 0.0,
                    };
                    let (value, unit) = ui::readout(target, tq, units);
                    goal.push(plain("Target", value, unit));
                }
                sections.push(Section::new("optimize", "Goal at best", "", goal));
                let mut rows = Vec::new();
                for l in Limit::ALL {
                    let limit = match l {
                        Limit::MinMargin => run.constraints.min_margin,
                        Limit::MaxMargin => run.constraints.max_margin,
                        Limit::MinRailExit => run.constraints.min_rail_exit,
                        Limit::MaxMach => run.constraints.max_mach,
                        Limit::MinFlutter => run.constraints.min_flutter_margin,
                        Limit::MaxApogee => run.constraints.max_apogee,
                    };
                    let (Some(limit), Some(measured)) = (limit, l.measured(m)) else { continue };
                    let (value, unit) = ui::readout(measured, l.quantity(), units);
                    let mut r = plain(l.name(), value, unit);
                    r.tag = Some(Tag::Chip(if l.holds(measured, limit) { Severity::Ok } else { Severity::Err }, ui::with_unit(limit, l.quantity(), units)));
                    rows.push(r);
                }
                if rows.is_empty() {
                    rows.push(plain("None set", "", ""));
                }
                sections.push(Section::new("optimize", "Constraints at best", "", rows));
            }
        }
        sections
    }
}

impl Run {
    /// The goal's value in a measured design.
    fn goal_kind_value(&self, m: &Metrics) -> f64 {
        match self.goal {
            Goal::MaxApogee | Goal::MinApogee | Goal::TargetApogee(_) => m.apogee,
            Goal::MaxVelocity | Goal::MinVelocity => m.max_velocity,
            Goal::TargetMargin(_) => m.margin,
            Goal::MinLandingDistance => m.landing_distance,
            Goal::MinMass => m.mass,
        }
    }
}

fn plain(label: impl Into<String>, value: impl Into<String>, unit: impl Into<String>) -> ReadoutRow {
    ReadoutRow { label: label.into(), value: value.into(), unit: unit.into(), swatch: None, tag: None, big: false, help: None, share: None, muted: false }
}
