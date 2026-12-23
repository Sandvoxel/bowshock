//! The Simulate screen: flights and conditions on the left, the events strip and linked plots in the centre, results and the ground track
//! on the right. [`State`] is its state and [`Message`] its messages; flights live in the document (`Rocket::flights`), results never do.

pub(crate) mod channels;
mod edit;
pub mod ejection;
pub mod flight;
pub mod forecast;
pub mod format;
pub mod imagery;
pub(crate) mod keys;
pub mod layout;
pub mod left;
pub(crate) mod map;
mod maps;
mod message;
pub(crate) mod phases;
pub mod picker;
mod plot_edit;
pub(crate) mod plots;
pub(crate) mod provenance;
pub mod replay;
mod replay_link;
pub mod results;
pub(crate) mod rig;
pub(crate) mod ropesim;
mod run;
pub mod sites;
pub(crate) mod table;
pub mod terrain;
mod update;
mod view;

use iced::keyboard;

use bowshock_app_core::flight::{FlightId, Spec};
use bowshock_app_core::selection_set::{MultiSet, PickMode};
use bowshock_app_core::Ctx;
use bowshock_model::{FlightDef, PlotLayout, Rocket, StabilityBands};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::accordion::Accordion;
use bowshock_ui::widgets::ground_track::GroundTrack;
use bowshock_ui::widgets::plot::{PlotGroup, PlotState, SeriesColor};

pub use edit::Edit;
pub use message::{BandDone, CentreView, CheckSite, CheckTarget, Done, LayoutEdit, Message, OpenCheck, SitePick, MAX_COMPARED};

use flight::Flight;
use message::SaveSite;
use picker::Picker;
use plot_edit::repaired;
use plots::Entry;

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

/// The Simulate screen's state: a mirror of the document's flight list plus the never-saved runtime (results, compare ticks).
/// [`State::commit`] writes list changes to the document; [`State::sync`] adopts outside changes (open, New, undo, redo).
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
    cursor_time: Option<f64>,
    cursor_branch: Option<(u64, usize)>,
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
    /// The Conditions groups folded shut (`site`, `weather`, `rail`); all open at first.
    pub folded: bowshock_ui::widgets::disclosure::Disclosed,
    /// The flight whose right-click menu is open.
    pub flight_menu: Option<FlightId>,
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
    /// The text of the measured-apogee field, in the display unit: the selected flight's measurement, or what is being typed.
    measured_text: String,
    /// The flight selected when typing in the measured-apogee field began.
    measured_editing: Option<FlightId>,
    /// The forecast row of the wind profile, while open.
    pub forecast: Option<ForecastRow>,
    /// Whether the plots draw the dropped stages (`Dropped stages` in the plots header, on by default).
    pub dropped: bool,
    /// What the centre shows.
    pub view: CentreView,
    flights_open: bool,
    solo_run: bool,
    /// Whether the summary panel on the right is shown (else a thin strip with a button to show it).
    pub summary_open: bool,
    compact_summary: bool,
    /// Which section of the results panel is open (one at a time, remembered).
    pub results: Accordion,
    /// Which threshold badge's inline popover is open in the results panel.
    pub open_check: Option<OpenCheck>,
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
            cursor_time: None,
            cursor_branch: None,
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
            flight_menu: None,
            folded: Default::default(),
            site_menu: None,
            site_rename: None,
            site_notice: None,
            site_save: None,
            site_left: None,
            wind_level: None,
            coord_text: [String::new(), String::new()],
            coord_editing: None,
            measured_text: String::new(),
            measured_editing: None,
            view: CentreView::Plots,
            flights_open: true,
            solo_run: false,
            summary_open: true,
            compact_summary: false,
            results: Accordion::default(),
            open_check: None,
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

    /// Brings the screen in step with the document after a message: a `reloaded` document replaces everything; otherwise a flight
    /// list changed by undo or redo is adopted, keeping the results of the flights still there.
    pub fn sync(&mut self, ctx: &Ctx, reloaded: bool) {
        let rocket = ctx.doc.rocket();
        let (defs, layout, bands) = (rocket.flights(), rocket.plot_layout(), rocket.stability_bands());
        if reloaded {
            // The screen's own arrangement (centre view, drawer, panels) survives a new document.
            let modifiers = self.modifiers;
            let view = self.view;
            let flights_open = self.flights_open;
            let summary_open = self.summary_open;
            let compact_summary = self.compact_summary;
            let (results, folded) = (std::mem::take(&mut self.results), std::mem::take(&mut self.folded));
            // Tiles of the same site are kept; a new site drops them at the next refresh.
            let imagery = std::mem::take(&mut self.imagery);
            let terrains = std::mem::take(&mut self.terrains);
            *self = State::of(defs, layout, bands);
            self.imagery = imagery;
            self.terrains = terrains;
            self.modifiers = modifiers;
            self.view = view;
            self.flights_open = flights_open;
            self.summary_open = summary_open;
            self.compact_summary = compact_summary;
            self.results = results;
            self.folded = folded;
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

    /// Shows the edit selection's launch location in the coordinate fields (blank when they have none or differ), unless one
    /// is being typed in for the same selected flight.
    fn refresh_coords(&mut self) {
        self.refresh_measured();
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

    /// Shows the selected flight's measured apogee in its field, unless one is being typed in for the same flight.
    fn refresh_measured(&mut self) {
        if self.measured_editing.is_some_and(|id| id == self.primary()) {
            return;
        }
        self.measured_editing = None;
        let unit = bowshock_ui::units::Quantity::Altitude.unit_for(self.units);
        self.measured_text = self.selected_flight().measured.map(|m| bowshock_ui::units::format_in(m, unit)).unwrap_or_default();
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
                    f.measured = d.measured_apogee;
                    f
                }
                None => Flight::from_def(d),
            })
            .collect();
        self.next_id = self.next_id.max(defs.iter().map(|d| d.id).max().map_or(1, |m| m + 1));
        if let Some(request) = self.forecast.as_mut().and_then(|row| row.pending.as_mut()) {
            let flights = &self.flights;
            let site = &request.site;
            request.ids.retain(|id| flights.iter().any(|f| f.id == *id && site.matches(&f.spec)));
        }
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

    /// What a result of a flight with `spec` is compared with: the [`State::revision`] and the terrain it would fly over now, so
    /// the arrival of its terrain makes it stale.
    pub fn stamp(&self, ctx: &Ctx, spec: &Spec) -> u64 {
        let mut stamp = self.revision(ctx);
        if let (Some(terrain), _) = self.terrain_for(ctx, spec) {
            stamp = stamp.wrapping_add(terrain.id().wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        }
        stamp
    }

    /// The correction the rocket's other recorded flights give `flight`'s apogee. A flight never corrects itself, and only flights
    /// whose run is finished and current count.
    pub fn past_correction(&self, ctx: &Ctx, flight: &Flight) -> Option<bowshock_app_core::past_flights::Correction> {
        let pairs = self.flights.iter().filter(|f| f.id != flight.id && !f.running && !f.is_stale(self.stamp(ctx, &f.spec))).filter_map(|f| {
            let run = f.run.as_ref()?;
            Some((run.result.summary.apogee, f.measured?))
        });
        bowshock_app_core::past_flights::correction(pairs)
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

    fn reference_flight(&self) -> Option<&Flight> {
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
        self.open_check = None;
    }

    /// Changes the edit selection by a click on `id`. A toggle never empties the selection; a range runs from the last flight
    /// clicked to `id`, in list order, and `id` becomes the selected (reference) flight.
    fn pick(&mut self, id: FlightId, how: PickMode) {
        if self.flight(id).is_none() {
            return;
        }
        self.open_check = None;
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

    /// Ticked flights in overlay order, even if no result was available to plot.
    pub fn comparison_flights(&self) -> Vec<&Flight> {
        let mut flights: Vec<_> = self.flights.iter().filter(|f| f.slot.is_some()).collect();
        flights.sort_by_key(|f| f.slot);
        flights
    }

    /// Coverage of the plotted comparison, including ticked flights without a curve.
    pub fn comparison_status(&self, ctx: &Ctx) -> String {
        let mut counts = [0; 5];
        for f in self.flights.iter().filter(|f| f.slot.is_some()) {
            counts[usize::from(self.result_status(ctx, f))] += 1;
            if f.run.is_some() && (f.running || f.error.is_some()) {
                counts[usize::from(ResultStatus::Previous)] += 1;
            }
        }
        let total = self.ticked();
        let mut status = format!("{total} ticked");
        for (label, n) in ["ready", "not run", "running", "failed", "previous"].into_iter().zip(counts) {
            if n > 0 {
                use std::fmt::Write;
                let _ = write!(status, " · {n} {label}");
            }
        }
        status
    }

    /// The banner over the centre when a result on show is not the latest: it is being flown again, or the last run failed and
    /// the old result is what remains. `None` when every result shown is current (or none is shown).
    fn out_of_date(&self, ctx: &Ctx) -> Option<String> {
        let shown = || self.shown.ids.iter().filter_map(|id| self.flight(*id)).filter(|f| f.run.is_some());
        if let Some(f) = shown().find(|f| f.error.is_some() && !f.running) {
            let error = f.error.as_deref().unwrap_or_default();
            return Some(if self.shown.compare {
                format!("Out of date — {}: the last run failed: {error}. Press Run to retry.", f.name)
            } else {
                format!("Out of date — the last run failed: {error}. Press Run to retry.")
            });
        }
        shown().any(|f| f.running || f.is_stale(self.stamp(ctx, &f.spec))).then(|| "Out of date — re-flying…".to_string())
    }

    fn result_status(&self, ctx: &Ctx, flight: &Flight) -> ResultStatus {
        if flight.running {
            ResultStatus::Running
        } else if flight.error.is_some() {
            ResultStatus::Failed
        } else if flight.is_stale(self.stamp(ctx, &flight.spec)) {
            ResultStatus::Previous
        } else if flight.run.is_some() {
            ResultStatus::Ready
        } else {
            ResultStatus::NotRun
        }
    }

    /// Warnings and errors from the currently selected non-stale completed run, for the status strip.
    pub fn active_warnings(&self, ctx: &Ctx) -> Vec<bowshock_sim::from_model::Warning> {
        let flight = self.selected_flight();
        if self.result_status(ctx, flight) != ResultStatus::Ready {
            return Vec::new();
        }
        flight.run.as_ref().map_or_else(Vec::new, |run| run.warnings(&flight.name, &ctx.effective_checks(), ctx.units))
    }

    /// Recomputes what the plots and ground track show.
    pub fn rebuild(&mut self) {
        // Comparing, the plots show every ticked flight that has run; otherwise the selected one, so they are never another
        // flight's than the one the panels beside them are about.
        let compare = self.ticked() >= 2 && !self.solo_run;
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
        self.project_cursor();
    }
}

/// The forecast row of the wind profile: the launch time, whether the forecast sets the temperature, a fetch in flight and the
/// last error.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastRow {
    /// The launch hour, `YYYY-MM-DDTHH:00` in the site's local time.
    time: String,
    /// Use the forecast temperature.
    temperature: bool,
    pending: Option<ForecastRequest>,
    /// Why the last fetch failed.
    pub error: Option<String>,
}

impl ForecastRow {
    #[cfg(any(test, feature = "test-support"))]
    pub fn pending_id(&self) -> Option<u64> {
        self.pending.as_ref().map(|request| request.serial)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ForecastRequest {
    serial: u64,
    ids: Vec<FlightId>,
    original_count: usize,
    site: ForecastSite,
    temperature: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct ForecastSite {
    location: bowshock_model::Location,
    altitude: f64,
    name: Option<String>,
}

impl ForecastSite {
    fn matches(&self, spec: &Spec) -> bool {
        spec.location == Some(self.location) && spec.site_altitude == self.altitude && spec.site.as_ref().map(|site| site.name.as_str()) == self.name.as_deref()
    }

    fn of(spec: &Spec) -> Option<Self> {
        Some(Self { location: spec.location?, altitude: spec.site_altitude, name: spec.site.as_ref().map(|site| site.name.clone()) })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResultStatus {
    Ready,
    NotRun,
    Running,
    Failed,
    Previous,
}

impl From<ResultStatus> for usize {
    fn from(value: ResultStatus) -> Self {
        value as usize
    }
}

impl ResultStatus {
    fn label(self, has_result: bool) -> &'static str {
        match (self, has_result) {
            (Self::Ready, _) => "Ready",
            (Self::NotRun, _) => "Not run",
            (Self::Running, false) => "Running…",
            (Self::Running, true) => "Running · previous",
            (Self::Failed, false) => "Failed",
            (Self::Failed, true) => "Failed · previous",
            (Self::Previous, _) => "Previous result",
        }
    }
}
