//! Reading the dimensions and shoulders of a part.

use super::{shoulder_dim, Dim};
use crate::bulkhead::Stepped;
use crate::geometry::{PartKind, RadialKind, Shoulder};
use crate::internal::{InternalKind, PartRef};
use crate::{PartId, Rocket};

impl Rocket {
    /// The current value of `dim` on part `id`; `None` if the part has no such dimension. Auto internal diameters resolve.
    pub fn dim(&self, id: PartId, dim: Dim) -> Option<f64> {
        if let Some((_, sub)) = self.scratch_of(id) {
            return sub.dim(id, dim);
        }
        match self.kind_of(id)? {
            PartRef::Axial(p) => match dim {
                Dim::Length | Dim::ForeLength => Some(p.kind.length()),
                Dim::Diameter => Some(p.kind.aft_diameter()),
                Dim::ForeDiameter => matches!(p.kind, PartKind::Transition { .. }).then(|| p.kind.fore_diameter()),
                Dim::Wall => Some(p.thickness),
                Dim::InnerDiameter => Some((p.kind.fore_diameter().max(p.kind.aft_diameter()) - 2.0 * p.thickness).max(0.0)),
                Dim::Shape => match &p.kind {
                    PartKind::NoseCone { shape, .. } => shape.parameter(),
                    _ => None,
                },
                Dim::TipRadius => matches!(p.kind, PartKind::NoseCone { .. }).then(|| p.kind.tip_radius()),
                d if shoulder_dim(d).is_some() => {
                    let (aft, field) = shoulder_dim(d)?;
                    let s = self.shoulder(id, aft)?;
                    match field {
                        0 => Some(s.length),
                        1 => self.shoulder_diameter(id, aft),
                        _ => Some(s.thickness),
                    }
                }
                _ => None,
            },
            PartRef::Radial(r) => match (dim, &r.kind) {
                (Dim::Position, _) => Some(r.offset),
                (Dim::Gap, RadialKind::Pod { gap, .. }) => Some(*gap),
                (Dim::Angle, _) => Some(r.angle),
                (Dim::Cant, k) if k.is_fin() => Some(r.cant),
                (Dim::Span, k) => k.fin_span(),
                (Dim::RootChord, RadialKind::FinSet { root_chord, .. } | RadialKind::EllipticalFin { root_chord, .. }) => Some(*root_chord),
                (Dim::TipChord, RadialKind::FinSet { tip_chord, .. }) => Some(*tip_chord),
                (Dim::Sweep, RadialKind::FinSet { sweep, .. }) => Some(*sweep),
                (Dim::Thickness, k) => k.thickness(),
                (Dim::FilletRadius, k) if k.is_fin() => Some(r.fillet_radius),
                (Dim::Length, RadialKind::LaunchLug { length, .. }) => Some(*length),
                (Dim::Diameter, RadialKind::LaunchLug { diameter, .. } | RadialKind::RailButton { diameter, .. }) => Some(*diameter),
                (Dim::Height, RadialKind::RailButton { height, .. }) => Some(*height),
                _ => None,
            },
            PartRef::Internal(p) => {
                let res = self.resolved(id)?;
                match (dim, &p.kind) {
                    (Dim::Position, _) => Some(p.offset),
                    (d, InternalKind::Coupler { .. }) if d.is_bay() => self.bay_dim(id, d),
                    (
                        Dim::Length | Dim::ForeLength,
                        InternalKind::InnerTube { length, .. } | InternalKind::Coupler { length, .. } | InternalKind::MassComponent { length, .. },
                    ) => Some(*length),
                    (Dim::Diameter, InternalKind::InnerTube { .. } | InternalKind::Coupler { .. } | InternalKind::Bulkhead(_)) => Some(res.outer_diameter),
                    (Dim::Wall, InternalKind::InnerTube { thickness, .. } | InternalKind::Coupler { thickness, .. }) => Some(*thickness),
                    (Dim::Thickness, InternalKind::Bulkhead(b)) => Some(b.disc.thickness),
                    (Dim::Cap, InternalKind::Bulkhead(b)) if b.disc.stepped != Stepped::Off => Some(b.disc.cap),
                    (Dim::CupDepth, InternalKind::Bulkhead(_)) => self.bulkhead_cup(id).map(|c| c.depth),
                    (Dim::InnerDiameter, InternalKind::Bulkhead(_)) => Some(res.inner_diameter),
                    (Dim::Overhang, InternalKind::InnerTube { overhang, .. }) => Some(*overhang),
                    (Dim::PackedLength, InternalKind::Parachute { packed_length, .. } | InternalKind::ShockCord { packed_length, .. }) => Some(*packed_length),
                    (Dim::InnerDiameter, InternalKind::InnerTube { thickness, .. } | InternalKind::Coupler { thickness, .. }) => {
                        Some((res.outer_diameter - 2.0 * thickness).max(0.0))
                    }
                    _ => None,
                }
            }
        }
    }

    /// The shoulder of axial part `id` at its aft face (`aft`) or fore face; `None` for parts that have none (body tubes, and
    /// a nose cone's fore end).
    pub fn shoulder(&self, id: PartId, aft: bool) -> Option<Shoulder> {
        let p = self.part(id)?;
        match (&p.kind, aft) {
            (PartKind::NoseCone { .. } | PartKind::Transition { .. }, true) => Some(p.shoulder_aft),
            (PartKind::Transition { .. }, false) => Some(p.shoulder_fore),
            _ => None,
        }
    }

    /// The outer diameter of a shoulder with `AUTO` resolved: the inner diameter of the tube it enters (the neighbour on that
    /// side), or the part's own inner diameter at that face with no neighbour.
    pub fn shoulder_diameter(&self, id: PartId, aft: bool) -> Option<f64> {
        if let Some((_, sub)) = self.scratch_of(id) {
            return sub.shoulder_diameter(id, aft);
        }
        let s = self.shoulder(id, aft)?;
        if s.diameter > 0.0 {
            return Some(s.diameter);
        }
        let i = self.index_of(id)?;
        let neighbour = if aft { self.parts.get(i + 1) } else { i.checked_sub(1).and_then(|j| self.parts.get(j)) };
        Some(match neighbour {
            Some(n) => n.inner_diameter_at(if aft { 0.0 } else { n.kind.length() }),
            None => {
                let p = &self.parts[i];
                p.inner_diameter_at(if aft { p.kind.length() } else { 0.0 })
            }
        })
    }
}
