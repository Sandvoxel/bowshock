//! The scorecard's own flight of the fixtures whose logs carry an accelerometer, written out for `tools/flight-comparison/coast-logs/boost_thrust.py`
//! (the thrust the logged acceleration implies against the curve Bowshock flies; `docs/research/boost-speed.md`).
//!
//! ```text
//! cargo run --release -p bowshock-sim --example boost_dump -- <outdir>
//! ```
//!
//! Per fixture: `<id>.csv` (the ascent: time, height, speeds, path angle, thrust with the ambient-pressure term, drag, mass), `<id>.motor.csv` (the thrust curve as
//! flown, at the certified impulse and the curve's reference pressure) and one row of `meta.json` (masses, impulse, burn time, rail, site).

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use std::fmt::Write as _;

use bowshock_motors::MotorDb;
use bowshock_sim::simulate;
use scorecard::flights;
use serde_json::{json, Value};

/// The fixtures the script reads: the weighed HMC Adventurer's four flights of June 2022, Prometheus (sourced mass) and Hyperion-II (the file's mass).
const FLIGHTS: [&str; 6] = [
    "hmc-adventurer-2022-j530-a.json",
    "hmc-adventurer-2022-j530-b.json",
    "hmc-adventurer-2022-j570w.json",
    "hmc-adventurer-2022-j825r.json",
    "ork/hyperion-ii.json",
    "ork/wert-prometheus-2022.json",
];

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("usage: boost_dump <outdir>"));
    std::fs::create_dir_all(&out).expect("create the output directory");
    let db = MotorDb::bundled();
    let mut all = Vec::new();
    for name in FLIGHTS {
        let f: Value = serde_json::from_slice(&std::fs::read(flights::dir().join(name)).expect("read the fixture")).expect("fixture json");
        let id = f["id"].as_str().expect("fixture id");
        let input = flights::input_for(&f, &db, None).unwrap_or_else(|e| panic!("{id}: {e}"));
        let r = simulate(&input);
        let mut csv = String::from("t,alt,vz,speed,mach,gamma,thrust,drag,mass\n");
        for s in r.trajectory.samples.iter().filter(|s| s.t <= r.summary.time_to_apogee) {
            let _ = writeln!(
                csv,
                "{:.4},{:.3},{:.4},{:.4},{:.5},{:.5},{:.3},{:.4},{:.5}",
                s.t, s.altitude, s.vertical_velocity, s.speed, s.mach, s.flight_path_angle, s.thrust, s.drag, s.mass
            );
        }
        std::fs::write(out.join(format!("{id}.csv")), csv).expect("write the trajectory");
        let motor = input.vehicle.stages.iter().find_map(|s| s.motor.as_ref()).expect("a motor");
        let curve: String = motor.curve.points.iter().map(|p| format!("{:.5},{:.4}\n", p.0, p.1)).collect();
        std::fs::write(out.join(format!("{id}.motor.csv")), format!("t,thrust\n{curve}")).expect("write the motor curve");
        all.push(json!({
            "id": id,
            "dry_mass": input.vehicle.stages.iter().map(|s| s.dry.mass).sum::<f64>(),
            "prop_mass": motor.curve.propellant_mass,
            "motor_mass": motor.curve.total_mass,
            "impulse": motor.curve.total_impulse(),
            "burn": motor.curve.points.last().map_or(0.0, |p| p.0),
            "rail": input.launch.rail_length,
            "angle": input.launch.angle_from_vertical,
            "ground_T": input.launch.ground_temperature,
            "vmax": r.summary.max_velocity,
        }));
    }
    std::fs::write(out.join("meta.json"), serde_json::to_string_pretty(&all).expect("json")).expect("write meta.json");
}
