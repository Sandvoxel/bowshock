//! [`Rocket`] operations on the copies of a radial group: per-copy dimensions and overrides, detach, split and rejoin.

use super::{instance_letter, FieldOverride, InstanceParams, RadialField};
use crate::geometry::{RadialKind, RadialPart, MAX_COUNT};
use crate::handles::{Dim, DimEdit};
use crate::rocket::{RadialError, Rocket};
use crate::PartId;

/// Whose settings win when a free part rejoins a group; the part's geometry, cant, position, material, finish, section and CG go with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Winner {
    /// The group keeps its settings (and its overrides); the part's own are dropped.
    Group,
    /// The group takes the part's settings (its overrides go).
    Part,
}

/// The name a copy takes when it leaves its group: `Fin B`, `Launch lug C`, or the group's own name with the letter.
fn free_name(group: &RadialPart, index: usize) -> String {
    let base = match (&group.name, &group.kind) {
        (Some(name), _) => name.clone(),
        (None, kind) if kind.is_fin() => "Fin".to_string(),
        (None, kind) => kind.name().to_string(),
    };
    format!("{base} {}", instance_letter(group.copy_index(index)))
}

/// Whether a part may join a group: fins with fins, lugs with lugs, buttons with buttons.
fn same_family(a: &RadialKind, b: &RadialKind) -> bool {
    !a.is_pod() && !b.is_pod() && (std::mem::discriminant(a) == std::mem::discriminant(b) || (a.is_fin() && b.is_fin()))
}

impl Rocket {
    fn fresh_part_id(&mut self) -> PartId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// A free part made from copy `index` of `group`: one copy at that copy's own angle, with the copy's effective values.
    fn free_copy(&mut self, group: &RadialPart, index: usize) -> RadialPart {
        let count = f64::from(group.count.max(1));
        let own = group.effective(index);
        RadialPart {
            id: self.fresh_part_id(),
            kind: own.kind,
            cant: own.cant,
            angle: group.angles().get(index).copied().unwrap_or(group.angle),
            count: 1,
            name: Some(free_name(group, index)),
            mass_override: group.mass_override.map(|m| m / count),
            cd_override: group.cd_override.map(|c| c / count),
            cg_override: group.cg_override,
            overrides: Vec::new(),
            instance_angles: None,
            letters: Vec::new(),
            ..group.clone()
        }
    }

    /// The effective values of copy `index` of radial group `id`: the group's with the copy's overrides on top. `None` if `id` is not a
    /// radial part or `index` is past its last copy.
    pub fn effective_params(&self, id: PartId, index: usize) -> Option<InstanceParams> {
        let radial = self.radial(id)?;
        (index < usize::from(radial.count.max(1))).then(|| radial.effective(index))
    }

    /// The effective value of `dim` for copy `index` of part `id`: the copy's override if it has one, else [`Rocket::dim`]; `None` if the part has
    /// no such dimension. Only a radial group's copies differ, and never in position or angle.
    pub fn instance_dim(&self, id: PartId, index: usize, dim: Dim) -> Option<f64> {
        let group = self.dim(id, dim)?;
        let own = self.radial(id).zip(RadialField::of_dim(dim)).and_then(|(radial, field)| radial.override_of(index, field));
        Some(own.unwrap_or(group))
    }

    /// Sets `dim` for copy `index` of radial group `id`: if the copy has unlinked that field its own value is set (limited as
    /// [`Rocket::set_dim`] limits it), otherwise the group's value is. `None` if the part has no such dimension.
    pub fn set_instance_dim(&mut self, id: PartId, index: usize, dim: Dim, value: f64) -> Option<DimEdit> {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_instance_dim(id, index, dim, value)).flatten();
        }
        let field = RadialField::of_dim(dim).filter(|f| self.radial(id).is_some_and(|r| r.is_overridden(index, *f)));
        let Some(field) = field else {
            return self.set_dim(id, dim, value);
        };
        let (applied, limited) = self.clamp_dim(id, dim, value)?;
        let radial = self.radials.iter_mut().find(|r| r.id == id)?;
        if let Some(o) = radial.overrides.iter_mut().find(|o| usize::from(o.index) == index && o.field == field) {
            o.value = applied;
        }
        Some(DimEdit { applied, limited })
    }

    /// Runs `edit` on radial part `id`, inside a pod too; `None` if there is no such radial part.
    pub(crate) fn edit_radial<R>(&mut self, id: PartId, edit: impl FnOnce(&mut RadialPart) -> R) -> Option<R> {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.edit_radial(id, edit)).flatten();
        }
        self.radials.iter_mut().find(|r| r.id == id).map(edit)
    }

    /// *Unlink for this fin*: copy `index` of group `id` gets its own value of `field`, starting at the group's. Returns whether it was applied (the
    /// group has two or more copies, `index` is one of them, and the field applies to the kind and is not already unlinked).
    pub fn unlink_field(&mut self, id: PartId, index: usize, field: RadialField) -> bool {
        self.edit_radial(id, |radial| {
            let Some(value) = radial.group_value(field) else {
                return false;
            };
            if radial.count < 2 || index >= usize::from(radial.count) || radial.is_overridden(index, field) {
                return false;
            }
            radial.overrides.push(FieldOverride { index: index as u8, field, value });
            radial.prune_overrides();
            true
        })
        .unwrap_or(false)
    }

    /// *Relink field*: copy `index` follows the group's value of `field` again. Returns whether it had been unlinked.
    pub fn relink_field(&mut self, id: PartId, index: usize, field: RadialField) -> bool {
        self.drop_overrides(id, |o| usize::from(o.index) == index && o.field == field)
    }

    /// Relinks every field copy `index` of radial group `id` had unlinked. Returns whether it had any.
    pub fn relink_copy(&mut self, id: PartId, index: usize) -> bool {
        self.drop_overrides(id, |o| usize::from(o.index) == index)
    }

    /// Removes the overrides of group `id` that `gone` selects. Returns whether any went.
    fn drop_overrides(&mut self, id: PartId, gone: impl Fn(&FieldOverride) -> bool) -> bool {
        self.edit_radial(id, |radial| {
            let before = radial.overrides.len();
            radial.overrides.retain(|o| !gone(o));
            radial.overrides.len() != before
        })
        .unwrap_or(false)
    }

    /// Gives radial part `id` the per-copy `overrides` (those that do not fit its count or kind are dropped), as when a part is
    /// duplicated. Returns whether `id` is a radial part.
    pub fn set_overrides(&mut self, id: PartId, overrides: Vec<FieldOverride>) -> bool {
        self.edit_radial(id, |radial| {
            radial.overrides = overrides;
            radial.prune_overrides();
        })
        .is_some()
    }

    /// Detaches copy `index` of group `id` as a free part keeping its effective values, own angle and letter name (`Fin B`); the rest stay linked
    /// with their angles, letters and overrides. Returns the new id; [`RadialError::NoSuchRadial`] if `id` is no group, `index` is bad or it has one copy.
    pub fn detach_radial(&mut self, id: PartId, index: usize) -> Result<PartId, RadialError> {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.detach_radial(id, index)).ok_or(RadialError::NoSuchRadial)?;
        }
        // The copies of a pod share one body of parts with ids; they cannot leave the group.
        if self.is_pod(id) {
            return Err(RadialError::NoSuchRadial);
        }
        let group = self.radial(id).ok_or(RadialError::NoSuchRadial)?.clone();
        if group.count < 2 || index >= usize::from(group.count) {
            return Err(RadialError::NoSuchRadial);
        }
        self.release_touching(&[id]);
        let free = self.free_copy(&group, index);
        let free_id = free.id;
        let angles = group.angles();
        let count = f64::from(group.count);
        let first_left = if index == 0 { 1 } else { 0 };
        let position = self.radials.iter().position(|r| r.id == id).ok_or(RadialError::NoSuchRadial)?;
        let rest = &mut self.radials[position];
        rest.count -= 1;
        let left: Vec<f64> = angles.iter().enumerate().filter(|(i, _)| *i != index).map(|(_, a)| *a).collect();
        rest.set_angles(left);
        debug_assert_eq!(rest.angle, angles[first_left]);
        rest.mass_override = group.mass_override.map(|m| m * (count - 1.0) / count);
        rest.cd_override = group.cd_override.map(|c| c * (count - 1.0) / count);
        // The copies keep the letters they had: a group that lost `A` reads `B, C`.
        let mut letters: Vec<u8> = (0..usize::from(group.count)).map(|i| group.copy_index(i) as u8).collect();
        letters.remove(index);
        rest.letters = letters;
        // The overrides' copy indices follow the copies' places in the group, so the ones after the one that left move up.
        rest.overrides.retain(|o| usize::from(o.index) != index);
        for o in rest.overrides.iter_mut().filter(|o| usize::from(o.index) > index) {
            o.index -= 1;
        }
        self.radials.insert(position + 1, free);
        Ok(free_id)
    }

    /// Splits group `id` into one free part per copy, each keeping its effective values and angle; `id` stays with copy A, the others are new
    /// (`Fin B`, ...). Returns every id in copy order (`[id]` for one copy); [`RadialError::NoSuchRadial`] if `id` is not a radial group.
    pub fn split_all_radial(&mut self, id: PartId) -> Result<Vec<PartId>, RadialError> {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.split_all_radial(id)).ok_or(RadialError::NoSuchRadial)?;
        }
        if self.is_pod(id) {
            return Err(RadialError::NoSuchRadial);
        }
        let group = self.radial(id).ok_or(RadialError::NoSuchRadial)?.clone();
        if group.count < 2 {
            return Ok(vec![id]);
        }
        self.release_touching(&[id]);
        let position = self.radials.iter().position(|r| r.id == id).ok_or(RadialError::NoSuchRadial)?;
        let mut ids = vec![id];
        let mut copies = Vec::new();
        for index in 1..usize::from(group.count) {
            let free = self.free_copy(&group, index);
            ids.push(free.id);
            copies.push(free);
        }
        let count = f64::from(group.count);
        let own = group.effective(0);
        let first = &mut self.radials[position];
        first.count = 1;
        first.kind = own.kind;
        first.cant = own.cant;
        first.overrides.clear();
        first.angle = group.angles()[0];
        first.instance_angles = None;
        first.letters.clear();
        first.name = Some(free_name(&group, 0));
        first.mass_override = group.mass_override.map(|m| m / count);
        first.cd_override = group.cd_override.map(|c| c / count);
        for (offset, copy) in copies.into_iter().enumerate() {
            self.radials.insert(position + 1 + offset, copy);
        }
        Ok(ids)
    }

    /// Whether radial part `id` is a fin of a single copy (a free fin, whether detached from a group or placed alone).
    pub fn is_free_fin(&self, id: PartId) -> bool {
        self.radial(id).is_some_and(|r| r.count == 1 && r.kind.is_fin())
    }

    /// Whether free part `part` (a single copy) may rejoin radial `group`: both exist and are different, the part is one copy,
    /// they are the same family (fin with fin, lug with lug, button with button) and the group has room for another copy.
    pub fn can_rejoin(&self, part: PartId, group: PartId) -> bool {
        match (self.radial(part), self.radial(group)) {
            (Some(p), Some(g)) => {
                part != group && p.count == 1 && same_family(&p.kind, &g.kind) && g.count < MAX_COUNT && self.pod_index(part) == self.pod_index(group)
            }
            _ => false,
        }
    }

    /// The radial parts a free part could rejoin, groups of two or more first.
    pub fn rejoin_candidates(&self, part: PartId) -> Vec<PartId> {
        let mut ids: Vec<PartId> = self.ids().into_iter().filter(|g| self.radial(*g).is_some() && self.can_rejoin(part, *g)).collect();
        ids.sort_by_key(|g| std::cmp::Reverse(self.radial(*g).map_or(1, |r| r.count)));
        ids
    }

    /// Rejoins free part `part` to radial group `group`, which gains a copy re-spaced evenly; the winner's settings are kept (see [`Winner`]). Returns the new
    /// count; [`RadialError::NoSuchRadial`] if the ids are not radial parts of one family or the part has several copies, [`RadialError::BadCount`] if full.
    pub fn rejoin_radial(&mut self, part: PartId, group: PartId, winner: Winner) -> Result<u8, RadialError> {
        if self.pod_index(part).is_some() || self.pod_index(group).is_some() {
            if self.pod_index(part) != self.pod_index(group) {
                return Err(RadialError::NoSuchRadial);
            }
            return self.in_pod(part, |s| s.rejoin_radial(part, group, winner)).ok_or(RadialError::NoSuchRadial)?;
        }
        let (p, g) = (self.radial(part).ok_or(RadialError::NoSuchRadial)?.clone(), self.radial(group).ok_or(RadialError::NoSuchRadial)?.clone());
        if part == group || p.count != 1 || !same_family(&p.kind, &g.kind) {
            return Err(RadialError::NoSuchRadial);
        }
        if g.count >= MAX_COUNT {
            return Err(RadialError::BadCount);
        }
        self.release_touching(&[part, group]);
        let count = g.count + 1;
        let (per_copy, per_copy_cd) = match winner {
            Winner::Group => (g.mass_override.map(|m| m / f64::from(g.count)), g.cd_override.map(|c| c / f64::from(g.count))),
            Winner::Part => (p.mass_override, p.cd_override),
        };
        let moved = match winner {
            Winner::Part => Some(self.clamp_offset(p.parent, p.offset, &p.kind).unwrap_or(0.0)),
            Winner::Group => None,
        };
        let target = self.radials.iter_mut().find(|r| r.id == group).ok_or(RadialError::NoSuchRadial)?;
        if target.instance_angles.is_some() {
            let mut list = target.angles();
            list.push(p.angles()[0]);
            target.set_angles(list);
        }
        target.count = count;
        target.letters.clear();
        target.mass_override = per_copy.map(|m| m * f64::from(count));
        target.cd_override = per_copy_cd.map(|c| c * f64::from(count));
        if winner == Winner::Part {
            let own = p.effective(0);
            target.kind = own.kind;
            target.cant = own.cant;
            target.parent = p.parent;
            target.offset = moved.unwrap_or(p.offset);
            target.material = p.material;
            target.finish = p.finish;
            target.cross_section = p.cross_section;
            target.cg_override = p.cg_override;
            target.overrides.clear();
        }
        self.radials.retain(|r| r.id != part);
        Ok(count)
    }
}
