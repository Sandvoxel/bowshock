//! The motor a stage flies: thrust curve, ignition timing and the strap-on and cluster merge.

use std::f64::consts::PI;

use bowshock_model as model;
use bowshock_model::{EventKind, MotorMount, MotorRef, PartId, Rocket, Stage, StageTrigger};
use bowshock_motors::{Motor, MotorDb};

use super::{find_motor, BridgeError};
use crate::vehicle::{ClusterTube, StageMotor, ThrustCurve, Timing, Trigger};

pub(super) fn thrust_curve(m: &Motor) -> ThrustCurve {
    // The file's shape at the impulse a production motor delivers, from zero thrust at ignition (`Motor::flown_points`).
    let points = m.flown_points();
    ThrustCurve { points, propellant_mass: m.propellant_mass, total_mass: m.total_mass, length: m.length, diameter: m.diameter, nozzle_diameter: None }
}

/// The sim's [`Timing`] of the model's staging event of `kind` of `stage` in `config`. A separation that waits for a separation
/// (which the model refuses, but a hand-edited document could say) waits for the burnout instead.
pub(super) fn timing(config: &model::Configuration, stage: usize, kind: EventKind) -> Timing {
    let e = config.event(stage, kind);
    let trigger = match e.trigger {
        StageTrigger::Burnout => Trigger::Burnout,
        StageTrigger::Separation if kind == EventKind::Ignition => Trigger::Separation,
        StageTrigger::Separation => Trigger::Burnout,
        StageTrigger::TimeFromLaunch => Trigger::Launch,
        StageTrigger::Altitude(h) => Trigger::Altitude(h),
    };
    Timing::new(trigger, e.delay.max(0.0))
}

/// One motor the active configuration flies with a stage: `copies` of `motor` (the tubes of a cluster, the copies of a strap-on pod's mount, or
/// both multiplied) in `mount`, the ejection delay of its slot (`None` for a plugged motor).
pub(super) struct Flown<'a> {
    pub(super) motor: &'a Motor,
    mount: &'a MotorMount,
    pub(super) copies: u32,
    delay: Option<f64>,
}

impl Flown<'_> {
    /// Station of the motor's middle (one copy), from the tip.
    pub(super) fn cg_station(&self) -> f64 {
        self.mount.motor_aft_station - 0.5 * self.motor.length
    }
}

/// The motor slots of `stage` that hold a motor, in flight order: the first core mount, then every pod mount on the stage with its pod's copy count.
pub(super) fn loaded_slots<'a>(
    rocket: &Rocket,
    config: &'a model::Configuration,
    mounts: &'a [MotorMount],
    stage: &Stage,
) -> Vec<(&'a MotorMount, &'a MotorRef, Option<f64>)> {
    let held = |id: PartId| -> Option<(&'a MotorMount, &'a MotorRef, Option<f64>)> {
        let (slot, mount) = (config.slot(id)?, mounts.iter().find(|m| m.id == id)?);
        Some((mount, slot.motor.as_ref()?, slot.delay.is_finite().then_some(slot.delay.max(0.0))))
    };
    let core = stage.mounts.iter().find_map(|id| held(*id).filter(|(m, ..)| m.pod.is_none()));
    let pods = mounts.iter().filter(|m| m.pod.is_some() && rocket.stage_of(m.id) == Some(stage.index)).filter_map(|m| held(m.id));
    core.into_iter().chain(pods).collect()
}

/// [`loaded_slots`] with the motors looked up in `motors`.
pub(super) fn flown_motors<'a>(
    rocket: &Rocket,
    config: &'a model::Configuration,
    motors: &'a MotorDb,
    mounts: &'a [MotorMount],
    stage: &Stage,
) -> Result<Vec<Flown<'a>>, BridgeError> {
    loaded_slots(rocket, config, mounts, stage)
        .into_iter()
        .map(|(mount, reference, delay)| {
            let motor = find_motor(motors, reference).ok_or_else(|| BridgeError::UnknownMotor(reference.designation.clone()))?;
            Ok(Flown { motor, mount, copies: mount.motors(), delay })
        })
        .collect()
}

/// The motor of `stage`: the core motor and its strap-on pods' motors as ONE equivalent [`StageMotor`], lit with the stage's ignition.
/// Thrust is the pointwise sum, masses add, the CG is the loaded-mass-weighted mean; length, diameter and ejection delay are the core motor's.
fn merged_motor(parts: &[Flown], ignition: Timing) -> Option<StageMotor> {
    let first = parts.first()?;
    let ejection_delay = first.delay;
    if let [one] = parts {
        if one.copies == 1 {
            return Some(StageMotor {
                curve: thrust_curve(one.motor),
                mount_aft_station: one.mount.motor_aft_station,
                ignition,
                ejection_delay,
                tilt_lockout: None,
                lateral_r2: 0.0,
                cluster: Vec::new(),
            });
        }
    }
    let curves: Vec<(ThrustCurve, f64)> = parts.iter().map(|p| (thrust_curve(p.motor), f64::from(p.copies))).collect();
    let mut times: Vec<f64> = curves.iter().flat_map(|(c, _)| c.points.iter().map(|p| p.0)).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let points: Vec<(f64, f64)> = times.iter().map(|&t| (t, curves.iter().map(|(c, n)| n * c.thrust(t)).sum())).collect();
    let total_mass: f64 = curves.iter().map(|(c, n)| n * c.total_mass).sum();
    let propellant_mass: f64 = curves.iter().map(|(c, n)| n * c.propellant_mass).sum();
    let cg = if total_mass > 0.0 {
        parts.iter().map(|p| f64::from(p.copies) * p.motor.total_mass * p.cg_station()).sum::<f64>() / total_mass
    } else {
        first.cg_station()
    };
    // A cluster's tubes are off the axis: the motors' mean squared distance from it, weighted by mass (every motor loses its propellant in
    // proportion, so the weights do not change in the burn). The motors of a pod are a pod's own and are taken on the axis.
    let lateral_r2 = if total_mass > 0.0 {
        parts.iter().map(|p| f64::from(p.copies) * p.motor.total_mass * p.mount.spread_squared()).sum::<f64>() / total_mass
    } else {
        0.0
    };
    let length = first.motor.length;
    let diameter = if first.mount.pod.is_none() { first.motor.diameter } else { 0.0 };
    // A cluster's nozzles are all one jet to the base model: the exit area is the sum of the nozzles' (see `crate::aero::jet`), given as
    // the diameter of the circle of that area. A lone core motor keeps the estimate from the thrust and case.
    let nozzle_diameter = (first.mount.pod.is_none() && first.mount.cluster.is_some()).then(|| {
        let area = f64::from(first.mount.tubes()) * curves[0].0.nozzle_exit_area();
        2.0 * (area / PI).sqrt()
    });
    let cluster: Vec<ClusterTube> = if parts.len() == 1 && first.mount.pod.is_none() {
        first
            .mount
            .cluster
            .map(|c| c.offsets(first.mount.outer_diameter).into_iter().map(|(y, z)| ClusterTube { offset: [y, z], delay: 0.0 }).collect())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    Some(StageMotor {
        curve: ThrustCurve { points, propellant_mass, total_mass, length, diameter, nozzle_diameter },
        mount_aft_station: cg + 0.5 * length,
        ignition,
        ejection_delay,
        tilt_lockout: None,
        lateral_r2,
        cluster,
    })
}

/// The motor the active configuration flies with `stage` (see [`merged_motor`]).
pub(super) fn stage_motor(
    rocket: &Rocket,
    config: &model::Configuration,
    motors: &MotorDb,
    stage: &Stage,
    mounts: &[MotorMount],
    first_flown: bool,
) -> Result<Option<StageMotor>, BridgeError> {
    let parts = flown_motors(rocket, config, motors, mounts, stage)?;
    // The stack that flies from the pad lights its first motor at launch, whatever the stage's event says.
    let ignition = if first_flown && stage.index > 1 { Timing::LAUNCH } else { timing(config, stage.index, EventKind::Ignition) };
    let tilt_lockout = config.event(stage.index, EventKind::Ignition).tilt_lockout;
    Ok(merged_motor(&parts, ignition).map(|m| StageMotor { tilt_lockout, ..m }))
}
