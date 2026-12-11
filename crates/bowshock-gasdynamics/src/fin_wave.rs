//! Wave drag of a thin symmetric fin section at zero incidence in supersonic flow: Ackeret's linearised theory (Liepmann & Roshko, *Elements of
//! Gasdynamics*, ch. 10) `cd_w = S tau^2 / beta` on the planform, `tau = t / c`, shape factor `S = integral (d zeta / d xi)^2 d xi`, plus exact wedge pressures.

use crate::shock_expansion::prandtl_meyer;
use crate::taylor_maccoll::oblique_deflection;
use crate::GAMMA;

/// `beta^2 = M^2 - 1` is floored at 0.3225 (its value at Mach 1.15) so the `1 / beta` of the linear theory stays finite towards Mach 1.
const BETA_SQUARED_FLOOR: f64 = 0.3225;

/// Mach number below which the exact wedge pressures are held at their value there (same Mach 1.15 as [`BETA_SQUARED_FLOOR`]).
const EXACT_MACH_FLOOR: f64 = 1.15;

/// Stagnation pressure behind a normal shock over the free-stream static pressure (the Rayleigh pitot formula) at Mach `mach` > 1.
fn pitot_ratio(mach: f64) -> f64 {
    let g = GAMMA;
    let m2 = mach * mach;
    ((g + 1.0).powi(2) * m2 / (4.0 * g * m2 - 2.0 * (g - 1.0))).powf(g / (g - 1.0)) * (1.0 - g + 2.0 * g * m2) / (g + 1.0)
}

/// `Cp` on the face of a wedge of half-angle `theta` (rad) at Mach `mach`: weak oblique shock (NACA Rep. 1135) where attached, else linear in `theta`
/// (own interpolation) from the detachment value to the normal-shock stagnation `Cp` at `pi / 2`. Zero at or below Mach 1.
pub fn wedge_compression_cp(mach: f64, theta: f64) -> f64 {
    if mach <= 1.0 || theta <= 0.0 {
        return 0.0;
    }
    let g = GAMMA;
    let m2 = mach * mach;
    let cp_of = |beta: f64| 4.0 / (g + 1.0) * (m2 * beta.sin().powi(2) - 1.0) / m2;
    // the wave angle of the largest deflection (Anderson, *Modern Compressible Flow*, the detachment condition in closed form)
    let s2 = (((g + 1.0) * m2 / 4.0 - 1.0) + ((g + 1.0) * ((g + 1.0) * m2 * m2 / 16.0 + (g - 1.0) * m2 / 2.0 + 1.0)).sqrt()) / (g * m2);
    let beta_max = s2.clamp(0.0, 1.0).sqrt().asin();
    let theta_max = oblique_deflection(mach, beta_max);
    if theta <= theta_max {
        let (mut lo, mut hi) = ((1.0 / mach).asin(), beta_max);
        for _ in 0..40 {
            let mid = 0.5 * (lo + hi);
            if oblique_deflection(mach, mid) < theta {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        cp_of(0.5 * (lo + hi))
    } else {
        let cp_attached = cp_of(beta_max);
        let cp_stagnation = 2.0 * (pitot_ratio(mach) - 1.0) / (g * m2);
        let w = ((theta - theta_max) / (std::f64::consts::FRAC_PI_2 - theta_max)).clamp(0.0, 1.0);
        cp_attached + w * (cp_stagnation - cp_attached)
    }
}

/// Negative `Cp` on the face of a wedge turning the flow away by `theta` (rad): isentropic Prandtl-Meyer expansion, limited by the vacuum value. Zero at or below Mach 1.
pub fn wedge_expansion_cp(mach: f64, theta: f64) -> f64 {
    if mach <= 1.0 || theta <= 0.0 {
        return 0.0;
    }
    let g = GAMMA;
    let m2 = mach * mach;
    let nu = prandtl_meyer(mach) + theta;
    let nu_max = 0.5 * std::f64::consts::PI * (((g + 1.0) / (g - 1.0)).sqrt() - 1.0);
    let ratio = if nu >= nu_max {
        0.0
    } else {
        // Mach number with Prandtl-Meyer angle `nu`, by bisection (the function is monotone; 1000 is far beyond any pressure that matters)
        let (mut lo, mut hi) = (mach, 1000.0f64);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if prandtl_meyer(mid) < nu {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let m_after = 0.5 * (lo + hi);
        ((1.0 + 0.5 * (g - 1.0) * m2) / (1.0 + 0.5 * (g - 1.0) * m_after * m_after)).powf(g / (g - 1.0))
    };
    2.0 * (ratio - 1.0) / (g * m2)
}

/// Wave drag on the planform of a section with thickness ratio `tau` and leading / trailing wedge half-angles `theta_le`, `theta_te` (rad; 0 for a blunt
/// trailing edge): `tau (Cp_leading + |Cp_trailing|)` from the exact wedge pressures at Mach `mach`, held at Mach 1.15 below it; equals Ackeret's for thin wedges.
pub fn exact_wedge_wave_drag(theta_le: f64, theta_te: f64, tau: f64, mach: f64) -> f64 {
    let m = mach.max(EXACT_MACH_FLOOR);
    tau * (wedge_compression_cp(m, theta_le) - wedge_expansion_cp(m, theta_te))
}

/// Shape factor `S` of a double wedge: `zeta = 2 xi` forward of mid-chord and `2 (1 - xi)` aft, so `S = 2 * 2^2 * (1/2) = 4`.
pub fn double_wedge_slope_integral() -> f64 {
    4.0
}

/// Shape factor `S = 2 / f` of a hexagonal section with a wedge of chord fraction `f` at each edge and a flat middle (`0 < f <= 0.5`; the double wedge's 4 at 0.5).
pub fn hexagonal_slope_integral(wedge_fraction: f64) -> f64 {
    2.0 / wedge_fraction
}

/// Shape factor `S = 1 / f` of a section with a leading wedge of chord fraction `f` and a blunt trailing edge (Hoerner ch. XVII eq. 31-34); `0 < f <= 1`.
pub fn le_wedge_slope_integral(wedge_fraction: f64) -> f64 {
    1.0 / wedge_fraction
}

/// Shape factor `S` of a biconvex (circular-arc, parabolic in the thin limit) section: `zeta = 4 xi (1 - xi)`, slope
/// `4 (1 - 2 xi)`, so `S = 16 * integral (1 - 2 xi)^2 d xi = 16 / 3`.
pub fn biconvex_slope_integral() -> f64 {
    16.0 / 3.0
}

/// Shape factor `S` of a NACA round-nosed section (max thickness near 30 % chord): `K = 6.0` of Hoerner, *Fluid-Dynamic Drag* (1965), p. 17-15, on the planform;
/// valid aft of the nose region, whose blunt-leading-edge drag is separate.
pub fn round_nosed_slope_integral() -> f64 {
    6.0
}

/// Ackeret wave drag `S tau^2 / beta` on the planform for shape factor `slope_integral` and thickness ratio `tau`; zero below Mach 1, `beta` floored at its Mach 1.15 value.
pub fn wave_drag_coefficient(slope_integral: f64, tau: f64, mach: f64) -> f64 {
    if mach < 1.0 {
        return 0.0;
    }
    let beta = (mach * mach - 1.0).max(BETA_SQUARED_FLOOR).sqrt();
    slope_integral * tau * tau / beta
}

/// Normal Mach number at which the fin wave drag reaches its plateau (NACA TN 3501 reaches it at Mach 1.05-1.10, the Arcas fin at 1.0-1.05).
const RAMP_END: f64 = 1.05;

/// Normal Mach number at which the wave drag starts to rise: Korn's `M_DD + t/c = kappa` (Mason, *Configuration Aerodynamics*, ch. 7), own fit `0.92 - t/c`
/// clamped to 0.80-0.95 against NACA TN 3501 fig. 15(a).
pub fn transonic_ramp_start(tau: f64) -> f64 {
    (0.92 - tau).clamp(0.80, 0.95)
}

/// Fraction of the supersonic wave-drag plateau carried at Mach `mach` by a section of thickness ratio `tau` and mid-chord sweep cosine `cos_sweep`: a cubic
/// smoothstep in the normal Mach number `M cos(sweep)` from `transonic_ramp_start` to 1.05 (end divided by the sweep on purpose: swept subsonic edges carry less).
pub fn transonic_ramp(tau: f64, mach: f64, cos_sweep: f64) -> f64 {
    let start = transonic_ramp_start(tau);
    let x = ((mach * cos_sweep.clamp(0.2, 1.0) - start) / (RAMP_END - start)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Wave drag of a fin section through the transonic range: the Ackeret value at `mach.max(1)` times [`transonic_ramp`]; sweep only moves the rise.
pub fn transonic_wave_drag_coefficient(slope_integral: f64, tau: f64, mach: f64, cos_sweep: f64) -> f64 {
    transonic_ramp(tau, mach, cos_sweep) * wave_drag_coefficient(slope_integral, tau, mach.max(1.0))
}

/// Scale of `x = tan(eps) / tan(mu)` in [`swept_wave_fraction`]: the relief has reached `1 - 1/e` of the unswept wave drag there.
const RELIEF_X0: f64 = 0.95;
/// Exponent of `x` in [`swept_wave_fraction`].
const RELIEF_P: f64 = 1.5;
/// Mach range over which the sweep relief replaces the transonic ramp (the data begin at Mach 1.62).
const RELIEF_FROM: f64 = 1.3;
const RELIEF_FULL: f64 = 1.6;

/// Fraction of the unswept wave drag at `mach`, given the mid-chord `ramp` ([`transonic_ramp`]) and the leading-edge / mid-chord sweep cosines: the ramp up to
/// Mach 1.3, then the sweep relief `1 - exp(-(x/0.95)^1.5)`, `x = beta / tan(sweep_lead)`, fitted to NACA Rep. 1238 triangular wings (own weighting for swept trailing edges).
pub fn swept_wave_fraction(ramp: f64, mach: f64, cos_lead: f64, cos_mid: f64) -> f64 {
    if mach <= RELIEF_FROM {
        return ramp;
    }
    let tan_of = |c: f64| {
        let c = c.clamp(1e-3, 1.0);
        (1.0 - c * c).sqrt() / c
    };
    let (tan_lead, tan_mid) = (tan_of(cos_lead), tan_of(cos_mid));
    // an unswept leading edge has nothing to be relieved of; a straight mid-chord line (the elliptical fin) is not a trapezoid
    if tan_lead < 1e-9 || tan_mid < 1e-9 {
        return ramp;
    }
    let tan_trail = (2.0 * tan_mid - tan_lead).max(0.0);
    let weight = (1.0 - tan_trail / tan_lead).clamp(0.0, 1.0);
    let x = (mach * mach - 1.0).sqrt() / tan_lead;
    let relief = 1.0 - (-(x / RELIEF_X0).powf(RELIEF_P)).exp();
    let target = weight * relief + (1.0 - weight) * ramp;
    let w = ((mach - RELIEF_FROM) / (RELIEF_FULL - RELIEF_FROM)).clamp(0.0, 1.0);
    let w = w * w * (3.0 - 2.0 * w);
    (1.0 - w) * ramp + w * target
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

    #[test]
    fn the_wedge_pressures_are_the_oblique_shock_and_prandtl_meyer_values() {
        // Mach 2 over a 10 degree wedge: wave angle 39.31 degrees, p2/p1 = 1.7066 (NACA Rep. 1135 tables)
        let cp = wedge_compression_cp(2.0, 10f64.to_radians());
        assert!((cp - 2.0 * 0.7066 / (GAMMA * 4.0)).abs() < 1e-4, "{cp}");
        // the same flow turned away by 10 degrees: Prandtl-Meyer angle 26.38 -> 36.38 degrees, Mach 2.385, p2/p1 = 0.5480
        let cp = wedge_expansion_cp(2.0, 10f64.to_radians());
        assert!((cp - 2.0 * (0.5480 - 1.0) / (GAMMA * 4.0)).abs() < 2e-4, "{cp}");
        // nothing at or below Mach 1, none without a wedge
        assert_eq!((wedge_compression_cp(1.0, 0.1), wedge_expansion_cp(0.9, 0.1), wedge_compression_cp(2.0, 0.0)), (0.0, 0.0, 0.0));
    }

    #[test]
    fn thin_wedges_have_ackerets_wave_drag_and_the_difference_is_third_order() {
        // equal wedges at the two edges: tau (Cp_f - Cp_r) against S tau^2 / beta, S = 2/f, theta = atan(tau / (2 f))
        for (m, theta_deg, bound) in [(1.5, 2.3, 0.005), (2.0, 2.3, 0.005), (3.0, 2.3, 0.005), (3.0, 5.0, 0.012), (3.0, 10.0, 0.05), (1.5, 5.4, 0.03)] {
            let theta = f64::to_radians(theta_deg);
            let tau = 0.02;
            let f = tau / (2.0 * theta.tan());
            let linear = wave_drag_coefficient(hexagonal_slope_integral(f), tau, m);
            let exact = exact_wedge_wave_drag(theta, theta, tau, m);
            assert!((exact / linear - 1.0).abs() < bound, "Mach {m}, {theta_deg} degrees: exact {exact} against linear {linear}");
        }
    }

    #[test]
    fn a_steep_wedge_is_bounded_by_the_stagnation_pressure_and_the_vacuum() {
        for m in [1.2, 1.5, 2.0, 3.0, 5.0] {
            let stagnation = 2.0 * (pitot_ratio(m) - 1.0) / (GAMMA * m * m);
            let vacuum = 2.0 / (GAMMA * m * m);
            let mut last = 0.0;
            for deg in 1..=89 {
                let theta = f64::from(deg).to_radians();
                let (c, e) = (wedge_compression_cp(m, theta), wedge_expansion_cp(m, theta));
                assert!(c >= last - 1e-12 && c <= stagnation + 1e-12, "Mach {m}, {deg} degrees: compression {c} (stagnation {stagnation})");
                assert!(e < 0.0 && e >= -vacuum - 1e-12, "Mach {m}, {deg} degrees: expansion {e} (vacuum {vacuum})");
                last = c;
            }
            assert!((wedge_compression_cp(m, std::f64::consts::FRAC_PI_2) - stagnation).abs() < 1e-12);
        }
        // the linear theory's pressure on a 45 degree wedge at Mach 1.5 is 2 theta / beta = 1.41 (and -1.41 behind), beyond the vacuum's 0.63 on the one side; the exact drag is less
        // than half of Ackeret's for the fin it was found on (Kinsel A-601: tau 0.0202, f 0.01)
        let (tau, f): (f64, f64) = (0.0202, 0.01);
        let theta = (tau / (2.0 * f)).atan();
        let exact = exact_wedge_wave_drag(theta, theta, tau, 1.5);
        let linear = wave_drag_coefficient(hexagonal_slope_integral(f), tau, 1.5);
        assert!(exact < 0.5 * linear, "{exact} against {linear}");
    }

    #[test]
    fn the_wedge_pressure_is_continuous_across_detachment() {
        // the slope is steep where the weak shock reaches its largest deflection (the wave angle has a square-root singularity there), but there is no jump: a jump would be the
        // difference of the two ends, 0.3 and more
        for m in [1.3, 2.0, 3.0] {
            let mut last = wedge_compression_cp(m, 0.001);
            for i in 2..=1500 {
                let c = wedge_compression_cp(m, f64::from(i) * 0.001);
                assert!((c - last).abs() < 0.1, "Mach {m}: jumps {last} -> {c} at {} rad", f64::from(i) * 0.001);
                last = c;
            }
        }
    }

    #[test]
    fn the_sweep_relief_follows_the_triangular_wings_of_naca_report_1238() {
        // Love 1955 (NACA Rep. 1238) triangular wings: (Mach, tan(eps) / tan(mu), measured wave drag over the exact wedge plateau), friction removed;
        // the relief is fitted to them (rms 0.03). A triangle with leading-edge x at this Mach has tan(sweep) = beta / x and half that mid-chord tangent.
        let triangle = |mach: f64, x: f64| {
            let t = (mach * mach - 1.0).sqrt() / x;
            (1.0 / (1.0 + t * t).sqrt(), 1.0 / (1.0 + 0.25 * t * t).sqrt())
        };
        for (mach, x, measured) in
            [(1.62, 0.22, 0.13), (1.62, 0.51, 0.32), (1.92, 0.76, 0.53), (1.62, 1.00, 0.66), (2.40, 1.16, 0.74), (1.92, 1.65, 0.92), (2.40, 2.19, 1.06)]
        {
            let (lead, mid) = triangle(mach, x);
            let got = swept_wave_fraction(1.0, mach, lead, mid);
            assert!((got - measured).abs() < 0.10, "Mach {mach}, x {x}: {got} against {measured}");
        }
        // an unswept fin keeps all of it, a triangle with a sonic leading edge carries two thirds, a slender one a tenth
        assert_eq!(swept_wave_fraction(1.0, 2.0, 1.0, 1.0), 1.0);
        let (lead, mid) = triangle(2.0, 1.0);
        assert!((swept_wave_fraction(1.0, 2.0, lead, mid) - 0.66).abs() < 0.02);
        let (lead, mid) = triangle(2.0, 0.17);
        assert!(swept_wave_fraction(0.0, 2.0, lead, mid) < 0.12);
        // a trapezoid whose trailing edge is swept the other way (a square-tailed fin) is a triangle; one whose edges are parallel keeps the ramp
        let (lead, mid) = triangle(2.0, 0.5);
        let tan_lead = (1.0 / (lead * lead) - 1.0).sqrt();
        let forward_tail = 1.0 / (1.0 + (0.3 * tan_lead).powi(2)).sqrt();
        assert_eq!(swept_wave_fraction(1.0, 2.0, lead, mid), swept_wave_fraction(1.0, 2.0, lead, forward_tail));
        assert_eq!(swept_wave_fraction(0.7, 2.0, 0.5, 0.5), 0.7);
        // the ramp rules up to Mach 1.3 and the relief replaces it from 1.6 (a delta wing swept 80 degrees has the drag of its thickness whatever its mid-chord ramp)
        let (lead, mid) = triangle(1.6, 0.5);
        for ramp in [0.0, 0.4, 1.0] {
            assert_eq!(swept_wave_fraction(ramp, 1.3, lead, mid), ramp);
            assert_eq!(swept_wave_fraction(ramp, 1.0, lead, mid), ramp);
            assert_eq!(swept_wave_fraction(ramp, 1.6, lead, mid), swept_wave_fraction(0.0, 1.6, lead, mid));
        }
        // monotone in the sweep at fixed Mach number (triangles), and in Mach number at fixed planform once the relief has replaced the ramp
        let mut last = 1.0 + 1e-12;
        for i in 0..=19 {
            let lead = 1.0 - 0.05 * i as f64;
            let mid = 1.0 / (1.0 + 0.25 * (1.0 / (lead * lead) - 1.0)).sqrt();
            let f = swept_wave_fraction(1.0, 2.0, lead, mid);
            assert!((0.0..=1.0).contains(&f));
            assert!(f <= last, "less relief at less sweep: {f} after {last}");
            last = f;
        }
        let mut last = 0.0;
        for i in 0..=40 {
            let f = swept_wave_fraction(1.0, 1.6 + 0.05 * i as f64, 0.45, 0.7);
            assert!(f >= last - 1e-12, "more of the wave drag at more Mach number");
            last = f;
        }
    }
}
