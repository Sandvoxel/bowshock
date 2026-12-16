//! The heads and rows every section of the results panel is made of.

use iced::widget::{column, container, mouse_area, popover, row, text, Space};
use iced::{font, mouse, Element, Fill, Length, Padding, Widget};

use crate::simulate::{CheckTarget, Edit, Message, OpenCheck};
use bowshock_app_core::checks::{Checks, Id};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{text as scale, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::{checkbox, rule};
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::unit_input::unit_input;
/// Height of a result row.
pub(super) const ROW_H: f32 = 22.0;

/// Width of the value column and of the unit column.
const VALUE_W: f32 = 52.0;
const UNIT_W: f32 = 30.0;
/// Width of the inline check-threshold popover.
const CHECK_POPOVER_W: f32 = 230.0;

/// A plain non-clickable status badge.
pub(super) fn badge<'a>(severity: Severity, label: impl Into<String>) -> Element<'a, Message> {
    chip(severity, label).into()
}

/// Effective check state and display context for a threshold badge's inline popover.
#[derive(Clone, Copy)]
pub(super) struct BadgeCtx<'a> {
    pub(super) checks: &'a Checks,
    pub(super) units: UnitSystem,
    pub(super) open: Option<OpenCheck>,
    pub(super) field_radius: f64,
    pub(super) rocket: Option<&'a bowshock_model::Rocket>,
}

impl<'a> BadgeCtx<'a> {
    /// Builds context from effective checks and the app context.
    pub(super) fn of(checks: &'a Checks, ctx: &'a Ctx, open: Option<OpenCheck>, field_radius: f64) -> Self {
        Self { checks, units: ctx.units, open, field_radius, rocket: Some(ctx.doc.rocket()) }
    }

    /// Plain context without an open popover or rocket overrides (for unit tests).
    #[cfg(test)]
    pub(super) fn plain(checks: &'a Checks, units: UnitSystem) -> Self {
        Self { checks, units, open: None, field_radius: 0.0, rocket: None }
    }
}

/// A clickable threshold badge: opens an inline popover to toggle or edit the check's threshold.
pub(super) fn check_badge<'a>(severity: Severity, label: impl Into<String>, anchor: OpenCheck, badge: BadgeCtx<'_>) -> Element<'a, Message> {
    let is_open = badge.open == Some(anchor);
    let trigger = chip(severity, label).on_press(Message::ToggleCheckPopover(Some(anchor)));
    let trigger: Element<'a, Message> = if is_open {
        trigger.into()
    } else {
        let hint = match anchor.target {
            CheckTarget::Check(id) => format!("{} — click to edit", id.label()),
            CheckTarget::FieldRadius => "Field radius — click to edit".to_string(),
        };
        tip::hover(trigger, hint)
    };
    let popup = is_open.then(|| check_popover(anchor.target, badge));
    popover(trigger, popup).position(popover::Position::Bottom).gap(SPACE_1).on_close(Message::ToggleCheckPopover(None)).boxed()
}

/// The inline popover opened from a threshold badge.
fn check_popover<'a>(target: CheckTarget, badge: BadgeCtx<'_>) -> Element<'a, Message> {
    let checks = badge.checks;
    let units = badge.units;
    let overridden = badge.rocket.is_some_and(|r| match target {
        CheckTarget::Check(id) => id.overridden(r),
        CheckTarget::FieldRadius => Id::OutsideField.overridden(r),
    });
    let heading = match target {
        CheckTarget::Check(id) => id.label(),
        CheckTarget::FieldRadius => "Field radius",
    };
    let close: Element<'a, Message> = icon_button(Mark::Close, "Close").on_press(Message::ToggleCheckPopover(None)).width(22).into();
    let head = row![
        text(heading).font(SANS_SEMIBOLD).size(TEXT_BODY).style(theme::ink).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End),
        close,
    ]
    .spacing(SPACE_1)
    .align_y(iced::Center);

    let mut body: Vec<Element<'a, Message>> = vec![head.boxed()];
    if overridden {
        body.push(text("Overridden for this rocket").size(TEXT_LABEL).style(theme::colored(|t| t.accent)).boxed());
    }
    match target {
        CheckTarget::Check(id) => {
            if !id.locked() {
                body.push(checkbox("Enabled", checks.on(id), move |on| Message::SetCheckOn(id, on)));
            }
            if let Some(t) = id.threshold() {
                let field = unit_input(t.label, checks.value(id), t.quantity, &units)
                    .label_width(0.0)
                    .on_commit(move |v| Message::SetCheckValue(id, v))
                    .on_scrub(move |v| Message::SetCheckValue(id, v));
                let mut line = row![container(field).width(Fill)].spacing(SPACE_1).align_y(iced::Center);
                if !t.suffix.is_empty() {
                    line = line.push(text(t.suffix).size(TEXT_LABEL).style(theme::muted).boxed());
                }
                body.push(text(t.label).size(TEXT_LABEL).style(theme::muted).boxed());
                body.push(line.boxed());
            }
            body.push(rule());
            let mut foot: Vec<Element<'a, Message>> = Vec::new();
            if !id.locked() && (overridden || !checks.is_default(id)) {
                let tip = if overridden { "Follow your setting again" } else { "Back to the default" };
                foot.push(push("Reset", Weight::Ghost).small().tooltip(tip).on_press(Message::ResetCheck(id)).into());
            }
            foot.push(Space::new().width(Fill).boxed());
            foot.push(push("All checks…", Weight::Ghost).small().on_press(Message::OpenChecks).into());
            body.push(row(foot).spacing(SPACE_1).align_y(iced::Center).boxed());
        }
        CheckTarget::FieldRadius => {
            let field = unit_input("Field radius", badge.field_radius, Quantity::Altitude, &units)
                .label_width(0.0)
                .on_commit(|v| Message::Edit(Edit::FieldRadius(v)))
                .on_scrub(|v| Message::Edit(Edit::FieldRadius(v)));
            body.push(field.into());
            body.push(checkbox("Check landing in field", checks.on(Id::OutsideField), |on| Message::SetCheckOn(Id::OutsideField, on)));
            body.push(rule());
            let mut foot: Vec<Element<'a, Message>> = Vec::new();
            if overridden {
                foot.push(push("Reset", Weight::Ghost).small().tooltip("Follow your setting again").on_press(Message::ResetCheck(Id::OutsideField)).into());
            }
            foot.push(Space::new().width(Fill).boxed());
            foot.push(push("All checks…", Weight::Ghost).small().on_press(Message::OpenChecks).into());
            body.push(row(foot).spacing(SPACE_1).align_y(iced::Center).boxed());
        }
    }
    container(column(body).spacing(SPACE_2)).width(CHECK_POPOVER_W).padding(Padding::new(SPACE_2)).style(theme::overlay).boxed()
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
