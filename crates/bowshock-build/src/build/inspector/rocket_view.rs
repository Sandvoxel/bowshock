//! The Rocket inspector: what shows when nothing is selected (design/components/Inspector). An empty rocket shows its name and
//! designer only; once it has parts, an accordion of `Rocket` (name, designer, reference diameter, length, part count) and the
//! collapsed `Stability limits`. Stages, the active configuration and the balance live in the lanes, the status strip and the
//! config picker, so they are not repeated here; only a stage that has no joint between its motors keeps a note with the fix.

use bowshock_model::{Rocket, StageIssue};
use iced::widget::{column, container, text, text_input};
use iced::{Element, Fill, Widget};

use super::form::{text_row, Form};
use super::{Band, Message, State};
use bowshock_app_core::Ctx;
use bowshock_ui::ui;
use bowshock_ui::theme;
use bowshock_ui::tokens::{CONTROL_H, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::unit_input::unit_input;

/// A text field with a unit field's ruled look: a `line-200` border at rest (the stock input's is the fainter `line-100`).
fn ruled(theme: &iced::Theme, status: text_input::Status) -> text_input::Style {
    let mut style = theme::input(theme, status);
    if matches!(status, text_input::Status::Active | text_input::Status::Disabled) {
        style.border = theme::frame(theme::tokens(theme).line_200);
    }
    style
}

fn name_field<'a>(placeholder: &'static str, value: &'a str, on_input: fn(String) -> Message) -> Element<'a, Message> {
    text_input(placeholder, value).on_input(on_input).size(TEXT_BODY).padding([CONTROL_H / 2.0 - 10.0, SPACE_2]).style(ruled).boxed()
}

/// The note, and the fix, of a stage with no joint between its two motors (nothing for a healthy rocket).
fn joint_notes<'a>(rocket: &Rocket, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let units = ctx.units;
    let mut out: Vec<Element<'a, Message>> = Vec::new();
    for stage in ctx.physics.stages() {
        if let Some(StageIssue::NoJoint { tube, station }) = stage.issue {
            let tube_name = rocket.part(tube).map_or_else(|| "tube".to_string(), |p| p.display_name());
            let at = ui::with_unit(station, Quantity::Length, units);
            out.push(chip(Severity::Warn, format!("No joint between the two motors · {tube_name}")).into());
            out.push(text(format!("Split {tube_name} at {at} to fix it")).size(TEXT_LABEL).style(theme::muted).boxed());
            out.push(button("Split tube here", Weight::Secondary).on_press(Message::SplitTube(tube, station)).into());
        }
    }
    out
}

/// The header title and the sections of the Rocket inspector.
pub fn view<'a>(ctx: &'a Ctx, state: &'a State) -> (String, Vec<Element<'a, Message>>) {
    let rocket = ctx.doc.rocket();
    let form = Form { ctx, limit: None, first: None };
    let units = ctx.units;
    let title = if rocket.name.is_empty() { "Rocket".to_string() } else { rocket.name.clone() };

    let name = labeled("Name", name_field("Untitled rocket", &rocket.name, Message::RocketName));
    let designer = labeled("Designer", name_field("Who built it", &rocket.designer, Message::RocketDesigner));
    let padded = |rows: Vec<Element<'a, Message>>| container(column(rows).spacing(SPACE_2)).padding([SPACE_3, SPACE_3]).width(Fill).boxed();

    // Nothing built yet: the two fields that are about the person, not the rocket.
    if rocket.ids().is_empty() {
        return (title, vec![padded(vec![name, designer])]);
    }

    let reference = rocket.reference_diameter().unwrap_or(0.0);
    let identity_summary =
        format!("\u{00D8}{} \u{00B7} {}", ui::bare(reference, Quantity::Length, units), ui::with_unit(rocket.length(), Quantity::Length, units));
    let identity = vec![
        name,
        designer,
        form.fixed("Reference \u{00D8}", reference, Quantity::Length),
        form.fixed("Length", rocket.length(), Quantity::Length),
        text_row("Parts", format!("{}", rocket.ids().len())),
    ];

    // The thresholds the gauge, the status strip, the Analyze lines and the health list judge the margin against.
    let bands = rocket.stability_bands();
    let limit = |label: &'static str, value: f64, band: Band| -> Element<'a, Message> {
        unit_input(label, value, Quantity::Calibers, &units).on_commit(move |v| Message::Band(band, v)).into()
    };
    let limit_rows = vec![
        limit("Marginal from", bands.marginal, Band::Marginal),
        limit("Stable from", bands.stable, Band::Stable),
        limit("Over from", bands.over, Band::Over),
    ];
    let limits_summary = format!("{:.2} \u{00B7} {:.2} \u{00B7} {:.2} cal", bands.marginal, bands.stable, bands.over);

    let sections = vec![
        Section::new("rocket", "Rocket", identity_summary, move || identity),
        Section::new("limits", "Stability limits", limits_summary, move || limit_rows),
    ];
    let mut out = Vec::new();
    let notes = joint_notes(rocket, ctx);
    if !notes.is_empty() {
        out.push(padded(notes));
    }
    out.push(state.accordion.view("rocket", Some("rocket"), sections, Message::Section));
    (title, out)
}
