//! Power-off base drag of a body base: Hoerner's boundary-layer-dependent subsonic law, Barrowman's transonic bridge and the
//! Aeroprediction (Love/Chapman) body-alone base pressure from Mach 1.
//!
//! All coefficients here are on the *base area* `A_B` unless "on `A_ref`" is said; [`body_base_drag`] returns the drag on `A_ref`.
//!
//! Sources:
//!
//! * Subsonic: S. F. Hoerner, *Fluid-Dynamic Drag* (1965), ch. III, eq. 34, `C_DB = D/(q A_B) = 0.029 / sqrt(C_fB)` with `C_fB` the viscous
//!   drag of the body ahead of the base on the base area (a thicker boundary layer arriving at the base leaves less suction). For a base
//!   smaller than the maximum section it is Hoerner's eq. 35, `D/(q A_r) = 0.029 (d_B/d)^3 / sqrt(C_Df)`, which this form reproduces
//!   exactly (the boat-tail effect on the base area).
//! * Transonic: Barrowman, *The Practical Calculation of the Aerodynamic Characteristics of Slender Finned Vehicles* (1967, NASA/TM-2001-209983)
//!   eqs. 4-49 to 4-53: the compressibility enters through `(K - M^2)` instead of Hoerner's `1`, with `K` chosen so that the curve
//!   meets the base drag at Mach 1, `C_DB(1) = C*_DB`, i.e. `K = 1 + (0.029/C*_DB)^2 / (C_fB)` (the squared form; Barrowman's printed
//!   eq. 4-53 omits the square, see `docs/aero-references.md`).
//! * Mach 1 value and supersonic: the mean body-alone base-pressure coefficient `-Cp_B(M)` of the Aeroprediction code (Moore & Hymer,
//!   NSWCDD/TR-00/67 (2001), Table 3, zero-incidence column; the curve of Moore, Hymer & Wilcox NSWCDD/TR-92/509, built on Love, NACA TN 3819
//!   (1957), Chapman, NACA Rep. 1051 (1951) and the Langley free-flight data). Its assumptions: turbulent boundary layer at the base,
//!   cylindrical afterbody. For a boat-tailed base the same report scales the base force by `(d_B/d)^3`: here the base area ratio and one
//!   more power of the diameter ratio.
//!
//! Own choices: the base drag at Mach 1 that closes Barrowman's bridge is the table's 0.210 (Love's own Mach 1 value is 0.186; the table
//! keeps the curve continuous across Mach 1), and a base drag above the table's value is capped at it (a body so short that it has no boundary layer
//! to speak of has the 'mean' base pressure, Moore & Hymer's table is for lengths over 6 calibres).
//!
//! Open aft end (a hollow skirt or tube, [`crate::vehicle::BodySegment::aft_bore_radius`]): the base is the rim, an annulus, around a hollow whose floor
//! lies inside the body. The suction on the rim is the body's base suction (the boundary layer that arrives sets it, so `C_fB` is still on the whole
//! section); the floor of the hollow sees [`HOLLOW_SUCTION`] of it, the ratio of the centre-base to the rim-base pressure coefficient that Hart measured
//! in flight on a body with a 3 in hollow in a 5 in base (NACA RM L52E06, Figs. 6 and 7, power off, Mach 0.7 to 1.3: 0.70 to 0.85, mean 0.78 for the finless
//! body A and 0.84 for the tail-nut body C; 0.8 taken). With `K = 0.8` the base drag of a body whose hollow fills 36 % of the base (Hart's) is 0.93 of
//! the closed base's. The inside of the skirt is not wetted (the air in the hollow is dead air: **own simplification**) and the Euler/CFD solution
//! sees a closed base.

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

/// Base drag coefficient on the base area at `mach`, for a body whose viscous drag ahead of the base is `c_fb` on the base area
/// (`C_fB = D_f / (q A_B)`): Hoerner / Barrowman below Mach 1, the mean body-alone curve from Mach 1. `boat_tail` is `d_B/d` (1 for a cylindrical base): Moore
/// and Hymer's `(d_B/d)^3` factor of a boat-tailed base scales the table here (the Mach 1 value `C*_DB` that closes the bridge, and the cap) so that the
/// subsonic curve meets the supersonic one at Mach 1 (the factor was applied above Mach 1 only: the drag fell 27-35 % in one step at Mach 1).
pub(super) fn base_drag_on_base_area(mach: f64, c_fb: f64, boat_tail: f64) -> f64 {
    let table = mean_base_drag(mach) * boat_tail;
    if mach >= 1.0 {
        return table;
    }
    let c_fb = c_fb.max(1e-6);
    let c_star = mean_base_drag(1.0) * boat_tail;
    let k = 1.0 + (0.029 / c_star).powi(2) / c_fb;
    (0.029 / (c_fb * (k - mach * mach)).sqrt()).min(table)
}

/// Suction on the floor of the hollow of an open aft end as a fraction of the rim's (Hart, NACA RM L52E06; see the module documentation).
pub(super) const HOLLOW_SUCTION: f64 = 0.8;

/// Base drag on `A_ref` of a body base of area `base_area` whose body ahead has the friction drag `friction_cd` (on `A_ref`),
/// behind a section of area `ahead_area` (the base's own area for a cylindrical base; larger for a boat-tail). `bore_area` (0 for a
/// closed base, else the part of `base_area` that is the floor of a hollow) sees [`HOLLOW_SUCTION`] of the rim's suction; the base
/// pressure itself is that of the whole base (`C_fB` on `base_area`).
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
    fn subsonic_base_drag_is_hoerners_with_barrowmans_bridge() {
        // Hoerner eq. 34 at Mach 0 with K = 1 + (0.029/0.21)^2 / C_fB (Barrowman 4-52, squared form).
        let c_fb: f64 = 0.4;
        let want = 0.029 / (c_fb + (0.029f64 / 0.21).powi(2)).sqrt();
        assert!((base_drag_on_base_area(0.0, c_fb, 1.0) - want).abs() < 1e-12);
        // within 3 % of the plain 0.029/sqrt(C_fB) at Mach 0
        assert!((base_drag_on_base_area(0.0, c_fb, 1.0) / (0.029 / c_fb.sqrt()) - 1.0).abs() < 0.03);
        // a thicker boundary layer arriving at the base (more friction drag on the base area) leaves less base drag
        assert!(base_drag_on_base_area(0.5, 0.8, 1.0) < base_drag_on_base_area(0.5, 0.2, 1.0));
        // the bridge meets the Mach 1 value and rises steeply toward it
        assert!((base_drag_on_base_area(1.0 - 1e-9, c_fb, 1.0) - 0.210).abs() < 1e-6);
        assert!(base_drag_on_base_area(0.99, c_fb, 1.0) > 1.5 * base_drag_on_base_area(0.9, c_fb, 1.0));
        // a very short body is capped at the mean curve
        assert!((base_drag_on_base_area(0.0, 1e-4, 1.0) - 0.127).abs() < 1e-12);
    }

    #[test]
    fn boat_tailed_base_follows_the_cube_of_the_diameter_ratio() {
        // Hoerner eq. 35: D/(q A_r) = 0.029 (d_B/d)^3 / sqrt(C_Df) with C_Df the friction drag on A_r, here at Mach 0.
        let (a_ref, cdf, ratio): (f64, f64, f64) = (1.0, 0.4, 0.8);
        let got = body_base_drag(0.0, cdf, ratio * ratio * a_ref, 0.0, a_ref, a_ref);
        let want = 0.029 * ratio.powi(3) / cdf.sqrt();
        assert!((got / want - 1.0).abs() < 0.03, "{got} vs {want}");
        // supersonic: the mean curve on the base area times one more power of the diameter ratio (Moore & Hymer)
        let sup = body_base_drag(2.0, cdf, ratio * ratio * a_ref, 0.0, a_ref, a_ref);
        assert!((sup - 0.145 * ratio.powi(3)).abs() < 1e-12);
        assert_eq!(body_base_drag(2.0, cdf, 0.0, 0.0, a_ref, a_ref), 0.0);
    }

    #[test]
    fn a_boat_tailed_base_has_no_step_at_mach_1() {
        // C3: d_B/d = 0.7, friction 0.2 on A_ref: the drag went 0.0862 (M 0.99), 0.1008 (0.999), 0.0720 (1.000)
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
