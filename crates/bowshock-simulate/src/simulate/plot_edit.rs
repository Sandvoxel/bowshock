//! Editing the plots' layout and saved views through the document, and the source picker's opening.

use iced::{Point, Rectangle, Task};

use bowshock_app_core::{Action, Ctx};
use bowshock_model::{PlotLayout, PlotView as SavedView};
use bowshock_ui::widgets::plot::PanelAction;

use super::layout::{self, Preset};
use super::picker::{self, Mode, Picker};
use super::{LayoutEdit, Message, State};

/// `layout` as the plots draw it: sources this version does not know, or that cannot share their plot's axis, are left out.
pub(super) fn repaired(layout: &PlotLayout) -> PlotLayout {
    let mut layout = layout.clone();
    layout::repair(&mut layout);
    layout
}

impl State {
    /// Takes `layout` as the plots' layout (undo, redo): the picker, whose panel may be gone, closes.
    pub(super) fn adopt_layout(&mut self, layout: &PlotLayout) {
        self.stored_layout = layout.clone();
        self.layout = repaired(layout);
        self.picker = None;
        self.rebuild();
    }

    /// Applies `edit` to the plots' layout as one undo step. A refused edit says why in the status strip and changes nothing.
    pub(super) fn edit_layout(&mut self, edit: LayoutEdit, ctx: &mut Ctx) {
        let mut next = self.layout.clone();
        let (label, outcome): (&str, Result<(), String>) = match edit {
            LayoutEdit::Preset(Preset::Custom) if Preset::of(&next) == Preset::Custom => ("Set plots", Ok(())),
            LayoutEdit::Preset(preset) => {
                next = PlotLayout { x: next.x, x_key: next.x_key.clone(), ..preset.layout() };
                ("Set plots", Ok(()))
            }
            LayoutEdit::X(x) => {
                next.x = x;
                next.x_key = None;
                ("Plot against", Ok(()))
            }
            LayoutEdit::XKey(key) => {
                next.x_key = Some(key.to_string());
                ("Set plot x axis", Ok(()))
            }
            LayoutEdit::AddPanel => ("Add plot", if layout::add_panel(&mut next) { Ok(()) } else { Err("The plots hold at most 8 panels".to_string()) }),
            LayoutEdit::RemovePanel(i) => {
                ("Remove plot", if layout::remove_panel(&mut next, i) { Ok(()) } else { Err("The last plot cannot be removed".to_string()) })
            }
            LayoutEdit::Move(i, up) => {
                ("Move plot", if layout::move_panel(&mut next, i, up) { Ok(()) } else { Err("The plot is already at the end".to_string()) })
            }
            LayoutEdit::SetPrimary(i, key) => {
                layout::set_primary(&mut next, i, key);
                ("Change plot source", Ok(()))
            }
            LayoutEdit::ToggleSource(i, key, side) => ("Edit plot sources", layout::toggle_source(&mut next, i, key, side, ctx.settings.units)),
        };
        self.picker = None;
        if let Err(reason) = outcome {
            ctx.notify(reason);
            return;
        }
        layout::repair(&mut next);
        self.commit_layout(next, label, ctx);
    }

    /// Writes `next` to the document as the plots' layout (one undo step `label`) unless it is the current one, and adopts what the
    /// document kept.
    pub(super) fn commit_layout(&mut self, next: PlotLayout, label: &str, ctx: &mut Ctx) {
        if next == self.layout {
            return;
        }
        let before = ctx.doc.revision();
        ctx.doc.edit(label, |rocket| rocket.set_plot_layout(next));
        self.own_edits += ctx.doc.revision() - before;
        let kept = ctx.doc.rocket().plot_layout().clone();
        self.adopt_layout(&kept);
    }

    /// Writes the saved plot views to the document as one undo step `label`.
    pub(super) fn commit_views(&mut self, views: Vec<SavedView>, label: &str, ctx: &mut Ctx) {
        if views.as_slice() == ctx.doc.rocket().plot_views() {
            return;
        }
        let before = ctx.doc.revision();
        ctx.doc.edit(label, |rocket| rocket.set_plot_views(views));
        self.own_edits += ctx.doc.revision() - before;
    }

    /// The saved view showing the current plots, if one does.
    pub(super) fn current_view<'a>(&self, ctx: &'a Ctx) -> Option<(usize, &'a SavedView)> {
        ctx.doc.rocket().plot_views().iter().enumerate().find(|(_, v)| repaired(&v.layout) == self.layout)
    }

    /// A click on an editable panel's chrome: the title and `+ series` open the source picker at the chip, the rest edit the layout.
    pub(super) fn panel_action(&mut self, panel: usize, action: PanelAction, chip: Rectangle, ctx: &mut Ctx) -> Task<Action<Message>> {
        let mode = match action {
            PanelAction::Pick => Mode::Primary,
            PanelAction::AddSeries => Mode::Add,
            PanelAction::AddRight => Mode::AddRight,
            PanelAction::MoveUp => {
                self.edit_layout(LayoutEdit::Move(panel, true), ctx);
                return Task::none();
            }
            PanelAction::MoveDown => {
                self.edit_layout(LayoutEdit::Move(panel, false), ctx);
                return Task::none();
            }
            PanelAction::Remove => {
                self.edit_layout(LayoutEdit::RemovePanel(panel), ctx);
                return Task::none();
            }
        };
        self.picker = Some(Picker { panel, mode, at: Point::new(chip.x, chip.y + chip.height + 6.0), query: String::new() });
        iced::widget::operation::focus(picker::SEARCH_ID)
    }

    /// Closes the source picker if it is open (Esc). Whether there was one to close.
    pub fn dismiss_picker(&mut self) -> bool {
        self.picker.take().is_some()
    }
}
