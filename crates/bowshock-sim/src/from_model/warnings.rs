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
    /// The part of a motor that sticks out of the front of its mount runs into something solid.
    MotorClash,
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

/// The field of the inspector a [`Warning`] points at: what the user changes to clear it. The inspector opens the section holding it,
/// scrolls it into view and, for a number, focuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// A dimension of the part.
    Dim(model::Dim),
    /// The ejection delay of a motor mount.
    EjectionDelay,
    /// The motor of a mount (its *Motor and ejection* rows, or the chooser of an empty mount).
    Motor,
    /// The cluster layout of a motor mount.
    Cluster,
    /// The through-the-wall tab of a fin.
    Tab,
    /// The fin's *Flutter* section: thickness, span and material.
    Flutter,
    /// How a parachute or streamer deploys and which joint it opens.
    Deployment,
    /// The size of a recovery device: a parachute's canopy diameter, a streamer's length.
    DeviceSize,
    /// The *Bay* section of an avionics bay.
    Bay,
    /// The rocket's *Stability limits* (no part: the rocket itself).
    StabilityLimits,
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
    /// The field of that part (or of the rocket, with no part) to open, scroll to and focus in the inspector, when one is the fix.
    pub target: Option<Target>,
    /// The check that raised it; `None` for a locked one or one the app raises itself.
    pub check: Option<Check>,
}

impl Warning {
    fn new(level: Level, message: impl Into<String>, part: Option<PartId>) -> Warning {
        Warning { level, message: message.into(), part, target: None, check: None }
    }

    /// The same warning raised by `check`.
    fn of(mut self, check: Check) -> Warning {
        self.check = Some(check);
        self
    }

    /// The same warning pointing at `target`.
    fn at(mut self, target: Target) -> Warning {
        self.target = Some(target);
        self
    }

    /// [`at`](Self::at) when `part` exists.
    fn at_if(self, part: Option<PartId>, target: Target) -> Warning {
        if part.is_some() {
            self.at(target)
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

/// How far a motor may reach into a solid part and still only be a warning (m): under a millimetre the clash is a fit tolerance, not a
/// part that has to move.
const CLASH_ERROR: f64 = 1e-3;

/// A ring of material across the airframe: centre `(x, y)`, inner and outer radius (m).
type Ring = ((f64, f64), f64, f64);

/// Something solid inside the airframe: where it stands along the axis (stations) and the material it fills there.
struct Solid {
    /// The internal part it belongs to; one line per part however many rings it has.
    part: Option<PartId>,
    /// What the warning calls it, with its article ("the bulkhead").
    name: String,
    fore: f64,
    aft: f64,
    rings: Vec<Ring>,
}

/// The name of an internal part as a sentence has it: its own name, else its kind in lower case.
fn label(p: &model::InternalPart) -> String {
    p.name.clone().unwrap_or_else(|| if p.kind.bay().is_some() { "avionics bay".to_string() } else { p.kind.name().to_lowercase() })
}

/// The solids among the core's internal parts: tubes (a cluster's every tube), discs, couplers' walls and a bay's end discs, and lumps of
/// mass. Recovery gear is soft and is left out.
fn internal_solids(rocket: &Rocket) -> Vec<Solid> {
    let mut out = Vec::new();
    for p in rocket.internals() {
        let (Some((fore, aft)), Some(size)) = (rocket.part_span(p.id), rocket.resolved(p.id)) else { continue };
        let (ro, ri) = (size.outer_diameter / 2.0, size.inner_diameter / 2.0);
        let name = format!("the {}", label(p));
        let mut solid = |fore, aft, rings| out.push(Solid { part: Some(p.id), name: name.clone(), fore, aft, rings });
        match &p.kind {
            InternalKind::InnerTube { outer_diameter, .. } => {
                let centres = p.cluster_of().map_or_else(|| vec![(0.0, 0.0)], |c| c.offsets(*outer_diameter));
                solid(fore, aft, centres.into_iter().map(|c| (c, ri, ro)).collect());
            }
            InternalKind::Bulkhead(_) => solid(fore, aft, vec![((0.0, 0.0), ri, ro)]),
            InternalKind::MassComponent { .. } => solid(fore, aft, vec![((0.0, 0.0), 0.0, ro)]),
            InternalKind::Coupler { bay, .. } => {
                solid(fore, aft, vec![((0.0, 0.0), ri, ro)]);
                if let Some(bay) = bay {
                    let plug = |end: &model::BayEnd| (end.plug(), end.cap());
                    let ((fp, fc), (ap, ac)) = (plug(&bay.fore), plug(&bay.aft));
                    let disc = ((0.0, 0.0), 0.0, ri);
                    if fp > 0.0 {
                        solid(fore - fc, fore + fp, vec![disc]);
                    }
                    if ap > 0.0 {
                        solid(aft - ap, aft + ac, vec![disc]);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// A loaded motor of the core, as the clash check sees it.
struct Case<'a> {
    mount: &'a MotorMount,
    designation: &'a str,
    fore: f64,
    radius: f64,
    centres: Vec<(f64, f64)>,
}

/// Whether a disc of `radius` at `at` meets material of `ring`: not wholly in its hole, not wholly outside it.
fn meets(at: (f64, f64), radius: f64, ((x, y), ri, ro): Ring) -> bool {
    let d = (at.0 - x).hypot(at.1 - y);
    d + radius > ri + 1e-6 && d < radius + ro - 1e-6
}

/// The part of a motor that sticks out of the front of its mount must be clear: a motor may overhang the fore end of its tube into empty
/// airframe, but not into a bulkhead or ring whose hole is narrower than it, another tube's wall, a bay, a lump of mass, the walls of a nose or
/// transition that narrows below it, the front of the airframe or another mount's motor. One line per mount and thing it runs into, naming both:
/// an error from a millimetre in ([`CLASH_ERROR`]), else a warning. Mounts in pods are not judged.
fn motor_clash_warnings(rocket: &Rocket, motors: &MotorDb) -> Vec<Warning> {
    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let cases: Vec<Case> = config
        .motors
        .iter()
        .filter_map(|slot| {
            let mount = mounts.iter().find(|m| m.id == slot.mount && m.pod.is_none())?;
            let reference = slot.motor.as_ref()?;
            let motor = find_motor(motors, reference)?;
            let centres = mount.cluster.map_or_else(|| vec![(0.0, 0.0)], |c| c.offsets(mount.outer_diameter));
            Some(Case { mount, designation: &reference.designation, fore: mount.motor_aft_station - motor.length, radius: motor.diameter / 2.0, centres })
        })
        .collect();
    let mut solids = internal_solids(rocket);
    for other in &cases {
        let name = rocket.internal(other.mount.id).map_or_else(|| "motor mount".to_string(), label);
        solids.push(Solid {
            part: Some(other.mount.id),
            name: format!("the motor in the {name}"),
            fore: other.fore,
            aft: other.mount.motor_aft_station,
            rings: other.centres.iter().map(|&c| (c, 0.0, other.radius)).collect(),
        });
    }
    let (parts, stations) = (rocket.parts(), rocket.stations());
    let mut out = Vec::new();
    for case in &cases {
        let (tip, top) = (case.fore, case.mount.fore_station);
        if tip >= top - 1e-6 {
            continue;
        }
        let mount_name = rocket.internal(case.mount.id).map_or_else(|| "Motor mount".to_string(), |p| p.display_name());
        let mut hits: Vec<(Option<PartId>, String, f64)> = Vec::new();
        let mut hit = |part: Option<PartId>, name: &str, depth: f64| match hits.iter_mut().find(|h| part.is_some() && h.0 == part) {
            Some(h) => h.2 = h.2.max(depth),
            None => hits.push((part, name.to_string(), depth)),
        };
        // A mount's tube and its motor stand for the same part id, so one line covers both; the mount's own are skipped. Each is judged by how
        // far the tip is past its aft face.
        for solid in solids.iter().filter(|s| s.part != Some(case.mount.id) && s.aft > tip + 1e-6 && s.fore < top - 1e-6) {
            if case.centres.iter().any(|&c| solid.rings.iter().any(|&ring| meets(c, case.radius, ring))) {
                hit(solid.part, &solid.name, solid.aft.min(top) - tip);
            }
        }
        // The airframe's own wall where it narrows below the motor (a nose cone, a boattail), found by sampling the stretch ahead of the tube.
        let reach = case.centres.iter().map(|c| c.0.hypot(c.1) + case.radius).fold(0.0, f64::max);
        let mut walled = false;
        for (part, &station) in parts.iter().zip(&stations) {
            let (lo, hi) = (station.max(tip), (station + part.kind.length()).min(top));
            if hi <= lo + 1e-6 {
                continue;
            }
            const STEPS: usize = 32;
            let blocked =
                (0..=STEPS).rev().map(|i| lo + (hi - lo) * i as f64 / STEPS as f64).find(|z| part.inner_diameter_at(z - station) / 2.0 < reach - 1e-6);
            if let Some(z) = blocked {
                walled = true;
                hit(None, &format!("the {}", part.name.clone().unwrap_or_else(|| part.kind.name().to_lowercase())), z - tip);
            }
        }
        let past_front = -tip;
        if !walled && past_front > 1e-6 {
            hit(None, "the front of the airframe", past_front);
        }
        for (_, name, depth) in hits {
            let level = if depth < CLASH_ERROR { Level::Warn } else { Level::Err };
            let verb = if name == "the front of the airframe" { "reaches {} past" } else { "reaches {} into" };
            let message = format!("{mount_name}: {} {} {name}", case.designation, verb.replace("{}", &mm(depth)));
            out.push(Warning::new(level, message, Some(case.mount.id)).of(Check::MotorClash).at(Target::Motor));
        }
    }
    out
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
                    .at(Target::Dim(model::Dim::Length)),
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
                Warning::new(Level::Err, format!("Unstable · {} cal (min {min:.1})", signed(m, 2)), fins).at_if(fins, Target::Dim(model::Dim::Span))
            } else if m < bands.stable {
                Warning::new(Level::Warn, format!("Marginal · {m:.2} cal (min {min:.1})"), fins).at_if(fins, Target::Dim(model::Dim::Span))
            } else if m > bands.over {
                Warning::new(Level::Warn, format!("Over-stable · {m:.1} cal (max {max:.1})"), None).at(Target::StabilityLimits)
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
                    out.push(Warning::new(Level::Warn, format!("No motor in {}", stage.name), Some(mount)).of(Check::StageEmpty).at(Target::Motor));
                }
            } else if loaded.len() > 1 && limits.on(Check::Cluster) {
                out.push(
                    Warning::new(Level::Warn, format!("{}: {} motors in a cluster, only the first is simulated", stage.name, loaded.len()), Some(loaded[0].id))
                        .of(Check::Cluster)
                        .at(Target::Cluster),
                );
            }
        }
    }
    for slot in &config.motors {
        let (Some(reference), Some(mount)) = (&slot.motor, mounts.iter().find(|m| m.id == slot.mount)) else {
            continue;
        };
        let Some(motor) = find_motor(motors, reference) else {
            out.push(Warning::new(Level::Err, format!("Motor {} is not in the motor database", reference.designation), Some(mount.id)).at(Target::Motor));
            continue;
        };
        if limits.on(Check::MotorFit) && motor.diameter > mount.inner_diameter + limits.fit_tol {
            out.push(
                Warning::new(Level::Err, format!("Motor too wide · {} (bore {:.1})", mm(motor.diameter), mount.inner_diameter * 1000.0), Some(mount.id))
                    .of(Check::MotorFit)
                    .at(Target::Dim(model::Dim::InnerDiameter)),
            );
        }
        if limits.on(Check::MotorFit) && motor.length > mount.room() + limits.fit_tol {
            out.push(
                Warning::new(Level::Warn, format!("Motor too long · {} (mount {:.1})", mm(motor.length), mount.room().max(0.0) * 1000.0), Some(mount.id))
                    .of(Check::MotorFit)
                    .at(Target::Dim(model::Dim::Length)),
            );
        }
    }
    if limits.on(Check::MotorClash) {
        out.extend(motor_clash_warnings(rocket, motors));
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
                .of(Check::MotorFit)
                .at(Target::Cluster),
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
                    .of(Check::EjectionCharge)
                    .at(Target::Deployment),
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
                .of(Check::BayOpenEnd)
                .at(Target::Bay),
            );
        }
    }

    // How the airframe comes apart (see `Rocket::recovery_plan`).
    for issue in rocket.recovery_issues().into_iter().filter(|_| limits.on(Check::RecoveryPlan)) {
        let warning = Warning::new(Level::Warn, issue.describe(rocket), Some(issue.part())).of(Check::RecoveryPlan);
        // A device that cannot come out or opens the wrong joint is fixed in its own deployment rows; a loose piece has no one field.
        out.push(if matches!(issue, model::RecoveryIssue::FreeFall { .. }) { warning } else { warning.at(Target::Deployment) });
    }

    // Through-the-wall fin tabs.
    for id in rocket.ids().into_iter().filter(|_| limits.on(Check::FinTab)) {
        let Some(fin) = rocket.radial(id).filter(|r| r.tab.is_some()) else {
            continue;
        };
        for issue in rocket.fin_tab_issues(id) {
            out.push(Warning::new(Level::Warn, format!("{} · {}", fin.display_name(), issue.message()), Some(id)).of(Check::FinTab).at(Target::Tab));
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

    /// A Ø100 rocket (nose 0.3 m, a 0.6 m tube, so the tube's aft end is at 0.9 m) with a Ø32 mount, 0.1 m long, flush with the aft end and
    /// an H128W in it: the 194 mm motor sticks about 94 mm out of the front of the tube, tip at about 0.706 m. Returns the rocket, the mount
    /// and the tube.
    fn mount_with_motor(db: &MotorDb) -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.1 }).unwrap();
        let mount = r
            .attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.032, thickness: 0.001, length: 0.1, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let config = r.active_config_id();
        r.set_motor(config, mount, Some(super::super::motor_ref(db.find("H128W").unwrap()))).unwrap();
        (r, mount, tube)
    }

    fn clashes(r: &Rocket, db: &MotorDb) -> Vec<Warning> {
        motor_clash_warnings(r, db)
    }

    #[test]
    fn a_motor_sticking_into_a_bulkhead_is_an_error_naming_both_parts() {
        let db = MotorDb::bundled();
        let (mut r, mount, tube) = mount_with_motor(&db);
        // Nothing but empty tube ahead of the mount, up to the nose: no clash.
        assert!(clashes(&r, &db).is_empty(), "{:?}", clashes(&r, &db));
        // A solid 6.35 mm bulkhead at station 0.72 m: the tip (0.706 m) is about 20 mm past its aft face.
        let disc = r.attach_internal(tube, 0.42, InternalKind::Bulkhead(model::Bulkhead::default().with_hole(model::Hole::Solid))).unwrap();
        let found = clashes(&r, &db);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].level, found[0].part, found[0].check), (Level::Err, Some(mount), Some(Check::MotorClash)));
        assert!(found[0].message.starts_with("Motor mount: H128W reaches ") && found[0].message.ends_with(" into the bulkhead"), "{found:?}");
        // A ring whose hole clears the motor lets it through.
        r.set_internal_kind(disc, InternalKind::Bulkhead(model::Bulkhead::default().with_hole(model::Hole::Custom(0.04)))).then_some(()).unwrap();
        assert!(clashes(&r, &db).is_empty(), "{:?}", clashes(&r, &db));
        // A ring whose hole is narrower than the motor does not.
        r.set_internal_kind(disc, InternalKind::Bulkhead(model::Bulkhead::default().with_hole(model::Hole::Custom(0.02)))).then_some(()).unwrap();
        assert_eq!(clashes(&r, &db).len(), 1);
    }

    #[test]
    fn soft_recovery_gear_is_not_solid_but_mass_is() {
        let db = MotorDb::bundled();
        let (mut r, _, tube) = mount_with_motor(&db);
        let cord = InternalKind::ShockCord { length: 2.0, packed_length: 0.15 };
        r.attach_internal(tube, 0.4, cord).unwrap();
        assert!(clashes(&r, &db).is_empty());
        let ballast = InternalKind::MassComponent { mass: 0.2, length: 0.05, diameter: None, role: model::MassRole::Ballast };
        r.attach_internal(tube, 0.4, ballast).unwrap();
        let found = clashes(&r, &db);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.ends_with(" into the ballast"), "{found:?}");
    }

    #[test]
    fn a_motor_running_into_another_mounts_tube_is_flagged_and_one_through_a_wide_tube_is_not() {
        let db = MotorDb::bundled();
        let (mut r, _, tube) = mount_with_motor(&db);
        // A Ø20 tube from 0.7 m to 0.8 m: narrower than the motor, so its wall is in the motor's way.
        let narrow = InternalKind::InnerTube { outer_diameter: 0.02, thickness: 0.001, length: 0.1, motor_mount: true, overhang: 0.0 };
        let other = r.attach_internal(tube, 0.4, narrow).unwrap();
        let found = clashes(&r, &db);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].message.ends_with(" into the motor mount"), "{found:?}");
        // The same tube wide enough to take the motor does not stop it.
        let wide = InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.001, length: 0.1, motor_mount: true, overhang: 0.0 };
        assert!(r.set_internal_kind(other, wide));
        assert!(clashes(&r, &db).is_empty(), "{:?}", clashes(&r, &db));
    }

    #[test]
    fn a_motor_reaching_into_the_nose_is_flagged_and_the_check_can_be_switched_off() {
        let db = MotorDb::bundled();
        let (mut r, mount, tube) = mount_with_motor(&db);
        // A 0.1 m nose and the mount at the top of the tube: the motor's tip (about 6 mm from the tip of the nose) is in the cone, narrower than it.
        let nose = r.parts()[0].id;
        r.set_dim(nose, model::Dim::Length, 0.1).unwrap();
        r.move_internal(mount, tube, 0.0).unwrap();
        let found = clashes(&r, &db);
        assert!(found.iter().any(|w| w.message.ends_with(" into the nose cone") && w.level == Level::Err), "{found:?}");
        let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
        let has = |limits: &Limits| warnings_with(&r, &db, &balance, limits).iter().any(|w| w.check == Some(Check::MotorClash));
        assert!(has(&Limits::default()));
        assert!(!has(&Limits { off: vec![Check::MotorClash], ..Limits::default() }));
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
