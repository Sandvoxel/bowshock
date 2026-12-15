//! How a screen shows that what it displays is out of date: a veil over the results and a one-line banner above them.

use iced::widget::{container, row, stack, text, Space};
use iced::{Background, Element, Fill, Theme, Widget};

use crate::theme;
use crate::tokens::{Tokens, SPACE_2, SPACE_3, TEXT_LABEL};
use crate::widgets::glyph::{icon, Mark, Tone};
use crate::widgets::tip;

/// How much of the surface colour covers a veiled result.
const VEIL: f32 = 0.5;

/// `content` under a translucent veil of the surface colour `surface` picks (the colour behind it), so plots and numbers read
/// as faded. The veil takes no events: the plots under it still follow the pointer.
pub fn dim<'a, M: 'a>(content: Element<'a, M>, surface: fn(&Tokens) -> iced::Color) -> Element<'a, M> {
    let veil = container(Space::new()).width(Fill).height(Fill).style(move |t: &Theme| container::Style {
        background: Some(Background::Color(surface(theme::tokens(t)).scale_alpha(VEIL))),
        ..container::Style::default()
    });
    stack![content, veil].width(Fill).height(Fill).boxed()
}

/// A single-line warning strip over the results: `label` in the warn colour on a faint tint of it, cut with an ellipsis where the
/// pane is too narrow.
pub fn banner<'a, M: 'a>(sentence: impl Into<String>) -> Element<'a, M> {
    let full: String = sentence.into();
    let mark: Element<'a, M> = icon(Mark::Warning, Tone::Warn, TEXT_LABEL + 2.0);
    let label =
        text(full.clone()).size(TEXT_LABEL + 1.0).style(theme::colored(|t| t.warn)).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End);
    let strip: Element<'a, M> = container(row![mark, label].spacing(SPACE_2).align_y(iced::Center))
        .width(Fill)
        .padding([SPACE_2, SPACE_3])
        .clip(true)
        .style(|t: &Theme| container::Style { background: Some(Background::Color(theme::tokens(t).warn.scale_alpha(0.12))), ..container::Style::default() })
        .boxed();
    tip::hover(strip, full)
}
