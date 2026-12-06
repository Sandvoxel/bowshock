//! The Build screen: a `pane_grid` of the parts bin on the left, the viewport, Station Lanes (an upright column beside it, like the
//! rocket) and the inspector on the right. This module only composes; each pane is its own module with its own state and messages
//! ([`parts_bin`], [`crate::viewport`], [`lanes`], [`inspector`]).

pub mod fin_trace;
pub mod inspector;
pub mod lanes;
pub mod parts_bin;
pub mod rail;
pub mod recovery;

use iced::widget::pane_grid::{self, Axis, Configuration, PaneGrid};
use iced::widget::{container, row};
use iced::{Element, Fill, Widget};

use crate::drag::Drags;
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{BIN_W, RAIL_W, RIGHT_PANEL_W};
use crate::viewport;

/// What the Build screen's code changes: the app's shared context and the carry state ([`Drags`]), which only this screen reads.
/// It derefs to the context, so `ctx.doc` and `ctx.drag` both read as fields; where the borrow checker needs the two apart, name
/// `ctx.core.doc`.
pub struct BuildCtx<'a> {
    /// The shared context.
    pub core: &'a mut Ctx,
    /// The parts in hand.
    pub drag: &'a mut Drags,
}

impl<'a> BuildCtx<'a> {
    /// The context and the carry state together.
    pub fn new(core: &'a mut Ctx, drag: &'a mut Drags) -> Self {
        BuildCtx { core, drag }
    }

    /// The same context and carry state, to read.
    pub fn view(&self) -> BuildRef<'_> {
        BuildRef { core: self.core, drag: self.drag }
    }
}

impl std::ops::Deref for BuildCtx<'_> {
    type Target = Ctx;

    fn deref(&self) -> &Ctx {
        self.core
    }
}

impl std::ops::DerefMut for BuildCtx<'_> {
    fn deref_mut(&mut self) -> &mut Ctx {
        self.core
    }
}

/// The context and the carry state as the Build screen's views read them (a view has `&self`, so it cannot hold a [`BuildCtx`]).
#[derive(Clone, Copy)]
pub struct BuildRef<'a> {
    /// The shared context.
    pub core: &'a Ctx,
    /// The parts in hand.
    pub drag: &'a Drags,
}

impl std::ops::Deref for BuildRef<'_> {
    type Target = Ctx;

    fn deref(&self) -> &Ctx {
        self.core
    }
}

/// A message of one of the Build screen's panes (or of its dividers), as [`view`] emits it; the app maps each to its own message.
#[derive(Debug, Clone)]
pub enum Message {
    /// The parts bin's.
    PartsBin(parts_bin::Message),
    /// The viewport's.
    Viewport(viewport::Message),
    /// Station Lanes'.
    Lanes(lanes::Message),
    /// The inspector's.
    Inspector(inspector::Message),
    /// A divider was dragged.
    Resized(pane_grid::ResizeEvent),
}

/// The panes of the Build screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Rail and parts list.
    PartsBin,
    /// The 3D viewport.
    Viewport,
    /// Station Lanes.
    Lanes,
    /// The inspector.
    Inspector,
}

/// The pane arrangement and its dividers.
pub struct Layout {
    panes: pane_grid::State<Pane>,
    sides_hidden: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout {
    /// The kit's proportions for a 1280×800 window.
    pub fn new() -> Self {
        let width = 1280.0;
        let bin = (RAIL_W + BIN_W) / width;
        let inspector = RIGHT_PANEL_W / (width * (1.0 - bin));
        let centre = width * (1.0 - bin) - RIGHT_PANEL_W;
        let layout = Configuration::Split {
            axis: Axis::Vertical,
            ratio: bin,
            a: Box::new(Configuration::Pane(Pane::PartsBin)),
            b: Box::new(Configuration::Split {
                axis: Axis::Vertical,
                ratio: 1.0 - inspector,
                a: Box::new(Configuration::Split {
                    axis: Axis::Vertical,
                    ratio: 1.0 - lanes::DEFAULT_W / centre,
                    a: Box::new(Configuration::Pane(Pane::Viewport)),
                    b: Box::new(Configuration::Pane(Pane::Lanes)),
                }),
                b: Box::new(Configuration::Pane(Pane::Inspector)),
            }),
        };
        Layout { panes: pane_grid::State::with_configuration(layout), sides_hidden: false }
    }

    /// Applies a divider drag.
    pub fn resize(&mut self, event: pane_grid::ResizeEvent) {
        self.panes.resize(event.split, event.ratio);
    }

    /// Tab: hides (or brings back) the parts bin and the inspector, leaving the viewport and lanes the whole screen (the lanes stay
    /// on show).
    pub fn toggle_sides(&mut self) {
        self.sides_hidden = !self.sides_hidden;
    }

    /// Whether the side columns are folded away.
    #[cfg(any(test, feature = "test-support"))]
    pub fn sides_hidden(&self) -> bool {
        self.sides_hidden
    }
}

/// The Build screen.
pub fn view<'a>(
    layout: &'a Layout,
    parts_bin: &'a parts_bin::State,
    viewport: &'a viewport::View,
    lanes: &'a lanes::State,
    inspector: &'a inspector::State,
    ctx: BuildRef<'a>,
) -> Element<'a, Message> {
    // Tab: the parts bin and the inspector fold away and the viewport and the lanes fill the window.
    if layout.sides_hidden {
        return row![
            container(viewport.view(ctx).map(Message::Viewport)).width(Fill).height(Fill),
            container(lanes.view(ctx).map(Message::Lanes)).width(lanes::DEFAULT_W).height(Fill),
        ]
        .boxed();
    }
    PaneGrid::new(&layout.panes, |_, pane, _| {
        pane_grid::Content::new(match pane {
            Pane::PartsBin => parts_bin.view(ctx).map(Message::PartsBin).boxed(),
            Pane::Viewport => viewport.view(ctx).map(Message::Viewport).boxed(),
            Pane::Lanes => lanes.view(ctx).map(Message::Lanes).boxed(),
            Pane::Inspector => inspector.view(ctx.core).map(Message::Inspector).boxed(),
        })
    })
    .min_size(120)
    .on_resize(6, Message::Resized)
    .style(theme::panes)
    .boxed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_toggles_the_side_columns() {
        let mut layout = Layout::new();
        assert!(!layout.sides_hidden);
        layout.toggle_sides();
        assert!(layout.sides_hidden);
        layout.toggle_sides();
        assert!(!layout.sides_hidden);
    }
}
