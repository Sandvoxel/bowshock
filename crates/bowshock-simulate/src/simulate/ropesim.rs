//! The visual rope and cloth simulation of the 3D replay: shock cords and shroud lines as ropes, canopies as cloth and the
//! opened sections as sticks, simulated with position-based dynamics around the recorded flight. It never changes the flight:
//! it only adds the relative motion of the pieces.
//!
//! # Islands
//!
//! [`rig`] says which pieces fly together (its groups) and which trajectory each flies. A group [`rig`] lays out rigidly (one
//! block, no canopy) is drawn exactly as [`rig::pose`] draws it. Every other group is an **island** of particles: the two ends
//! of each block (a stick, the block's dry mass split between its ends about its CG), the inner points of each tethered cord,
//! and each canopy's shroud lines and fabric. After every step the island is shifted so the dry centre of mass of its sticks
//! and their mean velocity are its trajectory's position and velocity. Past its trajectory's end an island is left to fall and
//! settle on the ground.
//!
//! # Forces
//!
//! Gravity on everything. On each canopy triangle a normal force `-1/2 rho Cd A (v.n)|v.n| n` and an inflation pressure
//! `k q A n` along its outward normal, both scaled by the canopy's recorded inflation share ([`rig::inflation`]), so the fabric
//! opens when the flight's drag says it does. `q` is the dynamic pressure of the air blowing into the mouth: of the fabric's
//! mean velocity through the air along the canopy's axis (from where its lines meet to its apex), none when the canopy faces
//! the other way, so a canopy turned over holds no air and its drag turns it back instead of the pressure pushing it on the
//! way it faces. `k` is chosen so the full dome's axial force matches the device's drag area. On rope and fabric particles a
//! small isotropic drag, more towards a canopy's apex or a streamer's tail, so a bag streams out apex first. `v` is relative
//! to the air. The recorded samples hold the wind's speed but not its direction, so the wind is estimated per sample as the
//! horizontal ground velocity's direction at the recorded wind speed (never faster than that velocity): what a body drifting
//! under a canopy does. After landing the air forces fade out.
//!
//! # Constraints
//!
//! Sticks are rigid. Cords, lines and fabric resist stretching only: they buckle freely, so a packed bag stays packed until the
//! air pulls it out. Every rope particle, and the fabric along each line's meridian, is also tethered at its rest path length
//! to the stick points its rope or canopy hangs from, to the confluence, and (a line's) to the canopy's end of its line
//! (long-range attachments), so light pieces do not over-stretch under heavy ones. Fabric is heavier than ripstop (together
//! at least [`CLOTH_SHARE`] of its island's dry mass, shared by drag area) and the air's push on it is bounded, which keeps the
//! cloth in one piece when a canopy comes out fast. No particle goes under the ground (a stick's ends stay the section's reach
//! above it), and particles on it drag with friction. A canopy that comes out at a joint a cord ties has its lines meet on that
//! cord, [`rig::TIE`] of its length from the section it hangs from.
//!
//! # Time
//!
//! Fixed steps of [`H`] seconds from `t = 0` in a fixed order, with no randomness. [`RigSim::bake`] runs the whole flight once
//! and keeps a snapshot every [`SNAP_EVERY`] steps; [`Baked::frame_at`] restores the nearest snapshot at or before `t` and
//! steps forward, and a [`Cursor`] keeps a live state for playback. Each snapshot is taken in `f32` and the bake (and every
//! cursor) continues from the restored copy, so every way of reaching `t` gives the same picture bit for bit.

use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use bowshock_sim::{FlightResult, Sample};
use glam::{DQuat, DVec3};

use super::replay::sample_at;
use super::rig::{self, BodyPose, FlamePose, Puff, Rig, Src, Step};

/// Length of a simulation step (s).
const H: f64 = 1.0 / 240.0;
/// Steps between snapshots (0.5 s): [`Baked::frame_at`] steps at most this many.
const SNAP_EVERY: u64 = 120;
/// Constraint passes per step.
const ITERATIONS: usize = 2;
/// How long (s) the bake runs past the last landing, for everything to settle.
const TAIL: f64 = 3.0;
/// Standard gravity (m/s^2).
const G: f64 = 9.80665;
/// Speed (m/s) at which the two sides of a stage separation part along the axis: the model has no charge to work a stage's
/// separation from (a recovery joint's sides part at the speed its ejection charge's energy gives, see [`separation`]).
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
/// (`t` the [`TRIM_ANGLE`]). Near zero it grows a little faster than the drag's pull back along the lines (`sin a`), so a
/// canopy on its lines does not hang dead straight: it leans out to where the two balance (`a^2 = 0.13 t^2`, about 5 degrees)
/// in whichever direction the air last pushed it, and swings and cones about that; at 30 degrees the force pushes it back
/// with 40 % of the drag.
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
    /// The motor's flame, as [`rig::pose`] has it.
    pub flame: Option<FlamePose>,
    /// Ejection puffs, as [`rig::pose`] has them.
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
    /// The rig's changes over the flight ([`rig::timeline`]); empty when there is nothing to simulate.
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

/// A trajectory at one moment.
#[derive(Debug, Clone, Copy, Default)]
struct Air {
    /// Position (ENU, m).
    pos: DVec3,
    /// Ground velocity (m/s).
    vel: DVec3,
    /// Estimated wind (m/s; see the [module](self)).
    wind: DVec3,
    /// Air density (kg/m^3).
    rho: f64,
}

/// One recorded trajectory, as the simulation reads it.
#[derive(Debug, Clone, Default)]
struct Track {
    /// Sample times (s).
    t: Vec<f64>,
    /// By sample.
    air: Vec<Air>,
    /// When it ends ([`rig::landed_at`]).
    land: f64,
    /// The gusts the pieces fall through.
    gusts: Gusts,
}

/// A canopy's cloth and lines, in the canopy's frame: the confluence at the origin, `+z` towards the apex (a streamer's tail).
#[derive(Debug, Clone)]
struct CanopyMesh {
    /// Rest (inflated) vertex positions; a dome's apex first.
    rest: Vec<DVec3>,
    /// Fabric edges: vertices and rest length.
    edges: Vec<(u32, u32, f64)>,
    /// Triangles, wound so their normals point out of the canopy.
    indices: Vec<u32>,
    /// By triangle: its rest area (m^2).
    areas: Vec<f64>,
    /// By line: the vertex it is tied to.
    lines: Vec<u32>,
    /// By line: its length (m).
    line_lengths: Vec<f64>,
    /// Segments of each line.
    line_segments: usize,
    /// By vertex: the shortest path (m) from the confluence through the lines and fabric at rest.
    reach: Vec<f64>,
    /// Mouth radius (m) inflated: the disc the tests measure the opened canopy against.
    #[cfg_attr(not(test), allow(dead_code))]
    mouth: f64,
    /// Mass of each vertex (kg).
    mass: f64,
    /// By vertex: isotropic drag area (m^2).
    iso: Vec<f64>,
    /// Inflation pressure as a share of the dynamic pressure, at full inflation.
    pressure: f64,
    /// The vertices tethered to the confluence (long-range attachments): those whose rest path to it is straight enough to
    /// bind, a dome's apex and the meridians under its lines, every vertex of a streamer.
    spine: Vec<u32>,
}

/// A point the constraints act on: a particle, or a point on a stick (its fore particle, and how far towards the aft one).
#[derive(Debug, Clone, Copy, PartialEq)]
enum End {
    /// A particle.
    P(u32),
    /// The point a share `k` of the way from stick particle `a` to `a + 1`.
    S(u32, f64),
}

/// An opened block of sections, as two particles.
#[derive(Debug, Clone)]
struct Stick {
    /// First section.
    first: usize,
    /// Last section.
    last: usize,
    /// Station of the fore end as a separate piece (m): its first section's [`rig::Section::extent`].
    fore: f64,
    /// Station of the aft end as a separate piece (m).
    aft: f64,
    /// Fore particle; the aft one follows it.
    p: u32,
    /// Dry mass (kg).
    mass: f64,
    /// Radius (m) of its collision capsule: the body's, and a little of its fins.
    radius: f64,
    /// End-on drag area `Cd A` (m^2).
    frontal: f64,
    /// Side-on drag areas `Cd A` (m^2) of its body halves and fins, each with how far it lies from the fore end to the aft one
    /// (0 to 1).
    lumps: Vec<(f64, f64)>,
}

/// A tethered joint's shock cord.
#[derive(Debug, Clone)]
struct Cord {
    /// The joint.
    joint: usize,
    /// The fore section's end.
    a: End,
    /// The aft section's end.
    b: End,
    /// First inner particle; [`CORD_SEGMENTS`]` - 1` of them follow.
    start: u32,
    /// Segment length (m).
    seg: f64,
    /// Island.
    island: usize,
}

/// A canopy's lines and fabric.
#[derive(Debug, Clone)]
struct Cloth {
    /// The canopy.
    canopy: usize,
    /// Where the lines meet.
    confluence: End,
    /// First inner line particle: line `l`'s particles follow at `l * (LINE_SEGMENTS - 1)`.
    lines: u32,
    /// First fabric vertex.
    cloth: u32,
    /// Its triangles in [`Topology::tris`].
    tris: Range<usize>,
    /// Island.
    island: usize,
    /// When it came out, and the trajectory it filled on.
    deployed: (f64, Src),
}

/// A group's particles, anchored to its trajectory.
#[derive(Debug, Clone)]
struct Island {
    /// The trajectory.
    src: Src,
    /// Its index in [`RigSim::tracks`].
    track: usize,
    /// Its particles.
    particles: Range<usize>,
    /// Its sticks in [`Topology::sticks`]; their particles start its range.
    sticks: Range<usize>,
}

/// A distance constraint between two particles.
#[derive(Debug, Clone, Copy)]
struct Edge {
    /// One particle.
    a: u32,
    /// The other.
    b: u32,
    /// Rest length (m).
    rest: f64,
}

/// A maximum distance between a particle and a stick point.
#[derive(Debug, Clone, Copy)]
struct Pin {
    /// The particle.
    p: u32,
    /// The stick's fore particle.
    a: u32,
    /// Share of the way to the aft particle.
    k: f64,
    /// The distance (m).
    rest: f64,
}

/// The particles and constraints of one step of the rig's timeline.
#[derive(Debug, Clone, Default)]
struct Topology {
    /// The islands; their particle ranges cover every particle in order.
    islands: Vec<Island>,
    /// Sticks, island by island.
    sticks: Vec<Stick>,
    /// Cords.
    cords: Vec<Cord>,
    /// Canopies.
    cloths: Vec<Cloth>,
    /// By particle: inverse mass.
    w: Vec<f64>,
    /// By particle: mass counted in its island's anchoring (the sticks' dry mass, zero elsewhere).
    anchor: Vec<f64>,
    /// By particle: the lowest it may go (m).
    floor: Vec<f64>,
    /// By particle: isotropic drag area (m^2).
    iso: Vec<f64>,
    /// By particle: how far it keeps off a section's surface (m); zero for a stick's own ends.
    pad: Vec<f64>,
    /// By particle: one more than the index of the stick it does not collide with (its rope's attachment is right there), or 0.
    exempt: Vec<u32>,
    /// Rigid sticks.
    rigid: Vec<Edge>,
    /// Attachments and long-range tethers.
    pins: Vec<Pin>,
    /// Long-range tethers from a confluence that is a cord particle (stretch only).
    tethers: Vec<Edge>,
    /// Ropes and fabric (stretch only).
    soft: Vec<Edge>,
    /// Canopy triangles (particle indices) and their rest areas.
    tris: Vec<([u32; 3], f64)>,
}

/// The simulation at one step.
#[derive(Debug, Clone, Default)]
struct State {
    /// Step index: the time is `n * H`.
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
    /// By joint: its two sides have come clear of each other since it opened (their capsules stopped overlapping once);
    /// until then [`collide`] leaves the pair alone, as an avionics bay's coupler shoulders start inside the tubes they slide
    /// out of. Missing entries count as clear.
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

impl RigSim {
    /// Simulates the rig of `result` over the whole flight, to [`TAIL`] seconds past its last landing.
    pub fn bake(rig: &Rig, result: &Arc<FlightResult>) -> Baked {
        RigSim::new(rig, result).run()
    }

    /// Runs the whole flight once, keeping a snapshot every [`SNAP_EVERY`] steps.
    fn run(self) -> Baked {
        let mut snapshots = Vec::new();
        let mut s = State::default();
        loop {
            if s.n.is_multiple_of(SNAP_EVERY) {
                let snap = self.snapshot(&s);
                s = self.restore(&snap);
                snapshots.push(snap);
            }
            if s.n >= self.end {
                break;
            }
            self.advance(&mut s);
        }
        Baked { sim: self, snapshots, id: NEXT_BAKE.fetch_add(1, Ordering::Relaxed) }
    }

    /// The static part of the simulation of `rig` over `result`.
    fn new(rig: &Rig, result: &Arc<FlightResult>) -> Self {
        let meshes = rig.canopies.iter().map(|c| Arc::new(canopy_mesh(c))).collect();
        let mut sim =
            RigSim { rig: rig.clone(), result: result.clone(), steps: Vec::new(), tracks: Vec::new(), meshes, topologies: Vec::new(), end: 0, body_drag: true };
        if result.trajectory.samples.is_empty() || rig.sections.is_empty() {
            return sim;
        }
        let srcs = std::iter::once(Src::Main).chain((0..result.branches.len()).map(Src::Branch));
        // The gusts are seeded by the flight, so a bake is the same every time and two flights differ.
        let seed = result.summary.apogee.to_bits() ^ result.trajectory.samples.len() as u64;
        sim.tracks = srcs
            .enumerate()
            .map(|(i, src)| Track::new(rig::trajectory(result, src), rig::landed_at(result, src), splitmix(seed.wrapping_add(i as u64))))
            .collect();
        sim.steps = rig::timeline(rig, result).steps;
        sim.topologies = sim.steps.iter().map(|step| topology(rig, step, &sim.meshes)).collect();
        let last = sim.tracks.iter().map(|t| t.land).filter(|t| t.is_finite()).fold(0.0, f64::max);
        sim.end = ((last + TAIL) / H).ceil() as u64;
        sim
    }

    /// The topology of timeline step `k`, if anything is simulated then.
    fn topology(&self, k: usize) -> Option<&Topology> {
        self.topologies.get(k).and_then(Option::as_ref)
    }

    /// Fills `s.low` for `top`: by particle, the lowest it may go this step, its floor above the rig's ground. Over terrain each
    /// island stands on the ground's plane under its sections' anchor (three height lookups per island, not one per particle per
    /// pass); the plane is good across the few metres an island spans. Flat ground leaves the floors as they are.
    fn lows(&self, top: &Topology, s: &mut State) {
        s.low.clone_from(&top.floor);
        let ground = &self.rig.ground;
        if ground.is_flat() {
            return;
        }
        for island in &top.islands {
            let range = island.particles.clone();
            let sticks = range.start..range.start + 2 * island.sticks.len();
            let c = if sticks.is_empty() { s.x[range.start] } else { weighted_mean(&top.anchor[sticks.clone()], &s.x[sticks]) };
            let g0 = ground.at(c.x, c.y);
            let gx = (ground.at(c.x + 1.0, c.y) - ground.at(c.x - 1.0, c.y)) / 2.0;
            let gy = (ground.at(c.x, c.y + 1.0) - ground.at(c.x, c.y - 1.0)) / 2.0;
            for i in range {
                s.low[i] += g0 + gx * (s.x[i].x - c.x) + gy * (s.x[i].y - c.y);
            }
        }
    }

    /// The index in [`tracks`](Self::tracks) of trajectory `src`.
    fn track_of(src: Src) -> usize {
        src.branch().map_or(0, |i| i + 1)
    }

    /// Advances `s` by one step: applies the rig's changes up to the step's end, then moves the particles.
    fn advance(&self, s: &mut State) {
        let t0 = s.n as f64 * H;
        let t1 = (s.n + 1) as f64 * H;
        while s.k + 1 < self.steps.len() && self.steps[s.k + 1].t <= t1 {
            let at = self.steps[s.k + 1].t;
            self.transition(s, s.k + 1, at);
        }
        s.n += 1;
        let Some(top) = self.topology(s.k) else { return };
        self.lows(top, s);
        let State { x, v, q, prev, parted, low, .. } = s;

        for (ii, island) in top.islands.iter().enumerate() {
            let track = &self.tracks[island.track];
            let air = track.at(t0);
            let fade = if t0 < track.land { 1.0 } else { (-(t0 - track.land) / LANDED_FADE).exp() };
            let rho = air.rho * fade;
            let range = island.particles.clone();
            for i in range.clone() {
                v[i].z -= G * H;
                let iso = top.iso[i];
                if iso > 0.0 {
                    let rel = v[i] - air.wind;
                    let k = (0.5 * rho * iso * top.w[i] * rel.length() * H).min(1.0);
                    v[i] -= rel * k;
                }
            }
            if self.body_drag {
                for stick in &top.sticks[island.sticks.clone()] {
                    // Each section in the gust where it is: pieces metres apart are pushed at different times and rates.
                    let middle = (x[stick.p as usize] + x[stick.p as usize + 1]) / 2.0;
                    body_air(stick, x, v, &top.w, air.wind + track.gusts.at(middle) * fade, rho);
                }
            }
            for cloth in top.cloths.iter().filter(|c| c.island == ii) {
                let share = rig::inflation(&self.result, cloth.deployed.1, cloth.deployed.0, t0);
                if share <= 0.0 {
                    continue;
                }
                let mesh = &self.meshes[cloth.canopy];
                let canopy = &self.rig.canopies[cloth.canopy];
                let tris = &top.tris[cloth.tris.clone()];
                let verts = cloth.cloth as usize..cloth.cloth as usize + mesh.rest.len();
                let centre = x[verts.clone()].iter().sum::<DVec3>() / verts.len() as f64;
                let wind = air.wind + track.gusts.at(centre) * fade;
                let through = v[verts.clone()].iter().sum::<DVec3>() / verts.len() as f64 - wind;
                let speed = through.length();
                // The canopy's axis, from where its lines meet to its apex (a crumpled or streaming canopy still faces the way
                // its apex trails).
                let axis = (x[cloth.cloth as usize] - end_pos(x, cloth.confluence)).normalize_or_zero();
                // The air fills the canopy only as far as it blows into the mouth: the fabric's motion through the air along the
                // axis. Turned over, it holds no air, and the pressure no longer pushes it on the way it faces. Filled, it
                // breathes: the mouth's pressure swells and slackens at the canopy's shedding frequency.
                let pressure = if mesh.pressure > 0.0 {
                    let inflow = (-through.dot(axis)).max(0.0);
                    let breath = 1.0 + BREATH * (std::f64::consts::TAU * BREATH_RATE / canopy.diameter.max(0.05).sqrt() * t0 + cloth.canopy as f64).sin();
                    mesh.pressure * 0.5 * rho * inflow * inflow * share * breath
                } else {
                    0.0
                };
                let drag = 0.5 * rho * NORMAL_CD * share;
                for &(tri, rest) in tris {
                    let [a, b, c] = tri.map(|i| i as usize);
                    let cross = (x[b] - x[a]).cross(x[c] - x[a]);
                    let len = cross.length();
                    if len < 1e-12 {
                        continue;
                    }
                    let n = cross / len;
                    let rel = (v[a] + v[b] + v[c]) / 3.0 - wind;
                    let vn = rel.dot(n);
                    let area = (len / 2.0).min(2.0 * rest);
                    let impulse = n * (area / 3.0 * (pressure - drag * vn * vn.abs()) * H);
                    for i in [a, b, c] {
                        v[i] += (impulse * top.w[i]).clamp_length_max(MAX_GUST);
                    }
                }
                if mesh.pressure > 0.0 && speed > 1e-6 {
                    canopy_moments(x, v, &top.w, verts, axis, -through / speed, 0.5 * rho * speed * speed * canopy.cd_area * share, centre, cloth.canopy);
                }
            }
            let sticks = range.start..range.start + 2 * island.sticks.len();
            let mean = weighted_mean(&top.anchor[sticks.clone()], &v[sticks.clone()]);
            let keep = 1.0 - (DAMPING * H).min(1.0);
            for vi in &mut v[sticks.end..range.end] {
                let rel = (*vi - mean) * keep;
                *vi = mean + rel.clamp_length_max(MAX_RELATIVE);
            }
        }

        prev.clear();
        prev.extend_from_slice(x);
        for (xi, vi) in x.iter_mut().zip(v.iter()) {
            *xi += *vi * H;
        }
        for _ in 0..ITERATIONS {
            for e in &top.rigid {
                project_edge(x, &top.w, e, true);
            }
            for e in &top.soft {
                project_edge(x, &top.w, e, false);
            }
            for e in &top.tethers {
                project_edge(x, &top.w, e, false);
            }
            for p in &top.pins {
                project_pin(x, &top.w, p);
            }
        }
        ground(x, prev, low);
        collide(top, low, x, prev, parted, true);
        for e in &top.rigid {
            project_edge(x, &top.w, e, true);
        }
        collide(top, low, x, prev, parted, true);
        // Keeping the sticks their length, and lifting them off the ground, can push one back into another (a pile on landing):
        // the sections again, the ground holding what it supports.
        for e in &top.rigid {
            project_edge(x, &top.w, e, true);
        }
        ground(x, prev, low);
        collide(top, low, x, prev, parted, false);
        for ((vi, xi), pi) in v.iter_mut().zip(x.iter()).zip(prev.iter()) {
            *vi = (*xi - *pi) / H;
        }

        for island in &top.islands {
            let range = island.particles.clone();
            let sticks = range.start..range.start + 2 * island.sticks.len();
            let mean = weighted_mean(&top.anchor[sticks.clone()], &v[sticks.clone()]);
            for vi in &mut v[sticks.end..range.end] {
                *vi = mean + (*vi - mean).clamp_length_max(MAX_RELATIVE);
            }
            let track = &self.tracks[island.track];
            if t1 >= track.land {
                continue;
            }
            let target = track.at(t1);
            let mut dx = target.pos - weighted_mean(&top.anchor[sticks.clone()], &x[sticks.clone()]);
            // Near the ground the island stops short as one, so its sections stay clear of its ropes and fabric.
            dx.z += sticks.map(|i| low[i] - (x[i].z + dx.z)).fold(0.0, f64::max);
            let dv = target.vel - mean;
            for i in range {
                x[i] += dx;
                v[i] += dv;
                if x[i].z < low[i] {
                    x[i].z = low[i];
                    v[i].z = v[i].z.max(0.0);
                }
            }
        }

        for (qi, stick) in q.iter_mut().zip(&top.sticks) {
            let p = stick.p as usize;
            if let Some(nose) = (x[p] - x[p + 1]).try_normalize() {
                *qi = (DQuat::from_rotation_arc(*qi * DVec3::X, nose) * *qi).normalize();
            }
        }
    }

    /// Moves `s` into timeline step `k`, a change of the rig at time `t`: pieces already simulated carry on; a block that just
    /// opened starts from the block it was part of (or the rigid pose its group flew), its sides parting at the speed of
    /// [`separation`] (momentum-conserving, from the joint's ejection energy); a fresh
    /// cord starts coiled at its joint and a fresh canopy packed at its confluence, streaming against the air.
    fn transition(&self, s: &mut State, k: usize, t: f64) {
        let old = self.topology(s.k);
        let old_step = &self.steps[s.k];
        let new_step = &self.steps[k];
        let mut parted = std::mem::take(&mut s.parted);
        parted.resize(self.rig.joints.len(), true);
        let Some(new) = self.topology(k) else {
            *s = State { n: s.n, k, parted, ..State::default() };
            return;
        };
        let n = new.w.len();
        let mut x = vec![DVec3::ZERO; n];
        let mut v = vec![DVec3::ZERO; n];
        let mut q = vec![DQuat::IDENTITY; new.sticks.len()];

        for (i, stick) in new.sticks.iter().enumerate() {
            let (f, a) = (stick.p as usize, stick.p as usize + 1);
            let from = old.and_then(|o| o.sticks.iter().position(|os| os.first <= stick.first && stick.last <= os.last).map(|j| (o, j)));
            if let Some((o, j)) = from {
                let os = &o.sticks[j];
                let share = |station: f64| (station - os.fore) / (os.aft - os.fore).max(MIN_LENGTH);
                let p = os.p as usize;
                x[f] = s.x[p].lerp(s.x[p + 1], share(stick.fore));
                x[a] = s.x[p].lerp(s.x[p + 1], share(stick.aft));
                v[f] = s.v[p].lerp(s.v[p + 1], share(stick.fore));
                v[a] = s.v[p].lerp(s.v[p + 1], share(stick.aft));
                q[i] = s.q[j];
            } else if let Some(g) = old_step.groups.iter().find(|g| (g.first..=g.last).contains(&stick.first)) {
                let Some(sample) = sample_at(rig::trajectory(&self.result, g.src), t) else { continue };
                let pivot = self.rig.rigid_pivot(&self.result, g, &sample);
                let turn = quat(sample.attitude);
                let nose = turn * DVec3::X;
                let pos = DVec3::from_array(sample.position);
                x[f] = pos + nose * (pivot - stick.fore);
                x[a] = pos + nose * (pivot - stick.aft);
                let vel = self.tracks[Self::track_of(g.src)].at(t).vel;
                v[f] = vel;
                v[a] = vel;
                q[i] = turn;
            }
        }

        for j in (0..self.rig.joints.len()).filter(|&j| old_step.open[j].is_none() && new_step.open[j].is_some()) {
            parted[j] = false;
            let fore = new.sticks.iter().position(|s| (s.first..=s.last).contains(&j));
            let aft = new.sticks.iter().position(|s| (s.first..=s.last).contains(&(j + 1)));
            let (Some(fa), Some(af)) = (fore, aft) else { continue };
            let (sf, sa) = (&new.sticks[fa], &new.sticks[af]);
            let axis = (x[sf.p as usize] - x[sf.p as usize + 1]).try_normalize().unwrap_or(DVec3::Z);
            // A section's mass is that of everything in it (the model's `RecoverySection::mass`), so a canopy packed in a side
            // is already in that side's stick and is ejected with it.
            let (speed_f, speed_a) = separation(self.rig.joints[j].ejection, sf.mass, sa.mass);
            let (kick_f, kick_a) = (axis * speed_f, -axis * speed_a);
            for (p, kick) in [(sf.p, kick_f), (sa.p, kick_a)] {
                v[p as usize] += kick;
                v[p as usize + 1] += kick;
            }
        }

        let inner = CORD_SEGMENTS - 1;
        for cord in &new.cords {
            let to = cord.start as usize..cord.start as usize + inner;
            if let Some(oc) = old.and_then(|o| o.cords.iter().find(|oc| oc.joint == cord.joint)) {
                let from = oc.start as usize..oc.start as usize + inner;
                x[to.clone()].copy_from_slice(&s.x[from.clone()]);
                v[to].copy_from_slice(&s.v[from]);
                continue;
            }
            let (pa, pb) = (end_pos(&x, cord.a), end_pos(&x, cord.b));
            let (va, vb) = (end_pos(&v, cord.a), end_pos(&v, cord.b));
            let axis = (pa - pb).try_normalize().unwrap_or(DVec3::Z);
            let (u, w) = axis.any_orthonormal_pair();
            let middle = (pa + pb) / 2.0;
            for (i, p) in to.enumerate() {
                let f = (i + 1) as f64 / CORD_SEGMENTS as f64;
                let turn = (i + 1) as f64 * 1.3;
                x[p] = middle + (u * turn.cos() + w * turn.sin()) * COIL + axis * ((0.5 - f) * COIL);
                v[p] = va.lerp(vb, f);
            }
        }

        let per_line = LINE_SEGMENTS - 1;
        for cloth in &new.cloths {
            let mesh = &self.meshes[cloth.canopy];
            let lines = cloth.lines as usize..cloth.lines as usize + mesh.lines.len() * per_line;
            let verts = cloth.cloth as usize..cloth.cloth as usize + mesh.rest.len();
            if let Some(oc) = old.and_then(|o| o.cloths.iter().find(|oc| oc.canopy == cloth.canopy)) {
                for (to, from) in [(lines.clone(), oc.lines as usize), (verts.clone(), oc.cloth as usize)] {
                    let from = from..from + to.len();
                    x[to.clone()].copy_from_slice(&s.x[from.clone()]);
                    v[to].copy_from_slice(&s.v[from]);
                }
                continue;
            }
            let confluence = end_pos(&x, cloth.confluence);
            let vel = end_pos(&v, cloth.confluence);
            let air = self.tracks[new.islands[cloth.island].track].at(t);
            let up = (DVec3::Z * UP_BIAS - (air.vel - air.wind)).try_normalize().unwrap_or(DVec3::Z);
            let turn = DQuat::from_rotation_arc(DVec3::Z, up);
            for (l, &tie) in mesh.lines.iter().enumerate() {
                for seg in 1..LINE_SEGMENTS {
                    let p = lines.start + l * per_line + seg - 1;
                    x[p] = confluence + turn * (mesh.rest[tie as usize] * (seg as f64 / LINE_SEGMENTS as f64 * PACK));
                    v[p] = vel;
                }
            }
            for (p, rest) in verts.zip(&mesh.rest) {
                x[p] = confluence + turn * (*rest * PACK);
                v[p] = vel;
            }
        }
        *s = State { n: s.n, k, x, v, q, prev: std::mem::take(&mut s.prev), parted, low: std::mem::take(&mut s.low) };
    }

    /// `s` stored compactly.
    fn snapshot(&self, s: &State) -> Snapshot {
        let mut x = Vec::with_capacity(s.x.len());
        if let Some(top) = self.topology(s.k) {
            let t = s.n as f64 * H;
            for island in &top.islands {
                let at = self.tracks[island.track].at(t).pos;
                x.extend(s.x[island.particles.clone()].iter().map(|p| (*p - at).as_vec3().to_array()));
            }
        }
        Snapshot {
            n: s.n,
            k: s.k,
            x,
            v: s.v.iter().map(|v| v.as_vec3().to_array()).collect(),
            q: s.q.iter().map(|q| q.as_quat().to_array()).collect(),
            parted: s.parted.clone(),
        }
    }

    /// The state `snap` stores.
    fn restore(&self, snap: &Snapshot) -> State {
        let mut x = Vec::with_capacity(snap.x.len());
        if let Some(top) = self.topology(snap.k) {
            let t = snap.n as f64 * H;
            for island in &top.islands {
                let at = self.tracks[island.track].at(t).pos;
                x.extend(snap.x[island.particles.clone()].iter().map(|p| at + glam::Vec3::from_array(*p).as_dvec3()));
            }
        }
        State {
            n: snap.n,
            k: snap.k,
            x,
            v: snap.v.iter().map(|v| glam::Vec3::from_array(*v).as_dvec3()).collect(),
            q: snap.q.iter().map(|q| glam::Quat::from_array(*q).as_dquat()).collect(),
            prev: Vec::new(),
            parted: snap.parted.clone(),
            low: Vec::new(),
        }
    }

    /// What `s` shows at time `t` (in `s`'s step), every island drawn `scale` times life size about its trajectory's position.
    fn frame(&self, s: &State, t: f64, scale: f64) -> SimFrame {
        let kinematic = rig::pose(&self.rig, &self.result, t, scale);
        let mut out = SimFrame { t, flame: kinematic.flame, puffs: kinematic.puffs, ..SimFrame::default() };
        let Some(top) = self.topology(s.k) else {
            out.bodies = kinematic.bodies;
            return out;
        };
        let step = &self.steps[s.k];
        for g in step.groups.iter().filter(|g| self.rig.is_rigid(step, g)) {
            let parts = self.rig.parts(g.first, g.last);
            let branch = g.src.branch();
            if let Some(b) = kinematic.bodies.iter().find(|b| b.parts == parts && b.branch == branch) {
                out.bodies.push(*b);
            } else if let Some(sample) = sample_at(rig::trajectory(&self.result, g.src), t) {
                let pivot = self.rig.rigid_pivot(&self.result, g, &sample);
                out.bodies.push(BodyPose { parts, pivot, position: sample.position, attitude: sample.attitude, branch });
            }
        }

        let tn = s.n as f64 * H;
        for (ii, island) in top.islands.iter().enumerate() {
            let track = &self.tracks[island.track];
            let here = track.at(t).pos;
            let shift = if t < track.land { here - track.at(tn).pos } else { DVec3::ZERO };
            let map = |p: DVec3| here + (p + shift - here) * scale;
            let ground = |p: DVec3| {
                let p = map(p);
                [p.x as f32, p.y as f32, p.z.max(self.rig.ground.at(p.x, p.y)) as f32]
            };
            let branch = island.src.branch();
            for (stick, q) in top.sticks[island.sticks.clone()].iter().zip(&s.q[island.sticks.clone()]) {
                out.bodies.push(BodyPose {
                    parts: self.rig.parts(stick.first, stick.last),
                    pivot: stick.fore,
                    position: map(s.x[stick.p as usize]).to_array(),
                    attitude: [q.w, q.x, q.y, q.z],
                    branch,
                });
            }
            for cord in top.cords.iter().filter(|c| c.island == ii) {
                let mut points = Vec::with_capacity(CORD_SEGMENTS + 1);
                points.push(ground(end_pos(&s.x, cord.a)));
                points.extend(s.x[cord.start as usize..cord.start as usize + CORD_SEGMENTS - 1].iter().map(|p| ground(*p)));
                points.push(ground(end_pos(&s.x, cord.b)));
                out.ropes.push(RopeFrame { points, kind: RopeKind::Cord, branch, rest: self.rig.joints[cord.joint].cord });
            }
            for cloth in top.cloths.iter().filter(|c| c.island == ii) {
                let mesh = &self.meshes[cloth.canopy];
                let confluence = ground(end_pos(&s.x, cloth.confluence));
                let per_line = LINE_SEGMENTS - 1;
                for (l, &tie) in mesh.lines.iter().enumerate() {
                    let first = cloth.lines as usize + l * per_line;
                    let mut points = Vec::with_capacity(LINE_SEGMENTS + 1);
                    points.push(confluence);
                    points.extend(s.x[first..first + per_line].iter().map(|p| ground(*p)));
                    points.push(ground(s.x[cloth.cloth as usize + tie as usize]));
                    out.ropes.push(RopeFrame { points, kind: RopeKind::Line, branch, rest: mesh.line_lengths[l] });
                }
                let positions: Vec<[f32; 3]> = s.x[cloth.cloth as usize..cloth.cloth as usize + mesh.rest.len()].iter().map(|p| ground(*p)).collect();
                out.canopies.push(ClothFrame {
                    name: self.rig.canopies[cloth.canopy].name.clone(),
                    canopy: cloth.canopy,
                    branch,
                    normals: normals(&positions, &mesh.indices),
                    positions,
                });
            }
        }
        out
    }
}

impl Baked {
    /// The rig at time `t` (s), every island drawn `scale` times life size about its place on its trajectory (bodies as
    /// [`BodyPose`] places them, ropes and fabric about that place too; 1 is life size); the flame, the puffs and every rigid
    /// body as [`rig::pose`] draws them at that scale. Restores the snapshot at or before `t` and steps forward (at most
    /// [`SNAP_EVERY`] steps). Times past the bake show its end.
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
        self.sim.end as f64 * H
    }

    /// The step index of the state shown at `t`.
    fn target(&self, t: f64) -> u64 {
        if t > 0.0 {
            ((t / H).floor() as u64).min(self.sim.end)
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

impl Track {
    /// Trajectory `samples`, ending at `land`, its gusts seeded by `seed`.
    fn new(samples: &[Sample], land: f64, seed: u64) -> Self {
        let air = samples
            .iter()
            .map(|s| {
                let vel = DVec3::from_array(s.velocity);
                let flat = DVec3::new(vel.x, vel.y, 0.0);
                let drift = flat.length();
                let wind = if drift > 1e-6 { flat * (s.wind_speed.min(drift) / drift) } else { DVec3::ZERO };
                Air { pos: DVec3::from_array(s.position), vel, wind, rho: s.air_density }
            })
            .collect();
        Track { t: samples.iter().map(|s| s.t).collect(), air, land, gusts: Gusts::new(gust_sigma(samples), seed) }
    }

    /// The trajectory at `t`, interpolated linearly (clamped to its first and last samples); still air without samples.
    fn at(&self, t: f64) -> Air {
        let (Some(&first), Some(&last)) = (self.t.first(), self.t.last()) else { return Air::default() };
        if t <= first {
            return self.air[0];
        }
        if t >= last {
            return self.air[self.air.len() - 1];
        }
        let i = self.t.partition_point(|&s| s <= t);
        let (a, b) = (self.air[i - 1], self.air[i]);
        let span = self.t[i] - self.t[i - 1];
        let k = if span > 0.0 { (t - self.t[i - 1]) / span } else { 0.0 };
        Air { pos: a.pos.lerp(b.pos, k), vel: a.vel.lerp(b.vel, k), wind: a.wind.lerp(b.wind, k), rho: a.rho + (b.rho - a.rho) * k }
    }
}

/// The gusts of a trajectory: frozen turbulence the pieces fall and drift through, a sum of sine waves in space, so pieces near
/// each other feel nearly the same gust and pieces metres apart different ones, and each feels them come and go as it falls
/// (a 10 m wave passes a rig falling at 7 m/s in 1.4 s).
#[derive(Debug, Clone, Default)]
struct Gusts {
    /// By wave: wavevector (rad/m), amplitude (m/s, across the wavevector) and phase (rad).
    modes: Vec<(DVec3, DVec3, f64)>,
}

impl Gusts {
    /// Gusts of standard deviation `sigma` (m/s, on each axis) drawn from `seed`: [`GUST_MODES`] waves log-spaced in
    /// wavelength over [`GUST_WAVELENGTHS`], each across its own direction, their amplitudes following Kolmogorov's `-5/3`
    /// spectrum (a band's amplitude grows as the cube root of its wavelength). None in still air.
    fn new(sigma: f64, seed: u64) -> Self {
        if sigma <= 0.0 {
            return Gusts::default();
        }
        let mut state = seed;
        let mut next = || {
            state = splitmix(state);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let unit = |u: f64, v: f64| {
            let (z, phi) = (2.0 * u - 1.0, std::f64::consts::TAU * v);
            let r = (1.0 - z * z).max(0.0).sqrt();
            DVec3::new(r * phi.cos(), r * phi.sin(), z)
        };
        let (short, long) = GUST_WAVELENGTHS;
        let mut weights = 0.0;
        let mut modes: Vec<(DVec3, DVec3, f64)> = (0..GUST_MODES)
            .map(|i| {
                let wavelength = short * (long / short).powf(i as f64 / (GUST_MODES - 1) as f64);
                let along = unit(next(), next());
                let across = along.cross(unit(next(), next())).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector());
                let weight = wavelength.cbrt();
                weights += weight * weight;
                (along * (std::f64::consts::TAU / wavelength), across * weight, next() * std::f64::consts::TAU)
            })
            .collect();
        // A wave of amplitude `a` has variance `a^2 / 2`: together they make `sigma^2` on each of the three axes.
        let scale = (6.0 * sigma * sigma / weights).sqrt();
        for mode in &mut modes {
            mode.1 *= scale;
        }
        Gusts { modes }
    }

    /// The gust (m/s) at `p` (ENU, m).
    fn at(&self, p: DVec3) -> DVec3 {
        self.modes.iter().map(|&(k, a, phase)| a * (k.dot(p) + phase).sin()).sum()
    }
}

/// The standard deviation (m/s) of the quick part of the wind `samples` record: the wind speed less its average over
/// [`GUST_WINDOW`] either side, which keeps the flight's own turbulence (its gusts) and leaves out the wind's slow changes with
/// height.
fn gust_sigma(samples: &[Sample]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut sums = Vec::with_capacity(samples.len() + 1);
    sums.push(0.0);
    for s in samples {
        sums.push(sums[sums.len() - 1] + s.wind_speed);
    }
    let (mut lo, mut hi, mut total) = (0, 0, 0.0);
    for s in samples {
        while samples[lo].t < s.t - GUST_WINDOW {
            lo += 1;
        }
        while hi < samples.len() && samples[hi].t <= s.t + GUST_WINDOW {
            hi += 1;
        }
        let mean = (sums[hi] - sums[lo]) / (hi - lo).max(1) as f64;
        total += (s.wind_speed - mean).powi(2);
    }
    (total / samples.len() as f64).sqrt()
}

/// A step of the SplitMix64 generator: a well-mixed `u64` from `x`.
fn splitmix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Topology {
    /// Adds a particle of `mass` (counted in its island's anchoring by `anchor`), kept `floor` above the ground and `pad` off a
    /// section's surface, with isotropic drag area `iso`; returns its index.
    fn particle(&mut self, mass: f64, anchor: f64, floor: f64, pad: f64, iso: f64) -> u32 {
        self.w.push(1.0 / mass.max(1e-6));
        self.anchor.push(anchor);
        self.floor.push(floor);
        self.pad.push(pad);
        self.iso.push(iso);
        self.exempt.push(0);
        (self.w.len() - 1) as u32
    }

    /// Keeps particle `p` from colliding with the stick of `root` when its rest path to `root`, `path`, keeps it within the
    /// stick's capsule's end around the attachment (twice its radius).
    fn exempt_near(&mut self, p: u32, root: End, path: f64) {
        let End::S(a, _) = root else { return };
        if let Some(i) = self.sticks.iter().position(|s| s.p == a).filter(|&i| path < 2.0 * self.sticks[i].radius) {
            self.exempt[p as usize] = i as u32 + 1;
        }
    }
}

/// The particles and constraints of timeline `step`: an island for each group that is not rigid; `None` when every group is.
fn topology(rig: &Rig, step: &Step, meshes: &[Arc<CanopyMesh>]) -> Option<Topology> {
    let mut top = Topology::default();
    for g in step.groups.iter().filter(|g| !rig.is_rigid(step, g)) {
        let island = top.islands.len();
        let start = top.w.len();
        let first_stick = top.sticks.len();
        for (first, last) in rig.blocks(step, g) {
            let sections = &rig.sections[first..=last];
            // The block as a separate piece: an avionics bay with its coupler's shoulders, which start inside the tubes beside it.
            let (fore, aft) = (sections[0].extent.0, sections[sections.len() - 1].extent.1);
            let mass = sections.iter().map(|s| s.mass).sum::<f64>().max(MIN_MASS);
            let length = (aft - fore).max(MIN_LENGTH);
            let back = ((rig.dry_cg(first, last) - fore) / length).clamp(0.1, 0.9);
            let reach = sections.iter().map(|s| s.reach).fold(0.0, f64::max);
            let body = sections.iter().map(|s| s.radius).fold(0.0, f64::max);
            let radius = sections.iter().map(|s| s.radius + FIN_ALLOWANCE * (s.reach - s.radius).max(0.0)).fold(0.0, f64::max);
            let share = |station: f64| ((station - fore) / length).clamp(0.0, 1.0);
            let lumps = sections
                .iter()
                .flat_map(|s| [s.side[0], s.side[1], s.fins])
                .filter(|&(area, _)| area > 0.0)
                .map(|(area, at)| (CROSS_CD * area, share(at)))
                .collect();
            let frontal = AXIAL_CD * std::f64::consts::PI * body * body;
            let p = top.particle(mass * (1.0 - back), mass * (1.0 - back), reach, 0.0, 0.0);
            top.particle(mass * back, mass * back, reach, 0.0, 0.0);
            top.sticks.push(Stick { first, last, fore, aft: fore + length, p, mass, radius, frontal, lumps });
        }
        let sticks = first_stick..top.sticks.len();
        let island_mass: f64 = top.sticks[sticks.clone()].iter().map(|s| s.mass).sum();
        let stick_at = |top: &Topology, section: usize, station: f64| {
            let s = top.sticks[sticks.clone()].iter().find(|s| (s.first..=s.last).contains(&section)).unwrap_or(&top.sticks[sticks.start]);
            End::S(s.p, ((station - s.fore) / (s.aft - s.fore)).clamp(0.0, 1.0))
        };

        for j in (g.first..g.last).filter(|&j| step.open[j].is_some() && rig.joints[j].tethered) {
            let joint = &rig.joints[j];
            let seg = joint.cord.max(0.05) / CORD_SEGMENTS as f64;
            let (a, b) = (stick_at(&top, j, rig.eye(j, j)), stick_at(&top, j + 1, rig.eye(j + 1, j)));
            let first = top.w.len() as u32;
            for _ in 1..CORD_SEGMENTS {
                top.particle(CORD_DENSITY * seg, 0.0, 0.0, ROPE_PAD, ROPE_CD * CORD_WIDTH * seg);
            }
            top.cords.push(Cord { joint: j, a, b, start: first, seg, island });
            for i in 1..CORD_SEGMENTS {
                let p = first + i as u32 - 1;
                for (end, rest) in [(a, i as f64 * seg), (b, (CORD_SEGMENTS - i) as f64 * seg)] {
                    if let End::S(s, k) = end {
                        top.pins.push(Pin { p, a: s, k, rest });
                    }
                    top.exempt_near(p, end, rest);
                }
                if i + 1 < CORD_SEGMENTS {
                    top.soft.push(Edge { a: p, b: p + 1, rest: seg });
                }
            }
        }

        let hung = rig.hung(step, g);
        let drag_area: f64 = hung.iter().map(|&c| rig.canopies[c].cd_area).sum();
        for c in hung {
            let canopy = &rig.canopies[c];
            let mesh = &meshes[c];
            let tie = top.cords.iter().filter(|cd| cd.island == island).find_map(|cd| rig.tie(c, cd.joint).map(|share| (cd, share)));
            // The stick points the canopy hangs from, and the rest path from each to the confluence: on a cord, the cord particle
            // at its tie (see [`rig::TIE`]).
            let (confluence, roots) = match tie {
                Some((cd, share)) => {
                    let i = ((share * CORD_SEGMENTS as f64).round() as usize).clamp(1, CORD_SEGMENTS - 1);
                    let roots = [(cd.a, i as f64 * cd.seg), (cd.b, (CORD_SEGMENTS - i) as f64 * cd.seg)];
                    (End::P(cd.start + i as u32 - 1), roots.to_vec())
                }
                None => {
                    let at = stick_at(&top, canopy.section, canopy.attach);
                    (at, vec![(at, 0.0)])
                }
            };
            let tether = |top: &mut Topology, p: u32, rest: f64| {
                for &(root, extra) in &roots {
                    if let End::S(s, k) = root {
                        top.pins.push(Pin { p, a: s, k, rest: extra + rest });
                    }
                    top.exempt_near(p, root, extra + rest);
                }
                if let End::P(c) = confluence {
                    top.tethers.push(Edge { a: c, b: p, rest });
                }
            };
            let per_line = mesh.line_segments - 1;
            let lines = top.w.len() as u32;
            for &length in &mesh.line_lengths {
                let seg = length / mesh.line_segments as f64;
                for _ in 0..per_line {
                    top.particle(LINE_DENSITY * seg, 0.0, 0.0, ROPE_PAD, ROPE_CD * LINE_WIDTH * seg);
                }
            }
            let cloth = top.w.len() as u32;
            // Its share of the island's least fabric mass goes by its drag area, as its fabric's area does: every canopy's
            // weight is then the same small part of its own drag, and a drogue under a main still streams above its tie.
            let floor = CLOTH_SHARE * island_mass * canopy.cd_area / drag_area.max(1e-12);
            let mass = mesh.mass.max(floor / mesh.rest.len() as f64);
            for &iso in &mesh.iso {
                top.particle(mass, 0.0, 0.0, CLOTH_PAD, iso);
            }
            for (l, (&length, &vertex)) in mesh.line_lengths.iter().zip(&mesh.lines).enumerate() {
                let seg = length / mesh.line_segments as f64;
                // The line's points from the confluence out, the confluence itself first when it is a particle.
                let mut chain: Vec<u32> = Vec::with_capacity(mesh.line_segments + 1);
                if let End::P(p) = confluence {
                    chain.push(p);
                }
                for s in 0..per_line {
                    let p = lines + (l * per_line + s) as u32;
                    tether(&mut top, p, (s + 1) as f64 * seg);
                    // And from the canopy's end, so a taut line runs straight.
                    top.tethers.push(Edge { a: cloth + vertex, b: p, rest: (per_line - s) as f64 * seg });
                    chain.push(p);
                }
                chain.push(cloth + vertex);
                for w in chain.windows(2) {
                    top.soft.push(Edge { a: w[0], b: w[1], rest: seg });
                }
            }
            for &i in &mesh.spine {
                tether(&mut top, cloth + i, mesh.reach[i as usize]);
            }
            top.soft.extend(mesh.edges.iter().map(|&(a, b, rest)| Edge { a: cloth + a, b: cloth + b, rest }));
            let tris = top.tris.len();
            top.tris.extend(mesh.indices.as_chunks::<3>().0.iter().zip(&mesh.areas).map(|(t, &area)| (t.map(|i| cloth + i), area)));
            let deployed = step.deployed[c].unwrap_or((step.t, g.src));
            top.cloths.push(Cloth { canopy: c, confluence, lines, cloth, tris: tris..top.tris.len(), island, deployed });
        }

        top.rigid.extend(top.sticks[sticks.clone()].iter().map(|s| Edge { a: s.p, b: s.p + 1, rest: s.aft - s.fore }));
        top.islands.push(Island { src: g.src, track: RigSim::track_of(g.src), particles: start..top.w.len(), sticks });
    }
    (!top.islands.is_empty()).then_some(top)
}

/// The mesh of `canopy`: a dome for a parachute, a strip for a streamer.
fn canopy_mesh(canopy: &rig::Canopy) -> CanopyMesh {
    match canopy.streamer {
        Some(length) => streamer_mesh(canopy.diameter.max(0.01), length.max(0.05), canopy.cd_area),
        None => dome_mesh(canopy.diameter.max(0.05), canopy.lines, canopy.line_length, canopy.cd_area),
    }
}

/// A parachute of flat `diameter` with `lines` shroud lines of `line_length` and drag area `cd_area`: a spherical cap whose
/// meridians are half the flat diameter long, its skirt at [`DOME_ANGLE`], in gores a whole number per line.
fn dome_mesh(diameter: f64, lines: u32, line_length: f64, cd_area: f64) -> CanopyMesh {
    let lines = (lines as usize).clamp(3, 16);
    let per_line = (18 / lines).max(1);
    let gores = lines * per_line;
    let rings = if diameter >= 0.6 { 6 } else { 4 };
    let radius = diameter / 2.0 / DOME_ANGLE;
    let mouth = radius * DOME_ANGLE.sin();
    let line_length = if line_length > 0.0 { line_length } else { diameter };
    let depth = (line_length * line_length - mouth * mouth).max(0.0).sqrt();
    let vertex = |ring: usize, gore: usize| (1 + (ring - 1) * gores + gore % gores) as u32;
    let mut rest = vec![DVec3::new(0.0, 0.0, depth + radius * (1.0 - DOME_ANGLE.cos()))];
    for ring in 1..=rings {
        let theta = DOME_ANGLE * ring as f64 / rings as f64;
        for gore in 0..gores {
            let phi = std::f64::consts::TAU * gore as f64 / gores as f64;
            let r = radius * theta.sin();
            rest.push(DVec3::new(r * phi.cos(), r * phi.sin(), depth + radius * (theta.cos() - DOME_ANGLE.cos())));
        }
    }
    let mut pairs = Vec::new();
    let mut indices = Vec::new();
    for gore in 0..gores {
        pairs.push((0, vertex(1, gore)));
        indices.extend([0, vertex(1, gore), vertex(1, gore + 1)]);
        for ring in 1..=rings {
            pairs.push((vertex(ring, gore), vertex(ring, gore + 1)));
            if ring < rings {
                let (a, b, c, d) = (vertex(ring, gore), vertex(ring, gore + 1), vertex(ring + 1, gore), vertex(ring + 1, gore + 1));
                pairs.extend([(a, c), (a, d), (b, c)]);
                indices.extend([a, c, d, a, d, b]);
            }
        }
    }
    let tied: Vec<u32> = (0..lines).map(|l| vertex(rings, l * per_line)).collect();
    let line_lengths = vec![line_length; lines];
    let flat = std::f64::consts::PI * diameter * diameter / 4.0;
    // Axial force of the full dome in a flow along `-z`, per unit dynamic pressure: normal force and pressure.
    let (mut normal, mut pressure) = (0.0, 0.0);
    for t in indices.as_chunks::<3>().0 {
        let cross = (rest[t[1] as usize] - rest[t[0] as usize]).cross(rest[t[2] as usize] - rest[t[0] as usize]);
        let (area, nz) = (cross.length() / 2.0, cross.normalize_or_zero().z);
        normal += area * nz.abs().powi(3);
        pressure += area * nz;
    }
    let pressure = if pressure > 0.0 { ((cd_area - NORMAL_CD * normal).max(0.0) / pressure).min(4.0) } else { 0.0 };
    let mut mesh = finish(rest, pairs, indices, tied, line_lengths, LINE_SEGMENTS, mouth, FABRIC_DENSITY * flat, cd_area * BAG_SHARE, pressure);
    mesh.spine = std::iter::once(0).chain((1..=rings).flat_map(|ring| (0..lines).map(move |l| vertex(ring, l * per_line)))).collect();
    mesh
}

/// A streamer `width` wide and `length` long of drag area `cd_area`: a strip tied by its leading edge, its drag all bag drag.
fn streamer_mesh(width: f64, length: f64, cd_area: f64) -> CanopyMesh {
    let (along, across) = (10, 3);
    let lead = width;
    let vertex = |i: usize, j: usize| (i * across + j) as u32;
    let mut rest = Vec::new();
    for i in 0..along {
        for j in 0..across {
            let x = (j as f64 / (across - 1) as f64 - 0.5) * width;
            rest.push(DVec3::new(x, 0.0, lead + length * i as f64 / (along - 1) as f64));
        }
    }
    let mut pairs = Vec::new();
    let mut indices = Vec::new();
    for i in 0..along {
        for j in 0..across {
            if j + 1 < across {
                pairs.push((vertex(i, j), vertex(i, j + 1)));
            }
            if i + 1 < along {
                pairs.push((vertex(i, j), vertex(i + 1, j)));
                if j + 1 < across {
                    let (a, b, c, d) = (vertex(i, j), vertex(i, j + 1), vertex(i + 1, j), vertex(i + 1, j + 1));
                    pairs.extend([(a, d), (b, c)]);
                    indices.extend([a, c, d, a, d, b]);
                }
            }
        }
    }
    let tied: Vec<u32> = (0..across).map(|j| vertex(0, j)).collect();
    let line_lengths = tied.iter().map(|&v| rest[v as usize].length()).collect();
    finish(rest, pairs, indices, tied, line_lengths, 1, width / 2.0, FABRIC_DENSITY * width * length, cd_area, 0.0)
}

/// A canopy mesh of `rest` vertices with fabric edges `pairs`, triangles `indices` and lines of `line_lengths` (in `segments`)
/// tied to vertices `tied`: the vertices share `mass` and isotropic drag area `iso` (more the farther they are from the
/// confluence).
#[allow(clippy::too_many_arguments)]
fn finish(
    rest: Vec<DVec3>,
    pairs: Vec<(u32, u32)>,
    indices: Vec<u32>,
    tied: Vec<u32>,
    line_lengths: Vec<f64>,
    segments: usize,
    mouth: f64,
    mass: f64,
    iso: f64,
    pressure: f64,
) -> CanopyMesh {
    let edges: Vec<(u32, u32, f64)> = pairs.into_iter().map(|(a, b)| (a, b, rest[a as usize].distance(rest[b as usize]))).collect();
    // Shortest paths from the confluence: down each line, then across the fabric.
    let n = rest.len();
    let mut reach = vec![f64::INFINITY; n];
    for (&v, &l) in tied.iter().zip(&line_lengths) {
        reach[v as usize] = reach[v as usize].min(l);
    }
    let mut done = vec![false; n];
    while let Some(u) = (0..n).filter(|&i| !done[i] && reach[i].is_finite()).min_by(|&a, &b| reach[a].total_cmp(&reach[b])) {
        done[u] = true;
        for &(a, b, l) in &edges {
            let (a, b) = (a as usize, b as usize);
            if a == u && reach[u] + l < reach[b] {
                reach[b] = reach[u] + l;
            } else if b == u && reach[u] + l < reach[a] {
                reach[a] = reach[u] + l;
            }
        }
    }
    let total: f64 = reach.iter().filter(|r| r.is_finite()).sum::<f64>().max(1e-9);
    let iso = reach.iter().map(|r| if r.is_finite() { iso * r / total } else { 0.0 }).collect();
    let spine = (0..n as u32).collect();
    let areas = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| (rest[t[1] as usize] - rest[t[0] as usize]).cross(rest[t[2] as usize] - rest[t[0] as usize]).length() / 2.0)
        .collect();
    CanopyMesh { mass: mass / n as f64, rest, edges, indices, areas, lines: tied, line_lengths, line_segments: segments, reach, mouth, iso, pressure, spine }
}

/// The position (or velocity) of `end` among `x`.
fn end_pos(x: &[DVec3], end: End) -> DVec3 {
    match end {
        End::P(p) => x[p as usize],
        End::S(a, k) => x[a as usize].lerp(x[a as usize + 1], k),
    }
}

/// The mean of `x` weighted by `m`; zero when they weigh nothing.
fn weighted_mean(m: &[f64], x: &[DVec3]) -> DVec3 {
    let total: f64 = m.iter().sum();
    if total > 0.0 {
        m.iter().zip(x).map(|(m, x)| *x * *m).sum::<DVec3>() / total
    } else {
        DVec3::ZERO
    }
}

/// Moves the ends of `e` to its rest length (only when stretched, unless `rigid`), weighted by their inverse masses.
fn project_edge(x: &mut [DVec3], w: &[f64], e: &Edge, rigid: bool) {
    let (a, b) = (e.a as usize, e.b as usize);
    let d = x[b] - x[a];
    let len = d.length();
    let c = len - e.rest;
    if (!rigid && c <= 0.0) || len < 1e-12 {
        return;
    }
    let sum = w[a] + w[b];
    if sum <= 0.0 {
        return;
    }
    let corr = d * (c / (len * sum));
    x[a] += corr * w[a];
    x[b] -= corr * w[b];
}

/// Pulls the particle of `p` back within its distance of its stick point, moving both by their inverse masses.
fn project_pin(x: &mut [DVec3], w: &[f64], p: &Pin) {
    let (i, a, k) = (p.p as usize, p.a as usize, p.k);
    let at = x[a].lerp(x[a + 1], k);
    let d = x[i] - at;
    let len = d.length();
    if len <= p.rest || len < 1e-12 {
        return;
    }
    let sum = w[i] + (1.0 - k) * (1.0 - k) * w[a] + k * k * w[a + 1];
    let n = d / len;
    let lambda = (len - p.rest) / sum;
    x[i] -= n * (lambda * w[i]);
    x[a] += n * (lambda * (1.0 - k) * w[a]);
    x[a + 1] += n * (lambda * k * w[a + 1]);
}

/// Lifts every particle of `x` under its lowest height `low` onto it, taking [`FRICTION`] of its horizontal motion since `prev`
/// away.
fn ground(x: &mut [DVec3], prev: &[DVec3], low: &[f64]) {
    for ((xi, pi), &floor) in x.iter_mut().zip(prev).zip(low) {
        if xi.z < floor {
            xi.z = floor;
            xi.x = pi.x + (xi.x - pi.x) * (1.0 - FRICTION);
            xi.y = pi.y + (xi.y - pi.y) * (1.0 - FRICTION);
        }
    }
}

/// The side force and spin of a filled canopy: its fabric particles `verts` (positions `x`, velocities `v`, inverse masses
/// `w`) about `centre`, `axis` from its confluence to its apex, `downstream` the way the air passes it, `q_area` its dynamic
/// pressure times drag area and inflation, `canopy` its index. Below [`TRIM_ANGLE`] the side force leans it further over,
/// beyond it pushes it back ([`SIDE_CN`]), turned by [`CONE`] about the flow so the lean creeps round; and lines of slightly
/// unequal length turn it slowly about its axis ([`SPIN_CN`]), one way or the other by canopy.
#[allow(clippy::too_many_arguments)]
fn canopy_moments(x: &[DVec3], v: &mut [DVec3], w: &[f64], verts: Range<usize>, axis: DVec3, downstream: DVec3, q_area: f64, centre: DVec3, canopy: usize) {
    let n = verts.len() as f64;
    let turn = if canopy.is_multiple_of(2) { 1.0 } else { -1.0 };
    if let Some(side) = (axis - downstream * axis.dot(downstream)).try_normalize() {
        let alpha = axis.angle_between(downstream);
        let trim = TRIM_ANGLE * TRIM_ANGLE;
        let cn = SIDE_CN * alpha.sin() * (trim - alpha * alpha) / (trim + alpha * alpha);
        let along = side * CONE.cos() + downstream.cross(side) * (turn * CONE.sin());
        let dv = along * (q_area * cn * H / n);
        for i in verts.clone() {
            v[i] += (dv * w[i]).clamp_length_max(MAX_GUST);
        }
    }
    let spin = q_area * SPIN_CN * turn * H / n;
    for i in verts {
        if let Some(around) = axis.cross(x[i] - centre).try_normalize() {
            v[i] += (around * (spin * w[i])).clamp_length_max(MAX_GUST);
        }
    }
}

/// The air on `stick` (positions `x`, velocities `v`, inverse masses `w`) in `wind` of density `rho`: drag end-on along its axis
/// on its frontal area, and across it on each lump of side area at that lump's place along it, from the velocity there, so a
/// section whose side area lies aft of its CG turns into the flow and a spinning one is damped. Each push is held to what
/// stops the flow at that point and to [`MAX_BODY_GUST`] a step.
fn body_air(stick: &Stick, x: &[DVec3], v: &mut [DVec3], w: &[f64], wind: DVec3, rho: f64) {
    let (f, a) = (stick.p as usize, stick.p as usize + 1);
    let Some(n) = (x[f] - x[a]).try_normalize() else { return };
    let (wf, wa) = (w[f], w[a]);
    let (mf, ma) = (1.0 / wf, 1.0 / wa);
    let along = ((v[f] * mf + v[a] * ma) / (mf + ma) - wind).dot(n);
    let limit = along.abs().min(MAX_BODY_GUST);
    let dv = (0.5 * rho * stick.frontal * along * along.abs() * H / (mf + ma)).clamp(-limit, limit);
    v[f] -= n * dv;
    v[a] -= n * dv;
    for &(cda, k) in &stick.lumps {
        let flow = v[f].lerp(v[a], k) - wind;
        let across = flow - n * flow.dot(n);
        let speed = across.length();
        if speed < 1e-9 {
            continue;
        }
        let weight = wf * (1.0 - k) * (1.0 - k) + wa * k * k;
        let impulse = (0.5 * rho * cda * speed * speed * H).min(speed.min(MAX_BODY_GUST) / weight);
        let j = across * (-impulse / speed);
        v[f] += j * ((1.0 - k) * wf);
        v[a] += j * (k * wa);
    }
}

/// Keeps the sections of each island apart and every rope and fabric particle out of them: each stick is a capsule (see
/// [`capsule`]); an overlap is pushed apart by inverse mass (sections by at most [`MAX_PUSH`] a pass, over [`SECTION_PASSES`]
/// passes) and the sliding at the contact damped by [`CONTACT_FRICTION`]. Two neighbours across a joint that opened are left
/// alone until they first come clear of each other, which marks the joint in `parted` ([`State::parted`]). `prev` holds the
/// positions at the start of the step, `low` the lowest each particle may go. Rope and fabric particles are kept out only with
/// `particles`.
fn collide(top: &Topology, low: &[f64], x: &mut [DVec3], prev: &[DVec3], parted: &mut [bool], particles: bool) {
    for island in &top.islands {
        let sticks = island.sticks.clone();
        let mut touching = false;
        for _ in 0..SECTION_PASSES {
            for i in sticks.clone() {
                for j in i + 1..sticks.end {
                    let (s1, s2) = (&top.sticks[i], &top.sticks[j]);
                    let fresh = (s1.last + 1 == s2.first).then_some(s1.last).filter(|&joint| !parted.get(joint).copied().unwrap_or(true));
                    let (a1, b1, r1, k1) = capsule(x, s1);
                    let (a2, b2, r2, k2) = capsule(x, s2);
                    let (u, t) = closest_segments(a1, b1, a2, b2);
                    let d = a1.lerp(b1, u) - a2.lerp(b2, t);
                    let dist = d.length();
                    if dist >= r1 + r2 {
                        if let Some(joint) = fresh {
                            parted[joint] = true;
                        }
                        continue;
                    }
                    if fresh.is_some() {
                        continue;
                    }
                    let n = d.try_normalize().or_else(|| ((a1 + b1) - (a2 + b2)).try_normalize()).unwrap_or_else(|| (b1 - a1).any_orthonormal_vector());
                    let (e1, e2) = (End::S(s1.p, k1.0 + u * (k1.1 - k1.0)), End::S(s2.p, k2.0 + t * (k2.1 - k2.0)));
                    resolve(x, prev, top, low, e1, e2, n, (r1 + r2 - dist).min(MAX_PUSH));
                    touching = true;
                }
            }
        }
        if !particles {
            continue;
        }
        // Where sections touch each other or the ground, a rope or fabric particle between them pushed out of one can be pushed
        // into the other: a second pass settles it.
        let loose = island.particles.start + 2 * sticks.len()..island.particles.end;
        let grounded = (island.particles.start..loose.start).any(|i| x[i].z <= low[i] + CLOTH_PAD);
        for _ in 0..if touching || grounded { 2 } else { 1 } {
            for si in sticks.clone() {
                let stick = &top.sticks[si];
                let (a, b, r, (k0, k1)) = capsule(x, stick);
                let pad = r + CLOTH_PAD.max(ROPE_PAD);
                let (lo, hi) = (a.min(b) - pad, a.max(b) + pad);
                for i in loose.clone() {
                    let p = x[i];
                    if p.cmplt(lo).any() || p.cmpgt(hi).any() || top.exempt[i] == si as u32 + 1 {
                        continue;
                    }
                    let t = closest_on_segment(a, b, p);
                    let d = p - a.lerp(b, t);
                    let (dist, reach) = (d.length(), r + top.pad[i]);
                    if dist >= reach {
                        continue;
                    }
                    let n = d.try_normalize().unwrap_or_else(|| (b - a).any_orthonormal_vector());
                    resolve(x, prev, top, low, End::P(i as u32), End::S(stick.p, k0 + t * (k1 - k0)), n, reach - dist);
                }
            }
        }
    }
}

/// The capsule of `stick` in `x`: its axis's ends, drawn in from the stick's ends by the radius so the capsule ends where the
/// section does (a point at the middle when it is shorter than its width), the radius, and where those ends lie along the stick
/// (0 fore to 1 aft).
fn capsule(x: &[DVec3], stick: &Stick) -> (DVec3, DVec3, f64, (f64, f64)) {
    let (f, a) = (x[stick.p as usize], x[stick.p as usize + 1]);
    let length = f.distance(a);
    let k = if length > 2.0 * stick.radius { stick.radius / length } else { 0.5 };
    (f.lerp(a, k), f.lerp(a, 1.0 - k), stick.radius, (k, 1.0 - k))
}

/// How far (0 to 1) along segment `a`-`b` the point nearest `p` lies.
fn closest_on_segment(a: DVec3, b: DVec3, p: DVec3) -> f64 {
    let d = b - a;
    let len = d.length_squared();
    if len > 1e-18 {
        ((p - a).dot(d) / len).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// How far (0 to 1) along segments `p1`-`q1` and `p2`-`q2` their nearest points lie (Ericson, Real-Time Collision Detection,
/// 5.1.9).
fn closest_segments(p1: DVec3, q1: DVec3, p2: DVec3, q2: DVec3) -> (f64, f64) {
    let (d1, d2, r) = (q1 - p1, q2 - p2, p1 - p2);
    let (a, e, f) = (d1.length_squared(), d2.length_squared(), d2.dot(r));
    const EPS: f64 = 1e-18;
    if a <= EPS && e <= EPS {
        return (0.0, 0.0);
    }
    if a <= EPS {
        return (0.0, (f / e).clamp(0.0, 1.0));
    }
    let c = d1.dot(r);
    if e <= EPS {
        return ((-c / a).clamp(0.0, 1.0), 0.0);
    }
    let b = d1.dot(d2);
    let denom = a * e - b * b;
    let s = if denom > EPS { ((b * f - c * e) / denom).clamp(0.0, 1.0) } else { 0.0 };
    let t = (b * s + f) / e;
    if t < 0.0 {
        ((-c / a).clamp(0.0, 1.0), 0.0)
    } else if t > 1.0 {
        (((b - c) / a).clamp(0.0, 1.0), 1.0)
    } else {
        (s, t)
    }
}

/// The inverse masses of `end`'s particles in `top` for a push along `dir`: none for a particle on the ground (at its lowest
/// height `low`) pushed down into it, which the ground holds.
fn masses(top: &Topology, low: &[f64], x: &[DVec3], end: End, dir: DVec3) -> [f64; 2] {
    let of = |i: usize| if dir.z < 0.0 && x[i].z <= low[i] + 1e-6 { 0.0 } else { top.w[i] };
    match end {
        End::P(p) => [of(p as usize), 0.0],
        End::S(a, _) => [of(a as usize), of(a as usize + 1)],
    }
}

/// The inverse mass of `end` for a push at it, its particles' being `m`.
fn end_weight(end: End, m: [f64; 2]) -> f64 {
    match end {
        End::P(_) => m[0],
        End::S(_, k) => (1.0 - k) * (1.0 - k) * m[0] + k * k * m[1],
    }
}

/// Moves `end` by `lambda` scaled by its particles' inverse masses `m` (a stick point's two particles by their lever shares).
fn shift(x: &mut [DVec3], end: End, m: [f64; 2], lambda: DVec3) {
    match end {
        End::P(p) => x[p as usize] += lambda * m[0],
        End::S(a, k) => {
            x[a as usize] += lambda * ((1.0 - k) * m[0]);
            x[a as usize + 1] += lambda * (k * m[1]);
        }
    }
}

/// Pushes `one` along `n` and `other` against it by `depth` between them, by inverse mass (the ground holding what it
/// supports, at `low`), then takes [`CONTACT_FRICTION`] of their sliding across `n` this step (since `prev`) away.
#[allow(clippy::too_many_arguments)]
fn resolve(x: &mut [DVec3], prev: &[DVec3], top: &Topology, low: &[f64], one: End, other: End, n: DVec3, depth: f64) {
    let (m1, m2) = (masses(top, low, x, one, n), masses(top, low, x, other, -n));
    let sum = end_weight(one, m1) + end_weight(other, m2);
    if sum <= 0.0 {
        return;
    }
    let lambda = n * (depth / sum);
    shift(x, one, m1, lambda);
    shift(x, other, m2, -lambda);
    let slide = (end_pos(x, one) - end_pos(prev, one)) - (end_pos(x, other) - end_pos(prev, other));
    let friction = (slide - n * slide.dot(n)) * (CONTACT_FRICTION / sum);
    shift(x, one, m1, -friction);
    shift(x, other, m2, friction);
}

/// Unit vertex normals of the triangles `indices` over `positions` (area weighted; `+z` where they cancel).
fn normals(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[f32; 3]> {
    let mut sum = vec![glam::Vec3::ZERO; positions.len()];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| glam::Vec3::from_array(positions[i as usize]));
        let n = (b - a).cross(c - a);
        for &i in t {
            sum[i as usize] += n;
        }
    }
    sum.into_iter().map(|n| n.try_normalize().unwrap_or(glam::Vec3::Z).to_array()).collect()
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

/// The speeds (m/s) the fore side of an opening joint goes forward at and the aft side goes aft at, when the sides weigh
/// `fore` and `aft` kg (a side's mass is its section's, with any canopy packed in it, so the pack goes with it) and the joint's
/// charge gives them `energy` joules (`None` for a stage separation, which parts at [`STAGE_KICK`]). The relative speed is
/// [`bowshock_model::relative_speed`] and the momentum is conserved: the fore side gets `aft / (fore + aft)` of it and the aft
/// side `fore / (fore + aft)`. A side weighs at least [`MIN_MASS`].
fn separation(energy: Option<f64>, fore: f64, aft: f64) -> (f64, f64) {
    let (fore, aft) = (fore.max(MIN_MASS), aft.max(MIN_MASS));
    let speed = energy.map_or(STAGE_KICK, |e| bowshock_model::relative_speed(e, fore, aft));
    let total = fore + aft;
    (speed * aft / total, speed * fore / total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulate::rig::tests::{deploy_time, dual, fly, two_stage_dual};
    use bowshock_model::Rocket;
    use bowshock_sim::EventKind;

    /// `rocket` flown in calm air and its rig baked.
    fn baked(rocket: &Rocket) -> Baked {
        RigSim::bake(&rig::rig(rocket), &Arc::new(fly(rocket)))
    }

    /// The two-stage example rocket.
    fn two_stage() -> Rocket {
        Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/two_stage.bowshock")).expect("the example loads")
    }

    /// When the last trajectory of `baked` ends.
    fn last_landing(baked: &Baked) -> f64 {
        baked.sim.tracks.iter().map(|t| t.land).filter(|t| t.is_finite()).fold(0.0, f64::max)
    }

    /// Area of `cloth` projected across `dir` (signed, so folds cancel).
    fn projected(baked: &Baked, cloth: &ClothFrame, dir: DVec3) -> f64 {
        let p = |i: u32| DVec3::from_array(cloth.positions[i as usize].map(f64::from));
        let sum: f64 =
            baked.canopy_triangles(cloth.canopy).as_chunks::<3>().0.iter().map(|t| (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).dot(dir) / 2.0).sum();
        sum.abs()
    }

    /// The inflated disc of canopy `c`.
    fn disc(baked: &Baked, c: usize) -> f64 {
        std::f64::consts::PI * baked.sim.meshes[c].mouth.powi(2)
    }

    /// Length of `rope` over its rest length.
    fn stretch(rope: &RopeFrame) -> f64 {
        let p: Vec<DVec3> = rope.points.iter().map(|p| DVec3::from_array(p.map(f64::from))).collect();
        p.windows(2).map(|w| w[0].distance(w[1])).sum::<f64>() / rope.rest
    }

    /// Steps through every step of `baked` as a cursor does, calling `check` with the time and state after each.
    fn walk(baked: &Baked, mut check: impl FnMut(&State)) {
        let mut s = baked.restored(0);
        while s.n < baked.sim.end {
            baked.step(&mut s);
            check(&s);
        }
    }

    #[test]
    fn frames_are_the_same_however_the_time_is_reached() {
        let baked = baked(&dual(true));
        let result = baked.sim.result.clone();
        let main = deploy_time(&result, "Main") + 1.37;
        let drogue = deploy_time(&result, "Drogue") + 0.61;
        let first = baked.frame_at(main, 1.0);
        assert!(!first.canopies.is_empty() && !first.ropes.is_empty());
        let _ = baked.frame_at(drogue, 1.0);
        let _ = baked.frame_at(main + 3.0, 2.0);
        assert_eq!(baked.frame_at(main, 1.0), first, "frame_at gives the same frame after visiting other times");
        let mut cursor = Cursor::default();
        let mut t = main - 2.2;
        while t < main {
            let _ = cursor.advance_to(&baked, t, 1.0);
            t += 1.0 / 60.0;
        }
        assert_eq!(cursor.advance_to(&baked, main, 1.0), first, "playing up to a time gives the frame of jumping there");
        let _ = cursor.advance_to(&baked, drogue, 1.0);
        assert_eq!(cursor.advance_to(&baked, main, 1.0), first, "and jumping back and forth");
    }

    #[test]
    fn ropes_stay_close_to_their_length_under_steady_descent() {
        let baked = baked(&dual(true));
        let result = baked.sim.result.clone();
        for (t, cords) in [(deploy_time(&result, "Drogue") + 5.0, 1), (deploy_time(&result, "Main") + 10.0, 2)] {
            let frame = baked.frame_at(t, 1.0);
            assert_eq!(frame.ropes.iter().filter(|r| r.kind == RopeKind::Cord).count(), cords, "at {t} s");
            assert_eq!(frame.ropes.iter().filter(|r| r.kind == RopeKind::Line).count(), 6 * cords, "six lines a canopy at {t} s");
            for rope in &frame.ropes {
                let stretch = stretch(rope);
                assert!(stretch < 1.03, "at {t} s a {:?} of {} m is {stretch} times its length", rope.kind, rope.rest);
            }
        }
    }

    #[test]
    fn a_canopy_opens_from_its_bag_under_steady_descent() {
        let baked = baked(&dual(true));
        let result = baked.sim.result.clone();
        for (name, after) in [("Drogue", 5.0), ("Main", 10.0)] {
            let deploy = deploy_time(&result, name);
            let area = |t: f64| {
                let frame = baked.frame_at(t, 1.0);
                let cloth = frame.canopies.iter().find(|c| c.name == name).expect("the canopy is out");
                let air = baked.sim.tracks[0].at(t);
                let dir = (air.vel - air.wind).normalize();
                projected(&baked, cloth, dir) / disc(&baked, cloth.canopy)
            };
            let fresh = area(deploy + 2.0 * H);
            assert!(fresh < 0.05, "{name} right out of the bag covers {fresh} of its disc");
            let open = area(deploy + after);
            assert!(open > 0.6, "{name} {after} s after deploying covers only {open} of its disc");
        }
    }

    #[test]
    fn islands_ride_their_trajectories() {
        for tethered in [true, false] {
            let baked = baked(&dual(tethered));
            let mut checked = 0;
            walk(&baked, |s| {
                let Some(top) = baked.sim.topology(s.k) else { return };
                let t = s.n as f64 * H;
                for island in &top.islands {
                    let track = &baked.sim.tracks[island.track];
                    if t > track.land - 2.0 {
                        continue;
                    }
                    let sticks = island.particles.start..island.particles.start + 2 * island.sticks.len();
                    let centre = weighted_mean(&top.anchor[sticks.clone()], &s.x[sticks]);
                    let off = centre.distance(track.at(t).pos);
                    assert!(off < 0.01, "at {t} s an island's centre of mass is {off} m off its trajectory");
                    checked += 1;
                }
            });
            assert!(checked > 1000, "{checked} checks");
        }
    }

    #[test]
    fn each_stage_comes_apart_in_islands_on_its_own_trajectories() {
        let baked = baked(&two_stage_dual());
        let result = baked.sim.result.clone();
        let branch = |name: &str| result.branches.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no branch {name}"));
        let (booster, nose) = (branch("Booster"), branch("Nose cone to Payload bay + Drogue"));
        // Every island stays on its trajectory, and each of the three pieces under a canopy is one at some point.
        let mut seen = std::collections::BTreeSet::new();
        walk(&baked, |s| {
            let Some(top) = baked.sim.topology(s.k) else { return };
            let t = s.n as f64 * H;
            for island in &top.islands {
                let track = &baked.sim.tracks[island.track];
                if t > track.land - 2.0 {
                    continue;
                }
                let sticks = island.particles.start..island.particles.start + 2 * island.sticks.len();
                let off = weighted_mean(&top.anchor[sticks.clone()], &s.x[sticks]).distance(track.at(t).pos);
                assert!(off < 0.01, "at {t} s the island of {:?} is {off} m off its trajectory", island.src);
                seen.insert(island.src.branch());
            }
        });
        assert!(seen.contains(&None) && seen.contains(&Some(booster)) && seen.contains(&Some(nose)), "{seen:?}");
        // Under the mains: the sustainer's cord on the main track ties its band to its tube; each canopy rides its piece.
        let frame = baked.frame_at(deploy_time(&result, "Main") + 5.0, 1.0);
        let cords: Vec<&RopeFrame> = frame.ropes.iter().filter(|r| r.kind == RopeKind::Cord).collect();
        assert_eq!(cords.len(), 1);
        assert_eq!(cords[0].branch, None);
        assert!((cords[0].rest - 3.0).abs() < 1e-9);
        let on: Vec<(&str, Option<usize>)> = frame.canopies.iter().map(|c| (c.name.as_str(), c.branch)).collect();
        for want in [("Drogue", Some(nose)), ("Main", None)] {
            assert!(on.contains(&want), "{want:?} not in {on:?}");
        }
        let booster_out = result.branches[booster].trajectory.events.iter().find(|e| e.kind == EventKind::Deploy("Booster main".to_string())).unwrap().t;
        let frame = baked.frame_at(booster_out + 5.0, 1.0);
        assert!(
            frame.canopies.iter().any(|c| c.name == "Booster main" && c.branch == Some(booster)),
            "{:?}",
            frame.canopies.iter().map(|c| (&c.name, c.branch)).collect::<Vec<_>>()
        );
        assert!(frame.ropes.iter().all(|r| r.kind != RopeKind::Cord), "the booster's joints have no cord");
    }

    /// The deepest any two sections of an island overlap and the deepest any rope or fabric particle is inside a section
    /// (its own attachment's neighbourhood left out), in `top` at positions `x`.
    fn overlaps(top: &Topology, x: &[DVec3]) -> (f64, f64) {
        let (mut sections, mut particles) = (0.0f64, 0.0f64);
        for island in &top.islands {
            for i in island.sticks.clone() {
                let (a1, b1, r1, _) = capsule(x, &top.sticks[i]);
                for j in i + 1..island.sticks.end {
                    let (a2, b2, r2, _) = capsule(x, &top.sticks[j]);
                    let (u, t) = closest_segments(a1, b1, a2, b2);
                    sections = sections.max(r1 + r2 - a1.lerp(b1, u).distance(a2.lerp(b2, t)));
                }
                for p in island.particles.start + 2 * island.sticks.len()..island.particles.end {
                    if top.exempt[p] != i as u32 + 1 {
                        particles = particles.max(r1 - x[p].distance(a1.lerp(b1, closest_on_segment(a1, b1, x[p]))));
                    }
                }
            }
        }
        (sections, particles)
    }

    #[test]
    fn nothing_is_lost_buried_or_passed_through_over_a_whole_flight() {
        for (name, rocket) in [("dual", dual(true)), ("loose", dual(false)), ("two stage", two_stage()), ("two stage dual deploy", two_stage_dual())] {
            let baked = baked(&rocket);
            let mut checked = 0;
            walk(&baked, |s| {
                let t = s.n as f64 * H;
                for (i, p) in s.x.iter().enumerate() {
                    assert!(p.is_finite() && p.z >= -1e-3, "{name} at {t} s: particle {i} of {} is at {p}", s.x.len());
                }
                assert!(s.v.iter().all(|v| v.is_finite()) && s.q.iter().all(|q| q.is_finite()));
                let Some(top) = baked.sim.topology(s.k).filter(|_| t > baked.sim.steps[s.k].t + 0.5) else { return };
                let (sections, particles) = overlaps(top, &s.x);
                assert!(sections < 0.005, "{name} at {t} s: two sections overlap by {sections} m");
                assert!(particles < 0.005, "{name} at {t} s: a rope or fabric particle is {particles} m inside a section");
                checked += 1;
            });
            assert!(name == "two stage" || checked > 1000, "{name}: {checked} checks");
            let end = baked.end();
            let mut t = 0.0;
            while t <= end {
                let frame = baked.frame_at(t, 1.0);
                let points = frame.ropes.iter().flat_map(|r| r.points.iter()).chain(frame.canopies.iter().flat_map(|c| c.positions.iter()));
                for p in points {
                    assert!(p.iter().all(|c| c.is_finite()) && p[2] >= -1e-3, "at {t} s: {p:?}");
                }
                assert!(frame.bodies.iter().all(|b| b.position.iter().all(|c| c.is_finite())));
                t += 0.5;
            }
        }
    }

    #[test]
    fn the_air_moves_the_sections() {
        let rocket = dual(true);
        let result = Arc::new(fly(&rocket));
        let rig = rig::rig(&rocket);
        let with = RigSim::new(&rig, &result).run();
        let mut still = RigSim::new(&rig, &result);
        still.body_drag = false;
        let without = still.run();
        let t = deploy_time(&result, "Drogue") + 5.0;
        let (a, b) = (with.frame_at(t, 1.0), without.frame_at(t, 1.0));
        assert_eq!(a.bodies.len(), b.bodies.len());
        let moved = a.bodies.iter().zip(&b.bodies).map(|(p, q)| DVec3::from_array(p.position).distance(DVec3::from_array(q.position))).fold(0.0, f64::max);
        let turned = a.bodies.iter().zip(&b.bodies).map(|(p, q)| (quat(p.attitude) * DVec3::X).angle_between(quat(q.attitude) * DVec3::X)).fold(0.0, f64::max);
        assert!(moved > 0.05 || turned > 0.1, "drag on the sections moves them {moved} m and turns them {turned} rad");
    }

    #[test]
    fn canopies_lie_on_the_ground_after_landing() {
        for tethered in [true, false] {
            let baked = baked(&dual(tethered));
            let frame = baked.frame_at(last_landing(&baked) + TAIL, 1.0);
            assert!(!frame.canopies.is_empty());
            for cloth in &frame.canopies {
                let top = cloth.positions.iter().map(|p| p[2]).fold(0.0, f32::max);
                assert!(top < 0.5, "{} still reaches {top} m", cloth.name);
            }
        }
    }

    /// Over terrain the pieces come to rest on it, not on the pad's level: on ground that rises towards the landing (the flight was
    /// flown flat, so it touches down under the slope and is lifted onto it) and on ground that falls away (it drops onto it), with
    /// nothing under the ground and the canopies lying on it.
    #[test]
    fn the_rig_comes_to_rest_on_the_terrain() {
        let rocket = dual(true);
        let result = Arc::new(fly(&rocket));
        let [e, n] = result.summary.landing_position;
        let len = e.hypot(n).max(1.0);
        for slope in [0.04, -0.04] {
            let mut rig = rig::rig(&rocket);
            let (ux, uy) = (e / len, n / len);
            rig.ground = rig::Ground(Some(Arc::new(bowshock_sim::terrain::Terrain::sampled(0.0, 5_000.0, move |x, y| slope * (x * ux + y * uy)))));
            let ground = rig.ground.clone();
            let baked = RigSim::bake(&rig, &result);
            let frame = baked.frame_at(last_landing(&baked) + TAIL, 1.0);
            let under = |p: [f32; 3]| f64::from(p[2]) - ground.at(f64::from(p[0]), f64::from(p[1]));
            let points: Vec<[f32; 3]> = frame
                .ropes
                .iter()
                .flat_map(|r| r.points.iter().copied())
                .chain(frame.canopies.iter().flat_map(|c| c.positions.iter().copied()))
                .chain(frame.bodies.iter().map(|b| b.position.map(|v| v as f32)))
                .collect();
            assert!(!points.is_empty());
            for p in &points {
                assert!(under(*p) > -0.05, "slope {slope}: {p:?} is {:.2} m under the ground", -under(*p));
            }
            for cloth in &frame.canopies {
                let top = cloth.positions.iter().map(|p| under(*p)).fold(f64::MIN, f64::max);
                assert!(top < 0.6, "slope {slope}: {} still reaches {top:.2} m above the ground", cloth.name);
            }
            let lowest = frame.bodies.iter().map(|b| under(b.position.map(|v| v as f32))).fold(f64::MAX, f64::min);
            assert!(lowest < 0.5, "slope {slope}: the bodies rest on the ground, lowest {lowest:.2} m above it");
        }
    }

    #[test]
    #[ignore = "prints the dual-deploy rig over time, for tuning"]
    fn prints_the_dual_deploy_rig_over_time() {
        let started = std::time::Instant::now();
        let baked = baked(&dual(true));
        let bake = started.elapsed();
        let result = baked.sim.result.clone();
        println!(
            "bake {bake:?} to {:.1} s, {} snapshots; drogue {:.2} s, main {:.2} s",
            baked.end(),
            baked.snapshots.len(),
            deploy_time(&result, "Drogue"),
            deploy_time(&result, "Main")
        );
        let mut t = deploy_time(&result, "Drogue") - 0.5;
        while t <= baked.end() {
            let frame = baked.frame_at(t, 1.0);
            let air = baked.sim.tracks[0].at(t);
            let dir = (air.vel - air.wind).try_normalize().unwrap_or(DVec3::NEG_Z);
            let areas: Vec<String> = frame
                .canopies
                .iter()
                .map(|c| {
                    format!(
                        "{} {:.2} top {:.2}",
                        c.name,
                        projected(&baked, c, dir) / disc(&baked, c.canopy),
                        c.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max)
                    )
                })
                .collect();
            let cords: Vec<String> = frame.ropes.iter().filter(|r| r.kind == RopeKind::Cord).map(|r| format!("{:.3}", stretch(r))).collect();
            let lines = frame.ropes.iter().filter(|r| r.kind == RopeKind::Line).map(stretch).fold(0.0, f64::max);
            // Each body: its nose's vertical component and its pivot's height over the trajectory.
            let bodies: Vec<String> =
                frame.bodies.iter().map(|b| format!("{:+.2}@{:+.2}", (quat(b.attitude) * DVec3::X).z, b.position[2] - air.pos.z)).collect();
            println!(
                "{t:7.2} s  v {:6.1}  z {:7.1}  {}  cords {}  lines max {lines:.3}  bodies {}",
                air.vel.z,
                air.pos.z,
                areas.join(", "),
                cords.join(" "),
                bodies.join(" ")
            );
            t += if t < deploy_time(&result, "Drogue") + 3.0 || (t - deploy_time(&result, "Main")).abs() < 4.0 { 0.25 } else { 2.0 };
        }
    }

    /// How canopy `cloth` of state `s` sits: its apex's height over its confluence (m), the tilt (deg) of its vector area (the
    /// sum of its triangles' outward area vectors, which points from the mouth to the apex) from `+z`, and the share of its
    /// fabric (by area) whose outward normal points up, downstream of a descent.
    fn stance(baked: &Baked, s: &State, cloth: &Cloth) -> (f64, f64, f64) {
        let mesh = &baked.sim.meshes[cloth.canopy];
        let base = cloth.cloth as usize;
        let confluence = end_pos(&s.x, cloth.confluence);
        let (mut vector, mut up, mut total) = (DVec3::ZERO, 0.0, 0.0);
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| s.x[base + i as usize]);
            let area = (b - a).cross(c - a) / 2.0;
            vector += area;
            total += area.length();
            if area.z > 0.0 {
                up += area.length();
            }
        }
        (s.x[base].z - confluence.z, vector.angle_between(DVec3::Z).to_degrees(), up / total.max(1e-12))
    }

    /// A straight descent in still air at sea-level density from 1000 m: samples every 0.05 s from 0 to `end` (where it lands),
    /// falling at `speed(t)` m/s with the nose level, `recovery_cd_area` `cda(t)`, the CG at station `cg`, and a deployment of
    /// each of `deploys` (time, device name).
    fn descent(end: f64, cg: f64, speed: impl Fn(f64) -> f64, cda: impl Fn(f64) -> f64, deploys: &[(f64, &str)]) -> FlightResult {
        let dt = 0.05;
        let mut z = 1000.0;
        let mut samples = Vec::new();
        for i in 0..=(end / dt).round() as usize {
            let t = i as f64 * dt;
            if i > 0 {
                z -= (speed(t - dt) + speed(t)) / 2.0 * dt;
            }
            let v = speed(t);
            samples.push(Sample {
                t,
                position: [0.0, 0.0, z],
                velocity: [0.0, 0.0, -v],
                altitude: z,
                speed: v,
                air_speed: v,
                vertical_velocity: -v,
                air_density: 1.225,
                recovery_cd_area: cda(t),
                cg,
                attitude: [1.0, 0.0, 0.0, 0.0],
                ..Sample::default()
            });
        }
        let event = |t: f64, kind: EventKind| bowshock_sim::Event { t, kind, altitude: 0.0, stage: None };
        let mut events: Vec<bowshock_sim::Event> = deploys.iter().map(|&(t, name)| event(t, EventKind::Deploy(name.to_string()))).collect();
        events.push(event(end, EventKind::Landing));
        FlightResult { trajectory: bowshock_sim::Trajectory { samples, events }, ..FlightResult::default() }
    }

    /// A share of the way from 0 to 1 over `from..from + span`, clamped.
    fn ramp(t: f64, from: f64, span: f64) -> f64 {
        ((t - from) / span).clamp(0.0, 1.0)
    }

    /// One section (nose cone and tube, 3 in across) with a 0.9 m parachute "Chute" packed in its aft half that opens no joint.
    fn single() -> Rocket {
        let mut r = Rocket::default();
        r.insert(0, bowshock_model::PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 })
            .unwrap();
        let tube = r.insert(1, bowshock_model::PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let chute = bowshock_model::InternalKind::Parachute {
            diameter: 0.9,
            cd: 0.8,
            line_count: 6,
            line_length: 0.9,
            line_material: bowshock_model::MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.1,
            packed_diameter: None,
            deploy: bowshock_model::Deployment { event: bowshock_model::DeployEvent::Apogee, delay: 0.0 },
        };
        let id = r.attach_internal(tube, 0.4, chute).unwrap();
        r.set_name(id, Some("Chute".to_string()));
        r.set_device_joint(id, bowshock_model::JointChoice::Closed);
        r
    }

    /// The state of `baked` at `t`, as a cursor reaches it.
    fn state_at(baked: &Baked, t: f64) -> State {
        let mut cursor = Cursor::default();
        let _ = cursor.advance_to(baked, t, 1.0);
        cursor.state.expect("a state")
    }

    /// Every stick end of `s` in `top`: the highest (m).
    fn highest_stick(top: &Topology, s: &State) -> f64 {
        top.sticks.iter().flat_map(|st| [s.x[st.p as usize].z, s.x[st.p as usize + 1].z]).fold(f64::MIN, f64::max)
    }

    /// One canopy on one body in a steady 8 m/s descent: it settles apex up over the body, within 20 degrees of the vertical,
    /// its fabric facing downstream.
    #[test]
    fn a_canopy_streams_upright_above_the_body_it_carries() {
        let rocket = single();
        let rig = rig::rig(&rocket);
        assert_eq!((rig.sections.len(), rig.canopies.len()), (1, 1), "{:?}", rig.canopies);
        let cda = rig.canopies[0].cd_area;
        let result = Arc::new(descent(20.0, rig.dry_cg(0, 0), |_| 8.0, |t| cda * ramp(t, 0.5, 1.0), &[(0.5, "Chute")]));
        let baked = RigSim::bake(&rig, &result);
        let mut wrong = Vec::new();
        let mut t = 5.0;
        while t < 20.0 {
            let s = state_at(&baked, t);
            let top = baked.sim.topology(s.k).expect("simulated");
            let cloth = &top.cloths[0];
            let (rise, tilt, up) = stance(&baked, &s, cloth);
            let above = s.x[cloth.cloth as usize].z - highest_stick(top, &s);
            println!("{t:5.1} s: apex {rise:+.2} m over the confluence, {above:+.2} m over the body, tilt {tilt:.0} deg, {up:.2} upright");
            if rise <= 0.0 || above <= 0.0 || tilt >= 20.0 || up <= 0.8 {
                wrong.push(t);
            }
            t += 1.0;
        }
        assert!(wrong.is_empty(), "below the body, leaning past 20 deg or turned over at {wrong:?} s");
    }

    /// A canopy out while the body still rises streams below it, and turns over to stream above once the body falls.
    #[test]
    fn a_canopy_out_on_the_way_up_turns_over_once_the_body_falls() {
        let rocket = single();
        let rig = rig::rig(&rocket);
        let cda = rig.canopies[0].cd_area;
        // Out at 0.3 s while still rising at 7 m/s, so it streams out below; falling at 8 m/s from 1.8 s.
        let result = Arc::new(descent(20.0, rig.dry_cg(0, 0), |t| (9.81 * t - 10.0).min(8.0), |t| cda * ramp(t, 0.3, 1.0), &[(0.3, "Chute")]));
        let baked = RigSim::bake(&rig, &result);
        let mut wrong = Vec::new();
        let mut t = 0.5;
        while t < 20.0 {
            let s = state_at(&baked, t);
            let top = baked.sim.topology(s.k).expect("simulated");
            let cloth = &top.cloths[0];
            let (rise, tilt, up) = stance(&baked, &s, cloth);
            let above = s.x[cloth.cloth as usize].z - highest_stick(top, &s);
            println!("{t:5.1} s: apex {rise:+.2} m over the confluence, {above:+.2} m over the body, tilt {tilt:.0} deg, {up:.2} upright");
            if t >= 6.0 && (rise <= 0.0 || above <= 0.0 || tilt >= 20.0 || up <= 0.8) {
                wrong.push(t);
            }
            t += 0.5;
        }
        assert!(wrong.is_empty(), "below the body, leaning past 20 deg or turned over at {wrong:?} s");
    }

    /// The main opening above a drogue slows the rig from 25 to 6.5 m/s: the drogue still streams above its tie on the cord,
    /// right way up.
    #[test]
    fn a_drogue_keeps_streaming_above_its_tie_under_the_main() {
        let rocket = dual(true);
        let rig = rig::rig(&rocket);
        let cda = |name: &str| rig.canopies.iter().find(|c| c.name == name).unwrap().cd_area;
        let (drogue, main) = (cda("Drogue"), cda("Main"));
        // Under the drogue at 25 m/s, then the main opens at 6 s and the rig slows to 6.5 m/s.
        let speed = |t: f64| if t < 6.0 { 25.0 } else { 6.5 + 18.5 * (-(t - 6.0) / 0.4).exp() };
        let area = |t: f64| drogue * ramp(t, 0.5, 0.5) + main * ramp(t, 6.0, 1.0);
        let result = Arc::new(descent(26.0, rig.dry_cg(0, 2), speed, area, &[(0.5, "Drogue"), (6.0, "Main")]));
        let baked = RigSim::bake(&rig, &result);
        let mut wrong = Vec::new();
        let mut t = 6.5;
        while t < 26.0 {
            let s = state_at(&baked, t);
            let top = baked.sim.topology(s.k).expect("simulated");
            for cloth in &top.cloths {
                let name = &rig.canopies[cloth.canopy].name;
                let (rise, tilt, up) = stance(&baked, &s, cloth);
                println!("{t:5.1} s: {name:6} apex {rise:+.2} m over its tie, tilt {tilt:3.0} deg, {up:.2} upright");
                let lean = if name == "Main" { 20.0 } else { 45.0 };
                if t >= 10.0 && (rise <= 0.0 || tilt >= lean || up <= 0.6) {
                    wrong.push((t, name.clone()));
                }
            }
            t += 0.5;
        }
        assert!(wrong.is_empty(), "under its tie, leaning too far or turned over: {wrong:?}");
    }

    /// How alive the dual-deploy rig is under its main, flown in a 5 m/s wind with `turbulence`: the main's tilt from the
    /// vertical, RMS (deg); the least, over the sections, of how much a section's tilt varies (its standard deviation, deg);
    /// and the most a cord bends (deg, between its first and last segments), sampled every quarter second.
    fn liveliness(turbulence: bowshock_sim::Turbulence) -> (f64, f64, f64) {
        let rocket = dual(true);
        let launch = bowshock_sim::Launch { wind_speed: 5.0, turbulence, ..bowshock_sim::Launch::default() };
        let input = bowshock_sim::from_model::sim_input(&rocket, &bowshock_motors::MotorDb::bundled(), bowshock_sim::from_model::Phase::Full, launch)
            .expect("it flies");
        let result = Arc::new(bowshock_sim::simulate(&input));
        let rig = rig::rig(&rocket);
        let baked = RigSim::bake(&rig, &result);
        let main = deploy_time(&result, "Main");
        let (mut tilt, mut count, mut bend) = (0.0, 0.0, 0.0f64);
        let mut sections: Vec<Vec<f64>> = Vec::new();
        let mut cursor = Cursor::default();
        let mut t = main + 5.0;
        while t < baked.sim.tracks[0].land - 3.0 {
            let _ = cursor.advance_to(&baked, t, 1.0);
            let s = cursor.state.as_ref().unwrap();
            let top = baked.sim.topology(s.k).unwrap();
            let cloth = top.cloths.iter().find(|c| rig.canopies[c.canopy].name == "Main").unwrap();
            tilt += stance(&baked, s, cloth).1.powi(2);
            count += 1.0;
            sections.resize(top.sticks.len(), Vec::new());
            for (i, st) in top.sticks.iter().enumerate() {
                sections[i].push((s.x[st.p as usize] - s.x[st.p as usize + 1]).angle_between(DVec3::Z).to_degrees().min(180.0));
            }
            for cord in &top.cords {
                let points: Vec<DVec3> = std::iter::once(end_pos(&s.x, cord.a))
                    .chain(s.x[cord.start as usize..cord.start as usize + CORD_SEGMENTS - 1].iter().copied())
                    .chain(std::iter::once(end_pos(&s.x, cord.b)))
                    .collect();
                let (first, last) = (points[1] - points[0], points[points.len() - 1] - points[points.len() - 2]);
                bend = bend.max(first.angle_between(last).to_degrees());
            }
            t += 0.25;
        }
        let spread = |a: &Vec<f64>| {
            let mean = a.iter().sum::<f64>() / a.len() as f64;
            (a.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / a.len() as f64).sqrt()
        };
        ((tilt / count).sqrt(), sections.iter().map(spread).fold(f64::INFINITY, f64::min), bend)
    }

    /// Under the main in a gusty wind the canopy swings, the sections tilt and keep moving, and the cords bend; in still air the
    /// canopy still swings (it is unstable near zero angle of attack), within the same band of a real canopy's swing.
    #[test]
    fn a_descent_in_gusts_keeps_the_rig_moving() {
        let (tilt, section, bend) = liveliness(bowshock_sim::Turbulence::Med);
        println!("turbulence Med: main tilt RMS {tilt:.1} deg, least section tilt spread {section:.1} deg, cords bend up to {bend:.0} deg");
        assert!((4.0..=15.0).contains(&tilt), "the main swings {tilt} deg RMS");
        assert!(section > 1.0, "a section's tilt varies by only {section} deg");
        assert!(bend > 5.0, "the cords stay straight: {bend} deg");
        let (calm, _, _) = liveliness(bowshock_sim::Turbulence::Off);
        println!("turbulence Off: main tilt RMS {calm:.1} deg");
        assert!((1.0..=15.0).contains(&calm), "in still air the main swings {calm} deg RMS");
    }

    /// Under a drogue tied on the cord near the booster, the two sides hang apart along the cord, never touching.
    #[test]
    fn under_a_drogue_on_a_cord_the_two_sides_hang_apart() {
        let rocket = dual(true);
        let rig = rig::rig(&rocket);
        let drogue = rig.canopies.iter().find(|c| c.name == "Drogue").unwrap().cd_area;
        let result = Arc::new(descent(20.0, rig.dry_cg(0, 2), |_| 25.0, |t| drogue * ramp(t, 0.5, 0.5), &[(0.5, "Drogue")]));
        let baked = RigSim::bake(&rig, &result);
        let cord = rig.joints[1].cord;
        let (mut least_apart, mut least_gap) = (f64::INFINITY, f64::INFINITY);
        walk(&baked, |s| {
            let t = s.n as f64 * H;
            let Some(top) = baked.sim.topology(s.k).filter(|_| (3.5..20.0).contains(&t)) else { return };
            let [one, two] = [&top.sticks[0], &top.sticks[1]];
            let middle = |st: &Stick| (s.x[st.p as usize] + s.x[st.p as usize + 1]) / 2.0;
            let (a1, b1, r1, _) = capsule(&s.x, one);
            let (a2, b2, r2, _) = capsule(&s.x, two);
            let (u, v) = closest_segments(a1, b1, a2, b2);
            least_gap = least_gap.min(a1.lerp(b1, u).distance(a2.lerp(b2, v)) - r1 - r2);
            if t >= 6.0 {
                least_apart = least_apart.min((middle(one).z - middle(two).z).abs());
            }
            if s.n % 240 == 0 {
                println!(
                    "{t:5.1} s: middles {:+.2} and {:+.2} m, gap {:.2} m",
                    middle(one).z - 1000.0 + 25.0 * t,
                    middle(two).z - 1000.0 + 25.0 * t,
                    least_gap
                );
            }
        });
        println!("least vertical separation {least_apart:.2} m ({:.0} % of the {cord} m cord), least gap {least_gap:.3} m", least_apart / cord * 100.0);
        assert!(least_apart > 0.4 * cord, "the two sides hang only {least_apart} m apart on a {cord} m cord");
        assert!(least_gap > 0.0, "the two sides touch: {least_gap} m");
    }

    /// Prints a document's rig and, every half second, each island's canopies (height of the confluence over the trajectory,
    /// the apex over the confluence, tilt, share of fabric facing downstream) and sticks.
    #[test]
    #[ignore = "prints a document's rig under its canopies: BOWSHOCK_RIG_DOC=<file.ork|file.bowshock>, else the dual-deploy fixture"]
    fn prints_a_documents_rig() {
        let rocket = match std::env::var("BOWSHOCK_RIG_DOC") {
            Ok(path) if path.ends_with(".ork") => bowshock_model::ork::import_file(&path).expect("the design imports").rocket,
            Ok(path) => Rocket::from_bytes(&std::fs::read(&path).expect("the document reads")).expect("the document loads"),
            Err(_) => dual(true),
        };
        let rig = rig::rig(&rocket);
        println!("sections {:#?}\njoints {:#?}\ncanopies {:#?}", rig.sections, rig.joints, rig.canopies);
        // The document's first flight's conditions (wind, rail), as the app flies it; calm air without one.
        let launch = rocket
            .flights()
            .first()
            .map_or_else(bowshock_sim::Launch::default, |def| bowshock_app_core::flight::launch_of(&bowshock_app_core::flight::Spec::of(def)));
        let input = bowshock_sim::from_model::sim_input(&rocket, &bowshock_motors::MotorDb::bundled(), bowshock_sim::from_model::Phase::Full, launch)
            .expect("it flies");
        let result = Arc::new(bowshock_sim::simulate(&input));
        println!("descent {:?}", result.summary.descent_rates);
        for (i, b) in result.branches.iter().enumerate() {
            println!("branch {i} {} {:?} from {:.2} s", b.name, b.kind, b.start);
        }
        let started = std::time::Instant::now();
        let baked = RigSim::bake(&rig, &result);
        println!("bake {:?}", started.elapsed());
        let mut events: Vec<(f64, String)> = result.trajectory.events.iter().map(|e| (e.t, format!("{:?}", e.kind))).collect();
        for b in &result.branches {
            events.extend(b.trajectory.events.iter().map(|e| (e.t, format!("{} {:?}", b.name, e.kind))));
        }
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        println!("events {events:?}");
        let mut cursor = Cursor::default();
        let mut t = 0.0;
        while t <= baked.end() {
            let _ = cursor.advance_to(&baked, t, 1.0);
            let s = cursor.state.as_ref().unwrap();
            if let Some(top) = baked.sim.topology(s.k) {
                for (ii, island) in top.islands.iter().enumerate() {
                    let air = baked.sim.tracks[island.track].at(t);
                    let canopies: Vec<String> = top
                        .cloths
                        .iter()
                        .filter(|c| c.island == ii)
                        .map(|c| {
                            let (rise, tilt, up) = stance(&baked, s, c);
                            let at = end_pos(&s.x, c.confluence).z - air.pos.z;
                            format!("{} @{at:+.2} rise {rise:+.2} tilt {tilt:3.0} up {up:.2}", rig.canopies[c.canopy].name)
                        })
                        .collect();
                    let sticks: Vec<String> = top.sticks[island.sticks.clone()]
                        .iter()
                        .map(|st| {
                            let (f, a) = (s.x[st.p as usize], s.x[st.p as usize + 1]);
                            format!("{}-{} fore {:+.2} aft {:+.2}", st.first, st.last, f.z - air.pos.z, a.z - air.pos.z)
                        })
                        .collect();
                    println!("{t:7.2} {:?} v {:+6.1}  {}  | {}", island.src, air.vel.z, canopies.join("; "), sticks.join("; "));
                }
            }
            t += 0.5;
        }
    }

    #[test]
    #[ignore = "measures the bake and frame_at, run with --release"]
    fn measures_the_bake_and_frames() {
        for (name, rocket) in [("dual", dual(true)), ("loose", dual(false)), ("two stage", two_stage())] {
            let result = Arc::new(fly(&rocket));
            let rig = rig::rig(&rocket);
            let started = std::time::Instant::now();
            let baked = RigSim::bake(&rig, &result);
            let bake = started.elapsed();
            let (mut worst, mut total, mut count) = (std::time::Duration::ZERO, std::time::Duration::ZERO, 0);
            let mut t = 0.37;
            while t < baked.end() {
                let started = std::time::Instant::now();
                let _ = baked.frame_at(t, 1.0);
                let took = started.elapsed();
                worst = worst.max(took);
                total += took;
                count += 1;
                t += 0.73;
            }
            let mut cursor = Cursor::default();
            let started = std::time::Instant::now();
            let mut t = 0.0;
            let mut frames = 0;
            while t < baked.end() {
                let _ = cursor.advance_to(&baked, t, 1.0);
                t += 1.0 / 60.0;
                frames += 1;
            }
            let play = started.elapsed() / frames;
            let particles = baked.sim.topologies.iter().flatten().map(|t| t.w.len()).max().unwrap_or(0);
            println!(
                "{name}: flight {:.1} s, {particles} particles, bake {bake:?}; frame_at mean {:?} worst {worst:?}; playback {play:?} per frame",
                baked.end(),
                total / count
            );
        }
    }

    /// The sides' velocities (fore, aft), the sticks' masses and the trajectory's velocity when the first joint of `rocket`'s
    /// rig to open has `energy` joules of charge, right after it opens (before the first step moves anything).
    fn parted(rocket: &Rocket, energy: Option<f64>) -> (DVec3, DVec3, f64, f64, DVec3) {
        let mut rig = rig::rig(rocket);
        let result = Arc::new(fly(rocket));
        let first = rig::timeline(&rig, &result).steps[1].open.iter().position(Option::is_some).expect("a joint opens first");
        rig.joints[first].ejection = energy;
        let baked = RigSim::bake(&rig, &result);
        let k = baked.sim.steps.iter().position(|s| s.open[first].is_some()).expect("the joint opens");
        let t = baked.sim.steps[k].t;
        let mut s = baked.restored(0);
        baked.sim.transition(&mut s, k, t);
        let top = baked.sim.topology(k).expect("the opened rig is simulated");
        let fore = top.sticks.iter().find(|st| (st.first..=st.last).contains(&first)).expect("a stick fore of the joint");
        let aft = top.sticks.iter().find(|st| (st.first..=st.last).contains(&(first + 1))).expect("a stick aft of the joint");
        let vel = baked.sim.tracks[0].at(t).vel;
        (s.v[fore.p as usize], s.v[aft.p as usize], fore.mass, aft.mass, vel)
    }

    #[test]
    fn a_joint_parts_at_the_speed_its_charge_gives_and_keeps_the_momentum() {
        let rocket = dual(true);
        let mut speeds = Vec::new();
        for energy in [2.0, 8.0, 40.0] {
            let (vf, va, mf, ma, vel) = parted(&rocket, Some(energy));
            let momentum = (mf * (vf - vel) + ma * (va - vel)).length();
            assert!(momentum < 1e-9 * (mf + ma), "{energy} J: the momentum changes by {momentum}");
            let speed = (vf - va).length();
            let expected = bowshock_model::relative_speed(energy, mf, ma);
            assert!((speed - expected).abs() < 1e-9, "{energy} J parts the sides at {speed} m/s, not {expected}");
            assert!((vf - vel).dot(va - vel) < 0.0, "the sides move opposite ways about the trajectory");
            speeds.push(speed);
        }
        assert!(speeds[0] < speeds[1] && speeds[1] < speeds[2], "a bigger charge parts them faster: {speeds:?}");
        // Energy is what the sides gain: half the reduced mass times the relative speed squared.
        let (vf, va, mf, ma, _) = parted(&rocket, Some(8.0));
        assert!((0.5 * mf * ma / (mf + ma) * (vf - va).length_squared() - 8.0).abs() < 1e-9);
        // A joint with no charge worked out (a stage's separation) parts at the constant kick.
        let (vf, va, ..) = parted(&rocket, None);
        assert!(((vf - va).length() - STAGE_KICK).abs() < 1e-9);
    }

    #[test]
    fn the_kick_conserves_momentum_and_guards_masses() {
        for (energy, fore, aft) in [(5.0, 1.0, 3.0), (5.0, 3.0, 1.0), (0.0, 1.0, 1.0), (5.0, 0.0, 2.0)] {
            let (f, a) = separation(Some(energy), fore, aft);
            let (fore, aft) = (fore.max(MIN_MASS), aft.max(MIN_MASS));
            assert!(f.is_finite() && a.is_finite() && f >= 0.0 && a >= 0.0);
            assert!((fore * f - aft * a).abs() < 1e-9 * (fore + aft), "momentum of {energy} J on {fore} and {aft} kg");
            assert!((f + a - bowshock_model::relative_speed(energy, fore, aft)).abs() < 1e-9);
        }
        let (f, a) = separation(None, 2.0, 6.0);
        assert!((f + a - STAGE_KICK).abs() < 1e-12 && f > a, "the light side goes faster");
    }

    #[test]
    fn a_hard_ejection_keeps_the_cord_in_one_piece() {
        let rocket = dual(true);
        let mut rig = rig::rig(&rocket);
        let result = Arc::new(fly(&rocket));
        for joint in &mut rig.joints {
            joint.ejection = Some(150.0);
        }
        let baked = RigSim::bake(&rig, &result);
        let t = deploy_time(&result, "Drogue");
        let mut worst = 0.0_f64;
        for dt in [0.05, 0.1, 0.2, 0.4, 0.8, 1.6, 3.0] {
            let frame = baked.frame_at(t + dt, 1.0);
            assert!(frame.ropes.iter().all(|r| r.points.iter().all(|p| p.iter().all(|c| c.is_finite()))), "finite at {dt} s");
            assert!(frame.bodies.iter().all(|b| b.position.iter().all(|c| c.is_finite())), "bodies finite at {dt} s");
            for rope in &frame.ropes {
                worst = worst.max(stretch(rope));
            }
        }
        assert!(worst < 1.5, "a cord stretches to {worst} times its length");
    }
}
