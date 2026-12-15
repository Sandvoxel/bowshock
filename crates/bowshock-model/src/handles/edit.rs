//! Writing dimensions: [`Rocket::set_dim`] and the edits that follow from it (neighbouring faces, stack, anchors, shoulders).

use super::{shoulder_dim, Dim, DimEdit};
use crate::bulkhead::{Cup, Hole};
use crate::geometry::{Anchor, NoseShape, PartKind, RadialKind};
use crate::internal::{InternalKind, PartRef};
use crate::{PartId, Rocket};

impl Rocket {
    /// Sets `dim` of part `id` to `value`, limited by [`clamp_dim`](Self::clamp_dim); `None` if the part has no such dimension. A diameter change
    /// carries to neighbouring faces that were equal to it, and parts aft of a length change move with the stack.
    pub fn set_dim(&mut self, id: PartId, dim: Dim, value: f64) -> Option<DimEdit> {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_dim(id, dim, value)).flatten();
        }
        let (v, limited) = self.clamp_dim(id, dim, value)?;
        let v = if dim == Dim::BayRods { v.round() } else { v };
        let ok = match self.kind_of(id)? {
            PartRef::Axial(p) => {
                let (kind, old_fore, old_aft) = (p.kind.clone(), p.kind.fore_diameter(), p.kind.aft_diameter());
                match dim {
                    Dim::Length | Dim::ForeLength => self.resize_axial(id, kind.with_length(v)),
                    Dim::Diameter => {
                        let new = kind.with_aft_diameter(v);
                        let new = if matches!(new, PartKind::BodyTube { .. }) { new.with_fore_diameter(v) } else { new };
                        let done = self.set_kind(id, new);
                        if done {
                            let i = self.index_of(id)?;
                            self.follow(i, true, old_aft, v);
                            if matches!(kind, PartKind::BodyTube { .. }) {
                                self.follow(i, false, old_fore, v);
                            }
                        }
                        done
                    }
                    Dim::ForeDiameter => {
                        let done = self.set_kind(id, kind.with_fore_diameter(v));
                        if done {
                            let i = self.index_of(id)?;
                            self.follow(i, false, old_fore, v);
                        }
                        done
                    }
                    Dim::Wall => self.set_thickness(id, v),
                    d if shoulder_dim(d).is_some() => {
                        let (aft, field) = shoulder_dim(d).unwrap_or((true, 0));
                        self.set_shoulder_field(id, aft, field, v)
                    }
                    Dim::TipRadius => self.set_kind(id, kind.with_tip_radius(v)),
                    Dim::Shape => match kind {
                        PartKind::NoseCone { shape, length, diameter, tip_radius } => {
                            let shape = match shape {
                                NoseShape::PowerSeries(_) => NoseShape::PowerSeries(v),
                                NoseShape::Haack(_) => NoseShape::Haack(v),
                                other => other,
                            };
                            self.set_kind(id, PartKind::NoseCone { shape, length, diameter, tip_radius })
                        }
                        _ => false,
                    },
                    _ => false,
                }
            }
            PartRef::Radial(r) => {
                let (parent, offset, angle, count, mut kind) = (r.parent, r.offset, r.angle, r.count, r.kind.clone());
                match dim {
                    Dim::Position => self.move_radial(id, parent, v, angle).is_ok(),
                    Dim::Angle => self.move_radial(id, parent, offset, v).is_ok(),
                    Dim::Cant => self.set_cant(id, v),
                    Dim::FilletRadius => self.set_fillet_radius(id, v),
                    _ => {
                        match (&mut kind, dim) {
                            (RadialKind::FinSet { span, .. } | RadialKind::EllipticalFin { span, .. }, Dim::Span) => *span = v,
                            (RadialKind::FinSet { root_chord, .. } | RadialKind::EllipticalFin { root_chord, .. }, Dim::RootChord) => *root_chord = v,
                            (RadialKind::FinSet { tip_chord, .. }, Dim::TipChord) => *tip_chord = v,
                            (RadialKind::FinSet { sweep, .. }, Dim::Sweep) => *sweep = v,
                            (
                                RadialKind::FinSet { thickness, .. } | RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. },
                                Dim::Thickness,
                            ) => *thickness = v,
                            (RadialKind::LaunchLug { length, .. }, Dim::Length) => *length = v,
                            (RadialKind::LaunchLug { diameter, .. } | RadialKind::RailButton { diameter, .. }, Dim::Diameter) => *diameter = v,
                            (RadialKind::RailButton { height, .. }, Dim::Height) => *height = v,
                            (RadialKind::Pod { gap, .. }, Dim::Gap) => *gap = v,
                            _ => return None,
                        }
                        let (old, new) = (r.kind.extent(), kind.extent());
                        let done = self.set_radial(id, kind, count);
                        // A size change keeps the anchored edge still, so a fin measured from the tube's bottom grows forward.
                        if done && new != old {
                            let anchor = self.anchor_of(id)?;
                            let length = self.part(parent).map_or(0.0, |p| p.kind.length());
                            let moved = anchor.offset(anchor.shown(offset, old, length), new, length).max(0.0);
                            let _ = self.move_radial(id, parent, moved, angle);
                        }
                        done
                    }
                }
            }
            PartRef::Internal(p) => {
                let (parent, mut kind) = (p.parent, p.kind.clone());
                if dim == Dim::ForeLength {
                    self.set_fore_length(id, kind, v)
                } else if dim == Dim::Position {
                    self.move_internal(id, parent, v).is_ok()
                } else if dim.is_bay() {
                    self.set_bay_dim(id, dim, v)
                } else {
                    match (&mut kind, dim) {
                        (
                            InternalKind::InnerTube { length, .. } | InternalKind::Coupler { length, .. } | InternalKind::MassComponent { length, .. },
                            Dim::Length,
                        ) => *length = v,
                        (InternalKind::InnerTube { outer_diameter, .. }, Dim::Diameter) => *outer_diameter = v,
                        (InternalKind::Coupler { outer_diameter, .. }, Dim::Diameter) => *outer_diameter = Some(v),
                        (InternalKind::Bulkhead(b), Dim::Diameter) => b.outer_diameter = Some(v),
                        (InternalKind::InnerTube { thickness, .. } | InternalKind::Coupler { thickness, .. }, Dim::Wall) => *thickness = v,
                        (InternalKind::Bulkhead(b), Dim::Thickness) => b.disc.thickness = v,
                        (InternalKind::Bulkhead(b), Dim::Cap) => b.disc.cap = v,
                        (InternalKind::Bulkhead(b), Dim::CupDepth) => b.cup = Cup::Depth(v),
                        (InternalKind::Bulkhead(b), Dim::InnerDiameter) => b.hole = if v > 0.0 { Hole::Custom(v) } else { Hole::Solid },
                        (InternalKind::InnerTube { overhang, .. }, Dim::Overhang) => *overhang = v,
                        (InternalKind::Parachute { packed_length, .. } | InternalKind::ShockCord { packed_length, .. }, Dim::PackedLength) => {
                            *packed_length = v
                        }
                        _ => return None,
                    }
                    self.set_internal_kind(id, kind)
                }
            }
        };
        ok.then_some(DimEdit { applied: v, limited })
    }

    /// Replaces the geometry of axial part `id` with `kind` (changing its length), keeping every radial and internal part on it at the same
    /// distance from its [`Anchor`] reference (a bottom-anchored fin stays flush with the aft face); offsets are limited to the new length.
    fn resize_axial(&mut self, id: PartId, kind: PartKind) -> bool {
        let Some(old) = self.part(id).map(|p| p.kind.length()) else {
            return false;
        };
        let new = kind.length();
        let radials: Vec<(PartId, f64)> = self
            .radials
            .iter()
            .filter(|r| r.parent == id)
            .filter_map(|r| {
                let (anchor, extent) = (self.anchor_of(r.id)?, r.kind.extent());
                Some((r.id, anchor.offset(anchor.shown(r.offset, extent, old), extent, new)))
            })
            .collect();
        let internals: Vec<(PartId, f64)> = self
            .internals
            .iter()
            .filter(|p| p.parent == id)
            .filter_map(|p| {
                let (anchor, extent) = (self.anchor_of(p.id)?, p.kind.extent());
                Some((p.id, anchor.offset(anchor.shown(p.offset, extent, old), extent, new)))
            })
            .collect();
        if !self.set_kind(id, kind) {
            return false;
        }
        for (rid, offset) in radials {
            let Some(r) = self.radials.iter().find(|r| r.id == rid) else {
                continue;
            };
            let offset = self.clamp_offset(id, offset, &r.kind).unwrap_or(0.0);
            if let Some(r) = self.radials.iter_mut().find(|r| r.id == rid) {
                r.offset = offset;
                r.kind = r.kind.limited_at(offset);
            }
        }
        for (pid, offset) in internals {
            let Some(p) = self.internals.iter().find(|p| p.id == pid) else {
                continue;
            };
            let offset = self.internal_offset(id, offset, &p.kind).unwrap_or(0.0);
            if let Some(p) = self.internals.iter_mut().find(|p| p.id == pid) {
                p.offset = offset;
            }
        }
        true
    }

    /// Sets the length of inner tube or coupler `id` to `length` with its aft end where it is (the offset follows, and goes
    /// negative when the part runs up out of the front of its parent).
    fn set_fore_length(&mut self, id: PartId, mut kind: InternalKind, length: f64) -> bool {
        let Some(p) = self.internals.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        let aft = p.offset + p.kind.extent();
        match &mut kind {
            InternalKind::InnerTube { length: l, .. } | InternalKind::Coupler { length: l, .. } => *l = length,
            _ => return false,
        }
        p.offset = aft - length;
        self.set_internal_kind(id, kind)
    }

    /// What the offset of radial or internal part `id` is measured from: the anchor it was given, else the bottom for a fin
    /// and a motor mount and the top for everything else. `None` if `id` is neither.
    pub fn anchor_of(&self, id: PartId) -> Option<Anchor> {
        if let Some(r) = self.radial(id) {
            return Some(r.anchor.unwrap_or(if r.kind.is_fin() { Anchor::Bottom } else { Anchor::Top }));
        }
        let p = self.internal(id)?;
        let mount = matches!(p.kind, InternalKind::InnerTube { motor_mount: true, .. });
        Some(p.anchor.unwrap_or(if mount { Anchor::Bottom } else { Anchor::Top }))
    }

    /// Sets what the offset of radial or internal part `id` is measured from. The part does not move. Returns whether `id` is
    /// such a part.
    pub fn set_anchor(&mut self, id: PartId, anchor: Anchor) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_anchor(id, anchor)).unwrap_or(false);
        }
        if let Some(r) = self.radials.iter_mut().find(|r| r.id == id) {
            r.anchor = Some(anchor);
            return true;
        }
        match self.internals.iter_mut().find(|p| p.id == id) {
            Some(p) => {
                p.anchor = Some(anchor);
                true
            }
            None => false,
        }
    }

    /// Carries a diameter change from part `i` to its neighbour on the aft (`aft`) or fore side: a face equal to `old` takes
    /// `new`; a body tube passes it on, a nose cone or transition stops it.
    fn follow(&mut self, mut i: usize, aft: bool, old: f64, new: f64) {
        loop {
            let j = if aft {
                i + 1
            } else {
                match i.checked_sub(1) {
                    Some(j) => j,
                    None => return,
                }
            };
            let Some(neighbour) = self.parts.get(j) else {
                return;
            };
            let face = if aft { neighbour.kind.fore_diameter() } else { neighbour.kind.aft_diameter() };
            if (face - old).abs() > 1e-9 {
                return;
            }
            let (id, kind) = (neighbour.id, neighbour.kind.clone());
            let changed = match (&kind, aft) {
                (PartKind::BodyTube { .. }, _) => kind.with_aft_diameter(new),
                (PartKind::Transition { .. }, true) => kind.with_fore_diameter(new),
                (PartKind::Transition { .. } | PartKind::NoseCone { .. }, false) => kind.with_aft_diameter(new),
                (PartKind::NoseCone { .. }, true) => return,
            };
            self.set_kind(id, changed);
            if !matches!(kind, PartKind::BodyTube { .. }) {
                return;
            }
            i = j;
        }
    }

    /// Puts a shoulder's outer diameter back on `AUTO` (following the tube it enters). Returns whether the part has that
    /// shoulder.
    pub fn reset_shoulder_diameter(&mut self, id: PartId, aft: bool) -> bool {
        self.set_shoulder_field(id, aft, 1, 0.0)
    }

    /// Sets a shoulder field (`field`: 0 length, 1 outer diameter, 2 wall).
    fn set_shoulder_field(&mut self, id: PartId, aft: bool, field: u8, v: f64) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_shoulder_field(id, aft, field, v)).unwrap_or(false);
        }
        if self.shoulder(id, aft).is_none() {
            return false;
        }
        let Some(p) = self.parts.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        let s = if aft { &mut p.shoulder_aft } else { &mut p.shoulder_fore };
        match field {
            0 => s.length = v,
            1 => s.diameter = v,
            _ => s.thickness = v,
        }
        true
    }
}
