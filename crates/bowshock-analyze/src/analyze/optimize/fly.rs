//! Flying one design: building it from its variables, the flights it takes (one, or one per dispersed draw) and the [`Metrics`] they add up to.

use std::sync::Arc;

use bowshock_model::{ConfigId, MotorRef, NoseShape, PartId, PartKind, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{self, Phase};
use bowshock_sim::{simulate_summary, AirState, Atmosphere, DispersedFlights, Launch, SimInput, Summary};

use super::{Metrics, Problem, ROBUST_QUANTILE};
use crate::analyze::percentile;
use bowshock_app_core::flight::{first_mount_of, launch_of, MotorChoice as FlightMotorChoice};
use bowshock_app_core::flutter::stocks;

/// Mach at which the static margin is taken (the builder's).
const MARGIN_MACH: f64 = 0.3;

/// Shared immutable context built once per search: a lean base [`Rocket`] (shared across workers via `Arc`) plus precomputed [`Launch`] and ground [`AirState`].
pub(super) struct Base {
    rocket: Arc<Rocket>,
    launch: Launch,
    ground_air: AirState,
}

impl Base {
    pub(super) fn new(problem: &Problem) -> Self {
        let rocket = Arc::new(lean_rocket(&problem.rocket));
        let launch = launch_of(&problem.spec);
        let ground_air = Atmosphere::new(launch.site_altitude, launch.ground_temperature).at_agl(0.0);
        Self { rocket, launch, ground_air }
    }
}

/// Strips non-flight document metadata once so per-candidate clones copy only geometry, masses, configs, formulas and recovery.
fn lean_rocket(src: &Rocket) -> Rocket {
    let mut rocket = src.clone();
    rocket.name.clear();
    rocket.designer.clear();
    rocket.info = Default::default();
    rocket.set_carried(Default::default());
    rocket.set_flights(Vec::new());
    rocket.set_plot_views(Vec::new());
    rocket.set_plot_layout(Default::default());
    for id in rocket.ids() {
        rocket.set_note(id, "");
    }
    for id in rocket.sourcing().keys().copied().collect::<Vec<_>>() {
        rocket.set_sourcing(id, None);
    }
    for id in rocket.parked().iter().map(|p| p.id).collect::<Vec<_>>() {
        rocket.delete_parked(id);
    }
    for id in rocket.check_overrides().keys().cloned().collect::<Vec<_>>() {
        rocket.set_check_override(&id, Default::default());
    }
    rocket
}

/// The flights a design takes.
enum Flights {
    Nominal(SimInput),
    Dispersed(DispersedFlights),
}

/// A design built and ready to fly: what its flights need and what they do not change.
pub(super) struct Prepared {
    /// The variables' values as the rocket has them (formulas applied).
    values: Vec<f64>,
    margin: f64,
    mass: f64,
    /// Lowest flutter velocity of the fins (m/s); `None` without fins.
    flutter_velocity: Option<f64>,
    flights: Flights,
}

/// A design's numbers and what the goal makes of them.
pub(super) struct Measured {
    pub(super) values: Vec<f64>,
    pub(super) metrics: Metrics,
    /// The goal's objective (minimised), before penalties.
    pub(super) objective: f64,
    /// The goal's metric, at the quantile the objective is read at when robust.
    pub(super) goal: f64,
}

/// Swaps `mref` into `(config, mount)` on `rocket`, giving an empty slot a usable delay.
fn apply_motor(rocket: &mut Rocket, db: &MotorDb, config: ConfigId, mount: PartId, mref: &MotorRef) -> Result<(), String> {
    let was_empty = rocket.configuration(config).and_then(|c| c.slot(mount)).is_none_or(|s| s.motor.is_none() && s.delay == 0.0);
    if !rocket.select_configuration(config) {
        return Err("that configuration no longer exists".to_string());
    }
    rocket.set_motor(config, mount, Some(mref.clone())).map_err(|e| e.to_string())?;
    if was_empty {
        let delay = from_model::find_motor(db, mref)
            .and_then(|m| m.delays.iter().copied().fold(None::<f64>, |a, d| Some(a.map_or(d, |x| x.max(d)))))
            .unwrap_or(f64::INFINITY);
        let _ = rocket.set_motor_delay(config, mount, delay);
    }
    Ok(())
}

/// Replaces the profile family of nose cone `part` on `rocket`, keeping its dimensions and valid tip radius.
pub(crate) fn apply_nose_shape(rocket: &mut Rocket, part: PartId, shape: NoseShape) -> Result<(), String> {
    let Some(PartKind::NoseCone { length, diameter, tip_radius, .. }) = rocket.part(part).map(|p| p.kind.clone()) else {
        return Err("nose cone part no longer exists".to_string());
    };
    if !rocket.set_kind(part, PartKind::NoseCone { shape, length, diameter, tip_radius }) {
        return Err("nose cone shape cannot be set".to_string());
    }
    Ok(())
}

/// Applies `problem.spec`'s motor and delay overrides to `rocket` in place (skipping motor when the search already applied a candidate motor).
fn apply_flight_spec(rocket: &mut Rocket, problem: &Problem, motor_overridden: bool) -> Result<(), String> {
    let motor_choice = (!motor_overridden).then_some(&problem.spec.motor);
    let needs_mount = matches!(motor_choice, Some(FlightMotorChoice::Motor(_))) || problem.spec.delay.is_some();
    let mount = needs_mount.then(|| first_mount_of(rocket)).flatten();
    if let Some(choice) = motor_choice {
        match choice {
            FlightMotorChoice::Active => {}
            FlightMotorChoice::Config(id) => {
                if !rocket.select_configuration(*id) {
                    return Err("that configuration no longer exists".to_string());
                }
            }
            FlightMotorChoice::Motor(m) => {
                let mount = mount.as_ref().ok_or("the rocket has no motor mount")?;
                rocket.set_motor(rocket.active_config_id(), mount.id, Some(m.clone())).map_err(|e| e.to_string())?;
            }
        }
    }
    if let (Some(delay), Some(mount)) = (problem.spec.delay, mount.as_ref()) {
        rocket.set_motor_delay(rocket.active_config_id(), mount.id, delay).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Builds the design with `values` (SI) and optional `motor`/`nose_shape`: its dimensions, balance, flight input and, when robust, its dispersed draws.
pub(super) fn prepare(
    base: &Base,
    problem: &Problem,
    values: &[f64],
    motor: Option<&MotorRef>,
    nose_shape: Option<(PartId, NoseShape)>,
) -> Result<Prepared, String> {
    let mut rocket = (*base.rocket).clone();
    let motor_overridden = if let (Some(ms), Some(mref)) = (&problem.motor_search, motor) {
        apply_motor(&mut rocket, &problem.motors, ms.config, ms.mount, mref)?;
        true
    } else {
        false
    };
    if let Some((part, shape)) = nose_shape {
        apply_nose_shape(&mut rocket, part, shape)?;
    }
    for (v, &value) in problem.variables.iter().zip(values) {
        rocket.set_dim(v.field.part, v.field.dim, value).ok_or("a dimension cannot be set")?;
    }
    rocket.apply_formulas();
    let actual: Vec<f64> = problem.variables.iter().take(values.len()).map(|v| rocket.dim(v.field.part, v.field.dim).unwrap_or(f64::NAN)).collect();
    let balance = from_model::balance(&rocket, &problem.motors, Phase::Full, MARGIN_MACH, 0.0, true).map_err(|e| e.to_string())?;
    apply_flight_spec(&mut rocket, problem, motor_overridden)?;
    let input = from_model::sim_input(&rocket, &problem.motors, Phase::Full, base.launch.clone()).map_err(|e| format!("Cannot fly: {e}"))?;
    if input.vehicle.stages.iter().all(|s| s.motor.is_none()) {
        return Err("Cannot fly: no motor in the configuration".to_string());
    }
    let fin_stocks = stocks(&rocket, &input.vehicle);
    let flutter_velocity =
        (!fin_stocks.is_empty()).then(|| fin_stocks.iter().map(|st| bowshock_sim::flutter_velocity(&st.fin, &base.ground_air)).fold(f64::INFINITY, f64::min));
    let flights = match &problem.robust {
        Some(r) => Flights::Dispersed(DispersedFlights::new(&input, r.draws, &r.sigma)),
        None => Flights::Nominal(input),
    };
    Ok(Prepared { values: actual, margin: balance.margin_cal, mass: balance.mass, flutter_velocity, flights })
}

impl Prepared {
    /// How many flights the design takes.
    pub(super) fn flights(&self) -> usize {
        match &self.flights {
            Flights::Nominal(_) => 1,
            Flights::Dispersed(d) => d.len(),
        }
    }

    /// Flies flight `i` for its summary.
    pub(super) fn fly(&self, i: usize) -> Summary {
        match &self.flights {
            Flights::Nominal(input) => simulate_summary(input),
            Flights::Dispersed(d) => d.fly(i),
        }
    }

    /// The numbers of one flight.
    fn metrics_of(&self, s: &Summary) -> Metrics {
        let flutter_margin = self.flutter_velocity.filter(|_| s.max_velocity > 1.0).map(|v| v / s.max_velocity).filter(|r| r.is_finite());
        Metrics {
            margin: self.margin,
            mass: self.mass,
            apogee: s.apogee,
            max_velocity: s.max_velocity,
            max_mach: s.max_mach,
            rail_exit: s.rail_exit_velocity,
            landing_distance: s.landing.0,
            flutter_margin,
        }
    }

    /// The design's numbers from the summaries of its flights: the one flight's, or the conservative quantiles over the draws (the bad side of
    /// each: high apogee and speed and drift can break a limit, a slow rail exit or a thin flutter margin can), the goal at [`ROBUST_QUANTILE`].
    pub(super) fn measure(self, problem: &Problem, summaries: &[Summary]) -> Result<Measured, String> {
        let flights: Vec<Metrics> = summaries.iter().map(|s| self.metrics_of(s)).collect();
        if flights.is_empty() || !flights.iter().all(|m| m.apogee.is_finite() && m.margin.is_finite()) {
            return Err("the flight gave no result".to_string());
        }
        let goal = problem.goal;
        let (metrics, objective, goal_metric) = if problem.robust.is_none() {
            let m = flights[0];
            (m, goal.objective(goal.metric(&m)), goal.metric(&m))
        } else {
            let quantile = |value: fn(&Metrics) -> f64, q: f64| {
                let mut v: Vec<f64> = flights.iter().map(value).collect();
                v.sort_by(f64::total_cmp);
                percentile(&v, q)
            };
            let (high, low) = (ROBUST_QUANTILE, 1.0 - ROBUST_QUANTILE);
            let mut flutter: Vec<f64> = flights.iter().filter_map(|m| m.flutter_margin).collect();
            flutter.sort_by(f64::total_cmp);
            let metrics = Metrics {
                margin: self.margin,
                mass: self.mass,
                apogee: quantile(|m| m.apogee, high),
                max_velocity: quantile(|m| m.max_velocity, high),
                max_mach: quantile(|m| m.max_mach, high),
                rail_exit: quantile(|m| m.rail_exit, low),
                landing_distance: quantile(|m| m.landing_distance, high),
                flutter_margin: (!flutter.is_empty()).then(|| percentile(&flutter, low)),
            };
            // The goal's draws by objective; reading the same rank in the goal metric gives the goal of the draw the objective stands for.
            let mut draws: Vec<(f64, f64)> = flights.iter().map(|m| (goal.objective(goal.metric(m)), goal.metric(m))).collect();
            draws.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (objectives, metric): (Vec<f64>, Vec<f64>) = draws.into_iter().unzip();
            (metrics, percentile(&objectives, high), percentile(&metric, high))
        };
        Ok(Measured { values: self.values, metrics, objective, goal: goal_metric })
    }
}
