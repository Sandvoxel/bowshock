//! Build-domain message routing: Build panes, Viewport, Lanes, PartsBin, Inspector, Copy/Paste/Group/Scale/PartMenu, Undo/Redo.

use bowshock_model::PartId;
use iced::Task;

use super::lift;
use crate::app::{overlay, part_menu, scale, App, Message, Mode, Selection};
use bowshock_build::build::inspector::{self, ground_tests};
use bowshock_build::build::BuildCtx;
use bowshock_build::viewport;
use bowshock_build::{assembly, drag};
use bowshock_chrome::chrome;

impl App {
    #[allow(clippy::result_large_err)]
    pub(super) fn route_build(&mut self, message: Message) -> Result<Task<Message>, Message> {
        let ctx = &mut self.ctx;
        let carry = &mut self.drag;
        match message {
            Message::Resized(e) => self.layout.resize(e),
            // Parts are only deleted where they are shown and selected for editing: the Build screen.
            Message::Delete if ctx.mode == Mode::Build => match ctx.selected_instance() {
                Some(instance) if !carry.active() => {
                    assembly::delete_instance(&mut BuildCtx::new(ctx, carry), instance);
                }
                _ => drag::delete_selection(&mut BuildCtx::new(ctx, carry)),
            },
            Message::Copy if ctx.mode == Mode::Build => assembly::copy_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Paste if ctx.mode == Mode::Build => assembly::paste_clipboard(&mut BuildCtx::new(ctx, carry)),
            Message::Copy | Message::Paste => {}
            Message::Group if ctx.mode == Mode::Build => assembly::group_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Ungroup if ctx.mode == Mode::Build => assembly::ungroup_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Group | Message::Ungroup => {}
            Message::Undo => {
                let shift = ctx.doc.undo_shift();
                if let Some(label) = ctx.doc.undo() {
                    self.viewport.shift_axis(-shift);
                    ctx.notify_edit(format!("Undid {}", label.to_lowercase()));
                    self.ground_tests.sync(ctx.doc.rocket());
                }
            }
            Message::Redo => {
                let shift = ctx.doc.redo_shift();
                if let Some(label) = ctx.doc.redo() {
                    self.viewport.shift_axis(shift);
                    ctx.notify_edit(format!("Redid {}", label.to_lowercase()));
                    self.ground_tests.sync(ctx.doc.rocket());
                }
            }
            Message::OpenPartMenu(part) => {
                // The stand-in host of an assembly document has no menu: nothing can be done to it.
                if ctx.mode == Mode::Build && ctx.doc.rocket().stand_in() != Some(part) {
                    self.part_menu = ctx.cursor.map(|at| overlay::PartMenuOpen { part, at });
                }
            }
            Message::Scale(m) => return Ok(scale::update(ctx, &mut self.scale, m)),
            Message::PartMenu(action) => {
                let Some(open) = self.part_menu.take() else { return Ok(Task::none()) };
                let tasks: Vec<Task<Message>> = part_menu::messages(ctx, open.part, action).into_iter().map(|m| self.update(m)).collect();
                return Ok(Task::batch(tasks));
            }
            Message::Rename => {
                let part_selected = ctx.mode == Mode::Build && matches!(ctx.selection, Selection::Part(_));
                let message = if part_selected { Message::Inspector(inspector::Message::StartRename) } else { Message::Chrome(chrome::Message::BeginRename) };
                return Ok(self.update(message));
            }
            Message::PartsBin(m) => return Ok(self.parts_bin.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin))),
            Message::Viewport(viewport::Message::ToggleSidePanes) if ctx.mode == Mode::Build && !ctx.doc.dragging() => {
                self.layout.toggle_sides();
                carry.over_bin = false;
                carry.over_shelf = false;
                carry.bin_bounds = None;
                carry.shelf_bounds = None;
            }
            Message::Viewport(m) => return Ok(self.viewport.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::Viewport))),
            Message::Lanes(m) => return Ok(self.lanes.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::Lanes))),
            Message::Inspector(m) => {
                // A committed edit (not every tick of a scrub) flashes the part it changed.
                let (scrub, commit) = (matches!(m, inspector::Message::Edit(_, _, true)), matches!(m, inspector::Message::Edit(_, _, false)));
                let revision = ctx.doc.revision();
                let task = self.inspector.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::Inspector));
                if commit || (!scrub && ctx.doc.revision() != revision) {
                    if let Some(id) = ctx.selection.part() {
                        ctx.flash_part(id);
                    }
                }
                return Ok(task);
            }
            Message::GroundTests(m) => {
                if matches!(m, ground_tests::Message::Show | ground_tests::Message::Reveal(_)) {
                    if ctx.doc.rocket().charge_parts().is_empty() {
                        log::info!(target: "bowshock::ui", "ground_tests blocked: no ejection charges on rocket");
                        return Ok(Task::none());
                    }
                    // The window takes the screen: a part in hand goes back first.
                    drag::cancel(&mut BuildCtx::new(ctx, carry));
                }
                return Ok(self.ground_tests.update(m, ctx).map(lift(Message::GroundTests)));
            }
            other => return Err(other),
        }
        Ok(Task::none())
    }
}

/// The app message a Build pane's message stands for.
pub(in crate::app) fn build_message(m: bowshock_build::build::Message) -> Message {
    use bowshock_build::build::Message as Build;
    match m {
        Build::PartsBin(m) => Message::PartsBin(m),
        Build::Viewport(m) => Message::Viewport(m),
        Build::Lanes(m) => Message::Lanes(m),
        Build::Inspector(m) => Message::Inspector(m),
        Build::Resized(e) => Message::Resized(e),
    }
}

/// Every part id in `rocket`: axial parts first, then radial, then internal.
pub(in crate::app) fn part_ids(rocket: &bowshock_model::Rocket) -> Vec<PartId> {
    rocket.parts().iter().map(|p| p.id).chain(rocket.radials().iter().map(|p| p.id)).chain(rocket.internals().iter().map(|p| p.id)).collect()
}
