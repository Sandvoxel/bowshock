//! Drawing of the Analyze screen: the left panel (analyses and their view, method, conditions), the centre (a bar of the plots'
//! tools, the linked plots, the landing map, the table) and the right panel (values at the cursor, an accordion).
//!
//! One home for each thing: the numbers are the right panel's (the plots carry none), its rows are the legend, the view switch
//! (Plots, Table) sits under the analyses it changes, exports are one menu, comparisons one menu, and what a screen has to say once
//! (a rocket with nothing to analyse, what the keys do) is said once.

use std::time::Instant;

use iced::widget::{button, column, container, popover, responsive, row, scrollable, text, tooltip, Space};
use iced::{alignment, Element, Fill, Length, Theme, Widget};

use super::cfd;
use super::compute::{Analysis, FinishChoice, Method, Output};
use super::import::Source;
use super::plots::Built;
use super::readout::{Row, Tag};
use super::{MachField, Message, State};
use crate::app::{ui, Ctx};
use crate::theme::{self, MONO, SANS_SEMIBOLD};
use crate::tokens::{BIN_W, CONTROL_H, RAIL_W, RIGHT_PANEL_W, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use crate::units::Quantity;
use crate::widgets::accordion;
use crate::widgets::button::{button as push, Weight};
use crate::widgets::chip::{chip, Severity};
use crate::widgets::empty::empty;
use crate::widgets::field::{self, rule};
use crate::widgets::glyph::Tone;
use crate::widgets::ground_track::GroundTrackView;
use crate::widgets::plot::{self, PlotView, Readout, SeriesColor};
use crate::widgets::segmented::{segmented_dense_tips, Dense};
use crate::widgets::tip::Tip;
use crate::widgets::unit_input::unit_input;
use bowshock_model::CfdGrid;

/// Width of the label column of the Conditions rows (wider than the inspector's: "Angle of attack" must fit).
const LABEL_W: f32 = 112.0;
/// Height of an analyses list row.
const ROW_H: f32 = 36.0;
/// Width of an open menu (`Export`, `Compare`).
const MENU_W: f32 = 232.0;
/// A value longer than this many characters is set under its label, wrapped, instead of beside it.
const LONG_VALUE: usize = 16;

static FINISHES: [FinishChoice; 6] = FinishChoice::ALL;

const RASAERO_REASON: &str = "RASAero's .CDX1 is a proprietary project format; exporting it is not implemented";
const NO_CFD_TABLE: &str = "Solve the CFD table first: choose CFD table";
const NO_PARTS: &str = "the rocket has no parts";

/// What the Flutter analysis is, said once behind its `i`.
const FLUTTER_ABOUT: &str = "Martin (NACA TN 4197) bending–torsion estimate, preliminary-design accuracy. The flutter speed of each fin set comes from its planform, thickness and the shear modulus of its stock, in the air at every moment of the flight up to apogee, and is set against the rocket's speed; the lowest ratio decides. The fin root is taken as clamped, as for a glued or through-the-wall fin; a tab earns no credit.";
/// What the Monte Carlo varies, said once behind its `i`.
const DISPERSION_ABOUT: &str =
    "Each run flies the rocket with its inputs varied at random by one-sigma spreads: wind 1 m/s and 10°, rail tilt 1°, thrust 3 %, drag 5 %, dry mass 2 %.";

/// Whether there is nothing to analyse (the rocket cannot be built): the screen says so once and shows nothing else of the analysis.
fn nothing(state: &State) -> bool {
    state.analysis != Analysis::Optimize && state.error.is_some()
}

/// The whole screen.
pub fn screen<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let panel = |content: Element<'a, Message>, width: f32| container(content).width(width).height(Fill).style(theme::panel);
    let mut cells = vec![panel(left(state, ctx), RAIL_W + BIN_W).boxed(), container(centre(state, ctx)).width(Fill).height(Fill).style(plot::surface).boxed()];
    // The values at the cursor have nothing to say before a result and none in the table, where there is no cursor.
    if state.analysis == Analysis::Optimize || (state.readout.is_some() && !state.show_table) {
        cells.push(panel(right(state, ctx), RIGHT_PANEL_W).boxed());
    }
    row(cells).height(Fill).boxed()
}

fn muted<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Element<'a, Message> {
    text(s).size(size).style(theme::muted).boxed()
}

// ---------------------------------------------------------------------------------------------------------------------
// Left
// ---------------------------------------------------------------------------------------------------------------------

fn left<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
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
            body.push(container(view_switch(state, ctx)).padding([SPACE_2, SPACE_3]).boxed());
        }
        if super::has_method(state.analysis, ctx.cfd_enabled()) {
            body.extend([head("METHOD", true), padded(method(state, ctx))]);
        }
        // Fin flutter has no conditions: the screen has nothing to ask for.
        if state.analysis != Analysis::Flutter {
            body.extend([head("CONDITIONS", true), padded(conditions(state, ctx))]);
        }
        body.push(Space::new().height(SPACE_3).boxed());
    }
    scrollable(column(body).spacing(SPACE_1)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed()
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
    Flow,
}

/// The view switch under the analyses: Plots, Table and, with CFD on, the Flow field of a solved table.
fn view_switch<'a>(state: &'a State, ctx: &Ctx) -> Element<'a, Message> {
    let shown = if state.flow.open {
        Shown::Flow
    } else if state.show_table {
        Shown::Table
    } else {
        Shown::Plots
    };
    let mut options = vec![(Shown::Plots, "Plots".to_string(), None), (Shown::Table, "Table".to_string(), None)];
    let flow = flow_reason(state);
    if ctx.cfd_enabled() {
        options.push((Shown::Flow, "Flow field".to_string(), flow.map(str::to_string)));
    }
    let blocked = flow.is_some();
    segmented_dense_tips(
        options,
        shown,
        move |s| match s {
            Shown::Plots => Message::Table(false),
            Shown::Table => Message::Table(true),
            Shown::Flow if blocked => Message::Ignore,
            Shown::Flow => Message::Flow(super::flow_view::Msg::Open(true)),
        },
        Dense { height: CONTROL_H, pad: SPACE_3 - 2.0, size: 12.0 },
    )
}

/// Why the flow fields of the CFD table cannot be shown (`None` when they can): the flow of each point the solver left.
fn flow_reason(state: &State) -> Option<&'static str> {
    let cfd = state.method == Method::CfdTable && super::uses_cfd(state.analysis);
    let table = state.cfd.table.as_ref().filter(|_| state.cfd_ready());
    match table {
        _ if !cfd => Some("Choose the CFD table method: the flow fields are what the solver left of each point"),
        _ if state.cfd.solving.is_some() => Some("A solve is running: its flow is on show"),
        None => Some("Solve the CFD table first"),
        Some(t) if !state.cfd.fields.has_any(t) => {
            Some("No flow fields for this table: it was loaded from a file or its geometry changed. Re-solve to see them")
        }
        Some(_) => None,
    }
}

fn bubble<'a>(tip: &'a str) -> Element<'a, Message> {
    container(text(tip).size(TEXT_BODY)).width(260).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t)).boxed()
}

/// The methods the analysis offers (the Monte Carlo flies on Extended, or on the CFD table).
fn methods_for(analysis: Analysis, cfd: bool) -> Vec<Method> {
    match (analysis, cfd) {
        (Analysis::Dispersion, _) => vec![Method::Extended, Method::CfdTable],
        (_, true) => vec![Method::Barrowman, Method::Extended, Method::CfdTable],
        (_, false) => vec![Method::Barrowman, Method::Extended],
    }
}

fn method<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let mut cells: Vec<Element<'_, Message>> = Vec::new();
    let methods = methods_for(state.analysis, ctx.cfd_enabled());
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

    // The CFD table says where it comes from, line by line; the other methods have nothing to add here (how many points and how long
    // they took is behind the `?` above the plots).
    let cfd_line = ctx.cfd_enabled() && state.method == Method::CfdTable && super::uses_cfd(state.analysis);
    let mut lines: Vec<Element<'_, Message>> = Vec::new();
    if cfd_line {
        lines.extend(super::solve_view::compact(state));
        lines.extend(cfd_lines(state).into_iter().map(|l| muted(l, 12.0)));
    }
    let solving = cfd_line && state.cfd.solving.is_some();
    let stale = cfd_line && state.solve_status() == cfd::Status::Stale;
    let cancelling = state.cfd.solving.as_ref().is_some_and(|s| s.cancelling);
    let resolve: Element<'_, Message> = if solving && cancelling {
        push("Cancelling…", Weight::Secondary).disabled("The solver is ending the run in flight").into()
    } else if solving {
        push("Cancel", Weight::Secondary).on_press(Message::CfdCancel).into()
    } else {
        push("Re-solve", if stale { Weight::Primary } else { Weight::Secondary }).on_press(Message::Resolve).into()
    };
    let mut buttons: Vec<Element<'_, Message>> = if ctx.cfd_enabled() { vec![resolve] } else { Vec::new() };
    let shown = matches!(state.cfd.status, cfd::Status::Fresh | cfd::Status::Stale);
    let solved_grid = state.cfd.table.as_ref().map(|t| t.grid);
    if cfd_line && !solving && shown && solved_grid.is_some_and(|g| g != CfdGrid::Draft) && cfd::solves_3d() {
        let quick: Element<'_, Message> = push("Quick", Weight::Secondary).on_press(Message::Quick).into();
        buttons.push(tooltip(quick, bubble(cfd::DRAFT_TOOLTIP)).position(tooltip::Position::Bottom).gap(SPACE_1).boxed());
    }
    if cfd_line && !solving && shown && matches!(solved_grid, Some(CfdGrid::Coarse | CfdGrid::Draft)) {
        let refine: Element<'_, Message> = push("Refine", Weight::Secondary).on_press(Message::Refine).into();
        buttons.push(
            tooltip(refine, bubble("Re-solve on the medium grid: about 3.5x slower, Cd about 1 % different"))
                .position(tooltip::Position::Bottom)
                .gap(SPACE_1)
                .boxed(),
        );
    }
    buttons.push(compare_menu(state, &methods));
    let actions = row(buttons).spacing(SPACE_2).align_y(iced::Center);
    let mut col = column![strip].spacing(SPACE_2);
    if !lines.is_empty() {
        col = col.push(column(lines).spacing(SPACE_1).boxed());
    }
    col = col.push(actions.boxed());
    #[cfg(feature = "cfd")]
    if cfd_line {
        col = col.push(runs_on(ctx));
    }
    if let Some(stopped) = state.cfd.stopped.as_ref().filter(|s| cfd_line && !solving && s.table.is_some()) {
        let keep: Element<'_, Message> = push(&stopped.keep_label, Weight::Primary).on_press(Message::CfdKeep).into();
        let discard: Element<'_, Message> = push("Discard", Weight::Secondary).on_press(Message::CfdDiscard).into();
        // the label with the 3D angles in it is too long to leave room for Discard beside it in the narrow panel
        col = col.push(if stopped.keep_label.chars().count() > 22 {
            column![keep, discard].spacing(SPACE_2).boxed()
        } else {
            row![keep, discard].spacing(SPACE_2).boxed()
        });
    }
    col.boxed()
}

/// A text button that opens a menu: its caption and a caret.
fn menu_trigger<'a>(caption: String, id: &'static str, on_press: Message) -> Element<'a, Message> {
    let trigger = button(text(format!("{caption} ▾")).size(TEXT_BODY))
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
    let caption = state.compare.as_ref().map_or_else(|| "Compare".to_string(), |c| format!("Comparing with {}", c.label()));
    let mut items: Vec<Element<'a, Message>> = Vec::new();
    for m in methods.iter().copied().filter(|m| *m != state.method) {
        let reason = (m == Method::CfdTable && !state.cfd_ready()).then_some(NO_CFD_TABLE);
        let label = match m {
            Method::Barrowman => "With Barrowman",
            Method::Extended => "With Extended",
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

/// `Export ▾`: the numbers as a CSV, and the other tools' formats.
fn export_menu<'a>(state: &'a State, ctx: &Ctx) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> =
        vec![menu_item("CSV", Message::ExportCsv, None), menu_item("RASAero .CDX1", Message::Ignore, Some(RASAERO_REASON))];
    if ctx.cfd_enabled() {
        let reason = state.cfd.table.is_none().then_some("Solve a CFD table first");
        items.push(menu_item("OpenRocket CFD tables", Message::ExportOpenRocket, reason));
    }
    menu(menu_trigger("Export".to_string(), "export-menu", Message::ExportMenu), state.export_open, items)
}

/// `Runs on: This computer`, `Runs on: <gpu> on <host>` or `Runs on: Shared: 3 machines`, and the button that opens Preferences at Compute.
#[cfg(feature = "cfd")]
fn runs_on<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let place = ctx.compute.runs_on(&ctx.compute_devices);
    let change: Element<'_, Message> = push("Change…", Weight::Ghost).on_press(Message::OpenPrefs).small().into();
    row![muted(format!("Runs on: {place}"), 12.0), change].spacing(SPACE_2).align_y(iced::Center).boxed()
}

/// The provenance of the CFD table method, line by line: the solve in progress, or what the table is and was not (the kit's
/// `42 Mach × 9 AoA points · solved on GPU (Luma) · 6 min ago`: here the drag at zero incidence and, when the solve took them, the 3D
/// angles), then why the plots show another method if they do. What each part comes from is worded in [`cfd`] (`wording.rs`).
pub(super) fn cfd_lines(state: &State) -> Vec<String> {
    let cfd = &state.cfd;
    let base = state.base_method.name();
    let mut lines = Vec::new();
    if cfd.solving.is_some() {
        // the solve's own block (solve_view::compact) says where it is
    } else {
        match &cfd.status {
            cfd::Status::Unsupported(why) => {
                lines.push(format!("CFD table unavailable: {why}."));
                lines.push(format!("Showing {base} instead."));
            }
            cfd::Status::Missing => {
                lines.push(match &cfd.failed {
                    Some((_, why)) => format!("No CFD table: {why}."),
                    None => "No CFD table yet.".to_string(),
                });
                lines.push(format!("Showing {base} until one is solved; Re-solve starts a solve."));
            }
            cfd::Status::Fresh | cfd::Status::Stale => {
                lines.extend(cfd.failed.iter().filter(|(_, why)| why != "solve cancelled").map(|(_, why)| format!("Solve stopped: {why}")));
            }
        }
    }
    if let Some((out, info)) = state.output().and_then(|o| o.cfd.as_ref().map(|i| (o, i))) {
        if let Some((_, summary)) = cfd.summary.as_ref().filter(|(key, _)| cfd.table.as_ref().is_some_and(|t| t.key == *key)) {
            lines.push(summary.clone());
        }
        let table = cfd.table.as_deref();
        let partial = table.and_then(|t| cfd::partial_of(&cfd.plan, t, state.cond.altitude, state.cond.mach));
        let angles_partial = table.and_then(|t| t.lift.as_ref()).and_then(|l| cfd::lift_partial_of(&cfd.plan, l, state.cond.mach));
        let verdict = state.solve_status();
        let stale = if partial.is_some() || angles_partial.is_some() {
            "partial · "
        } else if verdict == cfd::Status::Stale {
            "stale · "
        } else {
            ""
        };
        let lift = cfd::lift_status(&cfd.plan, table.and_then(|t| t.lift.as_ref()), state.cond.mach);
        let fresh_lift = lift == cfd::Status::Fresh;
        let shown_lift = table.and_then(|t| t.lift.as_ref()).filter(|_| fresh_lift || angles_partial.is_some());
        let points = match out.analysis {
            super::Analysis::Stability => format!("{} · at Mach {:.2}", cfd::table_points(info.nodes, shown_lift), out.conditions.mach_fixed),
            _ => cfd::table_points(info.nodes, shown_lift),
        };
        let grid = match info.grid {
            CfdGrid::Coarse => "coarse",
            CfdGrid::Draft => "draft",
            CfdGrid::Medium => "medium",
        };
        let below = info.scaled_below.map_or_else(String::new, |m| format!(" · M<{m:.1} scaled from Extended"));
        lines.push(format!("{stale}{points} · solved on {} · {grid} grid · {}{below}", info.backend, cfd::ago(info.solved_at)));
        if info.grid == CfdGrid::Draft && cfd.solving.is_some() {
            lines.push(cfd::REFINING_NOTE.to_string());
        }
        if partial.is_some() || angles_partial.is_some() {
            lines.push(cfd::PARTIAL_ACTION.to_string());
        } else if verdict == cfd::Status::Stale {
            lines.push(cfd::stale_reason(cfd.status == cfd::Status::Stale, table.is_some_and(|t| t.lift.is_none()), lift == cfd::Status::Stale));
        }
        lines.push(if fresh_lift { cfd::stability_from_3d() } else { cfd::stability_from_extended() });
        lines.extend(info.fallback.iter().map(|why| format!("The GPU was not used: {why}.")));
        lines.extend(info.notes.iter().cloned());
        if fresh_lift {
            lines.extend(table.and_then(|t| t.lift.as_ref()).into_iter().flat_map(|l| l.notes.iter().cloned()));
        }
    } else if matches!(cfd.status, cfd::Status::Fresh | cfd::Status::Stale) && cfd.solving.is_none() {
        lines.push(format!("The stored table does not cover this Mach range. Showing {base} instead; Re-solve for this range."));
    }
    lines
}

/// A Conditions row: the label column and `control`.
fn row_of<'a>(name: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    let label = container(text(name).size(TEXT_BODY).style(theme::muted)).width(LABEL_W).height(CONTROL_H).center_y(CONTROL_H);
    row![label, container(control).width(Fill)].spacing(SPACE_2).align_y(iced::Center).boxed()
}

fn mach_input<'a>(state: &'a State, field: MachField) -> Element<'a, Message> {
    iced::widget::text_input("", &state.mach_text[field as usize])
        .on_input(move |s| Message::MachText(field, s))
        .on_submit(Message::MachCommit)
        .font(MONO)
        .size(TEXT_BODY)
        .padding([4.0, SPACE_2])
        .style(theme::input)
        .width(Fill)
        .boxed()
}

/// The option to leave the 3D angles out of the CFD solve: a drag-only table is much quicker. Only with the CFD table method.
fn angles_row(state: &State) -> Option<Element<'_, Message>> {
    if state.method != Method::CfdTable {
        return None;
    }
    let strip = crate::widgets::segmented::segmented(&[(true, "On"), (false, "Off")], state.cfd.angles, Message::Angles);
    let tip: Element<'_, Message> = tooltip(strip, bubble(cfd::angles_tip())).position(tooltip::Position::Bottom).gap(SPACE_1).boxed();
    Some(row_of(cfd::ANGLES_LABEL, tip))
}

fn conditions<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let c = &state.cond;
    let units = &ctx.units;
    let burnout = row_of("CG for margin", crate::widgets::segmented::segmented(&[(false, "Liftoff"), (true, "Burnout")], c.burnout, Message::Burnout));
    let finish = row_of("Finish", field::select(&FINISHES[..], Some(c.finish), Message::Finish));
    let input = |label: &'static str, value: f64, quantity: Quantity, on: fn(f64) -> Message| -> Element<'a, Message> {
        unit_input(label, value, quantity, units).label_width(LABEL_W).on_commit(on).on_scrub(on).into()
    };
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    match state.analysis {
        Analysis::Aerodynamics | Analysis::Drag => {
            rows.push(row_of(
                "Mach range",
                row![mach_input(state, MachField::Low), muted("–", TEXT_BODY), mach_input(state, MachField::High)]
                    .spacing(SPACE_2)
                    .align_y(iced::Center)
                    .boxed(),
            ));
            let alpha = unit_input("Angle of attack", c.alpha, Quantity::Angle, units).label_width(LABEL_W).on_commit(Message::Alpha).on_scrub(Message::Alpha);
            rows.push(match state.method {
                Method::Barrowman => alpha.hint("Barrowman ignores the angle (α = 0)").into(),
                Method::CfdTable => alpha.hint(cfd::alpha_hint(state.cfd.angles)).into(),
                Method::Extended => alpha.into(),
            });
            rows.push(input("Altitude", c.altitude, Quantity::Altitude, Message::Altitude));
            rows.extend(angles_row(state));
            rows.push(burnout);
            rows.push(finish);
        }
        Analysis::Stability => {
            rows.push(row_of("Mach", mach_input(state, MachField::Fixed)));
            rows.extend(angles_row(state));
            rows.push(input("Largest angle", c.alpha_max, Quantity::Angle, Message::AlphaMax));
            rows.push(burnout);
            rows.push(finish);
        }
        Analysis::Dispersion => {
            rows.push(row_of("Runs", crate::widgets::segmented::segmented(&[(50, "50"), (100, "100"), (200, "200")], c.runs, Message::Runs)));
            rows.push(input("Mean wind", c.wind, Quantity::Velocity, Message::Wind));
        }
        Analysis::Flutter | Analysis::Optimize => {}
    }
    column(rows).spacing(SPACE_2).boxed()
}

/// `just now`, `12 s ago`, `3 min ago`.
fn ago(at: Instant) -> String {
    let s = at.elapsed().as_secs();
    match s {
        0..=4 => "just now".to_string(),
        5..=59 => format!("{s} s ago"),
        _ => format!("{} min ago", s / 60),
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Centre
// ---------------------------------------------------------------------------------------------------------------------

fn framed<'a>(content: Element<'a, Message>) -> Element<'a, Message> {
    container(content).width(Fill).height(Fill).style(theme::ground).boxed()
}

fn centred<'a>(message: &'static str) -> Element<'a, Message> {
    container(text(message).size(TEXT_BODY).style(theme::muted)).center(Fill).boxed()
}

fn centre<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    if state.analysis == Analysis::Optimize {
        return state.optimize.centre(ctx);
    }
    // Nothing to analyse: one message and the one way out. The method, conditions and exports have nothing to act on.
    if let Some(why) = &state.error {
        let message = format!("Cannot analyse: {why}");
        let block = empty(message).action("Go to Build", Message::GoToBuild);
        return if why == NO_PARTS { block.into() } else { block.tone(Tone::Err).into() };
    }
    if let Some(solving) = super::solve_view::centre(state, ctx) {
        return solving;
    }
    if let Some(flow) = super::flow_view::centre(state, ctx) {
        return flow;
    }
    let (Some(out), Some(built)) = (state.output(), state.built.as_ref()) else {
        return centred("Solving…");
    };
    let body: Element<'a, Message> = if state.show_table {
        container(framed(table(state))).padding([0.0, SPACE_3]).height(Fill).boxed()
    } else if out.analysis == Analysis::Dispersion {
        dispersion(state, built)
    } else {
        container(
            PlotView::new(&built.group, &state.plot)
                .selection_chip(true)
                .readout(Readout::Off)
                .names_on_hover(true)
                .last_x_labels_only(true)
                .element()
                .map(Message::Plot),
        )
        .width(Fill)
        .height(Fill)
        .boxed()
    };
    column![bar(state, ctx, out, built), body].height(Fill).boxed()
}

/// The bar over the plots, the tools of the plots and the only words about them: what the analysis is (behind an `i`), the zoom
/// breadcrumb while zoomed, what the shading is, the CP and CG overlay, `Export` and the `?` with what the keys do.
fn bar<'a>(state: &'a State, ctx: &Ctx, out: &'a Output, built: &'a Built) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> = Vec::new();
    let about = match out.analysis {
        Analysis::Flutter => Some(("how this is estimated", "flutter_about", FLUTTER_ABOUT)),
        Analysis::Dispersion => Some(("what varies", "dispersion_about", DISPERSION_ABOUT)),
        _ => None,
    };
    if let Some((label, key, paragraph)) = about {
        cells.push(muted(label, TEXT_LABEL));
        cells.push(state.infos.view(key, paragraph, Message::Info));
    }
    // The zoom breadcrumb is there only while zoomed: the full range is what the axis already says.
    if !state.show_table && state.plot.is_zoomed() {
        cells.push(plot::header_parts(&built.group, &state.plot, true).0.map(Message::Plot).boxed());
    }
    cells.push(Space::new().width(Fill).boxed());
    if !state.show_table {
        if let Some(beyond) = &built.beyond {
            cells.push(text(beyond.as_str()).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed());
        }
    }
    if state.omitted > 0 {
        cells.push(chip(Severity::Info, format!("Showing {} of {} configurations", out.runs.len(), out.runs.len() + state.omitted)).into());
    }
    if let Some(note) = &state.skipped_note {
        cells.push(chip(Severity::Warn, note.as_str()).into());
    }
    if !state.show_table && matches!(out.analysis, Analysis::Aerodynamics | Analysis::Stability) {
        let on = state.show_cpcg;
        let toggle = push("CP · CG", if on { Weight::Secondary } else { Weight::Ghost })
            .small()
            .tooltip(if on { "Hide the CP and CG curves" } else { "Draw the CP and CG curves under the margin plot" })
            .on_press(Message::CpCg(!on));
        cells.push(toggle.into());
    }
    cells.push(export_menu(state, ctx));
    if !state.show_table {
        cells.push(help_mark(state, out, built));
    }
    container(row(cells).spacing(SPACE_3).align_y(alignment::Vertical::Center)).padding([SPACE_2, SPACE_3]).width(Fill).boxed()
}

/// The `?`: what the keys and the pointer do on the plots, what the lines are that the panel does not list, and how the numbers
/// were made.
fn help_mark<'a>(state: &State, out: &Output, built: &Built) -> Element<'a, Message> {
    let mut tip = Tip::new("Reading the plots");
    if out.analysis != Analysis::Dispersion {
        tip = tip.body("Move over a plot: the guide line follows, and the values at that point are in the right panel.");
    }
    tip = tip.body("Drag along the x axis to select a range, Enter zooms to it, Esc steps back, a double-click returns to the full range.");
    for line in &built.help {
        tip = tip.body(line.clone());
    }
    let busy = if state.pending { "solving…".to_string() } else { state.computed_at.map_or_else(String::new, ago) };
    let took = if out.elapsed.as_millis() < 1000 { format!("{} ms", out.elapsed.as_millis().max(1)) } else { format!("{:.1} s", out.elapsed.as_secs_f64()) };
    tip = tip.line(format!("{} · computed on CPU in {took} · {busy}", out.points_text()));
    let mark: Element<'a, Message> =
        container(text("?").font(MONO).size(TEXT_LABEL).style(theme::muted)).padding([2.0, SPACE_2]).style(theme::outlined(|t| t.line_200)).boxed();
    tip.over(mark, tooltip::Position::Bottom)
}

fn dispersion<'a>(state: &'a State, built: &'a Built) -> Element<'a, Message> {
    let map: Element<'a, Message> = match &built.ground {
        Some(ground) => {
            framed(GroundTrackView::new(ground, None).ring_labels(false).scale_bar(true).names_on_hover(true).element().map(|_| Message::Ignore).boxed())
        }
        None => Space::new().boxed(),
    };
    let caption = |s: &'static str| -> Element<'a, Message> { container(ui::label(s)).padding([SPACE_2, SPACE_3]).boxed() };
    column![
        caption("LANDING SCATTER · 95 % ELLIPSE · PAD AT CENTRE"),
        container(map).padding([0.0, SPACE_3]).height(Length::FillPortion(3)),
        container(
            PlotView::new(&built.group, &state.plot)
                .selection_chip(true)
                .readout(Readout::Off)
                .names_on_hover(true)
                .last_x_labels_only(true)
                .element()
                .map(Message::Plot)
        )
        .padding([SPACE_2, 0.0])
        .width(Fill)
        .height(Length::FillPortion(2)),
    ]
    .height(Fill)
    .boxed()
}

/// Width in px of a character of the table's 12 px mono text, and the padding each side of a column: roomy while the table fits
/// the centre, tight when it would not (it then scrolls sideways for the rest).
const CHAR_W: f32 = 7.4;
const CELL_PAD: f32 = 8.0;
const CELL_PAD_TIGHT: f32 = 4.0;
/// Room kept at the right of the table for the vertical scroll bar, so the last column is never under it.
const SCROLL_GUTTER: f32 = 12.0;

fn table<'a>(state: &'a State) -> Element<'a, Message> {
    let Some(table) = &state.table else { return Space::new().boxed() };
    // Each column is as wide as its widest cell or heading, padded, so neighbours never touch; numbers are right-aligned under
    // right-aligned headings, the configuration's name on the left.
    let content = move |pad: f32| -> Vec<f32> {
        (0..table.headers.len())
            .map(|c| {
                let longest =
                    table.rows.iter().filter_map(|r| r.get(c)).map(|s| s.chars().count()).chain([table.headers[c].chars().count()]).max().unwrap_or(1);
                longest as f32 * CHAR_W + 2.0 * pad
            })
            .collect()
    };
    responsive(move |size: iced::Size| -> Element<'a, Message> {
        let roomy = content(CELL_PAD);
        let pad = if roomy.iter().sum::<f32>() + SCROLL_GUTTER <= size.width { CELL_PAD } else { CELL_PAD_TIGHT };
        let widths = content(pad);
        let cell = |s: &str, c: usize, header: bool| -> Element<'a, Message> {
            let t = text(s.to_string())
                .font(MONO)
                .size(if header { TEXT_LABEL } else { 12.0 })
                .width(Length::Fixed(widths[c] - 2.0 * pad))
                .wrapping(text::Wrapping::None)
                .align_x(if c == 0 { alignment::Horizontal::Left } else { alignment::Horizontal::Right });
            let t = container(t).padding([0.0, pad]);
            (if header {
                t.style(|theme: &Theme| container::Style { text_color: Some(theme::tokens(theme).ink_faint), ..container::Style::default() })
            } else {
                t
            })
            .boxed()
        };
        let head = row(table.headers.iter().enumerate().map(|(c, h)| cell(h, c, true)).collect::<Vec<_>>()).padding([SPACE_2, 0.0]);
        let rows = column(table.rows.iter().map(|r| row(r.iter().enumerate().map(|(c, s)| cell(s, c, false)).collect::<Vec<_>>()).boxed()).collect::<Vec<_>>())
            .spacing(2)
            .padding(iced::Padding { top: 0.0, right: 0.0, bottom: SPACE_3, left: 0.0 });
        let both = scrollable::Direction::Both {
            vertical: scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1),
            horizontal: scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1),
        };
        let grid = container(column![head, rule(), rows]).padding(iced::Padding { right: SCROLL_GUTTER, ..iced::Padding::ZERO });
        scrollable(grid).direction(both).style(theme::scroll).width(Fill).height(Fill).boxed()
    })
    .boxed()
}

// ---------------------------------------------------------------------------------------------------------------------
// Right
// ---------------------------------------------------------------------------------------------------------------------

/// The right panel of the Optimize analysis: the best design against the current one, the goal and the constraints.
fn optimize_right<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let head = container(text("Best design").size(15).font(SANS_SEMIBOLD)).padding([SPACE_3, SPACE_3]).width(Fill);
    let mut sections: Vec<Element<'a, Message>> = vec![head.boxed(), rule()];
    for (i, sec) in state.optimize.readout(ctx).into_iter().enumerate() {
        let rows: Vec<Element<'a, Message>> = sec.rows.into_iter().map(row_view).collect();
        sections.push(section(i + 1, &sec.title, i > 0, rows));
    }
    scrollable(column(sections)).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed()
}

/// The values at the cursor, an accordion led by the analysis on show: one section open, the others one line each.
fn right<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    if state.analysis == Analysis::Optimize {
        return optimize_right(state, ctx);
    }
    let Some(readout) = state.readout.as_ref() else { return Space::new().boxed() };
    let mut head = row![text(readout.heading).size(15).font(SANS_SEMIBOLD), Space::new().width(Fill)].align_y(iced::Center);
    if !readout.cursor.is_empty() {
        head = head.push(text(readout.cursor.as_str()).font(MONO).size(12).style(theme::colored(|t| t.accent)).boxed());
    }
    let sections: Vec<accordion::Section<'a, Message>> = readout
        .sections
        .iter()
        .map(|s| {
            accordion::Section::new(s.id, s.title.as_str(), s.summary.clone(), move || s.rows.iter().cloned().map(row_view).collect::<Vec<_>>()).tone(s.tone)
        })
        .collect();
    let first = readout.sections.first().map(|s| s.id);
    let panel = state.accordion.view(super::accordion_key(state.analysis), first, sections, Message::Section);
    scrollable(column![container(head).padding([SPACE_3, SPACE_3]), rule(), panel])
        .direction(theme::thin_scrollbar())
        .style(theme::scroll)
        .width(Fill)
        .height(Fill)
        .boxed()
}

fn swatch<'a>(color: SeriesColor) -> Element<'a, Message> {
    container(Space::new())
        .width(10)
        .height(10)
        .style(move |theme: &Theme| container::Style { background: Some(color.resolve(theme::tokens(theme)).into()), ..container::Style::default() })
        .boxed()
}

/// A tooltip in the kit's style: a raised surface, 1 px border, 11 px text wrapped at about 320 px.
fn help_bubble<'a>(tip: &'static str) -> Element<'a, Message> {
    container(text(tip).size(TEXT_LABEL)).width(320).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t)).boxed()
}

/// One `label … value unit` row of a section. A long text value (where a source comes from) is set under its label, wrapped,
/// instead of running off the panel's edge.
fn row_view<'a>(r: Row) -> Element<'a, Message> {
    let label_style: fn(&Theme) -> text::Style = if r.muted { theme::faint } else { theme::muted };
    let long = r.value.chars().count() > LONG_VALUE && r.unit.is_empty() && r.tag.is_none() && r.share.is_none();
    let line: Element<'a, Message> = if long {
        let mut label: Vec<Element<'a, Message>> = Vec::new();
        label.extend(r.swatch.map(swatch));
        label.push(text(r.label).size(TEXT_BODY).style(label_style).boxed());
        let value = text(r.value).font(MONO).size(12.0).style(if r.muted { theme::muted } else { theme::ink }).wrapping(text::Wrapping::Word);
        column![row(label).spacing(SPACE_2).align_y(iced::Center), value].spacing(2).padding([SPACE_1, 0.0]).width(Fill).boxed()
    } else {
        let mut parts: Vec<Element<'a, Message>> = Vec::new();
        parts.extend(r.swatch.map(swatch));
        parts.push(text(r.label).size(TEXT_BODY).style(label_style).boxed());
        parts.push(Space::new().width(Fill).boxed());
        match r.tag {
            Some(Tag::Chip(severity, label)) => parts.push(chip(severity, label).into()),
            Some(Tag::Plain(label)) => parts.push(text(label).font(MONO).size(TEXT_LABEL).style(theme::muted).boxed()),
            None => {}
        }
        if let Some(share) = r.share {
            parts.push(text(share).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed());
        }
        let value = text(r.value).font(MONO).style(if r.muted { theme::muted } else { theme::ink });
        parts.push(if r.big { value.size(20).boxed() } else { value.size(12.5).boxed() });
        if !r.unit.is_empty() {
            parts.push(text(r.unit).font(MONO).size(TEXT_LABEL).style(theme::muted).boxed());
        }
        container(row(parts).spacing(SPACE_2).align_y(iced::Center)).height(if r.big { 30.0 } else { 26.0 }).width(Fill).boxed()
    };
    match r.help {
        Some(tip) => tooltip(line, help_bubble(tip)).position(tooltip::Position::Bottom).gap(SPACE_1).boxed(),
        None => line,
    }
}

/// A numbered section of the Optimize panel: tighter than the inspector's so the whole readout fits in 800 px.
fn section<'a>(index: usize, title: &str, ruled: bool, rows: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    if ruled {
        body.push(rule());
    }
    body.push(container(field::section_head(index, title)).padding([SPACE_2, 0.0]).boxed());
    body.extend(rows);
    container(column(body)).padding([SPACE_1, SPACE_3]).width(Fill).boxed()
}
