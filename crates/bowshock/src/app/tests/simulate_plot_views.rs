//! Dropped stages, the centre view and saved plot views.

use std::sync::Arc;

use super::simulate_support::{fly, ids_of, state_for};
use super::App;
use bowshock_model::PlotX;
use bowshock_simulate::simulate::layout::{self, Preset};
use bowshock_simulate::simulate::{CentreView, LayoutEdit, Message, State};
use bowshock_ui::widgets::ground_track::GroundMessage;

/// A dropped stage for the flight tests: a booster separated at 1.6 s that lands at 8 s.
fn booster() -> bowshock_sim::Branch {
    use bowshock_sim::{Branch, BranchSummary, Event, EventKind, Sample, Trajectory};
    let sample = |t: f64, altitude: f64| Sample { t, altitude, position: [t, 0.0, altitude], ..Sample::default() };
    let event = |t, kind| Event { t, kind, altitude: 0.0, stage: None };
    Branch {
        name: "Booster".into(),
        kind: Default::default(),
        canopies: Vec::new(),
        stage: 0,
        start: 1.6,
        trajectory: Trajectory {
            samples: vec![sample(1.6, 100.0), sample(4.0, 150.0), sample(8.0, 0.0)],
            events: vec![event(1.6, EventKind::Separation), event(8.0, EventKind::Landing)],
        },
        summary: BranchSummary { flight_time: 8.0, ..BranchSummary::default() },
    }
}

#[test]
fn a_dropped_stage_is_drawn_with_its_flight_and_the_header_toggle_hides_it() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    // A single-stage flight has nothing dropped: no toggle, no extra lines, no strip row, one ground track.
    assert!(!state.shown.has_dropped);
    let lines = |state: &State| state.shown.group.as_ref().unwrap().panels[0].series.len();
    let before = lines(&state);
    assert_eq!(state.shown.ground.tracks.len(), 1);
    assert!(state.shown.group.as_ref().unwrap().rows.is_empty());

    // Give the run a booster: its lines, a strip row and a ground track join the flight's.
    let mut run = state.flights[0].run.clone().unwrap();
    let mut result = (*run.result).clone();
    result.branches.push(booster());
    run.result = Arc::new(result);
    state.flights[0].run = Some(run);
    state.rebuild();
    assert!(state.shown.has_dropped && state.dropped);
    assert!(lines(&state) > before);
    assert_eq!(state.shown.group.as_ref().unwrap().rows.len(), 1);
    assert_eq!(state.shown.ground.tracks.len(), 2);

    // The header toggle hides the lines and the row; the ground track keeps the landing.
    let _ = state.update(Message::Dropped(false), app.ctx_mut());
    assert_eq!(lines(&state), before);
    assert!(state.shown.group.as_ref().unwrap().rows.is_empty());
    assert_eq!(state.shown.ground.tracks.len(), 2);

    // A click on the booster's landing selects the flight it was dropped from.
    state.select_only(ids_of(&state)[1]);
    let _ = state.update(Message::Ground(GroundMessage::Select(1)), app.ctx_mut());
    assert_eq!(state.selected_id(), id);
}

#[test]
fn the_centre_keeps_the_view_chosen_when_a_run_lands_and_the_panels_remember_their_sections() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    assert_eq!(state.view, CentreView::Plots);
    let _ = state.update(Message::View(CentreView::Map), app.ctx_mut());
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    assert_eq!(state.view, CentreView::Map);
    // Undo and redo (an outside change of the document) keep it too.
    let _ = state.update(Message::AddFlight, app.ctx_mut());
    app.ctx_mut().doc.undo();
    state.sync(app.ctx(), false);
    assert_eq!(state.view, CentreView::Map);

    // The results are an accordion: the first section is open until another is chosen, and that one stays.
    assert_eq!(state.results.open("results", Some("apogee")), Some("apogee"));
    let _ = state.update(Message::Section(bowshock_ui::widgets::accordion::Message::Set { key: "results", open: Some("ascent") }), app.ctx_mut());
    assert_eq!(state.results.open("results", Some("apogee")), Some("ascent"));
    let _ = state.update(Message::Disclose("launch"), app.ctx_mut());
    assert!(state.disclosed.is_open("launch") && !state.disclosed.is_open("site"));

    let _ = state.update(Message::ConditionsOpen(false), app.ctx_mut());
    let _ = state.update(Message::SummaryOpen(false), app.ctx_mut());
    assert!(!state.conditions_open && !state.summary_open);
}

#[test]
fn any_source_can_be_the_x_axis_and_a_right_axis_takes_another_unit() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    let _ = state.update(Message::Layout(LayoutEdit::XKey("total_velocity")), app.ctx_mut());
    assert_eq!(app.ctx().doc.rocket().plot_layout().x_key.as_deref(), Some("total_velocity"));
    assert_eq!(app.ctx().doc.undo_label(), Some("Set plot x axis"));
    assert_eq!(state.shown.group.as_ref().unwrap().x.title(), "Total velocity · m/s");
    // A preset keeps the x source; a PlotX choice replaces it.
    let _ = state.update(Message::Layout(LayoutEdit::X(PlotX::Mach)), app.ctx_mut());
    assert_eq!((state.layout.x, state.layout.x_key.clone()), (PlotX::Mach, None));
    let _ = state.update(Message::Layout(LayoutEdit::X(PlotX::Time)), app.ctx_mut());

    // A speed on the right of the altitude plot: a second axis, one undo step.
    let _ = state.update(Message::Layout(LayoutEdit::ToggleSource(0, "total_velocity", layout::Side::Right)), app.ctx_mut());
    assert_eq!(state.layout.panels[0].right, ["total_velocity"]);
    let panel = &state.shown.group.as_ref().unwrap().panels[0];
    let right = panel.right.as_ref().expect("a right axis");
    assert_eq!((right.unit.as_str(), right.series.len()), ("m/s", 1));
    app.ctx_mut().doc.undo();
    state.sync(app.ctx(), false);
    assert!(state.shown.group.as_ref().unwrap().panels[0].right.is_none());
}

#[test]
fn plot_views_are_saved_in_the_document_applied_and_undone() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let _ = state.update(Message::Layout(LayoutEdit::Preset(Preset::Forces)), app.ctx_mut());
    let forces = state.layout.clone();
    let _ = state.update(Message::StartSaveView, app.ctx_mut());
    let _ = state.update(Message::ViewName("  Forces view ".into()), app.ctx_mut());
    let _ = state.update(Message::CommitSaveView, app.ctx_mut());
    assert!(state.naming_view.is_none());
    let views = app.ctx().doc.rocket().plot_views().to_vec();
    assert_eq!((views.len(), views[0].name.as_str()), (1, "Forces view"));
    assert_eq!(app.ctx().doc.undo_label(), Some("Save plot view"));
    // An empty name saves nothing.
    let _ = state.update(Message::StartSaveView, app.ctx_mut());
    let _ = state.update(Message::CommitSaveView, app.ctx_mut());
    assert_eq!(app.ctx().doc.rocket().plot_views().len(), 1);

    let _ = state.update(Message::Layout(LayoutEdit::Preset(Preset::Aerodynamics)), app.ctx_mut());
    assert_ne!(state.layout, forces);
    let _ = state.update(Message::ApplyView(0), app.ctx_mut());
    assert_eq!(state.layout, forces);
    assert_eq!(app.ctx().doc.undo_label(), Some("Apply plot view"));
    app.ctx_mut().doc.undo();
    state.sync(app.ctx(), false);
    assert_ne!(state.layout, forces);

    let _ = state.update(Message::DeleteView(0), app.ctx_mut());
    assert!(app.ctx().doc.rocket().plot_views().is_empty());
    app.ctx_mut().doc.undo();
    assert_eq!(app.ctx().doc.rocket().plot_views().len(), 1);
}
