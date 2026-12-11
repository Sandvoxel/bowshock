//! The Flow field screen of a finished table: the picture of the selected Mach number, the steppers and the Cd picker.

use super::picker::Picker;
use super::state::position_of;
use super::Msg;
use crate::analyze::{cfd, Message, State as AnalyzeState};
use bowshock_app_core::Ctx;
use bowshock_model::CfdTable;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3};
use bowshock_ui::ui;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::segmented::{segmented, segmented_fill};
use iced::widget::canvas;
use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Length, Theme, Widget};

/// The line that says why a point of `table` has no picture to show.
fn why_none(state: &AnalyzeState, table: &CfdTable) -> String {
    if state.cfd.status == cfd::Status::Stale {
        "No flow field: the geometry or the conditions changed since this table was solved. Re-solve for fields that match.".to_string()
    } else if state.cfd.fields.has_any(table) {
        "No flow field for this Mach number: its point has no field.".to_string()
    } else {
        "No flow fields for this table: it was loaded from a file, not solved in this session. Re-solve to see them.".to_string()
    }
}

/// A toggle in the kit's on-state: a one-segment strip (`bg-300` with the `accent` underline when on, a plain frame when off), not the accent button of a region's commit action.
/// `fill`: the strip takes the width of its column.
pub(super) fn toggle<'a>(label: &'static str, on: bool, msg: Msg, tip: &'static str, fill: bool) -> Element<'a, Msg> {
    let strip = if fill { segmented_fill(&[(true, label)], on, move |_| msg.clone()) } else { segmented(&[(true, label)], on, move |_| msg.clone()) };
    let bubble = container(text(tip).size(bowshock_ui::tokens::TEXT_BODY)).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t));
    iced::widget::tooltip(strip, bubble).position(iced::widget::tooltip::Position::Bottom).gap(SPACE_1).boxed()
}

/// The Mach number the Flow field view starts at: the node nearest Mach 2, where the nose shock is a clean cone to look at.
pub fn default_mach(machs: &[f64]) -> Option<f64> {
    machs.iter().copied().min_by(|a, b| (a - 2.0).abs().total_cmp(&(b - 2.0).abs()))
}

/// The Flow field view of the finished table, when it is on show: the picture of the selected Mach number, a Mach stepper and the table's
/// Cd curve to pick the Mach number from.
pub fn centre<'a>(state: &'a AnalyzeState, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
    let flow = &state.flow;
    if !flow.open {
        return None;
    }
    let table = state.cfd.table.as_ref().filter(|_| state.cfd_ready())?;
    let selected = flow.selected;
    let pos = position_of(&flow.machs, selected);
    let grid = match table.grid {
        bowshock_model::CfdGrid::Coarse => "coarse grid",
        bowshock_model::CfdGrid::Draft => "draft grid",
        bowshock_model::CfdGrid::Medium => "medium grid",
    };
    let step = |label: &'a str, msg: Msg, ok: bool, none_left: &'static str| -> Element<'a, Message> {
        let b = push(label, Weight::Secondary).small();
        if ok {
            b.on_press(Message::Flow(msg)).into()
        } else {
            b.disabled(none_left).into()
        }
    };
    let stepper = row![
        step("◀", Msg::Step(-1), pos.is_some_and(|p| p > 0), "No further point"),
        text(selected.map_or_else(|| "—".to_string(), |m| format!("Mach {m:.2}"))).font(MONO).size(14).style(theme::ink),
        step("▶", Msg::Step(1), pos.is_some_and(|p| p + 1 < flow.machs.len()), "No further point"),
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    // the angle of attack, when the stored result has several at this Mach number
    let alpha_at = position_of(&flow.alphas, flow.selected_alpha);
    let mut head_items: Vec<Element<'a, Message>> =
        vec![ui::label(format!("FLOW FIELD · CFD TABLE · {}", grid.to_uppercase())), Space::new().width(Fill).boxed()];
    if flow.alphas.len() > 1 {
        let items = row![
            ui::label("ANGLE"),
            step("◀", Msg::AlphaStep(-1), alpha_at.is_some_and(|p| p > 0), "No further angle"),
            text(flow.selected_alpha.map_or_else(|| "—".to_string(), |a| format!("α {a:.1}°"))).font(MONO).size(14).style(theme::ink),
            step("▶", Msg::AlphaStep(1), alpha_at.is_some_and(|p| p + 1 < flow.alphas.len()), "No further angle"),
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center);
        head_items.push(items.boxed());
        head_items.push(Space::new().width(SPACE_3).boxed());
    }
    head_items.push(stepper.boxed());
    head_items.push(Space::new().width(SPACE_3).boxed());
    head_items.push(push("Plots", Weight::Secondary).on_press(Message::Flow(Msg::Open(false))).into());
    let head = row(head_items).align_y(iced::Center);

    let notice = match (flow.has_picture(), selected) {
        (true, _) => None,
        (false, Some(_)) => Some(why_none(state, table)),
        (false, None) => Some("No Mach number".to_string()),
    };
    let caption = flow.caption();
    let viewer = flow.viewer(ctx, caption, notice, false).map(Message::Flow);

    let points: Vec<(f64, f64, bool)> = table.points.iter().map(|p| (p.mach, p.cd, state.cfd.fields.has_mach(table, p.mach))).collect();
    let picker = canvas::Canvas::new(Picker { points, selected }).width(Fill).height(Length::Fixed(100.0)).boxed();
    let picker: Element<'a, Message> = picker.map(Message::Flow).boxed();
    let picker = column![container(ui::label("CD · CLICK A POINT")).padding([SPACE_1, 0.0]), picker];
    Some(
        column![
            container(head).padding([SPACE_2, SPACE_3]),
            container(viewer).padding([0.0, SPACE_3]).height(Fill),
            rule(),
            container(picker).padding([SPACE_1, SPACE_3]),
        ]
        .height(Fill)
        .boxed(),
    )
}
