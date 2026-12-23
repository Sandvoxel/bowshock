//! The CONDITIONS section: the launch fields of the selected flights, one or several at once.

use bowshock_sim::Turbulence;
use iced::widget::{column, container, mouse_area, row, text, Space};
use iced::{Element, Fill, Widget};

use crate::simulate::flight::Shared;
use crate::simulate::{provenance, Edit, Message, State};
use bowshock_app_core::flight::{MotorChoice, Spec};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::disclosure::disclosure;
use bowshock_ui::widgets::field::{input_field, labeled, select};
use bowshock_ui::widgets::segmented::segmented_fill;
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::unit_input;

use super::rename_field;
use super::site_picker::{site_actions, site_row};
use super::wind::wind_profile;

/// The CONDITIONS section of the selected flights, grouped by rocket, site, weather and rail. With several flights a field they agree on
/// shows the shared value, else a mixed `—` until edited; an edit sets the field on all of them.
pub(super) fn conditions<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let flights = state.edit_flights();
    let count = flights.len();
    let flight = state.selected_flight();
    let spec = &flight.spec;
    let shared = Shared::of(&flights);
    let system = &ctx.units;
    // A field shows the value the flights share; when they differ it is mixed (and the selected flight's value stands behind it).
    let field = |label: &'a str, shown: Option<f64>, fallback: f64, quantity: Quantity, make: fn(f64) -> Edit| -> Element<'a, Message> {
        unit_input(label, shown.unwrap_or(fallback), quantity, system)
            .mixed(shown.is_none())
            .on_commit(move |v| Message::Edit(make(v)))
            .on_scrub(move |v| Message::Edit(make(v)))
            .into()
    };

    let renaming = state.renaming.as_ref().filter(|(id, _)| *id == flight.id).map(|(_, b)| b.as_str());
    let title: Element<'a, Message> = match (count, renaming) {
        (1, Some(buffer)) => rename_field(buffer),
        (1, None) => mouse_area(
            text(format!("CONDITIONS · {}", flight.name.to_uppercase()))
                .font(MONO)
                .size(TEXT_LABEL)
                .style(theme::faint)
                .wrapping(text::Wrapping::None)
                .ellipsis(text::Ellipsis::End),
        )
        .on_double_click(Message::StartRename(flight.id))
        .boxed(),
        _ => text(format!("CONDITIONS · {count} FLIGHTS"))
            .font(MONO)
            .size(TEXT_LABEL)
            .style(theme::faint)
            .wrapping(text::Wrapping::None)
            .ellipsis(text::Ellipsis::End)
            .boxed(),
    };
    // The only section under the flights, so it is always open (the panel itself hides with the flights).
    let head = row![title, Space::new().width(Fill)].spacing(SPACE_2).align_y(iced::Center);
    let padding = iced::Padding { top: SPACE_2, right: SPACE_3, bottom: SPACE_3, left: SPACE_3 };

    let mut fields: Vec<Element<'a, Message>> = Vec::new();
    if count > 1 {
        let note = format!("— flights differ · an edit sets all {count}");
        fields.push(text(note).size(TEXT_BODY - 1.0).style(theme::muted).boxed());
    }
    // While comparing, the edited flight is not always one of the flights on show: say so instead of leaving the plots and the
    // fields to disagree.
    if state.shown.compare && count == 1 && flight.slot.is_none() {
        fields.push(text(format!("{} is not in the comparison", flight.name)).size(TEXT_BODY - 1.0).style(theme::muted).boxed());
    }

    // Grouped by what they describe: the rocket flown, where, the weather, and the rail.
    let heading = |name: &'static str| -> Element<'a, Message> {
        container(bowshock_ui::ui::label(name)).padding(iced::Padding { top: SPACE_2, ..iced::Padding::ZERO }).boxed()
    };

    fields.push(heading("ROCKET"));
    fields.push(configuration(ctx, &flights, spec));
    if count == 1 {
        fields.push(measured_field(state, ctx));
    }

    // Site, weather and rail fold away; closed, each says what it holds in one line.
    let group = |label: &'static str, key: &'static str, hint: String, rows: Vec<Element<'a, Message>>| -> Element<'a, Message> {
        disclosure(label, Some(hint), !state.folded.is_open(key), Message::Fold(key), rows)
    };
    let mut site: Vec<Element<'a, Message>> = vec![site_row(state, ctx)];
    site.extend(site_actions(state, ctx));
    site.push(field("Site altitude", shared.site_altitude, spec.site_altitude, Quantity::Altitude, Edit::SiteAltitude));
    // The terrain's height at the pad, offered (never applied by itself) once the site's terrain is in and it differs.
    if let Some(base) = state.terrain_for(ctx, spec).0.map(|t| t.base()).filter(|b| (b - spec.site_altitude).abs() >= 0.5) {
        let height = format!("{} {}", units::num_scaled(base, Quantity::Altitude, ctx.units, 0).0, Quantity::Altitude.unit_for(ctx.units).symbol);
        let tip = format!("Set the site altitude to the terrain's height at the pad, {height}");
        let button: Element<'a, Message> = push("From terrain", Weight::Ghost).tooltip(tip).on_press(Message::SiteFromTerrain).into();
        let value = text(height).font(MONO).size(TEXT_LABEL).style(theme::faint);
        site.push(row![Space::new().width(Fill), value, button].spacing(SPACE_2).align_y(iced::Center).boxed());
    }
    site.push(coord_field(state, false, &shared));
    site.push(coord_field(state, true, &shared));
    site.push(field("Field radius", shared.field_radius, spec.field_radius, Quantity::Altitude, Edit::FieldRadius));

    let site_hint = units::with_unit_scaled(spec.site_altitude, Quantity::Altitude, *system, 0);
    fields.push(group("Site", "site", site_hint, site));

    let mut weather: Vec<Element<'a, Message>> = Vec::new();
    if spec.wind_levels.is_empty() {
        weather.push(field("Wind", shared.wind_speed, spec.wind_speed, Quantity::Velocity, Edit::Wind));
        weather.push(field("Wind from", shared.wind_from, spec.wind_from, Quantity::Angle, Edit::WindFrom));
    } else {
        // A wind profile sets the wind: the constant one is shown, not offered.
        let value = |v: f64, q: Quantity| units::with_unit_scaled(v, q, *system, 1);
        weather.push(fixed("Wind", value(spec.wind_speed, Quantity::Velocity)));
        weather.push(fixed("Wind from", value(spec.wind_from, Quantity::Angle)));
    }
    weather.push(wind_profile(state, spec, &shared, count, system));
    let gusts = [Turbulence::Off, Turbulence::Low, Turbulence::Med, Turbulence::High].map(Some);
    weather.push(labeled(
        "Turbulence",
        segmented_fill(&[(gusts[0], "Off"), (gusts[1], "Low"), (gusts[2], "Med"), (gusts[3], "High")], shared.turbulence, |t| {
            Message::Edit(Edit::Turbulence(t.unwrap_or_default()))
        }),
    ));
    weather.push(field("Temperature", shared.temperature, spec.temperature, Quantity::Temperature, Edit::Temperature));
    weather.extend(source_lines(state));

    let gust = match spec.turbulence {
        Turbulence::Off => "no gusts",
        Turbulence::Low => "low gusts",
        Turbulence::Med => "medium gusts",
        Turbulence::High => "high gusts",
    };
    let weather_hint = format!(
        "{} · {gust} · {}",
        units::with_unit_scaled(spec.wind_speed, Quantity::Velocity, *system, 1),
        units::with_unit_scaled(spec.temperature, Quantity::Temperature, *system, 0)
    );
    fields.push(group("Weather", "weather", weather_hint, weather));

    // The launch rail under its own heading: "launch angle" alone did not say it is the rail's tilt.
    let mut rail: Vec<Element<'a, Message>> = Vec::new();
    rail.extend(start_rows(&shared, spec, system));
    if spec.air_start.is_none() {
        let tilt = field("Rail tilt", shared.launch_angle, spec.launch_angle, Quantity::Angle, Edit::LaunchAngle);
        rail.push(tip::hover(tilt, "The rail's angle from vertical"));
        // The rail always leans into the wind; say where that is rather than leave it to be known.
        let toward = match shared.wind_from {
            Some(from) => format!("into wind · {}", units::with_unit_scaled(from, Quantity::Angle, *system, 0)),
            None => "into the wind".to_string(),
        };
        let lean = labeled(
            "Rail leans",
            container(text(toward).font(MONO).size(TEXT_BODY).style(theme::faint).wrapping(text::Wrapping::None)).padding([0.0, SPACE_2]).boxed(),
        );
        rail.push(tip::hover(lean, "The rail tilts toward the bearing the wind comes from (Wind from); change Wind from to aim it elsewhere"));
        rail.push(field("Rail length", shared.rail_length, spec.rail_length, Quantity::Length, Edit::RailLength));
    }
    let rail_hint = match spec.air_start {
        Some(_) => "In the air".to_string(),
        None => format!(
            "{} · {}",
            units::with_unit_scaled(spec.launch_angle, Quantity::Angle, *system, 0),
            units::with_unit_scaled(spec.rail_length, Quantity::Length, *system, 0)
        ),
    };
    fields.push(group("Launch rail", "rail", rail_hint, rail));

    container(column![head, column(fields).spacing(SPACE_2)].spacing(SPACE_2)).padding(padding).boxed()
}

#[derive(Clone, PartialEq)]
struct ConfigChoice(MotorChoice, String);

impl std::fmt::Display for ConfigChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

pub(super) fn binding_label(ctx: &Ctx, choice: &MotorChoice) -> String {
    let rocket = ctx.doc.rocket();
    match choice {
        MotorChoice::Active => {
            rocket.configuration_name(rocket.active_config_id()).map_or_else(|| "Follow active configuration".into(), |name| format!("Active · {name}"))
        }
        MotorChoice::Config(id) => rocket.configuration_name(*id).unwrap_or_else(|| "Missing configuration".into()),
        MotorChoice::Motor(m) => format!("Motor override: {}", m.designation),
    }
}

fn configuration<'a>(ctx: &Ctx, flights: &[&crate::simulate::flight::Flight], spec: &Spec) -> Element<'a, Message> {
    let choice = |motor| {
        let label = binding_label(ctx, &motor);
        ConfigChoice(motor, label)
    };
    let mut options = vec![choice(MotorChoice::Active)];
    options.extend(ctx.doc.rocket().configurations().iter().map(|c| choice(MotorChoice::Config(c.id))));
    let selected = flights.iter().all(|f| f.spec.motor == spec.motor).then(|| choice(spec.motor.clone()));
    labeled("Configuration", select(options, selected, |choice: ConfigChoice| Message::BindConfiguration(choice.0)))
}

/// Where the site and weather values of the edited flights came from: one muted line a source (`Wind: Typed`), details in its tip.
/// Flights that disagree say so; nothing recorded shows nothing.
fn source_lines<'a>(state: &'a State) -> Vec<Element<'a, Message>> {
    let flights = state.edit_flights();
    let Some(first) = flights.first() else { return Vec::new() };
    let provenance = &first.spec.provenance.0;
    let clock = provenance::Clock::now();
    if flights.iter().any(|f| f.spec.provenance.0 != *provenance) {
        return vec![text("Sources differ between these flights").size(TEXT_LABEL).style(theme::faint).boxed()];
    }
    provenance::lines(provenance, clock).into_iter().map(|(line, detail)| tip::hover(text(line).size(TEXT_LABEL).style(theme::faint).boxed(), detail)).collect()
}

/// A condition the screen shows but does not offer to edit: the label and its value, muted.
fn fixed<'a>(name: &'a str, value: String) -> Element<'a, Message> {
    let value = text(value).font(MONO).size(TEXT_BODY).style(theme::faint);
    tip::hover(labeled(name, container(value).padding([0.0, SPACE_2]).boxed()), "Set by the wind profile: edit the profile, or clear it for a constant wind")
}

/// Where an air start begins when it is switched on: 1 km up at 100 m/s.
const AIR_START: bowshock_model::AirStart = bowshock_model::AirStart { altitude: 1000.0, speed: 100.0 };

/// `Start  Pad | Air start`, and while the selected flight starts in the air its altitude and speed. An edit of either sets the
/// pair on every selected flight.
fn start_rows<'a>(shared: &Shared, spec: &Spec, system: &'a UnitSystem) -> Vec<Element<'a, Message>> {
    let current = shared.air_start.map(|a| a.is_some());
    let toggle = segmented_fill(&[(Some(false), "Pad"), (Some(true), "In the air")], current, |on| {
        Message::Edit(Edit::AirStart((on == Some(true)).then_some(AIR_START)))
    });
    // Not staging: an upper stage's ignition comes from the rocket's stages and configuration. This is for a rocket released aloft
    // (a balloon or an aircraft), so the flight begins at that height and speed.
    let tip =
        "Where the whole flight begins: on the pad, or released in the air (from a balloon or an aircraft). Staging is set by the rocket's stages, not here.";
    let mut rows = vec![tip::hover(labeled("Launch from", toggle), tip)];
    if let Some(start) = spec.air_start {
        let mixed = shared.air_start.is_none();
        let altitude = unit_input("Start altitude", start.altitude, Quantity::Altitude, system)
            .mixed(mixed)
            .on_commit(move |altitude| Message::Edit(Edit::AirStart(Some(bowshock_model::AirStart { altitude, ..start }))));
        let speed = unit_input("Start speed", start.speed, Quantity::Velocity, system)
            .mixed(mixed)
            .on_commit(move |speed| Message::Edit(Edit::AirStart(Some(bowshock_model::AirStart { speed, ..start }))));
        rows.push(altitude.into());
        rows.push(speed.into());
    }
    rows
}

/// The latitude (`lon` false) or longitude field, in degrees: blank is no location (a flat Earth); Enter applies what is typed.
fn coord_field<'a>(state: &'a State, lon: bool, shared: &Shared) -> Element<'a, Message> {
    let placeholder = if shared.location.is_none() { "—" } else { "Optional" };
    let input = input_field(placeholder, &state.coord_text[usize::from(lon)])
        .on_input(move |t| Message::CoordInput(lon, t))
        .on_submit(Message::CoordCommit)
        .width(Fill);
    labeled(if lon { "Longitude °" } else { "Latitude °" }, input.boxed())
}

/// The apogee the rocket really reached on the selected flight: empty until recorded, and clearing it removes the record.
fn measured_field<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let input = input_field("Optional", &state.measured_text).on_input(Message::MeasuredInput).on_submit(Message::MeasuredCommit).width(Fill);
    let unit = text(Quantity::Altitude.unit_for(ctx.units).symbol).font(MONO).size(TEXT_LABEL).style(theme::faint);
    let field = row![labeled("Real apogee", input.boxed()), unit].spacing(SPACE_2).align_y(iced::Center);
    let tip_text = "The apogee this flight really reached, above the pad. Other flights of this rocket use it to correct their predicted apogee.";
    tip::hover(field.boxed(), tip_text)
}
