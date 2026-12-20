//! The inspector of a parked section (a ghost beside the rocket): its name, what it holds, and the two things to do with it.

use bowshock_model::ParkedId;
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{labeled, section};
use iced::widget::{row, text};
use iced::{Element, Widget};

use super::Message;
use bowshock_app_core::Ctx;

/// The title, the station tag and the sections of parked section `id`; `None` if it is gone.
pub fn view<'a>(ctx: &'a Ctx, id: ParkedId) -> Option<(String, String, Vec<Element<'a, Message>>)> {
    let parked = ctx.doc.rocket().parked_section(id)?;
    let count = parked.part_count();
    let held = text(format!("{count} part{}", if count == 1 { "" } else { "s" })).size(TEXT_BODY).style(theme::ink);
    let info = vec![
        labeled("Holds", held.boxed()),
        text("Set aside beside the rocket: it takes no part in the design until it is put back. Drag its ghost onto the rocket to place it.")
            .size(TEXT_BODY)
            .style(theme::muted)
            .boxed(),
    ];
    let actions: Element<'a, Message> = row![
        Element::from(button("Unpark at end", Weight::Secondary).tooltip("Put it back at the aft end of the rocket").on_press(Message::UnparkEnd(id))),
        Element::from(button("Delete", Weight::Ghost).tooltip("Delete this parked section for good").on_press(Message::DeleteParked(id))),
    ]
    .spacing(SPACE_2)
    .padding([0.0, SPACE_3])
    .boxed();
    let sections = vec![section(1, "Parked section", false, info), actions];
    Some((parked.name().to_string(), ui::bare(parked.station, Quantity::Length, ctx.settings.units), sections))
}
