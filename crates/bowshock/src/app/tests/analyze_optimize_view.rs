use crate::app::worker;
use crate::app::{App, Message as AppMessage};
use bowshock_analyze::analyze::optimize::{self, Event};
use bowshock_analyze::analyze::optimize_view::{End, Msg, State};

#[test]
fn apply_best_is_one_undo_step_and_a_run_fills_the_table() {
    let mut app = App::with_example();
    let mut state = State::new();
    state.evaluations = 20;
    state.sync(app.ctx());
    assert_eq!(state.variables.len(), 1, "the first variable is the fin span");
    let before = app.ctx().doc.rocket().clone();
    let problem = state.prepare(app.ctx()).unwrap();
    let serial = state.serial;
    let (_task, stream) = worker::spawn_iter(serial, Vec::new(), |_, e: Event| e);
    state.begin(&problem, stream);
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
