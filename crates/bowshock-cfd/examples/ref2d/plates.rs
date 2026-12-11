//! Plate cases G1, G2, G2r on the 2D `Solver` in the annulus formulation.

use super::*;

// ---------------------------------------------------------------------------------------------------------------------------------
// Plates (G1, G2, G2r): the 2D `Solver` in the annulus formulation, copied from the tests of `bowshock-cfd` (`viscous.rs`, `turbulence.rs`)

pub struct Plate {
    pub solver: Solver,
    pub visc: Viscous,
    pub mach: f64,
}

pub fn plate(laminar: bool, ks: f64) -> Plate {
    let mach = 0.2;
    let (grid, re_c, turbulence, wall_i_start) = if laminar {
        (
            plate_grid(&PlateGridParams { r0: 20.0, x_up: 0.5, length: 1.0, height: 0.6, n_up: 20, n_plate: 80, nj: 64, dx_le: 0.005, dr_wall: 2e-4 }),
            1e6,
            Turbulence::Laminar,
            20,
        )
    } else {
        (
            plate_grid(&PlateGridParams { r0: 20.0, x_up: 0.33, length: 2.0, height: 1.0, n_up: 24, n_plate: 112, nj: 72, dx_le: 0.002, dr_wall: 4e-6 }),
            2.5e7,
            Turbulence::Sst,
            24,
        )
    };
    let cfg = Config {
        cfl: 0.5,
        limiter: Limiter::VanAlbada,
        freestream: freestream(mach),
        bc: [Bc::Characteristic, Bc::PressureOutflow, Bc::SlipWall, Bc::Characteristic],
        first_order_iters: 50,
    };
    let mut solver = Solver::new(grid, cfg);
    solver.low_mach = true;
    solver.set_scheme(Scheme::Implicit(ImplicitParams::VISCOUS));
    let visc = Viscous { re_c, sutherland: 0.368, turbulence, wall_i_start, roughness: ks };
    solver.set_viscous(Some(visc));
    Plate { solver, visc, mach }
}

impl Plate {
    /// Wall face (j = 0, i >= i0) nearest to `x_target`: `(x of the face, local skin friction cf = (mu + mu_t,w) u_t / d_n / (0.5 M^2))`
    /// (`bowshock-cfd::viscous::tests::cf_at`).
    pub fn cf_at(&self, x_target: f64) -> (f64, f64) {
        let (s, v, mach) = (&self.solver, &self.visc, self.mach);
        let g = &s.grid;
        let i = (v.wall_i_start..g.ni).min_by(|&a, &b| face_dx(g, a, x_target).total_cmp(&face_dx(g, b, x_target))).expect("plate faces");
        let f = &g.jface[i];
        let (xf, rf) = (0.5 * (g.node(i, 0).0 + g.node(i + 1, 0).0), 0.5 * (g.node(i, 0).1 + g.node(i + 1, 0).1));
        let w = s.prim(i, 0);
        let (tx, tr) = (f.nr, -f.nx);
        let ut = w[1] * tx + w[2] * tr;
        let dn = ((g.xc[i] - xf) * f.nx + (g.rc[i] - rf) * f.nr).abs();
        let mu = v.mu(temperature(&w));
        let mu_tw = if v.rough() { w[0] * aupoix_wall(mu / w[0], w[1].hypot(w[2]), dn, v.roughness)[2] } else { 0.0 };
        (xf, (mu + mu_tw) * ut / dn / (0.5 * mach * mach))
    }

    /// First-cell `y+` and wall-unit quantities at the cell column nearest to `x_target`: `(y+, ks+, k_w+, omega_w+, nu_t,w/nu, max mu_t/mu_inf)`.
    pub fn wall_units(&self, x_target: f64, cf: f64) -> (f64, f64, f64, f64, f64, f64) {
        let (s, v, mach) = (&self.solver, &self.visc, self.mach);
        let g = &s.grid;
        let i = (v.wall_i_start..g.ni).min_by(|&a, &b| (g.xc[a] - x_target).abs().total_cmp(&(g.xc[b] - x_target).abs())).expect("plate cells");
        let f = &g.jface[i];
        let (xf, rf) = (0.5 * (g.node(i, 0).0 + g.node(i + 1, 0).0), 0.5 * (g.node(i, 0).1 + g.node(i + 1, 0).1));
        let dn = ((g.xc[i] - xf) * f.nx + (g.rc[i] - rf) * f.nr).abs();
        let w = s.prim(i, 0);
        let nu = v.mu(temperature(&w)) / w[0];
        let u2 = 0.5 * mach * mach * cf / w[0];
        let (ks_plus, y_plus) = (u2.sqrt() * v.roughness / nu, dn * u2.sqrt() / nu);
        let [k_w, om_w, nut] = if v.roughness > 0.0 { aupoix_wall(nu, w[1].hypot(w[2]), dn, v.roughness) } else { [0.0, 60.0 * nu / (BETA1 * dn * dn), 0.0] };
        let mu_t_max = if v.turbulence == Turbulence::Sst { (0..g.nj).map(|j| s.mu_t[j * g.ni + i]).fold(0.0f64, f64::max) * v.re_c } else { 0.0 };
        (y_plus, ks_plus, k_w / u2, om_w * nu / u2, nut / nu, mu_t_max)
    }
}

pub fn face_dx(g: &bowshock_cfd::solver::axisymmetric::grid::Grid, i: usize, x_target: f64) -> f64 {
    (0.5 * (g.node(i, 0).0 + g.node(i + 1, 0).0) - x_target).abs()
}

/// Iterates a plate as the unit tests do: until the density residual dropped `orders` from its peak (after iteration 20) or `max_iter`
/// (G1 also stops when both checked cf values changed by < 1e-5 in 250 iterations).
pub fn iterate_plate(p: &mut Plate, orders: f64, max_iter: usize, g1_stations: Option<[f64; 2]>) -> (usize, f64, f64, bool) {
    let (mut peak, mut last, mut iters, mut converged) = (0.0f64, f64::INFINITY, 0, false);
    let mut cf_prev = [f64::NAN; 2];
    for it in 0..max_iter {
        let r = p.solver.step();
        iters = it + 1;
        last = r;
        if it > 20 {
            peak = peak.max(r);
            if peak / r >= 10f64.powf(orders) {
                converged = true;
                break;
            }
        }
        if let Some(st) = g1_stations {
            if it % 250 == 249 {
                let cf = [p.cf_at(st[0]).1, p.cf_at(st[1]).1];
                let settled = cf.iter().zip(&cf_prev).all(|(c, q)| (c / q - 1.0).abs() < 1e-5);
                cf_prev = cf;
                if settled {
                    converged = true;
                    break;
                }
            }
        }
    }
    (iters, peak, last, converged)
}

pub fn plate_record(id: &str, gates: &[&str], inputs: Value, iters: (usize, f64, f64, bool), stations: Vec<Value>, wall_s: f64) -> Value {
    let (n, peak, last, converged) = iters;
    json!({
        "id": id, "group": "plates", "gates": gates, "inputs": inputs,
        "backend": "Cpu", "precision": "f64", "gpu": null,
        "numbers": {"iterations": n, "density_residual_peak": peak, "density_residual_last": last, "drop_orders": (peak / last).log10(),
                    "converged": converged, "stations": stations},
        "wall_s": wall_s,
    })
}

pub fn plate_cases() -> Vec<Value> {
    let mut out = Vec::new();
    // G1: laminar flat plate, Blasius, Re_x = re_c M x
    {
        println!("ref2d: plate-g1 ...");
        let t0 = Instant::now();
        let mut p = plate(true, 0.0);
        let it = iterate_plate(&mut p, 5.0, 6000, Some([0.5, 0.9]));
        let stations: Vec<Value> = [0.5, 0.9]
            .iter()
            .map(|&xt| {
                let (x, cf) = p.cf_at(xt);
                let reference = 0.664 / (p.visc.re_c * p.mach * x).sqrt();
                json!({"x": x, "cf": cf, "reference": reference, "reference_name": "Blasius 0.664/sqrt(Re_x)", "error": cf / reference - 1.0, "gated": true})
            })
            .collect();
        let inputs = json!({"kind": "plate", "case": "G1", "mach": 0.2, "re_c": 1e6, "turbulence": "laminar", "ks": 0.0,
            "grid": {"r0": 20.0, "x_up": 0.5, "length": 1.0, "height": 0.6, "n_up": 20, "n_plate": 80, "nj": 64, "dx_le": 0.005, "dr_wall": 2e-4},
            "stop": "density residual 5 orders or cf stationary to 1e-5 per 250 iterations, 6000 max"});
        out.push(plate_record("plate-g1", &["G-V1"], inputs, it, stations, t0.elapsed().as_secs_f64()));
    }
    // G2 and G2r: fully turbulent plate (SST), x = 0.97 gate station; correlation 0.37 / log10(5e6 x)^2.584, rough: Mills-Hang
    for (id, ks, gates) in [("plate-g2", 0.0, &["G-V2"][..]), ("plate-g2r", 1e-3 * 0.97, &["G-V2"][..])] {
        println!("ref2d: {id} ...");
        let t0 = Instant::now();
        let mut p = plate(false, ks);
        let it = iterate_plate(&mut p, 4.0, 20_000, None);
        let targets: &[f64] = if ks > 0.0 { &[0.97] } else { &[0.25, 0.5, 0.75, 0.97] };
        let stations: Vec<Value> = targets
            .iter()
            .map(|&xt| {
                let (x, cf) = p.cf_at(xt);
                let (y_plus, ks_plus, k_plus, om_plus, nut_ratio, mu_t_max) = p.wall_units(xt, cf);
                let (reference, name) = if ks > 0.0 {
                    ((3.476 + 0.707 * (x / ks).ln()).powf(-2.46), "Mills-Hang (3.476 + 0.707 ln(x/ks))^-2.46")
                } else {
                    (0.37 / (5e6 * x).log10().powf(2.584), "0.37 / log10(5e6 x)^2.584")
                };
                json!({"x": x, "cf": cf, "reference": reference, "reference_name": name, "error": cf / reference - 1.0, "gated": xt == 0.97,
                       "y_plus": y_plus, "ks_plus": ks_plus, "k_w_plus": k_plus, "omega_w_plus": om_plus, "nu_t_w_over_nu": nut_ratio, "max_mu_t_over_mu_inf": mu_t_max})
            })
            .collect();
        let inputs = json!({"kind": "plate", "case": if ks > 0.0 { "G2r" } else { "G2" }, "mach": 0.2, "re_c": 2.5e7, "turbulence": "sst", "ks": ks,
            "grid": {"r0": 20.0, "x_up": 0.33, "length": 2.0, "height": 1.0, "n_up": 24, "n_plate": 112, "nj": 72, "dx_le": 0.002, "dr_wall": 4e-6},
            "gate_station_x": 0.97, "stop": "density residual 4 orders, 20000 max"});
        out.push(plate_record(id, gates, inputs, it, stations, t0.elapsed().as_secs_f64()));
    }
    out
}
