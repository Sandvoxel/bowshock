//! A Simulate flight: launch conditions plus a motor choice, and the result of its last run.
//! The definition is stored in the document ([`bowshock_model::FlightDef`]); [`prepare`] builds the input at run time, so a run is *stale* when its [`Spec`] or document revision differs.

use std::sync::Arc;
use std::time::Duration;

use bowshock_model::{AirStart, FlightDef, Location, WindLevel};
use bowshock_sim::from_model::{Level, Warning};
use bowshock_sim::{BranchKind, EventKind, FlightResult, Turbulence};

use bowshock_app_core::checks::{Checks, Id};
use bowshock_app_core::envelope;
use bowshock_app_core::flight::{FlightId, Spec};
use bowshock_app_core::uncertainty::Band;
use bowshock_ui::units::{self, Quantity, UnitSystem};
use bowshock_ui::widgets::chip::Severity;

/// The times of the flight a result number points at (clicking the number moves the plot crosshair there).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Times {
    /// Rail exit.
    pub rail_exit: f64,
    /// Last burnout.
    pub burnout: f64,
    /// Apogee.
    pub apogee: f64,
    /// Peak ground speed on the way up.
    pub max_speed: f64,
    /// Peak Mach number on the way up.
    pub max_mach: f64,
    /// Peak acceleration on the way up.
    pub max_accel: f64,
    /// Peak spin rate on the way up (the largest roll rate of either sense).
    pub max_roll: f64,
    /// First recovery deployment, if any.
    pub deploy: Option<f64>,
    /// Ground contact.
    pub landing: f64,
}

impl Times {
    /// Reads the event times and the peak instants out of `result`.
    pub fn of(result: &FlightResult) -> Times {
        let mut t = Times { landing: result.summary.flight_time, apogee: result.summary.time_to_apogee, ..Times::default() };
        for e in &result.trajectory.events {
            match e.kind {
                EventKind::RailExit => t.rail_exit = e.t,
                EventKind::Burnout => t.burnout = t.burnout.max(e.t),
                EventKind::Apogee => t.apogee = e.t,
                EventKind::Deploy(_) => t.deploy = Some(t.deploy.map_or(e.t, |d: f64| d.min(e.t))),
                EventKind::Landing => t.landing = e.t,
                _ => {}
            }
        }
        let up = result.trajectory.samples.iter().take_while(|s| s.t <= t.apogee);
        let (mut v, mut m, mut a, mut r) = (f64::MIN, f64::MIN, f64::MIN, 0.0);
        for s in up {
            if s.speed > v {
                (v, t.max_speed) = (s.speed, s.t);
            }
            if s.mach > m {
                (m, t.max_mach) = (s.mach, s.t);
            }
            if s.acceleration > a {
                (a, t.max_accel) = (s.acceleration, s.t);
            }
            if s.roll_rate.abs() > r {
                (r, t.max_roll) = (s.roll_rate.abs(), s.t);
            }
        }
        t
    }
}

/// One finished run of a flight.
#[derive(Debug, Clone)]
pub struct Run {
    /// The conditions it flew.
    pub spec: Spec,
    /// The document revision it flew.
    pub revision: u64,
    pub(super) vehicle_revision: u64,
    pub(super) terrain: Option<Arc<bowshock_sim::terrain::Terrain>>,
    /// Flown over flat ground although its site has a location and terrain is on: the terrain had not arrived yet.
    pub flat_ground: bool,
    /// The trajectory and summary.
    pub result: Arc<FlightResult>,
    /// Wall-clock time the simulation took.
    pub took: Duration,
    /// The simulation's fine time step (s).
    pub dt: f64,
    /// The ejection delay it flew (s); infinite for a plugged motor.
    pub delay: f64,
    /// Instants of the headline numbers.
    pub times: Times,
    /// The ticket of the launch that flew it: the band that comes back later is stored only on the run it was flown from.
    pub ticket: u64,
    /// Where it leaves what the model has data for ([`bowshock_app_core::envelope`]); notices, not part of [`severity`](Self::severity).
    pub notices: Vec<envelope::Notice>,
    /// Where the headline numbers land when the thrust, mass, aerodynamics, wind and rail vary ([`bowshock_app_core::uncertainty`]); `None` until
    /// the study that follows every run has finished, or when it died.
    pub band: Option<Band>,
    /// The study is running on a worker thread.
    pub band_running: bool,
}

impl Run {
    /// The worst thing wrong with this flight, `Ok` when nothing: unstable off the rail is an error; a slow rail exit, a hard
    /// landing or a landing outside the field is a warning.
    pub fn severity(&self, checks: &Checks) -> Severity {
        let s = &self.result.summary;
        if checks.on(Id::OffRail) && s.stability_off_rail_cal < checks.value(Id::OffRail) {
            Severity::Err
        } else if (checks.on(Id::RailExit) && s.rail_exit_velocity < checks.rail_exit())
            || (checks.on(Id::LandingSpeed) && s.ground_hit_velocity > checks.landing_speed())
            || (checks.on(Id::OutsideField) && !self.in_field())
            || self.result.branches.iter().any(|b| b.kind == BranchKind::Body && checks.lands_hard(b.summary.ground_hit_velocity, b.summary.landing_mass))
        {
            Severity::Warn
        } else {
            Severity::Ok
        }
    }

    /// Whether it lands within the field radius it was flown with.
    pub fn in_field(&self) -> bool {
        self.result.summary.landing.0 <= self.spec.field_radius
    }

    /// Warnings and errors for the status strip from this completed run.
    pub fn warnings(&self, name: &str, checks: &Checks, sys: UnitSystem) -> Vec<Warning> {
        let s = &self.result.summary;
        let mut out = Vec::new();
        let warn = |level, message| Warning { level, message, part: None, target: None, check: None };
        if !s.apogee.is_finite() || !s.max_velocity.is_finite() || !s.max_mach.is_finite() || !s.ground_hit_velocity.is_finite() || !s.landing.0.is_finite() {
            out.push(warn(Level::Err, format!("{name}: simulation produced non-finite values")));
        }
        if s.rail_exit_velocity <= 0.0 {
            out.push(warn(Level::Err, format!("{name}: rocket never left the launch rail")));
        }
        let aoa_deg = s.peak_angle_of_attack.to_degrees();
        if aoa_deg > 25.0 {
            out.push(warn(Level::Err, format!("{name}: unstable flight (peak angle of attack {aoa_deg:.0}°)")));
        }
        if checks.on(Id::OffRail) && s.stability_off_rail_cal < checks.value(Id::OffRail) {
            let level = if s.stability_off_rail_cal < 0.5 { Level::Err } else { Level::Warn };
            let min = checks.value(Id::OffRail);
            let cal = format!("{:.2}", s.stability_off_rail_cal).replace('-', "\u{2212}");
            out.push(warn(level, format!("Off-rail stability {cal} cal, below {min:.1} cal minimum")));
        }
        if checks.on(Id::RailExit) && s.rail_exit_velocity > 0.0 && s.rail_exit_velocity < checks.rail_exit() {
            out.push(warn(
                Level::Warn,
                format!(
                    "Rail exit speed {}, below {} minimum",
                    units::with_unit_scaled(s.rail_exit_velocity, Quantity::Velocity, sys, 1),
                    units::with_unit_scaled(checks.rail_exit(), Quantity::Velocity, sys, 0),
                ),
            ));
        }
        if checks.lands_hard(s.ground_hit_velocity, s.landing_mass) {
            let msg = if checks.on(Id::LandingSpeed) && s.ground_hit_velocity > checks.landing_speed() {
                format!(
                    "Hard landing: {}, above {} limit",
                    units::with_unit_scaled(s.ground_hit_velocity, Quantity::Velocity, sys, 1),
                    units::with_unit_scaled(checks.landing_speed(), Quantity::Velocity, sys, 1),
                )
            } else {
                let energy = 0.5 * s.landing_mass * s.ground_hit_velocity * s.ground_hit_velocity;
                format!("Hard landing: {energy:.0} J, above {:.0} J limit", checks.value(Id::LandingEnergy))
            };
            out.push(warn(Level::Warn, msg));
        }
        for branch in self.result.branches.iter().filter(|b| b.kind == BranchKind::Body) {
            let bs = &branch.summary;
            if checks.lands_hard(bs.ground_hit_velocity, bs.landing_mass) {
                out.push(warn(
                    Level::Warn,
                    format!("{} hard landing: {}", branch.name, units::with_unit_scaled(bs.ground_hit_velocity, Quantity::Velocity, sys, 1)),
                ));
            }
        }
        if checks.on(Id::OutsideField) && !self.in_field() {
            out.push(warn(
                Level::Warn,
                format!(
                    "Lands outside field: {} from pad ({} radius)",
                    units::with_unit_scaled(s.landing.0, Quantity::Altitude, sys, 0),
                    units::with_unit_scaled(self.spec.field_radius, Quantity::Altitude, sys, 0),
                ),
            ));
        }
        if let Some(r) = s.roll_resonance {
            let pitch = r.pitch_frequency / std::f64::consts::TAU;
            let msg = if r.crossed {
                format!("Roll–pitch resonance: spin crosses pitch frequency ({pitch:.1} Hz) at {:.1} s", r.time)
            } else {
                format!(
                    "Roll–pitch resonance: spin within {:.0}% of pitch frequency ({pitch:.1} Hz) at {:.1} s",
                    100.0 * (r.roll_rate / r.pitch_frequency - 1.0).abs(),
                    r.time,
                )
            };
            out.push(warn(Level::Warn, msg));
        }
        out
    }
}

/// One flight of the list.
#[derive(Debug, Clone)]
pub struct Flight {
    /// Stable id.
    pub id: FlightId,
    /// Name in the list.
    pub name: String,
    /// What it flies.
    pub spec: Spec,
    /// The apogee (m above the pad) the rocket really reached on this flight. Not part of [`Spec`]: recording it never stales the run.
    pub measured: Option<f64>,
    /// The compare colour slot (1–4, `series-1…4`) while ticked; stays with the flight.
    pub slot: Option<u8>,
    /// The last finished run.
    pub run: Option<Run>,
    /// A run is in flight on a worker thread.
    pub running: bool,
    /// Why the last attempt could not run (the rocket has no motor, ...).
    pub error: Option<String>,
    /// Bumped on every launch so a superseded run's result is ignored.
    pub ticket: u64,
}

impl Flight {
    /// A flight that has not run.
    pub fn new(id: FlightId, name: impl Into<String>, spec: Spec) -> Flight {
        Flight { id, name: name.into(), spec, measured: None, slot: None, run: None, running: false, error: None, ticket: 0 }
    }

    /// Whether its result no longer matches its conditions or the document.
    pub fn is_stale(&self, revision: u64) -> bool {
        self.run.as_ref().is_some_and(|r| r.spec != self.spec || r.revision != revision)
    }

    /// A flight that has not run, with the conditions stored in `def`.
    pub fn from_def(def: &FlightDef) -> Flight {
        Flight { measured: def.measured_apogee, ..Flight::new(def.id, def.name.clone(), Spec::of(def)) }
    }

    /// The stored definition of this flight.
    pub fn def(&self) -> FlightDef {
        FlightDef { measured_apogee: self.measured, ..self.spec.stored(self.id, &self.name) }
    }
}

/// The value every item of `values` has, or `None` when they differ (or there are none).
fn agree<T: PartialEq>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let first = values.next()?;
    values.all(|v| v == first).then_some(first)
}

/// What the conditions of several flights have in common (the CONDITIONS panel of a multi-selection): `Some(value)` where every
/// flight agrees, `None` where they differ, which the panel shows as the kit's mixed `—` until the field is edited.
#[derive(Debug, Clone, PartialEq)]
pub struct Shared {
    /// Launch rail length (m).
    pub rail_length: Option<f64>,
    /// Rail tilt from vertical (rad).
    pub launch_angle: Option<f64>,
    /// Mean wind speed (m/s).
    pub wind_speed: Option<f64>,
    /// Direction the wind blows from (rad).
    pub wind_from: Option<f64>,
    /// Gust intensity.
    pub turbulence: Option<Turbulence>,
    /// Site altitude (m).
    pub site_altitude: Option<f64>,
    /// Ground temperature (K).
    pub temperature: Option<f64>,
    /// Field radius (m).
    pub field_radius: Option<f64>,
    /// The wind profile.
    pub wind_levels: Option<Vec<WindLevel>>,
    /// The launch location (`Some(None)`: none of the flights has one).
    pub location: Option<Option<Location>>,
    /// The air start (`Some(None)`: every flight starts on the pad).
    pub air_start: Option<Option<AirStart>>,
}

impl Shared {
    /// What `flights` have in common. An empty set agrees on nothing.
    pub fn of(flights: &[&Flight]) -> Shared {
        let specs = || flights.iter().map(|f| &f.spec);
        Shared {
            rail_length: agree(specs().map(|s| s.rail_length)),
            launch_angle: agree(specs().map(|s| s.launch_angle)),
            wind_speed: agree(specs().map(|s| s.wind_speed)),
            wind_from: agree(specs().map(|s| s.wind_from)),
            turbulence: agree(specs().map(|s| s.turbulence)),
            site_altitude: agree(specs().map(|s| s.site_altitude)),
            temperature: agree(specs().map(|s| s.temperature)),
            field_radius: agree(specs().map(|s| s.field_radius)),
            wind_levels: agree(specs().map(|s| s.wind_levels.clone())),
            location: agree(specs().map(|s| s.location)),
            air_start: agree(specs().map(|s| s.air_start)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_app_core::flight::MotorChoice;

    #[test]
    fn the_kit_flights_are_nominal_windy_hot_and_bigger() {
        let flights: Vec<Flight> = bowshock_model::example_flights(Some(2)).iter().map(Flight::from_def).collect();
        let names: Vec<&str> = flights.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["Nominal", "Windy", "Hot day", "Bigger motor"]);
        assert_eq!(flights[1].spec.wind_speed, 7.0);
        assert!((flights[2].spec.temperature - 308.15).abs() < 1e-9);
        assert_eq!(flights[3].spec.motor, MotorChoice::Config(2));
        // Ids are unique.
        assert!(flights.windows(2).all(|w| w[0].id != w[1].id));
        // A flight survives the trip through its stored form.
        assert!(flights.iter().all(|f| Flight::from_def(&f.def()).spec == f.spec));
    }

    #[test]
    fn a_measured_apogee_is_stored_but_never_stales_a_run() {
        let mut def = FlightDef::nominal(1);
        def.measured_apogee = Some(350.0);
        let f = Flight::from_def(&def);
        assert_eq!(f.measured, Some(350.0));
        assert_eq!(f.def(), def);
        assert_eq!(f.spec, Flight::from_def(&FlightDef::nominal(1)).spec);
    }

    #[test]
    fn a_result_is_stale_when_the_spec_or_the_document_changes() {
        let mut f = Flight::new(1, "x", Spec::default());
        assert!(!f.is_stale(0), "no run, nothing to be stale");
        f.run = Some(Run {
            spec: f.spec.clone(),
            revision: 3,
            vehicle_revision: 3,
            terrain: None,
            flat_ground: false,
            result: Arc::new(FlightResult::default()),
            took: Duration::ZERO,
            dt: 0.001,
            delay: 10.0,
            times: Times::default(),
            ticket: 0,
            notices: Vec::new(),
            band: None,
            band_running: false,
        });
        assert!(!f.is_stale(3));
        assert!(f.is_stale(4));
        f.spec.wind_speed = 3.0;
        assert!(f.is_stale(3));
    }
}
