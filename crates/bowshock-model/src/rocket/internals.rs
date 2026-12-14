//! Internal parts of a [`Rocket`]: placing, moving and sizing components inside axial parts.

use super::{InternalError, Resolved, Rocket};
use crate::bulkhead::Hole;
use crate::internal::{InternalKind, InternalPart, AUTO_FILL};
use crate::{MotorCluster, PartId};

impl Rocket {
    /// Internal parts, in the order they were placed.
    pub fn internals(&self) -> &[InternalPart] {
        &self.internals
    }

    /// The internal part with `id`.
    pub fn internal(&self, id: PartId) -> Option<&InternalPart> {
        self.internals.iter().find(|p| p.id == id).or_else(|| self.pod_internals().find(|p| p.id == id))
    }

    /// The internal parts inside axial part `parent`.
    pub fn internals_of(&self, parent: PartId) -> impl Iterator<Item = &InternalPart> {
        self.internals.iter().chain(self.pod_internals()).filter(move |p| p.parent == parent)
    }

    /// Where an internal part `extent` long may start in `parent`: `offset` limited so it lies wholly within the parent's
    /// length (the drag stops at the tube's walls). `None` if `parent` is not an axial part.
    pub fn clamp_internal_offset(&self, parent: PartId, offset: f64, extent: f64) -> Option<f64> {
        let length = self.part(parent)?.kind.length();
        Some(offset.clamp(0.0, (length - extent).max(0.0)))
    }

    /// The range of fore-edge offsets a part of `kind` may take in `parent`: `[0, length - extent]`, or for a part that
    /// [may overhang](InternalKind::may_overhang) one that keeps a tenth of it (or all of `parent`, if shorter) inside.
    pub fn internal_offset_range(&self, parent: PartId, kind: &InternalKind) -> Option<(f64, f64)> {
        let (extent, length) = (kind.extent(), self.part(parent)?.kind.length());
        if !kind.may_overhang() {
            return Some((0.0, (length - extent).max(0.0)));
        }
        let keep = (0.1 * extent).min(length);
        Some((keep - extent, length - keep))
    }

    /// Where an internal part of `kind` sits in `parent` when asked for `offset`: `offset` clamped to
    /// [`internal_offset_range`](Self::internal_offset_range).
    pub fn internal_offset(&self, parent: PartId, offset: f64, kind: &InternalKind) -> Option<f64> {
        let (lo, hi) = self.internal_offset_range(parent, kind)?;
        Some(offset.clamp(lo, hi))
    }

    /// Where a *new* internal part of `kind` goes in `parent` when dropped at `offset`: wholly within the parent, except a
    /// coupler, which straddles the nearer end of `parent` (half in, half out).
    pub fn new_internal_offset(&self, parent: PartId, offset: f64, kind: &InternalKind) -> Option<f64> {
        if !kind.is_coupler() {
            return self.clamp_internal_offset(parent, offset, kind.extent());
        }
        let (extent, length) = (kind.extent(), self.part(parent)?.kind.length());
        Some(if offset + extent / 2.0 < length / 2.0 { -extent / 2.0 } else { length - extent / 2.0 })
    }

    /// Places a new internal part in axial part `parent`, its fore edge at [`new_internal_offset`](Self::new_internal_offset).
    /// It gets the default material of its kind ([`InternalPart::new`]).
    pub fn attach_internal(&mut self, parent: PartId, offset: f64, kind: InternalKind) -> Result<PartId, InternalError> {
        if self.pod_index(parent).is_some() {
            return self.in_pod(parent, |s| s.attach_internal(parent, offset, kind)).ok_or(InternalError::NoSuchParent)?;
        }
        let offset = self.new_internal_offset(parent, offset, &kind).ok_or(InternalError::NoSuchParent)?;
        let id = self.fresh_id();
        self.internals.push(InternalPart::new(id, kind, parent, offset));
        Ok(id)
    }

    /// Moves internal part `id` into `parent` at `offset` (limited to keep it within the parent).
    pub fn move_internal(&mut self, id: PartId, parent: PartId, offset: f64) -> Result<(), InternalError> {
        if self.pod_index(id).is_some() {
            if self.pod_index(parent) != self.pod_index(id) {
                return Err(InternalError::NoSuchParent);
            }
            return self.in_pod(id, |s| s.move_internal(id, parent, offset)).ok_or(InternalError::NoSuchInternal)?;
        }
        if self.pod_index(parent).is_some() {
            return Err(InternalError::NoSuchParent);
        }
        let kind = self.internal(id).ok_or(InternalError::NoSuchInternal)?.kind.clone();
        let offset = self.internal_offset(parent, offset, &kind).ok_or(InternalError::NoSuchParent)?;
        let part = self.internals.iter_mut().find(|p| p.id == id).ok_or(InternalError::NoSuchInternal)?;
        (part.parent, part.offset) = (parent, offset);
        Ok(())
    }

    /// Replaces the geometry of internal part `id`, which must stay the same kind of part; its offset is re-limited. Drops the
    /// motors configured for a motor mount turned into a plain tube. Returns whether it was applied.
    pub fn set_internal_kind(&mut self, id: PartId, kind: InternalKind) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_internal_kind(id, kind)).unwrap_or(false);
        }
        let Some(part) = self.internal(id) else {
            return false;
        };
        if std::mem::discriminant(&part.kind) != std::mem::discriminant(&kind) {
            return false;
        }
        // A coupler centred on its tube stays centred: a new length stretches both ends.
        let asked = match self.part(part.parent) {
            Some(tube) if kind.is_coupler() && self.coupler_centred(part.parent, part.offset, &part.kind) => (tube.kind.length() - kind.extent()) / 2.0,
            _ => part.offset,
        };
        let offset = self.internal_offset(part.parent, asked, &kind).unwrap_or(0.0);
        if let Some(part) = self.internals.iter_mut().find(|p| p.id == id) {
            (part.kind, part.offset) = (kind, offset);
        }
        self.prune_configs();
        true
    }

    /// The cluster inner tube `id` is one tube of; `None` for a lone tube or a part that is not an inner tube.
    pub fn cluster(&self, id: PartId) -> Option<MotorCluster> {
        self.internal(id).and_then(InternalPart::cluster_of)
    }

    /// Makes inner tube `id` one of a cluster of identical tubes (`None` or a count below two: a lone tube), with the cluster
    /// cleaned by [`MotorCluster::clean`](crate::MotorCluster::clean). Returns whether `id` is an inner tube.
    pub fn set_cluster(&mut self, id: PartId, cluster: Option<MotorCluster>) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_cluster(id, cluster)).unwrap_or(false);
        }
        let cluster = cluster.and_then(MotorCluster::clean);
        match self.internals.iter_mut().find(|p| p.id == id && matches!(p.kind, InternalKind::InnerTube { .. })) {
            Some(p) => {
                p.cluster = cluster;
                true
            }
            None => false,
        }
    }

    /// Whether a coupler of `kind` at `offset` in `parent` is centred on it (to a micrometre).
    pub fn coupler_centred(&self, parent: PartId, offset: f64, kind: &InternalKind) -> bool {
        kind.is_coupler() && self.part(parent).is_some_and(|tube| (offset + kind.extent() / 2.0 - tube.kind.length() / 2.0).abs() < 1e-6)
    }

    /// Fore-edge offsets where Shift snaps a coupler in `parent`: straddling the fore end, centred, straddling the aft end.
    pub fn coupler_snaps(&self, parent: PartId, kind: &InternalKind) -> Vec<f64> {
        let (Some(tube), InternalKind::Coupler { .. }) = (self.part(parent), kind) else { return Vec::new() };
        let (length, extent) = (tube.kind.length(), kind.extent());
        vec![-extent / 2.0, (length - extent) / 2.0, length - extent / 2.0]
    }

    /// Fore-edge offsets where Shift sets a motor mount flush with the fore or the aft end of its tube `parent`.
    pub fn mount_flush(&self, parent: PartId, kind: &InternalKind) -> Vec<f64> {
        let (Some(tube), InternalKind::InnerTube { .. }) = (self.part(parent), kind) else { return Vec::new() };
        vec![0.0, tube.kind.length() - kind.extent()]
    }

    /// Removes internal part `id`, returning it. Motors configured for it are dropped from every configuration. An instance of an
    /// assembly it is a member of is detached first.
    pub fn remove_internal(&mut self, id: PartId) -> Option<InternalPart> {
        self.release_touching(&[id]);
        self.drop_sourcing(&[id]);
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.remove_internal(id)).flatten();
        }
        let i = self.internals.iter().position(|p| p.id == id)?;
        let part = self.internals.remove(i);
        self.prune_configs();
        self.prune_recovery();
        Some(part)
    }

    /// Puts a removed internal part back as it was, if its parent is still there (its offset is limited to the parent).
    pub fn restore_internal(&mut self, mut part: InternalPart) -> Result<(), InternalError> {
        if self.pod_index(part.parent).is_some() {
            let (parent, id) = (part.parent, part.id);
            let restored = self.in_pod(parent, |s| s.restore_internal(part)).ok_or(InternalError::NoSuchParent)?;
            self.adopt_copy(id);
            return restored;
        }
        if self.internal(part.id).is_some() {
            return Err(InternalError::NoSuchInternal);
        }
        part.offset = self.internal_offset(part.parent, part.offset, &part.kind).ok_or(InternalError::NoSuchParent)?;
        self.next_id = self.next_id.max(part.id + 1);
        let id = part.id;
        self.internals.push(part);
        self.adopt_copy(id);
        Ok(())
    }

    /// Takes every internal part out of axial part `parent` (to carry them while it is moved) and returns them. Configurations
    /// keep their motors, so [`restore_internals`](Self::restore_internals) brings everything back.
    pub fn take_internals(&mut self, parent: PartId) -> Vec<InternalPart> {
        if self.pod_index(parent).is_some() {
            return self.in_pod(parent, |s| s.take_internals(parent)).unwrap_or_default();
        }
        let (taken, kept) = std::mem::take(&mut self.internals).into_iter().partition(|p| p.parent == parent);
        self.internals = kept;
        taken
    }

    /// Puts internal parts taken with [`take_internals`](Self::take_internals) back on their parent.
    pub fn restore_internals(&mut self, parts: Vec<InternalPart>) {
        for part in parts {
            let _ = self.restore_internal(part);
        }
    }

    /// Limits the offsets of internal parts in `parent` to its (new) length.
    pub(crate) fn clamp_internals(&mut self, parent: PartId) {
        for i in 0..self.internals.len() {
            if self.internals[i].parent == parent {
                if let Some(offset) = self.internal_offset(parent, self.internals[i].offset, &self.internals[i].kind) {
                    self.internals[i].offset = offset;
                }
            }
        }
    }

    /// The inner tube of `parent` that contains `z` (a position from the parent's fore face), other than `except`.
    pub(crate) fn inner_tube_at(&self, parent: PartId, z: f64, except: PartId) -> Option<&InternalPart> {
        self.internals_of(parent)
            .find(|p| p.id != except && matches!(p.kind, InternalKind::InnerTube { length, .. } if (p.offset..=p.offset + length).contains(&z)))
    }

    /// The size of internal part `id` with auto dimensions resolved against the parent's bore (bulkheads also against the coupler
    /// they step against and the inner tube they sit on); diameterless gear fills `AUTO_FILL` of the bore.
    pub fn resolved(&self, id: PartId) -> Option<Resolved> {
        let part = self.internal(id)?;
        let extent = part.kind.extent();
        let mid = part.offset + extent / 2.0;
        let bore = self.inner_diameter_at(part.parent, mid).unwrap_or(0.0);
        let tube = self.inner_tube_at(part.parent, mid, id).and_then(|t| match t.kind {
            InternalKind::InnerTube { outer_diameter, thickness, .. } => Some((outer_diameter, (outer_diameter - 2.0 * thickness).max(0.0))),
            _ => None,
        });
        let pick = |given: Option<f64>, auto: f64| (given.unwrap_or(auto), given.is_none());
        let (outer, outer_auto, inner, inner_auto) = match part.kind {
            InternalKind::InnerTube { outer_diameter, thickness, .. } => (outer_diameter, false, (outer_diameter - 2.0 * thickness).max(0.0), false),
            InternalKind::Bulkhead(b) => {
                // Stepped against a coupler, the body fills that coupler's bore.
                let (o, oa) = pick(b.outer_diameter, self.bulkhead_step(id).map_or(bore, |s| s.bore));
                // A cup's top is solid whatever the hole says.
                let (i, ia) = match b.hole {
                    _ if self.bulkhead_cup(id).is_some() => (0.0, false),
                    Hole::Auto => (tube.map_or(0.0, |t| t.0), true),
                    Hole::Solid => (0.0, false),
                    Hole::Custom(d) => (d, false),
                };
                (o, oa, i, ia)
            }
            InternalKind::Coupler { outer_diameter, thickness, .. } => {
                let (o, oa) = pick(outer_diameter, bore);
                (o, oa, (o - 2.0 * thickness).max(0.0), false)
            }
            InternalKind::Parachute { packed_diameter: given, .. } | InternalKind::MassComponent { diameter: given, .. } => {
                let (o, oa) = pick(given, AUTO_FILL * bore);
                (o, oa, 0.0, false)
            }
            InternalKind::Streamer { .. } | InternalKind::ShockCord { .. } => (AUTO_FILL * bore, true, 0.0, false),
            InternalKind::EjectionCharge { .. } => (crate::ejection::CHARGE_DIAMETER.min(bore), false, 0.0, false),
        };
        Some(Resolved { length: extent, outer_diameter: outer, inner_diameter: inner, outer_auto, inner_auto })
    }

    /// Whether an internal part of `kind` fits in `parent` at `offset` (limited by [`internal_offset`](Self::internal_offset)): the
    /// parent is long enough unless the part may overhang, and the bore is as wide as its outer diameter along its length.
    pub fn internal_fits(&self, kind: &InternalKind, parent: PartId, offset: f64) -> bool {
        const SLACK: f64 = 1e-6;
        let Some(part) = self.part(parent) else {
            return false;
        };
        let extent = kind.extent();
        let length = part.kind.length();
        if extent > length + SLACK && !kind.may_overhang() {
            return false;
        }
        let need = kind.given_outer_diameter().unwrap_or(0.0);
        let Some(offset) = self.internal_offset(parent, offset, kind) else {
            return false;
        };
        // Only the length inside this part meets its bore.
        [0.0, 0.5, 1.0].into_iter().all(|f| part.inner_diameter_at((offset + extent * f).clamp(0.0, length)) + SLACK >= need)
    }
}
