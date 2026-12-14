//! Fin-group settings (fillet, stiffness, lamination) and the vertices of freeform fins.

use crate::geometry::{RadialKind, RadialPart};
use crate::{PartId, Rocket};

impl Rocket {
    /// Applies `edit` to fin group `id`, inside a pod too. Returns whether `id` is a fin.
    fn edit_fin(&mut self, id: PartId, edit: impl FnOnce(&mut RadialPart)) -> bool {
        self.edit_radial(id, |r| {
            let is_fin = r.kind.is_fin();
            if is_fin {
                edit(r);
            }
            is_fin
        })
        .unwrap_or(false)
    }

    /// Sets the fillet radius of fin group `id` (0 removes the fillet). Returns whether `id` is a fin.
    pub fn set_fillet_radius(&mut self, id: PartId, radius: f64) -> bool {
        self.edit_fin(id, |r| r.fillet_radius = radius.max(0.0))
    }

    /// Sets the profile of the fillet of fin group `id`. Returns whether `id` is a fin.
    pub fn set_fillet_shape(&mut self, id: PartId, shape: crate::FilletShape) -> bool {
        self.edit_fin(id, |r| r.fillet_shape = shape)
    }

    /// Sets what the fillet of fin group `id` is made of (a bulk material). Returns whether it was applied.
    pub fn set_fillet_material(&mut self, id: PartId, material: crate::MaterialId) -> bool {
        material.kind() == crate::MaterialKind::Bulk && self.edit_fin(id, |r| r.fillet_material = material)
    }

    /// Sets the shear modulus (Pa) fin group `id` uses in the flutter estimate in place of its material's (`None` goes back to
    /// the material's). Returns whether it was applied; a non-positive or non-finite value is refused.
    pub fn set_fin_shear_modulus(&mut self, id: PartId, shear_modulus: Option<f64>) -> bool {
        if shear_modulus.is_some_and(|g| !(g.is_finite() && g > 0.0)) {
            return false;
        }
        self.edit_fin(id, |r| r.shear_modulus = shear_modulus)
    }

    /// Sets the tip-to-tip composite layup of fin group `id` (`None` for plain fins). Clamps `plies` to `1..=6`.
    pub fn set_fin_tip_to_tip(&mut self, id: PartId, layup: Option<crate::TipToTipLayup>) -> bool {
        let layup = layup.map(|mut l| {
            l.plies = l.clamped_plies();
            l
        });
        self.edit_fin(id, |r| r.tip_to_tip = layup)
    }

    /// The `(z, height)` vertex `index` of freeform fin `id`.
    pub fn vertex(&self, id: PartId, index: usize) -> Option<(f64, f64)> {
        match &self.radial(id)?.kind {
            RadialKind::FreeformFin { points, .. } => points.get(index).copied(),
            _ => None,
        }
    }

    /// Moves vertex `index` of freeform fin `id` to `(z, height)`; the two root vertices stay on the surface (height 0) and no
    /// vertex goes ahead of the parent's fore face. Returns whether it was applied.
    pub fn set_vertex(&mut self, id: PartId, index: usize, z: f64, height: f64) -> bool {
        self.edit_points(id, |points, offset| {
            let last = points.len() - 1;
            let Some(p) = points.get_mut(index) else {
                return false;
            };
            *p = (z.max(-offset), if index == 0 || index == last { 0.0 } else { height.max(0.0) });
            true
        })
    }

    /// Adds a vertex to freeform fin `id` after vertex `after`, at `(z, height)`.
    pub fn add_vertex(&mut self, id: PartId, after: usize, z: f64, height: f64) -> bool {
        self.edit_points(id, |points, _| {
            if after >= points.len() {
                return false;
            }
            points.insert(after + 1, (z, height.max(0.0)));
            true
        })
    }

    /// Removes vertex `index` from freeform fin `id` (a fin keeps at least three).
    pub fn remove_vertex(&mut self, id: PartId, index: usize) -> bool {
        self.edit_points(id, |points, _| {
            if points.len() <= 3 || index >= points.len() {
                return false;
            }
            points.remove(index);
            true
        })
    }

    fn edit_points(&mut self, id: PartId, f: impl FnOnce(&mut Vec<(f64, f64)>, f64) -> bool) -> bool {
        let Some(r) = self.radial(id) else {
            return false;
        };
        let (offset, count, mut kind) = (r.offset, r.count, r.kind.clone());
        let RadialKind::FreeformFin { points, .. } = &mut kind else {
            return false;
        };
        f(points, offset) && self.set_radial(id, kind, count)
    }
}
