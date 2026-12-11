//! Cone, ogive and smoke cases on the 2D solver.

use super::*;

// ---------------------------------------------------------------------------------------------------------------------------------
// Cone (Taylor-Maccoll) and ogive (Perkins-Jorgensen) Euler cases of `bowshock_cfd::cases`, the 2D CPU solver on its own grids

pub fn cone_cases() -> Vec<Value> {
    let mut out = Vec::new();
    for &theta in &[10.0f64, 15.0] {
        let tm = solve_cone(2.0, theta.to_radians()).expect("attached conical shock");
        for (name, ni, nj) in [("coarse", 100usize, 50usize), ("medium", 200, 100)] {
            println!("ref2d: cone-{theta}deg-{name} ...");
            let case = ConeCase::new(2.0, theta, ni, nj);
            let t0 = Instant::now();
            let res = run_cone(&case, &tm);
            let wall_s = t0.elapsed().as_secs_f64();
            out.push(json!({
                "id": format!("cone-{theta}deg-M2.0-{name}"), "group": "cones", "gates": ["G-W4"],
                "inputs": {"kind": "cone", "mach": 2.0, "theta_deg": theta, "ni": ni, "nj": nj, "limiter": "Minmod", "cfl": 0.5, "drop_orders": 6.0,
                           "window": [0.4, 0.9], "first_order_iters": 300},
                "backend": "Cpu", "precision": "f64", "gpu": null,
                "theory": {"cp": tm.cp_surface, "beta_deg": tm.beta.to_degrees()},
                "numbers": {"cp_avg": res.cp_avg, "cp_cell_avg": res.cp_cell_avg, "beta_deg": res.beta_num.to_degrees(), "iterations": res.iters,
                            "drop_orders": res.drop_orders, "stop_reason": format!("{:?}", res.stop_reason)},
                "wall_s": wall_s,
            }));
        }
    }
    out
}

pub fn ogive_cases() -> Vec<Value> {
    let mut out = Vec::new();
    for level in 0..=1u32 {
        println!("ref2d: ogive-M1.98-level{level} ...");
        let case = OgiveCase::level(pj::MACH, level);
        let (ni, nj) = case.cells();
        let t0 = Instant::now();
        let res = run_ogive(&case);
        let wall_s = t0.elapsed().as_secs_f64();
        let cp_at: Vec<Value> = pj::X_OVER_D.iter().map(|&x| finite(wall_cp_at(&res.wall, x))).collect();
        out.push(json!({
            "id": format!("ogive-M{}-level{level}", pj::MACH), "group": "ogive", "gates": ["G-W4"],
            "inputs": {"kind": "ogive", "mach": pj::MACH, "fineness": pj::FINENESS, "level": level, "ni": ni, "nj": nj, "limiter": "Minmod", "cfl": 0.5,
                       "drop_orders": 6.0, "cyl_length": 6.0},
            "backend": "Cpu", "precision": "f64", "gpu": null,
            "data": {"x_over_d": pj::X_OVER_D, "cp_experiment": pj::CP, "cp_uncertainty": pj::CP_UNCERTAINTY},
            "numbers": {"cd_forebody": res.cd_nose, "cd_forebody_first_cell": res.cd_nose_cell, "cp_at_x_over_d": cp_at, "iterations": res.iters,
                        "drop_orders": res.drop_orders, "stop_reason": format!("{:?}", res.stop_reason), "shock_margin": res.shock_margin},
            "wall_s": wall_s,
        }));
    }
    out
}

// The transonic and subsonic smoke cases of `bowshock_cfd::cases`: the 2D engine `Case` built as those tests build it, run cold on the CPU; the `checks` of a record are the strict bounds the tests assert on a key of `numbers`;
// the 2D arithmetic identities the tests also assert are not carried.

/// The case of `bowshock_cfd::cases::subsonic` test `small(base, mach)`: coarse grids, the Euler base-wake or the sting grid.
pub fn subsonic_small(base: bool, mach: f64) -> Case {
    let mut c = subsonic_case(mach, Nose::TangentOgive { fineness: 3.0 }, 0, base).with_domain(5.0, 2.5);
    c.grid_base.n_up = 12;
    c.grid_base.n_nose = 24;
    c.grid_base.n_seg[0] = 20;
    c.grid_base.n_wake = 16;
    c.grid_base.n_gap = 8;
    c.grid_base.nj_out = 24;
    c.grid_base.dx_tip = 0.08;
    c.grid_base.dr_wall = 0.08;
    c.grid_sting.n_up = 12;
    c.grid_sting.n_nose = 24;
    c.grid_sting.n_seg[0] = 20;
    c.grid_sting.n_ext = 12;
    c.grid_sting.nj = 32;
    c.grid_sting.dx_tip = 0.08;
    c.grid_sting.dr_wall = 0.08;
    c.numerics.first_order_iters = 100;
    c.numerics.max_iter = 3000;
    c
}

/// The case of `bowshock_cfd::cases::transonic` test `transonic_smoke_coarse_m09`.
pub fn transonic_small() -> Case {
    let mut case = transonic_case(0.9, 0, Body { nose: Nose::cone_fineness(3.0) }, 6.0);
    case.grid_sting.n_up = 16;
    case.grid_sting.n_nose = 32;
    case.grid_sting.n_seg[0] = 16;
    case.grid_sting.n_ext = 14;
    case.grid_sting.nj = 40;
    case.grid_sting.dx_tip = 0.04;
    case.grid_sting.dr_wall = 0.04;
    case.numerics.max_iter = 1500;
    case.numerics.first_order_iters = 150;
    case
}

pub fn smoke_record(id: &str, inputs: Value, checks: Value, case: &Case) -> Value {
    println!("ref2d: {id} ...");
    let t0 = Instant::now();
    let r = run_cold(case);
    let wall_s = t0.elapsed().as_secs_f64();
    let (ni, nj) = case.cells();
    let mut inputs = inputs;
    inputs["ni"] = json!(ni);
    inputs["nj"] = json!(nj);
    json!({
        "id": id, "group": "w4-tables", "gates": ["G-W4"],
        "inputs": inputs,
        "backend": "Cpu", "precision": "f64", "gpu": null,
        "checks": checks,
        "numbers": {
            "iterations": r.iters,
            "residual_finite": r.residual.iter().all(|x| x.is_finite()),
            "drop_orders": r.drop_orders,
            "stop_reason": format!("{:?}", r.stop_reason),
            "min_rho": r.min_rho,
            "min_p": r.min_p,
            "cd_nose": r.cd_nose,
            "cd_aft": r.cd_aft,
            "cd_base": finite(r.cd_base),
            "cd_total": r.cd_total,
            "cp_tip": r.wall.first().map_or(Value::Null, |w| json!(w.cp)),
            "cp_min": r.cp_min,
            "cp_base": finite(r.cp_base),
            "cd_base_plus_cp_base": finite(r.cd_base + r.cp_base),
            // the base drag dominates the nose drag five times over (a check of the subsonic base smoke test)
            "cd_base_minus_5_abs_cd_nose": finite(r.cd_base - 5.0 * r.cd_nose.abs()),
        },
        "wall_s": wall_s,
    })
}

pub fn smoke_cases() -> Vec<Value> {
    let check = |key: &str, lo: Option<f64>, hi: Option<f64>| json!({"key": key, "gt": lo, "lt": hi});
    let sting_overrides = |c: &Case, nose: Value, mach: f64, builder: &str| {
        let g = &c.grid_sting;
        json!({
            "kind": "case2d", "builder": builder, "mach": mach, "level": 0, "wake": "sting", "nose": nose, "cyl_length": 6.0,
            "grid_sting": {"n_up": g.n_up, "n_nose": g.n_nose, "n_seg": g.n_seg, "n_ext": g.n_ext, "nj": g.nj, "dx_tip": g.dx_tip, "dr_wall": g.dr_wall},
            "first_order_iters": c.numerics.first_order_iters, "max_iter": c.numerics.max_iter, "numerics": builder,
        })
    };
    let mut out = Vec::new();
    // transonic: finite residual falling more than one order, positive state, a plausible nose drag, the tip stagnation and the shoulder suction
    let c = transonic_small();
    out.push(smoke_record(
        "w4-transonic-smoke-M0.90",
        sting_overrides(&c, json!({"cone_fineness": 3.0}), 0.9, "transonic_case"),
        json!([
            check("drop_orders", Some(1.0), None),
            check("min_rho", Some(0.0), None),
            check("min_p", Some(0.0), None),
            check("cd_nose", Some(0.0), Some(0.12)),
            check("cp_tip", Some(0.0), None),
            check("cp_min", None, Some(0.0)),
            {"key": "residual_finite", "is": true}
        ]),
        &c,
    ));
    // subsonic, no base: converged in < 1500 iterations, slender-body signature, nose drag near d'Alembert's zero
    let c = subsonic_small(false, 0.3);
    let mut inputs = sting_overrides(&c, json!({"tangent_ogive_fineness": 3.0}), 0.3, "subsonic_case");
    inputs["domain"] = json!([5.0, 2.5]);
    inputs["base"] = json!(false);
    out.push(smoke_record(
        "w4-subsonic-smoke-M0.30-sting",
        inputs,
        json!([check("iterations", None, Some(1500.0)), check("min_rho", Some(0.0), None), check("min_p", Some(0.0), None), check("cp_tip", Some(0.1), None),
               check("cp_min", Some(-0.3), Some(-0.05)), check("cd_nose", Some(-0.02), Some(0.02)), {"key": "stop_reason", "in": ["ResidualDrop"]},
               {"key": "residual_finite", "is": true}]),
        &c,
    ));
    // subsonic with a base: the standard level-0 base-wake grid, 6000 iterations at most; stationary base pressure, base suction, base drag = -Cp_b
    let mut c = subsonic_case(0.2, Nose::TangentOgive { fineness: 3.0 }, 0, true);
    c.numerics.max_iter = 6000;
    let g = &c.grid_base;
    let inputs = json!({
        "kind": "case2d", "builder": "subsonic_case", "mach": 0.2, "level": 0, "wake": "base", "nose": {"tangent_ogive_fineness": 3.0}, "cyl_length": 6.0, "base": true,
        "grid_base": {"n_up": g.n_up, "n_nose": g.n_nose, "n_seg": g.n_seg, "n_wake": g.n_wake, "n_gap": g.n_gap, "nj_out": g.nj_out, "dx_tip": g.dx_tip, "dr_wall": g.dr_wall},
        "first_order_iters": c.numerics.first_order_iters, "max_iter": 6000, "numerics": "subsonic_case",
    });
    out.push(smoke_record(
        "w4-subsonic-smoke-M0.20-base",
        inputs,
        json!([check("min_rho", Some(0.0), None), check("min_p", Some(0.0), None), check("cp_base", Some(-0.5), Some(-0.01)), check("cd_base", Some(0.0), None),
               // base CD = -Cp_b: the 2D test asserts 1e-12 (post-processing identity); the gate band is chosen, a flat-face wedge has a 1e-4 chord error
               check("cd_base_plus_cp_base", Some(-1e-3), Some(1e-3)), check("cd_base_minus_5_abs_cd_nose", Some(0.0), None),
               {"key": "stop_reason", "in": ["ResidualDrop", "BasePressureStationary"]}]),
        &c,
    ));
    out
}
