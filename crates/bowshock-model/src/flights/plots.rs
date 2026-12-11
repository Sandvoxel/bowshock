//! The Simulate plots: panels of data sources, the layout and the saved views.

use serde::{Deserialize, Serialize};

use crate::rocket::Rocket;

/// Most panels the Simulate plots hold.
pub const MAX_PLOT_PANELS: usize = 8;

/// Most data sources (lines) one plot panel overlays.
pub const MAX_PANEL_SOURCES: usize = 4;

/// One plot of the Simulate screen: its data sources by stable key (`"altitude"`, `"mach"`; the keys belong to the app's channel table). The
/// first source names the panel; sources on one side share a unit: `sources` on the left y axis, `right` (optional) on a second axis at the right.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotPanel {
    /// Source keys, first is the panel's primary source. Never empty, never repeated, at most [`MAX_PANEL_SOURCES`].
    pub sources: Vec<String>,
    /// Source keys drawn against a second y axis at the right. Never repeated, never one of `sources`, at most
    /// [`MAX_PANEL_SOURCES`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub right: Vec<String>,
}

impl PlotPanel {
    /// A panel drawing `sources`.
    pub fn new<S: AsRef<str>>(sources: &[S]) -> PlotPanel {
        PlotPanel { sources: sources.iter().map(|s| s.as_ref().to_string()).collect(), right: Vec::new() }
    }
}

/// What the Simulate plots draw along x. Time is the default; the others make a plot parametric in time (a flight's altitude
/// rises and falls, so a curve against it doubles back on itself).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlotX {
    /// Flight time, s.
    #[default]
    Time,
    /// Altitude above the pad, m.
    Altitude,
    /// Mach number.
    Mach,
    /// Ground distance from the pad, m.
    Distance,
}

impl PlotX {
    /// Every choice, in selector order.
    pub const ALL: [PlotX; 4] = [PlotX::Time, PlotX::Altitude, PlotX::Mach, PlotX::Distance];

    fn is_time(&self) -> bool {
        *self == PlotX::Time
    }
}

/// The plots of the Simulate screen, top to bottom, saved with the document. The default is the kit's flight profile: altitude,
/// vertical velocity, vertical acceleration against time (and is not written to the file).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotLayout {
    /// The panels, top to bottom. Never empty, at most [`MAX_PLOT_PANELS`].
    pub panels: Vec<PlotPanel>,
    /// What every panel draws along x (absent from files written before the choice existed: time).
    #[serde(default, skip_serializing_if = "PlotX::is_time")]
    pub x: PlotX,
    /// Any data source (by key) along x instead of `x`; `None` plots against `x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_key: Option<String>,
}

impl Default for PlotLayout {
    fn default() -> Self {
        PlotLayout {
            panels: vec![PlotPanel::new(&["altitude"]), PlotPanel::new(&["vertical_velocity"]), PlotPanel::new(&["vertical_acceleration"])],
            x: PlotX::Time,
            x_key: None,
        }
    }
}

impl PlotLayout {
    /// Brings the layout into range: repeated sources and empty panels are dropped, panels and sources are capped, and a layout
    /// with nothing left becomes the default.
    pub fn sanitized(mut self) -> PlotLayout {
        for panel in &mut self.panels {
            let mut seen = std::collections::HashSet::new();
            panel.sources.retain(|s| seen.insert(s.clone()));
            panel.sources.truncate(MAX_PANEL_SOURCES);
            let mut seen: std::collections::HashSet<String> = panel.sources.iter().cloned().collect();
            panel.right.retain(|s| seen.insert(s.clone()));
            panel.right.truncate(MAX_PANEL_SOURCES);
        }
        self.panels.retain(|p| !p.sources.is_empty());
        self.panels.truncate(MAX_PLOT_PANELS);
        if self.panels.is_empty() {
            PlotLayout::default()
        } else {
            self
        }
    }
}

/// A named plot layout the user saved to come back to (the Simulate plots' `Views` menu), stored in the document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlotView {
    pub name: String,
    pub layout: PlotLayout,
}

/// Most saved plot views a document keeps.
pub(super) const MAX_PLOT_VIEWS: usize = 32;

/// Whether `layout` is the default, so it need not be written to the file.
pub(crate) fn plots_are_default(layout: &PlotLayout) -> bool {
    *layout == PlotLayout::default()
}

impl Rocket {
    /// The Simulate plots' layout (which sources each panel draws).
    pub fn plot_layout(&self) -> &PlotLayout {
        &self.plots
    }

    /// Replaces the Simulate plots' layout; it is repaired as [`PlotLayout::sanitized`] does.
    pub fn set_plot_layout(&mut self, layout: PlotLayout) {
        self.plots = layout.sanitized();
    }

    /// The saved plot views, in the order they were saved.
    pub fn plot_views(&self) -> &[PlotView] {
        &self.plot_views
    }

    /// Replaces the saved plot views: names are trimmed, a view without a name is dropped, of two with the same name the later
    /// one is kept (in the earlier one's place), layouts are repaired, and at most `MAX_PLOT_VIEWS` are kept.
    pub fn set_plot_views(&mut self, views: Vec<PlotView>) {
        let mut kept: Vec<PlotView> = Vec::with_capacity(views.len());
        for view in views {
            let name = view.name.trim().to_string();
            if name.is_empty() {
                continue;
            }
            let view = PlotView { name, layout: view.layout.sanitized() };
            match kept.iter_mut().find(|v| v.name == view.name) {
                Some(earlier) => *earlier = view,
                None => kept.push(view),
            }
        }
        kept.truncate(MAX_PLOT_VIEWS);
        self.plot_views = kept;
    }

    /// Makes the plot layout and the saved views valid (see [`PlotLayout::sanitized`], [`Rocket::set_plot_views`]).
    pub(crate) fn repair_plots(&mut self) {
        self.plots = std::mem::take(&mut self.plots).sanitized();
        let views = std::mem::take(&mut self.plot_views);
        self.set_plot_views(views);
    }
}
