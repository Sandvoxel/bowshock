//! An edit of the selected flights' conditions and how it is applied to their specs.

use bowshock_app_core::flight::FlightId;
use bowshock_sim::Turbulence;

use super::{sites, State};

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
    /// A forecast wind: the ground wind, the levels above it and, when asked for, the forecast temperature (K), with its source.
    Forecast { speed: f64, from: f64, levels: Vec<bowshock_model::WindLevel>, temperature: Option<f64>, source: bowshock_model::ValueSource },
}

impl Edit {
    /// What the edit changes, in the words of the undo step (`Set rail length on 3 flights`).
    pub(super) fn label(&self) -> &'static str {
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
    pub(super) fn named(&self) -> bool {
        matches!(
            self,
            Edit::WindLevels(_) | Edit::Latitude(_) | Edit::Longitude(_) | Edit::AirStart(_) | Edit::Site(_) | Edit::Named(_) | Edit::Forecast { .. }
        )
    }

    /// The undo step of a single flight's edit that [`Edit::named`] names.
    pub(super) fn title(&self) -> String {
        match self {
            Edit::Forecast { .. } => "Wind from forecast".to_string(),
            other => format!("Set {}", other.label()),
        }
    }
}

impl State {
    /// Applies `edit` to the conditions of every flight in `ids`.
    pub(super) fn edit(&mut self, edit: Edit, ids: &[FlightId]) {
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
            // A hand-changed value is typed, whatever set it before; an unchanged one keeps its source, and a named site says
            // where its place came from itself.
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
}
