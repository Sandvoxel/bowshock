//! The Simulate screen (design/components/SimulateScreen, SimulateCompare, GroundTrack, PlotZoom): flights list and conditions on
//! the left, the events strip and linked plots in the centre, results and the ground track on the right.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is this module's state, [`Message`] its messages; the app calls
//! [`State::update`], [`State::view`], [`State::on_key`], [`State::tick`] and [`State::animating`] with the shared [`Ctx`].
//!
//! * **Flights** ([`flight`]) are stored in the document (`Rocket::flights`: name, motor choice, launch conditions), so they are
//!   saved in the `.bowshock` file, loaded back, edited through `ctx.doc` (dirty dot, undo) and a new document has one, `Nominal`.
//!   Results are never saved: they are re-run. A flight is flown against the rocket *as it is when you press Run*. [`State::sync`]
//!   (called by the app after every message) mirrors the document's list; [`State::commit`] writes edits back.
//! * **Run** is the top bar's (`F5`): [`Message::RunAll`] flies every flight with [`bowshock_sim::from_model::sim_input`] on worker
//!   threads and shows each result when it lands; [`Message::Run`] (its menu's *Run selected*) flies only the flights selected for
//!   editing. This screen has no Run buttons of its own, and a flight that cannot fly says why once, in the centre. The motor and
//!   its delay are the configuration's (the status strip's picker), not Conditions'.
//!   A result whose conditions or document have changed since is *stale*: faint, marked `run again` on its row and in the panel.
//! * **Edit selection**: a click selects one flight, Cmd/Ctrl-click toggles one, Shift-click selects a range (`PickMode`); Cmd/Ctrl+A
//!   selects all. With several selected the Conditions panel edits all of them at once: fields they agree on show the value, the
//!   others the mixed `—`, and an edit sets that field on every selected flight as one undo step. The compare ticks are separate.
//! * **Trust**: after each result lands, an uncertainty study of the same flight ([`bowshock_app_core::uncertainty`], 100 dispersed
//!   flights on a worker thread, never blocking) puts a 90 % range under the apogee, maximum velocity, maximum Mach and landing
//!   distance; a flight that leaves what the model has data for ([`bowshock_app_core::envelope`]) lists why under the results,
//!   as notices. Both belong to the run, so they go stale and re-run with it.
//! * **Compare**: ticking two or more flights (up to four, colours `series-1…4` that stay with the flight) overlays them on every
//!   plot and turns the results into one table of differences against the reference (the selected flight when ticked). The Flights
//!   list is the legend (the tick boxes carry the colours, `REF` marks the reference); with nothing compared the plots follow the
//!   selected flight, so they are never another flight's than the panels beside them.
//! * The plots are [`widgets::plot`](bowshock_ui::widgets::plot) groups with PlotZoom (drag a band, `Enter` zooms, `Esc` steps back; the
//!   zoom range shows only while zoomed); one tooltip, in the panel under the pointer; events are dotted lines and the events strip,
//!   named on hover. The ground track (the Map view, shown after a run) shares the plots' crosshair, carries no text the Conditions
//!   hold, names a landing on hover and links to Analyze's Dispersion study; every result number moves the crosshair to the
//!   moment it happened.
//! * **Dropped stages**: a staged flight's result holds a [`bowshock_sim::Branch`] per separation, the dropped stage flown on its own
//!   to the ground. They are drawn with their flight: dashed lines from the separation on every plot, a thin row each under the
//!   events strip, a dashed ground track with a hollow landing square, and a results section each after the recovery. The
//!   `Separated bodies` checkbox in the plots header ([`Message::Dropped`]) hides the lines and rows. They are part of the flight's
//!   result, so they go stale and re-run with it.
//! * **Plot sources** ([`channels`], [`layout`], [`picker`]): every quantity a flight records is a data source (position, velocity,
//!   acceleration, aerodynamics, forces, mass and balance, atmosphere, recovery). Each panel's title is a button that opens a
//!   searchable menu of them; `+ series` overlays another source *of the same unit* (one y-axis per plot, never two: the others are
//!   listed disabled, with the reason); panels add, remove and move; the presets row (Flight profile, Aerodynamics, Forces,
//!   Stability, Roll, Custom) sets whole layouts. With several flights overlaid the colour is the flight and the line style is the source.
//!   The layout is stored in the document (`Rocket::plot_layout`), so it saves, loads and undoes; [`State::edit_layout`] writes it.

pub(crate) mod channels;
pub mod ejection;
pub mod flight;
pub mod forecast;
pub mod format;
pub mod imagery;
pub(crate) mod keys;
pub mod layout;
pub mod left;
pub(crate) mod map;
pub(crate) mod phases;
pub mod picker;
pub(crate) mod plots;
pub(crate) mod provenance;
pub mod replay;
pub mod results;
pub(crate) mod rig;
pub(crate) mod ropesim;
pub mod sites;
pub(crate) mod table;
pub mod terrain;

use std::sync::Arc;
use std::time::{Duration, Instant};

/// The next launch ticket; shared by every flight of every document.
static NEXT_TICKET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

use bowshock_sim::{FlightResult, Turbulence};
use iced::widget::{column, container, row, stack, text, Space};
use iced::{keyboard, Element, Fill, Point, Rectangle, Task, Widget};

use bowshock_app_core::selection_set::{MultiSet, PickMode};
use bowshock_app_core::{Action, Ctx, Mode as AppMode, Request, RunLine, RunSummary};
use bowshock_ui::theme;
use bowshock_ui::tokens::{BIN_W, RAIL_W, RIGHT_PANEL_W, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::accordion::{self, Accordion};
use bowshock_ui::widgets::button::icon_button;
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::disclosure::Disclosed;
use bowshock_ui::widgets::empty::empty;
use bowshock_ui::widgets::glyph::{Mark, Tone};
use bowshock_ui::widgets::ground_track::{self, GroundMessage, GroundTrack};
use bowshock_ui::widgets::plot::{zoom_crumbs, PanelAction, PlotGroup, PlotMessage, PlotState, PlotView, Readout, SeriesColor};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};

use bowshock_app_core::flight::{FlightId, MotorChoice, Spec};
use bowshock_model::{FlightDef, PlotLayout, PlotView as SavedView, PlotX, Rocket, StabilityBands};
use flight::{Flight, Run, Times};
use layout::{Preset, Side};
use picker::{Mode, Picker};
use plots::Entry;

/// The widget id of the saved-view name field.
const VIEW_NAME_ID: &str = "plot-view-name";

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

/// An edit of the selected flight's conditions.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// Rail length (m).
    RailLength(f64),
    /// Rail tilt from vertical (rad).
    LaunchAngle(f64),
    /// Mean wind speed (m/s).
    Wind(f64),
    /// Direction the wind blows from (rad).
    WindFrom(f64),
    /// Gust intensity.
    Turbulence(Turbulence),
    /// Where the drag comes from.
    #[cfg(feature = "cfd")]
    Drag(bowshock_model::DragSource),
    /// Site altitude (m).
    SiteAltitude(f64),
    /// Ground temperature (K).
    Temperature(f64),
    /// Field radius (m).
    FieldRadius(f64),
    /// The wind profile above the ground wind.
    WindLevels(Vec<bowshock_model::WindLevel>),
    /// The launch latitude (degrees); `None` clears the location. A flight without a location gets longitude 0.
    Latitude(Option<f64>),
    /// The launch longitude (degrees); `None` clears the location. A flight without a location gets latitude 0.
    Longitude(Option<f64>),
    /// A start in the air, `None` for a pad launch.
    AirStart(Option<bowshock_model::AirStart>),
    /// A launch site: its altitude and location, the copy of it the conditions keep (see [`bowshock_model::Conditions::site`])
    /// and the standard temperature there when the temperature is still the standard sea-level one.
    Site(bowshock_model::SiteCopy),
    /// Keeps the copy of the site the flight is at, without moving it: for the flights at the copy's place, the rest are left alone.
    Named(bowshock_model::SiteCopy),
    /// A forecast wind: the ground wind, the levels above it and, when asked for, the forecast temperature (K), with where the
    /// forecast came from (it becomes the source of the wind and of the temperature taken).
    Forecast { speed: f64, from: f64, levels: Vec<bowshock_model::WindLevel>, temperature: Option<f64>, source: bowshock_model::ValueSource },
}

impl Edit {
    /// What the edit changes, in the words of the undo step (`Set rail length on 3 flights`).
    fn label(&self) -> &'static str {
        match self {
            Edit::RailLength(_) => "rail length",
            Edit::LaunchAngle(_) => "launch angle",
            Edit::Wind(_) => "wind",
            Edit::WindFrom(_) => "wind from",
            Edit::Turbulence(_) => "turbulence",
            #[cfg(feature = "cfd")]
            Edit::Drag(_) => "drag source",
            Edit::SiteAltitude(_) => "site altitude",
            Edit::Temperature(_) => "temperature",
            Edit::FieldRadius(_) => "field radius",
            Edit::WindLevels(_) => "wind profile",
            Edit::Latitude(_) | Edit::Longitude(_) => "launch location",
            Edit::AirStart(_) => "air start",
            Edit::Site(_) | Edit::Named(_) => "launch site",
            Edit::Forecast { .. } => "forecast wind",
        }
    }

    /// Whether a single flight's undo step names the edit (`Set wind profile`) instead of the generic `Edit flight`.
    fn named(&self) -> bool {
        matches!(
            self,
            Edit::WindLevels(_) | Edit::Latitude(_) | Edit::Longitude(_) | Edit::AirStart(_) | Edit::Site(_) | Edit::Named(_) | Edit::Forecast { .. }
        )
    }

    /// The undo step of a single flight's edit that [`Edit::named`] names.
    fn title(&self) -> String {
        match self {
            Edit::Forecast { .. } => "Wind from forecast".to_string(),
            other => format!("Set {}", other.label()),
        }
    }
}

/// A choice in the Site picker.
#[derive(Debug, Clone, PartialEq)]
pub enum SitePick {
    /// Built-in site `i` of [`sites::sites`].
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
    /// Flown over flat ground although the site has a location and terrain is on: its terrain had not arrived yet.
    pub flat_ground: bool,
    pub delay: f64,
    pub dt: f64,
    pub outcome: Result<(Arc<FlightResult>, Duration), String>,
    /// What it was flown with: the vehicle the validated envelope judges the result against, and the input of the uncertainty study
    /// that follows the run.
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
    /// A click on a flight row: selects it (the reference of a comparison), toggles it or extends the selection to it, by the
    /// modifiers held (see [`PickMode`]).
    Click(FlightId),
    /// The held modifier keys changed (reported by the invisible tracker in the Flights list).
    Modifiers(keyboard::Modifiers),
    /// Select every flight (Cmd/Ctrl+A).
    SelectAll,
    /// Tick or untick this flight for comparison.
    Tick(FlightId),
    /// `compare +`: add a flight with the selected one's conditions.
    AddFlight,
    /// Remove the selected flight.
    RemoveFlight,
    /// One flight per motor configuration of the document, ticked and run.
    PerConfiguration,
    /// Edit the selected flight's conditions.
    Edit(Edit),
    /// The linked plots: hover, band, zoom.
    Plot(PlotMessage),
    /// The ground track: hover, click on a landing.
    Ground(GroundMessage),
    /// The Map view's imagery backdrop was changed.
    Backdrop(map::Backdrop),
    /// A result number was clicked: move the crosshair to that moment.
    Seek(f64),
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
    /// Save the place under the name typed (Enter or `Save`/`Replace`): a name of one of the user's sites replaces that site's place.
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
    /// A control that needs no action (the `Custom` launch site).
    Ignore,
    /// Open (`true`) or close the forecast row of the wind profile.
    ForecastOpen(bool),
    /// The launch time typed in the forecast row (`YYYY-MM-DDTHH:00`, the site's local time).
    ForecastTime(String),
    /// Whether the forecast also sets the temperature.
    ForecastTemperature(bool),
    /// Fetch the forecast for the selected flight's location and the typed time.
    ForecastFetch,
    /// The forecast arrived (or why it did not).
    ForecastDone(Result<forecast::Forecast, String>),
    /// Show this in the centre.
    View(CentreView),
    /// Open (`true`) or close the Conditions drawer.
    ConditionsOpen(bool),
    /// Show (`true`) or collapse the summary panel on the right.
    SummaryOpen(bool),
    /// A section head of the results panel was pressed.
    Section(accordion::Message),
    /// A disclosure row of the Conditions was pressed.
    Disclose(&'static str),
    /// The ground track's link: open Analyze on its Dispersion study.
    OpenDispersion,
    /// The results' optimum delay: open the first stage's motor mount in Build, at its Motor and ejection disclosure (the one
    /// place the ejection delay is edited).
    OpenDelay,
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

/// What the plots and the ground track show: derived from the flights whenever a run lands or the ticks change.
#[derive(Debug, Default)]
pub struct Shown {
    /// The flights on show, in tick (slot) order; the tracks of `ground` are in the same order.
    pub ids: Vec<FlightId>,
    /// Index of the reference flight in `ids`.
    reference: usize,
    /// Two or more flights ticked.
    pub compare: bool,
    /// The plots in the unit set `State::units`, `None` while nothing on show has run.
    pub group: Option<PlotGroup>,
    /// The ground tracks (the selected flight's wind and field when nothing has run).
    pub ground: GroundTrack,
    /// A flight on show has a dropped stage: the plots header offers the `Separated bodies` toggle.
    pub has_dropped: bool,
}

/// The Simulate screen's state.
///
/// The flight list is stored in the document (`Rocket::flights`), so it saves with the file, loads back and undoes. This state
/// mirrors it (and adds the never-saved runtime: results, compare ticks): every change to the list is written to the document by
/// [`State::commit`], and [`State::sync`] (the app calls it after every message) adopts what the document holds when it changed
/// from outside (open, New, undo, redo).
#[derive(Debug)]
pub struct State {
    pub flights: Vec<Flight>,
    /// The flights selected for editing (Cmd/Ctrl-click, Shift-click): the primary is the reference flight, the others are
    /// selected with it. The compare ticks are separate.
    pub selection: MultiSet<FlightId>,
    /// The modifier keys held, as the tracker last reported them (a drive script holds `BOWSHOCK_DRIVE_MODIFIERS`).
    /// The held modifiers, once the window has reported them (until then the drive script's).
    modifiers: Option<keyboard::Modifiers>,
    next_id: FlightId,
    pub plot: PlotState,
    pub shown: Shown,
    /// The flight list as the document stores it, as of the last time this state and the document agreed.
    stored: Vec<FlightDef>,
    /// Which sources each plot draws: the document's layout, repaired for drawing (unknown sources dropped).
    pub layout: PlotLayout,
    /// The layout as the document stores it, as of the last time this state and the document agreed.
    stored_layout: PlotLayout,
    /// The source picker, while it is open.
    pub picker: Option<Picker>,
    /// The document's stability thresholds: the stability plot's `Min` line.
    bands: StabilityBands,
    /// How many document revisions this screen's own flight edits made. Results are stale when the *rocket* changed, not when a
    /// flight was edited (that only stales the flight itself), so [`State::revision`] discounts these.
    own_edits: u64,
    /// The flight being renamed and the text typed so far.
    pub renaming: Option<(FlightId, String)>,
    /// The unit set the plots were built in: the zoom's full x range follows it (lengths along x differ by unit).
    units: UnitSystem,
    /// Whether the wind profile table is open.
    wind_open: bool,
    /// The Site picker's search text while the picker is open.
    site_menu: Option<String>,
    /// The user's site being renamed in the Site picker (index, text typed).
    site_rename: Option<(usize, String)>,
    /// The Site picker's note about the last refused rename or delete.
    site_notice: Option<String>,
    /// The name prompt of `Save as site…`.
    site_save: Option<SaveSite>,
    /// The user's site the edited flights were at before a typed altitude or place made them custom: what `Update` overwrites.
    site_left: Option<String>,
    /// The wind level whose fields are open in the table.
    wind_level: Option<usize>,
    /// The text of the latitude and longitude fields: the flights' location, or what is being typed in
    /// [`State::coord_editing`]'s field.
    coord_text: [String; 2],
    /// The coordinate field being typed in (`true` for longitude) and the flight selected when typing began.
    coord_editing: Option<(bool, FlightId)>,
    /// The forecast row of the wind profile, while open.
    pub forecast: Option<ForecastRow>,
    /// Whether the plots draw the dropped stages (`Dropped stages` in the plots header, on by default).
    pub dropped: bool,
    /// What the centre shows.
    pub view: CentreView,
    /// Whether the Conditions drawer under the flights is open.
    pub conditions_open: bool,
    /// Whether the summary panel on the right is shown (else a thin strip with a button to show it).
    pub summary_open: bool,
    /// Which section of the results panel is open (one at a time, remembered).
    pub results: Accordion,
    /// Which disclosure rows of the Conditions are open.
    pub disclosed: Disclosed,
    /// The name being typed for a new saved plot view, while the field is open.
    pub naming_view: Option<String>,
    /// The 3D replay of the reference flight.
    pub replay: replay::Replay,
    /// The satellite imagery of the site under the Map view and the 3D replay's ground.
    pub imagery: imagery::Imagery,
    /// How much of the satellite imagery the Map view shows (per session).
    backdrop: map::Backdrop,
    /// The terrain of the flights' launch sites.
    terrains: terrain::Terrains,
}

impl Default for State {
    fn default() -> Self {
        State::new()
    }
}

impl State {
    /// The flights of a new document (`Nominal`), selected, nothing run yet.
    pub fn new() -> Self {
        let new = Rocket::default();
        State::of(new.flights(), new.plot_layout(), new.stability_bands())
    }

    /// A state holding `defs` (never empty) and the plots `layout`, the first flight selected, nothing run yet.
    fn of(defs: &[FlightDef], layout: &PlotLayout, bands: StabilityBands) -> Self {
        let mut flights: Vec<Flight> = defs.iter().map(Flight::from_def).collect();
        // The first flight is ticked to begin with, so the plots show it once it has run.
        flights[0].slot = Some(1);
        let mut state = State {
            selection: MultiSet::with_primary(flights[0].id),
            modifiers: None,
            next_id: defs.iter().map(|d| d.id).max().map_or(1, |m| m + 1),
            flights,
            plot: PlotState::new((0.0, 1.0)),
            shown: Shown::default(),
            stored: defs.to_vec(),
            layout: repaired(layout),
            stored_layout: layout.clone(),
            picker: None,
            bands,
            own_edits: 0,
            renaming: None,
            units: UnitSystem::default(),
            wind_open: false,
            site_menu: None,
            site_rename: None,
            site_notice: None,
            site_save: None,
            site_left: None,
            wind_level: None,
            coord_text: [String::new(), String::new()],
            coord_editing: None,
            view: CentreView::Plots,
            conditions_open: true,
            summary_open: true,
            results: Accordion::default(),
            disclosed: Disclosed::default(),
            naming_view: None,
            replay: replay::Replay::new(),
            imagery: imagery::Imagery::default(),
            backdrop: map::Backdrop::default(),
            terrains: terrain::Terrains::default(),
            forecast: None,
            dropped: true,
        };
        state.rebuild();
        state.refresh_coords();
        state
    }

    /// Brings the screen in step with the document after a message: a document that was just opened or created replaces
    /// everything (`reloaded`); otherwise a flight list that changed under us (undo, redo) is adopted, keeping the results of
    /// the flights that are still there.
    pub fn sync(&mut self, ctx: &Ctx, reloaded: bool) {
        let rocket = ctx.doc.rocket();
        let (defs, layout, bands) = (rocket.flights(), rocket.plot_layout(), rocket.stability_bands());
        if reloaded {
            // The screen's own arrangement (centre view, drawer, panels) survives a new document.
            let modifiers = self.modifiers;
            let view = self.view;
            let (conditions_open, summary_open) = (self.conditions_open, self.summary_open);
            let (results, disclosed) = (std::mem::take(&mut self.results), std::mem::take(&mut self.disclosed));
            // Tiles of the same site are kept; a new site drops them at the next refresh.
            let imagery = std::mem::take(&mut self.imagery);
            let terrains = std::mem::take(&mut self.terrains);
            *self = State::of(defs, layout, bands);
            self.imagery = imagery;
            self.terrains = terrains;
            self.modifiers = modifiers;
            self.view = view;
            self.conditions_open = conditions_open;
            self.summary_open = summary_open;
            self.results = results;
            self.disclosed = disclosed;
            self.units = ctx.units;
            self.rebuild();
            self.refresh_coords();
            return;
        }
        if self.units != ctx.units {
            self.units = ctx.units;
            self.rebuild();
        }
        if self.bands != bands {
            self.bands = bands;
            self.rebuild();
        }
        if self.stored != defs {
            self.adopt(defs);
        }
        if self.stored_layout != *layout {
            self.adopt_layout(layout);
        }
        self.refresh_coords();
        self.sync_replay(ctx);
    }

    /// Keeps the replay's rocket mesh and rig in step with the document while the 3D view shows (they are not built otherwise),
    /// lands the rig on the site's terrain (what the replay draws), frames flights it has not shown yet and brings the rope and
    /// cloth frames to the time shown.
    fn sync_replay(&mut self, ctx: &Ctx) {
        if self.view == CentreView::ThreeD {
            self.replay.sync_mesh(ctx.doc.rocket(), ctx.doc.revision());
            self.replay.set_ground(self.replay_terrain(ctx));
            let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
            self.replay.refit_if_new(&flights, reference);
            self.replay.refresh(&flights, reference);
        }
    }

    /// Starts the background work the screen lacks (the app calls it after every message): the satellite tiles the Map view or
    /// the 3D replay needs, the elevation tiles of the flights' sites and the building of their terrain, and the rope and cloth
    /// simulations of the 3D replay's shown flights, each on a worker thread. A simulation starts only while the 3D view shows
    /// and a shown flight has neither a bake for the current rig nor one on the way, so each bake starts once.
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        let maps = self.fetch_maps(ctx);
        if self.view != CentreView::ThreeD {
            return maps;
        }
        let (flights, _) = replayed(&self.flights, &self.shown, self.primary());
        let requests = self.replay.bake_requests(&flights);
        let bakes = requests.into_iter().map(|(key, rig, result)| {
            bowshock_app_core::worker::perform(
                move || ropesim::RigSim::bake(&rig, &result),
                move |baked| Action::Own(Message::Replay(replay::ReplayMsg::Baked(key, baked.map(Arc::new)))),
            )
        });
        Task::batch(bakes.chain([maps]))
    }

    /// The launch site under the Map view and the 3D replay: the map's flight's (the reference of the flights on show, else the
    /// selected flight's) latitude and longitude, `None` when it has none.
    fn site(&self) -> Option<bowshock_model::Location> {
        self.map_flight().unwrap_or(self.selected_flight()).spec.location
    }

    /// Whether downloaded map data can be had in this session: it downloads, or it has a cache to read (a headless drive or a test
    /// has neither).
    fn maps_available(ctx: &Ctx) -> bool {
        ctx.env.fetch_imagery || ctx.env.imagery_cache.is_some()
    }

    /// The terrain a flight with `spec` flies over now, and whether it flies over flat ground only because that terrain has not
    /// arrived yet. `None` and `false` without a location or with terrain off.
    pub fn terrain_for(&self, ctx: &Ctx, spec: &Spec) -> (Option<Arc<bowshock_sim::terrain::Terrain>>, bool) {
        match Self::terrain_site(ctx, spec.location) {
            Some(site) => {
                let terrain = self.terrains.of(site);
                let waiting = terrain.is_none();
                (terrain, waiting)
            }
            None => (None, false),
        }
    }

    /// `site`, when flights there fly over its terrain: terrain on, a session that downloads or has a cache, and a site the
    /// elevation tiles cover.
    fn terrain_site(ctx: &Ctx, site: Option<bowshock_model::Location>) -> Option<bowshock_model::Location> {
        site.filter(|s| ctx.terrain && Self::maps_available(ctx) && terrain::covers(*s))
    }

    /// The terrain the 3D replay draws: its site's, when terrain is on and has arrived.
    pub fn replay_terrain(&self, ctx: &Ctx) -> Option<Arc<bowshock_sim::terrain::Terrain>> {
        Self::terrain_site(ctx, self.site()).and_then(|s| self.terrains.of(s))
    }

    /// Starts fetching the satellite tiles the Map view or the 3D replay lacks and the elevation tiles of every flight's site (on
    /// worker threads, a few at a time, all kinds together), and builds the terrain of each site whose tiles are all in. Imagery
    /// needs Preferences > Appearance > Satellite imagery and terrain > Terrain, both a session that downloads or has a cache, and
    /// a site with a location.
    fn fetch_maps(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        let on = ctx.satellite_imagery && Self::maps_available(ctx);
        self.imagery.set_site(self.site().filter(|_| on));
        // Until the map reports the region it shows, the region its first frame shows in a typical centre pane.
        let map = (self.view == CentreView::Map)
            .then(|| self.imagery.map_region().unwrap_or_else(|| ground_track::initial_region(&self.shown.ground, iced::Size::new(900.0, 600.0))));
        let ground = (self.view == CentreView::ThreeD).then(|| {
            let (w, s, e, n) = self.shown.ground.extent();
            w.abs().max(s.abs()).max(e.abs()).max(n.abs())
        });
        // The 3D ground is sharpest at the farthest landing shown.
        let focus = (self.view == CentreView::ThreeD)
            .then(|| {
                self.shown.ground.tracks.iter().filter_map(|t| t.landing()).map(|l| (l.east, l.north)).max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
            })
            .flatten();
        self.imagery.set_focus(focus);
        let serial = self.imagery.serial();
        let (cache, network) = (ctx.env.imagery_cache.clone(), ctx.env.fetch_imagery);
        let mut tasks: Vec<Task<Action<Message>>> = self
            .imagery
            .request(map, ground, self.terrains.in_flight())
            .into_iter()
            .map(|key| {
                let cache = cache.clone();
                bowshock_app_core::worker::perform(
                    move || imagery::fetch(key, cache.as_deref(), network),
                    move |outcome| Action::Own(Message::Imagery(serial, key, outcome)),
                )
            })
            .collect();
        // Every flight's site, the map's first.
        let mut sites: Vec<bowshock_model::Location> = Vec::new();
        for site in self.site().into_iter().chain(self.flights.iter().filter_map(|f| f.spec.location)) {
            if let Some(site) = Self::terrain_site(ctx, Some(site)).filter(|s| !sites.contains(s)) {
                sites.push(site);
            }
        }
        for (site, key) in self.terrains.request(&sites, self.imagery.in_flight()) {
            let cache = cache.clone();
            tasks.push(bowshock_app_core::worker::perform(
                move || terrain::fetch(key, cache.as_deref(), network),
                move |outcome| Action::Own(Message::Terrain(site, key, outcome)),
            ));
        }
        for (site, location, tiles) in self.terrains.ready_to_build() {
            tasks.push(bowshock_app_core::worker::perform(
                move || terrain::build(location, &tiles),
                move |built| Action::Own(Message::TerrainBuilt(site, built.map(Arc::new))),
            ));
        }
        Task::batch(tasks)
    }

    /// A paused replay follows the plots' crosshair while the plots are against time.
    fn replay_follows_crosshair(&mut self) {
        // Only while the replay shows: a cursor left on the plots earlier must not set the time the 3D view opens at.
        let time_x = self.layout.x == PlotX::Time && self.layout.x_key.is_none();
        if self.view != CentreView::ThreeD {
            return;
        }
        if let (false, true, Some(t)) = (self.replay.playing, time_x, self.plot.hover_x()) {
            self.replay.set_time(t);
        }
    }

    /// Shows the edit selection's launch location in the coordinate fields (blank when they have none or differ), unless one
    /// is being typed in for the same selected flight.
    fn refresh_coords(&mut self) {
        if self.coord_editing.is_some_and(|(_, id)| id == self.primary()) {
            return;
        }
        self.coord_editing = None;
        let locations: Vec<_> = self.edit_flights().iter().map(|f| f.spec.location).collect();
        let agreed = locations.first().copied().filter(|first| locations.iter().all(|l| l == first)).flatten();
        self.coord_text = match agreed {
            Some(at) => [format!("{:.5}", at.latitude), format!("{:.5}", at.longitude)],
            None => [String::new(), String::new()],
        };
    }

    /// Takes `layout` as the plots' layout (undo, redo): the picker, whose panel may be gone, closes.
    fn adopt_layout(&mut self, layout: &PlotLayout) {
        self.stored_layout = layout.clone();
        self.layout = repaired(layout);
        self.picker = None;
        self.rebuild();
    }

    /// Applies `edit` to the plots' layout as one undo step. A refused edit says why in the status strip and changes nothing.
    fn edit_layout(&mut self, edit: LayoutEdit, ctx: &mut Ctx) {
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
            LayoutEdit::ToggleSource(i, key, side) => ("Edit plot sources", layout::toggle_source(&mut next, i, key, side, ctx.units)),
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
    fn commit_layout(&mut self, next: PlotLayout, label: &str, ctx: &mut Ctx) {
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
    fn commit_views(&mut self, views: Vec<SavedView>, label: &str, ctx: &mut Ctx) {
        if views.as_slice() == ctx.doc.rocket().plot_views() {
            return;
        }
        let before = ctx.doc.revision();
        ctx.doc.edit(label, |rocket| rocket.set_plot_views(views));
        self.own_edits += ctx.doc.revision() - before;
    }

    /// The saved view showing the current plots, if one does.
    fn current_view<'a>(&self, ctx: &'a Ctx) -> Option<(usize, &'a SavedView)> {
        ctx.doc.rocket().plot_views().iter().enumerate().find(|(_, v)| repaired(&v.layout) == self.layout)
    }

    /// A click on an editable panel's chrome: the title and `+ series` open the source picker at the chip, the rest edit the layout.
    fn panel_action(&mut self, panel: usize, action: PanelAction, chip: Rectangle, ctx: &mut Ctx) -> Task<Action<Message>> {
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

    /// Takes `defs` as the flight list. A flight with the same id keeps its results, compare slot and tickets.
    fn adopt(&mut self, defs: &[FlightDef]) {
        let mut old = std::mem::take(&mut self.flights);
        self.flights = defs
            .iter()
            .map(|d| match old.iter().position(|f| f.id == d.id) {
                Some(i) => {
                    let mut f = old.swap_remove(i);
                    f.name = d.name.clone();
                    f.spec = Spec::of(d);
                    f
                }
                None => Flight::from_def(d),
            })
            .collect();
        self.next_id = self.next_id.max(defs.iter().map(|d| d.id).max().map_or(1, |m| m + 1));
        let flights = &self.flights;
        self.selection.retain(|id| flights.iter().any(|f| f.id == id));
        if self.selection.primary().is_none() {
            let first = self.flights[0].id;
            self.select_only(first);
        }
        self.stored = defs.to_vec();
        self.rebuild();
    }

    /// Writes the flight list to the document as one undo step (`key` merges a run of edits, e.g. scrubbing one field, into one),
    /// then adopts what the document kept (it repairs out-of-range values). Does nothing when nothing changed.
    fn commit(&mut self, ctx: &mut Ctx, label: &str, key: Option<&str>) {
        let defs: Vec<FlightDef> = self.flights.iter().map(Flight::def).collect();
        if defs == self.stored {
            return;
        }
        let before = ctx.doc.revision();
        let write = |rocket: &mut Rocket| rocket.set_flights(defs);
        match key {
            Some(key) => ctx.doc.edit_merging(label, key, write),
            None => ctx.doc.edit(label, write),
        }
        self.own_edits += ctx.doc.revision() - before;
        let kept = ctx.doc.rocket().flights().to_vec();
        self.adopt(&kept);
    }

    /// The revision of the rocket a result is compared with: the document's, leaving out this screen's own flight edits.
    pub fn revision(&self, ctx: &Ctx) -> u64 {
        ctx.doc.revision().saturating_sub(self.own_edits)
    }

    /// What a result of a flight with `spec` is compared with: the [`State::revision`]; for a flight on the CFD table the keys of
    /// the tables it flies on (storing a table is not a document revision), so a new solve makes that flight stale; and the
    /// terrain it would fly over now, so the arrival of its site's terrain (or terrain switched on or off) makes it stale.
    pub fn stamp(&self, ctx: &Ctx, spec: &Spec) -> u64 {
        let mut stamp = self.revision(ctx);
        #[cfg(feature = "cfd")]
        if spec.drag == bowshock_model::DragSource::CfdTable && ctx.cfd_enabled() {
            let rocket = ctx.doc.rocket();
            let keys = (1..=rocket.stages().len().max(1)).fold(0xcbf2_9ce4_8422_2325u64, |h, stage| {
                let key = rocket.cfd_table(stage as u32).map_or(0, |t| t.key);
                (h ^ key).wrapping_mul(0x0000_0100_0000_01b3)
            });
            stamp = stamp.wrapping_add(keys | 1);
        }
        if let (Some(terrain), _) = self.terrain_for(ctx, spec) {
            stamp = stamp.wrapping_add(terrain.id().wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        }
        stamp
    }

    pub fn flight(&self, id: FlightId) -> Option<&Flight> {
        self.flights.iter().find(|f| f.id == id)
    }

    /// For each flight, whether it has a result or is flying now (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn launched(&self) -> Vec<bool> {
        self.flights.iter().map(|f| f.running || f.run.is_some()).collect()
    }

    /// The id of the selected flight (the reference of a comparison, and the one the Conditions panel shows first).
    pub fn selected_id(&self) -> FlightId {
        self.selected_flight().id
    }

    pub fn selected_flight(&self) -> &Flight {
        self.flight(self.primary()).unwrap_or(&self.flights[0])
    }

    /// The flight the Map view's dispersion study is about: the reference of the flights on show (a selected flight that is not
    /// ticked is not on the map, so its study would not be drawn). `None` with nothing on show.
    fn map_flight(&self) -> Option<&Flight> {
        self.shown.ids.get(self.shown.reference).and_then(|id| self.flight(*id))
    }

    /// The flights the Conditions panel edits: the selected one and those selected with it, in list order.
    pub fn edit_ids(&self) -> Vec<FlightId> {
        let ids = self.selection.ids_in_order(&self.flight_ids());
        if ids.is_empty() {
            vec![self.selected_flight().id]
        } else {
            ids
        }
    }

    /// [`Self::edit_ids`] as flights.
    pub fn edit_flights(&self) -> Vec<&Flight> {
        self.edit_ids().into_iter().filter_map(|id| self.flight(id)).collect()
    }

    /// Whether `id` is in the edit selection.
    fn is_selected(&self, id: FlightId) -> bool {
        self.selection.contains(id)
    }

    /// The flights in list order.
    pub fn flight_ids(&self) -> Vec<FlightId> {
        self.flights.iter().map(|f| f.id).collect()
    }

    /// The selected (reference) flight's id: the primary of the selection, which is never empty.
    pub fn primary(&self) -> FlightId {
        self.selection.primary().unwrap_or(self.flights[0].id)
    }

    /// Makes `id` the only selected flight.
    pub fn select_only(&mut self, id: FlightId) {
        self.selection.only(Some(id));
    }

    /// Changes the edit selection by a click on `id`. A toggle never empties the selection; a range runs from the last flight
    /// clicked to `id`, in list order, and `id` becomes the selected (reference) flight.
    fn pick(&mut self, id: FlightId, how: PickMode) {
        if self.flight(id).is_none() {
            return;
        }
        let order = self.flight_ids();
        match how {
            PickMode::Only => self.select_only(id),
            PickMode::Toggle => {
                self.selection.toggle(id, false);
            }
            PickMode::Range => self.selection.range(id, &order, false),
            PickMode::AddRange => self.selection.range(id, &order, true),
        }
    }

    /// Flights ticked for comparison.
    pub fn ticked(&self) -> usize {
        self.flights.iter().filter(|f| f.slot.is_some()).count()
    }

    /// Recomputes what the plots and ground track show.
    pub fn rebuild(&mut self) {
        // Comparing, the plots show every ticked flight that has run; otherwise the selected one, so they are never another
        // flight's than the one the panels beside them are about.
        let compare = self.ticked() >= 2;
        let primary = self.primary();
        let mut order: Vec<&Flight> = if compare {
            self.flights.iter().filter(|f| f.slot.is_some() && f.run.is_some()).collect()
        } else {
            self.flights.iter().filter(|f| f.id == primary && f.run.is_some()).collect()
        };
        order.sort_by_key(|f| f.slot);
        order.truncate(MAX_COMPARED);
        let entries: Vec<Entry> = order
            .iter()
            .filter_map(|f| {
                let run = f.run.as_ref()?;
                let color = SeriesColor::Series(f.slot.unwrap_or(1));
                Some(Entry { name: &f.name, color, run })
            })
            .collect();
        let ids: Vec<FlightId> = order.iter().map(|f| f.id).collect();
        // The reference is the selected flight when it is on show, else the first.
        let reference = ids.iter().position(|id| *id == self.primary()).unwrap_or(0);

        let group = plots::group_with(&entries, reference, self.units, &self.layout, self.bands.stable, self.dropped);
        let ground =
            if entries.is_empty() { GroundTrack { units: self.units, ..GroundTrack::default() } } else { plots::ground(&entries, reference, self.units) };
        if let Some(g) = group.as_ref() {
            self.plot.set_full(g.x_extent());
        }
        let has_dropped = entries.iter().any(|e| !e.run.result.branches.is_empty());
        // `entries` borrows the flights; end it before assigning.
        drop(entries);
        self.shown = Shown { ids, reference, compare, group, ground, has_dropped };
    }

    /// Starts the simulation of flight `id` on a worker thread.
    pub fn launch(&mut self, id: FlightId, ctx: &Ctx) -> Task<Action<Message>> {
        let Some(spec) = self.flight(id).map(|f| f.spec.clone()) else { return Task::none() };
        let revision = self.stamp(ctx, &spec);
        let (terrain, flat_ground) = self.terrain_for(ctx, &spec);
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return Task::none() };
        let (mut input, delay) = match bowshock_app_core::flight::prepare(ctx, &spec) {
            Ok(prepared) => prepared,
            Err(message) => {
                flight.error = Some(message);
                flight.running = false;
                return Task::none();
            }
        };
        // Unique across the whole process, so a result from a document that was since reloaded (flights rebuilt with ticket 0)
        // can never match a new run.
        flight.ticket = NEXT_TICKET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        flight.running = true;
        flight.error = None;
        let (ticket, dt) = (flight.ticket, input.dt);
        input.terrain = terrain;
        let input = Arc::new(input);
        let flown = input.clone();
        Task::perform(compute(input), move |outcome| {
            Action::Own(Message::Done(Box::new(Done {
                flight: id,
                ticket,
                spec: spec.clone(),
                revision,
                flat_ground,
                delay,
                dt,
                outcome,
                input: flown.clone(),
            })))
        })
    }

    fn launch_all(&mut self, ids: Vec<FlightId>, ctx: &mut Ctx) -> Task<Action<Message>> {
        let task = Task::batch(ids.iter().map(|&id| self.launch(id, ctx)));
        // The run's report (the toast away from this screen): flying flights are pending, ones that could not start carry why.
        let lines = ids
            .iter()
            .filter_map(|&id| self.flight(id))
            .map(|f| RunLine { id: f.id, name: f.name.clone(), outcome: (!f.running).then(|| Err(f.error.clone().unwrap_or_default())) })
            .collect();
        ctx.start_run(lines);
        task
    }

    /// Handles one of the screen's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            // A flight that cannot fly says why in the centre (and in the run toast away from this screen), once.
            Message::Run => {
                let ids = self.edit_ids();
                let task = self.launch_all(ids, ctx);
                self.rebuild();
                return task;
            }
            Message::RunAll => {
                let ids = self.flights.iter().map(|f| f.id).collect();
                let task = self.launch_all(ids, ctx);
                self.rebuild();
                return task;
            }
            Message::Done(done) => {
                let (input, ticket) = (done.input.clone(), done.ticket);
                if let Some((id, outcome)) = self.finished(*done) {
                    let flown = outcome.is_ok();
                    ctx.finish_run_line(id, outcome);
                    // The uncertainty study starts once the flight itself is on screen, so it never delays a result.
                    if flown {
                        return self.start_band(id, ticket, input);
                    }
                }
            }
            Message::Band(done) => self.band_finished(done),
            Message::Click(id) => {
                self.pick(id, PickMode::from_modifiers(self.modifiers.unwrap_or(ctx.env.drive_modifiers)));
                self.rebuild();
            }
            Message::Modifiers(modifiers) => self.modifiers = Some(modifiers),
            Message::SelectAll => {
                let order = self.flight_ids();
                self.selection.select_all(&order);
            }
            Message::Tick(id) => self.tick_flight(id, ctx),
            Message::AddFlight => {
                let spec = self.selected_flight().spec.clone();
                let id = self.next_id;
                self.next_id += 1;
                self.flights.push(Flight::new(id, format!("Flight {}", self.flights.len() + 1), spec));
                self.select_only(id);
                self.commit(ctx, "Add flight", None);
            }
            Message::RemoveFlight => {
                let ids = self.edit_ids();
                if ids.len() < self.flights.len() {
                    self.flights.retain(|f| !ids.contains(&f.id));
                    let first = self.flights[0].id;
                    self.select_only(first);
                    self.commit(ctx, if ids.len() > 1 { "Remove flights" } else { "Remove flight" }, None);
                } else if self.flights.len() == 1 {
                    ctx.notify("The last flight cannot be removed");
                } else {
                    ctx.notify("At least one flight must stay");
                }
            }
            Message::PerConfiguration => return self.per_configuration(ctx),
            // Dispersion is Analyze's: the ground track links there.
            Message::OpenDispersion => {
                return Task::batch([
                    Task::done(Action::Request(Request::Mode(AppMode::Analyze))),
                    Task::done(Action::Request(Request::ShowAnalysis(bowshock_app_core::aero::Analysis::Dispersion))),
                ]);
            }
            Message::OpenDelay => {
                let Some(mount) = bowshock_app_core::flight::first_mount_of(ctx.doc.rocket()) else { return Task::none() };
                return Task::batch([
                    Task::done(Action::Request(Request::ChromeSelectIssue(Some(mount.id), None))),
                    Task::done(Action::Request(Request::InspectorRevealMotor)),
                ]);
            }
            Message::GoBuild => return Task::done(Action::Request(Request::Mode(AppMode::Build))),
            Message::Edit(edit) => {
                // One undo step per field and selection: scrubbing the wind is one step, changing the motor afterwards another.
                // With several flights selected the edit sets the field on every one of them.
                let ids = self.edit_ids();
                let (label, key) = match ids.as_slice() {
                    [id] if edit.named() => (edit.title(), format!("flight:{id}:{}", edit.label())),
                    [id] => ("Edit flight".to_string(), format!("flight:{id}:{}", edit.label())),
                    _ => {
                        let joined: Vec<String> = ids.iter().map(ToString::to_string).collect();
                        (format!("Set {} on {} flights", edit.label(), ids.len()), format!("flights:{}:{}", joined.join(","), edit.label()))
                    }
                };
                self.edit(edit, &ids);
                self.commit(ctx, &label, Some(&key));
            }
            Message::Plot(PlotMessage::Panel(panel, action, chip)) => return self.panel_action(panel, action, chip, ctx),
            Message::Plot(m) => {
                self.plot.update(m);
                self.replay_follows_crosshair();
            }
            Message::Replay(m) => {
                let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
                if let Some(t) = self.replay.update(m, &flights, reference) {
                    self.plot.set_hover(Some(t));
                }
            }
            Message::Layout(edit) => self.edit_layout(edit, ctx),
            Message::PickerQuery(query) => {
                if let Some(picker) = &mut self.picker {
                    picker.query = query;
                }
            }
            Message::ClosePicker => self.picker = None,
            Message::KeepPicker => {}
            Message::Dropped(on) => {
                self.dropped = on;
                self.rebuild();
            }
            Message::WindTable(open) => self.wind_open = open,
            Message::SiteMenu(open) => {
                self.site_menu = open.then(String::new);
                self.site_rename = None;
                self.site_notice = None;
                if open {
                    // A hand edit of the file shows up the next time the picker opens.
                    ctx.user_sites.reload();
                    return iced::widget::operation::focus(left::SITE_SEARCH_ID);
                }
            }
            Message::SiteQuery(query) => {
                if let Some(q) = &mut self.site_menu {
                    *q = query;
                }
            }
            Message::PickSite(pick) => {
                self.site_menu = None;
                self.site_rename = None;
                let copy = match pick {
                    SitePick::BuiltIn(i) => sites::sites().get(i).map(sites::LaunchSite::copy),
                    SitePick::User(i) => ctx.user_sites.sites().get(i).map(bowshock_app_core::user_sites::UserSite::copy),
                    SitePick::Rocket(copy) => Some(copy),
                };
                if let Some(copy) = copy {
                    return self.update(Message::Edit(Edit::Site(copy)), ctx);
                }
            }
            Message::SaveSiteOpen(place) => {
                // A site the rocket carries is saved under its own name at once; only a refusal (the name is taken) asks again.
                let named = !place.name.is_empty();
                self.site_save = Some(SaveSite { name: place.name.clone(), place, error: None });
                if named {
                    return self.update(Message::SaveSiteCommit, ctx);
                }
                return iced::widget::operation::focus(left::SITE_SAVE_ID);
            }
            Message::SaveSiteName(name) => {
                if let Some(save) = &mut self.site_save {
                    save.name = name;
                    save.error = None;
                }
            }
            Message::SaveSiteCancel => self.site_save = None,
            Message::SaveSiteCommit => {
                let Some(save) = self.site_save.take() else { return Task::none() };
                let site =
                    bowshock_app_core::user_sites::UserSite { name: save.name.clone(), ..bowshock_app_core::user_sites::UserSite::from_copy(&save.place) };
                // A name that is one of the user's replaces that site's place.
                match ctx.user_sites.save(site) {
                    Ok(()) => {
                        let saved = ctx.user_sites.find(&save.name).and_then(|i| ctx.user_sites.sites().get(i));
                        if let Some(copy) = saved.map(bowshock_app_core::user_sites::UserSite::copy) {
                            return self.update(Message::Edit(Edit::Named(copy)), ctx);
                        }
                    }
                    Err(e) => self.site_save = Some(SaveSite { error: Some(e.to_string()), ..save }),
                }
            }
            Message::SiteUpdate(place) => {
                let site = bowshock_app_core::user_sites::UserSite::from_copy(&place);
                match ctx.user_sites.save(site) {
                    Ok(()) => {
                        let saved = ctx.user_sites.find(&place.name).and_then(|i| ctx.user_sites.sites().get(i));
                        if let Some(copy) = saved.map(bowshock_app_core::user_sites::UserSite::copy) {
                            return self.update(Message::Edit(Edit::Named(copy)), ctx);
                        }
                    }
                    Err(e) => self.site_notice = Some(e.to_string()),
                }
            }
            Message::SiteRename(i) => {
                self.site_notice = None;
                self.site_rename = ctx.user_sites.sites().get(i).map(|s| (i, s.name.clone()));
                return iced::widget::operation::focus(left::SITE_RENAME_ID);
            }
            Message::SiteRenameInput(text) => {
                if let Some((_, buffer)) = &mut self.site_rename {
                    *buffer = text;
                }
            }
            Message::SiteRenameCancel => self.site_rename = None,
            Message::SiteRenameCommit => {
                if let Some((i, name)) = self.site_rename.take() {
                    match ctx.user_sites.rename(i, &name) {
                        Ok(()) => self.site_notice = None,
                        Err(e) => {
                            self.site_notice = Some(e.to_string());
                            self.site_rename = Some((i, name));
                        }
                    }
                }
            }
            Message::SiteDelete(i) => {
                self.site_rename = None;
                self.site_notice = ctx.user_sites.remove(i).err().map(|e| e.to_string());
            }
            Message::WindLevel(i) => self.wind_level = i,
            Message::CoordInput(lon, text) => {
                self.coord_editing = Some((lon, self.primary()));
                self.coord_text[usize::from(lon)] = text;
            }
            Message::CoordCommit => {
                if let Some((lon, _)) = self.coord_editing.take() {
                    let text = self.coord_text[usize::from(lon)].trim();
                    let value = if text.is_empty() { Some(None) } else { text.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some) };
                    if let Some(value) = value {
                        let edit = if lon { Edit::Longitude(value) } else { Edit::Latitude(value) };
                        return self.update(Message::Edit(edit), ctx);
                    }
                }
            }
            Message::Ignore => {}
            Message::ForecastOpen(open) => {
                self.forecast = open.then(|| ForecastRow { time: forecast::next_local_hour(), temperature: true, busy: false, error: None });
            }
            Message::ForecastTime(time) => {
                if let Some(row) = &mut self.forecast {
                    row.time = time;
                }
            }
            Message::ForecastTemperature(on) => {
                if let Some(row) = &mut self.forecast {
                    row.temperature = on;
                }
            }
            Message::ForecastFetch => return self.fetch_forecast(),
            Message::ForecastDone(result) => {
                let Some(row) = &mut self.forecast else { return Task::none() };
                row.busy = false;
                match result {
                    Ok(f) => {
                        let temperature = row.temperature.then_some(f.temperature_k).flatten();
                        self.forecast = None;
                        let edit = Edit::Forecast { speed: f.ground.speed, from: f.ground.from, levels: f.levels, temperature, source: f.source };
                        return self.update(Message::Edit(edit), ctx);
                    }
                    Err(e) => row.error = Some(e),
                }
            }
            Message::Ground(GroundMessage::Region(region)) => self.imagery.set_map_region(region),
            Message::Backdrop(backdrop) => self.backdrop = backdrop,
            Message::Terrain(site, key, outcome) => self.terrains.arrived(site, key, outcome),
            Message::TerrainBuilt(site, terrain) => self.terrains.built(site, terrain),
            Message::SiteFromTerrain => {
                let base = self.selected_flight().spec.location.and_then(|s| self.terrains.of(s)).map(|t| t.base());
                if let Some(base) = base {
                    return self.update(Message::Edit(Edit::SiteAltitude(base.round())), ctx);
                }
            }
            Message::Imagery(serial, key, outcome) => self.imagery.arrived(serial, key, outcome),
            Message::Ground(GroundMessage::Hover(t)) => {
                self.plot.set_hover(t);
                self.replay_follows_crosshair();
            }
            Message::View(view) => {
                if view != CentreView::ThreeD {
                    self.replay.pause();
                }
                self.view = view;
                self.sync_replay(ctx);
            }
            Message::ConditionsOpen(open) => self.conditions_open = open,
            Message::SummaryOpen(open) => self.summary_open = open,
            Message::Section(m) => self.results.update(m),
            Message::Disclose(key) => self.disclosed.toggle(key),
            Message::PickX => {
                self.picker = Some(Picker { panel: 0, mode: Mode::X, at: Point::new(8.0, 8.0), query: String::new() });
                return iced::widget::operation::focus(picker::SEARCH_ID);
            }
            Message::ApplyView(i) => {
                if let Some(view) = ctx.doc.rocket().plot_views().get(i) {
                    let next = repaired(&view.layout);
                    self.picker = None;
                    self.commit_layout(next, "Apply plot view", ctx);
                }
            }
            Message::StartSaveView => {
                self.naming_view = Some(String::new());
                return iced::widget::operation::focus(VIEW_NAME_ID);
            }
            Message::ViewName(name) => {
                if let Some(buffer) = &mut self.naming_view {
                    *buffer = name;
                }
            }
            Message::CancelSaveView => self.naming_view = None,
            Message::CommitSaveView => {
                let name = self.naming_view.take().map(|n| n.trim().to_string()).unwrap_or_default();
                if !name.is_empty() {
                    let mut views = ctx.doc.rocket().plot_views().to_vec();
                    let view = SavedView { name, layout: self.stored_layout.clone() };
                    match views.iter_mut().find(|v| v.name == view.name) {
                        Some(existing) => *existing = view,
                        None => views.push(view),
                    }
                    self.commit_views(views, "Save plot view", ctx);
                }
            }
            Message::DeleteView(i) => {
                let mut views = ctx.doc.rocket().plot_views().to_vec();
                if i < views.len() {
                    views.remove(i);
                    self.commit_views(views, "Delete plot view", ctx);
                }
            }
            Message::Ground(GroundMessage::Select(i)) => {
                // The landing of a dropped stage selects the flight it was dropped from.
                let flight = self.shown.ground.tracks.get(i).and_then(|t| t.dropped.as_ref()).map_or(i, |d| d.of);
                if let Some(id) = self.shown.ids.get(flight).copied() {
                    self.select_only(id);
                    self.rebuild();
                }
            }
            Message::Seek(t) => {
                self.plot.set_hover(Some(t));
                self.replay_follows_crosshair();
            }
            Message::StartRename(id) => {
                if let Some(flight) = self.flight(id) {
                    self.renaming = Some((id, flight.name.clone()));
                    self.select_only(id);
                    self.rebuild();
                    return iced::widget::operation::focus(left::RENAME_ID).chain(iced::widget::operation::text_input::select_all(left::RENAME_ID));
                }
            }
            Message::RenameInput(text) => {
                if let Some((_, buffer)) = &mut self.renaming {
                    *buffer = text;
                }
            }
            Message::CancelRename => self.renaming = None,
            Message::CommitRename => {
                if let Some((id, name)) = self.renaming.take() {
                    let name = name.trim().to_string();
                    if let Some(flight) = self.flights.iter_mut().find(|f| f.id == id).filter(|f| !name.is_empty() && f.name != name) {
                        flight.name = name;
                        self.commit(ctx, "Rename flight", None);
                    }
                }
            }
        }
        Task::none()
    }

    /// Stores a finished run. Returns the flight and how it ended for the run report, or `None` when the result is stale.
    pub fn finished(&mut self, done: Done) -> Option<(FlightId, Result<RunSummary, String>)> {
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == done.flight) else {
            return Some((done.flight, Err("The flight was removed".to_string())));
        };
        if flight.ticket != done.ticket {
            return None;
        }
        flight.running = false;
        let outcome = match done.outcome {
            Ok((result, took)) => {
                let s = &result.summary;
                let summary = RunSummary { apogee: s.apogee, max_speed: s.max_velocity, flight_time: s.flight_time };
                let times = Times::of(&result);
                let notices = bowshock_app_core::envelope::notices(&done.input.vehicle, &result);
                flight.run = Some(Run {
                    spec: done.spec,
                    revision: done.revision,
                    flat_ground: done.flat_ground,
                    result,
                    took,
                    dt: done.dt,
                    delay: done.delay,
                    times,
                    ticket: done.ticket,
                    notices,
                    band: None,
                    band_running: false,
                });
                flight.error = None;
                Ok(summary)
            }
            Err(message) => {
                flight.error = Some(message.clone());
                Err(message)
            }
        };
        self.rebuild();
        Some((done.flight, outcome))
    }

    /// Starts the uncertainty study of the run of flight `id` that launch `ticket` flew, on a worker thread.
    fn start_band(&mut self, id: FlightId, ticket: u64, input: Arc<bowshock_sim::SimInput>) -> Task<Action<Message>> {
        let Some(run) = self.flights.iter_mut().find(|f| f.id == id).and_then(|f| f.run.as_mut()).filter(|r| r.ticket == ticket) else {
            return Task::none();
        };
        run.band_running = true;
        bowshock_app_core::worker::perform(
            move || bowshock_app_core::uncertainty::band(&input, bowshock_app_core::uncertainty::RUNS),
            move |band| Action::Own(Message::Band(BandDone { flight: id, ticket, band })),
        )
    }

    /// Stores a finished study on the run it was flown for; a run that has been replaced since has no use for it.
    fn band_finished(&mut self, done: BandDone) {
        let Some(run) = self.flights.iter_mut().find(|f| f.id == done.flight).and_then(|f| f.run.as_mut()).filter(|r| r.ticket == done.ticket) else {
            return;
        };
        run.band_running = false;
        run.band = done.band;
    }

    /// Ticks or unticks `id`. A fifth tick is refused; the colour slot stays with the flight until it is unticked.
    fn tick_flight(&mut self, id: FlightId, ctx: &mut Ctx) {
        let used: Vec<u8> = self.flights.iter().filter_map(|f| f.slot).collect();
        let free = (1..=MAX_COMPARED as u8).find(|s| !used.contains(s));
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return };
        match (flight.slot, free) {
            (Some(_), _) => flight.slot = None,
            (None, Some(slot)) => flight.slot = Some(slot),
            (None, None) => {
                ctx.notify(format!("Compare up to {MAX_COMPARED} flights: untick one first"));
                return;
            }
        }
        self.rebuild();
    }

    /// One flight per configuration of the document that has none yet, then ticks the first four configurations' flights and
    /// runs them (ConfigPicker, "In other modes": the quickest way to compare motors).
    fn per_configuration(&mut self, ctx: &mut Ctx) -> Task<Action<Message>> {
        let rocket = ctx.doc.rocket();
        let configs: Vec<(u64, String)> = rocket.configurations().iter().filter_map(|c| Some((c.id, rocket.configuration_name(c.id)?))).collect();
        if configs.len() < 2 {
            ctx.notify("The rocket has only one configuration");
            return Task::none();
        }
        let base = Spec { motor: MotorChoice::Active, ..self.selected_flight().spec.clone() };
        let mut chosen = Vec::new();
        for (config, name) in configs {
            let existing = self.flights.iter().find(|f| f.spec.motor == MotorChoice::Config(config)).map(|f| f.id);
            let id = existing.unwrap_or_else(|| {
                let id = self.next_id;
                self.next_id += 1;
                self.flights.push(Flight::new(id, name, Spec { motor: MotorChoice::Config(config), delay: None, ..base.clone() }));
                id
            });
            chosen.push(id);
        }
        chosen.truncate(MAX_COMPARED);
        for f in &mut self.flights {
            f.slot = None;
        }
        for (i, id) in chosen.iter().enumerate() {
            if let Some(f) = self.flights.iter_mut().find(|f| f.id == *id) {
                f.slot = Some(i as u8 + 1);
            }
        }
        self.select_only(chosen[0]);
        self.commit(ctx, "Add flights", None);
        let task = self.launch_all(chosen, ctx);
        self.rebuild();
        task
    }

    /// Applies `edit` to the conditions of every flight in `ids`.
    fn edit(&mut self, edit: Edit, ids: &[FlightId]) {
        if matches!(edit, Edit::Site(_) | Edit::Named(_)) {
            self.site_left = None;
        }
        let mut left = None;
        for flight in self.flights.iter_mut().filter(|f| ids.contains(&f.id)) {
            let spec = &mut flight.spec;
            let before = (spec.location, spec.site_altitude);
            let (wind_before, temperature_before) = ((spec.wind_speed, spec.wind_from, spec.wind_levels.clone()), spec.temperature);
            match &edit {
                Edit::RailLength(v) => spec.rail_length = v.max(0.05),
                Edit::LaunchAngle(v) => spec.launch_angle = v.clamp(0.0, 70f64.to_radians()),
                Edit::Wind(v) => spec.wind_speed = v.max(0.0),
                Edit::WindFrom(v) => spec.wind_from = v.rem_euclid(std::f64::consts::TAU),
                Edit::Turbulence(t) => spec.turbulence = *t,
                #[cfg(feature = "cfd")]
                Edit::Drag(d) => spec.drag = *d,
                Edit::SiteAltitude(v) => spec.site_altitude = v.clamp(-400.0, 6000.0),
                Edit::Temperature(v) => spec.temperature = v.clamp(220.0, 330.0),
                Edit::FieldRadius(v) => spec.field_radius = v.max(1.0),
                Edit::WindLevels(levels) => spec.wind_levels = bowshock_model::sanitized_levels(levels),
                Edit::Latitude(lat) => {
                    spec.location = lat.filter(|v| v.is_finite()).map(|latitude| bowshock_model::Location {
                        latitude: latitude.clamp(-90.0, 90.0),
                        longitude: spec.location.map_or(0.0, |l| l.longitude),
                    })
                }
                Edit::Longitude(lon) => {
                    spec.location = lon.filter(|v| v.is_finite()).map(|longitude| bowshock_model::Location {
                        latitude: spec.location.map_or(0.0, |l| l.latitude),
                        longitude: (longitude + 180.0).rem_euclid(360.0) - 180.0,
                    })
                }
                Edit::AirStart(start) => {
                    spec.air_start = start.map(|a| bowshock_model::AirStart { altitude: a.altitude.clamp(0.0, 30_000.0), speed: a.speed.clamp(0.0, 2000.0) });
                }
                Edit::Site(site) => {
                    spec.site_altitude = site.altitude;
                    spec.location = Some(bowshock_model::Location { latitude: site.latitude, longitude: site.longitude });
                    spec.site = Some(site.clone());
                    if (spec.temperature - 288.15).abs() < 1e-9 {
                        spec.temperature = sites::isa_temperature(site.altitude);
                        // The value is the site's, not one anyone typed or imported.
                        spec.provenance.0.temperature = None;
                    }
                }
                Edit::Named(site) => {
                    if sites::is_at(site, spec.location, spec.site_altitude) {
                        spec.site = Some(site.clone());
                    }
                }
                Edit::Forecast { speed, from, levels, temperature, source } => {
                    spec.wind_speed = speed.max(0.0);
                    spec.wind_from = from.rem_euclid(std::f64::consts::TAU);
                    spec.wind_levels = bowshock_model::sanitized_levels(levels);
                    spec.provenance.0.wind = Some(source.clone());
                    if let Some(t) = temperature {
                        spec.temperature = t.clamp(220.0, 330.0);
                        spec.provenance.0.temperature = Some(source.clone());
                    }
                }
            }
            // A value changed by hand is typed, whatever set it before. A value an edit leaves as it was keeps its source (a field
            // committed unchanged is not an edit), and a named site says where its place came from itself.
            if !matches!(edit, Edit::Forecast { .. }) {
                let provenance = &mut spec.provenance.0;
                if (spec.wind_speed, spec.wind_from, &spec.wind_levels) != (wind_before.0, wind_before.1, &wind_before.2) {
                    provenance.wind = Some(bowshock_model::ValueSource::typed());
                }
                if spec.temperature != temperature_before && !matches!(edit, Edit::Site(_)) {
                    provenance.temperature = Some(bowshock_model::ValueSource::typed());
                }
                if (spec.location, spec.site_altitude) != before {
                    provenance.site = (!matches!(edit, Edit::Site(_))).then(bowshock_model::ValueSource::typed);
                }
            }
            // Typing another altitude or place leaves the named site: the copy would no longer say where the flight is.
            if !matches!(edit, Edit::Site(_)) && (spec.location, spec.site_altitude) != before {
                if let Some(c) = spec.site.take().filter(|c| c.origin == bowshock_model::SiteOrigin::User) {
                    left = Some(c.name);
                }
            }
        }
        if left.is_some() {
            self.site_left = left;
        }
    }

    /// The shortcut `key` maps to on this screen, if any. Only called for keys no widget handled. `F5` and `Esc` are global; the
    /// plots take `Enter` and `Esc` themselves while the cursor is over them, and `Enter` zooms to the band from anywhere else.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, _ctx: &Ctx) -> Option<Message> {
        if self.naming_view.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::CancelSaveView);
        }
        if self.renaming.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::CancelRename);
        }
        if matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            if self.site_rename.is_some() {
                return Some(Message::SiteRenameCancel);
            }
            if self.site_save.is_some() {
                return Some(Message::SaveSiteCancel);
            }
        }
        // Cmd/Ctrl+A selects every flight (a focused text field takes the key first, so this is only reached from the list).
        if let keyboard::Key::Character(c) = key {
            if modifiers.command() && !modifiers.shift() && c.eq_ignore_ascii_case("a") {
                return Some(Message::SelectAll);
            }
        }
        if let Some(m) = self.replay_key(key, modifiers) {
            return Some(Message::Replay(m));
        }
        let enter = matches!(key, keyboard::Key::Named(keyboard::key::Named::Enter));
        (enter && modifiers.is_empty() && self.plot.can_zoom_in()).then_some(Message::Plot(PlotMessage::ZoomIn))
    }

    /// The 3D replay's keys, while it shows: Space plays or pauses, ←/→ step 0.1 s (1 s with Shift), Page Up/Down jump to the
    /// previous/next event, Home/End go to the launch/the end.
    fn replay_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<replay::ReplayMsg> {
        use keyboard::key::Named;
        use replay::ReplayMsg;
        if self.view != CentreView::ThreeD || modifiers.command() || modifiers.alt() || modifiers.control() {
            return None;
        }
        let step = if modifiers.shift() { 1.0 } else { 0.1 };
        let keyboard::Key::Named(named) = key else { return None };
        Some(match named {
            Named::Space => ReplayMsg::Play(!self.replay.playing),
            Named::ArrowLeft => ReplayMsg::Step(-step),
            Named::ArrowRight => ReplayMsg::Step(step),
            Named::PageUp => ReplayMsg::Event(false),
            Named::PageDown => ReplayMsg::Event(true),
            Named::Home => ReplayMsg::Seek(0.0),
            Named::End => ReplayMsg::Seek(f64::MAX),
            _ => return None,
        })
    }

    /// Advances animations (called on frame ticks while [`animating`](Self::animating)): the replay's playback, which carries
    /// the plots' crosshair and the map's marker with it.
    pub fn tick(&mut self, now: Instant) {
        if self.view != CentreView::ThreeD {
            return;
        }
        let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
        if let Some(t) = self.replay.tick(now, &flights, reference) {
            self.plot.set_hover(Some(t));
        }
    }

    /// Whether the screen needs frame ticks: while the replay plays.
    pub fn animating(&self) -> bool {
        self.view == CentreView::ThreeD && self.replay.playing
    }

    /// The screen: flights and conditions | the view switcher and the big view | the summary. The key numbers strip over the
    /// centre shows only while the summary is hidden: with it open, the summary is where each number is.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let left = container(left::view(self, ctx)).width(RAIL_W + BIN_W).height(Fill).style(theme::panel);
        let mut over: Vec<Element<'a, Message>> = Vec::new();
        if !self.summary_open {
            over.push(results::key_strip(self, ctx));
        }
        over.push(self.switcher(ctx));
        over.push(self.centre_view(ctx));
        let centre = container(column(over).height(Fill)).width(Fill).height(Fill).style(bowshock_ui::widgets::plot::surface);
        let right: Element<'a, Message> = if self.summary_open {
            container(results::view(self, ctx)).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed()
        } else {
            let show: Element<'a, Message> = icon_button(Mark::ChevronLeft, "Show summary").on_press(Message::SummaryOpen(true)).width(24).into();
            container(show).width(28).height(Fill).padding([SPACE_2, 2.0]).style(theme::panel).boxed()
        };
        let screen = row![left, centre, right].height(Fill);
        screen.boxed()
    }

    /// `Plots | Map | 3D | Table`: which view fills the centre, and at the right whether what it shows is out of date.
    fn switcher<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let options = [(CentreView::Plots, "Plots"), (CentreView::Map, "Map"), (CentreView::ThreeD, "3D"), (CentreView::Table, "Table")];
        let views = segmented_dense(&options, self.view, Message::View, Dense { height: 24.0, pad: 6.0, size: 12.0 }, false);
        let mut items: Vec<Element<'a, Message>> = vec![views, Space::new().width(Fill).boxed()];
        // With the summary open its head says it (and the row of the flight); the note is for the centre alone.
        if !self.summary_open {
            items.extend(self.stale_note(ctx));
        }
        container(row(items).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).boxed()
    }

    /// The big centre view the switcher chose. Nothing is drawn before the selected flight has run (the map included: its
    /// wind arrow and field ring say nothing a run has not made).
    fn centre_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if self.shown.group.is_none() {
            return self.placeholder(ctx);
        }
        match self.view {
            CentreView::Plots => self.plots_view(ctx),
            CentreView::Map => map::view(self, ctx),
            CentreView::Table => table::view(self, ctx),
            CentreView::ThreeD => {
                let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
                if flights.is_empty() {
                    self.placeholder(ctx)
                } else {
                    let note = self.imagery_note(self.terrain_line(ctx));
                    self.replay.view(&flights, reference, self.imagery.ground(), note, ctx).map(Message::Replay).boxed()
                }
            }
        }
    }

    /// The satellite imagery's credit, `terrain` (the terrain's credit or how it is doing) and how the imagery's loading is going,
    /// one per line, for the views they lie under.
    pub fn imagery_note(&self, terrain: Option<String>) -> Option<String> {
        let lines: Vec<String> = [self.imagery.credit(), terrain, self.imagery.status()].into_iter().flatten().collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The 3D replay's line on its terrain: the credit when it draws the site's terrain, else how loading it is going; `None`
    /// with terrain off or no location.
    pub fn terrain_line(&self, ctx: &Ctx) -> Option<String> {
        let site = Self::terrain_site(ctx, self.site())?;
        match self.terrains.of(site) {
            Some(_) => Some(imagery::Source::Terrarium.credit().to_string()),
            None => self.terrains.status(site),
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
        let mut add = icon_button(Mark::Plus, "Add a plot below the others");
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

    /// The saved views: a menu of them (the one showing lit), `+` to save the current plots as one (a name field while naming)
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
            None => items.push(icon_button(Mark::Plus, "Save these plots as a view").on_press(Message::StartSaveView).into()),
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

/// `layout` as the plots draw it: sources this version does not know, or that cannot share their plot's axis, are left out.
fn repaired(layout: &PlotLayout) -> PlotLayout {
    let mut layout = layout.clone();
    layout::repair(&mut layout);
    layout
}

/// Flies `input` on a worker thread and waits for it without blocking the UI's executor.
async fn compute(input: Arc<bowshock_sim::SimInput>) -> Result<(Arc<FlightResult>, Duration), String> {
    bowshock_app_core::worker::offload(move || {
        let started = Instant::now();
        let result = bowshock_sim::simulate(&input);
        (Arc::new(result), started.elapsed())
    })
    .await
    .ok_or_else(|| STOPPED.to_string())
}

/// What a dead worker thread reports.
const STOPPED: &str = "the simulation stopped unexpectedly";

/// The forecast row of the wind profile: the launch time, whether the forecast sets the temperature, a fetch in flight and the
/// last error.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastRow {
    /// The launch hour, `YYYY-MM-DDTHH:00` in the site's local time.
    time: String,
    /// Use the forecast temperature.
    temperature: bool,
    /// A fetch is running.
    busy: bool,
    /// Why the last fetch failed.
    pub error: Option<String>,
}

impl State {
    /// Starts fetching the forecast for the selected flight's location and the typed hour (see [`forecast::fetch`]).
    fn fetch_forecast(&mut self) -> Task<Action<Message>> {
        let spec = self.selected_flight().spec.clone();
        let Some(row) = &mut self.forecast else { return Task::none() };
        let Some(at) = spec.location else {
            row.error = Some("Set the launch latitude and longitude first".to_string());
            return Task::none();
        };
        row.busy = true;
        row.error = None;
        let (time, altitude) = (row.time.clone(), spec.site_altitude);
        bowshock_app_core::worker::perform(
            move || forecast::fetch(at.latitude, at.longitude, altitude, &time),
            |result| Action::Own(Message::ForecastDone(result.ok_or_else(|| STOPPED.to_string()).and_then(|r| r))),
        )
    }
}

/// The flights the 3D replay shows and the index of the one its camera follows: comparing, every ticked flight with a run in slot
/// order (the reference followed), else the selected flight (`primary`) when it has run.
fn replayed<'a>(flights: &'a [Flight], shown: &Shown, primary: FlightId) -> (Vec<replay::ShownFlight<'a>>, usize) {
    let of = |f: &'a Flight| {
        let run = f.run.as_ref()?;
        Some(replay::ShownFlight { name: &f.name, color: SeriesColor::Series(f.slot.unwrap_or(1)), result: &run.result })
    };
    let find = |id: FlightId| flights.iter().find(|f| f.id == id);
    if !shown.compare {
        let flight = find(primary).or(flights.first());
        return (flight.and_then(of).into_iter().collect(), 0);
    }
    let mut out = Vec::with_capacity(shown.ids.len());
    let mut reference = 0;
    for (i, id) in shown.ids.iter().enumerate() {
        let Some(flight) = find(*id).and_then(of) else { continue };
        if i == shown.reference {
            reference = out.len();
        }
        out.push(flight);
    }
    (out, reference)
}
