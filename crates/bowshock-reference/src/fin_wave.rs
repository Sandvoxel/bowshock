//! Wave drag of a thin symmetric fin section at zero incidence in supersonic flow, from Ackeret's linearised theory (J. Ackeret,
//! *Über Luftkräfte bei sehr grossen Geschwindigkeiten insbesondere bei ebenen Strömungen*, Helvetica Physica Acta 1, 1925; the
//! thin-airfoil result as in Liepmann and Roshko, *Elements of Gasdynamics*, 1957, ch. 10).
//!
//! For a section of chord `c` with upper and lower surfaces `z_u(x)` and `z_l(x) = -z_u(x)` the wave drag coefficient on the
//! planform area is
//!
//! `cd_w = (2 / beta) (1 / c) integral over the chord of [(dz_u/dx)^2 + (dz_l/dx)^2] dx`, `beta = sqrt(M^2 - 1)`.
//!
//! With the half thickness `z_u = (t / 2) zeta(xi)`, `xi = x / c`, normalised so that the maximum of `zeta` is 1, and
//! `tau = t / c`, this is `cd_w = S tau^2 / beta` with the shape factor `S = integral over 0..1 of (d zeta / d xi)^2 d xi`
//! (the `2 / beta` times the two surfaces `2` times `(tau / 2)^2`).

/// The Mach number below which `beta = sqrt(M^2 - 1)` is floored: `beta^2` is held at 0.3225 (the value at Mach 1.15), so the
/// `1 / beta` of the linear theory stays finite towards Mach 1. The same treatment serves every section.
const BETA_SQUARED_FLOOR: f64 = 0.3225;

/// Shape factor `S` of a double wedge: `zeta = 2 xi` forward of mid-chord and `2 (1 - xi)` aft, so `S = 2 * 2^2 * (1/2) = 4`.
pub fn double_wedge_slope_integral() -> f64 {
    4.0
}

/// Shape factor `S` of a hexagonal (modified double wedge) section with a wedge of chordwise length `wedge_fraction * c` at the
/// leading and at the trailing edge and a flat mid-section: slope `1 / f` over `f` at each end, so `S = 2 (1/f)^2 f = 2 / f`.
/// It equals the double wedge's 4 at `f = 0.5`. Valid for `0 < f <= 0.5`.
pub fn hexagonal_slope_integral(wedge_fraction: f64) -> f64 {
    2.0 / wedge_fraction
}

/// Shape factor `S` of a section with a wedge of chordwise length `wedge_fraction * c` at the leading edge and a flat mid-section to a blunt trailing edge: slope `1 / f` over
/// `f` (one wedge), so `S = (1/f)^2 f = 1 / f`; `1` for the single wedge (Hoerner's `K = 1`, ch. XVII eq. 31-34). Valid for `0 < f <= 1`.
pub fn le_wedge_slope_integral(wedge_fraction: f64) -> f64 {
    1.0 / wedge_fraction
}

/// Shape factor `S` of a biconvex (circular-arc, parabolic in the thin limit) section: `zeta = 4 xi (1 - xi)`, slope
/// `4 (1 - 2 xi)`, so `S = 16 * integral (1 - 2 xi)^2 d xi = 16 / 3`.
pub fn biconvex_slope_integral() -> f64 {
    16.0 / 3.0
}

/// Shape factor `S` of a round-nosed airfoil section of the NACA type (rounded leading edge, maximum thickness near 30 % of the chord, thin
/// trailing edge): `K = 6.0` of Hoerner, *Fluid-Dynamic Drag* (1965), p. 17-15 ("`K` values ... estimated for various foil shapes ... 6.0 in
/// round-nosed foils with x/c = 30 %", after Nonweiler, ARC R&M 2795, and Cooper, NACA TN 3183), with the wave drag written
/// `C_Dw / (t/c) = K tan(mu)` on the frontal area, i.e. `cd_w = K tau^2 / beta` on the planform: the double wedge has `K = 4` and the
/// biconvex `16/3` in the same convention. The linear theory alone is singular for a round nose (`zeta'^2 ~ 1/xi`); the value applies
/// to the section aft of the nose region, whose blunt-leading-edge drag is a separate term (Hoerner: the `K` of straight wings with a
/// detached bow wave, 7.5 at Mach 1.65 and 11 at 2.4 for a 65-009 section, contains that nose peak). Cross-check (own): the squared-slope
/// integral of the NACA four-digit thickness distribution `10 (0.2969 sqrt(xi) - 0.1260 xi - 0.3516 xi^2 + 0.2843 xi^3 - 0.1036 xi^4)` (peak
/// 1 at `xi = 0.30`) is 6.0 when the nose forward of `xi = 0.0071` is left out (slope above about 28 degrees for a 6 % section), 9.9 for
/// `xi = 0.001`, 5.4 for 0.01.
pub fn round_nosed_slope_integral() -> f64 {
    6.0
}

/// Ackeret wave drag coefficient `S tau^2 / beta` of a fin section with shape factor `slope_integral` and thickness ratio `tau`
/// (thickness over chord) at Mach `mach`, referenced to the fin planform area. Zero below Mach 1; `beta` is floored at its value
/// at Mach 1.15.
pub fn wave_drag_coefficient(slope_integral: f64, tau: f64, mach: f64) -> f64 {
    if mach < 1.0 {
        return 0.0;
    }
    let beta = (mach * mach - 1.0).max(BETA_SQUARED_FLOOR).sqrt();
    slope_integral * tau * tau / beta
}

/// Mach number at which the fin wave drag reaches its plateau (the Ackeret value of Mach 1.15 and above, `beta` floored), measured on the Mach number normal to the sweep line:
/// NACA TN 3501 (Nelson & McDevitt 1955, 22 rectangular symmetrical wings, Ames 16-ft bump) reaches its zero-lift drag plateau at Mach 1.05-1.10; the Arcas fin increment
/// (NASA TN D-4013, fig. 11) at about 1.0-1.05.
const RAMP_END: f64 = 1.05;

/// Normal Mach number at which the fin wave drag starts to rise, for a section of thickness ratio `tau`: Korn's drag-divergence relation `M_DD + t/c = kappa` has the thickness slope -1
/// (Mason, *Configuration Aerodynamics*, ch. 7, eq. 7-3; `kappa_A` 0.87 for NACA 6-series airfoils, 8-14 % thick), anchored here to the measured rise of the 4 % thick, aspect-ratio 2
/// wings of NACA TN 3501 fig. 15(a), which carry 14, 48, 81 and 100 % of their increment at Mach 0.90, 0.95, 1.00 and 1.05: a cubic smoothstep from 0.88 to 1.05 gives 4, 37, 79 and
/// 100 % (own fit of the onset: `0.92 - t/c`, kept within 0.80 to 0.95; thin fins are an extrapolation of the 8-14 % airfoil equation).
pub fn transonic_ramp_start(tau: f64) -> f64 {
    (0.92 - tau).clamp(0.80, 0.95)
}

/// **The end of the ramp is divided by the sweep on purpose** (a review asked for it at the free-stream Mach 1.05, with only the onset moved by Mason's eq. 7-4):
/// a swept fin whose leading edge is subsonic (`M cos(sweep) < 1`) has a fraction of the two-dimensional wave drag, which is what the ramp in the normal Mach number
/// gives (the leading edge turns supersonic, so the unswept value is reached, at `M cos(sweep) = 1.05`). With the end at the free-stream Mach 1.05 the scorecard's
/// CD rms z went 7.09 to 8.87 (training) and 6.29 to 8.03 (holdout): the swept-fin configurations are over-predicted from Mach 1.05 to 1.5.
///
/// Fraction of the supersonic plateau of the wave drag that a fin section of thickness ratio `tau` and sweep `cos_sweep` (cosine of the sweep of its mid-chord line) carries at Mach `mach`:
/// 0 below [`transonic_ramp_start`], 1 from 1.05 (a cubic smoothstep between, zero slope at both ends), in terms of the Mach number normal to the sweep line `M cos(sweep)`: the drag
/// rise of a swept wing is delayed to `M_DD = kappa/cos(sweep) - (t/c)/cos^2(sweep)` (Mason eq. 7-4; the simple-sweep independence principle, Hoerner ch. III, which `bowshock-sim`'s fin
/// leading-edge drag already uses). The linear theory itself has no drag below Mach 1; the measured rise of an unswept fin starts at Mach 0.85-0.9 (NACA TN 3501, Arcas).
pub fn transonic_ramp(tau: f64, mach: f64, cos_sweep: f64) -> f64 {
    let start = transonic_ramp_start(tau);
    let x = ((mach * cos_sweep.clamp(0.2, 1.0) - start) / (RAMP_END - start)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Wave drag coefficient of a fin section through the transonic range: the Ackeret value at Mach 1 and above ([`wave_drag_coefficient`], `beta` floored below Mach 1.15), taken at
/// Mach 1 below it, times [`transonic_ramp`] (instead of switching on at Mach 1). The amplitude is that of the unswept section, as before: the sweep only moves the rise.
pub fn transonic_wave_drag_coefficient(slope_integral: f64, tau: f64, mach: f64, cos_sweep: f64) -> f64 {
    transonic_ramp(tau, mach, cos_sweep) * wave_drag_coefficient(slope_integral, tau, mach.max(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Midpoint-rule integral of the squared slope of the half-thickness `zeta` (peak 1), by a central difference.
    fn numeric_slope_integral(zeta: impl Fn(f64) -> f64) -> f64 {
        let n = 200_000;
        let h = 1.0 / n as f64;
        (0..n)
            .map(|i| {
                let x = (i as f64 + 0.5) * h;
                let d = (zeta(x + 0.25 * h) - zeta(x - 0.25 * h)) / (0.5 * h);
                d * d * h
            })
            .sum()
    }

    #[test]
    fn closed_forms_match_numerical_integration_at_mach_two() {
        let (tau, mach) = (0.05, 2.0);
        let beta = (mach * mach - 1.0f64).sqrt();
        let hex = |f: f64| move |x: f64| (x / f).min(1.0).min((1.0 - x) / f);
        let cases: [(&str, f64, Box<dyn Fn(f64) -> f64>, f64); 5] = [
            ("single wedge", le_wedge_slope_integral(1.0), Box::new(|x: f64| x), tau * tau / beta),
            ("double wedge", double_wedge_slope_integral(), Box::new(|x: f64| 2.0 * x.min(1.0 - x)), 4.0 * tau * tau / beta),
            ("hexagonal 0.25", hexagonal_slope_integral(0.25), Box::new(hex(0.25)), 2.0 * tau * tau / (0.25 * beta)),
            ("hexagonal 0.1", hexagonal_slope_integral(0.1), Box::new(hex(0.1)), 2.0 * tau * tau / (0.1 * beta)),
            ("biconvex", biconvex_slope_integral(), Box::new(|x: f64| 4.0 * x * (1.0 - x)), 16.0 / 3.0 * tau * tau / beta),
        ];
        for (name, s, zeta, closed) in cases {
            let direct = 2.0 / beta * 2.0 * (tau / 2.0).powi(2) * numeric_slope_integral(zeta);
            let got = wave_drag_coefficient(s, tau, mach);
            assert!((got - closed).abs() <= 1e-12 * closed, "{name}: {got} vs closed form {closed}");
            assert!((got - direct).abs() <= 1e-6 * direct, "{name}: {got} vs numerical {direct}");
        }
    }

    #[test]
    fn round_nosed_factor_is_the_naca_four_digit_slope_integral_without_the_nose() {
        // normalised half thickness of the NACA four-digit family (peak 1.0001 at 30 %): its squared slope integrated aft of xi = 0.0071
        let slope = |x: f64| 10.0 * (0.2969 * 0.5 / x.sqrt() - 0.1260 - 2.0 * 0.3516 * x + 3.0 * 0.2843 * x * x - 4.0 * 0.1036 * x.powi(3)) / 1.000_118_5;
        let (x0, n) = (0.0071, 400_000);
        let h = (1.0 - x0) / n as f64;
        let s: f64 = (0..n).map(|i| slope(x0 + (i as f64 + 0.5) * h).powi(2) * h).sum();
        assert!((s - round_nosed_slope_integral()).abs() < 0.02, "{s}");
        assert!(round_nosed_slope_integral() > biconvex_slope_integral());
    }

    #[test]
    fn hexagonal_at_half_chord_is_the_double_wedge() {
        assert_eq!(hexagonal_slope_integral(0.5), double_wedge_slope_integral());
    }

    #[test]
    fn the_transonic_ramp_follows_the_measured_rise_of_the_four_percent_wings() {
        // NACA TN 3501 fig. 15(a), aspect ratio 2, t/c 4 %: 14, 48, 81, 100 % of the increment at Mach 0.90, 0.95, 1.00, 1.05; the ramp of a 4 % section: 4, 37, 79, 100 %
        let tau = 0.04;
        assert!((transonic_ramp_start(tau) - 0.88).abs() < 1e-12);
        for (m, want) in [(0.88, 0.0), (0.90, 0.04), (0.95, 0.37), (1.0, 0.79), (1.05, 1.0), (1.3, 1.0), (0.5, 0.0)] {
            assert!((transonic_ramp(tau, m, 1.0) - want).abs() < 0.01, "Mach {m}: {}", transonic_ramp(tau, m, 1.0));
        }
        // continuous and monotone, equal to the Ackeret plateau (beta floor) from Mach 1.05 and to the supersonic formula above Mach 1.15
        let mut last = 0.0;
        for i in 0..=70 {
            let c = transonic_wave_drag_coefficient(4.0, tau, 0.8 + 0.005 * i as f64, 1.0);
            assert!(c >= last - 1e-15, "monotone below Mach 1.15");
            last = c;
        }
        assert_eq!(transonic_wave_drag_coefficient(4.0, tau, 1.05, 1.0), wave_drag_coefficient(4.0, tau, 1.0));
        assert_eq!(transonic_wave_drag_coefficient(4.0, tau, 2.0, 1.0), wave_drag_coefficient(4.0, tau, 2.0));
        // thicker sections start earlier (Korn's thickness slope), within the clamp
        assert!(transonic_ramp_start(0.06) < transonic_ramp_start(0.02));
        assert_eq!(transonic_ramp_start(0.5), 0.80);
        assert_eq!(transonic_ramp_start(0.0), 0.92);
        // sweep delays the rise by 1/cos(sweep): a 45 degree fin is at 79 % of the plateau at Mach 1.0 / 0.707 and none at Mach 1.2 / 0.707 * 0.88 / 1.0
        let c = 45f64.to_radians().cos();
        assert!((transonic_ramp(tau, 1.0 / c, c) - 0.79).abs() < 0.01);
        assert!(transonic_ramp(tau, 0.88 / c, c) < 1e-12);
        assert!((transonic_ramp(tau, 1.05 / c, c) - 1.0).abs() < 1e-12);
        assert!(transonic_ramp(tau, 1.2, c) < 0.01, "a 45 degree fin has no wave drag yet at Mach 1.2");
    }

    #[test]
    fn no_wave_drag_below_mach_one() {
        for m in [0.0, 0.5, 0.99] {
            assert_eq!(wave_drag_coefficient(4.0, 0.05, m), 0.0);
        }
        assert!(wave_drag_coefficient(4.0, 0.05, 1.0).is_finite());
    }
}
