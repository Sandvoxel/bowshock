//! Where a flight's launch site and weather values came from.

use serde::{Deserialize, Serialize};

use super::Location;

/// Where a [`SiteCopy`] was copied from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SiteOrigin {
    /// A site that ships with the app.
    BuiltIn,
    /// A site from the user's own list.
    User,
}

/// A copy of the launch site a flight was set to, so the file still says where it flew when the opening machine's site lists differ. The flight
/// flies its conditions' altitude and location, never this copy; it is what the Site picker names and offers to save.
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

/// Where a group of condition values (see [`Provenance`]) came from. Only what applies to the kind is filled: a typed source has nothing else,
/// a forecast its service, valid and fetch times and grid point, an import the program it was read from.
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

/// Where the site and weather values of a flight's [`super::Conditions`] came from, one source per group (`None` when nothing recorded it). Editing a
/// group by hand makes its source [`ValueSource::typed`]; provenance never changes what a flight flies.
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
    pub(super) fn sanitized(&self) -> Provenance {
        let clean = |s: &Option<ValueSource>| {
            s.clone().map(|mut s| {
                s.grid = s.grid.filter(|g| g.latitude.is_finite() && g.longitude.is_finite());
                s
            })
        };
        Provenance { site: clean(&self.site), wind: clean(&self.wind), temperature: clean(&self.temperature) }
    }
}
