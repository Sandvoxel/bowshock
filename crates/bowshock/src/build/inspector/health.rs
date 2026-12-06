//! The inspector's inline health chips: the checks specific to the selected part (design/components/WarningChip). Fin flutter
//! (Martin, NACA TN 4197, through `analyze::flutter`: the same margin the Analyze screen shows), parachute descent rate, whether
//! a recovery device packs in its tube, and whether the motor fits its mount. A check is plain data ([`Check`]) so it can be
//! tested; the view turns it into a chip.
//!
//! The flutter and descent chips need a flight (the margin along it, the descent rate). It is flown with the default launch,
//! kept by [`Physics`](crate::app::physics::Physics) for the document revision it was flown for and reflown only when the document
//! changes; the status strip counts its [`issues`] too.

use bowshock_model::{InternalKind, PartId, PartRef, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::flutter::FlutterWarning;
use bowshock_sim::from_model::{self, Level, Phase, Warning};
use bowshock_sim::{simulate, Launch};

use crate::analyze::flutter::{stocks, FlutterAnalysis};
use crate::app::checks::{Checks, Id};
use crate::app::Ctx;
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::chip::Severity;

/// One chip: a severity and the words (what, by how much, the limit).
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    /// `ok`, `warn` or `err`.
    pub severity: Severity,
    /// The label.
    pub text: String,
    /// The row label it sits on in the inspector ("Flutter").
    pub row: &'static str,
}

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
}

/// Flies `rocket` with its active configuration (whole stack, default launch). `None` if it cannot fly (no parts, no motor).
pub fn fly(rocket: &Rocket, motors: &MotorDb) -> Option<Flight> {
    let input = from_model::sim_input(rocket, motors, Phase::Full, Launch::default()).ok()?;
    let flight = simulate(&input);
    let flutter = FlutterAnalysis::of_flight(stocks(rocket, &input.vehicle), &input.launch, &flight);
    let optimum_delay = (flight.summary.time_to_apogee > 0.0).then_some(flight.summary.optimum_delay);
    let joints = bowshock_sim::joint_load::joint_loads(rocket, &input.vehicle, &flight);
    Some(Flight { flutter, descent_rates: flight.summary.descent_rates.clone(), optimum_delay, joints })
}

/// Within this of the optimum the delay is fine, s: the default of the ejection-delay tolerance (Preferences > Checks), and the
/// slack the drilling advice of [`drill`](super::drill) allows.
pub const DELAY_OK: f64 = 0.5;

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
        out.push(Warning { level, message, part: Some(stock.source), field: None, check: None });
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
        out.push(Warning { level, message, part: Some(mount.id), field: None, check: None });
    }
    out
}

/// The flutter check of fin group `id`: `None` for anything that is not a fin or when there is no flight to judge against. The
/// margin is the lowest of `V_f / V` over the whole flight up to apogee for the group's fins (each copy with its own overrides
/// counts), the same number the Analyze screen shows for the rocket when this group governs. The message names the cause and
/// the cheapest fix: the thickness that reaches the flutter minimum (`V_f` grows with `t^1.5`). `None` while the flutter check is
/// off.
pub fn flutter(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    let min = ctx.checks.flutter_min();
    ctx.checks.on(Id::Flutter).then_some(())?;
    rocket.radial(id).filter(|r| r.kind.is_fin())?;
    let group = flight.flutter.as_ref()?.for_group(id)?;
    let worst = group.trace.worst();
    let margin = group.min_margin();
    let inputs = group.inputs()?;
    let beyond = group.warnings().into_iter().find_map(|w| if let FlutterWarning::BeyondMach(m) = w { Some(m) } else { None });
    let needed = ui::with_unit(inputs.thickness * (min / margin).powf(2.0 / 3.0), Quantity::Length, ctx.units);
    let (severity, text) = if !margin.is_finite() {
        (Severity::Ok, "No flutter".to_string())
    } else if margin < 1.0 {
        let at = ui::with_unit(worst.speed, Quantity::Velocity, ctx.units);
        (Severity::Err, format!("Flutters at {at} (M {:.2}) · fins too thin or soft: {needed} thick for {min:.2}×", worst.mach))
    } else if margin < min {
        (Severity::Warn, format!("{margin:.2}× (min {min:.2}) · fins too thin or soft: {needed} thick for {min:.2}×"))
    } else if let Some(mach) = beyond {
        (Severity::Warn, format!("{margin:.1}× margin · reaches M {mach:.1}, beyond Martin's Mach 1.5"))
    } else {
        (Severity::Ok, format!("{margin:.1}× margin"))
    };
    Some(Check { severity, text, row: "Flutter" })
}

/// The descent-rate check of recovery device `id`, against the landing speed limit; `None` while that check is off.
pub fn descent(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    ctx.checks.on(Id::LandingSpeed).then_some(())?;
    let part = rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. }))?;
    let name = part.display_name();
    let (_, rate) = flight.descent_rates.iter().find(|(n, _)| *n == name)?;
    let rate_text = ui::with_unit(*rate, Quantity::Velocity, ctx.units);
    let (ok, warn) = (ctx.checks.landing_speed(), ctx.checks.descent_error());
    let limit = ui::bare(ok, Quantity::Velocity, ctx.units);
    let text = format!("{rate_text} (max {limit})");
    let severity = if *rate <= ok {
        Severity::Ok
    } else if *rate <= warn {
        Severity::Warn
    } else {
        Severity::Err
    };
    Some(Check { severity, text, row: "Descent" })
}

/// Whether recovery device `id` packs in its tube: its packed bundle must be no wider than the bore and lie within the tube's
/// length. `None` while the packing check is off.
pub fn packing(rocket: &Rocket, id: PartId, ctx: &Ctx) -> Option<Check> {
    ctx.checks.on(Id::Packing).then_some(())?;
    let part =
        rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. } | InternalKind::ShockCord { .. }))?;
    let parent = rocket.part(part.parent)?;
    let resolved = rocket.resolved(id)?;
    let bore = rocket.inner_diameter_at(part.parent, part.offset + part.kind.extent() / 2.0)?;
    let past_end = part.offset + part.kind.extent() - parent.kind.length();
    let wide = resolved.outer_diameter - bore;
    let mm = |v: f64| ui::with_unit(v, Quantity::Length, ctx.units);
    let (severity, text) = if wide > 1e-6 {
        (Severity::Warn, format!("Too wide · {} over", mm(wide)))
    } else if past_end > 1e-6 {
        (Severity::Warn, format!("Past the end · {} over", mm(past_end)))
    } else {
        (Severity::Ok, format!("Fits · {} of {}", ui::bare(part.kind.extent(), Quantity::Length, ctx.units), mm(parent.kind.length())))
    };
    Some(Check { severity, text, row: "Packing" })
}

/// The fit warnings of `warnings` for the motor of the active configuration in mount `id`. Empty for a mount that is not one, for
/// one without a motor (the status strip says so) and for one whose motor fits (nothing to report).
pub fn motor(rocket: &Rocket, id: PartId, warnings: &[Warning]) -> Vec<Check> {
    if !rocket.motor_mounts().into_iter().any(|m| m.id == id) || rocket.active_configuration().slot(id).and_then(|s| s.motor.as_ref()).is_none() {
        return Vec::new();
    }
    warnings
        .iter()
        .filter(|w| w.part == Some(id) && w.level != Level::Ok)
        .map(|w| Check { severity: if w.level == Level::Err { Severity::Err } else { Severity::Warn }, text: w.message.clone(), row: "Motor" })
        .collect()
}

/// Every check for part `id`, in the order the inspector shows them.
pub fn checks(rocket: &Rocket, id: PartId, flight: Option<&Flight>, ctx: &Ctx) -> Vec<Check> {
    let mut out = Vec::new();
    match rocket.kind_of(id) {
        Some(PartRef::Radial(_)) => out.extend(flight.and_then(|f| flutter(rocket, id, f, ctx))),
        Some(PartRef::Internal(p)) => {
            out.extend(packing(rocket, id, ctx));
            out.extend(flight.and_then(|f| descent(rocket, id, f, ctx)));
            if p.kind.is_motor_mount() {
                out.extend(motor(rocket, id, ctx.physics.warnings()));
            }
        }
        _ => {}
    }
    out
}
