//! The part menu of a reference pick, drawn over the whole window: what is picked arrives as [`Message::PickField`]. The pick
//! state it reads is [`bowshock_app_core::refs`].

use bowshock_model::FieldRef;
use iced::widget::{button, column, container, mouse_area, row, text, Space};
use iced::{Element, Fill, Widget};

use super::Message;
use bowshock_app_core::{refs, Ctx};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units;

/// Width of the part menu.
pub const MENU_W: f32 = 236.0;

/// The part menu while a part is clicked in a pick, as an overlay of the whole window (`None` when it is not open). It opens at
/// the click and slides back inside the window when it would overhang an edge.
pub fn menu_view(ctx: &Ctx) -> Option<Element<'_, Message>> {
    const ROW_H: f32 = 28.0;
    const HEAD_H: f32 = 36.0;
    let menu = ctx.refs.picking.as_ref()?.menu?;
    let rocket = ctx.doc.rocket();
    let part = rocket.kind_of(menu.part)?;
    let color = refs::system_color(ctx.tokens(), part.system());
    let name = part.name().to_uppercase();
    let rows: Vec<(FieldRef, String, String)> = refs::values(rocket, menu.part)
        .into_iter()
        .map(|(reference, label, value)| (reference, label, units::format(value, refs::dim_quantity(reference.dim), &ctx.units).0))
        .collect();
    let height = HEAD_H + ROW_H * rows.len() as f32;
    Some(
        iced::widget::responsive(move |window| {
            let square = container(Space::new().width(8).height(8))
                .style(move |_: &iced::Theme| container::Style { background: Some(color.into()), ..container::Style::default() });
            let head = row![
                square,
                text(name.clone()).font(MONO).size(TEXT_LABEL).style(theme::muted),
                Space::new().width(Fill),
                text("click part").font(MONO).size(TEXT_LABEL).style(theme::faint),
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center);
            let mut cells: Vec<Element<'_, Message>> = vec![container(head).padding([SPACE_2, 12.0]).width(Fill).boxed()];
            for (reference, label, shown) in &rows {
                let line = row![
                    text(label.clone()).size(TEXT_BODY).style(theme::ink),
                    Space::new().width(Fill),
                    text(shown.clone()).font(MONO).size(TEXT_BODY).style(theme::muted)
                ]
                .align_y(iced::Center);
                cells.push(
                    button(line)
                        .width(Fill)
                        .padding([5.0, 12.0])
                        .style(theme::ghost)
                        .on_press(Message::PickField(*reference))
                        .boxed(),
                );
            }
            let card = container(column(cells)).width(MENU_W).style(theme::overlay);
            let left = (menu.at.x + 6.0).min(window.width - MENU_W - 8.0).max(8.0);
            let top = (menu.at.y + 6.0).min(window.height - height - 8.0).max(8.0);
            let placed = container(card).padding(iced::Padding { top, left, right: 0.0, bottom: 0.0 });
            let backdrop = mouse_area(Space::new().width(Fill).height(Fill))
                .interaction(iced::mouse::Interaction::Idle)
                .on_press(Message::PickMenuClose);
            iced::widget::stack![backdrop, placed].boxed()
        })
        .boxed(),
    )
}
