//! Martin Generalized Research Model body B4 alone and with tail fin F13 (AEDC 4T, Mach 0.80-1.30, Gomillion AEDC-TR-75-125 Test 1, Appendix A table rows).
//! `cn_alpha` per rad on `S = pi d^2 / 4` (free-intercept LSQ over alpha -0.1..4.15 deg); `x_cp` in calibers from the nose (`4.75 - XCP`, `XCP = CLM/CN` negative aft).

const IN: f64 = 0.0254;

/// Body diameter, 3.750 in (Fig. 3, B4).
pub const BODY_DIAMETER: f64 = 3.750 * IN;
/// Body nose length, 9.375 in = 2.5 d (Fig. 3, B4): tangent ogive, generating radius 24.376 in = 6.5 d.
pub const NOSE_LENGTH_CAL: f64 = 9.375 / 3.750;
/// Tangent-ogive generating radius, 24.376 in (Fig. 3) in calibers.
pub const OGIVE_RADIUS_CAL: f64 = 24.376 / 3.750;
/// Total body length, 35.625 in = 9.5 d (Fig. 3, B4); flat base.
pub const TOTAL_LENGTH_CAL: f64 = 35.625 / 3.750;
/// Moment reference point from the nose, calibers: 50 % of the model length (Fig. 3, section 3.1).
pub const MOMENT_REFERENCE_CAL: f64 = 0.5 * TOTAL_LENGTH_CAL;

/// Number of tail fins: four, cruciform, roll 0 (section 2.2).
pub const FIN_COUNT: usize = 4;
/// Fin F13 root chord, 3.747 in (Fig. 6), in calibers; the root trailing edge is in the plane of the base.
pub const FIN_ROOT_CHORD_CAL: f64 = 3.747 / 3.750;
/// Fin F13 tip chord, 1.873 in (Fig. 6; measured average 1.8815 in), in calibers.
pub const FIN_TIP_CHORD_CAL: f64 = 1.873 / 3.750;
/// Fin F13 span, 2.812 in = 0.75 d (Fig. 6), root chord at the body surface, in calibers.
pub const FIN_SPAN_CAL: f64 = 2.812 / 3.750;
/// Fin F13 taper ratio `CT / CR` = 0.5 (Fig. 6).
pub const FIN_TAPER: f64 = 0.5;
/// Fin F13 leading-edge sweep angle, 33 deg 41 min (Fig. 6), in degrees; the trailing edge is perpendicular to the body axis.
pub const FIN_LE_SWEEP_DEG: f64 = 33.0 + 41.0 / 60.0;
/// Fin F13 planform area `S_F` = 0.05488 ft^2 (Fig. 6), divided by the body reference area `S`: 0.7155.
pub const FIN_PLANFORM_OVER_S: f64 = 0.05488 * 144.0 / (core::f64::consts::PI * 3.750 * 3.750 / 4.0);
/// Fin F13 root thickness `t_R` = 0.187 in (Fig. 6) in calibers (root thickness-to-chord 0.050); the tip thickness is not dimensioned.
pub const FIN_ROOT_THICKNESS_CAL: f64 = 0.187 / 3.750;
/// Fin leading-edge streamwise bevel length `A` = 1.158 in (Fig. 6; modified double wedge, 4 deg edges), in calibers.
pub const FIN_LE_BEVEL_CAL: f64 = 1.158 / 3.750;
/// Fin trailing-edge streamwise bevel length `B` = 1.140 in (Fig. 6), in calibers.
pub const FIN_TE_BEVEL_CAL: f64 = 1.140 / 3.750;

/// Reynolds number per metre of Test 1: 2.3e6 per foot (section 3.2); transition fixing unknown.
pub const RE_PER_M: f64 = 2.3e6 / 0.3048;

/// `(M, cn_alpha, x_cp, C_A forebody)` for body B4 with fin F13, roll 0, fin deflection 0 (Appendix A parts 22-37).
/// Uncertainty: `cn_alpha` ±0.3, `x_cp` ±0.15 caliber, `ca_forebody` ±0.014 (±0.02 for M 0.92-1.10); CN is nonlinear in alpha.
pub const FINS_ON: [(f64, f64, f64, f64); 10] = [
    (0.80, 9.85, 7.17, 0.139),
    (0.85, 9.85, 7.17, 0.144),
    (0.92, 9.33, 7.09, 0.190),
    (0.94, 10.35, 7.30, 0.205),
    (0.96, 10.88, 7.42, 0.240),
    (0.98, 10.94, 7.39, 0.254),
    (1.05, 11.39, 7.43, 0.360),
    (1.10, 11.18, 7.42, 0.371),
    (1.20, 11.10, 7.38, 0.390),
    (1.30, 10.31, 7.17, 0.337),
];

/// Alternative fins-on quantities `(M, cn0, cn_alpha_2_6, x_cp from the report XCP at 4 deg, x_cp from slopes over 2-6 deg, ca_total_0, cab_0)`:
/// `cn0` is the fit intercept, `cn_alpha_2_6` the LSQ slope over alpha 2, 4, 6 deg per rad, `ca_total_0 - cab_0` equals `ca_forebody` of [`FINS_ON`].
pub const FINS_ON_DETAIL: [(f64, f64, f64, f64, f64, f64, f64); 10] = [
    (0.80, 0.056, 10.66, 7.27, 7.35, 0.246, 0.106),
    (0.85, 0.032, 11.02, 7.32, 7.40, 0.249, 0.105),
    (0.92, 0.017, 10.82, 7.22, 7.38, 0.292, 0.102),
    (0.94, 0.021, 11.33, 7.43, 7.50, 0.314, 0.109),
    (0.96, 0.020, 11.75, 7.57, 7.56, 0.349, 0.109),
    (0.98, 0.038, 11.81, 7.56, 7.52, 0.394, 0.140),
    (1.05, 0.020, 11.99, 7.57, 7.52, 0.547, 0.187),
    (1.10, 0.020, 11.46, 7.54, 7.41, 0.578, 0.208),
    (1.20, -0.000, 11.09, 7.45, 7.35, 0.569, 0.179),
    (1.30, -0.029, 10.45, 7.19, 7.15, 0.535, 0.196),
];

/// `(M, cn_alpha, x_cp, C_A forebody)` for body B4 alone (parts 196-202; no data at 0.94, 0.96, 1.05); statically unstable about the MRP.
/// Uncertainty: `cn_alpha` ±0.1, `x_cp` ±0.1 caliber (±0.3 at M >= 1.10 from an alpha = 0 moment offset), `ca_forebody` ±0.014.
pub const BODY_ALONE: [(f64, f64, f64, f64); 7] = [
    (0.80, 2.59, 2.77, 0.139),
    (0.85, 2.56, 2.88, 0.127),
    (0.92, 2.61, 2.85, 0.122),
    (0.98, 2.73, 2.92, 0.130),
    (1.10, 2.69, 2.54, 0.248),
    (1.20, 2.73, 2.45, 0.275),
    (1.30, 2.78, 2.26, 0.264),
];

/// Alternative body-alone quantities, same columns as [`FINS_ON_DETAIL`] (`x_cp` from the `XCP` of the row at alpha 4.04-4.12 deg; `cn0` of the 0-4 deg fit).
pub const BODY_ALONE_DETAIL: [(f64, f64, f64, f64, f64, f64, f64); 7] = [
    (0.80, 0.001, 2.65, 2.75, 2.79, 0.242, 0.103),
    (0.85, 0.001, 2.75, 2.70, 2.94, 0.234, 0.107),
    (0.92, 0.002, 2.77, 2.81, 2.95, 0.232, 0.110),
    (0.98, 0.006, 2.90, 2.97, 3.01, 0.255, 0.125),
    (1.10, 0.008, 2.96, 2.56, 2.75, 0.426, 0.179),
    (1.20, -0.003, 2.98, 1.94, 2.68, 0.428, 0.154),
    (1.30, 0.007, 3.02, 1.97, 2.52, 0.410, 0.146),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn strictly_increasing(machs: impl Iterator<Item = f64>) -> bool {
        let m: Vec<f64> = machs.collect();
        m.windows(2).all(|w| w[0] < w[1])
    }

    #[test]
    fn mach_ordering() {
        assert!(strictly_increasing(FINS_ON.iter().map(|r| r.0)));
        assert!(strictly_increasing(BODY_ALONE.iter().map(|r| r.0)));
        assert!(strictly_increasing(FINS_ON_DETAIL.iter().map(|r| r.0)));
        assert!(strictly_increasing(BODY_ALONE_DETAIL.iter().map(|r| r.0)));
        assert_eq!(FINS_ON.len(), FINS_ON_DETAIL.len());
        assert_eq!(BODY_ALONE.len(), BODY_ALONE_DETAIL.len());
    }

    #[test]
    fn body_machs_are_a_subset_of_fin_machs() {
        for b in BODY_ALONE {
            assert!(FINS_ON.iter().any(|f| (f.0 - b.0).abs() < 1e-9), "M = {}", b.0);
        }
    }

    #[test]
    fn geometry_is_consistent() {
        assert!((TOTAL_LENGTH_CAL - 9.5).abs() < 1e-12);
        assert!((MOMENT_REFERENCE_CAL - 4.75).abs() < 1e-12);
        assert!((NOSE_LENGTH_CAL - 2.5).abs() < 1e-12);
        // Tangent ogive: R = (L^2 + r^2) / (2 r) in calibers with L = 2.5, r = 0.5.
        let r = 0.5;
        assert!((OGIVE_RADIUS_CAL - (NOSE_LENGTH_CAL * NOSE_LENGTH_CAL + r * r) / (2.0 * r)).abs() < 1e-3);
        // Trailing edge perpendicular to the axis: root minus tip chord equals the span times tan(sweep) (1.874 vs 1.875 in).
        let off = FIN_ROOT_CHORD_CAL - FIN_TIP_CHORD_CAL;
        assert!((off - FIN_SPAN_CAL * FIN_LE_SWEEP_DEG.to_radians().tan()).abs() < 1e-3);
        assert!((FIN_TIP_CHORD_CAL / FIN_ROOT_CHORD_CAL - FIN_TAPER).abs() < 1e-3);
        // Fin planform area 0.5 (CR + CT) b in the report's 0.05488 ft^2, i.e. 0.7155 S.
        let s_over = 0.5 * (FIN_ROOT_CHORD_CAL + FIN_TIP_CHORD_CAL) * FIN_SPAN_CAL * 3.750 * 3.750 / (core::f64::consts::PI * 3.750 * 3.750 / 4.0);
        assert!((s_over - FIN_PLANFORM_OVER_S).abs() < 2e-3, "{s_over} vs {FIN_PLANFORM_OVER_S}");
    }

    #[test]
    fn data_are_in_range() {
        for (m, cna, xcp, caf) in FINS_ON {
            assert!((0.8..=1.3).contains(&m));
            assert!((8.5..=12.0).contains(&cna), "fins on CN_alpha {cna} at M {m}");
            // Fins sit at 8.5-9.5 d: the CP is behind the MRP (4.75 d) and ahead of the base.
            assert!((6.8..=8.0).contains(&xcp), "fins on x_cp {xcp} at M {m}");
            assert!((0.1..=0.45).contains(&caf), "fins on C_A,forebody {caf} at M {m}");
        }
        for (m, cna, xcp, caf) in BODY_ALONE {
            assert!((2.3..=3.2).contains(&cna), "body CN_alpha {cna} at M {m}");
            assert!((2.0..=3.2).contains(&xcp), "body x_cp {xcp} at M {m}");
            assert!((0.1..=0.3).contains(&caf), "body C_A,forebody {caf} at M {m}");
        }
    }

    #[test]
    fn fins_add_normal_force_and_move_cp_aft() {
        for b in BODY_ALONE {
            let f = FINS_ON.iter().find(|f| (f.0 - b.0).abs() < 1e-9).unwrap();
            assert!(f.1 > 3.0 * b.1, "M {}", b.0);
            assert!(f.2 > b.2 + 3.0, "M {}", b.0);
            assert!(f.3 >= b.3 - 0.02, "M {}", b.0);
        }
    }

    #[test]
    fn forebody_axial_force_rises_through_transonic() {
        // Fins on: the drag rise from M = 0.80 to 1.05 is well above the scatter (0.02).
        assert!(FINS_ON[6].3 - FINS_ON[0].3 > 0.15);
        assert!(BODY_ALONE[4].3 - BODY_ALONE[0].3 > 0.08);
    }
}
