//! The Rocket inspector (nothing selected): name and designer, then an accordion of `Rocket`, `Stability limits` and Health.
//! A stage with no joint between its motors keeps a note with the fix.

use super::{parse_list, PublisherField};
use bowshock_model::{Rocket, StageIssue};
use iced::widget::{column, container, text, text_input};
use iced::{Element, Fill, Widget};

use super::form::{text_row, Form};
use super::{Band, Message, State};
use bowshock_app_core::checks::{Id, Stance};
use bowshock_app_core::Ctx;
use bowshock_sim::from_model::Level;
use bowshock_ui::theme;
use bowshock_ui::tokens::{CONTROL_H, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::tip;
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

/// The text a parsed field shows: what the user last typed while it still parses to the stored value, else the stored value's own
/// rendering (so typing `a, ` keeps its comma and an undo still refreshes the field).
fn shown(state: &State, key: &'static str, stored: String, same: impl Fn(&str) -> bool) -> String {
    match state.drafts.get(key) {
        Some(draft) if same(draft) => draft.clone(),
        _ => stored,
    }
}

fn list_field<'a>(
    state: &'a State,
    key: &'static str,
    placeholder: &'static str,
    stored: &[String],
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    let value = shown(state, key, stored.join(", "), |d| parse_list(d) == stored);
    text_input(placeholder, value).on_input(on_input).size(TEXT_BODY).padding([CONTROL_H / 2.0 - 10.0, SPACE_2]).style(ruled).boxed()
}

/// The Publisher rows of an assembly: who sells it, for how much, under what terms, what it fits.
fn publisher_rows<'a>(rocket: &Rocket, state: &'a State) -> Vec<Element<'a, Message>> {
    let vendor = rocket.info.vendor.clone().unwrap_or_default();
    let plain = |label: &'static str, field: PublisherField, placeholder: &'static str, stored: &str| -> Element<'a, Message> {
        let value = shown(state, field.draft_key(), stored.to_string(), |d| d == stored);
        let input = text_input(placeholder, value)
            .on_input(move |s| Message::Publisher(field, s))
            .size(TEXT_BODY)
            .padding([CONTROL_H / 2.0 - 10.0, SPACE_2])
            .style(ruled);
        labeled(label, input.boxed())
    };
    let price = vendor.price_usd.map(|p| p.to_string()).unwrap_or_default();
    let price_value = shown(state, PublisherField::Price.draft_key(), price.clone(), |d| {
        let d = d.trim();
        if d.is_empty() {
            price.is_empty()
        } else {
            d.parse::<f64>().is_ok_and(|v| v.to_string() == price)
        }
    });
    let price_input = text_input("USD", price_value)
        .on_input(|s| Message::Publisher(PublisherField::Price, s))
        .size(TEXT_BODY)
        .padding([CONTROL_H / 2.0 - 10.0, SPACE_2])
        .style(ruled);
    vec![
        plain("Manufacturer", PublisherField::Manufacturer, "Who makes it", &vendor.manufacturer),
        plain("Part number", PublisherField::PartNumber, "Their part number", &vendor.part_number),
        plain("Link", PublisherField::Url, "Where to buy it", &vendor.url),
        labeled("Price (USD)", price_input.boxed()),
        plain("Licence", PublisherField::Licence, "Terms of sharing", &vendor.licence),
        labeled(
            "Fits",
            list_field(state, PublisherField::Fits.draft_key(), "Sizes or kits, comma-separated", &vendor.fits, |s| {
                Message::Publisher(PublisherField::Fits, s)
            }),
        ),
    ]
}

/// The note, and the fix, of a stage with no joint between its two motors (nothing for a healthy rocket).
fn joint_notes<'a>(rocket: &Rocket, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let units = ctx.settings.units;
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

/// How `rocket` overrides check `id`, in words: "off", "on", "minimum margin 2.0×", joined.
fn override_words(rocket: &Rocket, id: Id, units: bowshock_ui::units::UnitSystem) -> String {
    let mut parts = Vec::new();
    match id.stance(rocket) {
        Stance::Off => parts.push("off".to_string()),
        Stance::On => parts.push("on".to_string()),
        Stance::Follow => {}
    }
    if let (Some(v), Some(t)) = (id.threshold_override(rocket), id.threshold()) {
        parts.push(format!("{} {}{}", t.label.to_lowercase(), ui::with_unit(v, t.quantity, units), t.suffix));
    }
    parts.join(", ")
}

/// The Health section: every issue the status strip counts, each with *Turn off for this rocket*, then the checks this rocket
/// overrides with a *Restore* each. Returns the summary and rows.
fn health_rows<'a>(rocket: &Rocket, ctx: &'a Ctx) -> (String, Vec<Element<'a, Message>>) {
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let issues: Vec<_> = ctx.physics.issues().collect();
    for w in &issues {
        let severity = if w.level == Level::Err { Severity::Err } else { Severity::Warn };
        let mut badge = chip(severity, w.message.clone());
        if w.part.is_some() || w.target.is_some() {
            badge = badge.on_press(Message::ShowIssue(w.part, w.target));
        }
        rows.push(badge.into());
        let optimum = ctx.physics.flight().and_then(|f| f.optimum_delay);
        let fix = w.part.zip(optimum).filter(|_| w.check == Some(bowshock_sim::from_model::Check::EjectionDelay));
        if let Some((mount, fix)) = fix.and_then(|(m, o)| bowshock_app_core::health::delay_fix(rocket, ctx.physics.motors(), o, m).map(|f| (m, f))) {
            let words = ui::with_unit(fix.delay, Quantity::Time, ctx.settings.units);
            let verb = if fix.shipped.is_some() { "Apply" } else { "Use" };
            rows.push(
                button(format!("{verb} {words}"), Weight::Ghost)
                    .small()
                    .tooltip("Set the best ejection delay this motor can give")
                    .on_press(Message::FixDelay(mount, fix))
                    .into(),
            );
        }
        if let Some(id) = w.check.map(Id::of_check).filter(|id| !id.locked()) {
            rows.push(
                button("Turn off for this rocket", Weight::Ghost)
                    .small()
                    .tooltip(format!("Stops \u{201C}{}\u{201D} warning for this rocket only. Saved in its file.", id.label()))
                    .on_press(Message::TurnOffCheck(id))
                    .into(),
            );
        }
    }
    if issues.is_empty() {
        rows.push(text("No issues").size(TEXT_LABEL).style(theme::muted).boxed());
    }
    // Where the default launch leaves what the model has data for: notices, not issues (the status strip does not count them).
    let notes = ctx.physics.flight().map(|f| f.envelope.clone()).unwrap_or_default();
    if !notes.is_empty() {
        rows.push(ui::label("OUTSIDE THE TESTED DATA"));
        for note in &notes {
            rows.push(tip::hover(chip(Severity::Info, note.label.clone()), note.detail.clone()));
        }
    }
    let overridden: Vec<Id> = Id::ALL.into_iter().filter(|id| id.overridden(rocket)).collect();
    if !overridden.is_empty() {
        rows.push(ui::label("OVERRIDDEN FOR THIS ROCKET"));
        for id in &overridden {
            let id = *id;
            let words = override_words(rocket, id, ctx.settings.units);
            let line = iced::widget::row![
                column![text(id.label()).size(TEXT_BODY).style(theme::ink), text(words).size(TEXT_LABEL).style(theme::muted)].spacing(2).width(Fill),
                Element::from(button("Restore", Weight::Ghost).small().tooltip("Follow your settings again").on_press(Message::RestoreCheck(id))),
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center);
            rows.push(line.boxed());
        }
    }
    let mut counts = Vec::new();
    if !issues.is_empty() {
        counts.push(issues.len().to_string());
    }
    if !notes.is_empty() {
        counts.push(format!("{} outside range", notes.len()));
    }
    if !overridden.is_empty() {
        counts.push(format!("{} overridden", overridden.len()));
    }
    let summary = if counts.is_empty() { "none".to_string() } else { counts.join(" \u{00B7} ") };
    (summary, rows)
}

/// Rocket-level recovery summary and ground-tests entry point when the rocket has ejection charges.
fn recovery_rows<'a>(rocket: &Rocket) -> (String, Tone, Vec<Element<'a, Message>>) {
    let charges = rocket.charge_parts();
    let total = charges.len();
    let (all_tested, summary) = super::ground_tests::coverage(rocket, &charges);
    let tone = if all_tested { Tone::Ok } else { Tone::Warn };
    let status = chip(if all_tested { Severity::Ok } else { Severity::Warn }, summary.clone());
    let open = button("Ground tests\u{2026}", Weight::Secondary)
        .small()
        .tooltip("Open the ground-test plan and log for all charges")
        .on_press(Message::OpenGroundTests);
    let rows = vec![text_row("Ejection charges", total.to_string()), labeled("Ground tests", status.into()), open.into()];
    (summary, tone, rows)
}

/// The header title and the sections of the Rocket inspector.
pub fn view<'a>(ctx: &'a Ctx, state: &'a State) -> (String, Vec<Element<'a, Message>>) {
    let rocket = ctx.doc.rocket();
    let form = Form { ctx, limit: None, first: None };
    let units = ctx.settings.units;
    let title = if rocket.name.is_empty() { "Rocket".to_string() } else { rocket.name.clone() };

    let name = labeled("Name", name_field("Untitled rocket", &rocket.name, Message::RocketName));
    let designer = labeled("Designer", name_field("Who built it", &rocket.designer, Message::RocketDesigner));
    let description = labeled("Description", name_field("What it is", &rocket.info.description, Message::RocketDescription));
    let tags = labeled("Tags", list_field(state, "rocket:tags", "Comma-separated", &rocket.info.tags, Message::RocketTags));
    let padded = |rows: Vec<Element<'a, Message>>| container(column(rows).spacing(SPACE_2)).padding([SPACE_3, SPACE_3]).width(Fill).boxed();

    // Nothing built yet: the two fields that are about the person, not the rocket.
    if rocket.ids().is_empty() {
        let mut rows = vec![name, designer, description, tags];
        if ctx.assembly_doc.is_some() {
            rows.extend(publisher_rows(rocket, state));
        }
        return (title, vec![padded(rows)]);
    }

    let reference = rocket.reference_diameter().unwrap_or(0.0);
    let identity_summary =
        format!("\u{00D8}{} \u{00B7} {}", ui::bare(reference, Quantity::Length, units), ui::with_unit(rocket.length(), Quantity::Length, units));
    let identity = vec![
        name,
        designer,
        description,
        tags,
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

    let (health_summary, health) = health_rows(rocket, ctx);
    let mut sections = vec![
        Section::new("rocket", "Rocket", identity_summary, move || identity),
        Section::new("limits", "Stability limits", limits_summary, move || limit_rows),
    ];
    if !rocket.charge_parts().is_empty() {
        let (summary, tone, rows) = recovery_rows(rocket);
        sections.push(Section::new("recovery", "Recovery", summary, move || rows).tone(tone));
    }
    sections.push(Section::new("health", "Health", health_summary, move || health));
    if ctx.assembly_doc.is_some() {
        let rows = publisher_rows(rocket, state);
        let summary = rocket.info.vendor.as_ref().map(|v| v.manufacturer.clone()).unwrap_or_default();
        sections.insert(1, Section::new("publisher", "Publisher", summary, move || rows));
    }
    let mut out = Vec::new();
    let notes = joint_notes(rocket, ctx);
    if !notes.is_empty() {
        out.push(padded(notes));
    }
    out.push(state.accordion.view("rocket", Some("rocket"), sections, Message::Section));
    (title, out)
}
