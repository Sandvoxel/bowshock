//! The CFD table method's parts of the Analyze left panel: the provenance lines, the solve's buttons, the 3D angles option, and why the
//! flow field cannot be shown. Only in a build with the `cfd` feature.

use iced::widget::{row, tooltip};
use iced::{Element, Widget};

use super::{bubble, muted, row_of};
use crate::analyze::cfd;
use crate::analyze::{Message, State};
use bowshock_app_core::aero::Method;
use bowshock_app_core::Ctx;
use bowshock_model::CfdGrid;
use bowshock_ui::tokens::{SPACE_1, SPACE_2};
use bowshock_ui::widgets::button::{button as push, Weight};

/// What the CFD table adds to the Method section: the provenance lines, the solve's buttons (ahead of Compare) and the elements under the buttons (where the solve runs, the offer to keep a cancelled solve's points).
pub(super) fn method_extras<'a>(state: &'a State, ctx: &'a Ctx) -> (Vec<Element<'a, Message>>, Vec<Element<'a, Message>>, Vec<Element<'a, Message>>) {
    let mut buttons: Vec<Element<'_, Message>> = Vec::new();
    let cfd_line = ctx.cfd_enabled() && state.method == Method::CfdTable && crate::analyze::cfd_state::uses_cfd(state.analysis);
    let mut lines: Vec<Element<'_, Message>> = Vec::new();
    if cfd_line {
        lines.extend(crate::analyze::solve_view::compact(state));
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
    if ctx.cfd_enabled() {
        buttons.push(resolve);
    }
    let shown = matches!(state.cfd.status, cfd::Status::Fresh | cfd::Status::Stale);
    let solved_grid = state.cfd.table.as_ref().map(|t| t.grid);
    if cfd_line && !solving && shown && solved_grid.is_some_and(|g| g != CfdGrid::Draft) && cfd::solves_3d() {
        let quick: Element<'_, Message> = push("Quick", Weight::Secondary).on_press(Message::Quick).into();
        buttons.push(tooltip(quick, bubble(bowshock_app_core::cfd_wording::DRAFT_TOOLTIP)).position(tooltip::Position::Bottom).gap(SPACE_1).boxed());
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
    let mut tail: Vec<Element<'_, Message>> = Vec::new();
    if cfd_line {
        tail.push(runs_on(ctx));
    }
    if let Some(stopped) = state.cfd.stopped.as_ref().filter(|s| cfd_line && !solving && s.table.is_some()) {
        let keep: Element<'_, Message> = push(&stopped.keep_label, Weight::Primary).on_press(Message::CfdKeep).into();
        let discard: Element<'_, Message> = push("Discard", Weight::Secondary).on_press(Message::CfdDiscard).into();
        // the label with the 3D angles in it is too long to leave room for Discard beside it in the narrow panel
        tail.push(if stopped.keep_label.chars().count() > 22 {
            iced::widget::column![keep, discard].spacing(SPACE_2).boxed()
        } else {
            row![keep, discard].spacing(SPACE_2).boxed()
        });
    }
    (lines, buttons, tail)
}

/// `Runs on: This computer`, `Runs on: <gpu> on <host>` or `Runs on: Shared: 3 machines`, and the button that opens Preferences at Compute.
fn runs_on<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let place = ctx.compute.runs_on(&ctx.compute_devices);
    let change: Element<'_, Message> = push("Change…", Weight::Ghost).on_press(Message::OpenPrefs).small().into();
    row![muted(format!("Runs on: {place}"), 12.0), change].spacing(SPACE_2).align_y(iced::Center).boxed()
}

/// Why the flow fields of the CFD table cannot be shown (`None` when they can): the flow of each point the solver left.
pub(super) fn flow_reason(state: &State) -> Option<&'static str> {
    let cfd = state.method == Method::CfdTable && crate::analyze::uses_cfd(state.analysis);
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
            super::Analysis::Stability => {
                format!("{} · at Mach {:.2}", bowshock_app_core::cfd_wording::table_points(info.nodes, shown_lift), out.conditions.mach_fixed)
            }
            _ => bowshock_app_core::cfd_wording::table_points(info.nodes, shown_lift),
        };
        let grid = match info.grid {
            CfdGrid::Coarse => "coarse",
            CfdGrid::Draft => "draft",
            CfdGrid::Medium => "medium",
        };
        let below = info.scaled_below.map_or_else(String::new, |m| format!(" · M<{m:.1} scaled from Extended"));
        lines.push(format!("{stale}{points} · solved on {} · {grid} grid · {}{below}", info.backend, cfd::ago(info.solved_at)));
        if info.grid == CfdGrid::Draft && cfd.solving.is_some() {
            lines.push(bowshock_app_core::cfd_wording::REFINING_NOTE.to_string());
        }
        if partial.is_some() || angles_partial.is_some() {
            lines.push(bowshock_app_core::cfd_wording::PARTIAL_ACTION.to_string());
        } else if verdict == cfd::Status::Stale {
            lines.push(bowshock_app_core::cfd_wording::stale_reason(
                cfd.status == cfd::Status::Stale,
                table.is_some_and(|t| t.lift.is_none()),
                lift == cfd::Status::Stale,
            ));
        }
        lines.push(if fresh_lift { bowshock_app_core::cfd_wording::stability_from_3d() } else { bowshock_app_core::cfd_wording::stability_from_extended() });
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

/// The option to leave the 3D angles out of the CFD solve: a drag-only table is much quicker. Only with the CFD table method.
pub(super) fn angles_row(state: &State) -> Option<Element<'_, Message>> {
    if state.method != Method::CfdTable {
        return None;
    }
    let strip = bowshock_ui::widgets::segmented::segmented(&[(true, "On"), (false, "Off")], state.cfd.angles, Message::Angles);
    let tip: Element<'_, Message> =
        tooltip(strip, bubble(bowshock_app_core::cfd_wording::angles_tip())).position(tooltip::Position::Bottom).gap(SPACE_1).boxed();
    Some(row_of(bowshock_app_core::cfd_wording::ANGLES_LABEL, tip))
}
