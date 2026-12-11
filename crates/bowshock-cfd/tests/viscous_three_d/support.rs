//! Shared builders, force and state comparison helpers of the wedge-vs-2D tests.

use super::*;

pub fn env<T: std::str::FromStr>(key: &str, default: T) -> T {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// The G3 body of `tests/viscous.rs`: tangent ogive of fineness 3 and a tube of 6 calibres.
pub fn g3_body() -> BaseBody {
    BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0)
}

/// Re_c and the Sutherland ratio of the ISA at sea level for a nose diameter of 0.1 m, as `Analysis::viscous` takes them.
pub fn flight() -> (f64, f64) {
    let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
    (air.density * air.sound_speed * 0.1 / air.viscosity, 110.4 / air.temperature_k)
}

pub fn g3_case(mach: f64, level: u32) -> Case {
    let (re_c, sutherland) = flight();
    Case::viscous(mach, g3_body(), level, Wake::Base, re_c, sutherland, mach)
}

/// The 3D solver on the wedge of `case` with the numerics of the 2D case and its viscous parameters.
pub fn build3(case: &Case, dtheta: f64, level: u32) -> (Case3, Solver3) {
    let mut c3 = Case3::wedge_of(case, level);
    c3.jet = case.motor;
    c3.grid.domain = Domain3::Wedge { dtheta };
    let mut s = c3.build_solver().unwrap();
    let n = &case.numerics;
    let Scheme::Implicit(p) = n.scheme else { panic!("the viscous numerics are implicit") };
    let line_solve = match std::env::var("LINES").as_deref() {
        Ok("diag") => LineSolve3::DiagonalCorrected,
        _ => LineSolve3::Block,
    };
    let p = ImplicitParams {
        line_solve,
        cfl_max: env("CFL", p.cfl_max),
        roe: env("ROE", u8::from(p.roe)) != 0,
        sub_iters: env("SUB", p.sub_iters),
        implicit_bc: env("IBC", u8::from(p.implicit_bc)) != 0,
        low_mach_precond: env("PRECOND", u8::from(p.low_mach_precond)) != 0,
        ..p
    };
    s.cfg.scheme = Scheme3::Implicit(p);
    s.cfg.limiter = n.limiter;
    s.cfg.low_mach = n.low_mach;
    s.cfg.first_order_iters = n.first_order_iters;
    let visc = match std::env::var("MODEL").as_deref() {
        Ok("euler") => None,
        Ok("laminar") => case.viscous.map(|v| bowshock_cfd::solver::sst::Viscous { turbulence: Turbulence::Laminar, ..v }),
        _ => case.viscous,
    };
    // the outflow plane of the 2D case: characteristic (the wall-resolved body cases) or static pressure (the plates); `LAW_I=1`: the automatic wall treatment on the i walls
    let opts = RansOpts3 {
        pressure_outflow: n.outflow == bowshock_cfd::solver::axisymmetric::solver::Bc::PressureOutflow,
        law_i_walls: env("LAW_I", 0u8) != 0,
        ..RansOpts3::default()
    };
    s.set_viscous_with(visc, opts);
    s.restart_ramp();
    (c3, s)
}

/// The forces of the wedge state in the 2D solver's units (drag coefficients on `pi/4` of the nose diameter 1).
#[derive(Clone, Copy, Debug, Default)]
pub struct Forces3 {
    pub cd_pressure: f64,
    pub cd_base: f64,
    pub cd_friction: f64,
    pub y_plus_max: f64,
}

impl Forces3 {
    pub fn total(&self) -> f64 {
        self.cd_pressure + self.cd_friction + self.cd_base
    }
}

pub fn forces3(c3: &Case3, s: &Solver3) -> Forces3 {
    let g = &s.grid;
    let fs = s.cfg.freestream;
    let parts = run_3d::drag_parts(c3, g, &s.u, fs[4]);
    let q = 0.5 * fs[0] * fs[1] * fs[1];
    let norm = (2.0 * std::f64::consts::PI / g.theta_span) / (q * std::f64::consts::FRAC_PI_4);
    let x_base = c3.body.x_base();
    let Some(rans) = s.rans() else {
        return Forces3 { cd_pressure: parts.nose + parts.aft.iter().sum::<f64>(), cd_base: parts.base, ..Forces3::default() };
    };
    let (mut cd_friction, mut y_plus_max) = (0.0, 0.0f64);
    for t in s.wall_tractions() {
        // the surface of the body ahead of the base plane: j faces (the base is an i face)
        if t.dir != 1 {
            continue;
        }
        let [i, j, k] = t.idx;
        let f = &g.jface[(k * (g.nj + 1) + j) * g.ni + i];
        if f.c[0] >= x_base {
            continue;
        }
        cd_friction += t.tau[0] * t.area;
        let cell = if g.part[g.cell(i, j, k)] == 0 { g.cell(i, j, k) } else { g.cell(i, j - 1, k) };
        let x = g.xc[cell];
        let d_n = ((x[0] - f.c[0]) * t.n[0] + (x[1] - f.c[1]) * t.n[1] + (x[2] - f.c[2]) * t.n[2]).abs();
        let tau = (t.tau[0] * t.tau[0] + t.tau[1] * t.tau[1] + t.tau[2] * t.tau[2]).sqrt();
        y_plus_max = y_plus_max.max(d_n * (s.u[cell][0] * tau).sqrt() / rans.mu[cell]);
    }
    Forces3 { cd_pressure: parts.nose + parts.aft.iter().sum::<f64>(), cd_base: parts.base, cd_friction: norm * cd_friction, y_plus_max }
}

/// The `i` faces that are no-slip walls (the base, the nose tip): row, wall distance of the first cell and its `y+`.
pub fn i_wall_report(s: &Solver3) {
    let g = &s.grid;
    let rans = s.rans().expect("viscous");
    for t in s.wall_tractions().iter().filter(|t| t.dir == 0) {
        let [i, j, k] = t.idx;
        let f = &g.iface[(k * g.nj + j) * (g.ni + 1) + i];
        let cell = if g.part[g.cell(i, j, k)] == 0 { g.cell(i, j, k) } else { g.cell(i - 1, j, k) };
        let x = g.xc[cell];
        let d_n = ((x[0] - f.c[0]) * t.n[0] + (x[1] - f.c[1]) * t.n[1] + (x[2] - f.c[2]) * t.n[2]).abs();
        let tau = (t.tau[0] * t.tau[0] + t.tau[1] * t.tau[1] + t.tau[2] * t.tau[2]).sqrt();
        let w = &s.u[cell];
        let yp = d_n * (w[0] * tau).sqrt() / rans.mu[cell];
        if j % 4 == 0 || j > 40 {
            println!(
                "  i-wall (i {i}, j {j}) r {:.4} d {d_n:.2e} y+ {yp:.2} tau {tau:.3e}  u_t {:.4}",
                f.c[1].hypot(f.c[2]),
                (w[2] * w[2] + w[3] * w[3]).sqrt() / w[0]
            );
        }
    }
}

/// `n` iterations of the 3D solver; the residual history. Prints a line every `every` iterations.
pub fn iterate3(c3: &Case3, s: &mut Solver3, n: usize, every: usize) -> Vec<f64> {
    let t0 = Instant::now();
    let mut hist = Vec::with_capacity(n);
    let trace = std::env::var_os("TRACE").is_some();
    let mut prev = s.u.clone();
    for it in 0..n {
        if trace {
            prev.clone_from(&s.u);
        }
        let r = s.step();
        hist.push(r);
        if trace && (it < 40 || it % 10 == 9) && it < 200 {
            let (sn, cs) = (0.5 * s.grid.theta_span).sin_cos();
            let (mut sw, mut at, mut rad) = (0.0f64, 0, 0.0f64);
            for (c, q) in s.u.iter().enumerate() {
                if s.grid.part[c] == 0 {
                    let t = (q[2] * cs - q[3] * sn).abs();
                    if t > sw {
                        (sw, at) = (t, c);
                    }
                    rad = rad.max((q[2] * sn + q[3] * cs).abs());
                }
            }
            println!("  3D it {:3}  r {r:.4e}  max swirl momentum {sw:.3e} at ({}, {})  max radial {rad:.3e}", it + 1, at % s.grid.ni, at / s.grid.ni);
        }
        if !r.is_finite() {
            println!("  3D: non-finite residual at iteration {}", it + 1);
            if trace {
                // the state before the failing step: the cell of the lowest pressure and of the largest speed
                let g = &s.grid;
                let (mut pmin, mut at_p, mut vmax, mut at_v) = (f64::INFINITY, 0, 0.0f64, 0);
                for (c, q) in prev.iter().enumerate() {
                    if g.part[c] != 0 {
                        continue;
                    }
                    let w = bowshock_cfd::solver::three_d::gas::cons_to_prim3(q);
                    let v = (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt();
                    if w[4] < pmin {
                        (pmin, at_p) = (w[4], c);
                    }
                    if v > vmax {
                        (vmax, at_v) = (v, c);
                    }
                }
                println!("  3D: before: p min {pmin:.4e} at ({}, {}), |v| max {vmax:.3} at ({}, {})", at_p % g.ni, at_p / g.ni, at_v % g.ni, at_v / g.ni);
            }
            break;
        }
        if every > 0 && (it + 1) % every == 0 {
            let f = forces3(c3, s);
            println!(
                "  3D it {:5}  r {:.3e}  cd {:.5} (p {:.5} f {:.5} base {:.5})  y+ {:.3}  {:.1} s",
                it + 1,
                r,
                f.total(),
                f.cd_pressure,
                f.cd_friction,
                f.cd_base,
                f.y_plus_max,
                t0.elapsed().as_secs_f64()
            );
        }
    }
    hist
}

/// The 2D solver of `case` for `n` iterations and its result record at the end.
pub fn run2(case: &Case, n: usize, every: usize) -> (Solver, PointResult, f64) {
    let mut s = case.build_solver();
    let t0 = Instant::now();
    let mut hist = Vec::with_capacity(n);
    for it in 0..n {
        let r = s.step();
        hist.push(r);
        if !r.is_finite() {
            println!("  2D: non-finite residual at iteration {}", it + 1);
            break;
        }
        if every > 0 && (it + 1) % every == 0 {
            println!("  2D it {:5}  r {:.3e}  {:.1} s", it + 1, r, t0.elapsed().as_secs_f64());
        }
    }
    let secs = t0.elapsed().as_secs_f64();
    let rmax = hist.iter().skip(20).fold(0.0f64, |m, &r| m.max(r));
    let res = run::finish(case, &s, hist, rmax, Vec::new(), StopReason::MaxIterations);
    (s, res, secs)
}

/// The `n` fluid cells where the 2D and the wedge state differ most (`|dU| / (1 + |U|)` of the component of the largest difference), with their position.
pub fn print_worst(s2: &Solver, s3: &Solver3, n: usize) {
    let g = &s3.grid;
    let (sn, cs) = (0.5 * g.theta_span).sin_cos();
    let mut diffs: Vec<(f64, usize)> = (0..g.ni * g.nj)
        .filter(|&c| g.part[c] == 0)
        .map(|c| {
            let (a, b) = (&s2.u[c], &s3.u[c]);
            let rad = b[2] * sn + b[3] * cs;
            let d = [
                (a[0] - b[0]).abs() / (1.0 + a[0].abs()),
                (a[1] - b[1]).abs() / (1.0 + a[1].abs()),
                (a[2] - rad).abs() / (1.0 + a[2].abs()),
                (a[3] - b[4]).abs() / (1.0 + a[3].abs()),
            ];
            (d.iter().copied().fold(0.0, f64::max), c)
        })
        .collect();
    diffs.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (d, c) in diffs.iter().take(n) {
        println!("  |dU|/(1+|U|) {d:.3e} at ({}, {})  x {:.3} r {:.4}", c % g.ni, c / g.ni, g.xc[*c][0], g.xc[*c][1].hypot(g.xc[*c][2]));
    }
}

/// The largest `|dU| / (1 + |U|)` between the 2D state and the wedge's over the fluid cells of centroid radius `r >= r_min` (near the axis the two discretisations differ by `O(h / r)`), per conserved component and where;
/// the 3D momentum is rotated into the radial direction at the wedge mid-plane, and the swirl momentum is the last entry of the first array.
pub fn state_difference(s2: &Solver, s3: &Solver3, r_min: f64) -> ([f64; 5], (usize, usize)) {
    let g3: &Grid3 = &s3.grid;
    assert_eq!((s2.grid.ni, s2.grid.nj), (g3.ni, g3.nj), "same cells");
    let th = 0.5 * g3.theta_span;
    let (sn, cs) = th.sin_cos();
    let (mut worst, mut at) = ([0.0f64; 5], (0, 0));
    let mut top = 0.0;
    for j in 0..g3.nj {
        for i in 0..g3.ni {
            let c = j * g3.ni + i;
            if g3.part[c] != 0 || g3.xc[c][1].hypot(g3.xc[c][2]) < r_min {
                continue;
            }
            let (a, b): (&[f64; 4], &Cons3) = (&s2.u[c], &s3.u[c]);
            let rad = b[2] * sn + b[3] * cs;
            let swirl = b[2] * cs - b[3] * sn;
            let d = [
                (a[0] - b[0]).abs() / (1.0 + a[0].abs()),
                (a[1] - b[1]).abs() / (1.0 + a[1].abs()),
                (a[2] - rad).abs() / (1.0 + a[2].abs()),
                (a[3] - b[4]).abs() / (1.0 + a[3].abs()),
                swirl.abs(),
            ];
            for q in 0..5 {
                worst[q] = worst[q].max(d[q]);
            }
            let m = d[..4].iter().copied().fold(0.0, f64::max);
            if m > top {
                top = m;
                at = (i, j);
            }
        }
    }
    (worst, at)
}

/// The wedge state as the 2D state of its cells: `(rho, rho u, rho v_r, E)`, the radial momentum from the Cartesian components at the mid-plane of the wedge.
pub fn as_2d(s3: &Solver3) -> Vec<[f64; 4]> {
    let (sn, cs) = (0.5 * s3.grid.theta_span).sin_cos();
    s3.u.iter().map(|b| [b[0], b[1], b[2] * sn + b[3] * cs, b[4]]).collect()
}

/// The largest `|dU| / (1 + |U|)` between two 2D-form states `a` (the reference) and `b` over the fluid cells of `g` with `r >= r_min`.
pub fn array_difference(a: &[[f64; 4]], b: &[[f64; 4]], g: &Grid3, r_min: f64) -> f64 {
    (0..g.ni * g.nj)
        .filter(|&c| g.part[c] == 0 && g.xc[c][1].hypot(g.xc[c][2]) >= r_min)
        .map(|c| (0..4).map(|q| (a[c][q] - b[c][q]).abs() / (1.0 + a[c][q].abs())).fold(0.0, f64::max))
        .fold(0.0, f64::max)
}
