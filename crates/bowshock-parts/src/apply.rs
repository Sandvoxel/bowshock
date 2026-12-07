//! Writing a product's dimensions into the design.

use bowshock_model::{bay_closure_of, BaySide, Closure, InternalKind, MaterialId, NoseShape, PartId, PartKind, PartRef, RadialKind, Rocket};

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

/// Writes `d`'s thickness into the plug (or, with `cap`, the cap) of end `side` of bay coupler `coupler`, and `material` into the
/// bay's closures: a bay has one closure material, and a flat end's one disc is its plug.
fn apply_closure(r: &mut Rocket, (coupler, side, cap): (PartId, BaySide, bool), d: &Dims, material: Option<MaterialId>) {
    let Some(mut bay) = r.bay(coupler).cloned() else { return };
    if let Some(t) = d.thickness_m {
        let end = bay.end_mut(side);
        end.closure = match (end.closure, cap) {
            (Closure::Flat { .. }, false) => Closure::Flat { thickness: t },
            (Closure::Stepped { cap: c, .. }, false) => Closure::Stepped { plug: t, cap: c },
            (Closure::Stepped { plug, .. }, true) => Closure::Stepped { plug, cap: t },
            (closure, _) => closure,
        };
    }
    if let Some(m) = material {
        bay.bulkhead_material = m;
    }
    r.set_bay(coupler, bay);
}

/// A clone of `rocket` with part `part` changed to `product`'s stated dimensions. The closure of a bay (see [`bay_closure_of`]) takes
/// the product's thickness.
pub fn apply(rocket: &Rocket, part: PartId, product: &CatalogPart) -> Rocket {
    let mut r = rocket.clone();
    let d = &product.dims;
    let material = product.material.as_deref().and_then(MaterialId::from_key);
    if let Some(closure) = bay_closure_of(part) {
        apply_closure(&mut r, closure, d, material);
        return r;
    }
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

#[cfg(test)]
mod tests {
    use bowshock_model::{bay_closure_id, Bay, BayEnd, BaySide, Closure, Hardware, NoseShape};

    use super::*;
    use crate::catalog::{Category, Confidence};

    fn bulkhead(thickness: f64, material: &str) -> CatalogPart {
        CatalogPart {
            id: "t:1:0".into(),
            vendor: "t".into(),
            url: String::new(),
            title: "Bulkhead".into(),
            variant: None,
            sku: None,
            price_usd: Some(1.0),
            available: None,
            fetched: String::new(),
            pack_qty: 1,
            category: Category::Bulkhead,
            material: Some(material.into()),
            series: None,
            dims: Dims { thickness_m: Some(thickness), ..Dims::default() },
            confidence: Confidence::High,
            notes: None,
        }
    }

    #[test]
    fn a_bulkhead_product_sets_the_thickness_of_one_bay_closure_and_the_bays_closure_material() {
        let mut rocket = Rocket::default();
        rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
        let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
        let coupler = rocket.attach_internal(tube, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        let mut bay = Bay::default_for(0.07);
        bay.aft = BayEnd { closure: Closure::Flat { thickness: 0.006 }, hardware: Hardware::None };
        assert!(rocket.set_bay(coupler, bay));

        let fore_cap = apply(&rocket, bay_closure_id(coupler, BaySide::Fore, true), &bulkhead(0.004, "aircraft_plywood"));
        let bay = fore_cap.bay(coupler).unwrap();
        assert_eq!(bay.fore.closure, Closure::Stepped { plug: 0.00635, cap: 0.004 });
        assert_eq!(bay.aft.closure, Closure::Flat { thickness: 0.006 });
        assert_eq!(bay.bulkhead_material, MaterialId::AIRCRAFT_PLYWOOD);
        let aft = apply(&rocket, bay_closure_id(coupler, BaySide::Aft, false), &bulkhead(0.009, "birch_plywood"));
        assert_eq!(aft.bay(coupler).unwrap().aft.closure, Closure::Flat { thickness: 0.009 });
        // The cap the flat aft end does not have changes nothing.
        assert_eq!(apply(&rocket, bay_closure_id(coupler, BaySide::Aft, true), &bulkhead(0.009, "birch_plywood")), rocket);
    }
}
