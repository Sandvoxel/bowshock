//! The Simulate screen's messages and the plain types they carry.

use std::sync::Arc;
use std::time::Duration;

use bowshock_sim::FlightResult;
use iced::keyboard;

use bowshock_app_core::checks;
use bowshock_app_core::flight::{FlightId, MotorChoice, Spec};
use bowshock_model::PlotX;
use bowshock_ui::widgets::accordion;
use bowshock_ui::widgets::ground_track::GroundMessage;
use bowshock_ui::widgets::plot::PlotMessage;

use super::edit::Edit;
use super::layout::{Preset, Side};
use super::{forecast, imagery, map, replay, terrain};

/// Most flights that can be overlaid.
pub const MAX_COMPARED: usize = 4;

/// What the big centre view shows (the switcher above it); it stays as chosen when a run lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CentreView {
    /// The linked plots.
    #[default]
    Plots,
    /// The full-size ground track.
    Map,
    /// The 3D replay of the flight.
    ThreeD,
    /// The per-phase breakdown (or, comparing, the difference table).
    Table,
}

/// A choice in the Site picker.
#[derive(Debug, Clone, PartialEq)]
pub enum SitePick {
    /// Built-in site `i` of [`super::sites::sites`].
    BuiltIn(usize),
    /// The user's site `i` (see [`bowshock_app_core::user_sites::UserSites::sites`]).
    User(usize),
    /// A site only the rocket carries.
    Rocket(bowshock_model::SiteCopy),
}

/// The Site picker's name prompt: a place being saved to the user's sites.
#[derive(Debug, Clone, PartialEq)]
pub struct SaveSite {
    /// The name typed.
    pub name: String,
    /// The place to save (its name is replaced by `name`).
    pub place: bowshock_model::SiteCopy,
    /// Why the last attempt was refused.
    pub error: Option<String>,
}

/// An edit of the plots' layout: the presets row, the panel chrome and the source picker all send these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutEdit {
    /// Replace the layout with a preset (`Custom` starts a one-panel layout to build on).
    Preset(Preset),
    /// Add a panel at the bottom.
    AddPanel,
    /// Remove a panel.
    RemovePanel(usize),
    /// Move a panel up (`true`) or down.
    Move(usize, bool),
    /// Make the source (by key) the panel's primary one.
    SetPrimary(usize, &'static str),
    /// Add the source to the panel, or remove it from there.
    ToggleSource(usize, &'static str, Side),
    /// Plot every panel against this (time, altitude, Mach, ground distance).
    X(PlotX),
    /// Plot every panel against any source (by key).
    XKey(&'static str),
}

/// A finished simulation, as the worker thread reports it.
#[derive(Debug, Clone)]
pub struct Done {
    pub flight: FlightId,
    pub ticket: u64,
    pub spec: Spec,
    pub revision: u64,
    pub vehicle_revision: u64,
    /// Flown over flat ground although the site has a location and terrain is on: its terrain had not arrived yet.
    pub flat_ground: bool,
    pub delay: f64,
    pub dt: f64,
    pub outcome: Result<(Arc<FlightResult>, Duration), String>,
    /// What it was flown with: the vehicle the validated envelope judges the result against, and the uncertainty study's input.
    pub input: Arc<bowshock_sim::SimInput>,
}

/// An uncertainty study of one run, as the worker thread reports it.
#[derive(Debug, Clone)]
pub struct BandDone {
    pub flight: FlightId,
    /// The launch of the run it was flown for.
    pub ticket: u64,
    /// `None` when the worker died.
    pub band: Option<bowshock_app_core::uncertainty::Band>,
}

/// Which results row anchors an open threshold popover so duplicate badges never open two at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckSite {
    Summary,
    Body(usize),
    Branch(usize),
}

/// Which threshold badge's inline popover is open in the Results panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckTarget {
    Check(checks::Id),
    Landing,
    FieldRadius,
}

/// One badge anchor in Results: which row owns the popover and which check or field it edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenCheck {
    pub site: CheckSite,
    pub target: CheckTarget,
}

impl OpenCheck {
    pub const fn new(site: CheckSite, target: CheckTarget) -> Self {
        Self { site, target }
    }
}
/// The Simulate screen's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Run the flights selected for editing (the Simulate screen's *Run selected*, the Simulate button's menu).
    Run,
    /// Run every flight.
    RunAll,
    /// A simulation finished on its worker thread.
    Done(Box<Done>),
    /// The uncertainty study of a finished run finished on its worker thread.
    Band(BandDone),
    /// A click on a flight row: selects it, toggles it or extends the selection to it, by the modifiers held (see
    /// [`bowshock_app_core::selection_set::PickMode`]).
    Click(FlightId),
    /// The held modifier keys changed (reported by the invisible tracker in the Flights list).
    Modifiers(keyboard::Modifiers),
    /// Select every flight (Cmd/Ctrl+A).
    SelectAll,
    /// Tick or untick this flight for comparison.
    Tick(FlightId),
    /// Return from an inspected run to the saved overlay ticks.
    RestoreComparison,
    /// Add a scenario using the selected launch conditions and the current configuration.
    AddFlight,
    /// Copy the selected scenario, including its configuration binding.
    DuplicateFlight,
    /// Change the configuration binding of the selected scenarios.
    BindConfiguration(MotorChoice),
    /// Remove the selected flight.
    RemoveFlight,
    /// Run one flight per configuration without changing the comparison.
    PerConfiguration,
    /// Edit the selected flight's conditions.
    Edit(Edit),
    /// The linked plots: hover, band, zoom.
    Plot(PlotMessage),
    /// The ground track: hover, click on a landing.
    Ground(GroundMessage),
    /// The Map view's imagery backdrop was changed.
    Backdrop(map::Backdrop),
    /// A result number was clicked: move the crosshair to that flight time (s).
    Seek(f64),
    /// A separated body's phase was clicked: use its own plot coordinates at that time (s).
    SeekBranch(f64, usize),
    /// Double-click on a flight's name: edit it in place.
    StartRename(FlightId),
    /// The rename field's text.
    RenameInput(String),
    /// Enter in the rename field: the name goes through the document (one undo step).
    CommitRename,
    /// Escape in the rename field.
    CancelRename,
    /// An edit of the plots' layout.
    Layout(LayoutEdit),
    /// The source picker's search text.
    PickerQuery(String),
    /// Close the source picker (a click outside it).
    ClosePicker,
    /// A click inside the source picker that no row took: it stays open.
    KeepPicker,
    /// Draw the dropped stages (a booster after its separation) on the plots and the events strip, or hide them.
    Dropped(bool),
    /// Show or hide the wind profile table.
    WindTable(bool),
    /// Fold or unfold a Conditions group (`site`, `weather`, `rail`).
    Fold(&'static str),
    /// Open a flight's right-click menu (Rename, Duplicate, Delete), or close it (`None`).
    FlightMenu(Option<FlightId>),
    /// Open the Site picker, or close it.
    SiteMenu(bool),
    /// The Site picker's search text.
    SiteQuery(String),
    /// Choose a site in the Site picker: closes it and applies [`Edit::Site`].
    PickSite(SitePick),
    /// `Save as site…` (a custom place) or `Save to my sites` (a site only the rocket has): ask for the name of the place.
    SaveSiteOpen(bowshock_model::SiteCopy),
    /// Text typed in the name prompt.
    SaveSiteName(String),
    /// Save the place under the name typed (Enter or `Save`/`Replace`); a name of one of the user's sites replaces its place.
    SaveSiteCommit,
    /// `Update <site>`: put the flight's altitude and location (with the name of the user's site it was at) into that site.
    SiteUpdate(bowshock_model::SiteCopy),
    /// Close the name prompt.
    SaveSiteCancel,
    /// Rename the user's site `i`: opens the row's name field.
    SiteRename(usize),
    /// Text typed in a site row's name field.
    SiteRenameInput(String),
    /// Rename the site to the name typed (Enter).
    SiteRenameCommit,
    /// Close a site row's name field.
    SiteRenameCancel,
    /// Delete the user's site `i`.
    SiteDelete(usize),
    /// Open the fields of wind level `i` (`None` closes them).
    WindLevel(Option<usize>),
    /// Text typed in the latitude (`false`) or longitude (`true`) field.
    CoordInput(bool, String),
    /// Enter in a coordinate field: a number sets it, a blank field clears the location.
    CoordCommit,
    /// Text typed in the measured-apogee field.
    MeasuredInput(String),
    /// Enter in the measured-apogee field: a number records it, a blank field clears it.
    MeasuredCommit,
    /// A control that needs no action (the `Custom` launch site).
    Ignore,
    /// Open (`true`) or close the forecast row of the wind profile.
    ForecastOpen(bool),
    /// The launch time typed in the forecast row (`YYYY-MM-DDTHH:00`, the site's local time).
    ForecastTime(String),
    /// Whether the forecast also sets the temperature.
    ForecastTemperature(bool),
    /// Fetch the forecast for the selected flights' shared site and the typed hour.
    ForecastFetch,
    /// The forecast for this request arrived (or why it did not).
    ForecastDone(u64, Result<forecast::Forecast, String>),
    /// Show this in the centre.
    View(CentreView),
    /// Show or collapse the flights sidebar.
    FlightsOpen(bool),
    /// At compact widths, choose flights (`true`) or summary (`false`).
    CompactFlights(bool),
    /// Show (`true`) or collapse the summary panel on the right.
    SummaryOpen(bool),
    /// A section head of the results panel was pressed.
    Section(accordion::Message),
    /// The ground track's link: open Analyze on its Dispersion study.
    OpenDispersion,
    /// The results' optimum delay: open the first stage's motor mount in Build, at its Motor and ejection disclosure.
    OpenDelay,
    /// A threshold badge in Results: open Preferences > Checks to edit thresholds.
    OpenChecks,
    /// Open or close a threshold badge's inline popover (`None` closes it; pressing the open badge toggles it closed).
    ToggleCheckPopover(Option<OpenCheck>),
    /// Toggle a check on or off from its inline popover.
    SetCheckOn(checks::Id, bool),
    /// Set a check's threshold (SI) from its inline popover.
    SetCheckValue(checks::Id, f64),
    /// Reset a check to its default from its inline popover.
    ResetCheck(checks::Id),
    /// A part-specific warning badge (e.g. "pins do not hold"): switch to Build and select that part.
    OpenPart(bowshock_model::PartId),
    /// The empty state's action: go to Build to fix what stops the flight.
    GoBuild,
    /// Open the source picker to choose what the plots are drawn against.
    PickX,
    /// Set the plots to saved view `i`.
    ApplyView(usize),
    /// Start naming a new saved view of the current plots.
    StartSaveView,
    /// The name typed for the new view.
    ViewName(String),
    /// Enter in the view name: save the plots under it (an existing view of that name is replaced).
    CommitSaveView,
    /// Esc in the view name.
    CancelSaveView,
    /// Delete saved view `i`.
    DeleteView(usize),
    /// The 3D replay: playback, scrubbing, camera.
    Replay(replay::ReplayMsg),
    /// A satellite tile fetched for the site of the serial (see [`imagery::Imagery::arrived`]); `None` when its worker died.
    Imagery(u64, imagery::TileKey, Option<imagery::Outcome>),
    /// An elevation tile fetched for a site (see [`terrain::Terrains::arrived`]); `None` when its worker died.
    Terrain(terrain::SiteKey, imagery::TileKey, Option<terrain::Outcome>),
    /// A site's terrain was built (`None` when its worker died).
    TerrainBuilt(terrain::SiteKey, Option<Arc<bowshock_sim::terrain::Terrain>>),
    /// `From terrain`: set the selected flights' site altitude to the terrain's height at the pad.
    SiteFromTerrain,
}
