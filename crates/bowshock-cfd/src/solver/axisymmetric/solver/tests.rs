use super::*;
use crate::solver::axisymmetric::gas::freestream;

/// Smoothly curved, non-uniform grid with the lower boundary on the axis r=0.
pub(crate) fn curved_grid(ni: usize, nj: usize) -> Grid {
    let (mut x, mut r) = (vec![0.0; (ni + 1) * (nj + 1)], vec![0.0; (ni + 1) * (nj + 1)]);
    for j in 0..=nj {
        for i in 0..=ni {
            let (s, t) = (i as f64 / ni as f64, j as f64 / nj as f64);
            let k = j * (ni + 1) + i;
            x[k] = 2.0 * s + 0.15 * (3.0 * t).sin() * (2.0 * s).cos() + 0.1 * t * t;
            // r=0 at j=0, strongly curved/stretched outer boundary
            r[k] = t * (1.0 + 0.3 * s) * (1.0 + 0.2 * t) + 0.05 * (4.0 * s).sin() * t * (1.0 - t);
        }
    }
    Grid::from_nodes(ni, nj, x, r)
}

#[test]
fn thomas_solves_the_conservative_smoothing_system() {
    let n = 9;
    let e: Vec<f64> = (0..n + 1).map(|k| if k == 0 || k == n { 0.0 } else { 0.3 + 2.0 * (k as f64).sin().abs() }).collect();
    let rhs: Vec<Cons> = (0..n).map(|k| [k as f64, 1.0, (k as f64).cos(), -0.5 * k as f64]).collect();
    let (mut x, mut cp) = (vec![[0.0; 4]; n], vec![0.0; n]);
    thomas(n, |k| rhs[k], |k| e[k], |k| e[k + 1], &mut x, &mut cp);
    for k in 0..n {
        for q in 0..4 {
            let lo = if k > 0 { x[k - 1][q] } else { 0.0 };
            let up = if k + 1 < n { x[k + 1][q] } else { 0.0 };
            let lhs = (1.0 + e[k] + e[k + 1]) * x[k][q] - e[k] * lo - e[k + 1] * up;
            assert!((lhs - rhs[k][q]).abs() < 1e-12, "k={k} q={q}: {lhs} vs {}", rhs[k][q]);
        }
    }
    // conservative: the sum of the smoothed residual equals the sum of the residual
    for q in 0..4 {
        let (a, b): (f64, f64) = (x.iter().map(|v| v[q]).sum(), rhs.iter().map(|v| v[q]).sum());
        assert!((a - b).abs() < 1e-12);
    }
}

#[test]
fn freestream_preserved_on_curved_axisymmetric_grid() {
    let fs = freestream(2.0);
    for limiter in [Limiter::Minmod, Limiter::VanAlbada] {
        let cfg = Config {
            cfl: 0.5,
            limiter,
            freestream: fs,
            // axis (reflective, uniform axial flow is tangent), freestream/extrapolation elsewhere
            bc: [Bc::Freestream, Bc::Extrapolate, Bc::SlipWall, Bc::Freestream],
            first_order_iters: 0,
        };
        let mut s = Solver::new(curved_grid(24, 16), cfg);
        for _ in 0..50 {
            s.step();
        }
        let q0 = prim_to_cons(&fs);
        let mut worst: f64 = 0.0;
        for q in &s.u {
            for k in 0..4 {
                worst = worst.max((q[k] - q0[k]).abs() / q0[k].abs().max(1.0));
            }
        }
        assert!(worst < 1e-12, "{limiter:?}: freestream drift {worst:e}");
    }
}

#[test]
fn freestream_residual_is_roundoff_with_all_dirichlet_boundaries() {
    // All four sides fixed free stream; strongly curved grid not touching the axis.
    let fs = freestream(3.0);
    let (ni, nj) = (20, 12);
    let (mut x, mut r) = (vec![0.0; (ni + 1) * (nj + 1)], vec![0.0; (ni + 1) * (nj + 1)]);
    for j in 0..=nj {
        for i in 0..=ni {
            let (s, t) = (i as f64 / ni as f64, j as f64 / nj as f64);
            let k = j * (ni + 1) + i;
            x[k] = s + 0.05 * (5.0 * t).sin();
            r[k] = 0.5 + t + 0.1 * (6.0 * s).sin() * (1.0 + t);
        }
    }
    let cfg = Config { cfl: 0.5, limiter: Limiter::VanAlbada, freestream: fs, bc: [Bc::Freestream; 4], first_order_iters: 0 };
    let mut s = Solver::new(Grid::from_nodes(ni, nj, x, r), cfg);
    s.eval_residual(true);
    let m = s.res.iter().flat_map(|r| r.iter()).fold(0.0f64, |a, b| a.max(b.abs()));
    assert!(m < 1e-12, "max |dU/dt| = {m:e}");
}
