//! The left column: the parts the design needs by group, with requirement, cost or fit count, and status square; a bay opens
//! to its components.

use std::collections::BTreeSet;
use std::iter;

use iced::advanced::widget::operate;
use iced::advanced::widget::operation::{Animation, Operation, Outcome};
use iced::widget::operation::scrollable::{scroll_to, AbsoluteOffset};
use iced::widget::{button, column, container, mouse_area, row, scrollable, text, Id, Space};
use iced::{Background, Border, Color, Element, Fill, Length, Rectangle, Task, Theme, Widget};

use bowshock_model::{PartId, System};
use bowshock_parts::require::Group;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, PART_ROW_H, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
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
const SCROLL_ID: &str = "parts-tree-scroll";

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

enum Entry<'a> {
    Bay(&'a BayRow),
    Part(&'a TreeRow, Option<&'a BayRow>),
}

fn entries(d: &Derived) -> impl Iterator<Item = (Group, Entry<'_>)> {
    GROUPS.into_iter().flat_map(move |group| {
        let bays = d.bays.iter().filter(move |_| group == Group::Avionics).flat_map(move |bay| {
            let parts = bay.parts.iter().filter_map(move |part| d.rows.iter().find(|r| r.part == *part).map(|r| Entry::Part(r, Some(bay))));
            iter::once(Entry::Bay(bay)).chain(parts)
        });
        let parts = d.rows.iter().filter(move |r| r.group == group && group != Group::Avionics).map(|r| Entry::Part(r, None));
        bays.chain(parts).map(move |entry| (group, entry))
    })
}

/// What the column lists, top to bottom, skipping collapsed bay components.
pub fn visible(d: &Derived, open: &BTreeSet<PartId>) -> Vec<PartId> {
    entries(d)
        .filter_map(|(_, entry)| match entry {
            Entry::Bay(bay) => Some(bay.id),
            Entry::Part(r, bay) => bay.is_none_or(|bay| is_open(d, open, bay)).then_some(r.part),
        })
        .collect()
}

/// The next missing need, regardless of whether its bay is open; selecting it makes its row visible.
pub fn next_unsourced(d: &Derived) -> Option<PartId> {
    let mut past_selection = d.selected.is_none();
    let mut first = None;
    for (_, entry) in entries(d) {
        let (part, is_need) = match entry {
            Entry::Bay(bay) => (bay.id, false),
            Entry::Part(r, _) => (r.part, true),
        };
        if Some(part) == d.selected {
            past_selection = true;
        } else if is_need && d.order.missing.binary_search(&part).is_ok() {
            if past_selection {
                return Some(part);
            }
            first.get_or_insert(part);
        }
    }
    first
}

fn row_id(part: PartId) -> Id {
    Id::from(format!("parts-tree:{part}"))
}

/// Keep a programmatically selected row on screen without moving the tree if it's already visible.
pub fn reveal<T: Send + 'static>(part: PartId) -> Task<T> {
    struct Locate {
        row: Id,
        top: f32,
        offset: Option<f32>,
    }
    impl Operation<f32> for Locate {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<f32>)) {
            operate(self);
        }

        fn container(&mut self, id: Option<&Id>, bounds: Rectangle, viewport: &Rectangle) {
            if id.is_some_and(|id| *id == Id::new(SCROLL_ID)) {
                self.top = bounds.y;
            } else if id == Some(&self.row) {
                let bottom = bounds.y + bounds.height;
                self.offset = if bounds.y < viewport.y {
                    Some((bounds.y - self.top - SPACE_2).max(0.0))
                } else if bottom > viewport.y + viewport.height {
                    Some(bottom - self.top - viewport.height + SPACE_2)
                } else {
                    None
                };
            }
        }

        fn finish(&self) -> Outcome<f32> {
            self.offset.map_or(Outcome::None, Outcome::Some)
        }
    }

    operate(Locate { row: row_id(part), top: 0.0, offset: None }).then(|y| scroll_to(SCROLL_ID, AbsoluteOffset { x: None, y: Some(y) }, Animation::Instant))
}

/// The whole column.
pub fn view<'a>(d: &Derived, hover: Option<PartId>, open: &BTreeSet<PartId>) -> Element<'a, Message> {
    let mut body: Vec<Element<'a, Message>> = Vec::new();
    let mut previous = None;
    for (group, entry) in entries(d) {
        if previous != Some(group) {
            previous = Some(group);
            let (done, total) =
                d.rows.iter().filter(|r| r.group == group).fold((0, 0), |(done, total), r| (done + usize::from(r.status.dot() == Dot::Chosen), total + 1));
            let head = row![ui::label(group_title(group)), Space::new().width(Fill).boxed(), ui::label(format!("{done}/{total}"))].align_y(iced::Center);
            body.push(container(head).padding([SPACE_2, SPACE_3]).boxed());
        }
        match entry {
            Entry::Bay(bay) => {
                let show = is_open(d, open, bay);
                body.push(bay_row(bay, show, d.selected == Some(bay.id), hover == Some(bay.id) || hover.is_some_and(|h| bay.parts.contains(&h) && !show)));
            }
            Entry::Part(r, bay) if bay.is_none_or(|bay| is_open(d, open, bay)) => {
                body.push(need_row(r, d.selected == Some(r.part), hover == Some(r.part), bay));
            }
            Entry::Part(..) => {}
        }
    }
    if body.is_empty() {
        body.push(container(text("The rocket has no parts to source.").size(TEXT_BODY).style(theme::muted)).padding(SPACE_3).boxed());
    }
    let head = container(text("Part tree").font(theme::SANS_SEMIBOLD).size(15)).padding(SPACE_3).width(Fill);
    let list = scrollable(column(body)).id(SCROLL_ID).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill);
    column![head, rule(), list].height(Fill).boxed()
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
    let line = line.id(row_id(id));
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
    let line = line.id(row_id(part));
    mouse_area(line).on_enter(Message::HoverPart(Some(part))).on_exit(Message::HoverPart(None)).boxed()
}
