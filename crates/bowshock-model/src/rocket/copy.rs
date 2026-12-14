//! Copies of parts of the rocket under fresh ids: what a Ctrl-drag and Duplicate make. A copy keeps everything the user set on the
//! original. What is part of the part (kind, name, material, overrides, charge setup) is cloned with it; what the document keeps
//! beside it (each configuration's motor slot, recovery timing, notes, sourcing, formulas, recovery choices) waits in
//! [`Rocket::copies`] until the copy joins the rocket, and is bound to it then. Choices that belong to the joint the original
//! stands at (separation joints, tethers, joint separations) and the staging events stay with the original.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::assembly::fragment::remap_formula;
use crate::config::{ConfigId, MotorSlot, RecoveryTiming};
use crate::expr::Formula;
use crate::geometry::{Part, RadialKind, RadialPart};
use crate::internal::{Deployment, InternalKind, InternalPart};
use crate::rocket::Rocket;
use crate::sourcing::Choice;
use crate::vent::Vent;
use crate::PartId;

/// What the document keeps beside one copied part, for the copy's id.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Waiting {
    /// The motor in the copy, when it is a motor mount, in every configuration that gave the original one.
    slots: Vec<(ConfigId, MotorSlot)>,
    /// The deployment of a recovery device in each configuration that overrides the part's own.
    deploy: Vec<(ConfigId, Deployment)>,
    note: Option<String>,
    sourcing: Option<Choice>,
    /// The formula that computes a field of the original, over the copy's group where it reaches into it.
    formulas: Vec<Formula>,
    /// The joint the device opens, and the section it hangs from.
    opens: Option<Option<PartId>>,
    hangs_from: Option<PartId>,
    vent: Option<Vent>,
}

impl Rocket {
    /// Gives `part` and what stands on and in it (a pod's own parts too) fresh ids, pointing the radial and internal parts at the new
    /// id, and sets aside the settings the document keeps for them for when the copies join the rocket. The rocket changes only in
    /// that the ids are used up.
    pub fn renumbered(&mut self, mut part: Part, mut radials: Vec<RadialPart>, mut internals: Vec<InternalPart>) -> (Part, Vec<RadialPart>, Vec<InternalPart>) {
        let mut map: BTreeMap<PartId, PartId> = BTreeMap::new();
        map.insert(part.id, self.fresh_id());
        part.id = map[&part.id];
        for radial in &mut radials {
            self.renumber_radial(radial, &mut map);
            radial.parent = part.id;
        }
        for internal in &mut internals {
            map.insert(internal.id, self.fresh_id());
            internal.id = map[&internal.id];
            internal.parent = part.id;
        }
        self.finish_copy(&map, &mut radials, &mut internals);
        (part, radials, internals)
    }

    /// Axial part `id` with its radial and internal parts as a copy under fresh ids; `None` if it is not a part of the core stack.
    pub fn copy_axial(&mut self, id: PartId) -> Option<(Part, Vec<RadialPart>, Vec<InternalPart>)> {
        let part = self.parts().iter().find(|p| p.id == id)?.clone();
        let radials = self.radials().iter().filter(|r| r.parent == id).cloned().collect();
        let internals = self.internals().iter().filter(|i| i.parent == id).cloned().collect();
        Some(self.renumbered(part, radials, internals))
    }

    /// Axial part `id` alone (no radial or internal parts) as a copy under a fresh id, of the core or of a pod's stack.
    pub fn copy_part(&mut self, id: PartId) -> Option<Part> {
        let part = self.part(id)?.clone();
        Some(self.renumbered(part, Vec::new(), Vec::new()).0)
    }

    /// Radial part `id` (the whole group) as a copy under a fresh id, a pod's parts too; `None` if there is no such radial part.
    pub fn copy_radial(&mut self, id: PartId) -> Option<RadialPart> {
        let mut radial = self.radial(id)?.clone();
        let mut map = BTreeMap::new();
        self.renumber_radial(&mut radial, &mut map);
        self.finish_copy(&map, std::slice::from_mut(&mut radial), &mut []);
        Some(radial)
    }

    /// Internal part `id` as a copy under a fresh id, its parent and offset as they are.
    pub fn copy_internal(&mut self, id: PartId) -> Option<InternalPart> {
        let mut part = self.internal(id)?.clone();
        let mut map = BTreeMap::new();
        map.insert(id, self.fresh_id());
        part.id = map[&id];
        self.finish_copy(&map, &mut [], std::slice::from_mut(&mut part));
        Some(part)
    }

    /// Forgets the settings set aside for copies that did not join the rocket.
    pub fn discard_copies(&mut self) {
        self.copies.clear();
    }

    /// Gives `radial` a fresh id and its pod's body fresh ids, recording old to new in `map`.
    fn renumber_radial(&mut self, radial: &mut RadialPart, map: &mut BTreeMap<PartId, PartId>) {
        map.insert(radial.id, self.fresh_id());
        radial.id = map[&radial.id];
        if let RadialKind::Pod { body, .. } = &mut radial.kind {
            let old: Vec<PartId> = body.ids().collect();
            self.next_id = body.reid(self.next_id);
            map.extend(old.into_iter().zip(body.ids()));
        }
    }

    /// Points what the copies name inside their group (a charge's joint) at the copies, and sets aside the settings of every
    /// original in `map` for its copy.
    fn finish_copy(&mut self, map: &BTreeMap<PartId, PartId>, radials: &mut [RadialPart], internals: &mut [InternalPart]) {
        let f = |x: PartId| map.get(&x).copied().unwrap_or(x);
        let pods = radials.iter_mut().filter_map(|r| match &mut r.kind {
            RadialKind::Pod { body, .. } => Some(body.internals.iter_mut()),
            _ => None,
        });
        for part in internals.iter_mut().chain(pods.flatten()) {
            if let InternalKind::EjectionCharge { setup } = &mut part.kind {
                setup.joint = setup.joint.map(f);
            }
        }
        for (&old, &new) in map {
            let waiting = self.waiting_for(old, new, &f, |_| true);
            if waiting != Waiting::default() {
                self.copies.insert(new, waiting);
            }
        }
    }

    /// What the document keeps beside part `old`, as it would be kept beside `new` (ids it names mapped by `f`); of the formulas that
    /// compute a field of it, those `keep` accepts.
    fn waiting_for(&self, old: PartId, new: PartId, f: &dyn Fn(PartId) -> PartId, keep: impl Fn(&Formula) -> bool) -> Waiting {
        let mut waiting = Waiting::default();
        for config in &self.configs {
            if let Some(slot) = config.slot(old) {
                waiting.slots.push((config.id, MotorSlot { mount: new, ..slot.clone() }));
            }
            if let Some(deploy) = config.deployment(old) {
                waiting.deploy.push((config.id, deploy));
            }
        }
        waiting.note = self.notes.get(&old).cloned();
        waiting.sourcing = self.sourcing.get(&old).cloned();
        waiting.formulas = self.formulas.iter().filter(|x| x.target.part == old && keep(x)).map(|x| remap_formula(x, &f)).collect();
        waiting.opens = self.recovery.opens.get(&old).map(|joint| joint.map(f));
        waiting.hangs_from = self.recovery.hangs_from.get(&old).map(|&a| f(a));
        waiting.vent = self.recovery.vents.get(&old).copied();
        waiting
    }

    /// The settings the document keeps beside `ids` (a group about to leave it), by id: for [`Rocket::park_stack`]. Formulas that reach
    /// outside the group are left behind.
    pub(crate) fn settings_of(&self, ids: &[PartId]) -> Vec<(PartId, Waiting)> {
        let inside = |x: &Formula| x.expr.refs().iter().all(|r| ids.contains(&r.part));
        ids.iter().map(|&id| (id, self.waiting_for(id, id, &|x| x, inside))).filter(|(_, w)| *w != Waiting::default()).collect()
    }

    /// Binds `settings` (see [`settings_of`](Self::settings_of)) to the parts that stand for the ids now: `map` gives each old id's new one.
    pub(crate) fn bind_settings(&mut self, settings: &[(PartId, Waiting)], map: &BTreeMap<PartId, PartId>) {
        let f = |x: PartId| map.get(&x).copied().unwrap_or(x);
        for (old, waiting) in settings {
            let new = f(*old);
            let mut waiting = waiting.clone();
            for (_, slot) in &mut waiting.slots {
                slot.mount = f(slot.mount);
            }
            waiting.formulas = waiting.formulas.iter().map(|x| remap_formula(x, &f)).collect();
            waiting.opens = waiting.opens.map(|joint| joint.map(f));
            waiting.hangs_from = waiting.hangs_from.map(f);
            self.copies.insert(new, waiting);
            self.adopt_copy(new);
        }
    }

    /// Binds the settings set aside for copied part `id` to it now that it is in the rocket (a no-op for any other part).
    pub(crate) fn adopt_copy(&mut self, id: PartId) {
        let Some(waiting) = self.copies.remove(&id) else { return };
        for (config, slot) in waiting.slots {
            if let Some(c) = self.configs.iter_mut().find(|c| c.id == config).filter(|c| c.slot(slot.mount).is_none()) {
                c.motors.push(slot);
            }
        }
        for (config, deploy) in waiting.deploy {
            if let Some(c) = self.configs.iter_mut().find(|c| c.id == config).filter(|c| c.deployment(id).is_none()) {
                c.recovery.push(RecoveryTiming { part: id, deploy });
            }
        }
        if let Some(note) = waiting.note {
            self.notes.insert(id, note);
        }
        if let Some(choice) = waiting.sourcing {
            self.sourcing.insert(id, choice);
        }
        for formula in waiting.formulas {
            self.formulas.retain(|x| x.target != formula.target);
            self.formulas.push(formula);
        }
        if let Some(joint) = waiting.opens {
            self.recovery.opens.insert(id, joint);
        }
        if let Some(anchor) = waiting.hangs_from {
            self.recovery.hangs_from.insert(id, anchor);
        }
        if let Some(vent) = waiting.vent {
            self.recovery.vents.insert(id, vent);
        }
    }

    /// [`adopt_copy`](Self::adopt_copy) for a radial part and, for a pod, every part of its body.
    pub(crate) fn adopt_radial_copy(&mut self, radial: &RadialPart) {
        self.adopt_copy(radial.id);
        for id in radial.kind.pod_body().into_iter().flat_map(|b| b.ids()) {
            self.adopt_copy(id);
        }
    }
}

#[cfg(test)]
mod tests;
