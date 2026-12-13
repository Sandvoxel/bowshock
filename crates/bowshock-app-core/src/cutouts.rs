//! Which parts have a printed cutout (File > Print, *Print cutouts…*).

use bowshock_model::{InternalKind, PartId, PartKind, Rocket};

/// Whether part `id` has a cutout: a fin set, a bulkhead or bay closure, a nose, a tapered transition or a tube carrying fins.
pub fn has_cutout(rocket: &Rocket, id: PartId) -> bool {
    if let Some(r) = rocket.radial(id) {
        return r.kind.is_fin();
    }
    if let Some(p) = rocket.internal(id) {
        return p.kind.bay().is_some() || matches!(p.kind, InternalKind::Bulkhead(_));
    }
    rocket.part(id).is_some_and(|p| match p.kind {
        PartKind::NoseCone { .. } => true,
        PartKind::Transition { fore_diameter, aft_diameter, .. } => (fore_diameter - aft_diameter).abs() >= 2e-6,
        PartKind::BodyTube { .. } => rocket.radials().iter().any(|r| r.parent == id && !r.kind.is_pod()),
    })
}

/// Whether any of `ids` has a cutout.
pub fn any_cutout(rocket: &Rocket, ids: &[PartId]) -> bool {
    ids.iter().any(|&id| has_cutout(rocket, id))
}
