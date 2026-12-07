//! The design → requirements step: what each sourced part of a rocket needs from a product.

use bowshock_model::{DeployEvent, Deployment, InternalKind, NoseShape, PartId, PartKind, RadialKind, Rocket};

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
