//! Static stability of the half-scale Arcas models (NASA TN D-4013, D-4014): `CN_alpha` per rad on `S = pi d^2 / 4` (secant over [0, 4] deg), `x_cp` in calibers from the nose.
//! All figure readings (roll 0, cant 0, fins on); `CN_alpha` ±0.9 per rad, `x_cp` ±0.5 % length; Mach 0.70, 1.10 (long 0.95) are faired values with NaN `CN_alpha`.

const IN: f64 = 0.0254;

const SHORT_L_OVER_D: f64 = 18.20;
const LONG_L_OVER_D: f64 = 23.77;

/// Cylinder length of the long model, 41.090 in (D-4014 Fig. 1(a)); it differs from the short model (`arcas`) only by the cylinder.
pub const LONG_TUBE_LENGTH: f64 = 41.090 * IN;
/// Total length of the long model, 53.500 in = 23.78 d (D-4014 Fig. 1(a)).
pub const LONG_TOTAL_LENGTH: f64 = 53.500 * IN;

/// Short model, Mach 0.60 to 1.20: `(M, CN_alpha fins on, CN_alpha fins off, x_cp)`; `CN_alpha` from D-4013 Fig. 7(b) (secant, `C_N(0) = 0`),
/// `x_cp` from Fig. 11 solid line (percent length times 0.1820); uncertainty ±0.09 cal (±0.27 at Mach 0.95-1.00).
pub const SHORT_TRANSONIC: [(f64, f64, f64, f64); 8] = [
    (0.60, 13.6, 2.5, 74.7 * SHORT_L_OVER_D / 100.0),
    (0.70, f64::NAN, f64::NAN, 72.4 * SHORT_L_OVER_D / 100.0),
    (0.80, 12.3, 2.3, 70.9 * SHORT_L_OVER_D / 100.0),
    (0.90, 12.7, 3.2, 71.7 * SHORT_L_OVER_D / 100.0),
    (0.95, 13.8, 3.65, 76.7 * SHORT_L_OVER_D / 100.0),
    (1.00, 17.2, 3.0, 83.7 * SHORT_L_OVER_D / 100.0),
    (1.10, f64::NAN, f64::NAN, 87.2 * SHORT_L_OVER_D / 100.0),
    (1.20, 16.6, 3.15, 85.0 * SHORT_L_OVER_D / 100.0),
];

/// Short model, Mach 1.50 to 4.63: `(M, CN_alpha fins on, CN_alpha fins off, x_cp)`; `CN_alpha` from D-4014 Fig. 5(b)/(a) (secant, markers near 0 and 4 deg),
/// `x_cp` from Fig. 7 solid line (percent length times 0.1820); uncertainty ±0.09 cal.
pub const SHORT_SUPERSONIC: [(f64, f64, f64, f64); 6] = [
    (1.50, 13.85, 2.46, 78.2 * SHORT_L_OVER_D / 100.0),
    (1.80, 12.63, 2.87, 76.0 * SHORT_L_OVER_D / 100.0),
    (2.30, 10.14, 3.37, 72.2 * SHORT_L_OVER_D / 100.0),
    (2.96, 8.97, 3.00, 67.0 * SHORT_L_OVER_D / 100.0),
    (3.96, 7.69, 3.64, 60.5 * SHORT_L_OVER_D / 100.0),
    (4.63, 7.46, 4.47, 56.5 * SHORT_L_OVER_D / 100.0),
];

/// Long model, Mach 0.60 to 1.20: `(M, x_cp in calibers, C_A,corr fins off, fins on)`, alpha = 0, from D-4013 Fig. 12 (percent length times 0.2377).
/// Uncertainty: `x_cp` ±0.12 cal (±0.36 near the transonic rise), `C_A,corr` as in `arcas::TRANSONIC`.
pub const LONG_TRANSONIC: [(f64, f64, f64, f64); 8] = [
    (0.60, 76.7 * LONG_L_OVER_D / 100.0, 0.250, 0.347),
    (0.70, 75.9 * LONG_L_OVER_D / 100.0, 0.250, 0.355),
    (0.80, 75.6 * LONG_L_OVER_D / 100.0, 0.2525, 0.371),
    (0.90, 76.1 * LONG_L_OVER_D / 100.0, 0.272, 0.453),
    (0.95, 74.0 * LONG_L_OVER_D / 100.0, 0.299, 0.595),
    (1.00, 71.5 * LONG_L_OVER_D / 100.0, 0.368, 0.725),
    (1.10, 74.2 * LONG_L_OVER_D / 100.0, 0.408, 0.699),
    (1.20, 82.0 * LONG_L_OVER_D / 100.0, 0.423, 0.622),
];

/// Long model, Mach 1.50 to 4.63: `(M, x_cp in calibers, fins on cant 0)` from D-4014 Fig. 7 (dashed line), readings in percent length
/// times 0.2377; uncertainty ±0.17 cal. The long model's `CN_alpha` was not extracted.
pub const LONG_SUPERSONIC: [(f64, f64); 6] = [
    (1.50, 78.2 * LONG_L_OVER_D / 100.0),
    (1.80, 77.3 * LONG_L_OVER_D / 100.0),
    (2.30, 71.8 * LONG_L_OVER_D / 100.0),
    (2.96, 66.2 * LONG_L_OVER_D / 100.0),
    (3.96, 59.5 * LONG_L_OVER_D / 100.0),
    (4.63, 55.4 * LONG_L_OVER_D / 100.0),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn increasing<T>(v: &[T], key: impl Fn(&T) -> f64) -> bool {
        v.windows(2).all(|w| key(&w[1]) > key(&w[0]))
    }

    #[test]
    fn mach_is_strictly_increasing() {
        assert!(increasing(&SHORT_TRANSONIC, |r| r.0));
        assert!(increasing(&SHORT_SUPERSONIC, |r| r.0));
        assert!(increasing(&LONG_TRANSONIC, |r| r.0));
        assert!(increasing(&LONG_SUPERSONIC, |r| r.0));
        assert!(SHORT_TRANSONIC[7].0 < SHORT_SUPERSONIC[0].0);
    }

    #[test]
    fn long_model_geometry() {
        // nose 10.600 in + cylinder + boattail 1.810 in = total
        assert!((10.600 * IN + LONG_TUBE_LENGTH + 1.810 * IN - LONG_TOTAL_LENGTH).abs() < 1e-12);
        let d = 2.250 * IN;
        assert!((LONG_TOTAL_LENGTH / d - LONG_L_OVER_D).abs() < 0.02);
        // the two models differ only by the cylinder: 53.500 - 40.950 = 41.090 - 28.540 = 12.550 in
        assert!((LONG_TOTAL_LENGTH - 40.950 * IN - (LONG_TUBE_LENGTH - 28.540 * IN)).abs() < 1e-12);
    }

    #[test]
    fn cn_alpha_ranges() {
        for &(m, on, off, _) in SHORT_TRANSONIC.iter().chain(SHORT_SUPERSONIC.iter()) {
            if on.is_nan() {
                assert!(off.is_nan(), "NaN must be paired at M = {m}");
                continue;
            }
            // slender finned body at small angle: per radian on S, between 5 and 20; fins add lift
            assert!((5.0..20.0).contains(&on), "fins-on CN_alpha {on} at M = {m}");
            assert!((1.0..6.0).contains(&off), "fins-off CN_alpha {off} at M = {m}");
            assert!(on > 1.5 * off, "fins must dominate at M = {m}");
        }
    }

    #[test]
    fn cn_alpha_fins_on_decays_with_supersonic_mach() {
        assert!(SHORT_SUPERSONIC.windows(2).all(|w| w[1].1 < w[0].1));
        // the transonic peak near Mach 1 to 1.2 exceeds both the subsonic and the Mach 1.5 values
        let peak = SHORT_TRANSONIC.iter().filter(|r| !r.1.is_nan()).map(|r| r.1).fold(0.0, f64::max);
        assert!(peak > SHORT_SUPERSONIC[0].1 && peak > SHORT_TRANSONIC[0].1);
    }

    #[test]
    fn x_cp_ranges() {
        // short model: 70 to 90 percent in D-4013, 55 to 80 percent in D-4014
        for &(_, _, _, x) in &SHORT_TRANSONIC {
            assert!((0.70 * SHORT_L_OVER_D..0.90 * SHORT_L_OVER_D).contains(&x));
        }
        for &(_, _, _, x) in &SHORT_SUPERSONIC {
            assert!((0.55 * SHORT_L_OVER_D..0.80 * SHORT_L_OVER_D).contains(&x));
        }
        for &(_, x, _, _) in &LONG_TRANSONIC {
            assert!((0.70 * LONG_L_OVER_D..0.85 * LONG_L_OVER_D).contains(&x));
        }
        for &(_, x) in &LONG_SUPERSONIC {
            assert!((0.55 * LONG_L_OVER_D..0.80 * LONG_L_OVER_D).contains(&x));
        }
    }

    #[test]
    fn x_cp_supersonic_moves_forward() {
        assert!(SHORT_SUPERSONIC.windows(2).all(|w| w[1].3 < w[0].3));
        assert!(LONG_SUPERSONIC.windows(2).all(|w| w[1].1 < w[0].1));
        // D-4014 text: the movement is greater for the longer vehicle (in percent of body length)
        let short_drop = (SHORT_SUPERSONIC[0].3 - SHORT_SUPERSONIC[5].3) / SHORT_L_OVER_D;
        let long_drop = (LONG_SUPERSONIC[0].1 - LONG_SUPERSONIC[5].1) / LONG_L_OVER_D;
        assert!(long_drop > short_drop);
    }

    #[test]
    fn long_axial_force_sanity() {
        for &(m, _, off, on) in &LONG_TRANSONIC {
            assert!(on > off, "fins add drag at M = {m}");
            assert!((0.2..0.8).contains(&on) && (0.2..0.5).contains(&off));
        }
        // fins-on C_A,corr peaks near Mach 1.0 (D-4013 Fig. 12)
        let imax = LONG_TRANSONIC.iter().enumerate().max_by(|a, b| a.1 .3.total_cmp(&b.1 .3)).unwrap().0;
        assert!((LONG_TRANSONIC[imax].0 - 1.0).abs() < 0.06);
    }
}
