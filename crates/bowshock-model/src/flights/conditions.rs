//! The launch site and weather of a flight.

use serde::{Deserialize, Serialize};

use super::{Provenance, SiteCopy};

/// Largest rail tilt from vertical a flight may have (rad): 70°.
pub(super) const MAX_LAUNCH_ANGLE: f64 = 70.0 * std::f64::consts::PI / 180.0;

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

/// A flight that starts in the air instead of on the pad: at `altitude`, already moving at `speed` along the launch direction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AirStart {
    /// Altitude above the launch site (m).
    pub altitude: f64,
    /// Speed along the launch direction (m/s).
    pub speed: f64,
}

/// Most levels a wind profile keeps.
pub(super) const MAX_WIND_LEVELS: usize = 32;

/// The launch site and weather of a flight. SI throughout: metres, radians, kelvin, m/s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Conditions {
    /// Launch rail length (m).
    pub rail_length: f64,
    /// Rail tilt from vertical (rad), `0..=``MAX_LAUNCH_ANGLE`.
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
    /// The wind above the ground, by ascending altitude: each level is a point above the 0 m wind (`wind_speed`/`wind_from`), the east and north
    /// components vary linearly between points and hold above the top. Empty for a wind that is the same at every altitude.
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
    pub(super) fn sanitized(&self) -> Conditions {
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
/// by altitude, one per altitude (the last given wins), at most `MAX_WIND_LEVELS`.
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
