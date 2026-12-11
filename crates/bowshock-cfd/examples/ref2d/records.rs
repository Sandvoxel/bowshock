//! JSON records of the specs and the example bodies.

use super::*;

// The example rocket of the app (`assets/examples/hpr_l1_cert.bowshock`) as `analyze/cfd/plan.rs::plan` maps it (the app crate is not a dependency here).

pub fn nose_json(n: &NoseSpec) -> Value {
    let shape = match n.shape {
        NoseShape::Cone => json!({"Cone": {}}),
        NoseShape::TangentOgive => json!({"TangentOgive": {}}),
        NoseShape::Power { n } => json!({"Power": {"n": n}}),
        NoseShape::Parabolic { k } => json!({"Parabolic": {"k": k}}),
        NoseShape::Haack { c } => json!({"Haack": {"c": c}}),
        other => json!({ "Other": format!("{other:?}") }),
    };
    json!({"shape": shape, "length": n.length, "diameter": n.diameter})
}

pub fn body_json(b: &BodySpec) -> Value {
    let aft: Vec<Value> = b
        .aft
        .iter()
        .map(|a| match a {
            AftSpec::Tube { length } => json!({"Tube": {"length": length}}),
            AftSpec::Transition { length, aft_diameter } => json!({"Transition": {"length": length, "aft_diameter": aft_diameter}}),
            AftSpec::Step { aft_diameter } => json!({"Step": {"aft_diameter": aft_diameter}}),
        })
        .collect();
    json!({"nose": nose_json(&b.nose), "aft": aft})
}

pub fn fins_json(f: &FinSpec) -> Value {
    json!({
        "count": f.count, "root_chord": f.root_chord, "tip_chord": f.tip_chord, "span": f.span, "sweep": f.sweep, "thickness": f.thickness,
        "roughness": f.roughness, "root_te_to_base": f.root_te_to_base, "profile": format!("{:?}", f.profile),
    })
}

pub fn atmosphere_json(a: &Atmosphere) -> Value {
    match *a {
        Atmosphere::Isa { altitude_m } => json!({"isa_altitude_m": altitude_m}),
        Atmosphere::Explicit { temperature_k, pressure_pa } => json!({"temperature_k": temperature_k, "pressure_pa": pressure_pa}),
    }
}

pub fn motor_json(m: &MotorSpec) -> Value {
    json!({"exit_diameter": m.exit_diameter, "exit_mach": m.exit_mach, "exit_pressure_pa": m.exit_pressure_pa, "total_temperature_k": m.total_temperature_k})
}

pub fn tube_body(nose: f64, d: f64, tube: f64) -> BodySpec {
    BodySpec { nose: NoseSpec { shape: NoseShape::TangentOgive, length: nose, diameter: d }, aft: vec![AftSpec::Tube { length: tube }] }
}

/// G3 body: tangent ogive 0.30 x 0.10 m and a 0.60 m tube (`tests/viscous.rs::g3_spec`).
pub fn g3_body() -> BodySpec {
    tube_body(0.30, 0.10, 0.60)
}

/// `tests/viscous.rs::spec`: G3 body + 0.10 m transition to 80 mm.
pub fn transition_body() -> BodySpec {
    BodySpec {
        nose: NoseSpec { shape: NoseShape::TangentOgive, length: 0.30, diameter: 0.10 },
        aft: vec![AftSpec::Tube { length: 0.60 }, AftSpec::Transition { length: 0.10, aft_diameter: 0.08 }],
    }
}

pub fn arcas_body() -> BodySpec {
    BodySpec {
        nose: NoseSpec { shape: NoseShape::TangentOgive, length: arcas::NOSE_LENGTH, diameter: arcas::BODY_DIAMETER },
        aft: vec![AftSpec::Tube { length: arcas::TUBE_LENGTH }, AftSpec::Transition { length: arcas::BOATTAIL_LENGTH, aft_diameter: arcas::BASE_DIAMETER }],
    }
}

/// `tests/long_body.rs::two_stage(46.0)`: 38.1 mm sustainer on a 54 mm booster, 46 diameters.
pub fn two_stage_body() -> BodySpec {
    const D: f64 = 0.0381;
    let (nose, tube, transition, total) = (5.0, 14.0, 1.3, 46.0);
    BodySpec {
        nose: NoseSpec { shape: NoseShape::TangentOgive, length: nose * D, diameter: D },
        aft: vec![
            AftSpec::Tube { length: tube * D },
            AftSpec::Transition { length: transition * D, aft_diameter: 0.054 },
            AftSpec::Tube { length: (total - nose - tube - transition) * D },
        ],
    }
}

/// Tunnel flow at `mach` from the stagnation temperature and the Reynolds number per metre (`tests/validation.rs::tunnel`).
pub fn tunnel(mach: f64, t0: f64, re_per_m: f64) -> Atmosphere {
    let t = t0 / (1.0 + 0.2 * mach * mach);
    let a = (1.4 * R_AIR * t).sqrt();
    let mu = 1.716e-5 * (t / 273.15).powf(1.5) * (273.15 + 110.4) / (t + 110.4);
    let rho = re_per_m * mu / (mach * a);
    Atmosphere::Explicit { temperature_k: t, pressure_pa: rho * R_AIR * t }
}
