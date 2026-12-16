//! The heads and rows every section of the results panel is made of.

use iced::widget::{container, mouse_area, row, text, Space};
use iced::{font, mouse, Element, Fill, Length, Widget};

use crate::simulate::Message;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{text as scale, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::button::icon_button;
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::glyph::Mark;

/// Height of a result row.
pub(super) const ROW_H: f32 = 22.0;

/// Width of the value column and of the unit column.
const VALUE_W: f32 = 52.0;
const UNIT_W: f32 = 30.0;

/// A plain non-clickable status badge.
pub(super) fn badge<'a>(severity: Severity, label: impl Into<String>) -> Element<'a, Message> {
    chip(severity, label).into()
}

/// A clickable threshold badge: opens Preferences > Checks to edit thresholds.
pub(super) fn check_badge<'a>(severity: Severity, label: impl Into<String>) -> Element<'a, Message> {
    bowshock_ui::widgets::tip::hover(chip(severity, label).on_press(Message::OpenChecks), "Edit thresholds in Preferences > Checks")
}

/// A clickable badge that jumps to a specific part in Build (e.g. an ejection charge for "pins do not hold").
pub(super) fn part_badge<'a>(severity: Severity, label: impl Into<String>, part: bowshock_model::PartId, tip: &'static str) -> Element<'a, Message> {
    bowshock_ui::widgets::tip::hover(chip(severity, label).on_press(Message::OpenPart(part)), tip)
}

/// A panel head: the title, a note at the right and the button that collapses the panel.
pub(super) fn header<'a>(title: Element<'a, Message>, aside: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let hide: Element<'a, Message> = icon_button(Mark::ChevronRight, "Hide summary").on_press(Message::SummaryOpen(false)).width(22).into();
    let mut cells: Vec<Element<'a, Message>> = vec![title, Space::new().width(Fill).boxed()];
    cells.extend(aside);
    cells.push(hide);
    container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([SPACE_3, SPACE_3]).boxed()
}

pub(super) fn title<'a>(name: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(name).font(SANS_SEMIBOLD).size(scale::UI_TITLE.size).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed()
}

/// A result row: `label … [chip] value unit`. With `seek` the whole row moves the plots' crosshair to that time.
pub(super) fn line<'a>(
    label: impl text::IntoFragment<'a>,
    chip: Option<Element<'a, Message>>,
    value: String,
    unit: &'a str,
    stale: bool,
    seek: Option<f64>,
) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> =
        vec![text(label).size(TEXT_BODY).style(theme::muted).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed()];
    if let Some(chip) = chip {
        cells.push(chip);
    }
    // A value that is a phrase (`104 m · 068°`) takes the room it needs on one line instead of the number column; the label
    // gives way (ellipsis) rather than the phrase wrapping at its dot.
    let phrase = unit.is_empty() && value.chars().count() > 6;
    let value = text(value).font(MONO).size(scale::NUM_BODY.size).style(if stale { theme::faint } else { theme::ink }).wrapping(text::Wrapping::None);
    if phrase {
        cells.push(value.boxed());
    } else {
        cells.push(container(value).width(VALUE_W).align_right(VALUE_W).boxed());
        cells.push(container(text(unit).font(MONO).size(TEXT_LABEL).style(theme::faint)).width(UNIT_W).boxed());
    }
    pointer(row(cells).spacing(SPACE_2).align_y(iced::Center).height(ROW_H).boxed(), seek)
}

pub(super) fn pointer<'a>(element: Element<'a, Message>, seek: Option<f64>) -> Element<'a, Message> {
    match seek {
        Some(t) => mouse_area(element).on_press(Message::Seek(t)).interaction(mouse::Interaction::Pointer).boxed(),
        None => element,
    }
}

/// The apogee as the headline: the big readout.
pub(super) fn headline<'a>(value: String, unit: &'a str, stale: bool, seek: f64) -> Element<'a, Message> {
    let big = text(value)
        .font(MONO.weight(font::Weight::Semibold))
        .size(scale::NUM_READOUT.size)
        .style(if stale { theme::faint } else { theme::ink })
        .wrapping(text::Wrapping::None);
    let cells = row![
        text("Apogee").size(TEXT_BODY).style(theme::muted).width(Fill),
        container(big).width(Length::Shrink),
        container(text(unit).font(MONO).size(TEXT_LABEL).style(theme::faint)).width(UNIT_W),
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center)
    .height(28);
    pointer(cells.boxed(), Some(seek))
}
