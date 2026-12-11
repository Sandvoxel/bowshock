//! Finned sector and half-domain stability runs.

use super::*;

#[test]
#[ignore]
fn fin_grids_report() {
    let level: u32 = env("LEVEL", 0);
    let n: u32 = env("N", 4);
    let mach: f64 = env("MACH", 0.5);
    for (label, case) in [("sector", sector_case(mach, n, level)), ("half", half_case(mach, n, level))] {
        match body_grid3(&case.grid) {
            Ok(g) => describe(label, &g),
            Err(e) => println!("{label}: {e}"),
        }
    }
}

/// The finned sector (N = `N`, 4) on the Coarse-tier fin stack, Mach `MACH`, `ITERS` iterations at the CFL of the body cases.
#[test]
#[ignore]
fn fin_sector_runs() {
    let case = sector_case(env("MACH", 0.5), env("N", 4), env("LEVEL", 0));
    run("sector", &case, env("ITERS", 400), env("EVERY", 50));
}

/// The finned half domain at incidence `ALPHA`.
#[test]
#[ignore]
fn fin_half_runs() {
    let case = half_case(env("MACH", 0.5), env("N", 4), env("LEVEL", 0));
    run("half", &case, env("ITERS", 300), env("EVERY", 25));
}
