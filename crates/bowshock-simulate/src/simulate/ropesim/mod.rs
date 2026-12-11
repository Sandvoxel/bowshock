//! Visual rope and cloth simulation of the 3D replay: position-based dynamics of cords, shroud lines, canopy fabric and the opened
//! sections around the recorded flight. It never changes the flight, only adds the relative motion of its pieces.

use std::sync::atomic::AtomicU64;
use std::sync::Arc;

use bowshock_sim::FlightResult;
use glam::{DQuat, DVec3};

use self::air::Track;
use self::mesh::CanopyMesh;
use self::topology::Topology;
use super::rig::{BodyPose, FlamePose, Puff, Rig, Step};

mod air;
mod constraints;
mod forces;
mod frame;
mod mesh;
mod sim;
#[cfg(test)]
mod tests;
mod topology;
mod transition;

/// Length of a simulation step (s).
const DT: f64 = 1.0 / 240.0;
/// Steps between snapshots (0.5 s): [`Baked::frame_at`] steps at most this many.
const SNAP_EVERY: u64 = 120;
/// Constraint passes per step.
const ITERATIONS: usize = 2;
/// How long (s) the bake runs past the last landing, for everything to settle.
const TAIL: f64 = 3.0;
/// Standard gravity (m/s^2).
const GRAVITY: f64 = 9.80665;
/// Speed (m/s) at which the two sides of a stage separation part along the axis: the model has no charge to work a stage's
/// separation from (a recovery joint's sides part at the speed its ejection charge's energy gives, see [`transition::separation`]).
const STAGE_KICK: f64 = 3.0;
/// Segments of a shock cord.
const CORD_SEGMENTS: usize = 20;
/// Segments of a shroud line.
const LINE_SEGMENTS: usize = 3;
/// Mass of a shock cord per metre (kg/m).
const CORD_DENSITY: f64 = 0.03;
/// Mass of a shroud line per metre (kg/m).
const LINE_DENSITY: f64 = 0.005;
/// Mass of canopy fabric per square metre (kg/m^2): heavier than ripstop, which keeps the light cloth steady.
const FABRIC_DENSITY: f64 = 0.15;
/// Width of a shock cord (m), for its drag.
const CORD_WIDTH: f64 = 0.01;
/// Width of a shroud line (m), for its drag.
const LINE_WIDTH: f64 = 0.003;
/// Drag coefficient of a rope across the flow.
const ROPE_CD: f64 = 1.2;
/// Polar angle (rad, 80 degrees) of the skirt on the inflated dome: a mouth radius of about 0.35 flat diameters.
const DOME_ANGLE: f64 = 1.40;
/// Size of a canopy just out of the bag, as a share of its inflated size.
const PACK: f64 = 0.04;
/// Normal-force coefficient of a canopy triangle.
const NORMAL_CD: f64 = 1.0;
/// Share of a parachute's drag area its bag drag (the isotropic drag on its fabric) has.
const BAG_SHARE: f64 = 0.1;
/// Least share of its island's dry mass the fabric of its canopies weighs together, shared among them by drag area: about what
/// real canopies weigh, and it keeps the cloth from being flung about by the air.
const CLOTH_SHARE: f64 = 0.05;
/// Rate (1/s) at which rope and fabric particles' motion relative to their island is damped: a little, for numerical calm,
/// not so much that a canopy's swing dies before the air can drive it.
const DAMPING: f64 = 0.5;
/// Fastest (m/s) a rope or fabric particle moves relative to its island.
const MAX_RELATIVE: f64 = 60.0;
/// Largest change of velocity (m/s) the air gives a fabric particle in one step: a canopy torn out at high speed stays in one
/// piece.
const MAX_GUST: f64 = 10.0;
/// Share of its horizontal motion a particle on the ground loses each step.
const FRICTION: f64 = 0.5;
/// Time constant (s) of the air forces fading out after landing.
const LANDED_FADE: f64 = 0.4;
/// Speed (m/s) added along `+z` to the reversed air velocity to find which way a fresh canopy streams.
const UP_BIAS: f64 = 3.0;
/// Radius (m) of the coil a fresh cord is packed in.
const COIL: f64 = 0.01;
/// Lightest a stick weighs (kg).
const MIN_MASS: f64 = 1e-3;
/// Shortest a stick is (m).
const MIN_LENGTH: f64 = 1e-3;
/// Drag coefficient of a section end-on, on its widest cross-section.
const AXIAL_CD: f64 = 0.8;
/// Drag coefficient of a section side-on, on its body silhouette and its fins' planform.
const CROSS_CD: f64 = 1.2;
/// Largest change of velocity (m/s) the air gives a point of a section in one step.
const MAX_BODY_GUST: f64 = 2.0;
/// Share of its fins' span a section's collision capsule takes in beyond its body radius.
const FIN_ALLOWANCE: f64 = 0.25;
/// How far (m) fabric keeps off a section's surface: its thickness and some, so triangles do not cut through between vertices.
const CLOTH_PAD: f64 = 0.01;
/// How far (m) a rope keeps off a section's surface: its radius.
const ROPE_PAD: f64 = 0.004;
/// Furthest (m) two sections are pushed apart in one pass, so an overlap resolves without a kick.
const MAX_PUSH: f64 = 0.03;
/// Passes over an island's pairs of sections each time contacts are resolved: a stack (sections falling onto one that
/// landed upright, in still air all in one column) needs a few for each push not to drive the one below into the next.
const SECTION_PASSES: usize = 4;
/// Share of the sliding at a contact with a section taken away each step.
const CONTACT_FRICTION: f64 = 0.3;
/// Angle of attack (rad, 15 degrees) at which a round canopy's side force changes sign: below it the force leans it further
/// over (a hemispherical canopy is statically unstable near zero), beyond it pushes it back.
const TRIM_ANGLE: f64 = 0.26;
/// Scale of a canopy's side force on its drag: `SIDE_CN sin a (t^2 - a^2) / (t^2 + a^2)` of `q Cd A` at angle of attack `a`
/// (`t` = [`TRIM_ANGLE`]). Near zero it outgrows the line pull-back, so the canopy leans out to about 5 degrees and cones there.
const SIDE_CN: f64 = 1.3;
/// Share of a canopy's drag that turns it about its axis (lines of slightly unequal length): it rotates slowly.
const SPIN_CN: f64 = 0.01;
/// Angle (rad, 20 degrees) by which a turning canopy's side force is turned about the flow (a Magnus-like cross force of its
/// spin), so the direction it leans in creeps round: it cones instead of leaning one way.
const CONE: f64 = 0.35;
/// Share by which a filled canopy's mouth pressure swells and slackens as it breathes.
const BREATH: f64 = 0.08;
/// A canopy breathes at this rate (Hz) over the square root of its diameter (m): about 1 Hz for a 1 m canopy.
const BREATH_RATE: f64 = 1.0;
/// Gust waves of a flight's turbulence.
const GUST_MODES: usize = 8;
/// Shortest and longest gust wavelength (m).
const GUST_WAVELENGTHS: (f64, f64) = (2.0, 150.0);
/// How far (s) either side of a sample the recorded wind is averaged to find its slow part; the rest is its gusts.
const GUST_WINDOW: f64 = 3.0;

/// What the replay draws of a flight's rig at one moment, in east-north-up metres, everything of an island drawn `scale` times
/// life size about the island's place on its trajectory (see [`Baked::frame_at`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SimFrame {
    /// The time (s).
    pub t: f64,
    /// Every piece of airframe in the air or on the ground.
    pub bodies: Vec<BodyPose>,
    /// Every canopy that has come out.
    pub canopies: Vec<ClothFrame>,
    /// Shock cords and shroud lines.
    pub ropes: Vec<RopeFrame>,
    /// The motor's flame, as `rig::pose` has it.
    pub flame: Option<FlamePose>,
    /// Ejection puffs, as `rig::pose` has them.
    pub puffs: Vec<Puff>,
}

/// A canopy's fabric: its vertices, drawn with the triangles of [`Baked::canopy_triangles`].
#[derive(Debug, Clone, PartialEq)]
pub struct ClothFrame {
    /// The device's name.
    pub name: String,
    /// The canopy's index, for [`Baked::canopy_triangles`].
    pub canopy: usize,
    /// The branch (`FlightResult::branches` index) of the piece it hangs from; `None` on the flight's own trajectory.
    pub branch: Option<usize>,
    /// Vertex positions (ENU, m).
    pub positions: Vec<[f32; 3]>,
    /// Unit vertex normals, pointing out of the canopy (away from the air it holds).
    pub normals: Vec<[f32; 3]>,
}

/// What a rope is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RopeKind {
    /// A shock cord between two sections.
    Cord,
    /// A canopy's shroud line.
    Line,
}

/// A rope's polyline.
#[derive(Debug, Clone, PartialEq)]
pub struct RopeFrame {
    /// Its points, end to end (ENU, m).
    pub points: Vec<[f32; 3]>,
    /// Cord or line.
    pub kind: RopeKind,
    /// The branch of the pieces it ties (see [`ClothFrame::branch`]).
    pub branch: Option<usize>,
    /// Its rest length (m, life size).
    pub rest: f64,
}

/// The static part of a flight's rig simulation: the rig, the flight, its topologies and its trajectories, and the stepping.
#[derive(Debug)]
pub struct RigSim {
    /// The rig.
    rig: Rig,
    /// The flight.
    result: Arc<FlightResult>,
    /// The rig's changes over the flight (`rig::timeline`); empty when there is nothing to simulate.
    steps: Vec<Step>,
    /// By trajectory: the main track, then each branch.
    tracks: Vec<Track>,
    /// By canopy: its mesh.
    meshes: Vec<Arc<CanopyMesh>>,
    /// By step of [`steps`](Self::steps): the particles and constraints, `None` while every group is rigid.
    topologies: Vec<Option<Topology>>,
    /// The last step index the bake reaches.
    end: u64,
    /// The air pushes the sections (off only to compare against).
    body_drag: bool,
}

/// A flight's rig simulated once, with a snapshot every [`SNAP_EVERY`] steps.
#[derive(Debug)]
pub struct Baked {
    /// The simulation.
    sim: RigSim,
    /// Snapshot `i` is at step `i * SNAP_EVERY`.
    snapshots: Vec<Snapshot>,
    /// Tells bakes apart, for [`Cursor`].
    id: u64,
}

/// A live simulation state for playback: it steps forward from where it is while `t` moves forward by little, and restores a
/// snapshot when `t` goes back or jumps.
#[derive(Debug, Default)]
pub struct Cursor {
    /// The bake the state belongs to (0 for none).
    bake: u64,
    /// The state.
    state: Option<State>,
}

/// The source of [`Baked::id`].
static NEXT_BAKE: AtomicU64 = AtomicU64::new(1);

/// The simulation at one step.
#[derive(Debug, Clone, Default)]
struct State {
    /// Step index: the time is `n * DT`.
    n: u64,
    /// The rig's timeline step in force.
    k: usize,
    /// By particle: position (ENU, m).
    x: Vec<DVec3>,
    /// By particle: velocity (m/s).
    v: Vec<DVec3>,
    /// By stick: attitude, turning body vectors (x along the nose) into ENU.
    q: Vec<DQuat>,
    /// Scratch: positions at the start of the step.
    prev: Vec<DVec3>,
    /// By joint: its two sides have come clear of each other since it opened; [`constraints::collide`] leaves the pair alone until
    /// then (a coupler's shoulders start inside the tubes they slide out of). Missing entries count as clear.
    parted: Vec<bool>,
    /// Scratch, by particle: the lowest it may go this step: its floor above the ground under it ([`RigSim::lows`]).
    low: Vec<f64>,
}

/// A state stored compactly: positions relative to their island's trajectory, in `f32`.
#[derive(Debug, Clone)]
struct Snapshot {
    /// Step index.
    n: u64,
    /// Timeline step.
    k: usize,
    /// By particle: position less its island's trajectory position.
    x: Vec<[f32; 3]>,
    /// By particle: velocity.
    v: Vec<[f32; 3]>,
    /// By stick: attitude `[x, y, z, w]`.
    q: Vec<[f32; 4]>,
    /// By joint: [`State::parted`].
    parted: Vec<bool>,
}

impl Baked {
    /// The rig at time `t` (s) with every island drawn `scale` times life size about its place on its trajectory; flame, puffs and
    /// rigid bodies as `rig::pose` draws them. Restores the snapshot before `t` and steps on; times past the bake show its end.
    pub fn frame_at(&self, t: f64, scale: f64) -> SimFrame {
        Cursor::default().advance_to(self, t, scale)
    }

    /// The triangles (indices into [`ClothFrame::positions`], three per triangle, wound so the normal points out of the canopy)
    /// of canopy `canopy`.
    pub fn canopy_triangles(&self, canopy: usize) -> &[u32] {
        self.sim.meshes.get(canopy).map_or(&[], |m| &m.indices)
    }

    /// The time (s) the bake runs to.
    pub fn end(&self) -> f64 {
        self.sim.end as f64 * DT
    }

    /// The step index of the state shown at `t`.
    fn target(&self, t: f64) -> u64 {
        if t > 0.0 {
            ((t / DT).floor() as u64).min(self.sim.end)
        } else {
            0
        }
    }

    /// The state at step `n` restored from its snapshot (the snapshot before it).
    fn restored(&self, n: u64) -> State {
        let i = ((n / SNAP_EVERY) as usize).min(self.snapshots.len().saturating_sub(1));
        self.snapshots.get(i).map_or_else(State::default, |snap| self.sim.restore(snap))
    }

    /// Advances `s` by one step as the bake did: on a snapshot's step it takes the snapshot's copy.
    fn step(&self, s: &mut State) {
        self.sim.advance(s);
        if s.n.is_multiple_of(SNAP_EVERY) {
            if let Some(snap) = self.snapshots.get((s.n / SNAP_EVERY) as usize) {
                let prev = std::mem::take(&mut s.prev);
                *s = self.sim.restore(snap);
                s.prev = prev;
            }
        }
    }
}

impl Cursor {
    /// The rig at `t` as [`Baked::frame_at`] draws it, stepping on from the live state when `t` is ahead of it and no
    /// further than the snapshot before `t` would be, else restoring that snapshot.
    pub fn advance_to(&mut self, baked: &Baked, t: f64, scale: f64) -> SimFrame {
        let target = baked.target(t);
        let window = target - target % SNAP_EVERY;
        let state = match self.state.take() {
            Some(s) if self.bake == baked.id && s.n <= target && s.n >= window => s,
            _ => baked.restored(target),
        };
        let mut state = state;
        while state.n < target {
            baked.step(&mut state);
        }
        let frame = baked.sim.frame(&state, t.min(baked.end()), scale);
        self.bake = baked.id;
        self.state = Some(state);
        frame
    }
}
