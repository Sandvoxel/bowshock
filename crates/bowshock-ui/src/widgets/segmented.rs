//! SegmentedControl (design/components/SegmentedControl): a square strip of mutually exclusive options, the active one on
//! `bg-300` with a 2 px `accent` underline. Numeric options use the mono face.

use std::borrow::Cow;

use iced::widget::{button, column, container, row, text, tooltip, Space};
use iced::{Element, Fill, Length, Theme, Widget};

use super::field::vrule;
use crate::theme::{self, MONO, SANS_MEDIUM};
use crate::tokens::{CONTROL_H, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};

/// Label size of a segment (`.bs-seg button`: 12 px Plex Sans 500).
const SEGMENT_TEXT: f32 = 12.0;

/// How a strip lays its segments out.
#[derive(Clone, Copy, PartialEq)]
enum Layout {
    /// The strip and its segments hug their labels (the kit's inline-flex strip).
    Natural,
    /// The strip fills its column and the segments share it, weighted by label length so none clips.
    Equal,
    /// The strip fills its column but the segments keep their natural width; the remainder stays empty (Parts bin).
    Stretch,
}

/// Height, padding and type size of a dense strip (the Parts bin footer).
#[derive(Clone, Copy)]
pub struct Dense {
    /// Outer height of the strip in px.
    pub height: f32,
    /// Horizontal padding of each segment in px.
    pub pad: f32,
    /// Label size in px.
    pub size: f32,
}

/// A row of mutually exclusive `options` with `selected` active; `on_select` makes the message for a clicked option.
/// More than six options belong in a [`select`](super::field::select).
pub fn segmented<'a, T, M>(options: &[(T, &'a str)], selected: T, on_select: impl Fn(T) -> M) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    strip(plain(options), selected, on_select, Layout::Natural, Dense { height: CONTROL_H, pad: SPACE_3 - 2.0, size: SEGMENT_TEXT }, &[])
}

/// Like [`segmented`], with a small warning dot after the label of each option in `flagged`, and `tip` on hover over those.
pub fn segmented_flagged<'a, T, M>(options: &[(T, &'a str)], selected: T, on_select: impl Fn(T) -> M, flagged: &[T], tip: &'a str) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let options = options.iter().map(|&(value, label)| (value, Cow::Borrowed(label), flagged.contains(&value).then_some(Cow::Borrowed(tip)))).collect();
    strip(options, selected, on_select, Layout::Natural, Dense { height: CONTROL_H, pad: SPACE_3 - 2.0, size: SEGMENT_TEXT }, flagged)
}

/// Like [`segmented`], but the strip fills the available width and the segments share it, weighted by label length.
pub fn segmented_fill<'a, T, M>(options: &[(T, &'a str)], selected: T, on_select: impl Fn(T) -> M) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    strip(plain(options), selected, on_select, Layout::Equal, Dense { height: CONTROL_H, pad: 2.0, size: SEGMENT_TEXT }, &[])
}

/// A dense strip with natural-width segments (`dense` sets height, padding and size). With `stretch` the frame fills the
/// column and the segments stay left, as in the kit's Parts bin symmetry row.
pub fn segmented_dense<'a, T, M>(options: &[(T, &'a str)], selected: T, on_select: impl Fn(T) -> M, dense: Dense, stretch: bool) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    strip(plain(options), selected, on_select, if stretch { Layout::Stretch } else { Layout::Natural }, dense, &[])
}

/// Like [`segmented_dense`] (natural width) with owned labels, each with an optional tooltip: the full text of a label shortened
/// to fit, say.
pub fn segmented_dense_tips<'a, T, M>(options: Vec<(T, String, Option<String>)>, selected: T, on_select: impl Fn(T) -> M, dense: Dense) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    strip(
        options.into_iter().map(|(value, label, tip)| (value, Cow::Owned(label), tip.map(Cow::Owned))).collect(),
        selected,
        on_select,
        Layout::Natural,
        dense,
        &[],
    )
}

/// One cell of a strip: `content` on a [`theme::segment`] button `inner_h` tall (the strip's height less its frame) with the 2 px
/// accent underline below it. A column `width` of `Shrink` hugs the content, any other fills it.
pub fn cell<'a, M: Clone + 'a>(content: Element<'a, M>, active: bool, width: Length, inner_h: f32, pad: f32, press: M) -> Element<'a, M> {
    let button_width = if width == Length::Shrink { Length::Shrink } else { Fill };
    column![
        button(content).width(button_width).height(inner_h - 2.0).padding([0.0, pad]).style(theme::segment(active)).on_press(press),
        container(Space::new()).width(Fill).height(2).style(theme::underline(active)),
    ]
    .width(width)
    .boxed()
}

/// The strip's frame round `cells`: `bg-100` inside one 1 px `line-200` frame, `width` wide.
pub fn framed<'a, M: 'a>(cells: iced::widget::Row<Element<'a, M>>, width: impl Into<Length>) -> Element<'a, M> {
    container(cells).width(width).padding(1).style(theme::segmented_frame).boxed()
}

/// Borrowed labels without tooltips, as [`strip`] takes them.
fn plain<'a, T: Copy>(options: &[(T, &'a str)]) -> Vec<(T, Cow<'a, str>, Option<Cow<'a, str>>)> {
    options.iter().map(|&(value, label)| (value, Cow::Borrowed(label), None)).collect()
}

fn is_numeric(label: &str) -> bool {
    !label.is_empty() && label.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '°' | '×' | '-' | '+'))
}

/// The strip of `options` (value, label, tooltip) laid out by `layout`.
fn strip<'a, T, M>(
    options: Vec<(T, Cow<'a, str>, Option<Cow<'a, str>>)>,
    selected: T,
    on_select: impl Fn(T) -> M,
    layout: Layout,
    dense: Dense,
    flagged: &[T],
) -> Element<'a, M>
where
    T: Copy + PartialEq + 'a,
    M: Clone + 'a,
{
    let equal = layout == Layout::Equal;
    let width = if layout == Layout::Natural { Length::Shrink } else { Fill };
    // Equal segments are weighted by label length (plus padding) so a long label never clips beside short ones.
    let weight = |name: &str| -> Length {
        if equal {
            Length::FillPortion((name.chars().count() as u16 + 3).max(4))
        } else {
            Length::Shrink
        }
    };
    let inner_h = dense.height - 2.0;
    let mut cells: Vec<Element<'a, M>> = Vec::with_capacity(options.len() * 2 + 1);
    for (i, (value, name, tip)) in options.into_iter().enumerate() {
        if i > 0 {
            cells.push(vrule(inner_h));
        }
        let active = value == selected;
        let numeric = is_numeric(&name);
        let width = weight(&name);
        let mut label = text(name).size(dense.size).font(SANS_MEDIUM).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End);
        if numeric {
            label = label.font(MONO);
        }
        // A button puts its content at the top-left of its box, so the label is centred in the box here, not left to the button.
        let label = if equal { container(label).center(Fill).boxed() } else { container(label).center_y(Fill).boxed() };
        // A flagged option carries a dot in the warn colour after its label, centred on the label's line.
        let label: Element<'a, M> = if flagged.contains(&value) {
            let dot = container(Space::new()).width(6).height(6).style(|t: &Theme| container::Style {
                background: Some(theme::tokens(t).warn.into()),
                border: iced::border::rounded(3),
                ..container::Style::default()
            });
            row![label, dot].spacing(SPACE_1 + 1.0).align_y(iced::Center).boxed()
        } else {
            label
        };
        let cell = cell(label, active, width, inner_h, dense.pad, on_select(value));
        cells.push(match tip {
            // The bubble as a button's tooltip draws it (see `widgets::button`).
            Some(tip) => {
                let bubble = container(text(tip).size(TEXT_BODY)).padding([SPACE_1, SPACE_2]).style(|t: &Theme| theme::tooltip(t));
                tooltip(cell, bubble).position(tooltip::Position::Top).gap(SPACE_1).boxed()
            }
            None => cell,
        });
    }
    if layout == Layout::Stretch {
        cells.push(Space::new().width(Fill).height(inner_h).boxed());
    }
    framed(row(cells), width)
}
