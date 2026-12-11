//! Gates the 3D one-cell wedge against the frozen 2D reference `fixtures/ref2d.json` (written by `examples/ref2d`); every comparison prints `GATE <id> <case> <measured> <reference> <band> PASS|FAIL`.
//! Bands are the constants of `gates.rs`; run the ignored gates with `cargo test --release -p bowshock-cfd --test wedge_gates -- --ignored --nocapture <test>`.

#[path = "wedge_gates/cpu_wedge.rs"]
mod cpu_wedge;
#[path = "wedge_gates/facade.rs"]
mod facade;
#[path = "wedge_gates/fixture.rs"]
mod fixture;
#[path = "wedge_gates/gates.rs"]
mod gates;
#[cfg(feature = "gpu")]
#[path = "wedge_gates/gpu.rs"]
mod gpu;
#[path = "wedge_gates/report.rs"]
mod report;
#[path = "wedge_gates/runner.rs"]
mod runner;
#[path = "wedge_gates/self_tests.rs"]
mod self_tests;

use fixture::*;
use gates::*;
use report::{fmt, Band, Report};
use runner::*;
use serde_json::Value;

/// Under `gpuq` (`GPUQ_JOB` is set in the job's environment) the wedge gates must run on the GPU: `BOWSHOCK_WEDGE_BACKEND=gpu`, or `facade` with the facade's GPU backend (not
/// `BOWSHOCK_FACADE_BACKEND=cpu`). A CPU run is a job the queue's watchdog kills after hours without a GPU process, or one that reports CPU numbers under a GPU label: panic at once.
fn refuse_cpu_under_gpuq() {
    let Some(job) = std::env::var_os("GPUQ_JOB") else { return };
    let backend = std::env::var("BOWSHOCK_WEDGE_BACKEND").unwrap_or_default();
    let facade_cpu = std::env::var("BOWSHOCK_FACADE_BACKEND").as_deref() == Ok("cpu");
    if !(backend == "gpu" || (backend == "facade" && !facade_cpu)) {
        panic!(
            "gpuq job {job:?} runs the wedge gates on the CPU backend (BOWSHOCK_WEDGE_BACKEND {backend:?}, BOWSHOCK_FACADE_BACKEND cpu: {facade_cpu}). Use release_gates.sh, or submit with `env BOWSHOCK_WEDGE_BACKEND=gpu ...`"
        );
    }
}

/// The runner selected by `BOWSHOCK_WEDGE_BACKEND`: `gpu` (`gpu.rs`), `facade` (`facade.rs`, over the direct runner chosen by `BOWSHOCK_FACADE_BACKEND`), else the CPU one (`cpu_wedge.rs`).
fn runner() -> Box<dyn WedgeRunner> {
    refuse_cpu_under_gpuq();
    #[cfg(feature = "gpu")]
    if std::env::var("BOWSHOCK_WEDGE_BACKEND").as_deref() == Ok("gpu") {
        return Box::new(gpu::GpuWedge::new());
    }
    if std::env::var("BOWSHOCK_WEDGE_BACKEND").as_deref() == Ok("facade") {
        #[cfg(feature = "gpu")]
        let direct: Box<dyn WedgeRunner> =
            if std::env::var("BOWSHOCK_FACADE_BACKEND").as_deref() == Ok("cpu") { Box::new(cpu_wedge::CpuWedge) } else { Box::new(gpu::GpuWedge::new()) };
        #[cfg(not(feature = "gpu"))]
        let direct: Box<dyn WedgeRunner> = Box::new(cpu_wedge::CpuWedge);
        return Box::new(facade::FacadeWedge::new(direct));
    }
    Box::new(cpu_wedge::CpuWedge)
}

#[test]
#[ignore = "S1: needs the 3D wedge runner"]
fn gate_w1_wedge_euler_matches_2d() {
    let mut rep = Report::default();
    gate_w1(runner().as_ref(), &mut rep);
    rep.finish();
}

#[test]
#[ignore = "S1: needs the 3D wedge runner"]
fn gate_w4_cone_and_ogive_on_the_wedge() {
    let mut rep = Report::default();
    gate_w4(runner().as_ref(), &mut rep);
    rep.finish();
}

#[test]
#[ignore = "S3: needs the 3D wedge runner (laminar plate)"]
fn gate_v1_laminar_plate_matches_blasius() {
    let mut rep = Report::default();
    gate_plates(runner().as_ref(), &mut rep, &["G1"]);
    rep.finish();
}

#[test]
#[ignore = "S4: needs the 3D wedge runner (SST plate)"]
fn gate_v2_turbulent_and_rough_plates() {
    let mut rep = Report::default();
    gate_plates(runner().as_ref(), &mut rep, &["G2", "G2r"]);
    rep.finish();
}

#[test]
#[ignore = "S4/S5: needs the 3D wedge runner (RANS, CPU and GPU)"]
fn gate_v3_g3_ogive_cylinder_cpu_and_gpu() {
    let mut rep = Report::default();
    gate_v3(runner().as_ref(), &mut rep);
    rep.finish();
}

#[test]
#[ignore = "S5: needs the 3D wedge runner on the GPU (example 10-Mach table, Euler and RANS)"]
fn gate_v4_example_table() {
    let mut rep = Report::default();
    gate_v4(runner().as_ref(), &mut rep, &["table-rans", "table-euler"]);
    rep.finish();
}

#[test]
#[ignore = "S5: needs the 3D wedge runner on the GPU (Arcas fins off, Medium tier)"]
fn gate_v4_arcas_fins_off() {
    let mut rep = Report::default();
    gate_v4(runner().as_ref(), &mut rep, &["arcas"]);
    rep.finish();
}

#[test]
#[ignore = "S5: needs the 3D wedge runner on the GPU (tiny wedge and sector, GPU vs CPU)"]
fn gate_v5_gpu_matches_cpu_on_tiny_cases() {
    let mut rep = Report::default();
    gate_v5(runner().as_ref(), &mut rep);
    rep.finish();
}

#[test]
#[ignore = "S9: needs the 3D runner on the GPU (finned 10-Mach table, coarse tier, GPU alone)"]
fn gate_p1_finned_table_time_and_memory() {
    let mut rep = Report::default();
    gate_p1(runner().as_ref(), &mut rep);
    rep.finish();
}

#[test]
#[ignore = "validation: CPU, tens of minutes per case (BOWSHOCK_CPU_ONLY=<id> runs one)"]
fn gate_j_tp2005_jet_cases() {
    let mut rep = Report::default();
    gate_jets(runner().as_ref(), &mut rep);
    rep.finish();
}
