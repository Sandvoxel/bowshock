//! Preferences > Experimental: switches for features that are not finished. Only a build with the `cfd` feature has this page; it
//! holds one switch, CFD: the `CFD table` method of Analyze (the solver, the flow viewer, the OpenRocket tables), the Simulate
//! screen's CFD drag source and the Compute page of Preferences are hidden until it is on.

use iced::widget::{column, container, text};
use iced::{Element, Fill, Widget};

use super::{card, group, Message};
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, SPACE_3};
use bowshock_ui::widgets::field::checkbox;

/// What the CFD row says.
pub const CFD_NOTE: &str = "Solve drag and stability tables with the CFD solver (Analyze > CFD table), and choose where the solves run.";

/// The CFD switch.
pub fn cfd(ctx: &Ctx) -> Element<'_, Message> {
    let row = column![checkbox("CFD (experimental)", ctx.experimental_cfd, Message::Cfd), text(CFD_NOTE).size(12.0).style(theme::muted)].spacing(SPACE_2);
    group("FEATURES", card(vec![container(row).padding([SPACE_3, SPACE_3]).width(Fill).boxed()]), None)
}
