//! The recovery rig of the 3D replay: where each airframe piece, canopy and shock cord is at a moment of a recorded flight, worked out kinematically
//! from its trajectories and the document's recovery plan and stages; it stages the flight and never changes it.

mod build;
mod groups;
mod layout;
mod math;
mod pose;
#[cfg(test)]
pub(super) mod tests;
mod timeline;

use std::sync::Arc;

use bowshock_sim::terrain::Terrain;

pub use build::rig;
#[cfg(test)]
pub use pose::CordPose;
pub(super) use pose::PUFF_LIFE;
pub use pose::{pose, BodyPose, CanopyPose, FlamePose, Pose, Puff};
pub(super) use timeline::{inflation, landed_at, timeline, trajectory};

/// Stations closer than this (m) are the same station.
const TOL: f64 = 1e-6;
/// Time (s) a change of the rig takes to blend from the previous layout: the cords pay out over it.
const BLEND: f64 = 0.5;
/// Share of a tethered joint's cord between a canopy that comes out there and the section it hangs from: it is tied near that section, so the two sides
/// hang half the cord apart, one above the other.
pub(super) const TIE: f64 = 0.25;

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

/// A run of airframe the rig moves as one: a recovery-plan section, else a stage, else the whole rocket.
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
    /// Stations of its fore-most and aft-most points as a separate piece: its airframe's ends, or beyond where something it holds reaches out (an avionics
    /// bay's coupler shoulders); its collision capsule spans them and a cord is tied at its end (see [`Rig::eye`]).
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

/// Where two sections part: at a device's deployment or, for a stage separation, at its separation event.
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
    /// Energy (J) the joint's ejection charge gives the two sides as they part (`Rocket::joint_ejection` of the part just aft of the
    /// joint); `None` for a stage separation, and for a recovery joint the model cannot work an ejection out for.
    pub(super) ejection: Option<f64>,
}

/// A recovery device (or a joint's own separation charge) as the simulation's recovery list has it.
#[derive(Debug, Clone, PartialEq)]
struct Device {
    /// The name its `EventKind::Deploy` carries.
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

/// Sections still tied together (by a closed or tethered joint), flying one trajectory.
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
pub(super) struct Step {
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
