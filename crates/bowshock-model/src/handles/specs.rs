//! The handles each part type offers.

use super::{Dim, HandleKind, HandleSpec, HandleView};
use crate::geometry::{PartKind, RadialKind};
use crate::internal::{InternalKind, PartRef};
use crate::{PartId, Rocket};

const fn spec(dim: Dim, primary: bool, view: HandleView) -> HandleSpec {
    let kind = match dim {
        Dim::Cant | Dim::Angle => HandleKind::Angular,
        Dim::Shape | Dim::FilletRadius => HandleKind::Curve,
        _ => HandleKind::Linear,
    };
    HandleSpec { dim, kind, primary, view }
}

impl Rocket {
    /// The handles of part `id`, primary ones first as listed in the DirectEdit table. Shoulder length and diameter and a
    /// fin's fillet radius are secondary: shown in Cutaway or with `Alt`.
    pub fn handle_specs(&self, id: PartId) -> Vec<HandleSpec> {
        use HandleView::{Aft, Inside, Side};
        if let Some((_, sub)) = self.scratch_of(id) {
            return sub.handle_specs(id);
        }
        let Some(part) = self.kind_of(id) else {
            return Vec::new();
        };
        match part {
            PartRef::Axial(p) => match &p.kind {
                PartKind::NoseCone { shape, .. } => {
                    let mut v = vec![
                        spec(Dim::Length, true, Side),
                        spec(Dim::Diameter, true, Side),
                        spec(Dim::Wall, false, Inside),
                        spec(Dim::ShoulderLength, false, Inside),
                        spec(Dim::ShoulderDiameter, false, Inside),
                    ];
                    if shape.parameter().is_some() {
                        v.push(spec(Dim::Shape, false, Side));
                    }
                    v
                }
                PartKind::BodyTube { .. } => {
                    vec![spec(Dim::Length, true, Side), spec(Dim::ForeLength, true, Side), spec(Dim::Diameter, true, Side), spec(Dim::Wall, false, Inside)]
                }
                PartKind::Transition { .. } => vec![
                    spec(Dim::ForeDiameter, true, Side),
                    spec(Dim::Diameter, true, Side),
                    spec(Dim::Length, true, Side),
                    spec(Dim::ForeLength, true, Side),
                    spec(Dim::Wall, false, Inside),
                    spec(Dim::ForeShoulderLength, false, Inside),
                    spec(Dim::ForeShoulderDiameter, false, Inside),
                    spec(Dim::ShoulderLength, false, Inside),
                    spec(Dim::ShoulderDiameter, false, Inside),
                ],
            },
            PartRef::Radial(r) => {
                let aft = [spec(Dim::Thickness, false, Aft), spec(Dim::Cant, false, Aft), spec(Dim::Angle, false, Aft)];
                match &r.kind {
                    RadialKind::FinSet { .. } => {
                        let mut v = vec![
                            spec(Dim::Span, true, Side),
                            spec(Dim::RootChord, true, Side),
                            spec(Dim::TipChord, true, Side),
                            spec(Dim::Sweep, true, Side),
                            spec(Dim::Position, true, Side),
                        ];
                        v.extend(aft);
                        v.push(spec(Dim::FilletRadius, false, Side));
                        v
                    }
                    RadialKind::EllipticalFin { .. } => {
                        let mut v = vec![spec(Dim::Span, true, Side), spec(Dim::RootChord, true, Side), spec(Dim::Position, true, Side)];
                        v.extend(aft);
                        v.push(spec(Dim::FilletRadius, false, Side));
                        v
                    }
                    RadialKind::FreeformFin { points, .. } => {
                        let mut v: Vec<HandleSpec> = (0..points.len()).map(|i| spec(Dim::Vertex(i), true, Side)).collect();
                        v.push(spec(Dim::Position, true, Side));
                        v.extend(aft);
                        v.push(spec(Dim::FilletRadius, false, Side));
                        v
                    }
                    RadialKind::LaunchLug { .. } => vec![spec(Dim::Position, true, Side), spec(Dim::Length, true, Side), spec(Dim::Angle, false, Aft)],
                    RadialKind::RailButton { .. } => vec![spec(Dim::Position, true, Side), spec(Dim::Height, false, Side), spec(Dim::Angle, false, Aft)],
                    RadialKind::Pod { .. } => vec![spec(Dim::Position, true, Side), spec(Dim::Gap, true, Side), spec(Dim::Angle, true, Aft)],
                }
            }
            PartRef::Internal(i) => match &i.kind {
                InternalKind::InnerTube { motor_mount, .. } => {
                    let mut v = vec![spec(Dim::Length, true, Inside), spec(Dim::ForeLength, true, Inside), spec(Dim::Position, true, Inside)];
                    if *motor_mount {
                        v.push(spec(Dim::Overhang, true, Inside));
                    }
                    v.extend([spec(Dim::Diameter, true, Inside), spec(Dim::Wall, false, Inside)]);
                    v
                }
                InternalKind::Coupler { .. } => vec![
                    spec(Dim::Length, true, Inside),
                    spec(Dim::ForeLength, true, Inside),
                    spec(Dim::Position, true, Inside),
                    spec(Dim::Wall, false, Inside),
                ],
                InternalKind::Bulkhead(_) => {
                    let mut v = vec![spec(Dim::Position, true, Inside), spec(Dim::Thickness, true, Inside)];
                    // The hole of a ring is dragged, never a solid disc's.
                    if self.is_ring(id) {
                        v.push(spec(Dim::InnerDiameter, false, Inside));
                    }
                    v
                }
                InternalKind::Parachute { .. } | InternalKind::ShockCord { .. } => {
                    vec![spec(Dim::Position, true, Inside), spec(Dim::PackedLength, false, Inside)]
                }
                InternalKind::Streamer { .. } => vec![spec(Dim::Position, true, Inside)],
                InternalKind::MassComponent { .. } => vec![spec(Dim::Position, true, Inside), spec(Dim::Length, false, Inside)],
                InternalKind::EjectionCharge { .. } => vec![spec(Dim::Position, true, Inside)],
            },
        }
    }

    /// The label of `dim` on part `id` ("AFT DIAMETER" on a transition).
    pub fn dim_label(&self, id: PartId, dim: Dim) -> String {
        match (self.part(id).map(|p| &p.kind), dim) {
            (Some(PartKind::Transition { .. }), Dim::Diameter) => "AFT DIAMETER".into(),
            (Some(PartKind::NoseCone { .. }), Dim::Diameter) => "BASE DIAMETER".into(),
            _ => dim.label(),
        }
    }
}
