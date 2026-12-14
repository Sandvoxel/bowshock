//! Radial parts of a [`Rocket`]: placing, moving, resizing and removing fins, lugs and pods on axial parts.

use super::{RadialError, Rocket};
use crate::geometry::{RadialKind, RadialPart, MAX_COUNT};
use crate::PartId;

impl Rocket {
    /// Radial parts, in the order they were placed.
    pub fn radials(&self) -> &[RadialPart] {
        &self.radials
    }

    /// The radial part with `id`.
    pub fn radial(&self, id: PartId) -> Option<&RadialPart> {
        self.radials.iter().find(|r| r.id == id).or_else(|| self.pod_radials().find(|r| r.id == id))
    }

    /// The angle the rocket's rail buttons and lugs stand at (the first one's), so another lines up with them; `None` without any.
    pub fn rail_angle(&self) -> Option<f64> {
        self.radials.iter().find(|r| r.kind.is_rail_guide()).and_then(|r| r.angles().first().copied())
    }

    /// `angle` for a radial part of `kind`: a rail button or lug takes the angle of the ones already on the rocket, in line with them.
    pub fn rail_snapped(&self, kind: &RadialKind, angle: f64) -> f64 {
        if kind.is_rail_guide() {
            self.rail_angle().unwrap_or(angle)
        } else {
            angle
        }
    }

    /// Where a radial part of `kind` may start on `parent`: `offset` limited so enough of it
    /// ([`min_attached`](RadialKind::min_attached)) lies on the parent, so a fin may trail past the aft end.
    pub fn clamp_offset(&self, parent: PartId, offset: f64, kind: &RadialKind) -> Option<f64> {
        let length = self.part(parent)?.kind.length();
        Some(offset.clamp(0.0, (length - kind.min_attached().min(length)).max(0.0)))
    }

    /// Radius of the outer surface of axial part `parent` at `offset` from its fore face (interpolating the profile).
    pub fn surface_radius(&self, parent: PartId, offset: f64) -> Option<f64> {
        let profile = self.part(parent)?.kind.profile();
        let z = offset.clamp(0.0, profile.last()?.0);
        profile.windows(2).find(|w| z <= w[1].0).map(|w| {
            let t = if w[1].0 > w[0].0 { (z - w[0].0) / (w[1].0 - w[0].0) } else { 0.0 };
            w[0].1 + (w[1].1 - w[0].1) * t
        })
    }

    /// Inner diameter of the shell of axial part `parent` at `offset` from its fore face: the outer diameter there less twice
    /// the wall thickness (what auto-sized internal parts follow), never negative.
    pub fn inner_diameter_at(&self, parent: PartId, offset: f64) -> Option<f64> {
        Some(self.part(parent)?.inner_diameter_at(offset))
    }

    /// Station of the fore edge of a radial part.
    pub fn radial_station(&self, radial: &RadialPart) -> Option<f64> {
        if let Some(index) = self.index_of(radial.parent) {
            return Some(self.stations()[index] + radial.offset);
        }
        // On a part of a pod: its station within the pod, on the pod's.
        let (z0, sub) = self.scratch_of(radial.id)?;
        Some(z0 + sub.radial_station(radial)?)
    }

    /// Surface radius a radial part stands on: the smallest over its footprint, so it meets the surface along its whole
    /// length on a slope.
    pub fn radial_base_radius(&self, radial: &RadialPart) -> Option<f64> {
        let (a, b) = (self.surface_radius(radial.parent, radial.offset)?, self.surface_radius(radial.parent, radial.offset + radial.kind.extent())?);
        Some(a.min(b))
    }

    fn check_radial(&self, parent: PartId, count: u8) -> Result<(), RadialError> {
        if self.part(parent).is_none() {
            return Err(RadialError::NoSuchParent);
        }
        if count == 0 || count > MAX_COUNT {
            return Err(RadialError::BadCount);
        }
        Ok(())
    }

    /// Places `count` copies of a radial part on axial part `parent`, the first at `angle`, at [`clamp_offset`](Self::clamp_offset).
    /// The group gets the default material of its kind ([`RadialPart::new`]).
    pub fn attach_radial(&mut self, parent: PartId, offset: f64, angle: f64, count: u8, mut kind: RadialKind) -> Result<PartId, RadialError> {
        if self.pod_index(parent).is_some() {
            // A part of a pod: the pod holds it. (Pods do not nest.)
            if kind.is_pod() {
                return Err(RadialError::NoSuchParent);
            }
            return self.in_pod(parent, |s| s.attach_radial(parent, offset, angle, count, kind)).ok_or(RadialError::NoSuchParent)?;
        }
        self.check_radial(parent, count)?;
        let offset = self.clamp_offset(parent, offset, &kind).ok_or(RadialError::NoSuchParent)?;
        let id = self.fresh_id();
        if let RadialKind::Pod { body, .. } = &mut kind {
            // The pod's parts get ids of this rocket.
            self.next_id = body.reid(self.next_id);
        }
        let kind = kind.limited_at(offset);
        self.radials.push(RadialPart::new(id, kind, parent, offset, angle.rem_euclid(std::f64::consts::TAU), count));
        Ok(id)
    }

    /// Moves radial part `id` onto `parent` at `offset` and `angle`.
    pub fn move_radial(&mut self, id: PartId, parent: PartId, offset: f64, angle: f64) -> Result<(), RadialError> {
        if self.pod_index(id).is_some() {
            // A part of a pod stays in its pod: it can move along the pod's parts only.
            if self.pod_index(parent) != self.pod_index(id) {
                return Err(RadialError::NoSuchParent);
            }
            return self.in_pod(id, |s| s.move_radial(id, parent, offset, angle)).ok_or(RadialError::NoSuchRadial)?;
        }
        if self.radial(id).is_some_and(|r| r.kind.is_pod()) && self.index_of(parent).is_none() {
            return Err(RadialError::NoSuchParent);
        }
        let existing = self.radial(id).ok_or(RadialError::NoSuchRadial)?;
        let count = existing.count;
        self.check_radial(parent, count)?;
        let offset = self.clamp_offset(parent, offset, &existing.kind).ok_or(RadialError::NoSuchParent)?;
        let radial = self.radials.iter_mut().find(|r| r.id == id).ok_or(RadialError::NoSuchRadial)?;
        let tau = std::f64::consts::TAU;
        let delta = angle - radial.angles().first().copied().unwrap_or(radial.angle);
        if let Some(list) = radial.instance_angles.as_mut() {
            list.iter_mut().for_each(|a| *a = (*a + delta).rem_euclid(tau));
        }
        (radial.parent, radial.offset, radial.angle) = (parent, offset, angle.rem_euclid(tau));
        radial.kind = radial.kind.limited_at(offset);
        Ok(())
    }

    /// Replaces the geometry and copy count of radial part `id`, which keeps its kind (a fin may change planform). The offset and
    /// forward sweep are limited ([`RadialKind::limited_at`]); a freeform fin needs three points. Returns whether it was applied.
    pub fn set_radial(&mut self, id: PartId, kind: RadialKind, count: u8) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_radial(id, kind, count)).unwrap_or(false);
        }
        let Some(radial) = self.radial(id) else {
            return false;
        };
        let same_family = std::mem::discriminant(&radial.kind) == std::mem::discriminant(&kind) || (radial.kind.is_fin() && kind.is_fin());
        let degenerate = matches!(&kind, RadialKind::FreeformFin { points, .. } if points.len() < 3);
        if !same_family || degenerate || count == 0 || count > MAX_COUNT {
            return false;
        }
        let offset = self.clamp_offset(radial.parent, radial.offset, &kind).unwrap_or(0.0);
        if let Some(radial) = self.radials.iter_mut().find(|r| r.id == id) {
            // Re-spacing a group (a new count) loses the overrides of its copies; a new planform loses the fields it lacks.
            if radial.count != count {
                radial.overrides.clear();
                radial.instance_angles = None;
                radial.letters.clear();
            }
            (radial.kind, radial.count, radial.offset) = (kind.limited_at(offset), count, offset);
            radial.prune_overrides();
        }
        true
    }

    /// Removes radial part `id`, returning it. An instance of an assembly it is a member of is detached first.
    pub fn remove_radial(&mut self, id: PartId) -> Option<RadialPart> {
        let doomed = self.carried_ids(id);
        self.release_touching(&doomed);
        self.drop_sourcing(&doomed);
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.remove_radial(id)).flatten();
        }
        let i = self.radials.iter().position(|r| r.id == id)?;
        Some(self.radials.remove(i))
    }

    /// Puts a removed radial part back as it was, if its parent is still there (its offset is limited to the parent). Overrides
    /// that no longer fit its count or kind are dropped.
    pub fn restore_radial(&mut self, mut radial: RadialPart) -> Result<(), RadialError> {
        if self.pod_index(radial.parent).is_some() {
            if radial.kind.is_pod() {
                return Err(RadialError::NoSuchParent);
            }
            let (parent, id) = (radial.parent, radial.id);
            let restored = self.in_pod(parent, |s| s.restore_radial(radial)).ok_or(RadialError::NoSuchParent)?;
            self.adopt_copy(id);
            return restored;
        }
        if radial.kind.is_pod() && self.index_of(radial.parent).is_none() {
            return Err(RadialError::NoSuchParent);
        }
        if let Some(body) = radial.kind.pod_body() {
            if body.ids().any(|id| self.part(id).is_some() || self.radial(id).is_some() || self.internal(id).is_some()) {
                return Err(RadialError::NoSuchRadial);
            }
            self.next_id = self.next_id.max(body.ids().max().map_or(0, |m| m + 1));
        }
        self.check_radial(radial.parent, radial.count)?;
        if self.radial(radial.id).is_some() {
            return Err(RadialError::NoSuchRadial);
        }
        radial.offset = self.clamp_offset(radial.parent, radial.offset, &radial.kind).ok_or(RadialError::NoSuchParent)?;
        radial.kind = radial.kind.limited_at(radial.offset);
        radial.prune_overrides();
        self.next_id = self.next_id.max(radial.id + 1);
        self.adopt_radial_copy(&radial);
        self.radials.push(radial);
        Ok(())
    }

    /// Takes every radial part off axial part `parent` (to carry them while it is moved) and returns them.
    pub fn take_radials(&mut self, parent: PartId) -> Vec<RadialPart> {
        if self.pod_index(parent).is_some() {
            return self.in_pod(parent, |s| s.take_radials(parent)).unwrap_or_default();
        }
        let (taken, kept) = std::mem::take(&mut self.radials).into_iter().partition(|r| r.parent == parent);
        self.radials = kept;
        taken
    }

    /// Puts radial parts taken with [`take_radials`](Self::take_radials) back on their parent.
    pub fn restore_radials(&mut self, radials: Vec<RadialPart>) {
        for radial in radials {
            let _ = self.restore_radial(radial);
        }
    }

    /// Limits the offsets of radial parts on `parent` to its (new) length.
    pub(crate) fn clamp_radials(&mut self, parent: PartId) {
        for i in 0..self.radials.len() {
            if self.radials[i].parent == parent {
                let r = &self.radials[i];
                if let Some(offset) = self.clamp_offset(parent, r.offset, &r.kind) {
                    self.radials[i].offset = offset;
                    self.radials[i].kind = self.radials[i].kind.limited_at(offset);
                }
            }
        }
    }
}
