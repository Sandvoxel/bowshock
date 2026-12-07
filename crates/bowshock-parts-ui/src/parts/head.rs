//! The part head: one static row under the profile naming the selected part and what it needs, with, for a flat part, how it is
//! obtained (buy, cut from sheet, send out), and a way to clear the choice.

use iced::widget::{container, row, text, Space};
use iced::{Element, Fill, Widget};

use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_2, SPACE_3};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};

use super::derive::Detail;
use super::tree::swatch;
use super::{Message, MethodPick};

/// Height of the head row.
pub const HEAD_H: f32 = 40.0;

/// The row.
pub fn view<'a>(ctx: &'a Ctx, detail: &Detail) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> =
        vec![swatch(detail.system), text(detail.label.clone()).font(SANS_SEMIBOLD).size(15).wrapping(text::Wrapping::None).boxed()];
    let mut needs = detail.requirement.clone();
    if let Some(rate) = detail.design_rate {
        needs.push_str(&format!(" \u{b7} now {}", units::with_unit(rate, Quantity::Velocity, ctx.units)));
    }
    cells.push(text(needs).font(MONO).size(12.5).style(theme::muted).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed());
    if let Some(p) = &detail.packing {
        let len = |m: f64| units::with_unit(m, Quantity::Length, ctx.units);
        let what = if p.wide > 1e-6 { format!("Too wide by {}", len(p.wide)) } else { format!("Past the end by {}", len(p.past_end)) };
        cells.push(chip(Severity::Warn, what).into());
    }
    cells.push(Space::new().width(Fill).boxed());
    if let Some(method) = detail.flat {
        let part = detail.part;
        let options = [(MethodPick::Premade, "Buy"), (MethodPick::Sheet, "Cut from sheet"), (MethodPick::Dxf, "Send out")];
        cells.push(segmented_dense(
            &options,
            MethodPick::of(method),
            move |pick| Message::SetMethod(part, pick),
            Dense { height: 24.0, pad: 8.0, size: 12.0 },
            false,
        ));
    }
    if detail.chosen.is_some() {
        cells.push(push("Clear choice", Weight::Ghost).small().tooltip("Forget the product chosen for this part").on_press(Message::ClearChoice).into());
    }
    container(row(cells).spacing(SPACE_2 + 2.0).align_y(iced::Center))
        .padding([0.0, SPACE_3])
        .height(HEAD_H)
        .center_y(HEAD_H)
        .width(Fill)
        .style(theme::panel)
        .boxed()
}
