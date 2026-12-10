//! The left column of the Simulate screen: the FLIGHTS list (with the compare checkboxes, a capped height of its own) and the
//! CONDITIONS of the flights selected for editing (one, or several at once). The top bar owns Run; the motor and its delay
//! belong to the configuration (the status strip's picker), so Conditions holds the launch only: the five fields that matter
//! first, the rest behind disclosure rows.

use std::fmt;

#[cfg(feature = "cfd")]
use bowshock_model::DragSource;
use bowshock_sim::Turbulence;
use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, container, mouse_area, popover, row, scrollable, text, text_input, tooltip, Space};
use iced::{Background, Border, Element, Fill, Length, Theme, Widget};

use super::flight::{Flight, Shared};
use super::provenance;
use super::sites;
use super::{keys, Edit, Message, SitePick, State, MAX_COMPARED};
use bowshock_app_core::flight::{self, Spec};
use bowshock_app_core::user_sites::UserSite;
use bowshock_app_core::Ctx;
use bowshock_model::{SiteCopy, SiteOrigin};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::disclosure::disclosure;
use bowshock_ui::widgets::field::{checkbox, labeled, rule, select};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::plot::SeriesColor;
use bowshock_ui::widgets::segmented::segmented_fill;
use bowshock_ui::widgets::spinner::spinner;
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::unit_input;

/// Height of a flight row (the kit's 44 px list rows).
const ROW_H: f32 = 44.0;
/// How many rows of the list show before it scrolls on its own: the half row at the end says there are more.
const LIST_ROWS: f32 = 4.5;
/// The widget id of the rename field.
pub(super) const RENAME_ID: &str = "flight-rename";
/// Width of the accent edge of the selected row.
const EDGE_W: f32 = 2.0;
/// Width of the wind profile popover.
const WIND_CARD_W: f32 = 272.0;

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

/// The CONDITIONS section of the flights selected for editing, with a remove button in the head.
/// With one flight the fields are its own. With several, a field they agree on shows the shared value and one they differ on the
/// mixed `—` until it is edited; an edit sets the field on all of them (the untouched fields stay per-flight).
fn conditions<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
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

    let remove: Element<'a, Message> =
        icon_button(Mark::Close, if count > 1 { "Remove the selected flights" } else { "Remove this flight" }).on_press(Message::RemoveFlight).width(22).into();
    let renaming = state.renaming.as_ref().filter(|(id, _)| *id == flight.id).map(|(_, b)| b.as_str());
    let title: Element<'a, Message> = match (count, renaming) {
        (1, Some(buffer)) => rename_field(buffer),
        (1, None) => mouse_area(ui::label(format!("CONDITIONS · {}", flight.name.to_uppercase()))).on_double_click(Message::StartRename(flight.id)).boxed(),
        _ => ui::label(format!("CONDITIONS · {count} FLIGHTS")),
    };
    // The chevron opens and closes the drawer; it is its own target so a double-click on the title still renames.
    let open = state.conditions_open;
    let toggle = mouse_area(container(bowshock_ui::widgets::field::chevron(open)).padding([2.0, 0.0]))
        .on_press(Message::ConditionsOpen(!open))
        .interaction(iced::mouse::Interaction::Pointer);
    let head = row![toggle, title, Space::new().width(Fill), remove].spacing(SPACE_2).align_y(iced::Center);
    let padding = iced::Padding { top: SPACE_2, right: SPACE_3, bottom: SPACE_3, left: SPACE_3 };
    if !open {
        return container(head).padding(padding).boxed();
    }

    let mut fields: Vec<Element<'a, Message>> = Vec::new();
    if count > 1 {
        let note = format!("— flights differ · an edit sets all {count}");
        fields.push(text(note).size(TEXT_BODY - 1.0).style(theme::muted).boxed());
    }
    // While comparing, the edited flight is not always one of the flights on show: say so instead of leaving the plots and the
    // fields to disagree.
    if state.shown.compare && count == 1 && !state.shown.ids.contains(&flight.id) {
        fields.push(text(format!("{} is not in the comparison", flight.name)).size(TEXT_BODY - 1.0).style(theme::muted).boxed());
    }

    // The five that matter first.
    fields.push(site_row(state, ctx));
    fields.extend(site_actions(state, ctx));
    if spec.wind_levels.is_empty() {
        fields.push(field("Wind", shared.wind_speed, spec.wind_speed, Quantity::Velocity, Edit::Wind));
        fields.push(field("Wind from", shared.wind_from, spec.wind_from, Quantity::Angle, Edit::WindFrom));
    } else {
        // A wind profile sets the wind: the constant one is shown, not offered.
        let value = |v: f64, q: Quantity| units::with_unit_scaled(v, q, *system, 1);
        fields.push(fixed("Wind", value(spec.wind_speed, Quantity::Velocity)));
        fields.push(fixed("Wind from", value(spec.wind_from, Quantity::Angle)));
    }
    fields.push(wind_profile(state, spec, &shared, count, system));
    fields.extend(source_lines(state));
    fields.push(field("Launch angle", shared.launch_angle, spec.launch_angle, Quantity::Angle, Edit::LaunchAngle));
    if spec.air_start.is_none() {
        fields.push(field("Rail length", shared.rail_length, spec.rail_length, Quantity::Length, Edit::RailLength));
    }

    // The rest, folded.
    let gusts = [Turbulence::Off, Turbulence::Low, Turbulence::Med, Turbulence::High].map(Some);
    let turbulence = labeled(
        "Turbulence",
        segmented_fill(&[(gusts[0], "Off"), (gusts[1], "Low"), (gusts[2], "Med"), (gusts[3], "High")], shared.turbulence, |t| {
            Message::Edit(Edit::Turbulence(t.unwrap_or_default()))
        }),
    );
    let mut launch: Vec<Element<'a, Message>> = start_rows(&shared, spec, system);
    launch.push(turbulence);
    // The CFD drag source is on offer only while CFD is on (otherwise every flight flies Extended).
    #[cfg(feature = "cfd")]
    if ctx.cfd_enabled() {
        launch.push(labeled(
            "Drag",
            segmented_fill(&[(DragSource::Extended, "Extended"), (DragSource::CfdTable, "CFD table")], spec.drag, |d| Message::Edit(Edit::Drag(d))),
        ));
    }
    #[cfg(feature = "cfd")]
    if let Some(note) = flight::drag_note(ctx, spec) {
        launch.push(text(note).size(TEXT_LABEL).boxed());
    }
    let start = if spec.air_start.is_some() { "Air start" } else { "Pad" };
    let gust = match spec.turbulence {
        Turbulence::Off => "no gusts",
        Turbulence::Low => "low gusts",
        Turbulence::Med => "medium gusts",
        Turbulence::High => "high gusts",
    };
    fields.push(disclosure("Launch", Some(format!("{start} · {gust}")), state.disclosed.is_open("launch"), Message::Disclose("launch"), launch));

    let mut site: Vec<Element<'a, Message>> = vec![field("Site altitude", shared.site_altitude, spec.site_altitude, Quantity::Altitude, Edit::SiteAltitude)];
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
    site.push(field("Temperature", shared.temperature, spec.temperature, Quantity::Temperature, Edit::Temperature));
    site.push(field("Field radius", shared.field_radius, spec.field_radius, Quantity::Altitude, Edit::FieldRadius));
    let hint = format!(
        "{} · {}",
        units::with_unit_scaled(spec.site_altitude, Quantity::Altitude, *system, 0),
        units::with_unit_scaled(spec.temperature, Quantity::Temperature, *system, 0)
    );
    fields.push(disclosure("Site and atmosphere", Some(hint), state.disclosed.is_open("site"), Message::Disclose("site"), site));

    container(column![head, column(fields).spacing(SPACE_2)].spacing(SPACE_2)).padding(padding).boxed()
}

/// Where the site and weather values of the flights being edited came from: one muted line a source (`Open-Meteo forecast for
/// 14:00, fetched 09:12`, `Wind: Typed`), the grid point and stored times in its tip. Flights that disagree say so; nothing recorded
/// shows nothing.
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
    let toggle = segmented_fill(&[(Some(false), "Pad"), (Some(true), "Air start")], current, |on| {
        Message::Edit(Edit::AirStart((on == Some(true)).then_some(AIR_START)))
    });
    let mut rows = vec![labeled("Start", toggle)];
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

/// The widget id of the Site picker's search field.
pub(super) const SITE_SEARCH_ID: &str = "site-search";
/// The widget id of the name field of a user site being renamed in the picker.
pub(super) const SITE_RENAME_ID: &str = "site-rename";
/// The widget id of the name prompt of `Save as site…`.
pub(super) const SITE_SAVE_ID: &str = "site-save";
/// Width of the Site picker's card.
const SITE_MENU_W: f32 = 300.0;
/// Height of a site row: the name and the organiser under it.
const SITE_ROW_H: f32 = 40.0;
/// The most the site list grows to before it scrolls.
const SITE_LIST_MAX: f32 = 280.0;
/// Height of a group heading in the site list.
const SITE_HEAD_H: f32 = 24.0;

/// What the Site picker shows for the flights being edited, with the copy of the site the rocket carries when it is a site only
/// the rocket has; `None` when the flights are at different sites.
fn site_shown<'a>(state: &'a State, ctx: &Ctx) -> Option<(sites::Resolved, Option<&'a SiteCopy>)> {
    let shown: Vec<_> = state
        .edit_flights()
        .into_iter()
        .map(|f| {
            let spec = &f.spec;
            let resolved = sites::resolve(sites::sites(), ctx.user_sites.sites(), spec.location, spec.site_altitude, spec.site.as_ref());
            (resolved, spec.site.as_ref().filter(|_| resolved.chosen == sites::Chosen::InRocket))
        })
        .collect();
    let first = *shown.first()?;
    shown.iter().all(|s| *s == first).then_some(first)
}

/// The sites the flights of the rocket carry that neither list has (see [`sites::resolve`]), one per place.
fn rocket_sites<'a>(state: &'a State, ctx: &Ctx) -> Vec<&'a SiteCopy> {
    let mut out: Vec<&SiteCopy> = Vec::new();
    for f in &state.flights {
        let spec = &f.spec;
        let Some(copy) = spec.site.as_ref() else { continue };
        let resolved = sites::resolve(sites::sites(), ctx.user_sites.sites(), spec.location, spec.site_altitude, Some(copy));
        if resolved.chosen == sites::Chosen::InRocket && !out.contains(&copy) {
            out.push(copy);
        }
    }
    out
}

/// The Site picker: a field showing the site the flights are at (`Custom` for any other place, `—` when they differ) that opens a
/// searchable list hanging under it. The search reads the name, organiser and region (`alabama`, `AL`); the list is `Custom`, then
/// the user's sites, the sites only this rocket carries and the built-in sites grouped by region. Picking a site sets the site
/// altitude and location and keeps a copy of the site with the flight (see [`Edit::Site`]).
fn site_row<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let shown = site_shown(state, ctx);
    let label = match shown {
        Some((r, copy)) => match r.chosen {
            sites::Chosen::Custom => "Custom",
            sites::Chosen::BuiltIn(i) => sites::sites().get(i).map_or("Custom", |s| s.name.as_str()),
            sites::Chosen::User(i) => ctx.user_sites.sites().get(i).map_or("Custom", |s| s.name.as_str()),
            sites::Chosen::InRocket => copy.map_or("Custom", |c| c.name.as_str()),
        },
        None => "\u{2014}",
    };
    let open = state.site_menu.is_some();
    let caret = text("\u{25BE}").size(TEXT_BODY).style(theme::muted);
    let face = row![text(label).size(TEXT_BODY).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill), caret].align_y(iced::Center);
    let trigger = button(face).width(Fill).padding([4.0, SPACE_2]).style(move |theme: &Theme, status| {
        let t = theme::tokens(theme);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let line = if open {
            t.accent
        } else if hot {
            t.ink_muted
        } else {
            t.line_200
        };
        button::Style {
            background: Some(t.bg_300.into()),
            text_color: t.ink,
            border: Border { color: line, width: 1.0, radius: 0.0.into() },
            ..button::Style::default()
        }
    });
    let trigger = trigger.on_press(Message::SiteMenu(!open));
    let shown: Element<'a, Message> = match &state.site_menu {
        Some(query) => popover(trigger, Some(site_menu(state, ctx, query, shown)))
            .position(popover::Position::Bottom)
            .gap(SPACE_1)
            .on_close(Message::SiteMenu(false))
            .boxed(),
        None => trigger.boxed(),
    };
    labeled("Site", shown)
}

/// The controls under the Site field: the name prompt of a place being saved, else `Save as site…` for a custom place, or for a
/// site only the rocket carries `Save to my sites` and, when a built-in site of that name has moved, the offer of its new place.
fn site_actions<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let note = |s: String| text(s).size(TEXT_BODY - 1.0).style(theme::muted).boxed();
    if let Some(save) = &state.site_save {
        let name = text_input("Name of the site", &save.name)
            .id(SITE_SAVE_ID)
            .on_input(Message::SaveSiteName)
            .on_submit(Message::SaveSiteCommit)
            .size(TEXT_BODY)
            .padding([4.0, SPACE_2])
            .style(theme::input)
            .width(Fill);
        let replaces = ctx.user_sites.find(&save.name).and_then(|i| ctx.user_sites.sites().get(i));
        let ok = push(replaces.map_or_else(|| "Save".to_string(), |s| format!("Replace {}", s.name)), Weight::Ghost);
        let ok: Element<'a, Message> = if save.name.trim().is_empty() { ok.into() } else { ok.on_press(Message::SaveSiteCommit).into() };
        let cancel: Element<'a, Message> = push("Cancel", Weight::Ghost).on_press(Message::SaveSiteCancel).into();
        let mut out: Vec<Element<'a, Message>> = vec![row![name, ok, cancel].spacing(SPACE_1).align_y(iced::Center).boxed()];
        if let Some(e) = &save.error {
            out.push(note(e.clone()));
        }
        return out;
    }
    let Some((resolved, copy)) = site_shown(state, ctx) else { return Vec::new() };
    let Some(flight) = state.edit_flights().first().copied() else { return Vec::new() };
    let spec = &flight.spec;
    match (resolved.chosen, copy) {
        (sites::Chosen::Custom, _) => {
            let Some(location) = spec.location else { return Vec::new() };
            let place = SiteCopy {
                name: String::new(),
                latitude: location.latitude,
                longitude: location.longitude,
                altitude: spec.site_altitude,
                organiser: None,
                waiver_ft: None,
                note: None,
                origin: SiteOrigin::User,
            };
            let tip = "Keep this location and altitude in My sites, to pick again in any rocket";
            let mut out: Vec<Element<'a, Message>> = Vec::new();
            // The user's site the flight was at before it was edited: one click puts the new values into it.
            let left = state.site_left.as_deref().and_then(|n| ctx.user_sites.find(n)).and_then(|i| ctx.user_sites.sites().get(i));
            if let Some(site) = left {
                let tip = "Replace this site's location and altitude with the flight's";
                let update: Element<'a, Message> = push(format!("Update {}", site.name), Weight::Ghost)
                    .tooltip(tip)
                    .on_press(Message::SiteUpdate(SiteCopy { name: site.name.clone(), ..place.clone() }))
                    .into();
                out.push(row![Space::new().width(Fill), update].boxed());
            }
            let save: Element<'a, Message> = push("Save as site…", Weight::Ghost).tooltip(tip).on_press(Message::SaveSiteOpen(place)).into();
            out.push(row![Space::new().width(Fill), save].boxed());
            out
        }
        (sites::Chosen::InRocket, Some(copy)) => {
            let tip = "Add this site to My sites, to pick again in any rocket";
            let save: Element<'a, Message> = push("Save to my sites", Weight::Ghost).tooltip(tip).on_press(Message::SaveSiteOpen(copy.clone())).into();
            let mut out: Vec<Element<'a, Message>> = vec![row![Space::new().width(Fill), save].boxed()];
            if let Some(i) = resolved.updated {
                let new: Element<'a, Message> = push("Use new location", Weight::Ghost).on_press(Message::PickSite(SitePick::BuiltIn(i))).into();
                out.push(
                    row![text("Site updated: use new location?").size(TEXT_BODY - 1.0).style(theme::muted).width(Fill), new]
                        .spacing(SPACE_1)
                        .align_y(iced::Center)
                        .boxed(),
                );
            }
            out
        }
        _ => Vec::new(),
    }
}

/// The card of the Site picker: the search field, then `Custom` and the sites that match `query`: the user's, the rocket's, the
/// built-in ones with a heading over each region's. `shown` is what the flights are at (see [`site_shown`]).
fn site_menu<'a>(state: &'a State, ctx: &'a Ctx, query: &'a str, shown: Option<(sites::Resolved, Option<&SiteCopy>)>) -> Element<'a, Message> {
    let search = text_input("Search sites", query).id(SITE_SEARCH_ID).on_input(Message::SiteQuery).size(TEXT_BODY).padding([4.0, SPACE_2]).style(theme::input);
    let chosen = shown.map(|(r, _)| r.chosen);
    let here = shown.and_then(|(_, copy)| copy);
    let heading = |label: String| -> Element<'a, Message> {
        let heading = text(label.to_uppercase()).font(MONO).size(TEXT_LABEL).style(theme::faint);
        container(heading).padding(iced::Padding { top: 8.0, left: 12.0, right: 12.0, bottom: 2.0 }).height(SITE_HEAD_H).boxed()
    };
    let mut list: Vec<Element<'a, Message>> =
        vec![site_option("Custom", "Any other place: type its altitude and coordinates", chosen == Some(sites::Chosen::Custom), Message::SiteMenu(false))];
    let mut height = SITE_ROW_H;

    // The user's own sites, each with a rename and a delete control.
    let mine: Vec<(usize, &UserSite)> = ctx.user_sites.sites().iter().enumerate().filter(|(_, s)| sites::user_matches(s, query)).collect();
    if !mine.is_empty() {
        list.push(heading("My sites".to_string()));
        height += SITE_HEAD_H;
    }
    for (i, site) in mine {
        height += SITE_ROW_H;
        let current = chosen == Some(sites::Chosen::User(i));
        match &state.site_rename {
            Some((at, buffer)) if *at == i => {
                let field = text_input("Name of the site", buffer)
                    .id(SITE_RENAME_ID)
                    .on_input(Message::SiteRenameInput)
                    .on_submit(Message::SiteRenameCommit)
                    .size(TEXT_BODY)
                    .padding([4.0, SPACE_2])
                    .style(theme::input)
                    .width(Fill);
                let cancel: Element<'a, Message> = icon_button(Mark::Close, "Cancel the rename").on_press(Message::SiteRenameCancel).width(22).into();
                list.push(
                    container(row![field, cancel].spacing(SPACE_1).align_y(iced::Center)).padding([0.0, 10.0]).height(SITE_ROW_H).center_y(SITE_ROW_H).boxed(),
                );
            }
            _ => {
                let detail = site.organiser.clone().unwrap_or_else(|| place_text(site.latitude, site.longitude));
                let rename = icon_button(Mark::Pencil, "Rename this site").on_press(Message::SiteRename(i)).width(22);
                let delete = icon_button(Mark::Close, "Delete this site").on_press(Message::SiteDelete(i)).width(22);
                list.push(site_row_with(&site.name, detail, current, Message::PickSite(SitePick::User(i)), vec![rename.into(), delete.into()]));
            }
        }
    }

    // The sites only this rocket carries.
    let rocket: Vec<&SiteCopy> = rocket_sites(state, ctx).into_iter().filter(|c| sites::copy_matches(c, query)).collect();
    if !rocket.is_empty() {
        list.push(heading("In this rocket".to_string()));
        height += SITE_HEAD_H;
    }
    for copy in rocket {
        height += SITE_ROW_H;
        let detail = copy.organiser.clone().unwrap_or_else(|| place_text(copy.latitude, copy.longitude));
        list.push(site_option(&copy.name, &detail, here == Some(copy), Message::PickSite(SitePick::Rocket(copy.clone()))));
    }

    // The built-in sites by region.
    let mut region: Option<&sites::Region> = None;
    for (i, site) in sites::sites().iter().enumerate().filter(|(_, s)| s.matches(query)) {
        if region != Some(&site.region) {
            region = Some(&site.region);
            list.push(heading(site.region.label()));
            height += SITE_HEAD_H;
        }
        height += SITE_ROW_H;
        list.push(site_option(&site.name, &site.organiser, chosen == Some(sites::Chosen::BuiltIn(i)), Message::PickSite(SitePick::BuiltIn(i))));
    }
    if list.len() == 1 {
        height += 2.0 * SPACE_2 + TEXT_LABEL;
        list.push(container(text("No site matches").size(TEXT_LABEL).style(theme::faint)).padding([SPACE_2, 12.0]).boxed());
    }
    let list = scrollable(column(list).width(Fill)).height(height.min(SITE_LIST_MAX)).direction(theme::thin_scrollbar()).style(theme::scroll);
    let rule = container(Space::new()).width(Fill).height(1).style(theme::hairline);
    let mut body: Vec<Element<'a, Message>> = vec![container(search).padding(8.0).boxed(), rule.boxed()];
    let problem = ctx.user_sites.problem().map(|_| "Your sites file could not be read; fix it or remove it (see the log). It is left as it is.".to_string());
    for line in problem.into_iter().chain(state.site_notice.clone()) {
        body.push(container(text(line).size(TEXT_LABEL).style(theme::muted)).padding([SPACE_1, 12.0]).boxed());
    }
    body.push(list.boxed());
    container(column(body)).width(SITE_MENU_W).style(theme::overlay).boxed()
}

/// `34.512° N, 86.250° W`-style text of a place, for a site with no organiser to name.
fn place_text(latitude: f64, longitude: f64) -> String {
    format!("{:.3}° {}, {:.3}° {}", latitude.abs(), if latitude < 0.0 { "S" } else { "N" }, longitude.abs(), if longitude < 0.0 { "W" } else { "E" })
}

/// One row of the Site picker: the name over a muted second line, with the accent edge when it is the current choice. A name
/// or line wider than the row ends in an ellipsis.
fn site_option<'a>(name: &str, detail: &str, current: bool, message: Message) -> Element<'a, Message> {
    site_row_with(name, detail.to_string(), current, message, Vec::new())
}

/// [`site_option`] with `trailing` controls after the pick area.
fn site_row_with<'a>(name: &str, detail: String, current: bool, message: Message, trailing: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let edge = container(Space::new())
        .width(2)
        .height(SITE_ROW_H)
        .style(move |theme: &Theme| container::Style { background: current.then(|| theme::tokens(theme).accent.into()), ..container::Style::default() });
    let lines = column![
        text(name.to_string()).size(TEXT_BODY).style(theme::ink).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill),
        text(detail).size(TEXT_LABEL).style(theme::faint).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill)
    ]
    .width(Fill);
    let press = button(lines).width(Fill).height(SITE_ROW_H).padding([4.0, 10.0]).on_press(message).style(move |theme: &Theme, status| {
        let t = theme::tokens(theme);
        let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = if hot { Some(t.bg_400) } else { current.then_some(t.bg_300) };
        button::Style { background: background.map(Into::into), text_color: t.ink, border: Border::default(), ..button::Style::default() }
    });
    let mut row = row![edge, press].align_y(iced::Center);
    for control in trailing {
        row = row.push(control);
    }
    row.boxed()
}

/// The latitude (`lon` false) or longitude field, in degrees: blank is no location (a flat Earth); Enter applies what is typed.
fn coord_field<'a>(state: &'a State, lon: bool, shared: &Shared) -> Element<'a, Message> {
    let placeholder = if shared.location.is_none() { "—" } else { "Optional" };
    let input = text_input(placeholder, &state.coord_text[usize::from(lon)])
        .on_input(move |t| Message::CoordInput(lon, t))
        .on_submit(Message::CoordCommit)
        .size(TEXT_BODY)
        .padding([4.0, SPACE_2])
        .style(theme::input)
        .width(Fill);
    labeled(if lon { "Longitude °" } else { "Latitude °" }, input.boxed())
}

/// Heights of the 1/7 power-law profile (m).
const POWER_LAW_HEIGHTS: [f64; 7] = [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0];

/// The wind of the 1/7 power law (Hellman's exponent for open, neutral-stability terrain) at `h` metres, for `ground` m/s
/// measured at the 10 m reference height.
fn power_law(ground: f64, h: f64) -> f64 {
    ground * (h / 10.0).powf(1.0 / 7.0)
}

/// The Wind profile row: `Constant`, or how many levels and the speeds they span, with the button that opens the editor (a card
/// beside the column, [`wind_card`]). With several flights the table is the selected flight's, and an edit sets every one of them.
fn wind_profile<'a>(state: &'a State, spec: &'a Spec, shared: &Shared, count: usize, system: &'a UnitSystem) -> Element<'a, Message> {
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
    let law: Vec<bowshock_model::WindLevel> =
        POWER_LAW_HEIGHTS.iter().map(|&h| bowshock_model::WindLevel { altitude: h, speed: power_law(spec.wind_speed, h), from: spec.wind_from }).collect();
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
    let (date, hour) = picker_parts(&row.time);
    let mut fetch = push("Fetch", Weight::Secondary).tooltip("Weather data by Open-Meteo.com");
    if !row.busy {
        fetch = fetch.on_press(Message::ForecastFetch);
    }
    let fetch: Element<'a, Message> = fetch.into();
    let close: Element<'a, Message> = icon_button(Mark::Close, "Close the forecast").on_press(Message::ForecastOpen(false)).width(22).into();
    let busy: Element<'a, Message> = if row.busy { spinner(14.0) } else { Space::new().width(14).boxed() };
    let mut out = vec![
        labeled("Launch date", date),
        labeled("Launch hour", hour),
        checkbox("Use forecast temperature", row.temperature, Message::ForecastTemperature),
        row![fetch, busy, Space::new().width(Fill), close].spacing(SPACE_2).align_y(iced::Center).boxed(),
    ];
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
        .unwrap_or_else(|_| NaiveDateTime::parse_from_str(&super::forecast::next_local_hour(), "%Y-%m-%dT%H:%M").unwrap_or_default());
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
        None => {
            mouse_area(text(flight.name.as_str()).size(TEXT_BODY)).on_press(Message::Click(flight.id)).on_double_click(Message::StartRename(flight.id)).boxed()
        }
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
