//! The finned half domain at incidence (the release path of the lift tier).

use super::*;

/// The half domain of the G-L1 ANF case (`anf_half` of `tests/fin_lift_gates.rs`): ANF body and fins, the tier `TIER` (`lift` default here), `ALPHA` degrees, `MACH`,
/// `PHASE` (`between` | `inplane`), grid sized for `MACH_MAX` (3.147) at the sea-level `Re_c` of the 0.03 m ANF (6.99e5), the viscous engine as `Case3::with_tier` wires it.
pub fn anf_incidence_case(mach: f64, alpha_deg: f64) -> Case3 {
    use bowshock_cfd::engine::three_d::grid::{Domain3, FinPhase};
    let flow = WallFlow {
        re_c: env("RE_C", 1.225 * 340.294 * 0.03 / 1.7894e-5),
        mach_max: env("MACH_MAX", 3.147),
        ks_body: 0.0,
        ks_fin: 0.0,
        sutherland: bowshock_cfd::engine::three_d::case::SUTHERLAND_SEA_LEVEL,
    };
    let tier = match std::env::var("TIER").as_deref() {
        Ok("coarse") => Tier::Coarse(flow),
        Ok("fine") => Tier::Fine(flow),
        _ => Tier::Lift(flow),
    };
    let fins = (env("FINS", 1u8) != 0).then(Case3::anf_fins);
    let mut c = Case3::base_half(mach, alpha_deg.to_radians(), body(), fins, tier, env("LEVEL", 0));
    let phase = if std::env::var("PHASE").as_deref() == Ok("inplane") { FinPhase::InPlane } else { FinPhase::Between };
    c.grid.domain = Domain3::Half { phase };
    resolution(c)
}

/// The example rocket of the application (`tests/grid_census.rs`: tangent ogive, 4 swept square-section fins) as the sector at zero incidence on the Draft tier, `Re_c` 1.7e6, `mach_max` 3: `CASE=rocket` of [`fin_half_incidence_series`] (`ALPHA=0`).
/// One-at-a-time fin changes: `PROFILE` (`square` | `rounded` | `airfoil` | `wedge`), `SWEEP` (calibres, 0.787), `THICK` (0.0417), `TIP` (tip chord, 0.656), `N` (fins, 4).
pub fn rocket_sector_case(mach: f64) -> Case3 {
    let d = 0.0762;
    let body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 0.2286 / d } }, 0.9134 / d);
    let profile = match std::env::var("PROFILE").as_deref() {
        Ok("rounded") => FinProfile::Rounded,
        Ok("airfoil") => FinProfile::Airfoil,
        Ok("wedge") => FinProfile::DoubleWedge,
        _ => FinProfile::Square,
    };
    let fins = Fins3 {
        count: env("N", 4u32),
        root_chord: 0.12 / d,
        tip_chord: env("TIP", 0.05 / d),
        span: 0.0762 / d,
        sweep: env("SWEEP", 0.06 / d),
        thickness: env("THICK", 0.00318 / d),
        te_to_base: 0.0,
        profile,
        planform: None,
    };
    // `KS_BODY`, `KS_FIN`: the sand-grain roughness of the body and of the fins in nose diameters (d = 0.0762 m: 60 um = 7.87e-4), smooth by default
    let flow = WallFlow {
        re_c: 1.7e6,
        mach_max: 3.0,
        ks_body: env("KS_BODY", 0.0),
        ks_fin: env("KS_FIN", 0.0),
        sutherland: bowshock_cfd::engine::three_d::case::SUTHERLAND_SEA_LEVEL,
    };
    let tier = match std::env::var("TIER").as_deref() {
        Ok("coarse") => Tier::Coarse(flow),
        _ => Tier::draft(flow),
    };
    // `FINLESS=1`: the same body without fins on the half domain (uniform azimuthal cells, no fin stack), for what the stack of the sector costs
    if env("FINLESS", 0u8) != 0 {
        return Case3::base_half(mach, 0.0, body, None, tier, 0);
    }
    let chord = fins.root_chord;
    let mut c = Case3::sector(mach, body, fins, tier, 0);
    // `FIN_YP`: the fin stack sized for another `y+` than the tier's (a coarser first cell and growth of the stack)
    if let Some(yp) = std::env::var("FIN_YP").ok().and_then(|v| v.parse::<f64>().ok()) {
        c.grid.fin_stack = Some(bowshock_cfd::engine::three_d::grid::FinStack::from_flow(flow.re_c, flow.mach_max, chord, yp));
    }
    c
}

/// A run as `run_3d::run3_on` does it (same stop rule and samples) on the solver `Case3::build_solver` gives (the viscous tier's numerics, not the 2D ones of `build`), recording CA, CN and x_cp every `MEAN_EVERY` iterations:
/// the mean-stationary verdict and the oscillation of every force over the last `WINDOW` iterations.
#[test]
#[ignore]
fn fin_half_incidence_series() {
    use bowshock_cfd::engine::three_d::run::{lift_forces, StopRule3, MEAN_EVERY, SAMPLE_EVERY};
    let (mach, alpha): (f64, f64) = (env("MACH", 0.8), env("ALPHA", 2.0));
    let mut case = if std::env::var("CASE").as_deref() == Ok("rocket") { rocket_sector_case(mach) } else { anf_incidence_case(mach, alpha) };
    if let Some(n) = std::env::var("MAX_ITER").ok().and_then(|v| v.parse().ok()) {
        case.numerics.max_iter = n;
    }
    if let Some(c) = std::env::var("CFL_MAX").ok().and_then(|v| v.parse().ok()) {
        case.numerics.implicit.cfl_max = c;
    }
    // the cause hunt's knobs: the CFL growth per iteration, the factored solves per iteration, the low-Mach preconditioning (`0`/`1`), the first-order iterations
    let imp = &mut case.numerics.implicit;
    (imp.growth, imp.sub_iters) = (env("GROWTH", imp.growth), env("SUB", imp.sub_iters));
    imp.low_mach_precond = env("PRECOND", u8::from(imp.low_mach_precond)) != 0;
    // the implicit operator: the Roe-type (`1`) or scalar (`0`) dissipation of the left-hand side, its entropy-fix level, the linearised ghost states
    imp.roe = env("ROE", u8::from(imp.roe)) != 0;
    imp.eps_fix = env("EPS_FIX", imp.eps_fix);
    imp.implicit_bc = env("IMPLICIT_BC", u8::from(imp.implicit_bc)) != 0;
    imp.ddadi = if env("DDADI", 0u8) != 0 { Some(env("DDADI_RELAX", 0.5)) } else { imp.ddadi };
    // the pseudo-time step: `DTMODE=sum` (CFL V / (L_i + L_j + L_k)) or `min` (CFL V / (3 min L_d): sized by the weakest direction)
    imp.dt_mode = match std::env::var("DTMODE").as_deref() {
        Ok("min") => DtMode::MinDirection,
        Ok("sum") => DtMode::Sum,
        _ => imp.dt_mode,
    };
    case.numerics.first_order_iters = env("FIRST", case.numerics.first_order_iters);
    let mut s = case.build_solver().expect("solver");
    // `EULER=1`: the same grid and numerics without the viscous terms; `MODEL=laminar`: the viscous terms without the turbulence model
    if env("EULER", 0u8) != 0 {
        s.set_viscous_with(None, bowshock_cfd::solver::three_d::solver::RansOpts3::default());
    } else if std::env::var("MODEL").as_deref() == Ok("laminar") {
        let v = s.viscous().map(|v| Viscous { turbulence: Turbulence::Laminar, ..v });
        let ks = s.grid.wall_ks();
        let opts = RansOpts3 { pressure_outflow: false, ks: if ks.iter().any(|&k| k > 0.0) { ks } else { Vec::new() }, ..RansOpts3::default() };
        s.set_viscous_with(v, opts);
    }
    describe("half", &s.grid);
    println!(
        "  tier {:?}, scheme {:?}, limiter {:?}, viscous {}, max_iter {}, stop rule window {} rel_tol {}",
        case.tier,
        s.cfg.scheme,
        s.cfg.limiter,
        s.viscous().is_some(),
        case.numerics.max_iter,
        case.numerics.window,
        case.numerics.rel_tol
    );
    s.cfg.freestream = case.freestream();
    s.restart_ramp();
    let mut rule = StopRule3::new(&case, false);
    let t0 = Instant::now();
    let mut series: Vec<(usize, f64, f64, f64)> = Vec::new();
    let mut it = 0;
    let mut hist = Vec::new();
    let track_from: usize = env("TRACK_FROM", usize::MAX);
    let diag_from: usize = env("DIAG_FROM", 100).min(track_from);
    let mut prev: Vec<bowshock_cfd::solver::three_d::gas::Cons3> = Vec::new();
    // `ROLLBACK=1`: a snapshot every 50 iterations; a residual that is not finite or above 1e5 returns to the last snapshot with `cfl_max` x0.7 (the CFL controller of the 3D step)
    let rollback = env("ROLLBACK", 0u8) != 0;
    let (mut snap, mut snap_it, mut cap, mut rollbacks) = (s.snapshot(), 0usize, case.numerics.implicit.cfl_max, 0usize);
    while it < case.numerics.max_iter {
        if it >= diag_from {
            prev.clone_from(&s.u);
        }
        // `RAMP_AT_SWITCH=1`: the CFL ramp restarts at the iteration where the first-order reconstruction gives way to the limited second-order one
        if env("RAMP_AT_SWITCH", 0u8) != 0 && it == s.cfg.first_order_iters {
            s.restart_ramp();
        }
        let r = s.step();
        if rollback && (!r.is_finite() || r > 1e5) {
            cap = (cap * 0.7).max(2.0);
            rollbacks += 1;
            println!("  rollback {rollbacks}: failure at iteration {}, back to {snap_it} with cfl_max {cap:.1}", it + 1);
            s.restore(&snap);
            if let Scheme3::Implicit(p) = &mut s.cfg.scheme {
                p.cfl_max = cap;
            }
            it = snap_it;
            hist.truncate(snap_it);
            series.retain(|t| t.0 <= snap_it);
            continue;
        }
        if it >= track_from && (it + 1) % env("TRACK_EVERY", 1usize) == 0 {
            track_change(&s, &prev, it + 1, env("TRACK_N", 3));
        }
        let monitor = ((it + 1) % SAMPLE_EVERY == 0).then(|| {
            let f = lift_forces(&case, &s);
            if alpha.abs() < 1e-12 {
                f.ca
            } else {
                f.cn
            }
        });
        it += 1;
        if rollback && it % 50 == 0 {
            (snap, snap_it) = (s.snapshot(), it);
        }
        if rule.wants_forces(it, MEAN_EVERY) {
            let f = lift_forces(&case, &s);
            rule.observe(it, &f);
            series.push((it, f.ca, f.cn, f.x_cp));
        }
        hist.push(r);
        if let Some(why) = rule.check(it - 1, r, monitor) {
            println!("  stop rule at iteration {it}: {why:?}");
            if !prev.is_empty() && matches!(why, bowshock_cfd::StopReason::NonFinite) {
                println!("  state before the last step:");
                blowup_report(&s, &prev);
                println!("  state after it:");
                blowup_report(&s, &s.u);
            }
            break;
        }
        if it % env("EVERY", 250usize) == 0 {
            let f = lift_forces(&case, &s);
            println!(
                "  it {it:5}  r {r:.3e}  CA {:.5}  CN {:.5}  x_cp {:.4}  {:.0} s ({:.0} ms/it)",
                f.ca,
                f.cn,
                f.x_cp,
                t0.elapsed().as_secs_f64(),
                1e3 * t0.elapsed().as_secs_f64() / it as f64
            );
        }
        if !r.is_finite() {
            println!("  non-finite residual at iteration {it}");
            break;
        }
    }
    let result = rule.finish(&case, lift_forces(&case, &s), it);
    println!(
        "  result: {:?} after {} iterations: CN {:.5} CA {:.5} x_cp {:.4} y+ max (n/a) window {:?}",
        result.stop_reason, result.iterations, result.cn, result.ca, result.x_cp, result.window
    );
    {
        let d = run_3d::drag_parts_on(&case, &s);
        println!(
            "  drag parts: total {:.5} friction {:.5} (body {:.5}, fin {:.5} = sides {:.5} + edges {:.5} + tips {:.5}) base {:.5} nose {:.5}",
            d.total,
            d.friction.total,
            d.body_friction(),
            d.fin_friction(),
            d.friction.fin_sides,
            d.friction.fin_edges,
            d.friction.fin_tips,
            d.base,
            d.nose
        );
    }
    let top: usize = env("WALL_REPORT", 0);
    if top > 0 {
        wall_report(&s, top);
    }
    let worst: usize = env("WORST", 0);
    if worst > 0 {
        // where the field is worst: the fluid cells of lowest pressure and density (indices, centroid, solid neighbours)
        let g = &s.grid;
        let fs = s.cfg.freestream;
        let mut cells: Vec<(f64, f64, usize)> = (0..g.ni * g.nj * g.nk)
            .filter(|&c| g.part[c] == bowshock_cfd::solver::three_d::grid::PART_FLUID)
            .map(|c| {
                let w = s.prim(c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj));
                (w[4] / fs[4], w[0] / fs[0], c)
            })
            .collect();
        for (name, key) in [("p/p_inf", 0usize), ("rho/rho_inf", 1)] {
            cells.sort_by(|a, b| (if key == 0 { a.0 } else { a.1 }).total_cmp(&(if key == 0 { b.0 } else { b.1 })));
            for &(p, r, c) in cells.iter().take(worst) {
                println!("WORST lowest {name}: {} p/p_inf {p:.4} rho/rho_inf {r:.4}", cell_place(g, c));
            }
        }
    }
    // the oscillation of each force over the last windows of 500 / 1000 / 2000 iterations: mean and half range / |mean|
    for w in [500usize, 1000, 2000] {
        let tail: Vec<_> = series.iter().filter(|(i, ..)| *i + w > it).collect();
        if tail.len() < 10 {
            continue;
        }
        let stat = |f: &dyn Fn(&(usize, f64, f64, f64)) -> f64| {
            let v: Vec<f64> = tail.iter().map(|t| f(t)).collect();
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &x| (l.min(x), h.max(x)));
            (mean, 0.5 * (hi - lo), 0.5 * (hi - lo) / mean.abs().max(1e-300))
        };
        let (ca, cn, xc) = (stat(&|t| t.1), stat(&|t| t.2), stat(&|t| t.3));
        println!(
            "  last {w} its: CA {:.5} +- {:.5} ({:.2} %)  CN {:.5} +- {:.5} ({:.2} %)  x_cp {:.4} +- {:.4} ({:.2} %)",
            ca.0,
            ca.1,
            100.0 * ca.2,
            cn.0,
            cn.1,
            100.0 * cn.2,
            xc.0,
            xc.1,
            100.0 * xc.2
        );
    }
}
