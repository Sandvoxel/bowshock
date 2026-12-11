//! Recovery plan: which joints open, the sections that result, what each device hangs from, and the states of the descent.
//! Derived from the parts on every call; only a few user choices are stored ([`RecoveryChoices`]).

mod choices;
mod plan;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::internal::{DeployEvent, Deployment};
use crate::mass::MassProps;
use crate::rocket::Rocket;
use crate::PartId;

/// Drag coefficient of a tumbling airframe on its body profile area (empirical).
pub const TUMBLE_CD_BODY: f64 = 0.56;

/// Drag coefficient of a tumbling airframe on its fin planform area (empirical).
pub const TUMBLE_CD_FIN: f64 = 1.42;

/// The user's recovery choices, stored with the document. Every map is keyed by what it belongs to; entries that no longer
/// fit are ignored (and dropped when their part is removed), like the stage separation choices.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecoveryChoices {
    /// By device: the joint it opens, as the airframe part just aft of it; `None` opens no joint.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) opens: BTreeMap<PartId, Option<PartId>>,
    /// By joint (the part just aft of it): whether the sections it separates stay tied.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) tethered: BTreeMap<PartId, bool>,
    /// By device: an airframe part of the section the device hangs from.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) hangs_from: BTreeMap<PartId, PartId>,
    /// By joint (the part just aft of it): it separates at this event with no canopy.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) separations: BTreeMap<PartId, DeployEvent>,
    /// By airframe part or coupler: its vent holes (see [`crate::vent`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) vents: BTreeMap<PartId, crate::vent::Vent>,
}

impl RecoveryChoices {
    pub(crate) fn is_empty(&self) -> bool {
        self.opens.is_empty() && self.tethered.is_empty() && self.hangs_from.is_empty() && self.separations.is_empty() && self.vents.is_empty()
    }
}

/// What the user chose a device to open (see [`Rocket::set_device_joint`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JointChoice {
    /// The joint the default rule finds.
    Auto,
    /// This joint, named by the airframe part just aft of it.
    Joint(PartId),
    /// None: the device deploys without separating anything.
    Closed,
}

/// A junction of two consecutive airframe parts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecoveryJoint {
    /// Station of the joint, from the rocket's tip.
    pub station: f64,
    /// The airframe parts either side of it, fore then aft. The aft part names the joint in stored choices.
    pub between: (PartId, PartId),
    /// An internal coupler runs through it and glues it, so it holds closed unless chosen. The ends of an avionics bay are
    /// pinned, not glued: never coupled.
    pub coupled: bool,
    /// Both parts are members of one assembly instance: the joint is never offered.
    pub in_assembly: bool,
    /// It is a stage separation: the stages part there by staging, so it is no recovery joint.
    pub stage_separation: bool,
}

impl RecoveryJoint {
    /// Whether a device or a separation can be put on this joint: not inside an assembly, not a stage separation.
    pub fn eligible(&self) -> bool {
        !self.in_assembly && !self.stage_separation
    }
}

/// Which sort of recovery device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    /// A parachute.
    Parachute,
    /// A streamer.
    Streamer,
}

/// A parachute or streamer in the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryDevice {
    /// The part.
    pub id: PartId,
    /// Which sort.
    pub kind: DeviceKind,
    /// Its display name.
    pub name: String,
    /// The airframe part it is packed in.
    pub parent: PartId,
    /// When it deploys (the active configuration's, see [`Rocket::active_deployment`]).
    pub deploy: Deployment,
    /// Drag coefficient times reference area, m^2 (a canopy's on its flat area, a streamer's on length times width).
    pub cda: f64,
    /// The joint it opens when it deploys; `None` when it opens none.
    pub opens: Option<RecoveryJoint>,
    /// The user chose [`opens`](Self::opens) (a joint, or none) rather than the default rule.
    pub opens_chosen: bool,
    /// Index into [`RecoveryPlan::sections`] of the section it hangs from.
    pub hangs_from: usize,
    /// The user chose [`hangs_from`](Self::hangs_from).
    pub hang_chosen: bool,
}

/// A joint that opens during the descent.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenedJoint {
    /// The joint.
    pub joint: RecoveryJoint,
    /// The devices that open it, in part order.
    pub opened_by: Vec<PartId>,
    /// It separates at this event with no canopy (a stored separation, see [`Rocket::set_joint_separation`]).
    pub separation: Option<DeployEvent>,
    /// The first trigger that opens it: the earliest of its devices' deployments and its own separation.
    pub trigger: Deployment,
    /// The shock cords that tie it.
    pub cords: Vec<PartId>,
    /// The sections it separates stay tied (the cords, or the user's choice).
    pub tethered: bool,
    /// The user chose [`tethered`](Self::tethered).
    pub tether_chosen: bool,
    /// Index of the section fore of it.
    pub fore_section: usize,
    /// Index of the section aft of it (`fore_section + 1`).
    pub aft_section: usize,
}

/// Consecutive airframe parts of one stage that stay in one piece through the descent, with everything mounted on or in them
/// (a bay's coupler comes down with its band even where it reaches into the next tube).
#[derive(Clone, Debug, PartialEq)]
pub struct RecoverySection {
    /// Position in [`RecoveryPlan::sections`]: fore to aft.
    pub index: usize,
    /// The stage it belongs to ([`Stage::index`](crate::Stage::index), from 1): that of its first part.
    pub stage: usize,
    /// The airframe parts, fore to aft.
    pub parts: Vec<PartId>,
    /// Every radial, internal and pod part on or in [`parts`](Self::parts), in [`Rocket::ids`] order: what comes down with the
    /// section.
    pub contents: Vec<PartId>,
    /// The first part: names the section in stored choices.
    pub anchor: PartId,
    /// Display name: the part's, or "first to last".
    pub name: String,
    /// Station of the fore end of its airframe: the joint it parts at.
    pub fore_station: f64,
    /// Station of the aft end of its airframe.
    pub aft_station: f64,
    /// Length of its airframe, m.
    pub length: f64,
    /// Station of the fore-most point of the section as a separate piece: its airframe's fore end, or further fore where
    /// something it holds reaches out of it (a bay's coupler shoulder).
    pub extent_fore: f64,
    /// Station of the aft-most point of the section as a separate piece, like [`extent_fore`](Self::extent_fore).
    pub extent_aft: f64,
    /// Dry mass of everything on it and in it (no motors), with CG as a station from the rocket's tip.
    pub mass: MassProps,
    /// Largest outer diameter, m.
    pub max_diameter: f64,
    /// Side-on silhouette of the airframe alone (a coupler shoulder out of its tube is not counted): the integral of the diameter
    /// along the axis, m^2.
    pub profile_area: f64,
    /// Planform area of the fins on it, every copy, m^2.
    pub fin_area: f64,
}

/// Side-on silhouette of an outline `(z, radius)` from fore to aft: the integral of the diameter along the axis, m^2. The one
/// profile area of the tumble drag, for a section of the plan and for a vehicle without one alike.
pub fn outline_area(points: &[(f64, f64)]) -> f64 {
    points.windows(2).map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1)).sum()
}

/// Drag area `Cd A` of an airframe lying broadside, m^2: [`TUMBLE_CD_BODY`] on its profile area plus `TUMBLE_CD_FIN` on its fin
/// planform area. The one formula of [`RecoverySection::tumble_cda`] and of the flight of a vehicle with no descent plan.
pub fn tumble_drag_area(profile_area: f64, fin_area: f64) -> f64 {
    TUMBLE_CD_BODY * profile_area + TUMBLE_CD_FIN * fin_area
}

impl RecoverySection {
    /// Drag area `Cd A` of the section tumbling on its own, m^2: [`TUMBLE_CD_BODY`] on its body profile area plus
    /// `TUMBLE_CD_FIN` on its fin planform area (every copy of every fin set on it).
    pub fn tumble_cda(&self) -> f64 {
        tumble_drag_area(self.profile_area, self.fin_area)
    }

    /// Area of its widest cross-section seen end-on, m^2: what it presents to the air hanging in line under a canopy.
    pub fn frontal_area(&self) -> f64 {
        std::f64::consts::FRAC_PI_4 * self.max_diameter * self.max_diameter
    }

    /// Whether part `id` comes down with this section: one of its airframe parts or of its [`contents`](Self::contents).
    pub fn owns(&self, id: PartId) -> bool {
        self.parts.contains(&id) || self.contents.contains(&id)
    }
}

/// One piece of the rocket at some moment: sections held together.
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryBody {
    /// Indices into [`RecoveryPlan::sections`], fore to aft.
    pub sections: Vec<usize>,
    /// The devices that have deployed and hang from one of the sections, in deploy order.
    pub devices: Vec<PartId>,
    /// Dry mass of the sections, kg.
    pub mass: f64,
}

/// The rocket at one moment of the recovery.
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryState {
    /// What brought it about: `None` for the rocket before any deployment (every stage whole).
    pub trigger: Option<Deployment>,
    /// The devices that deploy at this trigger, and the separations (by joint index into [`RecoveryPlan::joints`]).
    pub deployed: Vec<PartId>,
    /// The joints that opened at this trigger, indices into [`RecoveryPlan::joints`].
    pub opened: Vec<usize>,
    /// The pieces, fore-most first.
    pub bodies: Vec<RecoveryBody>,
}

/// A problem with the recovery plan.
#[derive(Clone, Debug, PartialEq)]
pub enum RecoveryIssue {
    /// A device has no joint to open (a single tube, or both ends of its tube coupled): it cannot come out. Choose a joint, or
    /// "none" if it releases some other way.
    NoJoint {
        /// The device.
        device: PartId,
    },
    /// A device opens a joint that is not at the ends of the section it is packed in.
    NotAtJoint {
        /// The device.
        device: PartId,
        /// The joint it opens.
        joint: (PartId, PartId),
    },
    /// A piece comes down with no canopy and no cord to one that has.
    FreeFall {
        /// The first airframe part of the piece's first section.
        part: PartId,
    },
}

impl RecoveryIssue {
    /// The part a click on the issue selects.
    pub fn part(&self) -> PartId {
        match *self {
            RecoveryIssue::NoJoint { device } | RecoveryIssue::NotAtJoint { device, .. } => device,
            RecoveryIssue::FreeFall { part } => part,
        }
    }

    /// A one-line description, naming the parts.
    pub fn describe(&self, rocket: &Rocket) -> String {
        let name = |id: PartId| rocket.part_label(id).unwrap_or_else(|| "part".to_string());
        match *self {
            RecoveryIssue::NoJoint { device } => format!("{} has no joint to open: it cannot come out", name(device)),
            RecoveryIssue::NotAtJoint { device, joint } => {
                format!("{} opens the joint between {} and {}, which is not at the end of its bay", name(device), name(joint.0), name(joint.1))
            }
            RecoveryIssue::FreeFall { part } => format!("{} comes down loose: no canopy, no cord to one", name(part)),
        }
    }
}

/// Everything the recovery of a rocket works out to.
#[derive(Clone, Debug, PartialEq)]
pub struct RecoveryPlan {
    /// Every parachute and streamer, in part order.
    pub devices: Vec<RecoveryDevice>,
    /// The joints that open, fore to aft. Each lies between two consecutive sections of one stage.
    pub joints: Vec<OpenedJoint>,
    /// The sections, fore to aft: one more than there are opened joints and stage separations together. Every stage has its
    /// own (see [`RecoverySection::stage`]).
    pub sections: Vec<RecoverySection>,
    /// The states: before any deployment first, then one per distinct trigger, in the order they happen.
    pub states: Vec<RecoveryState>,
}

impl RecoveryPlan {
    /// The section holding airframe part `part`.
    pub fn section_of(&self, part: PartId) -> Option<usize> {
        self.sections.iter().position(|s| s.parts.contains(&part))
    }

    /// The section part `id` comes down with: the one holding it if it is an airframe part, else the one holding the airframe
    /// part it is on or in ([`RecoverySection::owns`]).
    pub fn section_owning(&self, id: PartId) -> Option<usize> {
        self.sections.iter().position(|s| s.owns(id))
    }

    /// The opened joint named by the airframe part just aft of it.
    pub fn joint_by_aft(&self, aft: PartId) -> Option<&OpenedJoint> {
        self.joints.iter().find(|j| j.joint.between.1 == aft)
    }

    /// The device `id`.
    pub fn device(&self, id: PartId) -> Option<&RecoveryDevice> {
        self.devices.iter().find(|d| d.id == id)
    }

    /// The state after the last trigger.
    pub fn last_state(&self) -> &RecoveryState {
        self.states.last().expect("a plan always has the whole-rocket state")
    }
}
