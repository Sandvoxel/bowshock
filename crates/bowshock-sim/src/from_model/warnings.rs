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

fn stability_warning(rocket: &Rocket, balance: &Balance) -> Option<Warning> {
    if balance.reference_diameter <= 0.0 {
        return None;
    }
    let m = balance.margin_cal;
    let bands = rocket.stability_bands();
    let (min, max) = (bands.stable, bands.over);
    let fins = rocket.radials().iter().find(|r| matches!(r.kind, RadialKind::FinSet { .. })).map(|r| r.id);
    let w = if m < bands.marginal {
        Warning::new(Level::Err, format!("Unstable · {} cal (min {min:.1})", signed(m, 2)), fins).at_if(fins, Target::Dim(model::Dim::Span))
    } else if m < bands.stable {
        Warning::new(Level::Warn, format!("Marginal · {m:.2} cal (min {min:.1})"), fins).at_if(fins, Target::Dim(model::Dim::Span))
    } else if m > bands.over {
        Warning::new(Level::Warn, format!("Over-stable · {m:.1} cal (max {max:.1})"), None).at(Target::StabilityLimits)
    } else {
        Warning::new(Level::Ok, format!("Stable · {m:.2} cal (min {min:.1})"), None)
    };
    Some(w.of(Check::Stability))
}

fn motor_warnings(rocket: &Rocket, motors: &MotorDb, mounts: &[MotorMount], stages: &[model::Stage], limits: &Limits, out: &mut Vec<Warning>) {
    let config = rocket.active_configuration();
    if limits.on(Check::NoMotorMount) && mounts.is_empty() {
        out.push(Warning::new(Level::Warn, "No motor mount in the airframe", None).of(Check::NoMotorMount));
    }
    if config.motors.iter().all(|s| s.motor.is_none()) {
        out.push(Warning::new(Level::Warn, "No motor in the current configuration", None));
    } else {
        for stage in stages {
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
}

fn staging_warnings(rocket: &Rocket, out: &mut Vec<Warning>) {
    for (_, issue) in rocket.stage_issues() {
        let StageIssue::NoJoint { tube, station } = issue;
        let name = rocket.part(tube).map_or_else(|| "tube".to_string(), |p| p.display_name());
        out.push(Warning::new(Level::Err, format!("No joint aft of the upper motor: split {name} at {}", mm(station)), Some(tube)).of(Check::NoJoint));
    }
}

fn recovery_warnings(rocket: &Rocket, mounts: &[MotorMount], stages: &[model::Stage], limits: &Limits, out: &mut Vec<Warning>) {
    let config = rocket.active_configuration();
    let pod_internals = rocket.pods().filter_map(|pod| pod.kind.pod_body()).flat_map(|b| b.internals());
    let devices: Vec<&model::InternalPart> =
        rocket.internals().iter().chain(pod_internals).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })).collect();
    if devices.is_empty() && limits.on(Check::NoRecovery) {
        out.push(Warning::new(Level::Warn, "No recovery device", None).of(Check::NoRecovery));
    }
    if limits.on(Check::EjectionCharge) {
        for p in devices {
            if rocket.active_deployment(p.id).map(|d| d.event) != Some(DeployEvent::Ejection) {
                continue;
            }
            let ejects = stage_of_any(rocket, p.id).and_then(|s| stages.iter().find(|st| st.index == s)).is_some_and(|st| {
                st.mounts.iter().filter_map(|id| config.slot(*id)).any(|slot| slot.motor.is_some() && !slot.is_plugged())
                    || loaded_slots(rocket, config, mounts, st).first().is_some_and(|(m, _, delay)| m.pod.is_some() && delay.is_some())
            });
            if !ejects {
                out.push(
                    Warning::new(Level::Warn, format!("{} deploys on ejection but its stage has no ejection charge", p.display_name()), Some(p.id))
                        .of(Check::EjectionCharge)
                        .at(Target::Deployment),
                );
            }
        }
    }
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
    if limits.on(Check::RecoveryPlan) {
        for issue in rocket.recovery_issues() {
            let warning = Warning::new(Level::Warn, issue.describe(rocket), Some(issue.part())).of(Check::RecoveryPlan);
            out.push(if matches!(issue, model::RecoveryIssue::FreeFall { .. }) { warning } else { warning.at(Target::Deployment) });
        }
    }
}

fn fin_tab_warnings(rocket: &Rocket, out: &mut Vec<Warning>) {
    for id in rocket.ids() {
        let Some(fin) = rocket.radial(id).filter(|r| r.tab.is_some()) else {
            continue;
        };
        for issue in rocket.fin_tab_issues(id) {
            out.push(Warning::new(Level::Warn, format!("{} · {}", fin.display_name(), issue.message()), Some(id)).of(Check::FinTab).at(Target::Tab));
        }
    }
}

fn thrust_to_weight_warning(rocket: &Rocket, motors: &MotorDb, limits: &Limits) -> Option<Warning> {
    let twr = thrust_to_weight(rocket, motors)?;
    let min = limits.min_thrust_to_weight;
    (twr < min).then(|| Warning::new(Level::Warn, format!("Thrust/weight · {twr:.1} (min {min:.1})"), None).of(Check::ThrustToWeight))
}

/// [`warnings`] with some checks switched off and the thresholds of `limits`.
pub fn warnings_with(rocket: &Rocket, motors: &MotorDb, balance: &Balance, limits: &Limits) -> Vec<Warning> {
    let mut out = Vec::new();
    if rocket.parts().is_empty() {
        out.push(Warning::new(Level::Err, "Rocket has no parts", None));
        return out;
    }
    if limits.on(Check::Stability) {
        out.extend(stability_warning(rocket, balance));
    }
    if limits.on(Check::NoNose) && !matches!(rocket.parts().first().map(|p| &p.kind), Some(model::PartKind::NoseCone { .. })) {
        out.push(Warning::new(Level::Warn, "No nose cone · blunt front, margin optimistic", None).of(Check::NoNose));
    }
    let (mounts, stages) = (rocket.motor_mounts(), rocket.stages());
    motor_warnings(rocket, motors, &mounts, &stages, limits, &mut out);
    if limits.on(Check::CouplerDepth) {
        out.extend(coupler_warnings(rocket, limits));
    }
    if limits.on(Check::NoJoint) {
        staging_warnings(rocket, &mut out);
    }
    recovery_warnings(rocket, &mounts, &stages, limits, &mut out);
    if limits.on(Check::FinTab) {
        fin_tab_warnings(rocket, &mut out);
    }
    if limits.on(Check::ThrustToWeight) {
        out.extend(thrust_to_weight_warning(rocket, motors, limits));
    }
    out
}

#[cfg(test)]
#[path = "warnings_tests.rs"]
mod tests;
