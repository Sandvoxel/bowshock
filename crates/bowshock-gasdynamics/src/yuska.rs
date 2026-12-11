//! One-fifth-scale sounding-rocket second stage with thick wedge fins, NASA TN D-3182 (Yuska 1966), Mach 1.79-3.47, roll 0 / 45 deg; power-law nose, 6.00 in cylinder.
//! Coefficients on the body cross-section 0.1964 ft^2; `C_N,alpha` per radian at zero normal force, `x_cp/d` in calibers from the nose tip; figure readings (Figs. 4, 5), Mach snapped to Table II.

const IN: f64 = 0.0254;

/// Body diameter d = 6.00 in (Fig. 1).
pub const BODY_DIAMETER: f64 = 6.00 * IN;

/// Nose length, 25.9 in = 4.317 d (Fig. 1; radius 3.000 in at the end).
pub const NOSE_LENGTH: f64 = 25.9 * IN;
/// Length of model A, 65.9 in = 10.98 d (Fig. 1, Table I).
pub const MODEL_A_LENGTH: f64 = 65.9 * IN;
/// Length of model B, 61.7 in: model A with a 4.2 in cylinder section removed (Fig. 1).
pub const MODEL_B_LENGTH: f64 = 61.7 * IN;

/// Nose ordinates `(station from the nose tip, radius)` in inches (Fig. 1 table, printed); the cylinder begins at 25.9 in (radius 3.000 in).
/// Divide by 6.00 for calibers.
pub const NOSE_PROFILE_IN: [(f64, f64); 17] = [
    (1.143, 0.306),
    (1.905, 0.449),
    (3.810, 0.754),
    (5.714, 1.023),
    (7.619, 1.278),
    (9.524, 1.523),
    (11.428, 1.759),
    (13.333, 1.986),
    (15.238, 2.204),
    (17.143, 2.414),
    (19.048, 2.614),
    (20.952, 2.793),
    (22.857, 2.927),
    (23.810, 2.970),
    (24.000, 2.975),
    (24.762, 2.994),
    (25.900, 3.000),
];

/// Exponent of the fitted power-law nose `r/R = (x/L_p)^n` for `x < L_p`, `L_p` = [`NOSE_POWER_LENGTH`] (rms 0.62 % of R, max 1.6 %); the report's "approximately
/// three-quarter power" nose. Use this pair for the geometry.
pub const NOSE_POWER_N: f64 = 0.760;
/// Station at which the fitted power-law nose reaches full radius, 23.1 in (a fit, not a printed number).
pub const NOSE_POWER_LENGTH: f64 = 23.1 * IN;

/// Fin root chord (on the body, streamwise), 9.15 in (Fig. 1, printed); the root trailing edge is at the base (drawing reading).
pub const FIN_ROOT_CHORD: f64 = 9.15 * IN;
/// Fin tip chord, 6.54 in (Fig. 1, printed; models A and B).
pub const FIN_TIP_CHORD: f64 = 6.54 * IN;
/// Fin span, 4.95 in (Fig. 1, printed; models A and B) from the root chord on the body surface; the stated 77.66 in^2 planform is two fins.
pub const FIN_SPAN: f64 = 4.95 * IN;
/// Fin span of model C, 4.38 in (Fig. 1: the 0.57 in tip strip removed); tip chord at the cut about 6.9 in (inferred from the stated area 70.34 in^2).
pub const FIN_SPAN_MODEL_C: f64 = 4.38 * IN;
/// Axial offset of the tip trailing edge aft of the root trailing edge, 2.34 in = 4.95 + 6.54 - 9.15 in (45 degree sweep; derived): it overhangs the base.
pub const FIN_TIP_TE_AFT_OF_ROOT_TE: f64 = 2.34 * IN;
/// Wedge included angle, 10 degrees (Fig. 1 section): symmetric double wedge from a sharp leading edge to a blunt trailing edge, 1.60 in thick at the root.
pub const FIN_WEDGE_INCLUDED_ANGLE_DEG: f64 = 10.0;

/// Test conditions, Table II (printed): `(M, total pressure [lb/ft^2 abs], dynamic pressure [lb/ft^2], Reynolds number per ft)`;
/// first six rows 10 x 10 ft tunnel, last four 8 x 6 ft.
pub const TEST_CONDITIONS: [(f64, f64, f64, f64); 10] = [
    (2.00, 1430.0, 511.0, 2.49e6),
    (2.09, 1492.0, 507.0, 2.48e6),
    (2.38, 1725.0, 482.0, 2.47e6),
    (2.78, 2545.0, 522.0, 2.34e6),
    (3.17, 3570.0, 529.0, 2.41e6),
    (3.47, 4695.0, 544.0, 2.47e6),
    (1.79, 3140.0, 1240.0, 5.03e6),
    (1.88, 3330.0, 1268.0, 5.0e6),
    (1.98, 3548.0, 1284.0, 4.9e6),
    (2.08, 3739.0, 1353.0, 5.03e6),
];

/// Model A, roll 0, 10 x 10 ft tunnel, rows `(M, C_N,alpha, x_cp/d, C_A at zero angle of attack)` (Figs. 4, 5; ±0.03, ±0.006, ±0.002; NAN = unreadable).
/// The Mach 3.17 x_cp is fitted at the roll-45 diamond position.
pub const MODEL_A_ROLL0_10X10: [(f64, f64, f64, f64); 6] = [
    (2.00, 11.28, 8.779, 0.451),
    (2.09, 11.47, 8.671, 0.437),
    (2.38, 10.54, 8.543, 0.403),
    (2.78, 9.49, 8.359, 0.347),
    (3.17, 8.93, 8.198, 0.302),
    (3.47, 8.68, 8.254, 0.266),
];

/// Model A, roll 0, 8 x 6 ft tunnel; the Mach 1.98 x_cp is unreadable. Slopes here lie above the 10 x 10 ft extension (flow angularity or fin cant error, per the report).
pub const MODEL_A_ROLL0_8X6: [(f64, f64, f64, f64); 4] =
    [(1.79, 12.87, 8.831, 0.521), (1.88, 12.70, 8.741, 0.492), (1.98, 11.80, f64::NAN, 0.466), (2.08, 10.86, 8.707, 0.445)];

/// Model A, roll 45, 10 x 10 ft tunnel; Mach 2.00 x_cp unreadable, Mach 2.09 diamond not found.
pub const MODEL_A_ROLL45_10X10: [(f64, f64, f64, f64); 6] = [
    (2.00, 11.60, f64::NAN, 0.465),
    (2.09, f64::NAN, f64::NAN, f64::NAN),
    (2.38, 11.32, 8.513, 0.403),
    (2.78, 10.26, 8.359, 0.335),
    (3.17, 9.17, 8.198, 0.287),
    (3.47, 8.44, 8.238, 0.262),
];

/// Model B (A without the 4.2 in cylinder section), roll 0, 10 x 10 ft tunnel, five Mach numbers; `x_cp` from the shortened body's nose tip.
pub const MODEL_B_ROLL0_10X10: [(f64, f64, f64, f64); 5] =
    [(2.00, 11.53, 8.198, 0.456), (2.38, 9.98, 8.018, 0.403), (2.78, 9.41, 7.867, 0.351), (3.17, 8.84, 7.749, 0.287), (3.47, 9.12, 7.677, 0.271)];

/// Model C (fin planform 70.34 in^2, span 4.38 in; length 65.9 in), roll 0, 10 x 10 ft tunnel; the Mach 3.17 and 3.47 `C_N,alpha` sit at the plot's lower edge.
pub const MODEL_C_ROLL0_10X10: [(f64, f64, f64, f64); 5] =
    [(2.00, 10.30, 8.576, 0.416), (2.38, 9.21, 8.360, 0.366), (2.78, 9.00, 8.131, 0.325), (3.17, 8.03, 8.002, 0.286), (3.47, 8.15, 7.997, 0.267)];

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&[(f64, f64, f64, f64)]; 5] = [&MODEL_A_ROLL0_10X10, &MODEL_A_ROLL0_8X6, &MODEL_A_ROLL45_10X10, &MODEL_B_ROLL0_10X10, &MODEL_C_ROLL0_10X10];

    #[test]
    fn mach_increases_and_matches_table_ii() {
        for t in ALL {
            assert!(t.windows(2).all(|w| w[0].0 < w[1].0));
            for row in t {
                assert!(TEST_CONDITIONS.iter().any(|c| (c.0 - row.0).abs() < 1e-12), "{}", row.0);
            }
        }
    }

    #[test]
    fn dynamic_pressure_matches_total_pressure() {
        // q = 0.7 p M^2 with p = p0 (1 + 0.2 M^2)^-3.5, within 1 %; the printed 1353 at 8 x 6 ft Mach 2.08 is 5.9 % high (a misprint, checked on the scan).
        for &(m, p0, q, _) in &TEST_CONDITIONS {
            let p = p0 * (1.0 + 0.2 * m * m).powf(-3.5);
            let tol = if (m - 2.08).abs() < 1e-12 { 0.07 } else { 0.01 };
            assert!((0.7 * p * m * m / q - 1.0).abs() < tol, "M {m}");
        }
    }

    #[test]
    fn values_in_range_and_cp_between_nose_and_base() {
        for (t, len_cal) in ALL.iter().zip([10.98, 10.98, 10.98, 10.28, 10.98]) {
            for &(_, cna, xcp, ca) in t.iter() {
                if cna.is_finite() {
                    assert!((8.0..13.5).contains(&cna));
                }
                if xcp.is_finite() {
                    assert!(xcp > 7.5 && xcp < len_cal);
                }
                if ca.is_finite() {
                    assert!((0.25..0.55).contains(&ca));
                }
            }
        }
    }

    #[test]
    fn c_a_falls_with_mach_and_model_c_is_lowest() {
        for t in ALL {
            let v: Vec<f64> = t.iter().map(|r| r.3).filter(|x| x.is_finite()).collect();
            assert!(v.windows(2).all(|w| w[1] < w[0]));
        }
        for (a, c) in MODEL_A_ROLL0_10X10.iter().zip(MODEL_C_ROLL0_10X10.iter()) {
            if a.0 == c.0 {
                assert!(c.3 < a.3);
            }
        }
    }

    #[test]
    fn nose_table_is_monotone_and_power_fit_is_close() {
        assert!(NOSE_PROFILE_IN.windows(2).all(|w| w[1].0 > w[0].0 && w[1].1 > w[0].1));
        let (lp, n, r) = (NOSE_POWER_LENGTH / IN, NOSE_POWER_N, 3.0);
        for &(x, rad) in &NOSE_PROFILE_IN {
            let fit = if x >= lp { r } else { r * (x / lp).powf(n) };
            assert!((fit - rad).abs() < 0.02 * r, "x {x}");
        }
        assert!((NOSE_LENGTH / IN - 25.9).abs() < 1e-9);
    }

    #[test]
    fn fin_geometry_reproduces_stated_areas() {
        let (cr, ct, s) = (FIN_ROOT_CHORD / IN, FIN_TIP_CHORD / IN, FIN_SPAN / IN);
        assert!((2.0 * 0.5 * (cr + ct) * s - 77.66).abs() < 0.02);
        // tip trailing edge aft of root trailing edge = span (45 deg) + tip chord - root chord
        assert!((FIN_TIP_TE_AFT_OF_ROOT_TE / IN - (s + ct - cr)).abs() < 1e-9);
        // model C: 70.34 in^2 within 1 % for straight edges cut at 4.38 in
        let sc = FIN_SPAN_MODEL_C / IN;
        let chord_cut = cr - sc * (cr - ct) / s * 1.0;
        assert!((2.0 * 0.5 * (cr + chord_cut) * sc / 70.34 - 1.0).abs() < 0.015);
        assert!((s - sc - 0.57).abs() < 1e-9);
    }
}
