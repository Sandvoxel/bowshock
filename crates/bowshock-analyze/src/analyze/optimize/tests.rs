use super::evaluate::batch_size;
use super::*;
use bowshock_model::Dim;
use bowshock_sim::from_model;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

fn problem(goal: Goal, max_evaluations: usize) -> Problem {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
    let spec = Spec::of(&rocket.flights()[0]);
    let variables = vec![Variable { field: FieldRef::new(fins, Dim::Span), min: 0.03, max: 0.12, choices: Vec::new() }];
    Problem {
        rocket,
        motors: Arc::new(MotorDb::bundled()),
        spec,
        variables,
        motor_search: None,
        nose_shape: None,
        goal,
        constraints: Constraints::default(),
        max_evaluations,
        mode: Mode::Best,
        robust: None,
    }
}

#[test]
fn the_search_finds_the_fin_span_that_gives_the_target_margin() {
    let p = problem(Goal::TargetMargin(1.5), 60);
    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { index, metrics, values, .. } = e {
            rows.lock().unwrap().push((index, metrics, values));
        }
    });
    let Event::Done { best, reason, .. } = end else { panic!("{end:?}") };
    let rows = rows.into_inner().unwrap();
    assert!(rows.len() <= 60 && rows.len() >= 3, "{} evaluations ({reason})", rows.len());
    assert!(best[0] >= 0.03 - 1e-9 && best[0] <= 0.12 + 1e-9);
    let (margin, _) = rows.iter().filter_map(|(_, m, v)| m.map(|m| (m.margin, v[0]))).min_by(|a, b| (a.0 - 1.5).abs().total_cmp(&(b.0 - 1.5).abs())).unwrap();
    assert!((margin - 1.5).abs() < 0.05, "best margin {margin} ({reason})");
}

/// Designs fly a batch at a time, so a cancel stops the search at the end of the batch it was raised in.
#[test]
fn a_cancel_stops_the_search_within_one_batch() {
    let p = problem(Goal::MaxApogee, 200);
    let cancel = AtomicBool::new(false);
    let evaluated = AtomicUsize::new(0);
    let end = run(&p, &cancel, &|e| {
        if let Event::Evaluated { .. } = e {
            if evaluated.fetch_add(1, Ordering::SeqCst) + 1 == 3 {
                cancel.store(true, Ordering::SeqCst);
            }
        }
    });
    assert!(matches!(end, Event::Done { reason: "cancelled", .. }), "{end:?}");
    let reported = evaluated.load(Ordering::SeqCst);
    assert!((3..=3 + batch_size()).contains(&reported), "{reported} designs reported");
}

#[test]
fn a_violated_constraint_costs_the_score_and_is_not_feasible() {
    let m =
        Metrics { margin: 0.5, mass: 1.0, apogee: 1000.0, max_velocity: 200.0, max_mach: 0.6, rail_exit: 15.0, landing_distance: 100.0, flutter_margin: None };
    let free = score(Goal::MaxApogee, &Constraints::default(), &m);
    let held = score(Goal::MaxApogee, &Constraints { min_margin: Some(1.0), ..Constraints::default() }, &m);
    assert!(free.1 && !held.1 && held.0 > free.0 + 100.0, "{free:?} {held:?}");
}

#[test]
fn problems_without_variables_or_with_empty_ranges_are_refused() {
    let mut p = problem(Goal::MaxApogee, 50);
    p.variables[0].max = p.variables[0].min;
    assert!(matches!(run(&p, &AtomicBool::new(false), &|_| {}), Event::Failed(_)));
    p.variables.clear();
    assert!(check(&p).is_err());
}

/// Fin span and root chord, with a margin and a rail-exit limit that cut part of the box.
fn constrained_fins(goal: Goal, max_evaluations: usize) -> Problem {
    let mut p = problem(goal, max_evaluations);
    let fins = p.variables[0].field.part;
    p.variables = vec![
        Variable { field: FieldRef::new(fins, Dim::Span), min: 0.04, max: 0.12, choices: Vec::new() },
        Variable { field: FieldRef::new(fins, Dim::RootChord), min: 0.08, max: 0.22, choices: Vec::new() },
    ];
    p.constraints = Constraints { min_margin: Some(1.2), min_rail_exit: Some(12.0), ..Constraints::default() };
    p
}

#[test]
fn sweep_then_cma_improves_apogee_over_baseline_while_feasible() {
    let p = constrained_fins(Goal::MaxApogee, 60);
    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { index, stage, feasible, metrics, .. } = e {
            rows.lock().unwrap().push((index, stage, feasible, metrics));
        }
    });
    assert!(matches!(end, Event::Done { .. }), "{end:?}");
    let rows = rows.into_inner().unwrap();
    assert!(
        rows.iter().any(|(_, s, _, _)| *s == Stage::Baseline)
            && rows.iter().any(|(_, s, _, _)| *s == Stage::Sweep)
            && rows.iter().any(|(_, s, _, _)| *s == Stage::Polish)
    );
    let baseline_apogee = rows[0].3.unwrap().apogee;
    let best_feasible = rows.iter().filter(|(_, _, f, _)| *f).filter_map(|(_, _, _, m)| m.map(|m| m.apogee)).fold(f64::NEG_INFINITY, f64::max);
    assert!(best_feasible > baseline_apogee, "expected {best_feasible} > {baseline_apogee}");
}

/// The `(index, stage, values, motor, nose_shape, score)` of every design a run reports, in report order.
fn designs(p: &Problem) -> Vec<(usize, Stage, Vec<f64>, Option<MotorRef>, Option<(PartId, NoseShape)>, f64)> {
    let rows = Mutex::new(Vec::new());
    let end = run(p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { index, stage, values, motor, nose_shape, score, .. } = e {
            rows.lock().unwrap().push((index, stage, values, motor, nose_shape, score));
        }
    });
    assert!(matches!(end, Event::Done { .. }), "{end:?}");
    rows.into_inner().unwrap()
}

/// `count` of the fitting motors of the example's mount, evenly spread over the impulse range, as a motor search.
fn with_motors(mut p: Problem, count: usize) -> Problem {
    let mount = bowshock_app_core::flight::first_mount_of(&p.rocket).unwrap();
    let config = p.rocket.active_config_id();
    let mut fits: Vec<_> = p.motors.fitting(mount.inner_diameter, Some(mount.room())).filter(|m| m.total_impulse() > 0.0).collect();
    fits.sort_by(|a, b| a.total_impulse().total_cmp(&b.total_impulse()));
    assert!(fits.len() >= count);
    let choices: Vec<MotorRef> = (0..count).map(|i| from_model::motor_ref(fits[i * (fits.len() - 1) / (count - 1)])).collect();
    p.motor_search = Some(MotorSearch { config, mount: mount.id, choices });
    p
}

fn robust(draws: usize) -> Option<Robust> {
    Some(Robust { draws, sigma: bowshock_app_core::aero::dispersion() })
}

/// Parallel flights must not show: the same problem reports the same designs in the same order, with motors and with dispersed flights too.
#[test]
fn the_same_problem_gives_the_same_designs_in_the_same_order() {
    let plain = constrained_fins(Goal::MaxApogee, 60);
    let motors = with_motors(constrained_fins(Goal::MaxApogee, 100), 8);
    let both = Problem { robust: robust(8), ..with_motors(constrained_fins(Goal::MaxApogee, 80), 5) };
    let trade = Problem { mode: Mode::TradeOff(ParetoAxis::Mass), ..with_motors(constrained_fins(Goal::MaxApogee, 80), 5) };
    for p in [plain, motors, both, trade] {
        let (first, second) = (designs(&p), designs(&p));
        assert!(first.len() > 20, "{} designs", first.len());
        assert!(first.iter().enumerate().all(|(i, r)| r.0 == i), "indices are consecutive");
        assert_eq!(first, second);
    }
}

/// With motors and dimensions the search screens the motors, sweeps, polishes, and reports the best design it flew.
#[test]
fn a_motor_and_dimension_search_screens_sweeps_and_polishes() {
    let p = with_motors(constrained_fins(Goal::MaxApogee, 120), 8);
    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { stage, values, motor, score, feasible, .. } = e {
            rows.lock().unwrap().push((stage, values, motor, score, feasible));
        }
    });
    let Event::Done { best, best_motor, .. } = end else { panic!("{end:?}") };
    let rows = rows.into_inner().unwrap();
    for stage in [Stage::Baseline, Stage::Screen, Stage::Sweep, Stage::Polish] {
        assert!(rows.iter().any(|r| r.0 == stage), "no {stage:?} rows");
    }
    assert!(best_motor.is_some());
    let feasible_best = |stage: Option<Stage>| rows.iter().filter(|r| r.4 && stage.is_none_or(|s| r.0 == s)).map(|r| r.3).fold(f64::INFINITY, f64::min);
    let reported = rows.iter().find(|r| r.1 == best && r.2 == best_motor).expect("the best design was reported");
    assert!(reported.4 && reported.3 == feasible_best(None), "the reported best is the best feasible design");
    assert!(reported.3 <= feasible_best(Some(Stage::Screen)), "no worse than the best screened motor");
}

/// The trade-off search spreads designs along the front: apogee against mass, which the motor choice trades (fin geometry alone does not).
#[test]
fn a_trade_off_search_evolves_a_front_of_apogee_against_mass() {
    let p = Problem { mode: Mode::TradeOff(ParetoAxis::Mass), ..with_motors(constrained_fins(Goal::MaxApogee, 120), 8) };
    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { stage, feasible, metrics: Some(m), .. } = e {
            rows.lock().unwrap().push((stage, feasible, m));
        }
    });
    assert!(matches!(end, Event::Done { .. }), "{end:?}");
    let rows = rows.into_inner().unwrap();
    assert!(rows.iter().any(|r| r.0 == Stage::Evolve), "no Evolve rows");
    let points: Vec<(f64, f64)> = rows.iter().filter(|r| r.1).map(|r| (r.2.mass, r.2.apogee)).collect();
    let front = pareto_frontier(&points, true, true);
    assert!(front.len() >= 4, "{} frontier points of {}", front.len(), points.len());
}

/// A robust design counts by its bad quantile: the baseline's reported apogee is below the nominal flight's, and the same draws repeat.
#[test]
fn a_robust_search_scores_designs_by_their_bad_quantile() {
    let nominal = problem(Goal::MaxApogee, 30);
    let robust = Problem { robust: robust(8), ..problem(Goal::MaxApogee, 30) };
    let first_row = |p: &Problem| {
        let rows = Mutex::new(Vec::new());
        run(p, &AtomicBool::new(false), &|e| {
            if let Event::Evaluated { index: 0, goal, metrics, .. } = e {
                rows.lock().unwrap().push((goal, metrics.unwrap().apogee));
            }
        });
        rows.into_inner().unwrap()[0]
    };
    let (nominal_goal, nominal_apogee) = first_row(&nominal);
    let (goal, _) = first_row(&robust);
    assert_eq!(nominal_goal, nominal_apogee);
    assert!(goal < nominal_apogee, "robust apogee {goal} vs nominal {nominal_apogee}");
    assert_eq!(designs(&robust), designs(&robust));
}

/// A robust search flies `draws` flights per design, so a problem asking for none is refused.
#[test]
fn a_robust_problem_needs_draws() {
    let p = Problem { robust: robust(0), ..problem(Goal::MaxApogee, 30) };
    assert!(check(&p).is_err());
}

/// Points that snap or clamp to a design already flown reuse its result: each design is reported once.
#[test]
fn a_design_is_flown_and_reported_once() {
    let mut p = problem(Goal::MaxApogee, 60);
    p.variables[0].choices = vec![0.05, 0.08, 0.11];
    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { values, .. } = e {
            rows.lock().unwrap().push(values);
        }
    });
    assert!(matches!(end, Event::Done { .. }), "{end:?}");
    let rows = rows.into_inner().unwrap();
    assert!(rows.len() <= 3, "three stock sizes, {} designs reported: {rows:?}", rows.len());
}

#[test]
fn pareto_frontier_identifies_non_dominated_candidates() {
    let pts = [(10.0, 500.0), (12.0, 480.0), (12.0, 600.0), (15.0, 590.0), (18.0, 720.0), (10.0, 450.0), (f64::NAN, 999.0)];
    assert_eq!(pareto_frontier(&pts, true, true), vec![0, 2, 4]);
}

#[test]
fn variable_resolve_snaps_to_nearest_choice_and_falls_back_when_empty() {
    let field = FieldRef::new(1, Dim::Diameter);
    let discrete = Variable { field, min: 0.06, max: 0.12, choices: vec![0.0660, 0.0762, 0.1016] };
    assert_eq!((discrete.resolve(0.0), discrete.resolve(0.25), discrete.resolve(0.8), discrete.resolve(1.0)), (0.0660, 0.0762, 0.1016, 0.1016));
    let continuous = Variable { field, min: 0.06, max: 0.12, choices: Vec::new() };
    assert!((continuous.resolve(0.5) - 0.09).abs() < 1e-12);
}

#[test]
fn motor_only_optimization_picks_higher_apogee_fitting_motor() {
    let mut p = problem(Goal::MaxApogee, 25);
    let mount = bowshock_app_core::flight::first_mount_of(&p.rocket).unwrap();
    let config = p.rocket.active_config_id();
    let mut fits: Vec<_> = p.motors.fitting(mount.inner_diameter, Some(mount.room())).filter(|m| m.total_impulse() > 0.0).collect();
    fits.sort_by(|a, b| a.total_impulse().total_cmp(&b.total_impulse()));
    let choices: Vec<MotorRef> = fits.iter().rev().take(12).rev().map(|m| from_model::motor_ref(m)).collect();
    assert!(choices.len() >= 3);
    p.variables.clear();
    p.motor_search = Some(MotorSearch { config, mount: mount.id, choices });
    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { stage, motor, metrics, .. } = e {
            rows.lock().unwrap().push((stage, motor, metrics));
        }
    });
    let Event::Done { best_motor, .. } = end else { panic!("{end:?}") };
    let rows = rows.into_inner().unwrap();
    let base_apogee = rows[0].2.unwrap().apogee;
    let best_apogee = rows.iter().filter_map(|(_, _, m)| m.map(|m| m.apogee)).fold(f64::NEG_INFINITY, f64::max);
    assert!(best_motor.is_some() && best_apogee > base_apogee, "expected motor search {best_apogee} > baseline {base_apogee}");
}

#[test]
fn nose_shape_only_optimization_screens_shapes_and_applies_winner() {
    let mut p = problem(Goal::MaxApogee, 25);
    let nose_id = p.rocket.parts().iter().find(|part| matches!(part.kind, PartKind::NoseCone { .. })).unwrap().id;
    apply_nose_shape(&mut p.rocket, nose_id, NoseShape::Conical).unwrap();
    p.variables.clear();
    p.nose_shape = Some(NoseShapeSearch { part: nose_id, choices: NoseShape::LIST.to_vec() });

    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { stage, nose_shape, metrics, feasible, score, .. } = e {
            rows.lock().unwrap().push((stage, nose_shape, metrics, feasible, score));
        }
    });
    let Event::Done { best, best_nose_shape, reason, .. } = end else { panic!("{end:?}") };
    assert!(best.is_empty());
    assert_eq!(reason, "converged");
    let rows = rows.into_inner().unwrap();
    assert_eq!(rows.len(), NoseShape::LIST.len());
    assert_eq!(rows[0].0, Stage::Baseline);
    assert!(rows[1..].iter().all(|r| r.0 == Stage::Screen));

    let (win_part, win_shape) = best_nose_shape.expect("best nose shape reported");
    assert_eq!(win_part, nose_id);
    assert_ne!(win_shape, NoseShape::Conical);
    let base_apogee = rows[0].2.unwrap().apogee;
    let best_apogee = rows.iter().filter(|r| r.3).filter_map(|r| r.2.map(|m| m.apogee)).fold(f64::NEG_INFINITY, f64::max);
    assert!(best_apogee > base_apogee, "expected {best_apogee} > {base_apogee}");

    let mut applied = p.rocket.clone();
    apply_nose_shape(&mut applied, win_part, win_shape).unwrap();
    assert!(matches!(applied.part(nose_id).map(|p| &p.kind), Some(PartKind::NoseCone { shape, .. }) if *shape == win_shape));
}

#[test]
fn nose_shape_and_continuous_variables_optimize_jointly_in_best_and_tradeoff() {
    let mut p = constrained_fins(Goal::MaxApogee, 90);
    let nose_id = p.rocket.parts().iter().find(|part| matches!(part.kind, PartKind::NoseCone { .. })).unwrap().id;
    apply_nose_shape(&mut p.rocket, nose_id, NoseShape::Conical).unwrap();
    p.nose_shape =
        Some(NoseShapeSearch { part: nose_id, choices: vec![NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Elliptical] });

    let rows = Mutex::new(Vec::new());
    let end = run(&p, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { stage, values, nose_shape, feasible, score, metrics, .. } = e {
            rows.lock().unwrap().push((stage, values, nose_shape, feasible, score, metrics));
        }
    });
    let Event::Done { best, best_nose_shape, .. } = end else { panic!("{end:?}") };
    let rows = rows.into_inner().unwrap();
    for stage in [Stage::Baseline, Stage::Screen, Stage::Sweep, Stage::Polish] {
        assert!(rows.iter().any(|r| r.0 == stage), "no {stage:?} rows");
    }
    assert!(best_nose_shape.is_some());
    let reported = rows.iter().find(|r| r.1 == best && r.2 == best_nose_shape).expect("reported best was evaluated");
    let base_apogee = rows[0].5.unwrap().apogee;
    assert!(reported.3 && reported.5.unwrap().apogee > base_apogee);

    let trade = Problem { mode: Mode::TradeOff(ParetoAxis::Mass), max_evaluations: 60, ..p };
    let (first, second) = (designs(&trade), designs(&trade));
    assert_eq!(first, second, "trade-off with nose shape is deterministic");
    assert!(first.iter().any(|r| r.1 == Stage::Evolve), "trade-off evolved");
    assert!(first.iter().all(|r| r.4.is_some()), "every trade-off row carries a nose shape");
}

#[test]
fn spec_motor_delay_and_stripped_metadata_match_clean_flight() {
    let mut clean = problem(Goal::MaxApogee, 20);
    let mount = bowshock_app_core::flight::first_mount_of(&clean.rocket).unwrap();
    let alt = clean.motors.fitting(mount.inner_diameter, Some(mount.room())).find(|m| m.total_impulse() > 0.0).map(from_model::motor_ref).unwrap();
    clean.spec.motor = FlightMotorChoice::Motor(alt);
    clean.spec.delay = Some(7.0);

    let mut heavy = clean.clone();
    let part_id = heavy.rocket.parts()[0].id;
    heavy.rocket.set_note(part_id, "Heavy design note");
    heavy.rocket.set_check_override("flutter", bowshock_model::CheckOverride { enabled: Some(false), threshold: None });
    let carried = bowshock_app_core::flight::carried_for_save(&heavy.rocket, &heavy.motors);
    heavy.rocket.set_carried(carried);

    assert_eq!(designs(&clean), designs(&heavy));
    let (expected_input, _) = bowshock_app_core::flight::prepare_rocket(clean.rocket.clone(), &clean.motors, &clean.spec).unwrap();
    let expected = bowshock_sim::simulate_summary(&expected_input);
    let base_metrics = Mutex::new(None);
    let _ = run(&heavy, &AtomicBool::new(false), &|e| {
        if let Event::Evaluated { index: 0, metrics, .. } = e {
            *base_metrics.lock().unwrap() = metrics;
        }
    });
    let m = base_metrics.into_inner().unwrap().unwrap();
    assert!((m.apogee - expected.apogee).abs() < 1e-9, "got {}, expected {}", m.apogee, expected.apogee);
}
