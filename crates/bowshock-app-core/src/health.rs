//! What a flight says about the document: the fin flutter margin along it, each device's descent rate and the ejection delay's
//! optimum ([`Flight`]), flown with the default launch by [`fly`]. [`Physics`](crate::physics::Physics) keeps it for the document
//! revision it was flown for and reflies only when the document changes; the status strip counts its [`issues`] and the
//! inspector's health chips judge by it.

use bowshock_model::Rocket;
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{self, Check, Level, Phase, Warning};
use bowshock_sim::{simulate, Launch};

use crate::checks::{Checks, Id};
use crate::envelope;
use crate::flutter::{stocks, FlutterAnalysis};
use bowshock_ui::widgets::chip::Severity;

/// What the flight told us: the flutter margin along it and each device's descent rate.
#[derive(Clone, Debug, Default)]
pub struct Flight {
    /// The fin flutter estimate along the flight up to apogee, for every fin set; `None` for a rocket without fins.
    pub flutter: Option<FlutterAnalysis>,
    /// `(device name, descent rate m/s)`.
    pub descent_rates: Vec<(String, f64)>,
    /// Time from the last stage's burnout to apogee, s: the ejection delay that fires at the top (what Simulate calls the
    /// optimum delay). `None` when the flight never reaches an apogee.
    pub optimum_delay: Option<f64>,
    /// What the flight asks of the shear pins of each joint that opens in it.
    pub joints: Vec<bowshock_sim::joint_load::JointReport>,
    /// Where this flight leaves what the model has data for (see [`crate::envelope`]); notices, not issues: the status strip does
    /// not count them.
    pub envelope: Vec<envelope::Notice>,
}

/// Flies `rocket` with its active configuration (whole stack, default launch). `None` if it cannot fly (no parts, no motor).
pub fn fly(rocket: &Rocket, motors: &MotorDb) -> Option<Flight> {
    let input = from_model::sim_input(rocket, motors, Phase::Full, Launch::default()).ok()?;
    let flight = simulate(&input);
    let flutter = FlutterAnalysis::of_flight(stocks(rocket, &input.vehicle), &input.launch, &flight);
    let optimum_delay = (flight.summary.time_to_apogee > 0.0).then_some(flight.summary.optimum_delay);
    let joints = bowshock_sim::joint_load::joint_loads(rocket, &input.vehicle, &flight);
    let envelope = envelope::notices(&input.vehicle, &flight);
    Some(Flight { flutter, descent_rates: flight.summary.descent_rates.clone(), optimum_delay, joints, envelope })
}

/// What the ejection-delay field says about the motor of a mount: the optimum, how far off the set delay is, and the delay
/// the motor offers that is nearest the optimum.
#[derive(Clone, Debug, PartialEq)]
pub struct DelayTip {
    /// Burnout to apogee of the active configuration, s.
    pub optimum: f64,
    /// The chip: severity and words (`5.4 s late`, `2.1 s early`, `on time`).
    pub chip: (Severity, String),
    /// The listed delay nearest the optimum, s; `None` for a motor with no listed delays (plugged only) or an unknown motor.
    pub nearest: Option<f64>,
    /// Whether the motor lists no delays at all: it only comes plugged.
    pub plugged_only: bool,
}

/// The tip for a motor with `delays` listed flown with `set` seconds of delay and an `optimum` burnout-to-apogee time, judged by
/// the delay tolerance of `checks`. With the delay check off the chip always reads `on time`.
pub fn delay_tip(optimum: f64, set: f64, delays: Option<&[f64]>, checks: &Checks) -> DelayTip {
    let off = set - optimum;
    let chip = if !set.is_finite() || !checks.on(Id::EjectionDelay) || off.abs() <= checks.delay_tolerance() {
        (Severity::Ok, "on time".to_string())
    } else {
        let severity = if off.abs() <= checks.delay_error() { Severity::Warn } else { Severity::Err };
        (severity, if off > 0.0 { format!("{off:.1} s late") } else { format!("{:.1} s early", -off) })
    };
    let nearest = delays.and_then(|d| d.iter().copied().min_by(|a, b| (a - optimum).abs().total_cmp(&(b - optimum).abs())));
    DelayTip { optimum, chip, nearest, plugged_only: delays.is_some_and(<[f64]>::is_empty) }
}

/// What the flight says is wrong with the document, as health-list lines the status strip counts: a fin set whose flutter margin
/// is below the flutter minimum and an ejection delay more than the tolerance off the optimum (the last stage's, the one that
/// fires at apogee), each only while its check is on in `checks`. Each names the part to select. Numbers are in seconds and
/// multiples so the text needs no units.
pub fn issues(rocket: &Rocket, motors: &MotorDb, flight: &Flight, checks: &Checks) -> Vec<Warning> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for stock in flight.flutter.iter().filter(|_| checks.on(Id::Flutter)).flat_map(|a| a.stocks.iter()) {
        if seen.contains(&stock.source) {
            continue;
        }
        seen.push(stock.source);
        let Some(group) = flight.flutter.as_ref().and_then(|a| a.for_group(stock.source)) else { continue };
        let margin = group.min_margin();
        let min = checks.flutter_min();
        if !margin.is_finite() || margin >= min {
            continue;
        }
        let name = rocket.radial(stock.source).map_or_else(|| stock.name.clone(), |r| r.display_name());
        let (level, verb) = if margin < 1.0 { (Level::Err, "flutters") } else { (Level::Warn, "has a thin flutter margin") };
        let message = format!("{name} {verb}: {margin:.2}\u{00D7}, below {min:.2}\u{00D7}");
        out.push(Warning { level, message, part: Some(stock.source), field: None, check: Some(Check::Flutter) });
    }
    let Some(optimum) = flight.optimum_delay.filter(|_| checks.on(Id::EjectionDelay)) else { return out };
    let last = rocket.stages().len();
    let config = rocket.active_configuration();
    for mount in rocket.motor_mounts() {
        let Some(slot) = config.slot(mount.id).filter(|s| !s.is_plugged() && s.delay.is_finite()) else { continue };
        let Some(motor) = slot.motor.as_ref().and_then(|m| from_model::find_motor(motors, m)) else { continue };
        if motor.delays.is_empty() || rocket.stage_of(mount.id).unwrap_or(1) != last {
            continue;
        }
        let (severity, label) = delay_tip(optimum, slot.delay, Some(&motor.delays), checks).chip;
        let level = match severity {
            Severity::Err => Level::Err,
            Severity::Warn => Level::Warn,
            _ => continue,
        };
        let name = rocket.internal(mount.id).map_or_else(|| "Motor mount".to_string(), |p| p.display_name());
        let message = format!("{name}: ejection delay {:.1} s is {label} (optimum {optimum:.1} s)", slot.delay);
        out.push(Warning { level, message, part: Some(mount.id), field: None, check: Some(Check::EjectionDelay) });
    }
    out
}
