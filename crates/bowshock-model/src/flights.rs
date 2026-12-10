//! Stored flight definitions: the scenarios of the Simulate screen (a name, which motors it burns, launch conditions).
//!
//! Flights are part of the document, so they save, load and undo with the rocket. A flight never copies the rocket: it names a
//! configuration (or one motor to swap in) and the app flies the rocket *as it is when the flight runs*. Results are not stored;
//! they are re-run. A new document has one flight, `Nominal`.

use serde::{Deserialize, Serialize};

use crate::config::{ConfigId, MotorRef};
use crate::rocket::Rocket;

/// Identifies a flight within a [`Rocket`].
pub type FlightId = u64;

/// Largest rail tilt from vertical a flight may have (rad): 70°.
pub const MAX_LAUNCH_ANGLE: f64 = 70.0 * std::f64::consts::PI / 180.0;

/// What a flight burns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FlightMotor {
    /// Whatever the document's active configuration holds, now.
    Active,
    /// A named configuration of the document.
    Config(ConfigId),
    /// This motor in the first mount of the first stage, everything else as the active configuration has it.
    Motor(MotorRef),
}

/// Gust intensity (standard deviation of the gusts as a fraction of the mean wind).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Turbulence {
    /// No gusts.
    Off,
    /// Low gusts (5 % of the mean wind).
    #[default]
    Low,
    /// Medium gusts (10 %).
    Medium,
    /// High gusts (20 %).
    High,
}

/// The wind at one altitude of a wind profile (see [`Conditions::wind_levels`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindLevel {
    /// Altitude above the launch site (m).
    pub altitude: f64,
    /// Wind speed (m/s).
    pub speed: f64,
    /// Direction the wind blows from, clockwise from north (rad).
    pub from: f64,
}

/// Where on Earth a flight launches.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// Geodetic latitude (degrees, north positive).
    pub latitude: f64,
    /// Longitude (degrees, east positive).
    pub longitude: f64,
}

/// Where a [`SiteCopy`] was copied from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteOrigin {
    /// A site that ships with the app.
    BuiltIn,
    /// A site from the user's own list.
    User,
}

/// A copy of the launch site a flight was set to, stored with its conditions so the rocket file still says where it flew when the
/// site lists of the machine that opens it differ. The flight flies the altitude and location of its conditions, never this copy;
/// the copy is what the Site picker names and offers to save.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteCopy {
    /// The site's name.
    pub name: String,
    /// Latitude (degrees, north positive).
    pub latitude: f64,
    /// Longitude (degrees, east positive).
    pub longitude: f64,
    /// Elevation above sea level (m).
    pub altitude: f64,
    /// The club or body that runs the site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organiser: Option<String>,
    /// The highest altitude (ft) the site's waiver allows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver_ft: Option<f64>,
    /// Anything else a flier should know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Whether the site was a built-in or one of the user's.
    pub origin: SiteOrigin,
}

/// A flight that starts in the air instead of on the pad: at `altitude`, already moving at `speed` along the launch direction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AirStart {
    /// Altitude above the launch site (m).
    pub altitude: f64,
    /// Speed along the launch direction (m/s).
    pub speed: f64,
}

/// What a group of condition values was set by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceKind {
    /// Entered by hand in the app.
    #[default]
    Typed,
    /// A weather forecast service the app asked.
    Forecast,
    /// Read from another program's file when the document was imported.
    Imported,
}

/// Where a group of condition values (see [`Provenance`]) came from, so a flight can say what its weather is made of. Only what
/// applies to the kind is filled: a [`SourceKind::Typed`] source has nothing else; a forecast has its service, valid and fetch
/// times and grid point; an import names the program it was read from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ValueSource {
    /// What set the values.
    pub kind: SourceKind,
    /// The service or program: `Open-Meteo`, `OpenRocket`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub service: String,
    /// The time the values are for, RFC 3339 with the site's own UTC offset (`2026-12-10T14:00:00-08:00`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub valid: String,
    /// When the values were fetched, RFC 3339 UTC (`2026-12-10T17:12:03Z`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fetched: String,
    /// The weather station the values were measured at, when the service names one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub station: String,
    /// The centre of the model grid cell the values are for, when the service gives it (it is not the launch site: forecast
    /// models have cells several kilometres wide).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grid: Option<Location>,
}

impl ValueSource {
    /// Values entered by hand.
    pub fn typed() -> ValueSource {
        ValueSource::default()
    }

    /// Values read from `service`'s file (`OpenRocket`) when a document was imported.
    pub fn imported(service: &str) -> ValueSource {
        ValueSource { kind: SourceKind::Imported, service: service.to_string(), ..ValueSource::default() }
    }
}

/// Where the site and weather values of a flight's [`Conditions`] came from, one source per group: a group is `None` when nothing
/// recorded it (a new document's defaults, a file from an older Bowshock). Editing a group's value by hand makes its source
/// [`ValueSource::typed`]. Provenance never changes what a flight flies.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Provenance {
    /// The site altitude and the launch location.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<ValueSource>,
    /// The ground wind and the wind profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wind: Option<ValueSource>,
    /// The ground temperature.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<ValueSource>,
}

impl Provenance {
    /// Whether no group has a source (the form that is not written to a file).
    pub fn is_empty(&self) -> bool {
        self.site.is_none() && self.wind.is_none() && self.temperature.is_none()
    }

    /// Every group imported from `service`: the site and wind, and the temperature when `temperature` (the file gave one; the
    /// importer's own standard-atmosphere value is not the file's).
    pub fn imported(service: &str, temperature: bool) -> Provenance {
        let source = ValueSource::imported(service);
        Provenance { site: Some(source.clone()), wind: Some(source.clone()), temperature: temperature.then_some(source) }
    }

    /// The same with a grid point that is not a place dropped.
    fn sanitized(&self) -> Provenance {
        let clean = |s: &Option<ValueSource>| {
            s.clone().map(|mut s| {
                s.grid = s.grid.filter(|g| g.latitude.is_finite() && g.longitude.is_finite());
                s
            })
        };
        Provenance { site: clean(&self.site), wind: clean(&self.wind), temperature: clean(&self.temperature) }
    }
}

/// Most levels a wind profile keeps.
pub const MAX_WIND_LEVELS: usize = 32;

/// The launch site and weather of a flight. SI throughout: metres, radians, kelvin, m/s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    /// Launch rail length (m).
    pub rail_length: f64,
    /// Rail tilt from vertical (rad), `0..=`[`MAX_LAUNCH_ANGLE`].
    pub launch_angle: f64,
    /// Mean wind speed at the ground (m/s).
    pub wind_speed: f64,
    /// Direction the ground wind blows from, clockwise from north (rad), `0..2π`.
    pub wind_from: f64,
    /// Gust intensity.
    pub turbulence: Turbulence,
    /// Site altitude above sea level (m).
    pub site_altitude: f64,
    /// Ground temperature (K).
    pub temperature: f64,
    /// The distance from the pad the rocket has to land within (m).
    pub field_radius: f64,
    /// The wind above the ground, by altitude (ascending): `wind_speed`/`wind_from` is the wind at 0 m, each level a point
    /// above it; between points the wind's east and north components vary linearly, and above the top level it holds. Empty
    /// for a wind that is the same at every altitude.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wind_levels: Vec<WindLevel>,
    /// The launch site's latitude and longitude, `None` for a flat, non-rotating Earth.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
    /// The named launch site `site_altitude` and `location` were taken from, `None` for a place that was typed in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub site: Option<SiteCopy>,
    /// A start in the air instead of on the rail, `None` for a pad launch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub air_start: Option<AirStart>,
    /// Where the site and weather values came from. An addition older readers skip (see the format docs): it never changes what a
    /// flight flies, and a document without it still reads.
    #[serde(skip_serializing_if = "Provenance::is_empty")]
    pub provenance: Provenance,
}

impl Default for Conditions {
    /// The kit's nominal flight: 1.52 m rail at 5°, 2.2 m/s breeze from 250°, low turbulence, a 120 m site at 15 °C, a 300 m field.
    fn default() -> Self {
        Conditions {
            rail_length: 1.52,
            launch_angle: 5.0 * std::f64::consts::PI / 180.0,
            wind_speed: 2.2,
            wind_from: 250.0 * std::f64::consts::PI / 180.0,
            turbulence: Turbulence::Low,
            site_altitude: 120.0,
            temperature: 288.15,
            field_radius: 300.0,
            wind_levels: Vec::new(),
            location: None,
            site: None,
            air_start: None,
            provenance: Provenance::default(),
        }
    }
}

impl Conditions {
    /// Brings every value into range; a value that is not a number takes its default. Wind levels go through
    /// [`sanitized_levels`]; a location or air start that is not a number is dropped.
    fn sanitized(&self) -> Conditions {
        let d = Conditions::default();
        let pick = |v: f64, fallback: f64| if v.is_finite() { v } else { fallback };
        Conditions {
            rail_length: pick(self.rail_length, d.rail_length).max(0.05),
            launch_angle: pick(self.launch_angle, d.launch_angle).clamp(0.0, MAX_LAUNCH_ANGLE),
            wind_speed: pick(self.wind_speed, d.wind_speed).max(0.0),
            wind_from: pick(self.wind_from, d.wind_from).rem_euclid(std::f64::consts::TAU),
            turbulence: self.turbulence,
            site_altitude: pick(self.site_altitude, d.site_altitude).clamp(-400.0, 6000.0),
            temperature: pick(self.temperature, d.temperature).clamp(220.0, 330.0),
            field_radius: pick(self.field_radius, d.field_radius).max(1.0),
            wind_levels: sanitized_levels(&self.wind_levels),
            location: self
                .location
                .filter(|l| l.latitude.is_finite() && l.longitude.is_finite())
                .map(|l| Location { latitude: l.latitude.clamp(-90.0, 90.0), longitude: (l.longitude + 180.0).rem_euclid(360.0) - 180.0 }),
            site: self.site.clone().filter(|s| s.latitude.is_finite() && s.longitude.is_finite() && s.altitude.is_finite() && !s.name.trim().is_empty()),
            air_start: self
                .air_start
                .filter(|a| a.altitude.is_finite() && a.speed.is_finite())
                .map(|a| AirStart { altitude: a.altitude.clamp(0.0, 30_000.0), speed: a.speed.clamp(0.0, 2000.0) }),
            provenance: self.provenance.sanitized(),
        }
    }
}

/// `levels` with the non-finite ones dropped, altitudes in `1..=30 000` m, speeds at least 0 and directions in `0..2π`, sorted
/// by altitude, one per altitude (the last given wins), at most [`MAX_WIND_LEVELS`].
pub fn sanitized_levels(levels: &[WindLevel]) -> Vec<WindLevel> {
    let mut out: Vec<WindLevel> = Vec::with_capacity(levels.len());
    for l in levels.iter().filter(|l| l.altitude.is_finite() && l.speed.is_finite() && l.from.is_finite()) {
        let l = WindLevel { altitude: l.altitude.clamp(1.0, 30_000.0), speed: l.speed.max(0.0), from: l.from.rem_euclid(std::f64::consts::TAU) };
        match out.iter_mut().find(|o| o.altitude == l.altitude) {
            Some(o) => *o = l,
            None => out.push(l),
        }
    }
    out.sort_by(|a, b| a.altitude.total_cmp(&b.altitude));
    out.truncate(MAX_WIND_LEVELS);
    out
}

/// Which drag the flight flies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DragSource {
    /// The build-up (Barrowman / OpenRocket) drag.
    #[default]
    Extended,
    /// The stored CFD drag table where one fits the rocket, the build-up elsewhere.
    CfdTable,
}

/// One stored flight.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlightDef {
    /// Stable id, unique within the rocket.
    pub id: FlightId,
    /// Name in the Simulate list.
    pub name: String,
    /// What it burns.
    pub motor: FlightMotor,
    /// Ejection delay (s) it flies; `None` takes the configuration's own.
    #[serde(default)]
    pub delay: Option<f64>,
    /// Launch site and weather.
    #[serde(default)]
    pub conditions: Conditions,
    /// Where its drag comes from; files without the field fly [`DragSource::Extended`].
    #[serde(default)]
    pub drag: DragSource,
}

impl FlightDef {
    /// The default flight, named `Nominal`, on the active configuration with [`Conditions::default`].
    pub fn nominal(id: FlightId) -> FlightDef {
        FlightDef { id, name: "Nominal".to_string(), motor: FlightMotor::Active, delay: None, conditions: Conditions::default(), drag: DragSource::Extended }
    }
}

/// What a new document holds: the `Nominal` flight.
pub(crate) fn default_flights() -> Vec<FlightDef> {
    vec![FlightDef::nominal(1)]
}

/// The kit's four example flights (SimulateScreen): Nominal, Windy (7 m/s), Hot day (35 °C) and Bigger motor (an AeroTech I284W in
/// the first mount). The shipped example rockets store them; a new document has only `Nominal`.
pub fn example_flights() -> Vec<FlightDef> {
    let nominal = FlightDef::nominal(1);
    let with = |id, name: &str, f: &dyn Fn(&mut FlightDef)| {
        let mut def = FlightDef { id, name: name.to_string(), ..FlightDef::nominal(id) };
        f(&mut def);
        def
    };
    vec![
        nominal,
        with(2, "Windy", &|d| d.conditions.wind_speed = 7.0),
        with(3, "Hot day", &|d| d.conditions.temperature = 273.15 + 35.0),
        with(4, "Bigger motor", &|d| d.motor = FlightMotor::Motor(MotorRef::new("I284W", "AeroTech"))),
    ]
}

/// Most panels the Simulate plots hold.
pub const MAX_PLOT_PANELS: usize = 8;

/// Most data sources (lines) one plot panel overlays.
pub const MAX_PANEL_SOURCES: usize = 4;

/// One plot of the Simulate screen: the data sources it draws, by stable key (`"altitude"`, `"mach"`, ...). The keys belong to the
/// app's channel table; the model only stores them. The first source names the panel; every source on one side of a panel has the
/// same unit, because each side has one y axis: `sources` on the left, `right` (optional) on a second axis at the right.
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
pub const MAX_PLOT_VIEWS: usize = 32;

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
    /// one is kept (in the earlier one's place), layouts are repaired, and at most [`MAX_PLOT_VIEWS`] are kept.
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

    /// The stored flights, in list order. Never empty.
    pub fn flights(&self) -> &[FlightDef] {
        &self.flights
    }

    /// Replaces the stored flights. The list is repaired the way loading repairs it (see [`Rocket::from_bytes`]): duplicate ids
    /// get fresh ones, empty names are numbered, conditions are brought into range, a configuration that does not exist falls
    /// back to the active one, and an empty list becomes the `Nominal` flight.
    pub fn set_flights(&mut self, flights: Vec<FlightDef>) {
        self.flights = flights;
        self.repair_flights();
    }

    /// Makes the flight list valid (see [`set_flights`](Self::set_flights)).
    pub(crate) fn repair_flights(&mut self) {
        let mut flights = std::mem::take(&mut self.flights);
        if flights.is_empty() {
            flights = default_flights();
        }
        let mut seen = std::collections::HashSet::new();
        let mut next = flights.iter().map(|f| f.id).max().map_or(1, |m| m + 1);
        for (i, f) in flights.iter_mut().enumerate() {
            if !seen.insert(f.id) {
                f.id = next;
                next += 1;
                seen.insert(f.id);
            }
            if f.name.trim().is_empty() {
                f.name = format!("Flight {}", i + 1);
            }
            if let FlightMotor::Config(id) = f.motor {
                if self.configuration(id).is_none() {
                    f.motor = FlightMotor::Active;
                }
            }
            if f.delay.is_some_and(|d| !d.is_finite() || d < 0.0) {
                f.delay = None;
            }
            f.conditions = f.conditions.sanitized();
        }
        self.flights = flights;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wind_levels_location_and_air_start_are_brought_into_range() {
        let level = |altitude: f64, speed: f64| WindLevel { altitude, speed, from: -1.0 };
        let c = Conditions {
            wind_levels: vec![level(2000.0, 10.0), level(f64::NAN, 1.0), level(0.0, -3.0), level(2000.0, 12.0), level(500.0, 5.0)],
            location: Some(Location { latitude: 95.0, longitude: 190.0 }),
            air_start: Some(AirStart { altitude: -5.0, speed: 5000.0 }),
            ..Conditions::default()
        }
        .sanitized();
        let alts: Vec<f64> = c.wind_levels.iter().map(|l| l.altitude).collect();
        assert_eq!(alts, [1.0, 500.0, 2000.0]);
        assert_eq!((c.wind_levels[0].speed, c.wind_levels[2].speed), (0.0, 12.0), "clamped, and the last of equal altitudes wins");
        assert!(c.wind_levels.iter().all(|l| (0.0..std::f64::consts::TAU).contains(&l.from)));
        assert_eq!(c.location, Some(Location { latitude: 90.0, longitude: -170.0 }));
        assert_eq!(c.air_start, Some(AirStart { altitude: 0.0, speed: 2000.0 }));
        let many: Vec<WindLevel> = (1..50).map(|i| level(f64::from(i) * 100.0, 1.0)).collect();
        assert_eq!(sanitized_levels(&many).len(), MAX_WIND_LEVELS);
    }

    fn windy() -> FlightDef {
        FlightDef {
            id: 2,
            name: "Windy".to_string(),
            motor: FlightMotor::Motor(MotorRef::new("I284W", "AeroTech")),
            delay: Some(6.0),
            conditions: Conditions { wind_speed: 7.0, turbulence: Turbulence::High, ..Conditions::default() },
            drag: DragSource::CfdTable,
        }
    }

    fn copy_at_origin() -> SiteCopy {
        SiteCopy {
            name: "x".to_string(),
            latitude: 0.0,
            longitude: 0.0,
            altitude: 0.0,
            organiser: None,
            waiver_ft: None,
            note: None,
            origin: SiteOrigin::BuiltIn,
        }
    }

    #[test]
    fn a_site_copy_round_trips_and_an_old_file_has_none() {
        let copy = SiteCopy {
            name: "Test field".to_string(),
            latitude: 34.5,
            longitude: -86.25,
            altitude: 210.0,
            organiser: Some("Club".to_string()),
            waiver_ft: Some(3000.0),
            note: None,
            origin: SiteOrigin::User,
        };
        let mut r = Rocket::default();
        let mut flight = FlightDef::nominal(1);
        flight.conditions.site = Some(copy.clone());
        r.set_flights(vec![flight, FlightDef::nominal(2)]);
        let back = Rocket::from_bytes(&r.to_bytes()).expect("reads back");
        assert_eq!(back.flights()[0].conditions.site, Some(copy));
        assert_eq!(back.flights()[1].conditions.site, None);
        let old: Conditions = serde_json::from_str(r#"{"site_altitude": 50.0}"#).unwrap();
        assert_eq!(old.site, None);
        let bad = Conditions { site: Some(SiteCopy { latitude: f64::NAN, ..copy_at_origin() }), ..Conditions::default() };
        assert_eq!(bad.sanitized().site, None, "a copy that is not a place is dropped");
    }

    #[test]
    fn a_new_document_has_one_nominal_flight() {
        let r = Rocket::default();
        assert_eq!(r.flights(), [FlightDef::nominal(1)]);
        let c = &r.flights()[0].conditions;
        assert_eq!((c.rail_length, c.wind_speed, c.site_altitude, c.field_radius), (1.52, 2.2, 120.0, 300.0));
        assert!((c.launch_angle - 5f64.to_radians()).abs() < 1e-12 && (c.temperature - 288.15).abs() < 1e-12);
    }

    #[test]
    fn flights_round_trip_through_the_file() {
        let mut r = Rocket::default();
        let config = r.active_config_id();
        let mut flights = vec![FlightDef::nominal(1), windy()];
        flights.push(FlightDef { id: 3, name: "On config".to_string(), motor: FlightMotor::Config(config), ..FlightDef::nominal(3) });
        r.set_flights(flights.clone());
        let text = crate::format::cbor_text(&r);
        assert!(text.contains("Windy") && text.contains("I284W"));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.flights(), flights);
        assert_eq!(back, r);
    }

    #[test]
    fn a_document_without_flights_loads_with_nominal() {
        // Files written before flights were stored have no `flights` key (the migration is the serde default).
        let mut value = crate::format::to_value(&Rocket::default());
        value.as_map_mut().unwrap().retain(|(k, _)| k.as_text() != Some("flights"));
        let back = crate::format::from_value(&value).unwrap();
        assert_eq!(back.flights(), [FlightDef::nominal(1)]);
        // An empty list repairs to the same.
        value.as_map_mut().unwrap().push((ciborium::Value::Text("flights".to_string()), ciborium::Value::Array(Vec::new())));
        assert_eq!(crate::format::from_value(&value).unwrap().flights(), [FlightDef::nominal(1)]);
    }

    #[test]
    fn a_flight_without_a_drag_source_flies_extended() {
        let def: FlightDef = serde_json::from_str(r#"{"id":1,"name":"Old","motor":"Active"}"#).unwrap();
        assert_eq!(def.drag, DragSource::Extended);
        let back: FlightDef = serde_json::from_str(&serde_json::to_string(&windy()).unwrap()).unwrap();
        assert_eq!(back.drag, DragSource::CfdTable);
    }

    #[test]
    fn loading_repairs_a_bad_flight_list() {
        let mut r = Rocket::default();
        let bad = FlightDef {
            id: 1,
            name: " ".to_string(),
            motor: FlightMotor::Config(4242),
            delay: Some(f64::NAN),
            conditions: Conditions { wind_speed: -3.0, launch_angle: 9.0, temperature: 5.0, wind_from: -std::f64::consts::FRAC_PI_2, ..Conditions::default() },
            drag: DragSource::Extended,
        };
        r.set_flights(vec![FlightDef::nominal(1), bad]);
        let fixed = r.flights();
        assert_eq!(fixed.len(), 2);
        assert_ne!(fixed[0].id, fixed[1].id, "a duplicate id is replaced");
        assert_eq!(fixed[1].name, "Flight 2");
        assert_eq!(fixed[1].motor, FlightMotor::Active, "a configuration that does not exist is dropped");
        assert_eq!(fixed[1].delay, None);
        let c = &fixed[1].conditions;
        assert_eq!((c.wind_speed, c.launch_angle, c.temperature), (0.0, MAX_LAUNCH_ANGLE, 220.0));
        assert!((c.wind_from - 1.5 * std::f64::consts::PI).abs() < 1e-12);
    }

    #[test]
    fn the_default_plot_layout_is_the_flight_profile_and_is_not_written() {
        let r = Rocket::default();
        let sources: Vec<&str> = r.plot_layout().panels.iter().map(|p| p.sources[0].as_str()).collect();
        assert_eq!(sources, ["altitude", "vertical_velocity", "vertical_acceleration"]);
        assert!(!crate::format::cbor_text(&r).contains("plots"), "the default layout stays out of the file");
        // A file from before the layout existed loads with the default.
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().plot_layout(), &PlotLayout::default());
    }

    #[test]
    fn a_custom_plot_layout_round_trips() {
        let mut r = Rocket::default();
        let mut layout = PlotLayout {
            panels: vec![PlotPanel::new(&["mach"]), PlotPanel::new(&["thrust", "drag", "weight"]), PlotPanel::new(&["cg_station", "cp_station"])],
            x: PlotX::Mach,
            x_key: None,
        };
        layout.panels[1].right = vec!["mass".into()];
        r.set_plot_layout(layout.clone());
        let text = crate::format::cbor_text(&r);
        assert!(text.contains("plots") && text.contains("cp_station"));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.plot_layout(), &layout);
        assert_eq!(back, r);
        // Any source along x round-trips too.
        layout.x_key = Some("speed".into());
        r.set_plot_layout(layout.clone());
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().plot_layout(), &layout);
    }

    #[test]
    fn a_default_layout_writes_neither_the_x_source_nor_a_right_axis() {
        let text = serde_json::to_string(&PlotLayout { x: PlotX::Mach, ..PlotLayout::default() }).unwrap();
        assert!(!text.contains("x_key") && !text.contains("right"), "{text}");
    }

    #[test]
    fn saved_plot_views_round_trip_and_are_repaired() {
        let mut r = Rocket::default();
        assert!(r.plot_views().is_empty());
        assert!(!crate::format::cbor_text(&r).contains("plot_views"));
        let view = |name: &str, x: PlotX| PlotView { name: name.into(), layout: PlotLayout { x, ..PlotLayout::default() } };
        r.set_plot_views(vec![view(" Ascent ", PlotX::Time), view("", PlotX::Time), view("Drift", PlotX::Distance), view("Ascent", PlotX::Mach)]);
        let names: Vec<&str> = r.plot_views().iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, ["Ascent", "Drift"]);
        assert_eq!(r.plot_views()[0].layout.x, PlotX::Mach);
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.plot_views(), r.plot_views());
        r.set_plot_views((0..40).map(|i| view(&format!("v{i}"), PlotX::Time)).collect());
        assert_eq!(r.plot_views().len(), MAX_PLOT_VIEWS);
    }

    #[test]
    fn plot_layouts_are_repaired() {
        let mut r = Rocket::default();
        // Repeats, empty panels and too many sources or panels are cleaned; nothing left means the default.
        r.set_plot_layout(PlotLayout {
            panels: vec![PlotPanel::new(&["a", "a", "b", "c", "d", "e"]), PlotPanel::new::<&str>(&[]), PlotPanel::new(&["f"])],
            x: PlotX::Time,
            x_key: None,
        });
        let panels = &r.plot_layout().panels;
        assert_eq!(panels.len(), 2);
        assert_eq!(panels[0].sources, ["a", "b", "c", "d"]);
        r.set_plot_layout(PlotLayout { panels: (0..20).map(|i| PlotPanel::new(&[format!("s{i}")])).collect(), ..PlotLayout::default() });
        assert_eq!(r.plot_layout().panels.len(), MAX_PLOT_PANELS);
        r.set_plot_layout(PlotLayout { panels: Vec::new(), ..PlotLayout::default() });
        assert_eq!(r.plot_layout(), &PlotLayout::default());
        // The same repair runs on load.
        let mut value = crate::format::to_value(&Rocket::default());
        use ciborium::cbor;
        let panels = cbor!({ "panels" => [{ "sources" => [] }] }).unwrap();
        value.as_map_mut().unwrap().push((ciborium::Value::Text("plots".to_string()), panels));
        assert_eq!(crate::format::from_value(&value).unwrap().plot_layout(), &PlotLayout::default());
    }

    fn forecast_source() -> ValueSource {
        ValueSource {
            kind: SourceKind::Forecast,
            service: "Open-Meteo".to_string(),
            valid: "2026-12-10T14:00:00-08:00".to_string(),
            fetched: "2026-12-10T17:12:03Z".to_string(),
            station: String::new(),
            grid: Some(Location { latitude: 35.352352, longitude: -117.818504 }),
        }
    }

    #[test]
    fn where_the_conditions_came_from_round_trips() {
        let mut flight = FlightDef::nominal(1);
        flight.conditions.provenance =
            Provenance { site: Some(ValueSource::typed()), wind: Some(forecast_source()), temperature: Some(ValueSource::imported("OpenRocket")) };
        let mut r = Rocket::default();
        r.set_flights(vec![flight.clone(), FlightDef::nominal(2)]);
        let back = Rocket::from_bytes(&r.to_bytes()).expect("reads back");
        assert_eq!(back.flights()[0].conditions.provenance, flight.conditions.provenance);
        assert!(back.flights()[1].conditions.provenance.is_empty());
        assert_eq!(back, r);
    }

    #[test]
    fn a_flight_without_provenance_writes_none_and_an_older_file_reads() {
        let r = Rocket::default();
        assert!(!crate::format::cbor_text(&r).contains("provenance"), "nothing recorded, nothing written");
        let old: Conditions = serde_json::from_str(r#"{"site_altitude": 50.0}"#).unwrap();
        assert!(old.provenance.is_empty());
        let text = serde_json::to_string(&ValueSource::typed()).unwrap();
        assert_eq!(text, r#"{"kind":"Typed"}"#, "empty strings and no grid point stay out of the file");
    }

    /// Provenance is a field an older reader skips, so a document that has it still requires the base format and an older build
    /// reads the conditions without it (see the format docs).
    #[test]
    fn provenance_does_not_raise_the_required_format() {
        let mut flight = FlightDef::nominal(1);
        flight.conditions.provenance.wind = Some(forecast_source());
        let mut r = Rocket::default();
        r.set_flights(vec![flight]);
        assert_eq!(r.requires(), crate::FORMAT_BASE);
        let bytes = r.to_bytes();
        assert_eq!((u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]])), (1, 0));
        // A reader that has no such field (an older build's `Conditions`) reads the same bytes: serde skips what it does not know.
        #[derive(Deserialize)]
        #[serde(default)]
        #[allow(dead_code)]
        struct Older {
            rail_length: f64,
            wind_speed: f64,
        }
        impl Default for Older {
            fn default() -> Self {
                Older { rail_length: 0.0, wind_speed: 0.0 }
            }
        }
        let mut cbor = Vec::new();
        ciborium::into_writer(&r.flights()[0].conditions, &mut cbor).unwrap();
        assert!(String::from_utf8_lossy(&cbor).contains("provenance"));
        let older: Older = ciborium::from_reader(cbor.as_slice()).expect("an older reader skips the field");
        assert_eq!(older.rail_length, 1.52);
    }

    #[test]
    fn a_grid_point_that_is_not_a_place_is_dropped() {
        let bad = ValueSource { grid: Some(Location { latitude: f64::NAN, longitude: 0.0 }), ..forecast_source() };
        let c = Conditions { provenance: Provenance { wind: Some(bad), ..Provenance::default() }, ..Conditions::default() }.sanitized();
        assert_eq!(c.provenance.wind.map(|s| s.grid), Some(None));
    }
}
