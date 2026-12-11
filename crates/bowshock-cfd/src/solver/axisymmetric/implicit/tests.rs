use super::*;
use crate::solver::axisymmetric::gas::physical_flux;

#[test]
fn flux_jacobian_matches_finite_differences() {
    let w: Prim = [1.2, 0.7, -0.3, 0.9];
    for (nx, nr) in [(1.0, 0.0), (0.0, 1.0), (0.6, -0.8), (-0.28, 0.96)] {
        let a = flux_jacobian(&w, nx, nr);
        let u0 = prim_to_cons(&w);
        for q in 0..4 {
            let h = 1e-6;
            let (mut up, mut um) = (u0, u0);
            up[q] += h;
            um[q] -= h;
            let fp = physical_flux(&cons_to_prim(&up), nx, nr);
            let fm = physical_flux(&cons_to_prim(&um), nx, nr);
            for r in 0..4 {
                let fd = (fp[r] - fm[r]) / (2.0 * h);
                assert!((fd - a[4 * r + q]).abs() < 1e-7, "n=({nx},{nr}) A[{r}][{q}] = {} vs fd {fd}", a[4 * r + q]);
            }
        }
    }
}

#[test]
fn block_solver_inverts_a_random_diagonally_dominant_system() {
    let n = 7;
    let mut seed = 12345u64;
    let mut rnd = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64 / (1u64 << 31) as f64) - 0.5
    };
    let blocks = |rnd: &mut dyn FnMut() -> f64, diag: f64| -> M4 {
        let mut m = ZERO;
        for k in 0..16 {
            m[k] = 0.3 * rnd();
        }
        for q in 0..4 {
            m[5 * q] += diag;
        }
        m
    };
    let lo: Vec<M4> = (0..n).map(|_| blocks(&mut rnd, 0.0)).collect();
    let d: Vec<M4> = (0..n).map(|_| blocks(&mut rnd, 3.0)).collect();
    let up: Vec<M4> = (0..n).map(|_| blocks(&mut rnd, 0.0)).collect();
    let rhs: Vec<Cons> = (0..n).map(|_| [rnd(), rnd(), rnd(), rnd()]).collect();
    let mut x = rhs.clone();
    let mut y = vec![ZERO; n];
    block_thomas(n, &lo, &d, &up, &mut x, &mut y);
    for k in 0..n {
        let mut r = mv(&d[k], &x[k]);
        if k > 0 {
            let a = mv(&lo[k], &x[k - 1]);
            for q in 0..4 {
                r[q] += a[q];
            }
        }
        if k + 1 < n {
            let a = mv(&up[k], &x[k + 1]);
            for q in 0..4 {
                r[q] += a[q];
            }
        }
        for q in 0..4 {
            assert!((r[q] - rhs[k][q]).abs() < 1e-12);
        }
    }
}

#[test]
fn abs_jacobian_squares_to_a_squared() {
    // |A|^2 = A^2 (A diagonalisable, no entropy fix active for these eigenvalues)
    let w: Prim = [1.2, 0.5, -0.2, 0.9];
    for (nx, nr) in [(1.0, 0.0), (0.0, 1.0), (0.6, 0.8), (-0.8, 0.6)] {
        let a = flux_jacobian(&w, nx, nr);
        let ab = abs_jacobian(&w, &w, nx, nr, 0.1);
        let (a2, b2) = (mm(&a, &a), mm(&ab, &ab));
        for k in 0..16 {
            assert!((a2[k] - b2[k]).abs() < 1e-10, "n=({nx},{nr}) entry {k}: {} vs {}", a2[k], b2[k]);
        }
    }
}

/// Weiss-Smith `Gamma` of the spec in `Q = (p, u, v, T)` (R = 1, `T = p / rho`) for the pressure coefficient `theta`.
#[rustfmt::skip]
fn gamma_ws(w: &Prim, theta: f64) -> M4 {
    let [rho, u, v, p] = *w;
    let t = p / rho;
    let rho_t = -rho / t;
    let cp = GAMMA / (GAMMA - 1.0);
    let h = cp * t + 0.5 * (u * u + v * v);
    [
        theta, 0.0, 0.0, rho_t,
        theta * u, rho, 0.0, rho_t * u,
        theta * v, 0.0, rho, rho_t * v,
        theta * h - 1.0, rho * u, rho * v, rho_t * h + rho * cp,
    ]
}

#[test]
fn precondition_matrix_is_identity_at_ur_equal_c_and_inverts() {
    let w: Prim = [1.2, 0.07, -0.03, 0.9];
    let c = sound_speed(&w);
    let p = precond_matrix(&w, c);
    for k in 0..16 {
        assert!((p[k] - EYE[k]).abs() < 1e-14, "P(U_r = c)[{k}] = {}", p[k]);
    }
    let lm = LowMach { ur_min: 0.0 };
    assert_eq!(lm.p_matrix(&[1.2, 3.0 * c, 0.0, 0.9]), EYE);
    for ur in [0.001, 0.05 * c, 0.3 * c] {
        let (p, pi) = (precond_matrix(&w, ur), precond_inverse(&w, ur));
        let e = mm(&p, &pi);
        // and P = Gamma(Theta) Gamma(Theta0)^-1 with the spec's Gamma
        let theta = 1.0 / (ur * ur) + (GAMMA - 1.0) / (c * c);
        let pg = mm(&gamma_ws(&w, theta), &inv4(&gamma_ws(&w, GAMMA / (c * c))));
        for k in 0..16 {
            assert!((e[k] - EYE[k]).abs() < 1e-9, "P P^-1 [{k}] = {} (ur {ur})", e[k]);
            assert!((p[k] - pg[k]).abs() < 1e-9 * (1.0 + pg[k].abs()), "P[{k}] = {} vs Gamma Gamma0^-1 {} (ur {ur})", p[k], pg[k]);
        }
    }
}

#[test]
fn preconditioned_dissipation_squares_to_the_preconditioned_jacobian() {
    // D = P |P^-1 A|  =>  (P^-1 D)^2 = (P^-1 A)^2 (no entropy fix active)
    let w: Prim = [1.2, 0.5, -0.2, 0.9];
    let c = sound_speed(&w);
    let lm = LowMach { ur_min: 0.0 };
    for (nx, nr) in [(1.0, 0.0), (0.0, 1.0), (0.6, 0.8), (-0.8, 0.6)] {
        let a = flux_jacobian(&w, nx, nr);
        let d = abs_jacobian_pc(&w, &w, nx, nr, 1e-6, &lm);
        let ur = (0.5f64 * 0.5 + 0.04).sqrt().min(c);
        let pi = precond_inverse(&w, ur);
        let (m, dm) = (mm(&pi, &a), mm(&pi, &d));
        let (m2, d2) = (mm(&m, &m), mm(&dm, &dm));
        for k in 0..16 {
            assert!((m2[k] - d2[k]).abs() < 1e-9, "n=({nx},{nr}) entry {k}: {} vs {}", m2[k], d2[k]);
        }
    }
}

#[test]
fn preconditioned_dissipation_tends_to_roe_dissipation_as_ur_tends_to_c() {
    let w: Prim = [1.2, 0.5, -0.2, 0.9];
    let c = sound_speed(&w);
    let lm = LowMach { ur_min: (1.0 - 1e-7) * c };
    for (nx, nr) in [(1.0, 0.0), (0.0, 1.0), (0.6, 0.8)] {
        let (d, r) = (abs_jacobian_pc(&w, &w, nx, nr, 1e-6, &lm), abs_jacobian(&w, &w, nx, nr, 1e-6));
        for k in 0..16 {
            assert!((d[k] - r[k]).abs() < 1e-5, "n=({nx},{nr}) entry {k}: {} vs {}", d[k], r[k]);
        }
    }
}

#[test]
fn precondition_speeds_reduce_to_the_standard_ones() {
    let (c, un) = (1.3, -0.4);
    let (u1, c1) = precond_speeds(un, c, c);
    assert!((u1 - un).abs() < 1e-14 && (c1 - c).abs() < 1e-14);
    let b = 0.01f64;
    let (u1, c1) = precond_speeds(un, c, c * b.sqrt());
    let lam = (un.abs() * (1.0 + b) + (un * un * (1.0 - b) * (1.0 - b) + 4.0 * b * c * c).sqrt()) / 2.0;
    assert!((u1.abs() + c1 - lam).abs() < 1e-14);
}

/// A strongly curved axisymmetric grid (axis at j = 0), with a solid block when `block` is set.
fn curved(ni: usize, nj: usize) -> crate::solver::axisymmetric::grid::Grid {
    let (mut x, mut r) = (vec![0.0; (ni + 1) * (nj + 1)], vec![0.0; (ni + 1) * (nj + 1)]);
    for j in 0..=nj {
        for i in 0..=ni {
            let (s, t) = (i as f64 / ni as f64, j as f64 / nj as f64);
            let k = j * (ni + 1) + i;
            x[k] = 2.0 * s + 0.15 * (3.0 * t).sin() * (2.0 * s).cos() + 0.1 * t * t;
            r[k] = t * (1.0 + 0.3 * s) * (1.0 + 0.2 * t) + 0.05 * (4.0 * s).sin() * t * (1.0 - t);
        }
    }
    crate::solver::axisymmetric::grid::Grid::from_nodes(ni, nj, x, r)
}

#[test]
fn implicit_scheme_preserves_the_free_stream() {
    use crate::solver::axisymmetric::gas::freestream;
    use crate::solver::axisymmetric::solver::{Config, Scheme};
    use crate::solver::limiter::Limiter;
    for mach in [0.1, 0.5, 0.9] {
        for outflow in [Bc::Characteristic, Bc::PressureOutflow] {
            let fs = freestream(mach);
            let cfg = Config {
                cfl: 0.5,
                limiter: Limiter::VanAlbada,
                freestream: fs,
                bc: [Bc::Characteristic, outflow, Bc::SlipWall, Bc::Characteristic],
                first_order_iters: 0,
            };
            let mut s = Solver::new(curved(24, 16), cfg);
            s.low_mach = true;
            s.set_scheme(Scheme::Implicit(ImplicitParams { cfl_max: 40.0, growth: 1.2, ..ImplicitParams::DEFAULT }));
            for _ in 0..40 {
                s.step();
            }
            let q0 = prim_to_cons(&fs);
            let worst = s.u.iter().flat_map(|q| (0..4).map(move |k| (q[k] - q0[k]).abs() / q0[k].abs().max(1.0))).fold(0.0, f64::max);
            assert!(worst < 1e-11, "M={mach} {outflow:?}: free-stream drift {worst:e}");
        }
    }
}
