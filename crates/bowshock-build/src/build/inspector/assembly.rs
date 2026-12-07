//! The inspector of an assembly: a whole instance, one member opened on its own, and a selection that mixes members in.
//!
//! * **A whole instance** (`Ctx::selected_instance`): the assembly panel, `01 Assembly` (kind, parts, mass, uses), `02 Parts` (one
//!   row per member; a click opens that member on its own) and the actions `Ungroup` / `Delete`.
//! * **A member on its own** (`Ctx::peeked`, or a single selected member): a compact read-only summary under the note
//!   `Part of <name>. Ungroup to edit.` The part form has no read-only mode, so nothing here is an input.
//! * **A selection that includes members** without being one whole instance: a note and the part count.
//!
//! The header (with the assembly's inline rename) is built by the inspector next door; this module builds the sections and the
//! silhouette strip. [`allowed_on_member`] is the one decision of which messages may still act while a member is selected.

use bowshock_model::{InstanceId, PartId, Rocket};
use iced::widget::{column, container, mouse_area, row, text, Space};
use iced::{mouse, Element, Fill, Widget};

use super::form::value_row;
use super::silhouette;
use super::Message;
use crate::assembly;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, SPACE_3};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::{labeled, section};

/// How many silhouettes the header draws before `+N`.
const MAX_SILHOUETTES: usize = 4;

/// Whether `message` may still act while the selection is (or holds) a member of an assembly: only what does not edit the
/// selected part or the selection's fields. Everything else is refused with `Part of <name>. Ungroup to edit.`
pub fn allowed_on_member(message: &Message) -> bool {
    matches!(
        message,
        Message::Noop
            | Message::Section(_)
            | Message::Disclose(_)
            | Message::MenuOpen(_)
            | Message::Dependants(_)
            | Message::Jump(_)
            | Message::SelectPart(_)
            | Message::StartRename
            | Message::SelectRename
            | Message::RenameInput(_)
            | Message::RenameCommit
            | Message::RenameCancel
            | Message::Delete
            | Message::Ungroup
            | Message::Peek(_)
            | Message::SelectAssembly(_)
            | Message::PickMenuClose
            | Message::RocketName(_)
            | Message::RocketDesigner(_)
            | Message::RocketDescription(_)
            | Message::RocketTags(_)
            | Message::Publisher(..)
            | Message::Band(..)
            | Message::StageOn(..)
            | Message::TiltLockout(..)
            | Message::SeparationJoint(..)
            | Message::JointTether(..)
            | Message::JointSeparation(..)
            | Message::Charge(..)
            | Message::Vent(..)
            | Message::AddCharge(..)
            | Message::SplitTube(..)
            | Message::ScaleRocket
            | Message::OpenChooser
    )
}

/// The silhouettes of `ids` (at most four, then `+N`).
pub fn silhouettes<'a>(rocket: &Rocket, ids: &[PartId]) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> = ids.iter().take(MAX_SILHOUETTES).map(|id| silhouette::silhouette(rocket, *id)).collect();
    if ids.len() > MAX_SILHOUETTES {
        cells.push(text(format!("+{}", ids.len() - MAX_SILHOUETTES)).font(MONO).size(10.5).style(theme::faint).boxed());
    }
    row(cells).spacing(2).align_y(iced::Center).boxed()
}

/// A faint note under the buttons or a card at the top of a section.
fn note<'a>(content: String) -> Element<'a, Message> {
    container(container(text(content).size(12).style(theme::muted)).padding(SPACE_2).width(Fill).style(theme::overlay)).padding([SPACE_2, 0.0]).boxed()
}

/// A mass as the unit system writes it.
fn mass_text(ctx: &Ctx, kg: f64) -> String {
    ui::with_unit(kg, Quantity::Mass, ctx.units)
}

/// The sections of the assembly panel of `instance`.
pub fn instance_sections<'a>(ctx: &'a Ctx, instance: InstanceId) -> Vec<Element<'a, Message>> {
    let rocket = ctx.doc.rocket();
    let members = rocket.members(instance);
    let def = rocket.instance(instance).and_then(|i| rocket.assembly(&i.assembly));
    let kind = def.map_or("Assembly", |d| assembly::kind_label(d.kind()));
    let used = def.map_or(1, |d| assembly::used(rocket, &d.identity));
    let used = if used == 1 { "1 time in this rocket".to_string() } else { format!("{used} times in this rocket") };

    let facts = vec![
        value_row("Kind", kind.to_string(), None),
        value_row("Parts", members.len().to_string(), None),
        value_row("Mass", mass_text(ctx, assembly::instance_mass(rocket, instance)), None),
        value_row("Used", used, None),
    ];

    let mut parts: Vec<Element<'a, Message>> = members.iter().map(|id| part_row(rocket, *id)).collect();
    if parts.is_empty() {
        parts.push(text("No parts.").size(12).style(theme::muted).boxed());
    }

    let ungroup: Element<'a, Message> = button("Ungroup", Weight::Secondary).on_press(Message::Ungroup).into();
    let delete: Element<'a, Message> = button("Delete", Weight::Destructive).on_press(Message::Delete).into();
    let actions = row![ungroup, delete].spacing(SPACE_2);
    let actions = column![actions, text("Move it by dragging any part. Ungroup to edit its parts.").size(12).style(theme::faint)].spacing(SPACE_2);

    vec![section(1, "Assembly", false, facts), section(2, "Parts", true, parts), container(actions).padding([SPACE_3, SPACE_3]).boxed()]
}

/// One member row: silhouette, name and kind. A click opens the member on its own.
fn part_row<'a>(rocket: &Rocket, id: PartId) -> Element<'a, Message> {
    let (name, kind) = (rocket.part_label(id).unwrap_or_default(), rocket.part_kind_label(id).unwrap_or(""));
    let line = row![
        silhouette::silhouette(rocket, id),
        text(name).size(13).style(theme::ink),
        Space::new().width(Fill),
        text(kind).font(MONO).size(10.5).style(theme::faint)
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    mouse_area(container(line).padding([3.0, 0.0]).width(Fill)).on_press(Message::Peek(id)).interaction(mouse::Interaction::Pointer).boxed()
}

/// The sections of a member shown on its own: the note, the way back to the assembly and the read-only facts.
pub fn member_sections<'a>(ctx: &'a Ctx, id: PartId) -> Vec<Element<'a, Message>> {
    let rocket = ctx.doc.rocket();
    let units = ctx.units;
    let mut fields: Vec<Element<'a, Message>> = Vec::new();
    if let Some(locked) = assembly::locked_note(rocket, id) {
        fields.push(note(locked));
    }
    fields.push(labeled("", button("Select the assembly", Weight::Ghost).on_press(Message::SelectAssembly(id)).into()));
    if let Some(part) = rocket.kind_of(id) {
        fields.push(value_row("Type", part.kind_name().to_string(), None));
    }
    if let Some(station) = rocket.part_station(id) {
        fields.push(value_row("Position", ui::with_unit(station, Quantity::Length, units), None));
    }
    if let Some((fore, aft)) = rocket.part_span(id) {
        fields.push(value_row("Length", ui::with_unit(aft - fore, Quantity::Length, units), None));
    }
    if let Some(props) = rocket.component_mass(id) {
        fields.push(value_row("Mass", mass_text(ctx, props.mass), None));
    }
    vec![section(1, "Part", false, fields)]
}

/// The sections of a multi-selection that includes members: a note, and nothing to edit.
pub fn mixed_sections<'a>(ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let count = ctx.selected_parts().len();
    let fields = vec![note("Includes parts of an assembly. Ungroup to edit them together.".to_string()), value_row("Parts", count.to_string(), None)];
    vec![section(1, "Selection", false, fields)]
}

#[cfg(test)]
mod tests {
    use bowshock_model::PartId;

    use super::super::{Band, Field};
    use super::*;

    #[test]
    fn members_refuse_edits_and_allow_navigation() {
        let id = PartId::default();
        assert!(allowed_on_member(&Message::Noop));
        assert!(allowed_on_member(&Message::Peek(id)));
        assert!(allowed_on_member(&Message::SelectAssembly(id)));
        assert!(allowed_on_member(&Message::Ungroup));
        assert!(allowed_on_member(&Message::Delete));
        assert!(allowed_on_member(&Message::RocketName(String::new())));
        assert!(allowed_on_member(&Message::Band(Band::Stable, 2.0)));
        assert!(!allowed_on_member(&Message::Edit(Field::MassOverride, 1.0, true)));
        assert!(!allowed_on_member(&Message::Count(3)));
        assert!(!allowed_on_member(&Message::Duplicate));
        assert!(!allowed_on_member(&Message::Note(String::new())));
        assert!(!allowed_on_member(&Message::Focus(bowshock_model::Dim::Diameter)));
        assert!(!allowed_on_member(&Message::Detach));
    }
}
