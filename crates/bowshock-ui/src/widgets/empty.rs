//! Empty state: one message in the middle of the space that has nothing to show, and at most one action. It replaces the
//! panels of zeros, dash cells and repeated "cannot…" lines of a screen that has nothing to work on.
//!
//! ```ignore
//! empty("The rocket has no parts.").action("Go to Build", Message::Mode(Mode::Build))
//! empty("Cannot fly: no motor.").tone(Tone::Err).mark(Mark::Error)
//! ```

use std::borrow::Cow;

use iced::widget::text::Wrapping;
use iced::widget::{column, container, text};
use iced::{Element, Fill, Theme, Widget};

use super::button::{button, Weight};
use super::glyph::{self, Mark, Tone};
use crate::tokens::{SPACE_3, SPACE_6, TEXT_BODY};

/// The width the message is set in (shorter lines are centred in it, longer ones wrap).
pub const MAX_W: f32 = 320.0;

/// An empty-state block; build it with [`empty`], convert it with `Element::from` / `.into()`.
pub struct Empty<'a, M> {
    message: Cow<'a, str>,
    tone: Tone,
    mark: Option<Mark>,
    action: Option<(&'a str, M)>,
}

/// An empty state saying `message`, centred in whatever space it is given.
pub fn empty<'a, M>(message: impl Into<Cow<'a, str>>) -> Empty<'a, M> {
    Empty { message: message.into(), tone: Tone::Muted, mark: None, action: None }
}

impl<'a, M> Empty<'a, M> {
    /// The one action: a secondary button labelled `label` that publishes `message`.
    pub fn action(mut self, label: &'a str, message: M) -> Self {
        self.action = Some((label, message));
        self
    }

    /// The colour of the message (`Tone::Err` for a fault; default `Tone::Muted`).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// A mark above the message, in the same tone.
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = Some(mark);
        self
    }
}

impl<'a, M: Clone + 'a> From<Empty<'a, M>> for Element<'a, M> {
    fn from(e: Empty<'a, M>) -> Self {
        let tone = e.tone;
        let mut body: Vec<Element<'a, M>> = Vec::new();
        if let Some(mark) = e.mark {
            body.push(glyph::icon(mark, tone, 20.0));
        }
        body.push(
            text(e.message)
                .size(TEXT_BODY)
                .style(move |t: &Theme| text::Style { color: Some(tone.color(crate::theme::tokens(t))), selection: None })
                .wrapping(Wrapping::Word)
                .align_x(iced::alignment::Horizontal::Center)
                .boxed(),
        );
        if let Some((label, message)) = e.action {
            body.push(Element::from(button(label, Weight::Secondary).on_press(message)));
        }
        let block = container(column(body).spacing(SPACE_3).align_x(iced::Center)).width(MAX_W);
        container(block).center(Fill).padding(SPACE_6).boxed()
    }
}
