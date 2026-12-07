//! Pods in the viewport: a camera that looks at a copy of a pod in the pod's own frame.
//!
//! A pod copy is its [`PodBody`](bowshock_model::PodBody) moved rigidly: turned about the core axis by the copy's angle, out by
//! the axis distance and along by the pod's station ([`Pose`], in `bowshock_app_core::render::pods`). The model edits and describes a pod as a small rocket of its own
//! ([`Rocket::pod_rocket`]), and every viewport routine already works from a rocket and a [`Camera`], so a pod is seen by running
//! the same routine on that small rocket with [`in_frame`], a camera that projects the pod's own coordinates to the
//! screen exactly where the world camera would put the moved copy. Picking, handles, brackets and the surface a fin lands on
//! all use it; the mesh carries the pod's own mesh by the same pose (`bowshock_app_core::render::pods::append`).

use bowshock_model::{PartId, RadialPart, Rocket};
use glam::Vec3;

use bowshock_app_core::render::pods::{poses, Pose};
use bowshock_ui::camera::Camera;

/// `camera` as it sees the pod's own coordinates: `project` of a point of the pod's frame gives the screen position that
/// `camera`'s `project` gives its place in the world, and rays and directions follow. Scale and projection are kept.
pub fn in_frame(camera: &Camera, pose: Pose) -> Camera {
    let (right, back) = (pose.dir_to_local(camera.right()), pose.dir_to_local(camera.back()));
    let like = |v: Vec3| Camera { upright: camera.upright, ..Camera::default() }.in_turntable(v);
    let back_t = like(back);
    let pitch = back_t.y.clamp(-1.0, 1.0).asin();
    // Straight up or down the yaw is free; keep the camera's own.
    let yaw = if pitch.cos().abs() > 1e-6 { back_t.x.atan2(back_t.z) } else { camera.yaw };
    let (sy, cy) = yaw.sin_cos();
    let r0 = Camera { upright: camera.upright, ..Camera::default() }.turntable_to_world(Vec3::new(cy, 0.0, -sy));
    let u0 = back.cross(r0);
    let roll = right.dot(u0).atan2(right.dot(r0));
    Camera { target: pose.to_local(camera.target), yaw, pitch, roll, scale: camera.scale, ortho_blend: camera.ortho_blend, upright: camera.upright, ..*camera }
}

/// A part that is inside a pod, seen through the pod's frame: the pod as a rocket of its own and a camera for each copy.
#[derive(Debug, Clone)]
pub struct PodView {
    /// The pod set.
    pub pod: PartId,
    /// The pod as a rocket of its own (ids kept).
    pub sub: Rocket,
    /// The pose of each copy.
    pub poses: Vec<Pose>,
    /// The world camera in each copy's frame.
    pub cameras: Vec<Camera>,
}

impl PodView {
    /// The view of pod `pod` of `rocket` through `camera`; `None` if it is not a pod of the rocket.
    pub fn of_pod(rocket: &Rocket, pod: &RadialPart, camera: &Camera) -> Option<PodView> {
        let frame = rocket.pod_frame(pod)?;
        let poses = poses(&frame);
        let cameras = poses.iter().map(|&p| in_frame(camera, p)).collect();
        Some(PodView { pod: pod.id, sub: rocket.pod_rocket(pod.id)?, poses, cameras })
    }

    /// The view of the pod holding part `id`; `None` for a part of the core.
    pub fn of_part(rocket: &Rocket, id: PartId, camera: &Camera) -> Option<PodView> {
        PodView::of_pod(rocket, rocket.pod_of(id)?, camera)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{NoseShape, PartKind, RadialKind};
    use iced::Size;

    const SIZE: Size = Size::new(800.0, 600.0);

    #[test]
    fn a_camera_in_the_pods_frame_projects_to_the_same_pixels() {
        let cameras = [
            Camera { target: Vec3::new(0.1, -0.2, 0.5), yaw: 0.7, pitch: 0.4, roll: 0.5, scale: 900.0, ortho_blend: 0.0, upright: true, ..Camera::default() },
            Camera {
                target: Vec3::new(0.0, 0.0, 0.5),
                yaw: -std::f32::consts::FRAC_PI_2,
                pitch: 0.0,
                roll: 0.0,
                scale: 1000.0,
                ortho_blend: 1.0,
                upright: true,
                ..Camera::default()
            },
            Camera { target: Vec3::new(0.0, 0.0, 0.3), yaw: 2.0, pitch: 1.2, roll: -0.3, scale: 400.0, ortho_blend: 0.4, upright: true, ..Camera::default() },
            Camera {
                target: Vec3::ZERO,
                yaw: 0.3,
                pitch: std::f32::consts::FRAC_PI_2,
                roll: 0.2,
                scale: 400.0,
                ortho_blend: 0.0,
                upright: true,
                ..Camera::default()
            },
        ];
        for pose in [Pose { z0: 0.6, axis: 0.075, angle: 1.0 }, Pose { z0: 0.1, axis: 0.05, angle: 4.0 }, Pose { z0: 0.0, axis: 0.0, angle: 0.0 }] {
            for camera in cameras {
                let local = in_frame(&camera, pose);
                for p in [Vec3::ZERO, Vec3::new(0.02, 0.03, 0.4), Vec3::new(-0.04, 0.01, 0.1)] {
                    let (a, b) = (camera.project(pose.to_world(p), SIZE), local.project(p, SIZE));
                    assert!(a.distance(b) < 0.05, "{camera:?} {pose:?} {p:?}: {a:?} vs {b:?}");
                }
                // Rays are the same lines.
                let (o, d) = camera.ray(iced::Point::new(300.0, 200.0), SIZE);
                let (ol, dl) = local.ray(iced::Point::new(300.0, 200.0), SIZE);
                assert!((pose.dir_to_world(dl) - d).length() < 1e-4 && (pose.to_world(ol) - o).length() < 1e-3);
            }
        }
    }

    fn pod_rocket() -> (Rocket, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 1.0, diameter: 0.1 }).unwrap();
        let kind = r.default_pod();
        let pod = r.attach_radial(tube, 0.3, 0.0, 2, kind).unwrap();
        (r, pod)
    }

    /// Side-on and orthographic: the nose points left, +Z runs right, +Y is up.
    fn side() -> Camera {
        Camera {
            target: Vec3::new(0.0, 0.0, 0.8),
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            roll: 0.0,
            scale: 800.0,
            ortho_blend: 1.0,
            upright: true,
            ..Camera::default()
        }
    }

    #[test]
    fn a_click_picks_a_part_of_the_pod_and_a_fin_lands_on_the_pods_surface() {
        use super::super::pick::{pick, surface_target, Pick, Snapping};
        let (r, pod) = pod_rocket();
        let core_tube = r.parts()[1].id;
        let pod_tube = r.radial(pod).unwrap().kind.pod_body().unwrap().parts()[1].id;
        let cam = side();
        // The upper pod's axis is 75 mm above the core's; its tube spans stations 0.75 to 1.35.
        let on_pod = cam.project(Vec3::new(0.0, 0.075, 1.05), SIZE);
        assert_eq!(pick(&r, &cam, on_pod, SIZE), Some(Pick::Axial(pod_tube)));
        let on_core = cam.project(Vec3::new(0.0, 0.0, 1.05), SIZE);
        assert_eq!(pick(&r, &cam, on_core, SIZE), Some(Pick::Axial(core_tube)));
        // A fin dropped on the pod's top lands on the pod's tube, at the pod's own outward angle (0), with its offset along it.
        let fin = RadialKind::FinSet { root_chord: 0.08, tip_chord: 0.03, span: 0.04, sweep: 0.03, thickness: 0.002 };
        let top = cam.project(Vec3::new(0.0, 0.1, 1.2), SIZE);
        let target = surface_target(&r, &cam, top, SIZE, &fin, Snapping::default()).unwrap();
        assert_eq!(target.parent, pod_tube);
        assert!(target.angle.abs() < 0.05 || (target.angle - std::f64::consts::TAU).abs() < 0.05, "{}", target.angle);
        assert!((target.offset - (1.2 - 0.75 - 0.04)).abs() < 0.01, "{}", target.offset);
        // A pod never lands on a pod: over a pod and no core it has no target; over the core it lands on the core.
        let kind = r.default_pod();
        assert!(surface_target(&r, &cam, on_pod, SIZE, &kind, Snapping::default()).is_none());
        assert_eq!(surface_target(&r, &cam, on_core, SIZE, &kind, Snapping::default()).map(|t| t.parent), Some(core_tube));
    }

    #[test]
    fn the_pod_sets_handles_are_position_gap_and_angle() {
        use super::super::handles::{self, Context};
        use bowshock_model::Dim;
        use iced::{Point, Rectangle, Vector};
        let (r, pod) = pod_rocket();
        let cam = side();
        let cx = Context {
            rocket: &r,
            camera: &cam,
            size: SIZE,
            instance: 0,
            bounds: Rectangle::new(Point::new(300.0, 200.0), Size::new(300.0, 100.0)),
            cube: false,
            avoid: Vec::new(),
        };
        let placed = handles::place(&cx, pod);
        let dims: Vec<Dim> = placed.iter().map(|h| h.spec.dim).collect();
        assert_eq!(dims, vec![Dim::Position, Dim::Gap, Dim::Angle]);
        // Dragging the gap handle 20 px to the right (at 800 px/m) moves the pod 25 mm out from the core.
        let gap = placed.iter().find(|h| h.spec.dim == Dim::Gap).unwrap();
        let v = handles::value_after(gap, 0.0, gap.at, gap.at + Vector::new(20.0, 0.0));
        assert!((v - 0.025).abs() < 1e-3, "{v}");
        // The position handle slides along the core.
        let position = placed.iter().find(|h| h.spec.dim == Dim::Position).unwrap();
        let v = handles::value_after(position, 0.3, position.at, position.at + Vector::new(0.0, 80.0));
        assert!((v - 0.4).abs() < 1e-3, "{v}");
    }
}
