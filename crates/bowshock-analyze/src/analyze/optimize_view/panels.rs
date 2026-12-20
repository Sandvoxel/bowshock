//! The Optimize screen's three columns.

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{checkbox as checkbox_widget, column, container, row, text, Space};
use iced::{alignment, Element, Fill, Length, Theme, Widget};

use super::picks::{
    eligible_dims, nose_cone_of, nose_shape_label, part_choices, stock_choices, stock_label, DimChoice, FlightChoice, ImpulseFilter, PartChoice,
};
use super::results::{pareto_legend, pareto_plot, table};
use super::{same_value, y_axis, ChartMode, End, Evaluation, GoalKind, Limit, Msg, Run, SearchMode, State, VarRow};
use crate::analyze::optimize::{Goal, Metrics, ParetoAxis, Stage, ROBUST_DRAWS, ROBUST_QUANTILE};
use crate::analyze::readout::{Row as ReadoutRow, Section, Tag};
use crate::analyze::Message;
use bowshock_app_core::refs::{dim_name, dim_quantity};
use bowshock_app_core::Ctx;
use bowshock_model::{NoseShape, Rocket};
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
        let units = &ctx.settings.units;
        let head = |s: &'a str| -> Element<'a, Message> { container(ui::label(s)).padding([SPACE_2, 0.0]).boxed() };
        let pad = |e: Element<'a, Message>| -> Element<'a, Message> { container(e).padding([0.0, SPACE_3]).width(Fill).boxed() };
        column![
            pad(column![head("GOAL"), self.left_goal_section(units)].spacing(SPACE_1).boxed()),
            rule(),
            pad(column![head("MOTOR"), self.left_motor_section(ctx)].spacing(SPACE_1).boxed()),
            rule(),
            pad(self.left_variables_section(rocket, units)),
            rule(),
            pad(column![head("CONSTRAINTS"), self.left_limits_section(units)].spacing(SPACE_1).boxed()),
            rule(),
            pad(column![head("FLIGHT"), self.left_flight_section(rocket, units)].spacing(SPACE_2).boxed()),
        ]
        .spacing(SPACE_2)
        .width(Fill)
        .boxed()
    }

    fn left_goal_section<'a>(&'a self, units: &'a UnitSystem) -> Element<'a, Message> {
        let opt = Message::Optimize;
        let goals = select(GoalKind::ALL.to_vec(), Some(self.goal), move |g| Message::Optimize(Msg::Goal(g)));
        let mut rows: Vec<Element<'a, Message>> = vec![goals];
        if let Some((label, q)) = self.goal.target() {
            let value = if self.goal == GoalKind::TargetApogee { self.target_apogee } else { self.target_margin };
            rows.push(unit_input(label, value, q, units).label_width(96.0).on_commit(move |x| Message::Optimize(Msg::Target(x))).into());
        }
        let dense = Dense { height: 22.0, pad: 8.0, size: TEXT_LABEL };
        rows.push(segmented_dense(&[(SearchMode::Best, "Best design"), (SearchMode::TradeOff, "Trade-off")], self.mode, |m| opt(Msg::Mode(m)), dense, true));
        if self.mode == SearchMode::TradeOff {
            rows.push(segmented_dense(
                &[(ParetoAxis::Mass, "vs Mass"), (ParetoAxis::Drift, "vs Drift")],
                self.trade_axis,
                |a| opt(Msg::TradeAxis(a)),
                dense,
                true,
            ));
        }
        let robust_toggle: Element<'a, Message> = checkbox("Robust", self.robust, move |on| opt(Msg::Robust(on)));
        rows.push(container(robust_toggle).height(CONTROL_H).center_y(CONTROL_H).boxed());
        if self.robust {
            let draws: [(usize, &str); 3] = [(ROBUST_DRAWS[0], "8"), (ROBUST_DRAWS[1], "16"), (ROBUST_DRAWS[2], "32")];
            rows.push(segmented_dense(&draws, self.robust_draws, |n| opt(Msg::Draws(n)), dense, true));
            rows.push(
                text(format!(
                    "Scores each design over {} dispersed flights (wind, launch angle, thrust, mass, drag): a design counts by what {:.0} % of them reach.",
                    self.robust_draws,
                    ROBUST_QUANTILE * 100.0
                ))
                .size(TEXT_LABEL)
                .style(theme::faint)
                .boxed(),
            );
        }
        column(rows).spacing(SPACE_1).boxed()
    }

    fn left_motor_section<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let motor_pill = match self.motor_candidates(ctx) {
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
        let mut rows: Vec<Element<'a, Message>> =
            vec![row![motor_toggle, Space::new().width(Fill), stock_pill(motor_pill, self.optimize_motor)].spacing(SPACE_1).align_y(iced::Center).boxed()];
        if self.optimize_motor {
            let bands: [(ImpulseFilter, &str); 5] = ImpulseFilter::ALL.map(|f| (f, f.label()));
            rows.push(segmented_dense(
                &bands,
                self.impulse_filter,
                |f| Message::Optimize(Msg::ImpulseFilter(f)),
                Dense { height: 22.0, pad: 4.0, size: TEXT_LABEL },
                true,
            ));
        }
        column(rows).spacing(SPACE_2).boxed()
    }

    fn left_variables_section<'a>(&'a self, rocket: &'a Rocket, units: &'a UnitSystem) -> Element<'a, Message> {
        let parts = part_choices(rocket);
        let mut variables: Vec<Element<'a, Message>> = Vec::new();
        if nose_cone_of(rocket).is_some() {
            variables.push(self.nose_shape_card());
        }
        for (i, v) in self.variables.iter().enumerate() {
            variables.push(self.variable_card(i, v, rocket, &parts, units));
        }
        let mut add = push("Add", Weight::Secondary).small().icon(Mark::Plus);
        add = if self.variables.len() < crate::analyze::optimize::MAX_VARIABLES {
            add.on_press(Message::Optimize(Msg::AddVariable))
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
        column![vars_head, column(variables).spacing(SPACE_2)].spacing(SPACE_1).boxed()
    }

    fn nose_shape_card<'a>(&'a self) -> Element<'a, Message> {
        let count = self.nose_shapes.iter().filter(|&&on| on).count();
        let total = NoseShape::LIST.len();
        let pill = if count == total { format!("{total} shapes") } else { format!("{count} / {total} shapes") };
        let toggle: Element<'a, Message> = checkbox_widget(self.optimize_nose_shape)
            .size(12)
            .spacing(0)
            .style(theme::check)
            .on_toggle(|on| Message::Optimize(Msg::OptimizeNoseShape(on)))
            .boxed();
        let label = text("Nose cone · Shape").size(TEXT_BODY).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill).style(if self.optimize_nose_shape {
            theme::ink
        } else {
            theme::muted
        });
        let header = row![toggle, label.boxed(), stock_pill(pill, self.optimize_nose_shape)].spacing(SPACE_1).align_y(iced::Center);
        let mut card_rows: Vec<Element<'a, Message>> = vec![header.boxed()];
        if self.optimize_nose_shape {
            for base in (0..NoseShape::LIST.len()).step_by(2) {
                let item = |idx: usize| -> Element<'a, Message> {
                    container(
                        checkbox_widget(self.nose_shapes[idx])
                            .label(NoseShape::LIST[idx].name())
                            .size(12)
                            .text_size(TEXT_LABEL)
                            .spacing(SPACE_1)
                            .style(theme::check)
                            .on_toggle(move |on| Message::Optimize(Msg::ToggleNoseShape(idx, on))),
                    )
                    .width(Fill)
                    .boxed()
                };
                let right = if base + 1 < NoseShape::LIST.len() { item(base + 1) } else { Space::new().width(Fill).boxed() };
                card_rows.push(row![item(base), right].spacing(SPACE_1).align_y(iced::Center).boxed());
            }
        }
        container(column(card_rows).spacing(SPACE_1)).padding(SPACE_2).width(Fill).style(var_card(self.optimize_nose_shape)).boxed()
    }

    fn variable_card<'a>(&'a self, i: usize, v: &'a VarRow, rocket: &'a Rocket, parts: &[PartChoice], units: &'a UnitSystem) -> Element<'a, Message> {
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
        let label =
            text(title).size(TEXT_BODY).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill).style(if v.enabled { theme::ink } else { theme::muted });
        let mut header_items: Vec<Element<'a, Message>> = vec![toggle, label.boxed()];
        if self.common_sizes {
            let n = stock_choices(rocket, v.part, v.dim, v.min, v.max).len();
            if n > 0 {
                let pill = if n == 1 { "1 stock size".to_string() } else { format!("{n} stock sizes") };
                header_items.push(stock_pill(pill, v.enabled));
            }
        }
        header_items.push(Element::from(icon_button(Mark::Close, "Remove variable").small().on_press(Message::Optimize(Msg::RemoveVariable(i)))));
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
        container(column(card_rows).spacing(SPACE_1)).padding(SPACE_2).width(Fill).style(var_card(v.enabled)).boxed()
    }

    fn left_limits_section<'a>(&'a self, units: &'a UnitSystem) -> Element<'a, Message> {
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
        column(limits).spacing(SPACE_1).boxed()
    }

    fn left_flight_section<'a>(&'a self, rocket: &'a Rocket, units: &'a UnitSystem) -> Element<'a, Message> {
        let flights: Vec<FlightChoice> = rocket.flights().iter().map(|f| FlightChoice { id: f.id, name: f.name.clone() }).collect();
        let chosen = flights.iter().find(|f| Some(f.id) == self.flight).cloned();
        let flight = select(flights, chosen, move |c: FlightChoice| Message::Optimize(Msg::Flight(c.id)));
        let evaluations = unit_input("Evaluations", self.evaluations as f64, Quantity::Count, units)
            .label_width(LABEL_W + 14.0)
            .on_commit(|x| Message::Optimize(Msg::Evaluations(x.round().max(0.0) as usize)));

        let mut rows: Vec<Element<'a, Message>> = vec![flight, evaluations.into()];
        if self.robust {
            rows.push(text(format!("× {} flights each", self.robust_draws)).size(TEXT_LABEL).style(theme::faint).boxed());
        }
        column(rows).spacing(SPACE_2).boxed()
    }

    /// Pinned Run and Cancel controls below the scrolling setup.
    pub(in crate::analyze) fn run_footer(&self) -> Element<'_, Message> {
        let running = self.running();
        let cancelling = self.run.as_ref().is_some_and(|r| r.cancelling);
        let label = if running {
            "Running…"
        } else if self.run.is_some() {
            "Run again"
        } else {
            "Run"
        };
        let run = push(label, Weight::Primary).width(Fill);
        let run = match self.blocker() {
            Some(why) => run.disabled(why),
            None => run.on_press(Message::Optimize(Msg::Run)),
        };
        let cancel = push(if cancelling { "Cancelling…" } else { "Cancel" }, Weight::Secondary);
        let cancel = if running && !cancelling {
            cancel.on_press(Message::Optimize(Msg::Cancel))
        } else {
            cancel.disabled(if cancelling { "Waiting for the search to stop" } else { "No search is running" })
        };
        container(row![Element::from(run), Element::from(cancel)].spacing(SPACE_2)).padding([SPACE_2, SPACE_3]).width(Fill).boxed()
    }

    /// The centre column: Pareto scatter plot (or score convergence) above the ranked clickable table.
    pub fn centre<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(run) = &self.run else {
            let message =
                self.blocker().map_or_else(|| "Choose variables, constraints and a goal, then Run.".to_string(), |why| format!("Cannot run yet: {why}."));
            return container(text(message).size(TEXT_BODY).style(theme::muted)).center(Fill).boxed();
        };
        let status = run_status(run);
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
                None => container(text(if run.running() { "Waiting for scores…" } else { "No scores to plot" }).size(TEXT_BODY).style(theme::muted))
                    .center(Fill)
                    .height(Length::FillPortion(5))
                    .boxed(),
            },
            ChartMode::ParetoMass | ChartMode::ParetoDrift => {
                let x_name = match axis {
                    ParetoAxis::Mass => "MASS",
                    ParetoAxis::Drift => "DRIFT",
                };
                let title = format!("PARETO · {} VS {x_name}", y_axis(run.goal, axis).metric.label().to_uppercase());
                let legend_bar =
                    container(row![ui::label(title), Space::new().width(Fill), pareto_legend()].spacing(SPACE_2).align_y(alignment::Vertical::Center))
                        .padding([SPACE_1, SPACE_3]);
                centre_rows.push(rule());
                centre_rows.push(legend_bar.boxed());
                container(pareto_plot(run, axis, ctx.settings.units)).width(Fill).height(Length::FillPortion(5)).boxed()
            }
        };
        centre_rows.push(plot);
        centre_rows.push(rule());
        centre_rows.push(container(table(run, axis, ctx.settings.units)).height(Length::FillPortion(5)).boxed());
        column(centre_rows).height(Fill).boxed()
    }

    /// The right panel's sections: selected candidate vs the run's starting design, metrics deltas and constraints.
    pub fn readout(&self, ctx: &Ctx) -> Vec<Section> {
        let Some(run) = &self.run else {
            return vec![Section::new("optimize", "Result", "", vec![plain("No search yet", "", "")])];
        };
        let units = ctx.settings.units;
        let axis = self.chart.pareto_axis();
        let pareto = run.pareto_indices(axis);
        let chosen = run.selected_row();
        let is_best = run.is_best_selected();
        let baseline_row = run.baseline();

        let mut sections = vec![self.readout_summary(run, ctx, &pareto, chosen, is_best, baseline_row)];
        if let Some(c) = chosen {
            sections.push(readout_variables(run, c, is_best, units));
            if let Some(m) = c.metrics {
                sections.push(readout_performance(run, c, m, baseline_row, units));
                sections.push(readout_constraints(run, &m, units));
            }
        }
        sections
    }

    fn readout_summary(
        &self,
        run: &Run,
        ctx: &Ctx,
        pareto: &[usize],
        chosen: Option<&Evaluation>,
        is_best: bool,
        baseline_row: Option<&Evaluation>,
    ) -> Section {
        let mut summary = vec![
            plain("Baseline document", run.document_title.clone(), ""),
            plain("Baseline flight", run.flight_name.clone(), ""),
            plain("Evaluations", format!("{} of {}", run.rows.len(), run.budget), ""),
        ];
        if let Some(why) = self.stale_reason(run, ctx) {
            let mut stale = plain("Results", why, "");
            stale.tag = Some(Tag::Chip(Severity::Warn, "Stale".into()));
            summary.push(stale);
        }
        match baseline_row {
            Some(b) if b.metrics.is_none() => summary.push(plain("Baseline evaluation", "Failed to fly", "")),
            Some(b) if b.values.iter().zip(&run.base).any(|(&a, &b)| !same_value(a, b)) => {
                summary.push(plain("Baseline evaluation", "Adjusted to run bounds or stock sizes", ""));
            }
            None if !run.running() || !run.rows.is_empty() => summary.push(plain("Baseline evaluation", "Not flown", "")),
            _ => {}
        }
        summary.push(plain("Feasible", format!("{} · {} Pareto", run.feasible_count(), pareto.len()), ""));
        summary.push(match &run.end {
            None if run.cancelling => plain("Stage", "Cancelling…", ""),
            None => plain("Stage", run.stage().map_or("starting", Stage::tag), ""),
            Some(End::Done { .. }) if run.rows.is_empty() => plain("Result", "No candidates evaluated", ""),
            Some(End::Done { .. }) if run.best().is_none() => plain("Result", "No feasible design found", ""),
            Some(End::Done { reason }) => plain("Stopped", *reason, ""),
            Some(End::Cancelled) => plain("Result", "Cancelled; results for inspection only", ""),
            Some(End::Failed(e)) => plain("Failed", e.clone(), ""),
        });
        if let Some(c) = chosen {
            let label = if is_best { "Best design" } else { "Selected" };
            let (badge, sev) = if c.metrics.is_none() || !c.score.is_finite() {
                ("Flight failed", Severity::Err)
            } else if !c.feasible {
                ("infeasible", Severity::Warn)
            } else if pareto.contains(&c.index) {
                ("Pareto · ok", Severity::Ok)
            } else {
                ("feasible", Severity::Ok)
            };
            let mut tag_parts = vec![format!("#{}", c.index + 1)];
            if let Some(m) = &c.motor {
                tag_parts.push(m.designation.clone());
            }
            if let Some((_, shape)) = c.nose_shape {
                tag_parts.push(nose_shape_label(shape));
            }
            let mut r = plain(label, format!("{} ({})", tag_parts.join(" · "), c.stage.tag()), "");
            r.tag = Some(Tag::Chip(sev, badge.to_string()));
            summary.push(r);
        }
        Section::new("optimize", "Summary", "", summary)
    }

    /// Pinned Apply bar at the bottom of the right panel.
    pub(in crate::analyze) fn apply_footer<'a>(&'a self, ctx: &Ctx) -> Element<'a, Message> {
        let label = match self.run.as_ref().and_then(|r| r.selected_row()) {
            Some(c) if self.run.as_ref().is_some_and(|r| r.is_best_selected()) => format!("Apply best (#{})", c.index + 1),
            Some(c) => format!("Apply design #{}", c.index + 1),
            None => "Apply best".to_string(),
        };
        let mut apply = push(label, Weight::Primary).width(Fill);
        apply = match self.applicable(ctx) {
            Ok(_) => apply.on_press(Message::Optimize(Msg::Apply)),
            Err(why) => apply.disabled(why),
        };
        let mut items: Vec<Element<'a, Message>> = vec![apply.into()];
        if self.run.as_ref().is_some_and(|r| r.best().is_some() && !r.is_best_selected()) {
            items.push(push("Select best", Weight::Ghost).small().on_press(Message::Optimize(Msg::SelectBest)).into());
        }
        container(row(items).spacing(SPACE_2).align_y(alignment::Vertical::Center)).padding([SPACE_2, SPACE_3]).width(Fill).boxed()
    }
}

fn run_status(run: &Run) -> String {
    let elapsed = if run.running() { run.started.elapsed().as_secs_f64() } else { run.elapsed };
    match &run.end {
        None if run.cancelling => format!("CANCELLING… · {} / {} · {elapsed:.0} s", run.rows.len(), run.budget),
        None => {
            let stage = match run.stage() {
                Some(Stage::Evolve) => "EVOLVE (NSGA-II)",
                Some(Stage::Polish) => "POLISH (CMA-ES)",
                Some(Stage::Sweep) => "SWEEP (LHS)",
                Some(Stage::Screen) => match (run.has_motor(), run.has_nose_shape()) {
                    (true, false) => "MOTORS",
                    (false, true) => "NOSE SHAPES",
                    _ => "SCREEN",
                },
                Some(Stage::Baseline) => "BASELINE",
                None => "STARTING",
            };
            let robust = run.robust.map_or_else(String::new, |r| format!(" · ROBUST ×{}", r.draws));
            format!("{stage}{robust} · {} / {} · {} feasible · {elapsed:.0} s", run.rows.len(), run.budget, run.feasible_count())
        }
        Some(End::Done { .. }) if run.rows.is_empty() => "DONE · No candidates evaluated".into(),
        Some(End::Done { .. }) if run.best().is_none() => format!("DONE · No feasible design · {} evaluated · {elapsed:.1} s", run.rows.len()),
        Some(End::Done { reason }) => format!("DONE · {reason} · {} / {} feasible · {elapsed:.1} s", run.feasible_count(), run.rows.len()),
        Some(End::Cancelled) => format!("CANCELLED · {} evaluated · {elapsed:.1} s", run.rows.len()),
        Some(End::Failed(e)) => format!("FAILED · {e}"),
    }
}

fn readout_variables(run: &Run, chosen: &Evaluation, is_best: bool, units: UnitSystem) -> Section {
    let diff_title = match (run.has_motor() || run.has_nose_shape(), is_best) {
        (true, true) => "Best design · start → best",
        (true, false) => "Selected · start → selected",
        (false, true) => "Variables · start → best",
        (false, false) => "Variables · start → selected",
    };
    let mut vars = Vec::new();
    if let Some(m) = &chosen.motor {
        let base_motor = run.base_motor.as_deref().unwrap_or("None");
        let mut r = plain("Motor", m.designation.clone(), "");
        r.share = Some(format!("{base_motor} →"));
        vars.push(r);
    }
    if let Some((_, shape)) = chosen.nose_shape {
        let base_shape = run.base_nose_shape.map(nose_shape_label).unwrap_or_else(|| "—".to_string());
        let mut r = plain("Nose cone · Shape", nose_shape_label(shape), "");
        r.share = Some(format!("{base_shape} →"));
        vars.push(r);
    }
    for (i, (((name, q), &base), &value)) in run.names.iter().zip(&run.base).zip(&chosen.values).enumerate() {
        let (sel_val, unit) = ui::readout(value, *q, units);
        let (base_val, _) = ui::readout(base, *q, units);
        let stock = stock_label(&run.stock_sizes[i], run.variables[i].field.dim, value);
        let unit = match stock {
            Some(s) if unit.is_empty() => format!("({s})"),
            Some(s) => format!("{unit} ({s})"),
            None => unit.to_string(),
        };
        let mut r = plain(name.clone(), sel_val, unit);
        r.share = Some(format!("{base_val} →"));
        vars.push(r);
    }
    Section::new("optimize", diff_title, "", vars)
}

fn readout_performance(run: &Run, chosen: &Evaluation, metrics: Metrics, baseline_row: Option<&Evaluation>, units: UnitSystem) -> Section {
    let baseline = baseline_row.and_then(|b| b.metrics);
    // A robust run holds each metric at its limit's 90 % side (the constraints below read those) and the goal at its own.
    let (shown, base) = match run.robust {
        Some(_) => (run.goal.with_metric(metrics, chosen.goal), baseline_row.and_then(|b| b.metrics.map(|bm| run.goal.with_metric(bm, b.goal)))),
        None => (metrics, baseline),
    };
    let mut perf = vec![
        metric_row("Apogee", shown.apogee, base.map(|b| b.apogee), Quantity::Altitude, units, true),
        metric_row("Static margin", shown.margin, base.map(|b| b.margin), Quantity::Calibers, units, true),
    ];
    if let Some(fm) = shown.flutter_margin {
        perf.push(flutter_row(fm, base.and_then(|b| b.flutter_margin)));
    }
    perf.push(metric_row("Rail-exit speed", shown.rail_exit, base.map(|b| b.rail_exit), Quantity::Velocity, units, true));
    perf.push(metric_row("Landing drift", shown.landing_distance, base.map(|b| b.landing_distance), Quantity::Altitude, units, false));
    perf.push(metric_row("Liftoff mass", shown.mass, base.map(|b| b.mass), Quantity::Mass, units, false));
    if matches!(run.goal, Goal::MaxVelocity | Goal::MinVelocity) {
        let higher = matches!(run.goal, Goal::MaxVelocity);
        perf.push(metric_row("Max speed", shown.max_velocity, base.map(|b| b.max_velocity), Quantity::Velocity, units, higher));
    }
    if let Some((_, tq)) = run.goal_kind.target() {
        let target = match run.goal {
            Goal::TargetApogee(t) | Goal::TargetMargin(t) => t,
            _ => 0.0,
        };
        let (value, unit) = ui::readout(target, tq, units);
        perf.push(plain("Target", value, unit));
    }
    let title = match (run.robust.is_some(), baseline.is_some()) {
        (true, _) => "Performance · 90 % of flights",
        (false, true) => "Performance · vs run baseline",
        (false, false) => "Performance",
    };
    Section::new("optimize", title, "", perf)
}

fn readout_constraints(run: &Run, metrics: &Metrics, units: UnitSystem) -> Section {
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
        let (Some(limit), Some(measured)) = (limit, l.measured(metrics)) else { continue };
        let (value, unit) = ui::readout(measured, l.quantity(), units);
        let mut r = plain(l.name(), value, unit);
        r.tag = Some(Tag::Chip(if l.holds(measured, limit) { Severity::Ok } else { Severity::Err }, ui::with_unit(limit, l.quantity(), units)));
        cons.push(r);
    }
    if cons.is_empty() {
        cons.push(plain("None set", "", ""));
    }
    Section::new("optimize", "Constraints", "", cons)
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
