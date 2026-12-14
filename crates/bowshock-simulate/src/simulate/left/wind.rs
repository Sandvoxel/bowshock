//! The wind profile row and its editor card, with the forecast fetch row.

use iced::widget::{button, column, container, popover, row, scrollable, text, Space};
use iced::{Background, Element, Fill, Theme, Widget};
use std::fmt;

use crate::simulate::flight::Shared;
use crate::simulate::forecast::{surface_layer_levels, SURFACE_LAYER_HEIGHTS};
use crate::simulate::{Edit, Message, State};
use bowshock_app_core::flight::Spec;
use bowshock_sim::{SurfaceLayer, POWER_LAW_EXPONENT};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::field::{checkbox, labeled, rule, select};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::spinner::spinner;
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::unit_input;

/// Width of the wind profile popover.
const WIND_CARD_W: f32 = 272.0;

/// The Wind profile row: `Constant`, or how many levels and the speeds they span, with the button that opens the editor (a card
/// beside the column, [`wind_card`]). With several flights the table is the selected flight's, and an edit sets every one of them.
pub(super) fn wind_profile<'a>(state: &'a State, spec: &'a Spec, shared: &Shared, count: usize, system: &'a UnitSystem) -> Element<'a, Message> {
    let levels = &spec.wind_levels;
    let summary = match levels.len() {
        0 => "Constant".to_string(),
        n => format!("{n} level{}", if n == 1 { "" } else { "s" }),
    };
    // What the levels span, for the hover over the summary.
    let span = {
        let speeds = levels.iter().map(|l| l.speed);
        let (lo, hi) = (speeds.clone().fold(f64::INFINITY, f64::min), speeds.fold(f64::NEG_INFINITY, f64::max));
        let top = levels.iter().map(|l| l.altitude).fold(0.0, f64::max);
        let unit = Quantity::Velocity.unit_for(*system).symbol;
        format!(
            "{}–{} {unit} up to {}",
            units::num_scaled(lo, Quantity::Velocity, *system, 1).0,
            units::num_scaled(hi, Quantity::Velocity, *system, 1).0,
            units::with_unit_scaled(top, Quantity::Altitude, *system, 0)
        )
    };
    let open = state.wind_open;
    let toggle: Element<'a, Message> =
        push(if open { "Done" } else { "Edit" }, Weight::Ghost).tooltip("The wind at altitudes above the ground").on_press(Message::WindTable(!open)).into();
    let summary: Element<'a, Message> = text(summary).font(MONO).size(TEXT_BODY - 1.0).boxed();
    let summary = if levels.is_empty() { summary } else { tip::hover(summary, span) };
    let shown = row![summary, Space::new().width(Fill), toggle].align_y(iced::Center);
    // The editor is a card anchored under this row, as tall as its levels need; a press outside it closes it.
    let shown: Element<'a, Message> = if open {
        popover(shown, Some(wind_editor(state, spec, shared, count, system)))
            .position(popover::Position::Bottom)
            .gap(SPACE_1)
            .on_close(Message::WindTable(false))
            .boxed()
    } else {
        shown.boxed()
    };
    labeled("Wind profile", shown)
}

/// The editor of the wind profile: one line a level (`1000 m · 4.2 m/s · 250°`; clicking it opens its three fields under it),
/// each removable, then Add level, Power law and Clear, the forecast and its credit.
fn wind_editor<'a>(state: &'a State, spec: &'a Spec, shared: &Shared, count: usize, system: &'a UnitSystem) -> Element<'a, Message> {
    let levels = &spec.wind_levels;
    let close: Element<'a, Message> = icon_button(Mark::Close, "Close the wind profile").on_press(Message::WindTable(false)).width(22).into();
    let mut out: Vec<Element<'a, Message>> = vec![row![ui::label("WIND PROFILE"), Space::new().width(Fill), close].align_y(iced::Center).boxed()];
    if count > 1 && shared.wind_levels.is_none() {
        out.push(text(format!("— flights differ · an edit sets all {count}")).size(TEXT_BODY - 1.0).style(theme::muted).boxed());
    }
    if levels.is_empty() {
        out.push(
            text("No levels: the wind is the constant one. Add a level, or fill the profile by the power law of the ground wind.")
                .size(TEXT_LABEL)
                .style(theme::faint)
                .boxed(),
        );
    }
    for (i, l) in levels.iter().enumerate() {
        let selected = state.wind_level == Some(i);
        let summary = format!(
            "{} · {} · {}",
            units::with_unit_scaled(l.altitude, Quantity::Altitude, *system, 0),
            units::with_unit_scaled(l.speed, Quantity::Velocity, *system, 1),
            units::with_unit_scaled(l.from, Quantity::Angle, *system, 0)
        );
        let line = button(text(summary).font(MONO).size(TEXT_BODY - 1.0))
            .width(Fill)
            .padding([2.0, SPACE_1])
            .style(move |theme: &Theme, status| {
                let t = theme::tokens(theme);
                let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style {
                    background: (selected || hot).then_some(Background::Color(if selected { t.bg_300 } else { t.bg_400 })),
                    text_color: t.ink,
                    ..button::Style::default()
                }
            })
            .on_press(Message::WindLevel((!selected).then_some(i)));
        let mut without = levels.clone();
        without.remove(i);
        let remove: Element<'a, Message> = icon_button(Mark::Close, "Remove this level").on_press(Message::Edit(Edit::WindLevels(without))).width(22).into();
        out.push(row![line, remove].spacing(SPACE_1).align_y(iced::Center).boxed());
        if selected {
            let cell = |label: &'a str, value: f64, quantity: Quantity, set: fn(&mut bowshock_model::WindLevel, f64)| -> Element<'a, Message> {
                let base = levels.clone();
                unit_input(label, value, quantity, system)
                    .on_commit(move |v| {
                        let mut next = base.clone();
                        set(&mut next[i], v);
                        Message::Edit(Edit::WindLevels(next))
                    })
                    .into()
            };
            out.push(
                container(
                    column![
                        cell("Altitude", l.altitude, Quantity::Altitude, |l, v| l.altitude = v),
                        cell("Speed", l.speed, Quantity::Velocity, |l, v| l.speed = v),
                        cell("From", l.from, Quantity::Angle, |l, v| l.from = v),
                    ]
                    .spacing(SPACE_1),
                )
                .padding(iced::Padding { top: 0.0, right: 0.0, bottom: SPACE_1, left: SPACE_2 })
                .boxed(),
            );
        }
    }
    let (top_altitude, top_speed, top_from) = levels.last().map_or((0.0, spec.wind_speed, spec.wind_from), |l| (l.altitude, l.speed, l.from));
    let mut added = levels.clone();
    added.push(bowshock_model::WindLevel { altitude: top_altitude + 500.0, speed: top_speed, from: top_from });
    let law = surface_layer_levels(SurfaceLayer::PowerLaw { exponent: POWER_LAW_EXPONENT }, spec.wind_speed, spec.wind_from, &SURFACE_LAYER_HEIGHTS);
    let add: Element<'a, Message> = push("Add level", Weight::Ghost).on_press(Message::Edit(Edit::WindLevels(added))).into();
    let power: Element<'a, Message> = push("Power law", Weight::Ghost)
        .tooltip("Levels from 50 m to 5 km by the 1/7 power law of the ground wind")
        .on_press(Message::Edit(Edit::WindLevels(law)))
        .into();
    let mut clear = push("Clear", Weight::Ghost);
    if !levels.is_empty() {
        clear = clear.on_press(Message::Edit(Edit::WindLevels(Vec::new())));
    }
    let clear: Element<'a, Message> = clear.into();
    out.push(row![add, power, clear].spacing(SPACE_1).boxed());
    out.extend(forecast_rows(state));
    // A plain way out at the foot of the card: edits apply as they are made, so Done only closes it.
    let done: Element<'a, Message> =
        push("Done", Weight::Primary).tooltip("Close the wind profile; changes are already applied").on_press(Message::WindTable(false)).into();
    out.push(rule());
    out.push(row![Space::new().width(Fill), done].boxed());
    let body = column(out).spacing(SPACE_2).padding(iced::Padding { right: SPACE_2, ..iced::Padding::ZERO });
    container(scrollable(body).direction(theme::thin_scrollbar()).style(theme::scroll)).width(WIND_CARD_W).padding(SPACE_3).style(theme::overlay).boxed()
}

/// `Fetch forecast…`, or while it is open the forecast row: the launch hour (site local time), whether the forecast also sets the
/// temperature, Fetch (a spinner while it runs) and why the last fetch failed.
fn forecast_rows<'a>(state: &'a State) -> Vec<Element<'a, Message>> {
    let Some(row) = &state.forecast else {
        let open: Element<'a, Message> = push("Fetch forecast…", Weight::Ghost)
            .tooltip("Ground and upper winds forecast at the launch location. Weather data by Open-Meteo.com")
            .on_press(Message::ForecastOpen(true))
            .into();
        return vec![open];
    };
    let mut fetch = push("Fetch", Weight::Secondary).tooltip("Weather data by Open-Meteo.com");
    let pending = row.pending.as_ref();
    if pending.is_none() {
        fetch = fetch.on_press(Message::ForecastFetch);
    }
    let fetch: Element<'a, Message> = fetch.into();
    // Words, not a second ×: the card's own × closes the card, this only drops the forecast.
    let cancel: Element<'a, Message> =
        push("Cancel", Weight::Ghost).tooltip("Close the forecast, keep the profile").on_press(Message::ForecastOpen(false)).into();
    let busy: Element<'a, Message> = if pending.is_some() { spinner(14.0) } else { Space::new().width(14).boxed() };
    let mut out = if let Some(request) = pending {
        let scope = if request.original_count == 1 { "the original flight".into() } else { format!("the {} original flights", request.original_count) };
        vec![text(format!("Fetching for {scope} at the original site")).size(TEXT_LABEL).style(theme::muted).boxed()]
    } else {
        let (date, hour) = picker_parts(&row.time);
        let count = state.edit_ids().len();
        let scope = if count == 1 { format!("For {}", state.selected_flight().name) } else { format!("For {count} flights at one launch site") };
        vec![
            text(scope).size(TEXT_LABEL).style(theme::muted).boxed(),
            labeled("Launch date", date),
            labeled("Launch hour", hour),
            checkbox("Use forecast temperature", row.temperature, Message::ForecastTemperature),
        ]
    };
    out.push(row![fetch, busy, Space::new().width(Fill), cancel].spacing(SPACE_2).align_y(iced::Center).boxed());
    if let Some(e) = &row.error {
        out.push(text(e.as_str()).size(TEXT_LABEL).style(theme::colored(|t| t.warn)).boxed());
    }
    out
}

/// An hour of the day in the launch-hour select (`14:00`).
#[derive(Debug, Clone, Copy, PartialEq)]
struct HourChoice(u32);

impl fmt::Display for HourChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:00", self.0)
    }
}

/// Days ahead of today the forecast covers (Open-Meteo's forecast reaches 16 days).
const FORECAST_DAYS: i64 = 15;

/// The date stepper (`‹  Mon 16 Nov 2026  ›`, within today and the forecast's last day) and the hour select of the forecast
/// launch time `time` (`YYYY-MM-DDTHH:00`, site local); each sends the whole new time as [`Message::ForecastTime`].
fn picker_parts<'a>(time: &str) -> (Element<'a, Message>, Element<'a, Message>) {
    use chrono::{Duration, NaiveDateTime, Timelike};
    let at = NaiveDateTime::parse_from_str(time, "%Y-%m-%dT%H:%M")
        .unwrap_or_else(|_| NaiveDateTime::parse_from_str(&crate::simulate::forecast::next_local_hour(), "%Y-%m-%dT%H:%M").unwrap_or_default());
    let format = |t: NaiveDateTime| t.format("%Y-%m-%dT%H:00").to_string();
    let today = chrono::Local::now().date_naive();
    let step = |days: i64, label: &'static str, tip: &'static str| -> Element<'a, Message> {
        let target = at + Duration::days(days);
        let within = (0..=FORECAST_DAYS).contains(&(target.date() - today).num_days());
        let mut b = push(label, Weight::Ghost).tooltip(tip);
        if within {
            b = b.on_press(Message::ForecastTime(format(target)));
        }
        b.into()
    };
    let date = row![
        step(-1, "‹", "The day before"),
        text(at.format("%a %-d %b").to_string()).size(TEXT_BODY).width(Fill).align_x(iced::alignment::Horizontal::Center),
        step(1, "›", "The day after"),
    ]
    .align_y(iced::Center)
    .boxed();
    let hours: Vec<HourChoice> = (0..24).map(HourChoice).collect();
    let day = at.date();
    let hour = select(hours, Some(HourChoice(at.hour())), move |h: HourChoice| Message::ForecastTime(format(day.and_hms_opt(h.0, 0, 0).unwrap_or_default())));
    (date, hour)
}
