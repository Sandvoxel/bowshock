//! How the airframe comes apart under recovery: which joints open, in what order, what the resulting sections weigh and
//! measure, which sections are tied together, and what each recovery device hangs from. Derived from the parts on every call
//! (never stored) with a few stored user choices on top, like stage separations (see [`crate::stage`]).
//!
//! # Model
//!
//! * A **joint** is the junction of two consecutive airframe parts (fore, aft). Joints inside one assembly instance are never
//!   offered, and neither is a stage separation (see [`crate::stage`]): the stages part there by staging, and the recovery of
//!   each stage is its own (its sections, joints, devices and cords never reach into another stage). A device belongs to the
//!   stage of the part it is packed in. A joint is **coupled** when an internal coupler runs through it: a coupled joint
//!   holds closed unless the user chooses it.
//! * An **avionics bay** is an airframe part holding a coupler and flight electronics (a mass component whose role
//!   [`MassRole::is_avionics`](crate::MassRole::is_avionics), placed in the part or inside the coupler): a coupler bay, or a
//!   switch band with its coupler. It is pinned to the tubes on both sides, not glued, so it separates from either: the
//!   joints at its ends are never coupled.
//! * A parachute or streamer **opens** one joint when it deploys. Default: when its parent tube touches an avionics bay, the
//!   end of the tube on the bay's side (classic dual deploy: the drogue bay and the main bay both open at the av bay);
//!   otherwise the end of the tube nearest the device (the fore end when the device's middle is in the fore half), the other
//!   end when that one has no neighbour, is coupled or is a stage separation; no joint when both ends are unusable. The user
//!   can pick another joint, or [`JointChoice::Closed`] (it deploys without separating anything).
//! * A joint can also separate with no canopy ([`Rocket::set_joint_separation`]): an ejection charge alone (drogueless dual
//!   deploy).
//! * The airframe cut at every opened joint and every stage separation gives the **sections**: runs of consecutive airframe
//!   parts of one stage, each with its dry mass and the areas a tumbling-body drag needs ([`RecoverySection`]). A section
//!   holds everything mounted on or in its parts wherever it reaches: an avionics bay's coupler comes down with its band, its
//!   shoulders sliding out of the tubes on both sides, so the section's extent runs past its airframe's ends.
//! * An opened joint is **tethered** by default when a shock cord ties it; the user can override per joint. A cord ties the
//!   joint at the avionics-bay end of the tube it is in, when the tube touches an avionics bay and that joint opens;
//!   otherwise the opened joint nearest to it among those that bound its section. A device **hangs** from the section holding
//!   its parent part, or the one the user chose.
//! * The plan lists the **states** of the descent: before any deploy, then one state per distinct trigger, in the order the
//!   events happen, each as the bodies (connected components of sections: a closed joint holds, an opened and tethered one
//!   holds, an opened untethered one lets go) with the devices deployed on each. A body never spans a stage separation: each
//!   stage comes down on its own, so before any deploy there is one body per stage.
//!
//! Devices in a pod body, and the motors, are not part of the plan.
//!
//! # Tumble drag
//!
//! OpenRocket's tumble stepper (`BasicTumbleStepper`, read 2026-11-28) uses `Cd = 0.56` on the body profile area and
//! `Cd = 1.42` on the fin planform area, summed over the sections; the areas here are those quantities, see
//! [`TUMBLE_CD_BODY`] and [`TUMBLE_CD_FIN`]. They are the airframe's alone: a coupler shoulder out of its tube is a narrower
//! cylinder that sits inside the neighbouring tube for as long as the two hang tied together (and the sections of one body
//! are summed), so counting it would add drag where there is none more often than it would add it where there is.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::internal::{DeployEvent, Deployment, InternalKind, InternalPart};
use crate::mass::MassProps;
use crate::rocket::Rocket;
use crate::PartId;

/// Stations closer than this (1 µm) are the same station.
const TOL: f64 = 1e-6;

/// Drag coefficient of a tumbling airframe on its body profile area (OpenRocket's measured value).
pub const TUMBLE_CD_BODY: f64 = 0.56;

/// Drag coefficient of a tumbling airframe on its fin planform area (OpenRocket's measured value).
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

/// A run of consecutive airframe parts of one stage that stays in one piece through the whole descent, with everything mounted
/// on or in those parts: a coupler belongs to the part it is mounted in even where it reaches into a neighbouring section (an
/// avionics bay's coupler slides out of both tubes beside its switch band and comes down with the band).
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
    /// something it holds reaches out of it (an avionics bay's coupler shoulder, which sits inside the next tube until the joint
    /// opens).
    pub extent_fore: f64,
    /// Station of the aft-most point of the section as a separate piece, like [`extent_fore`](Self::extent_fore).
    pub extent_aft: f64,
    /// Dry mass of everything on it and in it (no motors), with CG as a station from the rocket's tip.
    pub mass: MassProps,
    /// Largest outer diameter, m.
    pub max_diameter: f64,
    /// Side-on silhouette of the body: the integral of the diameter along the axis, m^2.
    pub profile_area: f64,
    /// Planform area of the fins on it, every copy, m^2.
    pub fin_area: f64,
}

/// Side-on silhouette of an outline `(z, radius)` from fore to aft: the integral of the diameter along the axis, m^2. The one
/// profile area of the tumble drag, for a section of the plan and for a vehicle without one alike.
pub fn outline_area(points: &[(f64, f64)]) -> f64 {
    points.windows(2).map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1)).sum()
}

/// Drag area `Cd A` of an airframe lying broadside, m^2: [`TUMBLE_CD_BODY`] on its profile area plus [`TUMBLE_CD_FIN`] on its fin
/// planform area. The one formula of [`RecoverySection::tumble_cda`] and of the flight of a vehicle with no descent plan.
pub fn tumble_drag_area(profile_area: f64, fin_area: f64) -> f64 {
    TUMBLE_CD_BODY * profile_area + TUMBLE_CD_FIN * fin_area
}

impl RecoverySection {
    /// Drag area `Cd A` of the section tumbling on its own, m^2: [`TUMBLE_CD_BODY`] on its body profile area plus
    /// [`TUMBLE_CD_FIN`] on its fin planform area (every copy of every fin set on it).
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

/// The order events happen in: early triggers first, altitudes last (a higher one first).
fn order_key(d: Deployment) -> (u8, f64, f64) {
    let (rank, sub) = match d.event {
        DeployEvent::TimeFromLaunch => (0, 0.0),
        DeployEvent::TiltAbove(_) => (1, 0.0),
        DeployEvent::Ejection => (2, 0.0),
        DeployEvent::Apogee => (3, 0.0),
        DeployEvent::SpeedBelow(v) => (4, -v),
        DeployEvent::Altitude(h) => (5, -h),
    };
    (rank, sub, d.delay)
}

fn cmp_deploy(a: Deployment, b: Deployment) -> std::cmp::Ordering {
    let (x, y) = (order_key(a), order_key(b));
    x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then(x.2.total_cmp(&y.2))
}

/// A device as found in the rocket.
pub(crate) struct Found<'a> {
    pub(crate) part: &'a InternalPart,
    kind: DeviceKind,
    deploy: Deployment,
}

impl Rocket {
    /// Every junction of two consecutive airframe parts, fore to aft.
    pub fn recovery_joints(&self) -> Vec<RecoveryJoint> {
        let stations = self.stations();
        let bays = self.avionics_bays();
        let separations: Vec<(PartId, PartId)> = self.stages().iter().filter_map(|s| s.separation.map(|x| x.joint_between)).collect();
        let couplers: Vec<(f64, f64)> =
            self.internals.iter().filter(|p| matches!(p.kind, InternalKind::Coupler { .. })).filter_map(|p| self.part_span(p.id)).collect();
        (1..self.parts.len())
            .map(|j| {
                let (fore, aft, station) = (self.parts[j - 1].id, self.parts[j].id, stations[j]);
                RecoveryJoint {
                    station,
                    between: (fore, aft),
                    coupled: !(bays[j - 1] || bays[j]) && couplers.iter().any(|&(a, b)| a < station - TOL && b > station + TOL),
                    in_assembly: self.instances.iter().any(|i| i.members.values().any(|&m| m == fore) && i.members.values().any(|&m| m == aft)),
                    stage_separation: separations.contains(&(fore, aft)),
                }
            })
            .collect()
    }

    /// By airframe part (index into the parts): whether it is an avionics bay, a part holding a bay coupler ([`Bay`](crate::Bay)) or a coupler and flight electronics
    /// (a mass component whose role [`is_avionics`](crate::MassRole::is_avionics)) placed in the part or inside that coupler.
    pub(crate) fn avionics_bays(&self) -> Vec<bool> {
        let electronics: Vec<&InternalPart> =
            self.internals.iter().filter(|p| matches!(p.kind, InternalKind::MassComponent { role, .. } if role.is_avionics())).collect();
        let mut out = vec![false; self.parts.len()];
        for c in self.internals.iter().filter(|p| matches!(p.kind, InternalKind::Coupler { .. })) {
            let (Some(i), Some((a, b))) = (self.index_of(c.parent), self.part_span(c.id)) else { continue };
            let inside = |m: &InternalPart| {
                self.part_span(m.id).is_some_and(|(x, y)| {
                    let mid = (x + y) / 2.0;
                    mid > a - TOL && mid < b + TOL
                })
            };
            if c.kind.bay().is_some() || electronics.iter().any(|m| m.parent == c.parent || inside(m)) {
                out[i] = true;
            }
        }
        out
    }

    pub(crate) fn devices_found(&self) -> Vec<Found<'_>> {
        self.internals
            .iter()
            .filter_map(|p| {
                let kind = match p.kind {
                    InternalKind::Parachute { .. } => DeviceKind::Parachute,
                    InternalKind::Streamer { .. } => DeviceKind::Streamer,
                    _ => return None,
                };
                self.index_of(p.parent)?;
                let deploy = self.active_deployment(p.id)?;
                Some(Found { part: p, kind, deploy })
            })
            .collect()
    }

    /// The joint (index into `joints`) the default rule gives `device`, with `bays` the avionics bays
    /// ([`avionics_bays`](Self::avionics_bays)).
    pub(crate) fn default_joint(&self, device: &InternalPart, joints: &[RecoveryJoint], bays: &[bool]) -> Option<usize> {
        let p = self.index_of(device.parent)?;
        let (here, there) = (self.part_span(device.id)?, self.part_span(device.parent)?);
        let fore_half = (here.0 + here.1) / 2.0 <= (there.0 + there.1) / 2.0;
        let fore = p.checked_sub(1);
        let aft = (p < joints.len()).then_some(p);
        let order = if fore_half { [fore, aft] } else { [aft, fore] };
        // The end of the tube on an avionics bay's side first: joint `k` lies between parts `k` and `k + 1`.
        let at_bay = |k: &usize| bays[if *k < p { *k } else { *k + 1 }];
        let usable = |k: &usize| joints[*k].eligible() && !joints[*k].coupled;
        order.into_iter().flatten().filter(at_bay).chain(order.into_iter().flatten()).find(usable)
    }

    /// The joint (index into `joints`) device `part` opens, and whether the user chose it (a chosen joint that no longer fits is
    /// ignored, and so is its `chosen` flag).
    pub(crate) fn device_open_index(&self, part: &InternalPart, joints: &[RecoveryJoint], bays: &[bool]) -> (Option<usize>, bool) {
        match self.recovery.opens.get(&part.id) {
            Some(None) => (None, true),
            Some(&Some(aft)) => match self.valid_joint_index(joints, aft) {
                Some(k) => (Some(k), true),
                None => (self.default_joint(part, joints, bays), false),
            },
            None => (self.default_joint(part, joints, bays), false),
        }
    }

    fn valid_joint_index(&self, joints: &[RecoveryJoint], aft: PartId) -> Option<usize> {
        joints.iter().position(|j| j.between.1 == aft && j.eligible())
    }

    /// The recovery of the rocket: see the [module](self) for the rules.
    pub fn recovery_plan(&self) -> RecoveryPlan {
        let joints = self.recovery_joints();
        let bays = self.avionics_bays();
        let found = self.devices_found();
        let choices = &self.recovery;

        // Which joint each device opens.
        let opens: Vec<(Option<usize>, bool)> = found.iter().map(|d| self.device_open_index(d.part, &joints, &bays)).collect();
        let separations: Vec<(usize, DeployEvent)> =
            choices.separations.iter().filter_map(|(&aft, &e)| self.valid_joint_index(&joints, aft).map(|k| (k, e))).collect();

        // The joints that open, with who opens them and when first.
        let mut cuts: BTreeMap<usize, (Vec<usize>, Option<DeployEvent>)> = BTreeMap::new();
        for (i, (k, _)) in opens.iter().enumerate() {
            if let Some(k) = *k {
                cuts.entry(k).or_default().0.push(i);
            }
        }
        for &(k, e) in &separations {
            cuts.entry(k).or_default().1 = Some(e);
        }
        let cut_list: Vec<usize> = cuts.keys().copied().collect();

        // Sections: the airframe cut after part k for every opened joint and every stage separation (joint k lies between parts
        // k and k+1).
        let stations = self.stations();
        let stages = self.stages();
        let stage_at = |i: usize| {
            let mid = (stations[i] + stations[i + 1]) / 2.0;
            stages.iter().find(|s| mid >= s.fore_station - TOL && mid < s.aft_station + TOL).or(stages.first()).map_or(1, |s| s.index)
        };
        let bounds: BTreeSet<usize> = cut_list.iter().copied().chain((0..joints.len()).filter(|&k| joints[k].stage_separation)).collect();
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        let mut start = 0;
        for &k in &bounds {
            ranges.push((start, k));
            start = k + 1;
        }
        ranges.push((start, self.parts.len().saturating_sub(1)));
        let ranges = if self.parts.is_empty() { Vec::new() } else { ranges };
        let section_of_index = |i: usize| ranges.iter().position(|&(a, b)| i >= a && i <= b).unwrap_or(0);
        let core_index = |id: PartId| -> Option<usize> {
            self.index_of(id)
                .or_else(|| self.radial(id).and_then(|r| self.index_of(r.parent)))
                .or_else(|| self.internal(id).and_then(|p| self.index_of(p.parent)))
                .or_else(|| self.pod_of(id).and_then(|r| self.index_of(r.parent)))
        };
        let mut masses: Vec<Vec<MassProps>> = vec![Vec::new(); ranges.len()];
        for (id, m) in self.component_masses() {
            if let Some(i) = core_index(id) {
                masses[section_of_index(i)].push(m);
            }
        }
        if let Some(b) = self.active_configuration().ballast {
            if !ranges.is_empty() {
                let i = (0..self.parts.len()).rev().find(|&i| stations[i] <= b.station + TOL).unwrap_or(0);
                masses[section_of_index(i)].push(MassProps::point(b.mass, b.station));
            }
        }
        // What each section holds besides its airframe, and how far it all reaches: a coupler mounted in a part comes down with
        // it, shoulders and all.
        let mut contents: Vec<Vec<PartId>> = vec![Vec::new(); ranges.len()];
        let mut extents: Vec<(f64, f64)> = ranges.iter().map(|&(a, b)| (stations[a], stations[b + 1])).collect();
        for id in self.ids() {
            let Some(i) = core_index(id) else { continue };
            let s = section_of_index(i);
            if self.index_of(id).is_none() {
                contents[s].push(id);
            }
            if let Some((fore, aft)) = self.part_span(id) {
                extents[s] = (extents[s].0.min(fore), extents[s].1.max(aft));
            }
        }
        let sections: Vec<RecoverySection> = ranges
            .iter()
            .zip(contents)
            .enumerate()
            .map(|(index, (&(a, b), contents))| {
                let parts = &self.parts[a..=b];
                let names: Vec<String> = parts.iter().map(|p| p.display_name()).collect();
                let name = if names.len() == 1 { names[0].clone() } else { format!("{} to {}", names[0], names[names.len() - 1]) };
                let (mut max_d, mut profile) = (0.0f64, 0.0);
                for p in parts {
                    max_d = max_d.max(p.kind.fore_diameter()).max(p.kind.aft_diameter());
                    let pts = p.kind.profile();
                    profile += outline_area(&pts);
                }
                let ids: Vec<PartId> = parts.iter().map(|p| p.id).collect();
                let fin_area = self.radials.iter().filter(|r| ids.contains(&r.parent)).filter_map(|r| r.kind.fin_area().map(|a| a * f64::from(r.count))).sum();
                RecoverySection {
                    index,
                    stage: stage_at(a),
                    anchor: ids[0],
                    parts: ids,
                    contents,
                    name,
                    fore_station: stations[a],
                    aft_station: stations[b + 1],
                    length: stations[b + 1] - stations[a],
                    extent_fore: extents[index].0,
                    extent_aft: extents[index].1,
                    mass: MassProps::combine(masses[index].iter().copied()),
                    max_diameter: max_d,
                    profile_area: profile,
                    fin_area,
                }
            })
            .collect();

        // Tethers: each shock cord ties the opened joint at the avionics-bay end of its tube, else the opened joint nearest to it
        // among those that bound its section.
        let mut cords: BTreeMap<usize, Vec<PartId>> = BTreeMap::new();
        for p in self.internals.iter().filter(|p| matches!(p.kind, InternalKind::ShockCord { .. })) {
            let (Some(i), Some((a, b))) = (self.index_of(p.parent), self.part_span(p.id)) else { continue };
            let s = section_of_index(i);
            let mid = (a + b) / 2.0;
            let nearest = |x: &usize, y: &usize| (joints[*x].station - mid).abs().total_cmp(&(joints[*y].station - mid).abs());
            let ends = [i.checked_sub(1), (i + 1 < self.parts.len()).then_some(i)];
            let at_bay = ends.into_iter().flatten().filter(|&k| cuts.contains_key(&k) && bays[if k < i { k } else { k + 1 }]).min_by(nearest);
            let bounding = cut_list.iter().copied().filter(|&k| section_of_index(k) == s || section_of_index(k + 1) == s);
            if let Some(k) = at_bay.or_else(|| bounding.min_by(nearest)) {
                cords.entry(k).or_default().push(p.id);
            }
        }

        let devices: Vec<RecoveryDevice> = found
            .iter()
            .zip(&opens)
            .map(|(d, &(k, chosen))| {
                let own = section_of_index(self.index_of(d.part.parent).unwrap_or(0));
                let override_section = choices.hangs_from.get(&d.part.id).and_then(|&a| self.index_of(a)).map(section_of_index);
                let cda = match d.part.kind {
                    InternalKind::Parachute { diameter, cd, .. } => cd * std::f64::consts::FRAC_PI_4 * diameter * diameter,
                    InternalKind::Streamer { length, width, cd, .. } => cd * length * width,
                    _ => 0.0,
                };
                RecoveryDevice {
                    id: d.part.id,
                    kind: d.kind,
                    name: d.part.display_name(),
                    parent: d.part.parent,
                    deploy: d.deploy,
                    cda,
                    opens: k.map(|k| joints[k]),
                    opens_chosen: chosen,
                    hangs_from: override_section.unwrap_or(own),
                    hang_chosen: override_section.is_some(),
                }
            })
            .collect();

        let opened: Vec<OpenedJoint> = cut_list
            .iter()
            .map(|&k| {
                let (by, sep) = &cuts[&k];
                let triggers = by.iter().map(|&d| found[d].deploy).chain(sep.map(|e| Deployment { event: e, delay: 0.0 }));
                let trigger = triggers.min_by(|&a, &b| cmp_deploy(a, b)).unwrap_or_default();
                let cord_ids = cords.get(&k).cloned().unwrap_or_default();
                let stored = choices.tethered.get(&joints[k].between.1).copied();
                OpenedJoint {
                    joint: joints[k],
                    opened_by: by.iter().map(|&d| found[d].part.id).collect(),
                    separation: *sep,
                    trigger,
                    tethered: stored.unwrap_or(!cord_ids.is_empty()),
                    tether_chosen: stored.is_some(),
                    cords: cord_ids,
                    fore_section: section_of_index(k),
                    aft_section: section_of_index(k + 1),
                }
            })
            .collect();

        let mut plan = RecoveryPlan { devices, joints: opened, sections, states: Vec::new() };
        plan.states = self.recovery_states(&plan, &opens, &separations, &cut_list);
        plan
    }

    /// Every stage whole, then the state after each distinct trigger.
    fn recovery_states(
        &self,
        plan: &RecoveryPlan,
        opens: &[(Option<usize>, bool)],
        separations: &[(usize, DeployEvent)],
        cut_list: &[usize],
    ) -> Vec<RecoveryState> {
        // Triggers: (when, device or none, joint index into plan.joints).
        let joint_slot = |k: usize| cut_list.iter().position(|&c| c == k);
        let mut triggers: Vec<(Deployment, Option<PartId>, Option<usize>)> = plan
            .devices
            .iter()
            .zip(opens)
            .map(|(d, (k, _))| (d.deploy, Some(d.id), k.and_then(joint_slot)))
            .chain(separations.iter().map(|&(k, e)| (Deployment { event: e, delay: 0.0 }, None, joint_slot(k))))
            .collect();
        triggers.sort_by(|a, b| cmp_deploy(a.0, b.0));

        let bodies = |open: &BTreeSet<usize>, deployed: &[PartId]| -> Vec<RecoveryBody> {
            let n = plan.sections.len();
            let mut root: Vec<usize> = (0..n).collect();
            fn find(root: &mut [usize], mut i: usize) -> usize {
                while root[i] != i {
                    root[i] = root[root[i]];
                    i = root[i];
                }
                i
            }
            // A stage separation ties nothing: the stages come down apart.
            for (i, j) in plan.joints.iter().enumerate() {
                if !open.contains(&i) || j.tethered {
                    let (a, b) = (find(&mut root, j.fore_section), find(&mut root, j.aft_section));
                    root[b] = a;
                }
            }
            let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
            for s in 0..n {
                let r = find(&mut root, s);
                match groups.iter_mut().find(|g| g.0 == r) {
                    Some(g) => g.1.push(s),
                    None => groups.push((r, vec![s])),
                }
            }
            groups
                .into_iter()
                .map(|(_, sections)| RecoveryBody {
                    devices: deployed.iter().copied().filter(|d| plan.device(*d).is_some_and(|d| sections.contains(&d.hangs_from))).collect(),
                    mass: sections.iter().map(|&s| plan.sections[s].mass.mass).sum(),
                    sections,
                })
                .collect()
        };

        let mut states = vec![RecoveryState { trigger: None, deployed: Vec::new(), opened: Vec::new(), bodies: bodies(&BTreeSet::new(), &[]) }];
        let (mut open, mut deployed): (BTreeSet<usize>, Vec<PartId>) = (BTreeSet::new(), Vec::new());
        let mut i = 0;
        while i < triggers.len() {
            let when = triggers[i].0;
            let (mut now, mut opened) = (Vec::new(), Vec::new());
            while i < triggers.len() && cmp_deploy(triggers[i].0, when).is_eq() {
                if let Some(d) = triggers[i].1 {
                    now.push(d);
                }
                if let Some(j) = triggers[i].2 {
                    if open.insert(j) {
                        opened.push(j);
                    }
                }
                i += 1;
            }
            deployed.extend(&now);
            states.push(RecoveryState { trigger: Some(when), deployed: now, opened, bodies: bodies(&open, &deployed) });
        }
        states
    }

    /// What is wrong with the recovery plan; empty for a sound one. A rocket with no devices and no separations has none (a
    /// missing device is the health list's business).
    pub fn recovery_issues(&self) -> Vec<RecoveryIssue> {
        let plan = self.recovery_plan();
        let mut out = Vec::new();
        for d in &plan.devices {
            match d.opens {
                None if !d.opens_chosen => out.push(RecoveryIssue::NoJoint { device: d.id }),
                Some(j) => {
                    let own = plan.section_of(d.parent);
                    let at_end = plan.joint_by_aft(j.between.1).is_some_and(|o| own == Some(o.fore_section) || own == Some(o.aft_section));
                    if !at_end {
                        out.push(RecoveryIssue::NotAtJoint { device: d.id, joint: j.between });
                    }
                }
                None => {}
            }
        }
        // A piece with no canopy is loose only when its stage comes apart: a stage that comes down whole tumbles by design.
        let last = plan.last_state();
        let stage = |b: &RecoveryBody| plan.sections[b.sections[0]].stage;
        for b in last.bodies.iter().filter(|b| b.devices.is_empty()) {
            if last.bodies.iter().filter(|o| stage(o) == stage(b)).count() > 1 {
                out.push(RecoveryIssue::FreeFall { part: plan.sections[b.sections[0]].anchor });
            }
        }
        out
    }

    /// What the user chose `device` to open.
    pub fn device_joint_choice(&self, device: PartId) -> JointChoice {
        match self.recovery.opens.get(&device) {
            None => JointChoice::Auto,
            Some(None) => JointChoice::Closed,
            Some(&Some(aft)) if self.valid_joint_index(&self.recovery_joints(), aft).is_some() => JointChoice::Joint(aft),
            Some(_) => JointChoice::Auto,
        }
    }

    /// The joint the default rule gives parachute or streamer `device`, whatever the user chose; `None` when there is none (or
    /// `device` is not one).
    pub fn device_default_joint(&self, device: PartId) -> Option<RecoveryJoint> {
        let joints = self.recovery_joints();
        let found = self.devices_found().into_iter().find(|d| d.part.id == device)?;
        self.default_joint(found.part, &joints, &self.avionics_bays()).map(|k| joints[k])
    }

    /// Chooses the joint parachute or streamer `device` opens. Choosing the joint the default rule finds stores nothing, like
    /// [`Rocket::set_separation_joint`]. Returns whether anything changed; a part that is no device, or a joint that does not
    /// exist (or is inside an assembly), changes nothing.
    pub fn set_device_joint(&mut self, device: PartId, choice: JointChoice) -> bool {
        let joints = self.recovery_joints();
        let Some(found) = self.devices_found().into_iter().find(|d| d.part.id == device) else { return false };
        let default = self.default_joint(found.part, &joints, &self.avionics_bays());
        let wanted = match choice {
            JointChoice::Auto => None,
            JointChoice::Closed => Some(None),
            JointChoice::Joint(aft) => match self.valid_joint_index(&joints, aft) {
                Some(k) if Some(k) == default => None,
                Some(_) => Some(Some(aft)),
                None => return false,
            },
        };
        store(&mut self.recovery.opens, device, wanted)
    }

    /// Whether the sections an opened joint separates stay tied: `Some` stores the choice, `None` returns to the default (a
    /// cord next to it). `aft` is the airframe part just aft of the joint, which must be one the plan opens. Returns whether
    /// anything changed.
    pub fn set_joint_tethered(&mut self, aft: PartId, tethered: Option<bool>) -> bool {
        let plan = self.recovery_plan();
        let Some(j) = plan.joint_by_aft(aft) else { return false };
        let derived = !j.cords.is_empty();
        store(&mut self.recovery.tethered, aft, tethered.filter(|&t| t != derived))
    }

    /// Chooses the section device `device` hangs from by naming any airframe part in it; `None` returns to the section its
    /// parent is in. Returns whether anything changed.
    pub fn set_device_hangs_from(&mut self, device: PartId, anchor: Option<PartId>) -> bool {
        let Some(found) = self.devices_found().into_iter().find(|d| d.part.id == device) else { return false };
        let wanted = match anchor {
            None => None,
            Some(a) if self.index_of(a).is_none() => return false,
            Some(a) => {
                let plan = self.recovery_plan();
                (plan.section_of(a) != plan.section_of(found.part.parent)).then_some(a)
            }
        };
        store(&mut self.recovery.hangs_from, device, wanted)
    }

    /// Makes the joint just fore of airframe part `aft` separate at `event` with no canopy (an ejection charge alone), or not
    /// (`None`). The joint must exist and not be inside an assembly; a coupled joint is allowed (the user said so). Returns
    /// whether anything changed.
    pub fn set_joint_separation(&mut self, aft: PartId, event: Option<DeployEvent>) -> bool {
        if event.is_some() && self.valid_joint_index(&self.recovery_joints(), aft).is_none() {
            return false;
        }
        store(&mut self.recovery.separations, aft, event)
    }

    /// The event the joint just fore of `aft` separates at with no canopy, if the user set one.
    pub fn joint_separation(&self, aft: PartId) -> Option<DeployEvent> {
        self.recovery.separations.get(&aft).copied().filter(|_| self.valid_joint_index(&self.recovery_joints(), aft).is_some())
    }

    /// Drops the recovery choices of parts that are gone (a removed device or joint part). Choices that merely do not fit
    /// right now are kept and ignored.
    pub(crate) fn prune_recovery(&mut self) {
        if self.recovery.is_empty() {
            return;
        }
        let axial: BTreeSet<PartId> = self.parts.iter().map(|p| p.id).collect();
        let devices: BTreeSet<PartId> =
            self.internals.iter().filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })).map(|p| p.id).collect();
        let c = &mut self.recovery;
        c.opens.retain(|d, aft| devices.contains(d) && aft.is_none_or(|a| axial.contains(&a)));
        c.hangs_from.retain(|d, a| devices.contains(d) && axial.contains(a));
        c.tethered.retain(|a, _| axial.contains(a));
        c.separations.retain(|a, _| axial.contains(a));
        c.vents.retain(|id, _| axial.contains(id) || self.internals.iter().any(|p| p.id == *id && matches!(p.kind, InternalKind::Coupler { .. })));
    }
}

/// Sets or clears `key`; whether the map changed.
fn store<V: PartialEq>(map: &mut BTreeMap<PartId, V>, key: PartId, value: Option<V>) -> bool {
    match value {
        Some(v) if map.get(&key) == Some(&v) => false,
        Some(v) => {
            map.insert(key, v);
            true
        }
        None => map.remove(&key).is_some(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{NoseShape, PartKind};
    use crate::internal::MassRole;

    fn chute(deploy: Deployment) -> InternalKind {
        InternalKind::Parachute {
            diameter: 0.6,
            cd: 0.8,
            line_count: 6,
            line_length: 0.6,
            line_material: crate::MaterialId::BRAIDED_NYLON_3MM,
            packed_length: 0.1,
            packed_diameter: None,
            deploy,
        }
    }

    fn cord() -> InternalKind {
        InternalKind::ShockCord { length: 2.0, packed_length: 0.05 }
    }

    fn at(event: DeployEvent) -> Deployment {
        Deployment { event, delay: 0.0 }
    }

    /// Nose, upper tube (0.5), mid tube (0.5), booster (0.5): joints nose|upper 0.3, upper|mid 0.8, mid|booster 1.3.
    fn stack() -> (Rocket, [PartId; 4]) {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let mid = r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let booster = r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        (r, [nose, upper, mid, booster])
    }

    /// A switch band (25 mm) at `index` with an av-bay coupler running 0.1375 m into each tube beside it, and a flight computer
    /// in it unless `electronics` is `None` (the role of the mass instead).
    fn band(r: &mut Rocket, index: usize, electronics: Option<MassRole>) -> PartId {
        let band = r.insert(index, PartKind::BodyTube { length: 0.025, diameter: 0.0762 }).unwrap();
        let cp = r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
        r.move_internal(cp, band, -0.1375).unwrap();
        if let Some(role) = electronics {
            r.attach_internal(band, 0.0, InternalKind::MassComponent { mass: 0.2, length: 0.02, diameter: Some(0.03), role }).unwrap();
        }
        band
    }

    fn mount() -> InternalKind {
        InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }
    }

    /// Nose (0.3) | main bay (0.5: main at its fore end, cord) | switch band av bay | drogue bay (0.6: drogue at its fore end,
    /// cord, motor mount): the classic dual deploy around an avionics bay.
    fn av_bay_stack(electronics: Option<MassRole>) -> (Rocket, [PartId; 4], [PartId; 2]) {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let main_bay = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let av = band(&mut r, 2, electronics);
        let drogue_bay = r.insert(3, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let main = r.attach_internal(main_bay, 0.05, chute(at(DeployEvent::Altitude(200.0)))).unwrap();
        r.attach_internal(main_bay, 0.3, cord()).unwrap();
        let drogue = r.attach_internal(drogue_bay, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        r.attach_internal(drogue_bay, 0.2, cord()).unwrap();
        r.attach_internal(drogue_bay, 0.4, mount()).unwrap();
        (r, [nose, main_bay, av, drogue_bay], [main, drogue])
    }

    #[test]
    fn an_avionics_bay_separates_on_both_sides() {
        let (mut r, [nose, main_bay, av, drogue_bay], [main, drogue]) = av_bay_stack(Some(MassRole::Altimeter));
        // The coupler runs through both joints of the band, but the band is pinned there, not glued.
        let joints = r.recovery_joints();
        assert!(joints.iter().all(|j| !j.coupled && j.eligible()), "{joints:?}");
        let plan = r.recovery_plan();
        // The main is at the fore end of its bay, yet comes out at the av bay; the drogue at the av bay too. The nose stays on.
        assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (main_bay, av));
        assert_eq!(plan.device(drogue).unwrap().opens.unwrap().between, (av, drogue_bay));
        assert!(!plan.device(main).unwrap().opens_chosen);
        let parts: Vec<Vec<PartId>> = plan.sections.iter().map(|s| s.parts.clone()).collect();
        assert_eq!(parts, vec![vec![nose, main_bay], vec![av], vec![drogue_bay]]);
        assert!(plan.sections.iter().all(|s| s.stage == 1));
        // Each bay's cord ties the joint its canopy came out of.
        assert!(plan.joints.iter().all(|j| j.tethered && j.cords.len() == 1));
        assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
        assert_eq!(plan.last_state().bodies.len(), 1);
        // The user's choice still wins: the main out of the nose joint.
        assert!(r.set_device_joint(main, JointChoice::Joint(main_bay)));
        assert_eq!(r.recovery_plan().device(main).unwrap().opens.unwrap().between, (nose, main_bay));
        assert!(r.set_device_joint(main, JointChoice::Joint(av)), "choosing the default joint clears the choice");
        assert!(!r.set_device_joint(main, JointChoice::Joint(av)));
        assert_eq!(r.device_joint_choice(main), JointChoice::Auto);
    }

    /// The coupler of `band` (the first one mounted in it).
    fn coupler_of(r: &Rocket, band: PartId) -> PartId {
        r.internals().iter().find(|p| p.parent == band && matches!(p.kind, InternalKind::Coupler { .. })).unwrap().id
    }

    #[test]
    fn an_avionics_bay_comes_down_with_its_coupler() {
        let (r, [_, _, av, _], [main, drogue]) = av_bay_stack(Some(MassRole::Altimeter));
        let plan = r.recovery_plan();
        let coupler = coupler_of(&r, av);
        let bay = &plan.sections[1];
        assert!(bay.owns(coupler) && bay.contents.contains(&coupler));
        assert_eq!(plan.section_owning(coupler), Some(1), "the coupler goes with the band, not the tubes it reaches into");
        assert_eq!((plan.section_owning(main), plan.section_owning(drogue)), (Some(0), Some(2)));
        // Its airframe is the 25 mm band at 0.8; its coupler reaches 0.1375 m into each tube, and the bay as a piece spans both
        // shoulders.
        assert!((bay.fore_station - 0.8).abs() < 1e-9 && (bay.aft_station - 0.825).abs() < 1e-9 && (bay.length - 0.025).abs() < 1e-9);
        assert!((bay.extent_fore - 0.6625).abs() < 1e-9 && (bay.extent_aft - 0.9625).abs() < 1e-9, "{} to {}", bay.extent_fore, bay.extent_aft);
        // The tubes either side hold nothing that reaches past their ends.
        for s in [&plan.sections[0], &plan.sections[2]] {
            assert!((s.extent_fore - s.fore_station).abs() < 1e-9 && (s.extent_aft - s.aft_station).abs() < 1e-9, "{}", s.name);
        }
        // Every part comes down with exactly one section, and the masses still add up to the rocket's.
        for id in r.ids() {
            assert_eq!(plan.sections.iter().filter(|s| s.owns(id)).count(), 1, "part {id}");
        }
        let total: f64 = plan.sections.iter().map(|s| s.mass.mass).sum();
        assert!((total - r.dry_mass().mass).abs() < 1e-9);
    }

    #[test]
    fn a_coupler_without_electronics_stays_glued() {
        for electronics in [None, Some(MassRole::Payload), Some(MassRole::Generic)] {
            let (r, [nose, main_bay, ..], [main, drogue]) = av_bay_stack(electronics);
            assert!(r.recovery_joints()[1].coupled && r.recovery_joints()[2].coupled);
            let plan = r.recovery_plan();
            assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (nose, main_bay), "{electronics:?}");
            // The drogue's tube is glued to the band and has nothing behind it.
            assert_eq!(plan.device(drogue).unwrap().opens, None);
            assert!(r.recovery_issues().contains(&RecoveryIssue::NoJoint { device: drogue }));
        }
        // A battery or a tracker is flight electronics as much as the flight computer.
        for role in [MassRole::Battery, MassRole::Tracker] {
            let (r, [_, main_bay, av, _], [main, _]) = av_bay_stack(Some(role));
            assert_eq!(r.recovery_plan().device(main).unwrap().opens.unwrap().between, (main_bay, av));
        }
    }

    /// A two-stage rocket laid out like a classic high-power one. Sustainer: nose | fore (drogue in its aft half, cord) | band
    /// (av bay) | aft (main at altitude, cord, motor). Booster: band (av bay, its coupler reaching into the sustainer) |
    /// extension (main at apogee, cord, a plain coupler glued into the next tube) | aft (motor).
    fn two_stage() -> (Rocket, [PartId; 7], [PartId; 3]) {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let fore = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let band1 = band(&mut r, 2, Some(MassRole::Altimeter));
        let aft = r.insert(3, PartKind::BodyTube { length: 0.8, diameter: 0.0762 }).unwrap();
        let band2 = band(&mut r, 4, Some(MassRole::Altimeter));
        let ext = r.insert(5, PartKind::BodyTube { length: 0.4, diameter: 0.0762 }).unwrap();
        let aft2 = r.insert(6, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let drogue = r.attach_internal(fore, 0.4, chute(at(DeployEvent::Apogee))).unwrap();
        r.attach_internal(fore, 0.5, cord()).unwrap();
        let main = r.attach_internal(aft, 0.2, chute(at(DeployEvent::Altitude(300.0)))).unwrap();
        r.attach_internal(aft, 0.1, cord()).unwrap();
        r.attach_internal(aft, 0.6, mount()).unwrap();
        let booster_main = r.attach_internal(ext, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        r.attach_internal(ext, 0.2, cord()).unwrap();
        let glued = r.attach_internal(ext, 0.3, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        r.move_internal(glued, ext, 0.3).unwrap();
        r.attach_internal(aft2, 0.4, mount()).unwrap();
        (r, [nose, fore, band1, aft, band2, ext, aft2], [drogue, main, booster_main])
    }

    #[test]
    fn every_stage_has_its_own_plan() {
        let (mut r, [nose, fore, band1, aft, band2, ext, aft2], [drogue, main, booster_main]) = two_stage();
        assert_eq!(r.stages()[0].separation.unwrap().joint_between, (aft, band2));
        let joints = r.recovery_joints();
        let sep = joints.iter().find(|j| j.between == (aft, band2)).unwrap();
        assert!(sep.stage_separation && !sep.eligible(), "the stage separation is no recovery joint");
        assert!(joints.iter().find(|j| j.between == (ext, aft2)).unwrap().coupled, "a plain coupler stays glued");

        let plan = r.recovery_plan();
        let sections: Vec<(usize, Vec<PartId>)> = plan.sections.iter().map(|s| (s.stage, s.parts.clone())).collect();
        assert_eq!(sections, vec![(2, vec![nose, fore]), (2, vec![band1]), (2, vec![aft]), (1, vec![band2]), (1, vec![ext, aft2])]);
        let opens = |d: PartId| plan.device(d).unwrap().opens.unwrap().between;
        assert_eq!((opens(drogue), opens(main), opens(booster_main)), ((fore, band1), (band1, aft), (band2, ext)));
        // Each cord ties the joint at the av-bay end of its own tube.
        let cords: Vec<usize> = plan.joints.iter().map(|j| j.cords.len()).collect();
        assert_eq!(cords, vec![1, 1, 1]);
        for (j, tube) in plan.joints.iter().zip([fore, aft, ext]) {
            assert_eq!(r.internal(j.cords[0]).unwrap().parent, tube);
            assert!(j.tethered);
            assert_eq!(j.aft_section, j.fore_section + 1);
            assert_eq!(plan.sections[j.fore_section].stage, plan.sections[j.aft_section].stage);
        }
        assert_eq!((plan.joints[2].fore_section, plan.joints[2].aft_section), (3, 4), "the booster's joint skips the stage cut");
        // The booster's av-bay coupler reaches up into the sustainer's aft tube and leaves with the booster.
        let booster_coupler = coupler_of(&r, band2);
        assert_eq!(plan.section_owning(booster_coupler), Some(3));
        assert!((plan.sections[3].extent_fore - (plan.sections[3].fore_station - 0.1375)).abs() < 1e-9);
        assert!((plan.sections[2].extent_aft - plan.sections[2].aft_station).abs() < 1e-9, "the sustainer's aft tube is empty there");
        assert_eq!(plan.section_owning(coupler_of(&r, band1)), Some(1));
        assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
        // One body per stage before anything deploys, and after everything.
        assert_eq!(plan.states[0].bodies.len(), 2);
        assert_eq!(plan.last_state().bodies.iter().map(|b| b.sections.clone()).collect::<Vec<_>>(), vec![vec![0, 1, 2], vec![3, 4]]);
        let total: f64 = plan.sections.iter().map(|s| s.mass.mass).sum();
        assert!((total - r.dry_mass().mass).abs() < 1e-9);
        // Nothing can be put on the stage separation.
        assert!(!r.set_joint_separation(band2, Some(DeployEvent::Apogee)));
        assert!(!r.set_device_joint(main, JointChoice::Joint(band2)));

        // A booster with no canopy of its own comes down whole, tumbling: no issue. The sustainer's av bay cut loose from both
        // bays comes down on its own.
        r.remove_internal(booster_main);
        assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
        assert!(r.set_joint_tethered(band1, Some(false)) && r.set_joint_tethered(aft, Some(false)));
        assert_eq!(r.recovery_issues(), vec![RecoveryIssue::FreeFall { part: band1 }]);
    }

    #[test]
    fn single_deploy_separates_the_nose_at_apogee() {
        let (mut r, [nose, upper, ..]) = stack();
        let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        r.attach_internal(upper, 0.2, cord()).unwrap();
        let plan = r.recovery_plan();
        assert_eq!(plan.sections.len(), 2);
        assert_eq!(plan.sections[0].parts, vec![nose]);
        let d = plan.device(c).unwrap();
        assert_eq!(d.opens.unwrap().between.0, nose, "the fore end of the tube");
        assert!(!d.opens_chosen && d.hangs_from == 1);
        assert!(plan.joints[0].tethered && plan.joints[0].cords.len() == 1);
        assert_eq!(plan.states.len(), 2);
        assert!(plan.sections.iter().all(|s| s.extent_fore == s.fore_station && s.extent_aft == s.aft_station), "nothing sticks out");
        assert!(plan.sections.iter().all(|s| s.contents.iter().all(|&id| r.internal(id).is_some_and(|p| s.parts.contains(&p.parent)))));
        assert_eq!(plan.states[0].bodies.len(), 1);
        let after = &plan.states[1];
        assert_eq!(after.bodies.len(), 1, "tethered: one body");
        assert_eq!(after.bodies[0].devices, vec![c]);
        assert!(r.recovery_issues().is_empty());
        assert!(plan.sections[0].profile_area > 0.0 && plan.sections[1].length > 1.0);
        let total: f64 = plan.sections.iter().map(|s| s.mass.mass).sum();
        assert!((total - r.dry_mass().mass).abs() < 1e-9);
    }

    #[test]
    fn a_section_tumbles_on_its_profile_and_its_fins() {
        let (mut r, [nose, upper, ..]) = stack();
        r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        // Three fins on the upper tube: planform (root + tip) / 2 x span each.
        r.attach_radial(upper, 0.3, 0.0, 3, crate::RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.08, sweep: 0.06, thickness: 0.003 })
            .unwrap();
        let plan = r.recovery_plan();
        let (nose_s, tube) = (&plan.sections[0], &plan.sections[1]);
        assert_eq!(nose_s.parts, vec![nose]);
        assert_eq!(nose_s.fin_area, 0.0);
        let fin = 3.0 * 0.5 * (0.12 + 0.05) * 0.08;
        assert!((tube.fin_area - fin).abs() < 1e-12, "{} vs {fin}", tube.fin_area);
        // The tube's profile is its diameter times its length (three tubes of 0.5 m and 76.2 mm here).
        let profile = 0.0762 * 1.5;
        assert!((tube.profile_area - profile).abs() < 1e-9, "{}", tube.profile_area);
        assert!((tube.tumble_cda() - (0.56 * profile + 1.42 * fin)).abs() < 1e-9);
        assert!(nose_s.tumble_cda() > 0.0 && nose_s.tumble_cda() < tube.tumble_cda());
        assert!((tube.frontal_area() - std::f64::consts::FRAC_PI_4 * 0.0762 * 0.0762).abs() < 1e-12);
    }

    #[test]
    fn untethered_pieces_part_and_the_loose_one_is_flagged() {
        let (mut r, [nose, upper, ..]) = stack();
        let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        let plan = r.recovery_plan();
        assert!(!plan.joints[0].tethered);
        assert_eq!(plan.last_state().bodies.len(), 2);
        assert_eq!(r.recovery_issues(), vec![RecoveryIssue::FreeFall { part: nose }]);
        assert!(r.set_joint_tethered(upper, Some(true)));
        assert!(r.recovery_issues().is_empty());
        assert_eq!(r.recovery_plan().last_state().bodies.len(), 1);
        assert!(r.set_joint_tethered(upper, None));
        assert!(!r.set_joint_tethered(upper, None));
        assert!(r.recovery_plan().device(c).is_some());
    }

    #[test]
    fn dual_deploy_runs_through_the_events_in_order() {
        let (mut r, [nose, upper, mid, booster]) = stack();
        // Drogue in the mid tube's aft end (opens upper|mid? no: nearest end is the aft joint mid|booster).
        let drogue = r.attach_internal(mid, 0.4, chute(at(DeployEvent::Apogee))).unwrap();
        let main = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Altitude(200.0)))).unwrap();
        r.attach_internal(mid, 0.05, cord()).unwrap();
        r.attach_internal(booster, 0.2, cord()).unwrap();
        r.attach_internal(upper, 0.3, cord()).unwrap();
        let plan = r.recovery_plan();
        assert_eq!(plan.device(drogue).unwrap().opens.unwrap().between, (mid, booster));
        assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (nose, upper));
        assert_eq!(plan.sections.len(), 3);
        assert_eq!(plan.states.len(), 3);
        let apogee = &plan.states[1];
        assert_eq!(apogee.trigger, Some(at(DeployEvent::Apogee)));
        assert_eq!(apogee.deployed, vec![drogue]);
        // The cords: the nose joint is tied by the upper tube's cord; mid|booster by the mid and booster cords.
        assert!(plan.joints.iter().all(|j| j.tethered));
        assert_eq!(plan.states[1].bodies.len(), 1, "everything tethered at apogee");
        let last = plan.last_state();
        assert_eq!(last.bodies.len(), 1);
        assert_eq!(last.bodies[0].devices, vec![drogue, main], "one body, two canopies");

        // Untether the nose: it falls on its own main... the main hangs from the upper section, so the nose is loose.
        assert!(r.set_joint_tethered(upper, Some(false)));
        let plan = r.recovery_plan();
        let last = plan.last_state();
        assert_eq!(last.bodies.len(), 2);
        assert_eq!(last.bodies[0].sections, vec![0]);
        assert!(last.bodies[0].devices.is_empty());
        assert_eq!(last.bodies[1].devices, vec![drogue, main]);
        // Hang the main from the nose instead: the nose has its own main.
        assert!(r.set_device_hangs_from(main, Some(nose)));
        assert!(!r.set_device_hangs_from(main, Some(nose)));
        let plan = r.recovery_plan();
        assert_eq!(plan.last_state().bodies[0].devices, vec![main]);
        assert_eq!(plan.last_state().bodies[1].devices, vec![drogue]);
        assert!(plan.device(main).unwrap().hang_chosen);
        assert!(r.set_device_hangs_from(main, None));
    }

    #[test]
    fn coupled_joints_hold_closed_unless_chosen() {
        let (mut r, [nose, upper, ..]) = stack();
        let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        // A coupler through the nose joint (shoulder-style coupler in the upper tube's fore end).
        let cp = r.attach_internal(upper, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        r.move_internal(cp, upper, -0.05).unwrap();
        assert!(r.recovery_joints()[0].coupled);
        let plan = r.recovery_plan();
        // The fore joint is coupled: the default goes to the aft end.
        assert_eq!(plan.device(c).unwrap().opens.unwrap().between.0, upper);
        // The user can still choose it.
        assert!(r.set_device_joint(c, JointChoice::Joint(upper)));
        assert_eq!(r.recovery_plan().device(c).unwrap().opens.unwrap().between, (nose, upper));
        assert!(r.recovery_plan().device(c).unwrap().opens_chosen);
    }

    #[test]
    fn both_ends_coupled_opens_nothing_and_is_an_issue() {
        let (mut r, [_, upper, mid, _]) = stack();
        let c = r.attach_internal(upper, 0.2, chute(at(DeployEvent::Apogee))).unwrap();
        for (tube, off) in [(upper, -0.05), (mid, -0.05)] {
            let cp = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
            r.move_internal(cp, tube, off).unwrap();
        }
        assert_eq!(r.recovery_plan().device(c).unwrap().opens, None);
        assert_eq!(r.recovery_issues(), vec![RecoveryIssue::NoJoint { device: c }]);
        // "None" is a choice, not an error.
        assert!(r.set_device_joint(c, JointChoice::Closed));
        assert!(r.recovery_issues().is_empty());
        assert_eq!(r.device_joint_choice(c), JointChoice::Closed);
        assert!(r.set_device_joint(c, JointChoice::Auto));
        assert_eq!(r.device_joint_choice(c), JointChoice::Auto);
    }

    #[test]
    fn a_separation_with_no_canopy_is_a_drogueless_apogee() {
        let (mut r, [nose, upper, mid, booster]) = stack();
        let main = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Altitude(150.0)))).unwrap();
        r.attach_internal(mid, 0.1, cord()).unwrap();
        r.attach_internal(upper, 0.3, cord()).unwrap();
        assert!(r.set_joint_separation(mid, Some(DeployEvent::Apogee)), "the upper|mid joint separates at apogee");
        assert!(!r.set_joint_separation(mid, Some(DeployEvent::Apogee)));
        assert!(!r.set_joint_separation(nose, Some(DeployEvent::Apogee)), "no joint fore of the nose");
        let plan = r.recovery_plan();
        assert_eq!(plan.sections.len(), 3);
        assert_eq!(plan.states.len(), 3);
        assert_eq!(plan.states[1].trigger, Some(at(DeployEvent::Apogee)));
        assert!(plan.states[1].deployed.is_empty());
        assert_eq!(plan.states[1].opened.len(), 1);
        let sep = plan.joint_by_aft(mid).unwrap();
        assert_eq!(sep.separation, Some(DeployEvent::Apogee));
        assert!(sep.opened_by.is_empty());
        assert_eq!(plan.states[2].deployed, vec![main]);
        let _ = booster;
        // Upper|mid has a cord (mid's, nearest the nose-side joint? mid has joints upper|mid only): tethered.
        assert!(sep.tethered);
        assert_eq!(plan.states[1].bodies.len(), 1, "drogueless and tied: one tumbling body");
        assert_eq!(r.joint_separation(mid), Some(DeployEvent::Apogee));
        assert!(r.set_joint_separation(mid, None));
        assert_eq!(r.recovery_plan().sections.len(), 2);
    }

    #[test]
    fn events_sort_by_kind_then_by_delay_and_ties_keep_part_order() {
        let (mut r, [_, upper, mid, booster]) = stack();
        let a = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Altitude(100.0)))).unwrap();
        let b = r.attach_internal(mid, 0.05, chute(at(DeployEvent::Altitude(300.0)))).unwrap();
        let c = r.attach_internal(booster, 0.05, chute(at(DeployEvent::Ejection))).unwrap();
        let d = r.attach_internal(booster, 0.3, chute(Deployment { event: DeployEvent::Ejection, delay: 0.0 })).unwrap();
        let plan = r.recovery_plan();
        let order: Vec<Vec<PartId>> = plan.states.iter().skip(1).map(|s| s.deployed.clone()).collect();
        assert_eq!(order, vec![vec![c, d], vec![b], vec![a]]);
    }

    #[test]
    fn choices_save_load_and_old_documents_are_unchanged() {
        let (mut r, [_, upper, mid, _]) = stack();
        let plain = r.clone();
        assert!(!crate::format::cbor_text(&plain).contains("hangs_from"));
        assert_eq!(Rocket::from_bytes(&plain.to_bytes()).unwrap().to_bytes(), plain.to_bytes());
        let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        assert!(r.set_device_joint(c, JointChoice::Joint(mid)));
        assert!(r.set_device_hangs_from(c, Some(mid)));
        assert!(r.set_joint_tethered(mid, Some(true)));
        assert!(r.set_joint_separation(upper, Some(DeployEvent::Ejection)));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.recovery_plan(), r.recovery_plan());
        assert_eq!(back.device_joint_choice(c), JointChoice::Joint(mid));
    }

    #[test]
    fn choices_for_removed_parts_go_and_stale_ones_are_ignored() {
        let (mut r, [_, upper, mid, _]) = stack();
        let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        assert!(r.set_device_joint(c, JointChoice::Joint(mid)));
        assert!(r.set_joint_separation(upper, Some(DeployEvent::Apogee)));
        let kept = r.clone();
        r.remove(mid);
        assert_eq!(r.device_joint_choice(c), JointChoice::Auto, "ignored: the joint is gone");
        assert!(!r.recovery.opens.contains_key(&c) || r.recovery.opens[&c] != Some(mid));
        r.remove_internal(c);
        assert!(r.recovery.opens.is_empty() && r.recovery.hangs_from.is_empty());
        assert!(r.recovery.separations.contains_key(&upper));
        assert!(!kept.recovery.is_empty());
        // Not a device, not a joint.
        let (mut r, [nose, upper, ..]) = stack();
        assert!(!r.set_device_joint(upper, JointChoice::Closed));
        let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        assert!(!r.set_device_joint(c, JointChoice::Joint(nose)), "nothing fore of the nose");
        assert!(!r.set_device_joint(c, JointChoice::Joint(999)));
        assert!(!r.set_device_hangs_from(c, Some(999)));
    }

    #[test]
    fn a_device_in_the_nose_opens_the_nose_joint_and_a_buried_one_is_flagged() {
        let (mut r, [nose, upper, mid, booster]) = stack();
        let c = r.attach_internal(nose, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
        assert_eq!(r.recovery_plan().device(c).unwrap().opens.unwrap().between, (nose, upper));
        // The booster joint, with the nose in the same section: the chute can come out of the aft end.
        assert!(r.set_device_joint(c, JointChoice::Joint(booster)));
        assert!(r.recovery_issues().iter().all(|i| !matches!(i, RecoveryIssue::NotAtJoint { .. })));
        // Cut the airframe either side of the upper tube and put a chute in it that opens the booster joint: it is buried.
        let d = r.attach_internal(upper, 0.1, chute(at(DeployEvent::Apogee))).unwrap();
        assert!(r.set_device_joint(d, JointChoice::Joint(booster)));
        assert!(r.set_joint_separation(upper, Some(DeployEvent::Apogee)));
        assert!(r.set_joint_separation(mid, Some(DeployEvent::Apogee)));
        assert!(r.recovery_issues().iter().any(|i| matches!(i, RecoveryIssue::NotAtJoint { device, .. } if *device == d)));
    }

    #[test]
    fn a_motor_mount_reaching_out_of_its_tube_still_comes_down_with_it() {
        let (mut r, [_, _, av, drogue_bay], _) = av_bay_stack(Some(MassRole::Altimeter));
        let mount_id = r.internals_of(drogue_bay).find(|p| p.kind.is_motor_mount()).unwrap().id;
        let tube = r.part_span(drogue_bay).unwrap();
        // Run up 0.1 m out of the front of the drogue bay, into the av bay beside it, then 40 mm out of the back instead.
        r.move_internal(mount_id, drogue_bay, -0.1).unwrap();
        let plan = r.recovery_plan();
        let section = plan.section_owning(mount_id).unwrap();
        assert_eq!(Some(section), plan.section_of(drogue_bay), "it comes down with the tube it is mounted in");
        assert_ne!(Some(section), plan.section_of(av));
        assert!((plan.sections[section].extent_fore - (tube.0 - 0.1)).abs() < 1e-9);
        r.move_internal(mount_id, drogue_bay, 0.6 - 0.2 + 0.04).unwrap();
        let plan = r.recovery_plan();
        assert_eq!(plan.section_owning(mount_id), plan.section_of(drogue_bay));
        assert!((plan.sections[section].extent_aft - (tube.1 + 0.04)).abs() < 1e-9);
    }
}
