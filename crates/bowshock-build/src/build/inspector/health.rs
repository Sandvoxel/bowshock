//! The inspector's inline health chips: fin flutter, parachute descent rate, device fit and motor fit. A [`Check`] is plain data;
//! flutter and descent need the [`Flight`] that `Physics` keeps for the revision.

use bowshock_model::{InternalKind, PartId, PartRef, Rocket};
use bowshock_sim::flutter::FlutterWarning;
use bowshock_sim::from_model::{Level, Target, Warning};

use bowshock_app_core::checks::Id;
use bowshock_app_core::health::Flight;
use bowshock_app_core::Ctx;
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
    /// The field that clears it, revealed when the chip is clicked.
    pub target: Option<Target>,
}

/// The flutter check of fin group `id`: the lowest `V_f / V` up to apogee over the group's copies. `None` for a non-fin, without
/// a flight, or while the check is off. The message names the thickness that reaches the minimum (`V_f` grows with `t^1.5`).
pub fn flutter(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    let min = ctx.effective_checks().flutter_min();
    ctx.effective_checks().on(Id::Flutter).then_some(())?;
    rocket.radial(id).filter(|r| r.kind.is_fin())?;
    let group = flight.flutter.as_ref()?.for_group(id)?;
    let worst = group.trace.worst();
    let margin = group.min_margin();
    let inputs = group.inputs()?;
    let beyond = group.warnings().into_iter().find_map(|w| if let FlutterWarning::BeyondMach(m) = w { Some(m) } else { None });
    let needed = ui::with_unit(inputs.thickness * (min / margin).powf(2.0 / 3.0), Quantity::Length, ctx.settings.units);
    let (severity, text) = if !margin.is_finite() {
        (Severity::Ok, "No flutter".to_string())
    } else if margin < 1.0 {
        let vf = ui::with_unit(worst.flutter_velocity, Quantity::Velocity, ctx.settings.units);
        (Severity::Err, format!("Flutters at {vf} ({margin:.2}×) · fins too thin or soft: {needed} thick for {min:.2}×"))
    } else if margin < min {
        (Severity::Warn, format!("{margin:.2}× (min {min:.2}) · fins too thin or soft: {needed} thick for {min:.2}×"))
    } else if let Some(mach) = beyond {
        (Severity::Warn, format!("{margin:.1}× margin · reaches M {mach:.1}, beyond Martin's Mach 1.5"))
    } else {
        (Severity::Ok, format!("{margin:.1}× margin"))
    };
    Some(Check { severity, text, row: "Flutter", target: Some(Target::Flutter) })
}

/// The descent-rate check of recovery device `id`: landing-speed limit for the final/main canopy, or drogue band (12–35 m/s) for an intermediate drogue.
pub fn descent(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    ctx.effective_checks().on(Id::LandingSpeed).then_some(())?;
    let part = rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. }))?;
    let name = part.display_name();
    let (pos, (_, rate)) = flight.descent_rates.iter().enumerate().find(|(_, (n, _))| *n == name)?;
    let rate_text = ui::with_unit(*rate, Quantity::Velocity, ctx.settings.units);
    let is_drogue = pos + 1 < flight.descent_rates.len() || name.to_ascii_lowercase().contains("drogue");
    if is_drogue {
        let (lo, hi) = (12.0, 35.0);
        let severity = if (*rate >= lo) && (*rate <= hi) { Severity::Ok } else { Severity::Warn };
        let text = format!("{rate_text} (drogue)");
        return Some(Check { severity, text, row: "Descent", target: Some(Target::DeviceSize) });
    }
    let (ok, warn) = (ctx.effective_checks().landing_speed(), ctx.effective_checks().descent_error());
    let limit = ui::bare(ok, Quantity::Velocity, ctx.settings.units);
    let text = format!("{rate_text} (max {limit})");
    let severity = if *rate <= ok {
        Severity::Ok
    } else if *rate <= warn {
        Severity::Warn
    } else {
        Severity::Err
    };
    Some(Check { severity, text, row: "Descent", target: Some(Target::DeviceSize) })
}

/// Whether recovery device `id` packs in its tube: its packed bundle must be no wider than the bore and lie within the tube's
/// length. `None` while the packing check is off.
pub fn packing(rocket: &Rocket, id: PartId, ctx: &Ctx) -> Option<Check> {
    ctx.effective_checks().on(Id::Packing).then_some(())?;
    let part =
        rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. } | InternalKind::ShockCord { .. }))?;
    let parent = rocket.part(part.parent)?;
    let resolved = rocket.resolved(id)?;
    let bore = rocket.inner_diameter_at(part.parent, part.offset + part.kind.extent() / 2.0)?;
    let past_end = part.offset + part.kind.extent() - parent.kind.length();
    let wide = resolved.outer_diameter - bore;
    let mm = |v: f64| ui::with_unit(v, Quantity::Length, ctx.settings.units);
    let (severity, text) = if wide > 1e-6 {
        (Severity::Warn, format!("Too wide · {} over", mm(wide)))
    } else if past_end > 1e-6 {
        (Severity::Warn, format!("Past the end · {} over", mm(past_end)))
    } else {
        (Severity::Ok, format!("Fits · {} of {}", ui::bare(part.kind.extent(), Quantity::Length, ctx.settings.units), mm(parent.kind.length())))
    };
    Some(Check { severity, text, row: "Packing", target: Some(Target::Dim(bowshock_model::Dim::PackedLength)) })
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
        .map(|w| Check {
            severity: if w.level == Level::Err { Severity::Err } else { Severity::Warn },
            text: w.message.clone(),
            row: "Motor",
            target: w.target,
        })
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
