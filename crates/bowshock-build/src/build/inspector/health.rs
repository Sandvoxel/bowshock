//! The inspector's inline health chips: the checks specific to the selected part (design/components/WarningChip). Fin flutter
//! (Martin, NACA TN 4197, through [`bowshock_app_core::flutter`]: the same margin the Analyze screen shows), parachute descent rate, whether
//! a recovery device packs in its tube, and whether the motor fits its mount. A check is plain data ([`Check`]) so it can be
//! tested; the view turns it into a chip.
//!
//! The flutter and descent chips need a flight ([`Flight`]: the margin along it, the descent rate), which
//! [`Physics`](bowshock_app_core::physics::Physics) keeps for the document revision.

use bowshock_model::{InternalKind, PartId, PartRef, Rocket};
use bowshock_sim::flutter::FlutterWarning;
use bowshock_sim::from_model::{Level, Warning};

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
}

/// The flutter check of fin group `id`: `None` for anything that is not a fin or when there is no flight to judge against. The
/// margin is the lowest of `V_f / V` over the whole flight up to apogee for the group's fins (each copy with its own overrides
/// counts), the same number the Analyze screen shows for the rocket when this group governs. The message names the cause and
/// the cheapest fix: the thickness that reaches the flutter minimum (`V_f` grows with `t^1.5`). `None` while the flutter check is
/// off.
pub fn flutter(rocket: &Rocket, id: PartId, flight: &Flight, ctx: &Ctx) -> Option<Check> {
    let min = ctx.effective_checks().flutter_min();
    ctx.effective_checks().on(Id::Flutter).then_some(())?;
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
    ctx.effective_checks().on(Id::LandingSpeed).then_some(())?;
    let part = rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. }))?;
    let name = part.display_name();
    let (_, rate) = flight.descent_rates.iter().find(|(n, _)| *n == name)?;
    let rate_text = ui::with_unit(*rate, Quantity::Velocity, ctx.units);
    let (ok, warn) = (ctx.effective_checks().landing_speed(), ctx.effective_checks().descent_error());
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
    ctx.effective_checks().on(Id::Packing).then_some(())?;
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
