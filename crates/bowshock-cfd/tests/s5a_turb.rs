//! Kernel level: the 3D SST turbulence update of the GPU solver (wall state pass, gradients, blends, face data, cell terms, line solves, clipped update with the eddy viscosity) against the f64 CPU kernels of `solver::three_d::turbulence` stage by stage, f32 and df32, on tiny grids
//! (jittered box with solid block and symmetry planes, `y+` sweep 0.1 to 300, one-cell wedge, fin sector); `cargo test --release -p bowshock-cfd --test s5a_turb -- --nocapture --test-threads=1`.

#[path = "s5a_turb/cases.rs"]
mod cases;
#[path = "s5a_turb/grids.rs"]
mod grids;
#[path = "s5a_turb/stages.rs"]
mod stages;

use bowshock_cfd::engine::axisymmetric::body_grid::{BaseBody, Body, Nose};
use bowshock_cfd::engine::three_d::case::{Case3, Tier};
use bowshock_cfd::engine::three_d::grid::{body_grid3, Fins3};
use bowshock_cfd::solver::gpu::Staging;
use bowshock_cfd::solver::implicit_params::ImplicitParams;
use bowshock_cfd::solver::sst::{Compressibility, IsoWall, Turbulence, Viscous, WallThermal};
use bowshock_cfd::solver::three_d::gas::{Cons3, Prim3, GAMMA};
use bowshock_cfd::solver::three_d::grid::{Grid3, Part, SolidBox, Symmetry, PART_FLUID};
use bowshock_cfd::solver::three_d::solver::{Config3, Scheme3};
use bowshock_cfd::solver::three_d::turbulence::{self as t3, Blend, CellIn, CellTerms, ScalarBc, ScalarSides, Sst, TFace, TurbIn, TurbModel, Update};
use bowshock_cfd::solver::three_d::viscous::{self as v3, face_dirs, face_of, face_shape, face_sides3, Grad3, SymSides};
use bowshock_cfd::solver::three_d::walldist::{wall_distance3, wall_faces};
use bowshock_cfd::FinProfile;
use std::panic::{catch_unwind, AssertUnwindSafe};

use cases::*;
use grids::*;
use stages::*;

/// Every case and both precisions against the CPU, stage by stage.
#[test]
fn turbulence_kernels_match_cpu() {
    let cases = cases();
    let mut bad = Vec::new();
    println!("\n| case | cells (fluid) | prec | {} |\n|---|---|---|{}", STAGES.join(" | "), "---|".repeat(STAGES.len()));
    for case in &cases {
        let cpu = cpu_stages(case);
        let nc = case.solid.len();
        let fluid = case.solid.iter().filter(|s| !**s).count();
        let (y0, y1) = case.y_plus_range();
        println!(
            "# {}: {} x {} x {} cells ({} fluid), smooth-wall y+ {:.2} .. {:.1}, {} rough cells",
            case.name,
            case.grid.ni,
            case.grid.nj,
            case.grid.nk,
            fluid,
            y0,
            y1,
            case.ks.iter().filter(|k| **k > 0.0).count()
        );
        assert!(cpu.update.turb.iter().all(|t| t.iter().all(|x| x.is_finite())), "{}: the CPU update is not finite", case.name);
        if case.law_strain {
            // how many cells the law of the wall changes: the same CPU update without it
            let model = Sst::new(case.re_c).with_compressibility(case.comp);
            let mut cx = case.input();
            cx.law_strain = false;
            let tg = t3::scalar_gradients(&cx, &model);
            let blend = t3::blends(&cx, &model, &tg);
            let terms = t3::cell_terms(&cx, &model, &tg, &blend, &t3::face_data(&cx, &model, &tg, &blend));
            let plain = t3::solve_and_update(&cx, &model, &tg, &terms);
            let changed = |e: usize| cpu.update.turb.iter().zip(&plain.turb).filter(|(a, b)| (a[e] - b[e]).abs() > 1e-3 * b[e].abs()).count();
            println!("  the law of the wall changes k in {} and omega in {} cells (CPU, against law_strain = false)", changed(0), changed(1));
        }
        for (f32_precision, prec) in [(true, "f32"), (false, "df32")] {
            match run_probe(case, f32_precision, Staging::Fluxes) {
                Ok(g) => {
                    let finite = all_finite(&g);
                    let e = compare(case, &cpu, &g);
                    let cols: Vec<String> = e.iter().map(|x| format!("{x:.1e}")).collect();
                    println!("| {} | {nc} ({fluid}) | {prec} | {} |", case.name, cols.join(" | "));
                    if !finite {
                        bad.push(format!("{} {prec}: non-finite output (solid cells included)", case.name));
                    }
                    for (s, &x) in e.iter().enumerate() {
                        let mut t = if f32_precision { TARGETS[s].0 } else { TARGETS[s].1 };
                        // the face stage of the `y+` sweep (wall values of `omega` over seven decades) sits at the f32 round-off floor: 9.3e-5 for the adiabatic sweep, 1.1e-4 for the isothermal one
                        // (the same kernels, other wall values: `omega_w` follows `nu_w`)
                        if f32_precision && s == 4 && case.iso.is_some() && case.name.starts_with("y+ sweep") {
                            t = 2e-4;
                        }
                        if x.is_nan() || x >= t {
                            bad.push(format!("{} {prec} {}: {x:.2e} >= {t:.0e}", case.name, STAGES[s]));
                        }
                    }
                }
                Err(e) => {
                    println!("| {} | {nc} ({fluid}) | {prec} | ERROR {e} |", case.name);
                    bad.push(format!("{} {prec}: {e}", case.name));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are not green:\n{}", bad.len(), bad.join("\n"));
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// launches and GPU time of one update

macro_rules! gpu_profile {
    ($module:ident, $case:expr, $staging:expr) => {{
        let ctx = luma::Context::new().map_err(|e| format!("context: {e}"))?;
        let mut lazy = bowshock_cfd::solver::gpu::$module::LazySolver3::new(&ctx, &$case.grid, &$case.cfg).map_err(|e| format!("new: {e}"))?;
        lazy.staging = $staging;
        let model = bowshock_cfd::solver::gpu::$module::Sst3::new($case.re_c).with_compressibility($case.comp);
        lazy.turbulence_profile3(&model, &$case.input(), &$case.sym, 20).map_err(|e| format!("profile: {e}"))?
    }};
}

fn run_profile(case: &Case, f32_precision: bool, staging: Staging) -> Result<(luma::Profile, luma::Profile), String> {
    catch_unwind(AssertUnwindSafe(|| -> Result<(luma::Profile, luma::Profile), String> {
        Ok(if f32_precision { gpu_profile!(f32s, case, staging) } else { gpu_profile!(df32s, case, staging) })
    }))
    .unwrap_or_else(|e| Err(format!("panic: {}", panic_text(e))))
}

/// Kernel launches and GPU time of the wall state pass and of one full update on the full-size wedge and sector grids, the default (`Fluxes`) and the `Fusion` staging,
/// f32 and df32. Prints the per-kernel profile (with the fusion cuts) of the update; no assertion except that the runs succeed.
#[test]
fn turbulence_update_launches_and_time() {
    let wedge_sym = [false, false, false, false, true, true];
    let wedge_bc = [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell];
    let mut big = Vec::new();
    // a wedge-like grid of 156 x 140 x 1 cells (a jittered box with a solid body block, the wedge's one k cell with its symmetry planes and no k line)
    let mut g = box_grid([156, 140, 1], &[SolidBox { i: 0..60, j: 0..8, k: 0..1 }], &mut Rng::new(23));
    g.sym = Symmetry::Wedge;
    big.push(Case::new("wedge-like", g, box_config(), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, true, false, 29));
    let c = wedge_case(false);
    big.push(Case::new("wedge", body_grid3(&c.grid).expect("wedge grid"), config(&c), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, true, false, 13));
    let c = sector_case(false, 4, 18);
    let nk = c.grid.nk;
    big.push(Case::new("sector", body_grid3(&c.grid).expect("sector grid"), config(&c), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, true, false, 17));
    println!("sector nk {nk}");
    let mut bad = Vec::new();
    println!("\n| grid | cells (fluid) | prec | staging | wall pass: launches, ms | update: launches, ms |\n|---|---|---|---|---|---|");
    for case in &big {
        let fluid = case.solid.iter().filter(|s| !**s).count();
        for staging in [Staging::Fluxes, Staging::Fusion] {
            for (f32_precision, prec) in [(true, "f32"), (false, "df32")] {
                match run_profile(case, f32_precision, staging) {
                    Ok((wp, up)) => {
                        println!(
                            "| {} {}x{}x{} | {} ({fluid}) | {prec} | {staging:?} | {}, {:.3} | {}, {:.3} |",
                            case.name,
                            case.grid.ni,
                            case.grid.nj,
                            case.grid.nk,
                            case.solid.len(),
                            wp.launches(),
                            wp.total().as_secs_f64() * 1e3,
                            up.launches(),
                            up.total().as_secs_f64() * 1e3
                        );
                        for (what, p) in [("update", &up), ("wall pass", &wp)] {
                            if staging == Staging::Fluxes {
                                println!("  {} {prec} {what}, kernels (label, launches, total us):", case.name);
                                for k in &p.kernels {
                                    println!("    {:.70} | {} | {:.1}", k.label, k.launches, k.total.as_secs_f64() * 1e6);
                                }
                            }
                            for s in &p.splits {
                                println!("  {} {prec} {staging:?} {what}: {s}", case.name);
                            }
                        }
                    }
                    Err(e) => {
                        println!("| {} | - | {prec} | {staging:?} | ERROR {e} | |", case.name);
                        bad.push(format!("{} {prec} {staging:?}: {e}", case.name));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "profile runs failed:\n{}", bad.join("\n"));
}
