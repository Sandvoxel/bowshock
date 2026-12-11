//! Army-Navy Basic Finner (ANF): geometry and measured static derivatives (C_Nα per radian on S = π d²/4, x_cp in calibers from the nose tip).
//! Sources: Dupuis DRDC TM 2002-136 and Dupuis & Hathaway DREV-TM-9703 (DTIC ADA636861); subsonic points digitised (±3 %) from Yayla (2021) Figs. 3.10, 4.4.

use std::f64::consts::PI;

/// One measured point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnfPoint {
    pub mach: f64,
    /// Normal-force slope per radian, reference area π d²/4.
    pub cn_alpha: f64,
    /// Centre of pressure from the nose tip (calibers): `x_cg − C_mα/C_Nα` with the CG at [`CG_CAL`].
    pub x_cp_cal: f64,
    /// Uncertainty of `cn_alpha` as a fraction of it (DREV-TM-9703 Table VIII probable error, or ±3 % for digitised points).
    pub cn_alpha_unc: f64,
    /// Uncertainty of `x_cp_cal` (calibers): `|C_mα/C_Nα|` times the sum of the fractional uncertainties.
    pub x_cp_unc_cal: f64,
}

/// Total length (calibers).
pub const LENGTH_CAL: f64 = 10.0;
/// Nose cone half-angle (degrees), verified (Fig. 3.1).
pub const NOSE_HALF_ANGLE_DEG: f64 = 10.0;
/// Nose length (calibers), verified (Fig. 3.1: 2.84).
pub const NOSE_LENGTH_CAL: f64 = 2.84;
/// Fin chord (calibers), verified (Fig. 3.1).
pub const FIN_CHORD_CAL: f64 = 1.0;
/// Exposed fin span (calibers), verified (Fig. 3.1).
pub const FIN_SPAN_CAL: f64 = 1.0;
/// Fin thickness (calibers), verified (Fig. 3.1: 0.08).
pub const FIN_THICKNESS_CAL: f64 = 0.08;
/// Number of fins.
pub const FIN_COUNT: u32 = 4;
/// Centre of gravity from the nose tip (calibers), verified (Fig. 3.1: 5.50).
pub const CG_CAL: f64 = 5.5;

const DEG: f64 = 180.0 / PI;

/// Reading error of a digitised figure (fraction).
const DIGITISED: f64 = 0.03;

/// Builds a point from the figures' per-degree values, read to ±3 % each.
const fn pt(mach: f64, cn_per_deg: f64, cm_per_deg: f64) -> AnfPoint {
    let arm = -cm_per_deg / cn_per_deg;
    AnfPoint { mach, cn_alpha: cn_per_deg * DEG, x_cp_cal: CG_CAL + arm, cn_alpha_unc: DIGITISED, x_cp_unc_cal: arm * 2.0 * DIGITISED }
}

/// Builds a point from a DREV-TM-9703 Table VIII shot (per-radian values and printed probable errors as fractions).
const fn shot(mach: f64, cn_alpha: f64, cn_pe: f64, cm_alpha: f64, cm_pe: f64) -> AnfPoint {
    let arm = -cm_alpha / cn_alpha;
    AnfPoint { mach, cn_alpha, x_cp_cal: CG_CAL + arm, cn_alpha_unc: cn_pe, x_cp_unc_cal: arm * (cn_pe + cm_pe) }
}

/// Zero-incidence drag `C_D0` (reference area π d²/4, base drag included) as `(Mach, C_D0)`: the 3D-solver gate, zero fin cant.
/// Supersonic: zero-cant single fits of DREV-TM-9703 Table VIII (Mach 2.970 is the mean of two shots); Mach 1.056, 1.332 likewise; Mach 0.766: DRDC TM 2002-136 Table 7 (cant 2°) via ARL-TR-6725 Fig. 5.
#[allow(clippy::approx_constant)] // 2.718 is a Mach number of the table, not e
pub const CD0: &[(f64, f64)] = &[(0.766, 0.508), (1.056, 0.868), (1.332, 0.701), (1.850, 0.567), (2.364, 0.478), (2.741, 0.400), (2.970, 0.3805)];

/// Sting-mounted wind-tunnel subsonic `C_D0` (ARL-TR-6725 Fig. 5, ±0.015) at nominal Mach 0.5 / 0.7; INFO only (sting interference), see [`CD0`].
pub const CD0_TUNNEL: &[(f64, f64)] = &[(0.5, 0.467), (0.7, 0.479)];

/// Pooled fits over fin cants 0, 2 and 4° (DREV-TM-9703 Table IX); INFO only because the canted shots add roll-induced drag.
#[allow(clippy::approx_constant)] // 2.718 is a Mach number of the table, not e
pub const CD0_POOLED: &[(f64, f64)] = &[(1.832, 0.585), (2.375, 0.484), (2.718, 0.435), (3.147, 0.373)];

/// Wind-tunnel points digitised from Yayla (2021) Figs. 3.10 and 4.4 (±3 %); clusters within ΔM ≈ 0.04 are averaged.
#[allow(clippy::approx_constant)] // 0.318 is a digitised reading, not 1/π
pub const WIND_TUNNEL: &[AnfPoint] = &[
    pt(0.69, 0.274, -0.742),
    pt(0.79, 0.284, -0.779),
    pt(0.914, 0.313, -0.898),
    pt(1.064, 0.343, -1.021),
    pt(1.175, 0.318, -0.940),
    pt(1.245, 0.303, -0.888),
    pt(1.28, 0.299, -0.880),
    pt(1.36, 0.279, -0.786),
    pt(1.484, 0.247, -0.668),
    pt(1.728, 0.208, -0.507),
    pt(1.99, 0.185, -0.403),
    pt(2.48, 0.163, -0.288),
];

/// Free-flight shots, zero cant. Below Mach 1: digitised from Yayla (2021) (±3 %); from Mach 1.05: DREV-TM-9703 Table VIII single fits
/// with their probable errors (shots whose `C_Nα` the fit held fixed are omitted).
pub const FREE_FLIGHT: &[AnfPoint] = &[
    pt(0.727, 0.288, -0.710),
    pt(0.803, 0.292, -0.729),
    pt(0.904, 0.329, -0.810),
    pt(0.929, 0.320, -0.837),
    pt(0.966, 0.320, -0.826),
    shot(1.056, 18.73, 0.07, -50.489, 0.005),
    shot(1.254, 18.81, 0.05, -52.604, 0.005),
    shot(1.332, 16.29, 0.07, -49.917, 0.005),
    shot(1.377, 16.37, 0.03, -45.883, 0.005),
    shot(1.799, 11.29, 0.07, -28.977, 0.005),
    shot(2.348, 10.37, 0.10, -19.738, 0.005),
    shot(2.364, 10.17, 0.06, -19.021, 0.005),
    shot(2.414, 9.92, 0.03, -18.120, 0.005),
    shot(2.663, 8.95, 0.04, -15.964, 0.005),
    shot(2.741, 8.92, 0.03, -14.877, 0.005),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_tables_are_ordered() {
        for t in [CD0, CD0_TUNNEL, CD0_POOLED] {
            assert!(t.windows(2).all(|w| w[0].0 < w[1].0));
        }
    }

    #[test]
    fn data_is_sane() {
        for set in [WIND_TUNNEL, FREE_FLIGHT] {
            assert!(set.windows(2).all(|w| w[0].mach < w[1].mach));
            for p in set {
                // CNα 8..25 per rad; CP behind the CG and ahead of the base.
                assert!(p.cn_alpha > 8.0 && p.cn_alpha < 25.0, "{p:?}");
                assert!(p.x_cp_cal > CG_CAL && p.x_cp_cal < LENGTH_CAL, "{p:?}");
            }
        }
        assert!((NOSE_LENGTH_CAL - 0.5 / NOSE_HALF_ANGLE_DEG.to_radians().tan()).abs() < 0.01);
    }
}
