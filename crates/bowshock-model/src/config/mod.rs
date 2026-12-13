//! Motor configurations: what goes in each motor mount and how the flight is timed, on a shared airframe. Motors are stored
//! as references; thrust curves and masses come from the motor database.

mod ops;
#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::internal::Deployment;
use crate::{MotorCluster, PartId};

/// Stable identifier of a [`Configuration`] within a [`Rocket`](crate::Rocket).
pub type ConfigId = u64;

/// A motor in the motor database: its id when it was picked from the database, and its name (what an imported document or a
/// database without that id falls back to).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MotorRef {
    /// Designation, e.g. `"H128W"`.
    pub designation: String,
    /// Manufacturer, e.g. `"Aerotech"`.
    pub manufacturer: String,
    /// The motor database's id of the exact curve (`tc:<ThrustCurve motorId>`, or `eng:<hash>` for a curve from a file); empty
    /// when only the name is known. Two curves with the same designation differ here.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
}

impl MotorRef {
    /// A reference to `designation` by `manufacturer`, without an id.
    pub fn new(designation: impl Into<String>, manufacturer: impl Into<String>) -> MotorRef {
        MotorRef { designation: designation.into(), manufacturer: manufacturer.into(), id: String::new() }
    }

    /// This reference naming the exact curve `id` (see [`MotorRef::id`]).
    pub fn with_id(self, id: impl Into<String>) -> MotorRef {
        MotorRef { id: id.into(), ..self }
    }
}

/// What a staging event waits for.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum StageTrigger {
    /// The burnout of the stage the event belongs to (a separation), or of the stage below it (an ignition).
    Burnout,
    /// The separation of the stage below (an ignition only).
    Separation,
    /// Launch: the event's delay is the time from launch.
    TimeFromLaunch,
    /// The rocket climbing through this altitude above the launch site, metres, on the way up.
    Altitude(f64),
}

impl StageTrigger {
    /// Whether the trigger can be used for an event of `kind`: a separation cannot wait for itself.
    pub fn valid_for(self, kind: EventKind) -> bool {
        !(self == StageTrigger::Separation && kind == EventKind::Separation)
    }
}

/// Which staging event of a stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    /// The stage separates from the one above it.
    Separation,
    /// The stage's motor ignites.
    Ignition,
}

/// A timed staging event of one stage: a trigger and a delay after it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StageEvent {
    /// The stage (`Stage::index`, from 1, the aft-most first to fire); a separation is the stage's separation from the one above.
    pub stage: usize,
    /// Which event.
    pub kind: EventKind,
    /// What it waits for.
    pub trigger: StageTrigger,
    /// Seconds after the trigger.
    pub delay: f64,
    /// An ignition's tilt lockout (radians from vertical): the motor does not light if the rocket leans more than this when the
    /// ignition comes. `None` lights whatever the attitude. Ignored for separations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt_lockout: Option<f64>,
}

impl StageEvent {
    /// What an event does when the configuration does not say: a stage separates at its burnout; the first stage lights at
    /// launch and every upper stage when the stage below separates.
    pub fn default_of(stage: usize, kind: EventKind) -> StageEvent {
        let trigger = match (kind, stage) {
            (EventKind::Separation, _) => StageTrigger::Burnout,
            (EventKind::Ignition, 0 | 1) => StageTrigger::TimeFromLaunch,
            (EventKind::Ignition, _) => StageTrigger::Separation,
        };
        StageEvent { stage, kind, trigger, delay: 0.0, tilt_lockout: None }
    }
}

/// Ballast a configuration adds to rebalance for its motor: a point mass at a station.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ballast {
    /// Mass in kg.
    pub mass: f64,
    /// Station from the rocket's tip, metres.
    pub station: f64,
}

/// The deployment of one recovery device in one configuration, which replaces the part's own.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecoveryTiming {
    /// The parachute or streamer.
    pub part: PartId,
    /// When it deploys in this configuration.
    pub deploy: Deployment,
}

/// What goes in one motor mount in one configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotorSlot {
    /// The inner tube (an [`InternalKind::InnerTube`](crate::InternalKind::InnerTube) with `motor_mount`).
    pub mount: PartId,
    /// The motor in it; `None` leaves the mount empty.
    pub motor: Option<MotorRef>,
    /// Ejection charge delay in seconds after burnout; `f64::INFINITY` is a plugged motor (no ejection charge).
    #[serde(with = "plugged_delay")]
    pub delay: f64,
    /// The delay the motor was supplied with, s, for an adjustable-delay motor drilled shorter; what was drilled off is
    /// [`drilled`](Self::drilled), `shipped - delay`. `None` when not recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shipped: Option<f64>,
}

impl MotorSlot {
    /// An empty slot on `mount` with no delay.
    pub fn empty(mount: PartId) -> MotorSlot {
        MotorSlot { mount, motor: None, delay: 0.0, shipped: None }
    }

    /// Whether the ejection charge is blocked.
    pub fn is_plugged(&self) -> bool {
        self.delay.is_infinite()
    }

    /// Seconds drilled off the supplied delay (`shipped - delay`); `None` without a recorded supplied delay, for a plugged
    /// motor and when the delay is not shorter than the supplied one.
    pub fn drilled(&self) -> Option<f64> {
        let shipped = self.shipped.filter(|s| s.is_finite())?;
        (self.delay.is_finite() && self.delay < shipped - 1e-9).then_some(shipped - self.delay)
    }

    /// The motor as fitted, see [`fitted_motor_label`]; `None` for an empty slot.
    pub fn fitted_label(&self) -> Option<String> {
        Some(fitted_motor_label(&self.motor.as_ref()?.designation, self.delay))
    }
}

/// A named choice of motors and timing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Configuration {
    /// Unique, stable id.
    pub id: ConfigId,
    /// Name; empty means "named after the motors" (see [`display_name`](Self::display_name)).
    pub name: String,
    /// One entry per motor mount that has been given a motor or timing.
    pub motors: Vec<MotorSlot>,
    /// Staging events that differ from the defaults ([`StageEvent::default_of`]), keyed by stage and kind.
    #[serde(default)]
    pub events: Vec<StageEvent>,
    /// Recovery devices whose deployment differs from the part's own in this configuration.
    #[serde(default)]
    pub recovery: Vec<RecoveryTiming>,
    /// Ballast this configuration carries, if any.
    #[serde(default)]
    pub ballast: Option<Ballast>,
}

impl Configuration {
    /// An empty configuration.
    pub fn new(id: ConfigId, name: impl Into<String>) -> Configuration {
        Configuration { id, name: name.into(), motors: Vec::new(), events: Vec::new(), recovery: Vec::new(), ballast: None }
    }

    /// The slot for `mount`.
    pub fn slot(&self, mount: PartId) -> Option<&MotorSlot> {
        self.motors.iter().find(|s| s.mount == mount)
    }

    /// The name, or when empty the designations of the motors joined by ` → ` in slot order (use
    /// [`Rocket::configuration_name`](crate::Rocket::configuration_name) for firing order), or `"No motor"`.
    pub fn display_name(&self) -> String {
        if !self.name.is_empty() {
            return self.name.clone();
        }
        let motors: Vec<String> = self.motors.iter().filter_map(MotorSlot::fitted_label).collect();
        if motors.is_empty() {
            "No motor".to_string()
        } else {
            motors.join(" → ")
        }
    }

    /// The staging event `kind` of `stage` as this configuration has it (the default when it says nothing).
    pub fn event(&self, stage: usize, kind: EventKind) -> StageEvent {
        self.events.iter().find(|e| e.stage == stage && e.kind == kind).copied().unwrap_or_else(|| StageEvent::default_of(stage, kind))
    }

    /// The deployment this configuration gives recovery device `part`, if it overrides the part's own (see
    /// [`Rocket::deployment`](crate::Rocket::deployment)).
    pub fn deployment(&self, part: PartId) -> Option<Deployment> {
        self.recovery.iter().find(|r| r.part == part).map(|r| r.deploy)
    }
}

/// A motor mount of the rocket and where its motor sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotorMount {
    /// The inner tube's id.
    pub id: PartId,
    /// The axial part it is in.
    pub parent: PartId,
    /// Station of the tube's fore end, from the rocket's tip.
    pub fore_station: f64,
    /// Station of the tube's aft end.
    pub aft_station: f64,
    /// How far the motor's aft end sticks out behind the tube (negative: recessed).
    pub overhang: f64,
    /// Station of the motor's aft end: `aft_station + overhang`.
    pub motor_aft_station: f64,
    /// Bore of the tube: the largest motor diameter that fits.
    pub inner_diameter: f64,
    /// Length of the tube.
    pub length: f64,
    /// How much of the bore's fore end the hardware of a cup over the mount takes up ([`Rocket::mount_blocked`](crate::Rocket::mount_blocked)).
    pub blocked: f64,
    /// Clear length ahead of the tube's fore end a motor can stick out into ([`Rocket::mount_ahead`](crate::Rocket::mount_ahead)).
    pub ahead: f64,
    /// The pod set the mount is in; `None` for the core. A pod's mount holds one motor per pod copy, flying with the stage of
    /// the core part the pod stands on (strap-on boosters).
    pub pod: Option<PartId>,
    /// How many copies of the mount there are: the copies of its pod, 1 for the core. See [`motors`](Self::motors) for the motors.
    pub copies: u8,
    /// Outer diameter of the tube: the cluster's tubes are this wide.
    pub outer_diameter: f64,
    /// The cluster the tube is one of (see [`MotorCluster`](crate::MotorCluster)); `None` for a lone tube.
    pub cluster: Option<MotorCluster>,
}

impl MotorMount {
    /// The longest motor the mount takes: its tube, what the motor sticks out behind it and the clear space ahead of the tube, less
    /// the room a cup's hardware takes (a capped mount has nothing ahead).
    pub fn room(&self) -> f64 {
        self.length + self.overhang + self.ahead - self.blocked
    }

    /// Motors in each copy of the mount: the cluster's tubes, 1 for a lone tube.
    pub fn tubes(&self) -> u32 {
        self.cluster.map_or(1, |c| u32::from(c.count))
    }

    /// How many motors the mount stands for: its tubes times the copies of its pod (1 for the core), each holding the slot's motor.
    pub fn motors(&self) -> u32 {
        self.tubes() * u32::from(self.copies.max(1))
    }

    /// `label` (see [`fitted_motor_label`]) as the mount holds it: `3× H128W` for a cluster of three, else `label` itself.
    pub fn labelled(&self, label: &str) -> String {
        match self.tubes() {
            1 => label.to_string(),
            n => format!("{n}\u{00D7} {label}"),
        }
    }

    /// Mean squared distance of the cluster's motors from the mount's axis, m^2 (0 for a lone tube): the parallel-axis term.
    pub fn spread_squared(&self) -> f64 {
        self.cluster.map_or(0.0, |c| c.mean_radius_squared(self.outer_diameter))
    }

    /// The radius of the circle about the mount's axis that holds all its tubes, m: the tube's radius for a lone tube.
    pub fn reach(&self) -> f64 {
        self.cluster.map_or(self.outer_diameter / 2.0, |c| c.reach(self.outer_diameter))
    }
}

/// Why a configuration change was refused.
#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// No configuration has this id.
    NoSuchConfig,
    /// The part is not a motor mount.
    NotAMotorMount,
    /// The last configuration cannot be removed.
    LastConfiguration,
    /// The trigger cannot be used for that event.
    InvalidTrigger,
    /// The part is not a parachute or streamer.
    NotARecoveryDevice,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConfigError::NoSuchConfig => "no such configuration",
            ConfigError::NotAMotorMount => "the part is not a motor mount",
            ConfigError::LastConfiguration => "the last configuration cannot be removed",
            ConfigError::InvalidTrigger => "that trigger cannot be used for this event",
            ConfigError::NotARecoveryDevice => "the part is not a recovery device",
        })
    }
}

impl std::error::Error for ConfigError {}

/// Serde for a delay where infinity (a plugged motor) is `null` in JSON, which cannot hold non-finite numbers.
mod plugged_delay {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(delay: &f64, s: S) -> Result<S::Ok, S::Error> {
        if delay.is_finite() {
            s.serialize_f64(*delay)
        } else {
            s.serialize_none()
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::INFINITY))
    }
}

/// A motor named as fitted: its designation, `-`, the delay it fires at (whole seconds, else one decimal) or `-P` when plugged
/// (infinite delay), `H128W-14`, `H128W-6.5`, `H128W-P`.
pub fn fitted_motor_label(designation: &str, delay: f64) -> String {
    if delay.is_infinite() {
        format!("{designation}-P")
    } else if (delay - delay.round()).abs() < 0.05 {
        format!("{designation}-{:.0}", delay)
    } else {
        format!("{designation}-{delay:.1}")
    }
}
