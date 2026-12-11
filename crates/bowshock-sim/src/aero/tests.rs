use super::fin::{round_edge_cd, NACA_NOSE_RADIUS};
use super::fin_lift::supersonic_k;
use super::tables::{fleeman_base_cd, roughness_correction, skin_cf, stagnation_cd};
use super::*;
use crate::vehicle::*;
use std::f64::consts::PI;

/// Reynolds number per metre of sea-level air (340 m/s, 1.5e-5 m^2/s) at `mach`: the flow the normal-force tests fly in.
fn re(mach: f64) -> f64 {
    mach * 340.0 / 1.5e-5
}

pub(super) fn re_for_tests(mach: f64) -> f64 {
    re(mach)
}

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

/// Estes Alpha III-like: 18.7 mm body, 0.3 m long (nose 0.1 m), 3 trapezoidal fins.
fn alpha_like() -> Vehicle {
    let r = 0.0093;
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![
            BodySegment {
                station: 0.0,
                length: 0.07,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(NoseShape::TangentOgive),
                tip_radius: 0.0,
                roughness: 20e-6,
                aft_bore_radius: 0.0,
            },
            BodySegment {
                station: 0.07,
                length: 0.26,
                fore_radius: r,
                aft_radius: r,
                kind: BodyKind::Tube,
                tip_radius: 0.0,
                roughness: 20e-6,
                aft_bore_radius: 0.0,
            },
        ],
        tube_fins: vec![],
        fin_sets: vec![FinSet {
            count: 3,
            station: 0.26,
            body_radius: r,
            root_chord: 0.07,
            tip_chord: 0.03,
            span: 0.045,
            sweep: 0.03,
            thickness: 0.0016,
            cross_section: FinCrossSection::Rounded,
            cant: 0.0,
            roughness: 20e-6,
            planform: FinPlanform::Trapezoidal,
            angles: Vec::new(),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
        }],
        protuberances: vec![Protuberance::LaunchLug { station: 0.15, length: 0.02, outer_diameter: 0.005, inner_diameter: 0.004 }],
        stages: vec![],
        labels: Labels::default(),
    }
}

fn nose_only(shape: NoseShape, r: f64, fineness: f64) -> Vehicle {
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![BodySegment {
            station: 0.0,
            length: 2.0 * r * fineness,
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
    }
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

/// A blunted cone keeps the slender-body nose lift subsonically; supersonically its tip sphere carries none (Newtonian), so the nose lifts the
/// share of the base the sphere covers less, and its centre of pressure moves aft. NASA TM X-653's 14 degree cone blunted to half its radius
/// (training registry) is the measurement this follows.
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
    let cone = super::nose::cone_cna((r / bn.sharp_length).atan());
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

/// 3:1 ogive, 10 cal body, four trapezoidal fins on a 50 mm airframe.
pub(super) fn typical() -> Vehicle {
    let r = 0.025;
    let mut v = alpha_like();
    v.reference_diameter = 2.0 * r;
    v.body = vec![
        BodySegment {
            station: 0.0,
            length: 0.15,
            fore_radius: 0.0,
            aft_radius: r,
            kind: BodyKind::Nose(NoseShape::TangentOgive),
            tip_radius: 0.0,
            roughness: 10e-6,
            aft_bore_radius: 0.0,
        },
        BodySegment {
            station: 0.15,
            length: 0.5,
            fore_radius: r,
            aft_radius: r,
            kind: BodyKind::Tube,
            tip_radius: 0.0,
            roughness: 10e-6,
            aft_bore_radius: 0.0,
        },
    ];
    v.fin_sets = vec![FinSet {
        count: 4,
        station: 0.55,
        body_radius: r,
        root_chord: 0.1,
        tip_chord: 0.05,
        span: 0.06,
        sweep: 0.04,
        thickness: 0.002,
        cross_section: FinCrossSection::Rounded,
        cant: 0.0,
        roughness: 10e-6,
        planform: FinPlanform::Trapezoidal,
        angles: Vec::new(),
        parent: 0,
        bodies: 1,
        mid_chord_cos: None,
        root_extent: None,
    }];
    v.protuberances = vec![];
    v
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
    let (k_wb, k_bw) = super::fin_lift::wing_in_body(f.body_radius / (f.span + f.body_radius));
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

// ---- Hand-computed checks of the closed-form formulas ----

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
    // Cone: the exact Taylor-Maccoll surface pressure on the base area (Cp of the 9.46 degree cone: 0.0955 at Mach 2, 0.1191 at
    // 1.4, Sims 1964 / NACA Rep. 1135); the TR R-100 Fig. 12(a) cone is 0.100 at Mach 2 (wind tunnel and flight include
    // viscous displacement) and 0.114 at Mach 1.
    let cone = nose_only(NoseShape::Conical, 0.03, 3.0);
    assert!((press(&cone, 2.0) - 0.0955).abs() < 5e-4, "{}", press(&cone, 2.0));
    assert!((press(&cone, 1.4) - 0.1191).abs() < 5e-4, "{}", press(&cone, 1.4));
    assert!((press(&cone, 1.0) - 0.114).abs() < 0.02, "{}", press(&cone, 1.0));
    // Fineness-3 tangent ogive: second-order shock expansion (Syvertson and Dennis); TR R-100 Fig. 12(a) has the nearest shape,
    // the K = 1 parabola, at 0.107 to 0.111 between Mach 1.4 and 2: the ogive now exceeds the cone of the same length (before,
    // the two were the same number).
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
    let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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
    let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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

/// A fin with steeply bevelled edges (a 1/4 in fin with 1/8 in wedges, Kinsel A-601's, has 45 degrees) is outside the linear theory, which charges `2/f` times `tau^2 / beta` and has no
/// bound; the pressure on a wedge face is at most the stagnation pressure behind a normal shock, and the suction on the aft face at most the vacuum's. The wave drag of the steep
/// section stays under that bound (a plate across the stream with a vacuum behind it) and well under the linear theory's.
#[test]
fn a_steeply_bevelled_fin_is_not_charged_the_linear_theorys_wave_drag() {
    let nu = 1.46e-5;
    let fins_cd = |f: f64, m: f64| {
        let mut v = typical();
        v.fin_sets[0].cross_section = FinCrossSection::Hexagonal(f);
        Aero::new(&v).drag(m, m * 340.0 / nu, None).fins
    };
    let v = typical();
    let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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
fn fin_drag_of(cross: FinCrossSection, eps: f64, m: f64, perfect: bool) -> (f64, super::FinCalc, f64) {
    let mut v = typical();
    v.fin_sets[0].cross_section = cross;
    v.fin_sets[0].roughness = eps;
    let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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
    let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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

/// NACA Report 1238 (Love 1955; registry `love-naca-rep1238-triangular-wings`): a triangular wing with its leading edge behind the Mach cone carries a smooth fraction of the exact
/// wedge wave drag of its section, two thirds at the sonic leading edge (60 degrees of sweep at Mach 2), not the whole of it from the mid-chord sonic Mach number. A fin whose trailing edge is
/// swept as far as its leading edge (a parallelogram) keeps the transonic ramp, and an unswept one all of it.
#[test]
fn a_swept_fin_behind_the_mach_cone_carries_a_fraction_of_the_wedge_plateau() {
    use bowshock_gasdynamics::fin_wave::{exact_wedge_wave_drag, transonic_ramp};
    let m = 2.0;
    let fraction = |root: f64, tip: f64, span: f64, sweep: f64| {
        let mut v = typical();
        let mac = 2.0 / 3.0 * (root + tip - root * tip / (root + tip));
        let f = &mut v.fin_sets[0];
        (f.cross_section, f.root_chord, f.tip_chord, f.span, f.sweep, f.thickness) = (FinCrossSection::DoubleWedge, root, tip, span, sweep, 0.04 * mac);
        let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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
            let calc = super::drag::fin_calc(&v.fin_sets[0], String::new());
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
    let cd = super::crossflow::rotation_crossflow_cd(l / (2.0 * r), 0.3);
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
    let eta = |mach_n: f64, mach: f64| super::crossflow::finite_cylinder_ratio(l / (2.0 * r), mach_n, mach);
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
    let curve = eta(mach_n, 3.0) * super::crossflow::crossflow_drag(mach_n, 1.0) * plan_ratio * a.sin().powi(2) / a;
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
fn axial_drag_multiplier_shape() {
    assert!((axial_drag_multiplier(0.0) - 1.0).abs() < 1e-12);
    assert!((axial_drag_multiplier(17f64.to_radians()) - 1.3).abs() < 1e-9);
    assert!(axial_drag_multiplier(PI / 2.0).abs() < 1e-9);
    let a = 17f64.to_radians();
    assert!((axial_drag_multiplier(a - 1e-9) - axial_drag_multiplier(a + 1e-9)).abs() < 1e-6);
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
    // Fin CNa is blended with a quartic over Mach 0.9..1.05 and the CP and the load share of the fin with a C2 smootherstep over
    // the same band, the lifting-surface table is interpolated monotonically (C1) in between its nodes: no corners may remain.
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

/// Regression (results comparison report under `docs/`): the transonic fin CNa is ONE quartic in Mach through
/// 0.9..1.05 with the derivative at Mach 0.9 taken at 0.9, as Niskanen (2009, section 3.2.2) describes.
/// A quartic has a vanishing fifth finite difference.
#[test]
fn transonic_fin_cna_is_a_single_quartic_with_the_slope_taken_at_mach_0_9() {
    for v in fin_variants() {
        let a = Aero::new(&v);
        let a_ref = v.reference_area();
        for fin in &a.fins {
            let step = 0.02;
            let f: Vec<f64> = (0..6).map(|i| fin.cna1(0.91 + step * f64::from(i), 0.0, a_ref)).collect();
            let fifth = f[5] - 5.0 * f[4] + 10.0 * f[3] - 10.0 * f[2] + 5.0 * f[1] - f[0];
            assert!(fifth.abs() < 1e-9 * f[0].abs().max(1.0), "fifth difference {fifth} of {f:?}");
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
    // Supersonic fin lift (flat plate, 4/beta per unit planform area) falls below the subsonic value, so
    // the CP moves forward and the margin shrinks, but stays positive. (This used to assert `m3 < 0.7 m03` and
    // a fin slope of 2/beta; both encoded the half-size slope of Niskanen's single-surface `K1`, see
    // `supersonic_fin_slope_matches_flat_plate_shock_expansion`.)
    let a = Aero::new(&typical());
    let cg = 0.42;
    let m03 = a.margin_cal(0.3, re(0.3), 0.0, cg);
    let m3 = a.margin_cal(3.0, re(3.0), 0.0, cg);
    assert!(m3 > 0.2 && m3 < m03, "margin M0.3 {m03} M3 {m3}");
    // At Mach 1.5 and alpha = 0 the fin CNa is the finite-span linear theory of the planform times the body-fin
    // interference `K_W(B) + w K_B(W)` (`k_supersonic`; `w` the fade of the body carry-over with `beta (r + s)/c_r`):
    // N/2 fins at `CL_alpha A / A_ref` each.
    let v = typical();
    let f = &v.fin_sets[0];
    let expect = 0.5 * 4.0 * f.fin_area() * a.fins[0].wing.table().cl_alpha(1.5).0 / v.reference_area() * a.fins[0].k_supersonic(1.5).0;
    let st = a.stability(1.5, re(1.5), 0.0);
    let fins = st.components.iter().find(|c| c.0 == "Fins").unwrap();
    assert!((fins.1 - expect).abs() / expect < 1e-9, "{} vs {expect}", fins.1);
}

/// Exact flat-plate normal-force coefficient `CN = Cp_windward - Cp_leeward` (plate-normal, per unit planform area) at
/// Mach `mach` and incidence `alpha` (rad): oblique shock on the windward side, Prandtl-Meyer expansion on the leeward
/// side (the classical relations; `bowshock_gasdynamics` supplies the oblique-shock relations and `nu(M)`).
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

/// A very high aspect ratio rectangular fin (AR 20, `A beta` above 20 at Mach 1.5): its supersonic slope at zero angle of attack
/// is the Ackeret two-dimensional `4/beta` less the tip loss `1/(2 A beta)` of linear theory, per unit planform area of the pair,
/// and the growth with the angle of attack the third-order term of the flat plate. Returns `(cna1 at alpha, cna1 at 0)` with
/// the body-fin interference `(1 + tau)^2` divided out, as `CL/alpha` per unit planform area.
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

/// Supersonic fin lift at angle of attack against the exact shock-expansion flat plate: the ratio of the slope at `alpha` to
/// the linear slope is `1 + (K3/K1) alpha^2` and must follow the exact plate's `CN(alpha)/alpha` over its two-dimensional value.
/// Tolerances are the size of the neglected fourth-order terms of the Busemann series (`K1`, `K3` only; the bow-shock `K*` term
/// is not used), measured against the exact solution: <=1e-4 at 0.1 deg, 5e-4 at 2 deg, 0.5 % at 5 deg and 3.5 % at 10 deg. The
/// linear slope itself is Ackeret's `4/beta (1 - 1/(2 A beta))` of the rectangular wing (`wing_theory` tests).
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

/// `K3` of Barrowman's eq. 3-7 against the exact isentropic Prandtl-Meyer pressure of a surface turned by `+-eta` (the odd
/// part of `Cp(eta)` is `K1 eta + K3 eta^3 + O(eta^5)`). The `-12 M^2` term of the coefficient changes it by 2.06 at Mach
/// 1.5 and 0.17 at Mach 2, far beyond the tolerance, so a `K3` without it (Niskanen's eq. 3.44) fails.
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

/// The supersonic branch meets the transonic quartic with value and slope at Mach 1.05, the Busemann angle-of-attack term starts
/// at Mach 1.2 and reaches its full size smoothly at Mach 1.7, also at angle of attack.
#[test]
fn fin_cna_is_c1_at_the_joins_at_angle_of_attack() {
    let v = typical();
    let a_ref = v.reference_area();
    let aero = Aero::new(&v);
    let fin = &aero.fins[0];
    for m in [0.9, 1.05, 1.2, 1.7] {
        for alpha in [0.0, 5.0 * PI / 180.0, 15.0 * PI / 180.0] {
            let h = 1e-5;
            let left = (fin.cna1(m, alpha, a_ref) - fin.cna1(m - h, alpha, a_ref)) / h;
            let right = (fin.cna1(m + h, alpha, a_ref) - fin.cna1(m, alpha, a_ref)) / h;
            assert!((left - right).abs() < 2e-3 * left.abs().max(1.0), "Mach {m} alpha {alpha}: slope {left} vs {right}");
        }
    }
}

// ---- spherically blunted nose tips (own estimate: area-weighted modified-Newtonian cap) ----

/// A blunted nose alone: built `2 r fineness` long, base radius `r`, tip sphere of radius `tip`.
fn blunt_nose_only(shape: NoseShape, r: f64, fineness: f64, tip: f64) -> Vehicle {
    let mut v = nose_only(shape, r, fineness);
    v.body[0].tip_radius = tip;
    v
}

/// The cap's drag above Mach 1 is `Cp_max / 2` with `Cp_max` the Rayleigh pitot value (Anderson eq. 3.16-3.18): the values
/// tabulated in `local://ras-methods.md` section 2.1 (`Cp_max`: M 1.5 1.5322, 2 1.6573, 3 1.7557, 4 1.7918, 5 1.8088, 25 1.8381).
#[test]
fn the_cap_drag_is_half_the_rayleigh_pitot_pressure_coefficient() {
    let hemisphere = tables::hemisphere_table();
    for (m, cp) in [(1.5, 1.5322), (2.0, 1.6573), (3.0, 1.7557), (4.0, 1.7918), (5.0, 1.8088), (25.0, 1.8381)] {
        assert!((tables::cp_max(m) - cp).abs() < 5e-5, "Cp_max({m}) = {}", tables::cp_max(m));
        assert!((tables::cap_cd(m, &hemisphere) - cp / 2.0).abs() < 2.5e-5, "M {m}: {}", tables::cap_cd(m, &hemisphere));
    }
    // below Mach 1 it is the build-up's own hemispherical nose; the two meet at Mach 1 over the last 0.05 step
    for m in [0.1, 0.5, 0.9] {
        assert_eq!(tables::cap_cd(m, &hemisphere), hemisphere.at(m));
    }
    let at_one = tables::cap_cd(1.0, &hemisphere);
    assert!((tables::cap_cd(1.0 - 1e-9, &hemisphere) - at_one).abs() < 1e-6, "continuous at Mach 1");
    assert!((tables::cap_cd(0.95, &hemisphere) - hemisphere.at(0.95)).abs() < 1e-12);
    assert!((at_one - tables::cp_max(1.0) / 2.0).abs() < 1e-12);
}

/// `CD = CD_sharp (1 - k^2) + CD_cap k^2`: tends to the cap's drag as the tip radius reaches the base radius, and is the sharp
/// drag without a tip.
#[test]
fn the_blunt_nose_drag_tends_to_the_cap_drag_as_the_tip_fills_the_base() {
    let hemisphere = tables::hemisphere_table();
    for m in [2.0, 3.0, 5.0] {
        let cap = tables::cap_cd(m, &hemisphere);
        let sharp = 0.07;
        assert_eq!(tables::blunt_nose_cd(sharp, cap, 0.0), sharp);
        assert_eq!(tables::blunt_nose_cd(sharp, cap, 1.0), cap);
        let gap = |k: f64| (tables::blunt_nose_cd(sharp, cap, k) - cap).abs();
        assert!(gap(0.9) > gap(0.99) && gap(0.99) > gap(0.999) && gap(0.999) < 3e-3 * (cap - sharp).abs());
    }
}

/// A cone with the largest tip sphere (0.9 of the base radius) has the pressure drag the area weighting gives, on the pressure
/// table of the sharp cone the sphere sits on.
#[test]
fn a_blunted_cone_has_the_area_weighted_pressure_drag() {
    let (r, fineness, tip) = (0.03, 3.0, 0.9 * 0.03);
    let blunt = blunt_nose_only(NoseShape::Conical, r, fineness, tip);
    let b = blunt.body[0].blunt_nose().expect("a cone takes a tip sphere");
    // the sharp cone the sphere sits on is longer than the nose as built
    assert!(b.sharp_length > blunt.body[0].length && (b.length() - blunt.body[0].length).abs() < 1e-12);
    let sharp = nose_only(NoseShape::Conical, r, b.sharp_length / (2.0 * r));
    let nu = 1.46e-5;
    let pressure = |v: &Vehicle, m: f64| Aero::new(v).drag(m, m * 340.0 / nu, None).pressure;
    let hemisphere = tables::hemisphere_table();
    let k2 = (tip / r) * (tip / r);
    for m in [0.5, 1.5, 2.0, 3.0, 5.0] {
        let expected = pressure(&sharp, m) * (1.0 - k2) + tables::cap_cd(m, &hemisphere) * k2;
        assert!((pressure(&blunt, m) - expected).abs() < 1e-9, "M {m}: {} vs {expected}", pressure(&blunt, m));
    }
    // a blunt tip raises the supersonic pressure drag of a slender nose
    assert!(pressure(&blunt, 3.0) > pressure(&nose_only(NoseShape::Conical, r, fineness), 3.0));
}

/// A tip radius of nothing is the sharp nose, and the smallest one the Inspector offers (`1e-4` of the base radius, the floor of
/// `blunt_nose::tip_range`; a Von Karman tip has no tangent sphere much below that) is continuous with it (profile, drag, CP).
#[test]
fn a_vanishing_tip_radius_is_the_sharp_nose() {
    let (r, fineness) = (0.03, 3.0);
    let nu = 1.46e-5;
    for shape in [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Parabolic] {
        let sharp = nose_only(shape, r, fineness);
        let tiny = blunt_nose_only(shape, r, fineness, 1.0e-4 * r);
        assert!(sharp.body[0].blunt_nose().is_none() && tiny.body[0].blunt_nose().is_some(), "{shape:?}");
        for i in 0..=20 {
            let x = sharp.body[0].length * f64::from(i) / 20.0;
            assert!((sharp.body[0].radius_at(x) - tiny.body[0].radius_at(x)).abs() < 5e-4 * r, "{shape:?} {x}");
        }
        for m in [0.3, 1.5, 3.0] {
            let (a, b) = (Aero::new(&sharp).drag(m, m * 340.0 / nu, None), Aero::new(&tiny).drag(m, m * 340.0 / nu, None));
            assert!((a.total - b.total).abs() < 1e-3 * a.total, "{shape:?} M{m}: {} vs {}", a.total, b.total);
        }
        let (sc, tc) = (Aero::new(&sharp).stability(0.3, re(0.3), 0.0), Aero::new(&tiny).stability(0.3, re(0.3), 0.0));
        assert!((sc.cp - tc.cp).abs() < 1e-3 * sc.cp, "{shape:?}");
    }
}

/// Skin friction and the nose's centre of pressure use the blunted profile. A blunted nose of the same built length is a
/// frustum-and-cap on a longer, slimmer cone: fatter than the sharp cone over most of its length, so it wets more area and holds
/// more volume, which puts its centre of pressure (`x_cp = L - V / A_base`) nearer the tip.
#[test]
fn the_blunted_profile_drives_the_wetted_area_and_the_nose_cp() {
    let (r, fineness) = (0.03, 3.0);
    let sharp = nose_only(NoseShape::Conical, r, fineness);
    let blunt = blunt_nose_only(NoseShape::Conical, r, fineness, 0.5 * r);
    let (a, b) = (Aero::new(&sharp), Aero::new(&blunt));
    let friction = |x: &Aero| x.drag(0.3, 0.3 * 340.0 / 1.46e-5, None).friction;
    assert!(friction(&b) > friction(&a), "the blunted outline wets more area: {} vs {}", friction(&b), friction(&a));
    // CNa is still 2 (A_aft - A_fore)/A_ref
    let (sa, sb) = (a.stability(0.3, re(0.3), 0.0), b.stability(0.3, re(0.3), 0.0));
    assert!((sb.cn_alpha - 2.0).abs() < 1e-9);
    assert!(sb.cp < sa.cp, "more volume: the CP moves towards the tip ({} vs {})", sb.cp, sa.cp);
}

/// The exhaust covers the nozzle's exit, not the motor case: the exit is estimated from the thrust and kept within 0.5-0.8 of the case diameter (the motor files carry no nozzle).
/// With the motor burning the base drag is half the power-off value below Mach 0.9 (Moore & Hymer's no-engine-data rule), and from Mach 1.2 the jet's own base pressure
/// (Moore & Hymer's modified Brazzel model) on the annulus around the exit.
#[test]
fn the_exhaust_covers_the_nozzle_exit_not_the_motor_case() {
    let curve = |thrust: f64, diameter: f64| ThrustCurve {
        points: vec![(0.0, thrust), (2.0, thrust)],
        propellant_mass: 0.01,
        total_mass: 0.02,
        length: 0.07,
        diameter,
        nozzle_diameter: None,
    };
    assert_eq!(curve(0.0, 0.018).nozzle_exit_diameter(), 0.0, "no thrust, no exit");
    assert_eq!(curve(5.0, 0.0).nozzle_exit_diameter(), 0.0, "no case, no exit");
    assert!((curve(5.0, 0.018).nozzle_exit_diameter() - 0.5 * 0.018).abs() < 1e-12, "a weak motor: the lower limit");
    assert!((curve(5000.0, 0.018).nozzle_exit_diameter() - 0.8 * 0.018).abs() < 1e-12, "a strong one: the upper limit");
    // between the limits the exit is the one matched to sea level: A = F / (gamma M^2 p)
    let f = 1000.0;
    let d = curve(f, 0.075).nozzle_exit_diameter();
    let area = f / (1.4 * NOZZLE_EXIT_MACH * NOZZLE_EXIT_MACH * 101_325.0);
    assert!((0.25 * PI * d * d - area).abs() < 1e-12 * area.max(1.0), "{d}");
    assert!((0.5 * 0.075..0.8 * 0.075).contains(&d));

    let mut v = alpha_like();
    v.stages.push(StageMass {
        dry: MassProps { mass: 0.05, cg: 0.2, i_long: 0.0, i_rot: 0.0 },
        fore_station: 0.0,
        aft_station: 0.33,
        motor: Some(StageMotor {
            curve: curve(5.0, 0.018),
            mount_aft_station: 0.33,
            ignition: Timing::LAUNCH,
            ejection_delay: None,
            tilt_lockout: None,
            lateral_r2: 0.0,
        }),
        separation: Timing::BURNOUT,
    });
    let a = Aero::new(&v);
    let burning = Some(a.matched_exhaust(101_325.0));
    let (on, off) = (a.drag(0.3, 1e6, burning).base, a.drag(0.3, 1e6, None).base);
    assert!((on / off - 0.5).abs() < 1e-12, "half the power-off base drag below Mach 0.9: {}", on / off);
    // a booster-strength jet (thrust coefficient 12) at Mach 2 raises the base pressure above ambient: base thrust, a negative drag; a feeble one (coefficient 0.6, the minimum-pressure
    // regime) leaves the annulus at lower pressure than the power-off base
    let (p, q) = (26_000.0, 0.7 * 26_000.0 * 4.0);
    let (on, off) = (a.drag(2.0, 2e6, Some(Exhaust { thrust: 12.0 * q * a.a_ref, pressure: p })).base, a.drag(2.0, 2e6, None).base);
    assert!(on < 0.0 && off > 0.0, "supersonic base with the jet: {on} against {off} without");
    assert!(a.drag(2.0, 2e6, Some(Exhaust { thrust: 0.6 * q * a.a_ref, pressure: p })).base > off, "a weak jet aspirates the base");
    // the two regimes meet through a smooth blend: no jump across Mach 0.9-1.2
    let mut last = a.drag(0.85, 1e6, burning).base;
    for i in 0..=45 {
        let m = 0.85 + 0.01 * i as f64;
        let b = a.drag(m, 1e6, burning).base;
        assert!((b - last).abs() < 0.08, "jump at Mach {m}: {last} -> {b}");
        last = b;
    }
    // no motor, no exhaust area: the exhaust changes nothing
    let plain = Aero::new(&alpha_like());
    assert_eq!(plain.drag(2.0, 2e6, burning), plain.drag(2.0, 2e6, None));
}

/// A rail button is the cylinder of Gaudet & Winter (RAE TM Aero 1538) standing on a wall under a turbulent boundary layer: their fig. 18 at Mach 1.4 from a tenth of the layer to
/// twice its thickness, the infinite cylinder far above it, and less drag the deeper the button stands in the layer.
#[test]
fn a_rail_button_has_the_measured_drag_of_a_cylinder_in_a_turbulent_layer() {
    use super::drag::button_drag;
    use super::tables::SkinMach;
    let cd = |mach: f64, re_per_m: f64, station: f64, height: f64, diameter: f64| {
        button_drag(mach, re_per_m, station, height, diameter, SkinMach::new(mach, false).turbulent(), 1.0) / (height * diameter)
    };
    // fig. 18: 12.7 mm cylinders at 3.33e6 per metre (Re_d 4.23e4) in a layer of 137 mm, which the build-up's layer has 12.4 m from the tip
    let (re_per_m, d) = (3.33e6_f64, 0.0127);
    let station = (0.137 * re_per_m.powf(0.2) / 0.37_f64).powf(1.25);
    for (lengths, measured) in [(1.0, 0.230), (1.5, 0.343), (2.0, 0.440), (4.0, 0.739), (6.0, 0.897), (10.0, 1.092), (20.0, 1.276)] {
        let model = cd(1.4, re_per_m, station, lengths * d, d);
        assert!((model - measured).abs() < 0.07, "{lengths} diameters long: {model} against {measured}");
    }
    // far above the layer: the infinite cylinder, 0.94 and 0.88 + 0.08 log10(Re_d) at Mach 2 and 2.8 (fig. 20)
    for (mach, g) in [(2.0, 0.94), (2.8, 0.88)] {
        let tall = cd(mach, re_per_m, station, 100.0, d);
        assert!((tall - (g + 0.08 * (re_per_m * d).log10())).abs() < 0.01, "Mach {mach}: {tall}");
    }
    // a 4 in rocket at 250 m/s near the aft button (a layer of 15 mm, a button of 8.7 mm): between a third and the whole of the button that is as tall as the layer, and
    // more the taller it is, at every Mach number
    let (station, re_per_m, d): (f64, f64, f64) = (1.2, 1.3e7, 0.0095);
    let del = 0.37 * station / (re_per_m * station).powf(0.2);
    for mach in [0.1, 0.3, 0.6, 0.9, 1.2, 2.0, 3.0, 5.0] {
        let (deep, half, layer, tall) = (
            cd(mach, re_per_m, station, 0.2 * del, d),
            cd(mach, re_per_m, station, 0.58 * del, d),
            cd(mach, re_per_m, station, del, d),
            cd(mach, re_per_m, station, 3.0 * del, d),
        );
        assert!(deep > 0.0 && deep < half && half < layer && layer < tall, "Mach {mach}: {deep} {half} {layer} {tall}");
        assert!((0.33..1.0).contains(&(half / layer)), "Mach {mach}: {half} of {layer}");
    }
    // the transonic rise of the cylinder (Welsh's flight test in fig. 20): half as much again at Mach 0.94 as at Mach 0.6
    let rise = cd(0.94, re_per_m, station, 3.0 * del, d) / cd(0.6, re_per_m, station, 3.0 * del, d);
    assert!((1.3..1.7).contains(&rise), "{rise}");
    // still air: finite
    assert!(button_drag(0.0, 0.0, station, 0.0087, d, 1.0, 1.0) > 0.0);
}

#[test]
fn every_nose_table_is_finite_smooth_and_positive() {
    let nu = 1.46e-5;
    for shape in [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Parabolic, NoseShape::Elliptical] {
        for f in [0.8, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 7.0, 10.0, 15.0] {
            let v = nose_only(shape, 0.03, f);
            let a = Aero::new(&v);
            let mut last: Option<f64> = None;
            for i in 0..=1000 {
                let m = 0.01 * f64::from(i);
                let cd = a.drag(m.max(0.05), m.max(0.05) * 340.0 / nu, None).pressure;
                assert!(cd.is_finite() && cd >= -1e-9, "{shape:?} f {f} Mach {m}: {cd}");
                // a nose of fineness f can take up to a few tenths of Cd per unit Mach in the drag rise; no step of 0.01 Mach
                // may be a jump
                if let Some(l) = last {
                    assert!((cd - l).abs() < 0.03 + 0.1 * cd, "{shape:?} f {f}: {l} -> {cd} at Mach {m}");
                }
                last = Some(cd);
            }
        }
    }
}

/// The factors with `theta` at the named entries of [`calibration::FACTORS`].
fn factors(named: &[(&str, f64)]) -> calibration::Factors {
    let mut theta = [0.0; calibration::FACTORS.len()];
    for (name, v) in named {
        theta[calibration::FACTORS.iter().position(|f| f.name == *name).expect("factor name")] = *v;
    }
    calibration::Factors::new(&theta).expect("length")
}

#[test]
fn calibration_factors_scale_their_own_terms_only() {
    let v = alpha_like();
    let plain = Aero::new(&v).physics_only();
    let (mach, re) = (0.3, 0.3 * 340.0 / 1.5e-5);
    let d0 = plain.drag(mach, re, None);
    let cal = Aero::new(&v).with_factors(factors(&[("kf", 0.1), ("kb_sub", -0.2), ("kw_sub", 0.3)]));
    let d1 = cal.drag(mach, re, None);
    assert!((d1.friction - 1.1 * d0.friction).abs() < 1e-12 * d0.friction);
    assert!((d1.base - 0.8 * d0.base).abs() < 1e-12 * d0.base);
    assert!((d1.fins - 1.3 * d0.fins).abs() < 1e-12 * d0.fins);
    assert_eq!((d1.pressure, d1.protuberances), (d0.pressure, d0.protuberances));
    // the components still add up to the total, and a CFD-free model is the build-up
    let sum: f64 = cal.components(mach, re, None, 0.0).iter().map(|c| c.drag.total).sum();
    assert!((sum - d1.total).abs() <= 1e-12 * d1.total);
    // lift: the body slope, the fin slope and the two centres of pressure move by what the factors say
    let s0 = plain.stability(mach, re, 0.0);
    let s1 = Aero::new(&v).with_factors(factors(&[("knb", 0.1), ("knf_sub", -0.05), ("dcpn", 0.2), ("dcpf_sub", 0.1)])).stability(mach, re, 0.0);
    let find = |s: &Stability, name: &str| s.components.iter().find(|c| c.0 == name).unwrap().clone();
    let (body0, fin0) = (find(&s0, "Nose cone"), find(&s0, "Fins"));
    let (body1, fin1) = (find(&s1, "Nose cone"), find(&s1, "Fins"));
    assert!((body1.1 - 1.1 * body0.1).abs() < 1e-12 && (fin1.1 - 0.95 * fin0.1).abs() < 1e-12);
    assert!((body1.2 - body0.2 - 0.2 * 2.0 * 0.0093).abs() < 1e-12, "body CP shift of 0.2 cal");
    let mac = {
        let f = &v.fin_sets[0];
        let (c0, c1) = (f.root_chord, f.tip_chord);
        2.0 / 3.0 * (c0 + c1 - c0 * c1 / (c0 + c1))
    };
    assert!((fin1.2 - fin0.2 - 0.1 * mac).abs() < 1e-3 * mac, "fin CP shift of a tenth of the chord");
}

#[test]
fn physics_only_stays_available_and_a_factor_fades_out_above_its_bands() {
    let v = alpha_like();
    let re = |m: f64| m * 340.0 / 1.5e-5;
    // the shipped calibration decides the default; physics_only() is always the plain build-up
    let plain = Aero::new(&v).physics_only();
    assert!(plain.factors().is_none());
    let shifted = Aero::new(&v).with_factors(factors(&[("kf", 0.2)]));
    assert!(shifted.factors().is_some());
    assert!(shifted.drag(1.0, re(1.0), None).friction > plain.drag(1.0, re(1.0), None).friction);
    // above Mach 5 no factor acts (band 6 has none): the physics alone
    let (a, b) = (shifted.drag(6.0, re(6.0), None), plain.drag(6.0, re(6.0), None));
    assert!((a.total - b.total).abs() < 1e-12 * b.total);
    // zero factors are no factors
    assert!(Aero::new(&v).with_factors(calibration::Factors::zero()).factors().is_none());
    // a CFD table is not calibrated: the factors only touch the build-up
    assert_eq!(Aero::new(&v).calibrated().factors().is_some(), !calibration::Calibration::shipped().factors_in_use().is_zero());
}

/// Where the characteristics solution of the afterbody does not apply, a converging frustum has Stoney's afterbody pressure drag (TR R-100 eq. 1, first term) from Mach 1.2: the Arcas
/// boat-tail (2.25 -> 1.47 in over 1.81 in, 12.2 degrees) at Mach 2 is `(0.001 theta + 0.00071 theta^2)/M (1 - (r_b/R)^4)` on the maximum section, Niskanen's rule below
/// Mach 0.8, and the two meet through a smootherstep.
#[test]
fn a_boat_tail_without_the_shock_expansion_table_has_stoneys_afterbody_pressure_drag() {
    use super::drag::boat_tail_cd;
    let (area_max, ratio, theta, a_ref): (f64, f64, f64, f64) = (1.0, 1.47 / 2.25, ((2.25 - 1.47) / 2.0 / 1.81f64).atan().to_degrees(), 1.0);
    let stoney = |m: f64| (0.001 * theta + 0.00071 * theta * theta) / m * (1.0 - ratio.powi(4)) * area_max / a_ref;
    let cd = |m: f64, niskanen: f64| boat_tail_cd(m, area_max, ratio, theta, niskanen, 1.0, None, a_ref);
    assert!((cd(2.0, 0.02) - stoney(2.0)).abs() < 1e-12);
    assert!((cd(2.0, 0.02) - 0.0480).abs() < 0.001, "{}", stoney(2.0));
    assert_eq!(cd(0.7, 0.02), 0.02);
    assert!((cd(1.0, 0.02) - 0.5 * (0.02 + stoney(1.0))).abs() < 1e-12);
    // the exponent 3 above Mach 3.5
    assert!((cd(4.0, 0.0) - (0.001 * theta + 0.00071 * theta * theta) / 4.0 * (1.0 - ratio.powi(3))).abs() < 1e-12);
}

/// The afterbody by the method of characteristics: a conical boat-tail has the same drag however it is cut into frusta (the wall is the same), lies between nothing and the
/// plane Prandtl-Meyer pressure held over the whole annulus (the axisymmetric flow recovers towards the free stream), and the method does not run below Mach 1.15.
#[test]
fn the_characteristics_afterbody_is_cut_independent_and_bounded_by_plane_expansion() {
    use super::nose::afterbody_pressure_cd;
    let (r0, r1, len) = (1.0, 0.6, 2.4);
    let mid = 0.5 * (r0 + r1);
    for m in [1.3, 2.0, 3.0] {
        let whole: f64 = afterbody_pressure_cd(&[(r0, r1, len)], m).unwrap().iter().sum();
        let split: f64 = afterbody_pressure_cd(&[(r0, mid, 0.5 * len), (mid, r1, 0.5 * len)], m).unwrap().iter().sum();
        assert!((whole - split).abs() < 1e-3 * whole, "Mach {m}: {whole} whole, {split} in two");
        // first order: Prandtl-Meyer expansion through the cone angle from the free stream, held
        let pm = |mach: f64| {
            let g = 1.4f64;
            ((g + 1.0) / (g - 1.0)).sqrt() * ((g - 1.0) / (g + 1.0) * (mach * mach - 1.0)).sqrt().atan() - (mach * mach - 1.0).sqrt().atan()
        };
        let theta = ((r0 - r1) / len).atan();
        let (mut lo, mut hi) = (m, 20.0);
        for _ in 0..100 {
            let x = 0.5 * (lo + hi);
            if pm(x) < pm(m) + theta {
                lo = x
            } else {
                hi = x
            }
        }
        let p2 = ((1.0 + 0.2 * m * m) / (1.0 + 0.2 * lo * lo)).powf(3.5);
        let first_order = -2.0 * (p2 - 1.0) / (1.4 * m * m) * (1.0 - r1 * r1);
        assert!(whole > 0.0 && whole < first_order, "Mach {m}: {whole} against first order {first_order}");
    }
    assert!(afterbody_pressure_cd(&[(r0, r1, len)], 1.1).is_none());
}

/// A cone-cylinder-flare body of revolution (calibres of 0.05 m), the flare ending the body, closed or with an open aft end of bore radius `bore`.
fn flared_body(bore: f64) -> Vehicle {
    let seg = |station: f64, length: f64, fore: f64, aft: f64, kind, bore: f64| BodySegment {
        station,
        length,
        fore_radius: fore,
        aft_radius: aft,
        kind,
        tip_radius: 0.0,
        roughness: 20e-6,
        aft_bore_radius: bore,
    };
    Vehicle {
        reference_diameter: 0.05,
        body: vec![
            seg(0.0, 0.15, 0.0, 0.025, BodyKind::Nose(NoseShape::Conical), 0.0),
            seg(0.15, 0.6, 0.025, 0.025, BodyKind::Tube, 0.0),
            seg(0.75, 0.06, 0.025, 0.04, BodyKind::Transition, bore),
        ],
        fin_sets: vec![],
        tube_fins: vec![],
        protuberances: vec![],
        stages: vec![],
        labels: Labels::default(),
    }
}

/// The open aft end of a flare skirt splits the base into the rim and the floor of the hollow, which sees Hart's 0.8 of the rim's suction: the
/// base drag falls with the hollow's share of the base, everything else (lift, CP, friction, pressure drag) is the closed body's.
#[test]
fn an_open_skirt_takes_less_base_drag_and_changes_nothing_else() {
    let (closed, open) = (Aero::new(&flared_body(0.0)), Aero::new(&flared_body(0.038)));
    let hollow = (0.038f64 / 0.04).powi(2);
    for mach in [0.3, 0.9, 1.4, 2.5] {
        let (c, o) = (closed.drag(mach, re(mach), None), open.drag(mach, re(mach), None));
        assert!(c.base > 0.0);
        let want = 1.0 - (1.0 - super::base::HOLLOW_SUCTION) * hollow;
        assert!((o.base / c.base - want).abs() < 1e-9, "M {mach}: {} vs {want}", o.base / c.base);
        assert_eq!((o.friction, o.pressure, o.fins), (c.friction, c.pressure, c.fins));
        let (sc, so) = (closed.stability(mach, re(mach), 0.0), open.stability(mach, re(mach), 0.0));
        assert_eq!((sc.cn_alpha, sc.cp), (so.cn_alpha, so.cp));
    }
    // a bore as wide as the base is a base entirely at the hollow's suction; a bore of zero is the closed body
    let wide = Aero::new(&flared_body(0.04)).drag(0.3, re(0.3), None).base / closed.drag(0.3, re(0.3), None).base;
    assert!((wide - super::base::HOLLOW_SUCTION).abs() < 1e-9);
}

/// A hollow only counts where nothing follows it: an open end on a segment with another behind it is not a base.
#[test]
fn the_hollow_of_a_part_that_something_follows_is_not_a_base() {
    let mut v = flared_body(0.0);
    v.body[2].aft_bore_radius = 0.038;
    v.body.push(BodySegment {
        station: 0.81,
        length: 0.1,
        fore_radius: 0.04,
        aft_radius: 0.04,
        kind: BodyKind::Tube,
        tip_radius: 0.0,
        roughness: 20e-6,
        aft_bore_radius: 0.0,
    });
    let mut closed = v.clone();
    closed.body[2].aft_bore_radius = 0.0;
    assert_eq!(Aero::new(&v).drag(0.5, re(0.5), None), Aero::new(&closed).drag(0.5, re(0.5), None));
}

/// A body of a nose and a tube with the afterbody `profile` (`(length, aft radius)` pieces from radius `r`) and `tube` metres of tube behind it.
fn afterbody_rocket(r: f64, profile: &[(f64, f64)], tube: f64) -> Vehicle {
    let mut v = alpha_like();
    v.fin_sets.clear();
    v.reference_diameter = 2.0 * r;
    let seg = |station: f64, length: f64, fore: f64, aft: f64, kind: BodyKind| BodySegment {
        station,
        length,
        fore_radius: fore,
        aft_radius: aft,
        kind,
        tip_radius: 0.0,
        roughness: 20e-6,
        aft_bore_radius: 0.0,
    };
    v.body = vec![seg(0.0, 0.4, 0.0, r, BodyKind::Nose(NoseShape::TangentOgive)), seg(0.4, 0.6, r, r, BodyKind::Tube)];
    let (mut station, mut radius) = (1.0, r);
    for &(length, aft) in profile {
        v.body.push(seg(station, length, radius, aft, BodyKind::Transition));
        station += length;
        radius = aft;
    }
    if tube >= 0.0 {
        v.body.push(seg(station, tube, radius, radius, BodyKind::Tube));
    }
    v
}

#[test]
fn boat_tail_and_base_drag_do_not_depend_on_how_the_afterbody_is_cut() {
    // C2: one frustum R 0.05 -> 0.03 over 0.1 m (11.3 degrees), cut in two and in six, with and without a zero-length tube behind it
    let r = 0.05;
    let whole = [(0.1, 0.03)];
    let two = [(0.05, 0.04), (0.05, 0.03)];
    let six: Vec<(f64, f64)> = (1..=6).map(|k| (0.1 / 6.0, 0.05 - 0.02 * f64::from(k) / 6.0)).collect();
    for mach in [0.5, 1.5, 4.0] {
        let cd = |p: &[(f64, f64)], tube: f64| {
            let v = afterbody_rocket(r, p, tube);
            Aero::new(&v).drag(mach, re(mach), None)
        };
        let reference = cd(&whole, -1.0);
        for other in [cd(&two, -1.0), cd(&six, -1.0), cd(&whole, 0.0)] {
            assert!((other.total - reference.total).abs() < 1e-9, "Mach {mach}: {} vs {}", other.total, reference.total);
            assert!((other.pressure - reference.pressure).abs() < 1e-9 && (other.base - reference.base).abs() < 1e-9, "Mach {mach}");
        }
        // the frusta's component rows still add up to the whole
        let comps = Aero::new(&afterbody_rocket(r, &six, -1.0)).components(mach, re(mach), None, 0.0);
        let sum: f64 = comps.iter().map(|c| c.drag.pressure).sum();
        assert!((sum - reference.pressure).abs() < 1e-9, "{sum}");
    }
    // a millimetre of tube behind the boat-tail does not undo its effect; a long tube is a cylindrical base of its own
    let base = |tube: f64| Aero::new(&afterbody_rocket(r, &whole, tube)).drag(1.5, re(1.5), None).base;
    assert!((base(0.001) / base(-1.0) - 1.0).abs() < 0.03, "{} vs {}", base(0.001), base(-1.0));
    assert!(base(1.0) > 1.5 * base(-1.0), "{} vs {}", base(1.0), base(-1.0));
}

#[test]
fn an_elliptical_head_has_hoerners_subsonic_forebody_drag_and_rises_to_stoney_at_mach_1_2() {
    // C5: the power law fitted to Stoney's ellipsoid (first datum Mach 1.2) gave a hemisphere 0.24 at Mach 0.5. Hoerner (Fluid-Dynamic Drag, p. 3-12, Fig. 20):
    // hemisphere 0.01, round head one diameter long -0.05 (held at 0 here), flat face 0.8-0.85
    let at = |f: f64, m: f64| tables::pressure_table(Some(NoseShape::Elliptical), f, 0.0).at(m);
    for m in [0.0, 0.3, 0.5, 0.8] {
        assert!((at(0.5, m) - 0.01).abs() < 1e-9, "hemisphere, Mach {m}: {}", at(0.5, m));
        assert_eq!(at(1.0, m), 0.0);
        assert_eq!(at(3.0, m), 0.0);
    }
    assert!((at(0.0, 0.3) - 0.85).abs() < 1e-9, "a flat face: {}", at(0.0, 0.3));
    assert!(at(0.25, 0.3) > 0.01 && at(0.25, 0.3) < 0.85);
    // from Mach 0.8 a straight line to the datum of Mach 1.2 (scaled to the fineness), which is unchanged
    let (a, b) = (at(0.5, 0.8), at(0.5, 1.2));
    assert!((b - 0.602).abs() < 0.01, "{b}");
    assert!((at(0.5, 1.0) - 0.5 * (a + b)).abs() < 1e-9);
    // a hemisphere-nosed body (nose base area = reference area) has 0.01 of nose pressure drag in the subsonic flight
    let mut v = alpha_like();
    v.body[0].kind = BodyKind::Nose(NoseShape::Elliptical);
    v.body[0].length = 0.5 * 2.0 * 0.0093;
    let nose = |m: f64| Aero::new(&v).drag(m, re(m), None).pressure;
    assert!((nose(0.5) - 0.01).abs() < 1e-6, "{}", nose(0.5));
    // the cap of a blunted tip is not a whole head on a cylinder: it keeps its own law
    assert!(tables::hemisphere_table().at(0.5) > 0.2);
}

#[test]
fn the_jet_effect_fades_with_the_thrust_and_the_exit_comes_from_the_aftmost_motor() {
    // C8.2: any thrust above zero halved the base drag below Mach 0.9, so a tail-off at 1 % of the thrust halved it as much as the burn
    let curve = |thrust: f64, diameter: f64| ThrustCurve {
        points: vec![(0.0, thrust), (2.0, thrust)],
        propellant_mass: 0.01,
        total_mass: 0.02,
        length: 0.07,
        diameter,
        nozzle_diameter: None,
    };
    let stage = |thrust: f64, diameter: f64, aft: f64| StageMass {
        dry: MassProps { mass: 0.05, cg: 0.2, i_long: 0.0, i_rot: 0.0 },
        fore_station: 0.0,
        aft_station: aft,
        motor: Some(StageMotor {
            curve: curve(thrust, diameter),
            mount_aft_station: aft,
            ignition: Timing::LAUNCH,
            ejection_delay: None,
            tilt_lockout: None,
            lateral_r2: 0.0,
        }),
        separation: Timing::BURNOUT,
    };
    let mut v = alpha_like();
    v.stages.push(stage(5.0, 0.018, 0.33));
    let a = Aero::new(&v);
    let off = a.drag(0.3, 1e6, None).base;
    let at = |thrust: f64| a.drag(0.3, 1e6, Some(Exhaust { thrust, pressure: 101_325.0 })).base / off;
    assert!((at(5.0) - 0.5).abs() < 1e-12);
    assert!(at(0.0) == 1.0 && at(0.05) > 0.9 && at(0.05) < at(0.0), "a 1 % tail-off is almost power-off: {}", at(0.05));
    let mut last = at(0.0);
    for k in 1..=100 {
        let r = at(0.05 * f64::from(k));
        assert!(r <= last + 1e-12 && last - r < 0.2, "monotone and gradual: {last} -> {r}");
        last = r;
    }
    // C8.1: a booster (aft end at the base) and a sustainer inside the body whose motor has a bigger exit: the booster's exit sets the jet
    let mut stack = alpha_like();
    stack.stages.push(stage(5.0, 0.018, 0.33));
    stack.stages.push(stage(5000.0, 0.018, 0.2));
    let booster = Aero::new(&{
        let mut b = alpha_like();
        b.stages.push(stage(5.0, 0.018, 0.33));
        b
    });
    let stacked = Aero::new(&stack);
    assert_eq!(stacked.motor_exit_area, booster.motor_exit_area);
    assert_eq!(stacked.exit_offset, booster.exit_offset);
}

#[test]
fn the_fin_helpers_see_the_core_body_and_not_the_pods_ahead_of_it() {
    // C9: `Vehicle::body` has every pod copy ahead of the core's segments, closed by a zero-size tube. A core fin over a boat-tail kept the full carry-over of a
    // pod tube beside it, and its afterbody length stopped at the pod's end
    let r = 0.05;
    let mut plain = afterbody_rocket(r, &[(0.1, 0.03)], 0.2);
    plain.fin_sets = alpha_like().fin_sets;
    plain.fin_sets[0].station = 0.95;
    plain.fin_sets[0].root_chord = 0.1;
    plain.fin_sets[0].body_radius = r;
    let mut podded = plain.clone();
    let seg = |station: f64, length: f64, radius: f64, kind: BodyKind| BodySegment {
        station,
        length,
        fore_radius: radius,
        aft_radius: radius,
        kind,
        tip_radius: 0.0,
        roughness: 0.0,
        aft_bore_radius: 0.0,
    };
    // a pod tube beside the core's boat-tail (stations 0.9 to 1.2) and its separator
    podded.body.splice(0..0, [seg(0.9, 0.3, 0.04, BodyKind::Tube), seg(1.2, 0.0, 0.0, BodyKind::Tube)]);
    let (a, b) = (Aero::new(&plain), Aero::new(&podded));
    assert!(a.fins[0].cylinder < 1.0 && a.fins[0].afterbody > 0.0, "the fin stands over the boat-tail: {} {}", a.fins[0].cylinder, a.fins[0].afterbody);
    assert_eq!(a.fins[0].cylinder, b.fins[0].cylinder);
    assert_eq!(a.fins[0].afterbody, b.fins[0].afterbody);
    // the nose fineness of the calibration features is the core's, not a short pod nose's
    let mut with_nose = podded.clone();
    with_nose.body.splice(0..0, [seg(0.0, 0.05, 0.0, BodyKind::Tube)]);
    with_nose.body[0] = BodySegment {
        station: 0.0,
        length: 0.05,
        fore_radius: 0.0,
        aft_radius: 0.04,
        kind: BodyKind::Nose(NoseShape::Conical),
        tip_radius: 0.0,
        roughness: 0.0,
        aft_bore_radius: 0.0,
    };
    with_nose.body.insert(1, seg(0.05, 0.0, 0.0, BodyKind::Tube));
    assert_eq!(calibration::features(&plain, 1.5, 0.0)[1], calibration::features(&with_nose, 1.5, 0.0)[1]);
}

#[test]
fn the_damping_sum_is_bounded_where_a_boat_tails_lift_terms_cancel() {
    // C10: a boat-tail's negative slender term and positive crossflow term cancel at some angle of attack; the second moment was `moment^2/cna`, unbounded there
    let r = 0.05;
    for mach in [1.6, 2.5] {
        let v = afterbody_rocket(r, &[(0.1, 0.03)], -1.0);
        let a = Aero::new(&v);
        let mut worst: f64 = 0.0;
        let mut prev = a.normal_force(mach, re(mach), 0.0001).damping_sum(0.6);
        let mut crossing = false;
        let mut last_cna = f64::NAN;
        for k in 1..=3000 {
            let alpha = (0.01 * f64::from(k)).to_radians();
            let st = a.normal_force(mach, re(mach), alpha);
            let comps = a.stability(mach, re(mach), alpha).components;
            if let Some(boat) = comps.iter().find(|c| c.0 == "Transition") {
                crossing |= last_cna * boat.1 < 0.0;
                last_cna = boat.1;
            }
            let sum = st.damping_sum(0.6);
            assert!(sum.is_finite() && sum >= 0.0, "alpha {k}");
            worst = worst.max((sum - prev).abs() / sum.max(1e-3));
            prev = sum;
        }
        assert!(worst < 0.2, "Mach {mach}: a relative jump of {worst} between steps of 0.01 degree (crossing seen: {crossing})");
    }
}
