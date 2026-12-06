//! Where each copy of a pod stands ([`Pose`]) and the pod's mesh carried to its place. The viewport's picking, handles and brackets
//! work from the same poses (they look at a pod through a camera in the pod's own frame).

use bowshock_model::{PartId, PodFrame, RadialKind, RadialPart, Rocket};
use glam::Vec3;

use super::mesh::{Cut, Marks, Mesh, PartBox};
use super::scene::GHOST;
use super::solids::{GpuVertex, LAYER_RADIAL};

/// How far (metres) a pod moves out in the exploded view, so its copies leave the core.
const PULL: f32 = 0.06;

/// Where one copy of a pod stands: the pod's own `(x, y, z)` goes to `x t + (y + axis) u + (z + z0) Z`, with `u` the direction
/// from the core axis out to the copy (0 is +Y, increasing towards +X) and `t` the tangent of increasing angle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Station of the pod's fore face, metres.
    pub z0: f32,
    /// Distance from the core axis to the pod's axis, metres.
    pub axis: f32,
    /// Angle of the copy round the core.
    pub angle: f32,
}

impl Pose {
    /// Unit vector from the core axis out towards the copy.
    pub fn out(&self) -> Vec3 {
        let (s, c) = self.angle.sin_cos();
        Vec3::new(s, c, 0.0)
    }

    /// Unit tangent of increasing angle.
    pub fn tangent(&self) -> Vec3 {
        let (s, c) = self.angle.sin_cos();
        Vec3::new(c, -s, 0.0)
    }

    /// The point `p` of the pod's own frame in the world.
    pub fn to_world(self, p: Vec3) -> Vec3 {
        self.dir_to_world(p) + self.out() * self.axis + Vec3::Z * self.z0
    }

    /// The direction `v` of the pod's own frame in the world.
    pub fn dir_to_world(&self, v: Vec3) -> Vec3 {
        self.tangent() * v.x + self.out() * v.y + Vec3::Z * v.z
    }

    /// The world direction `v` in the pod's own frame.
    pub fn dir_to_local(&self, v: Vec3) -> Vec3 {
        Vec3::new(v.dot(self.tangent()), v.dot(self.out()), v.z)
    }

    /// The world point `p` in the pod's own frame.
    pub fn to_local(self, p: Vec3) -> Vec3 {
        self.dir_to_local(p - self.out() * self.axis - Vec3::Z * self.z0)
    }
}

/// The pose of each copy of a pod standing as `frame` says.
pub fn poses(frame: &PodFrame) -> Vec<Pose> {
    frame.angles.iter().map(|&angle| Pose { z0: frame.station as f32, axis: frame.axis_radius as f32, angle: angle as f32 }).collect()
}

/// Appends the meshes of the rocket's pods (and the ghost of a pod being dragged in, or of a part being dragged into one) to
/// `outer`, each copy carried to its place. `parent_z` gives a core part's station, exploded-view shift and index in the drawn
/// stack as drawn: the pod's vertices belong to the core part it stands on ([`super::solids::GpuVertex::owner`]).
///
/// A pod is drawn as the radial layer: whole in every view (not cut with the core's wedge), its own cut faces and internals
/// left out.
pub fn append(
    vertices: &mut Vec<GpuVertex>,
    parts: &mut Vec<PartBox>,
    rocket: &Rocket,
    marks: &Marks,
    parent_z: &dyn Fn(PartId) -> Option<(f64, f32, f32)>,
) {
    let mut carry = |pod: &RadialPart, body: Option<&bowshock_model::PodBody>, ghost: bool| {
        let Some((parent_z, parent_dz, owner)) = parent_z(pod.parent) else {
            return;
        };
        let Some(frame) = rocket.pod_frame(pod) else {
            return;
        };
        let sub = match body {
            Some(body) => body.to_rocket(),
            None => match rocket.pod_rocket(pod.id) {
                Some(sub) => sub,
                None => return,
            },
        };
        let mut sub_marks = Marks {
            hovered: marks.hovered,
            selected: marks.selected,
            also_selected: marks.also_selected,
            flash: marks.flash,
            cut: Cut { centre: 0.0, span: 0.0 },
            ..Marks::default()
        };
        if !ghost {
            sub_marks.ghost = marks.ghost_pod.filter(|g| g.0 == pod.id).map(|g| g.1);
            sub_marks.ghost_radial = marks.ghost_radial.filter(|g| sub.part(g.parent).is_some() && rocket.pod_of(g.parent).is_some_and(|p| p.id == pod.id));
        }
        let mesh = Mesh::from_rocket(&sub, sub_marks);
        let z0 = (parent_z + pod.offset) as f32;
        for pose in poses(&frame) {
            let pose = Pose { z0, ..pose };
            let pull = pose.out() * PULL + Vec3::Z * parent_dz;
            for range in [mesh.inner.clone(), mesh.outer.clone()] {
                for v in &mesh.vertices[range.start as usize..range.end as usize] {
                    let mut w = *v;
                    w.position = pose.to_world(Vec3::from(v.position)).to_array();
                    w.normal = pose.dir_to_world(Vec3::from(v.normal)).to_array();
                    w.explode = (pose.dir_to_world(Vec3::from(v.explode)) + pull).to_array();
                    w.layer = LAYER_RADIAL;
                    w.owner = owner;
                    if ghost {
                        w.state = GHOST;
                    }
                    vertices.push(w);
                }
            }
            for b in &mesh.parts {
                let corners = (0..8).map(|i| {
                    let c = Vec3::new(
                        if i & 1 == 0 { b.min.x } else { b.max.x },
                        if i & 2 == 0 { b.min.y } else { b.max.y },
                        if i & 4 == 0 { b.min.z } else { b.max.z },
                    );
                    pose.to_world(c)
                });
                let (min, max) = corners.fold((Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)), |(lo, hi), c| (lo.min(c), hi.max(c)));
                let explode = pose.dir_to_world(b.explode) + pull;
                match parts.iter_mut().find(|p| p.id == b.id) {
                    Some(p) => {
                        p.min = p.min.min(min);
                        p.max = p.max.max(max);
                    }
                    None => parts.push(PartBox { id: b.id, min, max, explode }),
                }
            }
        }
    };
    for pod in rocket.pods() {
        carry(pod, None, marks.ghosted.contains(&pod.id));
    }
    if let Some(g) = marks.ghost_radial.filter(|g| g.kind.is_pod()) {
        if let RadialKind::Pod { body, .. } = g.kind {
            let offset = rocket.clamp_offset(g.parent, g.offset, g.kind).unwrap_or(0.0);
            let pod = RadialPart::new(PartId::MAX, g.kind.clone(), g.parent, offset, g.angle, g.count);
            carry(&pod, Some(body), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{NoseShape, PartKind};

    #[test]
    fn a_pose_round_trips_and_puts_the_pod_out_along_its_angle() {
        let pose = Pose { z0: 0.6, axis: 0.075, angle: 1.0 };
        let p = Vec3::new(0.01, -0.02, 0.3);
        assert!((pose.to_local(pose.to_world(p)) - p).length() < 1e-6);
        // The pod's own origin is on its axis, `axis` out from the core's, in direction `angle`.
        let o = pose.to_world(Vec3::ZERO);
        assert!((o - Vec3::new(0.075 * 1.0_f32.sin(), 0.075 * 1.0_f32.cos(), 0.6)).length() < 1e-6);
        // The pod's +Y points away from the core.
        assert!((pose.dir_to_world(Vec3::Y) - pose.out()).length() < 1e-6);
    }

    fn pod_rocket() -> (Rocket, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 1.0, diameter: 0.1 }).unwrap();
        let kind = r.default_pod();
        let pod = r.attach_radial(tube, 0.3, 0.0, 2, kind).unwrap();
        (r, pod)
    }

    #[test]
    fn the_mesh_has_every_copy_of_the_pod_at_its_place() {
        let (r, pod) = pod_rocket();
        let mesh = Mesh::from_rocket(&r, Marks::default());
        // Pods stand at +Y and -Y (angles 0 and pi), touching the 50 mm core: axes 75 mm out, 25 mm radius.
        let body = r.radial(pod).unwrap().kind.pod_body().unwrap();
        let tube = body.parts()[1].id;
        let b = mesh.part_bounds(tube).expect("the pod's tube is a part of the mesh");
        assert!((b.max.y - 0.1).abs() < 1e-4 && (b.min.y + 0.1).abs() < 1e-4, "{b:?}");
        assert!(b.max.x < 0.03 && b.min.x > -0.03);
        // Stations: the pod starts 0.3 down its parent, which starts 0.3 down the core; its nose is 0.15 long.
        assert!((b.min.z - (0.6 + 0.15)).abs() < 1e-4 && (b.max.z - (0.6 + 0.75)).abs() < 1e-4);
        // Selecting a part of the pod marks it in every copy; the core is untouched.
        let marked = Mesh::from_rocket(&r, Marks { selected: Some(tube), ..Marks::default() });
        assert!(marked.vertices.iter().filter(|v| v.state == crate::render::scene::SELECTED).any(|v| v.position[1] > 0.06));
        assert!(marked.vertices.iter().filter(|v| v.state == crate::render::scene::SELECTED).any(|v| v.position[1] < -0.06));
        // A pod being dragged in is a ghost.
        let ghost_kind = r.default_pod();
        let with = Mesh::from_rocket(
            &r,
            Marks {
                ghost_radial: Some(crate::render::mesh::GhostRadial { kind: &ghost_kind, parent: r.parts()[1].id, offset: 0.0, angle: 1.0, count: 3 }),
                ..Marks::default()
            },
        );
        assert!(with.vertices.iter().any(|v| v.state == GHOST) && with.vertices.len() > mesh.vertices.len());
    }
}
