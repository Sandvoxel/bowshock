//! The health list the builder shows: checks on the rocket, its motors and its stability.

use bowshock_model as model;
use bowshock_model::{DeployEvent, InternalKind, MotorMount, PartId, RadialKind, Rocket, StageIssue};
use bowshock_motors::MotorDb;

use super::stage_motor::{flown_motors, loaded_slots};
use super::vehicle::stage_of_any;
use super::{find_motor, vehicle, Balance, Phase};
use crate::vehicle::Trigger;
use crate::G0;

/// Thrust-to-weight ratio at liftoff below which the rocket is flagged (the NAR safety-code rule of thumb is 5:1).
pub const MIN_THRUST_TO_WEIGHT: f64 = 5.0;
/// How much larger than a mount's bore a motor may be before it is flagged (m).
pub const FIT_TOL: f64 = 0.5e-3;
/// How deep a coupler must go into each tube it joins, in body diameters, before the joint is flagged.
pub const COUPLER_DEPTH: f64 = 1.0;

/// How serious a [`Warning`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Fine (a reading in range).
    Ok,
    /// Worth a look.
    Warn,
    /// Wrong: it will not fly or will not separate.
    Err,
}

/// A check of the health list that can be switched off: the producer of a [`Warning`]. Locked checks (no parts, no motor, a motor the
/// database does not know: the rocket cannot fly) have none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Check {
    /// Unstable, marginal or over-stable, against the document's bands.
    Stability,
    /// The first part is not a nose cone.
    NoNose,
    /// The airframe has no motor mount.
    NoMotorMount,
    /// A stage that holds no motor in a configuration that has one.
    StageEmpty,
    /// Several motors in one stage; only the first flies.
    Cluster,
    /// A motor wider or longer than its mount (within [`Limits::fit_tol`]).
    MotorFit,
    /// A coupler that does not go far enough into a tube (within [`Limits::coupler_depth`]).
    CouplerDepth,
    /// No joint behind the upper motor of a staged rocket.
    NoJoint,
    /// No parachute or streamer.
    NoRecovery,
    /// A device that deploys on ejection in a stage with no ejection charge.
    EjectionCharge,
    /// An avionics bay with an open end facing the compartment of an ejection charge.
    BayOpenEnd,
    /// How the airframe comes apart (loose parts, shock cord).
    RecoveryPlan,
    /// A through-the-wall fin tab that does not fit.
    FinTab,
    /// Thrust-to-weight below [`Limits::min_thrust_to_weight`].
    ThrustToWeight,
    /// A fin set whose flutter margin is below the minimum. Not judged by [`warnings_with`]: the app raises it from the flight and
    /// tags the line, so the line can be traced to its check.
    Flutter,
    /// An ejection delay too far from the optimum. Raised by the app from the flight, like [`Check::Flutter`].
    EjectionDelay,
}

/// Which checks of [`warnings_with`] run and the thresholds they judge by.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    /// Checks that are switched off.
    pub off: Vec<Check>,
    /// How much larger than a mount a motor may be (m).
    pub fit_tol: f64,
    /// Minimum coupler depth into each tube it joins, in body diameters.
    pub coupler_depth: f64,
    /// Minimum liftoff thrust-to-weight.
    pub min_thrust_to_weight: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { off: Vec::new(), fit_tol: FIT_TOL, coupler_depth: COUPLER_DEPTH, min_thrust_to_weight: MIN_THRUST_TO_WEIGHT }
    }
}

impl Limits {
    /// Whether `check` runs.
    pub fn on(&self, check: Check) -> bool {
        !self.off.contains(&check)
    }
}

/// One line of the rocket's health list.
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    /// How serious it is.
    pub level: Level,
    /// What is wrong and by how much, in plain engineering English ("Stability 0.74 cal, below 1.0 minimum").
    pub message: String,
    /// The part to select when the line is clicked.
    pub part: Option<PartId>,
    /// The dimension of that part to scroll to and focus in the inspector, when one field is the fix.
    pub field: Option<model::Dim>,
    /// The check that raised it; `None` for a locked one or one the app raises itself.
    pub check: Option<Check>,
}

impl Warning {
    fn new(level: Level, message: impl Into<String>, part: Option<PartId>) -> Warning {
        Warning { level, message: message.into(), part, field: None, check: None }
    }

    /// The same warning raised by `check`.
    fn of(mut self, check: Check) -> Warning {
        self.check = Some(check);
        self
    }

    /// The same warning pointing at `dim` of its part.
    fn at(mut self, dim: model::Dim) -> Warning {
        self.field = Some(dim);
        self
    }

    /// [`at`](Self::at) when `part` exists.
    fn at_if(self, part: Option<PartId>, dim: model::Dim) -> Warning {
        if part.is_some() {
            self.at(dim)
        } else {
            self
        }
    }
}

/// `x` with `decimals` places and a typographic minus (U+2212) for negatives.
fn signed(x: f64, decimals: usize) -> String {
    format!("{x:.decimals$}").replace('-', "\u{2212}")
}

fn mm(x: f64) -> String {
    format!("{:.1} mm", x * 1000.0)
}

/// Liftoff thrust-to-weight of the whole stack: the average thrust of every motor lit at launch (a pod mount's motor once per
/// pod copy, each over its own burn) over the loaded weight.
fn thrust_to_weight(rocket: &Rocket, motors: &MotorDb) -> Option<f64> {
    let v = vehicle(rocket, motors, Phase::Full).ok()?;
    let mass: f64 = v.stages.iter().map(|s| s.dry.mass + s.motor.as_ref().map_or(0.0, |m| m.curve.total_mass)).sum();
    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let mut thrust = 0.0;
    // `vehicle` has one sim stage per model stage in the same order.
    for (stage, sim) in rocket.stages().iter().zip(&v.stages) {
        if !sim.motor.as_ref().is_some_and(|m| m.ignition.trigger == Trigger::Launch && m.ignition.delay <= 0.0) {
            continue;
        }
        let parts = flown_motors(rocket, config, motors, &mounts, stage).ok()?;
        thrust += parts.iter().filter(|p| p.motor.burn_time() > 0.0).map(|p| f64::from(p.copies) * p.motor.average_thrust()).sum::<f64>();
    }
    (thrust > 0.0 && mass > 0.0).then_some(thrust / (mass * G0))
}

/// A coupler must go one body diameter into each tube it joins (its own tube and the section it sticks out into); one warning per short side.
/// A tube it runs through end to end is not judged.
fn coupler_warnings(rocket: &Rocket, limits: &Limits) -> Vec<Warning> {
    let mut out = Vec::new();
    let parts = rocket.parts();
    for coupler in rocket.internals().iter().filter(|p| matches!(p.kind, model::InternalKind::Coupler { .. })) {
        // A coupler inside a nose cone's shoulder is held by the shoulder: it joins nothing.
        if rocket.shoulder_housing(coupler.id).is_some() {
            continue;
        }
        let Some(index) = rocket.index_of(coupler.parent) else { continue };
        let tube = &parts[index];
        let (length, extent) = (tube.kind.length(), coupler.kind.extent());
        let (fore, aft) = (coupler.offset, coupler.offset + extent);
        // How far it is in its own tube, and how far it sticks out of each end (into the neighbour there, if there is one).
        let mut sides = vec![(aft.min(length) - fore.max(0.0), tube)];
        if fore < 0.0 {
            if let Some(prev) = index.checked_sub(1).and_then(|i| parts.get(i)) {
                sides.push(((-fore).min(prev.kind.length()), prev));
            }
        }
        if aft > length {
            if let Some(next) = parts.get(index + 1) {
                sides.push(((aft - length).min(next.kind.length()), next));
            }
        }
        for (depth, part) in sides {
            // A tube the coupler runs right through, end to end, is glued to it (a switch band on an av-bay coupler): the coupler is
            // its spacer, not a joint, so how far it goes in is not a question there.
            if depth + FIT_TOL >= part.kind.length() {
                continue;
            }
            let diameter = part.kind.fore_diameter().max(part.kind.aft_diameter());
            if diameter > 0.0 && depth + FIT_TOL < diameter * limits.coupler_depth {
                let name = part.name.clone().unwrap_or_else(|| part.kind.name().to_lowercase());
                let rule =
                    if (limits.coupler_depth - 1.0).abs() < 1e-9 { "one diameter".to_string() } else { format!("{:.2} diameters", limits.coupler_depth) };
                out.push(
                    Warning::new(
                        Level::Warn,
                        format!("Coupler short · {} into {name} (min {:.1}, {rule})", mm(depth.max(0.0)), diameter * limits.coupler_depth * 1000.0),
                        Some(coupler.id),
                    )
                    .of(Check::CouplerDepth)
                    .at(model::Dim::Length),
                );
            }
        }
    }
    out
}

/// The health list of the active configuration, worst first within each topic: stability, nose, motors, staging, recovery and thrust-to-weight.
/// [`Level::Ok`] lines are readings in range, so the list is never empty for a sound rocket.
pub fn warnings(rocket: &Rocket, motors: &MotorDb, balance: &Balance) -> Vec<Warning> {
    warnings_with(rocket, motors, balance, &Limits::default())
}

/// [`warnings`] with some checks switched off and the thresholds of `limits`.
pub fn warnings_with(rocket: &Rocket, motors: &MotorDb, balance: &Balance, limits: &Limits) -> Vec<Warning> {
    let mut out = Vec::new();
    if rocket.parts().is_empty() {
        out.push(Warning::new(Level::Err, "Rocket has no parts", None));
        return out;
    }

    // Stability, against the document's thresholds. An unstable or marginal rocket points at the first fin set's span, the
    // quickest way to move the CP back.
    if limits.on(Check::Stability) && balance.reference_diameter > 0.0 {
        let m = balance.margin_cal;
        let bands = rocket.stability_bands();
        let (min, max) = (bands.stable, bands.over);
        let fins = rocket.radials().iter().find(|r| matches!(r.kind, RadialKind::FinSet { .. })).map(|r| r.id);
        out.push(
            if m < bands.marginal {
                Warning::new(Level::Err, format!("Unstable · {} cal (min {min:.1})", signed(m, 2)), fins).at_if(fins, model::Dim::Span)
            } else if m < bands.stable {
                Warning::new(Level::Warn, format!("Marginal · {m:.2} cal (min {min:.1})"), fins).at_if(fins, model::Dim::Span)
            } else if m > bands.over {
                Warning::new(Level::Warn, format!("Over-stable · {m:.1} cal (max {max:.1})"), None)
            } else {
                Warning::new(Level::Ok, format!("Stable · {m:.2} cal (min {min:.1})"), None)
            }
            .of(Check::Stability),
        );
    }
    // Barrowman (1967) gives a tube no normal force of its own, so the blunt front face's lift is missing and the CP
    // comes out further aft than it is: the margin is optimistic.
    if limits.on(Check::NoNose) && !matches!(rocket.parts().first().map(|p| &p.kind), Some(model::PartKind::NoseCone { .. })) {
        out.push(Warning::new(Level::Warn, "No nose cone · blunt front, margin optimistic", None).of(Check::NoNose));
    }

    // Motors.
    let (config, mounts, stages) = (rocket.active_configuration(), rocket.motor_mounts(), rocket.stages());
    if limits.on(Check::NoMotorMount) && mounts.is_empty() {
        out.push(Warning::new(Level::Warn, "No motor mount in the airframe", None).of(Check::NoMotorMount));
    }
    if config.motors.iter().all(|s| s.motor.is_none()) {
        out.push(Warning::new(Level::Warn, "No motor in the current configuration", None));
    } else {
        for stage in &stages {
            let loaded: Vec<&MotorMount> = stage
                .mounts
                .iter()
                .filter(|id| config.slot(**id).is_some_and(|s| s.motor.is_some()))
                .filter_map(|id| mounts.iter().find(|m| m.id == *id))
                .collect();
            if loaded.is_empty() {
                if let Some(&mount) = stage.mounts.first().filter(|_| limits.on(Check::StageEmpty)) {
                    out.push(Warning::new(Level::Warn, format!("No motor in {}", stage.name), Some(mount)).of(Check::StageEmpty));
                }
            } else if loaded.len() > 1 && limits.on(Check::Cluster) {
                out.push(
                    Warning::new(Level::Warn, format!("{}: {} motors in a cluster, only the first is simulated", stage.name, loaded.len()), Some(loaded[0].id))
                        .of(Check::Cluster),
                );
            }
        }
    }
    for slot in &config.motors {
        let (Some(reference), Some(mount)) = (&slot.motor, mounts.iter().find(|m| m.id == slot.mount)) else {
            continue;
        };
        let Some(motor) = find_motor(motors, reference) else {
            out.push(Warning::new(Level::Err, format!("Motor {} is not in the motor database", reference.designation), Some(mount.id)));
            continue;
        };
        if limits.on(Check::MotorFit) && motor.diameter > mount.inner_diameter + limits.fit_tol {
            out.push(
                Warning::new(Level::Err, format!("Motor too wide · {} (bore {:.1})", mm(motor.diameter), mount.inner_diameter * 1000.0), Some(mount.id))
                    .of(Check::MotorFit)
                    .at(model::Dim::InnerDiameter),
            );
        }
        if limits.on(Check::MotorFit) && motor.length > mount.room() + limits.fit_tol {
            out.push(
                Warning::new(Level::Warn, format!("Motor too long · {} (mount {:.1})", mm(motor.length), mount.room().max(0.0) * 1000.0), Some(mount.id))
                    .of(Check::MotorFit)
                    .at(model::Dim::Length),
            );
        }
    }
    // A cluster's tubes must all fit inside the airframe's bore where they stand.
    for mount in mounts.iter().filter(|m| m.cluster.is_some() && limits.on(Check::MotorFit)) {
        let bore = rocket.inner_diameter_at(mount.parent, rocket.internal(mount.id).map_or(0.0, |p| p.offset + 0.5 * mount.length)).unwrap_or(0.0);
        let across = 2.0 * mount.reach();
        if bore > 0.0 && across > bore + limits.fit_tol {
            let label = mount.cluster.map_or_else(String::new, |c| c.label().to_lowercase());
            out.push(
                Warning::new(
                    Level::Err,
                    format!("Cluster does not fit · {label} is {:.1} across (airframe bore {:.1})", across * 1000.0, bore * 1000.0),
                    Some(mount.id),
                )
                .of(Check::MotorFit),
            );
        }
    }

    if limits.on(Check::CouplerDepth) {
        out.extend(coupler_warnings(rocket, limits));
    }

    // Staging.
    for (_, issue) in rocket.stage_issues().into_iter().filter(|_| limits.on(Check::NoJoint)) {
        let StageIssue::NoJoint { tube, station } = issue;
        let name = rocket.part(tube).map_or_else(|| "tube".to_string(), |p| p.display_name());
        out.push(Warning::new(Level::Err, format!("No joint aft of the upper motor: split {name} at {}", mm(station)), Some(tube)).of(Check::NoJoint));
    }

    // Recovery.
    let pod_internals = rocket.pods().filter_map(|pod| pod.kind.pod_body()).flat_map(|b| b.internals());
    let devices: Vec<&model::InternalPart> =
        rocket.internals().iter().chain(pod_internals).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })).collect();
    if devices.is_empty() && limits.on(Check::NoRecovery) {
        out.push(Warning::new(Level::Warn, "No recovery device", None).of(Check::NoRecovery));
    }
    for p in devices.into_iter().filter(|_| limits.on(Check::EjectionCharge)) {
        if rocket.active_deployment(p.id).map(|d| d.event) != Some(DeployEvent::Ejection) {
            continue;
        }
        // The stage's ejection charge is its core motor's; with no core motor, the first pod motor's.
        let ejects = stage_of_any(rocket, p.id).and_then(|s| stages.iter().find(|st| st.index == s)).is_some_and(|st| {
            st.mounts.iter().filter_map(|id| config.slot(*id)).any(|slot| slot.motor.is_some() && !slot.is_plugged())
                || loaded_slots(rocket, config, &mounts, st).first().is_some_and(|(m, _, delay)| m.pod.is_some() && delay.is_some())
        });
        if !ejects {
            out.push(
                Warning::new(Level::Warn, format!("{} deploys on ejection but its stage has no ejection charge", p.display_name()), Some(p.id))
                    .of(Check::EjectionCharge),
            );
        }
    }

    // An open bay end takes the charge's gas into the electronics.
    if limits.on(Check::BayOpenEnd) {
        for open in rocket.open_bay_ends_at_charges() {
            let name = |id| rocket.internal(id).map_or_else(|| "Avionics bay".to_string(), |p| p.display_name());
            let end = if open.end == model::Face::Fore { "fore" } else { "aft" };
            out.push(
                Warning::new(
                    Level::Warn,
                    format!("{} has an open {end} end facing {}: ejection gas would go into the bay", name(open.bay), name(open.charge)),
                    Some(open.bay),
                )
                .of(Check::BayOpenEnd),
            );
        }
    }

    // How the airframe comes apart (see `Rocket::recovery_plan`).
    for issue in rocket.recovery_issues().into_iter().filter(|_| limits.on(Check::RecoveryPlan)) {
        out.push(Warning::new(Level::Warn, issue.describe(rocket), Some(issue.part())).of(Check::RecoveryPlan));
    }

    // Through-the-wall fin tabs.
    for id in rocket.ids().into_iter().filter(|_| limits.on(Check::FinTab)) {
        let Some(fin) = rocket.radial(id).filter(|r| r.tab.is_some()) else {
            continue;
        };
        for issue in rocket.fin_tab_issues(id) {
            out.push(Warning::new(Level::Warn, format!("{} · {}", fin.display_name(), issue.message()), Some(id)).of(Check::FinTab));
        }
    }

    // Thrust to weight.
    if let Some(twr) = limits.on(Check::ThrustToWeight).then(|| thrust_to_weight(rocket, motors)).flatten() {
        if twr < limits.min_thrust_to_weight {
            let min = limits.min_thrust_to_weight;
            out.push(Warning::new(Level::Warn, format!("Thrust/weight · {twr:.1} (min {min:.1})"), None).of(Check::ThrustToWeight));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{InternalKind, NoseShape, PartKind};

    fn couplers(length: f64, at: f64) -> Vec<String> {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length, bay: None }).unwrap();
        r.move_internal(id, upper, at).unwrap();
        coupler_warnings(&r, &Limits::default()).into_iter().map(|w| w.message).collect()
    }

    #[test]
    fn a_coupler_must_go_one_diameter_into_each_tube_it_joins() {
        // 0.2 m straddling the joint: 100 mm into each Ø100 tube, fine.
        assert!(couplers(0.2, 0.4).is_empty());
        // 0.1 m straddling: 50 mm into each, short on both sides.
        assert_eq!(couplers(0.1, 0.45).len(), 2);
        // 0.2 m with only 40 mm in the upper tube: short there, fine in the lower one.
        let w = couplers(0.2, 0.46);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].starts_with("Coupler short · 40.0 mm into body tube"), "{w:?}");
    }

    #[test]
    fn a_switch_band_the_coupler_runs_through_is_not_judged() {
        // Upper tube, a 25 mm switch band, lower tube (all Ø100); a 0.325 m coupler centred on the band: 150 mm into each tube.
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let band = r.insert(2, PartKind::BodyTube { length: 0.025, diameter: 0.1 }).unwrap();
        r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.325, bay: None }).unwrap();
        r.move_internal(id, band, -0.15).unwrap();
        assert!(
            coupler_warnings(&r, &Limits::default()).is_empty(),
            "{:?}",
            coupler_warnings(&r, &Limits::default()).iter().map(|w| &w.message).collect::<Vec<_>>()
        );
        // Only 50 mm into the upper tube: that side is still short.
        r.move_internal(id, band, -0.05).unwrap();
        let w: Vec<String> = coupler_warnings(&r, &Limits::default()).into_iter().map(|w| w.message).collect();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("50.0 mm"), "{w:?}");
    }

    /// The limits switch a check off and move its threshold: a coupler 50 mm deep in a Ø100 tube is short by default, fine when the
    /// minimum depth is half a diameter and not raised at all when the check is off.
    #[test]
    fn limits_switch_a_check_off_and_move_its_threshold() {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        r.move_internal(id, upper, 0.45).unwrap();
        assert_eq!(coupler_warnings(&r, &Limits::default()).len(), 2);
        let half = Limits { coupler_depth: 0.4, ..Limits::default() };
        assert!(coupler_warnings(&r, &half).is_empty(), "50 mm is 0.5 diameters");
        let tight = Limits { coupler_depth: 1.5, ..Limits::default() };
        let w = coupler_warnings(&r, &tight);
        assert!(w[0].message.contains("1.50 diameters") && w[0].message.contains("min 150.0"), "{w:?}");
        let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
        let db = MotorDb::default();
        let has = |limits: &Limits, text: &str| warnings_with(&r, &db, &balance, limits).iter().any(|w| w.message.contains(text));
        assert!(has(&Limits::default(), "Coupler short") && has(&Limits::default(), "No recovery device"));
        let off = Limits { off: vec![Check::CouplerDepth, Check::NoRecovery], ..Limits::default() };
        assert!(!has(&off, "Coupler short") && !has(&off, "No recovery device"));
        assert!(has(&off, "No motor in the current configuration"), "a check without a switch is always raised");
        assert!(warnings_with(&r, &db, &balance, &off).iter().all(|w| w.check.is_none_or(|c| off.on(c))));
    }

    /// A Ø100 rocket: nose, upper tube, a 25 mm switch band with a bay coupler through it (its fore end open or closed), lower tube; a
    /// charge in the upper tube firing the joint at the band. Returns the rocket, the bay and the charge.
    fn bay_with_a_charge(fore_open: bool) -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let band = r.insert(2, PartKind::BodyTube { length: 0.025, diameter: 0.1 }).unwrap();
        r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let mut bay = model::Bay::default_for(0.096);
        bay.fore.closed = !fore_open;
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.325, bay: Some(Box::new(bay)) };
        let id = r.attach_internal(band, 0.0, kind).unwrap();
        r.move_internal(id, band, -0.15).unwrap();
        let setup = model::ChargeSetup { joint: Some(band), ..Default::default() };
        let charge = r.attach_internal(upper, 0.3, InternalKind::EjectionCharge { setup }).unwrap();
        (r, id, charge)
    }

    #[test]
    fn an_open_bay_end_facing_an_ejection_charge_is_a_warning() {
        let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
        let db = MotorDb::default();
        let open = |r: &Rocket, limits: &Limits| -> Vec<Warning> {
            warnings_with(r, &db, &balance, limits).into_iter().filter(|w| w.check == Some(Check::BayOpenEnd)).collect()
        };
        let (r, bay, charge) = bay_with_a_charge(true);
        let found = open(&r, &Limits::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].level, found[0].part), (Level::Warn, Some(bay)));
        let (bay_name, charge_name) = (r.internal(bay).unwrap().display_name(), r.internal(charge).unwrap().display_name());
        assert_eq!(found[0].message, format!("{bay_name} has an open fore end facing {charge_name}: ejection gas would go into the bay"));
        // The check can be switched off; a closed end is fine.
        assert!(open(&r, &Limits { off: vec![Check::BayOpenEnd], ..Limits::default() }).is_empty());
        assert!(open(&bay_with_a_charge(false).0, &Limits::default()).is_empty());
    }

    #[test]
    fn a_coupler_inside_a_nose_shoulder_is_not_judged_for_depth() {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: Some(0.09), thickness: 0.0016, length: 0.08, bay: None }).unwrap();
        r.move_internal(id, tube, -0.05).unwrap();
        assert_eq!(coupler_warnings(&r, &Limits::default()).len(), 2, "short on both sides without a shoulder");
        r.set_dim(nose, model::Dim::ShoulderLength, 0.04).unwrap();
        assert!(coupler_warnings(&r, &Limits::default()).is_empty());
    }
}
