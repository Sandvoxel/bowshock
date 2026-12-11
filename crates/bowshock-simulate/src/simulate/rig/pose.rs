//! The rig at one moment as the replay draws it: bodies, canopies, cords, flame and ejection puffs in east-north-up metres.

use bowshock_sim::FlightResult;
use glam::DVec3;

use super::math::{ease, field, wxyz};
use super::timeline::{inflation, landed_at, timeline, trajectory};
use super::{Rig, Src, BLEND};
use crate::simulate::replay::sample_at;

/// How long (s) an ejection puff stays.
pub(in crate::simulate) const PUFF_LIFE: f64 = 1.5;
/// A puff's radius at the event and at the end of its life, in rocket diameters.
const PUFF_RADIUS: (f64, f64) = (1.0, 4.0);
/// Inflated mouth radius of a parachute as a share of its flat diameter.
const INFLATED_RADIUS: f64 = 0.35;
/// Mouth radius of a canopy just out of the bag, as a share of its inflated radius.
const BAG_RADIUS: f64 = 0.15;
/// Time (s) a landed canopy takes to deflate.
const DEFLATE: f64 = 1.5;
/// Sag of a taut cord at its middle, as a share of its span.
const TAUT_SAG: f64 = 0.02;
/// Segments of each leg of a cord's polyline.
const CORD_SEGMENTS: usize = 8;
/// Flame radius as a share of the rocket's diameter.
const FLAME_RADIUS: f64 = 0.3;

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

/// A piece of airframe: its airframe parts of the mesh with everything mounted in them, placed like `replay::model_matrix` places the rocket (station
/// `pivot` at `position`, turned by `attitude`, drawn `scale` times life size about `pivot`).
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
