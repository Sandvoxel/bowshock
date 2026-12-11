//! Preferences > Experimental: switches for unfinished features. Only a `cfd` build has this page; its one switch, CFD,
//! reveals the CFD drag source, `CFD table` method and the Compute page.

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
