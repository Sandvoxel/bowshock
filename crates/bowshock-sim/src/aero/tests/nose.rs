//! Blunt noses, motor exhaust, protuberances, nose tables and calibration factors.

use super::*;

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

/// Skin friction and the nose CP use the blunted profile: a blunted nose of the same length is a frustum-and-cap on a longer, slimmer cone that wets more area and holds more volume, putting `x_cp = L - V / A_base` nearer the tip.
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

/// The exhaust covers the nozzle exit (0.5-0.8 of the case diameter, estimated from thrust), not the motor case. Burning, the base drag is half the power-off value below Mach 0.9
/// and from Mach 1.2 the jet's own base pressure (Moore & Hymer, modified Brazzel) on the annulus around the exit.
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
            cluster: Vec::new(),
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
    use crate::aero::drag::button_drag;
    use crate::aero::tables::SkinMach;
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
