//! Integration tests: full flights of an H128W-class rocket.

use bowshock_sim::*;

mod basics;
mod branches;
mod drag_table;
mod ground;
mod sampling;
mod staging;

/// Approximate Aerotech H128W: 176 N s, ~1.4 s burn (hand table), 38 mm x 0.2 m, 0.115 kg propellant.
fn h128() -> ThrustCurve {
    ThrustCurve {
        points: vec![(0.0, 0.0), (0.04, 190.0), (0.1, 170.0), (0.3, 140.0), (0.7, 125.0), (1.1, 105.0), (1.35, 60.0), (1.45, 0.0)],
        propellant_mass: 0.105,
        total_mass: 0.230,
        length: 0.205,
        diameter: 0.038,
        nozzle_diameter: None,
    }
}

fn rocket() -> Vehicle {
    let r = 0.038;
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![
            BodySegment {
                station: 0.0,
                length: 0.30,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(NoseShape::TangentOgive),
                tip_radius: 0.0,
                roughness: 30e-6,
                aft_bore_radius: 0.0,
            },
            BodySegment {
                station: 0.30,
                length: 0.80,
                fore_radius: r,
                aft_radius: r,
                kind: BodyKind::Tube,
                tip_radius: 0.0,
                roughness: 30e-6,
                aft_bore_radius: 0.0,
            },
        ],
        tube_fins: vec![],
        fin_sets: vec![FinSet {
            count: 4,
            station: 0.93,
            body_radius: r,
            root_chord: 0.17,
            tip_chord: 0.07,
            span: 0.10,
            sweep: 0.09,
            thickness: 0.003,
            cross_section: FinCrossSection::Rounded,
            cant: 0.0,
            roughness: 30e-6,
            planform: FinPlanform::Trapezoidal,
            angles: Vec::new(),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
            le_radius: 0.0,
        }],
        protuberances: vec![Protuberance::RailButton { station: 0.8, height: 0.008, diameter: 0.009 }],
        stages: vec![StageMass {
            // Airframe without motor: 1.3 kg total at pad with the motor (0.23 kg).
            dry: MassProps { mass: 1.07, cg: 0.62, i_long: 0.1, i_rot: 0.0008 },
            fore_station: 0.0,
            aft_station: 1.10,
            motor: Some(StageMotor {
                curve: h128(),
                mount_aft_station: 1.10,
                ignition: Timing::LAUNCH,
                ejection_delay: Some(9.0),
                tilt_lockout: None,
                lateral_r2: 0.0,
                cluster: Vec::new(),
            }),
            separation: Timing::BURNOUT,
        }],
        labels: Default::default(),
    }
}

fn input() -> SimInput {
    let launch = Launch { rail_length: 1.5, wind_speed: 2.0, wind_from: 1.0, ..Launch::default() };
    let recovery = vec![RecoveryDevice { name: "Main".into(), stage: 0, cd_area: 0.9, deploy: Deploy::Ejection, delay: 0.0 }];
    SimInput::new(rocket(), launch, recovery)
}
