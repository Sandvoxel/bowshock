//! The screen's layout: the switcher, the centre views, the presets row and the saved views.

use iced::widget::{column, container, row, stack, text, Space};
use iced::{Element, Fill, Widget};

use bowshock_app_core::Ctx;
use bowshock_model::PlotX;
use bowshock_ui::theme;
use bowshock_ui::tokens::{BIN_W, RAIL_W, RIGHT_PANEL_W, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::button::{button as push, icon_button, Weight};
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::glyph::{Mark, Tone};
use bowshock_ui::widgets::plot::{zoom_crumbs, PlotView, Readout};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};

use super::flight::Flight;
use super::layout::Preset;
use super::replay_link::replayed;
use super::{left, map, plots, results, table, CentreView, LayoutEdit, Message, State};

/// The widget id of the saved-view name field.
pub(super) const VIEW_NAME_ID: &str = "plot-view-name";

/// A saved plot view in the views menu: its index and name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ViewChoice(usize, String);

impl std::fmt::Display for ViewChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}

/// What the plots are drawn against, in the menu of the presets row: one of the common axes, the source chosen with `Other…`
/// (shown while it is in use), or `Other…` itself.
#[derive(Debug, Clone, PartialEq, Eq)]
enum XChoice {
    Axis(PlotX),
    Source(&'static str),
    Other,
}

impl std::fmt::Display for XChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            XChoice::Axis(x) => f.write_str(plots::x_label(*x)),
            XChoice::Source(label) => f.write_str(label),
            XChoice::Other => f.write_str("Other\u{2026}"),
        }
    }
}

impl State {
    /// The screen: flights and conditions | the view switcher and the big view | the summary. The key numbers strip over the
    /// centre shows only while the summary is hidden: with it open, the summary is where each number is.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        iced::widget::responsive(move |size| self.panes(ctx, size.width < 1200.0)).width(Fill).height(Fill).boxed()
    }

    fn panes<'a>(&'a self, ctx: &'a Ctx, compact: bool) -> Element<'a, Message> {
        let summary_open = self.summary_open && (!compact || !self.flights_open || self.compact_summary);
        let flights_open = self.flights_open && (!compact || !summary_open);
        let left: Option<Element<'_, Message>> = if flights_open {
            Some(container(left::view(self, ctx)).width(RAIL_W + BIN_W).height(Fill).style(theme::panel).boxed())
        } else if !compact {
            let show: Element<'_, Message> =
                icon_button(Mark::ChevronRight, "Show flights and conditions").on_press(Message::FlightsOpen(true)).width(24).into();
            Some(container(show).width(28).height(Fill).padding([SPACE_2, 2.0]).style(theme::panel).boxed())
        } else {
            None
        };
        let mut over: Vec<Element<'a, Message>> = Vec::new();
        if !summary_open {
            over.push(results::key_strip(self, ctx));
        }
        over.push(self.switcher(ctx, summary_open, compact));
        if self.shown.compare {
            let status = self.comparison_status(ctx);
            let label = self.reference_flight().map_or_else(|| format!("{status} · No reference yet"), |f| format!("{status} · Reference: {}", f.name));
            over.push(container(text(label).size(TEXT_LABEL).style(theme::muted)).padding([0.0, SPACE_3]).boxed());
        } else if self.solo_run && self.ticked() >= 2 {
            let hint = text("Showing one flight · comparison ticks kept").size(TEXT_LABEL).style(theme::muted);
            let restore: Element<'a, Message> = push("Return to comparison", Weight::Ghost).on_press(Message::RestoreComparison).into();
            over.push(container(row![hint, restore].spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3]).boxed());
        }
        over.push(self.centre_view(ctx));
        let centre = container(column(over).height(Fill)).width(Fill).height(Fill).style(bowshock_ui::widgets::plot::surface).boxed();
        let right: Option<Element<'_, Message>> = if summary_open {
            Some(container(results::view(self, ctx)).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed())
        } else if !compact {
            let show: Element<'_, Message> = icon_button(Mark::ChevronLeft, "Show summary").on_press(Message::SummaryOpen(true)).width(24).into();
            Some(container(show).width(28).height(Fill).padding([SPACE_2, 2.0]).style(theme::panel).boxed())
        } else {
            None
        };
        let screen = row(left.into_iter().chain([centre]).chain(right)).height(Fill);
        screen.boxed()
    }

    /// `Plots | Map | 3D | Table`: which view fills the centre, and at the right whether what it shows is out of date.
    fn switcher<'a>(&'a self, ctx: &'a Ctx, summary_open: bool, compact: bool) -> Element<'a, Message> {
        let options = [(CentreView::Plots, "Plots"), (CentreView::Map, "Map"), (CentreView::ThreeD, "3D"), (CentreView::Table, "Table")];
        let views = segmented_dense(&options, self.view, Message::View, Dense { height: 24.0, pad: 6.0, size: 12.0 }, false);
        let mut items: Vec<Element<'a, Message>> = vec![views, Space::new().width(Fill).boxed()];
        // With the summary open its head says it (and the row of the flight); the note is for the centre alone.
        if !summary_open && !self.shown.compare {
            items.extend(self.stale_note(ctx));
        }
        if compact {
            let label = if summary_open { "Show flights" } else { "Show summary" };
            items.push(push(label, Weight::Secondary).small().on_press(Message::CompactFlights(summary_open)).into());
        }
        container(row(items).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).boxed()
    }

    /// The big centre view the switcher chose. Nothing is drawn before the selected flight has run (the map included: its
    /// wind arrow and field ring say nothing a run has not made).
    fn centre_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if self.view == CentreView::Table && self.shown.compare {
            return table::view(self, ctx);
        }
        if self.shown.group.is_none() {
            return self.placeholder(ctx);
        }
        match self.view {
            CentreView::Plots => self.plots_view(ctx),
            CentreView::Map => map::view(self, ctx),
            CentreView::Table => table::view(self, ctx),
            CentreView::ThreeD => {
                if let Some(problem) = self.replay_problem(ctx) {
                    return empty(problem).tone(Tone::Warn).into();
                }
                let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
                if flights.is_empty() {
                    self.placeholder(ctx)
                } else {
                    let ground = self.imagery_at_site(ctx).then(|| self.imagery.ground()).flatten();
                    let neutral = self.map_site() == Some(super::maps::MapSite::Mixed);
                    self.replay.view(&flights, reference, ground, neutral, self.replay_note(ctx), ctx).map(Message::Replay).boxed()
                }
            }
        }
    }

    /// The note over the centre when a result shown no longer matches its conditions: which flights, and what to do.
    fn stale_note<'a>(&'a self, ctx: &'a Ctx) -> Option<Element<'a, Message>> {
        let stale: Vec<&Flight> = self.shown.ids.iter().filter_map(|id| self.flight(*id)).filter(|f| f.is_stale(self.stamp(ctx, &f.spec))).collect();
        let label = match stale.as_slice() {
            [] => return None,
            [one] => format!("{} changed · run again", one.name),
            many => format!("{} flights changed · run again", many.len()),
        };
        Some(chip(Severity::Warn, label).into())
    }

    /// The plots view: the zoom range (only while zoomed), the presets row and the plots (with the source picker over them while
    /// it is open). One tooltip, in the panel under the pointer; the events are named on hover, not boxed over the plots.
    fn plots_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(group) = self.shown.group.as_ref() else { return self.placeholder(ctx) };
        let bar = |e: Element<'a, Message>| container(e).padding([SPACE_2, SPACE_3]).boxed();
        // One row; it wraps onto a second line in a narrow window instead of running off the pane.
        let mut items: Vec<Element<'a, Message>> = Vec::new();
        items.extend(zoom_crumbs(group, &self.plot).map(|c| c.map(Message::Plot).boxed()));
        items.extend(self.presets(ctx));
        let head = iced::widget::Row::with_children(items).spacing(SPACE_2).align_y(iced::Center).wrap().vertical_spacing(SPACE_2);
        let mut parts: Vec<Element<'a, Message>> = vec![bar(head.boxed())];
        let plots = PlotView::new(group, &self.plot).pinned(self.picker.is_some()).selection_chip(true).readout(Readout::Hovered).event_tags(false);
        let canvas = container(plots.element().map(Message::Plot)).width(Fill).height(Fill);
        parts.push(match &self.picker {
            Some(picker) => stack![canvas, picker.view(&self.layout, ctx.units)].boxed(),
            None => canvas.boxed(),
        });
        column(parts).boxed()
    }

    /// The presets row: which layout the plots follow, a button to add a plot, what they are drawn against and the saved views.
    fn presets<'a>(&'a self, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
        let options: Vec<(Preset, &str)> = Preset::ALL.iter().map(|p| (*p, p.label())).collect();
        let strip = segmented_dense(
            &options,
            Preset::of(&self.layout),
            |p| Message::Layout(LayoutEdit::Preset(p)),
            Dense { height: 24.0, pad: 6.0, size: 12.0 },
            false,
        );
        let mut add = push("Add plot", Weight::Secondary).small().tooltip("Add a plot below the others");
        if self.layout.panels.len() >= bowshock_model::MAX_PLOT_PANELS {
            add = add.disabled("The plots hold at most 8 panels");
        } else {
            add = add.on_press(Message::Layout(LayoutEdit::AddPanel));
        }
        // What every panel is drawn against: one menu (the four common axes, `Other…` for any source) instead of a second tab row.
        let mut choices: Vec<XChoice> = PlotX::ALL.iter().map(|x| XChoice::Axis(*x)).collect();
        let selected = match (&self.layout.x_key, plots::x_source(&self.layout)) {
            (Some(_), Some(c)) => {
                choices.push(XChoice::Source(c.label));
                XChoice::Source(c.label)
            }
            _ => XChoice::Axis(self.layout.x),
        };
        choices.push(XChoice::Other);
        let against = iced::widget::pick_list(Some(selected), choices, ToString::to_string)
            .on_select(|c: XChoice| match c {
                XChoice::Axis(x) => Message::Layout(LayoutEdit::X(x)),
                XChoice::Source(_) | XChoice::Other => Message::PickX,
            })
            .width(110)
            .text_size(TEXT_LABEL + 1.0)
            .padding([3.0, SPACE_2])
            .style(theme::select)
            .menu_style(theme::select_menu);
        let against = bowshock_ui::widgets::tip::hover(against.boxed(), "Plot every panel against time, altitude, Mach, distance or any source");
        let mut items = vec![strip, add.into(), against];
        items.extend(self.saved_views(ctx));
        // A flight with a dropped stage (a booster flown on its own) offers to hide those lines.
        if self.shown.has_dropped {
            items.push(bowshock_ui::widgets::field::checkbox("Separated bodies", self.dropped, Message::Dropped));
        }
        items
    }

    /// The saved views: a menu of them (the one showing lit), a button to save the current plots as one (a name field while naming)
    /// and `×` to delete the one showing.
    fn saved_views<'a>(&'a self, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
        let views = ctx.doc.rocket().plot_views();
        let current = self.current_view(ctx);
        let mut items: Vec<Element<'a, Message>> = Vec::new();
        if !views.is_empty() {
            let choices: Vec<ViewChoice> = views.iter().enumerate().map(|(i, v)| ViewChoice(i, v.name.clone())).collect();
            let selected = current.map(|(i, v)| ViewChoice(i, v.name.clone()));
            let menu = iced::widget::pick_list(selected, choices, ToString::to_string)
                .placeholder("Views")
                .on_select(|c: ViewChoice| Message::ApplyView(c.0))
                .width(140)
                .text_size(TEXT_LABEL + 1.0)
                .padding([3.0, SPACE_2])
                .style(theme::select)
                .menu_style(theme::select_menu);
            items.push(menu.boxed());
        }
        match &self.naming_view {
            Some(name) => items.push(
                iced::widget::text_input("View name", name)
                    .id(VIEW_NAME_ID)
                    .on_input(Message::ViewName)
                    .on_submit(Message::CommitSaveView)
                    .size(TEXT_BODY)
                    .padding([2.0, SPACE_2])
                    .width(140)
                    .style(theme::input)
                    .boxed(),
            ),
            None => items.push(push("Save view", Weight::Secondary).small().tooltip("Save these plots as a view").on_press(Message::StartSaveView).into()),
        }
        if let Some((i, view)) = current {
            items.push(icon_button(Mark::Close, format!("Delete view {}", view.name)).on_press(Message::DeleteView(i)).into());
        }
        items
    }

    /// What the centre shows before the selected flight has run: one message (the reason, with the way to fix it, when the flight
    /// cannot fly), and nothing else on the screen repeats it.
    fn placeholder<'a>(&'a self, ctx: &Ctx) -> Element<'a, Message> {
        let flight = self.selected_flight();
        if ctx.doc.rocket().parts().is_empty() && !flight.running {
            return empty("The rocket has no parts.").action("Go to Build", Message::GoBuild).into();
        }
        if self.shown.compare {
            return if self.flights.iter().any(|f| f.slot.is_some() && f.running) {
                empty("Running comparison flights…").into()
            } else {
                empty("No plotted results. Select the ticked flights and run them (F5).").into()
            };
        }
        if flight.running {
            return container(text("Running…").size(TEXT_BODY).style(theme::muted)).center(Fill).boxed();
        }
        if let Some(error) = &flight.error {
            return empty(error.as_str()).tone(Tone::Err).mark(Mark::Error).action("Go to Build", Message::GoBuild).into();
        }
        let what = match self.edit_ids().len() {
            1 => flight.name.clone(),
            n => format!("{n} flights"),
        };
        empty(format!("Press Run (F5) to fly {what}")).into()
    }
}
