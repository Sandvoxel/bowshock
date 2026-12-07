//! The design → requirements step: what each sourced part of a rocket needs from a product.

use bowshock_model::{
    bay_closure_id, bay_closure_of, BayPiece, BayPieceKind, BaySide, DeployEvent, Deployment, InternalKind, NoseShape, PartId, PartKind, RadialKind, Rocket,
};

/// What one design part needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    /// The design part.
    pub part: PartId,
    /// Its display name.
    pub label: String,
    /// The part it sits in (the tube of an internal part), if any.
    pub parent: Option<PartId>,
    /// What it needs.
    pub kind: NeedKind,
}

/// The requirement of one design part (lengths in m).
#[derive(Clone, Debug, PartialEq)]
pub enum NeedKind {
    Tube {
        od: f64,
        wall: f64,
        length: f64,
        material: String,
    },
    Nose {
        od: f64,
        length: f64,
        shape: NoseShape,
    },
    Transition {
        fore: f64,
        aft: f64,
        length: f64,
    },
    InnerTube {
        od: f64,
        wall: f64,
        length: f64,
        motor_mm: Option<u32>,
    },
    Coupler {
        od: f64,
        wall: f64,
        length: f64,
    },
    Ring {
        od: f64,
        id: f64,
        thickness: f64,
        /// The [`bowshock_model::MaterialId`] key of the part (what sheet it is cut from).
        material: String,
    },
    Bulkhead {
        od: f64,
        thickness: f64,
        /// The [`bowshock_model::MaterialId`] key of the part.
        material: String,
    },
    Fins {
        count: u32,
        thickness: f64,
        material: String,
    },
    /// `bore`: the inner diameter of the tube the device packs into, if known.
    Chute {
        diameter: f64,
        cd: f64,
        packed_diameter: f64,
        packed_length: f64,
        drogue: bool,
        bore: Option<f64>,
    },
    Streamer {
        length: f64,
        width: f64,
    },
    ShockCord {
        length: f64,
    },
}

/// The Parts screen's groups of needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Airframe,
    MotorMount,
    Recovery,
    Fins,
}

impl Need {
    /// The group the need is listed under.
    pub fn group(&self) -> Group {
        match self.kind {
            NeedKind::Tube { .. } | NeedKind::Nose { .. } | NeedKind::Transition { .. } | NeedKind::Coupler { .. } | NeedKind::Bulkhead { .. } => {
                Group::Airframe
            }
            NeedKind::InnerTube { .. } | NeedKind::Ring { .. } => Group::MotorMount,
            NeedKind::Chute { .. } | NeedKind::Streamer { .. } | NeedKind::ShockCord { .. } => Group::Recovery,
            NeedKind::Fins { .. } => Group::Fins,
        }
    }
}

/// Motor mount tube sizes, mm.
const MOTOR_SIZES: [u32; 8] = [13, 18, 24, 29, 38, 54, 75, 98];

/// The motor size (mm) of a tube with inner diameter `id` m: the nearest standard size within 2 mm.
fn motor_mm(id: f64) -> Option<u32> {
    let mm = id * 1000.0;
    MOTOR_SIZES.into_iter().min_by(|a, b| (f64::from(*a) - mm).abs().total_cmp(&(f64::from(*b) - mm).abs())).filter(|s| (f64::from(*s) - mm).abs() <= 2.0)
}

/// When a deployment happens, as one sortable number (earlier is smaller).
fn deploy_order(d: &Deployment) -> f64 {
    let class = match d.event {
        DeployEvent::Apogee | DeployEvent::Ejection | DeployEvent::TimeFromLaunch | DeployEvent::TiltAbove(_) => 0.0,
        DeployEvent::Altitude(a) => 1e4 + (1e6 - a),
        DeployEvent::SpeedBelow(_) => 1e7,
    };
    class + d.delay
}

/// Every sourced part of `rocket`, in station order: axial parts fore to aft, each followed by its internals, then radials.
pub fn needs(rocket: &Rocket) -> Vec<Need> {
    let deploys: Vec<f64> = rocket
        .internals()
        .iter()
        .filter_map(|p| if let InternalKind::Parachute { deploy, .. } = &p.kind { Some(deploy_order(deploy)) } else { None })
        .collect();
    let mut out = Vec::new();
    for part in rocket.parts() {
        let thick = part.thickness;
        let kind = match &part.kind {
            PartKind::NoseCone { shape, length, diameter, .. } => Some(NeedKind::Nose { od: *diameter, length: *length, shape: *shape }),
            PartKind::BodyTube { length, diameter } => {
                Some(NeedKind::Tube { od: *diameter, wall: thick, length: *length, material: part.material.key().to_string() })
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                Some(NeedKind::Transition { fore: *fore_diameter, aft: *aft_diameter, length: *length })
            }
        };
        out.extend(kind.map(|kind| Need { part: part.id, label: part.display_name(), parent: None, kind }));
        let mut inside: Vec<_> = rocket.internals_of(part.id).collect();
        inside.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        for internal in inside {
            let Some(res) = rocket.resolved(internal.id) else {
                continue;
            };
            let kind = match &internal.kind {
                InternalKind::InnerTube { outer_diameter, thickness, length, .. } => {
                    Some(NeedKind::InnerTube { od: *outer_diameter, wall: *thickness, length: *length, motor_mm: motor_mm(res.inner_diameter) })
                }
                InternalKind::Coupler { thickness, length, .. } => Some(NeedKind::Coupler { od: res.outer_diameter, wall: *thickness, length: *length }),
                InternalKind::CenteringRing { thickness, .. } => Some(NeedKind::Ring {
                    od: res.outer_diameter,
                    id: res.inner_diameter,
                    thickness: *thickness,
                    material: internal.material.key().to_string(),
                }),
                InternalKind::Bulkhead { thickness, .. } => {
                    Some(NeedKind::Bulkhead { od: res.outer_diameter, thickness: *thickness, material: internal.material.key().to_string() })
                }
                InternalKind::Parachute { diameter, cd, packed_length, deploy, .. } => {
                    let mine = deploy_order(deploy);
                    Some(NeedKind::Chute {
                        diameter: *diameter,
                        cd: *cd,
                        packed_diameter: res.outer_diameter,
                        packed_length: *packed_length,
                        drogue: deploys.iter().any(|d| *d > mine),
                        bore: rocket.inner_diameter_at(part.id, internal.offset + res.length / 2.0),
                    })
                }
                InternalKind::Streamer { length, width, .. } => Some(NeedKind::Streamer { length: *length, width: *width }),
                InternalKind::ShockCord { length, .. } => Some(NeedKind::ShockCord { length: *length }),
                _ => None,
            };
            out.extend(kind.map(|kind| Need { part: internal.id, label: internal.display_name(), parent: Some(part.id), kind }));
            out.extend(bay_closures(rocket, internal.id).into_iter().map(|(id, _, kind)| Need {
                part: id,
                label: closure_label(rocket, id),
                parent: Some(part.id),
                kind,
            }));
        }
    }
    for radial in rocket.radials() {
        let thickness = match &radial.kind {
            RadialKind::FinSet { thickness, .. } | RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. } => *thickness,
            _ => continue,
        };
        let kind = NeedKind::Fins { count: u32::from(radial.count), thickness, material: radial.material.key().to_string() };
        out.push(Need { part: radial.id, label: radial.display_name(), parent: Some(radial.parent), kind });
    }
    out
}

/// The closure discs of avionics bay coupler `coupler`: a plug at the bore for every closed end and a cap at the outer diameter on a
/// stepped one, fore to aft, each with the id it is sourced under (see [`bowshock_model::bay_closure_id`]).
pub fn bay_discs(rocket: &Rocket, coupler: PartId) -> Vec<(PartId, BayPiece)> {
    let discs = rocket.bay_pieces(coupler).into_iter().filter(|p| matches!(p.kind, BayPieceKind::Plug | BayPieceKind::Cap));
    discs.filter_map(|p| Some((bay_closure_id(coupler, p.side?, p.kind == BayPieceKind::Cap), p))).collect()
}

/// "Fore plug", "Aft cap": the name of a closure disc.
fn closure_name(p: &BayPiece) -> String {
    let side = if p.side == Some(BaySide::Fore) { "Fore" } else { "Aft" };
    format!("{side} {}", if p.kind == BayPieceKind::Plug { "plug" } else { "cap" })
}

/// What a bay's closure discs need: bulkheads of their diameters, thicknesses and the bay's closure material, with the name of each
/// ("Fore plug", "Aft cap"). Rods and hardware are not required: the catalog has no category that fits them, so there is nothing
/// to match them to.
pub fn bay_closures(rocket: &Rocket, coupler: PartId) -> Vec<(PartId, String, NeedKind)> {
    bay_discs(rocket, coupler)
        .into_iter()
        .map(|(id, p)| {
            // To the micrometre: the faces of an end's disc are stations that differ by rounding noise.
            let kind = NeedKind::Bulkhead { od: p.diameter, thickness: (p.length() * 1e6).round() / 1e6, material: p.material.key().to_string() };
            (id, closure_name(&p), kind)
        })
        .collect()
}

/// The display name of the bay closure `id`: its coupler's name and the closure's ("Coupler · Fore plug"); empty if `id` is none.
pub fn closure_label(rocket: &Rocket, id: PartId) -> String {
    let (Some((coupler, ..)), Some(disc)) = (bay_closure_of(id), rocket.bay_closure(id)) else { return String::new() };
    let name = rocket.internal(coupler).map(|p| p.display_name()).unwrap_or_default();
    format!("{name} \u{b7} {}", closure_name(&disc))
}

#[cfg(test)]
mod tests {
    use bowshock_model::{Bay, Closure, MaterialId, NoseShape};

    use super::*;

    fn rocket_with_coupler() -> (Rocket, PartId) {
        let mut rocket = Rocket::default();
        rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
        let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
        let coupler = rocket.attach_internal(tube, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        (rocket, coupler)
    }

    #[test]
    fn a_bay_needs_its_closures_as_bulkheads_after_its_coupler() {
        let (mut rocket, coupler) = rocket_with_coupler();
        let plain = needs(&rocket);
        assert!(plain.iter().all(|n| !matches!(n.kind, NeedKind::Bulkhead { .. })), "a plain coupler needs only itself");

        assert!(rocket.set_bay(coupler, Bay::default_for(0.07)));
        let all = needs(&rocket);
        let at = all.iter().position(|n| n.part == coupler).expect("the coupler");
        let size = rocket.resolved(coupler).unwrap();
        let closures = &all[at + 1..at + 5];
        // Both ends stepped: plug (bore, 1/4") and cap (outer diameter, 1/8") each, fore to aft.
        let want = [(size.inner_diameter, 0.00635), (size.outer_diameter, 0.0032), (size.inner_diameter, 0.00635), (size.outer_diameter, 0.0032)];
        let slots = [(BaySide::Fore, false), (BaySide::Fore, true), (BaySide::Aft, false), (BaySide::Aft, true)];
        for (need, ((od, thickness), (side, cap))) in closures.iter().zip(want.into_iter().zip(slots)) {
            assert_eq!(need.part, bay_closure_id(coupler, side, cap));
            assert_eq!(bay_closure_of(need.part), Some((coupler, side, cap)));
            assert_eq!(need.parent, all[at].parent);
            assert_eq!(need.group(), Group::Airframe);
            let NeedKind::Bulkhead { od: got_od, thickness: got_t, material } = &need.kind else { panic!("{:?}", need.kind) };
            assert!((got_od - od).abs() < 1e-9 && (got_t - thickness).abs() < 1e-9, "{:?}", need.kind);
            assert_eq!(material, MaterialId::BIRCH_PLYWOOD.key());
        }
        assert_eq!(closures[0].label, format!("{} \u{b7} Fore plug", all[at].label));
        assert_eq!(closures[3].label, format!("{} \u{b7} Aft cap", all[at].label));
        assert_eq!(all.len(), plain.len() + 4, "rods and hardware are not needs");
        assert!(all.iter().filter(|n| bay_closure_of(n.part).is_none()).all(|n| rocket.part(n.part).is_some() || rocket.internal(n.part).is_some()));

        // A flat end has just a plug; an open end nothing.
        let mut bay = rocket.bay(coupler).unwrap().clone();
        bay.fore.closure = Closure::Flat { thickness: 0.006 };
        bay.aft.closure = Closure::Open;
        assert!(rocket.set_bay(coupler, bay));
        assert_eq!(needs(&rocket).len(), plain.len() + 1);
    }
}
