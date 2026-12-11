use std::collections::BTreeSet;

use crate::assembly::{AssemblyDef, AssemblyError, AssemblyId, AssemblyInstance, InstanceId};
use crate::rocket::Rocket;
use crate::PartId;

impl Rocket {
    /// Makes an assembly of the chosen parts (closed over what the airframe parts carry) and turns them, in place, into its first instance: version 1,
    /// new identity, nothing moves. A formula of a member that refers outside is dropped (the field keeps its value). Fails with a selection error.
    pub fn group(&mut self, ids: &[PartId], name: &str) -> Result<InstanceId, AssemblyError> {
        let selection = self.select(ids)?;
        let (fragment, members) = self.build_fragment(&selection);
        fragment.check()?;
        let real: BTreeSet<PartId> = members.values().copied().collect();
        // A formula of a member that refers outside is frozen: the field keeps its value, the formula goes.
        self.formulas.retain(|f| !real.contains(&f.target.part) || f.expr.refs().iter().all(|r| real.contains(&r.part)));
        let identity = AssemblyId::random();
        self.assemblies.push(AssemblyDef {
            identity: identity.clone(),
            version: 1,
            name: name.to_string(),
            fragment,
            vendor: None,
            description: String::new(),
        });
        let id = self.fresh_id();
        self.instances.push(AssemblyInstance { id, assembly: identity, version: 1, members });
        Ok(id)
    }

    /// Adds a definition (library, another document, [`AssemblyDef::from_rocket`]) to the shelf with no instance. Fails with `Duplicate` (use
    /// [`update_assembly`](Self::update_assembly)) or `Invalid`.
    pub fn add_assembly(&mut self, def: AssemblyDef) -> Result<(), AssemblyError> {
        if self.assembly(&def.identity).is_some() {
            return Err(AssemblyError::Duplicate(def.identity));
        }
        def.fragment.check()?;
        self.assemblies.push(def);
        Ok(())
    }

    /// A copy of the definition under a new identity, at version 1, named `name` (a variant); returns the new identity. Fails with `NoSuchAssembly`.
    pub fn duplicate_assembly(&mut self, identity: &AssemblyId, name: &str) -> Result<AssemblyId, AssemblyError> {
        let mut def = self.require_assembly(identity)?.clone();
        def.identity = AssemblyId::random();
        def.version = 1;
        def.name = name.to_string();
        let fresh = def.identity.clone();
        self.assemblies.push(def);
        Ok(fresh)
    }

    /// Renames a definition; the name is part of it, so its version and that of every instance go up by one. The same name changes nothing; fails with
    /// `NoSuchAssembly`.
    pub fn rename_assembly(&mut self, identity: &AssemblyId, name: &str) -> Result<(), AssemblyError> {
        let def = self.assemblies.iter_mut().find(|d| &d.identity == identity).ok_or_else(|| AssemblyError::NoSuchAssembly(identity.clone()))?;
        if def.name == name {
            return Ok(());
        }
        def.name = name.to_string();
        def.version += 1;
        let version = def.version;
        self.instances.iter_mut().filter(|i| &i.assembly == identity).for_each(|i| i.version = version);
        Ok(())
    }

    /// Removes a definition that has no instance. Fails with `InUse` while instances exist or `NoSuchAssembly`.
    pub fn remove_assembly(&mut self, identity: &AssemblyId) -> Result<(), AssemblyError> {
        self.require_assembly(identity)?;
        let instances = self.instances_of(identity).count();
        if instances > 0 {
            return Err(AssemblyError::InUse { instances });
        }
        self.assemblies.retain(|d| &d.identity != identity);
        Ok(())
    }

    /// Detaches `instance`: its members become ordinary parts, nothing changes in the rocket and the definition stays. Returns the members; fails with
    /// `NoSuchInstance`.
    pub fn detach(&mut self, instance: InstanceId) -> Result<Vec<PartId>, AssemblyError> {
        let at = self.instances.iter().position(|i| i.id == instance).ok_or(AssemblyError::NoSuchInstance(instance))?;
        let gone = self.instances.remove(at);
        Ok(gone.members.values().copied().filter(|&id| self.kind_of(id).is_some()).collect())
    }

    /// [`detach`](Self::detach), and drops the definition too unless `keep_definition` or another instance still uses it. Fails with `NoSuchInstance`.
    pub fn ungroup(&mut self, instance: InstanceId, keep_definition: bool) -> Result<Vec<PartId>, AssemblyError> {
        let identity = self.require_instance(instance)?.assembly.clone();
        let members = self.detach(instance)?;
        if !keep_definition && self.instances_of(&identity).next().is_none() {
            self.assemblies.retain(|d| d.identity != identity);
        }
        Ok(members)
    }

    /// Deletes `instance` and its members by the rules of deleting those parts one by one (an airframe part takes what stands on and in it); the definition
    /// stays. Fails with `NoSuchInstance`.
    pub fn delete_instance(&mut self, instance: InstanceId) -> Result<(), AssemblyError> {
        let at = self.instances.iter().position(|i| i.id == instance).ok_or(AssemblyError::NoSuchInstance(instance))?;
        let gone = self.instances.remove(at);
        let ids: Vec<PartId> = gone.members.values().copied().collect();
        // Pod sets first (they take their bodies), then the other radial parts, the airframe parts and the internal parts.
        let mut radials: Vec<PartId> = ids.iter().copied().filter(|&id| self.radial(id).is_some()).collect();
        radials.sort_by_key(|&id| !self.is_pod(id));
        for id in radials {
            self.remove_radial(id);
        }
        for &id in &ids {
            if self.part(id).is_some() {
                self.remove(id);
            }
        }
        for &id in &ids {
            if self.internal(id).is_some() {
                self.remove_internal(id);
            }
        }
        Ok(())
    }

    /// Drops the records of instances that lost a member or their definition (a part taken out and never put back, a damaged document);
    /// the remaining parts are ordinary. `take_*`/`restore_*` with the same ids keep the record. Returns the instances dropped.
    pub fn reconcile_instances(&mut self) -> Vec<InstanceId> {
        let keep: Vec<bool> =
            self.instances.iter().map(|i| self.assembly(&i.assembly).is_some() && i.members.values().all(|&id| self.kind_of(id).is_some())).collect();
        let mut dropped = Vec::new();
        let mut flags = keep.into_iter();
        self.instances.retain(|i| {
            let keep = flags.next().unwrap_or(true);
            if !keep {
                dropped.push(i.id);
            }
            keep
        });
        dropped
    }

    /// Detaches every instance that has any of `ids` as a member: the document is about to remove or restructure those parts
    /// by an ordinary operation.
    pub(crate) fn release_touching(&mut self, ids: &[PartId]) {
        if !self.instances.is_empty() {
            self.instances.retain(|i| !i.members.values().any(|m| ids.contains(m)));
        }
    }

    /// `id` and everything that goes with it when it is removed: what stands on or in an airframe part, a pod's body.
    pub(crate) fn carried_ids(&self, id: PartId) -> Vec<PartId> {
        let mut out = vec![id];
        for r in self.radials.iter().chain(self.pod_radials()).filter(|r| r.parent == id) {
            out.push(r.id);
            out.extend(r.kind.pod_body().into_iter().flat_map(|b| b.ids()));
        }
        out.extend(self.internals_of(id).map(|i| i.id));
        out.extend(self.radial(id).and_then(|r| r.kind.pod_body()).into_iter().flat_map(|b| b.ids()));
        out
    }

    /// Checks the assemblies of a loaded document: a damaged definition, or an instance that is not whole, is dropped (its parts
    /// stay ordinary); counters are repaired.
    pub(crate) fn repair_assemblies(&mut self) {
        let mut seen = BTreeSet::new();
        self.assemblies.retain(|d| d.fragment.check().is_ok() && seen.insert(d.identity.clone()));
        let live: BTreeSet<PartId> = self.ids().into_iter().collect();
        let mut used: BTreeSet<PartId> = BTreeSet::new();
        let mut instance_ids: BTreeSet<InstanceId> = BTreeSet::new();
        let mut flags = Vec::with_capacity(self.instances.len());
        for i in &self.instances {
            let whole = self.assembly(&i.assembly).is_some_and(|d| {
                let locals: BTreeSet<PartId> = d.fragment.ids().into_iter().collect();
                locals == i.members.keys().copied().collect::<BTreeSet<_>>()
            }) && i.members.values().all(|id| live.contains(id) && !used.contains(id))
                && i.members.values().collect::<BTreeSet<_>>().len() == i.members.len()
                && instance_ids.insert(i.id);
            if whole {
                used.extend(i.members.values().copied());
            }
            flags.push(whole);
        }
        let mut flags = flags.into_iter();
        self.instances.retain(|_| flags.next().unwrap_or(false));
        if let Some(top) = self.instances.iter().map(|i| i.id).max() {
            self.next_id = self.next_id.max(top + 1);
        }
        if self.stand_in.is_some_and(|id| self.part(id).is_none()) {
            self.stand_in = None;
        }
    }
}
