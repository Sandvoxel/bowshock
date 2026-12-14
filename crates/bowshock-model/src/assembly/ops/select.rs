use std::collections::{BTreeMap, BTreeSet};

use crate::assembly::fragment::{remap_formula, remap_internal, remap_radial};
use crate::assembly::{AssemblyError, Fragment, FragmentKind, Host};
use crate::geometry::{Part, RadialPart};
use crate::internal::InternalPart;
use crate::rocket::Rocket;
use crate::PartId;

/// What a selection resolved to.
pub(super) struct Selection {
    kind: FragmentKind,
    host: Option<PartId>,
    parts: Vec<PartId>,
    radials: Vec<PartId>,
    internals: Vec<PartId>,
    /// Every id in the canonical order: the fragment's local id of each is its index.
    order: Vec<PartId>,
}

impl Rocket {
    fn all_radials(&self) -> impl Iterator<Item = &RadialPart> {
        self.radials.iter().chain(self.pod_radials())
    }

    fn all_internals(&self) -> impl Iterator<Item = &InternalPart> {
        self.internals.iter().chain(self.pod_internals())
    }

    /// Resolves chosen part ids to the parts of one assembly (see [`group`](Self::group) for the rules).
    pub(super) fn select(&self, ids: &[PartId]) -> Result<Selection, AssemblyError> {
        self.select_with(ids, false)
    }

    /// Resolves chosen part ids into a selection; when `allow_members` is true, assembly members may be included.
    fn select_with(&self, ids: &[PartId], allow_members: bool) -> Result<Selection, AssemblyError> {
        if ids.is_empty() {
            return Err(AssemblyError::Empty);
        }
        let mut set: BTreeSet<PartId> = BTreeSet::new();
        for &id in ids {
            if self.kind_of(id).is_none() {
                return Err(AssemblyError::NoSuchPart(id));
            }
            set.insert(id);
        }
        // A part of a pod whose pod set is chosen too comes with the set.
        let covered: Vec<PartId> = set.iter().copied().filter(|&id| self.pod_of(id).is_some_and(|p| set.contains(&p.id))).collect();
        for id in covered {
            set.remove(&id);
        }
        let axial: Vec<PartId> = set.iter().copied().filter(|&id| self.part(id).is_some()).collect();
        let radial: Vec<PartId> = set.iter().copied().filter(|&id| self.radial(id).is_some()).collect();
        let internal: Vec<PartId> = set.iter().copied().filter(|&id| self.internal(id).is_some()).collect();

        let (kind, host, parts, radials, internals) = if let Some(&first) = axial.first() {
            let pod = self.pod_of(first).map(|p| p.id);
            if axial.iter().any(|&a| self.pod_of(a).map(|p| p.id) != pod) {
                return Err(AssemblyError::AcrossStacks);
            }
            let stack = self.stack_of(pod);
            let at: Vec<usize> = stack.iter().enumerate().filter(|(_, p)| set.contains(&p.id)).map(|(i, _)| i).collect();
            let (lo, hi) = (at[0], at[at.len() - 1]);
            if let Some(gap) = stack[lo..=hi].iter().find(|p| !set.contains(&p.id)) {
                return Err(AssemblyError::NotContiguous { gap: gap.id });
            }
            let parts: Vec<PartId> = stack[lo..=hi].iter().map(|p| p.id).collect();
            let held: BTreeSet<PartId> = parts.iter().copied().collect();
            for &id in radial.iter().chain(&internal) {
                if !self.parent_of(id).is_some_and(|p| held.contains(&p)) {
                    return Err(AssemblyError::NotCarried(id));
                }
            }
            let radials = self.all_radials().filter(|r| held.contains(&r.parent)).map(|r| r.id).collect();
            let internals = self.all_internals().filter(|i| held.contains(&i.parent)).map(|i| i.id).collect();
            (FragmentKind::Stack, None, parts, radials, internals)
        } else {
            if !radial.is_empty() && !internal.is_empty() {
                return Err(AssemblyError::MixedClasses);
            }
            let hosts: BTreeSet<PartId> = radial.iter().chain(&internal).filter_map(|&id| self.parent_of(id)).collect();
            let host = match (hosts.len(), hosts.first()) {
                (1, Some(&h)) => h,
                _ => return Err(AssemblyError::DifferentHosts),
            };
            let radials: Vec<PartId> = self.all_radials().filter(|r| set.contains(&r.id)).map(|r| r.id).collect();
            let internals: Vec<PartId> = self.all_internals().filter(|i| set.contains(&i.id)).map(|i| i.id).collect();
            let kind = if internals.is_empty() { FragmentKind::Surface } else { FragmentKind::Internal };
            (kind, Some(host), Vec::new(), radials, internals)
        };

        let mut order = parts.clone();
        order.extend(&radials);
        order.extend(&internals);
        for &r in &radials {
            order.extend(self.radial(r).and_then(|r| r.kind.pod_body()).into_iter().flat_map(|b| b.ids()));
        }
        if !allow_members {
            for &id in &order {
                if let Some(i) = self.instance_of(id) {
                    return Err(AssemblyError::AlreadyMember { part: id, instance: i.id });
                }
            }
        }
        Ok(Selection { kind, host, parts, radials, internals, order })
    }

    /// The fragment of a selection, ids renumbered from 0 in the canonical order, with the map from local ids to the real ones.
    pub(super) fn build_fragment(&self, sel: &Selection) -> (Fragment, BTreeMap<PartId, PartId>) {
        let to_local: BTreeMap<PartId, PartId> = sel.order.iter().enumerate().map(|(i, &real)| (real, i as PartId)).collect();
        let f = |x: PartId| to_local.get(&x).copied().unwrap_or(Fragment::HOST);
        let parts = sel.parts.iter().filter_map(|&id| self.part(id)).map(|p| Part { id: f(p.id), ..p.clone() }).collect();
        let radials = sel
            .radials
            .iter()
            .filter_map(|&id| self.radial(id))
            .map(|r| {
                let mut r = r.clone();
                remap_radial(&mut r, &f);
                r
            })
            .collect();
        let internals = sel
            .internals
            .iter()
            .filter_map(|&id| self.internal(id))
            .map(|i| {
                let mut i = i.clone();
                remap_internal(&mut i, &f);
                i
            })
            .collect();
        let mut fragment = Fragment { parts, radials, internals, formulas: Vec::new(), next_id: sel.order.len() as PartId, host: None };
        debug_assert_eq!(fragment.kind(), sel.kind);
        if let Some(host) = sel.host.and_then(|h| self.part(h)) {
            let mid = fragment.origin() + fragment.extent() / 2.0;
            fragment.host = Some(Host { outer_diameter: 2.0 * host.kind.radius_at(mid), thickness: host.thickness, length: host.kind.length() });
        }
        let real: BTreeSet<PartId> = sel.order.iter().copied().collect();
        fragment.formulas = self
            .formulas
            .iter()
            .filter(|fm| real.contains(&fm.target.part) && fm.expr.refs().iter().all(|r| real.contains(&r.part)))
            .map(|fm| remap_formula(fm, &f))
            .collect();
        let members = sel.order.iter().enumerate().map(|(i, &real)| (i as PartId, real)).collect();
        (fragment, members)
    }

    /// Extracts a standalone [`Fragment`] from `ids` (an axial run with its radials and internals, a radial set on one host, or
    /// internals in one host), without grouping or mutating the rocket. Assembly members may be extracted as ordinary parts.
    pub fn extract_fragment(&self, ids: &[PartId]) -> Result<Fragment, AssemblyError> {
        let sel = self.select_with(ids, true)?;
        let (fragment, _) = self.build_fragment(&sel);
        fragment.check()?;
        Ok(fragment)
    }
}
