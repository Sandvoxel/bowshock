//! The 2D reference fixture (`fixtures/ref2d.json`) and its parsing.

use super::runner::{FacadeCase, Numbers, PlateCase, PlateStation};
use bowshock_cfd::{AftSpec, Atmosphere, BodySpec, MotorSpec, NoseShape, NoseSpec, Resolution};
use serde_json::Value;
use std::sync::LazyLock;

pub static FIXTURE: LazyLock<Value> = LazyLock::new(|| {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures/ref2d.json");
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("fixture {path}: {e} (regenerate with ref2d-jobs.sh, private validation tooling)"));
    let v: Value = serde_json::from_str(&text).expect("ref2d.json is JSON");
    assert_eq!(v["schema"], 1, "unknown fixture schema");
    v
});

pub fn fixture() -> &'static Value {
    &FIXTURE
}

pub fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

pub fn opt(v: &Value) -> Option<f64> {
    v.as_f64()
}

pub fn s(v: &Value) -> String {
    v.as_str().unwrap_or_else(|| panic!("expected a string, got {v}")).to_string()
}

pub fn parse_body(v: &Value) -> BodySpec {
    let n = &v["nose"];
    let shape = {
        let sh = &n["shape"];
        if sh.get("TangentOgive").is_some() {
            NoseShape::TangentOgive
        } else if sh.get("Cone").is_some() {
            NoseShape::Cone
        } else if let Some(p) = sh.get("Power") {
            NoseShape::Power { n: num(&p["n"]) }
        } else if let Some(p) = sh.get("Parabolic") {
            NoseShape::Parabolic { k: num(&p["k"]) }
        } else if let Some(p) = sh.get("Haack") {
            NoseShape::Haack { c: num(&p["c"]) }
        } else {
            panic!("nose shape {sh} is not in the fixture schema")
        }
    };
    let aft = v["aft"]
        .as_array()
        .expect("aft")
        .iter()
        .map(|a| {
            if let Some(t) = a.get("Tube") {
                AftSpec::Tube { length: num(&t["length"]) }
            } else if let Some(t) = a.get("Transition") {
                AftSpec::Transition { length: num(&t["length"]), aft_diameter: num(&t["aft_diameter"]) }
            } else {
                panic!("aft segment {a} is not in the fixture schema")
            }
        })
        .collect();
    BodySpec { nose: NoseSpec { shape, length: num(&n["length"]), diameter: num(&n["diameter"]) }, aft }
}

pub fn parse_atmosphere(v: &Value) -> Option<Atmosphere> {
    if v.is_null() {
        None
    } else if let Some(h) = v.get("isa_altitude_m") {
        Some(Atmosphere::Isa { altitude_m: num(h) })
    } else {
        Some(Atmosphere::Explicit { temperature_k: num(&v["temperature_k"]), pressure_pa: num(&v["pressure_pa"]) })
    }
}

pub fn parse_motor(v: &Value) -> Option<MotorSpec> {
    (!v.is_null()).then(|| MotorSpec {
        exit_diameter: num(&v["exit_diameter"]),
        exit_mach: num(&v["exit_mach"]),
        exit_pressure_pa: num(&v["exit_pressure_pa"]),
        total_temperature_k: num(&v["total_temperature_k"]),
    })
}

pub fn parse_numbers(n: &Value) -> Numbers {
    Numbers {
        cd_total: num(&n["cd_solver_total"]),
        cd_nose: num(&n["cd_nose"]),
        cd_aft: n["cd_aft"].as_array().map(|a| a.iter().map(num).collect()).unwrap_or_default(),
        cd_friction: opt(&n["cd_friction"]),
        cd_base: opt(&n["cd_base_solver"]),
        cp_base: opt(&n["cp_base"]),
        y_plus_max: opt(&n["y_plus_max"]),
        iterations: n["iterations"].as_u64().unwrap_or(0) as usize,
        stop_reason: n["stop_reason"].as_str().unwrap_or("").to_string(),
    }
}

pub fn parse_facade(c: &Value) -> FacadeCase {
    let i = &c["inputs"];
    let resolution = match i["resolution"].as_str().expect("resolution") {
        "coarse" => Resolution::Coarse,
        "medium" => Resolution::Medium,
        other => panic!("resolution {other} is not in the fixture schema"),
    };
    FacadeCase {
        id: s(&c["id"]),
        group: s(&c["group"]),
        mach: num(&i["mach"]),
        rans: i["equations"] == "rans",
        resolution,
        wake_base: i["wake"] == "base",
        body: parse_body(&i["body"]),
        atmosphere: parse_atmosphere(&i["atmosphere"]),
        roughness_m: num(&i["roughness_m"]),
        drag_tolerance: opt(&i["drag_tolerance"]),
        motor: parse_motor(&i["motor"]),
        reference: parse_numbers(&c["numbers"]),
        wall_s: num(&c["wall_s"]),
    }
}

/// The facade cases of the fixture that carry `gate`.
pub fn facade_cases(gate: &str) -> Vec<FacadeCase> {
    let all = fixture()["cases"].as_array().expect("cases");
    all.iter().filter(|c| c["inputs"]["kind"] == "facade" && c["gates"].as_array().is_some_and(|g| g.iter().any(|x| x == gate))).map(parse_facade).collect()
}

pub fn plate_cases() -> Vec<PlateCase> {
    fixture()["cases"]
        .as_array()
        .expect("cases")
        .iter()
        .filter(|c| c["inputs"]["kind"] == "plate")
        .map(|c| {
            let i = &c["inputs"];
            PlateCase {
                id: s(&c["id"]),
                name: s(&i["case"]),
                stations: c["numbers"]["stations"]
                    .as_array()
                    .expect("stations")
                    .iter()
                    .map(|st| PlateStation {
                        x: num(&st["x"]),
                        cf: num(&st["cf"]),
                        reference: num(&st["reference"]),
                        y_plus: opt(&st["y_plus"]),
                        gated: st["gated"] == true,
                    })
                    .collect(),
            }
        })
        .collect()
}

pub fn cases_of_kind(kind: &str) -> Vec<&'static Value> {
    fixture()["cases"].as_array().expect("cases").iter().filter(|c| c["inputs"]["kind"] == kind).collect()
}
