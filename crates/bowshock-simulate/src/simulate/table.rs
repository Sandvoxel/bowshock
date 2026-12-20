//! The Simulate Table view: one flight's phases (each row moves the crosshair), or several flights' key numbers
//! with differences from the reference, then the reference's phases.

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{column, container, mouse_area, responsive, row, scrollable, text, Space};
use iced::{mouse, Element, Fill, Length, Theme, Widget};

use super::flight::Run;
use super::phases::{breakdown, BodyBreakdown};
use super::{Message, ResultStatus, State};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::field::{rule, section_head};
use bowshock_ui::widgets::ground_track::bearing_deg;
use bowshock_ui::widgets::plot::SeriesColor;

/// Width of a number column, and of an `in → out` pair.
const NUM_W: f32 = 60.0;
const PAIR_W: f32 = 124.0;
/// Height of a table row.
const ROW_H: f32 = 24.0;
/// Width of the metric names of the comparison.
const METRIC_W: f32 = 150.0;

/// The whole view.
pub fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    responsive(move |size| {
        let parts = if state.shown.compare { compare(state, ctx) } else { single(state, ctx) };
        let phase_width = 5.0 * NUM_W + 2.0 * PAIR_W + 7.0 * SPACE_2 + 100.0;
        let compare_width = if state.shown.compare { METRIC_W + 110.0 * state.ticked() as f32 } else { 0.0 };
        let columns = if state.reference_flight().is_some() { phase_width.max(compare_width) } else { compare_width };
        let width = size.width.max(columns + 2.0 * SPACE_3 + 6.0);
        let body = container(column(parts).spacing(SPACE_3)).padding([SPACE_2, SPACE_3]).width(width);
        let bar = || Scrollbar::new().width(4).scroller_width(4).margin(1);
        scrollable(body).direction(Direction::Both { vertical: bar(), horizontal: bar() }).style(theme::scroll).width(Fill).height(Fill).boxed()
    })
    .boxed()
}

/// The selected flight's phases.
fn single<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let flight = state.selected_flight();
    let Some(run) = &flight.run else { return Vec::new() };
    phase_tables(run, ctx.settings.units, state.result_status(ctx, flight) != ResultStatus::Ready)
}

/// A table per body of `run`.
fn phase_tables<'a>(run: &Run, sys: UnitSystem, stale: bool) -> Vec<Element<'a, Message>> {
    breakdown(&run.result)
        .iter()
        .enumerate()
        .map(|(i, body)| {
            let branch = i.checked_sub(1).map(|index| {
                let b = &run.result.branches[index];
                (index, b.trajectory.samples.first().map_or(b.start, |s| s.t))
            });
            body_table(i + 1, body, branch, sys, stale)
        })
        .collect()
}

/// A text cell `width` wide, right-aligned numbers in mono.
fn num<'a>(value: String, width: f32, stale: bool) -> Element<'a, Message> {
    container(
        text(value)
            .font(MONO)
            .size(TEXT_BODY)
            .style(if stale { theme::faint } else { theme::ink })
            .wrapping(text::Wrapping::None)
            .ellipsis(text::Ellipsis::End),
    )
    .width(width)
    .align_right(width)
    .boxed()
}

/// A column title: `Speed m/s`, right-aligned over its numbers.
fn title<'a>(label: String, width: Length) -> Element<'a, Message> {
    let t = text(label).size(TEXT_LABEL).style(theme::muted).wrapping(text::Wrapping::None);
    match width {
        Length::Fixed(w) => container(t).width(w).align_right(w).boxed(),
        _ => container(t).width(width).boxed(),
    }
}

/// One body's phases: a head, the column titles, a row per phase and the total.
fn body_table<'a>(index: usize, body: &BodyBreakdown, branch: Option<(usize, f64)>, sys: UnitSystem, stale: bool) -> Element<'a, Message> {
    let speed = Quantity::Velocity.unit_for(sys);
    let length = Quantity::Altitude.unit_for(sys);
    let (vd, ld) = (speed.decimals.min(1), length.decimals.min(1));
    let v = |x: f64| format!("{:.*}", vd, speed.from_si(x));
    let l = |x: f64| format!("{:.*}", ld, length.from_si(x));
    let name = if body.body.is_empty() { "Rocket" } else { body.body.as_str() };

    let mut rows: Vec<Element<'a, Message>> = vec![section_head(index, name)];
    rows.push(
        row![
            title("Phase".into(), Fill),
            title("Start s".into(), Length::Fixed(NUM_W)),
            title("Duration s".into(), Length::Fixed(NUM_W)),
            title(format!("Speed in → out {}", speed.symbol), Length::Fixed(PAIR_W)),
            title(format!("Max {}", speed.symbol), Length::Fixed(NUM_W)),
            title(format!("Alt in → out {}", length.symbol), Length::Fixed(PAIR_W)),
            title(format!("Drift {}", length.symbol), Length::Fixed(NUM_W)),
            title("Bearing".into(), Length::Fixed(NUM_W)),
        ]
        .spacing(SPACE_2)
        .boxed(),
    );
    rows.push(rule());
    for r in &body.rows {
        let cells = row![
            text(r.name.clone()).size(TEXT_BODY).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
            num(format!("{:.2}", r.from), NUM_W, stale),
            num(format!("{:.2}", r.to - r.from), NUM_W, stale),
            num(format!("{} → {}", v(r.v_start), v(r.v_end)), PAIR_W, stale),
            num(v(r.v_max), NUM_W, stale),
            num(format!("{} → {}", l(r.alt_start), l(r.alt_end)), PAIR_W, stale),
            num(l(r.drift[0].hypot(r.drift[1])), NUM_W, stale),
            num(super::format::bearing(bearing_deg(r.drift[0], r.drift[1])), NUM_W, stale),
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center)
        .height(ROW_H);
        let seek = match branch.filter(|&(_, start)| r.from >= start) {
            Some((branch, _)) => Message::SeekBranch(r.from, branch),
            None => Message::Seek(r.from),
        };
        rows.push(mouse_area(cells).on_press(seek).interaction(mouse::Interaction::Pointer).boxed());
    }
    rows.push(rule());
    // The phases end to end: how long the body flew and where it lands from the pad.
    let total: f64 = body.rows.iter().map(|r| r.to - r.from).sum();
    let [e, n] = body.landing;
    let blank = |w: f32| Space::new().width(w).boxed();
    rows.push(
        row![
            text("Total · lands").size(TEXT_BODY).style(theme::muted).width(Fill),
            blank(NUM_W),
            num(format!("{total:.2}"), NUM_W, stale),
            blank(PAIR_W),
            blank(NUM_W),
            blank(PAIR_W),
            num(l(e.hypot(n)), NUM_W, stale),
            num(super::format::bearing(bearing_deg(e, n)), NUM_W, stale),
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center)
        .height(ROW_H)
        .boxed(),
    );
    column(rows).spacing(SPACE_1).boxed()
}

/// A key number of the comparison: its name, its quantity (`None` for a plain number with `unit`), decimals, its value in SI, and
/// whether it is a bearing (differences wrap around the compass).
struct Metric {
    name: &'static str,
    quantity: Option<Quantity>,
    unit: &'static str,
    decimals: usize,
    value: fn(&Run) -> Option<f64>,
    bearing: bool,
}

/// The rows of the comparison.
const METRICS: [Metric; 12] = [
    Metric { name: "Apogee", quantity: Some(Quantity::Altitude), unit: "", decimals: 0, value: |r| Some(r.result.summary.apogee), bearing: false },
    Metric { name: "Time to apogee", quantity: None, unit: "s", decimals: 1, value: |r| Some(r.result.summary.time_to_apogee), bearing: false },
    Metric { name: "Max velocity", quantity: Some(Quantity::Velocity), unit: "", decimals: 0, value: |r| Some(r.result.summary.max_velocity), bearing: false },
    Metric { name: "Max Mach", quantity: None, unit: "", decimals: 2, value: |r| Some(r.result.summary.max_mach), bearing: false },
    Metric { name: "Max accel", quantity: None, unit: "g", decimals: 1, value: |r| Some(r.result.summary.max_acceleration_g), bearing: false },
    Metric {
        name: "Rail exit",
        quantity: Some(Quantity::Velocity),
        unit: "",
        decimals: 1,
        value: |r| Some(r.result.summary.rail_exit_velocity),
        bearing: false,
    },
    Metric { name: "Stability off rail", quantity: None, unit: "cal", decimals: 2, value: |r| Some(r.result.summary.stability_off_rail_cal), bearing: false },
    Metric { name: "Flight time", quantity: None, unit: "s", decimals: 1, value: |r| Some(r.result.summary.flight_time), bearing: false },
    Metric {
        name: "Ground hit",
        quantity: Some(Quantity::Velocity),
        unit: "",
        decimals: 1,
        value: |r| Some(r.result.summary.ground_hit_velocity),
        bearing: false,
    },
    Metric { name: "Landing distance", quantity: Some(Quantity::Altitude), unit: "", decimals: 0, value: |r| Some(r.result.summary.landing.0), bearing: false },
    Metric { name: "Landing bearing", quantity: None, unit: "°", decimals: 0, value: |r| Some(r.result.summary.landing.1), bearing: true },
    Metric {
        name: "Descent rate",
        quantity: Some(Quantity::Velocity),
        unit: "",
        decimals: 1,
        value: |r| r.result.summary.descent_rates.last().map(|d| d.1),
        bearing: false,
    },
];

/// One cell of the comparison: the value, and away from the reference its difference (`312 (Δ +14)`).
fn compare_cell(metric_value: f64, reference: Option<f64>, decimals: usize, bearing: bool) -> String {
    let shown = format!("{metric_value:.decimals$}");
    match reference {
        None => shown,
        Some(r) => {
            let diff = if bearing { (metric_value - r + 180.0).rem_euclid(360.0) - 180.0 } else { metric_value - r };
            format!("{shown} (Δ {})", bowshock_ui::units::signed(diff, decimals))
        }
    }
}

/// The comparison: a row per key number, a column per flight on show (headed in its colour), then the reference's phases.
fn compare<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let sys = ctx.settings.units;
    let flights: Vec<_> = state.comparison_flights().into_iter().map(|f| (f, state.result_status(ctx, f))).collect();
    let reference = state.reference_flight();
    let reference_id = reference.map(|f| f.id);
    let ref_run = reference.and_then(|f| f.run.as_ref());

    let mut head: Vec<Element<'a, Message>> = vec![Space::new().width(METRIC_W).boxed()];
    for (f, status) in &flights {
        let slot = f.slot.unwrap_or(1);
        let color = move |theme: &Theme| text::Style { color: Some(SeriesColor::Series(slot).resolve(theme::tokens(theme))), ..text::Style::default() };
        let name = if Some(f.id) == reference_id { format!("{} (ref)", f.name) } else { f.name.clone() };
        let status = status.label(f.run.is_some());
        let status = text(status).size(TEXT_LABEL).style(theme::faint).boxed();
        let status = match &f.error {
            Some(error) => bowshock_ui::widgets::tip::hover(status, error.as_str()),
            None => status,
        };
        let name = text(name).size(TEXT_BODY).style(color).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End);
        head.push(column![name, status].width(Fill).align_x(iced::Right).boxed());
    }
    let mut rows: Vec<Element<'a, Message>> = vec![section_head(1, "Compare"), row(head).spacing(SPACE_2).boxed(), rule()];
    for m in &METRICS {
        let unit = m.quantity.map(|q| q.unit_for(sys));
        let shown = |si: f64| unit.map_or(si, |u| u.from_si(si));
        let symbol = unit.map_or(m.unit, |u| u.symbol);
        let label = if symbol.is_empty() { m.name.to_string() } else { format!("{} {symbol}", m.name) };
        let mut cells: Vec<Element<'a, Message>> = vec![text(label).size(TEXT_BODY).style(theme::muted).width(METRIC_W).wrapping(text::Wrapping::None).boxed()];
        let reference_value = ref_run.and_then(m.value).map(shown);
        for (f, status) in &flights {
            let stale = *status != ResultStatus::Ready;
            let value = f.run.as_ref().and_then(m.value).map(shown);
            let cell = match value {
                Some(v) if Some(f.id) == reference_id => compare_cell(v, None, m.decimals, m.bearing),
                Some(v) => compare_cell(v, reference_value, m.decimals, m.bearing),
                None => "—".to_string(),
            };
            cells.push(
                container(text(cell).font(MONO).size(TEXT_BODY).style(if stale { theme::faint } else { theme::ink })).width(Fill).align_right(Fill).boxed(),
            );
        }
        rows.push(row(cells).spacing(SPACE_2).align_y(iced::Center).height(ROW_H).boxed());
    }
    let mut parts = vec![column(rows).spacing(SPACE_1).boxed()];
    if let (Some(reference), Some(run)) = (reference, ref_run) {
        parts.push(text(format!("Reference: {}", reference.name)).size(TEXT_BODY).style(theme::muted).boxed());
        parts.extend(phase_tables(run, sys, state.result_status(ctx, reference) != ResultStatus::Ready));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::compare_cell;

    #[test]
    fn a_compared_value_carries_its_difference_from_the_reference_and_bearings_wrap() {
        assert_eq!(compare_cell(312.0, None, 0, false), "312");
        assert_eq!(compare_cell(312.0, Some(298.0), 0, false), "312 (Δ +14)");
        assert_eq!(compare_cell(1.25, Some(1.5), 2, false), "1.25 (Δ −0.25)");
        // 10° is 20° clockwise of 350°, not 340° anticlockwise.
        assert_eq!(compare_cell(10.0, Some(350.0), 0, true), "10 (Δ +20)");
    }
}
