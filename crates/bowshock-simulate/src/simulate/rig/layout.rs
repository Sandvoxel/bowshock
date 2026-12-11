//! Where each section is at a moment: rigid on its trajectory, hanging in a chain under its top canopy, or at rest on the ground after landing.

use bowshock_sim::{FlightResult, Sample};
use glam::{DQuat, DVec3};

use super::math::{ease, field3, quat};
use super::timeline::{landed_at, trajectory};
use super::{Group, Rig, Step, BLEND, TOL};
use crate::simulate::replay::sample_at;

/// Amplitude of the sway under a canopy (rad, about 22 degrees).
const SWAY_AMPLITUDE: f64 = 0.384;
/// Time constant of the sway's damping (s).
const SWAY_TAU: f64 = 3.0;
/// Shortest pendulum the sway uses (m), so a short rig does not buzz.
const SWAY_MIN_LENGTH: f64 = 0.5;
/// Standard gravity (m/s^2), for the sway's period.
const G: f64 = 9.80665;
/// Speed (m/s) added along `+z` to the reversed velocity to find `up`: a slow rig hangs upright.
const UP_BIAS: f64 = 3.0;
/// Angle (rad, 20 degrees) between the vertical and each leg of a cord hung by a point along it, and a section hung beside
/// another.
const LEG_ANGLE: f64 = 0.349;
/// Angle (rad, 30 degrees) a canopy that is not carrying the rig leans away from `up`.
const TRAIL_ANGLE: f64 = 0.524;
/// Time (s) a group takes to come to rest on the ground after its trajectory ends.
const SETTLE: f64 = 0.6;
/// How far (in shroud-line lengths) a landed canopy's confluence lies beside its attachment.
const LANDED_LINES: f64 = 0.25;

/// Per-section poses of one layout (the position of each section's fore station and its attitude), each canopy's confluence
/// and axis, and the point each cord is hung by.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Frame {
    /// By section: where its fore station is (ENU) and its attitude.
    pub(super) sections: Vec<(DVec3, DQuat)>,
    /// By canopy: confluence and axis, once out.
    pub(super) canopies: Vec<Option<(DVec3, DVec3)>>,
    /// By joint: the point its cord is hung by, and how far along the cord that is (0 at the fore section's end, 1 at the aft
    /// one's).
    pub(super) knots: Vec<Option<(DVec3, f64)>>,
}

/// Where and how a group hangs: its trajectory's position and attitude, `up`, the time and the drawing scale.
#[derive(Debug, Clone, Copy)]
struct Hang {
    /// The trajectory's position (ENU).
    pos: DVec3,
    /// The trajectory's attitude.
    q: DQuat,
    /// Unit vector the rig hangs from (against the velocity).
    up: DVec3,
    /// Time (s).
    t: f64,
    /// Drawing scale.
    scale: f64,
}

impl Rig {
    /// Where `station` of `section` is in `frame`.
    pub(super) fn station_pos(&self, frame: &Frame, section: usize, station: f64, scale: f64) -> DVec3 {
        let (p, q) = frame.sections[section];
        p + (q * DVec3::X) * (self.sections[section].fore - station) * scale
    }

    /// The layout at `t` of step `k`, blended from the step before while the change is under [`BLEND`] seconds old.
    pub(super) fn frame_at(&self, result: &FlightResult, steps: &[Step], k: usize, t: f64, scale: f64) -> Frame {
        let next = self.layout(result, &steps[k], t, scale);
        let e = ease((t - steps[k].t) / BLEND);
        if k == 0 || e >= 1.0 {
            return next;
        }
        let prev = self.frame_at(result, steps, k - 1, t, scale);
        self.blend(&prev, &next, e, scale)
    }

    /// `prev` moved a share `e` of the way to `next`; a canopy or cord knot new in `next` starts from where it is tied in `prev`.
    fn blend(&self, prev: &Frame, next: &Frame, e: f64, scale: f64) -> Frame {
        let sections = prev.sections.iter().zip(&next.sections).map(|(&(p0, q0), &(p1, q1))| (p0.lerp(p1, e), q0.slerp(q1, e))).collect();
        let canopies = next
            .canopies
            .iter()
            .enumerate()
            .map(|(c, to)| {
                let (p1, a1) = (*to)?;
                let canopy = &self.canopies[c];
                let (p0, a0) = prev.canopies[c].unwrap_or((self.station_pos(prev, canopy.section, canopy.attach, scale), a1));
                Some((p0.lerp(p1, e), a0.lerp(a1, e).try_normalize().unwrap_or(a1)))
            })
            .collect();
        let knots = next
            .knots
            .iter()
            .enumerate()
            .map(|(j, to)| {
                let (k1, s1) = (*to)?;
                let start = || (self.station_pos(prev, j, self.eye(j, j), scale).lerp(self.station_pos(prev, j + 1, self.eye(j + 1, j), scale), s1), s1);
                let (k0, s0) = prev.knots[j].unwrap_or_else(start);
                Some((k0.lerp(k1, e), s0 + (s1 - s0) * e))
            })
            .collect();
        Frame { sections, canopies, knots }
    }

    /// A frame with nothing placed.
    fn empty_frame(&self) -> Frame {
        Frame {
            sections: vec![(DVec3::ZERO, DQuat::IDENTITY); self.sections.len()],
            canopies: vec![None; self.canopies.len()],
            knots: vec![None; self.joints.len()],
        }
    }

    /// The layout of `step` at `t`, with no blending between steps: each group in the air, or past the end of its trajectory
    /// easing over [`SETTLE`] seconds from how it hung at touchdown to its rest on the ground.
    fn layout(&self, result: &FlightResult, step: &Step, t: f64, scale: f64) -> Frame {
        let mut frame = self.empty_frame();
        for g in &step.groups {
            let land = landed_at(result, g.src);
            if t <= land {
                self.place(&mut frame, result, step, g, t, scale);
                continue;
            }
            let (mut hung, mut rest) = (self.empty_frame(), self.empty_frame());
            self.place(&mut hung, result, step, g, land, scale);
            self.rest(&mut rest, step, g, trajectory(result, g.src), land, scale);
            let e = ease((t - land) / SETTLE);
            let mixed = if e >= 1.0 { rest } else { self.blend(&hung, &rest, e, scale) };
            frame.sections[g.first..=g.last].copy_from_slice(&mixed.sections[g.first..=g.last]);
            for c in self.hung(step, g) {
                frame.canopies[c] = mixed.canopies[c];
            }
            frame.knots[g.first..g.last].copy_from_slice(&mixed.knots[g.first..g.last]);
        }
        frame
    }

    /// Places group `g` of `step` in the air at `t`: rigid on its trajectory, or hanging in a chain.
    fn place(&self, frame: &mut Frame, result: &FlightResult, step: &Step, g: &Group, t: f64, scale: f64) {
        let samples = trajectory(result, g.src);
        let Some(s) = sample_at(samples, t) else { return };
        let pos = DVec3::from_array(s.position);
        let q = quat(s.attitude);
        let nose = q * DVec3::X;
        if self.is_rigid(step, g) {
            let pivot = self.rigid_pivot(result, g, &s);
            for i in g.first..=g.last {
                frame.sections[i] = (pos + nose * (pivot - self.sections[i].fore) * scale, q);
            }
        } else {
            let up = (DVec3::Z * UP_BIAS - DVec3::from_array(field3(samples, t, |s| s.velocity))).try_normalize().unwrap_or(DVec3::Z);
            self.chain(frame, step, g, Hang { pos, q, up, t, scale });
        }
    }

    /// Lays group `g` of `step` at rest where `samples` ended at `land`: blocks flat along the last horizontal drift, a cord's length apart, dry CG on the
    /// landing point, axes as high as each reaches; cord knots on the ground and canopies down-wind beside their ties.
    fn rest(&self, frame: &mut Frame, step: &Step, g: &Group, samples: &[Sample], land: f64, scale: f64) {
        let Some(s) = sample_at(samples, land) else { return };
        let v = field3(samples, land - SETTLE, |s| s.velocity);
        let drift = DVec3::new(v[0], v[1], 0.0).try_normalize().unwrap_or(DVec3::X);
        let beside = DVec3::Z.cross(drift);
        let q = quat(s.attitude);
        let flat = (DQuat::from_rotation_arc(q * DVec3::X, -drift) * q).normalize();
        // By section: distance of its fore station along the drift from the first block's fore end (as a piece: its extent),
        // and its axis's height.
        let mut along = vec![(0.0, 0.0); g.last + 1 - g.first];
        let blocks = self.blocks(step, g);
        let mut x = 0.0;
        for (b, &(bf, bl)) in blocks.iter().enumerate() {
            let fore = self.sections[bf].extent.0;
            let height = (bf..=bl).map(|i| self.sections[i].reach).fold(0.0, f64::max) * scale;
            for i in bf..=bl {
                along[i - g.first] = (x + (self.sections[i].fore - fore) * scale, height);
            }
            x += (self.sections[bl].extent.1 - fore) * scale;
            if b + 1 < blocks.len() {
                x += self.joints[bl].cord * scale;
            }
        }
        let secs = g.first..=g.last;
        let mass: f64 = secs.clone().map(|i| self.sections[i].mass).sum();
        let centre = if mass > 0.0 {
            secs.clone().map(|i| self.sections[i].mass * (along[i - g.first].0 + (self.sections[i].cg - self.sections[i].fore) * scale)).sum::<f64>() / mass
        } else {
            x / 2.0
        };
        let origin = DVec3::new(s.position[0], s.position[1], 0.0) - drift * centre;
        for i in secs {
            let (x, height) = along[i - g.first];
            let at = origin + drift * x;
            frame.sections[i] = (DVec3::new(at.x, at.y, self.ground.at(at.x, at.y) + height), flat);
        }
        let hung = self.hung(step, g);
        for j in (g.first..g.last).filter(|&j| step.open[j].is_some() && self.joints[j].tethered) {
            let share = hung.iter().find_map(|&c| self.tie(c, j)).unwrap_or(0.5);
            let at = self.station_pos(frame, j, self.eye(j, j), scale).lerp(self.station_pos(frame, j + 1, self.eye(j + 1, j), scale), share);
            frame.knots[j] = Some((DVec3::new(at.x, at.y, self.ground.at(at.x, at.y)), share));
        }
        for (n, &c) in hung.iter().enumerate() {
            let canopy = &self.canopies[c];
            let side = if n % 2 == 0 { beside } else { -beside };
            let on_cord = (g.first..g.last).find_map(|j| self.tie(c, j).and(frame.knots[j]));
            let tie = on_cord.map_or_else(|| self.station_pos(frame, canopy.section, canopy.attach, scale), |(k, _)| k);
            let at = DVec3::new(tie.x, tie.y, 0.0) + side * canopy.line_length.max(canopy.diameter) * LANDED_LINES * scale;
            let at = DVec3::new(at.x, at.y, self.ground.at(at.x, at.y));
            frame.canopies[c] = Some((at, (drift + side * 0.5).normalize()));
        }
    }

    /// Lifts every block of `step` in `frame` whose lowest point (its ends, less its reach across the axis) is under the
    /// ground back onto it, and the cord knots with them.
    pub(super) fn lift(&self, frame: &mut Frame, step: &Step, scale: f64) {
        for g in &step.groups {
            for (bf, bl) in self.blocks(step, g) {
                let n = frame.sections[bf].1 * DVec3::X;
                let across = (1.0 - n.z * n.z).max(0.0).sqrt();
                let reach = (bf..=bl).map(|i| self.sections[i].reach).fold(0.0, f64::max) * scale;
                let ends = [self.sections[bf].extent.0, self.sections[bl].extent.1].map(|st| {
                    let p = self.station_pos(frame, bf, st, scale);
                    p.z - self.ground.at(p.x, p.y)
                });
                let low = ends[0].min(ends[1]) - reach * across;
                if low < 0.0 {
                    for i in bf..=bl {
                        frame.sections[i].0.z -= low;
                    }
                }
            }
        }
        for (k, _) in frame.knots.iter_mut().flatten() {
            k.z = k.z.max(self.ground.at(k.x, k.y));
        }
    }

    /// Hangs group `g` (two or more blocks, or a canopy) in a chain below its top canopy (see the [module](self)).
    fn chain(&self, frame: &mut Frame, step: &Step, g: &Group, h: Hang) {
        let Hang { pos, q, up, t, scale } = h;
        let blocks = self.blocks(step, g);
        let hung = self.hung(step, g);
        let block_of = |sec: usize| blocks.iter().position(|&(a, b)| (a..=b).contains(&sec)).unwrap_or(0);
        let tied = |j: usize| step.open[j].is_some() && self.joints[j].tethered;
        let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let leg = |sign: f64| -up * LEG_ANGLE.cos() + side * (sign * LEG_ANGLE.sin());
        let ends = |b: usize| (self.sections[blocks[b].0].extent.0, self.sections[blocks[b].1].extent.1);
        // A block hanging from station `a` points its nose up when `a` is nearer its fore end.
        let nose_of = |b: usize, a: f64| {
            let (fore, aft) = ends(b);
            if a - fore <= aft - a {
                up
            } else {
                -up
            }
        };
        let top = hung.iter().copied().max_by(|&x, &y| {
            let (cx, cy) = (&self.canopies[x], &self.canopies[y]);
            cx.cd_area.total_cmp(&cy.cd_area).then(step.deployed[x].map(|d| d.0).unwrap_or(0.0).total_cmp(&step.deployed[y].map(|d| d.0).unwrap_or(0.0)))
        });
        let (head, attach, knot) = match top {
            Some(c) => {
                let canopy = &self.canopies[c];
                let head = block_of(canopy.section);
                (head, canopy.attach, (g.first..g.last).find(|&j| tied(j) && self.tie(c, j).is_some()))
            }
            None => {
                let j = (g.first..g.last).find(|&j| tied(j)).unwrap_or(g.first);
                (block_of(j), if j < self.joints.len() { self.eye(j, j) } else { self.sections[g.first].extent.1 }, Some(j))
            }
        };
        // How far along the knot's cord (from its fore end) the rig hangs: at the top canopy's tie, else at the middle.
        let share = top.zip(knot).and_then(|(c, j)| self.tie(c, j)).unwrap_or(0.5);

        // Each block: the station it hangs from, where that is (relative to the confluence), and its nose direction.
        let mut placed: Vec<Option<(f64, DVec3, DVec3)>> = vec![None; blocks.len()];
        let mut queue = vec![head];
        match knot.filter(|&j| j < g.last) {
            Some(j) => {
                let cord = self.joints[j].cord * scale;
                let fore = blocks[head].1 == j;
                let other = if fore { head + 1 } else { head.saturating_sub(1) };
                let near = if fore { share } else { 1.0 - share };
                let s = if fore { self.eye(j + 1, j) } else { self.eye(j, j) };
                placed[head] = Some((attach, leg(1.0) * (cord * near), nose_of(head, attach)));
                if other != head {
                    placed[other] = Some((s, leg(-1.0) * (cord * (1.0 - near)), nose_of(other, s)));
                    queue.push(other);
                }
            }
            None => placed[head] = Some((attach, DVec3::ZERO, nose_of(head, attach))),
        }
        let mut beside = 1.0;
        while let Some(b) = queue.pop() {
            let Some((a, p, n)) = placed[b] else { continue };
            let (bf, bl) = blocks[b];
            let neighbours = [(bf > g.first).then(|| (bf - 1, b - 1)), (bl < g.last).then_some((bl, b + 1))];
            for (j, nb) in neighbours.into_iter().flatten() {
                if placed[nb].is_some() {
                    continue;
                }
                // Where the cord ties on this block and on the neighbour (each one's eye at the joint).
                let (mine, theirs) = if nb > b { (self.eye(j, j), self.eye(j + 1, j)) } else { (self.eye(j + 1, j), self.eye(j, j)) };
                let tie = p + n * (a - mine) * scale;
                let dir = if (mine - a).abs() < TOL {
                    beside = -beside;
                    leg(beside)
                } else {
                    -up
                };
                placed[nb] = Some((theirs, tie + dir * self.joints[j].cord * scale, nose_of(nb, theirs)));
                queue.push(nb);
            }
        }

        // The group's dry centre of mass rides the trajectory; the bodies sway about the confluence.
        let station = |sec: usize, st: f64| {
            let (a, p, n) = placed[block_of(sec)].unwrap_or((st, DVec3::ZERO, up));
            p + n * (a - st) * scale
        };
        let secs = g.first..=g.last;
        let mass: f64 = secs.clone().map(|i| self.sections[i].mass).sum();
        let centre = if mass > 0.0 {
            secs.clone().map(|i| station(i, self.sections[i].cg) * self.sections[i].mass).sum::<DVec3>() / mass
        } else {
            secs.clone().map(|i| station(i, (self.sections[i].fore + self.sections[i].aft) / 2.0)).sum::<DVec3>() / (g.last + 1 - g.first) as f64
        };
        let since = secs
            .clone()
            .filter(|&i| i < g.last)
            .filter_map(|j| step.open[j])
            .chain(hung.iter().filter_map(|&c| step.deployed[c].map(|d| d.0)))
            .fold(f64::NEG_INFINITY, f64::max);
        let dt = (t - since).max(0.0);
        let length = (centre.length() / scale).max(SWAY_MIN_LENGTH);
        let theta = SWAY_AMPLITUDE * (-dt / SWAY_TAU).exp() * ((G / length).sqrt() * dt).sin();
        let sway = DQuat::from_axis_angle(up.cross(side).try_normalize().unwrap_or(DVec3::Y), theta);
        let offset = pos - centre;

        for i in secs {
            let (a, p, n) = placed[block_of(i)].unwrap_or((self.sections[i].fore, DVec3::ZERO, up));
            let at = p + n * (a - self.sections[i].fore) * scale;
            let turn = DQuat::from_rotation_arc(q * DVec3::X, n);
            frame.sections[i] = (offset + sway * at, (sway * turn * q).normalize());
        }
        let trail = (up * TRAIL_ANGLE.cos() + side * TRAIL_ANGLE.sin()).normalize();
        for &c in &hung {
            if Some(c) == top {
                frame.canopies[c] = Some((offset, up));
                continue;
            }
            // On its cord at its tie, which hangs the cord there (the cord's ends are placed already), else at its section's end.
            let canopy = &self.canopies[c];
            let at = match (g.first..g.last).filter(|&j| tied(j) && knot != Some(j)).find_map(|j| self.tie(c, j).map(|share| (j, share))) {
                Some((j, share)) => {
                    let at = station(j, self.eye(j, j)).lerp(station(j + 1, self.eye(j + 1, j)), share);
                    frame.knots[j] = Some((offset + sway * at, share));
                    at
                }
                None => station(canopy.section, canopy.attach),
            };
            frame.canopies[c] = Some((offset + sway * at, trail));
        }
        if let Some(j) = knot.filter(|&j| j < g.last && tied(j)) {
            frame.knots[j] = Some((offset, share));
        }
    }
}
