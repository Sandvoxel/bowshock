use super::*;
use crate::attitude::from_axis;
use crate::staging::Hits;
use crate::vehicle::*;
use crate::G0;

/// A 38 mm rocket with four fins and a 0.23 kg motor holding 0.105 kg of propellant.
fn vehicle() -> Vehicle {
    let r = 0.038;
    Vehicle {
        reference_diameter: 2.0 * r,
        body: vec![
            BodySegment {
                station: 0.0,
                length: 0.30,
                fore_radius: 0.0,
                aft_radius: r,
                kind: BodyKind::Nose(NoseShape::TangentOgive),
                tip_radius: 0.0,
                roughness: 30e-6,
                aft_bore_radius: 0.0,
            },
            BodySegment {
                station: 0.30,
                length: 0.80,
                fore_radius: r,
                aft_radius: r,
                kind: BodyKind::Tube,
                tip_radius: 0.0,
                roughness: 30e-6,
                aft_bore_radius: 0.0,
            },
        ],
        tube_fins: vec![],
        fin_sets: vec![FinSet {
            count: 4,
            station: 0.93,
            body_radius: r,
            root_chord: 0.17,
            tip_chord: 0.07,
            span: 0.10,
            sweep: 0.09,
            thickness: 0.003,
            cross_section: FinCrossSection::Rounded,
            cant: 0.0,
            roughness: 30e-6,
            planform: FinPlanform::Trapezoidal,
            angles: Vec::new(),
            parent: 0,
            bodies: 1,
            mid_chord_cos: None,
            root_extent: None,
            le_radius: 0.0,
        }],
        protuberances: vec![],
        stages: vec![StageMass {
            dry: MassProps { mass: 1.07, cg: 0.62, i_long: 0.1, i_rot: 0.0008 },
            fore_station: 0.0,
            aft_station: 1.10,
            motor: Some(StageMotor {
                curve: ThrustCurve {
                    points: vec![(0.0, 0.0), (0.05, 150.0), (1.0, 120.0), (1.2, 0.0)],
                    propellant_mass: 0.105,
                    total_mass: 0.230,
                    length: 0.205,
                    diameter: 0.038,
                    nozzle_diameter: None,
                },
                mount_aft_station: 1.10,
                ignition: Timing::LAUNCH,
                ejection_delay: None,
                tilt_lockout: None,
                lateral_r2: 0.0,
                cluster: Vec::new(),
            }),
            separation: Timing::BURNOUT,
        }],
        labels: Default::default(),
    }
}

fn with_ctx<R>(v: Vehicle, f: impl FnOnce(&Ctx<'_>) -> R) -> R {
    let input = SimInput::new(v, Launch::default(), vec![]);
    let aeros = build_aeros(&input);
    let n = input.vehicle.stages.len();
    let ctx = Ctx {
        input: &input,
        launch: &input.launch,
        tw: Tweaks::NOMINAL,
        aeros: &aeros,
        atm: Atmosphere::new(0.0, 288.15),
        sched: Timeline::resolve(&input.vehicle, &Hits::none(n)),
        wind: input.launch.wind_profile(),
        axis: [0.0, 0.0, 1.0],
        a_ref: input.vehicle.reference_area(),
        g_surface: G0,
        omega: None,
        burns: Burn::of_stages(&input.vehicle),
        cross: std::cell::Cell::new(None),
        tumble_cda: airframe_tumble_cda(&input.vehicle),
    };
    f(&ctx)
}

#[test]
fn inertia_is_the_parallel_axis_sum_and_the_propellant_part_falls_as_it_burns() {
    with_ctx(vehicle(), |ctx| {
        let st = &ctx.input.vehicle.stages[0];
        let (dry, mo) = (st.dry, st.motor.as_ref().unwrap());
        let (r, l, xm) = (0.019, 0.205, mo.cg_station());
        let (casing, prop) = (0.230 - 0.105, 0.105);
        // Before ignition: the full motor is a dead weight.
        let p0 = ctx.mass_props(-5.0, 0);
        let m = dry.mass + 0.230;
        let cg = (dry.mass * dry.cg + 0.230 * xm) / m;
        assert!((p0.mass - m).abs() < 1e-12 && (p0.cg - cg).abs() < 1e-12 && p0.thrust == 0.0 && p0.jet == 0.0);
        let motor_long = casing * (0.5 * r * r + l * l / 12.0) + prop * (0.25 * r * r + l * l / 12.0);
        let hand = dry.i_long + dry.mass * (dry.cg - cg).powi(2) + motor_long + 0.230 * (xm - cg).powi(2);
        assert!((p0.i_long - hand).abs() < 1e-9, "{} vs {hand}", p0.i_long);
        assert!((p0.i_rot - (dry.i_rot + casing * r * r + 0.5 * prop * r * r)).abs() < 1e-12);
        // After burnout: only the casing's roll inertia is left, the propellant's half m r^2 is gone.
        let p1 = ctx.mass_props(10.0, 0);
        assert!((p0.i_rot - p1.i_rot - 0.5 * prop * r * r).abs() < 1e-12, "{} {}", p0.i_rot, p1.i_rot);
        assert!((p0.mass - p1.mass - prop).abs() < 1e-12 && p1.cg < p0.cg && p1.thrust == 0.0);
        // During the burn the jet damping is mdot (x_exit - x_cg)^2 with mdot = thrust x propellant / impulse.
        let (tau, c) = (0.5, &mo.curve);
        let pm = ctx.mass_props(tau, 0);
        let mdot = c.propellant_mass * c.thrust(tau) / c.total_impulse();
        assert!((pm.jet - mdot * (mo.mount_aft_station - pm.cg).powi(2)).abs() < 1e-12, "{} {}", pm.jet, mdot);
        assert!(pm.thrust > 100.0 && pm.i_long < p0.i_long + 1e-3);
    });
}

/// A cluster's motors are off the stage axis: the stage's inertia gains `m r^2` about the long axis and `m r^2 / 2` about a transverse one,
/// the propellant's share of the offset term burning away with it.
#[test]
fn a_clusters_offset_motors_add_the_parallel_axis_terms_and_the_propellant_part_burns_off() {
    let lone = with_ctx(vehicle(), |ctx| (ctx.mass_props(-5.0, 0), ctx.mass_props(10.0, 0)));
    let mut v = vehicle();
    let r2 = 0.0237_f64.powi(2);
    v.stages[0].motor.as_mut().unwrap().lateral_r2 = r2;
    let (before, after) = with_ctx(v, |ctx| (ctx.mass_props(-5.0, 0), ctx.mass_props(10.0, 0)));
    // before ignition the whole motor, 0.230 kg, is r2 off the axis; after burnout the 0.125 kg casing is
    assert!((before.i_rot - lone.0.i_rot - 0.230 * r2).abs() < 1e-12, "{} {}", before.i_rot, lone.0.i_rot);
    assert!((before.i_long - lone.0.i_long - 0.230 * r2 / 2.0).abs() < 1e-12);
    assert!((after.i_rot - lone.1.i_rot - 0.125 * r2).abs() < 1e-12 && (after.i_long - lone.1.i_long - 0.125 * r2 / 2.0).abs() < 1e-12);
    assert_eq!((before.mass, before.cg), (lone.0.mass, lone.0.cg));
}

#[test]
fn the_ambient_pressure_adds_to_the_thrust_through_the_nozzle_exit_area_while_the_motor_burns() {
    let mut v = vehicle();
    v.stages[0].motor.as_mut().unwrap().curve.nozzle_diameter = Some(0.03);
    with_ctx(v, |ctx| {
        let area = 0.25 * std::f64::consts::PI * 0.03 * 0.03;
        let extra = ctx.pressure_thrust(0.5, 0, 50_000.0);
        assert!((extra - (CURVE_PRESSURE - 50_000.0) * area).abs() < 1e-9, "{extra}");
        // at the pressure the curve was measured at, before ignition and after burnout: nothing
        assert!(ctx.pressure_thrust(0.5, 0, CURVE_PRESSURE).abs() < 1e-12);
        assert_eq!(ctx.pressure_thrust(-1.0, 0, 50_000.0), 0.0);
        assert_eq!(ctx.pressure_thrust(5.0, 0, 50_000.0), 0.0);
    });
}

#[test]
fn a_vehicle_without_inertia_data_gets_a_rod_and_a_cylinder() {
    let mut v = vehicle();
    v.stages[0].dry = MassProps { mass: 1.0, cg: 0.55, i_long: 0.0, i_rot: 0.0 };
    v.stages[0].motor = None;
    with_ctx(v, |ctx| {
        let p = ctx.mass_props(0.0, 0);
        assert!((p.i_long - 1.0 * 1.1 * 1.1 / 12.0).abs() < 1e-12, "{}", p.i_long);
        assert!((p.i_rot - 0.5 * 1.0 * 0.038 * 0.038).abs() < 1e-12);
    });
}

/// A motor whose case weighs nothing (RocketPy's convention: the case is in the rocket's mass) on a rocket given as a mass and a CG only: at burnout
/// the stack is the dry lump alone, which keeps its rod, so the rocket coasts on to an apogee instead of tumbling at burnout (it used to report 0 m).
#[test]
fn a_motor_with_no_case_mass_on_a_lumped_rocket_keeps_the_rods_inertia_and_flies_on_after_burnout() {
    let mut v = vehicle();
    v.stages[0].dry = MassProps { mass: 1.07, cg: 0.62, i_long: 0.0, i_rot: 0.0 };
    let prop = v.stages[0].motor.as_ref().unwrap().curve.propellant_mass;
    v.stages[0].motor.as_mut().unwrap().curve.total_mass = prop;
    with_ctx(v.clone(), |ctx| {
        let after = ctx.mass_props(100.0, 0);
        assert!((after.mass - 1.07).abs() < 1e-12);
        assert!((after.i_long - 1.07 * 1.1 * 1.1 / 12.0).abs() < 1e-9, "{}", after.i_long);
        assert!((after.i_rot - 0.5 * 1.07 * 0.038 * 0.038).abs() < 1e-12, "{}", after.i_rot);
        // before ignition the rod is still there, with the full motor's own and parallel-axis terms on top
        assert!(ctx.mass_props(-5.0, 0).i_long > after.i_long);
    });
    let r = crate::simulate(&SimInput::new(v, Launch::default(), Vec::new()));
    assert!(r.summary.apogee > 100.0 && r.summary.time_to_apogee > 3.0, "{:?}", (r.summary.apogee, r.summary.time_to_apogee));
    assert!(r.summary.peak_angle_of_attack < 0.2, "{}", r.summary.peak_angle_of_attack);
}

/// State of the vehicle flying straight up at `v` m/s with body rate `w`.
fn flying(v: f64, w: Vec3) -> State {
    State { pos: [0.0, 0.0, 100.0], vel: [0.0, 0.0, v], q: from_axis([0.0, 0.0, 1.0]), w }
}

#[test]
fn pitch_rate_is_damped_by_the_strip_sum_of_the_lifting_components() {
    with_ctx(vehicle(), |ctx| {
        let (v, wy) = (60.0, 0.4);
        let d = ctx.eval(100.0, &flying(v, [0.0, wy, 0.0]), [0.0; 3], 0, Mode::Rigid, &[], None);
        let p = ctx.mass_props(100.0, 0);
        // Coasting after burnout, no angle of attack: the only moment is the damping.
        assert_eq!(d.thrust, 0.0);
        let rho = d.air.density;
        let aero = &ctx.aeros[0];
        let nf = aero.normal_force(v / d.air.speed_of_sound, v * d.air.density / d.air.viscosity, 0.0);
        let linear = 0.5 * rho * v * ctx.a_ref * nf.damping_sum(p.cg);
        let crossflow = 0.5 * rho * aero.crossflow_damping(p.cg, d.mach) * wy;
        let moment = d.ang_acc[1] * p.i_long;
        assert!((moment + (linear + crossflow) * wy).abs() < 1e-9 * moment.abs(), "{moment} vs {}", -(linear + crossflow) * wy);
        // It opposes the rate, in either sense, and does not couple into the other axes.
        let flipped = ctx.eval(100.0, &flying(v, [0.0, -wy, 0.0]), [0.0; 3], 0, Mode::Rigid, &[], None);
        assert!((flipped.ang_acc[1] + d.ang_acc[1]).abs() < 1e-12 && d.ang_acc[1] < 0.0);
        assert!(d.ang_acc[0].abs() < 1e-12 && d.ang_acc[2].abs() < 1e-12);
        // The damping grows with the air speed (a viscous-like term plus the quadratic crossflow).
        let fast = ctx.eval(100.0, &flying(2.0 * v, [0.0, wy, 0.0]), [0.0; 3], 0, Mode::Rigid, &[], None);
        assert!(fast.ang_acc[1] < 1.9 * d.ang_acc[1]);
    });
}

#[test]
fn a_stable_rocket_is_pushed_back_towards_the_relative_wind_and_an_unstable_one_away() {
    // Moving up through a 5 m/s crosswind blowing towards -x: the air velocity relative to the rocket is (+5, 0, 50), so the
    // nose (+z) should turn towards +x if the rocket is stable.
    for (cg, stable) in [(0.62, true), (0.98, false)] {
        let mut v = vehicle();
        v.stages[0].dry.cg = cg;
        with_ctx(v, |ctx| {
            let st = State { pos: [0.0, 0.0, 100.0], vel: [0.0, 0.0, 50.0], q: from_axis([0.0, 0.0, 1.0]), w: [0.0; 3] };
            let d = ctx.eval(100.0, &st, [-5.0, 0.0, 0.0], 0, Mode::Rigid, &[], None);
            // The body frame of `from_axis` is x_b = +z, y_b = +y, z_b = -x: turning the nose towards +x is a rotation about +y_b.
            let toward_wind = d.ang_acc[1];
            assert_eq!(toward_wind > 0.0, stable, "cg {cg}: {:?}", d.ang_acc);
            // Both feel the same side force towards -x (the normal force opposes the lateral motion).
            assert!(d.acc[0] < 0.0 && d.alpha > 0.05);
        });
    }
}

#[test]
fn the_step_limit_tracks_the_pitch_frequency() {
    with_ctx(vehicle(), |ctx| {
        let d = ctx.eval(100.0, &flying(100.0, [0.0; 3]), [0.0; 3], 0, Mode::Rigid, &[], None);
        let p = ctx.mass_props(100.0, 0);
        let nf = ctx.aeros[0].normal_force(d.mach, d.air_speed * d.air.density / d.air.viscosity, 0.0);
        let q = 0.5 * d.air.density * 100.0 * 100.0;
        let wn = (q * ctx.a_ref * nf.cn_alpha * (nf.cp - p.cg) / p.i_long).sqrt();
        assert!(d.stiff >= wn - 1e-9 && d.stiff < 4.0 * wn, "{} vs {wn}", d.stiff);
        // The recorded pitch frequency is that formula for a stable rocket, and zero for an unstable one.
        assert!((d.pitch_freq - wn).abs() < 1e-9 * wn, "{} vs {wn}", d.pitch_freq);
        let mut tail_heavy = vehicle();
        tail_heavy.stages[0].dry.cg = 0.98;
        with_ctx(tail_heavy, |ctx| {
            let d = ctx.eval(100.0, &flying(100.0, [0.0; 3]), [0.0; 3], 0, Mode::Rigid, &[], None);
            assert_eq!(d.pitch_freq, 0.0);
        });
        // wn^2 = q A CNalpha (x_cp - x_cg) / I: tens of rad/s for this rocket at 100 m/s.
        assert!((5.0..100.0).contains(&wn), "{wn}");
    });
}

#[test]
fn positive_cant_turns_the_body_right_handed_about_the_nose_clockwise_seen_from_behind() {
    // Fin roll angle 0 is +Y and increases towards +X seen from behind (clockwise); positive cant swings the chord towards -tangent,
    // so the air along +Z pushes the fin the way its angle increases: a positive body angular acceleration about x.
    let cant_eval = |cant: f64, w: f64| {
        let mut v = vehicle();
        v.fin_sets[0].cant = cant;
        with_ctx(v, |ctx| ctx.eval(100.0, &flying(100.0, [w, 0.0, 0.0]), [0.0; 3], 0, Mode::Rigid, &[], None))
    };
    assert_eq!(cant_eval(0.0, 0.0).ang_acc[0], 0.0, "no cant, no roll moment");
    let (plus, minus) = (cant_eval(0.02, 0.0), cant_eval(-0.02, 0.0));
    assert!(plus.ang_acc[0] > 0.0 && minus.ang_acc[0] < 0.0, "{} {}", plus.ang_acc[0], minus.ang_acc[0]);
    assert!((plus.ang_acc[0] + minus.ang_acc[0]).abs() < 1e-9 * plus.ang_acc[0], "odd in the cant");
    // Already spinning the way the cant turns it, the fins' own roll damping brakes the spin: the acceleration falls.
    let spun = cant_eval(0.02, 20.0);
    assert!(spun.ang_acc[0] < plus.ang_acc[0], "damped: {} vs {}", spun.ang_acc[0], plus.ang_acc[0]);
}

#[test]
fn recorded_attitude_is_a_unit_quaternion_with_the_nose_up_on_the_pad() {
    for model in [FlightModel::RigidBody, FlightModel::PointMass] {
        let mut input = SimInput::new(vehicle(), Launch::default(), vec![]);
        input.model = model;
        let samples = &simulate(&input).trajectory.samples;
        let first = samples.iter().find(|s| s.t > 0.0).expect("a sample after launch");
        let nose = crate::attitude::rotate(first.attitude, [1.0, 0.0, 0.0]);
        assert!(nose[2] > 3f64.to_radians().cos(), "{model:?}: nose {nose:?}");
        for s in samples {
            let n = s.attitude.iter().map(|c| c * c).sum::<f64>().sqrt();
            assert!((n - 1.0).abs() < 1e-6, "{model:?}: |q| = {n} at t = {}", s.t);
        }
    }
}

#[test]
fn the_cumulative_burn_gives_the_motor_mass_of_the_curve_to_the_bit() {
    let mut curve = vehicle().stages[0].motor.clone().unwrap().curve;
    // A repeated instant (a step in the curve) as the motor files have them.
    curve.points.insert(2, curve.points[2]);
    let burn = Burn::of(&curve);
    assert_eq!(burn.total, curve.total_impulse());
    let end = curve.burn_time();
    for i in -10..=400 {
        let t = f64::from(i) * end / 300.0;
        assert_eq!(burn.mass(&curve, t), curve.mass(t), "t = {t}");
    }
    for t in curve.points.iter().map(|p| p.0) {
        assert_eq!(burn.mass(&curve, t), curve.mass(t), "t = {t}");
    }
}

#[test]
fn a_summary_flight_takes_the_long_step_only_through_a_steady_descent() {
    with_ctx(vehicle(), |ctx| {
        let m = ctx.mass_props(100.0, 0).mass;
        let rho = ctx.atm.at_agl(500.0).density;
        for cd_area in [0.1, 0.5] {
            // Falling at the terminal speed of the canopy, which opened long ago.
            let chutes = [Chute::new(cd_area, 10.0, 20.0, false)];
            let v = (2.0 * m * ctx.g_surface / (rho * cd_area)).sqrt();
            let st = State { pos: [0.0, 0.0, 500.0], vel: [0.0, 0.0, -v], q: from_axis([0.0, 0.0, -1.0]), w: [0.0; 3] };
            let d = ctx.eval(100.0, &st, [0.0; 3], 0, Mode::Point, &chutes, None);
            let step = |fidelity, t, alt, pending: &[Deploy]| steady(fidelity, Mode::Point, t, alt, alt, -v, 0.0, true, &d, &chutes, pending);
            // The step resolves the relaxation to the terminal speed, at the rate 2 D / (m v) = rho v CdA / m.
            let want = STEADY_DT.min(m / (rho * v * cd_area));
            let got = step(Fidelity::Summary, 100.0, 500.0, &[]).expect("a steady descent");
            assert!((got / want - 1.0).abs() < 1e-3, "CdA {cd_area}: {got} vs {want}");
            // Not for the reported flight, nor while the canopy fills, nor close to the ground or to an altitude deployment, nor
            // with a speed deployment waiting.
            assert_eq!(step(Fidelity::Full, 100.0, 500.0, &[]), None);
            assert_eq!(step(Fidelity::Summary, 10.1, 500.0, &[]), None);
            assert_eq!(step(Fidelity::Summary, 100.0, 3.0 * v * got, &[]), None);
            assert_eq!(step(Fidelity::Summary, 100.0, 500.0, &[Deploy::Altitude(500.0 - 3.0 * v * got)]), None);
            assert!(step(Fidelity::Summary, 100.0, 500.0, &[Deploy::Altitude(400.0 - 3.0 * v * got), Deploy::Apogee]).is_some());
            assert_eq!(step(Fidelity::Summary, 100.0, 500.0, &[Deploy::SpeedBelow(5.0)]), None);
            // Over terrain it keeps clear of the ground under it, which can rise towards it as it drifts, not of the pad's level.
            let none: &[Deploy] = &[];
            let over = |clearance, rise| steady(Fidelity::Summary, Mode::Point, 100.0, 500.0, clearance, -v, rise, true, &d, &chutes, none);
            assert_eq!(over(3.0 * v * got, 0.0), None);
            assert!(over(4.0 * v * got, 0.0).is_some());
            assert_eq!(over(4.0 * v * got, v), None, "drifting towards rising ground");
        }
    });
}

#[test]
fn chute_overinflates_to_knacke_peak_and_settles_after_rebound() {
    let cda = 0.8;
    let chute = Chute::new(cda, 10.0, 20.0, false);
    let tf = chute.t_inflate;
    assert_eq!(chute.area_at(10.0), 0.0);
    assert!(chute.inflating_at(10.0) && chute.inflating_at(10.0 + 1.39 * tf));
    assert!(!chute.inflating_at(10.0 + 1.4 * tf));
    // Peaks at 1.4 * CdA at t_deploy + t_inflate with zero slope, then settles to 1.0 * CdA at 1.4 * t_inflate.
    assert!((chute.area_at(10.0 + tf) - 1.4 * cda).abs() < 1e-12);
    assert!(chute.area_at(10.0 + 0.5 * tf) < 1.4 * cda && chute.area_at(10.0 + 1.2 * tf) > cda);
    assert!((chute.area_at(10.0 + 1.4 * tf) - cda).abs() < 1e-12);
    assert!((chute.area_at(25.0) - cda).abs() < 1e-12);
}
