//! The inspector: the right column that edits the selected part, the Rocket (nothing selected) or a separation's staging.
//! Every edit goes through `ctx.doc`; geometry uses `Rocket::set_dim`, the call the viewport's handles make.

mod assembly;
pub mod bay;
pub mod disc;
pub mod drill;
pub mod edit;
pub mod ejection;
pub mod form;
pub(crate) mod formulas;
pub mod ground_tests;
pub mod health;
mod message;
pub mod multi;
pub mod part;
mod recovery;
pub mod refs_menu;
mod reveal;
mod rocket_view;
pub mod separation;
pub mod silhouette;
pub mod start_size;
pub mod symmetry;
#[cfg(test)]
mod tests;
mod update;
mod view;

use bowshock_app_core::{Ctx, Selection};
use bowshock_model::{Anchor, Dim, PartId, Rocket};
use bowshock_ui::widgets::accordion::Accordion;
use bowshock_ui::widgets::disclosure::Disclosed;
use iced::keyboard;

pub use self::edit::Field;
pub use self::message::{Band, Message, PublisherField};

use self::message::parse_list;
use self::view::more_button;

/// Height of the header.
const HEADER_H: f32 = 44.0;
/// The widget id of the rename field.
const RENAME_ID: &str = "inspector-rename";

/// The inspector's state: what is being typed or open, not the rocket.
#[derive(Default)]
pub struct State {
    /// The name being edited, and the selection it belongs to.
    pub renaming: Option<(Selection, String)>,
    /// The selection the overflow menu is open for.
    menu: Option<Selection>,
    /// The open section of each part type's accordion.
    pub accordion: Accordion,
    /// The disclosure rows (`Fillet`, `Tab`, `Shoulders`, ...) that are open.
    pub disclosed: Disclosed,
    /// The field whose *Unlink for this fin* / *Relink field* menu is open: the group, the copy and the field.
    pub field_menu: Option<(PartId, usize, Field)>,
    /// A count change the user must confirm because it would drop the group's per-copy overrides.
    pub confirm_count: Option<(PartId, u8)>,
    /// A free part choosing which group to rejoin.
    rejoin_picking: Option<PartId>,
    /// The dimension that was last limited, and why (shown under its field).
    pub limit: Option<(PartId, Dim, &'static str)>,
    /// What the user last typed in a field whose text is parsed (tags, publisher), so re-rendering from the parsed value
    /// doesn't eat a trailing comma or decimal point. Shown while it still parses to the stored value.
    pub drafts: std::collections::BTreeMap<&'static str, String>,
}

impl State {
    /// An empty inspector state.
    pub fn new() -> Self {
        State::default()
    }

    /// The edge the offset of part `id` is measured from (the part's own anchor; see [`Rocket::anchor_of`]).
    pub fn anchor(&self, rocket: &Rocket, id: PartId) -> Anchor {
        rocket.anchor_of(id).unwrap_or(Anchor::Top)
    }
    /// The stage (from 1) the motor mount `mount` belongs to.
    pub fn stage_of_mount(&self, rocket: &Rocket, mount: PartId) -> usize {
        rocket.stage_of(mount).unwrap_or(1)
    }

    /// The shortcut `key` maps to while the inspector is on screen, if any. Only called for keys no widget handled.
    pub fn on_key(&self, key: &keyboard::Key, _modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        match key {
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.renaming.is_some() => Some(Message::RenameCancel),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.menu.is_some() => Some(Message::MenuOpen(false)),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.field_menu.is_some() => Some(Message::Noop),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.confirm_count.is_some() => Some(Message::CancelCount),
            keyboard::Key::Named(keyboard::key::Named::Escape) if self.rejoin_picking.is_some() || ctx.symmetry.rejoin.is_some() => Some(Message::RejoinCancel),
            _ => None,
        }
    }
}
