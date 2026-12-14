use std::collections::BTreeSet;

use super::Placement;
use crate::assembly::{AssemblyDef, AssemblyError, AssemblyId, AssemblyInstance, Fragment, FragmentKind, InstanceId};
use crate::geometry::{Part, PartKind, RadialPart};
use crate::internal::InternalPart;
use crate::rocket::Rocket;
use crate::PartId;

impl Rocket {
    /// The assembly definitions of the document: those with instances and those on the shelf.
    pub fn assemblies(&self) -> &[AssemblyDef] {
        &self.assemblies
    }

    /// The definition with `identity`.
    pub fn assembly(&self, identity: &AssemblyId) -> Option<&AssemblyDef> {
        self.assemblies.iter().find(|d| &d.identity == identity)
    }

    /// Every instance, in the order they were made.
    pub fn instances(&self) -> &[AssemblyInstance] {
        &self.instances
    }

    /// The instance with `id`.
    pub fn instance(&self, id: InstanceId) -> Option<&AssemblyInstance> {
        self.instances.iter().find(|i| i.id == id)
    }

    /// The instances of one definition.
    pub fn instances_of<'a>(&'a self, identity: &'a AssemblyId) -> impl Iterator<Item = &'a AssemblyInstance> + 'a {
        self.instances.iter().filter(move |i| &i.assembly == identity)
    }

    /// The instance part `part` is a member of (any member, including the parts inside a member pod).
    pub fn instance_of(&self, part: PartId) -> Option<&AssemblyInstance> {
        self.instances.iter().find(|i| i.members.values().any(|&m| m == part))
    }

    pub(super) fn require_assembly(&self, identity: &AssemblyId) -> Result<&AssemblyDef, AssemblyError> {
        self.assembly(identity).ok_or_else(|| AssemblyError::NoSuchAssembly(identity.clone()))
    }

    pub(super) fn require_instance(&self, id: InstanceId) -> Result<&AssemblyInstance, AssemblyError> {
        self.instance(id).ok_or(AssemblyError::NoSuchInstance(id))
    }

    pub(super) fn require_host(&self, host: PartId) -> Result<&Part, AssemblyError> {
        self.part(host).ok_or(AssemblyError::NoSuchHost(host))
    }

    /// Whether `part` is a member of an instance. A member is edited by editing its definition ([`AssemblyDef::to_rocket`]), so
    /// a UI refuses direct edits of members and asks this first; the setters themselves do not check.
    pub fn is_member(&self, part: PartId) -> bool {
        self.instance_of(part).is_some()
    }

    /// The ids of the parts that make up `instance`, in the order of the definition's local ids (those that exist).
    pub fn members(&self, instance: InstanceId) -> Vec<PartId> {
        self.instance(instance).map_or_else(Vec::new, |i| i.members.values().copied().filter(|&id| self.kind_of(id).is_some()).collect())
    }

    /// Whether node `index` of the core stack lies between two members of one instance: nothing is inserted inside an instance.
    pub fn inside_instance(&self, index: usize) -> bool {
        let (Some(before), Some(after)) = (index.checked_sub(1).and_then(|i| self.parts.get(i)), self.parts.get(index)) else { return false };
        self.instance_of(before.id).is_some_and(|a| self.instance_of(after.id).is_some_and(|b| a.id == b.id))
    }

    /// The stand-in host tube of a document made by [`AssemblyDef::to_rocket`] for an internal or surface assembly.
    pub fn stand_in(&self) -> Option<PartId> {
        self.stand_in
    }

    /// Marks axial part `id` as the stand-in host of a scratch document, so [`AssemblyDef::from_rocket`] reads it as the [`Host`](crate::Host) of an
    /// internal or surface assembly.
    pub fn set_stand_in(&mut self, id: Option<PartId>) {
        self.stand_in = id;
    }

    /// Where `instance` is now, in the terms [`move_instance`](Self::move_instance) takes. `None` for an unknown instance or one
    /// with no member left.
    pub fn placement(&self, instance: InstanceId) -> Option<Placement> {
        let inst = self.instance(instance)?;
        self.placement_of(inst, &self.assembly(&inst.assembly)?.fragment)
    }

    pub(super) fn placement_of(&self, inst: &AssemblyInstance, frag: &Fragment) -> Option<Placement> {
        let real = |local: PartId| inst.members.get(&local).copied();
        match frag.kind() {
            FragmentKind::Stack => {
                let members: BTreeSet<PartId> = inst.members.values().copied().collect();
                let first = frag.parts.iter().filter_map(|p| real(p.id)).find(|&id| self.part(id).is_some())?;
                let pod = self.pod_of(first).map(|p| p.id);
                let index = self.stack_of(pod).iter().position(|p| members.contains(&p.id))?;
                Some(Placement::Stack { pod, index })
            }
            FragmentKind::Internal => {
                let held: Vec<&InternalPart> = frag.internals.iter().filter_map(|i| self.internal(real(i.id)?)).collect();
                let offset = held.iter().map(|i| i.offset).fold(f64::INFINITY, f64::min);
                Some(Placement::Internal { host: held.first()?.parent, offset })
            }
            FragmentKind::Surface => {
                let held: Vec<&RadialPart> = frag.radials.iter().filter_map(|r| self.radial(real(r.id)?)).collect();
                let offset = held.iter().map(|r| r.offset).fold(f64::INFINITY, f64::min);
                let first = held.first()?;
                Some(Placement::Surface { host: first.parent, offset, angle: first.angle })
            }
        }
    }

    /// The stack indices of `pod` (`None`: the rocket's) where stack assembly `identity` may go, each with its station from the stack's fore face
    /// ([`Rocket::pod_frame`] for a pod); `except` leaves that instance's parts out, as when moving it. Empty for other kinds.
    pub fn assembly_nodes(&self, identity: &AssemblyId, pod: Option<PartId>, except: Option<InstanceId>) -> Vec<(usize, f64)> {
        let Some(def) = self.assembly(identity).filter(|d| d.kind() == FragmentKind::Stack) else {
            return Vec::new();
        };
        let skip: BTreeSet<PartId> = except.and_then(|i| self.instance(i)).map(|i| i.members.values().copied().collect()).unwrap_or_default();
        let stack: Vec<&Part> = self.stack_of(pod).iter().filter(|p| !skip.contains(&p.id)).collect();
        let has_nose = stack.first().is_some_and(|p| matches!(p.kind, PartKind::NoseCone { .. }));
        let brings_nose = def.fragment.parts.first().is_some_and(|p| matches!(p.kind, PartKind::NoseCone { .. }));
        let mut out = Vec::new();
        let mut z = 0.0;
        for i in 0..=stack.len() {
            let ok = if brings_nose { i == 0 && !has_nose } else { !(i == 0 && has_nose) };
            if ok {
                out.push((i, z));
            }
            if let Some(p) = stack.get(i) {
                z += p.kind.length();
            }
        }
        out
    }

    /// The airframe stack of the core (`None`) or of pod set `pod`.
    pub(crate) fn stack_of(&self, pod: Option<PartId>) -> &[Part] {
        match pod {
            None => &self.parts,
            Some(p) => self.radial(p).and_then(|r| r.kind.pod_body()).map_or(&[] as &[Part], |b| &b.parts[..]),
        }
    }
}
