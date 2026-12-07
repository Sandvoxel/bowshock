//! The left column: the parts the design needs, by group. Each row is the part's name and requirement, what it costs or how many
//! products fit, and its status square; the selected row has the accent edge. Hovering a row outlines the part on the profile.
//! An avionics bay is one row (how many of its components have a source) that opens to its components, indented under it: the bay
//! is one part of the design, but what you buy or make is its components.

use std::collections::BTreeSet;

use iced::widget::{button, column, container, mouse_area, row, scrollable, text, Space};
use iced::{Background, Border, Color, Element, Fill, Length, Theme, Widget};

use bowshock_model::{PartId, System};
use bowshock_parts::require::Group;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, PART_ROW_H, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::field::rule;

use super::derive::{BayRow, Derived, Tone, TreeRow};
use super::profile::Dot;
use super::Message;

/// Width of the selected row's accent edge.
const EDGE_W: f32 = 2.0;
/// How far a bay's components are indented under it.
const INDENT: f32 = 14.0;
/// Width of a bay's chevron.
const CHEVRON_W: f32 = 14.0;

/// The groups, in the order they are listed.
const GROUPS: [Group; 5] = [Group::Airframe, Group::Avionics, Group::MotorMount, Group::Recovery, Group::Fins];

fn group_title(group: Group) -> &'static str {
    match group {
        Group::Airframe => "AIRFRAME",
        Group::Avionics => "AVIONICS",
        Group::MotorMount => "MOTOR MOUNT",
        Group::Recovery => "RECOVERY",
        Group::Fins => "FINS",
    }
}

/// The edge colour of a lane: the row's swatch, as the profile draws the part.
pub fn system_color(t: &Tokens, system: System) -> Color {
    match system {
        System::Structure => t.part_body,
        System::Aero => t.sys_aero,
        System::Propulsion => t.sys_propulsion,
        System::Recovery => t.sys_recovery,
        System::Avionics => t.sys_avionics,
    }
}

/// A part's lane swatch: a 3 × 24 px bar.
pub fn swatch<'a, M: 'a>(system: System) -> Element<'a, M> {
    container(Space::new())
        .width(3)
        .height(24)
        .style(move |theme: &Theme| container::Style {
            background: Some(Background::Color(system_color(theme::tokens(theme), system))),
            ..container::Style::default()
        })
        .boxed()
}

/// The 6 px status square: filled `ok` when sourced, hollow when open, filled `warn` when nothing fits.
pub fn square<'a, M: 'a>(dot: Dot) -> Element<'a, M> {
    container(Space::new())
        .width(6)
        .height(6)
        .style(move |theme: &Theme| {
            let t = theme::tokens(theme);
            match dot {
                Dot::Chosen => container::Style { background: Some(Background::Color(t.ok)), ..container::Style::default() },
                Dot::Problem => container::Style { background: Some(Background::Color(t.warn)), ..container::Style::default() },
                Dot::Open => container::Style { border: Border { color: t.line_200, width: 1.0, radius: 0.0.into() }, ..container::Style::default() },
            }
        })
        .boxed()
}

/// Whether bay `bay` lists its components: the user opened it (`open`), or the bay or one of them is selected.
pub fn is_open(d: &Derived, open: &BTreeSet<PartId>, bay: &BayRow) -> bool {
    open.contains(&bay.id) || d.selected.is_some_and(|s| s == bay.id || bay.parts.contains(&s))
}

/// What the column lists, top to bottom: the parts of each group, and for a bay its row and (open) its components.
pub fn visible(d: &Derived, open: &BTreeSet<PartId>) -> Vec<PartId> {
    let mut out = Vec::new();
    for group in GROUPS {
        if group == Group::Avionics {
            for bay in &d.bays {
                out.push(bay.id);
                if is_open(d, open, bay) {
                    out.extend(bay.parts.iter().copied());
                }
            }
        } else {
            out.extend(d.rows.iter().filter(|r| r.group == group).map(|r| r.part));
        }
    }
    out
}

/// The whole column.
pub fn view<'a>(d: &Derived, hover: Option<PartId>, open: &BTreeSet<PartId>) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    for group in GROUPS {
        let rows: Vec<&TreeRow> = d.rows.iter().filter(|r| r.group == group).collect();
        if rows.is_empty() {
            continue;
        }
        let done = rows.iter().filter(|r| r.status.dot() == Dot::Chosen).count();
        let head = row![ui::label(group_title(group)), Space::new().width(Fill).boxed(), ui::label(format!("{done}/{}", rows.len()))].align_y(iced::Center);
        body.push(container(head).padding([SPACE_2, SPACE_3]).boxed());
        if group == Group::Avionics {
            for bay in &d.bays {
                let is_open = is_open(d, open, bay);
                body.push(bay_row(
                    bay,
                    is_open,
                    d.selected == Some(bay.id),
                    hover == Some(bay.id) || hover.is_some_and(|h| bay.parts.contains(&h) && !is_open),
                ));
                if is_open {
                    body.extend(
                        bay.parts
                            .iter()
                            .filter_map(|p| d.rows.iter().find(|r| r.part == *p))
                            .map(|r| need_row(r, d.selected == Some(r.part), hover == Some(r.part), Some(bay))),
                    );
                }
            }
            continue;
        }
        for r in rows {
            body.push(need_row(r, d.selected == Some(r.part), hover == Some(r.part), None));
        }
    }
    if d.rows.is_empty() {
        body.push(container(text("The rocket has no parts to source.").size(TEXT_BODY).style(theme::muted)).padding(SPACE_3).boxed());
    }
    let suggest: Element<'a, Message> =
        push("Suggest", Weight::Ghost).small().tooltip("Choose the cheapest products for every part without a choice").on_press(Message::Suggest).into();
    let head = container(
        row![ui::label(format!("PARTS \u{b7} {}/{} SOURCED", d.sourced(), d.rows.len())), Space::new().width(Fill).boxed(), suggest].align_y(iced::Center),
    )
    .padding([0.0, SPACE_3])
    .height(32)
    .center_y(32)
    .boxed();
    column![head, rule(), scrollable(column(body)).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill).boxed()].height(Fill).boxed()
}

/// A bay's row: its chevron, name, how many of its components have a source, and the status square of them all. Selecting it
/// selects the bay as a whole.
fn bay_row<'a>(bay: &BayRow, open: bool, selected: bool, linked: bool) -> Element<'a, Message> {
    let id = bay.id;
    let n = bay.parts.len();
    let left = column![
        text(bay.label.clone()).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
        text(format!("{n} component{}", if n == 1 { "" } else { "s" })).font(MONO).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None)
    ]
    .spacing(1)
    .width(Fill);
    let right = column![
        text(format!("{}/{n}", bay.sourced)).font(MONO).size(TEXT_LABEL).wrapping(text::Wrapping::None),
        text("sourced").size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None)
    ]
    .spacing(1)
    .align_x(iced::Right);
    let content = row![swatch(bay.system), left, right, square(bay.dot)].spacing(SPACE_2).align_y(iced::Center);
    let main = button(content)
        .width(Fill)
        .height(Fill)
        .padding(iced::Padding { top: 0.0, right: SPACE_3 - EDGE_W, bottom: 0.0, left: 0.0 })
        .style(move |theme: &Theme, status| {
            let t = theme::tokens(theme);
            let hot = (matches!(status, button::Status::Hovered | button::Status::Pressed) || linked) && !selected;
            button::Style { background: hot.then_some(Background::Color(t.bg_400)), text_color: t.ink, ..button::Style::default() }
        })
        .on_press(Message::Select(Some(id)));
    let chevron = button(container(text(if open { "\u{25be}" } else { "\u{25b8}" }).size(TEXT_LABEL)).center(Fill))
        .width(CHEVRON_W)
        .height(Fill)
        .padding(0)
        .style(|theme: &Theme, status| theme::ghost(theme, status))
        .on_press(Message::ToggleBay(id));
    let edge = container(Space::new()).width(EDGE_W).height(Fill).style(move |theme: &Theme| container::Style {
        background: selected.then(|| Background::Color(theme::tokens(theme).accent)),
        ..container::Style::default()
    });
    let line = container(row![edge, chevron, main].align_y(iced::Center)).width(Fill).height(Length::Fixed(PART_ROW_H)).style(move |theme: &Theme| {
        container::Style { background: selected.then(|| Background::Color(theme::tokens(theme).bg_300)), ..container::Style::default() }
    });
    mouse_area(line).on_enter(Message::HoverPart(Some(id))).on_exit(Message::HoverPart(None)).boxed()
}

/// A part's row; a bay's component (`in_bay`) is indented and named without the bay's name.
fn need_row<'a>(r: &TreeRow, selected: bool, linked: bool, in_bay: Option<&BayRow>) -> Element<'a, Message> {
    let part: PartId = r.part;
    let name = in_bay.map_or(r.label.as_str(), |bay| bay.short(&r.label)).to_string();
    let left = column![
        text(name).size(TEXT_BODY).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
        text(r.requirement.clone()).font(MONO).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End)
    ]
    .spacing(1)
    .width(Fill);
    let tone = r.tone;
    let right_text = text(r.right.clone()).font(MONO).size(TEXT_LABEL).wrapping(text::Wrapping::None).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        text::Style {
            color: Some(match tone {
                Tone::Ink => t.ink,
                Tone::Muted => t.ink_muted,
                Tone::Warn => t.warn,
            }),
            selection: None,
        }
    });
    let right =
        column![right_text, text(r.sub.clone()).size(TEXT_LABEL - 1.0).style(theme::faint).wrapping(text::Wrapping::None)].spacing(1).align_x(iced::Right);
    let mut cells: Vec<Element<'a, Message>> = Vec::new();
    if in_bay.is_some() {
        cells.push(Space::new().width(INDENT).boxed());
    }
    cells.extend([swatch(r.system), left.boxed(), right.boxed(), square(r.status.dot())]);
    let content = row(cells).spacing(SPACE_2).align_y(iced::Center);
    let main = button(content)
        .width(Fill)
        .height(Fill)
        .padding([0.0, SPACE_3 - EDGE_W])
        .style(move |theme: &Theme, status| {
            let t = theme::tokens(theme);
            let hot = (matches!(status, button::Status::Hovered | button::Status::Pressed) || linked) && !selected;
            button::Style { background: hot.then_some(Background::Color(t.bg_400)), text_color: t.ink, ..button::Style::default() }
        })
        .on_press(Message::Select(Some(part)));
    let edge = container(Space::new()).width(EDGE_W).height(Fill).style(move |theme: &Theme| container::Style {
        background: selected.then(|| Background::Color(theme::tokens(theme).accent)),
        ..container::Style::default()
    });
    let line = container(row![edge, main].align_y(iced::Center)).width(Fill).height(Length::Fixed(PART_ROW_H)).style(move |theme: &Theme| container::Style {
        background: selected.then(|| Background::Color(theme::tokens(theme).bg_300)),
        ..container::Style::default()
    });
    mouse_area(line).on_enter(Message::HoverPart(Some(part))).on_exit(Message::HoverPart(None)).boxed()
}
