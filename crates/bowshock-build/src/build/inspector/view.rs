//! The inspector pane: header, sections and overflow menu.

use super::form::{choose, Form};
use super::part::Params;
use super::update::instance_name;
use super::{assembly, multi, part, reveal, rocket_view, separation, silhouette, symmetry, Message, State, HEADER_H, RENAME_ID};
use bowshock_app_core::{Ctx, Selection};
use bowshock_model::{FinPlanform, NoseShape, PartId, PartRef, Rocket};
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{text as type_scale, SPACE_2, SPACE_3};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::Mark;
use iced::widget::{column, container, mouse_area, row, scrollable, stack, text, text_input, Space};
use iced::{mouse, Element, Fill, Length, Widget};
use std::mem::discriminant;

/// Width of the sub-type select in the header.
const SUBTYPE_W: f32 = 118.0;

impl State {
    /// The inspector pane.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let selection = match ctx.selection {
            Selection::Part(id) if rocket.kind_of(id).is_none() => Selection::None,
            other => other,
        };
        let (header, sections, bar) = match selection {
            Selection::Part(id) if ctx.selected_instance().is_some() => {
                let instance = ctx.selected_instance().unwrap_or_default();
                (self.instance_header(ctx, id, instance), assembly::instance_sections(ctx, instance), None)
            }
            Selection::Part(id) if ctx.peeked().is_some() || (!ctx.is_multi() && ctx.is_member(id)) => {
                (self.part_header(ctx, id), assembly::member_sections(ctx, id), None)
            }
            Selection::Part(_) if ctx.is_multi() && ctx.selection_has_member() => {
                let ids = ctx.selected_parts();
                (self.simple_header(format!("{} parts", ids.len()), None), assembly::mixed_sections(ctx), None)
            }
            Selection::Part(_) if ctx.is_multi() => {
                let (header, sections) = multi::view(ctx, self, self.menu == Some(selection));
                (header, sections, None)
            }
            Selection::Part(id) => self.part_view(ctx, id),
            Selection::Separation(n) => match separation::view(ctx, n) {
                Some((title, station, sections)) => (self.simple_header(title, Some(station)), sections, None),
                None => self.rocket_view(ctx),
            },
            Selection::None => self.rocket_view(ctx),
        };
        let mut cells: Vec<Element<'a, Message>> = vec![header, rule()];
        if let Some(bar) = bar {
            cells.push(bar);
            cells.push(rule());
        }
        cells.push(scrollable(column(sections)).id(reveal::SCROLL_ID).direction(theme::thin_scrollbar()).style(theme::scroll).width(Fill).height(Fill).boxed());
        let body = column(cells);
        let panel = container(body).width(Fill).height(Fill).style(theme::panel);

        match (&self.menu, selection) {
            (Some(Selection::None), Selection::None) => menu_overlay(panel.boxed(), vec![menu_item("Scale rocket…", Message::ScaleRocket)]),
            (Some(open), now) if *open == now && matches!(now, Selection::Part(_)) => {
                let can_copy =
                    matches!(now, Selection::Part(id) if rocket.part(id).is_none_or(|p| !matches!(p.kind, bowshock_model::PartKind::NoseCone { .. })));
                let mut items: Vec<Element<'a, Message>> = Vec::new();
                // A linked group's Detach and Split all live here, not in a bar of their own.
                if let Selection::Part(id) = now {
                    let group = rocket.radial(id).filter(|r| r.count > 1 && !r.kind.is_pod() && !ctx.is_multi());
                    if let Some(r) = group {
                        if r.overridden_fields(ctx.symmetry.copy_in(rocket, id)).is_empty() {
                            items.push(menu_item("Detach this copy", Message::Detach));
                        }
                        items.push(menu_item("Split all", Message::SplitAll));
                    }
                }
                if can_copy && !ctx.is_multi() {
                    items.push(menu_item("Duplicate", Message::Duplicate));
                }
                if bowshock_app_core::cutouts::any_cutout(rocket, &ctx.selected_parts()) {
                    items.push(menu_item("Print cutouts…", Message::PrintCutouts));
                }
                items.push(menu_item("Delete", Message::Delete));
                menu_overlay(panel.boxed(), items)
            }
            _ => panel.boxed(),
        }
    }

    fn simple_header<'a>(&'a self, title: String, tag: Option<String>) -> Element<'a, Message> {
        let mut cells: Vec<Element<'a, Message>> = vec![title_text(title).boxed(), Space::new().width(Fill).boxed()];
        if let Some(tag) = tag {
            cells.push(text(tag).font(MONO).size(12.5).style(theme::muted).boxed());
        }
        container(row(cells).align_y(iced::Center)).padding([0.0, SPACE_3]).height(HEADER_H).center_y(HEADER_H).boxed()
    }

    /// The Rocket inspector: header and sections.
    fn rocket_view<'a>(&'a self, ctx: &'a Ctx) -> (Element<'a, Message>, Vec<Element<'a, Message>>, Option<Element<'a, Message>>) {
        let (title, sections) = rocket_view::view(ctx, self);
        // Read only: the top bar's title is the one place the rocket is renamed.
        let title: Element<'a, Message> = title_text(title).wrapping(text::Wrapping::None).boxed();
        let more: Element<'a, Message> = more_button(Message::MenuOpen(self.menu != Some(Selection::None)));
        let header = container(
            row![
                silhouette::rocket_silhouette(ctx.doc.rocket()),
                title,
                Space::new().width(Fill),
                text("ROCKET").font(MONO).size(10.5).style(theme::faint),
                more
            ]
            .spacing(SPACE_2)
            .align_y(iced::Center),
        )
        .padding([0.0, SPACE_3])
        .height(HEADER_H)
        .center_y(HEADER_H)
        .boxed();
        (header, sections, None)
    }

    /// The header of an assembly instance: its silhouettes, the definition's name (inline rename) and `ASSEMBLY`.
    fn instance_header<'a>(&'a self, ctx: &'a Ctx, id: PartId, instance: bowshock_model::InstanceId) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let name: Element<'a, Message> = match &self.renaming {
            Some((Selection::Part(p), buffer)) if *p == id => self.rename_field(buffer),
            _ => {
                let title = instance_name(ctx, instance).unwrap_or_else(|| "Assembly".to_string());
                let name = rename_title(title_text(title).boxed());
                row![name, pencil()].spacing(2).align_y(iced::Center).boxed()
            }
        };
        let renaming = matches!(&self.renaming, Some((Selection::Part(p), _)) if *p == id);
        let mut cells: Vec<Element<'a, Message>> = vec![assembly::silhouettes(rocket, &rocket.members(instance)), name];
        if !renaming {
            cells.push(Space::new().width(Fill).boxed());
            cells.push(text("ASSEMBLY").font(MONO).size(10.5).style(theme::faint).boxed());
        }
        header_bar(cells)
    }

    fn rename_field<'a>(&'a self, buffer: &'a str) -> Element<'a, Message> {
        text_input("Name", buffer)
            .id(RENAME_ID)
            .on_input(Message::RenameInput)
            .on_submit(Message::RenameCommit)
            .size(type_scale::UI_TITLE.size)
            .font(SANS_SEMIBOLD)
            .padding([2.0, SPACE_2])
            .style(theme::input)
            .width(Length::Fill)
            .boxed()
    }

    /// The header, sections and symmetry bar of the selected part.
    fn part_view<'a>(&'a self, ctx: &'a Ctx, id: PartId) -> (Element<'a, Message>, Vec<Element<'a, Message>>, Option<Element<'a, Message>>) {
        let rocket = ctx.doc.rocket();
        let flight = match rocket.kind_of(id) {
            Some(PartRef::Radial(r)) if r.kind.is_fin() => self.flight_for(ctx),
            Some(PartRef::Internal(p)) if p.kind.is_motor_mount() => self.flight_for(ctx),
            Some(PartRef::Internal(p))
                if matches!(
                    p.kind,
                    bowshock_model::InternalKind::Parachute { .. }
                        | bowshock_model::InternalKind::Streamer { .. }
                        | bowshock_model::InternalKind::EjectionCharge { .. }
                ) =>
            {
                self.flight_for(ctx)
            }
            _ => None,
        };
        let limit = self.limit.filter(|(part, ..)| *part == id).map(|(_, dim, why)| (dim, why));
        let link = symmetry::Link::of(self, ctx, rocket, id);
        let copy = ctx.symmetry.copy_in(rocket, id);
        let params = Params { form: Form { ctx, limit, first: part::first_field(rocket, id) }, state: self, rocket, id, flight, link, copy };
        let mut sections = part::view(&params);
        sections.splice(0..0, crate::build::inspector::start_size::view(ctx, Message::StartSize));
        let bar = symmetry::bar(self, ctx, id);
        (self.part_header(ctx, id), sections, bar)
    }

    /// The flight the health chips judge against (the one the physics cache holds for this revision).
    fn flight_for(&self, ctx: &Ctx) -> Option<std::rc::Rc<bowshock_app_core::health::Flight>> {
        ctx.physics.flight()
    }

    fn part_header<'a>(&'a self, ctx: &'a Ctx, id: PartId) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        if rocket.kind_of(id).is_none() {
            return self.simple_header("Rocket".into(), None);
        }
        let name: Element<'a, Message> = match &self.renaming {
            Some((Selection::Part(p), buffer)) if *p == id => self.rename_field(buffer),
            _ => {
                let mut cells: Vec<Element<'a, Message>> = vec![rename_title(title_text(rocket.part_label(id).unwrap_or_default()).boxed())];
                if let Some(r) = rocket.radial(id).filter(|r| r.count > 1 && !r.kind.is_pod()) {
                    // A group that lost a copy names the letters it has left (`Fin set ×2 · A, C`); else the copy on show.
                    let left = crate::build::lanes::remaining_copies(r);
                    let label = match left.trim().strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
                        Some(letters) => format!(" ×{} · {letters}", r.count),
                        None => format!(" · {}", bowshock_model::instance_letter(r.copy_index(ctx.symmetry.copy_in(rocket, id)))),
                    };
                    let tag = title_text(label);
                    let tag = mouse_area(tag).on_press(Message::NextInstance).interaction(mouse::Interaction::Pointer).boxed();
                    cells.push(bowshock_ui::widgets::tip::hover(tag, "The copy shown here, and in the viewport's handles. Click for the next one."));
                }
                row![row(cells).align_y(iced::Center), pencil()].spacing(2).align_y(iced::Center).boxed()
            }
        };
        let renaming = matches!(&self.renaming, Some((Selection::Part(p), _)) if *p == id);
        let mut cells: Vec<Element<'a, Message>> = vec![silhouette::silhouette(rocket, id), name];
        if !renaming {
            cells.push(Space::new().width(Fill).boxed());
        }
        if let Some(subtype) = subtype(rocket, id) {
            cells.push(container(subtype).width(SUBTYPE_W).boxed());
        }
        cells.push(more_button(Message::MenuOpen(self.menu != Some(Selection::Part(id)))));
        header_bar(cells)
    }
}

/// The header's sub-type select: a nose's shape family, a fin's planform, a mass component's role.
fn subtype<'a>(rocket: &Rocket, id: PartId) -> Option<Element<'a, Message>> {
    match rocket.kind_of(id)? {
        PartRef::Axial(p) => match p.kind {
            bowshock_model::PartKind::NoseCone { shape, .. } => {
                let options: Vec<(NoseShape, String)> = NoseShape::LIST.iter().map(|s| (*s, s.name().to_string())).collect();
                let current = NoseShape::LIST.iter().find(|s| discriminant(*s) == discriminant(&shape)).copied().unwrap_or(shape);
                Some(choose(options, &current, Message::NoseShape))
            }
            _ => None,
        },
        PartRef::Radial(r) => {
            let planform = r.kind.fin_planform()?;
            let options: Vec<(FinPlanform, String)> = FinPlanform::ALL.iter().map(|p| (*p, p.name().to_string())).collect();
            Some(choose(options, &planform, Message::Planform))
        }
        PartRef::Internal(p) => match p.kind {
            bowshock_model::InternalKind::MassComponent { role, .. } => Some(choose(part::role_options(), &role, Message::Role)),
            _ => None,
        },
    }
}

/// The title text as a click target: one click starts the inline rename (the text cursor says it is editable).
fn rename_title<'a>(name: Element<'a, Message>) -> Element<'a, Message> {
    mouse_area(name).on_press(Message::StartRename).interaction(mouse::Interaction::Text).boxed()
}

/// The pencil beside a title: the visible way to start the rename.
fn pencil<'a>() -> Element<'a, Message> {
    let button = icon_button(Mark::Pencil, "Rename").shortcut("F2").on_press(Message::StartRename).width(24);
    container(Element::from(button)).id(iced::widget::Id::new("inspector-pencil")).boxed()
}

/// The header's `…` button (drive target `#inspector-more`).
pub(super) fn more_button<'a>(on_press: Message) -> Element<'a, Message> {
    container(Element::from(icon_button(Mark::Ellipsis, "More").on_press(on_press))).id(iced::widget::Id::new("inspector-more")).boxed()
}

/// One entry of the overflow menu.
fn menu_item<'a>(label: &'static str, on_press: Message) -> Element<'a, Message> {
    button(label, Weight::Ghost).width(Fill).on_press(on_press).into()
}

/// `panel` with the overflow menu `items` dropped from the header's `…` button; a click outside closes it.
fn menu_overlay<'a>(panel: Element<'a, Message>, items: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    let backdrop = mouse_area(Space::new().width(Fill).height(Fill)).interaction(iced::mouse::Interaction::Idle).on_press(Message::MenuOpen(false));
    let menu = container(container(column(items).width(150)).style(theme::overlay))
        .padding(iced::Padding { top: HEADER_H - 6.0, right: SPACE_2, bottom: 0.0, left: 0.0 })
        .align_right(Fill);
    stack![panel, backdrop, menu].boxed()
}

/// A header title: the semibold ink text of a part, assembly or rocket name.
fn title_text<'a>(title: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(title).font(SANS_SEMIBOLD).size(type_scale::UI_TITLE.size).style(theme::ink)
}

/// The header row of a part or assembly: `cells` spaced and centred in the fixed header height.
fn header_bar<'a>(cells: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_2 + 2.0]).height(HEADER_H).center_y(HEADER_H).boxed()
}
