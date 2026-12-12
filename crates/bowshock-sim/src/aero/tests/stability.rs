//! Component sums, nose and transition lift, stability and fin lift.

use super::*;

#[test]
fn component_drags_sum_to_the_total() {
    let a = Aero::new(&alpha_like());
    for mach in [0.3, 1.2] {
        let re = mach * 340.0 / 1.5e-5;
        let total = a.drag(mach, re, None).total;
        let comps = a.components(mach, re, None, 0.0);
        assert_eq!(comps.len(), 4);
        let sum: f64 = comps.iter().map(|c| c.drag.total).sum();
        assert!((sum - total).abs() <= 1e-12 * total, "{sum} vs {total} at M{mach}");
        let cn: f64 = comps.iter().map(|c| c.cn_alpha).sum();
        assert!((cn - a.stability(mach, re, 0.0).cn_alpha).abs() < 1e-12);
        assert!(comps[3].cp.is_nan() && comps[3].cn_alpha == 0.0, "a lug has no lift");
    }
}

#[test]
fn a_drag_override_replaces_the_component() {
    let mut v = alpha_like();
    let (mach, re) = (0.3, 0.3 * 340.0 / 1.5e-5);
    let before = Aero::new(&v);
    let old = before.drag(mach, re, None);
    v.labels.fin_sets = vec![Label { cd_override: Some(0.2), ..Label::default() }];
    let after = Aero::new(&v);
    let fins = &after.components(mach, re, None, 0.0)[2];
    assert_eq!((fins.drag.fins, fins.drag.total, fins.drag.friction), (0.2, 0.2, 0.0));
    let new = after.drag(mach, re, None);
    assert!((new.total - (old.total + 0.2 - old.fins)).abs() < 1e-12);
    assert!(after.has_cd_override() && !before.has_cd_override());
}

#[test]
fn nose_cna_is_two_and_cp_matches_barrowman() {
    for (shape, cp_frac, tol) in [(NoseShape::Conical, 2.0 / 3.0, 1e-3), (NoseShape::TangentOgive, 0.466, 0.02)] {
        let r = 0.03;
        let v = Vehicle {
            reference_diameter: 2.0 * r,
            body: vec![BodySegment {
                station: 0.0,
                length: 0.18,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(shape),
                tip_radius: 0.0,
                roughness: 0.0,
                aft_bore_radius: 0.0,
            }],
            tube_fins: vec![],
            fin_sets: vec![],
            protuberances: vec![],
            stages: vec![],
            labels: Labels::default(),
        };
        let st = Aero::new(&v).stability(0.3, re(0.3), 0.0);
        assert!((st.cn_alpha - 2.0).abs() < 1e-9);
        assert!((st.cp / 0.18 - cp_frac).abs() < tol, "{shape:?} {}", st.cp / 0.18);
    }
}

/// A blunted cone keeps the slender-body nose lift subsonically; supersonically the tip sphere carries none (Newtonian), so the lift drops by the sphere's share and the CP moves aft
/// (NASA TM X-653's 14 degree cone blunted to half its radius).
#[test]
fn a_blunt_tip_loses_its_share_of_the_nose_lift_supersonically() {
    let r = 0.03;
    let nose = |tip_radius: f64| Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: 0.12,
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(NoseShape::Conical),
            tip_radius,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        tube_fins: vec![],
        fin_sets: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    };
    let blunt = Aero::new(&nose(0.5 * r));
    let (sub, sup) = (blunt.stability(0.5, re(0.5), 0.0), blunt.stability(3.0, re(3.0), 0.0));
    assert!((sub.cn_alpha - 2.0).abs() < 1e-9, "{}", sub.cn_alpha);
    // the yawing cone's lift of the sharp cone under the tip, less the share of the base the sphere covers ahead of its tangent point (about 0.24)
    let seg = &nose(0.5 * r).body[0];
    let bn = seg.blunt_nose().unwrap();
    let share = (seg.radius_at(bn.x_t - bn.apex()) / r).powi(2);
    let cone = crate::aero::nose::cone_cna(3.0, (r / bn.sharp_length).atan());
    assert!((0.2..0.26).contains(&share), "{share}");
    assert!((sup.cn_alpha - cone * (1.0 - share)).abs() < 1e-6, "{} vs {}", sup.cn_alpha, cone * (1.0 - share));
    assert!(sup.cp > sub.cp);
}

/// A conical nose keeps the slender-body 2 subsonically; supersonically it lifts as the yawing cone that the carry-over behind it is built on (NACA Rep. 1328
/// Fig. 4: 1.82-1.86 for a 10 degree cone at Mach 3), not the slender-body value.
#[test]
fn a_cone_nose_lifts_as_the_yawing_cone_supersonically() {
    let r = 0.03;
    let v = Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: r / 10f64.to_radians().tan(),
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(NoseShape::Conical),
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        tube_fins: vec![],
        fin_sets: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    };
    let a = Aero::new(&v);
    assert!((a.stability(0.5, re(0.5), 0.0).cn_alpha - 2.0).abs() < 1e-9);
    let sup = a.stability(3.0, re(3.0), 0.0).cn_alpha;
    assert!((1.82..=1.88).contains(&sup), "{sup}");
}

#[test]
fn transition_cp_matches_barrowman_formula() {
    // Frustum with R_f/R_a = 0.5: x_cp = L/3 (1 + (1 - 0.5)/(1 - 0.25)) from the fore face.
    let v = Vehicle {
        reference_diameter: 0.06,
        body: vec![BodySegment {
            station: 0.0,
            length: 0.1,
            fore_radius: 0.015,
            aft_radius: 0.03,
            kind: BodyKind::Transition,
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        }],
        tube_fins: vec![],
        fin_sets: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    };
    let st = Aero::new(&v).stability(0.3, re(0.3), 0.0);
    let expect = 0.1 / 3.0 * (1.0 + 0.5 / 0.75);
    assert!((st.cp - expect).abs() < 1e-4, "{} vs {expect}", st.cp);
    assert!((st.cn_alpha - 2.0 * (1.0 - 0.25)).abs() < 1e-9);
}

#[test]
fn stock_rocket_is_stable_with_cp_behind_cg() {
    let a = Aero::new(&alpha_like());
    let st = a.stability(0.1, re(0.1), 0.0);
    let margin = (st.cp - 0.21) / 0.0186;
    assert!((1.0..3.5).contains(&margin), "margin {margin} cp {}", st.cp);
    assert!(st.cn_alpha > 2.0 && st.cn_alpha < 60.0, "{}", st.cn_alpha);
    let st15 = a.stability(0.1, re(0.1), 15f64.to_radians());
    assert!(st15.cn_alpha > st.cn_alpha);
}

#[test]
fn drag_levels_and_transonic_peak() {
    let a = Aero::new(&typical());
    let nu = 1.46e-5;
    let d = a.drag(0.3, 0.3 * 340.0 / nu, None);
    assert!((0.3..0.7).contains(&d.total), "{d:?}");
    assert!((d.friction + d.pressure + d.base + d.fins + d.protuberances - d.total).abs() < 1e-12);
    let cd = |m: f64| a.drag(m, m * 340.0 / nu, None).total;
    let peak_m = (50..=300).max_by(|&i, &j| cd(i as f64 / 100.0).total_cmp(&cd(j as f64 / 100.0))).unwrap() as f64 / 100.0;
    assert!((0.95..1.25).contains(&peak_m), "peak at {peak_m}");
    assert!(cd(peak_m) > cd(0.3) * 1.3 && cd(peak_m) > cd(2.5), "peak {} sub {} sup {}", cd(peak_m), cd(0.3), cd(2.5));
    // Motor exhaust lowers the base drag (half the power-off value below Mach 0.9, Moore & Hymer eq. 15).
    let mut v = alpha_like();
    v.stages.push(StageMass {
        dry: MassProps { mass: 0.05, cg: 0.2, i_long: 0.0, i_rot: 0.0 },
        fore_station: 0.0,
        aft_station: 0.33,
        motor: Some(StageMotor {
            curve: ThrustCurve {
                points: vec![(0.0, 5.0), (1.0, 5.0)],
                propellant_mass: 0.01,
                total_mass: 0.02,
                length: 0.07,
                diameter: 0.018,
                nozzle_diameter: None,
            },
            mount_aft_station: 0.33,
            ignition: Timing::LAUNCH,
            ejection_delay: None,
            tilt_lockout: None,
            lateral_r2: 0.0,
            cluster: Vec::new(),
        }),
        separation: Timing::BURNOUT,
    });
    let a2 = Aero::new(&v);
    assert!(a2.drag(0.3, 1e6, Some(a2.matched_exhaust(101_325.0))).base < a2.drag(0.3, 1e6, None).base);
}

#[test]
fn fin_set_lift_compares_with_barrowman() {
    // Barrowman: CNa = 4N (s/d)^2 / (1 + sqrt(1 + (2 lm/(Cr+Ct))^2)) * K_fb, incompressible (with Rep. 1307's `K_fb = K_W(B) + K_B(W)`).
    let v = alpha_like();
    let f = &v.fin_sets[0];
    let d = v.reference_diameter;
    let lm = (f.span * f.span + (f.sweep + 0.5 * (f.tip_chord - f.root_chord)).powi(2)).sqrt();
    let n = 3.0;
    // the fin factor of NACA Rep. 1307 at subsonic speeds: `K_W(B)` plus the carry-over `K_B(W)` of slender-body theory over the cylinder
    let aero = Aero::new(&v);
    let (k_wb, k_bw) = crate::aero::fin_lift::wing_in_body(f.body_radius / (f.span + f.body_radius));
    let kfb = k_wb + k_bw * aero.fins[0].cylinder;
    let expect = 4.0 * n * (f.span / d).powi(2) / (1.0 + (1.0 + (2.0 * lm / (f.root_chord + f.tip_chord)).powi(2)).sqrt()) * kfb;
    let st = aero.stability(0.0, re(0.0), 0.0);
    let fins = st.components.iter().find(|c| c.0 == "Fins").unwrap();
    assert!((fins.1 - expect).abs() / expect < 1e-9, "{} vs {expect}", fins.1);
}

fn fin_cna(v: &Vehicle, mach: f64) -> Vec<f64> {
    Aero::new(v).stability(mach, re(mach), 0.0).components.iter().filter(|c| c.0.starts_with("Fin")).map(|c| c.1).collect()
}

#[test]
fn fin_lift_follows_sin_squared_of_roll() {
    // Niskanen 2009 §3.2.2: each fin's CNa is scaled by sin^2(theta - phi); theta = 0 (crossflow along +Y).
    let deg = PI / 180.0;
    assert!(roll_factor(&[0.0], 1).abs() < 1e-15);
    assert!((roll_factor(&[90.0 * deg], 1) - 1.0).abs() < 1e-12);
    assert!((roll_factor(&[150.0 * deg], 1) - 0.25).abs() < 1e-12);
    assert!((roll_factor(&[90.0 * deg, 270.0 * deg], 2) - 2.0).abs() < 1e-12);
    assert!(roll_factor(&[], 2).abs() < 1e-12);
    // 3+ evenly spaced fins: N/2 at any roll.
    for n in 3..=8 {
        assert!((roll_factor(&[], n) - f64::from(n) / 2.0).abs() < 1e-12);
        let turned: Vec<f64> = (0..n).map(|i| 0.3 + 2.0 * PI * f64::from(i) / f64::from(n)).collect();
        assert!((roll_factor(&turned, n) - f64::from(n) / 2.0).abs() < 1e-12);
    }
    // On the vehicle: one fin of the 3-fin set's slope is CNa(set)/1.5; 2 fins across the flow give twice that.
    let mut v = alpha_like();
    let three = fin_cna(&v, 0.3)[0];
    v.fin_sets[0].count = 2;
    v.fin_sets[0].angles = vec![0.0, PI];
    assert!(fin_cna(&v, 0.3).first().is_none_or(|c| c.abs() < 1e-12));
    v.fin_sets[0].angles = vec![PI / 2.0, 1.5 * PI];
    for m in [0.3, 1.2, 2.0] {
        v.fin_sets[0].count = 3;
        v.fin_sets[0].angles = Vec::new();
        let base = fin_cna(&v, m)[0] / 1.5;
        v.fin_sets[0].count = 2;
        v.fin_sets[0].angles = vec![PI / 2.0, 1.5 * PI];
        assert!((fin_cna(&v, m)[0] - 2.0 * base).abs() < 1e-12 * base.abs().max(1.0));
    }
    assert!((fin_cna(&v, 0.3)[0] - three / 1.5 * 2.0).abs() < 1e-12);
}

#[test]
fn many_fins_lose_lift_to_fin_fin_interference() {
    // Niskanen 2009 §3.2.2 table: 5..8 fins 0.948 / 0.913 / 0.854 / 0.81, then 0.75.
    assert_eq!([1, 2, 3, 4, 5, 6, 7, 8, 9, 12].map(fin_fin_factor), [1.0, 1.0, 1.0, 1.0, 0.948, 0.913, 0.854, 0.81, 0.75, 0.75]);
    let mut v = alpha_like();
    let one = fin_cna(&v, 0.5)[0] / 1.5;
    v.fin_sets[0].count = 6;
    assert!((fin_cna(&v, 0.5)[0] - 3.0 * 0.913 * one).abs() < 1e-12);
    // Two overlapping 4-fin sets on one body act as 8 fins; on different bodies (or apart) they do not interfere.
    v.fin_sets[0].count = 4;
    let mut second = v.fin_sets[0].clone();
    second.angles = (0..4).map(|i| PI / 4.0 + PI / 2.0 * f64::from(i)).collect();
    v.fin_sets.push(second);
    let both = fin_cna(&v, 0.5);
    assert!(both.iter().all(|c| (c - 2.0 * 0.81 * one).abs() < 1e-12), "{both:?}");
    v.fin_sets[1].parent = 7;
    assert!(fin_cna(&v, 0.5).iter().all(|c| (c - 2.0 * one).abs() < 1e-12));
    v.fin_sets[1].parent = 0;
    v.fin_sets[1].station -= v.fin_sets[1].root_chord;
    assert!(fin_cna(&v, 0.5).iter().all(|c| (c - 2.0 * one).abs() < 1e-12));
    // A pod set spread over 3 pods with 2 fins each counts 2 fins per body, not 6.
    let mut v = alpha_like();
    v.fin_sets[0].count = 6;
    v.fin_sets[0].bodies = 3;
    v.fin_sets[0].angles = vec![PI / 2.0, 1.5 * PI, PI / 2.0, 1.5 * PI, PI / 2.0, 1.5 * PI];
    assert!((fin_cna(&v, 0.5)[0] - 6.0 * one).abs() < 1e-12);
}
