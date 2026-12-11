//! Power-off base drag: Hoerner's subsonic law `K / sqrt(C_fB)` ([`SUBSONIC_K`] fitted to free-flight base pressures) to Mach 0.9, a rise to the
//! Aeroprediction (Moore & Hymer, NSWCDD/TR-00/67) base pressure at Mach 1, that curve above; on the base area unless "on `A_ref`" is said.

/// Moore & Hymer (2001) Table 3: `-Cp_B` of a cylindrical base, zero incidence, as `(Mach, -Cp_B)`.
const MEAN_BASE_PRESSURE: [(f64, f64); 18] = [
    (0.0, 0.127),
    (0.2, 0.129),
    (0.4, 0.131),
    (0.6, 0.135),
    (0.8, 0.155),
    (0.9, 0.195),
    (1.0, 0.210),
    (1.1, 0.220),
    (1.2, 0.225),
    (1.4, 0.205),
    (1.6, 0.170),
    (2.0, 0.145),
    (2.4, 0.115),
    (3.0, 0.090),
    (3.5, 0.070),
    (4.0, 0.065),
    (6.0, 0.034),
    (10.0, 0.029),
];

/// The mean body-alone base drag coefficient `-Cp_B` at `mach`, linearly interpolated, held beyond the ends of the table.
pub(super) fn mean_base_drag(mach: f64) -> f64 {
    let t = &MEAN_BASE_PRESSURE;
    let m = mach.clamp(t[0].0, t[t.len() - 1].0);
    let i = t.partition_point(|p| p.0 <= m).clamp(1, t.len() - 1);
    let ((m0, c0), (m1, c1)) = (t[i - 1], t[i]);
    c0 + (c1 - c0) * (m - m0) / (m1 - m0)
}

/// Hoerner's constant `K` of `C_DB = K / sqrt(C_fB)` from the base pressures measured with no sting behind the base (see the module documentation).
const SUBSONIC_K: f64 = 0.040;

/// Mach number to which the subsonic base drag stays level (free flight: Hart, NACA RM L52E06; Peck, NACA TN 3372).
const PLATEAU_END: f64 = 0.9;

/// Base drag coefficient on the base area at `mach` for viscous drag ahead `c_fb` on the base area: `K / sqrt(C_fB)` to Mach 0.9, a square-law rise to the
/// Mach 1 table value, that curve above. `boat_tail` is `d_B/d` (Moore and Hymer's `(d_B/d)^3` scales the Mach 1 value and cap).
pub(super) fn base_drag_on_base_area(mach: f64, c_fb: f64, boat_tail: f64) -> f64 {
    if mach >= 1.0 {
        return mean_base_drag(mach) * boat_tail;
    }
    let level = (SUBSONIC_K / c_fb.max(1e-6).sqrt()).min(mean_base_drag(0.0) * boat_tail);
    if mach <= PLATEAU_END {
        return level;
    }
    let x = (mach - PLATEAU_END) / (1.0 - PLATEAU_END);
    level + (mean_base_drag(1.0) * boat_tail - level) * x * x
}

/// Suction on the floor of the hollow of an open aft end as a fraction of the rim's (Hart, NACA RM L52E06; see the module documentation).
pub(super) const HOLLOW_SUCTION: f64 = 0.8;

/// Base drag on `A_ref` of a body base of area `base_area` with friction drag `friction_cd` ahead, behind a section of area `ahead_area` (larger than
/// `base_area` for a boat-tail). `bore_area` (0 for a closed base) sees [`HOLLOW_SUCTION`] of the rim's suction; the base pressure is that of the whole base.
pub(super) fn body_base_drag(mach: f64, friction_cd: f64, base_area: f64, bore_area: f64, ahead_area: f64, a_ref: f64) -> f64 {
    if base_area <= 0.0 {
        return 0.0;
    }
    let c_fb = friction_cd * a_ref / base_area;
    let boat_tail = (base_area / ahead_area.max(base_area)).sqrt();
    let pulled = base_area - (1.0 - HOLLOW_SUCTION) * bore_area.clamp(0.0, base_area);
    base_drag_on_base_area(mach, c_fb, boat_tail) * pulled / a_ref
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_curve_is_moore_and_hymers_table() {
        for (m, c) in [(0.0, 0.127), (0.6, 0.135), (1.0, 0.210), (1.2, 0.225), (2.0, 0.145), (4.0, 0.065), (10.0, 0.029), (30.0, 0.029)] {
            assert!((mean_base_drag(m) - c).abs() < 1e-12, "M {m}");
        }
        assert!((mean_base_drag(1.5) - 0.1875).abs() < 1e-12, "linear between 1.4 and 1.6");
    }

    #[test]
    fn subsonic_base_drag_is_hoerners_law_level_to_mach_0_9() {
        // Hoerner eq. 34 with the free-flight constant, the same at every Mach number to 0.9
        let c_fb: f64 = 0.4;
        let want = 0.040 / c_fb.sqrt();
        for m in [0.0, 0.3, 0.6, 0.9] {
            assert!((base_drag_on_base_area(m, c_fb, 1.0) - want).abs() < 1e-12, "Mach {m}");
        }
        // a thicker boundary layer arriving at the base (more friction drag on the base area) leaves less base drag
        assert!(base_drag_on_base_area(0.5, 0.8, 1.0) < base_drag_on_base_area(0.5, 0.2, 1.0));
        // the rise meets the Mach 1 value, a quarter of the way at Mach 0.95 (Hart's and Peck's free-flight bodies)
        assert!((base_drag_on_base_area(1.0 - 1e-9, c_fb, 1.0) - 0.210).abs() < 1e-6);
        assert!((base_drag_on_base_area(0.95, c_fb, 1.0) - (want + 0.25 * (0.210 - want))).abs() < 1e-12);
        // Hart's finned body C in flight (NACA RM L52E06, Fig. 8: 0.117 at Mach 0.7 and 0.8, 0.124 at 0.9, 0.144 at 0.95), friction 0.10 on the base area
        for (m, measured) in [(0.7, 0.117), (0.8, 0.117), (0.9, 0.124), (0.95, 0.144)] {
            assert!((base_drag_on_base_area(m, 0.10, 1.0) / measured - 1.0).abs() < 0.09, "Mach {m}");
        }
        // a very short body is capped at the mean curve's Mach 0 value
        assert!((base_drag_on_base_area(0.0, 1e-4, 1.0) - 0.127).abs() < 1e-12);
        assert!((base_drag_on_base_area(0.9, 1e-4, 1.0) - 0.127).abs() < 1e-12);
    }

    #[test]
    fn boat_tailed_base_follows_the_cube_of_the_diameter_ratio() {
        // Hoerner eq. 35: D/(q A_r) = K (d_B/d)^3 / sqrt(C_Df) with C_Df the friction drag on A_r
        let (a_ref, cdf, ratio): (f64, f64, f64) = (1.0, 0.4, 0.8);
        let got = body_base_drag(0.0, cdf, ratio * ratio * a_ref, 0.0, a_ref, a_ref);
        let want = 0.040 * ratio.powi(3) / cdf.sqrt();
        assert!((got / want - 1.0).abs() < 1e-12, "{got} vs {want}");
        // supersonic: the mean curve on the base area times one more power of the diameter ratio (Moore & Hymer)
        let sup = body_base_drag(2.0, cdf, ratio * ratio * a_ref, 0.0, a_ref, a_ref);
        assert!((sup - 0.145 * ratio.powi(3)).abs() < 1e-12);
        assert_eq!(body_base_drag(2.0, cdf, 0.0, 0.0, a_ref, a_ref), 0.0);
    }

    #[test]
    fn a_boat_tailed_base_has_no_step_at_mach_1() {
        // C3: d_B/d = 0.7, friction 0.2 on A_ref: with the factor above Mach 1 only the drag went 0.0862 (M 0.99), 0.1008 (0.999), 0.0720 (1.000)
        let (a_ref, cdf) = (1.0, 0.2);
        let (ratio, base) = (0.7f64, 0.49);
        let cd = |m: f64| body_base_drag(m, cdf, base, 0.0, a_ref, a_ref);
        assert!((cd(1.0 - 1e-6) - cd(1.0 + 1e-6)).abs() < 1e-4, "{} vs {}", cd(1.0 - 1e-6), cd(1.0 + 1e-6));
        assert!((cd(1.0) - 0.21 * ratio.powi(3)).abs() < 1e-9);
        // continuous over a fine Mach sweep: no step larger than the steepest slope of the table lets through
        let mut prev = cd(0.5);
        for k in 1..=300 {
            let m = 0.5 + 0.005 * f64::from(k);
            let c = cd(m);
            assert!((c - prev).abs() < 0.02, "step at Mach {m}: {prev} -> {c}");
            prev = c;
        }
    }

    #[test]
    fn a_hollow_takes_hollow_suction_of_the_rim_suction_and_leaves_the_rest() {
        let (a_ref, cdf) = (1.0, 0.4);
        let closed = body_base_drag(0.5, cdf, a_ref, 0.0, a_ref, a_ref);
        // Hart's hollow: 3 in in 5 in is 36 % of the base area
        let hart = body_base_drag(0.5, cdf, a_ref, 0.36 * a_ref, a_ref, a_ref);
        assert!((hart / closed - (0.64 + 0.36 * HOLLOW_SUCTION)).abs() < 1e-12);
        // a hollow filling the whole base: the whole base at the hollow's fraction; a bore larger than the base is the base
        assert!((body_base_drag(0.5, cdf, a_ref, a_ref, a_ref, a_ref) / closed - HOLLOW_SUCTION).abs() < 1e-12);
        assert_eq!(body_base_drag(0.5, cdf, a_ref, 7.0 * a_ref, a_ref, a_ref), body_base_drag(0.5, cdf, a_ref, a_ref, a_ref, a_ref));
    }
}
