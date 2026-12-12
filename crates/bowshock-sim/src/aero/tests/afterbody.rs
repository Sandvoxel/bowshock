//! Boat tails, open skirts, base drag, jet effect and pod helpers.

use super::*;

/// Without the characteristics solution a converging frustum has Stoney's pressure drag from Mach 1.2 (TR R-100 eq. 1, first term; the Arcas boat-tail at Mach 2),
/// Niskanen's rule below Mach 0.8, and the two meet through a smootherstep.
#[test]
fn a_boat_tail_without_the_shock_expansion_table_has_stoneys_afterbody_pressure_drag() {
    use crate::aero::drag::boat_tail_cd;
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
    use crate::aero::nose::afterbody_pressure_cd;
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
        let want = 1.0 - (1.0 - crate::aero::base::HOLLOW_SUCTION) * hollow;
        assert!((o.base / c.base - want).abs() < 1e-9, "M {mach}: {} vs {want}", o.base / c.base);
        assert_eq!((o.friction, o.pressure, o.fins), (c.friction, c.pressure, c.fins));
        let (sc, so) = (closed.stability(mach, re(mach), 0.0), open.stability(mach, re(mach), 0.0));
        assert_eq!((sc.cn_alpha, sc.cp), (so.cn_alpha, so.cp));
    }
    // a bore as wide as the base is a base entirely at the hollow's suction; a bore of zero is the closed body
    let wide = Aero::new(&flared_body(0.04)).drag(0.3, re(0.3), None).base / closed.drag(0.3, re(0.3), None).base;
    assert!((wide - crate::aero::base::HOLLOW_SUCTION).abs() < 1e-9);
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
            cluster: Vec::new(),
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
