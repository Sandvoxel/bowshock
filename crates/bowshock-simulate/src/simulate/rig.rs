//! The recovery rig of the 3D replay: where every piece of the airframe, every canopy and every shock cord is at a moment of a
//! recorded flight, worked out kinematically from the recorded trajectories (positions, velocity, `recovery_cd_area`, thrust,
//! events) and the document's recovery plan ([`Rocket::recovery_plan`]) and stages ([`Rocket::stages`]). It never changes
//! the flight: it only stages it.
//!
//! # Pieces
//!
//! * **Sections** are the runs of airframe the rig moves as one. A rocket with recovery devices uses the plan's sections, which
//!   never cross a stage separation, and its joints; the simulation flies those ([`bowshock_sim::from_model::descent`]). A
//!   staged rocket without devices (or with a stage whose separation the model cannot place) has its stages as sections. Any
//!   other rocket is one section.
//! * A **joint** between sections `i` and `i + 1` opens when a device that opens it deploys (an [`EventKind::Deploy`] named
//!   after the device's display name; a joint that separates with no canopy deploys a device named `Separation`, as the
//!   simulation names it), or, a stage separation, at the [`EventKind::Separation`] of its stage.
//! * The **groups** are the runs of sections still tied together (a closed or a tethered joint ties them). The group holding
//!   the motor section of the aft-most stage still on the stack flies the main trajectory; every other group flies the branch
//!   the simulation recorded for it: the group holding a dropped stage's motor section the [`BranchKind::Stage`] branch of
//!   its stage, a released body (from the stack or from a dropped stage) the [`BranchKind::Body`] branch named as the
//!   simulation names it (its sections, then the canopies that hang from them: `Nose cone + Main`); a group that splits off a
//!   branch with no branch of its own keeps flying its parent's (the simulation hands the heaviest piece on that way).
//! * Within a group, **blocks** are the runs of sections joined by closed joints; blocks are tied by shock cords.
//!
//! # Layout
//!
//! A group of one block with no canopy is rigid: the trajectory's attitude, with its reference station (the recorded CG, or
//! the group's own dry CG on a released body) at the trajectory's position. Any other group hangs in a chain along `up`, the
//! direction against the velocity (leaning to `+z` when slow): the largest deployed canopy on top, its confluence on the cord
//! it came out on, [`TIE`] of the cord from the section it hangs from, so the two sides hang from it one above the other (at
//! the section's end when no cord ties that joint), each section hanging below its cord end, the others swaying as a damped
//! pendulum about the confluence across `up`. Every other canopy trails from its own tie on its cord (or its section's end).
//! The group's dry centre of mass sits on the trajectory's position. Each change (a joint opening, a canopy coming out)
//! blends from the previous layout over [`BLEND`] seconds with an ease-out, which pays the cords out.
//! Everything is drawn `scale` times life size about those reference points, like the exaggerated mesh.
//!
//! # Landing
//!
//! Past the end of its trajectory (its landing, or its last sample) a group eases over [`SETTLE`] seconds from how it hung at
//! touchdown to rest on the ground: each block lying flat along the last horizontal drift, fore to aft a cord's length apart,
//! its axis as high as the section reaches (radius plus fin span), the cords on the ground and the canopies lying beside
//! their attachments, deflating over [`DEFLATE`] seconds. At any time a block, canopy or cord that would dip under the ground
//! is lifted onto it. The ground is the rig's [`Ground`]: the site's terrain (the one the replay draws), or flat at the pad's
//! level.

use std::sync::Arc;

use bowshock_model::{InternalKind, Rocket};
use bowshock_sim::terrain::Terrain;
use bowshock_sim::{BranchKind, Event, EventKind, FlightResult, Sample};
use glam::{DQuat, DVec3};

use super::replay::sample_at;

/// Stations closer than this (m) are the same station.
const TOL: f64 = 1e-6;
/// Time (s) a change of the rig takes to blend from the previous layout: the cords pay out over it.
const BLEND: f64 = 0.5;
/// How long (s) an ejection puff stays.
const PUFF_LIFE: f64 = 1.5;
/// A puff's radius at the event and at the end of its life, in rocket diameters.
const PUFF_RADIUS: (f64, f64) = (1.0, 4.0);
/// Amplitude of the sway under a canopy (rad, about 22 degrees).
const SWAY_AMPLITUDE: f64 = 0.384;
/// Time constant of the sway's damping (s).
const SWAY_TAU: f64 = 3.0;
/// Shortest pendulum the sway uses (m), so a short rig does not buzz.
const SWAY_MIN_LENGTH: f64 = 0.5;
/// Standard gravity (m/s^2), for the sway's period.
const G: f64 = 9.80665;
/// Speed (m/s) added along `+z` to the reversed velocity to find `up`: a slow rig hangs upright.
const UP_BIAS: f64 = 3.0;
/// Angle (rad, 20 degrees) between the vertical and each leg of a cord hung by a point along it, and a section hung beside
/// another.
const LEG_ANGLE: f64 = 0.349;
/// Angle (rad, 30 degrees) a canopy that is not carrying the rig leans away from `up`.
const TRAIL_ANGLE: f64 = 0.524;
/// Share of a tethered joint's cord between a canopy that comes out at that joint and the section it hangs from: flyers tie
/// the canopy near that section (on a quick link at its bulkhead, or a short way down the cord), not at the cord's middle, so
/// the two sides hang a good part of the cord apart, one above the other, and do not swing into each other. A quarter of the
/// cord: the sides hang half the cord apart.
pub(super) const TIE: f64 = 0.25;
/// Inflated mouth radius of a parachute as a share of its flat diameter.
const INFLATED_RADIUS: f64 = 0.35;
/// Mouth radius of a canopy just out of the bag, as a share of its inflated radius.
const BAG_RADIUS: f64 = 0.15;
/// Sag of a taut cord at its middle, as a share of its span.
const TAUT_SAG: f64 = 0.02;
/// Segments of each leg of a cord's polyline.
const CORD_SEGMENTS: usize = 8;
/// Flame radius as a share of the rocket's diameter.
const FLAME_RADIUS: f64 = 0.3;
/// Diameter (m) assumed for a rocket with no airframe, for puffs and the flame.
const FALLBACK_DIAMETER: f64 = 0.05;
/// Time (s) a group takes to come to rest on the ground after its trajectory ends.
const SETTLE: f64 = 0.6;
/// Time (s) a landed canopy takes to deflate.
const DEFLATE: f64 = 1.5;
/// How far (in shroud-line lengths) a landed canopy's confluence lies beside its attachment.
const LANDED_LINES: f64 = 0.25;

/// The ground a rig comes down on and keeps clear of: a site's terrain, or flat ground at the pad's level (`None`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ground(pub Option<Arc<Terrain>>);

impl Ground {
    /// The ground's height (m) above the pad at `x` metres east and `y` north of it.
    pub fn at(&self, x: f64, y: f64) -> f64 {
        self.0.as_ref().map_or(0.0, |t| t.height(x, y))
    }

    /// Its identity: the terrain's, 0 for flat ground.
    pub fn id(&self) -> u64 {
        self.0.as_ref().map_or(0, |t| t.id())
    }

    /// Whether it is flat ground at the pad's level.
    pub fn is_flat(&self) -> bool {
        self.0.is_none()
    }
}

/// The recovery rig of a rocket: its sections, the joints between them, the devices that open them and the canopies, as
/// [`pose`] needs them (see the [module](self)), and the ground it comes down on.
#[derive(Debug, Clone, PartialEq)]
pub struct Rig {
    /// Fore to aft.
    pub(super) sections: Vec<Section>,
    /// `joints[i]` lies between `sections[i]` and `sections[i + 1]`.
    pub(super) joints: Vec<Joint>,
    /// What can deploy, in the simulation's order of the recovery list.
    devices: Vec<Device>,
    /// The devices with drag, in the same order.
    pub(super) canopies: Vec<Canopy>,
    /// By stage (firing order, 0 the aft-most): the section holding its motor mount. The one of the aft-most stage still on
    /// the stack stays on the main trajectory (see [`main_section`](Self::main_section)).
    motor_sections: Vec<usize>,
    /// Length of the rocket (m).
    length: f64,
    /// Largest diameter of the rocket (m).
    diameter: f64,
    /// The ground it lands on (flat until the replay gives it the site's terrain).
    pub ground: Ground,
}

/// A run of airframe the rig moves as one.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Section {
    /// Display name (the plan's, or the stage's).
    name: String,
    /// The stage it belongs to (firing order, 0 the aft-most).
    pub(super) stage: usize,
    /// Station of the fore end (m from the nose tip): the airframe's end, the joint it parts at.
    pub(super) fore: f64,
    /// Station of the aft end of its airframe.
    pub(super) aft: f64,
    /// Its airframe parts, first and last (indices along the stack, `(1, 0)` for none): what its body draws, each with everything
    /// mounted on and in it.
    pub(super) parts: (usize, usize),
    /// Stations of its fore-most and aft-most points as a separate piece: its airframe's ends, or beyond them where something it
    /// holds reaches out (an avionics bay's coupler shoulders, inside the tubes either side until its joints open). Its
    /// collision capsule spans them, and a cord is tied at its end at the joint (see [`Rig::eye`]).
    pub(super) extent: (f64, f64),
    /// Dry mass (kg).
    pub(super) mass: f64,
    /// Station of the dry CG.
    pub(super) cg: f64,
    /// Farthest any of it reaches from the axis (m): the widest radius plus the longest fin span.
    pub(super) reach: f64,
    /// Its widest body radius (m), fins left out.
    pub(super) radius: f64,
    /// Its side-on body silhouette (the integral of the diameter along the axis) split at its middle: by half, fore then aft,
    /// the area (m^2) and the station of its centroid.
    pub(super) side: [(f64, f64); 2],
    /// The planform area of its fins, every copy (m^2), and the station of their centroid.
    pub(super) fins: (f64, f64),
}

/// Where two sections part.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Joint {
    /// Station (m from the nose tip).
    pub(super) station: f64,
    /// A shock cord keeps the two sides together.
    pub(super) tethered: bool,
    /// Length of the cord (m); zero when untethered.
    pub(super) cord: f64,
    /// The stage (firing order, 0 the aft-most) whose separation opens it; `None` for a recovery joint.
    stage: Option<usize>,
    /// Energy (J) the joint's ejection charge gives the two sides as they part ([`Rocket::joint_ejection`] of the part just aft of the
    /// joint); `None` for a stage separation, and for a recovery joint the model cannot work an ejection out for.
    pub(super) ejection: Option<f64>,
}

/// A recovery device (or a joint's own separation charge) as the simulation's recovery list has it.
#[derive(Debug, Clone, PartialEq)]
struct Device {
    /// The name its [`EventKind::Deploy`] carries.
    name: String,
    /// The joint it opens.
    joint: Option<usize>,
    /// The section it hangs from: the simulation deploys it on the trajectory of that section's group.
    home: usize,
    /// Its canopy, an index into [`Rig::canopies`].
    canopy: Option<usize>,
}

/// A parachute or streamer.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Canopy {
    /// Display name.
    pub(super) name: String,
    /// The section it hangs from.
    pub(super) section: usize,
    /// The station on that section its cord or lines are tied to: the end its joint opens at, or the end nearest it. At a
    /// joint a cord ties, the canopy hangs from the cord instead (see [`Rig::tie`]).
    pub(super) attach: f64,
    /// Flat diameter (m); a streamer's width.
    pub(super) diameter: f64,
    /// Drag area (m^2).
    pub(super) cd_area: f64,
    /// Shroud lines.
    pub(super) lines: u32,
    /// Length of a shroud line (m).
    pub(super) line_length: f64,
    /// A streamer's length (m); `None` for a parachute.
    pub(super) streamer: Option<f64>,
}

/// The rig at one moment: what the replay draws, in east-north-up metres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pose {
    /// Every piece of airframe in the air.
    pub bodies: Vec<BodyPose>,
    /// Every canopy that has come out.
    pub canopies: Vec<CanopyPose>,
    /// Shock cords, slack while paying out, a slight sag when taut.
    pub cords: Vec<CordPose>,
    /// The motor's flame, while the main trajectory has thrust.
    pub flame: Option<FlamePose>,
    /// Ejection puffs of the last [`PUFF_LIFE`] seconds.
    pub puffs: Vec<Puff>,
}

/// A shock cord.
#[derive(Debug, Clone, PartialEq)]
pub struct CordPose {
    /// Its polyline (ENU, m).
    pub points: Vec<[f64; 3]>,
    /// The branch (`FlightResult::branches` index) of the pieces it ties; `None` on the flight's own trajectory.
    pub branch: Option<usize>,
}

/// A piece of airframe: its airframe parts of the mesh, each with everything mounted on and in it, placed like
/// [`super::replay::model_matrix`] places the rocket (station `pivot` at `position`, turned by `attitude`, drawn `scale` times
/// life size about `pivot`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BodyPose {
    /// Its airframe parts, first and last (indices along the stack; see [`Rig::parts`]).
    pub parts: (u32, u32),
    /// The station placed at `position` (m from the nose tip).
    pub pivot: f64,
    /// Where `pivot` is (ENU, m).
    pub position: [f64; 3],
    /// Attitude quaternion `[w, x, y, z]` turning body vectors (x along the nose) into ENU.
    pub attitude: [f64; 4],
    /// The branch (`FlightResult::branches` index) it flies, a dropped stage or a released body; `None` when it rides the
    /// flight's own trajectory.
    pub branch: Option<usize>,
}

/// A canopy: a dome whose shroud lines meet at the confluence.
#[derive(Debug, Clone, PartialEq)]
pub struct CanopyPose {
    /// The device's name.
    pub name: String,
    /// Where the shroud lines meet (ENU, m).
    pub confluence: [f64; 3],
    /// Unit vector from the confluence towards the apex.
    pub axis: [f64; 3],
    /// Mouth radius (m, already scaled), growing with the inflation.
    pub radius: f64,
    /// Distance from the confluence to the mouth (m, scaled): where lines of their length reach that radius; a streamer's
    /// length.
    pub height: f64,
    /// How far it has filled, 0..1: its share of the drag area its trajectory gains from its deployment.
    pub inflation: f64,
    /// Shroud lines (0 for a streamer).
    pub lines: u32,
    /// How far it has collapsed onto the ground after its body landed, 0 (flying) to 1 (lying flat).
    pub collapse: f64,
    /// Half its flat diameter (m, scaled): the fabric's size lying on the ground (a streamer's half width).
    pub flat_radius: f64,
    /// The branch of the piece it hangs from (see [`BodyPose::branch`]).
    pub branch: Option<usize>,
}

/// The motor's flame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlamePose {
    /// The aft end of the body that burns (ENU, m).
    pub nozzle: [f64; 3],
    /// Unit vector aft, along the flame.
    pub dir: [f64; 3],
    /// Length (m, scaled): the rocket's length at the peak thrust.
    pub length: f64,
    /// Radius at the nozzle (m, scaled).
    pub radius: f64,
}

/// A puff of ejection smoke where a joint opened or a device came out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Puff {
    /// Where (ENU, m): the joint at the instant of the event.
    pub at: [f64; 3],
    /// Seconds since the event.
    pub age: f64,
    /// Radius (m, scaled).
    pub radius: f64,
}

/// The rig of `rocket` (see the [module](self) for which sections and joints it has).
pub fn rig(rocket: &Rocket) -> Rig {
    let length = rocket.length();
    let diameter = rocket.reference_diameter().filter(|d| *d > 0.0).unwrap_or(FALLBACK_DIAMETER);
    let plan = rocket.recovery_plan();
    let mut stages = rocket.stages();
    stages.sort_by(|a, b| a.fore_station.total_cmp(&b.fore_station));
    // Dry mass and CG of the plan's sections whose middle lies in `[fore, aft)` (the last one up to and including `aft`).
    let mass_in = |fore: f64, aft: f64| {
        let items = plan.sections.iter().filter(|s| {
            let mid = (s.fore_station + s.aft_station) / 2.0;
            mid >= fore - TOL && (mid < aft - TOL || aft >= length - TOL)
        });
        let m = bowshock_model::MassProps::combine(items.map(|s| s.mass));
        (m.mass, if m.mass > 0.0 { m.cg } else { (fore + aft) / 2.0 })
    };
    // The plan's sections stop at every stage separation; a stage with no separation joint has no cut there to stop at.
    let split = !plan.devices.is_empty() && !plan.sections.is_empty() && stages.iter().all(|s| s.issue.is_none());
    let (mut sections, joints): (Vec<Section>, Vec<Joint>) = if split {
        let sections: Vec<Section> = plan
            .sections
            .iter()
            .map(|s| Section {
                name: s.name.clone(),
                stage: s.stage.saturating_sub(1),
                fore: s.fore_station,
                aft: s.aft_station,
                parts: (s.parts.first().and_then(|id| rocket.index_of(*id)).unwrap_or(1), s.parts.last().and_then(|id| rocket.index_of(*id)).unwrap_or(0)),
                extent: (s.extent_fore, s.extent_aft),
                mass: s.mass.mass,
                cg: s.mass.cg,
                ..Section::default()
            })
            .collect();
        // Between two sections: the opened joint of the plan, or the separation of the stage aft of it.
        let joints = (1..sections.len())
            .map(|i| match plan.joints.iter().find(|j| j.aft_section == i) {
                Some(j) => {
                    let cord: f64 = j
                        .cords
                        .iter()
                        .filter_map(|id| match rocket.internal(*id).map(|p| &p.kind) {
                            Some(InternalKind::ShockCord { length, .. }) => Some(*length),
                            _ => None,
                        })
                        .sum();
                    // A joint the user tied with no cord in the model hangs on a cord as long as the rocket.
                    let cord = if j.tethered && cord <= 0.0 {
                        length
                    } else if j.tethered {
                        cord
                    } else {
                        0.0
                    };
                    let ejection = rocket.joint_ejection(j.joint.between.1).map(|e| e.energy);
                    Joint { station: j.joint.station, tethered: j.tethered, cord, stage: None, ejection }
                }
                None => Joint { station: sections[i].fore, tethered: false, cord: 0.0, stage: Some(sections[i].stage), ejection: None },
            })
            .collect();
        (sections, joints)
    } else if stages.len() > 1 {
        let sections = stages
            .iter()
            .map(|s| {
                let (mass, cg) = mass_in(s.fore_station, s.aft_station);
                Section { name: s.name.clone(), stage: s.index.saturating_sub(1), fore: s.fore_station, aft: s.aft_station, mass, cg, ..Section::default() }
            })
            .collect();
        let joints = stages
            .windows(2)
            .map(|w| Joint { station: w[1].fore_station, tethered: false, cord: 0.0, stage: Some(w[1].index.saturating_sub(1)), ejection: None })
            .collect();
        (sections, joints)
    } else {
        let (mass, cg) = mass_in(0.0, length);
        (vec![Section { name: "Rocket".to_string(), fore: 0.0, aft: length, mass, cg, ..Section::default() }], Vec::new())
    };
    let stations = rocket.stations();
    let inside = |s: &Section, mid: f64| mid >= s.fore - TOL && mid <= s.aft + TOL;
    for s in &mut sections {
        if !split {
            // A stage or the whole rocket: the airframe parts whose middle lies in it, reaching as far as the plan's sections in it.
            let mut inner = stations.windows(2).enumerate().filter(|(_, w)| inside(s, (w[0] + w[1]) / 2.0)).map(|(i, _)| i);
            let first = inner.next();
            s.parts = first.map_or((1, 0), |a| (a, inner.next_back().unwrap_or(a)));
            let plans = plan.sections.iter().filter(|p| inside(s, (p.fore_station + p.aft_station) / 2.0));
            s.extent = plans.fold((s.fore, s.aft), |(f, a), p| (f.min(p.extent_fore), a.max(p.extent_aft)));
        }
        let radius = rocket
            .parts()
            .iter()
            .zip(stations.windows(2))
            .filter(|(_, w)| inside(s, (w[0] + w[1]) / 2.0))
            .map(|(p, _)| p.kind.fore_diameter().max(p.kind.aft_diameter()) / 2.0)
            .fold(0.0, f64::max);
        let fins = rocket
            .radials()
            .iter()
            .filter(|r| rocket.part_span(r.parent).is_some_and(|(a, b)| inside(s, (a + b) / 2.0)))
            .filter_map(|r| r.kind.fin_span())
            .fold(0.0, f64::max);
        s.reach = if radius > 0.0 { radius + fins } else { diameter / 2.0 + fins };
        s.radius = if radius > 0.0 { radius } else { diameter / 2.0 };
        let middle = (s.fore + s.aft) / 2.0;
        // By half: area and its first moment about the nose tip.
        let mut side = [(0.0, 0.0); 2];
        for (p, w) in rocket.parts().iter().zip(stations.windows(2)).filter(|(_, w)| inside(s, (w[0] + w[1]) / 2.0)) {
            for seg in p.kind.profile().windows(2) {
                let ((z0, r0), (z1, r1)) = (seg[0], seg[1]);
                let (area, at) = ((z1 - z0) * (r0 + r1), w[0] + (z0 + z1) / 2.0);
                let half = &mut side[usize::from(at > middle)];
                half.0 += area;
                half.1 += area * at;
            }
        }
        s.side = side.map(|(area, moment)| (area, if area > 0.0 { moment / area } else { middle }));
        let (mut area, mut moment) = (0.0, 0.0);
        for r in rocket.radials() {
            let Some((fore, aft)) = rocket.part_span(r.parent) else { continue };
            let (Some(one), Some((z, _))) = (r.kind.fin_area(), r.kind.fin_centroid()) else { continue };
            if inside(s, (fore + aft) / 2.0) {
                let a = one * f64::from(r.count);
                area += a;
                moment += a * (fore + r.offset + z);
            }
        }
        s.fins = (area, if area > 0.0 { moment / area } else { s.aft });
    }
    let section_at = |station: f64| sections.iter().position(|s| station < s.aft - TOL).unwrap_or(sections.len().saturating_sub(1));

    // By stage, in firing order: the section holding the aft end of its motor mounts, else its aft-most section.
    let motor_sections: Vec<usize> = (0..stages.len().max(1))
        .map(|k| {
            let stage = stages.iter().find(|s| s.index == k + 1);
            let mount_aft = stage
                .and_then(|s| s.mounts.iter().filter_map(|id| rocket.part_span(*id)).map(|(_, aft)| aft).reduce(f64::max))
                .or(stage.map(|s| s.aft_station))
                .unwrap_or(length);
            sections.iter().rposition(|s| s.stage == k && s.fore < mount_aft - TOL).or_else(|| sections.iter().rposition(|s| s.stage == k)).unwrap_or(0)
        })
        .collect();

    let mut devices = Vec::new();
    let mut canopies = Vec::new();
    for d in &plan.devices {
        let section = if split {
            d.hangs_from.min(sections.len().saturating_sub(1))
        } else {
            plan.sections.get(d.hangs_from).map_or(0, |s| section_at((s.fore_station + s.aft_station) / 2.0))
        };
        let joint = if split { d.opens.and_then(|o| plan.joints.iter().find(|j| j.joint.between == o.between)).map(|j| j.fore_section) } else { None };
        let shape = match rocket.internal(d.id).map(|p| &p.kind) {
            Some(&InternalKind::Parachute { diameter, line_count, line_length, .. }) => Some((diameter, line_count, line_length, None)),
            Some(&InternalKind::Streamer { length, width, .. }) => Some((width, 0, 0.0, Some(length))),
            _ => None,
        };
        let canopy = shape.filter(|_| d.cda > 0.0).map(|(diameter, lines, line_length, streamer)| {
            let s = &sections[section];
            let packed = rocket.part_span(d.id).map_or((s.fore + s.aft) / 2.0, |(a, b)| (a + b) / 2.0);
            let near = d.opens.map_or(packed, |o| o.station);
            // Tied at that end of the section as a piece: an avionics bay's eye bolt is on its coupler's bulkhead.
            let attach = if (near - s.fore).abs() <= (s.aft - near).abs() { s.extent.0 } else { s.extent.1 };
            canopies.push(Canopy { name: d.name.clone(), section, attach, diameter, cd_area: d.cda, lines, line_length, streamer });
            canopies.len() - 1
        });
        devices.push(Device { name: d.name.clone(), joint, home: section, canopy });
    }
    if split {
        // A joint with its own separation charge deploys a drag-free device the simulation calls "Separation", on the track of
        // its stage's motor section (it hangs from that section there).
        for oj in plan.joints.iter().filter(|oj| oj.separation.is_some()) {
            let home = motor_sections.get(sections[oj.fore_section].stage).copied().unwrap_or(0);
            devices.push(Device { name: "Separation".to_string(), joint: Some(oj.fore_section), home, canopy: None });
        }
    }
    Rig { sections, joints, devices, canopies, motor_sections, length, diameter, ground: Ground::default() }
}

/// The rig of `result` at time `t` (s), everything about each body's reference point scaled by `scale` (see the
/// [module](self)). Deterministic in `t`, so scrubbing works. Empty when the result has no samples.
pub fn pose(rig: &Rig, result: &FlightResult, t: f64, scale: f64) -> Pose {
    if result.trajectory.samples.is_empty() || rig.sections.is_empty() {
        return Pose::default();
    }
    let line = timeline(rig, result);
    let k = line.step_at(t);
    let step = &line.steps[k];
    let mut frame = rig.frame_at(result, &line.steps, k, t, scale);
    rig.lift(&mut frame, step, scale);
    let mut pose = Pose::default();

    for g in &step.groups {
        let rigid = rig.is_rigid(step, g);
        let pivot = rigid.then(|| sample_at(trajectory(result, g.src), t).map(|s| rig.rigid_pivot(result, g, &s))).flatten();
        for (first, last) in rig.blocks(step, g) {
            let fore = rig.sections[first].fore;
            let pivot = pivot.unwrap_or(fore);
            let (p, q) = frame.sections[first];
            let at = p + (q * DVec3::X) * (fore - pivot) * scale;
            pose.bodies.push(BodyPose { parts: rig.parts(first, last), pivot, position: at.to_array(), attitude: wxyz(q), branch: g.src.branch() });
        }
    }

    for (c, canopy) in rig.canopies.iter().enumerate() {
        let (Some((t_deploy, src)), Some((confluence, axis))) = (step.deployed[c], frame.canopies[c]) else { continue };
        // A canopy on a landed group deflates.
        let carrier = step.groups.iter().find(|g| (g.first..=g.last).contains(&canopy.section)).map_or(src, |g| g.src);
        let deflated = ease((t - landed_at(result, carrier)) / DEFLATE);
        let inflation = inflation(result, src, t_deploy, t) * (1.0 - deflated);
        let full = match canopy.streamer {
            Some(_) => canopy.diameter / 2.0,
            None => INFLATED_RADIUS * canopy.diameter,
        } * scale;
        let radius = full * (BAG_RADIUS + (1.0 - BAG_RADIUS) * inflation);
        let height = match canopy.streamer {
            Some(length) => length * scale,
            None => {
                let l = canopy.line_length * scale;
                if l > radius {
                    (l * l - radius * radius).sqrt()
                } else {
                    0.0
                }
            }
        };
        // Lift it clear of the ground: its lowest point is the confluence, the far side of the mouth or the apex.
        let mouth = confluence + axis * height;
        let across = (1.0 - axis.z * axis.z).max(0.0).sqrt();
        let lowest = confluence.z.min(mouth.z - radius * across).min(mouth.z + axis.z * radius);
        let confluence = confluence + DVec3::Z * (rig.ground.at(confluence.x, confluence.y) - lowest).max(0.0);
        pose.canopies.push(CanopyPose {
            name: canopy.name.clone(),
            confluence: confluence.to_array(),
            axis: axis.to_array(),
            radius,
            height,
            inflation,
            lines: canopy.lines,
            collapse: deflated,
            flat_radius: canopy.diameter / 2.0 * scale,
            branch: carrier.branch(),
        });
    }

    for (j, joint) in rig.joints.iter().enumerate() {
        let Some(opened) = step.open[j].filter(|_| joint.tethered) else { continue };
        let a = rig.station_pos(&frame, j, rig.eye(j, j), scale);
        let b = rig.station_pos(&frame, j + 1, rig.eye(j + 1, j), scale);
        let paid = joint.cord * scale * ease(2.0 * (t - opened) / BLEND);
        let mut cord = Vec::new();
        match frame.knots[j] {
            Some((knot, share)) => {
                sagged(a, knot, paid * share, &mut cord);
                cord.pop();
                sagged(knot, b, paid * (1.0 - share), &mut cord);
            }
            None => sagged(a, b, paid, &mut cord),
        }
        for p in &mut cord {
            p[2] = p[2].max(rig.ground.at(p[0], p[1]));
        }
        let branch = step.groups.iter().find(|g| (g.first..=g.last).contains(&j)).and_then(|g| g.src.branch());
        pose.cords.push(CordPose { points: cord, branch });
    }

    let main = &result.trajectory.samples;
    let thrust = field(main, t, |s| s.thrust);
    let peak = main.iter().map(|s| s.thrust).fold(0.0, f64::max);
    let motor = rig.main_section(step);
    let burning = step.groups.iter().find(|g| g.src == Src::Main && (g.first..=g.last).contains(&motor));
    if let (true, Some(g)) = (thrust > 0.0 && peak > 0.0, burning) {
        let (_, last) = rig.blocks(step, g).into_iter().find(|&(a, b)| (a..=b).contains(&motor)).unwrap_or((g.first, g.last));
        let aft = rig.sections[last].aft;
        let nozzle = rig.station_pos(&frame, last, aft, scale);
        let dir = -(frame.sections[last].1 * DVec3::X);
        pose.flame = Some(FlamePose {
            nozzle: nozzle.to_array(),
            dir: dir.to_array(),
            length: thrust / peak * rig.length * scale,
            radius: FLAME_RADIUS * rig.diameter * scale,
        });
    }

    for puff in &line.puffs {
        let age = t - puff.t;
        if !(0.0..=PUFF_LIFE).contains(&age) {
            continue;
        }
        let k = line.step_at(puff.t);
        let mut then = rig.frame_at(result, &line.steps, k, puff.t, scale);
        rig.lift(&mut then, &line.steps[k], scale);
        let at = rig.station_pos(&then, puff.section, puff.station, scale);
        let grow = PUFF_RADIUS.0 + (PUFF_RADIUS.1 - PUFF_RADIUS.0) * age / PUFF_LIFE;
        pose.puffs.push(Puff { at: at.to_array(), age, radius: grow * rig.diameter * scale });
    }
    pose
}

/// Which recorded trajectory a group flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Src {
    /// The primary track.
    Main,
    /// `FlightResult::branches[i]`.
    Branch(usize),
}

impl Src {
    /// The branch index, `None` for the primary track.
    pub(super) fn branch(self) -> Option<usize> {
        match self {
            Src::Main => None,
            Src::Branch(i) => Some(i),
        }
    }
}

/// Sections tied together, flying one trajectory.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Group {
    /// First section (fore-most).
    pub(super) first: usize,
    /// Last section (aft-most).
    pub(super) last: usize,
    /// The trajectory.
    pub(super) src: Src,
}

/// The rig from one change on.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// When the change happened (s); `-inf` for the whole rocket at the start.
    pub(super) t: f64,
    /// By joint: when it opened.
    pub(super) open: Vec<Option<f64>>,
    /// By canopy: when it came out, and the trajectory it filled on.
    pub(super) deployed: Vec<Option<(f64, Src)>>,
    /// The groups, fore to aft.
    pub(super) groups: Vec<Group>,
}

/// An ejection puff: at `station` of `section` at time `t`.
#[derive(Debug, Clone, Copy, PartialEq)]
struct PuffAt {
    /// Time of the event (s).
    t: f64,
    /// The section whose station marks the place.
    section: usize,
    /// The station.
    station: f64,
}

/// The changes of the rig over a flight, in order.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Timeline {
    /// The first is the whole rocket.
    pub(super) steps: Vec<Step>,
    /// Every ejection.
    puffs: Vec<PuffAt>,
}

impl Timeline {
    /// The index of the step in force at `t`.
    pub(super) fn step_at(&self, t: f64) -> usize {
        self.steps.iter().rposition(|s| s.t <= t).unwrap_or(0)
    }
}

/// Per-section poses of one layout (the position of each section's fore station and its attitude), each canopy's confluence
/// and axis, and the point each cord is hung by.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// By section: where its fore station is (ENU) and its attitude.
    sections: Vec<(DVec3, DQuat)>,
    /// By canopy: confluence and axis, once out.
    canopies: Vec<Option<(DVec3, DVec3)>>,
    /// By joint: the point its cord is hung by, and how far along the cord that is (0 at the fore section's end, 1 at the aft
    /// one's).
    knots: Vec<Option<(DVec3, f64)>>,
}

/// The samples of trajectory `src`.
pub(super) fn trajectory(result: &FlightResult, src: Src) -> &[Sample] {
    match src {
        Src::Main => &result.trajectory.samples,
        Src::Branch(i) => result.branches.get(i).map_or(&[][..], |b| &b.trajectory.samples),
    }
}

/// The events of trajectory `src`.
fn events(result: &FlightResult, src: Src) -> &[Event] {
    match src {
        Src::Main => &result.trajectory.events,
        Src::Branch(i) => result.branches.get(i).map_or(&[][..], |b| &b.trajectory.events),
    }
}

/// Walks the events of every trajectory in time order (the main track first at a tie) and records each change of the rig.
pub(super) fn timeline(rig: &Rig, result: &FlightResult) -> Timeline {
    let srcs = std::iter::once(Src::Main).chain((0..result.branches.len()).map(Src::Branch));
    let mut all: Vec<(Src, &Event)> = srcs.flat_map(|src| events(result, src).iter().map(move |e| (src, e))).collect();
    all.sort_by(|a, b| a.1.t.total_cmp(&b.1.t));

    let mut step = Step {
        t: f64::NEG_INFINITY,
        open: vec![None; rig.joints.len()],
        deployed: vec![None; rig.canopies.len()],
        groups: vec![Group { first: 0, last: rig.sections.len() - 1, src: Src::Main }],
    };
    let mut steps = vec![step.clone()];
    let mut puffs = Vec::new();
    let mut triggered = vec![false; rig.devices.len()];
    let mut used = vec![false; result.branches.len()];
    for (src, e) in all {
        let t = e.t;
        let mut opened = false;
        let mut fresh = Vec::new();
        match &e.kind {
            EventKind::Deploy(name) => {
                let on = |d: &Device| step.groups.iter().find(|g| (g.first..=g.last).contains(&d.home)).map(|g| g.src) == Some(src);
                let pick = (0..rig.devices.len()).filter(|&i| !triggered[i] && rig.devices[i].name == *name).min_by_key(|&i| !on(&rig.devices[i]));
                if let Some(i) = pick {
                    triggered[i] = true;
                    let d = &rig.devices[i];
                    if let Some(j) = d.joint {
                        if step.open[j].is_none() {
                            step.open[j] = Some(t);
                            opened = true;
                        }
                        puffs.push(PuffAt { t, section: j, station: rig.joints[j].station });
                    } else if let Some(c) = d.canopy {
                        puffs.push(PuffAt { t, section: rig.canopies[c].section, station: rig.canopies[c].attach });
                    }
                    fresh.extend(d.canopy);
                }
            }
            EventKind::Separation if src == Src::Main => {
                let joint = e.stage.and_then(|k| rig.joints.iter().position(|j| j.stage == Some(k)));
                if let Some(j) = joint.filter(|&j| step.open[j].is_none()) {
                    step.open[j] = Some(t);
                    opened = true;
                    puffs.push(PuffAt { t, section: j, station: rig.joints[j].station });
                }
            }
            _ => {}
        }
        if opened {
            step.groups = rig.regroup(result, &step, t, &mut used);
        }
        for &c in &fresh {
            let section = rig.canopies[c].section;
            let src = step.groups.iter().find(|g| (g.first..=g.last).contains(&section)).map_or(Src::Main, |g| g.src);
            step.deployed[c] = Some((t, src));
        }
        if opened || !fresh.is_empty() {
            step.t = t;
            match steps.last_mut() {
                Some(last) if (last.t - t).abs() < 1e-9 => *last = step.clone(),
                _ => steps.push(step.clone()),
            }
        }
    }
    Timeline { steps, puffs }
}

impl Rig {
    /// How many stages `step` has dropped: its opened stage separations.
    fn dropped(&self, step: &Step) -> usize {
        self.joints.iter().zip(&step.open).filter(|(j, o)| j.stage.is_some() && o.is_some()).count()
    }

    /// The section that stays on the main trajectory in `step`: the motor section of the aft-most stage still on the stack.
    pub(super) fn main_section(&self, step: &Step) -> usize {
        let dropped = self.dropped(step);
        self.motor_sections.get(dropped).or(self.motor_sections.last()).copied().unwrap_or(0)
    }

    /// The groups once the joints of `step` are open, at time `t`: the one holding the [`main_section`](Self::main_section)
    /// takes the main track and the one holding a dropped stage's motor section that stage's branch; any other group that was
    /// there before keeps its trajectory, and a new one takes its own branch, or the trajectory of the group it split from.
    fn regroup(&self, result: &FlightResult, step: &Step, t: f64, used: &mut [bool]) -> Vec<Group> {
        let n = self.sections.len();
        let main = self.main_section(step);
        let dropped = self.dropped(step);
        let stage_branch = |a: usize, b: usize| {
            let k = (0..dropped).find(|&k| self.motor_sections.get(k).is_some_and(|m| (a..=b).contains(m)))?;
            result.branches.iter().position(|br| br.kind == BranchKind::Stage && br.stage == k)
        };
        let mut out = Vec::new();
        let mut first = 0;
        for i in 0..n {
            if i + 1 == n || (step.open[i].is_some() && !self.joints[i].tethered) {
                let (a, b) = (first, i);
                first = i + 1;
                let src = if (a..=b).contains(&main) {
                    Src::Main
                } else if let Some(k) = stage_branch(a, b) {
                    Src::Branch(k)
                } else if let Some(g) = step.groups.iter().find(|g| g.first == a && g.last == b) {
                    g.src
                } else if let Some(k) = self.branch_for(result, a, b, t, used) {
                    used[k] = true;
                    Src::Branch(k)
                } else {
                    step.groups.iter().find(|g| (g.first..=g.last).contains(&a)).map_or(Src::Main, |g| g.src)
                };
                out.push(Group { first: a, last: b, src });
            }
        }
        out
    }

    /// The branch the simulation recorded for the body of sections `a..=b` let go at `t`: by name (as `Descent::name` builds
    /// it), else by the name of its sections and its start.
    fn branch_for(&self, result: &FlightResult, a: usize, b: usize, t: f64, used: &[bool]) -> Option<usize> {
        let free = |i: &usize| !used[*i];
        let (sections, full) = self.body_name(a, b);
        let bodies: Vec<usize> = (0..result.branches.len()).filter(free).filter(|&i| result.branches[i].kind == BranchKind::Body).collect();
        bodies.iter().copied().find(|&i| result.branches[i].name == full).or_else(|| {
            bodies.iter().copied().find(|&i| {
                let br = &result.branches[i];
                (br.start - t).abs() < 1e-3 && (br.name == sections || br.name.starts_with(&format!("{sections} + ")))
            })
        })
    }

    /// The name the simulation gives the body of sections `a..=b`: the sections' part alone, and with the canopies that hang
    /// from them (`Nose cone + Main`).
    fn body_name(&self, a: usize, b: usize) -> (String, String) {
        let names: Vec<&str> = (a..=b).map(|i| self.sections[i].name.as_str()).collect();
        let sections = if b + 1 - a == self.sections.len() {
            "Rocket".to_string()
        } else if names.len() == 1 {
            names[0].to_string()
        } else {
            let head = names[0].split(" to ").next().unwrap_or(names[0]);
            let tail = names[names.len() - 1].rsplit(" to ").next().unwrap_or("");
            format!("{head} to {tail}")
        };
        let mut full = sections.clone();
        for c in self.canopies.iter().filter(|c| (a..=b).contains(&c.section)) {
            full.push_str(" + ");
            full.push_str(&c.name);
        }
        (sections, full)
    }

    /// The blocks of group `g` in `step`: runs of sections joined by joints that have not opened.
    pub(super) fn blocks(&self, step: &Step, g: &Group) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut first = g.first;
        for i in g.first..=g.last {
            if i == g.last || step.open[i].is_some() {
                out.push((first, i));
                first = i + 1;
            }
        }
        out
    }

    /// The canopies out in `step` that hang from group `g`.
    pub(super) fn hung(&self, step: &Step, g: &Group) -> Vec<usize> {
        (0..self.canopies.len()).filter(|&c| step.deployed[c].is_some() && (g.first..=g.last).contains(&self.canopies[c].section)).collect()
    }

    /// How far along the cord of joint `j` (0 at the fore section's end, 1 at the aft one's) canopy `c` is tied, when it comes
    /// out at `j` (it hangs from a section either side of `j`, attached at that section's [`eye`](Self::eye) for `j`) and a
    /// cord ties `j`: [`TIE`] of the cord from the end of the section it hangs from. `None` when it is not on that cord.
    pub(super) fn tie(&self, c: usize, j: usize) -> Option<f64> {
        let canopy = &self.canopies[c];
        let joint = self.joints.get(j)?;
        let at = (canopy.section == j || canopy.section == j + 1) && (self.eye(canopy.section, j) - canopy.attach).abs() < TOL;
        (joint.tethered && at).then_some(if canopy.section == j { TIE } else { 1.0 - TIE })
    }

    /// The station where joint `j`'s cord is tied on `section`, one of the two either side of it: that section's end at the
    /// joint as a separate piece ([`Section::extent`]), the joint itself on a tube, the bulkhead of the coupler shoulder that
    /// reaches out there on an avionics bay.
    pub(super) fn eye(&self, section: usize, j: usize) -> f64 {
        if section <= j {
            self.sections[j].extent.1
        } else {
            self.sections[j + 1].extent.0
        }
    }

    /// The airframe parts (first and last index along the stack) a body of sections `first..=last` draws.
    pub(super) fn parts(&self, first: usize, last: usize) -> (u32, u32) {
        (self.sections[first].parts.0 as u32, self.sections[last].parts.1 as u32)
    }

    /// Group `g` flies as one rigid piece: a single block with no canopy.
    pub(super) fn is_rigid(&self, step: &Step, g: &Group) -> bool {
        self.blocks(step, g).len() == 1 && self.hung(step, g).is_empty()
    }

    /// Sections `a..=b` are a whole stage (`whole_stage`) or everything from the nose to the aft end of a stage: what a
    /// stage's branch, or the main track, flies while nothing has been let go of it.
    fn ends_at_stage(&self, a: usize, b: usize, whole_stage: bool) -> bool {
        let starts = if whole_stage { a == 0 || self.sections[a - 1].stage != self.sections[a].stage } else { a == 0 };
        let ends = b + 1 == self.sections.len() || self.sections[b + 1].stage != self.sections[b].stage;
        starts && ends && (!whole_stage || self.sections[a].stage == self.sections[b].stage)
    }

    /// The station of a rigid group placed at its trajectory's position: the recorded CG on the main track while it holds the
    /// whole stack still flying and on a dropped stage's branch while it holds the whole stage, where the samples quote the
    /// flying piece's CG; the group's own dry CG otherwise (a point-mass body).
    pub(super) fn rigid_pivot(&self, result: &FlightResult, g: &Group, s: &Sample) -> f64 {
        let recorded = match g.src {
            Src::Main => self.ends_at_stage(g.first, g.last, false),
            Src::Branch(i) => result.branches.get(i).is_some_and(|b| b.kind == BranchKind::Stage) && self.ends_at_stage(g.first, g.last, true),
        };
        if recorded {
            s.cg
        } else {
            self.dry_cg(g.first, g.last)
        }
    }

    /// The dry CG station of sections `a..=b` (their middle when they weigh nothing).
    pub(super) fn dry_cg(&self, a: usize, b: usize) -> f64 {
        let secs = &self.sections[a..=b];
        let m: f64 = secs.iter().map(|s| s.mass).sum();
        if m > 0.0 {
            secs.iter().map(|s| s.mass * s.cg).sum::<f64>() / m
        } else {
            (secs[0].fore + secs[secs.len() - 1].aft) / 2.0
        }
    }

    /// Where `station` of `section` is in `frame`.
    fn station_pos(&self, frame: &Frame, section: usize, station: f64, scale: f64) -> DVec3 {
        let (p, q) = frame.sections[section];
        p + (q * DVec3::X) * (self.sections[section].fore - station) * scale
    }

    /// The layout at `t` of step `k`, blended from the step before while the change is under [`BLEND`] seconds old.
    fn frame_at(&self, result: &FlightResult, steps: &[Step], k: usize, t: f64, scale: f64) -> Frame {
        let next = self.layout(result, &steps[k], t, scale);
        let e = ease((t - steps[k].t) / BLEND);
        if k == 0 || e >= 1.0 {
            return next;
        }
        let prev = self.frame_at(result, steps, k - 1, t, scale);
        self.blend(&prev, &next, e, scale)
    }

    /// `prev` moved a share `e` of the way to `next`; a canopy or cord knot new in `next` starts from where it is tied in `prev`.
    fn blend(&self, prev: &Frame, next: &Frame, e: f64, scale: f64) -> Frame {
        let sections = prev.sections.iter().zip(&next.sections).map(|(&(p0, q0), &(p1, q1))| (p0.lerp(p1, e), q0.slerp(q1, e))).collect();
        let canopies = next
            .canopies
            .iter()
            .enumerate()
            .map(|(c, to)| {
                let (p1, a1) = (*to)?;
                let canopy = &self.canopies[c];
                let (p0, a0) = prev.canopies[c].unwrap_or((self.station_pos(prev, canopy.section, canopy.attach, scale), a1));
                Some((p0.lerp(p1, e), a0.lerp(a1, e).try_normalize().unwrap_or(a1)))
            })
            .collect();
        let knots = next
            .knots
            .iter()
            .enumerate()
            .map(|(j, to)| {
                let (k1, s1) = (*to)?;
                let start = || (self.station_pos(prev, j, self.eye(j, j), scale).lerp(self.station_pos(prev, j + 1, self.eye(j + 1, j), scale), s1), s1);
                let (k0, s0) = prev.knots[j].unwrap_or_else(start);
                Some((k0.lerp(k1, e), s0 + (s1 - s0) * e))
            })
            .collect();
        Frame { sections, canopies, knots }
    }

    /// A frame with nothing placed.
    fn empty_frame(&self) -> Frame {
        Frame {
            sections: vec![(DVec3::ZERO, DQuat::IDENTITY); self.sections.len()],
            canopies: vec![None; self.canopies.len()],
            knots: vec![None; self.joints.len()],
        }
    }

    /// The layout of `step` at `t`, with no blending between steps: each group in the air, or past the end of its trajectory
    /// easing over [`SETTLE`] seconds from how it hung at touchdown to its rest on the ground.
    pub fn layout(&self, result: &FlightResult, step: &Step, t: f64, scale: f64) -> Frame {
        let mut frame = self.empty_frame();
        for g in &step.groups {
            let land = landed_at(result, g.src);
            if t <= land {
                self.place(&mut frame, result, step, g, t, scale);
                continue;
            }
            let (mut hung, mut rest) = (self.empty_frame(), self.empty_frame());
            self.place(&mut hung, result, step, g, land, scale);
            self.rest(&mut rest, step, g, trajectory(result, g.src), land, scale);
            let e = ease((t - land) / SETTLE);
            let mixed = if e >= 1.0 { rest } else { self.blend(&hung, &rest, e, scale) };
            frame.sections[g.first..=g.last].copy_from_slice(&mixed.sections[g.first..=g.last]);
            for c in self.hung(step, g) {
                frame.canopies[c] = mixed.canopies[c];
            }
            frame.knots[g.first..g.last].copy_from_slice(&mixed.knots[g.first..g.last]);
        }
        frame
    }

    /// Places group `g` of `step` in the air at `t`: rigid on its trajectory, or hanging in a chain.
    fn place(&self, frame: &mut Frame, result: &FlightResult, step: &Step, g: &Group, t: f64, scale: f64) {
        let samples = trajectory(result, g.src);
        let Some(s) = sample_at(samples, t) else { return };
        let pos = DVec3::from_array(s.position);
        let q = quat(s.attitude);
        let nose = q * DVec3::X;
        if self.is_rigid(step, g) {
            let pivot = self.rigid_pivot(result, g, &s);
            for i in g.first..=g.last {
                frame.sections[i] = (pos + nose * (pivot - self.sections[i].fore) * scale, q);
            }
        } else {
            let up = (DVec3::Z * UP_BIAS - DVec3::from_array(field3(samples, t, |s| s.velocity))).try_normalize().unwrap_or(DVec3::Z);
            self.chain(frame, step, g, Hang { pos, q, up, t, scale });
        }
    }

    /// Lays group `g` of `step` at rest where its trajectory `samples` ended at `land`: every block flat on the ground along
    /// the last horizontal drift, fore to aft, a cord's length apart, the dry centre of mass on the landing point, each block's
    /// axis as high as it reaches; the cords' knots (where their canopies are tied, else their middles) on the ground and the
    /// canopies lying beside their ties, down-wind.
    fn rest(&self, frame: &mut Frame, step: &Step, g: &Group, samples: &[Sample], land: f64, scale: f64) {
        let Some(s) = sample_at(samples, land) else { return };
        let v = field3(samples, land - SETTLE, |s| s.velocity);
        let drift = DVec3::new(v[0], v[1], 0.0).try_normalize().unwrap_or(DVec3::X);
        let beside = DVec3::Z.cross(drift);
        let q = quat(s.attitude);
        let flat = (DQuat::from_rotation_arc(q * DVec3::X, -drift) * q).normalize();
        // By section: distance of its fore station along the drift from the first block's fore end (as a piece: its extent),
        // and its axis's height.
        let mut along = vec![(0.0, 0.0); g.last + 1 - g.first];
        let blocks = self.blocks(step, g);
        let mut x = 0.0;
        for (b, &(bf, bl)) in blocks.iter().enumerate() {
            let fore = self.sections[bf].extent.0;
            let height = (bf..=bl).map(|i| self.sections[i].reach).fold(0.0, f64::max) * scale;
            for i in bf..=bl {
                along[i - g.first] = (x + (self.sections[i].fore - fore) * scale, height);
            }
            x += (self.sections[bl].extent.1 - fore) * scale;
            if b + 1 < blocks.len() {
                x += self.joints[bl].cord * scale;
            }
        }
        let secs = g.first..=g.last;
        let mass: f64 = secs.clone().map(|i| self.sections[i].mass).sum();
        let centre = if mass > 0.0 {
            secs.clone().map(|i| self.sections[i].mass * (along[i - g.first].0 + (self.sections[i].cg - self.sections[i].fore) * scale)).sum::<f64>() / mass
        } else {
            x / 2.0
        };
        let origin = DVec3::new(s.position[0], s.position[1], 0.0) - drift * centre;
        for i in secs {
            let (x, height) = along[i - g.first];
            let at = origin + drift * x;
            frame.sections[i] = (DVec3::new(at.x, at.y, self.ground.at(at.x, at.y) + height), flat);
        }
        let hung = self.hung(step, g);
        for j in (g.first..g.last).filter(|&j| step.open[j].is_some() && self.joints[j].tethered) {
            let share = hung.iter().find_map(|&c| self.tie(c, j)).unwrap_or(0.5);
            let at = self.station_pos(frame, j, self.eye(j, j), scale).lerp(self.station_pos(frame, j + 1, self.eye(j + 1, j), scale), share);
            frame.knots[j] = Some((DVec3::new(at.x, at.y, self.ground.at(at.x, at.y)), share));
        }
        for (n, &c) in hung.iter().enumerate() {
            let canopy = &self.canopies[c];
            let side = if n % 2 == 0 { beside } else { -beside };
            let on_cord = (g.first..g.last).find_map(|j| self.tie(c, j).and(frame.knots[j]));
            let tie = on_cord.map_or_else(|| self.station_pos(frame, canopy.section, canopy.attach, scale), |(k, _)| k);
            let at = DVec3::new(tie.x, tie.y, 0.0) + side * canopy.line_length.max(canopy.diameter) * LANDED_LINES * scale;
            let at = DVec3::new(at.x, at.y, self.ground.at(at.x, at.y));
            frame.canopies[c] = Some((at, (drift + side * 0.5).normalize()));
        }
    }

    /// Lifts every block of `step` in `frame` whose lowest point (its ends, less its reach across the axis) is under the
    /// ground back onto it, and the cord knots with them.
    fn lift(&self, frame: &mut Frame, step: &Step, scale: f64) {
        for g in &step.groups {
            for (bf, bl) in self.blocks(step, g) {
                let n = frame.sections[bf].1 * DVec3::X;
                let across = (1.0 - n.z * n.z).max(0.0).sqrt();
                let reach = (bf..=bl).map(|i| self.sections[i].reach).fold(0.0, f64::max) * scale;
                let ends = [self.sections[bf].extent.0, self.sections[bl].extent.1].map(|st| {
                    let p = self.station_pos(frame, bf, st, scale);
                    p.z - self.ground.at(p.x, p.y)
                });
                let low = ends[0].min(ends[1]) - reach * across;
                if low < 0.0 {
                    for i in bf..=bl {
                        frame.sections[i].0.z -= low;
                    }
                }
            }
        }
        for (k, _) in frame.knots.iter_mut().flatten() {
            k.z = k.z.max(self.ground.at(k.x, k.y));
        }
    }

    /// Hangs group `g` (two or more blocks, or a canopy) in a chain below its top canopy (see the [module](self)).
    fn chain(&self, frame: &mut Frame, step: &Step, g: &Group, h: Hang) {
        let Hang { pos, q, up, t, scale } = h;
        let blocks = self.blocks(step, g);
        let hung = self.hung(step, g);
        let block_of = |sec: usize| blocks.iter().position(|&(a, b)| (a..=b).contains(&sec)).unwrap_or(0);
        let tied = |j: usize| step.open[j].is_some() && self.joints[j].tethered;
        let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let leg = |sign: f64| -up * LEG_ANGLE.cos() + side * (sign * LEG_ANGLE.sin());
        let ends = |b: usize| (self.sections[blocks[b].0].extent.0, self.sections[blocks[b].1].extent.1);
        // A block hanging from station `a` points its nose up when `a` is nearer its fore end.
        let nose_of = |b: usize, a: f64| {
            let (fore, aft) = ends(b);
            if a - fore <= aft - a {
                up
            } else {
                -up
            }
        };
        let top = hung.iter().copied().max_by(|&x, &y| {
            let (cx, cy) = (&self.canopies[x], &self.canopies[y]);
            cx.cd_area.total_cmp(&cy.cd_area).then(step.deployed[x].map(|d| d.0).unwrap_or(0.0).total_cmp(&step.deployed[y].map(|d| d.0).unwrap_or(0.0)))
        });
        let (head, attach, knot) = match top {
            Some(c) => {
                let canopy = &self.canopies[c];
                let head = block_of(canopy.section);
                (head, canopy.attach, (g.first..g.last).find(|&j| tied(j) && self.tie(c, j).is_some()))
            }
            None => {
                let j = (g.first..g.last).find(|&j| tied(j)).unwrap_or(g.first);
                (block_of(j), if j < self.joints.len() { self.eye(j, j) } else { self.sections[g.first].extent.1 }, Some(j))
            }
        };
        // How far along the knot's cord (from its fore end) the rig hangs: at the top canopy's tie, else at the middle.
        let share = top.zip(knot).and_then(|(c, j)| self.tie(c, j)).unwrap_or(0.5);

        // Each block: the station it hangs from, where that is (relative to the confluence), and its nose direction.
        let mut placed: Vec<Option<(f64, DVec3, DVec3)>> = vec![None; blocks.len()];
        let mut queue = vec![head];
        match knot.filter(|&j| j < g.last) {
            Some(j) => {
                let cord = self.joints[j].cord * scale;
                let fore = blocks[head].1 == j;
                let other = if fore { head + 1 } else { head.saturating_sub(1) };
                let near = if fore { share } else { 1.0 - share };
                let s = if fore { self.eye(j + 1, j) } else { self.eye(j, j) };
                placed[head] = Some((attach, leg(1.0) * (cord * near), nose_of(head, attach)));
                if other != head {
                    placed[other] = Some((s, leg(-1.0) * (cord * (1.0 - near)), nose_of(other, s)));
                    queue.push(other);
                }
            }
            None => placed[head] = Some((attach, DVec3::ZERO, nose_of(head, attach))),
        }
        let mut beside = 1.0;
        while let Some(b) = queue.pop() {
            let Some((a, p, n)) = placed[b] else { continue };
            let (bf, bl) = blocks[b];
            let neighbours = [(bf > g.first).then(|| (bf - 1, b - 1)), (bl < g.last).then_some((bl, b + 1))];
            for (j, nb) in neighbours.into_iter().flatten() {
                if placed[nb].is_some() {
                    continue;
                }
                // Where the cord ties on this block and on the neighbour (each one's eye at the joint).
                let (mine, theirs) = if nb > b { (self.eye(j, j), self.eye(j + 1, j)) } else { (self.eye(j + 1, j), self.eye(j, j)) };
                let tie = p + n * (a - mine) * scale;
                let dir = if (mine - a).abs() < TOL {
                    beside = -beside;
                    leg(beside)
                } else {
                    -up
                };
                placed[nb] = Some((theirs, tie + dir * self.joints[j].cord * scale, nose_of(nb, theirs)));
                queue.push(nb);
            }
        }

        // The group's dry centre of mass rides the trajectory; the bodies sway about the confluence.
        let station = |sec: usize, st: f64| {
            let (a, p, n) = placed[block_of(sec)].unwrap_or((st, DVec3::ZERO, up));
            p + n * (a - st) * scale
        };
        let secs = g.first..=g.last;
        let mass: f64 = secs.clone().map(|i| self.sections[i].mass).sum();
        let centre = if mass > 0.0 {
            secs.clone().map(|i| station(i, self.sections[i].cg) * self.sections[i].mass).sum::<DVec3>() / mass
        } else {
            secs.clone().map(|i| station(i, (self.sections[i].fore + self.sections[i].aft) / 2.0)).sum::<DVec3>() / (g.last + 1 - g.first) as f64
        };
        let since = secs
            .clone()
            .filter(|&i| i < g.last)
            .filter_map(|j| step.open[j])
            .chain(hung.iter().filter_map(|&c| step.deployed[c].map(|d| d.0)))
            .fold(f64::NEG_INFINITY, f64::max);
        let dt = (t - since).max(0.0);
        let length = (centre.length() / scale).max(SWAY_MIN_LENGTH);
        let theta = SWAY_AMPLITUDE * (-dt / SWAY_TAU).exp() * ((G / length).sqrt() * dt).sin();
        let sway = DQuat::from_axis_angle(up.cross(side).try_normalize().unwrap_or(DVec3::Y), theta);
        let offset = pos - centre;

        for i in secs {
            let (a, p, n) = placed[block_of(i)].unwrap_or((self.sections[i].fore, DVec3::ZERO, up));
            let at = p + n * (a - self.sections[i].fore) * scale;
            let turn = DQuat::from_rotation_arc(q * DVec3::X, n);
            frame.sections[i] = (offset + sway * at, (sway * turn * q).normalize());
        }
        let trail = (up * TRAIL_ANGLE.cos() + side * TRAIL_ANGLE.sin()).normalize();
        for &c in &hung {
            if Some(c) == top {
                frame.canopies[c] = Some((offset, up));
                continue;
            }
            // On its cord at its tie, which hangs the cord there (the cord's ends are placed already), else at its section's end.
            let canopy = &self.canopies[c];
            let at = match (g.first..g.last).filter(|&j| tied(j) && knot != Some(j)).find_map(|j| self.tie(c, j).map(|share| (j, share))) {
                Some((j, share)) => {
                    let at = station(j, self.eye(j, j)).lerp(station(j + 1, self.eye(j + 1, j)), share);
                    frame.knots[j] = Some((offset + sway * at, share));
                    at
                }
                None => station(canopy.section, canopy.attach),
            };
            frame.canopies[c] = Some((offset + sway * at, trail));
        }
        if let Some(j) = knot.filter(|&j| j < g.last && tied(j)) {
            frame.knots[j] = Some((offset, share));
        }
    }
}

/// Where and how a group hangs: its trajectory's position and attitude, `up`, the time and the drawing scale.
#[derive(Debug, Clone, Copy)]
struct Hang {
    /// The trajectory's position (ENU).
    pos: DVec3,
    /// The trajectory's attitude.
    q: DQuat,
    /// Unit vector the rig hangs from (against the velocity).
    up: DVec3,
    /// Time (s).
    t: f64,
    /// Drawing scale.
    scale: f64,
}

/// When trajectory `src` ends: its landing, else its last sample; never for one with no samples.
pub(super) fn landed_at(result: &FlightResult, src: Src) -> f64 {
    events(result, src)
        .iter()
        .find(|e| e.kind == EventKind::Landing)
        .map(|e| e.t)
        .or_else(|| trajectory(result, src).last().map(|s| s.t))
        .unwrap_or(f64::INFINITY)
}

/// How far canopy deployed at `t_deploy` on trajectory `src` has filled at `t`: the share of the trajectory's
/// `recovery_cd_area` gain from just before the deployment to just before the trajectory's next event (or its end) reached by
/// `t`; 1 when nothing is gained.
pub(super) fn inflation(result: &FlightResult, src: Src, t_deploy: f64, t: f64) -> f64 {
    let samples = trajectory(result, src);
    let end = events(result, src)
        .iter()
        .filter(|e| e.t > t_deploy + 1e-6 && matches!(e.kind, EventKind::Deploy(_) | EventKind::Separation | EventKind::Landing))
        .map(|e| e.t)
        .fold(samples.last().map_or(t_deploy, |s| s.t + 1.0), f64::min);
    if t >= end {
        return 1.0;
    }
    let cda = |at: f64| field(samples, at, |s| s.recovery_cd_area);
    let before = cda(t_deploy - 1e-6);
    let after = cda(end - 1e-6);
    if after - before <= 1e-12 {
        return 1.0;
    }
    ((cda(t) - before) / (after - before)).clamp(0.0, 1.0)
}

/// Field `f` of the samples at `t`, interpolated linearly (clamped to the first and last sample); 0 without samples.
fn field(samples: &[Sample], t: f64, f: impl Fn(&Sample) -> f64) -> f64 {
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else { return 0.0 };
    if t <= first.t {
        return f(first);
    }
    if t >= last.t {
        return f(last);
    }
    let i = samples.partition_point(|s| s.t <= t);
    let (a, b) = (&samples[i - 1], &samples[i]);
    let k = if b.t > a.t { (t - a.t) / (b.t - a.t) } else { 0.0 };
    f(a) + (f(b) - f(a)) * k
}

/// Vector field `f` of the samples at `t`, interpolated like [`field`].
fn field3(samples: &[Sample], t: f64, f: impl Fn(&Sample) -> [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|j| field(samples, t, |s| f(s)[j]))
}

/// Ease-out over `0..1` (clamped): `1 - (1 - x)^2`.
fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x)
}

/// The quaternion of `[w, x, y, z]`, normalised (the identity for a zero one).
fn quat(a: [f64; 4]) -> DQuat {
    let q = DQuat::from_xyzw(a[1], a[2], a[3], a[0]);
    if q.length_squared() > 1e-24 {
        q.normalize()
    } else {
        DQuat::IDENTITY
    }
}

/// `q` as `[w, x, y, z]`.
fn wxyz(q: DQuat) -> [f64; 4] {
    [q.w, q.x, q.y, q.z]
}

/// Appends a cord from `a` to `b` of `paid` length to `out`: a parabola sagging towards the ground by as much as the slack
/// needs, and by [`TAUT_SAG`] of the span when taut.
fn sagged(a: DVec3, b: DVec3, paid: f64, out: &mut Vec<[f64; 3]>) {
    let span = b - a;
    let d = span.length();
    if d < 1e-9 {
        out.extend([a.to_array(), b.to_array()]);
        return;
    }
    let along = span / d;
    let slack = if paid > d { (3.0 * d * (paid - d) / 8.0).sqrt() } else { 0.0 };
    let sag = slack.max(TAUT_SAG * d);
    let down = (DVec3::NEG_Z - along * along.dot(DVec3::NEG_Z)).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector());
    for i in 0..=CORD_SEGMENTS {
        let k = i as f64 / CORD_SEGMENTS as f64;
        out.push((a.lerp(b, k) + down * (sag * 4.0 * k * (1.0 - k))).to_array());
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use bowshock_model::{DeployEvent, Deployment, MaterialId, MotorRef, NoseShape, PartKind, RadialKind};
    use bowshock_motors::MotorDb;
    use bowshock_sim::from_model::{sim_input, Phase};
    use bowshock_sim::Launch;

    /// The dual-deploy rocket of `write_the_dual_deploy_fixture`: nose | main bay + av bay (coupled) | booster, the main in the
    /// main bay at 152 m, the drogue in the booster at apogee, cords in both bays (`tethered`) or only the booster's.
    pub(in crate::simulate) fn dual(tethered: bool) -> Rocket {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
        let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
        let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
        r.set_name(main_bay, Some("Main bay".to_string()));
        r.set_name(av_bay, Some("Av bay".to_string()));
        r.set_name(booster, Some("Booster".to_string()));
        let fins = RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 };
        r.attach_radial(booster, 0.65 - 0.120, 0.0, 3, fins).unwrap();
        let mount = r
            .attach_internal(
                booster,
                0.30,
                InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 },
            )
            .unwrap();
        let chute = |d: f64, event: DeployEvent| InternalKind::Parachute {
            diameter: d,
            cd: 0.8,
            line_count: 6,
            line_length: d,
            line_material: MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.15,
            packed_diameter: None,
            deploy: Deployment { event, delay: 0.0 },
        };
        let main = r.attach_internal(main_bay, 0.04, chute(0.9144, DeployEvent::Altitude(152.4))).unwrap();
        let drogue = r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
        r.set_name(main, Some("Main".to_string()));
        r.set_name(drogue, Some("Drogue".to_string()));
        if tethered {
            r.attach_internal(main_bay, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
        }
        r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
        let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        r.move_internal(coupler, av_bay, -0.1).unwrap();
        let id = r.active_config_id();
        r.set_motor(id, mount, Some(MotorRef::new("H128W", "AeroTech"))).unwrap();
        r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
        r.set_motor_delay(id, mount, 8.0).unwrap();
        r
    }

    /// `rocket` flown with the bundled motors in calm air.
    pub(in crate::simulate) fn fly(rocket: &Rocket) -> FlightResult {
        let input = sim_input(rocket, &MotorDb::bundled(), Phase::Full, Launch::default()).expect("the rocket flies");
        bowshock_sim::simulate(&input)
    }

    /// Time of the main track's deployment of `name`.
    pub(in crate::simulate) fn deploy_time(result: &FlightResult, name: &str) -> f64 {
        result.trajectory.events.iter().find(|e| e.kind == EventKind::Deploy(name.to_string())).map(|e| e.t).expect("it deploys")
    }

    /// Where `station` of `body` is.
    fn at(body: &BodyPose, station: f64, scale: f64) -> DVec3 {
        DVec3::from_array(body.position) + (quat(body.attitude) * DVec3::X) * (body.pivot - station) * scale
    }

    /// The airframe stations `body` runs between: its first section's fore end and its last section's aft end.
    fn ends(rig: &Rig, body: &BodyPose) -> (f64, f64) {
        let first = rig.sections.iter().find(|s| s.parts.0 as u32 == body.parts.0).expect("its first section");
        let last = rig.sections.iter().find(|s| s.parts.1 as u32 == body.parts.1).expect("its last section");
        (first.fore, last.aft)
    }

    /// The body ending at joint `j` (fore of it) and the one starting there (aft of it).
    fn either_side<'p>(rig: &Rig, pose: &'p Pose, j: usize) -> (&'p BodyPose, &'p BodyPose) {
        let fore = pose.bodies.iter().find(|b| b.parts.1 == rig.sections[j].parts.1 as u32).expect("a body ends at the joint");
        let aft = pose.bodies.iter().find(|b| b.parts.0 == rig.sections[j + 1].parts.0 as u32).expect("a body starts at the joint");
        (fore, aft)
    }

    #[test]
    fn the_rig_follows_the_plan() {
        let rocket = dual(true);
        let rig = rig(&rocket);
        assert_eq!(rig.sections.len(), 3, "nose | main bay to av bay | booster: {:?}", rig.sections);
        assert_eq!(rig.joints.len(), 2);
        assert!(rig.joints.iter().all(|j| j.tethered && (j.cord - 3.0).abs() < 1e-9), "{:?}", rig.joints);
        assert_eq!(rig.motor_sections, vec![2], "the booster holds the motor mount");
        let names: Vec<&str> = rig.canopies.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Main", "Drogue"]);
        let main = &rig.canopies[0];
        assert_eq!((main.lines, main.section), (6, 1));
        assert!((main.attach - rig.eye(1, 0)).abs() < 1e-9 && (main.attach - rig.joints[0].station).abs() < 1e-9, "the main comes out of the nose joint");
    }

    #[test]
    fn before_deployment_one_whole_body_follows_the_trajectory() {
        let rocket = dual(true);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let t = result.summary.time_to_apogee / 2.0;
        let s = sample_at(&result.trajectory.samples, t).unwrap();
        let pose = pose(&rig, &result, t, 2.0);
        assert_eq!(pose.bodies.len(), 1);
        let b = pose.bodies[0];
        assert_eq!(b.parts, (0, rocket.parts().len() as u32 - 1), "the whole rocket");
        assert!((b.pivot - s.cg).abs() < 1e-12);
        assert!((DVec3::from_array(b.position) - DVec3::from_array(s.position)).length() < 1e-9);
        assert!(quat(b.attitude).dot(quat(s.attitude)).abs() > 1.0 - 1e-12);
        assert!(pose.canopies.is_empty() && pose.cords.is_empty() && pose.puffs.is_empty());
    }

    #[test]
    fn the_flame_burns_aft_while_there_is_thrust() {
        let rocket = dual(true);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let burning = pose(&rig, &result, 0.5, 1.0);
        let flame = burning.flame.expect("the motor burns at 0.5 s");
        let nose = quat(burning.bodies[0].attitude) * DVec3::X;
        assert!((DVec3::from_array(flame.dir) + nose).length() < 1e-9, "the flame points aft");
        assert!(flame.length > 0.0 && flame.length <= rig.length + 1e-9);
        let tail = at(&burning.bodies[0], rig.length, 1.0);
        assert!((DVec3::from_array(flame.nozzle) - tail).length() < 1e-9, "from the aft end");
        assert!(pose(&rig, &result, result.summary.time_to_apogee, 1.0).flame.is_none());
    }

    #[test]
    fn a_tethered_opening_pays_the_cord_out() {
        let rocket = dual(true);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let scale = 3.0;
        let drogue = deploy_time(&result, "Drogue");
        let fresh = pose(&rig, &result, drogue + 0.1, scale);
        assert!(!fresh.puffs.is_empty(), "an ejection puff");
        let (near, far) = (rig.eye(1, 1), rig.eye(2, 1));
        let (fore, aft) = either_side(&rig, &fresh, 1);
        let start = (at(fore, near, scale) - at(aft, far, scale)).length();
        let later = pose(&rig, &result, drogue + 2.0, scale);
        assert!(later.bodies.len() >= 2 && later.puffs.is_empty());
        let (fore, aft) = either_side(&rig, &later, 1);
        let apart = (at(fore, near, scale) - at(aft, far, scale)).length();
        assert!(start < apart, "the cord pays out: {start} then {apart}");
        assert!(apart <= rig.joints[1].cord * scale + 1e-6, "{apart} m apart on a {} m cord", rig.joints[1].cord * scale);
        assert_eq!(later.cords.len(), 1, "the booster's cord");
    }

    #[test]
    fn under_canopy_the_confluence_is_above_the_bodies() {
        let rocket = dual(true);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        for t in [deploy_time(&result, "Drogue") + 3.0, deploy_time(&result, "Main") + 5.0] {
            let pose = pose(&rig, &result, t, 1.0);
            let top = pose.canopies.iter().max_by(|a, b| a.radius.total_cmp(&b.radius)).expect("a canopy");
            for b in &pose.bodies {
                let (fore, aft) = ends(&rig, b);
                for station in [fore, aft] {
                    assert!(top.confluence[2] > at(b, station, 1.0).z, "at {t} s {} is above {b:?}", top.name);
                }
            }
        }
        let late = pose(&rig, &result, deploy_time(&result, "Main") + 5.0, 1.0);
        assert_eq!(late.bodies.len(), 3);
        assert_eq!(late.cords.len(), 2);
        assert_eq!(late.canopies.len(), 2);
    }

    /// Under a drogue the kinematic layout ties it on the cord a [`TIE`] from the booster: the booster's end hangs above the
    /// other side's, and the cord runs through the confluence.
    #[test]
    fn under_a_drogue_the_two_sides_hang_apart_on_its_cord() {
        let rocket = dual(true);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let drogue = rig.canopies.iter().position(|c| c.name == "Drogue").unwrap();
        let cord = rig.joints[1].cord;
        assert_eq!(rig.canopies[drogue].section, 2, "the drogue hangs from the booster, aft of the joint");
        assert_eq!(rig.tie(drogue, 1), Some(1.0 - TIE), "tied near the booster's end of the cord");
        let pose = pose(&rig, &result, deploy_time(&result, "Drogue") + 3.0, 1.0);
        let (upper, booster) = either_side(&rig, &pose, 1);
        let (upper, booster) = (at(upper, rig.eye(1, 1), 1.0), at(booster, rig.eye(2, 1), 1.0));
        let confluence = DVec3::from_array(pose.canopies.iter().find(|c| c.name == "Drogue").unwrap().confluence);
        assert!(((confluence - booster).length() - TIE * cord).abs() < 1e-6, "{} m from the booster", (confluence - booster).length());
        assert!(((confluence - upper).length() - (1.0 - TIE) * cord).abs() < 1e-6, "{} m from the av bay", (confluence - upper).length());
        let apart = booster.z - upper.z;
        assert!(apart > 0.35 * cord, "the booster's end hangs only {apart} m above the av bay's on a {cord} m cord");
        let points: Vec<DVec3> = pose.cords[0].points.iter().map(|p| DVec3::from_array(*p)).collect();
        assert!(points.iter().any(|p| p.distance(confluence) < 1e-9), "the cord runs through the drogue's confluence");
    }

    #[test]
    fn inflation_runs_from_nothing_to_full() {
        let rocket = dual(true);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let main = deploy_time(&result, "Main");
        let inflation = |t: f64| pose(&rig, &result, t, 1.0).canopies.iter().find(|c| c.name == "Main").map(|c| c.inflation);
        assert_eq!(inflation(main - 0.01), None, "not out yet");
        assert!(inflation(main).unwrap() < 1e-6);
        let filling = inflation(main + 0.1).unwrap();
        assert!(filling > 0.0 && filling < 1.0, "{filling}");
        assert!((inflation(main + 4.0).unwrap() - 1.0).abs() < 1e-9);
        let drogue = pose(&rig, &result, main + 4.0, 1.0);
        assert!(drogue.canopies.iter().all(|c| (c.inflation - 1.0).abs() < 1e-9), "the drogue stays full");
    }

    #[test]
    fn after_landing_everything_lies_on_the_ground_deflated() {
        for tethered in [true, false] {
            let rocket = dual(tethered);
            let (rig, result) = (rig(&rocket), fly(&rocket));
            let landing = landed_at(&result, Src::Main).max((0..result.branches.len()).map(|i| landed_at(&result, Src::Branch(i))).fold(0.0, f64::max));
            for scale in [1.0, 4.0] {
                for t in [landing - 0.2, landing + 0.3, landing + 5.0] {
                    let pose = pose(&rig, &result, t, scale);
                    let mut points: Vec<[f64; 3]> = pose.cords.iter().flat_map(|c| c.points.iter()).copied().collect();
                    points.extend(pose.canopies.iter().map(|c| c.confluence));
                    for b in &pose.bodies {
                        let (fore, aft) = ends(&rig, b);
                        points.extend([b.position, at(b, fore, scale).to_array(), at(b, aft, scale).to_array()]);
                    }
                    assert!(points.iter().all(|p| p[2] >= -1e-6), "at {t} s (scale {scale}) something is under the ground: {points:?}");
                }
                let rest = pose(&rig, &result, landing + 5.0, scale);
                assert!(rest.canopies.iter().all(|c| c.inflation == 0.0), "{:?}", rest.canopies);
                for b in &rest.bodies {
                    let nose = quat(b.attitude) * DVec3::X;
                    assert!(nose.z.abs() < 1e-9, "lying flat: {nose}");
                    assert!(b.position[2] > 0.0 && b.position[2] <= rig.length * scale, "on the ground: {b:?}");
                }
            }
        }
    }

    #[test]
    fn an_untethered_body_flies_its_own_branch() {
        let rocket = dual(false);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let branch = result.branches.iter().position(|b| b.kind == BranchKind::Body).expect("the nose comes down on its own");
        let main = deploy_time(&result, "Main");
        let line = timeline(&rig, &result);
        let step = &line.steps[line.step_at(main + 1.0)];
        assert!(step.groups.iter().any(|g| g.src == Src::Branch(branch)), "{:?} vs {}", step.groups, result.branches[branch].name);
        let t = main + 10.0;
        let pose = pose(&rig, &result, t, 1.0);
        let nose = pose.bodies.iter().find(|b| b.parts.0 == rig.sections[0].parts.0 as u32).unwrap();
        let there = DVec3::from_array(sample_at(&result.branches[branch].trajectory.samples, t).unwrap().position);
        let here = DVec3::from_array(sample_at(&result.trajectory.samples, t).unwrap().position);
        let cg = at(nose, rig.sections[0].cg, 1.0);
        assert!((cg - there).length() < 3.0, "the nose is by its branch: {cg} vs {there}");
        assert!((cg - there).length() < (cg - here).length());
    }

    /// A two-stage rocket with dual deploy around an av bay in each stage. Sustainer: nose | payload bay (drogue at apogee, no
    /// cord) | sustainer band (av bay) | sustainer tube (main at 200 m, cord, motor). Booster: booster band (av bay) | booster
    /// bay (booster main at apogee, no cord) | booster tube (motor, fins).
    pub(in crate::simulate) fn two_stage_dual() -> Rocket {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let tube = |r: &mut Rocket, i: usize, length: f64, name: &str| {
            let id = r.insert(i, PartKind::BodyTube { length, diameter: 0.0762 }).unwrap();
            r.set_name(id, Some(name.to_string()));
            id
        };
        let band = |r: &mut Rocket, i: usize, name: &str| {
            let id = tube(r, i, 0.025, name);
            let cp = r.attach_internal(id, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
            r.move_internal(cp, id, -0.1375).unwrap();
            let altimeter = InternalKind::MassComponent { mass: 0.15, length: 0.02, diameter: Some(0.03), role: bowshock_model::MassRole::Altimeter };
            r.attach_internal(id, 0.0, altimeter).unwrap();
        };
        let chute = |r: &mut Rocket, parent, offset: f64, d: f64, event: DeployEvent, name: &str| {
            let kind = InternalKind::Parachute {
                diameter: d,
                cd: 0.8,
                line_count: 6,
                line_length: d,
                line_material: MaterialId::BRAIDED_NYLON_2MM,
                packed_length: 0.15,
                packed_diameter: None,
                deploy: Deployment { event, delay: 0.0 },
            };
            let id = r.attach_internal(parent, offset, kind).unwrap();
            r.set_name(id, Some(name.to_string()));
        };
        let mount = InternalKind::InnerTube { outer_diameter: 0.032, thickness: 0.0015, length: 0.25, motor_mount: true, overhang: 0.0 };
        let fins = RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.00318 };
        let payload = tube(&mut r, 1, 0.6, "Payload bay");
        band(&mut r, 2, "Sustainer band");
        let sustainer = tube(&mut r, 3, 0.8, "Sustainer tube");
        band(&mut r, 4, "Booster band");
        let bay = tube(&mut r, 5, 0.4, "Booster bay");
        let booster = tube(&mut r, 6, 0.6, "Booster tube");
        chute(&mut r, payload, 0.4, 0.4, DeployEvent::Apogee, "Drogue");
        chute(&mut r, sustainer, 0.2, 0.9, DeployEvent::Altitude(200.0), "Main");
        r.attach_internal(sustainer, 0.1, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
        chute(&mut r, bay, 0.05, 0.7, DeployEvent::Apogee, "Booster main");
        let upper = r.attach_internal(sustainer, 0.55, mount.clone()).unwrap();
        let lower = r.attach_internal(booster, 0.35, mount).unwrap();
        r.attach_radial(sustainer, 0.68, 0.0, 3, fins.clone()).unwrap();
        r.attach_radial(booster, 0.48, 0.0, 3, fins).unwrap();
        let id = r.active_config_id();
        for m in [upper, lower] {
            r.set_motor(id, m, Some(MotorRef::new("H128W", "AeroTech"))).unwrap();
        }
        r
    }

    #[test]
    fn each_stage_comes_apart_on_its_own_trajectories() {
        let rocket = two_stage_dual();
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let names: Vec<(&str, usize)> = rig.sections.iter().map(|s| (s.name.as_str(), s.stage)).collect();
        assert_eq!(
            names,
            [("Nose cone to Payload bay", 1), ("Sustainer band", 1), ("Sustainer tube", 1), ("Booster band", 0), ("Booster bay to Booster tube", 0)]
        );
        let stages: Vec<Option<usize>> = rig.joints.iter().map(|j| j.stage).collect();
        assert_eq!(stages, [None, None, Some(0), None], "the stage separation between the sustainer tube and the booster band");
        let tied: Vec<bool> = rig.joints.iter().map(|j| j.tethered).collect();
        assert_eq!(tied, [false, true, false, false], "only the main's joint has a cord");
        assert_eq!(rig.motor_sections, vec![4, 2]);

        let branch = |name: &str| result.branches.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no branch {name}"));
        let (booster, band, nose) = (branch("Booster"), branch("Booster band"), branch("Nose cone to Payload bay + Drogue"));
        let line = timeline(&rig, &result);
        let end = line.steps.last().unwrap();
        let srcs: Vec<(usize, usize, Src)> = end.groups.iter().map(|g| (g.first, g.last, g.src)).collect();
        assert_eq!(srcs, [(0, 0, Src::Branch(nose)), (1, 2, Src::Main), (3, 3, Src::Branch(band)), (4, 4, Src::Branch(booster))]);
        // Right after the stage separation the booster flies its branch whole, the sustainer the main track.
        let sep = result.trajectory.events.iter().find(|e| e.kind == EventKind::Separation).map(|e| e.t).unwrap();
        let after = &line.steps[line.step_at(sep + 0.01)];
        assert_eq!(after.groups.iter().map(|g| (g.first, g.last, g.src)).collect::<Vec<_>>(), [(0, 2, Src::Main), (3, 4, Src::Branch(booster))]);
        assert_eq!(rig.main_section(after), 2, "the sustainer's motor section leads once the booster is gone");

        // While they fly, every body is by its own trajectory and nearer it than any other piece's in the air: just after the
        // booster splits (sustainer whole, booster band, booster) and after the drogue lets the nose go.
        let booster_main = result.branches[booster].trajectory.events.iter().find(|e| e.kind == EventKind::Deploy("Booster main".to_string())).unwrap().t;
        for (t, count) in [(booster_main + 3.0, 3), (deploy_time(&result, "Drogue") + 5.0, 4)] {
            let pose = pose(&rig, &result, t, 1.0);
            assert_eq!(pose.bodies.len(), count, "at {t} s: {:?}", pose.bodies);
            for b in &pose.bodies {
                let src = b.branch.map_or(Src::Main, Src::Branch);
                let (fore, aft) = ends(&rig, b);
                let mid = (fore + aft) / 2.0;
                let here = at(b, mid, 1.0);
                let near = |src: Src| sample_at(trajectory(&result, src), t).map_or(f64::INFINITY, |s| (DVec3::from_array(s.position) - here).length());
                let own = near(src);
                assert!(own < 5.0, "at {t} s {b:?} is {own} m off its trajectory");
                let flying = |s: &Src| landed_at(&result, *s) > t && trajectory(&result, *s).first().is_some_and(|f| f.t <= t);
                for other in [Src::Main, Src::Branch(booster), Src::Branch(band), Src::Branch(nose)].into_iter().filter(|o| *o != src).filter(flying) {
                    assert!(own < near(other), "at {t} s {b:?} is nearer {other:?} than its own trajectory");
                }
            }
            assert!(pose.cords.is_empty(), "the main's joint has not opened yet");
        }
        let late = super::pose(&rig, &result, deploy_time(&result, "Main") + 5.0, 1.0);
        assert_eq!(late.cords.len(), 1);
        assert_eq!(late.cords[0].branch, None, "on the main track");
        let (fore, aft) = either_side(&rig, &late, 1);
        assert_eq!((fore.branch, aft.branch), (None, None));
        assert!((at(fore, rig.eye(1, 1), 1.0) - at(aft, rig.eye(2, 1), 1.0)).length() <= rig.joints[1].cord + 1e-6);
    }

    /// An avionics bay is its switch band with the coupler mounted in it: it draws just the band (with the coupler), reaches
    /// as far as the coupler's shoulders, and its cords are tied at their bulkheads; the tubes either side end at the joints.
    #[test]
    fn an_avionics_bay_reaches_and_is_tied_at_its_coupler_shoulders() {
        let rocket = two_stage_dual();
        let rig = rig(&rocket);
        let band = &rig.sections[1];
        assert_eq!(band.name, "Sustainer band");
        assert_eq!(band.parts, (2, 2), "the band alone (nose, payload bay, band, ...), its coupler drawn with it");
        assert!(
            band.extent.0 < band.fore - 0.1 && band.extent.1 > band.aft + 0.1,
            "the shoulders reach out of the band: {:?} vs {}..{}",
            band.extent,
            band.fore,
            band.aft
        );
        assert_eq!((rig.eye(1, 0), rig.eye(1, 1)), band.extent, "the cords tie at the coupler's bulkheads");
        let tube = &rig.sections[2];
        assert_eq!(tube.extent, (tube.fore, tube.aft), "nothing reaches out of the sustainer tube");
        assert_eq!(rig.eye(2, 1), rig.joints[1].station);
        let parts: Vec<(usize, usize)> = rig.sections.iter().map(|s| s.parts).collect();
        assert!(parts.windows(2).all(|w| w[1].0 == w[0].1 + 1) && parts[0].0 == 0 && parts[parts.len() - 1].1 + 1 == rocket.parts().len(), "{parts:?}");
    }
}
