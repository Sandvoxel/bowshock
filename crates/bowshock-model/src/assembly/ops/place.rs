use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::TAU;

use super::{Fit, InstanceUpdate, Placed, Placement, EPS, WALL_TOUCH};
use crate::assembly::fragment::{remap_formula, remap_internal, remap_radial};
use crate::assembly::{AssemblyDef, AssemblyError, AssemblyId, AssemblyInstance, Fragment, InstanceId};
use crate::bulkhead::Bulkhead;
use crate::geometry::{Part, RadialKind};
use crate::internal::InternalKind;
use crate::rocket::Rocket;
use crate::PartId;

fn with_outer_diameter(kind: &InternalKind, d: f64) -> InternalKind {
    let mut out = kind.clone();
    match &mut out {
        InternalKind::InnerTube { outer_diameter, .. } => *outer_diameter = d,
        InternalKind::Bulkhead(Bulkhead { outer_diameter, .. }) | InternalKind::Coupler { outer_diameter, .. } => *outer_diameter = Some(d),
        InternalKind::MassComponent { diameter, .. } => *diameter = Some(d),
        InternalKind::Parachute { packed_diameter, .. } => *packed_diameter = Some(d),
        _ => {}
    }
    out
}

/// The kind resized to follow a wall that moved from bore `old` to `new`, if it touched the old wall and has a given diameter.
pub(super) fn follow_wall(kind: &InternalKind, old: f64, new: f64) -> Option<InternalKind> {
    let d = kind.given_outer_diameter()?;
    if old <= 0.0 || (new - old).abs() < 1e-12 || d + WALL_TOUCH < old {
        return None;
    }
    let resized = d - old + new;
    (resized > 0.0).then(|| with_outer_diameter(kind, resized))
}

impl Rocket {
    /// Materialises a new instance of assembly `identity` at `at` with new member ids and its formulas bound to them; returns the instance and, for an internal
    /// assembly, how the members fit the host ([`Fit`]). Fails with `WrongTarget`, `NoSuchHost`, `TooLong`, `PodInPod` or the stack rules (`Insert`).
    pub fn place(&mut self, identity: &AssemblyId, at: Placement) -> Result<Placed, AssemblyError> {
        let def = self.require_assembly(identity)?.clone();
        let mut work = self.clone();
        let members = work.fresh_map(&def.fragment, &BTreeMap::new());
        let fit = work.materialise(&def.fragment, &members, at)?;
        work.bind_formulas(&def.fragment, &members);
        work.apply_formulas();
        let instance = work.fresh_id();
        work.instances.push(AssemblyInstance { id: instance, assembly: def.identity, version: def.version, members });
        *self = work;
        Ok(Placed { instance, fit })
    }

    /// Replaces the stored definition by the newer `def` and re-materialises every instance in place: placement and surviving member ids are kept, new members
    /// get new ids, dropped ones are deleted. All or nothing; fails with `NoSuchAssembly`, `NotNewer`, `KindChanged`, `Invalid` or a placement error.
    pub fn update_assembly(&mut self, def: AssemblyDef) -> Result<Vec<InstanceUpdate>, AssemblyError> {
        let stored = self.require_assembly(&def.identity)?;
        if def.version <= stored.version {
            return Err(AssemblyError::NotNewer { stored: stored.version, offered: def.version });
        }
        if def.kind() != stored.kind() {
            return Err(AssemblyError::KindChanged { from: stored.kind(), to: def.kind() });
        }
        def.fragment.check()?;
        let mut work = self.clone();
        let saved_configs = work.configs.clone();
        let ids: Vec<InstanceId> = work.instances.iter().filter(|i| i.assembly == def.identity).map(|i| i.id).collect();
        let mut report = Vec::with_capacity(ids.len());
        for id in ids {
            report.push(work.rematerialise(id, &def)?);
        }
        if let Some(slot) = work.assemblies.iter_mut().find(|d| d.identity == def.identity) {
            *slot = def;
        }
        // Re-making a member must not cost it its motor: only the mounts that are really gone lose theirs.
        work.configs = saved_configs;
        work.prune_configs();
        work.prune_formulas();
        work.apply_formulas();
        *self = work;
        Ok(report)
    }

    /// The real id of every local id of `frag`: `preferred` where it has one, else a new id.
    fn fresh_map(&mut self, frag: &Fragment, preferred: &BTreeMap<PartId, PartId>) -> BTreeMap<PartId, PartId> {
        frag.ids().into_iter().map(|local| (local, preferred.get(&local).copied().unwrap_or_else(|| self.fresh_id()))).collect()
    }

    /// Takes the members out of the document without any of the bookkeeping of a delete (no motors dropped, no records
    /// touched), together with whatever stands on or in an airframe part that goes.
    fn strip(&mut self, ids: &BTreeSet<PartId>) {
        self.parts.retain(|p| !ids.contains(&p.id));
        self.radials.retain(|r| !ids.contains(&r.id));
        self.internals.retain(|i| !ids.contains(&i.id));
        for r in &mut self.radials {
            if let RadialKind::Pod { body, .. } = &mut r.kind {
                body.parts.retain(|p| !ids.contains(&p.id));
                body.radials.retain(|b| !ids.contains(&b.id));
                body.internals.retain(|b| !ids.contains(&b.id));
            }
        }
        let alive: BTreeSet<PartId> = self.parts.iter().map(|p| p.id).collect();
        self.radials.retain(|r| alive.contains(&r.parent));
        self.internals.retain(|i| alive.contains(&i.parent));
        for r in &mut self.radials {
            if let RadialKind::Pod { body, .. } = &mut r.kind {
                let inner: BTreeSet<PartId> = body.parts.iter().map(|p| p.id).collect();
                body.radials.retain(|b| inner.contains(&b.parent));
                body.internals.retain(|b| inner.contains(&b.parent));
            }
        }
    }

    /// Puts the members of `frag` into the document with the real ids of `map`, at `at`. The ids must be free.
    fn materialise(&mut self, frag: &Fragment, map: &BTreeMap<PartId, PartId>, at: Placement) -> Result<Fit, AssemblyError> {
        if at.kind() != frag.kind() {
            return Err(AssemblyError::WrongTarget { expected: frag.kind() });
        }
        let id_of = |x: PartId| map.get(&x).copied().unwrap_or(x);
        match at {
            Placement::Stack { pod, index } => {
                if pod.is_some() && frag.radials.iter().any(|r| r.kind.is_pod()) {
                    return Err(AssemblyError::PodInPod);
                }
                for (k, p) in frag.parts.iter().enumerate() {
                    let part = Part { id: id_of(p.id), ..p.clone() };
                    match pod {
                        None => self.restore(index + k, part),
                        Some(pod) => self.restore_in_pod(pod, index + k, part),
                    }
                    .map_err(AssemblyError::Insert)?;
                }
                for r in &frag.radials {
                    let mut r = r.clone();
                    remap_radial(&mut r, &id_of);
                    self.restore_radial(r).map_err(AssemblyError::Radial)?;
                }
                for i in &frag.internals {
                    let mut i = i.clone();
                    remap_internal(&mut i, &id_of);
                    self.restore_internal(i).map_err(AssemblyError::Internal)?;
                }
                Ok(Fit::default())
            }
            Placement::Internal { host, offset } => {
                let host_part = self.require_host(host)?;
                let (source, span, length) = (frag.origin(), frag.extent(), host_part.kind.length());
                if span > length + EPS {
                    return Err(AssemblyError::TooLong { needs: span, available: length });
                }
                let origin = offset.clamp(0.0, (length - span).max(0.0));
                let old_bore = frag.host.map_or(0.0, |h| h.bore());
                let new_bore = host_part.inner_diameter_at(origin + span / 2.0);
                let f = |x: PartId| if x == Fragment::HOST { host } else { id_of(x) };
                let mut fit = Fit::default();
                let mut placed = Vec::with_capacity(frag.internals.len());
                for i in &frag.internals {
                    let mut part = i.clone();
                    remap_internal(&mut part, &f);
                    part.offset = origin + (i.offset - source);
                    if let Some(kind) = follow_wall(&part.kind, old_bore, new_bore) {
                        part.kind = kind;
                        fit.resized.push(part.id);
                    }
                    placed.push(part.id);
                    self.restore_internal(part).map_err(AssemblyError::Internal)?;
                }
                fit.unfit = self.unfit_among(&placed, host);
                Ok(fit)
            }
            Placement::Surface { host, offset, angle } => {
                let host_part = self.require_host(host)?;
                let length = host_part.kind.length();
                let source = frag.origin();
                let room = frag.radials.iter().map(|r| length - r.kind.min_attached() - (r.offset - source)).fold(f64::INFINITY, f64::min);
                if room < -EPS {
                    return Err(AssemblyError::TooLong { needs: length - room, available: length });
                }
                if self.pod_index(host).is_some() && frag.radials.iter().any(|r| r.kind.is_pod()) {
                    return Err(AssemblyError::PodInPod);
                }
                let origin = offset.clamp(0.0, room.max(0.0));
                let first = frag.radials.first().map_or(0.0, |r| r.angle);
                let f = |x: PartId| if x == Fragment::HOST { host } else { id_of(x) };
                for r in &frag.radials {
                    let mut radial = r.clone();
                    remap_radial(&mut radial, &f);
                    radial.offset = origin + (r.offset - source);
                    radial.angle = (r.angle - first + angle).rem_euclid(TAU);
                    if let Some(list) = radial.instance_angles.as_mut() {
                        list.iter_mut().for_each(|a| *a = (*a - first + angle).rem_euclid(TAU));
                    }
                    self.restore_radial(radial).map_err(AssemblyError::Radial)?;
                }
                Ok(Fit::default())
            }
        }
    }

    /// The internal parts among `ids` that do not fit the bore and length of `host` where they are.
    pub(super) fn unfit_among(&self, ids: &[PartId], host: PartId) -> Vec<PartId> {
        ids.iter().copied().filter(|&id| self.internal(id).is_some_and(|p| !self.internal_fits(&p.kind, host, p.offset))).collect()
    }

    /// Adds the formulas of `frag` to the document with the real ids of `map`.
    fn bind_formulas(&mut self, frag: &Fragment, map: &BTreeMap<PartId, PartId>) {
        let f = |x: PartId| map.get(&x).copied().unwrap_or(x);
        for formula in &frag.formulas {
            let formula = remap_formula(formula, &f);
            self.formulas.retain(|x| x.target != formula.target);
            self.formulas.push(formula);
        }
    }

    /// Re-makes the members of one instance from `def` where they are.
    fn rematerialise(&mut self, instance: InstanceId, def: &AssemblyDef) -> Result<InstanceUpdate, AssemblyError> {
        let inst = self.require_instance(instance)?.clone();
        let old = self.require_assembly(&inst.assembly)?;
        let at = self.placement_of(&inst, &old.fragment).ok_or(AssemblyError::BrokenInstance(instance))?;
        let old_real: BTreeSet<PartId> = inst.members.values().copied().collect();
        let existing: Vec<PartId> = old_real.iter().copied().filter(|&id| self.kind_of(id).is_some()).collect();
        let members = self.fresh_map(&def.fragment, &inst.members);
        self.formulas.retain(|f| !old_real.contains(&f.target.part));
        self.strip(&old_real);
        let fit = self.materialise(&def.fragment, &members, at)?;
        self.bind_formulas(&def.fragment, &members);
        let new_real: BTreeSet<PartId> = members.values().copied().collect();
        if let Some(record) = self.instances.iter_mut().find(|i| i.id == instance) {
            record.members = members;
            record.version = def.version;
        }
        Ok(InstanceUpdate {
            instance,
            added: new_real.iter().copied().filter(|id| !old_real.contains(id)).collect(),
            removed: existing.iter().copied().filter(|id| !new_real.contains(id)).collect(),
            kept: existing.iter().copied().filter(|id| new_real.contains(id)).collect(),
            fit,
        })
    }
}
