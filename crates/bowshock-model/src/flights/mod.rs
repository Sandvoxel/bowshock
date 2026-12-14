//! Stored flight definitions: the scenarios of the Simulate screen (a name, which motors it burns, launch conditions), saved with the document.
//! A flight names a configuration or one motor and flies the rocket as it is when run; results are not stored. A new document has one flight, `Nominal`.

mod conditions;
mod plots;
mod provenance;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::config::{ConfigId, MotorRef};
use crate::rocket::Rocket;

pub use conditions::{sanitized_levels, AirStart, Conditions, Location, Turbulence, WindLevel};
pub(crate) use plots::plots_are_default;
pub use plots::{PlotLayout, PlotPanel, PlotView, PlotX, MAX_PANEL_SOURCES, MAX_PLOT_PANELS};
pub use provenance::{Provenance, SiteCopy, SiteOrigin, SourceKind, ValueSource};

/// Identifies a flight within a [`Rocket`].
pub type FlightId = u64;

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

/// Which drag the flight flies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DragSource {
    /// The build-up (Barrowman) drag.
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

/// The kit's example flights (SimulateScreen): Nominal, Windy (7 m/s), Hot day (35 °C) and, when a second configuration id is
/// given, Bigger motor on that configuration. The shipped example rockets store them; a new document has only `Nominal`.
pub fn example_flights(bigger_motor: Option<ConfigId>) -> Vec<FlightDef> {
    let nominal = FlightDef::nominal(1);
    let with = |id, name: &str, f: &dyn Fn(&mut FlightDef)| {
        let mut def = FlightDef { id, name: name.to_string(), ..FlightDef::nominal(id) };
        f(&mut def);
        def
    };
    let mut flights = vec![
        nominal,
        with(2, "Windy", &|d| d.conditions.wind_speed = 7.0),
        with(3, "Hot day", &|d| d.conditions.temperature = 273.15 + 35.0),
    ];
    if let Some(config) = bigger_motor {
        flights.push(with(4, "Bigger motor", &|d| d.motor = FlightMotor::Config(config)));
    }
    flights
}

impl Rocket {
    /// The stored flights, in list order. Never empty.
    pub fn flights(&self) -> &[FlightDef] {
        &self.flights
    }

    /// Replaces the stored flights, repaired as loading repairs them (see [`Rocket::from_bytes`]): duplicate ids renumbered, empty names numbered,
    /// conditions clamped, a missing configuration falls back to the active one, an empty list becomes `Nominal`.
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
