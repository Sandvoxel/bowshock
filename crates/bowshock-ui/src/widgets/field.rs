//! Inspector building blocks (design/components/Inspector): numbered section heads with a hairline, the 96 px label
//! column, selects and checkboxes.

use std::borrow::Borrow;

use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{checkbox as checkbox_widget, column, container, pick_list, row, text, Space};
use iced::{Element, Fill, Length, Theme, Widget};

use crate::theme::{self, MONO};
use crate::tokens::{CONTROL_H, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};

/// Width of the label column of a field row.
pub const LABEL_W: f32 = 96.0;
/// What the control of a field row keeps before its label column gives way: the label shrinks (ellipsis) and goes first, so a
/// narrow inspector never squeezes the number or the choice.
pub const CONTROL_MIN_W: f32 = 88.0;

/// A 1 px `line-100` horizontal rule.
pub fn rule<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new()).width(Fill).height(1).style(theme::hairline).boxed()
}

/// A `vrule`: a 1 px `line-100` vertical rule `height` tall.
pub fn vrule<'a, M: 'a>(height: impl Into<Length>) -> Element<'a, M> {
    container(Space::new()).width(1).height(height).style(theme::hairline).boxed()
}

/// The accent edge down the left of a picked row (transparent when it is not).
pub fn row_edge<'a, M: 'a>(picked: bool, width: f32, height: impl Into<Length>) -> Element<'a, M> {
    container(Space::new())
        .width(width)
        .height(height)
        .style(move |theme: &Theme| container::Style { background: picked.then(|| theme::tokens(theme).accent.into()), ..container::Style::default() })
        .boxed()
}

/// A text field in the kit's look: body-size text, `4 / space-2` padding, [`theme::input`].
pub fn input_field<'a, M: Clone + 'a>(placeholder: &'a str, value: &'a str) -> iced::widget::TextInput<'a, M> {
    iced::widget::text_input(placeholder, value).size(TEXT_BODY).padding([4.0, SPACE_2]).style(theme::input)
}

/// The numbered, uppercase, mono section head: `01 GEOMETRY`.
pub fn section_head<'a, M: 'a>(index: usize, title: &str) -> Element<'a, M> {
    text(format!("{index:02} {}", title.to_uppercase())).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed()
}

/// An inspector section: an optional full-bleed hairline above (`ruled`, false for the first), then the head and the
/// `fields` `space-2` apart, all with `space-3` around.
pub fn section<'a, M: 'a>(index: usize, title: &str, ruled: bool, fields: Vec<Element<'a, M>>) -> Element<'a, M> {
    section_picking(index, title, ruled, false, fields)
}

/// [`section`] that shows the accent `PICKING…` tag at the right of its head while a field inside it is in pick mode
/// (design/components/UnitInput, *Typing { starts a pick*).
pub fn section_picking<'a, M: 'a>(index: usize, title: &str, ruled: bool, picking: bool, fields: Vec<Element<'a, M>>) -> Element<'a, M> {
    let mut body: Vec<Element<'a, M>> = Vec::with_capacity(fields.len() + 1);
    if picking {
        let tag = text("PICKING\u{2026}").font(MONO).size(TEXT_LABEL).style(theme::colored(|t| t.accent));
        body.push(row![section_head(index, title), Space::new().width(Fill), tag].align_y(iced::Center).boxed());
    } else {
        body.push(section_head(index, title));
    }
    body.extend(fields);
    let padded = container(column(body).spacing(SPACE_2)).padding([SPACE_3, SPACE_3]).width(Fill);
    if ruled {
        column![rule(), padded].width(Fill).boxed()
    } else {
        padded.boxed()
    }
}

/// The disclosure chevron of a collapsible head: `▾` open, `▸` closed, `ink-faint`.
pub fn chevron<'a, M: 'a>(open: bool) -> Element<'a, M> {
    text(if open { "\u{25BE}" } else { "\u{25B8}" }).size(TEXT_BODY).style(theme::faint).width(10).boxed()
}

/// The label column: `ink-muted`, never wraps, truncates with an ellipsis (hover shows nothing yet; keep labels short).
pub fn label<'a, M: 'a>(label: &'a str) -> Element<'a, M> {
    container(text(label).size(TEXT_BODY).style(theme::muted).wrapping(Wrapping::None).ellipsis(Ellipsis::End).width(Fill))
        .width(Length::Fill.max(LABEL_W))
        .height(CONTROL_H)
        .center_y(CONTROL_H)
        .clip(true)
        .boxed()
}

/// A field row: the label column (up to 96 px, less when the row is narrow) and `control` filling the rest.
pub fn labeled<'a, M: 'a>(name: &'a str, control: Element<'a, M>) -> Element<'a, M> {
    row![label(name), container(control).width(Length::Fill.min(CONTROL_MIN_W))].spacing(SPACE_2).align_y(iced::Center).boxed()
}

/// A select: the text-field look with the dropdown in an overlay frame. 7+ options belong here instead of a segmented control.
/// With nothing selected it shows the `—` of a mixed value (a multi-selection whose parts disagree).
pub fn select<'a, T, L, M>(options: L, selected: Option<T>, on_select: impl Fn(T) -> M + 'a) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    M: Clone + 'a,
{
    use iced::advanced::text::Renderer as _;
    // iced draws its caret at the right padding, so it would move in with the room kept for it: ours sits at the edge instead,
    // over a list whose text stops 16 px short of it.
    let list = pick_list(selected, options, |item: &T| item.to_string())
        .placeholder("—")
        .on_select(on_select)
        .width(Length::Fill)
        .text_size(TEXT_BODY)
        .padding(iced::Padding { top: 4.0, bottom: 4.0, left: SPACE_2, right: SPACE_2 + 16.0 })
        .handle(pick_list::Handle::None)
        .style(theme::select)
        .menu_style(theme::select_menu);
    let caret = text(iced::Renderer::ARROW_DOWN_ICON.to_string()).font(iced::Renderer::ICON_FONT).size(TEXT_BODY).style(theme::muted);
    iced::widget::stack![list, container(caret).padding([0.0, SPACE_2]).align_right(Fill).center_y(Fill)].boxed()
}

/// A checkbox: square, `accent` when on, `ink-muted` label.
pub fn checkbox<'a, M: Clone + 'a>(label: &'a str, checked: bool, on_toggle: impl Fn(bool) -> M + 'a) -> Element<'a, M> {
    checkbox_widget(checked).label(label).size(12).text_size(TEXT_BODY).spacing(SPACE_2).style(theme::check).on_toggle(on_toggle).boxed()
}
