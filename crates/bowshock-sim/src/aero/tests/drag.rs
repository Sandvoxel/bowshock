//! Skin friction, nose pressure drag and fin wave, base and edge drag.

use super::*;

#[test]
fn stagnation_and_base_match_hand_calc() {
    // Stagnation (eq. B.1-B.2) and base (eq. 3.94) drag coefficients.
    assert!((stagnation_cd(0.0) - 0.85).abs() < 1e-12);
    assert!((stagnation_cd(1.0) - 0.85 * 1.275).abs() < 1e-12);
    assert!((stagnation_cd(2.0) - 0.85 * (1.84 - 0.19 + 0.010_375 + 0.000_546_875)).abs() < 1e-9);
    assert!((fleeman_base_cd(0.5) - 0.1525).abs() < 1e-12);
    assert!((fleeman_base_cd(1.0) - 0.25).abs() < 1e-12 && (fleeman_base_cd(2.0) - 0.125).abs() < 1e-12);
}

#[test]
fn skin_friction_matches_flat_plate_theory() {
    // Fully turbulent: 1/(1.5 ln Re - 5.6)^2, subsonic compressibility (1 - 0.1 M^2).
    let t = 1.0 / (1.5 * 1e7f64.ln() - 5.6).powi(2);
    assert!((skin_cf(1e7, 0.0, false) - t).abs() < 1e-12);
    assert!((skin_cf(1e7, 0.5, false) - t * 0.975).abs() < 1e-12);
    assert!((skin_cf(1e3, 0.0, false) - 1.48e-2).abs() < 1e-12);
    // Supersonic: / (1 + 0.15 M^2)^0.58.
    assert!((skin_cf(1e7, 2.0, false) - t / 1.6f64.powf(0.58)).abs() < 1e-12);
    // Perfect finish: laminar below Re 5.39e5, turbulent minus 1700/Re above.
    assert!((skin_cf(1e5, 0.0, true) - 1.328 / 1e5f64.sqrt()).abs() < 1e-12);
    assert!((skin_cf(1e6, 0.0, true) - (1.0 / (1.5 * 1e6f64.ln() - 5.6).powi(2) - 1.7e-3)).abs() < 1e-12);
    // Smooth finish, supersonic: laminar flow takes Barrowman's laminar factor (1 + 0.045 M^2)^-1/4 (4-11), turbulent flow the turbulent one (1 + 0.15 M^2)^-0.58 (4-12), linear in Re
    // between 1e6 and 3e6 (the laminar factor was applied to the turbulent coefficient above Re 3e6 before the fix).
    let turbulent = |re: f64| 1.0 / (1.5 * re.ln() - 5.6).powi(2) - 1700.0 / re;
    assert!((skin_cf(1e5, 2.0, true) - 1.328 / 1e5f64.sqrt() / 1.18f64.powf(0.25)).abs() < 1e-12);
    assert!((skin_cf(1e7, 2.0, true) - turbulent(1e7) / 1.6f64.powf(0.58)).abs() < 1e-12);
    assert!((skin_cf(1e7, 3.0, true) - turbulent(1e7) / 2.35f64.powf(0.58)).abs() < 1e-12);
    let mid = skin_cf(2e6, 2.0, true) / turbulent(2e6);
    assert!((mid - 0.5 * (1.0 / 1.18f64.powf(0.25) + 1.0 / 1.6f64.powf(0.58))).abs() < 1e-12);
    // subsonic is as it was: laminar unchanged, turbulent 1 - 0.1 M^2
    assert!((skin_cf(1e7, 0.5, true) - turbulent(1e7) * 0.975).abs() < 1e-12);
    // fully turbulent smooth and perfect finish agree on the compressibility factor where the transition term is negligible
    assert!((skin_cf(1e9, 2.0, true) / skin_cf(1e9, 2.0, false) - 1.0).abs() < 2e-3);
}

#[test]
fn nose_pressure_drag_matches_tr_r100_tables() {
    let nu = 1.46e-5;
    let press = |v: &Vehicle, m: f64| Aero::new(v).drag(m, m * 340.0 / nu, None).pressure;
    // Cone: exact Taylor-Maccoll surface pressure on the base area (9.46 degree cone Cp 0.0955 at Mach 2, 0.1191 at 1.4; Sims 1964, NACA Rep. 1135); TR R-100 Fig. 12(a) has 0.100 at Mach 2 and 0.114 at Mach 1.
    let cone = nose_only(NoseShape::Conical, 0.03, 3.0);
    assert!((press(&cone, 2.0) - 0.0955).abs() < 5e-4, "{}", press(&cone, 2.0));
    assert!((press(&cone, 1.4) - 0.1191).abs() < 5e-4, "{}", press(&cone, 1.4));
    assert!((press(&cone, 1.0) - 0.114).abs() < 0.02, "{}", press(&cone, 1.0));
    // Fineness-3 tangent ogive by second-order shock expansion (Syvertson and Dennis); TR R-100 Fig. 12(a) has the K = 1 parabola at 0.107-0.111 between Mach 1.4 and 2.
    let ogive = nose_only(NoseShape::TangentOgive, 0.03, 3.0);
    assert!((press(&ogive, 2.0) - 0.100).abs() < 0.004 && press(&ogive, 2.0) > press(&cone, 2.0), "{}", press(&ogive, 2.0));
    assert!((press(&ogive, 1.6) - 0.105).abs() < 0.008, "{}", press(&ogive, 1.6));
    // Von Karman fineness 3: 0.081 to 0.089 (Fig. 12) at Mach 2.
    let karman = nose_only(NoseShape::VonKarman, 0.03, 3.0);
    assert!((press(&karman, 2.0) - 0.085).abs() < 0.006, "{}", press(&karman, 2.0));
    // A more slender nose has less pressure drag.
    let v7 = nose_only(NoseShape::VonKarman, 0.03, 7.0);
    assert!(press(&v7, 2.0) < 0.5 * press(&karman, 2.0));
    // Subsonic nose pressure drag vanishes and rises towards Mach 1.
    assert!(press(&karman, 0.3) < 1e-3 && press(&karman, 0.95) >= press(&karman, 0.6));
    // The drag rise to the supersonic value is continuous across the Mach number where the theory takes over.
    for shape in [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Parabolic] {
        let v = nose_only(shape, 0.03, 3.0);
        let mut last = press(&v, 0.8);
        for i in 1..=120 {
            let m = 0.8 + 0.01 * f64::from(i);
            let now = press(&v, m);
            assert!((now - last).abs() < 0.04, "{shape:?} jumps {last} -> {now} at Mach {m}");
            last = now;
        }
    }
}

#[test]
fn rounded_fin_edge_matches_closed_form() {
    assert!((round_edge_cd(0.5) - ((1.0f64 - 0.25).powf(-0.417) - 1.0)).abs() < 1e-12);
    assert!((round_edge_cd(0.95) - (1.0 - 1.785 * 0.05)).abs() < 1e-12);
    assert!((round_edge_cd(2.0) - (1.214 - 0.1255 + 0.1095 / 16.0)).abs() < 1e-12);
}

/// The wedge sections take the pressures of the exact oblique shock and Prandtl-Meyer expansion (`bowshock_gasdynamics::fin_wave::exact_wedge_wave_drag`), which are Ackeret's wave
/// drag to a percent for the thin wedges of this fin (the bound of a steep one is `a_steeply_bevelled_fin_is_not_charged_the_linear_theorys_wave_drag`); the biconvex section keeps Ackeret's.
#[test]
fn sharp_fin_sections_add_ackeret_wave_drag_above_mach_one() {
    let nu = 1.46e-5;
    let fins_cd = |cross: FinCrossSection, m: f64| {
        let mut v = typical();
        v.fin_sets[0].cross_section = cross;
        Aero::new(&v).drag(m, m * 340.0 / nu, None).fins
    };
    let v = typical();
    let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
    let a_ref = v.reference_area();
    let tau = v.fin_sets[0].thickness / calc.mac;
    let k = tau * tau / 3f64.sqrt() * calc.n * calc.area / a_ref; // tau^2 / beta on the fin planform, at Mach 2
    let (dw, hex, hex_half, bic) = (
        fins_cd(FinCrossSection::DoubleWedge, 2.0),
        fins_cd(FinCrossSection::Hexagonal(0.25), 2.0),
        fins_cd(FinCrossSection::Hexagonal(0.5), 2.0),
        fins_cd(FinCrossSection::Biconvex, 2.0),
    );
    assert_eq!(dw, hex_half);
    // the friction is the same for every section, so the differences are the wave drags: S = 4, 8 and 16/3
    assert!((hex - dw - 4.0 * k).abs() < 0.01 * 4.0 * k, "{} vs {}", hex - dw, 4.0 * k);
    assert!((bic - dw - 4.0 / 3.0 * k).abs() < 0.03 * 4.0 / 3.0 * k, "{} vs {}", bic - dw, 4.0 / 3.0 * k);
    // no wave drag and no edge drag below the drag rise: the sharp sections carry friction only, and so does the round-nosed airfoil (NACA TN 1211)
    let sharp = [FinCrossSection::DoubleWedge, FinCrossSection::Hexagonal(0.25), FinCrossSection::Biconvex, FinCrossSection::Airfoil];
    for m in [0.3, 0.8] {
        for s in sharp {
            assert_eq!(fins_cd(s, m), fins_cd(FinCrossSection::DoubleWedge, m));
            assert!(fins_cd(s, m) < fins_cd(FinCrossSection::Rounded, m));
        }
    }
}

/// A wedge leading edge on a blunt trailing edge (`LeWedge`, the Basic Finner's fin) carries the single wedge's wave drag (Ackeret's `S = 1/f` for a thin wedge, a quarter of the
/// double wedge's at `f = 1`), and the base drag of the blunt trailing edge that a sharp section lacks.
#[test]
fn a_wedge_with_a_blunt_trailing_edge_has_the_single_wedge_wave_drag_and_a_trailing_edge_base() {
    let nu = 1.46e-5;
    let fins_cd = |cross: FinCrossSection, m: f64| {
        let mut v = typical();
        v.fin_sets[0].cross_section = cross;
        Aero::new(&v).drag(m, m * 340.0 / nu, None).fins
    };
    let v = typical();
    let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
    let tau = v.fin_sets[0].thickness / calc.mac;
    let k = tau * tau / 3f64.sqrt() * calc.n * calc.area / v.reference_area(); // tau^2 / beta on the planform at Mach 2
                                                                               // wave drag S = 1 against the double wedge's 4, plus the trailing-edge base drag (positive)
    let diff = fins_cd(FinCrossSection::LeWedge(1.0), 2.0) - fins_cd(FinCrossSection::DoubleWedge, 2.0);
    assert!(diff > -3.0 * k, "the base drag is not negative: {diff} vs {}", -3.0 * k);
    let base = diff + 3.0 * k;
    assert!(base > 0.0, "trailing-edge base drag {base}");
    // a shorter wedge has the wave drag 1/f
    let short = fins_cd(FinCrossSection::LeWedge(0.25), 2.0) - fins_cd(FinCrossSection::LeWedge(1.0), 2.0);
    // the compression of a single wedge has no trailing expansion to cancel its second-order term: the exact pressure is a few percent above the linear one at this angle
    assert!((short - 3.0 * k).abs() < 0.1 * 3.0 * k, "{short} vs {}", 3.0 * k);
    // below Mach 1 only the edge base and friction act, and the wedge has the same friction as a double wedge
    assert!(fins_cd(FinCrossSection::LeWedge(1.0), 0.5) > fins_cd(FinCrossSection::DoubleWedge, 0.5));
}

/// A steeply bevelled fin (Kinsel A-601's 45 degrees) is outside linear theory, which has no bound: the wedge-face pressure is at most the normal-shock stagnation pressure and the aft suction at most vacuum.
/// Its wave drag stays under that bound (a plate across the stream with vacuum behind) and well under the linear theory's.
#[test]
fn a_steeply_bevelled_fin_is_not_charged_the_linear_theorys_wave_drag() {
    let nu = 1.46e-5;
    let fins_cd = |f: f64, m: f64| {
        let mut v = typical();
        v.fin_sets[0].cross_section = FinCrossSection::Hexagonal(f);
        Aero::new(&v).drag(m, m * 340.0 / nu, None).fins
    };
    let v = typical();
    let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
    let tau = v.fin_sets[0].thickness / calc.mac;
    for m in [1.5, 2.0, 3.0] {
        let beta = (m * m - 1.0f64).sqrt();
        let k = tau * tau / beta * calc.n * calc.area / v.reference_area();
        // the section with the wedges as long as possible is the thin one; friction is the same, so the difference of the two is the difference of their wave drags
        let steep = fins_cd(0.01, m) - fins_cd(0.5, m);
        let cap = tau
            * (bowshock_gasdynamics::fin_wave::wedge_compression_cp(m, std::f64::consts::FRAC_PI_2)
                - bowshock_gasdynamics::fin_wave::wedge_expansion_cp(m, std::f64::consts::FRAC_PI_2))
            * calc.n
            * calc.area
            / v.reference_area();
        assert!(steep > 0.0 && steep < cap, "Mach {m}: {steep} against the bound {cap}");
        if m < 2.5 {
            assert!(steep < 0.7 * (196.0 * k), "Mach {m}: {steep} against the linear {}", 196.0 * k);
        }
    }
}

/// `typical()` with fin section `cross` and fin roughness `eps`: its fin drag at `m` (Reynolds number per metre of sea-level air) and
/// the fin geometry `(calc, a_ref)`.
fn fin_drag_of(cross: FinCrossSection, eps: f64, m: f64, perfect: bool) -> (f64, crate::aero::FinCalc, f64) {
    let mut v = typical();
    v.fin_sets[0].cross_section = cross;
    v.fin_sets[0].roughness = eps;
    let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
    let a = Aero::new(&v).perfect_finish(perfect);
    (a.drag(m, m * 340.0 / 1.46e-5, None).fins, calc, v.reference_area())
}

#[test]
fn fin_friction_is_the_flat_plate_of_the_fin_chord() {
    // sharp sections below Mach 1 carry friction only: fins = Cf(Re_c) (1 + 2 t/MAC) 2 A N / A_ref, Re_c = Re/m x MAC
    let (nu, m) = (1.46e-5, 0.5);
    let re_per_m = m * 340.0 / nu;
    for eps in [0.0, 10e-6, 60e-6] {
        let (fins, calc, a_ref) = fin_drag_of(FinCrossSection::DoubleWedge, eps, m, false);
        let re_c = re_per_m * calc.mac;
        let smooth = skin_cf(re_c, m, false);
        let limited = 0.032 * (eps / calc.mac).powf(0.2) * roughness_correction(m);
        let cf = smooth.max(limited);
        let expected = cf * (1.0 + 2.0 * calc.thickness / calc.mac) * 2.0 * calc.area * calc.n / a_ref;
        assert!((fins - expected).abs() <= 1e-12 * expected, "eps {eps}: {fins} vs {expected}");
        if eps == 60e-6 {
            assert!(limited > smooth, "test premise: the chord roughness limit is active");
        }
    }
    // not the rocket's Reynolds number: the same fins on a rocket twice as long give the same fin drag
    let mut long = typical();
    long.body[1].length *= 2.0;
    long.fin_sets[0].cross_section = FinCrossSection::DoubleWedge;
    let (short, _, _) = fin_drag_of(FinCrossSection::DoubleWedge, 10e-6, m, false);
    assert_eq!(Aero::new(&long).drag(m, re_per_m, None).fins, short);
    // perfect finish: the transition (laminar below Re 5.39e5, and no roughness floor below Re 1e6) is that of the chord, not of the
    // rocket (whose Reynolds number is turbulent here)
    let m = 0.2;
    let (fins, calc, a_ref) = fin_drag_of(FinCrossSection::DoubleWedge, 10e-6, m, true);
    let re_c = m * 340.0 / nu * calc.mac;
    assert!(re_c < 5.39e5 && m * 340.0 / nu * typical().length() > 1e6, "test premise: laminar chord {re_c}");
    let expected = skin_cf(re_c, m, true) * (1.0 + 2.0 * calc.thickness / calc.mac) * 2.0 * calc.area * calc.n / a_ref;
    assert!((fins - expected).abs() <= 1e-12 * expected, "{fins} vs {expected}");
}

#[test]
fn the_chord_roughness_limit_is_larger_than_the_rocket_length_one() {
    // the same roughness on the shorter chord floors the friction higher: 0.032 (eps/L)^0.2 grows as L falls
    let v = typical();
    let a = Aero::new(&v);
    let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
    let nb = v.body.len();
    let eps = v.fin_sets[0].roughness;
    assert!((a.rough_limits[nb] - 0.032 * (eps / calc.mac).powf(0.2)).abs() < 1e-15);
    assert!((a.rough_limits[0] - 0.032 * (v.body[0].roughness / v.length()).powf(0.2)).abs() < 1e-15);
    assert!(a.rough_limits[nb] > a.rough_limits[1]);
}

#[test]
fn blunt_trailing_edges_carry_hoerners_subsonic_and_loves_supersonic_base_drag() {
    use bowshock_gasdynamics::blunt_trailing_edge::{subsonic_base_drag, supersonic_base_drag};
    // square minus rounded fins (same friction, same planform): (stag - round) cos^2 a_edge + (1 - 1/2) base a_edge,
    // the leading edge at the Mach number normal to it
    let nu = 1.46e-5;
    for m in [0.3, 2.0, 3.0] {
        let (sq, calc, a_ref) = fin_drag_of(FinCrossSection::Square, 10e-6, m, false);
        let (ro, _, _) = fin_drag_of(FinCrossSection::Rounded, 10e-6, m, false);
        let a_edge = calc.n * calc.span * calc.thickness / a_ref;
        let m_n = m * calc.cos_lead;
        let cos2 = calc.cos_lead * calc.cos_lead;
        let base = 2.0 * ((sq - ro) / a_edge - (stagnation_cd(m_n) - round_edge_cd(m_n)) * cos2);
        if m > 1.15 {
            assert!((base - supersonic_base_drag(m)).abs() < 1e-9, "Mach {m}: {base} vs Love {}", supersonic_base_drag(m));
        } else {
            // Hoerner eq. 39 with C_fB = 2 Cf (1 + 2 t/c) c / h of the fin's chord friction
            let re_c = m * 340.0 / nu * calc.mac;
            let cf = skin_cf(re_c, m, false).max(0.032 * (10e-6 / calc.mac).powf(0.2) * roughness_correction(m));
            let c_fb = 2.0 * cf * (1.0 + 2.0 * calc.thickness / calc.mac) * calc.mac / calc.thickness;
            assert!((base - subsonic_base_drag(c_fb)).abs() < 1e-9, "Mach {m}: {base} vs Hoerner {}", subsonic_base_drag(c_fb));
        }
    }
}

/// NACA Rep. 1238 (Love 1955): a triangular wing with its leading edge behind the Mach cone carries a smooth fraction of the wedge wave drag, two thirds at the sonic leading edge (60 degrees sweep, Mach 2).
/// A parallelogram fin keeps the transonic ramp; an unswept one all of it.
#[test]
fn a_swept_fin_behind_the_mach_cone_carries_a_fraction_of_the_wedge_plateau() {
    use bowshock_gasdynamics::fin_wave::{exact_wedge_wave_drag, transonic_ramp};
    let m = 2.0;
    let fraction = |root: f64, tip: f64, span: f64, sweep: f64| {
        let mut v = typical();
        let mac = 2.0 / 3.0 * (root + tip - root * tip / (root + tip));
        let f = &mut v.fin_sets[0];
        (f.cross_section, f.root_chord, f.tip_chord, f.span, f.sweep, f.thickness) = (FinCrossSection::DoubleWedge, root, tip, span, sweep, 0.04 * mac);
        let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
        let tau: f64 = 0.04;
        let plateau = exact_wedge_wave_drag(tau.atan(), tau.atan(), tau, m) * calc.n * calc.area / v.reference_area();
        let got = calc.drag_parts(m, 0.0, v.reference_area())[3] / plateau;
        (got, transonic_ramp(tau, m, calc.cos_mid))
    };
    let tan60 = 3f64.sqrt();
    // a triangle swept 60 degrees: x = beta / tan(60) = 1 at Mach 2
    let (got, _) = fraction(0.2, 0.0, 0.2 / tan60, 0.2);
    assert!((got - 0.66).abs() < 0.02, "{got}");
    // a parallelogram of the same leading edge: the ramp (the Mach number normal to the mid-chord line is 1.0 here)
    let (got, ramp) = fraction(0.1, 0.1, 0.1, 0.1 * tan60);
    assert!((got - ramp).abs() < 1e-9, "{got} vs {ramp}");
    // a rectangle
    let (got, _) = fraction(0.1, 0.1, 0.1, 0.0);
    assert!((got - 1.0).abs() < 1e-9, "{got}");
}

#[test]
fn the_airfoil_has_hoerners_k_wave_drag_and_the_plates_have_none() {
    use bowshock_gasdynamics::blunt_trailing_edge::supersonic_base_drag;
    let (m, nu) = (2.0, 1.46e-5);
    let (air, calc, a_ref) = fin_drag_of(FinCrossSection::Airfoil, 10e-6, m, false);
    let (ro, _, _) = fin_drag_of(FinCrossSection::Rounded, 10e-6, m, false);
    let a_edge = calc.n * calc.span * calc.thickness / a_ref;
    let tau = calc.thickness / calc.mac;
    // airfoil = friction + the leading edge of its nose circle + wave; rounded = friction + a leading edge as thick as the fin + half the base drag
    let edge = round_edge_cd(m * calc.cos_lead) * calc.cos_lead * calc.cos_lead * a_edge;
    let wave = air - ro + 0.5 * supersonic_base_drag(m) * a_edge + (1.0 - 2.0 * NACA_NOSE_RADIUS * tau) * edge;
    // Hoerner's two-dimensional value times the fraction a swept fin carries (the ramp is one at Mach 2: `fin_wave::swept_wave_fraction`)
    let fraction = bowshock_gasdynamics::fin_wave::swept_wave_fraction(1.0, m, calc.cos_lead, calc.cos_mid);
    assert!(fraction < 1.0, "the typical fin is swept");
    let expected = fraction * 6.0 * tau * tau / (m * m - 1.0f64).sqrt() * calc.n * calc.area / a_ref;
    assert!((wave - expected).abs() <= 1e-12 * expected, "{wave} vs {expected}");
    // square and rounded: the pressure drag is linear in the thickness (edges only), no thickness-squared wave term
    let thin = |cross| {
        let mut v = typical();
        v.fin_sets[0].cross_section = cross;
        let mut f = |t: f64| {
            v.fin_sets[0].thickness = t;
            let a = Aero::new(&v);
            let calc = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
            let fr = calc.n * 2.0 * calc.area / v.reference_area();
            // fins - friction (Cf is the same at both thicknesses up to the 1 + 2 t/MAC factor): back the factor out
            let d = a.drag(m, m * 340.0 / nu, None).fins;
            let re_c = m * 340.0 / nu * calc.mac;
            let cf = skin_cf(re_c, m, false).max(0.032 * (10e-6 / calc.mac).powf(0.2) * roughness_correction(m));
            d - cf * (1.0 + 2.0 * t / calc.mac) * fr
        };
        f(0.002) / f(0.001)
    };
    for cross in [FinCrossSection::Square, FinCrossSection::Rounded] {
        assert!((thin(cross) - 2.0).abs() < 1e-9, "{cross:?}");
    }
}

#[test]
fn the_leading_edge_sees_the_normal_mach_number_and_an_airfoil_only_its_nose_circle() {
    use bowshock_gasdynamics::fin_wave::{transonic_ramp, transonic_ramp_start};
    // a slab with rounded edges has a leading-edge circle as thick as the fin (half the base drag of its rounded trailing edge is the rest), on the normal Mach number M cos(Lambda)
    for m in [0.4, 0.8] {
        let (dw, calc, a_ref) = fin_drag_of(FinCrossSection::DoubleWedge, 10e-6, m, false);
        let (ro, _, _) = fin_drag_of(FinCrossSection::Rounded, 10e-6, m, false);
        let (sq, _, _) = fin_drag_of(FinCrossSection::Square, 10e-6, m, false);
        let a_edge = calc.n * calc.span * calc.thickness / a_ref;
        let cos2 = calc.cos_lead * calc.cos_lead;
        let slab = ro - dw - 0.5 * ((sq - dw) - stagnation_cd(m * calc.cos_lead) * cos2 * a_edge);
        assert!((slab - round_edge_cd(m * calc.cos_lead) * cos2 * a_edge).abs() <= 1e-12, "Mach {m}");
        // an airfoil below the drag divergence of its leading edge is the sharp section: friction and nothing else (NACA TN 1211, RM A54A04)
        let (af, _, _) = fin_drag_of(FinCrossSection::Airfoil, 10e-6, m, false);
        assert!(m * calc.cos_lead < transonic_ramp_start(calc.thickness / calc.mac));
        assert!((af - dw).abs() <= 1e-12, "Mach {m}: {af} vs {dw}");
    }
    // from there the airfoil's leading edge is the frontal area of the section's nose circle, 2 r_L b with r_L = 1.1019 tau^2 c (Barrowman eq. 4-21; NACA Rep. 460), rising with
    // the transonic ramp of the normal Mach number and whole from M cos(Lambda) = 1.05
    let (_, calc, a_ref) = fin_drag_of(FinCrossSection::Airfoil, 10e-6, 1.0, false);
    let tau = calc.thickness / calc.mac;
    let nose = calc.n * calc.span * 2.0 * NACA_NOSE_RADIUS * tau * tau * calc.mac / a_ref;
    let a_edge = calc.n * calc.span * calc.thickness / a_ref;
    let start = transonic_ramp_start(tau);
    for m_normal in [start - 0.01, 0.5 * (start + 1.05), 1.05, 1.6] {
        let m = m_normal / calc.cos_lead;
        let ramp = transonic_ramp(tau, m, calc.cos_lead);
        let expected = ramp * round_edge_cd(m_normal) * calc.cos_lead * calc.cos_lead * nose;
        let got = calc.drag_parts(m, 0.0, a_ref)[1];
        assert!((got - expected).abs() <= 1e-12, "normal Mach {m_normal}: {got} vs {expected}");
        assert!(
            tau < 0.1 && got < 0.25 * round_edge_cd(m_normal) * calc.cos_lead * calc.cos_lead * a_edge,
            "a thin airfoil's nose circle is a fraction of its thickness"
        );
    }
    assert_eq!(transonic_ramp(tau, (start - 0.01) / calc.cos_lead, calc.cos_lead), 0.0);
    assert!((transonic_ramp(tau, 1.05 / calc.cos_lead, calc.cos_lead) - 1.0).abs() < 1e-12);
}

#[test]
fn fin_le_radius_adds_barrowman_4_19_drag_without_double_counting_slabs() {
    let a_ref = typical().reference_area();
    for cross in
        [FinCrossSection::DoubleWedge, FinCrossSection::Hexagonal(0.25), FinCrossSection::Biconvex, FinCrossSection::LeWedge(1.0), FinCrossSection::Airfoil]
    {
        let mut v = typical();
        v.fin_sets[0].cross_section = cross;
        let sharp = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
        v.fin_sets[0].le_radius = 0.0005;
        let blunt = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
        for m in [0.4, 0.9, 1.5, 2.5] {
            let p_sharp = sharp.drag_parts(m, 0.0, a_ref);
            let p_blunt = blunt.drag_parts(m, 0.0, a_ref);
            let expected = round_edge_cd(m * sharp.cos_lead) * (2.0 * 0.0005 * sharp.span * sharp.n / a_ref) * sharp.cos_lead * sharp.cos_lead;
            assert!(((p_blunt[1] - p_sharp[1]) - expected).abs() <= 1e-12, "{cross:?} M={m}");
            assert_eq!(p_blunt[0], p_sharp[0]);
            assert_eq!(p_blunt[2], p_sharp[2]);
            assert_eq!(p_blunt[3], p_sharp[3]);
        }
    }
    // Square and Rounded already carry full-thickness LE drag; le_radius does not double-count them.
    for cross in [FinCrossSection::Square, FinCrossSection::Rounded] {
        let mut v = typical();
        v.fin_sets[0].cross_section = cross;
        let zero = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
        v.fin_sets[0].le_radius = 0.0005;
        let with_r = crate::aero::drag::fin_calc(&v.fin_sets[0], String::new());
        for m in [0.4, 1.5] {
            assert_eq!(with_r.drag_parts(m, 0.0, a_ref), zero.drag_parts(m, 0.0, a_ref), "{cross:?} M={m}");
        }
    }
}
