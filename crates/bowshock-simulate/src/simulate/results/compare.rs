//! The comparison panel: one table of the ticked flights against the reference.

use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Theme, Widget};

use crate::simulate::flight::{Flight, Run};
use crate::simulate::{Message, State};
use bowshock_app_core::checks::Id;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{text as scale, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::plot::SeriesColor;
use bowshock_ui::widgets::tip;

use super::rows::{aside, badge, header, pointer, title, ROW_H};

/// Width of a column of the comparison table.
const CELL_W: f32 = 56.0;

/// The comparison table, a row per flight beside its colour square: the reference's row has the numbers, the others their
/// difference from it. A `!` after a landing marks one outside the field radius.
pub(super) fn compare<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
    let flights: Vec<&Flight> = state.shown.ids.iter().filter_map(|id| state.flight(*id)).collect();
    let Some(reference) = flights.get(state.shown.reference).copied() else { return Vec::new() };
    let Some(ref_run) = reference.run.as_ref() else { return Vec::new() };
    let stale = flights.iter().any(|f| f.is_stale(state.stamp(ctx, &f.spec)));

    let aside = Some(aside(format!("Δ against {}", reference.name)));
    let mut parts = vec![header(title("Compare"), aside), rule()];

    let altitude = Quantity::Altitude.unit_for(sys);
    let velocity = Quantity::Velocity.unit_for(sys);
    let column_head = |label: &str, unit: &str| -> Element<'a, Message> {
        container(text(format!("{label} {unit}")).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None))
            .width(CELL_W)
            .align_right(CELL_W)
            .boxed()
    };
    let head =
        row![Space::new().width(Fill), column_head("APOGEE", altitude.symbol), column_head("MAX V", velocity.symbol), column_head("LANDS", altitude.symbol)]
            .spacing(SPACE_2)
            .align_y(iced::Center);
    let mut rows: Vec<Element<'a, Message>> = vec![head.boxed()];
    for f in &flights {
        let Some(run) = f.run.as_ref() else { continue };
        let faded = f.is_stale(state.stamp(ctx, &f.spec));
        let is_ref = f.id == reference.id;
        // The reference's value, then each other flight's difference from it.
        let cell = |value: String, seek: f64, diff: bool| -> Element<'a, Message> {
            let style = if faded || diff { theme::muted } else { theme::ink };
            let text = text(value).font(MONO).size(scale::NUM_BODY.size).style(style).wrapping(text::Wrapping::None);
            pointer(container(text).width(CELL_W).align_right(CELL_W).boxed(), Some(seek))
        };
        let measured = |q: Quantity, value: fn(&Run) -> f64, decimals: usize| -> (String, bool) {
            let unit = q.unit_for(sys);
            if is_ref {
                (units::num_scaled(value(run), q, sys, decimals).0, false)
            } else {
                (units::signed(unit.from_si(value(run)) - unit.from_si(value(ref_run)), decimals), true)
            }
        };
        let (apogee, apogee_diff) = measured(Quantity::Altitude, |r| r.result.summary.apogee, 0);
        let (max_v, max_v_diff) = measured(Quantity::Velocity, |r| r.result.summary.max_velocity, 0);
        let (lands, lands_diff) = measured(Quantity::Altitude, |r| r.result.summary.landing.0, 0);
        let lands_cell = {
            // A landing outside the field gets a `!` after the number: the number worth a second look, without a colour that
            // is some flight's.
            let outside = ctx.effective_checks().on(Id::OutsideField) && !run.in_field();
            let style = if faded {
                theme::faint
            } else if lands_diff {
                theme::muted
            } else {
                theme::ink
            };
            let value = text(lands).font(MONO).size(scale::NUM_BODY.size).style(style).wrapping(text::Wrapping::None);
            let mut parts: Vec<Element<'a, Message>> = vec![value.boxed()];
            if outside {
                parts.push(tip::hover(text("!").font(MONO).size(scale::NUM_BODY.size).style(theme::colored(|t| t.warn)).boxed(), "Outside the field radius"));
            }
            let cell = container(row(parts).spacing(2).align_y(iced::Center)).width(CELL_W).align_right(CELL_W);
            pointer(cell.boxed(), Some(run.times.landing))
        };
        let cells = row![
            tip::hover(
                row![
                    swatch(f),
                    text(f.name.as_str())
                        .size(TEXT_BODY)
                        .style(if is_ref { theme::ink } else { theme::muted })
                        .width(Fill)
                        .wrapping(text::Wrapping::None)
                        .ellipsis(text::Ellipsis::End)
                ]
                .spacing(SPACE_2)
                .align_y(iced::Center)
                .width(Fill)
                .boxed(),
                if is_ref { format!("{} · reference", f.name) } else { f.name.clone() },
            ),
            cell(apogee, run.times.apogee, apogee_diff),
            cell(max_v, run.times.max_speed, max_v_diff),
            lands_cell,
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center)
        .height(ROW_H);
        rows.push(cells.boxed());
    }
    if flights.iter().any(|f| f.run.as_ref().is_some_and(|r| ctx.effective_checks().on(Id::OutsideField) && !r.in_field())) {
        rows.push(text("! lands outside the field radius").size(TEXT_LABEL).style(theme::faint).boxed());
    }
    if stale {
        rows.push(badge(Severity::Warn, "Changed · run again"));
    }
    parts.push(container(column(rows).spacing(SPACE_1)).padding([SPACE_2, SPACE_3]).boxed());
    parts
}

/// The flight's colour square.
fn swatch<'a>(flight: &Flight) -> Element<'a, Message> {
    let slot = flight.slot.unwrap_or(1);
    container(Space::new())
        .width(8)
        .height(8)
        .style(move |theme: &Theme| container::Style {
            background: Some(SeriesColor::Series(slot).resolve(theme::tokens(theme)).into()),
            ..container::Style::default()
        })
        .boxed()
}
