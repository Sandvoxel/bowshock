//! Per-part property setters of a [`Rocket`]: name, material, finish, wall and the mass, drag and CG overrides.

use super::Rocket;
use crate::geometry::{FinSection, PartKind};
use crate::material::{Finish, MaterialId, MaterialKind};
use crate::PartId;

/// Sets `$field` of the part with `$id` in the first of the lists `$list` (axial, radial, internal) that holds it; whether one did.
macro_rules! set_field {
    ($self:ident, $id:ident, $field:ident = $value:expr, [$($list:ident),+]) => {{
        'done: {
            $(
                if let Some(p) = $self.$list.iter_mut().find(|p| p.id == $id) {
                    p.$field = $value;
                    break 'done true;
                }
            )+
            false
        }
    }};
}

impl Rocket {
    /// Sets the user's name of any part (`None` for the kind's name). Returns whether `id` exists.
    pub fn set_name(&mut self, id: PartId, name: Option<String>) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_name(id, name)).unwrap_or(false);
        }
        set_field!(self, id, name = name, [parts, radials, internals])
    }

    /// Sets the material of any part. Refused (false) when the stock is of the wrong sort for the part: bulk for tubes, fins
    /// and discs, surface for a parachute canopy or streamer, line for shock cord. Mass components take any.
    pub fn set_material(&mut self, id: PartId, material: MaterialId) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_material(id, material)).unwrap_or(false);
        }
        let bulk = material.kind() == MaterialKind::Bulk;
        if bulk && set_field!(self, id, material = material, [parts, radials]) {
            return true;
        }
        match self.internals.iter_mut().find(|p| p.id == id) {
            Some(p) if p.kind.material_kind().is_none_or(|k| k == material.kind()) => {
                p.material = material;
                true
            }
            _ => false,
        }
    }

    /// Sets the outside finish of an axial or radial part. Returns whether it was applied (internal parts have no finish).
    pub fn set_finish(&mut self, id: PartId, finish: Finish) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_finish(id, finish)).unwrap_or(false);
        }
        set_field!(self, id, finish = finish, [parts, radials])
    }

    /// Opens or closes the aft end of an axial part (see [`Part::open_aft`](crate::Part::open_aft)). Returns whether it was
    /// applied: a nose cone has no open end.
    pub fn set_open_aft(&mut self, id: PartId, open: bool) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_open_aft(id, open)).unwrap_or(false);
        }
        match self.parts.iter_mut().find(|p| p.id == id) {
            Some(p) if !matches!(p.kind, PartKind::NoseCone { .. }) => {
                p.open_aft = open;
                true
            }
            _ => false,
        }
    }

    /// Sets the shell wall thickness of an axial part, limited to `0..=` its largest radius (a thickness of the radius makes
    /// it solid). Returns whether it was applied.
    pub fn set_thickness(&mut self, id: PartId, thickness: f64) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_thickness(id, thickness)).unwrap_or(false);
        }
        let Some(p) = self.parts.iter_mut().find(|p| p.id == id) else {
            return false;
        };
        let max_radius = p.kind.fore_diameter().max(p.kind.aft_diameter()) / 2.0;
        p.thickness = thickness.clamp(0.0, max_radius);
        true
    }

    /// Sets the mass that replaces the computed one for any part (`None` to compute it). A radial group's is for all copies.
    pub fn set_mass_override(&mut self, id: PartId, mass: Option<f64>) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_mass_override(id, mass)).unwrap_or(false);
        }
        // A pod weighs what its parts weigh.
        if self.is_pod(id) {
            return false;
        }
        set_field!(self, id, mass_override = mass.map(|m| m.max(0.0)), [parts, radials, internals])
    }

    /// Sets the drag coefficient (on the rocket's reference area) of an axial part or a radial group (on a pod, the whole pod)
    /// that replaces the computed drag, `None` to compute it. Limited to `0..=10`; internal parts are refused.
    pub fn set_cd_override(&mut self, id: PartId, cd: Option<f64>) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_cd_override(id, cd)).unwrap_or(false);
        }
        let cd = match cd {
            Some(c) if !c.is_finite() => return false,
            c => c.map(|c| c.clamp(0.0, 10.0)),
        };
        set_field!(self, id, cd_override = cd, [parts, radials])
    }

    /// Sets the CG that replaces the computed one for any part, metres behind the part's fore edge (`None` to compute it).
    pub fn set_cg_override(&mut self, id: PartId, cg: Option<f64>) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_cg_override(id, cg)).unwrap_or(false);
        }
        if self.is_pod(id) {
            return false;
        }
        set_field!(self, id, cg_override = cg, [parts, radials, internals])
    }

    /// Sets the plate section of a fin group. Returns whether `id` is a radial part.
    pub fn set_fin_section(&mut self, id: PartId, section: FinSection) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_fin_section(id, section)).unwrap_or(false);
        }
        match self.radials.iter_mut().find(|p| p.id == id) {
            Some(p) => {
                p.cross_section = section;
                true
            }
            None => false,
        }
    }

    /// Sets the leading-edge radius of a fin group, metres. Returns whether `id` is a fin and `radius` is finite, not negative and at most half
    /// the fin's thickness.
    pub fn set_fin_edge_radius(&mut self, id: PartId, radius: f64) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_fin_edge_radius(id, radius)).unwrap_or(false);
        }
        match self.radials.iter_mut().find(|p| p.id == id) {
            Some(p) => match p.kind.thickness() {
                Some(t) if radius.is_finite() && radius >= 0.0 && radius <= t / 2.0 => {
                    p.edge_radius = radius;
                    true
                }
                _ => false,
            },
            None => false,
        }
    }

    /// Sets the cant of a fin group, radians. Returns whether `id` is a radial part.
    pub fn set_cant(&mut self, id: PartId, cant: f64) -> bool {
        if self.pod_index(id).is_some() {
            return self.in_pod(id, |s| s.set_cant(id, cant)).unwrap_or(false);
        }
        match self.radials.iter_mut().find(|p| p.id == id) {
            Some(p) => {
                p.cant = cant;
                true
            }
            None => false,
        }
    }
}
