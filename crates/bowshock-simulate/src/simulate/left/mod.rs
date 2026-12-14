//! The left column of the Simulate screen: the flights list (with the compare checkboxes) over the conditions of the flights
//! selected for editing, including which configuration each scenario flies.

use iced::widget::{button, column, container, mouse_area, popover, row, scrollable, text, text_input, tooltip, Space};
use iced::{Background, Border, Element, Fill, Length, Theme, Widget};

use crate::simulate::flight::Flight;
use crate::simulate::{keys, Message, State, MAX_COMPARED};
use bowshock_app_core::flight::Spec;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::plot::SeriesColor;
use bowshock_ui::widgets::tip;

mod conditions;
mod site_picker;
mod wind;

pub(super) use site_picker::{SITE_RENAME_ID, SITE_SAVE_ID, SITE_SEARCH_ID};

use conditions::conditions;

/// Height of a flight row (the kit's 44 px list rows).
const ROW_H: f32 = 44.0;

/// How many rows of the list show before it scrolls on its own: the half row at the end says there are more.
const LIST_ROWS: f32 = 4.5;

/// The widget id of the rename field.
pub(super) const RENAME_ID: &str = "flight-rename";

/// Width of the accent edge of the selected row.
const EDGE_W: f32 = 2.0;

/// What the compare checkbox changes, independently of flight selection.
const COMPARE_TIP: &str = "Tick up to four flights to overlay their results. Select a plotted flight to make it the reference.";

/// The whole column.
pub fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let add: Element<'a, Message> = push("Add flight", Weight::Ghost)
        .tooltip("Add a flight using the selected launch conditions and the current rocket configuration")
        .on_press(Message::AddFlight)
        .into();
    let duplicate: Element<'a, Message> =
        push("Duplicate", Weight::Ghost).tooltip("Duplicate the selected flight, including its configuration").on_press(Message::DuplicateFlight).into();
    let hide: Element<'a, Message> = icon_button(Mark::ChevronLeft, "Hide flights and conditions").on_press(Message::FlightsOpen(false)).width(22).into();
    let label = format!("FLIGHTS {}/{MAX_COMPARED}", state.ticked());
    let label = tip::hover(ui::label(label), COMPARE_TIP);
    let head = container(row![label, Space::new().width(Fill), add, duplicate, hide].align_y(iced::Center)).padding([0.0, SPACE_2]).height(32);

    let rows = column(state.flights.iter().map(|f| flight_row(state, ctx, f)));
    let list_h = (state.flights.len() as f32).min(LIST_ROWS) * ROW_H;
    let list = scrollable(rows).direction(theme::thin_scrollbar()).style(theme::scroll).height(list_h);
    let conditions = scrollable(conditions(state, ctx)).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill);

    // The tracker is invisible: it only keeps `state.modifiers` current for the row clicks.
    let held = keys::track(state.modifiers.unwrap_or(ctx.env.drive_modifiers), Message::Modifiers);
    column![held, head, list, rule(), conditions].height(Fill).boxed()
}

/// The inline text field that renames a flight (Enter commits, Esc cancels).
fn rename_field<'a>(buffer: &'a str) -> Element<'a, Message> {
    let input = text_input("Flight name", buffer)
        .id(RENAME_ID)
        .on_input(Message::RenameInput)
        .on_submit(Message::CommitRename)
        .size(TEXT_BODY)
        .padding([1.0, SPACE_1])
        .style(theme::input)
        .width(Fill)
        .boxed();
    // Clicking away keeps what was typed, as Enter does; Esc is the way to drop it.
    bowshock_ui::widgets::press_outside::on_press_outside(input, Message::CommitRename)
}

/// The condition that tells a flight apart, for the list's second line: the temperature of a hot or cold day, else the wind.
fn key_condition(spec: &Spec, system: UnitSystem) -> String {
    if (spec.temperature - 288.15).abs() > 5.0 {
        units::with_unit_scaled(spec.temperature, Quantity::Temperature, system, 0)
    } else {
        units::with_unit_scaled(spec.wind_speed, Quantity::Velocity, system, 1)
    }
}

fn status_color(severity: Option<Severity>, stale: bool) -> fn(&Tokens) -> iced::Color {
    match (severity, stale) {
        (None, _) => |t| t.line_200,
        (Some(_), true) => |t| t.ink_faint,
        (Some(Severity::Ok), _) => |t| t.ok,
        (Some(Severity::Warn), _) => |t| t.warn,
        (Some(Severity::Err), _) => |t| t.err,
        (Some(Severity::Info), _) => |t| t.ink_muted,
    }
}

/// One row: the compare checkbox, name and `motor · condition`, apogee and the status square.
fn flight_row<'a>(state: &'a State, ctx: &'a Ctx, flight: &'a Flight) -> Element<'a, Message> {
    let selected = state.is_selected(flight.id);
    let stale = flight.is_stale(state.stamp(ctx, &flight.spec));
    let is_ref = state.shown.compare && state.shown.ids.get(state.shown.reference) == Some(&flight.id);

    let slot = flight.slot;
    let box_ = container(Space::new()).width(12).height(12).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        match slot {
            Some(s) => {
                let c = SeriesColor::Series(s).resolve(t);
                container::Style { background: Some(Background::Color(c)), border: theme::frame(c), ..container::Style::default() }
            }
            None => container::Style { border: theme::frame(t.ink_faint), ..container::Style::default() },
        }
    });
    let tick = button(container(box_).center_y(Fill))
        .padding([0.0, SPACE_2])
        .height(Fill)
        .style(|theme: &Theme, status| {
            let t = theme::tokens(theme);
            let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style { background: hot.then_some(Background::Color(t.bg_400)), ..button::Style::default() }
        })
        .on_press(Message::Tick(flight.id));
    let label = if slot.is_none() && state.ticked() >= MAX_COMPARED {
        format!("Untick a flight first · compare up to {MAX_COMPARED}")
    } else if slot.is_some() {
        format!("Remove {} from comparison", flight.name)
    } else {
        format!("Include {} in comparison", flight.name)
    };
    let tip = container(text(label).size(TEXT_BODY)).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
    let tick = tooltip(tick, tip).position(tooltip::Position::Right);

    // The name's own area takes every press (so the row's button never sees it): it selects like the row, and a second press in
    // the double-click window renames.
    let title: Element<'a, Message> = match state.renaming.as_ref().filter(|(id, _)| *id == flight.id) {
        Some((_, buffer)) => rename_field(buffer),
        None => mouse_area(text(flight.name.as_str()).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End))
            .on_press(Message::Click(flight.id))
            .on_double_click(Message::StartRename(flight.id))
            .boxed(),
    };
    let mut name: Vec<Element<'a, Message>> = vec![title];
    if is_ref {
        name.push(container(text("REF").font(MONO).size(9)).padding([0.0, 3.0]).style(theme::keycap).boxed());
    }
    let binding = conditions::binding_label(ctx, &flight.spec.motor);
    let sub = format!("{binding} · {}", key_condition(&flight.spec, ctx.units));
    let left = column![
        row(name).spacing(SPACE_2).align_y(iced::Center),
        text(sub).font(MONO).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End)
    ]
    .spacing(1);

    let status = state.result_status(ctx, flight);
    let severity = if flight.error.is_some() { Some(Severity::Err) } else { flight.run.as_ref().map(|r| r.severity(&ctx.effective_checks())) };
    let pick = status_color(severity, stale && flight.error.is_none());
    let square = container(Space::new()).width(6).height(6).style(move |theme: &Theme| {
        let c = pick(theme::tokens(theme));
        if severity.is_some() {
            container::Style { background: Some(Background::Color(c)), ..container::Style::default() }
        } else {
            container::Style { border: Border { color: c, width: 1.0, radius: 0.0.into() }, ..container::Style::default() }
        }
    });
    let right: Element<'a, Message> = if status == super::ResultStatus::Ready || (slot.is_none() && status == super::ResultStatus::NotRun) {
        if severity.is_some() {
            square.boxed()
        } else {
            Space::new().boxed()
        }
    } else {
        let status = text(status.label(flight.run.is_some())).font(MONO).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None);
        let status = match &flight.error {
            Some(error) => tip::hover(status.boxed(), error.as_str()),
            None => status.boxed(),
        };
        column![status, square].spacing(SPACE_1).align_x(iced::Right).boxed()
    };

    let content = row![left.width(Fill), right].spacing(SPACE_2).align_y(iced::Center);
    let main = button(content)
        .width(Fill)
        .height(Fill)
        .padding([0.0, SPACE_3])
        .style(move |theme: &Theme, status| {
            let t = theme::tokens(theme);
            let hot = matches!(status, button::Status::Hovered | button::Status::Pressed) && !selected;
            button::Style { background: hot.then_some(Background::Color(t.bg_300.scale_alpha(0.6))), text_color: t.ink, ..button::Style::default() }
        })
        .on_press(Message::Click(flight.id));

    let edge = container(Space::new()).width(EDGE_W).height(Fill).style(move |theme: &Theme| container::Style {
        background: selected.then(|| Background::Color(theme::tokens(theme).accent)),
        ..container::Style::default()
    });
    let row = container(row![edge, tick, main].align_y(iced::Center)).width(Fill).height(Length::Fixed(ROW_H)).style(move |theme: &Theme| container::Style {
        background: selected.then(|| Background::Color(theme::tokens(theme).bg_300)),
        ..container::Style::default()
    });
    let row = mouse_area(row).on_right_press(Message::FlightMenu(Some(flight.id)));
    if state.flight_menu != Some(flight.id) {
        return row.boxed();
    }
    // The right-click menu hangs under the row; a press outside closes it.
    popover(row, Some(flight_menu(state))).position(popover::Position::Bottom).gap(SPACE_1).on_close(Message::FlightMenu(None)).boxed()
}

/// Rename, Duplicate and Delete for the flight right-clicked (Duplicate and Delete act on every selected flight, as the list's
/// buttons do).
fn flight_menu<'a>(state: &'a State) -> Element<'a, Message> {
    let several = state.edit_ids().len() > 1;
    let item = |label: &'a str, message: Option<Message>| -> Element<'a, Message> {
        let entry = push(label, Weight::Ghost).width(Fill);
        match message {
            Some(m) => entry.on_press(m).into(),
            None => entry.into(),
        }
    };
    let rename = item("Rename", (!several).then(|| Message::StartRename(state.primary())));
    let duplicate = item("Duplicate", Some(Message::DuplicateFlight));
    let delete = item(if several { "Delete selected" } else { "Delete" }, Some(Message::RemoveFlight));
    container(column![rename, duplicate, delete].spacing(2)).width(160).padding(SPACE_1).style(theme::overlay).boxed()
}
