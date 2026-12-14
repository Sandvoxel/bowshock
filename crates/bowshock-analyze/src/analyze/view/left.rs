//! The left panel: analyses, view switch, method, comparison and export menus, and the conditions.

use iced::widget::{button, column, container, popover, row, scrollable, text, tooltip, Space};
use iced::{Background, Element, Fill, Length, Padding, Theme, Widget};

use super::muted;
use crate::analyze::import::Source;
use crate::analyze::readout::config_color;
use crate::analyze::{MachEdit, MachField, Message, State};
use bowshock_app_core::aero::{Analysis, Data, FinishChoice, Method};
use bowshock_app_core::flight::{motor_label, Spec};
use bowshock_app_core::Ctx;
use bowshock_model::{Configuration, FlightDef, Rocket};
use bowshock_ui::theme::{self, MONO, SANS, SANS_SEMIBOLD};
use bowshock_ui::tokens::{CONTROL_H, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::field::{self, rule};
use bowshock_ui::widgets::segmented::{segmented_dense_tips, Dense};
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the label column of the Conditions rows (wider than the inspector's: "Angle of attack" must fit).
const LABEL_W: f32 = 112.0;
/// Height of an analyses list row.
const ROW_H: f32 = 36.0;
/// Height of a configuration picker row (matching Simulate's 44 px flight rows).
const CONFIG_ROW_H: f32 = 44.0;
/// Width of the active indicator edge on a configuration row.
const EDGE_W: f32 = 2.0;
/// Width of an open menu (`Export`, `Compare`).
const MENU_W: f32 = 232.0;

static FINISHES: [FinishChoice; 6] = FinishChoice::ALL;

/// A finish select entry: the choice it makes and the words it shows (equal when the choice is).
#[derive(Clone, Debug)]
struct FinishItem(FinishChoice, String);

impl PartialEq for FinishItem {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl std::fmt::Display for FinishItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

#[cfg(feature = "cfd")]
const NO_CFD_TABLE: &str = "Solve the CFD table first: choose CFD table";

/// Whether there is nothing to analyse (the rocket cannot be built): the screen says so once and shows nothing else of the analysis.
fn nothing(state: &State) -> bool {
    state.analysis != Analysis::Optimize && state.error.is_some()
}

pub(super) fn left<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let head = |title: &'a str, ruled: bool| -> Element<'a, Message> {
        let label = container(ui::label(title)).padding([SPACE_2, SPACE_3]);
        if ruled {
            column![rule(), label].boxed()
        } else {
            label.boxed()
        }
    };
    let padded = |e: Element<'a, Message>| -> Element<'a, Message> { container(e).padding([0.0, SPACE_3]).boxed() };
    let mut body: Vec<Element<'a, Message>> = vec![head("ANALYSES", false), analyses(state)];
    if state.analysis == Analysis::Optimize {
        body.extend([head("OPTIMIZE", true), state.optimize.left(ctx), Space::new().height(SPACE_3).boxed()]);
    } else if !nothing(state) {
        // With nothing to analyse the analyses are all the panel has: no method, no conditions, no views.
        if state.output().is_some() {
            body.push(
                container(view_switch(
                    state,
                    #[cfg(feature = "cfd")]
                    ctx,
                ))
                .padding([SPACE_2, SPACE_3])
                .boxed(),
            );
        }
        if crate::analyze::has_method(state.analysis, ctx.cfd_enabled()) {
            body.extend([
                head("METHOD", true),
                padded(method(
                    state,
                    #[cfg(feature = "cfd")]
                    ctx,
                )),
            ]);
        }
        // Fin flutter has no conditions: the screen has nothing to ask for.
        if state.analysis != Analysis::Flutter {
            body.extend([head("CONDITIONS", true), padded(conditions(state, ctx))]);
        }
        if state.analysis == Analysis::Dispersion {
            if ctx.doc.rocket().flights().len() > 1 {
                body.push(flights_section(state, ctx));
            }
        } else if ctx.doc.rocket().configurations().len() > 1 {
            body.push(configurations_section(state, ctx));
        }
        body.push(Space::new().height(SPACE_3).boxed());
    }
    let scroll = scrollable(column(body).spacing(SPACE_1)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill);
    if state.analysis == Analysis::Optimize {
        column![scroll, rule(), state.optimize.run_footer()].height(Fill).boxed()
    } else {
        scroll.boxed()
    }
}

/// Motor summary of `cfg` in firing order (aft-most mount first), or `"No motor"`.
fn config_motors(rocket: &Rocket, cfg: &Configuration) -> String {
    let mounts = rocket.motor_mounts();
    let mut motors: Vec<(f64, String)> = cfg
        .motors
        .iter()
        .filter_map(|s| {
            let label = s.fitted_label()?;
            let mount = mounts.iter().find(|m| m.id == s.mount);
            Some((mount.map_or(0.0, |m| m.fore_station), mount.map_or_else(|| label.clone(), |m| m.labelled(&label))))
        })
        .collect();
    motors.sort_by(|a, b| b.0.total_cmp(&a.0));
    if motors.is_empty() { "No motor".to_string() } else { motors.iter().map(|m| m.1.as_str()).collect::<Vec<_>>().join(" → ") }
}

/// Simulate-style configuration visibility picker at the bottom of the left panel.
fn configurations_section<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let rocket = ctx.doc.rocket();
    let configs = rocket.configurations();
    let active_id = rocket.active_config_id();
    let out = state.output();
    let (visible_count, total) = match out {
        Some(o) => (o.runs.iter().filter(|r| !state.hidden_configs.contains(&r.id)).count(), o.runs.len()),
        None => (configs.iter().filter(|c| !state.hidden_configs.contains(&c.id)).count(), configs.len()),
    };
    let rows: Vec<Element<'a, Message>> = configs
        .iter()
        .enumerate()
        .map(|(doc_idx, cfg)| config_row(state, rocket, cfg, doc_idx, active_id, out, visible_count))
        .collect();
    picker_section("CONFIGURATIONS", visible_count, total, rows)
}

/// Simulate-style flight visibility picker at the bottom of the left panel for Dispersion.
fn flights_section<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let rocket = ctx.doc.rocket();
    let flights = rocket.flights();
    let active_id = ctx.selected_flight.or_else(|| flights.first().map(|f| f.id)).unwrap_or(0);
    let out = state.output();
    let (visible_count, total) = match out {
        Some(o) => (o.runs.iter().filter(|r| !state.hidden_flights.contains(&r.id)).count(), o.runs.len()),
        None => (flights.iter().filter(|f| !state.hidden_flights.contains(&f.id)).count(), flights.len()),
    };
    let rows: Vec<Element<'a, Message>> = flights
        .iter()
        .enumerate()
        .map(|(doc_idx, flight)| flight_row(state, ctx, flight, doc_idx, active_id, out, visible_count))
        .collect();
    picker_section("FLIGHTS", visible_count, total, rows)
}

fn picker_section<'a>(title: &'a str, visible_count: usize, total: usize, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut head_row = row![ui::label(format!("{title} {visible_count}/{total}")), Space::new().width(Fill)].align_y(iced::Center);
    if visible_count < total {
        head_row = head_row.push(Element::from(push("Show all", Weight::Ghost).on_press(Message::ShowAllConfigs)));
    }
    let head = container(head_row).padding([SPACE_2, SPACE_3]);
    column![rule(), head, column(rows)].boxed()
}

fn config_row<'a>(
    state: &'a State,
    rocket: &'a Rocket,
    cfg: &'a Configuration,
    doc_idx: usize,
    active_id: bowshock_model::ConfigId,
    out: Option<&'a bowshock_app_core::aero::Output>,
    visible_count: usize,
) -> Element<'a, Message> {
    let run_match = out.and_then(|o| o.runs.iter().enumerate().find(|(_, r)| r.id == cfg.id));
    let plotted = out.is_none() || run_match.is_some();
    let color = config_color(run_match.map_or(doc_idx, |(i, _)| i));
    let visible = plotted && !state.hidden_configs.contains(&cfg.id);
    let no_data = run_match.is_some_and(|(_, r)| matches!(r.data, Data::Flutter(None) | Data::Dispersion(None)));
    let is_active = cfg.id == active_id;
    let name = run_match
        .map(|(_, r)| r.name.clone())
        .or_else(|| rocket.configuration_name(cfg.id))
        .unwrap_or_else(|| cfg.display_name());
    let motors = config_motors(rocket, cfg);
    let mut sub_parts: Vec<String> = Vec::new();
    if !cfg.name.is_empty() {
        sub_parts.push(motors);
    }
    if !plotted {
        sub_parts.push(if state.omitted > 0 && doc_idx >= 4 { "Over limit" } else { "Skipped" }.to_string());
    } else if no_data {
        sub_parts.push("No data".to_string());
    } else if let Some((_, r)) = run_match {
        if let Some(m) = r.max_mach {
            sub_parts.push(format!("M {m:.2}"));
        }
    }
    if plotted && !visible {
        sub_parts.push("Hidden".to_string());
    }
    if sub_parts.is_empty() {
        sub_parts.push(if is_active { "Active" } else { "Shown" }.to_string());
    }
    picker_row(cfg.id, name, sub_parts.join(" · "), color, plotted, visible, no_data, is_active, visible && visible_count == 1)
}

fn flight_row<'a>(
    state: &'a State,
    ctx: &'a Ctx,
    flight: &'a FlightDef,
    doc_idx: usize,
    active_id: bowshock_model::FlightId,
    out: Option<&'a bowshock_app_core::aero::Output>,
    visible_count: usize,
) -> Element<'a, Message> {
    let run_match = out.and_then(|o| o.runs.iter().enumerate().find(|(_, r)| r.id == flight.id));
    let plotted = out.is_none() || run_match.is_some();
    let color = config_color(run_match.map_or(doc_idx, |(i, _)| i));
    let visible = plotted && !state.hidden_flights.contains(&flight.id);
    let no_data = run_match.is_some_and(|(_, r)| matches!(r.data, Data::Dispersion(None)));
    let is_active = flight.id == active_id;
    let name = run_match.map(|(_, r)| r.name.clone()).unwrap_or_else(|| flight.name.clone());
    let motor = motor_label(ctx, &Spec::of(flight));
    let wind = units::with_unit_scaled(flight.conditions.wind_speed, Quantity::Velocity, ctx.units, 1);
    let mut sub_parts = vec![motor, wind];
    if !plotted {
        sub_parts.push(if state.omitted > 0 && doc_idx >= 4 { "Over limit" } else { "Skipped" }.to_string());
    } else if no_data {
        sub_parts.push("No data".to_string());
    }
    if plotted && !visible {
        sub_parts.push("Hidden".to_string());
    }
    picker_row(flight.id, name, sub_parts.join(" · "), color, plotted, visible, no_data, is_active, visible && visible_count == 1)
}

#[allow(clippy::too_many_arguments)]
fn picker_row<'a>(
    id: u64,
    name: String,
    sub: String,
    color: bowshock_ui::widgets::plot::SeriesColor,
    plotted: bool,
    visible: bool,
    no_data: bool,
    is_active: bool,
    last_visible: bool,
) -> Element<'a, Message> {
    let swatch = container(Space::new()).width(12).height(12).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        let c = color.resolve(t);
        if !plotted {
            container::Style { border: theme::frame(t.line_200), ..container::Style::default() }
        } else if visible {
            let fill = if no_data { c.scale_alpha(0.3) } else { c };
            container::Style { background: Some(Background::Color(fill)), border: theme::frame(fill), ..container::Style::default() }
        } else {
            container::Style { border: theme::frame(c.scale_alpha(0.45)), ..container::Style::default() }
        }
    });

    let title = text(name.clone())
        .size(TEXT_BODY)
        .font(if is_active && visible { SANS_SEMIBOLD } else { SANS })
        .style(if visible { theme::ink } else { theme::faint })
        .wrapping(text::Wrapping::None)
        .ellipsis(text::Ellipsis::End);
    let mut title_parts: Vec<Element<'a, Message>> = vec![title.boxed()];
    if is_active {
        title_parts.push(container(text("ACTIVE").font(MONO).size(9)).padding([0.0, 3.0]).style(theme::keycap).boxed());
    }
    let text_col = column![
        row(title_parts).spacing(SPACE_2).align_y(iced::Center),
        text(sub).font(MONO).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
    ]
    .spacing(1)
    .width(Fill);

    let content = row![swatch, text_col].spacing(SPACE_2).align_y(iced::Center);
    let mut entry = button(content)
        .width(Fill)
        .height(Fill)
        .padding(Padding { top: 0.0, right: SPACE_3, bottom: 0.0, left: SPACE_2 })
        .style(move |theme: &Theme, status| {
            let t = theme::tokens(theme);
            let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let bg = if !plotted {
                None
            } else if hot {
                Some(Background::Color(if visible { t.bg_400 } else { t.bg_300.scale_alpha(0.6) }))
            } else if visible && is_active {
                Some(Background::Color(t.bg_300))
            } else if visible {
                Some(Background::Color(t.bg_300.scale_alpha(0.5)))
            } else {
                None
            };
            button::Style { background: bg, text_color: if visible { t.ink } else { t.ink_faint }, ..button::Style::default() }
        });
    if plotted {
        entry = entry.on_press(Message::ToggleConfig(id));
    }

    let edge = container(Space::new()).width(EDGE_W).height(Fill).style(move |theme: &Theme| {
        let bg = is_active.then(|| {
            let c = theme::tokens(theme).accent;
            Background::Color(if visible { c } else { c.scale_alpha(0.35) })
        });
        container::Style { background: bg, ..container::Style::default() }
    });
    let row_box = container(row![edge, entry].align_y(iced::Center)).width(Fill).height(Length::Fixed(CONFIG_ROW_H));
    let tip_text = if !plotted {
        format!("{name} · not included in plots")
    } else if !visible {
        format!("Show {name} in plots")
    } else if last_visible {
        format!("Showing only {name} · click to show all")
    } else {
        format!("Hide {name} from plots")
    };
    let tip = container(text(tip_text).size(TEXT_BODY)).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
    tooltip(row_box, tip).position(tooltip::Position::Right).gap(SPACE_1).boxed()
}

fn analyses(state: &State) -> Element<'_, Message> {
    let rows: Vec<Element<'_, Message>> = Analysis::ALL
        .iter()
        .map(|&a| {
            let active = a == state.analysis;
            let content = row![text(a.name()).size(TEXT_BODY), Space::new().width(Fill), text(a.hint()).font(MONO).size(TEXT_LABEL).style(theme::faint)]
                .align_y(iced::Center);
            let entry = button(content).width(Fill).height(ROW_H).padding([0.0, SPACE_3]).on_press(Message::Select(a)).style(move |theme: &Theme, status| {
                let t = theme::tokens(theme);
                let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: if active {
                        Some(t.bg_300.into())
                    } else if hot {
                        Some(t.bg_400.into())
                    } else {
                        None
                    },
                    text_color: t.ink,
                    border: iced::Border::default(),
                    ..button::Style::default()
                }
            });
            let edge = container(Space::new()).width(2).height(ROW_H).style(theme::underline(active));
            column![row![edge, entry], rule()].boxed()
        })
        .collect();
    column![rule(), column(rows)].boxed()
}

/// What the centre shows of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Plots,
    Table,
    #[cfg(feature = "cfd")]
    Flow,
}

/// The view switch under the analyses: Plots, Table and, with CFD on, the Flow field of a solved table.
fn view_switch<'a>(state: &'a State, #[cfg(feature = "cfd")] ctx: &Ctx) -> Element<'a, Message> {
    let shown = if state.show_table { Shown::Table } else { Shown::Plots };
    #[cfg(feature = "cfd")]
    let shown = if state.flow.open { Shown::Flow } else { shown };
    let options = vec![(Shown::Plots, "Plots".to_string(), None), (Shown::Table, "Table".to_string(), None)];
    #[cfg(feature = "cfd")]
    let (options, blocked) = {
        let flow = super::cfd::flow_reason(state);
        let mut options = options;
        if ctx.cfd_enabled() {
            options.push((Shown::Flow, "Flow field".to_string(), flow.map(str::to_string)));
        }
        (options, flow.is_some())
    };
    segmented_dense_tips(
        options,
        shown,
        move |s| match s {
            Shown::Plots => Message::Table(false),
            Shown::Table => Message::Table(true),
            #[cfg(feature = "cfd")]
            Shown::Flow if blocked => Message::Ignore,
            #[cfg(feature = "cfd")]
            Shown::Flow => Message::Flow(crate::analyze::flow_view::Msg::Open(true)),
        },
        Dense { height: CONTROL_H, pad: SPACE_3 - 2.0, size: 12.0 },
    )
}

pub(super) fn bubble<'a>(tip: &'a str) -> Element<'a, Message> {
    container(text(tip).size(TEXT_BODY)).width(260).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t)).boxed()
}

/// The methods the analysis offers (the Monte Carlo flies on Extended, or on the CFD table).
fn methods_for(analysis: Analysis, cfd: bool) -> Vec<Method> {
    let mut methods = vec![Method::Barrowman, Method::Extended];
    if analysis == Analysis::Dispersion {
        methods = vec![Method::Extended];
    }
    #[cfg(feature = "cfd")]
    if cfd {
        methods.push(Method::CfdTable);
    }
    #[cfg(not(feature = "cfd"))]
    let _ = cfd;
    methods
}

fn method<'a>(state: &'a State, #[cfg(feature = "cfd")] ctx: &'a Ctx) -> Element<'a, Message> {
    let mut cells: Vec<Element<'_, Message>> = Vec::new();
    #[cfg(feature = "cfd")]
    let methods = methods_for(state.analysis, ctx.cfd_enabled());
    #[cfg(not(feature = "cfd"))]
    let methods = methods_for(state.analysis, false);
    // Barrowman is not a choice of the Monte Carlo: Extended is what it flies on without a table.
    let current = if state.analysis == Analysis::Dispersion && state.method == Method::Barrowman { Method::Extended } else { state.method };
    for (i, m) in methods.iter().copied().enumerate() {
        if i > 0 {
            cells.push(container(Space::new()).width(1).height(CONTROL_H - 2.0).style(theme::hairline).boxed());
        }
        let active = m == current;
        // Every option an equal share of the strip, whichever are offered (CFD table only with CFD on).
        let b = button(text(m.name()).size(TEXT_BODY).width(Fill).align_x(iced::Center))
            .width(Fill)
            .height(CONTROL_H - 4.0)
            .padding([0.0, SPACE_3])
            .style(move |theme: &Theme, status| theme::segment(active)(theme, status))
            .on_press(Message::Method(m));
        let cell = column![b, container(Space::new()).width(Fill).height(2).style(theme::underline(active))].width(Fill);
        cells.push(tooltip(cell, bubble(m.tip())).position(tooltip::Position::Bottom).gap(SPACE_1).boxed());
    }
    let strip = container(row(cells).width(Fill)).width(Fill).padding(1).style(|theme: &Theme| theme::segmented_frame(theme));

    let compare = crate::analyze::supports_comparison(state.analysis).then(|| compare_menu(state, &methods));
    #[cfg(feature = "cfd")]
    let (lines, buttons, tail) = {
        let (lines, mut buttons, tail) = super::cfd::method_extras(state, ctx);
        buttons.extend(compare);
        (lines, buttons, tail)
    };
    #[cfg(not(feature = "cfd"))]
    let buttons: Vec<_> = compare.into_iter().collect();
    let actions = row(buttons).spacing(SPACE_2).align_y(iced::Center).wrap().vertical_spacing(SPACE_1);
    let mut col = column![strip].spacing(SPACE_2);
    #[cfg(feature = "cfd")]
    if !lines.is_empty() {
        col = col.push(column(lines).spacing(SPACE_1).boxed());
    }
    col = col.push(actions.boxed());
    #[cfg(feature = "cfd")]
    for element in tail {
        col = col.push(element);
    }
    col.boxed()
}

/// A text button that opens a menu: its caption and a caret.
fn menu_trigger<'a>(caption: String, id: &'static str, on_press: Message) -> Element<'a, Message> {
    let trigger = button(text(format!("{caption} ▾")).size(TEXT_BODY).wrapping(iced::widget::text::Wrapping::None))
        .padding([SPACE_1, SPACE_2])
        .on_press(on_press)
        .style(|theme: &Theme, status| theme::ghost(theme, status));
    container(trigger).id(iced::widget::Id::new(id)).boxed()
}

/// A menu: `trigger` and, while `open`, `items` under it; a press anywhere else closes it.
fn menu<'a>(trigger: Element<'a, Message>, open: bool, items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let list = open.then(move || container(column(items).spacing(SPACE_1)).width(MENU_W).padding(SPACE_1).style(|t: &Theme| theme::tooltip(t)));
    popover(trigger, list).position(popover::Position::Bottom).gap(SPACE_1).on_close(Message::CloseMenus).boxed()
}

/// One row of a menu: `label`, publishing `message`, or inert with `reason` as its tooltip.
fn menu_item<'a>(label: &'a str, message: Message, reason: Option<&'a str>) -> Element<'a, Message> {
    let item = push(label, Weight::Ghost).small().width(Fill);
    match reason {
        Some(reason) => item.disabled(reason).into(),
        None => item.on_press(message).into(),
    }
}

/// `Compare ▾`, the one entry point of a comparison: the other methods, another tool's results, and clearing it. What is compared
/// with is the caption.
fn compare_menu<'a>(state: &'a State, methods: &[Method]) -> Element<'a, Message> {
    let caption = state.compare.as_ref().map_or_else(|| "Compare".to_string(), |c| format!("Compare · {}", c.label()));
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    for m in methods.iter().copied().filter(|m| *m != state.method) {
        #[cfg(feature = "cfd")]
        let reason = (m == Method::CfdTable && !state.cfd_ready()).then_some(NO_CFD_TABLE);
        #[cfg(not(feature = "cfd"))]
        let reason = None;
        let label = match m {
            Method::Barrowman => "With Barrowman",
            Method::Extended => "With Extended",
            #[cfg(feature = "cfd")]
            Method::CfdTable => "With the CFD table",
        };
        items.push(menu_item(label, Message::CompareWith(m), reason));
    }
    items.push(rule());
    items.push(menu_item("OpenRocket results CSV…", Message::ImportCompare(Source::OpenRocket), None));
    items.push(menu_item("RASAero results CSV…", Message::ImportCompare(Source::RasAero), None));
    if state.compare.is_some() {
        items.push(rule());
        items.push(menu_item("Clear comparison", Message::ClearCompare, None));
    }
    menu(menu_trigger(caption, "compare-menu", Message::CompareMenu), state.compare_open, items)
}

/// A Conditions row: the label column and `control`.
pub(super) fn row_of<'a>(name: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    let label = container(text(name).size(TEXT_BODY).style(theme::muted)).width(LABEL_W).height(CONTROL_H).center_y(CONTROL_H);
    row![label, container(control).width(Fill)].spacing(SPACE_2).align_y(iced::Center).boxed()
}

fn mach_input<'a>(state: &'a State, field: MachField) -> Element<'a, Message> {
    let id = match field {
        MachField::Low => "mach-low",
        MachField::High => "mach-high",
        MachField::Fixed => "mach-fixed",
    };
    iced::widget::text_input("", &state.mach_text[field as usize])
        .id(iced::widget::Id::new(id))
        .on_input(move |s| Message::MachText(field, s))
        .on_submit(Message::MachCommit)
        .font(MONO)
        .size(TEXT_BODY)
        .padding([4.0, SPACE_2])
        .style(theme::input)
        .width(Fill)
        .boxed()
}

fn mach_controls<'a>(state: &'a State, mode: MachEdit) -> Element<'a, Message> {
    let fields = match mode {
        MachEdit::Range => row_of(
            "Mach range",
            row![mach_input(state, MachField::Low), muted("–", TEXT_BODY), mach_input(state, MachField::High)].spacing(SPACE_2).align_y(iced::Center).boxed(),
        ),
        MachEdit::Fixed => row_of("Mach", mach_input(state, MachField::Fixed)),
    };
    let dirty = state.mach_dirty();
    let button = push("Apply Mach", if dirty { Weight::Secondary } else { Weight::Ghost }).small();
    let apply: Element<'_, Message> = if dirty { button.on_press(Message::MachCommit).into() } else { button.disabled("The Mach values are applied").into() };
    let applied = match mode {
        MachEdit::Range => format!("Using {}–{}", state.cond.mach.0, state.cond.mach.1),
        MachEdit::Fixed => format!("Using {}", state.cond.mach_fixed),
    };
    let mut controls =
        column![fields, row![muted(applied, TEXT_LABEL), Space::new().width(Fill), apply].spacing(SPACE_1).align_y(iced::Center)].spacing(SPACE_1);
    if let Some(error) = state.mach_error() {
        controls = controls.push(text(error).size(TEXT_LABEL).style(theme::colored(|t| t.err)).boxed());
    }
    controls.boxed()
}

fn conditions<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let c = &state.cond;
    let units = &ctx.units;
    let burnout = row_of("CG for margin", bowshock_ui::widgets::segmented::segmented(&[(false, "Liftoff"), (true, "Burnout")], c.burnout, Message::Burnout));
    // The presets, then the custom roughness: as it is when one is chosen (`Custom (60 µm)`), else `Custom…`, which starts at 60 µm.
    let mut finishes: Vec<FinishItem> = FINISHES.iter().map(|f| FinishItem(*f, f.to_string())).collect();
    finishes.push(match c.finish.custom() {
        Some(_) => FinishItem(c.finish, c.finish.to_string()),
        None => FinishItem(FinishChoice::CUSTOM_START, "Custom…".to_string()),
    });
    let mut finish =
        vec![row_of("Finish", field::select(finishes, Some(FinishItem(c.finish, c.finish.to_string())), |item: FinishItem| Message::Finish(item.0)))];
    if let Some(nm) = c.finish.custom() {
        finish.push(
            unit_input("Roughness", f64::from(nm) * 1e-9, Quantity::Roughness, units)
                .label_width(LABEL_W)
                .on_commit(Message::FinishRoughness)
                .on_scrub(Message::FinishRoughness)
                .into(),
        );
    }
    let input = |label: &'static str, value: f64, quantity: Quantity, on: fn(f64) -> Message| -> Element<'a, Message> {
        unit_input(label, value, quantity, units).label_width(LABEL_W).on_commit(on).on_scrub(on).into()
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if let Some(mode) = state.mach_group() {
        rows.push(mach_controls(state, mode));
    }
    match state.analysis {
        Analysis::Aerodynamics | Analysis::Drag => {
            let alpha = unit_input("Angle of attack", c.alpha, Quantity::Angle, units).label_width(LABEL_W).on_commit(Message::Alpha).on_scrub(Message::Alpha);
            rows.push(match state.method {
                Method::Barrowman => alpha.hint("Barrowman ignores the angle (α = 0)").into(),
                #[cfg(feature = "cfd")]
                Method::CfdTable => alpha.hint(bowshock_app_core::cfd_wording::alpha_hint(state.cfd.angles)).into(),
                Method::Extended => alpha.into(),
            });
            rows.push(input("Altitude", c.altitude, Quantity::Altitude, Message::Altitude));
            #[cfg(feature = "cfd")]
            rows.extend(super::cfd::angles_row(state));
            rows.push(burnout);
            rows.extend(finish);
        }
        Analysis::Stability => {
            #[cfg(feature = "cfd")]
            rows.extend(super::cfd::angles_row(state));
            rows.push(input("Largest angle", c.alpha_max, Quantity::Angle, Message::AlphaMax));
            rows.push(burnout);
            rows.extend(finish);
        }
        Analysis::Altitude => {
            rows.push(
                unit_input("Angle of attack", c.alpha, Quantity::Angle, units).label_width(LABEL_W).on_commit(Message::Alpha).on_scrub(Message::Alpha).into(),
            );
            rows.extend(finish);
        }
        Analysis::Dispersion => {
            rows.push(row_of("Runs", bowshock_ui::widgets::segmented::segmented(&[(50, "50"), (100, "100"), (200, "200")], c.runs, Message::Runs)));
            rows.push(muted("Uses each flight's motor and weather from Simulate", TEXT_LABEL));
        }
        Analysis::Flutter | Analysis::Optimize => {}
    }
    column(rows).spacing(SPACE_2).boxed()
}

#[cfg(test)]
mod method_tests {
    use super::*;

    #[test]
    fn the_curves_offer_barrowman_and_extended() {
        for a in [Analysis::Aerodynamics, Analysis::Stability, Analysis::Drag] {
            assert_eq!(&methods_for(a, false)[..], &[Method::Barrowman, Method::Extended]);
        }
        assert_eq!(methods_for(Analysis::Dispersion, false), vec![Method::Extended], "the Monte Carlo flies on Extended");
    }
}
