use super::*;
use crate::solver::three_d::flux::tests::Rng;
use crate::solver::three_d::gas::{physical_flux3, prim_to_cons3, reflect3};

fn unit(rng: &mut Rng) -> [f64; 3] {
    let n = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    [n[0] / l, n[1] / l, n[2] / l]
}

#[test]
fn flux_jacobian_matches_finite_differences() {
    let mut rng = Rng::new(1);
    for _ in 0..50 {
        let w: Prim3 = [rng.range(0.5, 2.0), rng.range(-1.5, 1.5), rng.range(-1.5, 1.5), rng.range(-1.5, 1.5), rng.range(0.5, 2.0)];
        let n = unit(&mut rng);
        let a = flux_jacobian3(&w, n);
        let u0 = prim_to_cons3(&w);
        for q in 0..5 {
            let h = 1e-6;
            let (mut up, mut um) = (u0, u0);
            up[q] += h;
            um[q] -= h;
            let fp = physical_flux3(&cons_to_prim3(&up), n);
            let fm = physical_flux3(&cons_to_prim3(&um), n);
            for r in 0..5 {
                let fd = (fp[r] - fm[r]) / (2.0 * h);
                assert!((fd - a[5 * r + q]).abs() < 1e-7, "A[{r}][{q}] = {} vs fd {fd}", a[5 * r + q]);
            }
        }
    }
}

#[test]
fn abs_jacobian_squares_to_a_squared() {
    // |A|^2 = A^2 (A diagonalisable; no entropy fix active for these eigenvalues)
    let mut rng = Rng::new(2);
    for _ in 0..50 {
        let w: Prim3 = [rng.range(0.5, 2.0), rng.range(0.3, 1.5), rng.range(-1.5, 1.5), rng.range(-1.5, 1.5), rng.range(0.5, 2.0)];
        let n = unit(&mut rng);
        let a = flux_jacobian3(&w, n);
        let ab = abs_jacobian3(&w, &w, n, 1e-3);
        let (a2, b2) = (mm(&a, &a), mm(&ab, &ab));
        for k in 0..25 {
            assert!((a2[k] - b2[k]).abs() < 1e-9 * (1.0 + a2[k].abs()), "entry {k}: {} vs {}", a2[k], b2[k]);
        }
    }
}

#[test]
fn reflection_matrix_reflects_the_state() {
    let mut rng = Rng::new(3);
    let w: Prim3 = [1.2, 0.5, -0.4, 0.9, 0.8];
    let n = unit(&mut rng);
    let got = mv(&reflection3(n), &prim_to_cons3(&w));
    let want = prim_to_cons3(&reflect3(&w, n));
    for q in 0..5 {
        assert!((got[q] - want[q]).abs() < 1e-14);
    }
}

/// `pressure_outflow_t` is the Jacobian of the static-pressure outflow ghost in conservative variables: subsonic (`p_b` fixed) and supersonic (extrapolation).
#[test]
fn pressure_outflow_jacobian_matches_finite_differences() {
    let ghost = |u: &Cons3, n: [f64; 3]| prim_to_cons3(&crate::solver::three_d::bc::pressure_outflow_ghost3(0.7, &cons_to_prim3(u), n));
    for (w, n) in [([1.2, 0.5, -0.4, 0.3, 0.8], [1.0, 0.0, 0.0]), ([0.9, 0.2, 0.1, -0.3, 1.1], [0.6, 0.8, 0.0]), ([1.0, 2.5, 0.2, 0.0, 0.7], [1.0, 0.0, 0.0])] {
        let u0 = prim_to_cons3(&w);
        let t = pressure_outflow_t(&w, n);
        for q in 0..5 {
            let h = 1e-6;
            let (mut up, mut um) = (u0, u0);
            up[q] += h;
            um[q] -= h;
            let (gp, gm) = (ghost(&up, n), ghost(&um, n));
            for r in 0..5 {
                assert!(
                    ((gp[r] - gm[r]) / (2.0 * h) - t[5 * r + q]).abs() < 1e-7,
                    "w {w:?}: T[{r}][{q}] = {} vs fd {}",
                    t[5 * r + q],
                    (gp[r] - gm[r]) / (2.0 * h)
                );
            }
        }
    }
}

#[test]
fn inv5_inverts() {
    let mut rng = Rng::new(4);
    let mut m = [0.0; 25];
    for k in 0..25 {
        m[k] = rng.range(-1.0, 1.0);
    }
    for q in 0..5 {
        m[6 * q] += 2.0;
    }
    let p = mm(&m, &inv5(&m));
    for k in 0..25 {
        assert!((p[k] - EYE5[k]).abs() < 1e-13, "{k}: {}", p[k]);
    }
}

#[test]
fn block_solver_inverts_a_random_diagonally_dominant_system() {
    let n = 7;
    let mut rng = Rng::new(5);
    let mut blocks = |diag: f64| -> M5 {
        let mut m = ZERO5;
        for k in 0..25 {
            m[k] = 0.3 * rng.range(-0.5, 0.5);
        }
        for q in 0..5 {
            m[6 * q] += diag;
        }
        m
    };
    let fac = Factor { lo: (0..n).map(|_| blocks(0.0)).collect(), d: (0..n).map(|_| blocks(3.0)).collect(), up: (0..n).map(|_| blocks(0.0)).collect() };
    let mut rng = Rng::new(6);
    let rhs: Vec<Cons3> =
        (0..n).map(|_| [rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5), rng.range(-0.5, 0.5)]).collect();
    let mut x = rhs.clone();
    let mut y = vec![ZERO5; n];
    block_thomas5(n, 0, 1, &fac, &mut x, &mut y);
    for k in 0..n {
        let mut r = mv(&fac.d[k], &x[k]);
        if k > 0 {
            let a = mv(&fac.lo[k], &x[k - 1]);
            for q in 0..5 {
                r[q] += a[q];
            }
        }
        if k + 1 < n {
            let a = mv(&fac.up[k], &x[k + 1]);
            for q in 0..5 {
                r[q] += a[q];
            }
        }
        for q in 0..5 {
            assert!((r[q] - rhs[k][q]).abs() < 1e-12);
        }
    }
}
