//! The left column of the Simulate screen: the flights list (with the compare checkboxes) over the conditions of the flights
//! selected for editing. The motor and its delay belong to the configuration, so Conditions holds the launch only.

use iced::widget::{button, column, container, mouse_area, row, scrollable, text, text_input, tooltip, Space};
use iced::{Background, Border, Element, Fill, Length, Theme, Widget};

use crate::simulate::flight::Flight;
use crate::simulate::{keys, Message, State, MAX_COMPARED};
use bowshock_app_core::flight::{self, Spec};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::field::rule;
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

/// What `compare +` explains: the ticks, the reference and what the plots draw of it.
const COMPARE_TIP: &str = "Add a flight to compare. Tick up to four flights to overlay them: the highlighted one is the reference, its events are \
                           drawn and the others are compared against it.";

/// The whole column.
pub fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let title = if state.shown.compare { format!("FLIGHTS · {} COMPARED", state.ticked()) } else { "FLIGHTS".to_string() };
    let add: Element<'a, Message> = push("compare +", Weight::Ghost).tooltip(COMPARE_TIP).on_press(Message::AddFlight).into();
    let head = container(row![ui::label(title), Space::new().width(Fill), add].align_y(iced::Center)).padding([0.0, SPACE_2]).height(32);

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
    text_input("Flight name", buffer)
        .id(RENAME_ID)
        .on_input(Message::RenameInput)
        .on_submit(Message::CommitRename)
        .size(TEXT_BODY)
        .padding([1.0, SPACE_1])
        .style(theme::input)
        .width(Fill)
        .boxed()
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
    let tick: Element<'a, Message> = if slot.is_none() && state.ticked() >= MAX_COMPARED {
        let tip = container(text(format!("Compare up to {MAX_COMPARED} flights")).size(TEXT_BODY)).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
        tooltip(tick, tip).position(tooltip::Position::Right).boxed()
    } else {
        tick.boxed()
    };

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
    let sub = format!("{} · {}", flight::motor_label(ctx, &flight.spec), key_condition(&flight.spec, ctx.units));
    let left = column![
        row(name).spacing(SPACE_2).align_y(iced::Center),
        text(sub).font(MONO).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End)
    ]
    .spacing(1);

    let severity = if flight.error.is_some() { Some(Severity::Err) } else { flight.run.as_ref().map(|r| r.severity(&ctx.effective_checks())) };
    let pick = status_color(severity, stale);
    let square = container(Space::new()).width(6).height(6).style(move |theme: &Theme| {
        let c = pick(theme::tokens(theme));
        if severity.is_some() {
            container::Style { background: Some(Background::Color(c)), ..container::Style::default() }
        } else {
            container::Style { border: Border { color: c, width: 1.0, radius: 0.0.into() }, ..container::Style::default() }
        }
    });
    // The apogee is the results panel's; the row says only whether the result is still good.
    let apogee: Element<'a, Message> = match &flight.run {
        Some(_) if stale => {
            tip::hover(text("changed").font(MONO).size(TEXT_LABEL).style(theme::colored(|t| t.warn)).boxed(), "Conditions changed since this result")
        }
        Some(_) => Space::new().boxed(),
        None if flight.running => text("running…").font(MONO).size(TEXT_LABEL).style(theme::faint).boxed(),
        None => Space::new().boxed(),
    };
    // Before a run there is nothing to show at the right: no dash and no empty status square.
    let right: Element<'a, Message> = if flight.run.is_none() && !flight.running && flight.error.is_none() {
        Space::new().boxed()
    } else {
        column![apogee, square].spacing(SPACE_1).align_x(iced::Right).boxed()
    };

    let content = row![left, Space::new().width(Fill), right].align_y(iced::Center);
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
    container(row![edge, tick, main].align_y(iced::Center))
        .width(Fill)
        .height(Length::Fixed(ROW_H))
        .style(move |theme: &Theme| container::Style {
            background: selected.then(|| Background::Color(theme::tokens(theme).bg_300)),
            ..container::Style::default()
        })
        .boxed()
}
