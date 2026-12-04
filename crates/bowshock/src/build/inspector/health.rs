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

use crate::analyze::compute::FLUTTER_MIN_MARGIN;
use crate::analyze::flutter::{stocks, FlutterAnalysis};
use crate::app::{ui, Ctx};
use crate::units::Quantity;
use crate::widgets::chip::Severity;

/// A descent rate up to this is a comfortable landing, m/s (20 ft/s; the 15 to 20 ft/s range most club rules ask for).
pub const DESCENT_OK: f64 = 6.1;
/// Up to this a landing is hard but survivable, m/s (30 ft/s); beyond it the rocket is likely to break.
pub const DESCENT_WARN: f64 = 9.1;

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

/// Within this of the optimum the delay is fine, s (the tolerance Simulate's results use before flagging a delay).
pub const DELAY_OK: f64 = 0.5;
/// Within this of the optimum a delay is a warning, s; beyond it an error.
pub const DELAY_WARN: f64 = 3.0;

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

/// The tip for a motor with `delays` listed flown with `set` seconds of delay and an `optimum` burnout-to-apogee time.
pub fn delay_tip(optimum: f64, set: f64, delays: Option<&[f64]>) -> DelayTip {
    let off = set - optimum;
    let chip = if !set.is_finite() || off.abs() <= DELAY_OK {
        (Severity::Ok, "on time".to_string())
    } else {
        let severity = if off.abs() <= DELAY_WARN { Severity::Warn } else { Severity::Err };
        (severity, if off > 0.0 { format!("{off:.1} s late") } else { format!("{:.1} s early", -off) })
    };
    let nearest = delays.and_then(|d| d.iter().copied().min_by(|a, b| (a - optimum).abs().total_cmp(&(b - optimum).abs())));
    DelayTip { optimum, chip, nearest, plugged_only: delays.is_some_and(<[f64]>::is_empty) }
}

/// What the flight says is wrong with the document, as health-list lines the status strip counts: a fin set whose flutter margin
/// is below [`FLUTTER_MIN_MARGIN`] and an ejection delay more than [`DELAY_OK`] off the optimum (the last stage's, the one that
/// fires at apogee). Each names the part to select. Numbers are in seconds and multiples so the text needs no units.
pub fn issues(rocket: &Rocket, motors: &MotorDb, flight: &Flight) -> Vec<Warning> {
    let mut out = Vec::new();
    let mut seen = Vec::new();
    for stock in flight.flutter.iter().flat_map(|a| a.stocks.iter()) {
        if seen.contains(&stock.source) {
            continue;
        }
        seen.push(stock.source);
        let Some(group) = flight.flutter.as_ref().and_then(|a| a.for_group(stock.source)) else { continue };
        let margin = group.min_margin();
        if !margin.is_finite() || margin >= FLUTTER_MIN_MARGIN {
            continue;
        }
        let name = rocket.radial(stock.source).map_or_else(|| stock.name.clone(), |r| r.display_name());
        let (level, verb) = if margin < 1.0 { (Level::Err, "flutters") } else { (Level::Warn, "has a thin flutter margin") };
        let message = format!("{name} {verb}: {margin:.2}\u{00D7}, below {FLUTTER_MIN_MARGIN:.2}\u{00D7}");
        out.push(Warning { level, message, part: Some(stock.source), field: None });
    }
    let Some(optimum) = flight.optimum_delay else { return out };
    let last = rocket.stages().len();
    let config = rocket.active_configuration();
    for mount in rocket.motor_mounts() {
        let Some(slot) = config.slot(mount.id).filter(|s| !s.is_plugged() && s.delay.is_finite()) else { continue };
        let Some(motor) = slot.motor.as_ref().and_then(|m| from_model::find_motor(motors, m)) else { continue };
        if motor.delays.is_empty() || rocket.stage_of(mount.id).unwrap_or(1) != last {
            continue;
        }
        let (severity, label) = delay_tip(optimum, slot.delay, Some(&motor.delays)).chip;
        let level = match severity {
            Severity::Err => Level::Err,
            Severity::Warn => Level::Warn,
            _ => continue,
        };
        let name = rocket.internal(mount.id).map_or_else(|| "Motor mount".to_string(), |p| p.display_name());
        let message = format!("{name}: ejection delay {:.1} s is {label} (optimum {optimum:.1} s)", slot.delay);
        out.push(Warning { level, message, part: Some(mount.id), field: None });
    }
    out
}

/// The flutter check of fin group `id`: `None` for anything that is not a fin or when there is no flight to judge against. The
/// margin is the lowest of `V_f / V` over the whole flight up to apogee for the group's fins (each copy with its own overrides
/// counts), the same number the Analyze screen shows for the rocket when this group governs. The message names the cause and
/// the cheapest fix: the thickness that reaches [`FLUTTER_MIN_MARGIN`] (`V_f` grows with `t^1.5`).
pub fn flutter(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    rocket.radial(id).filter(|r| r.kind.is_fin())?;
    let group = flight.flutter.as_ref()?.for_group(id)?;
    let worst = group.trace.worst();
    let margin = group.min_margin();
    let inputs = group.inputs()?;
    let beyond = group.warnings().into_iter().find_map(|w| if let FlutterWarning::BeyondMach(m) = w { Some(m) } else { None });
    let needed = ui::with_unit(inputs.thickness * (FLUTTER_MIN_MARGIN / margin).powf(2.0 / 3.0), Quantity::Length, ctx.units);
    let (severity, text) = if !margin.is_finite() {
        (Severity::Ok, "No flutter".to_string())
    } else if margin < 1.0 {
        let at = ui::with_unit(worst.speed, Quantity::Velocity, ctx.units);
        (Severity::Err, format!("Flutters at {at} (M {:.2}) · fins too thin or soft: {needed} thick for {FLUTTER_MIN_MARGIN:.2}×", worst.mach))
    } else if margin < FLUTTER_MIN_MARGIN {
        (Severity::Warn, format!("{margin:.2}× (min {FLUTTER_MIN_MARGIN:.2}) · fins too thin or soft: {needed} thick for {FLUTTER_MIN_MARGIN:.2}×"))
    } else if let Some(mach) = beyond {
        (Severity::Warn, format!("{margin:.1}× margin · reaches M {mach:.1}, beyond Martin's Mach 1.5"))
    } else {
        (Severity::Ok, format!("{margin:.1}× margin"))
    };
    Some(Check { severity, text, row: "Flutter" })
}

/// The descent-rate check of recovery device `id`.
pub fn descent(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    let part = rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. }))?;
    let name = part.display_name();
    let (_, rate) = flight.descent_rates.iter().find(|(n, _)| *n == name)?;
    let rate_text = ui::with_unit(*rate, Quantity::Velocity, ctx.units);
    let limit = ui::bare(DESCENT_OK, Quantity::Velocity, ctx.units);
    let text = format!("{rate_text} (max {limit})");
    let severity = if *rate <= DESCENT_OK {
        Severity::Ok
    } else if *rate <= DESCENT_WARN {
        Severity::Warn
    } else {
        Severity::Err
    };
    Some(Check { severity, text, row: "Descent" })
}

/// Whether recovery device `id` packs in its tube: its packed bundle must be no wider than the bore and lie within the tube's
/// length.
pub fn packing(rocket: &Rocket, id: PartId, ctx: &Ctx) -> Option<Check> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use bowshock_model::{MassRole, MaterialId};

    fn app() -> App {
        App::with_example()
    }

    fn id_of(rocket: &Rocket, f: impl Fn(&bowshock_model::InternalPart) -> bool) -> PartId {
        rocket.internals().iter().find(|p| f(p)).map(|p| p.id).unwrap()
    }

    #[test]
    fn the_example_flies_and_its_fins_and_chute_are_judged() {
        let app = app();
        let ctx = app.ctx();
        let rocket = ctx.doc.rocket();
        let flight = fly(rocket, ctx.physics.motors()).expect("the example flies");
        let analysis = flight.flutter.as_ref().expect("the example has fins");
        let top = analysis.trace.points.iter().map(|p| p.speed).fold(0.0, f64::max);
        assert!(top > 50.0 && top < 400.0, "{top}");
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        let check = flutter(rocket, fins, &flight, ctx).expect("flutter check");
        // 120 mm root, 3.18 mm birch plywood (G 0.85 GPa): V_f is about 169 m/s at Mach 0.53, 181 m/s is the rocket's speed there.
        assert_eq!(check.severity, Severity::Err, "{}", check.text);
        assert!(check.text.starts_with("Flutters at") && check.text.contains("thick for 1.25×"), "{}", check.text);
        // The Analyze screen's number is the same: one fin group, one margin.
        let (jobs, _) = crate::analyze::compute::jobs(rocket, ctx.physics.motors(), bowshock_sim::from_model::Phase::Full).unwrap();
        let out = crate::analyze::compute::compute(&crate::analyze::compute::Request {
            analysis: crate::analyze::Analysis::Flutter,
            method: crate::analyze::Method::Extended,
            conditions: Default::default(),
            jobs,
            bands: Default::default(),
            cfd: None,
            drag_tables: Vec::new(),
        });
        let crate::analyze::compute::Data::Flutter(Some(on_screen)) = &out.runs[0].data else { panic!("the example has fins") };
        assert_eq!(on_screen.min_margin(), flight.flutter.as_ref().unwrap().min_margin());
        // The fix the message names works: fins 5 mm thick.
        let mut thicker = rocket.clone();
        thicker.set_dim(fins, bowshock_model::Dim::Thickness, 0.005);
        let fixed = flutter(&thicker, fins, &fly(&thicker, ctx.physics.motors()).unwrap(), ctx).unwrap();
        assert_eq!(fixed.severity, Severity::Ok, "{}", fixed.text);
        assert!(descent(rocket, id_of(rocket, |p| matches!(p.kind, InternalKind::Parachute { .. })), &flight, ctx).is_some());
        // Nothing to say about a body tube.
        assert!(flutter(rocket, rocket.parts()[0].id, &flight, ctx).is_none());
    }

    #[test]
    fn one_long_override_fin_decides_the_groups_flutter_margin() {
        use bowshock_model::{Dim, RadialField};
        let app = app();
        let ctx = app.ctx();
        let mut rocket = ctx.doc.rocket().clone();
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin() && r.count > 1).unwrap().id;
        let motors = ctx.physics.motors();
        let base = flutter(&rocket, fins, &fly(&rocket, motors).unwrap(), ctx).unwrap();
        assert!(rocket.unlink_field(fins, 1, RadialField::Span));
        let longer = rocket.instance_dim(fins, 1, Dim::Span).unwrap() * 3.0;
        rocket.set_instance_dim(fins, 1, Dim::Span, longer).unwrap();
        let flight = fly(&rocket, motors).unwrap();
        assert_eq!(flight.flutter.as_ref().unwrap().stocks.len(), 2, "the loose fin flies as its own set");
        let margin = |c: &Check| c.text.split('×').next().unwrap().parse::<f64>().unwrap_or(0.0);
        let worst = flutter(&rocket, fins, &flight, ctx).unwrap();
        assert!(margin(&worst) < margin(&base) || worst.severity != Severity::Ok, "{} vs {}", worst.text, base.text);
    }

    #[test]
    fn thin_soft_fins_flutter() {
        let app = app();
        let ctx = app.ctx();
        let mut rocket = ctx.doc.rocket().clone();
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        rocket.set_material(fins, MaterialId::BALSA);
        rocket.set_dim(fins, bowshock_model::Dim::Thickness, 0.0004);
        rocket.set_dim(fins, bowshock_model::Dim::Span, 0.2);
        let flight = fly(&rocket, ctx.physics.motors()).unwrap();
        let check = flutter(&rocket, fins, &flight, ctx).unwrap();
        assert_eq!(check.severity, Severity::Err, "{}", check.text);
        // The message names the cause and the fix.
        assert!(check.text.starts_with("Flutters at") && check.text.contains("thick for"), "{}", check.text);
        // Stock 100 times stiffer (G 20 GPa against balsa's 0.2) is 10 times the margin.
        let before = flight.flutter.as_ref().unwrap().min_margin();
        assert!(rocket.set_fin_shear_modulus(fins, Some(20.0e9)));
        let after = fly(&rocket, ctx.physics.motors()).unwrap().flutter.unwrap().min_margin();
        assert!((after / before - 10.0).abs() < 0.2, "{before} -> {after}");
    }

    #[test]
    fn packing_checks_the_bore_and_the_tube_length() {
        let app = app();
        let ctx = app.ctx();
        let mut rocket = ctx.doc.rocket().clone();
        let chute = id_of(&rocket, |p| matches!(p.kind, InternalKind::Parachute { .. }));
        assert_eq!(packing(&rocket, chute, ctx).unwrap().severity, Severity::Ok);
        // A packed bundle wider than the bore.
        assert!(super::super::edit::set_auto_diameter(&mut rocket, chute, Some(0.2)));
        let wide = packing(&rocket, chute, ctx).unwrap();
        assert_eq!(wide.severity, Severity::Warn);
        assert!(wide.text.starts_with("Too wide ·"), "{}", wide.text);
        assert!(packing(&rocket, rocket.parts()[0].id, ctx).is_none());
        let ballast = id_of(&rocket, |p| matches!(p.kind, InternalKind::MassComponent { role: MassRole::Ballast, .. }));
        assert!(packing(&rocket, ballast, ctx).is_none());
    }

    #[test]
    fn the_motor_mount_reports_only_what_does_not_fit() {
        let app = app();
        let ctx = app.ctx();
        let rocket = ctx.doc.rocket();
        let mount = id_of(rocket, |p| p.kind.is_motor_mount());
        // A motor that fits is not reported.
        assert!(motor(rocket, mount, ctx.physics.warnings()).is_empty());
        // A ring is not a mount.
        let ring = id_of(rocket, |p| matches!(p.kind, InternalKind::CenteringRing { .. }));
        assert!(motor(rocket, ring, ctx.physics.warnings()).is_empty());
    }
}

#[cfg(test)]
mod delay_tests {
    use super::*;

    #[test]
    fn the_chip_grades_how_far_the_delay_is_off() {
        let chip = |set: f64| delay_tip(8.6, set, Some(&[6.0, 10.0, 14.0])).chip;
        assert_eq!(chip(9.0), (Severity::Ok, "on time".into()));
        assert_eq!(chip(10.0), (Severity::Warn, "1.4 s late".into()));
        assert_eq!(chip(6.0), (Severity::Warn, "2.6 s early".into()));
        assert_eq!(chip(14.0), (Severity::Err, "5.4 s late".into()));
        assert_eq!(chip(3.0), (Severity::Err, "5.6 s early".into()));
    }

    #[test]
    fn the_nearest_listed_delay_and_plugged_only_motors() {
        assert_eq!(delay_tip(8.6, 6.0, Some(&[6.0, 10.0, 14.0])).nearest, Some(10.0));
        assert_eq!(delay_tip(7.0, 6.0, Some(&[6.0, 10.0])).nearest, Some(6.0));
        let plugged = delay_tip(8.6, 6.0, Some(&[]));
        assert!(plugged.plugged_only && plugged.nearest.is_none());
        assert!(!delay_tip(8.6, 6.0, None).plugged_only);
    }
}
