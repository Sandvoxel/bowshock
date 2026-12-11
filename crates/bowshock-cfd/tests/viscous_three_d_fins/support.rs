//! Case builders, run loop and reports shared by the finned-grid tests.

use super::*;

pub fn env<T: std::str::FromStr>(key: &str, default: T) -> T {
    std::env::var(key).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

/// The G-F1 fins: thin double wedge (t/c 2 %), chord 0.5 d, span 0.5 d, `n` of them.
pub fn gf1_fins(n: u32) -> Fins3 {
    let (chord, tc) = (0.5, 0.02);
    Fins3 {
        count: n,
        root_chord: chord,
        tip_chord: chord,
        span: 0.5,
        sweep: 0.0,
        thickness: tc * chord,
        te_to_base: 0.0,
        profile: FinProfile::DoubleWedge,
        planform: None,
    }
}

pub fn flow() -> WallFlow {
    WallFlow {
        re_c: env("RE_C", 1.0e6),
        mach_max: env("MACH_MAX", 2.0),
        ks_body: 0.0,
        ks_fin: 0.0,
        sutherland: bowshock_cfd::engine::three_d::case::SUTHERLAND_SEA_LEVEL,
    }
}

pub fn tier() -> Tier {
    match std::env::var("TIER").as_deref() {
        Ok("fine") => Tier::Fine(flow()),
        _ => Tier::Coarse(flow()),
    }
}

/// The body of the experiments: the ANF (`BODY=anf`, default: 10 d long) or a short cone-cylinder of the same nose (`BODY=short`, `TUBE` d of tube, default 1.5).
pub fn body() -> BaseBody {
    match std::env::var("BODY").as_deref() {
        Ok("short") => BaseBody::cylinder(Body { nose: Nose::Cone { half_angle: 10f64.to_radians() } }, env("TUBE", 1.5)),
        _ => Case3::anf_body(),
    }
}

pub fn resolution(mut c: Case3) -> Case3 {
    if let Some(n) = std::env::var("CHORD_CELLS").ok().and_then(|v| v.parse().ok()) {
        c.grid.fin_chord_cells = Some(n);
    }
    if let Some(n) = std::env::var("SPAN_CELLS").ok().and_then(|v| v.parse().ok()) {
        c.grid.span_cells = Some(n);
    }
    c
}

/// The finned sector of the G-F1 case.
pub fn sector_case(mach: f64, n: u32, level: u32) -> Case3 {
    let mut c = Case3::sector(mach, body(), gf1_fins(n), tier(), level);
    if let Some(nk) = std::env::var("NK").ok().and_then(|v| v.parse().ok()) {
        c.grid.nk = nk;
    }
    resolution(c)
}

/// The finned half domain of the same body at incidence `ALPHA` degrees.
pub fn half_case(mach: f64, n: u32, level: u32) -> Case3 {
    resolution(Case3::base_half(mach, env("ALPHA", 0.0f64).to_radians(), body(), Some(gf1_fins(n)), tier(), level))
}

pub fn describe(label: &str, g: &Grid3) {
    let n = g.ni * g.nj * g.nk;
    let dead = g.part.iter().filter(|&&p| p == bowshock_cfd::solver::three_d::grid::PART_DEAD).count();
    let solid = g.part.iter().filter(|&&p| p != 0).count();
    println!(
        "{label}: {} x {} x {} = {n} cells, {dead} dead, {solid} solid, sym {:?}, theta_span {:.4}, axis runs {}, wall_j0 {:?}",
        g.ni,
        g.nj,
        g.nk,
        g.sym,
        g.theta_span,
        g.axis.len(),
        g.wall_j0
    );
    let vmin = g.vol.iter().zip(&g.part).filter(|(_, &p)| p == 0).map(|(v, _)| *v).fold(f64::INFINITY, f64::min);
    println!("  parts {:?}  roughness {:?}  min fluid cell volume {vmin:.3e}", g.parts, g.roughness);
}

/// The viscous solver on the grid of `case` with the numerics of the 2D wall-resolved cases (`Numerics::viscous`: van Albada + the low-Mach correction and
/// preconditioning below Mach 1, minmod above, `cfl_max` 50 / 20, `DtMode::Sum`, 3 sub-iterations, 200 first-order iterations, characteristic outflow).
pub fn build(case: &Case3) -> Solver3 {
    let grid = body_grid3(&case.grid).expect("grid");
    let mut s = case.solver_on(grid);
    let subsonic = case.mach < 1.0;
    let p = ImplicitParams {
        dt_mode: DtMode::Sum,
        cfl_max: env("CFL", if subsonic { 50.0 } else { 20.0 }),
        growth: env("GROWTH", 1.02),
        sub_iters: env("SUB", 3),
        low_mach_precond: env("PRECOND", u8::from(subsonic)) != 0,
        line_solve: if std::env::var("LINES").as_deref() == Ok("diag") { LineSolve3::DiagonalCorrected } else { LineSolve3::Block },
        ..ImplicitParams::DEFAULT
    };
    s.cfg.scheme = Scheme3::Implicit(p);
    s.cfg.limiter = if subsonic { bowshock_cfd::solver::limiter::Limiter::VanAlbada } else { bowshock_cfd::solver::limiter::Limiter::Minmod };
    s.cfg.low_mach = subsonic;
    s.cfg.first_order_iters = 200;
    let re_c = flow().re_c;
    let v = Viscous { re_c, sutherland: 110.4 / 288.15, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 };
    let ks = s.grid.wall_ks();
    let opts = RansOpts3 {
        pressure_outflow: false,
        ks: if ks.iter().any(|&k| k > 0.0) { ks } else { Vec::new() },
        law_i_walls: env("LAW_I", 0u8) != 0,
        ..RansOpts3::default()
    };
    s.set_viscous_with(Some(v), opts);
    s.restart_ramp();
    s
}

/// Friction of the fin walls (and of the body), the viscous traction `tau_x` over the area of the faces against a `Part::Fin(_)` / body part, scaled to the whole body
/// (`2 pi / theta_span` of the domain) as a coefficient on `pi/4` of the nose diameter; `y+` of the first cell (min, mean, max) of the fin side faces.
#[derive(Debug, Default, Clone, Copy)]
pub struct Friction {
    pub fin: f64,
    pub body: f64,
    pub yp_min: f64,
    pub yp_mean: f64,
    pub yp_max: f64,
}

pub fn friction(s: &Solver3, mach: f64) -> Friction {
    let g = &s.grid;
    let fs = s.cfg.freestream;
    let q = 0.5 * fs[0] * fs[1] * fs[1] * 0.0 + 0.5 * mach * mach;
    let norm = (2.0 * std::f64::consts::PI / g.theta_span) / (q * std::f64::consts::FRAC_PI_4);
    let rans = s.rans().expect("viscous");
    let (mut fin, mut body, mut n, mut mean, mut area) = (0.0, 0.0, 0usize, 0.0, 0.0);
    let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
    for t in s.wall_tractions() {
        let [i, j, k] = t.idx;
        // the two cells of the face: the solid side tells the part
        let (cl, ch) = match t.dir {
            0 => (g.cell(i - 1, j, k), g.cell(i, j, k)),
            1 if j > 0 => (g.cell(i, j - 1, k), g.cell(i, j, k)),
            2 if k > 0 => (g.cell(i, j, k - 1), g.cell(i, j, k)),
            _ => continue,
        };
        let (solid, fluid) = if g.part[cl] != 0 { (cl, ch) } else { (ch, cl) };
        match g.part_of(solid % g.ni, (solid / g.ni) % g.nj, solid / (g.ni * g.nj)) {
            Some(Part::Fin(_)) => {
                fin += t.tau[0] * t.area;
                // fin sides: the face normal is azimuthal
                if t.dir == 2 {
                    let f = &g.kface[(k * g.nj + j) * g.ni + i];
                    let x = g.xc[fluid];
                    let d = ((x[0] - f.c[0]) * t.n[0] + (x[1] - f.c[1]) * t.n[1] + (x[2] - f.c[2]) * t.n[2]).abs();
                    let tau = (t.tau[0] * t.tau[0] + t.tau[1] * t.tau[1] + t.tau[2] * t.tau[2]).sqrt();
                    let yp = d * (s.u[fluid][0] * tau).sqrt() / rans.mu[fluid];
                    lo = lo.min(yp);
                    hi = hi.max(yp);
                    mean += yp * t.area;
                    area += t.area;
                    n += 1;
                }
            }
            Some(_) => body += t.tau[0] * t.area,
            None => {}
        }
    }
    let _ = n;
    Friction { fin: norm * fin, body: norm * body, yp_min: lo, yp_mean: mean / area.max(1e-300), yp_max: hi }
}

/// The turbulence quantities at the fin leading edge: over the fin span above the body's boundary layer (`r` 0.7 to 0.95) and the first three azimuthal cells next to the fin plane, the largest `k / k_inf` and `mu_t / mu`
/// within 0.05 d ahead of the first fin cell, 0.05 d behind it (the leading edge) and 0.35 to 0.45 d behind it; an SST stagnation over-production shows as the first two much larger than the third.
pub fn le_report(s: &Solver3) {
    let g = &s.grid;
    let rans = s.rans().expect("viscous");
    let ijk = |c: usize| (c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj));
    let is_fin = |c: usize| {
        let (i, j, k) = ijk(c);
        matches!(g.part_of(i, j, k), Some(Part::Fin(_)))
    };
    let x_le = (0..g.part.len()).filter(|&c| is_fin(c)).map(|c| g.xc[c][0]).fold(f64::INFINITY, f64::min);
    let k_inf = bowshock_cfd::solver::three_d::turbulence::TurbModel::inf(&rans.model)[0];
    let mut zones = [(0.0f64, 0.0f64); 3];
    for c in 0..g.part.len() {
        let (_, _, k) = ijk(c);
        let r = g.xc[c][1].hypot(g.xc[c][2]);
        if g.part[c] != 0 || k > 2 || !(0.7..=0.95).contains(&r) {
            continue;
        }
        let dx = g.xc[c][0] - x_le;
        let zone = if (-0.05..0.0).contains(&dx) {
            0
        } else if (0.0..0.05).contains(&dx) {
            1
        } else if (0.35..0.45).contains(&dx) {
            2
        } else {
            continue;
        };
        zones[zone].0 = zones[zone].0.max(rans.turb[c][0] / k_inf);
        zones[zone].1 = zones[zone].1.max(rans.mu_t[c] / rans.mu[c]);
    }
    println!(
        "    fin LE (x {x_le:.3}): k/k_inf, mu_t/mu max: ahead {:.1} {:.1}  at the edge {:.1} {:.1}  developed {:.1} {:.1}",
        zones[0].0, zones[0].1, zones[1].0, zones[1].1, zones[2].0, zones[2].1
    );
}

/// `iters` iterations, a line every `every`: residual, drag parts (pressure of nose, aft, base, fins), friction of fins and body, `y+` of the fin sides, the largest
/// `mu_t / mu` and the minimum density / pressure. Stops at a non-finite residual.
pub fn run(label: &str, case: &Case3, iters: usize, every: usize) -> Solver3 {
    let t_setup = Instant::now();
    let mut s = build(case);
    println!("  {label}: solver and viscous set-up (wall distance of every cell, face directions): {:.1} s", t_setup.elapsed().as_secs_f64());
    describe(label, &s.grid);
    let t0 = Instant::now();
    let mut hist: Vec<f64> = Vec::new();
    for it in 0..iters {
        let r = s.step();
        hist.push(r);
        if !r.is_finite() {
            println!("  {label}: non-finite residual at iteration {}", it + 1);
            break;
        }
        if (it + 1) % every == 0 || it + 1 == iters {
            let p = run_3d::drag_parts(case, &s.grid, &s.u, s.cfg.freestream[4]);
            let f = friction(&s, case.mach);
            let rans = s.rans().unwrap();
            let mut mu_t_max = 0.0f64;
            let (mut rho_min, mut p_min) = (f64::INFINITY, f64::INFINITY);
            for c in 0..s.u.len() {
                if s.grid.part[c] != 0 {
                    continue;
                }
                mu_t_max = mu_t_max.max(rans.mu_t[c] / rans.mu[c]);
                let w = cons_to_prim3(&s.u[c]);
                rho_min = rho_min.min(w[0]);
                p_min = p_min.min(w[4]);
            }
            println!(
                "  {label} it {:5}  r {:.3e}  CD p(nose {:.4} aft {:.4} base {:.4} fins {:.4}) fric(fin {:.5} body {:.4})  fin y+ {:.1}/{:.1}/{:.1}  mut/mu max {mu_t_max:.0}  rho min {rho_min:.3} p min {p_min:.3}  {:.1} s ({:.0} ms/it)",
                it + 1,
                r,
                p.nose,
                p.aft.iter().sum::<f64>(),
                p.base,
                p.fin_sides + p.fin_edges + p.fin_tips,
                f.fin,
                f.body,
                f.yp_min,
                f.yp_mean,
                f.yp_max,
                t0.elapsed().as_secs_f64(),
                1e3 * t0.elapsed().as_secs_f64() / (it + 1) as f64
            );
            le_report(&s);
        }
    }
    residual_map(&s);
    if std::env::var_os("PROBE").is_some() {
        axis_probe(&mut s);
    }
    s
}

/// The axis cell of the largest `|d rho / dt|`: the state of its row of `k` cells across the sector, their residuals, and the update of the next step (a limit cycle of the
/// cell shows as an update as large as the swirl it has).
pub fn axis_probe(s: &mut Solver3) {
    let g = &s.grid;
    let Some((c0, _)) = (0..s.res.len())
        .filter(|&c| g.part[c] == 0 && g.is_axis(c % g.ni, (c / g.ni) % g.nj))
        .map(|c| (c, s.res[c][0].abs()))
        .max_by(|a, b| a.1.total_cmp(&b.1))
    else {
        println!("  no axis cell");
        return;
    };
    let (i, j) = (c0 % g.ni, (c0 / g.ni) % g.nj);
    println!("  axis probe at i {i} j {j}: x {:.4}", g.xc[c0][0]);
    let (nk, ni, nj) = (g.nk, g.ni, g.nj);
    let row = |k: usize| (k * nj + j) * ni + i;
    for k in 0..nk {
        let c = row(k);
        let w = s.prim(i, j, k);
        println!(
            "    k {k:2}: r {:.1e} vol {:.1e} dt {:.1e}  w [{:.5} {:.5} {:.2e} {:.2e} {:.5}]  res [{:.1e} {:.1e} {:.1e} {:.1e} {:.1e}]",
            s.grid.xc[c][1].hypot(s.grid.xc[c][2]),
            s.grid.vol[c],
            s.dt[c],
            w[0],
            w[1],
            w[2],
            w[3],
            w[4],
            s.res[c][0],
            s.res[c][1],
            s.res[c][2],
            s.res[c][3],
            s.res[c][4]
        );
    }
    let before = s.u.clone();
    s.step();
    for k in 0..nk {
        let c = row(k);
        let d: Vec<String> = (0..5).map(|m| format!("{:.1e}", s.u[c][m] - before[c][m])).collect();
        println!("    k {k:2}: du [{}]  u [{:.5} {:.5} {:.2e} {:.2e} {:.5}]", d.join(" "), s.u[c][0], s.u[c][1], s.u[c][2], s.u[c][3], s.u[c][4]);
    }
}

/// The cells of the largest `|d rho / dt|` of the last residual evaluation: where the residual that does not fall sits.
pub fn residual_map(s: &Solver3) {
    let g = &s.grid;
    let mut v: Vec<(f64, usize)> = (0..s.res.len()).filter(|&c| g.part[c] == 0).map(|c| (s.res[c][0].abs(), c)).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (r, c) in v.iter().take(8) {
        let (i, j, k) = (c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj));
        let x = g.xc[*c];
        println!(
            "    |d rho/dt| {r:.3e} at ({i}, {j}, {k})  x {:.3} r {:.4} theta {:.3}  vol {:.2e}  mu_t/mu {:.1}",
            x[0],
            x[1].hypot(x[2]),
            x[1].atan2(x[2]),
            g.vol[*c],
            s.rans().unwrap().mu_t[*c] / s.rans().unwrap().mu[*c]
        );
    }
}
/// The `top` no-slip faces of highest `y+` (`d u_tau / nu`, `u_tau` from the face traction) with the wall state of their cell: place, roughness, `ks+`, cell speed, `Re_d`, `k_w / u_tau^2`, `omega_w nu / u_tau^2`, `mu_t,w / mu`;
/// then the same for the largest friction coefficient and, per class of face (`body` / `fin side` / `fin edge` / `fin tip`), the number of faces and the largest `mu_t,w / mu`.
pub fn wall_report(s: &Solver3, top: usize) {
    use bowshock_cfd::solver::three_d::grid::PART_FLUID;
    let (g, r) = (&s.grid, s.rans().expect("viscous"));
    let q_inf = 0.5 * s.cfg.freestream[0] * s.cfg.freestream[1] * s.cfg.freestream[1];
    let mut rows: Vec<(f64, String, String)> = Vec::new();
    for t in s.wall_tractions() {
        let [i, j, k] = t.idx;
        let e = [(1usize, 0usize, 0usize), (0, 1, 0), (0, 0, 1)][t.dir];
        let n = [g.ni, g.nj, g.nk][t.dir];
        let hi = (i < g.ni && j < g.nj && k < g.nk).then(|| g.cell(i, j, k)).filter(|&c| g.part[c] == PART_FLUID && [i, j, k][t.dir] < n);
        let lo = ([i, j, k][t.dir] > 0).then(|| g.cell(i - e.0, j - e.1, k - e.2)).filter(|&c| g.part[c] == PART_FLUID);
        let Some(c) = hi.or(lo) else { continue };
        // the part behind the face
        let behind =
            if Some(c) == hi { (lo.is_none() && [i, j, k][t.dir] > 0).then(|| g.part_of(i - e.0, j - e.1, k - e.2)).flatten() } else { g.part_of(i, j, k) };
        let class = match (t.dir, behind) {
            (_, Some(Part::Fin(_))) => ["fin LE/TE", "fin tip", "fin side"][t.dir],
            (_, Some(Part::Body(_))) => "body",
            (_, Some(p)) => {
                if matches!(p, Part::Sting) {
                    "sting"
                } else {
                    "other"
                }
            }
            _ => "?",
        };
        let w = s.prim(c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj));
        let (rho, mu, d) = (w[0], r.mu[c], r.dwall[c]);
        let nu = mu / rho;
        let tau = (t.tau[0].powi(2) + t.tau[1].powi(2) + t.tau[2].powi(2)).sqrt();
        let u_tau = (tau / rho).sqrt();
        let ks = r.ks.get(c).copied().unwrap_or(0.0);
        let speed = (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt();
        let ws = r.wall[c];
        let line = format!(
            "{class:9} {}  d {d:.2e} ks {ks:.2e}  y+ {:9.2} ks+ {:8.1}  U {speed:.3} Re_d {:8.1}  cf {:.5}  k_w+ {:.3} omega_w+ {:.3e} mu_t,w/mu {:.3e}",
            cell_place(g, c),
            d * u_tau / nu,
            ks * u_tau / nu,
            d * speed / nu,
            tau / q_inf,
            ws[0] / (u_tau * u_tau),
            ws[1] * nu / (u_tau * u_tau),
            ws[2] / mu
        );
        rows.push((d * u_tau / nu, class.to_string(), line));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("  wall report: {} faces; the {top} of highest y+:", rows.len());
    for (_, _, l) in rows.iter().take(top) {
        println!("    {l}");
    }
    for class in ["body", "fin side", "fin LE/TE", "fin tip", "sting", "other", "?"] {
        let of_class: Vec<&(f64, String, String)> = rows.iter().filter(|r| r.1 == class).collect();
        if !of_class.is_empty() {
            let mut v: Vec<f64> = of_class.iter().map(|r| r.0).collect();
            v.sort_by(f64::total_cmp);
            println!("    {class:10}: {:6} faces, y+ median {:8.2} 90 % {:8.2} max {:10.2}", v.len(), v[v.len() / 2], v[v.len() * 9 / 10], v[v.len() - 1]);
            // `of_class` is sorted by falling y+: the face at the median, and the one at the 90th percentile from the top
            println!("      median face: {}", of_class[of_class.len() / 2].2);
            println!("      10 % face:   {}", of_class[of_class.len() / 10].2);
        }
    }
}

/// The place of cell `c` in the grid: indices, `x`, radius, azimuth, volume, whether it is on the axis, and the solid parts among its six neighbours.
pub fn cell_place(g: &Grid3, c: usize) -> String {
    let (i, j, k) = (c % g.ni, (c / g.ni) % g.nj, c / (g.ni * g.nj));
    let x = g.xc[c];
    let mut near = String::new();
    for (di, dj, dk) in [(-1i64, 0i64, 0i64), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
        let (a, b, d) = (i as i64 + di, j as i64 + dj, k as i64 + dk);
        if a >= 0 && b >= 0 && d >= 0 && (a as usize) < g.ni && (b as usize) < g.nj && (d as usize) < g.nk {
            if let Some(p) = g.part_of(a as usize, b as usize, d as usize) {
                near.push_str(&format!("{p:?} "));
            }
        }
    }
    format!(
        "({i}, {j}, {k}) x {:.3} r {:.4} theta {:.3} vol {:.2e} axis {} next to [{near}]",
        x[0],
        x[1].hypot(x[2]),
        x[1].atan2(x[2]),
        g.vol[c],
        g.is_axis(i, j)
    )
}

/// The cells whose density or pressure changed most in the step from `prev` to the current state (relative to `prev`), and the largest change of the whole fluid: where an
/// instability starts, before any cell is far from the free stream. Prints a line for `n` cells.
pub fn track_change(s: &Solver3, prev: &[bowshock_cfd::solver::three_d::gas::Cons3], it: usize, n: usize) {
    let g = &s.grid;
    let mut rows: Vec<(f64, usize)> = (0..prev.len())
        .filter(|&c| g.part[c] == 0)
        .map(|c| {
            let (a, b) = (cons_to_prim3(&prev[c]), cons_to_prim3(&s.u[c]));
            (((b[0] - a[0]) / a[0]).abs().max(((b[4] - a[4]) / a[4]).abs()), c)
        })
        .collect();
    rows.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (d, c) in rows.iter().take(n) {
        let w = cons_to_prim3(&s.u[*c]);
        println!("  TRACK {it} d {d:.3e} rho {:.3} p {:.3} |u| {:.2} at {}", w[0], w[4], (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt(), cell_place(g, *c));
        if std::env::var_os("TRACK_DETAIL").is_some() {
            let (i, j, k) = (*c % g.ni, (*c / g.ni) % g.nj, *c / (g.ni * g.nj));
            let show = |tag: &str, a: i64, b: i64, e: i64| {
                let (ii, jj, kk) = (i as i64 + a, j as i64 + b, k as i64 + e);
                if ii < 0 || jj < 0 || kk < 0 || ii as usize >= g.ni || jj as usize >= g.nj || kk as usize >= g.nk {
                    return;
                }
                let n = g.cell(ii as usize, jj as usize, kk as usize);
                if g.part[n] != 0 {
                    return;
                }
                let (p0, p1) = (cons_to_prim3(&prev[n]), cons_to_prim3(&s.u[n]));
                println!(
                    "      {tag:>3} ({ii},{jj},{kk}) rho {:.4}->{:.4} u {:.3}->{:.3} v {:.3}->{:.3} w {:.3}->{:.3} p {:.4}->{:.4}",
                    p0[0], p1[0], p0[1], p1[1], p0[2], p1[2], p0[3], p1[3], p0[4], p1[4]
                );
            };
            show("c", 0, 0, 0);
            for (tag, a, b, e) in [("i-", -1, 0, 0), ("i+", 1, 0, 0), ("j-", 0, -1, 0), ("j+", 0, 1, 0), ("k-", 0, 0, -1), ("k+", 0, 0, 1)] {
                show(tag, a, b, e);
            }
        }
    }
}

/// Where a state is about to blow up: the cells of lowest pressure, lowest density and highest speed (and any non-finite one), with their place in the grid.
pub fn blowup_report(s: &Solver3, u: &[bowshock_cfd::solver::three_d::gas::Cons3]) {
    let g = &s.grid;
    let rows: Vec<(usize, [f64; 5])> = (0..u.len()).filter(|&c| g.part[c] == 0).map(|c| (c, cons_to_prim3(&u[c]))).collect();
    let bad = rows.iter().filter(|(_, w)| !w.iter().all(|x| x.is_finite())).count();
    println!("    non-finite fluid cells: {bad} of {}", rows.len());
    let place = |c: usize| cell_place(g, c);
    let mut by_p: Vec<&(usize, [f64; 5])> = rows.iter().filter(|(_, w)| w[4].is_finite()).collect();
    by_p.sort_by(|a, b| a.1[4].total_cmp(&b.1[4]));
    for (c, w) in by_p.iter().take(4) {
        println!("    low p {:.3e} rho {:.3e} |u| {:.2} at {}", w[4], w[0], (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt(), place(*c));
    }
    let mut by_v: Vec<&(usize, [f64; 5])> = rows.iter().filter(|(_, w)| w.iter().all(|x| x.is_finite())).collect();
    by_v.sort_by(|a, b| (b.1[1] * b.1[1] + b.1[2] * b.1[2] + b.1[3] * b.1[3]).total_cmp(&(a.1[1] * a.1[1] + a.1[2] * a.1[2] + a.1[3] * a.1[3])));
    for (c, w) in by_v.iter().take(3) {
        println!("    fast |u| {:.2} rho {:.3e} p {:.3e} at {}", (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt(), w[0], w[4], place(*c));
    }
    if let Some((c, _)) = rows.iter().find(|(_, w)| !w.iter().all(|x| x.is_finite())) {
        println!("    first non-finite cell at {}", place(*c));
    }
}
