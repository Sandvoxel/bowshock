use super::*;
use bowshock_app_core::document::Document;
use bowshock_model::{NoseShape, PartKind, Rocket};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

const EXAMPLE: &[u8] = include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock");

fn eval(index: usize, stage: Stage, apogee: f64, mass: f64, feasible: bool) -> Evaluation {
    let metrics = Metrics {
        margin: if feasible { 1.8 } else { 0.6 },
        mass,
        apogee,
        max_velocity: 200.0,
        max_mach: 0.6,
        rail_exit: 18.0,
        landing_distance: 100.0 + index as f64 * 10.0,
        flutter_margin: Some(2.5),
    };
    Evaluation {
        index,
        stage,
        values: vec![0.05 + index as f64 * 0.01],
        motor: None,
        nose_shape: None,
        goal: apogee,
        score: if feasible { -apogee } else { 1e5 - apogee },
        feasible,
        metrics: Some(metrics),
    }
}

fn dummy_run(rows: Vec<Evaluation>) -> Run {
    let (_task, stream) = worker::spawn_iter(1, Vec::new(), |_, e: Event| e);
    Run {
        stream,
        source: InputStamp { document: 0, revision: 0, motors: 0 },
        document_title: "Test rocket".into(),
        flight: 0,
        flight_name: "Test flight".into(),
        common_sizes: false,
        motor_filter: None,
        nose_shapes: None,
        variables: Vec::new(),
        names: vec![("Fin · Span".into(), Quantity::Length)],
        stock_sizes: Vec::new(),
        motor_target: None,
        base_motor: None,
        nose_target: None,
        base_nose_shape: None,
        goal_kind: GoalKind::MaxApogee,
        goal: Goal::MaxApogee,
        mode: Mode::Best,
        robust: None,
        constraints: Constraints::default(),
        budget: 50,
        base: vec![0.05],
        rows,
        selected: None,
        started: Instant::now(),
        elapsed: 1.0,
        end: Some(End::Done { reason: "converged" }),
        cancelling: false,
    }
}

#[test]
fn candidate_selection_defaults_to_best_feasible_and_switches_on_select() {
    let mut run = dummy_run(vec![
        eval(0, Stage::Baseline, 900.0, 2.0, true),
        eval(1, Stage::Sweep, 1400.0, 1.5, false), // infeasible higher apogee
        eval(2, Stage::Polish, 1200.0, 1.8, true), // best feasible
        eval(3, Stage::Sweep, 1050.0, 1.6, true),  // lighter feasible on Pareto
    ]);
    assert_eq!(run.best().unwrap().index, 2);
    assert_eq!(run.selected_row().unwrap().index, 2);
    assert!(run.is_best_selected());
    assert_eq!(run.ranked().iter().map(|r| r.index).collect::<Vec<_>>(), vec![2, 3, 0, 1]);
    assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![3, 2]);
    assert_eq!(y_axis(Goal::MaxApogee, ParetoAxis::Mass), YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: true });

    run.selected = Some(3);
    assert_eq!(run.selected_row().unwrap().index, 3);
    assert!(!run.is_best_selected());
    run.selected = None;
    assert_eq!(run.selected_row().unwrap().index, 2);
}

#[test]
fn y_axis_follows_the_goal_and_falls_back_to_apogee_on_the_same_x_metric() {
    assert_eq!(y_axis(Goal::MaxVelocity, ParetoAxis::Mass), YAxis { metric: YMetric::Velocity, sense: YSense::Max, from_goal: true });
    assert_eq!(y_axis(Goal::MinLandingDistance, ParetoAxis::Mass), YAxis { metric: YMetric::Landing, sense: YSense::Min, from_goal: true });
    assert_eq!(y_axis(Goal::TargetMargin(2.0), ParetoAxis::Drift), YAxis { metric: YMetric::Margin, sense: YSense::Target(2.0), from_goal: true });
    assert_eq!(y_axis(Goal::MinMass, ParetoAxis::Mass), YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: false });
    assert_eq!(y_axis(Goal::MinMass, ParetoAxis::Drift), YAxis { metric: YMetric::Mass, sense: YSense::Min, from_goal: true });
    assert_eq!(y_axis(Goal::MinLandingDistance, ParetoAxis::Drift), YAxis { metric: YMetric::Apogee, sense: YSense::Max, from_goal: false });
}

#[test]
fn frontier_maximises_velocity_for_max_velocity() {
    let mut rows = vec![eval(0, Stage::Sweep, 900.0, 1.0, true), eval(1, Stage::Sweep, 900.0, 2.0, true), eval(2, Stage::Sweep, 900.0, 3.0, true)];
    for (r, v) in rows.iter_mut().zip([150.0, 250.0, 200.0]) {
        r.metrics.as_mut().unwrap().max_velocity = v;
        r.goal = v;
    }
    let mut run = dummy_run(rows);
    run.goal = Goal::MaxVelocity;
    assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![0, 1]);
}

#[test]
fn min_mass_with_the_mass_axis_builds_its_frontier_on_apogee() {
    let mut run = dummy_run(vec![eval(0, Stage::Sweep, 900.0, 1.0, true), eval(1, Stage::Sweep, 800.0, 2.0, true), eval(2, Stage::Sweep, 1000.0, 3.0, true)]);
    run.goal = Goal::MinMass;
    assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![0, 2]);
}

#[test]
fn target_apogee_frontier_is_built_on_the_deviation() {
    // At the same mass the design at the target beats the higher one.
    let mut run = dummy_run(vec![
        eval(0, Stage::Sweep, 1000.0, 2.0, true),
        eval(1, Stage::Sweep, 1300.0, 2.0, true),
        eval(2, Stage::Sweep, 1500.0, 1.0, true),
        eval(3, Stage::Sweep, 1100.0, 3.0, true),
    ]);
    run.goal = Goal::TargetApogee(1000.0);
    // 1 (300 over) and 3 (100 over, heavier) are dominated by 0; 2 is the lightest.
    assert_eq!(run.pareto_indices(ParetoAxis::Mass), vec![2, 0]);
}

#[test]
fn nose_shape_only_apply_updates_nose_cone_in_one_undo_step() {
    let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
    let (nose_id, _) = picks::nose_cone_of(&rocket).expect("example has a nose cone");
    // Start with a conical nose so a lower-drag shape clearly wins on apogee.
    optimize::apply_nose_shape(&mut rocket, nose_id, NoseShape::Conical).unwrap();
    let before = rocket.clone();

    let mut ctx = Ctx::new();
    ctx.doc = Document::new(rocket);
    let mut state = State::new();
    state.evaluations = 20;
    state.sync(&ctx);
    for i in 0..state.variables.len() {
        let _ = state.update(Msg::ToggleVariable(i, false), &mut ctx);
    }
    let _ = state.update(Msg::OptimizeNoseShape(true), &mut ctx);

    let problem = state.prepare(&ctx).expect("nose-shape-only problem prepares cleanly");
    assert!(problem.variables.is_empty());
    let ns = problem.nose_shape.as_ref().expect("nose_shape populated");
    assert_eq!(ns.part, nose_id);
    assert_eq!(ns.choices.len(), NoseShape::LIST.len());

    let serial = state.serial;
    let (_task, stream) = worker::spawn_iter(serial, Vec::new(), |_, e: Event| e);
    state.begin(&problem, stream, &ctx);
    let events = Mutex::new(Vec::new());
    let end = optimize::run(&problem, &AtomicBool::new(false), &|e| events.lock().unwrap().push(e));
    for e in events.into_inner().unwrap() {
        state.event(serial, e, &mut ctx);
    }
    state.event(serial, end, &mut ctx);

    let run = state.run.as_ref().unwrap();
    assert!(matches!(run.end, Some(End::Done { reason: "converged" })));
    assert_eq!(run.rows.len(), NoseShape::LIST.len());
    let best = run.best().unwrap();
    let (best_part, best_shape) = best.nose_shape.expect("best row carries winning nose shape");
    assert_eq!(best_part, nose_id);
    assert_ne!(best_shape, NoseShape::Conical);

    let sections = state.readout(&ctx);
    let shape_row = sections.iter().flat_map(|s| &s.rows).find(|r| r.label == "Nose cone · Shape").expect("nose shape diff row");
    assert_eq!(shape_row.value, best_shape.name());
    assert_eq!(shape_row.share.as_deref(), Some("Conical →"));

    let _ = state.update(Msg::Apply, &mut ctx);
    assert_eq!(ctx.doc.undo_label(), Some("Apply optimization"));
    let applied_shape = match ctx.doc.rocket().part(nose_id).unwrap().kind {
        PartKind::NoseCone { shape, .. } => shape,
        _ => panic!("expected nose cone"),
    };
    assert_eq!(applied_shape, best_shape);

    assert_eq!(ctx.doc.undo().as_deref(), Some("Apply optimization"));
    assert_eq!(ctx.doc.rocket(), &before, "one undo restores original nose shape");
}
