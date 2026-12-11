//! A flight's rig as drawn (kinematic pose or simulated frame), the offsets that keep exaggerated bodies apart and the geometry it adds to the scene.

use bowshock_app_core::render::dynamic::DynamicGeometry;
use bowshock_app_core::render::scene::Instance;
use bowshock_sim::{FlightResult, Sample};
use bowshock_ui::camera::Camera;
use bowshock_ui::tokens::Tokens;
use glam::{DVec3, Mat4, Vec3};
use iced::{Color, Size};

use super::space::{model_matrix, sample_at, to_view_f32};
use super::ShownFlight;
use crate::simulate::rig::{BodyPose, FlamePose, Pose, Puff};
use crate::simulate::ropesim::{Baked, RopeKind, SimFrame};

/// Radius (m, life size) of a simulated shock cord as drawn.
const CORD_RADIUS: f32 = 0.005;
/// Least width (px) a simulated shock cord is drawn.
pub(super) const CORD_MIN_PX: f32 = 1.5;
/// Facets round a shock cord's tube.
pub(super) const CORD_SIDES: usize = 5;
/// Width (m, life size) of a simulated shroud line as drawn.
const LINE_WIDTH: f32 = 0.002;
/// Least width (px) a simulated shroud line is drawn.
const LINE_MIN_PX: f32 = 1.0;

/// A shown flight with its rig at the time shown.
pub(super) struct Drawn<'a> {
    /// The flight.
    pub(super) flight: ShownFlight<'a>,
    /// Its rig.
    pub(super) rig: Rigged<'a>,
}

/// A flight's rig as drawn: the kinematic rig until its rope and cloth simulation is baked, then the simulation's frame.
pub(super) enum Rigged<'a> {
    /// `rig::pose` at the display scale: bodies as instances, cords and canopies drawn by the overlay.
    Pose(Pose),
    /// A frame of the simulation drawn `scale` times life size: bodies as instances, ropes and fabric as the scene's dynamic
    /// geometry.
    Sim {
        /// The frame at the time shown.
        frame: &'a SimFrame,
        /// The simulation (its canopies' triangles).
        baked: &'a Baked,
        /// The display scale the frame was taken at.
        scale: f32,
    },
}

impl Rigged<'_> {
    /// The pieces of airframe.
    pub(super) fn bodies(&self) -> &[BodyPose] {
        match self {
            Rigged::Pose(pose) => &pose.bodies,
            Rigged::Sim { frame, .. } => &frame.bodies,
        }
    }

    /// The motor's flame.
    pub(super) fn flame(&self) -> Option<&FlamePose> {
        match self {
            Rigged::Pose(pose) => pose.flame.as_ref(),
            Rigged::Sim { frame, .. } => frame.flame.as_ref(),
        }
    }

    /// The ejection puffs.
    pub(super) fn puffs(&self) -> &[Puff] {
        match self {
            Rigged::Pose(pose) => &pose.puffs,
            Rigged::Sim { frame, .. } => &frame.puffs,
        }
    }

    /// The display scale the bodies are drawn at: the frame's own once baked, else `display` (the kinematic rig's).
    pub(super) fn scale(&self, display: f32) -> f32 {
        match self {
            Rigged::Pose(_) => display,
            Rigged::Sim { scale, .. } => *scale,
        }
    }
}

/// The move (ENU, m) of each branch of `result` drawn `scale` times life size at `t`, so separate bodies do not overlap: a branch `r` from the flight's
/// path (`r0` at its separation) is drawn `sqrt(r² + (scale² - 1) r0²)` away, `scale r0` at the separation. Zero before it and at life size.
pub(super) fn spread(result: &FlightResult, t: f64, scale: f64) -> Vec<DVec3> {
    let at = |samples: &[Sample], t: f64| sample_at(samples, t).map(|s| DVec3::from_array(s.position));
    let own = &result.trajectory.samples;
    result
        .branches
        .iter()
        .map(|b| {
            let path = &b.trajectory.samples;
            let (Some(p), Some(q), Some(p0), Some(q0)) = (at(path, t), at(own, t), at(path, b.start), at(own, b.start)) else { return DVec3::ZERO };
            let d = p - q;
            let (r, r0) = (d.length(), (p0 - q0).length());
            if scale <= 1.0 || t < b.start || r < 1e-9 {
                return DVec3::ZERO;
            }
            d * ((r * r + (scale * scale - 1.0) * r0 * r0).sqrt() / r - 1.0)
        })
        .collect()
}

/// The move of the pieces flying `branch` (`None` the flight's own trajectory, which stays put) out of `offsets` ([`spread`]).
fn offset_of(offsets: &[DVec3], branch: Option<usize>) -> DVec3 {
    branch.and_then(|i| offsets.get(i)).copied().unwrap_or(DVec3::ZERO)
}

/// `pose` with each branch's bodies, canopies and cords moved by its offset ([`spread`]).
pub(super) fn spread_pose(pose: &mut Pose, offsets: &[DVec3]) {
    let shift = |p: &mut [f64; 3], d: DVec3| *p = (DVec3::from_array(*p) + d).to_array();
    for b in &mut pose.bodies {
        shift(&mut b.position, offset_of(offsets, b.branch));
    }
    for c in &mut pose.canopies {
        shift(&mut c.confluence, offset_of(offsets, c.branch));
    }
    for c in &mut pose.cords {
        let d = offset_of(offsets, c.branch);
        c.points.iter_mut().for_each(|p| shift(p, d));
    }
}

/// `frame` with each branch's bodies, fabric and ropes moved by its offset ([`spread`]).
pub(super) fn spread_frame(frame: &mut SimFrame, offsets: &[DVec3]) {
    let shift = |p: &mut [f32; 3], d: DVec3| *p = [p[0] + d.x as f32, p[1] + d.y as f32, p[2] + d.z as f32];
    for b in &mut frame.bodies {
        b.position = (DVec3::from_array(b.position) + offset_of(offsets, b.branch)).to_array();
    }
    for c in &mut frame.canopies {
        let d = offset_of(offsets, c.branch);
        c.positions.iter_mut().for_each(|p| shift(p, d));
    }
    for r in &mut frame.ropes {
        let d = offset_of(offsets, r.branch);
        r.points.iter_mut().for_each(|p| shift(p, d));
    }
}

/// One mesh instance per body of every flight: `(bodies, tint, scale)` each, positions measured from `origin` (ENU, m). A body draws its own airframe
/// parts ([`BodyPose::parts`]) with everything mounted in them, not a slice of the mesh between stations.
pub(super) fn instances<'b>(flights: impl Iterator<Item = (&'b [BodyPose], [f32; 4], f32)>, origin: DVec3) -> Vec<Instance> {
    flights
        .flat_map(|(bodies, tint, scale)| {
            bodies.iter().map(move |b| Instance {
                model: model_matrix((DVec3::from_array(b.position) - origin).to_array(), b.attitude, b.pivot, scale),
                parts: b.parts,
                tint,
            })
        })
        .collect()
}

/// The cords, shroud lines and canopy fabric of every baked flight in the viewport's axes, measured from `origin` like `camera`: fabric coloured by
/// `fabric[i]`, cords as tubes and lines as ribbons facing the eye, never thinner than a pixel or so. `None` when none is baked.
pub(super) fn rope_and_cloth(rigs: &[Rigged], fabric: &[Color], camera: &Camera, origin: Vec3, size: Size, t: &Tokens) -> Option<DynamicGeometry> {
    let mut g = DynamicGeometry::default();
    // East-north-up to the viewport's axes is a half turn about east (determinant +1): windings and normals carry over. Then
    // measured from `origin`, as the camera is.
    let view_from_enu = Mat4::from_translation(-origin) * Mat4::from_scale(Vec3::new(1.0, -1.0, -1.0));
    let eye = camera.eye(size);
    let line = Color { a: 0.9, ..t.ink_muted };
    for (rig, colour) in rigs.iter().zip(fabric) {
        let Rigged::Sim { frame, baked, scale } = rig else { continue };
        for c in &frame.canopies {
            g.push_mesh(&c.positions, &c.normals, baked.canopy_triangles(c.canopy), view_from_enu, *colour);
        }
        for r in &frame.ropes {
            let points: Vec<Vec3> = r.points.iter().map(|p| to_view_f32(*p) - origin).collect();
            let Some(&mid) = points.get(points.len() / 2) else { continue };
            let px = 1.0 / camera.pixels_per_metre(mid, size).max(1e-6);
            match r.kind {
                RopeKind::Cord => g.push_tube(&points, (CORD_RADIUS * scale).max(CORD_MIN_PX * px / 2.0), CORD_SIDES, t.ink_muted),
                RopeKind::Line => g.push_ribbon(&points, (LINE_WIDTH * scale).max(LINE_MIN_PX * px), eye, line),
            }
        }
    }
    (!g.is_empty()).then_some(g)
}
