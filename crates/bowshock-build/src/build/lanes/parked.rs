//! The Parked strip under the lanes: one ghost bar per parked section, pressed to carry it back to the rocket (see
//! [`Rocket::parked`](bowshock_model::Rocket::parked)).

use iced::widget::{column, container, mouse_area, text, Space};
use iced::{mouse, Element, Fill, Widget};

use super::Message;
use crate::build::BuildRef;
use bowshock_app_core::Selection;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, TEXT_LABEL};

/// Bars shown before the strip says how many more there are.
const SHOWN: usize = 4;
/// Height of one bar, px.
const BAR_H: f32 = 20.0;

/// The strip: a hairline, the `PARKED` head and a ghost bar for each parked section; `None` while nothing is parked.
pub fn strip<'a>(ctx: BuildRef<'a>) -> Option<Element<'a, Message>> {
    let rocket = ctx.doc.rocket();
    let parked = rocket.parked();
    if parked.is_empty() {
        return None;
    }
    let mut cells: Vec<Element<'a, Message>> = vec![
        container(Space::new()).width(Fill).height(1).style(theme::hairline).boxed(),
        text("PARKED").font(MONO).size(TEXT_LABEL).style(theme::faint).boxed(),
    ];
    for p in parked.iter().take(SHOWN) {
        let selected = ctx.selection == Selection::Parked(p.id);
        let bar = container(text(p.name().to_string()).size(TEXT_LABEL).wrapping(text::Wrapping::None).style(if selected { theme::ink } else { theme::muted }))
            .padding([0.0, SPACE_2])
            .width(Fill)
            .height(BAR_H)
            .center_y(BAR_H)
            .style(move |theme: &iced::Theme| {
                let t = theme::tokens(theme);
                container::Style {
                    background: Some(iced::Background::Color(if selected { t.accent_soft } else { t.bg_200.scale_alpha(0.5) })),
                    border: theme::frame(if selected { t.accent } else { t.line_200 }),
                    ..container::Style::default()
                }
            });
        cells.push(mouse_area(bar).on_press(Message::ParkedPress(p.id)).interaction(mouse::Interaction::Grab).boxed());
    }
    if parked.len() > SHOWN {
        cells.push(text(format!("+{} more", parked.len() - SHOWN)).size(TEXT_LABEL).style(theme::faint).boxed());
    }
    Some(container(column(cells).spacing(SPACE_1)).padding([SPACE_1, SPACE_2]).width(Fill).boxed())
}
