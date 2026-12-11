use std::collections::BTreeSet;
use std::f64::consts::TAU;

use super::place::follow_wall;
use super::{Fit, Placement, EPS};
use crate::assembly::{AssemblyError, AssemblyInstance, Fragment, InstanceId};
use crate::geometry::{Part, RadialPart};
use crate::internal::InternalPart;
use crate::rocket::Rocket;
use crate::PartId;

impl Rocket {
    /// Moves every member of `instance` as one, keeping relative positions and the single-part move rules (a stack stays in its own stack, internal parts go to
    /// another tube of the same body, radial parts to another host body). Fails like `place`, plus `AcrossPods`, `BrokenInstance`.
    pub fn move_instance(&mut self, instance: InstanceId, to: Placement) -> Result<Fit, AssemblyError> {
        let inst = self.require_instance(instance)?.clone();
        let def = self.require_assembly(&inst.assembly)?;
        if to.kind() != def.kind() {
            return Err(AssemblyError::WrongTarget { expected: def.kind() });
        }
        if inst.members.values().any(|&id| self.kind_of(id).is_none()) {
            return Err(AssemblyError::BrokenInstance(instance));
        }
        let frag = def.fragment.clone();
        let mut work = self.clone();
        let fit = match to {
            Placement::Stack { pod, index } => work.move_stack(&inst, pod, index).map(|()| Fit::default())?,
            Placement::Internal { host, offset } => work.move_internals(&inst, &frag, host, offset)?,
            Placement::Surface { host, offset, angle } => work.move_radials(&inst, &frag, host, offset, angle).map(|()| Fit::default())?,
        };
        *self = work;
        Ok(fit)
    }

    fn move_stack(&mut self, inst: &AssemblyInstance, pod: Option<PartId>, index: usize) -> Result<(), AssemblyError> {
        let parts: BTreeSet<PartId> = inst.members.values().copied().filter(|&id| self.part(id).is_some()).collect();
        let first = *parts.iter().next().ok_or(AssemblyError::BrokenInstance(inst.id))?;
        let from = self.pod_of(first).map(|p| p.id);
        if parts.iter().any(|&id| self.pod_of(id).map(|p| p.id) != from) {
            return Err(AssemblyError::AcrossStacks);
        }
        if from != pod {
            return Err(AssemblyError::AcrossPods);
        }
        match pod {
            None => move_run(self, &parts, index),
            Some(p) => self.with_pod_set(p, |sub| move_run(sub, &parts, index)).ok_or(AssemblyError::NoSuchHost(p))?,
        }
    }

    fn move_internals(&mut self, inst: &AssemblyInstance, frag: &Fragment, host: PartId, offset: f64) -> Result<Fit, AssemblyError> {
        let parts: Vec<InternalPart> = frag.internals.iter().filter_map(|i| inst.members.get(&i.id)).filter_map(|&id| self.internal(id).cloned()).collect();
        let from = parts.first().ok_or(AssemblyError::BrokenInstance(inst.id))?.parent;
        let to = self.require_host(host)?;
        if self.pod_index(from) != self.pod_index(host) {
            return Err(AssemblyError::AcrossPods);
        }
        let source = parts.iter().map(|p| p.offset).fold(f64::INFINITY, f64::min);
        let span = parts.iter().map(|p| p.offset + p.kind.extent()).fold(0.0, f64::max) - source;
        let length = to.kind.length();
        if span > length + EPS {
            return Err(AssemblyError::TooLong { needs: span, available: length });
        }
        let origin = offset.clamp(0.0, (length - span).max(0.0));
        let new_bore = to.inner_diameter_at(origin + span / 2.0);
        let old_bore = self.part(from).map_or(0.0, |h| h.inner_diameter_at(source + span / 2.0));
        let mut fit = Fit::default();
        for p in &parts {
            self.move_internal(p.id, host, origin + (p.offset - source)).map_err(AssemblyError::Internal)?;
            if let Some(kind) = follow_wall(&p.kind, old_bore, new_bore) {
                if self.set_internal_kind(p.id, kind) {
                    fit.resized.push(p.id);
                }
            }
        }
        let ids: Vec<PartId> = parts.iter().map(|p| p.id).collect();
        fit.unfit = self.unfit_among(&ids, host);
        Ok(fit)
    }

    fn move_radials(&mut self, inst: &AssemblyInstance, frag: &Fragment, host: PartId, offset: f64, angle: f64) -> Result<(), AssemblyError> {
        let radials: Vec<RadialPart> = frag.radials.iter().filter_map(|r| inst.members.get(&r.id)).filter_map(|&id| self.radial(id).cloned()).collect();
        let first = radials.first().ok_or(AssemblyError::BrokenInstance(inst.id))?;
        let to = self.require_host(host)?;
        if self.pod_index(first.parent) != self.pod_index(host) {
            return Err(AssemblyError::AcrossPods);
        }
        let length = to.kind.length();
        let source = radials.iter().map(|r| r.offset).fold(f64::INFINITY, f64::min);
        let room = radials.iter().map(|r| length - r.kind.min_attached() - (r.offset - source)).fold(f64::INFINITY, f64::min);
        if room < -EPS {
            return Err(AssemblyError::TooLong { needs: length - room, available: length });
        }
        let origin = offset.clamp(0.0, room.max(0.0));
        let turn = angle - first.angle;
        for r in &radials {
            self.move_radial(r.id, host, origin + (r.offset - source), (r.angle + turn).rem_euclid(TAU)).map_err(AssemblyError::Radial)?;
        }
        Ok(())
    }
}

/// Moves the run of airframe parts `ids` of the stack of `rocket` (the core, or a pod's body as a rocket) to `index` of the
/// stack without them, carrying what stands on and in them, by the rules of the stack (a nose cone only first, one only).
fn move_run(rocket: &mut Rocket, ids: &BTreeSet<PartId>, index: usize) -> Result<(), AssemblyError> {
    let at: Vec<usize> = rocket.parts.iter().enumerate().filter(|(_, p)| ids.contains(&p.id)).map(|(i, _)| i).collect();
    let (Some(&lo), Some(&hi)) = (at.first(), at.last()) else {
        return Err(AssemblyError::Empty);
    };
    if let Some(gap) = rocket.parts[lo..=hi].iter().find(|p| !ids.contains(&p.id)) {
        return Err(AssemblyError::NotContiguous { gap: gap.id });
    }
    let run: Vec<Part> = rocket.parts.drain(lo..=hi).collect();
    let (mut radials, mut internals) = (Vec::new(), Vec::new());
    for p in &run {
        radials.extend(rocket.take_radials(p.id));
        internals.extend(rocket.take_internals(p.id));
    }
    for (k, part) in run.into_iter().enumerate() {
        rocket.restore(index + k, part).map_err(AssemblyError::Insert)?;
    }
    for r in radials {
        rocket.restore_radial(r).map_err(AssemblyError::Radial)?;
    }
    for i in internals {
        rocket.restore_internal(i).map_err(AssemblyError::Internal)?;
    }
    Ok(())
}
