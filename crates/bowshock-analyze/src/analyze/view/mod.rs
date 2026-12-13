//! Drawing of the Analyze screen: the left panel, the centre (plots, landing map, table) and the right panel (values at the cursor).
//! The numbers are the right panel's (the plots carry none), exports and comparisons are one menu each, and what a screen has to say is said once.

use iced::widget::{column, container, responsive, row, text, Space};
use iced::{Element, Fill, Widget};

use super::{Message, Pane, State};
use bowshock_app_core::aero::Analysis;
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{BIN_W, RAIL_W, RIGHT_PANEL_W, SPACE_1, SPACE_2};
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::plot;

mod centre;
#[cfg(feature = "cfd")]
mod cfd;
mod left;
mod right;

use centre::centre;
use left::left;
use right::right;

const COMPACT_WIDTH: f32 = 1200.0;

/// The whole screen.
pub fn screen<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    responsive(move |size| {
        let compact = size.width < COMPACT_WIDTH;
        let has_readout = state.analysis == Analysis::Optimize || (state.error.is_none() && state.readout.is_some() && !state.show_table);
        let panel = |content: Element<'a, Message>, width: f32| container(content).width(width).height(Fill).style(theme::panel);
        let mut cells = Vec::new();
        if !compact || state.compact_pane == Some(Pane::Setup) {
            cells.push(panel(left(state, ctx), RAIL_W + BIN_W).boxed());
        }
        cells.push(container(centre(state, ctx)).width(Fill).height(Fill).style(plot::surface).boxed());
        if has_readout && (!compact || state.compact_pane == Some(Pane::Readout)) {
            cells.push(panel(right(state, ctx), RIGHT_PANEL_W).boxed());
        }
        let content = row(cells).height(Fill);
        if !compact {
            return content.boxed();
        }
        let toggle = |label, pane| -> Element<'a, Message> {
            let open = state.compact_pane == Some(pane);
            button(label, if open { Weight::Secondary } else { Weight::Ghost })
                .small()
                .tooltip(if open { "Hide this panel" } else { "Show this panel" })
                .on_press(Message::TogglePane(pane))
                .into()
        };
        let mut controls = row![toggle("Setup", Pane::Setup), Space::new().width(Fill)].align_y(iced::Center);
        if has_readout {
            controls = controls.push(toggle("Readout", Pane::Readout));
        }
        column![container(controls).padding([SPACE_1, SPACE_2]).style(theme::panel), content].height(Fill).boxed()
    })
    .width(Fill)
    .height(Fill)
    .boxed()
}

fn muted<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Element<'a, Message> {
    text(s).size(size).style(theme::muted).boxed()
}
