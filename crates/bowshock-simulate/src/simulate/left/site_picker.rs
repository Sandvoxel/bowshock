//! The Site picker: the field that shows where the flights are, the actions under it and the searchable list it opens.

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, container, popover, row, scrollable, text, text_input, Space};
use iced::{Border, Element, Fill, Theme, Widget};

use crate::simulate::{sites, Message, SitePick, State};
use bowshock_app_core::user_sites::UserSite;
use bowshock_app_core::Ctx;
use bowshock_model::{SiteCopy, SiteOrigin};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::glyph::Mark;

/// The widget id of the Site picker's search field.
pub(in crate::simulate) const SITE_SEARCH_ID: &str = "site-search";

/// The widget id of the name field of a user site being renamed in the picker.
pub(in crate::simulate) const SITE_RENAME_ID: &str = "site-rename";

/// The widget id of the name prompt of `Save as site…`.
pub(in crate::simulate) const SITE_SAVE_ID: &str = "site-save";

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
/// searchable list: `Custom`, the user's sites, the rocket's own, then built-in sites by region. Picking one applies [`crate::simulate::Edit::Site`].
pub(super) fn site_row<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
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
pub(super) fn site_actions<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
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
