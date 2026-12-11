//! The inspector's symmetry surfaces: the `LINKED ×N` bar, the count confirmation, the rejoin choice and the per-field
//! *Unlink for this fin* menu. The clicked copy is `ctx.symmetry`'s; every action is one undo step.

use bowshock_model::{Dim, PartId, RadialField, RadialPart, Rocket, Winner};
use iced::widget::{button as plain_button, column, container, mouse_area, row, text, Space};
use iced::{mouse, Element, Fill, Widget};

use super::edit::Field;
use super::form::ghost_button;
use super::part::Params;
use super::silhouette;
use super::{Message, State};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{text as type_scale, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::unit_input::State as InputState;

/// Width of the link icon after a field.
const ICON_W: f32 = 14.0;

/// The selected radial group and the copy on show, for the field builders.
pub struct Link<'a> {
    /// The group.
    pub group: &'a RadialPart,
    /// The copy on show (0 is A).
    pub copy: usize,
    /// The field whose *Unlink / Relink* menu is open.
    pub menu: Option<Field>,
}

impl<'a> Link<'a> {
    /// The link context of part `id` (a radial group of two or more copies), if it has one.
    pub fn of(state: &State, ctx: &Ctx, rocket: &'a Rocket, id: PartId) -> Option<Link<'a>> {
        let group = rocket.radial(id).filter(|g| g.count > 1)?;
        let copy = ctx.symmetry.copy_in(rocket, id);
        let menu = state.field_menu.filter(|(part, c, _)| *part == id && *c == copy).map(|(.., field)| field);
        Some(Link { group, copy, menu })
    }
}

/// A numeric field of a radial part with symmetry affordances: right-click opens *Unlink for this fin* (or *Relink field*), and
/// once the group has overrides each field shows a link icon. Without a group it is a plain field.
pub fn linked<'a>(p: &Params<'a>, label: &'static str, value: f64, quantity: Quantity, dim: Dim) -> Element<'a, Message> {
    let f = &p.form;
    let field = Field::Dim(dim);
    let Some(link) = p.link.as_ref() else {
        return f.num(label, value, quantity, field);
    };
    let Some(rf) = RadialField::of_dim(dim).filter(|rf| rf.applies_to(&link.group.kind)) else {
        return f.num(label, value, quantity, field);
    };
    let overridden = link.group.is_overridden(link.copy, rf);
    let mut input = f.base(label, value, quantity, field);
    if overridden {
        input = input.state(InputState::Override);
    }
    let input = f.finish(input, field);
    let mut cells: Vec<Element<'a, Message>> = vec![mouse_area(input).on_right_press(Message::FieldMenu(field)).boxed()];
    if link.group.has_overrides() {
        let icon: Element<'a, Message> = if overridden {
            let glyph: Element<'a, Message> = container(silhouette::unlink(ICON_W, |t| t.warn)).width(ICON_W).boxed();
            mouse_area(glyph).on_press(Message::Relink(field)).interaction(mouse::Interaction::Pointer).boxed()
        } else {
            container(silhouette::link(ICON_W, |t| t.accent)).width(ICON_W).boxed()
        };
        cells.push(icon);
    }
    let line: Element<'a, Message> = row(cells).spacing(SPACE_2).align_y(iced::Center).boxed();
    if link.menu != Some(field) {
        return line;
    }
    let (label, message) = if overridden { ("Relink field", Message::Relink(field)) } else { ("Unlink for this fin", Message::Unlink(field)) };
    let action: Element<'a, Message> = ghost_button(label, message);
    let item: Element<'a, Message> = container(action).style(theme::overlay).boxed();
    let menu: Element<'a, Message> = container(item).width(Fill).align_right(Fill).boxed();
    column(vec![line, menu]).spacing(SPACE_2).boxed()
}

/// A text button whose label is built at view time (the library button takes `&str`s that outlive the view).
fn text_button<'a>(label: String, message: Message) -> Element<'a, Message> {
    plain_button(text(label).size(TEXT_BODY)).padding([4.0, SPACE_2]).style(theme::secondary).on_press(message).boxed()
}

/// The tag of a group or of a free part: an outlined mono label with an optional link glyph.
fn tag<'a>(label: String, glyph: Option<Element<'a, Message>>, color: fn(&bowshock_ui::tokens::Tokens) -> iced::Color) -> Element<'a, Message> {
    let label = text(label).font(MONO).size(type_scale::NUM_LABEL.size).style(theme::colored(color));
    let mut cells: Vec<Element<'a, Message>> = Vec::new();
    cells.extend(glyph);
    cells.push(label.boxed());
    container(row(cells).spacing(6).align_y(iced::Center)).padding([2.0, SPACE_2]).style(theme::outlined(color)).boxed()
}

/// The name a part goes by in a sentence: `Fins ×3`, `Fin B`.
fn name_of(r: &RadialPart) -> String {
    if r.count > 1 {
        format!("{} ×{}", r.display_name(), r.count)
    } else {
        r.display_name()
    }
}

/// The symmetry bar of radial part `id`: the `LINKED ×N` tag and actions for a group, `FREE` and *Rejoin group* for one copy,
/// plus pending confirmations. `None` when there is nothing to say.
pub fn bar<'a>(state: &'a State, ctx: &'a Ctx, id: PartId) -> Option<Element<'a, Message>> {
    let rocket = ctx.doc.rocket();
    let r = rocket.radial(id)?;
    // A pod's copies cannot be detached, split or unlinked: the count in the geometry section is all there is to a pod set.
    if r.kind.is_pod() {
        return None;
    }
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    let candidates = rocket.rejoin_candidates(id);
    if r.count > 1 {
        let overrides = r.overrides.len();
        let (label, color): (String, fn(&bowshock_ui::tokens::Tokens) -> iced::Color) =
            if overrides > 0 { (format!("LINKED ×{} · {overrides} OVR", r.count), |t| t.warn) } else { (format!("LINKED ×{}", r.count), |t| t.accent) };
        let glyph = silhouette::link(11.0, color);
        if overrides > 0 {
            // The kit swaps Detach for Relink while this copy has unlinked fields; Detach and Split all are in the header's menu.
            let relink = button("Relink", Weight::Secondary).small().on_press(Message::RelinkAll);
            rows.push(
                row(vec![tag(label, Some(glyph), color), Space::new().width(Fill).boxed(), relink.into()]).spacing(SPACE_2).align_y(iced::Center).boxed(),
            );
        } else {
            rows.push(tag(label, Some(glyph), color));
        }
    } else if r.kind.is_fin() || !candidates.is_empty() {
        let mut rejoin = button("Rejoin group", Weight::Secondary).small();
        rejoin = if candidates.is_empty() { rejoin.disabled("No group of the same kind to rejoin") } else { rejoin.on_press(Message::RejoinStart) };
        rows.push(
            row(vec![rejoin.into(), Space::new().width(Fill).boxed(), tag("FREE".into(), None, |t| t.ink_muted)])
                .spacing(SPACE_2)
                .align_y(iced::Center)
                .boxed(),
        );
    }

    if let Some((part, count)) = state.confirm_count.filter(|(part, _)| *part == id) {
        let _ = part;
        let n = r.overrides.len();
        let note = format!("Changing the count re-spaces the copies and drops {n} per-copy override{}.", if n == 1 { "" } else { "s" });
        rows.push(text(note).size(TEXT_LABEL).style(theme::muted).boxed());
        rows.push(
            row(vec![text_button(format!("Change to {count}"), Message::ConfirmCount), ghost_button("Cancel", Message::CancelCount)]).spacing(SPACE_2).boxed(),
        );
    }

    if state.rejoin_picking == Some(id) && ctx.symmetry.rejoin.is_none_or(|j| j.part != id) {
        rows.push(text("Rejoin which group?").size(TEXT_LABEL).style(theme::muted).boxed());
        let mut choices: Vec<Element<'a, Message>> =
            candidates.iter().filter_map(|g| rocket.radial(*g)).map(|g| text_button(name_of(g), Message::RejoinWith(g.id))).collect();
        choices.push(ghost_button("Cancel", Message::RejoinCancel));
        rows.push(row(choices).spacing(SPACE_2).wrap().boxed());
    }

    if let Some(join) = ctx.symmetry.rejoin.filter(|j| j.part == id) {
        if let Some(group) = rocket.radial(join.group) {
            rows.push(text(format!("Rejoin {} to {}: whose settings win?", name_of(r), name_of(group))).size(TEXT_LABEL).style(theme::muted).boxed());
            rows.push(
                row(vec![
                    text_button("Group's".into(), Message::RejoinChoose(Winner::Group)),
                    text_button(format!("{}'s", r.display_name()), Message::RejoinChoose(Winner::Part)),
                    ghost_button("Cancel", Message::RejoinCancel),
                ])
                .spacing(SPACE_2)
                .boxed(),
            );
        }
    }

    if rows.is_empty() {
        return None;
    }
    Some(container(column(rows).spacing(SPACE_2)).padding([SPACE_2 - 2.0, SPACE_3]).width(Fill).boxed())
}
