use super::{default_rod_diameter, BayEnd, Rods, MAX_RODS};
use crate::bulkhead::Face;
use crate::handles::Dim;
use crate::rocket::Rocket;
use crate::PartId;

/// Whether `dim` is one of the bay's own.
fn bay_dim_side(dim: Dim) -> Option<Face> {
    match dim {
        Dim::BayReachFore | Dim::BayForeThickness | Dim::BayForeCap => Some(Face::Fore),
        Dim::BayReachAft | Dim::BayAftThickness | Dim::BayAftCap => Some(Face::Aft),
        _ => None,
    }
}

impl Rocket {
    /// The value of bay dimension `dim` on coupler `id`; `None` if `id` is not a bay or the dimension is absent from its setup
    /// (a thickness of an open end, the cap of an end that is not stepped).
    pub(crate) fn bay_dim(&self, id: PartId, dim: Dim) -> Option<f64> {
        let bay = self.bay(id)?;
        let (fore, aft) = self.bay_reach(id)?;
        let end = |side| bay.end(side);
        match dim {
            Dim::BayReachFore => Some(fore),
            Dim::BayReachAft => Some(aft),
            Dim::BayForeThickness | Dim::BayAftThickness => Some(end(bay_dim_side(dim)?)).filter(|e| e.closed).map(BayEnd::plug),
            Dim::BayForeCap | Dim::BayAftCap => Some(end(bay_dim_side(dim)?)).filter(|e| e.is_stepped()).map(BayEnd::cap),
            Dim::BayRods => Some(bay.rods.map_or(0.0, |r| f64::from(r.count))),
            Dim::BayRodDiameter => Some(bay.rods.map_or_else(|| default_rod_diameter(self.resolved(id).map_or(0.0, |s| s.inner_diameter)), |r| r.diameter)),
            _ => None,
        }
    }

    /// `(min, max, reason at min, reason at max)` of bay dimension `dim` on coupler `id`.
    pub(crate) fn bay_dim_limits(&self, id: PartId, dim: Dim) -> Option<(f64, f64, &'static str, &'static str)> {
        let p = self.internal(id)?;
        let extent = p.kind.extent();
        Some(match dim {
            Dim::BayReachFore | Dim::BayReachAft => {
                let (fore, aft) = self.bay_reach(id)?;
                // The rest of the coupler keeps a tenth of the part inside its band, and the part stays short enough.
                let rest = (extent - if dim == Dim::BayReachFore { fore } else { aft }).max(0.0);
                (0.0, (9.0 * rest).min(3.0 - rest).max(0.0), "NO REACH", "MAXIMUM REACH")
            }
            Dim::BayForeThickness | Dim::BayAftThickness => (0.0005, 0.05, "MINIMUM THICKNESS", "MAXIMUM THICKNESS"),
            Dim::BayForeCap | Dim::BayAftCap => (0.0, 0.05, "NO CAP", "MAXIMUM THICKNESS"),
            Dim::BayRods => (0.0, f64::from(MAX_RODS), "NO RODS", "MAXIMUM RODS"),
            Dim::BayRodDiameter => (0.002, (self.resolved(id)?.inner_diameter / 4.0).clamp(0.002, 0.02), "MINIMUM DIAMETER", "MAXIMUM DIAMETER"),
            _ => return None,
        })
    }

    /// Sets bay dimension `dim` of coupler `id` to `value` (already limited): the reaches move the coupler's offset and length so the
    /// other end stays put; the thicknesses and the rods change the [`Bay`](super::Bay). Returns whether it was applied.
    pub(crate) fn set_bay_dim(&mut self, id: PartId, dim: Dim, value: f64) -> bool {
        let Some(mut bay) = self.bay(id).cloned() else { return false };
        match dim {
            Dim::BayReachFore => return self.set_bay_reach(id, Face::Fore, value),
            Dim::BayReachAft => return self.set_bay_reach(id, Face::Aft, value),
            Dim::BayForeThickness | Dim::BayAftThickness | Dim::BayForeCap | Dim::BayAftCap => {
                let Some(side) = bay_dim_side(dim) else { return false };
                let cap = matches!(dim, Dim::BayForeCap | Dim::BayAftCap);
                let end = bay.end_mut(side);
                match (cap, end.closed, end.is_stepped()) {
                    (false, true, _) => end.disc.thickness = value,
                    (true, true, true) => end.disc.cap = value,
                    _ => return false,
                }
            }
            Dim::BayRods => {
                let count = value.round().clamp(0.0, f64::from(MAX_RODS)) as u8;
                let diameter = bay.rods.map_or_else(|| default_rod_diameter(self.resolved(id).map_or(0.0, |s| s.inner_diameter)), |r| r.diameter);
                bay.rods = (count > 0).then_some(Rods { count, diameter });
            }
            Dim::BayRodDiameter => {
                let count = bay.rods.map_or(1, |r| r.count);
                bay.rods = Some(Rods { count, diameter: value });
            }
            _ => return false,
        }
        self.set_bay(id, bay)
    }
}
