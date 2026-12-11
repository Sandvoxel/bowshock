//! Empirical drag of a set of trapezoidal fins, the same model as `Aero::each_drag` of `bowshock-sim` (`aero/fin.rs`): skin friction on
//! the fin's own mean-chord Reynolds number (Hoerner, *Fluid-Dynamic Drag*, ch. II, a fin as a flat plate of its chord; thickness factor
//! `1 + 2 t/c` and compressibility after S. Niskanen, *Development of an Open Source model rocket simulation software*, M.Sc. thesis,
//! 2009, eqs. 3.78-3.85), leading-edge pressure drag at the Mach number normal to the leading edge (Niskanen eqs. 3.85, 3.89-3.93 and B.1-B.2
//! after Hoerner), trailing-edge base drag of blunt edges (Hoerner ch. III eq. 39 subsonic, Love NACA TN 3819 fig. 5 supersonic,
//! `bowshock_gasdynamics::blunt_trailing_edge`) and the Ackeret wave drag of the sharp sections and the round-nosed airfoil above Mach 1
//! (`bowshock_gasdynamics::fin_wave`). Fin-body junction drag is not charged: the only published relation (Hoerner ch. VIII eqs. 11-12) is
//! non-positive for `t/c` below about 8 %, and incompressible.

use crate::analysis::FinDrag;
use crate::atmosphere::AirState;
use crate::spec::{FinProfile, FinSpec};
use bowshock_gasdynamics::blunt_trailing_edge::blunt_trailing_edge_drag;
use bowshock_gasdynamics::fin_wave::{
    biconvex_slope_integral, double_wedge_slope_integral, hexagonal_slope_integral, round_nosed_slope_integral, transonic_wave_drag_coefficient,
};
use std::f64::consts::PI;

/// Mean aerodynamic chord of a trapezoidal fin [m].
pub(crate) fn mean_aerodynamic_chord(root: f64, tip: f64) -> f64 {
    2.0 / 3.0 * (root + tip - root * tip / (root + tip))
}

/// Stagnation pressure over free-stream dynamic pressure `q_stag / q` (Niskanen 2009 eq. 3.85 with B.1-B.2).
fn stagnation_pressure_ratio(mach: f64) -> f64 {
    let m2 = mach * mach;
    if mach < 1.0 {
        1.0 + m2 / 4.0 + m2 * m2 / 40.0
    } else {
        1.84 - 0.76 / m2 + 0.166 / (m2 * m2) + 0.035 / (m2 * m2 * m2)
    }
}

/// Pressure drag coefficient of a rounded leading edge, referenced to its frontal area (Niskanen 2009 eq. 3.89).
fn rounded_leading_edge(mach: f64) -> f64 {
    if mach < 0.9 {
        (1.0 - mach * mach).powf(-0.417) - 1.0
    } else if mach < 1.0 {
        1.0 - 1.785 * (mach - 0.9)
    } else {
        1.214 - 0.502 / (mach * mach) + 0.1095 / mach.powi(4)
    }
}

/// Compressibility factor of the roughness-limited skin friction (Barrowman 1967; same as `Aero::drag` in `bowshock-sim`).
fn roughness_correction(mach: f64) -> f64 {
    if mach < 0.9 {
        1.0 - 0.1 * mach * mach
    } else if mach > 1.1 {
        1.0 / (1.0 + 0.18 * mach * mach)
    } else {
        let c1 = 1.0 - 0.1 * 0.81;
        let c2 = 1.0 / (1.0 + 0.18 * 1.21);
        c2 * (mach - 0.9) / 0.2 + c1 * (1.1 - mach) / 0.2
    }
}

/// Drag of the fin set `f` at Mach `mach` in air `air`, referenced to the area of a circle of diameter `d_ref` [m].
/// The skin friction is that of the fin's mean aerodynamic chord: Reynolds number `rho V MAC / mu` and roughness limit
/// `0.032 (eps / MAC)^0.2` (Schlichting, as `Aero::each_drag` of `bowshock-sim`).
pub(crate) fn fin_drag(f: &FinSpec, mach: f64, air: &AirState, d_ref: f64) -> FinDrag {
    let n = f64::from(f.count);
    let (cr, ct, t) = (f.root_chord, f.tip_chord, f.thickness);
    let a_fin = f.span * (cr + ct) / 2.0;
    let mac = mean_aerodynamic_chord(cr, ct);
    let sweep = (f.sweep / f.span).atan();
    let a_wet = 2.0 * n * a_fin;
    let a_front = n * t * f.span;
    let a_ref = PI * d_ref * d_ref / 4.0;
    let tau = t / mac;

    // skin friction, fully turbulent smooth surface (eqs. 3.78-3.81), floored below by the roughness limit on the chord
    let re = air.density * mach * air.sound_speed * mac / air.viscosity;
    let cf = if re < 1e4 { 1.48e-2 } else { 1.0 / (1.50 * re.ln() - 5.6).powi(2) };
    let cf_c = if mach < 1.0 { cf * (1.0 - 0.1 * mach * mach) } else { cf / (1.0 + 0.15 * mach * mach).powf(0.58) };
    // a rough surface floors the friction at the roughness-limited value
    let cf_c = if f.roughness > 0.0 { cf_c.max(0.032 * (f.roughness / mac.max(1e-9)).powf(0.2) * roughness_correction(mach)) } else { cf_c };
    let friction = cf_c * (1.0 + 2.0 * tau) * a_wet / a_ref;

    // leading-edge pressure drag at the Mach number normal to the leading edge, `cos^2` of its sweep for the dynamic pressure and the
    // axial component; trailing-edge base drag (Hoerner's C_fB: the section's friction drag on the chord over the trailing-edge height)
    let m_normal = mach * sweep.cos();
    let cd_stag = 0.85 * stagnation_pressure_ratio(m_normal);
    let le_round = rounded_leading_edge(m_normal);
    let te_drag = |height: f64| blunt_trailing_edge_drag(mach, 2.0 * cf_c * (1.0 + 2.0 * tau) * mac / height.max(1e-12));
    let (le_perp, te) = match &f.profile {
        FinProfile::Square => (cd_stag, te_drag(t)),
        FinProfile::Rounded => (le_round, 0.5 * te_drag(t)),
        FinProfile::Airfoil => (le_round, 0.0),
        FinProfile::DoubleWedge | FinProfile::Hexagonal { .. } | FinProfile::Biconvex => (0.0, 0.0),
        FinProfile::Custom { section } => {
            let (b, e, rounded) = section_edges(section);
            (b * cd_stag + (1.0 - b) * if rounded { le_round } else { 0.0 }, if e > 0.0 { e * te_drag(e * t) } else { 0.0 })
        }
    };
    let mut pressure = (le_perp * sweep.cos().powi(2) + te) * a_front / a_ref;
    // Ackeret wave drag of the sharp sections, the round-nosed airfoil (Hoerner's K) and a custom section (the plates of parallel sides,
    // square and rounded, have a zero slope integral: their edges are the two terms above)
    let shape_factor = match &f.profile {
        FinProfile::DoubleWedge => Some(double_wedge_slope_integral()),
        FinProfile::Hexagonal { wedge_fraction } => Some(hexagonal_slope_integral(*wedge_fraction)),
        FinProfile::Biconvex => Some(biconvex_slope_integral()),
        FinProfile::Airfoil => Some(round_nosed_slope_integral()),
        FinProfile::Custom { section } => Some(section_slope_integral(section)),
        FinProfile::Square | FinProfile::Rounded => None,
    };
    if let Some(s) = shape_factor {
        let mid_sweep = ((f.sweep + 0.5 * (ct - cr)) / f.span).atan();
        pressure += transonic_wave_drag_coefficient(s, tau, mach, mid_sweep.cos()) * n * a_fin / a_ref;
    }
    FinDrag { friction, pressure }
}

/// Normalised section `zeta = z / z_max` at the given points.
pub(crate) fn normalised(section: &[[f64; 2]]) -> impl Iterator<Item = [f64; 2]> + '_ {
    let zmax = section.iter().fold(0.0f64, |m, p| m.max(p[1]));
    section.iter().map(move |p| [p[0], p[1] / zmax])
}

/// Blunt leading-edge fraction `zeta(0)`, trailing-edge fraction `zeta(1)` and the leading-edge class of a custom section.
/// The edge is `rounded` when the slope of the first segment is at least 1.5 times that of the second (a sqrt-like nose;
/// a wedge gives 1), or when the second slope is zero while the first is positive. A negative second slope (thickness peaking at
/// the first interior point, as for a double wedge) is a sharp edge. Heuristic.
fn section_edges(section: &[[f64; 2]]) -> (f64, f64, bool) {
    let z: Vec<[f64; 2]> = normalised(section).collect();
    let slope = |k: usize| (z[k][1] - z[k - 1][1]) / (z[k][0] - z[k - 1][0]);
    let (s1, s2) = (slope(1), slope(2));
    let rounded = if s2 < 0.0 {
        false
    } else if s2 == 0.0 {
        s1 > 0.0
    } else {
        s1 / s2 >= 1.5
    };
    (z[0][1], z[z.len() - 1][1], rounded)
}

/// Integral over `0..1` of the squared slope of the normalised section, exact over the linear segments (the blunt leading-edge step is excluded).
fn section_slope_integral(section: &[[f64; 2]]) -> f64 {
    let z: Vec<[f64; 2]> = normalised(section).collect();
    z.windows(2).map(|w| (w[1][1] - w[0][1]).powi(2) / (w[1][0] - w[0][0])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atmosphere::Atmosphere;
    use crate::error::Error;

    fn fin(profile: FinProfile) -> FinSpec {
        FinSpec { count: 4, root_chord: 0.12, tip_chord: 0.06, span: 0.08, sweep: 0.06, thickness: 0.003, roughness: 0.0, root_te_to_base: 0.0, profile }
    }

    #[test]
    fn rounded_leading_edge_is_continuous() {
        // the published subsonic branch meets the transonic line at M = 0.9 to 1.3e-3 ((0.19)^-0.417 - 1 = 0.99870)
        assert!((rounded_leading_edge(0.9 - 1e-12) - rounded_leading_edge(0.9)).abs() < 1.5e-3);
        assert!((rounded_leading_edge(1.0 - 1e-12) - rounded_leading_edge(1.0)).abs() < 1e-3);
    }

    #[test]
    fn stagnation_pressure_ratio_is_one_at_rest() {
        assert_eq!(stagnation_pressure_ratio(0.0), 1.0);
    }

    #[test]
    fn square_fins_at_mach_half_match_the_formulas() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let (m, d_ref) = (0.5, 0.1);
        let got = fin_drag(&fin(FinProfile::Square), m, &air, d_ref);

        // independent evaluation: chords 0.12 / 0.06 m, span 0.08 m, sweep 0.06 m, thickness 3 mm, four fins
        let area = 0.08 * 0.09; // span * mean chord
        let mac = 2.0 / 3.0 * (0.18 - 0.0072 / 0.18);
        let a_ref = PI * 0.01 / 4.0;
        let re = air.density * 0.5 * air.sound_speed * mac / air.viscosity;
        let cf = 1.0 / (1.5 * re.ln() - 5.6).powi(2) * (1.0 - 0.1 * 0.25);
        let friction = cf * (1.0 + 0.006 / mac) * 8.0 * area / a_ref;
        let cos2 = 1.0 / (1.0 + (0.06f64 / 0.08).powi(2)); // cos^2(atan(0.75))
                                                           // the leading edge sees the Mach number normal to it, M cos(atan(0.75)) = 0.4 M
        let stag = 0.85 * (1.0 + 0.16 / 4.0 + 0.0256 / 40.0);
        // Hoerner eq. 39 with C_fB = 2 Cf (1 + 2 t/c) c / h
        let c_fb = 2.0 * cf * (1.0 + 0.006 / mac) * mac / 0.003;
        let base = 0.135 / c_fb.cbrt();
        let pressure = (stag * cos2 + base) * 4.0 * 0.003 * 0.08 / a_ref;

        assert!((got.friction - friction).abs() <= 1e-12 * friction, "{} vs {friction}", got.friction);
        assert!((got.pressure - pressure).abs() <= 1e-12 * pressure, "{} vs {pressure}", got.pressure);
    }

    #[test]
    fn double_wedge_has_wave_drag_only_above_mach_one() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let f = fin(FinProfile::DoubleWedge);
        assert_eq!(fin_drag(&f, 0.8, &air, 0.1).pressure, 0.0);
        assert!(fin_drag(&f, 1.5, &air, 0.1).pressure > 0.0);
    }

    fn sharp_profiles() -> [FinProfile; 3] {
        [FinProfile::DoubleWedge, FinProfile::Hexagonal { wedge_fraction: 0.25 }, FinProfile::Biconvex]
    }

    #[test]
    fn sharp_sections_have_no_edge_drag_and_no_wave_drag_below_the_transonic_rise() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        for p in sharp_profiles() {
            for m in [0.3, 0.8] {
                assert_eq!(fin_drag(&fin(p.clone()), m, &air, 0.1).pressure, 0.0, "{p:?} at Mach {m}");
            }
            // the wave drag rises through the transonic range (`bowshock_gasdynamics::fin_wave::transonic_ramp`)
            let at = |m: f64| fin_drag(&fin(p.clone()), m, &air, 0.1).pressure;
            assert!(at(0.99) > 0.0 && at(0.99) < at(1.05), "{p:?}");
            assert!(fin_drag(&fin(p.clone()), 2.0, &air, 0.1).pressure > 0.0, "{p:?}");
        }
    }

    #[test]
    fn wave_drag_of_each_section_follows_its_closed_form_at_mach_two() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let (d_ref, mach) = (0.1, 2.0);
        let f = fin(FinProfile::DoubleWedge);
        let tau = f.thickness / mean_aerodynamic_chord(f.root_chord, f.tip_chord);
        let beta = (mach * mach - 1.0f64).sqrt();
        let area = f64::from(f.count) * f.span * (f.root_chord + f.tip_chord) / 2.0 / (PI * d_ref * d_ref / 4.0);
        let cases = [
            (FinProfile::DoubleWedge, 4.0 * tau * tau / beta),
            (FinProfile::Hexagonal { wedge_fraction: 0.25 }, 2.0 * tau * tau / (0.25 * beta)),
            (FinProfile::Hexagonal { wedge_fraction: 0.5 }, 4.0 * tau * tau / beta),
            (FinProfile::Biconvex, 16.0 / 3.0 * tau * tau / beta),
        ];
        for (p, cd) in cases {
            let got = fin_drag(&fin(p.clone()), mach, &air, d_ref).pressure;
            close(got, cd * area, &format!("{p:?}"));
        }
    }

    #[test]
    fn hexagonal_wedge_fraction_is_validated() {
        for f in [0.0, -0.1, 0.51, f64::NAN] {
            assert!(
                matches!(fin(FinProfile::Hexagonal { wedge_fraction: f }).validate(), Err(Error::InvalidInput(m)) if m.starts_with("fins.profile.wedge_fraction")),
                "{f}"
            );
        }
        assert!(fin(FinProfile::Hexagonal { wedge_fraction: 0.5 }).validate().is_ok());
    }

    #[test]
    fn invalid_fins_are_rejected_with_the_field_named() {
        type Edit = fn(&mut FinSpec);
        let cases: [(&str, Edit); 12] = [
            ("fins.roughness", |f| f.roughness = -1e-6),
            ("fins.roughness", |f| f.roughness = f64::NAN),
            ("fins.count", |f| f.count = 2),
            ("fins.count", |f| f.count = 9),
            ("fins.root_chord", |f| f.root_chord = 0.0),
            ("fins.root_chord", |f| f.root_chord = f64::NAN),
            ("fins.tip_chord", |f| f.tip_chord = -0.01),
            ("fins.span", |f| f.span = f64::INFINITY),
            ("fins.thickness", |f| f.thickness = -0.003),
            ("fins.sweep", |f| f.sweep = 0.4), // 78.7 deg
            ("fins.sweep", |f| f.sweep = f64::NAN),
            ("fins.thickness", |f| f.thickness = 0.03), // t / mac = 0.32
        ];
        for (field, edit) in cases {
            let mut f = fin(FinProfile::Rounded);
            edit(&mut f);
            match f.validate() {
                Err(Error::InvalidInput(msg)) => assert!(msg.starts_with(field), "expected `{field}`, got `{msg}`"),
                other => panic!("expected InvalidInput for {field}, got {other:?}"),
            }
        }
        assert!(fin(FinProfile::Rounded).validate().is_ok());
    }

    #[test]
    fn roughness_floors_the_friction_at_the_limit_of_the_fin_chord() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let d_ref = 0.1;
        let mac = mean_aerodynamic_chord(0.12, 0.06);
        for mach in [0.5, 1.0, 2.0] {
            // the airfoil has no trailing-edge drag, so its pressure does not depend on the friction coefficient
            let smooth = fin(FinProfile::Airfoil);
            let rough = FinSpec { roughness: 60e-6, ..smooth.clone() };
            let (a, b) = (fin_drag(&smooth, mach, &air, d_ref), fin_drag(&rough, mach, &air, d_ref));
            assert_eq!(a.pressure, b.pressure);
            // friction scales with the skin-friction coefficient: recover it from the smooth value; the limit is on the chord
            let limited = 0.032 * (60e-6f64 / mac).powf(0.2) * roughness_correction(mach);
            let re = air.density * mach * air.sound_speed * mac / air.viscosity;
            let cf = 1.0 / (1.5 * re.ln() - 5.6).powi(2);
            let cf_c = if mach < 1.0 { cf * (1.0 - 0.1 * mach * mach) } else { cf / (1.0 + 0.15 * mach * mach).powf(0.58) };
            assert!(limited > cf_c, "test premise: the limit is active at Mach {mach}");
            let expected = a.friction * limited / cf_c;
            close(b.friction, expected, "rough friction");
        }
        // a roughness below the smooth friction changes nothing
        let fine = FinSpec { roughness: 1e-9, ..fin(FinProfile::Rounded) };
        assert_eq!(fin_drag(&fine, 0.5, &air, d_ref).friction, fin_drag(&fin(FinProfile::Rounded), 0.5, &air, d_ref).friction);
    }

    #[test]
    fn friction_is_evaluated_on_the_chord_reynolds_number() {
        // the same fins on a larger reference area: only the friction scales; the Reynolds number is the fin's, not the rocket's
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let f = fin(FinProfile::Rounded);
        let mac = mean_aerodynamic_chord(f.root_chord, f.tip_chord);
        let re = air.density * 0.5 * air.sound_speed * mac / air.viscosity;
        assert!(re < 2e6, "chord Reynolds number {re}");
        let cf = 1.0 / (1.5 * re.ln() - 5.6).powi(2) * (1.0 - 0.1 * 0.25);
        let a_ref = PI * 0.1 * 0.1 / 4.0;
        let area = 0.08 * 0.09;
        close(fin_drag(&f, 0.5, &air, 0.1).friction, cf * (1.0 + 2.0 * f.thickness / mac) * 8.0 * area / a_ref, "chord-Re friction");
    }

    #[test]
    fn blunt_trailing_edge_follows_hoerner_subsonic_and_love_supersonic() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        // a one-fin-like probe: the trailing-edge drag is the difference square - airfoil of the pressure drag less the leading edge
        // (the airfoil has the rounded edge, the square the stagnation one: compare against the rounded fin, whose trailing edge is half)
        let (sq, ro) = (fin(FinProfile::Square), fin(FinProfile::Rounded));
        let a_front = 4.0 * 0.003 * 0.08 / (PI * 0.1 * 0.1 / 4.0);
        let cos2 = 1.0 / (1.0 + (0.06f64 / 0.08).powi(2));
        for mach in [0.3, 2.0, 3.0] {
            let m_n = mach * cos2.sqrt();
            let (ps, pr) = (fin_drag(&sq, mach, &air, 0.1).pressure, fin_drag(&ro, mach, &air, 0.1).pressure);
            let (stag, round) = (0.85 * stagnation_pressure_ratio(m_n), rounded_leading_edge(m_n));
            // pressure = (le cos^2 + te share * base) a_front: square has share 1, rounded 1/2
            let base_sq = ps / a_front - stag * cos2;
            let base_ro = 2.0 * (pr / a_front - round * cos2);
            assert!((base_sq - base_ro).abs() < 1e-9, "Mach {mach}: {base_sq} vs {base_ro}");
            if mach >= 1.15 {
                assert!((base_sq - bowshock_gasdynamics::blunt_trailing_edge::supersonic_base_drag(mach)).abs() < 1e-9, "Mach {mach}: {base_sq}");
            } else {
                assert!(base_sq > 0.1 && base_sq < 0.3, "Mach {mach}: {base_sq}");
            }
        }
    }

    #[test]
    fn airfoil_has_hoerners_wave_drag_and_plates_have_none() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let (d_ref, mach) = (0.1, 2.0);
        let f = fin(FinProfile::Airfoil);
        let tau = f.thickness / mean_aerodynamic_chord(f.root_chord, f.tip_chord);
        let beta = (mach * mach - 1.0f64).sqrt();
        let area = 4.0 * 0.08 * 0.09 / (PI * d_ref * d_ref / 4.0);
        let cos2 = 1.0 / (1.0 + (0.06f64 / 0.08).powi(2));
        let le = rounded_leading_edge(mach * cos2.sqrt()) * cos2 * 4.0 * 0.003 * 0.08 / (PI * d_ref * d_ref / 4.0);
        let got = fin_drag(&f, mach, &air, d_ref).pressure;
        close(got - le, 6.0 * tau * tau / beta * area, "round-nosed K = 6 wave drag");
        // square and rounded plates: leading edge plus trailing edge only (no Ackeret term): the pressure drag does not scale with tau^2
        let thin = FinSpec { thickness: 0.0015, ..fin(FinProfile::Rounded) };
        let thick = fin(FinProfile::Rounded);
        let (p1, p2) = (fin_drag(&thin, mach, &air, d_ref).pressure, fin_drag(&thick, mach, &air, d_ref).pressure);
        assert!((p2 / p1 - 2.0).abs() < 1e-9, "edge drag is linear in the thickness: {p1} {p2}");
    }

    #[test]
    fn leading_edge_drag_uses_the_normal_mach_number() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        // a rounded fin with the trailing edge removed from the comparison: airfoil, at Mach 0.8 below its wave range
        let swept = FinSpec { sweep: 0.08, ..fin(FinProfile::Airfoil) }; // 45 degrees
        let straight = FinSpec { sweep: 0.0, ..fin(FinProfile::Airfoil) };
        let a_front = 4.0 * 0.003 * 0.08 / (PI * 0.1 * 0.1 / 4.0);
        let m = 0.8;
        close(fin_drag(&straight, m, &air, 0.1).pressure, rounded_leading_edge(m) * a_front, "straight");
        close(fin_drag(&swept, m, &air, 0.1).pressure, rounded_leading_edge(m * 0.5f64.sqrt()) * 0.5 * a_front, "swept 45 deg");
    }

    fn custom(section: &[[f64; 2]]) -> FinSpec {
        fin(FinProfile::Custom { section: section.to_vec() })
    }

    fn close(a: f64, b: f64, what: &str) {
        assert!((a - b).abs() <= 1e-12 * a.abs().max(b.abs()) + 1e-15, "{what}: {a} vs {b}");
    }

    #[test]
    fn custom_double_wedge_matches_double_wedge() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let c = custom(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]);
        let d = fin(FinProfile::DoubleWedge);
        for m in [0.8, 2.0] {
            let (a, b) = (fin_drag(&c, m, &air, 0.1), fin_drag(&d, m, &air, 0.1));
            close(a.friction, b.friction, "friction");
            close(a.pressure, b.pressure, "pressure");
        }
    }

    #[test]
    fn custom_flat_plate_matches_square() {
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let c = custom(&[[0.0, 1.0], [0.5, 1.0], [1.0, 1.0]]);
        let s = fin(FinProfile::Square);
        for m in [0.5, 1.5] {
            let (a, b) = (fin_drag(&c, m, &air, 0.1), fin_drag(&s, m, &air, 0.1));
            close(a.friction, b.friction, "friction");
            close(a.pressure, b.pressure, "pressure");
        }
    }

    #[test]
    fn naca0012_has_a_rounded_leading_edge() {
        let xs = [0.0, 0.0025, 0.005, 0.0125, 0.025, 0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
        let section: Vec<[f64; 2]> =
            xs.iter().map(|&x: &f64| [x, 0.6 * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x.powi(3) - 0.1015 * x.powi(4))]).collect();
        let (b, e, rounded) = section_edges(&section);
        assert!(rounded && b == 0.0 && e > 0.0 && e < 0.05, "b {b} e {e} rounded {rounded}");
        let air = Atmosphere::Isa { altitude_m: 0.0 }.state().unwrap();
        let (n, a) = (fin(FinProfile::Custom { section }), fin(FinProfile::Airfoil));
        // the thin trailing edge (about 2 % of the thickness) adds TE * CD_base on top of the Airfoil leading edge, which at Mach 0.9 sees only
        // the normal Mach number 0.72 (about 1 % of the pressure drag)
        let (pn, pa) = (fin_drag(&n, 0.9, &air, 0.1).pressure, fin_drag(&a, 0.9, &air, 0.1).pressure);
        assert!(pn > pa && (pn - pa).abs() < 0.02 * pa, "{pn} vs {pa}");
        let p2 = fin_drag(&n, 2.0, &air, 0.1).pressure;
        assert!(p2 > 0.0 && p2.is_finite());
    }

    #[test]
    fn invalid_custom_sections_are_rejected() {
        let bad: [&[[f64; 2]]; 6] = [
            &[[0.0, 0.0], [1.0, 0.0]],
            &[[0.1, 0.0], [0.5, 1.0], [1.0, 0.0]],
            &[[0.0, 0.0], [0.5, 1.0], [0.9, 0.0]],
            &[[0.0, 0.0], [0.5, 1.0], [0.5, 1.0], [1.0, 0.0]],
            &[[0.0, 0.0], [0.5, -1.0], [1.0, 0.0]],
            &[[0.0, 0.0], [0.5, 0.0], [1.0, 0.0]],
        ];
        for s in bad {
            match custom(s).validate() {
                Err(Error::InvalidInput(msg)) => assert!(msg.starts_with("fins.profile.section"), "{msg}"),
                other => panic!("expected InvalidInput for {s:?}, got {other:?}"),
            }
        }
        assert!(custom(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]]).validate().is_ok());
    }
}
