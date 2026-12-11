//! Preferences > Editor: how a part is put down in Build: drag and drop (default) or click to place, which keeps the part in
//! hand until the next click.

use iced::Element;

use super::{card, group, setting, Message};
use bowshock_app_core::Ctx;
use bowshock_ui::widgets::segmented::segmented;

/// What the setting's note says.
pub const PLACING_NOTE: &str = "Click to place keeps a part in hand after you let go; click to put it down, Esc to put it back.";

/// The placing setting.
pub fn placing(ctx: &Ctx) -> Element<'_, Message> {
    let control = segmented(&[(false, "Drag and drop"), (true, "Click to place")], ctx.click_to_place, Message::Placing);
    group("BUILD", card(vec![setting("Placing parts", Some(PLACING_NOTE), control)]), None)
}
