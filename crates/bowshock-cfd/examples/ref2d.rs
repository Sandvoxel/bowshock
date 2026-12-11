//! Freezes the validated axisymmetric (2D) results (and each case's wall time, the timing baseline) into `crates/bowshock-cfd/fixtures/ref2d.json`, the reference the 3D one-cell wedge reproduces (`tests/wedge_gates.rs`); one process per group (the NVIDIA exit hang can kill a long one).
//! `ref2d -- --list`, `ref2d -- --group g3 --out out/ref2d/g3.json`, `ref2d -- --merge out/ref2d --out crates/bowshock-cfd/fixtures/ref2d.json`; the git sha comes from `REF2D_SHA` (the `gpuq` snapshot has no `.git`), else `git rev-parse HEAD`.

#[path = "ref2d/facade.rs"]
mod facade;
#[path = "ref2d/plates.rs"]
mod plates;
#[path = "ref2d/records.rs"]
mod records;
#[path = "ref2d/solver_cases.rs"]
mod solver_cases;

use bowshock_cfd::cases::cone::{run_cone, ConeCase};
use bowshock_cfd::cases::ogive::{perkins_jorgensen as pj, run_ogive, wall_cp_at, OgiveCase};
use bowshock_cfd::cases::subsonic::subsonic_case;
use bowshock_cfd::cases::transonic::transonic_case;
use bowshock_cfd::engine::axisymmetric::body_grid::{Body, Nose};
use bowshock_cfd::engine::axisymmetric::case::Case;
use bowshock_cfd::engine::axisymmetric::run::run_cold;
use bowshock_cfd::solver::axisymmetric::gas::freestream;
use bowshock_cfd::solver::axisymmetric::grid::{plate_grid, PlateGridParams};
use bowshock_cfd::solver::axisymmetric::solver::{Bc, Config, Scheme, Solver};
use bowshock_cfd::solver::axisymmetric::viscous::temperature;
use bowshock_cfd::solver::implicit_params::ImplicitParams;
use bowshock_cfd::solver::limiter::Limiter;
use bowshock_cfd::solver::sst::{aupoix_wall, BETA1};
use bowshock_cfd::solver::sst::{Turbulence, Viscous};
use bowshock_cfd::{
    AftSpec, Analysis, Atmosphere, Backend, BackendUsed, BodySpec, FinProfile, FinSpec, FlightConditions, MotorSpec, NoseShape, NoseSpec, Resolution, Wake,
};
use bowshock_gasdynamics::taylor_maccoll::solve_cone;
use bowshock_gasdynamics::{arcas, tp2005};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const R_AIR: f64 = 287.052_87;
/// Schema version of the fixture; bump when a key changes meaning.
const SCHEMA: u64 = 1;
const GROUPS: [&str; 10] = ["g3", "table-rans", "table-euler", "euler-base", "arcas", "tp2005", "plates", "cones", "ogive", "w4-tables"];

use facade::*;
use plates::*;
use records::*;
use solver_cases::*;

// ---------------------------------------------------------------------------------------------------------------------------------

fn git_sha() -> (String, bool) {
    if let Ok(sha) = std::env::var("REF2D_SHA") {
        return (sha, std::env::var("REF2D_DIRTY").is_ok_and(|d| d == "1"));
    }
    let run = |args: &[&str]| {
        Command::new("git").args(args).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let sha = run(&["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".into());
    let dirty = run(&["status", "--porcelain"]).is_some_and(|s| !s.is_empty());
    (sha, dirty)
}

fn host() -> String {
    Command::new("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn date() -> String {
    Command::new("date").arg("-Is").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

fn run_group(group: &str, errors: &mut usize) -> Vec<Value> {
    match group {
        "g3" => run_facades(g3_cases(), errors),
        "table-rans" => run_facades(table_cases(true), errors),
        "table-euler" => run_facades(table_cases(false), errors),
        "euler-base" => run_facades(euler_base_cases(), errors),
        "arcas" => run_facades(arcas_cases(), errors),
        "tp2005" => run_facades(tp2005_cases(), errors),
        "plates" => plate_cases(),
        "cones" => cone_cases(),
        "ogive" => ogive_cases(),
        "w4-tables" => smoke_cases(),
        other => panic!("unknown group {other}; known: {GROUPS:?}"),
    }
}

fn write_json(path: &Path, v: &Value) {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).expect("create output directory");
    }
    fs::write(path, serde_json::to_string_pretty(v).expect("serialise") + "\n").expect("write output");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    if args.iter().any(|a| a == "--list") {
        println!("{}", GROUPS.join("\n"));
        return;
    }
    if let Some(dir) = arg("--merge") {
        let out = PathBuf::from(arg("--out").expect("--merge needs --out"));
        let mut cases = Vec::new();
        let mut generated = Vec::new();
        for g in GROUPS {
            let path = Path::new(&dir).join(format!("{g}.json"));
            let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("group {g}: {}: {e}", path.display()));
            let v: Value = serde_json::from_str(&text).expect("group file is JSON");
            generated.push(json!({"group": g, "generated": v["generated"], "group_wall_s": v["group_wall_s"]}));
            cases.extend(v["cases"].as_array().expect("cases").iter().cloned());
        }
        let failed: Vec<&str> = cases.iter().filter(|c| c.get("error").is_some()).filter_map(|c| c["id"].as_str()).collect();
        assert!(failed.is_empty(), "failed cases in the groups: {failed:?}");
        let doc = json!({
            "schema": SCHEMA,
            "what": "Frozen results of the axisymmetric (2D) solver: the reference the 3D one-cell wedge must reproduce (DESIGN3D F3, G). Regenerate with examples/ref2d.rs.",
            "units": "drag coefficients on the nose-base area of the case; lengths in m (wall_x_r_cp) or nose diameters (plate x)",
            "groups": generated,
            "cases": cases,
        });
        write_json(&out, &doc);
        println!("ref2d: merged {} cases from {dir} into {}", doc["cases"].as_array().map_or(0, Vec::len), out.display());
        return;
    }
    let group = arg("--group").expect("usage: ref2d --list | --group NAME --out FILE | --merge DIR --out FILE");
    let out = PathBuf::from(arg("--out").unwrap_or_else(|| format!("out/ref2d/{group}.json")));
    let (sha, dirty) = git_sha();
    let t0 = Instant::now();
    let mut errors = 0;
    let cases = run_group(&group, &mut errors);
    let group_wall_s = t0.elapsed().as_secs_f64();
    let doc = json!({
        "generated": {"git_sha": sha, "dirty": dirty, "date": date(), "host": host(), "gpu": bowshock_cfd::gpu_name()},
        "group": group,
        "group_wall_s": group_wall_s,
        "cases": cases,
    });
    write_json(&out, &doc);
    println!("ref2d: group {group}: {} cases, {errors} failed, {group_wall_s:.1} s, written to {}", doc["cases"].as_array().map_or(0, Vec::len), out.display());
    println!("RESULT {}", json!({"ref2d_group": group, "cases": doc["cases"].as_array().map_or(0, Vec::len), "failed": errors, "wall_s": group_wall_s}));
    if group.starts_with("table-") {
        // one ledger line per table (the same shape as the app's `2d-table-example` line: wall time of the 10 points, iterations summed)
        let sum = |key: &str| doc["cases"].as_array().map_or(0.0, |cs| cs.iter().filter_map(|c| c["numbers"][key].as_f64()).sum::<f64>());
        let iters = sum("iterations");
        let wall = doc["cases"].as_array().map_or(0.0, |cs| cs.iter().filter_map(|c| c["wall_s"].as_f64()).sum::<f64>());
        let precision = "df32";
        println!(
            "PERF {}",
            json!({"case": format!("2d-{group}-ref2d"), "precision": precision, "cells": 21840, "iters": iters, "us_per_iter": 1e6 * wall / iters.max(1.0),
                   "launches_per_iter": null, "gpu_us_per_iter": null, "wall_s": wall})
        );
    }
    if errors > 0 {
        std::process::exit(1);
    }
}
