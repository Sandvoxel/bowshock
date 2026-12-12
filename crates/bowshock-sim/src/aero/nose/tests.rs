use std::f64::consts::PI;

use super::carry_over::*;
use super::cone::*;
use super::shock_expansion::*;
use bowshock_gasdynamics::taylor_maccoll::solve_cone;

const DEG: f64 = PI / 180.0;

/// Surface pressure coefficients of NASA SP-3004 (Sims 1964), Table 9, as committed for the integration tests.
const SIMS_TABLE_9: &str = include_str!("../../../tests/data/sims_sp3004_table9.csv");

#[test]
fn cone_cp_matches_the_sims_tables() {
    let mut n = 0;
    for line in SIMS_TABLE_9.lines().filter(|l| !l.starts_with('#') && !l.starts_with("mach")) {
        let f: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
        let (m, deg, cp) = (f[0], f[1], f[2]);
        // none where the shock is detached (the 30 degree cone below Mach 1.6711 is not in the table)
        let got = cone_cp(m, deg * DEG).unwrap_or_else(|| panic!("M {m} {deg} deg detached"));
        // Sims' values sit 2e-5 (Mach 1.5) to 5e-6 (Mach 4) above the converged integral (DOP853, rtol 1e-13; this solver matches it to 1e-9): 0.2 % of Cp at 2.5 deg, 0.02 % at 10 deg.
        assert!((got - cp).abs() < 3e-5 + 2e-4 * cp, "M {m} cone {deg} deg: {got} vs table {cp}");
        n += 1;
    }
    assert!(n > 130, "{n}");
}

#[test]
fn cone_flow_agrees_with_the_reference_solver_and_the_weak_limit() {
    for (m, deg) in [(1.2, 6.0), (1.4, 9.46), (2.5, 16.0), (5.0, 8.0), (8.0, 30.0)] {
        let fast = cone_flow(m, deg * DEG).unwrap();
        let slow = solve_cone(m, deg * DEG).unwrap();
        assert!((fast.cp(m) - slow.cp_surface).abs() < 2e-5 * slow.cp_surface.max(0.01), "M {m} {deg}: {} vs {}", fast.cp(m), slow.cp_surface);
        assert!((fast.surface_mach - slow.mach_surface).abs() < 2e-4);
    }
    // slender cones: the scaled slender-cone relation joins the exact solution and stays within 5 % of it
    let (one, half) = (cone_cp(3.0, 1.0 * DEG).unwrap(), cone_cp(3.0, 0.5 * DEG).unwrap());
    assert!((one - 0.00195).abs() < 0.00015 && (half - 0.00059).abs() < 0.00005, "{one} {half}");
    // across the angle where the shooting stops Cp/theta^2 (which falls logarithmically, 1.2 % per 5 % of angle here) keeps its
    // trend: the scaled slender-cone value joins the exact one to about 1.5 %
    let c = |deg: f64| cone_cp(2.0, deg * DEG).unwrap() / (deg * DEG).powi(2);
    for d in [0.8, 1.0, 1.2, 1.4, 1.7, 2.0, 2.4, 2.8, 3.4] {
        let r = c(d) / c(d * 1.05);
        assert!(r > 0.995 && r < 1.03, "{d}: {} {}", c(d), c(d * 1.05));
    }
}

#[test]
fn cone_shock_detaches_where_the_theory_says() {
    // NACA Rep. 1135 / Kopal: the largest attached cone angle is 13.7 deg at Mach 1.1, 19.5 at 1.2, 30.6 at 1.5, 40.7 at 2
    for (m, max_deg) in [(1.1, 13.74), (1.2, 19.47), (1.5, 30.56), (2.0, 40.69)] {
        let got = max_cone_angle(m) / DEG;
        assert!((got - max_deg).abs() < 0.03, "M {m}: {got} vs {max_deg}");
        assert!(cone_cp(m, (max_deg - 0.3) * DEG).is_some(), "M {m} attached below the limit");
        assert!(cone_cp(m, (max_deg + 0.3) * DEG).is_none(), "M {m} detached above the limit");
    }
    // Sims Table 1: the surface flow of a 10 deg cone is sonic at Mach 1.1159051
    let c = cone_flow(1.1159051, 10.0 * DEG).unwrap();
    assert!((c.surface_mach - 1.0).abs() < 2e-3, "{}", c.surface_mach);
}

#[test]
fn the_solver_is_fast() {
    let t = std::time::Instant::now();
    let mut s = 0.0;
    for i in 0..400 {
        s += cone_cp(1.3 + 0.01 * f64::from(i), (4.0 + 0.02 * f64::from(i)) * DEG).unwrap();
    }
    let per = t.elapsed().as_secs_f64() / 400.0;
    assert!(s > 0.0);
    // generous: an optimized build takes tens of microseconds; the debug build a few hundred
    assert!(per < 3e-3, "{per} s per solve");
}

#[test]
fn prandtl_meyer_inverse_round_trips() {
    for m in [1.01, 1.3, 2.0, 5.0, 12.0] {
        let n = prandtl_meyer(m);
        assert!((prandtl_meyer(mach_from_prandtl_meyer(n + 0.05, m).unwrap()) - n - 0.05).abs() < 1e-10);
    }
    assert!((prandtl_meyer(2.0) - 26.3798 * DEG).abs() < 1e-4);
    assert!(mach_from_prandtl_meyer(2.3, 3.0).is_none());
}

#[test]
fn the_tangent_ogive_has_beta_one() {
    // Report 1328 Appendix C: for a tangent ogive the geometric factor of eq. (12) is 1 at every station
    let s = Shape::new(Profile::TangentOgive, 3.0);
    let (_, _, sl0) = s.at(1e-9);
    let d_v = sl0.atan();
    for p in [0.1, 0.35, 0.6, 0.9] {
        let (x, r, slope) = s.at(p);
        let d = slope.atan();
        let x_v = 0.0;
        let beta = ((x - x_v) * d_v.sin() - r * d_v.cos()) / (r * d.cos() - (x - x_v) * d.sin());
        assert!((beta - 1.0).abs() < 1e-6, "{p}: {beta}");
    }
}

#[test]
fn the_cone_nose_is_the_exact_cone() {
    let d = nose_cd(Profile::Cone, 3.0, 2.0).unwrap();
    assert!((d - cone_cp(2.0, (0.5f64 / 3.0).atan()).unwrap()).abs() < 1e-15);
    // none where the surface flow is subsonic (the 10 degree cone below Mach 1.1159, Sims Table 1) or the shock detached
    let f10 = 0.5 / (10.0 * DEG).tan();
    assert!(nose_cd(Profile::Cone, f10, 1.12).is_some() && nose_cd(Profile::Cone, f10, 1.11).is_none() && nose_cd(Profile::Cone, f10, 1.05).is_none());
}

#[test]
fn a_parabola_ogive_and_cone_order_as_in_the_literature() {
    // Stoney 1961 Fig. 12(a): at fineness 3 and Mach 2 the K = 1 parabola (about a tangent ogive) has 0.108 (theory) and the
    // cone 0.100; the 1/2 parabola 0.085; second-order shock expansion is within a few per cent at Mach 2.
    let og = nose_cd(Profile::TangentOgive, 3.0, 2.0).unwrap();
    let p1 = nose_cd(Profile::Parabolic(1.0), 3.0, 2.0).unwrap();
    let p05 = nose_cd(Profile::Parabolic(0.5), 3.0, 2.0).unwrap();
    let cone = nose_cd(Profile::Cone, 3.0, 2.0).unwrap();
    assert!((og - p1).abs() < 0.004 && p1 > cone && cone > p05, "{og} {p1} {cone} {p05}");
    // 8 % low against the K = 1 parabola's second-order-theory point, 4 % low against the 1/2 parabola's
    assert!((p1 - 0.108).abs() < 0.011 && (p05 - 0.085).abs() < 0.007, "{p1} {p05}");
}

/// Report 1328 Fig. 6: measured surface pressure coefficients on tangent ogives (Ames 10- by 14-inch tunnel), read from the
/// printed figure to about 0.002 in Cp and 0.01 in x/l (committed for the integration tests).
const FIG6: &str = include_str!("../../../tests/data/syvertson_dennis_fig6.csv");

#[test]
fn tangent_ogive_surface_pressure_matches_the_ames_tests_of_the_report() {
    for line in FIG6.lines().filter(|l| !l.starts_with('#') && !l.starts_with("fineness")) {
        let v: Vec<f64> = line.split(',').map(|x| x.parse().unwrap()).collect();
        let (f, m, u, cp) = (v[0], v[1], v[2], v[3]);
        let d = distribution(Profile::TangentOgive, f, m, false).unwrap_or_else(|| panic!("f {f} M {m}"));
        // the vertex cone's pressure at x = 0
        let got = if u == 0.0 { d.tip.1.max(d.strips[0].1) } else { interp(&d.strips, u) };
        // Measured scatter and 0.002 reading uncertainty; at the base of the slender ogive (M/f = 0.6, 0.85) the method
        // gives 0.008 to 0.01 more than the tests, and the report's own curve is 0.005 above them there.
        assert!((got - cp).abs() < 0.011, "f {f} M {m} x/l {u}: {got} vs {cp}");
    }
}

fn interp(s: &[(f64, f64, f64)], u: f64) -> f64 {
    let i = s.partition_point(|p| p.0 < u).clamp(1, s.len() - 1);
    let (a, b) = (s[i - 1], s[i]);
    a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0)
}

#[test]
fn the_second_order_integral_converges_with_the_strips() {
    // Fineness 4 tangent ogive: the 16-strip integral is within 0.5 % of the same method with the Cp integrated finely
    // (checked through the tangent-ogive value being smooth in Mach)
    let a: Vec<f64> = (0..9).map(|i| nose_cd(Profile::TangentOgive, 4.0, 2.0 + 0.1 * f64::from(i)).unwrap()).collect();
    for w in a.windows(3) {
        assert!(((w[0] + w[2]) / 2.0 - w[1]).abs() < 3e-4, "{a:?}");
    }
}

#[test]
fn carry_over_reproduces_the_charts_and_the_measured_cone_cylinders_of_the_report() {
    // Fig. 12 of Report 1328 (read to about 0.03 in G2 and 0.1 in G1 sin d_v): a 10 degree cone at Mach 3, 4, 6, 10
    let f10 = 0.5 / (10.0 * DEG).tan();
    for (m, g1_sin, g2) in [(3.0, 0.95, 0.43), (4.0, 0.80, 0.32), (6.0, 0.62, 0.22), (10.0, 0.42, 0.14)] {
        let (a, got_g2) = carry_over(m, f10).unwrap();
        let g1 = a * (got_g2 * f10).exp();
        assert!((got_g2 - g2).abs() < 0.03 && (g1 * (10.0 * DEG).sin() - g1_sin).abs() < 0.12, "M {m}: G2 {got_g2}, G1 sin d {}", g1 * (10.0 * DEG).sin());
    }
    // Fig. 7: measured slope of a fineness-3 cone-cylinder at Mach 3-6.28 is 3.0-3.5 per rad (about 3.4 at Mach 3); the closed form gives 3.67 there, 8 % high.
    for m in [3.0, 4.24, 5.05, 6.2] {
        let (a, g2) = carry_over(m, 3.0).unwrap();
        let cn = 2.0 * (1.0 - 1e-3) + a * (1.0 - (-10.0 * g2).exp());
        assert!(cn > 2.9 && cn < 3.8, "M {m}: {cn}");
    }
}

/// The tangent-element loading (eq. 19) generalises the cone-cylinder closed form of Appendix C: on a cone they agree; on a tangent ogive the carry-over is about half at Mach 2.
#[test]
fn the_element_carry_over_reduces_to_the_closed_form_on_a_cone() {
    for f in [3.0, 5.0] {
        for m in [1.5, 2.0, 3.0, 4.0] {
            let (a, g2) = carry_over(m, f).unwrap();
            let (ac, gc) = distribution(Profile::Cone, f, m, true).and_then(|d| d.carry).unwrap();
            assert!((ac / a - 1.0).abs() < 5e-3 && (gc / g2 - 1.0).abs() < 5e-3, "f {f} M {m}: ({ac}, {gc}) vs ({a}, {g2})");
            let (ao, _) = distribution(Profile::TangentOgive, f, m, true).and_then(|d| d.carry).unwrap();
            assert!(ao < 0.8 * a && ao > 0.2 * a, "f {f} M {m}: ogive {ao} vs cone {a}");
        }
    }
}
