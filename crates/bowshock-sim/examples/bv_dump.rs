//! Validation helper (not part of the scorecard): flies the named fixtures exactly as the scorecard does and writes each one's ascent trajectory and summary.
//! Run: `cargo run --release -p bowshock-sim --example bv_dump -- <outdir> <fixture.json relative to the flights folder>...`

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use std::fmt::Write as _;

use bowshock_motors::MotorDb;
use bowshock_sim::simulate;
use scorecard::flights;
use serde_json::{json, Value};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = std::path::PathBuf::from(args.next().expect("usage: bv_dump <outdir> <fixture>..."));
    std::fs::create_dir_all(&out).expect("create the output directory");
    let db = MotorDb::bundled();
    let mut all = Vec::new();
    for name in args {
        let f: Value = serde_json::from_slice(&std::fs::read(flights::dir().join(&name)).expect("read the fixture")).expect("fixture json");
        let id = f["id"].as_str().expect("fixture id").to_string();
        let input = match flights::input_for(&f, &db, None) {
            Ok(i) => i,
            Err(e) => {
                all.push(json!({"id": id, "error": e}));
                continue;
            }
        };
        let r = simulate(&input);
        let mut csv = String::from("t,alt,vz,speed,mach,gamma,thrust,drag,mass\n");
        for s in r.trajectory.samples.iter() {
            let _ = writeln!(
                csv,
                "{:.4},{:.3},{:.4},{:.4},{:.5},{:.5},{:.3},{:.4},{:.5}",
                s.t, s.altitude, s.vertical_velocity, s.speed, s.mach, s.flight_path_angle, s.thrust, s.drag, s.mass
            );
        }
        std::fs::write(out.join(format!("{id}.csv")), csv).expect("write the trajectory");
        let motor = input.vehicle.stages.iter().find_map(|s| s.motor.as_ref()).expect("a motor");
        all.push(json!({
            "id": id,
            "dry_mass": input.vehicle.stages.iter().map(|s| s.dry.mass).sum::<f64>(),
            "dry_cg": input.vehicle.stages.first().map(|s| s.dry.cg),
            "prop_mass": motor.curve.propellant_mass,
            "motor_mass": motor.curve.total_mass,
            "impulse": motor.curve.total_impulse(),
            "burn": motor.curve.points.last().map_or(0.0, |p| p.0),
            "rail": input.launch.rail_length,
            "angle": input.launch.angle_from_vertical,
            "ground_T": input.launch.ground_temperature,
            "apogee": r.summary.apogee,
            "vmax": r.summary.max_velocity,
            "max_mach": r.summary.max_mach,
            "time_to_apogee": r.summary.time_to_apogee,
            "summary_debug": format!("{:?}", r.summary),
        }));
    }
    std::fs::write(out.join("summary.json"), serde_json::to_string_pretty(&all).expect("json")).expect("write summary.json");
}
