//! Drawing of the Analyze screen: the left panel, the centre (plots, landing map, table) and the right panel (values at the cursor).
//! The numbers are the right panel's (the plots carry none), exports and comparisons are one menu each, and what a screen has to say is said once.

use iced::widget::{container, row, text};
use iced::{Element, Fill, Widget};

use super::{Message, State};
use bowshock_app_core::aero::Analysis;
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{BIN_W, RAIL_W, RIGHT_PANEL_W};
use bowshock_ui::widgets::plot;

mod centre;
#[cfg(feature = "cfd")]
mod cfd;
mod left;
mod right;

use centre::centre;
use left::left;
use right::right;

/// The whole screen.
pub fn screen<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let panel = |content: Element<'a, Message>, width: f32| container(content).width(width).height(Fill).style(theme::panel);
    let mut cells = vec![panel(left(state, ctx), RAIL_W + BIN_W).boxed(), container(centre(state, ctx)).width(Fill).height(Fill).style(plot::surface).boxed()];
    // The values at the cursor have nothing to say before a result and none in the table, where there is no cursor.
    if state.analysis == Analysis::Optimize || (state.readout.is_some() && !state.show_table) {
        cells.push(panel(right(state, ctx), RIGHT_PANEL_W).boxed());
    }
    row(cells).height(Fill).boxed()
}

fn muted<'a>(s: impl text::IntoFragment<'a>, size: f32) -> Element<'a, Message> {
    text(s).size(size).style(theme::muted).boxed()
}
