//! The Optimize screen's three columns.

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{checkbox as checkbox_widget, column, container, row, text, Space};
use iced::{alignment, Element, Fill, Length, Theme, Widget};

use super::picks::{eligible_dims, part_choices, stock_choices, stock_label, DimChoice, FlightChoice, ImpulseFilter, PartChoice};
use super::results::{pareto_legend, pareto_plot, table};
use super::{ChartMode, End, GoalKind, Limit, Msg, Run, State};
use crate::analyze::optimize::{Goal, ParetoAxis, Stage};
use crate::analyze::readout::{Row as ReadoutRow, Section, Tag};
use crate::analyze::Message;
use bowshock_app_core::refs::{dim_name, dim_quantity};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::field::{checkbox, rule, select};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::plot::PlotView;
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};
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

        let running = self.running();
        let mut run = push("Run", Weight::Primary);
        run = match &self.blocked {
            None => run.on_press(opt(Msg::Run)),
            Some(why) => run.disabled(why.as_str()),
        };
        let cancelling = self.run.as_ref().is_some_and(|r| r.cancelling);
        let mut cancel = push(if cancelling { "Cancelling…" } else { "Cancel" }, Weight::Secondary);
        cancel = if running && !cancelling {
            cancel.on_press(opt(Msg::Cancel))
        } else {
            cancel.disabled(if cancelling { "Cancelling…" } else { "No search is running" })
        };

        let goals = select(GoalKind::ALL.to_vec(), Some(self.goal), move |g| Message::Optimize(Msg::Goal(g)));
        let mut goal_rows: Vec<Element<'a, Message>> = vec![goals];
        if let Some((label, q)) = self.goal.target() {
            let value = if self.goal == GoalKind::TargetApogee { self.target_apogee } else { self.target_margin };
            goal_rows.push(unit_input(label, value, q, units).label_width(96.0).on_commit(move |x| Message::Optimize(Msg::Target(x))).into());
        }

        let motor_info = self.motor_candidates(ctx);
        let motor_pill = match &motor_info {
            Some((_, mount, choices)) => {
                let mm = (mount.inner_diameter * 1000.0).round();
                format!("{mm:.0} mm · {}", choices.len())
            }
            None => "No mount".to_string(),
        };
        let motor_toggle: Element<'a, Message> = checkbox_widget(self.optimize_motor)
            .label("Optimize motor")
            .size(12)
            .text_size(TEXT_BODY)
            .spacing(SPACE_1)
            .style(theme::check)
            .on_toggle(|on| Message::Optimize(Msg::OptimizeMotor(on)))
            .boxed();
        let mut motor_rows: Vec<Element<'a, Message>> =
            vec![row![motor_toggle, Space::new().width(Fill), stock_pill(motor_pill, self.optimize_motor)].spacing(SPACE_1).align_y(iced::Center).boxed()];
        if self.optimize_motor {
            let bands: [(ImpulseFilter, &str); 5] = ImpulseFilter::ALL.map(|f| (f, f.label()));
            motor_rows.push(segmented_dense(
                &bands,
                self.impulse_filter,
                |f| Message::Optimize(Msg::ImpulseFilter(f)),
                Dense { height: 22.0, pad: 4.0, size: TEXT_LABEL },
                true,
            ));
        }

        let parts = part_choices(rocket);
        let mut variables: Vec<Element<'a, Message>> = Vec::new();
        for (i, v) in self.variables.iter().enumerate() {
            let taken_other = |p, d| self.variables.iter().enumerate().any(|(j, o)| j != i && (o.part, o.dim) == (p, d));
            let row_parts: Vec<PartChoice> =
                parts.iter().filter(|c| c.id == v.part || eligible_dims(rocket, c.id).into_iter().any(|d| !taken_other(c.id, d))).cloned().collect();
            let part = row_parts.iter().find(|c| c.id == v.part).cloned();
            let dims: Vec<DimChoice> = eligible_dims(rocket, v.part)
                .into_iter()
                .filter(|&d| d == v.dim || !taken_other(v.part, d))
                .map(|d| DimChoice { dim: d, label: dim_name(rocket, v.part, d) })
                .collect();
            let dim = dims.iter().find(|c| c.dim == v.dim).cloned();
            let q = dim_quantity(v.dim);
            let title = format!("{} · {}", part.as_ref().map_or("Part", |p| p.label.as_str()), dim_name(rocket, v.part, v.dim));
            let toggle: Element<'a, Message> =
                checkbox_widget(v.enabled).size(12).spacing(0).style(theme::check).on_toggle(move |on| Message::Optimize(Msg::ToggleVariable(i, on))).boxed();
            let label = text(title).size(TEXT_BODY).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill).style(if v.enabled {
                theme::ink
            } else {
                theme::muted
            });
            let mut header_items: Vec<Element<'a, Message>> = vec![toggle, label.boxed()];
            if self.common_sizes {
                let n = stock_choices(rocket, v.part, v.dim, v.min, v.max).len();
                if n > 0 {
                    let pill = if n == 1 { "1 stock size".to_string() } else { format!("{n} stock sizes") };
                    header_items.push(stock_pill(pill, v.enabled));
                }
            }
            header_items.push(Element::from(icon_button(Mark::Close, "Remove variable").small().on_press(opt(Msg::RemoveVariable(i)))));
            let header = row(header_items).spacing(SPACE_1).align_y(iced::Center);

            let mut card_rows: Vec<Element<'a, Message>> = vec![header.boxed()];
            if v.enabled {
                card_rows.push(
                    row![
                        select(row_parts, part, move |c: PartChoice| Message::Optimize(Msg::Part(i, c.id))),
                        select(dims, dim, move |c: DimChoice| Message::Optimize(Msg::Dimension(i, c.dim))),
                    ]
                    .spacing(SPACE_1)
                    .boxed(),
                );
                let bound_col = |caption: &'a str, val: f64, msg: fn(usize, f64) -> Msg| {
                    column![
                        text(caption).size(TEXT_LABEL).style(theme::faint),
                        unit_input("", val, q, units).label_width(0.0).on_commit(move |x| Message::Optimize(msg(i, x))),
                    ]
                    .spacing(2)
                    .width(Fill)
                };
                card_rows.push(row![bound_col("Min", v.min, Msg::Min), bound_col("Max", v.max, Msg::Max)].spacing(SPACE_2).boxed());
            }
            let enabled = v.enabled;
            variables.push(container(column(card_rows).spacing(SPACE_1)).padding(SPACE_2).width(Fill).style(var_card(enabled)).boxed());
        }

        let mut add = push("Add", Weight::Secondary).small().icon(Mark::Plus);
        add = if self.variables.len() < crate::analyze::optimize::MAX_VARIABLES {
            add.on_press(opt(Msg::AddVariable))
        } else {
            add.disabled("At most 12 variables")
        };
        let common_toggle: Element<'a, Message> = checkbox_widget(self.common_sizes)
            .label("Common sizes")
            .size(12)
            .text_size(TEXT_LABEL)
            .spacing(SPACE_1)
            .style(theme::check)
            .on_toggle(|on| Message::Optimize(Msg::CommonSizes(on)))
            .boxed();
        let vars_head = container(
            column![row![ui::label("VARIABLES"), Space::new().width(Fill), Element::from(add)].spacing(SPACE_2).align_y(iced::Center), common_toggle,]
                .spacing(SPACE_1),
        )
        .padding([SPACE_2, 0.0]);

        let mut limits: Vec<Element<'a, Message>> = Vec::new();
        for l in Limit::ALL {
            let (on, value) = self.limits[l as usize];
            let toggle = container(checkbox(l.name(), on, move |b| Message::Optimize(Msg::Enable(l, b)))).width(Fill).height(CONTROL_H).center_y(CONTROL_H);
            limits.push(if on {
                let input = container(unit_input("", value, l.quantity(), units).label_width(0.0).on_commit(move |x| Message::Optimize(Msg::Value(l, x))))
                    .width(Length::Fixed(98.0));
                row![toggle, input].spacing(SPACE_2).align_y(iced::Center).boxed()
            } else {
                toggle.boxed()
            });
        }

        let flights: Vec<FlightChoice> = rocket.flights().iter().map(|f| FlightChoice { id: f.id, name: f.name.clone() }).collect();
        let chosen = flights.iter().find(|f| Some(f.id) == self.flight).cloned();
        let flight = select(flights, chosen, move |c: FlightChoice| Message::Optimize(Msg::Flight(c.id)));
        let evaluations = unit_input("Evaluations", self.evaluations as f64, Quantity::Count, units)
            .label_width(LABEL_W + 14.0)
            .on_commit(|x| Message::Optimize(Msg::Evaluations(x.round().max(0.0) as usize)));

        let (run, cancel): (Element<'a, Message>, Element<'a, Message>) = (run.into(), cancel.into());
        let pad = |e: Element<'a, Message>| -> Element<'a, Message> { container(e).padding([0.0, SPACE_3]).width(Fill).boxed() };
        column![
            pad(row![run, cancel].spacing(SPACE_2).boxed()),
            rule(),
            pad(column![head("GOAL"), column(goal_rows).spacing(SPACE_1)].spacing(SPACE_1).boxed()),
            rule(),
            pad(column![head("MOTOR"), column(motor_rows).spacing(SPACE_2)].spacing(SPACE_1).boxed()),
            rule(),
            pad(column![vars_head, column(variables).spacing(SPACE_2)].spacing(SPACE_1).boxed()),
            rule(),
            pad(column![head("CONSTRAINTS"), column(limits).spacing(SPACE_1)].spacing(SPACE_1).boxed()),
            rule(),
            pad(column![head("FLIGHT"), flight, evaluations].spacing(SPACE_2).boxed()),
        ]
        .spacing(SPACE_2)
        .width(Fill)
        .boxed()
    }

    /// The centre column: Pareto scatter plot (or score convergence) above the ranked clickable table.
    pub fn centre<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(run) = &self.run else {
            let message =
                self.blocker().map_or_else(|| "Choose variables, constraints and a goal, then Run.".to_string(), |why| format!("Cannot run yet: {why}."));
            return container(text(message).size(TEXT_BODY).style(theme::muted)).center(Fill).boxed();
        };
        let elapsed = if run.running() { run.started.elapsed().as_secs_f64() } else { run.elapsed };
        let status = match &run.end {
            None => {
                let stage = match run.stage() {
                    Some(Stage::Polish) => "POLISH (NM)",
                    Some(Stage::Sweep) => "SWEEP (LHS)",
                    _ => "BASELINE",
                };
                format!("{stage} · {} / {} · {} feasible · {elapsed:.0} s", run.rows.len(), run.budget, run.feasible_count())
            }
            Some(End::Done { reason, .. }) => format!("DONE · {reason} · {} / {} feasible · {elapsed:.1} s", run.feasible_count(), run.rows.len()),
            Some(End::Failed(e)) => format!("STOPPED · {e}"),
        };
        let mut left: Vec<Element<'a, Message>> =
            vec![text(status).font(MONO).size(TEXT_LABEL).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(theme::faint).boxed()];
        if run.running() {
            left.push(bowshock_ui::widgets::spinner::spinner(14.0));
        }
        let top = container(
            row![
                container(row(left).spacing(SPACE_2).align_y(alignment::Vertical::Center)).width(Fill).clip(true),
                segmented_dense(
                    &[(ChartMode::ParetoMass, "Mass"), (ChartMode::ParetoDrift, "Drift"), (ChartMode::Score, "Score")],
                    self.chart,
                    |m| Message::Optimize(Msg::Chart(m)),
                    Dense { height: 22.0, pad: 8.0, size: TEXT_LABEL },
                    false,
                ),
            ]
            .spacing(SPACE_2)
            .align_y(alignment::Vertical::Center),
        )
        .padding([SPACE_2, SPACE_3]);

        let axis = self.chart.pareto_axis();
        let mut centre_rows: Vec<Element<'a, Message>> = vec![top.boxed()];
        let plot: Element<'a, Message> = match self.chart {
            ChartMode::Score => match &self.group {
                Some(group) => container(PlotView::new(group, &self.plot).element().map(|m| Message::Optimize(Msg::Plot(m))))
                    .width(Fill)
                    .height(Length::FillPortion(5))
                    .boxed(),
                None => container(Space::new()).height(Length::FillPortion(5)).boxed(),
            },
            ChartMode::ParetoMass | ChartMode::ParetoDrift => {
                let title = match axis {
                    ParetoAxis::Mass => "PARETO · APOGEE VS MASS",
                    ParetoAxis::Drift => "PARETO · APOGEE VS DRIFT",
                };
                let legend_bar =
                    container(row![ui::label(title), Space::new().width(Fill), pareto_legend()].spacing(SPACE_2).align_y(alignment::Vertical::Center))
                        .padding([SPACE_1, SPACE_3]);
                centre_rows.push(rule());
                centre_rows.push(legend_bar.boxed());
                container(pareto_plot(run, axis, ctx.units)).width(Fill).height(Length::FillPortion(5)).boxed()
            }
        };
        centre_rows.push(plot);
        centre_rows.push(rule());
        centre_rows.push(container(table(run, axis, ctx.units)).height(Length::FillPortion(5)).boxed());
        column(centre_rows).height(Fill).boxed()
    }

    /// The right panel's sections: selected candidate vs current design diff, metrics deltas and constraints.
    pub fn readout(&self, ctx: &Ctx) -> Vec<Section> {
        let Some(run) = &self.run else {
            return vec![Section::new("optimize", "Result", "", vec![plain("No search yet", "", "")])];
        };
        let units = ctx.units;
        let axis = self.chart.pareto_axis();
        let pareto = run.pareto_indices(axis);
        let chosen = run.selected_row();
        let is_best = run.is_best_selected();
        let baseline = run.baseline().and_then(|b| b.metrics);

        let mut summary = vec![plain("Evaluations", format!("{} of {}", run.rows.len(), run.budget), "")];
        summary.push(plain("Feasible", format!("{} · {} Pareto", run.feasible_count(), pareto.len()), ""));
        summary.push(match &run.end {
            None => plain("Stage", run.stage().map_or("starting", Stage::tag), ""),
            Some(End::Done { reason, .. }) => plain("Stopped", *reason, ""),
            Some(End::Failed(e)) => plain("Stopped", e.clone(), ""),
        });
        if let Some(c) = chosen {
            let label = if is_best { "Best design" } else { "Selected" };
            let (badge, sev) = if !c.feasible {
                ("infeasible", Severity::Warn)
            } else if pareto.contains(&c.index) {
                ("Pareto · ok", Severity::Ok)
            } else {
                ("feasible", Severity::Ok)
            };
            let summary_val = match &c.motor {
                Some(m) => format!("#{} · {} ({})", c.index + 1, m.designation, c.stage.tag()),
                None => format!("#{} ({})", c.index + 1, c.stage.tag()),
            };
            let mut r = plain(label, summary_val, "");
            r.tag = Some(Tag::Chip(sev, badge.to_string()));
            summary.push(r);
        }
        let mut sections = vec![Section::new("optimize", "Summary", "", summary)];

        if let Some(c) = chosen {
            let diff_title = match (run.has_motor(), is_best) {
                (true, true) => "Best design · current → best",
                (true, false) => "Selected · current → selected",
                (false, true) => "Variables · current → best",
                (false, false) => "Variables · current → selected",
            };
            let mut vars = Vec::new();
            if let Some(m) = &c.motor {
                let base_motor = run.base_motor.as_deref().unwrap_or("None");
                let mut r = plain("Motor", m.designation.clone(), "");
                r.share = Some(format!("{base_motor} →"));
                vars.push(r);
            }
            for (i, (name, q)) in run.names.iter().enumerate() {
                let (sel_val, unit) = ui::readout(c.values[i], *q, units);
                let (base_val, _) = ui::readout(run.base[i], *q, units);
                let stock = run.variables.get(i).and_then(|v| stock_label(ctx.doc.rocket(), v.field.part, v.field.dim, c.values[i]));
                let unit = match stock {
                    Some(s) if unit.is_empty() => format!("({s})"),
                    Some(s) => format!("{unit} ({s})"),
                    None => unit.to_string(),
                };
                let mut r = plain(name.clone(), sel_val, unit);
                r.share = Some(format!("{base_val} →"));
                vars.push(r);
            }
            sections.push(Section::new("optimize", diff_title, "", vars));
            if let Some(m) = c.metrics {
                let mut perf = Vec::new();
                perf.push(metric_row("Apogee", m.apogee, baseline.map(|b| b.apogee), Quantity::Altitude, units, true));
                perf.push(metric_row("Static margin", m.margin, baseline.map(|b| b.margin), Quantity::Calibers, units, true));
                if let Some(fm) = m.flutter_margin {
                    perf.push(flutter_row(fm, baseline.and_then(|b| b.flutter_margin)));
                }
                perf.push(metric_row("Rail-exit speed", m.rail_exit, baseline.map(|b| b.rail_exit), Quantity::Velocity, units, true));
                perf.push(metric_row("Landing drift", m.landing_distance, baseline.map(|b| b.landing_distance), Quantity::Altitude, units, false));
                perf.push(metric_row("Liftoff mass", m.mass, baseline.map(|b| b.mass), Quantity::Mass, units, false));
                if matches!(run.goal, Goal::MaxVelocity | Goal::MinVelocity) {
                    let higher = matches!(run.goal, Goal::MaxVelocity);
                    perf.push(metric_row("Max speed", m.max_velocity, baseline.map(|b| b.max_velocity), Quantity::Velocity, units, higher));
                }
                if let Some((_, tq)) = run.goal_kind.target() {
                    let target = match run.goal {
                        Goal::TargetApogee(t) | Goal::TargetMargin(t) => t,
                        _ => 0.0,
                    };
                    let (value, unit) = ui::readout(target, tq, units);
                    perf.push(plain("Target", value, unit));
                }
                sections.push(Section::new("optimize", "Performance · vs current", "", perf));

                let mut cons = Vec::new();
                for l in Limit::ALL {
                    let limit = match l {
                        Limit::MinMargin => run.constraints.min_margin,
                        Limit::MaxMargin => run.constraints.max_margin,
                        Limit::MinRailExit => run.constraints.min_rail_exit,
                        Limit::MaxMach => run.constraints.max_mach,
                        Limit::MinFlutter => run.constraints.min_flutter_margin,
                        Limit::MaxApogee => run.constraints.max_apogee,
                    };
                    let (Some(limit), Some(measured)) = (limit, l.measured(&m)) else { continue };
                    let (value, unit) = ui::readout(measured, l.quantity(), units);
                    let mut r = plain(l.name(), value, unit);
                    r.tag = Some(Tag::Chip(if l.holds(measured, limit) { Severity::Ok } else { Severity::Err }, ui::with_unit(limit, l.quantity(), units)));
                    cons.push(r);
                }
                if cons.is_empty() {
                    cons.push(plain("None set", "", ""));
                }
                sections.push(Section::new("optimize", "Constraints", "", cons));
            }
        }
        sections
    }

    /// Pinned Apply bar at the bottom of the right panel.
    pub fn apply_footer<'a>(&'a self) -> Element<'a, Message> {
        let label = match self.run.as_ref().and_then(Run::selected_row) {
            Some(c) if self.run.as_ref().is_some_and(Run::is_best_selected) => format!("Apply #1 best (#{})", c.index + 1),
            Some(c) => format!("Apply design #{}", c.index + 1),
            None => "Apply best".to_string(),
        };
        let mut apply = push(label, Weight::Primary).width(Fill);
        apply = if self.can_apply() {
            apply.on_press(Message::Optimize(Msg::Apply))
        } else {
            apply.disabled(if self.running() { "Wait for the search to finish" } else { "Run a search first" })
        };
        let mut items: Vec<Element<'a, Message>> = vec![apply.into()];
        if self.run.as_ref().is_some_and(|r| !r.is_best_selected()) {
            items.push(push("Select #1", Weight::Ghost).small().on_press(Message::Optimize(Msg::SelectBest)).into());
        }
        container(row(items).spacing(SPACE_2).align_y(alignment::Vertical::Center)).padding([SPACE_2, SPACE_3]).width(Fill).boxed()
    }
}

fn metric_row(label: &str, val: f64, base: Option<f64>, q: Quantity, units: UnitSystem, higher_is_better: bool) -> ReadoutRow {
    let (value, unit) = ui::readout(val, q, units);
    let mut r = plain(label, value, unit);
    if let Some(b) = base.filter(|b| b.is_finite() && val.is_finite()) {
        let u = q.unit_for(units);
        let delta = u.from_si(val) - u.from_si(b);
        if delta.abs() >= 10f64.powi(-(u.decimals as i32)) * 0.5 {
            let sign = if delta > 0.0 { "+" } else { "" };
            let text = format!("{sign}{delta:.prec$}", prec = u.decimals);
            let improved = if higher_is_better { delta > 0.0 } else { delta < 0.0 };
            r.tag = Some(Tag::Chip(if improved { Severity::Ok } else { Severity::Warn }, text));
        }
    }
    r
}

fn flutter_row(val: f64, base: Option<f64>) -> ReadoutRow {
    let mut r = plain("Flutter margin", format!("{val:.2}"), "×");
    if let Some(b) = base.filter(|b| b.is_finite() && val.is_finite()) {
        let delta = val - b;
        if delta.abs() >= 0.005 {
            let sign = if delta > 0.0 { "+" } else { "" };
            r.tag = Some(Tag::Chip(if delta > 0.0 { Severity::Ok } else { Severity::Warn }, format!("{sign}{delta:.2}×")));
        }
    }
    r
}

fn plain(label: impl Into<String>, value: impl Into<String>, unit: impl Into<String>) -> ReadoutRow {
    ReadoutRow { label: label.into(), value: value.into(), unit: unit.into(), swatch: None, tag: None, big: false, help: None, share: None, muted: false }
}

fn var_card(enabled: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let t = theme::tokens(theme);
        container::Style {
            background: Some(t.bg_100.into()),
            border: theme::frame(if enabled { t.line_200 } else { t.line_100 }),
            text_color: Some(t.ink),
            ..container::Style::default()
        }
    }
}

fn stock_pill<'a>(label: String, enabled: bool) -> Element<'a, Message> {
    container(text(label).font(MONO).size(10.0).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(if enabled { theme::muted } else { theme::faint }))
        .padding([1.0, 5.0])
        .style(move |theme: &Theme| {
            let t = theme::tokens(theme);
            container::Style {
                background: Some(t.bg_200.into()),
                border: theme::frame(if enabled { t.line_200 } else { t.line_100 }),
                ..container::Style::default()
            }
        })
        .boxed()
}
