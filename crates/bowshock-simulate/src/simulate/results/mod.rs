//! The summary panel on the right of the Simulate screen: one flight's results as an accordion or, with several ticked, the comparison
//! against the reference; and the key-numbers strip shown while the panel is hidden. Every number moves the plots' crosshair to its moment.

mod bands;
mod bodies;
mod compare;
mod rows;
mod sections;
mod strip;
#[cfg(test)]
mod tests;

pub use bodies::{
    bodies_table, branch_opening_shock_rows_data, branch_sections, ejection_rows, format_branch_peak_shock, format_summary_peak_shock, opening_shock_label,
    opening_shock_rows, peak_branch_opening_shock_row, summary_opening_shock_rows_data, OpeningShockRow,
};
pub(super) use strip::key_strip;

use bands::notices;
use compare::compare;
use rows::{badge, header, title};
use sections::{apogee_section, ascent_section, recovery_section};

use iced::widget::{column, container, scrollable};
use iced::{Element, Fill, Widget};

use crate::simulate::flight::Flight;
use crate::simulate::{Message, ResultStatus, State};
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::SPACE_3;
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::tip;

/// The whole panel.
pub fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let flight = state.selected_flight();
    let parts = if state.shown.compare { compare(state, ctx) } else { single(state, ctx, flight) };
    scrollable(column(parts).width(Fill)).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill).boxed()
}

/// The selected flight's results: its name (hover for the solver's numbers), whether the result is out of date, and the accordion.
/// Before a run, or when the flight cannot fly, only the head: the centre says which.
fn single<'a>(state: &'a State, ctx: &'a Ctx, flight: &'a Flight) -> Vec<Element<'a, Message>> {
    let status = state.result_status(ctx, flight);
    let stale = status != ResultStatus::Ready;
    let name = match &flight.run {
        Some(run) => {
            let solver = format!(
                "Flown in {:.2} s · RK4 · {} ms step{}",
                run.took.as_secs_f64(),
                trim(run.dt * 1000.0),
                if run.flat_ground { " · flat ground (terrain had not arrived)" } else { "" }
            );
            tip::hover(title(flight.name.as_str()), solver)
        }
        None => title(flight.name.as_str()),
    };
    let aside = match status {
        ResultStatus::Ready => None,
        ResultStatus::Failed => Some(badge(Severity::Err, status.label(flight.run.is_some()))),
        ResultStatus::Previous => Some(badge(Severity::Warn, status.label(true))),
        _ => Some(badge(Severity::Info, status.label(flight.run.is_some()))),
    };
    let mut parts = vec![header(name, aside), rule()];
    if let Some(error) = &flight.error {
        parts.push(container(badge(Severity::Err, error.clone())).padding([0.0, SPACE_3]).boxed());
    }
    let Some(run) = &flight.run else { return parts };
    let field_radius = flight.spec.field_radius;
    let mut sections = vec![
        apogee_section(run, ctx, stale, state.past_correction(ctx, flight), flight.measured),
        ascent_section(run, ctx, stale, state.open_check),
        recovery_section(run, ctx, stale, state.open_check, field_radius),
    ];
    sections.extend(branch_sections(run, ctx, stale, state.open_check, field_radius));
    parts.push(state.results.view("results", Some("apogee"), sections, Message::Section));
    parts.extend(notices(run));
    parts
}

/// A millisecond count without a trailing `.0`.
fn trim(ms: f64) -> String {
    if ms.fract().abs() < 1e-9 {
        format!("{ms:.0}")
    } else {
        format!("{ms}")
    }
}

/// A run whose result holds `n` dropped stages, `Stage 1`, `Stage 2`, ...
#[cfg(any(test, feature = "test-support"))]
pub fn run_with(n: usize) -> super::flight::Run {
    use super::flight::Times;
    use bowshock_app_core::flight::Spec;
    use bowshock_sim::{Branch, BranchSummary, FlightResult};
    let branch = |i: usize| Branch {
        name: format!("Stage {}", i + 1),
        stage: i,
        start: 2.0,
        summary: BranchSummary {
            max_velocity: 80.0,
            descent_rate: 20.0,
            ground_hit_velocity: 22.0,
            flight_time: 9.0,
            landing: (120.0, 40.0),
            ..BranchSummary::default()
        },
        ..Branch::default()
    };
    let result = FlightResult { branches: (0..n).map(branch).collect(), ..FlightResult::default() };
    super::flight::Run {
        spec: Spec::default(),
        revision: 0,
        vehicle_revision: 0,
        terrain: None,
        flat_ground: false,
        result: std::sync::Arc::new(result),
        took: std::time::Duration::ZERO,
        dt: 0.001,
        delay: 4.0,
        times: Times::default(),
        ticket: 0,
        notices: Vec::new(),
        band: None,
        band_running: false,
    }
}
