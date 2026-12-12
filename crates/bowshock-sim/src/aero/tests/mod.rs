use super::fin::{round_edge_cd, NACA_NOSE_RADIUS};
use super::fin_lift::supersonic_k;
use super::tables::{fleeman_base_cd, roughness_correction, skin_cf, stagnation_cd};
use super::*;
use crate::vehicle::*;
use std::f64::consts::PI;

mod afterbody;
mod drag;
mod fin_lift;
mod nose;
mod stability;

/// Reynolds number per metre of sea-level air (340 m/s, 1.5e-5 m^2/s) at `mach`: the flow the normal-force tests fly in.
fn re(mach: f64) -> f64 {
    mach * 340.0 / 1.5e-5
}

pub(super) fn re_for_tests(mach: f64) -> f64 {
    re(mach)
}

/// Estes Alpha III-like: 18.7 mm body, 0.3 m long (nose 0.1 m), 3 trapezoidal fins.
fn alpha_like() -> Vehicle {
    let r = 0.0093;
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![
            BodySegment {
                station: 0.0,
                length: 0.07,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(NoseShape::TangentOgive),
                tip_radius: 0.0,
                roughness: 20e-6,
                aft_bore_radius: 0.0,
            },
            BodySegment {
                station: 0.07,
                length: 0.26,
                fore_radius: r,
                aft_radius: r,
                kind: BodyKind::Tube,
                tip_radius: 0.0,
                roughness: 20e-6,
                aft_bore_radius: 0.0,
            },
        ],
        tube_fins: vec![],
        fin_sets: vec![FinSet {
            count: 3,
            station: 0.26,
            body_radius: r,
            root_chord: 0.07,
            tip_chord: 0.03,
            span: 0.045,
            sweep: 0.03,
            thickness: 0.0016,
            cross_section: FinCrossSection::Rounded,
            cant: 0.0,
            roughness: 20e-6,
            planform: FinPlanform::Trapezoidal,
            angles: Vec::new(),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
            le_radius: 0.0,
        }],
        protuberances: vec![Protuberance::LaunchLug { station: 0.15, length: 0.02, outer_diameter: 0.005, inner_diameter: 0.004 }],
        stages: vec![],
        labels: Labels::default(),
    }
}

fn nose_only(shape: NoseShape, r: f64, fineness: f64) -> Vehicle {
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: 2.0 * r * fineness,
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(shape),
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        tube_fins: vec![],
        fin_sets: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    }
}

/// 3:1 ogive, 10 cal body, four trapezoidal fins on a 50 mm airframe.
pub(super) fn typical() -> Vehicle {
    let r = 0.025;
    let mut v = alpha_like();
    v.reference_diameter = 2.0 * r;
    v.body = vec![
        BodySegment {
            station: 0.0,
            length: 0.15,
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(NoseShape::TangentOgive),
            tip_radius: 0.0,
            roughness: 10e-6,
            aft_bore_radius: 0.0,
        },
        BodySegment {
            station: 0.15,
            length: 0.5,
            fore_radius: r,
            aft_radius: r,
            kind: BodyKind::Tube,
            tip_radius: 0.0,
            roughness: 10e-6,
            aft_bore_radius: 0.0,
        },
    ];
    v.fin_sets = vec![FinSet {
        count: 4,
        station: 0.55,
        body_radius: r,
        root_chord: 0.1,
        tip_chord: 0.05,
        span: 0.06,
        sweep: 0.04,
        thickness: 0.002,
        cross_section: FinCrossSection::Rounded,
        cant: 0.0,
        roughness: 10e-6,
        planform: FinPlanform::Trapezoidal,
        angles: Vec::new(),
        parent: 0,
        bodies: 1,
        mid_chord_cos: None,
        root_extent: None,
        le_radius: 0.0,
    }];
    v.protuberances = vec![];
    v
}
