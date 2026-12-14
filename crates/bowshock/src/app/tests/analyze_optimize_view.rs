use crate::app::worker;
use crate::app::{App, Message as AppMessage};
use bowshock_analyze::analyze::optimize::{self, Event, Metrics, Mode, ParetoAxis, Problem, Stage};
use bowshock_analyze::analyze::optimize_view::{ChartMode, End, GoalKind, Limit, Msg, SearchMode, State};
use bowshock_analyze::analyze::readout::{Row, Tag};
use bowshock_app_core::{document::Document, Ctx};

fn begin(state: &mut State, ctx: &Ctx) -> Problem {
    let problem = state.prepare(ctx).unwrap();
    let (_task, stream) = worker::spawn_iter(state.serial, Vec::new(), |_, e: Event| e);
    state.begin(&problem, stream, ctx);
    problem
}

fn candidate(problem: &Problem, index: usize, feasible: bool) -> Event {
    let mut values = base_values(problem);
    values[0] = problem.variables[0].max;
    Event::Evaluated {
        index,
        stage: Stage::Sweep,
        values,
        motor: None,
        nose_shape: None,
        goal: 300.0,
        score: if feasible { -300.0 } else { 1000.0 },
        feasible,
        metrics: Some(Metrics {
            margin: if feasible { 2.0 } else { 0.1 },
            mass: 1.0,
            apogee: 300.0,
            max_velocity: 150.0,
            max_mach: 0.45,
            rail_exit: 18.0,
            landing_distance: 100.0,
            flutter_margin: None,
        }),
    }
}

fn base_values(problem: &Problem) -> Vec<f64> {
    problem.variables.iter().map(|v| problem.rocket.dim(v.field.part, v.field.dim).unwrap()).collect()
}

fn done(best: Vec<f64>) -> Event {
    Event::Done { best, best_motor: None, best_nose_shape: None, reason: "evaluation limit" }
}

fn rows(state: &State, ctx: &Ctx) -> impl Iterator<Item = Row> {
    state.readout(ctx).into_iter().flat_map(|section| section.rows)
}

#[test]
fn apply_best_is_one_undo_step_and_a_run_fills_the_table() {
    let mut app = App::with_example();
    let mut state = State::new();
    state.evaluations = 20;
    state.sync(app.ctx());
    assert!(state.variables.len() >= 2, "seeds multiple default variables");
    let before = app.ctx().doc.rocket().clone();
    let _ = state.update(Msg::Enable(Limit::MinMargin, false), app.ctx_mut());
    let _ = state.update(Msg::Enable(Limit::MinFlutter, false), app.ctx_mut());
    let first = &state.variables[0];
    let base = before.dim(first.part, first.dim).unwrap();
    let _ = state.update(Msg::Max(0, base * 0.99), app.ctx_mut());
    let problem = begin(&mut state, app.ctx());
    let serial = state.serial;
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let events = std::sync::Mutex::new(Vec::new());
    let end = optimize::run(&problem, &cancel, &|e| events.lock().unwrap().push(e));
    let events = events.into_inner().unwrap();
    for e in events {
        state.event(serial, e, app.ctx_mut());
    }
    state.event(serial, end, app.ctx_mut());
    let run = state.run.as_ref().unwrap();
    assert!(!run.rows.is_empty() && matches!(run.end, Some(End::Done { .. })) && state.group.is_some());
    let _ = state.update(Msg::Apply, app.ctx_mut());
    assert_eq!(app.ctx().doc.undo_label(), Some("Apply optimization"));
    let _ = app.update(AppMessage::Undo);
    assert_eq!(app.ctx().doc.rocket(), &before, "one undo step restores the design");
}

#[test]
fn apply_rejects_edits_after_start_and_keeps_baseline_provenance() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let original_title = ctx.doc.title();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    let serial = state.serial;
    ctx.doc.edit("Rename", |r| r.name = "Edited rocket".into());
    let edited = ctx.doc.rocket().clone();
    state.event(serial, candidate(&problem, 0, true), ctx);
    state.event(serial, done(base_values(&problem)), ctx);

    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &edited);
    assert_eq!(ctx.doc.undo_label(), Some("Rename"));
    assert!(rows(&state, ctx).any(|r| r.label == "Baseline document" && r.value == original_title));
    assert!(rows(&state, ctx).any(|r| r.label == "Results" && r.value.contains("document changed")));
}

#[test]
fn apply_rejects_document_switch_with_identical_revision_and_contents() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let before = ctx.doc.rocket().clone();
    ctx.doc = Document::new(before.clone());
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    let serial = state.serial;
    let revision = ctx.doc.revision();
    state.event(serial, candidate(&problem, 0, true), ctx);
    state.event(serial, done(base_values(&problem)), ctx);
    ctx.doc = Document::new(before.clone());
    ctx.loaded();
    assert_eq!(ctx.doc.revision(), revision);

    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &before);
    assert!(!ctx.doc.can_undo());
    assert!(rows(&state, ctx).any(|r| r.label == "Results" && r.value.contains("different document")));
}

#[test]
fn apply_rejects_changed_search_setup_or_motor_catalogue() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    state.event(state.serial, candidate(&problem, 0, true), ctx);
    state.event(state.serial, done(base_values(&problem)), ctx);
    let _ = state.update(Msg::Goal(GoalKind::MinMass), ctx);
    let _ = state.update(Msg::Apply, ctx);
    assert!(!ctx.doc.can_undo());
    assert!(rows(&state, ctx).any(|r| r.label == "Results" && r.value.contains("search setup changed")));

    let _ = state.update(Msg::Goal(GoalKind::MaxApogee), ctx);
    let reference = ctx.doc.rocket().active_configuration().motors.iter().find_map(|slot| slot.motor.as_ref()).unwrap();
    let mut motor = bowshock_sim::from_model::find_motor(ctx.physics.motors(), reference).unwrap().clone();
    motor.delays.push(123.0);
    let _ = ctx.physics.add_downloaded(motor);
    let _ = state.update(Msg::Apply, ctx);
    assert!(!ctx.doc.can_undo());
    assert!(rows(&state, ctx).any(|r| r.label == "Results" && r.value.contains("motor catalogue changed")));
}

#[test]
fn infeasible_result_without_baseline_is_inspectable_but_cannot_apply() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    state.event(state.serial, candidate(&problem, 0, false), ctx);
    state.event(state.serial, done(base_values(&problem)), ctx);
    let run = state.run.as_ref().unwrap();
    assert!(run.best().is_none() && run.baseline().is_none());
    assert_eq!(run.selected_row().unwrap().index, 0);
    assert!(rows(&state, ctx).any(|r| r.value == "No feasible design found"));
    assert!(rows(&state, ctx).any(|r| r.label == "Apogee"));

    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &problem.rocket);
    assert!(!ctx.doc.can_undo());
}

#[test]
fn failed_evaluation_stays_selected_for_inspection_without_falling_back_on_apply() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    state.event(state.serial, candidate(&problem, 0, true), ctx);
    state.event(
        state.serial,
        Event::Evaluated {
            index: 1,
            stage: Stage::Sweep,
            values: base_values(&problem),
            motor: None,
            nose_shape: None,
            goal: f64::NAN,
            score: f64::INFINITY,
            feasible: false,
            metrics: None,
        },
        ctx,
    );
    state.event(state.serial, done(base_values(&problem)), ctx);
    let _ = state.update(Msg::Select(1), ctx);
    assert!(rows(&state, ctx)
        .any(|r| { r.label == "Selected" && r.value.starts_with("#2 ") && matches!(r.tag, Some(Tag::Chip(_, label)) if label == "Flight failed") }));
    assert!(!rows(&state, ctx).any(|r| r.label == "Apogee"));
    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &problem.rocket);
    assert!(!ctx.doc.can_undo());

    let _ = state.update(Msg::SelectBest, ctx);
    let _ = state.update(Msg::Apply, ctx);
    assert_ne!(ctx.doc.rocket(), &problem.rocket);
    assert_eq!(ctx.doc.undo_label(), Some("Apply optimization"));
}

#[test]
fn cancelling_keeps_partial_rows_and_rerun_drops_old_scores() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    let old_serial = state.serial;
    let _ = state.update(Msg::Chart(ChartMode::Score), ctx);
    state.event(old_serial, candidate(&problem, 0, true), ctx);
    let _ = state.update(Msg::Cancel, ctx);
    assert!(rows(&state, ctx).any(|r| r.label == "Stage" && r.value == "Cancelling…"));
    let _ = state.update(Msg::Run, ctx);
    assert_eq!(state.serial, old_serial, "Run waits for cancellation to finish");
    state.event(old_serial, done(base_values(&problem)), ctx);
    assert!(matches!(state.run.as_ref().unwrap().end, Some(End::Cancelled)));
    assert!(rows(&state, ctx).any(|r| r.value == "Cancelled; results for inspection only"));
    assert!(rows(&state, ctx).any(|r| r.label == "Apogee"));
    let _ = state.update(Msg::Apply, ctx);
    assert!(!ctx.doc.can_undo());

    let _ = begin(&mut state, ctx);
    state.event(old_serial, candidate(&problem, 1, true), ctx);
    assert!(state.group.is_none(), "Score mode cannot show curves from the previous run");
    assert!(!rows(&state, ctx).any(|r| r.label == "Apogee"));
    state.event(state.serial, done(Vec::new()), ctx);
    assert!(rows(&state, ctx).any(|r| r.value == "No candidates evaluated"));
    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &problem.rocket);
    assert!(!ctx.doc.can_undo());
}

#[test]
fn apply_validates_all_targets_and_records_only_actual_changes() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    let mut invalid = candidate(&problem, 0, true);
    if let Event::Evaluated { values, .. } = &mut invalid {
        *values.last_mut().unwrap() = -1e6;
    }
    state.event(state.serial, invalid, ctx);
    let mut same = candidate(&problem, 1, true);
    if let Event::Evaluated { values, .. } = &mut same {
        *values = base_values(&problem);
    }
    state.event(state.serial, same, ctx);
    state.event(state.serial, done(base_values(&problem)), ctx);
    let _ = state.update(Msg::Select(0), ctx);
    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &problem.rocket, "a clamped target must not leave partial geometry edits");
    assert!(!ctx.doc.can_undo());
    let _ = state.update(Msg::Select(1), ctx);
    let _ = state.update(Msg::Apply, ctx);
    assert!(!ctx.doc.can_undo());
    assert!(ctx.notice.as_ref().unwrap().0.contains("already matches"));
}

#[test]
fn failed_run_keeps_earlier_evaluations_but_does_not_apply_them() {
    let mut app = App::with_example();
    let ctx = app.ctx_mut();
    let mut state = State::new();
    let problem = begin(&mut state, ctx);
    state.event(state.serial, candidate(&problem, 0, true), ctx);
    state.event(state.serial, Event::Failed("Worker failed".into()), ctx);
    assert!(rows(&state, ctx).any(|r| r.value == "Worker failed"));
    assert!(rows(&state, ctx).any(|r| r.label == "Apogee"));
    let _ = state.update(Msg::Apply, ctx);
    assert_eq!(ctx.doc.rocket(), &problem.rocket);
    assert!(!ctx.doc.can_undo());
}

#[test]
fn trade_off_and_robust_settings_reach_the_problem_and_the_run() {
    let mut app = App::with_example();
    let mut state = State::new();
    state.evaluations = 20;
    state.sync(app.ctx());
    assert_eq!(state.prepare(app.ctx()).map(|p| (p.mode, p.robust)), Ok((Mode::Best, None)));

    let _ = state.update(Msg::Mode(SearchMode::TradeOff), app.ctx_mut());
    let _ = state.update(Msg::TradeAxis(ParetoAxis::Drift), app.ctx_mut());
    let _ = state.update(Msg::Robust(true), app.ctx_mut());
    let _ = state.update(Msg::Draws(16), app.ctx_mut());
    assert_eq!(state.chart, ChartMode::ParetoMass);
    let problem = begin(&mut state, app.ctx());
    assert_eq!(problem.mode, Mode::TradeOff(ParetoAxis::Drift));
    assert_eq!(problem.robust.map(|r| r.draws), Some(16));
    assert_eq!(state.chart, ChartMode::ParetoDrift, "a trade-off run shows its own axis");

    let serial = state.serial;
    for i in 0..3 {
        state.event(serial, candidate(&problem, i, true), app.ctx_mut());
    }
    let run = state.run.as_ref().unwrap();
    assert_eq!(run.rows.len(), 3);
    assert!(!run.pareto_indices(ParetoAxis::Drift).is_empty());

    state.event(serial, done(base_values(&problem)), app.ctx_mut());
    let _ = state.update(Msg::Robust(false), app.ctx_mut());
    let _ = state.update(Msg::Apply, app.ctx_mut());
    assert_eq!(app.ctx().doc.undo_label(), None, "changed robust setting makes the result stale");
}
