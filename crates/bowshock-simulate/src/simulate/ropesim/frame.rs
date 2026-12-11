//! What a simulation state shows at a time: bodies, ropes and cloth in east-north-up metres.

use glam::DVec3;

use super::constraints::end_pos;
use super::{ClothFrame, RigSim, RopeFrame, RopeKind, SimFrame, State, CORD_SEGMENTS, DT, LINE_SEGMENTS};
use crate::simulate::replay::sample_at;
use crate::simulate::rig::{self, BodyPose};

impl RigSim {
    /// What `s` shows at time `t` (in `s`'s step), every island drawn `scale` times life size about its trajectory's position.
    pub(super) fn frame(&self, s: &State, t: f64, scale: f64) -> SimFrame {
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

        let tn = s.n as f64 * DT;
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
                    points.push(ground(s.x[cloth.fabric as usize + tie as usize]));
                    out.ropes.push(RopeFrame { points, kind: RopeKind::Line, branch, rest: mesh.line_lengths[l] });
                }
                let positions: Vec<[f32; 3]> = s.x[cloth.vertices(mesh)].iter().map(|p| ground(*p)).collect();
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
