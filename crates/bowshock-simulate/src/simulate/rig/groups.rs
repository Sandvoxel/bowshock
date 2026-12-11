//! Queries on the rig's sections in a step: blocks, the canopies hung from a group, cord ties and a rigid group's reference station.

use bowshock_sim::{BranchKind, FlightResult, Sample};

use super::{Group, Rig, Src, Step, TIE, TOL};

impl Rig {
    /// The blocks of group `g` in `step`: runs of sections joined by joints that have not opened.
    pub(in crate::simulate) fn blocks(&self, step: &Step, g: &Group) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let mut first = g.first;
        for i in g.first..=g.last {
            if i == g.last || step.open[i].is_some() {
                out.push((first, i));
                first = i + 1;
            }
        }
        out
    }

    /// The canopies out in `step` that hang from group `g`.
    pub(in crate::simulate) fn hung(&self, step: &Step, g: &Group) -> Vec<usize> {
        (0..self.canopies.len()).filter(|&c| step.deployed[c].is_some() && (g.first..=g.last).contains(&self.canopies[c].section)).collect()
    }

    /// How far along joint `j`'s cord (0 at the fore section's end, 1 at the aft one's) canopy `c` is tied, when it comes out at `j` and a cord ties `j`:
    /// [`TIE`] of the cord from the end of the section it hangs from. `None` when it is not on that cord.
    pub(in crate::simulate) fn tie(&self, c: usize, j: usize) -> Option<f64> {
        let canopy = &self.canopies[c];
        let joint = self.joints.get(j)?;
        let at = (canopy.section == j || canopy.section == j + 1) && (self.eye(canopy.section, j) - canopy.attach).abs() < TOL;
        (joint.tethered && at).then_some(if canopy.section == j { TIE } else { 1.0 - TIE })
    }

    /// The station where joint `j`'s cord is tied on `section` (either side of it): its end at the joint as a separate piece ([`Section::extent`]), the joint
    /// itself on a tube, the coupler shoulder's bulkhead on an avionics bay.
    pub(in crate::simulate) fn eye(&self, section: usize, j: usize) -> f64 {
        if section <= j {
            self.sections[j].extent.1
        } else {
            self.sections[j + 1].extent.0
        }
    }

    /// The airframe parts (first and last index along the stack) a body of sections `first..=last` draws.
    pub(in crate::simulate) fn parts(&self, first: usize, last: usize) -> (u32, u32) {
        (self.sections[first].parts.0 as u32, self.sections[last].parts.1 as u32)
    }

    /// Group `g` flies as one rigid piece: a single block with no canopy.
    pub(in crate::simulate) fn is_rigid(&self, step: &Step, g: &Group) -> bool {
        self.blocks(step, g).len() == 1 && self.hung(step, g).is_empty()
    }

    /// The station of a rigid group placed at its trajectory's position: the recorded CG on the main track while it holds the whole stack, and on a dropped
    /// stage's branch while it holds the whole stage; else the group's own dry CG.
    pub(in crate::simulate) fn rigid_pivot(&self, result: &FlightResult, g: &Group, s: &Sample) -> f64 {
        let recorded = match g.src {
            Src::Main => self.ends_at_stage(g.first, g.last, false),
            Src::Branch(i) => result.branches.get(i).is_some_and(|b| b.kind == BranchKind::Stage) && self.ends_at_stage(g.first, g.last, true),
        };
        if recorded {
            s.cg
        } else {
            self.dry_cg(g.first, g.last)
        }
    }

    /// The dry CG station of sections `a..=b` (their middle when they weigh nothing).
    pub(in crate::simulate) fn dry_cg(&self, a: usize, b: usize) -> f64 {
        let secs = &self.sections[a..=b];
        let m: f64 = secs.iter().map(|s| s.mass).sum();
        if m > 0.0 {
            secs.iter().map(|s| s.mass * s.cg).sum::<f64>() / m
        } else {
            (secs[0].fore + secs[secs.len() - 1].aft) / 2.0
        }
    }

    /// Sections `a..=b` are a whole stage (`whole_stage`) or everything from the nose to the aft end of a stage: what a
    /// stage's branch, or the main track, flies while nothing has been let go of it.
    fn ends_at_stage(&self, a: usize, b: usize, whole_stage: bool) -> bool {
        let starts = if whole_stage { a == 0 || self.sections[a - 1].stage != self.sections[a].stage } else { a == 0 };
        let ends = b + 1 == self.sections.len() || self.sections[b + 1].stage != self.sections[b].stage;
        starts && ends && (!whole_stage || self.sections[a].stage == self.sections[b].stage)
    }
}
