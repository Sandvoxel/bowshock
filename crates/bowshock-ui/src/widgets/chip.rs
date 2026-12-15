//! WarningChip (design/components/WarningChip): a compact outlined status label, icon plus words, 22 px high, in the
//! state colour. Messages read "what · by how much (limit)".

use iced::widget::{container, mouse_area, row, text};
use iced::{mouse, Element, Widget};

use super::glyph::{self, Mark, Tone};
use crate::theme;
use crate::tokens::{SPACE_1, SPACE_2};

/// The state a [`Chip`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// A passing check (`ok`, check icon).
    Ok,
    /// A warning (`warn`, triangle icon).
    Warn,
    /// An error (`err`, cross icon).
    Err,
    /// Neutral context such as the flight condition (`ink-muted`, no icon).
    Info,
}

/// A `size` px square filled with a token colour.
pub fn swatch<'a, M: 'a>(size: f32, pick: impl Fn(&crate::tokens::Tokens) -> iced::Color + 'a) -> Element<'a, M> {
    container(iced::widget::Space::new())
        .width(size)
        .height(size)
        .style(move |theme: &iced::Theme| container::Style { background: Some(pick(theme::tokens(theme)).into()), ..container::Style::default() })
        .boxed()
}

/// Height of a chip.
pub const CHIP_H: f32 = 22.0;

/// An outlined status chip; convert it with `Element::from` / `.into()`.
pub struct Chip<'a, M> {
    severity: Severity,
    label: String,
    on_press: Option<M>,
    _marker: std::marker::PhantomData<&'a ()>,
}

/// A chip of `severity` reading `label`.
pub fn chip<'a, M>(severity: Severity, label: impl Into<String>) -> Chip<'a, M> {
    Chip { severity, label: label.into(), on_press: None, _marker: std::marker::PhantomData }
}

impl<'a, M> Chip<'a, M> {
    /// Makes the chip clickable (a warning selects the offending part and scrolls the inspector to the field).
    pub fn on_press(mut self, message: M) -> Self {
        self.on_press = Some(message);
        self
    }
}

impl<'a, M: Clone + 'a> From<Chip<'a, M>> for Element<'a, M> {
    fn from(c: Chip<'a, M>) -> Self {
        let (mark, tone, pick): (Option<Mark>, Tone, fn(&crate::tokens::Tokens) -> iced::Color) = match c.severity {
            Severity::Ok => (Some(Mark::Check), Tone::Ok, |t| t.ok),
            Severity::Warn => (Some(Mark::Warning), Tone::Warn, |t| t.warn),
            Severity::Err => (Some(Mark::Error), Tone::Err, |t| t.err),
            Severity::Info => (None, Tone::Muted, |t| t.line_200),
        };
        let mut label = text(c.label).size(12);
        // Info chips read as context, so their text is muted while the outline stays a neutral rule.
        label = label.style(theme::colored(if c.severity == Severity::Info { |t| t.ink_muted } else { pick }));

        let mut parts: Vec<Element<'a, M>> = Vec::new();
        if let Some(mark) = mark {
            parts.push(glyph::icon(mark, tone, 12.0));
        }
        parts.push(label.boxed());
        let body = container(row(parts).spacing(SPACE_1 + 2.0).align_y(iced::Center))
            .padding(iced::Padding { top: 3.0, right: SPACE_2 + 1.0, bottom: 3.0, left: SPACE_2 })
            .style(theme::outlined(pick))
            .boxed();
        match c.on_press {
            Some(message) => mouse_area(body).on_press(message).interaction(mouse::Interaction::Pointer).boxed(),
            None => body,
        }
    }
}
