//! Moving the state into the next step of the rig's timeline: opened blocks part, fresh cords coil and fresh canopies pack.

use glam::{DQuat, DVec3};

use super::constraints::end_pos;
use super::{RigSim, State, COIL, CORD_SEGMENTS, LINE_SEGMENTS, MIN_LENGTH, MIN_MASS, PACK, STAGE_KICK, UP_BIAS};
use crate::simulate::replay::sample_at;
use crate::simulate::rig;

impl RigSim {
    /// Moves `s` into timeline step `k`, a rig change at time `t`: simulated pieces carry on, a newly opened block starts from the
    /// piece it was part of and parts at the speeds of [`separation`], a fresh cord starts coiled and a fresh canopy packed.
    pub(super) fn transition(&self, s: &mut State, k: usize, t: f64) {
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
                let turn = quat_from_wxyz(sample.attitude);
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
            let verts = cloth.vertices(mesh);
            if let Some(oc) = old.and_then(|o| o.cloths.iter().find(|oc| oc.canopy == cloth.canopy)) {
                for (to, from) in [(lines.clone(), oc.lines as usize), (verts.clone(), oc.fabric as usize)] {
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
}

/// The quaternion of `[w, x, y, z]`, normalised (the identity for a zero one).
pub(super) fn quat_from_wxyz(a: [f64; 4]) -> DQuat {
    let q = DQuat::from_xyzw(a[1], a[2], a[3], a[0]);
    if q.length_squared() > 1e-24 {
        q.normalize()
    } else {
        DQuat::IDENTITY
    }
}

/// Speeds (m/s) the fore side of an opening joint goes forward at and the aft side aft, for sides of `fore` and `aft` kg (at least
/// [`MIN_MASS`]) and `energy` joules (`None`: a stage separation at [`STAGE_KICK`]), conserving momentum.
pub(super) fn separation(energy: Option<f64>, fore: f64, aft: f64) -> (f64, f64) {
    let (fore, aft) = (fore.max(MIN_MASS), aft.max(MIN_MASS));
    let speed = energy.map_or(STAGE_KICK, |e| bowshock_model::relative_speed(e, fore, aft));
    let total = fore + aft;
    (speed * aft / total, speed * fore / total)
}
