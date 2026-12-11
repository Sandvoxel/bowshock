//! Normal force, damping, body crossflow and fin slopes through transonic and supersonic.

use super::*;

#[test]
fn normal_force_is_the_component_sum_and_damping_sum_the_barrowman_strip_sum() {
    let a = Aero::new(&typical());
    for (mach, alpha) in [(0.1, 0.0), (0.3, 0.05), (0.8, 0.2), (2.0, 0.1)] {
        let st = a.stability(mach, re(mach), alpha);
        let nf = a.normal_force(mach, re(mach), alpha);
        assert!((nf.cn_alpha - st.cn_alpha).abs() < 1e-12 && (nf.cp - st.cp).abs() < 1e-12);
        for cg in [0.3, 0.55, 0.8] {
            let hand: f64 = st.components.iter().map(|(_, cna, x)| cna * (x - cg) * (x - cg)).sum();
            // the sum over components at their one CP each; a body's crossflow, carry-over and slender terms are summed at their own stations (C10), so the two
            // agree exactly only where the body has one term
            let tolerance = if alpha == 0.0 { 1e-9 } else { 6e-2 };
            assert!((nf.damping_sum(cg) - hand).abs() < tolerance * hand.max(1.0), "M {mach} cg {cg}: {} vs {hand}", nf.damping_sum(cg));
        }
    }
    // Damping about the CG is smallest when the lifting components cluster at the CG and grows with the lever arm.
    let nf = a.normal_force(0.3, re(0.3), 0.0);
    assert!(nf.damping_sum(nf.cp) < nf.damping_sum(nf.cp - 0.3));
}

#[test]
fn body_crossflow_damping_is_the_planform_third_moment() {
    // A uniform tube of length L and radius r about its own mid-point: sum A |x - cg|^3 = 2 r * 2 (L/2)^4 / 4 = r L^4 / 16.
    let (r, l) = (0.02, 0.5);
    let v = Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: l,
            fore_radius: r,
            aft_radius: r,
            kind: BodyKind::Tube,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        fin_sets: vec![],
        tube_fins: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    };
    let k = Aero::new(&v).crossflow_damping(0.5 * l, 0.3);
    // times the drag coefficient of the rotating strips: eta of a body of fineness 12.5 (0.71-0.72, Jorgensen NASA TR R-474 figure 4) times the 1.2 of the
    // subcritical low-Mach circular cylinder (figures 1 and 2)
    let cd = crate::aero::crossflow::rotation_crossflow_cd(l / (2.0 * r), 0.3);
    assert!((cd - 1.2 * 0.7155).abs() < 0.03, "{cd}");
    let sum = r * l.powi(4) / 16.0;
    assert!((k - cd * sum).abs() < 1e-3 * cd * sum, "{k}");
}

/// A bare tube of length `l` and radius `r` (planform `2 r l`, no potential lift): only the viscous crossflow lifts it.
fn bare_tube(r: f64, l: f64) -> Vehicle {
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: l,
            fore_radius: r,
            aft_radius: r,
            kind: BodyKind::Tube,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        fin_sets: vec![],
        tube_fins: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    }
}

#[test]
fn body_lift_is_jorgensens_viscous_crossflow_at_the_flight_condition() {
    // A tube of fineness 12.5, planform 2 r l = 4 l/(pi d) of the reference area: CN = eta Cd_n (A_plan/A_ref) sin^2(alpha), acting at mid-length.
    let (r, l) = (0.02, 0.5);
    let aero = Aero::new(&bare_tube(r, l));
    let plan_ratio = 2.0 * r * l / (PI * r * r);
    let eta = |mach_n: f64, mach: f64| crate::aero::crossflow::finite_cylinder_ratio(l / (2.0 * r), mach_n, mach);
    // Low speed, subcritical crossflow Reynolds number (Re_n 4.9e3 .. 4.7e4): Cd_n 1.2 and eta 0.7155 (figure 4), whatever the Reynolds number
    // inside the plateau.
    let a = 10f64.to_radians();
    let st = aero.stability(0.1, 7e6, a);
    // plus Hoerner's boundary-layer displacement lift of a body of this fineness: 0.00015 (l/d) per degree on the square of its diameter (C_Lb on b^2, `4/pi` of the reference area here)
    let displacement = 0.00015 * (l / (2.0 * r)) * (180.0 / PI) * (4.0 / PI) * (a.sin() / a);
    let hand = 1.2 * 0.7155 * plan_ratio * a.sin().powi(2) / a + displacement;
    assert!((st.cn_alpha - hand).abs() < 0.06 * hand, "{} vs {hand}", st.cn_alpha);
    assert!((st.cp - 0.5 * l).abs() < 1e-9, "the planform centroid of a tube is its mid-point: {}", st.cp);
    // The same body and angle at Mach 3: M_n 0.52 is above the compressible recovery (0.5), so Cd_n is the Mach-only curve of figure 1 (1.38 at M_n 0.5)
    // whatever the Reynolds number; the displacement lift has faded out above Mach 1.4.
    let fast = aero.stability(3.0, 3e7, a).cn_alpha;
    let mach_n = 3.0 * a.sin();
    let curve = eta(mach_n, 3.0) * crate::aero::crossflow::crossflow_drag(mach_n, 1.0) * plan_ratio * a.sin().powi(2) / a;
    assert!(mach_n > 0.51 && (fast - curve).abs() < 1e-3 * curve, "{fast} vs {curve}");
    assert!((aero.stability(3.0, 3e5, a).cn_alpha - fast).abs() < 1e-12);
    // At Mach 3 and 4 degrees (M_n 0.21) the crossflow Reynolds number decides: at 3e7 per metre (Re_n 8e4) it is subcritical and Cd_n 1.2; around 5e5
    // (1.8e8 per metre on this 0.04 m body) the drag crisis has cut Cd_n to a quarter.
    let a4 = 4f64.to_radians();
    let (sub, crisis) = (aero.stability(3.0, 3e7, a4).cn_alpha, aero.stability(3.0, 1.8e8, a4).cn_alpha);
    assert!(crisis < 0.3 * sub, "{crisis} vs {sub}");
    assert!((sub - 1.2 * eta(3.0 * a4.sin(), 3.0) * plan_ratio * a4.sin().powi(2) / a4).abs() < 0.03 * sub);
    // Broadside (alpha 90 deg, a tumbling stage) at Mach 2: eta is 1 and Cd_n 1.41; CN = Cd_n A_plan / A_ref.
    let cn = aero.stability(2.0, 1e7, std::f64::consts::FRAC_PI_2).cn_alpha * std::f64::consts::FRAC_PI_2;
    assert!((cn - 1.41 * plan_ratio).abs() < 1e-9, "{cn}");
    // No angle of attack, no viscous lift, whatever the Reynolds number; supersonically no displacement lift either: a tube has none left.
    assert!(aero.stability(2.0, 1e7, 0.0).cn_alpha.abs() < 1e-12);
}

#[test]
fn the_normal_force_of_a_body_is_continuous_in_alpha_and_reynolds_number() {
    let a = Aero::new(&alpha_like());
    for (mach, re) in [(0.3, 7e6), (0.8, 2e7), (2.0, 3e7), (3.0, 3e7)] {
        // CN(alpha) has no jumps over the whole range (a degree is 0.0175 rad): the largest step of CN stays within 6 % of the range's size
        let cn = |deg: f64| a.stability(mach, re, deg.to_radians()).cn_alpha * deg.to_radians();
        let steps: Vec<f64> = (1..=90).map(|d| cn(d as f64) - cn(d as f64 - 1.0)).collect();
        let total = cn(90.0);
        assert!(steps.iter().all(|s| s.abs() < 0.06 * total.abs()), "M {mach}: {steps:?}");
        // and in the Reynolds number across the drag crisis at a few degrees (the table is C1, the crisis is steep: a 1 % step must not jump CN by more than 8 %)
        let at = |re: f64| a.stability(mach, re, 5f64.to_radians()).cn_alpha;
        let mut re_n = 1e7;
        while re_n < 1e9 {
            let (c0, c1) = (at(re_n), at(re_n * 1.01));
            assert!((c1 - c0).abs() < 0.08 * c0.abs(), "M {mach} Re {re_n}: {c0} -> {c1}");
            re_n *= 1.01;
        }
    }
}

#[test]
fn fin_roll_forcing_follows_cant_and_damping_is_the_strip_sum() {
    let mut v = alpha_like();
    let a0 = Aero::new(&v);
    assert_eq!(a0.roll(0.3).forcing, 0.0, "no cant, no roll forcing");
    let f = v.fin_sets[0].clone();
    v.fin_sets[0].cant = 0.02;
    let a = Aero::new(&v);
    let r = a.roll(0.3);
    assert!(r.forcing > 0.0 && r.damping < 0.0);
    // 3 fins at 120 degrees: the crossflow lift multiplier is N/2 = 1.5, so each fin's face-on lift is the set's / 1.5.
    let set = a.stability(0.3, re(0.3), 0.0).components.iter().find(|c| c.0 == "Fins").unwrap().1;
    let (a_ref, one_fin_lift_times_n) = (std::f64::consts::FRAC_PI_4 * v.reference_diameter.powi(2), set / 1.5 * 3.0);
    // The arms are chord-weighted averages of r = R + y over the span, so they lie between R and R + span.
    let arm2 = -r.damping / (one_fin_lift_times_n * a_ref);
    let arm = r.forcing / (one_fin_lift_times_n * a_ref * 0.02);
    assert!((f.body_radius..f.body_radius + f.span).contains(&arm), "arm {arm}");
    assert!(arm2 >= arm * arm * 0.999 && arm2 <= (f.body_radius + f.span).powi(2), "arm2 {arm2} arm {arm}");
    // Doubling the cant doubles the forcing and leaves the damping alone.
    v.fin_sets[0].cant = 0.04;
    let r2 = Aero::new(&v).roll(0.3);
    assert!((r2.forcing / r.forcing - 2.0).abs() < 1e-9 && (r2.damping / r.damping - 1.0).abs() < 1e-9);
}

#[test]
fn axial_force_increment_matches_ap09_nodes_and_vanishes_broadside() {
    let ca0 = 0.35;
    assert!(axial_force_increment(0.8, 0.0, 1, ca0).abs() < 1e-15);
    assert!((axial_force_increment(0.8, 30f64.to_radians(), 1, ca0) - (-0.160)).abs() < 1e-12);
    assert!((axial_force_increment(2.0, 30f64.to_radians(), 1, ca0) - 0.150).abs() < 1e-12);
    assert!((axial_force_increment(2.0, 60f64.to_radians(), 1, ca0) - 0.200).abs() < 1e-12);
    assert!((ca0 + axial_force_increment(2.0, PI / 2.0, 1, ca0)).abs() < 1e-12);
    let h = 1e-6;
    assert!((axial_force_increment(2.0, h, 1, ca0) / h - 0.330).abs() < 1e-4);
}

#[test]
fn perfect_finish_reduces_low_speed_drag() {
    let v = typical();
    let rough = Aero::new(&v).drag(0.2, 2e6, None).total;
    let perfect = Aero::new(&v).perfect_finish(true).drag(0.2, 2e6, None).total;
    assert!(perfect <= rough);
}

/// Vehicles with different fin shapes/aspect ratios for the transonic continuity checks.
fn fin_variants() -> Vec<Vehicle> {
    let mut out = vec![alpha_like(), typical()];
    let mut elliptical = typical();
    elliptical.fin_sets[0].planform = FinPlanform::Elliptical;
    out.push(elliptical);
    let mut low_ar = typical();
    low_ar.fin_sets[0].span = 0.03;
    low_ar.fin_sets[0].root_chord = 0.14;
    low_ar.fin_sets[0].tip_chord = 0.1;
    out.push(low_ar);
    let mut high_ar = typical();
    high_ar.fin_sets[0].span = 0.15;
    high_ar.fin_sets[0].root_chord = 0.06;
    high_ar.fin_sets[0].tip_chord = 0.03;
    high_ar.fin_sets[0].sweep = 0.05;
    out.push(high_ar);
    out
}

#[test]
fn cna_and_cp_are_c1_continuous_through_transonic() {
    // Fin CNa is blended with a C1 Hermite cubic over Mach 0.9..1.2 and the CP and load share of the fin with a C2 smootherstep
    // over the same band, the lifting-surface table is interpolated monotonically (C1) in between its nodes: no corners may remain.
    for v in fin_variants() {
        let a = Aero::new(&v);
        let len = v.length();
        let step = 0.005;
        let n = ((3.0 - 0.5) / step) as usize;
        let samples: Vec<(f64, f64, f64)> = (0..=n)
            .map(|i| {
                let m = 0.5 + step * i as f64;
                let st = a.stability(m, re(m), 0.0);
                (m, st.cn_alpha, st.cp)
            })
            .collect();
        for w in samples.windows(3) {
            // First differences (jumps) and second differences (slope corners).
            assert!((w[1].1 - w[0].1).abs() < 0.06 * w[0].1.abs().max(1.0), "CNa jump {w:?}");
            assert!((w[1].2 - w[0].2).abs() < 8e-3 * len, "CP jump {w:?}");
            let d2n = w[2].1 - 2.0 * w[1].1 + w[0].1;
            let d2p = w[2].2 - 2.0 * w[1].2 + w[0].2;
            assert!(d2n.abs() < 1e-2 * w[1].1.abs().max(1.0), "CNa corner {w:?} d2 {d2n}");
            assert!(d2p.abs() < 2.5e-3 * len, "CP corner {w:?} d2 {d2p} (length {len})");
        }
    }
}

/// Regression: the transonic fin CNa is ONE Hermite cubic in Mach through 0.9..1.2 with the derivative at Mach 0.9 taken at 0.9 (AP09 section 2.3), so its fourth finite difference vanishes.
#[test]
fn transonic_fin_cna_is_a_single_quartic_with_the_slope_taken_at_mach_0_9() {
    for v in fin_variants() {
        let a = Aero::new(&v);
        let a_ref = v.reference_area();
        for fin in &a.fins {
            let step = 0.05;
            let f: Vec<f64> = (0..5).map(|i| fin.cna1(0.92 + step * f64::from(i), 0.0, a_ref)).collect();
            let fourth = f[4] - 4.0 * f[3] + 6.0 * f[2] - 4.0 * f[1] + f[0];
            assert!(fourth.abs() < 1e-9 * f[0].abs().max(1.0), "fourth difference {fourth} of {f:?}");
            // The slope leaving Mach 0.9 is the Diederich slope there, not the one at the Mach being evaluated.
            let h = 1e-5;
            let left = (fin.cna1(0.9, 0.0, a_ref) - fin.cna1(0.9 - h, 0.0, a_ref)) / h;
            let right = (fin.cna1(0.9 + h, 0.0, a_ref) - fin.cna1(0.9, 0.0, a_ref)) / h;
            assert!((left - right).abs() < 2e-3 * left.abs().max(1.0), "slope {left} vs {right}");
        }
    }
}

#[test]
fn supersonic_margin_shrinks_but_stays_positive() {
    // Supersonic fin lift (flat plate, 4/beta per unit planform area) falls below the subsonic value, so the CP moves forward and the margin shrinks but stays positive.
    let a = Aero::new(&typical());
    let cg = 0.42;
    let m03 = a.margin_cal(0.3, re(0.3), 0.0, cg);
    let m3 = a.margin_cal(3.0, re(3.0), 0.0, cg);
    assert!(m3 > 0.2 && m3 < m03, "margin M0.3 {m03} M3 {m3}");
    // At Mach 1.5 and alpha = 0 the fin CNa is the finite-span linear theory times the body-fin interference `K_W(B) + w K_B(W)` (`k_supersonic`): N/2 fins at `CL_alpha A / A_ref` each.
    let v = typical();
    let f = &v.fin_sets[0];
    let expect = 0.5 * 4.0 * f.fin_area() * a.fins[0].wing.table().cl_alpha(1.5).0 / v.reference_area() * a.fins[0].k_supersonic(1.5).0;
    let st = a.stability(1.5, re(1.5), 0.0);
    let fins = st.components.iter().find(|c| c.0 == "Fins").unwrap();
    assert!((fins.1 - expect).abs() / expect < 1e-9, "{} vs {expect}", fins.1);
}

/// Exact flat-plate `CN = Cp_windward - Cp_leeward` (per unit planform area) at `mach` and `alpha` (rad): oblique shock windward, Prandtl-Meyer expansion leeward.
fn exact_plate_cn(mach: f64, alpha: f64) -> f64 {
    use bowshock_gasdynamics::shock_expansion::{cp_from_ratio, mach_from_pm, prandtl_meyer};
    use bowshock_gasdynamics::taylor_maccoll::{oblique_deflection, oblique_post_shock};
    const GAMMA: f64 = 1.4; // the gas constant of bowshock_cfd::solver::gas, which the reference solvers use
                            // Weak-branch wave angle: first bracket of the deflection curve that crosses `alpha`, then bisection.
    let mu = (1.0 / mach).asin();
    let n = 20_000;
    let (mut lo, mut hi) = (mu, mu);
    for i in 1..=n {
        let b = mu + (PI / 2.0 - mu) * f64::from(i) / f64::from(n);
        if oblique_deflection(mach, b) > alpha {
            hi = b;
            break;
        }
        lo = b;
    }
    assert!(hi > lo, "plate at {alpha} rad is beyond the detachment angle at Mach {mach}");
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if oblique_deflection(mach, mid) < alpha {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let cp_windward = cp_from_ratio(oblique_post_shock(mach, 0.5 * (lo + hi)).1, mach);
    let m2 = mach_from_pm(prandtl_meyer(mach) + alpha);
    let p_ratio = ((1.0 + 0.5 * (GAMMA - 1.0) * mach * mach) / (1.0 + 0.5 * (GAMMA - 1.0) * m2 * m2)).powf(GAMMA / (GAMMA - 1.0));
    cp_windward - cp_from_ratio(p_ratio, mach)
}

/// A very high aspect ratio rectangular fin (AR 20, Mach 1.5): the Ackeret slope `4/beta` less the tip loss `1/(2 A beta)`, growing with alpha by the flat plate's third-order term.
/// Returns `(cna1 at alpha, cna1 at 0)` with the body-fin interference `(1 + tau)^2` divided out.
fn rectangular_fin_slopes(mach: f64, alpha: f64) -> (f64, f64) {
    let mut v = typical();
    let f = &mut v.fin_sets[0];
    (f.root_chord, f.tip_chord, f.sweep, f.span) = (0.05, 0.05, 0.0, 0.5);
    let area = f.fin_area();
    let a_ref = v.reference_area();
    let aero = Aero::new(&v);
    let k = aero.fins[0].k_supersonic(mach).0;
    let per_area = |a: f64| aero.fins[0].cna1(mach, a, a_ref) * a_ref / area / k;
    (per_area(alpha), per_area(0.0))
}

/// Supersonic fin lift at angle of attack against the exact shock-expansion flat plate: `1 + (K3/K1) alpha^2` must follow the exact `CN(alpha)/alpha` over its 2-D value.
/// Tolerances are the size of the neglected Busemann fourth-order terms: <=1e-4 at 0.1 deg, 5e-4 at 2 deg, 0.5 % at 5 deg, 3.5 % at 10 deg.
#[test]
fn supersonic_fin_slope_matches_flat_plate_shock_expansion() {
    for mach in [2.0, 3.0, 4.9] {
        let beta = (mach * mach - 1.0f64).sqrt();
        let (_, linear) = rectangular_fin_slopes(mach, 0.0);
        let ackeret = 4.0 / beta * (1.0 - 1.0 / (2.0 * 20.0 * beta));
        assert!((linear / ackeret - 1.0).abs() < 0.015, "Mach {mach}: linear slope {linear} vs Ackeret {ackeret}");
        for (deg, tol) in [(0.1, 1e-4), (2.0, 5e-4), (5.0, 5e-3), (10.0, 0.035)] {
            let alpha = deg * PI / 180.0;
            let exact = exact_plate_cn(mach, alpha) / alpha / (4.0 / beta);
            let (at_alpha, at_zero) = rectangular_fin_slopes(mach, alpha);
            assert!((at_alpha / at_zero / exact - 1.0).abs() < tol, "Mach {mach}, {deg} deg: fin {} exact {exact}", at_alpha / at_zero);
        }
    }
}

/// `K3` of Barrowman's eq. 3-7 against the exact Prandtl-Meyer pressure of a surface turned by `+-eta` (odd part `K1 eta + K3 eta^3`); the `-12 M^2` term changes it by 2.06 at Mach 1.5,
/// so a `K3` without it (Niskanen's eq. 3.44) fails.
#[test]
fn supersonic_fin_k3_matches_exact_series() {
    use bowshock_gasdynamics::shock_expansion::{cp_from_ratio, mach_from_pm, prandtl_meyer};
    let isentropic_cp = |mach: f64, eta: f64| {
        let m2 = mach_from_pm(prandtl_meyer(mach) - eta); // eta > 0 compresses (Mach falls), eta < 0 expands
        let p_ratio = ((1.0 + 0.2 * mach * mach) / (1.0 + 0.2 * m2 * m2)).powf(3.5);
        cp_from_ratio(p_ratio, mach)
    };
    for mach in [1.5, 2.0, 3.0] {
        let (k1, k3) = supersonic_k(mach);
        let eta = 0.02;
        let odd = 0.5 * (isentropic_cp(mach, eta) - isentropic_cp(mach, -eta));
        let k3_exact = (odd - k1 * eta) / eta.powi(3);
        assert!((k3 - k3_exact).abs() < 0.05 * k3.max(1.0), "Mach {mach}: K3 {k3} exact {k3_exact}");
    }
}

/// The supersonic branch meets the transonic quartic with value and slope at Mach 1.2, where the Busemann angle-of-attack term also starts
/// and reaches its full size smoothly at Mach 1.7.
#[test]
fn fin_cna_is_c1_at_the_joins_at_angle_of_attack() {
    let v = typical();
    let a_ref = v.reference_area();
    let aero = Aero::new(&v);
    let fin = &aero.fins[0];
    for m in [0.9, 1.2, 1.7] {
        for alpha in [0.0, 5.0 * PI / 180.0, 15.0 * PI / 180.0] {
            let h = 1e-5;
            let left = (fin.cna1(m, alpha, a_ref) - fin.cna1(m - h, alpha, a_ref)) / h;
            let right = (fin.cna1(m + h, alpha, a_ref) - fin.cna1(m, alpha, a_ref)) / h;
            assert!((left - right).abs() < 2e-3 * left.abs().max(1.0), "Mach {m} alpha {alpha}: slope {left} vs {right}");
        }
    }
}
