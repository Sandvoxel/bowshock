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
//! * **Run all** ([`Message::RunAll`], the top bar's Simulate button and `F5`) flies every flight with
//!   [`bowshock_sim::from_model::sim_input`] on worker threads and shows each result when it lands; **Run selected**
//!   ([`Message::Run`]) flies only the flights selected for editing.
//!   A result whose conditions or document have changed since is *stale* and is drawn in `ink-faint` until it is run again.
//! * **Edit selection**: a click selects one flight, Cmd/Ctrl-click toggles one, Shift-click selects a range (`PickMode`); Cmd/Ctrl+A
//!   selects all. With several selected the Conditions panel edits all of them at once: fields they agree on show the value, the
//!   others the mixed `—`, and an edit sets that field on every selected flight as one undo step. The compare ticks are separate.
//! * **Compare**: ticking two or more flights (up to four, colours `series-1…4` that stay with the flight) overlays them on every
//!   plot and turns the results into a comparison against the reference (the selected flight when ticked).
//! * The plots are [`widgets::plot`](crate::widgets::plot) groups with PlotZoom (drag a band, `Enter` zooms, `Esc` steps back); the
//!   ground track shares the plots' crosshair; every result number moves it to the moment it happened.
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

mod channels;
mod ejection;
pub(crate) mod flight;
mod forecast;
mod format;
mod imagery;
mod keys;
mod layout;
mod left;
mod map;
mod phases;
mod picker;
mod plots;
mod replay;
mod results;
mod rig;
mod ropesim;
pub(crate) mod sites;
mod table;
mod terrain;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use bowshock_motors::MotorDb;
use bowshock_sim::{FlightResult, Turbulence};
use iced::widget::{column, container, row, stack, text, Space};
use iced::{keyboard, Element, Fill, Point, Rectangle, Task, Widget};

use crate::app::selection_set::{MultiSet, PickMode};
use crate::app::{self, Ctx};
use crate::theme::{self, MONO};
use crate::tokens::{BIN_W, RAIL_W, RIGHT_PANEL_W, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use crate::units::UnitSystem;
use crate::widgets::button::{button as push_button, icon_button, Weight};
use crate::widgets::chip::{chip, Severity};
use crate::widgets::glyph::Mark;
use crate::widgets::ground_track::{self, GroundMessage, GroundTrack};
use crate::widgets::plot::{header_parts, legend, PanelAction, PlotGroup, PlotMessage, PlotState, PlotView, SeriesColor};
use crate::widgets::segmented::{segmented_dense, Dense};

use bowshock_model::{FlightDef, PlotLayout, PlotView as SavedView, PlotX, Rocket, StabilityBands};
use flight::{Dispersed, Flight, FlightId, MotorChoice, Run, Spec, Times};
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

/// A collapsible card of the summary panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Card {
    Apogee,
    Ascent,
    Recovery,
    /// The section of dropped stage `i`.
    Branch(usize),
}

/// An edit of the selected flight's conditions.
#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    /// The motor.
    Motor(MotorChoice),
    /// Ejection delay (s).
    Delay(f64),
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
    /// Built-in launch site `i` of [`sites::SITES`]: its altitude and location, and the standard temperature there when the
    /// temperature is still the standard sea-level one.
    Site(usize),
    /// A forecast wind: the ground wind, the levels above it and, when asked for, the forecast temperature (K).
    Forecast { speed: f64, from: f64, levels: Vec<bowshock_model::WindLevel>, temperature: Option<f64> },
}

impl Edit {
    /// What the edit changes, in the words of the undo step (`Set rail length on 3 flights`).
    fn label(&self) -> &'static str {
        match self {
            Edit::Motor(_) => "motor",
            Edit::Delay(_) => "delay",
            Edit::RailLength(_) => "rail length",
            Edit::LaunchAngle(_) => "launch angle",
            Edit::Wind(_) => "wind",
            Edit::WindFrom(_) => "wind from",
            Edit::Turbulence(_) => "turbulence",
            Edit::Drag(_) => "drag source",
            Edit::SiteAltitude(_) => "site altitude",
            Edit::Temperature(_) => "temperature",
            Edit::FieldRadius(_) => "field radius",
            Edit::WindLevels(_) => "wind profile",
            Edit::Latitude(_) | Edit::Longitude(_) => "launch location",
            Edit::AirStart(_) => "air start",
            Edit::Site(_) => "launch site",
            Edit::Forecast { .. } => "forecast wind",
        }
    }

    /// Whether a single flight's undo step names the edit (`Set wind profile`) instead of the generic `Edit flight`.
    fn named(&self) -> bool {
        matches!(self, Edit::WindLevels(_) | Edit::Latitude(_) | Edit::Longitude(_) | Edit::AirStart(_) | Edit::Site(_) | Edit::Forecast { .. })
    }

    /// The undo step of a single flight's edit that [`Edit::named`] names.
    fn title(&self) -> String {
        match self {
            Edit::Forecast { .. } => "Wind from forecast".to_string(),
            other => format!("Set {}", other.label()),
        }
    }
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
    flight: FlightId,
    ticket: u64,
    spec: Spec,
    revision: u64,
    /// Flown over flat ground although the site has a location and terrain is on: its terrain had not arrived yet.
    flat_ground: bool,
    delay: f64,
    dt: f64,
    outcome: Result<(Arc<FlightResult>, Duration), String>,
}

/// A finished dispersion study, as the worker thread reports it.
#[derive(Debug, Clone)]
pub struct DispersionDone {
    flight: FlightId,
    ticket: u64,
    spec: Spec,
    revision: u64,
    outcome: Result<Scatter, String>,
}

/// The landings of a dispersion study: the flight's own, and each released body's by name.
#[derive(Debug, Clone, Default)]
pub struct Scatter {
    landings: Vec<(f64, f64)>,
    bodies: Vec<(String, Vec<(f64, f64)>)>,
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
    /// Fly the flight the Map shows ([`State::map_flight`]) many times with its conditions varied and show where the landings
    /// scatter; a stale result is flown again with the study, which only shows with the run it varies.
    Disperse,
    /// A dispersion study finished on its worker thread.
    Dispersed(Box<DispersionDone>),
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
    /// Collapse an open summary card, or open a collapsed one.
    ToggleCard(Card),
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
struct Shown {
    /// The flights on show, in tick (slot) order; the tracks of `ground` are in the same order.
    ids: Vec<FlightId>,
    /// Index of the reference flight in `ids`.
    reference: usize,
    /// Two or more flights ticked.
    compare: bool,
    /// The plots in the unit set `State::units`, `None` while nothing on show has run.
    group: Option<PlotGroup>,
    /// The ground tracks (the selected flight's wind and field when nothing has run).
    ground: GroundTrack,
    /// A flight on show has a dropped stage: the plots header offers the `Separated bodies` toggle.
    has_dropped: bool,
}

/// The Simulate screen's state.
///
/// The flight list is stored in the document (`Rocket::flights`), so it saves with the file, loads back and undoes. This state
/// mirrors it (and adds the never-saved runtime: results, compare ticks): every change to the list is written to the document by
/// [`State::commit`], and [`State::sync`] (the app calls it after every message) adopts what the document holds when it changed
/// from outside (open, New, undo, redo).
#[derive(Debug)]
pub struct State {
    flights: Vec<Flight>,
    /// The flights selected for editing (Cmd/Ctrl-click, Shift-click): the primary is the reference flight, the others are
    /// selected with it. The compare ticks are separate.
    selection: MultiSet<FlightId>,
    /// The modifier keys held, as the tracker last reported them (a drive script holds `BOWSHOCK_DRIVE_MODIFIERS`).
    /// The held modifiers, once the window has reported them (until then the drive script's).
    modifiers: Option<keyboard::Modifiers>,
    next_id: FlightId,
    plot: PlotState,
    shown: Shown,
    /// The flight list as the document stores it, as of the last time this state and the document agreed.
    stored: Vec<FlightDef>,
    /// Which sources each plot draws: the document's layout, repaired for drawing (unknown sources dropped).
    layout: PlotLayout,
    /// The layout as the document stores it, as of the last time this state and the document agreed.
    stored_layout: PlotLayout,
    /// The source picker, while it is open.
    picker: Option<Picker>,
    /// The document's stability thresholds: the stability plot's `Min` line.
    bands: StabilityBands,
    /// How many document revisions this screen's own flight edits made. Results are stale when the *rocket* changed, not when a
    /// flight was edited (that only stales the flight itself), so [`State::revision`] discounts these.
    own_edits: u64,
    /// The flight being renamed and the text typed so far.
    renaming: Option<(FlightId, String)>,
    /// The unit set the plots were built in: the zoom's full x range follows it (lengths along x differ by unit).
    units: UnitSystem,
    /// Whether the wind profile table is open.
    wind_open: bool,
    /// The wind level whose fields are open in the table.
    wind_level: Option<usize>,
    /// The text of the latitude and longitude fields: the flights' location, or what is being typed in
    /// [`State::coord_editing`]'s field.
    coord_text: [String; 2],
    /// The coordinate field being typed in (`true` for longitude) and the flight selected when typing began.
    coord_editing: Option<(bool, FlightId)>,
    /// The forecast row of the wind profile, while open.
    forecast: Option<ForecastRow>,
    /// Whether the plots draw the dropped stages (`Dropped stages` in the plots header, on by default).
    dropped: bool,
    /// What the centre shows.
    view: CentreView,
    /// Whether the Conditions drawer under the flights is open.
    conditions_open: bool,
    /// Whether the summary panel on the right is shown (else a thin strip with a button to show it).
    summary_open: bool,
    /// The summary cards collapsed.
    cards_closed: HashSet<Card>,
    /// The name being typed for a new saved plot view, while the field is open.
    naming_view: Option<String>,
    /// The 3D replay of the reference flight.
    replay: replay::Replay,
    /// The satellite imagery of the site under the Map view and the 3D replay's ground.
    imagery: imagery::Imagery,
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
            wind_level: None,
            coord_text: [String::new(), String::new()],
            coord_editing: None,
            view: CentreView::Plots,
            conditions_open: true,
            summary_open: true,
            cards_closed: HashSet::new(),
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
            let cards_closed = std::mem::take(&mut self.cards_closed);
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
            self.cards_closed = cards_closed;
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
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<app::Message> {
        let maps = self.fetch_maps(ctx);
        if self.view != CentreView::ThreeD {
            return maps;
        }
        let (flights, _) = replayed(&self.flights, &self.shown, self.primary());
        let requests = self.replay.bake_requests(&flights);
        let bakes = requests.into_iter().map(|(key, rig, result)| {
            crate::app::worker::perform(
                move || ropesim::RigSim::bake(&rig, &result),
                move |baked| app::Message::Simulate(Message::Replay(replay::ReplayMsg::Baked(key, baked.map(Arc::new)))),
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
    fn terrain_for(&self, ctx: &Ctx, spec: &Spec) -> (Option<Arc<bowshock_sim::terrain::Terrain>>, bool) {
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
    fn replay_terrain(&self, ctx: &Ctx) -> Option<Arc<bowshock_sim::terrain::Terrain>> {
        Self::terrain_site(ctx, self.site()).and_then(|s| self.terrains.of(s))
    }

    /// Starts fetching the satellite tiles the Map view or the 3D replay lacks and the elevation tiles of every flight's site (on
    /// worker threads, a few at a time, all kinds together), and builds the terrain of each site whose tiles are all in. Imagery
    /// needs Preferences > Appearance > Satellite imagery and terrain > Terrain, both a session that downloads or has a cache, and
    /// a site with a location.
    fn fetch_maps(&mut self, ctx: &Ctx) -> Task<app::Message> {
        let on = ctx.satellite_imagery && Self::maps_available(ctx);
        self.imagery.set_site(self.site().filter(|_| on));
        // Until the map reports the region it shows, the region its first frame shows in a typical centre pane.
        let map = (self.view == CentreView::Map)
            .then(|| self.imagery.map_region().unwrap_or_else(|| ground_track::initial_region(&self.shown.ground, iced::Size::new(900.0, 600.0))));
        let ground = (self.view == CentreView::ThreeD).then(|| {
            let (w, s, e, n) = self.shown.ground.extent();
            w.abs().max(s.abs()).max(e.abs()).max(n.abs())
        });
        let serial = self.imagery.serial();
        let (cache, network) = (ctx.env.imagery_cache.clone(), ctx.env.fetch_imagery);
        let mut tasks: Vec<Task<app::Message>> = self
            .imagery
            .request(map, ground, self.terrains.in_flight())
            .into_iter()
            .map(|key| {
                let cache = cache.clone();
                crate::app::worker::perform(
                    move || imagery::fetch(key, cache.as_deref(), network),
                    move |outcome| app::Message::Simulate(Message::Imagery(serial, key, outcome)),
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
            tasks.push(crate::app::worker::perform(
                move || terrain::fetch(key, cache.as_deref(), network),
                move |outcome| app::Message::Simulate(Message::Terrain(site, key, outcome)),
            ));
        }
        for (site, location, tiles) in self.terrains.ready_to_build() {
            tasks.push(crate::app::worker::perform(
                move || terrain::build(location, &tiles),
                move |built| app::Message::Simulate(Message::TerrainBuilt(site, built.map(Arc::new))),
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
    fn panel_action(&mut self, panel: usize, action: PanelAction, chip: Rectangle, ctx: &mut Ctx) -> Task<app::Message> {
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
    fn revision(&self, ctx: &Ctx) -> u64 {
        ctx.doc.revision().saturating_sub(self.own_edits)
    }

    /// What a result of a flight with `spec` is compared with: the [`State::revision`]; for a flight on the CFD table the keys of
    /// the tables it flies on (storing a table is not a document revision), so a new solve makes that flight stale; and the
    /// terrain it would fly over now, so the arrival of its site's terrain (or terrain switched on or off) makes it stale.
    fn stamp(&self, ctx: &Ctx, spec: &Spec) -> u64 {
        let mut stamp = self.revision(ctx);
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

    fn flight(&self, id: FlightId) -> Option<&Flight> {
        self.flights.iter().find(|f| f.id == id)
    }

    /// For each flight, whether it has a result or is flying now (tests).
    #[cfg(test)]
    pub(crate) fn launched(&self) -> Vec<bool> {
        self.flights.iter().map(|f| f.running || f.run.is_some()).collect()
    }

    /// The id of the selected flight (the reference of a comparison, and the one the Conditions panel shows first).
    pub fn selected_id(&self) -> FlightId {
        self.selected_flight().id
    }

    fn selected_flight(&self) -> &Flight {
        self.flight(self.primary()).unwrap_or(&self.flights[0])
    }

    /// The flight the Map view's dispersion study is about: the reference of the flights on show (a selected flight that is not
    /// ticked is not on the map, so its study would not be drawn). `None` with nothing on show.
    fn map_flight(&self) -> Option<&Flight> {
        self.shown.ids.get(self.shown.reference).and_then(|id| self.flight(*id))
    }

    /// The flights the Conditions panel edits: the selected one and those selected with it, in list order.
    fn edit_ids(&self) -> Vec<FlightId> {
        let ids = self.selection.ids_in_order(&self.flight_ids());
        if ids.is_empty() {
            vec![self.selected_flight().id]
        } else {
            ids
        }
    }

    /// [`Self::edit_ids`] as flights.
    fn edit_flights(&self) -> Vec<&Flight> {
        self.edit_ids().into_iter().filter_map(|id| self.flight(id)).collect()
    }

    /// Whether `id` is in the edit selection.
    fn is_selected(&self, id: FlightId) -> bool {
        self.selection.contains(id)
    }

    /// The flights in list order.
    fn flight_ids(&self) -> Vec<FlightId> {
        self.flights.iter().map(|f| f.id).collect()
    }

    /// The selected (reference) flight's id: the primary of the selection, which is never empty.
    fn primary(&self) -> FlightId {
        self.selection.primary().unwrap_or(self.flights[0].id)
    }

    /// Makes `id` the only selected flight.
    fn select_only(&mut self, id: FlightId) {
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
    fn ticked(&self) -> usize {
        self.flights.iter().filter(|f| f.slot.is_some()).count()
    }

    /// Recomputes what the plots and ground track show.
    fn rebuild(&mut self) {
        // The plots show the ticked flights (one or more), each in its slot's colour; nothing is shown with none ticked.
        let compare = self.ticked() >= 2;
        let mut order: Vec<&Flight> = self.flights.iter().filter(|f| f.slot.is_some() && f.run.is_some()).collect();
        order.sort_by_key(|f| f.slot);
        order.truncate(MAX_COMPARED);
        let entries: Vec<Entry> = order
            .iter()
            .filter_map(|f| {
                let run = f.run.as_ref()?;
                let color = SeriesColor::Series(f.slot.unwrap_or(1));
                Some(Entry { name: &f.name, color, run, scatter: f.dispersion_of_run() })
            })
            .collect();
        let ids: Vec<FlightId> = order.iter().map(|f| f.id).collect();
        // The reference is the selected flight when it is on show, else the first.
        let reference = ids.iter().position(|id| *id == self.primary()).unwrap_or(0);

        let group = plots::group_with(&entries, reference, self.units, &self.layout, self.bands.stable, self.dropped);
        let ground = if entries.is_empty() {
            GroundTrack {
                tracks: Vec::new(),
                wind: Some(plots::wind(&self.selected_flight().spec)),
                field_radius: Some(self.selected_flight().spec.field_radius),
                units: self.units,
            }
        } else {
            plots::ground(&entries, reference, self.units)
        };
        if let Some(g) = group.as_ref() {
            self.plot.set_full(g.x_extent());
        }
        let has_dropped = entries.iter().any(|e| !e.run.result.branches.is_empty());
        // `entries` borrows the flights; end it before assigning.
        drop(entries);
        self.shown = Shown { ids, reference, compare, group, ground, has_dropped };
    }

    /// Starts the simulation of flight `id` on a worker thread.
    fn launch(&mut self, id: FlightId, ctx: &Ctx) -> Task<app::Message> {
        let Some(spec) = self.flight(id).map(|f| f.spec.clone()) else { return Task::none() };
        let revision = self.stamp(ctx, &spec);
        let (terrain, flat_ground) = self.terrain_for(ctx, &spec);
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return Task::none() };
        let (mut input, delay) = match flight::prepare(ctx, &spec) {
            Ok(prepared) => prepared,
            Err(message) => {
                flight.error = Some(message);
                flight.running = false;
                return Task::none();
            }
        };
        flight.ticket += 1;
        flight.running = true;
        flight.error = None;
        let (ticket, dt) = (flight.ticket, input.dt);
        input.terrain = terrain;
        Task::perform(compute(input), move |outcome| {
            app::Message::Simulate(Message::Done(Box::new(Done { flight: id, ticket, spec: spec.clone(), revision, flat_ground, delay, dt, outcome })))
        })
    }

    fn launch_all(&mut self, ids: Vec<FlightId>, ctx: &mut Ctx) -> Task<app::Message> {
        let task = Task::batch(ids.iter().map(|&id| self.launch(id, ctx)));
        // The run's report (the toast away from this screen): flying flights are pending, ones that could not start carry why.
        let lines = ids
            .iter()
            .filter_map(|&id| self.flight(id))
            .map(|f| app::RunLine { id: f.id, name: f.name.clone(), outcome: (!f.running).then(|| Err(f.error.clone().unwrap_or_default())) })
            .collect();
        ctx.start_run(lines);
        task
    }

    /// Handles one of the screen's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<app::Message> {
        match message {
            Message::Run => {
                let ids = self.edit_ids();
                let task = self.launch_all(ids.clone(), ctx);
                let failed = ids.iter().filter_map(|id| self.flight(*id)).find_map(|f| f.error.clone().map(|e| (f.name.clone(), e)));
                match failed {
                    Some((_, error)) if ids.len() == 1 => ctx.notify(error),
                    Some((name, error)) => ctx.notify(format!("{name}: {error}")),
                    None => {}
                }
                self.rebuild();
                return task;
            }
            Message::RunAll => {
                let ids = self.flights.iter().map(|f| f.id).collect();
                let task = self.launch_all(ids, ctx);
                if let Some(f) = self.flights.iter().find(|f| f.error.is_some()) {
                    ctx.notify(format!("{}: {}", f.name, f.error.clone().unwrap_or_default()));
                }
                self.rebuild();
                return task;
            }
            Message::Done(done) => {
                if let Some((id, outcome)) = self.finished(*done) {
                    ctx.finish_run_line(id, outcome);
                }
            }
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
            Message::Disperse => {
                let Some(id) = self.map_flight().map(|f| f.id) else { return Task::none() };
                // The study is drawn only around the run it varies: a result whose conditions or rocket changed since flies again
                // with it.
                let stale = self.flight(id).is_some_and(|f| f.is_stale(self.stamp(ctx, &f.spec)));
                let run = if stale { self.launch(id, ctx) } else { Task::none() };
                let study = self.launch_dispersion(id, ctx);
                if let Some(f) = self.flight(id).filter(|f| !f.dispersing) {
                    ctx.notify(f.error.clone().unwrap_or_default());
                }
                self.rebuild();
                return Task::batch([run, study]);
            }
            Message::Dispersed(done) => self.dispersed(*done),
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
                self.edit(edit, &ids, ctx.physics.motors());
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
                        let edit = Edit::Forecast { speed: f.ground.speed, from: f.ground.from, levels: f.levels, temperature };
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
            Message::ToggleCard(card) => {
                if !self.cards_closed.remove(&card) {
                    self.cards_closed.insert(card);
                }
            }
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

    fn dispersed(&mut self, done: DispersionDone) {
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == done.flight) else { return };
        if flight.dispersion_ticket != done.ticket {
            return;
        }
        flight.dispersing = false;
        match done.outcome {
            Ok(Scatter { landings, bodies }) => {
                flight.dispersion = Some(Dispersed { spec: done.spec, revision: done.revision, landings, bodies });
                flight.error = None;
            }
            Err(message) => flight.error = Some(message),
        }
        self.rebuild();
    }

    /// Starts a dispersion study of flight `id`: the flight flown [`flight::DISPERSION_RUNS`] times with its conditions varied.
    fn launch_dispersion(&mut self, id: FlightId, ctx: &Ctx) -> Task<app::Message> {
        let Some(spec) = self.flight(id).map(|f| f.spec.clone()) else { return Task::none() };
        let revision = self.stamp(ctx, &spec);
        let terrain = self.terrain_for(ctx, &spec).0;
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return Task::none() };
        let mut input = match flight::prepare(ctx, &spec) {
            Ok((input, _)) => input,
            Err(message) => {
                flight.error = Some(message);
                return Task::none();
            }
        };
        input.terrain = terrain;
        flight.dispersion_ticket += 1;
        flight.dispersing = true;
        let ticket = flight.dispersion_ticket;
        let sent = spec.clone();
        Task::perform(disperse(input, spec), move |outcome| {
            app::Message::Simulate(Message::Dispersed(Box::new(DispersionDone { flight: id, ticket, spec: sent.clone(), revision, outcome })))
        })
    }

    /// Stores a finished run. Returns the flight and how it ended for the run report, or `None` when the result is stale.
    fn finished(&mut self, done: Done) -> Option<(FlightId, Result<app::RunSummary, String>)> {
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
                let summary = app::RunSummary { apogee: s.apogee, max_speed: s.max_velocity, flight_time: s.flight_time };
                let times = Times::of(&result);
                flight.run = Some(Run {
                    spec: done.spec,
                    revision: done.revision,
                    flat_ground: done.flat_ground,
                    result,
                    took,
                    dt: done.dt,
                    delay: done.delay,
                    times,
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
    fn per_configuration(&mut self, ctx: &mut Ctx) -> Task<app::Message> {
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
    fn edit(&mut self, edit: Edit, ids: &[FlightId], motors: &MotorDb) {
        for flight in self.flights.iter_mut().filter(|f| ids.contains(&f.id)) {
            let spec = &mut flight.spec;
            match &edit {
                Edit::Motor(choice) => {
                    spec.delay = match (choice, spec.delay) {
                        // Keep a typed delay when it is one the new motor comes with, else the nearest it offers.
                        (MotorChoice::Motor(m), Some(d)) => match bowshock_sim::from_model::find_motor(motors, m) {
                            Some(motor) if !motor.delays.is_empty() => motor.delays.iter().copied().min_by(|a, b| (a - d).abs().total_cmp(&(b - d).abs())),
                            _ => Some(d),
                        },
                        _ => None,
                    };
                    spec.motor = choice.clone();
                }
                Edit::Delay(v) => spec.delay = Some(v.max(0.0)),
                Edit::RailLength(v) => spec.rail_length = v.max(0.05),
                Edit::LaunchAngle(v) => spec.launch_angle = v.clamp(0.0, 70f64.to_radians()),
                Edit::Wind(v) => spec.wind_speed = v.max(0.0),
                Edit::WindFrom(v) => spec.wind_from = v.rem_euclid(std::f64::consts::TAU),
                Edit::Turbulence(t) => spec.turbulence = *t,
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
                Edit::Site(i) => {
                    if let Some(site) = sites::SITES.get(*i) {
                        spec.site_altitude = site.altitude;
                        spec.location = Some(bowshock_model::Location { latitude: site.latitude, longitude: site.longitude });
                        if (spec.temperature - 288.15).abs() < 1e-9 {
                            spec.temperature = sites::isa_temperature(site.altitude);
                        }
                    }
                }
                Edit::Forecast { speed, from, levels, temperature } => {
                    spec.wind_speed = speed.max(0.0);
                    spec.wind_from = from.rem_euclid(std::f64::consts::TAU);
                    spec.wind_levels = bowshock_model::sanitized_levels(levels);
                    if let Some(t) = temperature {
                        spec.temperature = t.clamp(220.0, 330.0);
                    }
                }
            }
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

    /// Whether the screen needs frame ticks: while the replay plays, and while the Map's busy spinner turns over a dispersion study.
    pub fn animating(&self) -> bool {
        (self.view == CentreView::ThreeD && self.replay.playing) || (self.view == CentreView::Map && self.flights.iter().any(|f| f.dispersing))
    }

    /// The screen: flights and conditions | key numbers, the view switcher and the big view | the summary.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let left = container(left::view(self, ctx)).width(RAIL_W + BIN_W).height(Fill).style(theme::panel);
        let centre = container(column![results::key_strip(self, ctx), self.switcher(), self.centre_view(ctx)].height(Fill))
            .width(Fill)
            .height(Fill)
            .style(crate::widgets::plot::surface);
        let right: Element<'a, Message> = if self.summary_open {
            container(results::view(self, ctx)).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed()
        } else {
            let show: Element<'a, Message> = icon_button(Mark::ChevronLeft, "Show summary").on_press(Message::SummaryOpen(true)).width(24).into();
            container(show).width(28).height(Fill).padding([SPACE_2, 2.0]).style(theme::panel).boxed()
        };
        row![left, centre, right].height(Fill).boxed()
    }

    /// `Plots | Map | 3D | Table`: which view fills the centre.
    fn switcher(&self) -> Element<'_, Message> {
        let options = [(CentreView::Plots, "Plots"), (CentreView::Map, "Map"), (CentreView::ThreeD, "3D"), (CentreView::Table, "Table")];
        let views = segmented_dense(&options, self.view, Message::View, Dense { height: 24.0, pad: 6.0, size: 12.0 }, false);
        container(views).padding([SPACE_2, SPACE_3]).boxed()
    }

    /// The big centre view the switcher chose. With nothing run only the map has something to show (the wind and the field).
    fn centre_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        if self.shown.group.is_none() && self.view != CentreView::Map {
            return self.placeholder();
        }
        match self.view {
            CentreView::Plots => self.plots_view(ctx),
            CentreView::Map => map::view(self, ctx),
            CentreView::Table => table::view(self, ctx),
            CentreView::ThreeD => {
                let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
                if flights.is_empty() {
                    self.placeholder()
                } else {
                    let note = self.imagery_note(self.terrain_line(ctx));
                    self.replay.view(&flights, reference, self.imagery.ground(), note, ctx).map(Message::Replay).boxed()
                }
            }
        }
    }

    /// The satellite imagery's credit, `terrain` (the terrain's credit or how it is doing) and how the imagery's loading is going,
    /// one per line, for the views they lie under.
    fn imagery_note(&self, terrain: Option<String>) -> Option<String> {
        let lines: Vec<String> = [self.imagery.credit(), terrain, self.imagery.status()].into_iter().flatten().collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// The 3D replay's line on its terrain: the credit when it draws the site's terrain, else how loading it is going; `None`
    /// with terrain off or no location.
    fn terrain_line(&self, ctx: &Ctx) -> Option<String> {
        let site = Self::terrain_site(ctx, self.site())?;
        match self.terrains.of(site) {
            Some(_) => Some(imagery::Source::Terrarium.credit().to_string()),
            None => self.terrains.status(site),
        }
    }

    /// The legend of a comparison (each flight's colour and name) and which flight is the reference; `None` showing one flight.
    fn compare_legend(&self) -> Option<Element<'_, Message>> {
        if !self.shown.compare {
            return None;
        }
        let items: Vec<(SeriesColor, String)> =
            self.shown.ids.iter().filter_map(|id| self.flight(*id)).map(|f| (SeriesColor::Series(f.slot.unwrap_or(1)), f.name.clone())).collect();
        let reference = self.shown.ids.get(self.shown.reference).and_then(|id| self.flight(*id)).map_or("", |f| f.name.as_str());
        let note = text(format!("events and timeline: {reference} (reference)")).font(MONO).size(TEXT_LABEL).style(theme::faint);
        Some(container(row![legend(&items), Space::new().width(Fill), note].align_y(iced::Center)).padding([SPACE_2, SPACE_3]).boxed())
    }

    /// The plots view: the PlotZoom header, the presets row, the legend of a comparison, the plots (with the source picker over
    /// them while it is open).
    fn plots_view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(group) = self.shown.group.as_ref() else { return self.placeholder() };
        let bar = |e: Element<'a, Message>| container(e).padding([SPACE_2, SPACE_3]).boxed();
        let (crumbs, hint) = header_parts(group, &self.plot, true);
        // One row: the zoom breadcrumb, the plot presets, then the hints; it wraps onto a second line in a narrow window instead of
        // running off the pane.
        let mut items: Vec<Element<'a, Message>> = vec![crumbs.map(Message::Plot).boxed()];
        items.extend(self.presets(ctx));
        items.push(hint.map(Message::Plot).boxed());
        let head = iced::widget::Row::with_children(items).spacing(SPACE_2).align_y(iced::Center).wrap().vertical_spacing(SPACE_2);
        let mut parts: Vec<Element<'a, Message>> = vec![bar(head.boxed())];
        parts.extend(self.compare_legend());
        let canvas = container(PlotView::new(group, &self.plot).pinned(self.picker.is_some()).selection_chip(true).element().map(Message::Plot))
            .width(Fill)
            .height(Fill);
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
        // A source chosen with `Other…` lights no segment.
        let against: Vec<(Option<PlotX>, &str)> = PlotX::ALL.iter().map(|x| (Some(*x), plots::x_label(*x))).collect();
        let lit = if self.layout.x_key.is_some() { None } else { Some(self.layout.x) };
        let dense = Dense { height: 24.0, pad: 6.0, size: 12.0 };
        let x = segmented_dense(&against, lit, |x| Message::Layout(LayoutEdit::X(x.unwrap_or_default())), dense, false);
        let other_label = plots::x_source(&self.layout).filter(|_| self.layout.x_key.is_some()).map_or("Other\u{2026}", |c| c.label);
        let other: Element<'a, Message> =
            push_button(other_label, Weight::Ghost).tooltip("Plot against any source").on_press(Message::PickX).into();
        let mut items = vec![strip, add.into(), crate::app::ui::label("VS"), x, other];
        items.extend(self.saved_views(ctx));
        // A flight with a dropped stage (a booster flown on its own) offers to hide those lines.
        if self.shown.has_dropped {
            items.push(crate::widgets::field::checkbox("Separated bodies", self.dropped, Message::Dropped));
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

    /// What the centre shows before the selected flight has run.
    fn placeholder<'a>(&'a self) -> Element<'a, Message> {
        let flight = self.selected_flight();
        let status: Element<'a, Message> = if flight.running {
            text("Running…").size(TEXT_BODY).style(theme::muted).boxed()
        } else if let Some(error) = &flight.error {
            chip(Severity::Err, error.clone()).into()
        } else {
            let what = match self.edit_ids().len() {
                1 => flight.name.clone(),
                n => format!("{n} flights"),
            };
            text(format!("Press Run (F5) to fly {what}")).size(TEXT_BODY).style(theme::muted).boxed()
        };
        container(column![crate::app::ui::label("NO RESULT YET"), status].spacing(SPACE_3).align_x(iced::Center)).center(Fill).boxed()
    }
}

/// `layout` as the plots draw it: sources this version does not know, or that cannot share their plot's axis, are left out.
fn repaired(layout: &PlotLayout) -> PlotLayout {
    let mut layout = layout.clone();
    layout::repair(&mut layout);
    layout
}

/// Flies `input` on a worker thread and waits for it without blocking the UI's executor.
async fn compute(input: bowshock_sim::SimInput) -> Result<(Arc<FlightResult>, Duration), String> {
    crate::app::worker::offload(move || {
        let started = Instant::now();
        let result = bowshock_sim::simulate(&input);
        (Arc::new(result), started.elapsed())
    })
    .await
    .ok_or_else(|| STOPPED.to_string())
}

/// Flies a dispersion study of `input` (see [`flight::tolerances`]) on a worker thread (the study itself fans out over cores).
async fn disperse(input: bowshock_sim::SimInput, spec: Spec) -> Result<Scatter, String> {
    crate::app::worker::offload(move || {
        let study = bowshock_sim::monte_carlo(&input, flight::DISPERSION_RUNS, &flight::tolerances(&spec));
        scatter_of(&study)
    })
    .await
    .ok_or_else(|| STOPPED.to_string())
}

/// The landings of `study`, the released bodies' grouped by name in the order they first appear.
fn scatter_of(study: &bowshock_sim::MonteCarlo) -> Scatter {
    let mut bodies: Vec<(String, Vec<(f64, f64)>)> = Vec::new();
    for run in &study.runs {
        for (name, at) in &run.bodies {
            match bodies.iter_mut().find(|(n, _)| n == name) {
                Some((_, v)) => v.push((at[0], at[1])),
                None => bodies.push((name.clone(), vec![(at[0], at[1])])),
            }
        }
    }
    Scatter { landings: study.runs.iter().map(|r| (r.landing[0], r.landing[1])).collect(), bodies }
}

/// What a dead worker thread reports.
const STOPPED: &str = "the simulation stopped unexpectedly";

/// The forecast row of the wind profile: the launch time, whether the forecast sets the temperature, a fetch in flight and the
/// last error.
#[derive(Debug, Clone, PartialEq)]
struct ForecastRow {
    /// The launch hour, `YYYY-MM-DDTHH:00` in the site's local time.
    time: String,
    /// Use the forecast temperature.
    temperature: bool,
    /// A fetch is running.
    busy: bool,
    /// Why the last fetch failed.
    error: Option<String>,
}

impl State {
    /// Starts fetching the forecast for the selected flight's location and the typed hour (see [`forecast::fetch`]).
    fn fetch_forecast(&mut self) -> Task<app::Message> {
        let spec = self.selected_flight().spec.clone();
        let Some(row) = &mut self.forecast else { return Task::none() };
        let Some(at) = spec.location else {
            row.error = Some("Set the launch latitude and longitude first".to_string());
            return Task::none();
        };
        row.busy = true;
        row.error = None;
        let (time, altitude) = (row.time.clone(), spec.site_altitude);
        crate::app::worker::perform(
            move || forecast::fetch(at.latitude, at.longitude, altitude, &time),
            |result| app::Message::Simulate(Message::ForecastDone(result.ok_or_else(|| STOPPED.to_string()).and_then(|r| r))),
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

#[cfg(test)]
#[allow(unused_must_use)] // The tests drive `update` directly and have no runtime to hand its tasks to.
mod tests;
