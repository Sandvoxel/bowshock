//! Writing a product's dimensions into the design.

use bowshock_model::{InternalKind, MaterialId, NoseShape, PartId, PartKind, PartRef, RadialKind, Rocket};

use crate::catalog::{CatalogPart, Dims};
use crate::descent::cd_of;

/// The nose shape a catalog `nose_shape` name stands for.
pub fn nose_shape_from(name: &str) -> Option<NoseShape> {
    match name.to_ascii_lowercase().replace([' ', '-'], "_").as_str() {
        "ogive" | "tangent_ogive" => Some(NoseShape::TangentOgive),
        "von_karman" => Some(NoseShape::VonKarman),
        "conical" | "cone" => Some(NoseShape::Conical),
        "elliptical" => Some(NoseShape::Elliptical),
        "parabolic" => Some(NoseShape::Parabolic),
        "haack" => Some(NoseShape::Haack(1.0 / 3.0)),
        "power_series" => Some(NoseShape::PowerSeries(0.5)),
        _ => None,
    }
}

/// The wall thickness a row states: from its outer and inner diameters, else `wall_m`.
fn wall_of(d: &Dims) -> Option<f64> {
    match (d.od_m, d.id_m) {
        (Some(od), Some(id)) => Some((od - id) / 2.0),
        _ => d.wall_m,
    }
}

/// A clone of `rocket` with part `part` changed to `product`'s stated dimensions.
pub fn apply(rocket: &Rocket, part: PartId, product: &CatalogPart) -> Rocket {
    let mut r = rocket.clone();
    let d = &product.dims;
    let material = product.material.as_deref().and_then(MaterialId::from_key);
    let Some(found) = rocket.kind_of(part) else {
        return r;
    };
    match found {
        PartRef::Axial(p) => {
            let kind = match &p.kind {
                PartKind::BodyTube { length, diameter } => PartKind::BodyTube { length: *length, diameter: d.od_m.unwrap_or(*diameter) },
                PartKind::NoseCone { shape, length, diameter, tip_radius } => PartKind::NoseCone {
                    shape: d.nose_shape.as_deref().and_then(nose_shape_from).unwrap_or(*shape),
                    length: d.length_m.unwrap_or(*length),
                    diameter: d.od_m.unwrap_or(*diameter),
                    tip_radius: *tip_radius,
                },
                PartKind::Transition { length, fore_diameter, aft_diameter } => PartKind::Transition {
                    length: d.length_m.unwrap_or(*length),
                    fore_diameter: d.fore_od_m.unwrap_or(*fore_diameter),
                    aft_diameter: d.aft_od_m.unwrap_or(*aft_diameter),
                },
            };
            r.set_kind(part, kind);
            if matches!(p.kind, PartKind::BodyTube { .. }) {
                if let Some(w) = wall_of(d) {
                    r.set_thickness(part, w);
                }
            }
            if let Some(m) = material {
                r.set_material(part, m);
            }
        }
        PartRef::Internal(p) => {
            let shorter = |design: f64| d.length_m.map_or(design, |l| l.min(design));
            let kind = match &p.kind {
                InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount, overhang } => InternalKind::InnerTube {
                    outer_diameter: d.od_m.unwrap_or(*outer_diameter),
                    thickness: wall_of(d).unwrap_or(*thickness),
                    length: shorter(*length),
                    motor_mount: *motor_mount,
                    overhang: *overhang,
                },
                InternalKind::Coupler { outer_diameter, thickness, length, bay } => {
                    InternalKind::Coupler { outer_diameter: d.od_m.or(*outer_diameter), thickness: wall_of(d).unwrap_or(*thickness), length: shorter(*length), bay: bay.clone() }
                }
                InternalKind::CenteringRing { outer_diameter, inner_diameter, thickness } => InternalKind::CenteringRing {
                    outer_diameter: d.od_m.or(*outer_diameter),
                    inner_diameter: d.id_m.or(*inner_diameter),
                    thickness: d.thickness_m.unwrap_or(*thickness),
                },
                InternalKind::Bulkhead { diameter, thickness } => {
                    InternalKind::Bulkhead { diameter: d.od_m.or(*diameter), thickness: d.thickness_m.unwrap_or(*thickness) }
                }
                InternalKind::Parachute { diameter, cd, line_count, line_length, line_material, packed_length, packed_diameter, deploy } => {
                    InternalKind::Parachute {
                        diameter: d.chute_diameter_m.unwrap_or(*diameter),
                        cd: if d.chute_diameter_m.is_some() { cd_of(d).0 } else { *cd },
                        line_count: *line_count,
                        line_length: *line_length,
                        line_material: *line_material,
                        packed_length: *packed_length,
                        packed_diameter: d.packed_diameter_m.or(*packed_diameter),
                        deploy: *deploy,
                    }
                }
                InternalKind::Streamer { length, width, cd, deploy } => {
                    InternalKind::Streamer { length: d.length_m.unwrap_or(*length), width: d.width_m.unwrap_or(*width), cd: *cd, deploy: *deploy }
                }
                InternalKind::ShockCord { length, packed_length } => {
                    InternalKind::ShockCord { length: d.length_m.unwrap_or(*length), packed_length: *packed_length }
                }
                other => other.clone(),
            };
            r.set_internal_kind(part, kind);
            if let Some(m) =
                material.filter(|_| !matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. } | InternalKind::ShockCord { .. }))
            {
                r.set_material(part, m);
            }
        }
        PartRef::Radial(p) => {
            let kind = match &p.kind {
                RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => RadialKind::FinSet {
                    root_chord: d.root_chord_m.unwrap_or(*root_chord),
                    tip_chord: d.tip_chord_m.unwrap_or(*tip_chord),
                    span: d.span_m.unwrap_or(*span),
                    sweep: d.sweep_m.unwrap_or(*sweep),
                    thickness: d.thickness_m.unwrap_or(*thickness),
                },
                RadialKind::EllipticalFin { root_chord, span, thickness } => RadialKind::EllipticalFin {
                    root_chord: d.root_chord_m.unwrap_or(*root_chord),
                    span: d.span_m.unwrap_or(*span),
                    thickness: d.thickness_m.unwrap_or(*thickness),
                },
                RadialKind::FreeformFin { points, thickness } => {
                    RadialKind::FreeformFin { points: points.clone(), thickness: d.thickness_m.unwrap_or(*thickness) }
                }
                other => other.clone(),
            };
            let count = d.fin_count.and_then(|c| u8::try_from(c).ok()).filter(|c| *c > 0).unwrap_or(p.count);
            r.set_radial(part, kind, count);
            if let Some(m) = material {
                r.set_material(part, m);
            }
        }
    }
    r
}
