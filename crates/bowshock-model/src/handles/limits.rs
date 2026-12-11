//! The range each dimension may take, with the reason when a request is stopped.

use super::{shoulder_dim, Dim};
use crate::geometry::{NoseShape, PartKind};
use crate::internal::{InternalKind, PartRef};
use crate::{PartId, Rocket};

pub(super) const MIN_LEN: f64 = 0.002;
const MAX_LEN: f64 = 3.0;
const MIN_DIA: f64 = 0.004;
const MAX_DIA: f64 = 0.6;
/// The largest fin cant either way (15°): the flight model's roll forcing is linear in cant only below the fin's stall angle
/// (Barrowman 1967; Niskanen 2009, section 3.2.3), and working canted fins stand at a few degrees.
const MAX_CANT: f64 = 15.0 * std::f64::consts::PI / 180.0;

/// `(min, max, reason at min, reason at max)`.
type Limits = (f64, f64, &'static str, &'static str);

fn unbounded() -> Limits {
    (f64::NEG_INFINITY, f64::INFINITY, "", "")
}

impl Rocket {
    fn dim_limits(&self, id: PartId, dim: Dim) -> Option<Limits> {
        let part = self.kind_of(id)?;
        let length_of_parent = |parent: PartId| self.part(parent).map_or(MAX_LEN, |p| p.kind.length());
        Some(match (part, dim) {
            (PartRef::Axial(_), Dim::Length | Dim::ForeLength) => (MIN_LEN, MAX_LEN, "MINIMUM LENGTH", "MAXIMUM LENGTH"),
            (PartRef::Axial(p), Dim::Diameter | Dim::ForeDiameter) => (MIN_DIA.max(2.0 * p.thickness), MAX_DIA, "WALL FILLS THE TUBE", "MAXIMUM DIAMETER"),
            (PartRef::Axial(p), Dim::Wall) => (0.0, p.kind.fore_diameter().max(p.kind.aft_diameter()) / 2.0, "NO WALL", "WALL = RADIUS"),
            (PartRef::Axial(p), d) if shoulder_dim(d).is_some() => {
                let (aft, field) = shoulder_dim(d).unwrap_or((true, 0));
                let i = self.index_of(id)?;
                let neighbour = if aft { self.parts.get(i + 1) } else { i.checked_sub(1).and_then(|j| self.parts.get(j)) };
                match field {
                    0 => (0.0, neighbour.map_or(0.5, |n| n.kind.length()).max(MIN_LEN), "NO SHOULDER", "TUBE LENGTH"),
                    1 => (MIN_DIA, p.kind.fore_diameter().max(p.kind.aft_diameter()).max(MIN_DIA), "MINIMUM DIAMETER", "PART DIAMETER"),
                    _ => {
                        let d = self.shoulder_diameter(id, aft).unwrap_or(0.0);
                        (0.0003, (d / 2.0).max(0.0003), "MINIMUM WALL", "SOLID")
                    }
                }
            }
            (PartRef::Axial(p), Dim::Shape) => match &p.kind {
                PartKind::NoseCone { shape: NoseShape::PowerSeries(_), .. } => (0.01, 1.0, "n AT MINIMUM", "n = 1 IS A CONE"),
                _ => (0.0, 1.0, "C AT MINIMUM", "C AT MAXIMUM"),
            },
            (PartRef::Axial(p), Dim::TipRadius) => (0.0, p.kind.tip_radius_limits().map_or(0.0, |(_, hi)| hi), "POINTED TIP", "TIP LIMIT 0.9 × BASE RADIUS"),
            (PartRef::Radial(r), Dim::Position) => (0.0, (length_of_parent(r.parent) - r.kind.min_attached()).max(0.0), "AT TUBE FORE", "AT TUBE AFT"),
            (PartRef::Radial(_), Dim::Angle) => unbounded(),
            (PartRef::Radial(_), Dim::Gap) => (0.0, 0.5, "TOUCHING THE SURFACE", "MAXIMUM GAP"),
            (PartRef::Radial(_), Dim::Cant) => (-MAX_CANT, MAX_CANT, "CANT LIMIT 15°", "CANT LIMIT 15°"),
            (PartRef::Radial(_), Dim::Span) => (0.005, 1.0, "MINIMUM HEIGHT", "MAXIMUM HEIGHT"),
            (PartRef::Radial(r), Dim::RootChord) => (0.005, length_of_parent(r.parent).max(0.005), "MINIMUM CHORD", "LONGER THAN THE TUBE"),
            (PartRef::Radial(_), Dim::TipChord) => (0.0, 2.0, "POINTED TIP", "MAXIMUM CHORD"),
            (PartRef::Radial(r), Dim::Sweep) => (-r.offset, 1.0, "TIP AT TUBE FORE", "MAXIMUM SWEEP"),
            (PartRef::Radial(_), Dim::Thickness) => (0.0003, 0.02, "MINIMUM THICKNESS", "MAXIMUM THICKNESS"),
            (PartRef::Radial(_), Dim::Height) => (0.002, 0.1, "MINIMUM HEIGHT", "MAXIMUM HEIGHT"),
            (PartRef::Radial(r), Dim::FilletRadius) if r.kind.is_fin() => (0.0, 0.05, "NO FILLET", "MAXIMUM FILLET"),
            (PartRef::Radial(_), Dim::Length) => (0.005, 1.0, "MINIMUM LENGTH", "MAXIMUM LENGTH"),
            (PartRef::Radial(_), Dim::Diameter) => (0.002, 0.1, "MINIMUM DIAMETER", "MAXIMUM DIAMETER"),
            (PartRef::Internal(p), _) => {
                let parent_length = length_of_parent(p.parent);
                // A coupler or an inner tube may reach out past either end of its parent (see `Rocket::internal_offset_range`).
                let spans = p.kind.may_overhang();
                let room = if spans { MAX_LEN } else { (parent_length - p.offset).max(MIN_LEN) };
                let bore = self.inner_diameter_at(p.parent, p.offset + p.kind.extent() / 2.0).unwrap_or(MAX_DIA);
                let res = self.resolved(id)?;
                match dim {
                    Dim::Position if spans => {
                        let (lo, hi) = self.internal_offset_range(p.parent, &p.kind).unwrap_or((0.0, 0.0));
                        (lo, hi, "MOSTLY OUT THE FORE", "MOSTLY OUT THE AFT")
                    }
                    Dim::Position => (0.0, (parent_length - p.kind.extent()).max(0.0), "AT TUBE FORE", "AT TUBE AFT"),
                    Dim::ForeLength if spans => {
                        // The fore end may run as far forward as keeps a tenth of the part in the parent.
                        let aft = p.offset + p.kind.extent();
                        let reach = if aft >= parent_length { MAX_LEN } else { (10.0 * aft).min(MAX_LEN) };
                        (0.0005, reach.max(0.0005), "MINIMUM", "MAXIMUM LENGTH")
                    }
                    Dim::ForeLength => (0.0005, p.offset + p.kind.extent(), "MINIMUM", "TUBE FORE"),
                    Dim::Length if spans => (0.0005, room, "MINIMUM", "MAXIMUM LENGTH"),
                    Dim::Length | Dim::PackedLength | Dim::Thickness => (0.0005, room, "MINIMUM", "TUBE END"),
                    Dim::Cap => (0.0, 0.05, "NO CAP", "MAXIMUM THICKNESS"),
                    Dim::CupDepth => (0.0, self.bulkhead_cup(id)?.reach, "NO SIDES", "MOUNT LENGTH"),
                    Dim::Diameter => {
                        let wall = match p.kind {
                            InternalKind::InnerTube { thickness, .. } | InternalKind::Coupler { thickness, .. } => thickness,
                            _ => 0.0,
                        };
                        (MIN_DIA.max(2.0 * wall + 0.002), bore.max(MIN_DIA), "WALL FILLS THE TUBE", "TUBE BORE")
                    }
                    Dim::Wall => (0.0005, res.outer_diameter / 2.0, "MINIMUM WALL", "WALL = RADIUS"),
                    Dim::InnerDiameter => (0.0, res.outer_diameter, "SOLID DISC", "RING FILLS THE TUBE"),
                    Dim::Overhang => (-p.kind.extent(), 0.5, "FULLY RECESSED", "MAXIMUM OVERHANG"),
                    d if d.is_bay() => return self.bay_dim_limits(id, d),
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// `value` limited to what `dim` of part `id` may be, with the reason when it was limited. `None` if the part has no
    /// such dimension.
    pub fn clamp_dim(&self, id: PartId, dim: Dim, value: f64) -> Option<(f64, Option<&'static str>)> {
        if let Some((_, sub)) = self.scratch_of(id) {
            return sub.clamp_dim(id, dim, value);
        }
        self.dim(id, dim)?;
        if dim == Dim::TipRadius {
            // 0 is allowed and so is every radius from the smallest tangent sphere (0 for a pointed profile): not an interval.
            return self.part(id)?.kind.clamp_tip_radius(value);
        }
        let (lo, hi, rlo, rhi) = self.dim_limits(id, dim)?;
        Some(if value < lo - 1e-12 {
            (lo, Some(rlo))
        } else if value > hi + 1e-12 {
            (hi, Some(rhi))
        } else {
            (value, None)
        })
    }
}
