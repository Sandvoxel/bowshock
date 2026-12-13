//! The filter column of the motor chooser (its left region): the search field, the impulse classes as one A to O range, the size
//! choice, maker, type, adjustable delay and discontinued. Each control sits under a small faint label; nothing is boxed.

use std::fmt;

use bowshock_motors::search::Kind;
use bowshock_motors::thrustcurve as tc;
use bowshock_motors::MotorDb;
use iced::widget::{button, column, container, row, text, text_input, Space};
use iced::{Center, Element, Fill, Length, Widget};

use super::{default_filter, Message, Picker, SizeChoice, SEARCH_ID};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui::label;
use bowshock_ui::widgets::field::{checkbox, select};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};

/// An entry of the maker menu: a maker, or every maker.
#[derive(Debug, Clone, PartialEq)]
struct MakerChoice(Option<String>);

impl fmt::Display for MakerChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_deref().unwrap_or("All makers"))
    }
}

/// A control under its label.
fn labeled<'a>(name: &'static str, hint: String, control: Element<'a, Message>) -> Element<'a, Message> {
    let head = row![label(name), Space::new().width(Fill), text(hint).font(MONO).size(TEXT_LABEL).style(theme::muted)].align_y(Center);
    column![head, control].spacing(SPACE_1).boxed()
}

/// The classes `A` to `O` in one strip: a click starts a selection, a second one extends it to a range. Classes with no motor for
/// the mount (under the other filters) are faint.
fn classes<'a>(p: &Picker) -> Element<'a, Message> {
    let cells = (b'A'..=b'O').map(|b| {
        let c = b as char;
        let selected = p.filter.classes.contains(&c);
        let present = p.present[(b - b'A') as usize];
        let letter = text(c.to_string()).font(MONO).size(11.0);
        let letter = if selected || present { letter.style(theme::ink) } else { letter.style(theme::faint) };
        button(container(letter).center_x(Fill))
            .width(Length::FillPortion(1))
            .height(22)
            .padding(0)
            .style(theme::segment(selected))
            .on_press(Message::Class(c))
            .boxed()
    });
    container(row(cells).spacing(1)).padding(1).style(theme::segmented_frame).boxed()
}

/// The range the class strip has selected, as its label says it: `G`, `G–I`, or nothing.
fn range_text(p: &Picker) -> String {
    match p.filter.classes.as_slice() {
        [] => String::new(),
        [only] => only.to_string(),
        [first, .., last] => format!("{first}–{last}"),
    }
}

/// What the size choice means, under its label.
fn size_hint(p: &Picker) -> String {
    match p.size {
        SizeChoice::Fits => "mount bore".to_string(),
        SizeChoice::Adapter => "AeroPack adapter".to_string(),
        SizeChoice::Any => "every size".to_string(),
    }
}

/// The motor count, with the data credit (source and snapshot date) in its tooltip.
fn credit_tip<'a>(count: String, credit: String) -> Element<'a, Message> {
    let tip = container(text(credit).size(TEXT_LABEL)).padding([SPACE_1, SPACE_2]).style(theme::tooltip);
    iced::widget::tooltip(text(count).font(MONO).size(TEXT_LABEL).style(theme::muted), tip).position(iced::widget::tooltip::Position::Top).boxed()
}

/// The filter column.
pub(super) fn view<'a>(p: &'a Picker) -> Element<'a, Message> {
    let search = text_input("Search motors", &p.search)
        .id(SEARCH_ID)
        .on_input(Message::Search)
        .on_submit(Message::Confirm)
        .size(TEXT_BODY)
        .padding([5.0, SPACE_2])
        .style(theme::input);
    // The live search is always one press away, not only when few motors match here.
    let query = p.search.trim().chars().count() >= 2;
    let style: fn(&iced::Theme) -> text::Style = if query { |t| text::Style { color: Some(theme::tokens(t).accent), selection: None } } else { theme::faint };
    let online = button(text("Search ThrustCurve.org").size(TEXT_LABEL).style(style))
        .padding([2.0, 0.0])
        .style(theme::ghost)
        .on_press_maybe(query.then_some(Message::SearchOnline));
    let fit = segmented_dense(
        &[(SizeChoice::Fits, "Fits"), (SizeChoice::Adapter, "+ Adapter"), (SizeChoice::Any, "Any")],
        p.size,
        Message::Size,
        Dense { height: 24.0, pad: 6.0, size: 12.0 },
        true,
    );
    let mut makers = vec![MakerChoice(None)];
    makers.extend(p.makers.iter().cloned().map(|m| MakerChoice(Some(m))));
    let maker = select(makers, Some(MakerChoice(p.filter.maker.clone())), |c: MakerChoice| Message::Maker(c.0));
    let kind = select(Kind::ALL.to_vec(), Some(p.filter.kind), Message::Kind);

    let narrowed = p.filter != default_filter() || p.size != SizeChoice::Fits;
    let clear: Element<'a, Message> = if narrowed {
        button(text("Clear filters").size(TEXT_LABEL).style(theme::colored(|t| t.accent)))
            .padding([2.0, 0.0])
            .style(theme::ghost)
            .on_press(Message::ClearFilters)
            .boxed()
    } else {
        Space::new().boxed()
    };
    let count = match p.listed.len() {
        1 => "1 motor".to_string(),
        n => format!("{n} motors"),
    };
    let credit = format!("{} · {}", tc::CREDIT, MotorDb::catalogue_info().snapshot);

    column![
        column![search, online].spacing(SPACE_1),
        labeled("CLASS", range_text(p), classes(p)),
        labeled("SIZE", size_hint(p), fit),
        labeled("MAKER", String::new(), maker),
        labeled("TYPE", String::new(), kind),
        column![
            checkbox("Adjustable delay", p.filter.adjustable, Message::Adjustable),
            checkbox("Show discontinued", !p.filter.hide_discontinued, Message::Discontinued),
        ]
        .spacing(SPACE_2),
        Space::new().height(Fill),
        row![credit_tip(count, credit), Space::new().width(Fill), clear].align_y(Center),
    ]
    .spacing(SPACE_3)
    .width(Fill)
    .height(Fill)
    .boxed()
}
