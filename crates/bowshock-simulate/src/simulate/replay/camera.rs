//! Camera framing: the followed body's frame, the scene camera and the eye's clearance over the terrain.

use std::sync::Arc;

use bowshock_sim::FlightResult;
use bowshock_ui::camera::Camera;
use glam::{DVec3, Vec3};
use iced::Size;

use super::space::{sample_at, to_view, to_view_f32};
use super::{follow_target, followed, path_of, Replay, ShownFlight};
use crate::simulate::rig::{self, FlamePose, Pose};
use crate::simulate::ropesim::SimFrame;

/// The rocket is drawn at least this long on screen (px), however far the camera is zoomed out.
pub(super) const MIN_ROCKET_PX: f32 = 48.0;
/// Share of the view's smaller side the followed rig's diagonal takes.
pub(super) const FOLLOW_SHARE: f32 = 0.45;
/// Least share of the view's height the followed rocket takes, however far its rig spreads.
pub(super) const FOLLOW_ROCKET_SHARE: f32 = 1.0 / 6.0;
/// The least height (m) the camera's eye keeps over the terrain below it.
pub(super) const EYE_CLEARANCE: f32 = 1.5;

/// A box in the viewport that grows to take in points.
struct Extent {
    lo: Vec3,
    hi: Vec3,
}

impl Extent {
    fn new() -> Self {
        Extent { lo: Vec3::splat(f32::INFINITY), hi: Vec3::splat(f32::NEG_INFINITY) }
    }

    /// Takes in `p`, padded by `pad` on each axis.
    fn take(&mut self, p: Vec3, pad: Vec3) {
        self.lo = self.lo.min(p - pad);
        self.hi = self.hi.max(p + pad);
    }

    /// Takes in the tip of a flame.
    fn take_flame(&mut self, flame: &FlamePose) {
        self.take(to_view((DVec3::from_array(flame.nozzle) + DVec3::from_array(flame.dir) * flame.length).to_array()), Vec3::ZERO);
    }
}

/// The viewport bounds of the part of a rig flying `branch` (`None` the flight's own path): its bodies (a rocket length across), canopy mouths, cords
/// and flame. Separated bodies are framed apart from the rest; `None` without bodies.
pub(super) fn pose_bounds(pose: &Pose, rocket_length: f32, branch: Option<usize>) -> Option<(Vec3, Vec3)> {
    let half = Vec3::splat(rocket_length.max(0.05) / 2.0);
    let mut extent = Extent::new();
    for b in pose.bodies.iter().filter(|b| b.branch == branch) {
        extent.take(to_view(b.position), half);
    }
    for c in pose.canopies.iter().filter(|c| c.branch == branch) {
        let mouth = DVec3::from_array(c.confluence) + DVec3::from_array(c.axis) * c.height;
        extent.take(to_view(mouth.to_array()), Vec3::splat(c.radius as f32));
        extent.take(to_view(c.confluence), Vec3::ZERO);
    }
    for p in pose.cords.iter().filter(|c| c.branch == branch).flat_map(|c| &c.points) {
        extent.take(to_view(*p), Vec3::ZERO);
    }
    if let Some(f) = pose.flame.as_ref().filter(|_| branch.is_none()) {
        extent.take_flame(f);
    }
    pose.bodies.iter().any(|b| b.branch == branch).then_some((extent.lo, extent.hi))
}

/// [`pose_bounds`] of a frame of the rope and cloth simulation: the bodies flying `branch` (each a rocket length across about its
/// pivot), their canopies' fabric and ropes, and (on the flight's own trajectory) the flame. `None` without such bodies.
pub(super) fn sim_bounds(frame: &SimFrame, rocket_length: f32, branch: Option<usize>) -> Option<(Vec3, Vec3)> {
    let half = Vec3::splat(rocket_length.max(0.05) / 2.0);
    let mut extent = Extent::new();
    for b in frame.bodies.iter().filter(|b| b.branch == branch) {
        extent.take(to_view(b.position), half);
    }
    let fabric = frame.canopies.iter().filter(|c| c.branch == branch).flat_map(|c| &c.positions);
    let ropes = frame.ropes.iter().filter(|r| r.branch == branch).flat_map(|r| &r.points);
    for p in fabric.chain(ropes) {
        extent.take(to_view_f32(*p), Vec3::ZERO);
    }
    if let Some(f) = frame.flame.as_ref().filter(|_| branch.is_none()) {
        extent.take_flame(f);
    }
    frame.bodies.iter().any(|b| b.branch == branch).then_some((extent.lo, extent.hi))
}

/// The close frame of a rig spanning `min..max` (viewport m) in a view of `size`: its centre and the scale (px/m) at which its diagonal takes
/// [`FOLLOW_SHARE`] of the view's smaller side, but no less than makes the rocket [`FOLLOW_ROCKET_SHARE`] of the view's height.
pub(super) fn follow_frame(min: Vec3, max: Vec3, rocket_length: f32, size: Size) -> (Vec3, f32) {
    let fit = FOLLOW_SHARE * size.width.min(size.height) / (max - min).length().max(1e-3);
    let floor = FOLLOW_ROCKET_SHARE * size.height / rocket_length.max(0.05);
    ((min + max) / 2.0, fit.max(floor))
}

/// `camera` with its target moved along the view to the depth of `at` and its scale matched (same eye and picture), so `at` lies inside the depth range.
/// `camera` itself when orthographic, when `at` is behind the eye, or when the move would bring the eye under its least distance.
pub(super) fn scene_camera(camera: &Camera, at: Vec3, size: Size) -> Camera {
    if camera.ortho_blend > 0.0 {
        return *camera;
    }
    let d = camera.distance(size);
    let z = (at - camera.target).dot(camera.back());
    if d - z <= 0.0 {
        return *camera;
    }
    let moved = Camera { target: camera.target + camera.back() * z, scale: camera.scale * d / (d - z), ..*camera };
    if (moved.eye(size) - camera.eye(size)).length() <= 1e-3 * d.max(1.0) {
        moved
    } else {
        *camera
    }
}

impl Replay {
    /// The centre and scale (px/m, see [`follow_frame`]) fitting the followed body's rig at the time shown, life size: the baked simulation's frame once
    /// available, else the kinematic rig's.
    pub(super) fn auto_frame(&self, followed: Option<&Arc<FlightResult>>) -> Option<(Vec3, f32)> {
        let result = followed?;
        let length = self.rocket_length();
        let branch = follow_target(result, self.body, self.t);
        let (min, max) = match self.bake_of(result).and_then(|b| b.life.as_ref()) {
            Some(frame) => sim_bounds(frame, length, branch).or_else(|| sim_bounds(frame, length, None)),
            None => {
                let pose = rig::pose(&self.rig, result, self.t, 1.0);
                pose_bounds(&pose, length, branch).or_else(|| pose_bounds(&pose, length, None))
            }
        }?;
        Some(follow_frame(min, max, length, self.view_size()))
    }

    /// The following camera: on the frame's centre moved by the user's pan, at the eased frame scale times the user's zoom.
    pub(super) fn follow_camera(&self, followed: Option<&Arc<FlightResult>>) -> Option<Camera> {
        let (target, scale) = self.auto_frame(followed)?;
        Some(Camera { target: target + self.nudge, scale: self.follow_scale.unwrap_or(scale) * self.zoom, ..self.camera })
    }

    /// The overlay's camera, the scene's (the same picture with its target moved to the followed body's depth) and the display scale the rigs are drawn at
    /// (the rocket at least [`MIN_ROCKET_PX`] long).
    pub(super) fn cameras(&self, flights: &[ShownFlight], reference: usize) -> (Camera, Camera, f32) {
        let followed = followed(flights, reference);
        let target = followed.and_then(|r| follow_target(r, self.body, self.t));
        let now = followed.and_then(|r| sample_at(path_of(r, target), self.t));
        let size = self.view_size();
        let at = now.map(|s| to_view(s.position)).unwrap_or(self.camera.target);
        let base = self.follow.then(|| self.follow_camera(followed)).flatten().unwrap_or(self.camera);
        let base = self.above_ground(base, size);
        let camera = scene_camera(&base, at, size);
        let length = self.rocket_length();
        let scale = if length > 0.0 { (MIN_ROCKET_PX / (length * camera.scale)).max(1.0) } else { 1.0 };
        (base, camera, scale)
    }

    /// `camera` raised to [`EYE_CLEARANCE`] above the terrain when its eye would be under it (the target sits at the pad's ground level, below rising
    /// terrain, and an eye under the ground sees the sky through it).
    pub(super) fn above_ground(&self, camera: Camera, size: Size) -> Camera {
        let Some(terrain) = &self.rig.ground.0 else { return camera };
        if camera.is_ortho() {
            return camera;
        }
        // World coordinates are (east, -north, -up).
        let eye = camera.eye(size);
        let floor = terrain.height(f64::from(eye.x), f64::from(-eye.y)) as f32 + EYE_CLEARANCE;
        let lift = floor - (-eye.z);
        if lift > 0.0 {
            Camera { target: camera.target - Vec3::Z * lift, ..camera }
        } else {
            camera
        }
    }
}
