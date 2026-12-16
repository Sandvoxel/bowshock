//! What a flight says about the document: fin flutter margin, each device's descent rate and the ejection delay's optimum ([`Flight`]), flown by [`fly`].
//! [`Physics`](crate::physics::Physics) caches it per revision; the status strip counts its [`issues`].

use bowshock_model::{PartId, Rocket};
use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::from_model::{self, Check, Level, Phase, Target, Warning};
use bowshock_sim::{simulate, Launch};

use crate::checks::{Checks, Id};
use crate::drill::{Suggestion, Tool};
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

/// The edit that sets a mount's ejection delay: a plain set for a fixed-delay motor, a drill (which also records the delay the motor in
/// hand was supplied with) for an adjustable one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DelayFix {
    /// The delay to set, s.
    pub delay: f64,
    /// The delay the motor is supplied with when this drills it; `None` for a fixed-delay motor.
    pub shipped: Option<f64>,
}

impl DelayFix {
    /// The undo step's name.
    pub fn undo_label(&self) -> &'static str {
        if self.shipped.is_some() {
            "Drill ejection delay"
        } else {
            "Set ejection delay"
        }
    }

    /// Sets the active configuration's delay of `mount` (and the supplied delay when drilling); whether the rocket changed.
    pub fn apply(&self, r: &mut Rocket, mount: PartId) -> bool {
        let config = r.active_config_id();
        if let Some(shipped) = self.shipped {
            if r.set_motor_shipped(config, mount, Some(shipped)).is_err() {
                return false;
            }
        }
        r.set_motor_delay(config, mount, self.delay.max(0.0)).is_ok()
    }
}

/// The delay a motor can best be set to for an optimum, and how.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BestDelay {
    /// The edit that sets it.
    pub fix: DelayFix,
    /// The drilling tool's cut for the optimum; `None` for a fixed-delay motor.
    pub suggestion: Option<Suggestion>,
}

/// The delay `motor` (supplied with `shipped`, when not its longest) can actually be set to that comes nearest the `optimum`: the drilling
/// tool's suggestion for an adjustable motor, else the nearest listed delay. `None` for a motor with no listed delays.
pub fn best_delay(motor: &Motor, shipped: Option<f64>, optimum: f64) -> Option<BestDelay> {
    if let Some(tool) = Tool::of(motor, shipped) {
        let suggestion = tool.suggest(optimum);
        return Some(BestDelay { fix: DelayFix { delay: suggestion.fires, shipped: Some(tool.shipped) }, suggestion: Some(suggestion) });
    }
    let nearest = motor.delays.iter().copied().min_by(|a, b| (a - optimum).abs().total_cmp(&(b - optimum).abs()))?;
    Some(BestDelay { fix: DelayFix { delay: nearest, shipped: None }, suggestion: None })
}

/// The fix for the ejection-delay issue of `mount` when the delay it can be set to differs from the one set; `None` when it is
/// already there, the mount has no motor with delays or there is no optimum.
pub fn delay_fix(rocket: &Rocket, motors: &MotorDb, optimum: f64, mount: PartId) -> Option<DelayFix> {
    let slot = rocket.active_configuration().slot(mount)?;
    let motor = from_model::find_motor(motors, slot.motor.as_ref()?)?;
    let fix = best_delay(motor, slot.shipped, optimum)?.fix;
    ((fix.delay - slot.delay).abs() > BEST_EPS).then_some(fix)
}

/// How close a delay must be to the best to count as it, s.
const BEST_EPS: f64 = 1e-6;

/// What the flight says is wrong with the document, as health-list lines: a fin set below the flutter minimum and an ejection delay off the optimum
/// (the last stage's), each only while its check is on in `checks`. Each names the part; numbers are in seconds and multiples.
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
        out.push(Warning { level, message, part: Some(stock.source), target: Some(Target::Flutter), check: Some(Check::Flutter) });
    }
    for report in &flight.joints {
        let Some(e) = rocket.joint_ejection(report.aft) else { continue };
        let check = e.pin_check(report.load.peak);
        let part = e.part.or(Some(report.aft));
        let label = e.part.and_then(|id| rocket.internal(id)).map_or_else(|| "Recovery joint".to_string(), |p| p.display_name());
        if !check.holds {
            out.push(Warning { level: Level::Warn, message: format!("{label}: shear pins do not hold against flight load"), part, target: None, check: None });
        } else if e.pins > 0 && e.margin < bowshock_model::MIN_MARGIN {
            out.push(Warning {
                level: Level::Warn,
                message: format!("{label}: charge margin \u{00D7}{:.1} is below \u{00D7}{:.1}", e.margin, bowshock_model::MIN_MARGIN),
                part,
                target: None,
                check: None,
            });
        }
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
        let Some(best) = best_delay(motor, slot.shipped, optimum) else { continue };
        let name = rocket.internal(mount.id).map_or_else(|| "Motor mount".to_string(), |p| p.display_name());
        let reach = best.fix.delay;
        // Even the best this motor gives misses by more than the error band: no delay setting clears it.
        if (reach - optimum).abs() > checks.delay_error() {
            let (how, pick) = if reach < optimum { ("early", "longer") } else { ("late", "shorter") };
            let message = format!(
                "{name}: {} delays reach {reach:.1} s at best, {:.1} s {how} (optimum {optimum:.1} s): pick a motor with a {pick} delay",
                motor.designation,
                (reach - optimum).abs()
            );
            out.push(Warning { level: Level::Err, message, part: Some(mount.id), target: Some(Target::Motor), check: Some(Check::EjectionDelay) });
            continue;
        }
        if (reach - slot.delay).abs() <= BEST_EPS {
            continue;
        }
        let (severity, label) = delay_tip(optimum, slot.delay, Some(&motor.delays), checks).chip;
        let level = match severity {
            Severity::Err => Level::Err,
            Severity::Warn => Level::Warn,
            _ => continue,
        };
        let message = format!("{name}: ejection delay {:.1} s is {label} (optimum {optimum:.1} s)", slot.delay);
        out.push(Warning { level, message, part: Some(mount.id), target: Some(Target::EjectionDelay), check: Some(Check::EjectionDelay) });
    }
    out
}

#[cfg(test)]
mod tests {
    use bowshock_model::{InternalKind, MotorRef, PartKind};
    use bowshock_motors::ThrustCurveInfo;

    use super::*;

    fn motor(flagged: bool, delays: &[f64]) -> Motor {
        let info = ThrustCurveInfo { motor_type: "SU".into(), delay_adjustable: flagged, ..Default::default() };
        Motor {
            id: "tc:h128".into(),
            thrustcurve: Some(info),
            designation: "H128W".into(),
            manufacturer: "AeroTech".into(),
            common_name: "H128".into(),
            diameter: 0.038,
            length: 0.3,
            delays: delays.to_vec(),
            propellant_mass: 0.1,
            total_mass: 0.2,
            points: vec![(0.0, 100.0), (1.0, 0.0)],
            approximated: false,
            comments: vec![],
            offers: vec![],
        }
    }

    /// A rocket whose one mount holds `motor` set to `delay`, with the database that knows it.
    fn mounted(motor: Motor, delay: f64) -> (Rocket, MotorDb, PartId) {
        let mut r = Rocket::default();
        let tube = r.insert(0, PartKind::BodyTube { length: 0.4, diameter: 0.054 }).unwrap();
        let mount = r
            .attach_internal(tube, 0.1, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let config = r.active_config_id();
        r.set_motor(config, mount, Some(MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()).with_id(motor.id.clone()))).unwrap();
        r.set_motor_delay(config, mount, delay).unwrap();
        let mut db = MotorDb::default();
        db.upsert(motor);
        (r, db, mount)
    }

    fn delay_issues(r: &Rocket, db: &MotorDb, optimum: f64) -> Vec<Warning> {
        let flight = Flight { optimum_delay: Some(optimum), ..Default::default() };
        issues(r, db, &flight, &Checks::default()).into_iter().filter(|w| w.check == Some(Check::EjectionDelay)).collect()
    }

    #[test]
    fn a_fixed_delay_motor_at_its_nearest_listed_delay_raises_nothing() {
        let (r, db, mount) = mounted(motor(false, &[6.0, 10.0, 14.0]), 10.0);
        assert!(delay_issues(&r, &db, 11.0).is_empty());
        assert_eq!(delay_fix(&r, &db, 11.0, mount), None);
    }

    #[test]
    fn a_worse_listed_delay_raises_an_issue_whose_fix_is_the_nearest() {
        let (r, db, mount) = mounted(motor(false, &[6.0, 10.0, 14.0]), 14.0);
        let found = delay_issues(&r, &db, 11.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].part, Some(mount));
        assert_eq!(delay_fix(&r, &db, 11.0, mount), Some(DelayFix { delay: 10.0, shipped: None }));
    }

    #[test]
    fn a_drillable_motor_at_its_drilled_best_raises_nothing_and_before_drilling_offers_the_cut() {
        let delays = [6.0, 8.0, 10.0, 12.0, 14.0];
        let (r, db, _) = mounted(motor(true, &delays), 8.0);
        assert!(delay_issues(&r, &db, 8.7).is_empty());
        let (r, db, mount) = mounted(motor(true, &delays), 14.0);
        assert_eq!(delay_issues(&r, &db, 8.7).len(), 1);
        assert_eq!(delay_fix(&r, &db, 8.7, mount), Some(DelayFix { delay: 8.0, shipped: Some(14.0) }));
    }

    #[test]
    fn a_motor_that_cannot_get_close_is_an_error_naming_what_it_reaches() {
        let (r, db, _) = mounted(motor(false, &[6.0, 8.0]), 8.0);
        let found = delay_issues(&r, &db, 11.3);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].level, Level::Err);
        assert!(found[0].message.contains("H128W delays reach 8.0 s at best, 3.3 s early (optimum 11.3 s)"), "{}", found[0].message);
    }

    #[test]
    fn applying_a_fix_sets_the_delay_and_the_supplied_delay_it_drills_from() {
        let (mut r, _, mount) = mounted(motor(true, &[6.0, 8.0, 14.0]), 14.0);
        assert!(DelayFix { delay: 8.0, shipped: Some(14.0) }.apply(&mut r, mount));
        let slot = r.active_configuration().slot(mount).unwrap();
        assert_eq!((slot.delay, slot.shipped), (8.0, Some(14.0)));
    }
}
